use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use egui::{
    Align2, Area, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::kernel::apps_registry::DownloadableItem;
use crate::kernel::bww::{BwwBlock, BwwRegistry};
use crate::kernel::config::SystemAppearance;
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette, retro_button, retro_titlebar_button};

const HOME_URL: &str = "bww://portal.bww";

const BLOCKED_EXTENSIONS: &[&str] = &[
    ".exe", ".zip", ".tar", ".gz", ".rar", ".7z", ".pdf", ".msi", ".dmg", ".deb", ".rpm", ".iso",
    ".bin", ".apk", ".mp3", ".mp4", ".avi", ".mov",
];

/// Bloco simplificado para renderização estilo Mosaic / Lynx 1994 de páginas HTTP reais.
#[derive(Debug, Clone)]
enum HtmlBlock {
    Heading(String),
    Text(String),
    Link { label: String, url: String },
}

#[derive(Debug)]
enum HttpFetchResult {
    Html {
        url: String,
        title: String,
        blocks: Vec<HtmlBlock>,
    },
    BlockedBinary {
        url: String,
    },
    Error {
        url: String,
        message: String,
    },
}

enum PageContent {
    Bww { url: String, visit_count: u32 },
    Html { title: String, blocks: Vec<HtmlBlock> },
    Error(String),
}

struct BrowserDownload {
    item: DownloadableItem,
    progress: f32,
    completed: bool,
    installed_now: bool,
}

/// BigoBrowser 1.0 — Navegador híbrido (Bigode Wide Web + HTTP real não-bloqueante).
pub struct BigoBrowserState {
    address_bar: String,
    current_url: String,
    history: Vec<String>,
    history_index: usize,
    content: PageContent,
    pending_rx: Option<Receiver<HttpFetchResult>>,
    loading: bool,
    throbber_time: f32,
    status_text: String,
    hovered_url: Option<String>,
    password_input: String,
    form_feedback: Option<(String, bool)>,
    download_modal: Option<BrowserDownload>,
    blocked_download_url: Option<String>,
    initialized: bool,
}

impl Default for BigoBrowserState {
    fn default() -> Self {
        Self {
            address_bar: HOME_URL.to_string(),
            current_url: HOME_URL.to_string(),
            history: vec![HOME_URL.to_string()],
            history_index: 0,
            content: PageContent::Bww {
                url: HOME_URL.to_string(),
                visit_count: 42,
            },
            pending_rx: None,
            loading: false,
            throbber_time: 0.0,
            status_text: "Concluido".to_string(),
            hovered_url: None,
            password_input: String::new(),
            form_feedback: None,
            download_modal: None,
            blocked_download_url: None,
            initialized: false,
        }
    }
}

impl BigoBrowserState {
    fn navigate(&mut self, raw_url: &str, push_history: bool, kernel: &mut BigKernel) {
        let trimmed = raw_url.trim();
        if trimmed.is_empty() {
            return;
        }

        self.password_input.clear();
        self.form_feedback = None;
        self.pending_rx = None;
        self.loading = false;

        // 1. Sites da Bigode Wide Web (bww:// ou *.bww)
        if BwwRegistry::is_bww_url(trimmed) {
            let norm = BwwRegistry::normalize_bww_url(trimmed);
            self.set_url(&norm, push_history);
            let visits = kernel.bww.record_visit(&norm);
            self.content = PageContent::Bww {
                url: norm.clone(),
                visit_count: visits,
            };
            self.status_text = format!("Concluido — {norm}");
            kernel.emit(KernelEvent::WebPageVisited {
                url: norm,
                is_bww: true,
            });
            return;
        }

        // 2. URLs externas reais (http:// ou https://)
        let full_url = if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
            trimmed.to_string()
        } else {
            format!("https://{trimmed}")
        };

        // Bloqueia imersivamente downloads externos/binários da internet moderna
        let lower_path = full_url.split('?').next().unwrap_or(&full_url).to_lowercase();
        if BLOCKED_EXTENSIONS.iter().any(|ext| lower_path.ends_with(ext)) {
            self.blocked_download_url = Some(full_url.clone());
            self.status_text = "Erro 403-BIG: download externo bloqueado.".to_string();
            kernel.emit(KernelEvent::ExternalDownloadBlocked { url: full_url });
            return;
        }

        self.set_url(&full_url, push_history);
        self.loading = true;
        self.status_text = format!("Conectando ao host ({full_url})...");
        kernel.emit(KernelEvent::WebPageVisited {
            url: full_url.clone(),
            is_bww: false,
        });

        let (tx, rx) = mpsc::channel();
        self.pending_rx = Some(rx);

        std::thread::spawn(move || {
            let result = fetch_http_page(&full_url);
            let _ = tx.send(result);
        });
    }

    fn set_url(&mut self, url: &str, push_history: bool) {
        self.current_url = url.to_string();
        self.address_bar = url.to_string();
        if push_history {
            if self.history.get(self.history_index).map(String::as_str) != Some(url) {
                self.history.truncate(self.history_index + 1);
                self.history.push(url.to_string());
                self.history_index = self.history.len() - 1;
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        if !self.initialized {
            self.initialized = true;
            self.navigate(HOME_URL, false, kernel);
        }

        let dt = ui.input(|i| i.stable_dt.clamp(0.016, 0.1));
        self.hovered_url = None;

        // Poll não-bloqueante do canal HTTP
        if let Some(rx) = &self.pending_rx {
            match rx.try_recv() {
                Ok(HttpFetchResult::Html { url, title, blocks }) => {
                    self.loading = false;
                    self.pending_rx = None;
                    self.content = PageContent::Html { title, blocks };
                    self.status_text = format!("Concluido — {url}");
                }
                Ok(HttpFetchResult::BlockedBinary { url }) => {
                    self.loading = false;
                    self.pending_rx = None;
                    self.blocked_download_url = Some(url.clone());
                    self.status_text = "Erro 403-BIG: download externo bloqueado.".to_string();
                    kernel.emit(KernelEvent::ExternalDownloadBlocked { url });
                }
                Ok(HttpFetchResult::Error { url, message }) => {
                    self.loading = false;
                    self.pending_rx = None;
                    self.content = PageContent::Error(format!(
                        "Falha ao carregar {url}:\n{message}\n\nVerifique a conexao ou navegue na Bigode Wide Web (bww://portal.bww)."
                    ));
                    self.status_text = "Erro na transferencia HTTP.".to_string();
                }
                Err(mpsc::TryRecvError::Empty) => {
                    self.throbber_time += dt;
                    self.status_text = "Transferindo dados...".to_string();
                    ui.ctx().request_repaint();
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.loading = false;
                    self.pending_rx = None;
                    self.status_text = "Conexao encerrada.".to_string();
                }
            }
        }

        // Atualiza download narrativo bww
        if let Some(dl) = self.download_modal.as_mut() {
            if !dl.completed {
                dl.progress = (dl.progress + dt * 0.75).min(1.0);
                ui.ctx().request_repaint();
                if dl.progress >= 1.0 {
                    dl.completed = true;
                    let _ = kernel.write_vfs_file(&dl.item.target_vfs_path, &dl.item.payload_content);
                    kernel.emit(KernelEvent::FileDownloaded {
                        source: "BigoBrowser".to_string(),
                        filename: dl.item.filename.clone(),
                        vfs_path: dl.item.target_vfs_path.clone(),
                    });
                    self.status_text = format!("Download concluido: {}", dl.item.target_vfs_path);
                }
            }
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let accent = SystemAppearance::color(app.accent);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_muted = SystemAppearance::color(app.text_muted);

        let mut nav_target: Option<String> = None;

        // 1. Barra de Navegação + Throbber de Bigode animado no canto direito
        ui.horizontal(|ui| {
            let can_back = self.history_index > 0;
            let can_fwd = self.history_index + 1 < self.history.len();

            if retro_button(ui, "Voltar", Vec2::new(62.0, 22.0), false).clicked() && can_back {
                self.history_index -= 1;
                let url = self.history[self.history_index].clone();
                self.navigate(&url, false, kernel);
            }
            if retro_button(ui, "Avancar", Vec2::new(68.0, 22.0), false).clicked() && can_fwd {
                self.history_index += 1;
                let url = self.history[self.history_index].clone();
                self.navigate(&url, false, kernel);
            }
            if retro_button(ui, "Parar", Vec2::new(54.0, 22.0), false).clicked() {
                self.loading = false;
                self.pending_rx = None;
                self.status_text = "Transferencia interrompida pelo usuario.".to_string();
            }
            if retro_button(ui, "Recarregar", Vec2::new(86.0, 22.0), false).clicked() {
                let url = self.current_url.clone();
                self.navigate(&url, false, kernel);
            }
            if retro_button(ui, "Inicio", Vec2::new(58.0, 22.0), false).clicked() {
                nav_target = Some(HOME_URL.to_string());
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (throb_rect, _) = ui.allocate_exact_size(Vec2::new(34.0, 22.0), Sense::hover());
                draw_mustache_throbber(ui.painter(), throb_rect, self.loading, self.throbber_time, title_active, accent);
            });
        });

        ui.add_space(3.0);

        // 2. Barra de Endereços ("Location:")
        ui.horizontal(|ui| {
            ui.label(RichText::new("Location:").small().strong().color(text_dark));
            let w = (ui.available_width() - 48.0).max(100.0);
            let resp = Frame::NONE
                .fill(input_bg)
                .corner_radius(CornerRadius::ZERO)
                .stroke(Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_shadow)))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(w, 22.0),
                        TextEdit::singleline(&mut self.address_bar)
                            .frame(false)
                            .font(egui::TextStyle::Monospace),
                    )
                })
                .inner;
            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                nav_target = Some(self.address_bar.clone());
            }
            if retro_button(ui, "Ir", Vec2::new(38.0, 22.0), false).clicked() {
                nav_target = Some(self.address_bar.clone());
            }
        });

        ui.add_space(3.0);

        // 3. Barra de Favoritos (Bookmarks)
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Favoritos:").small().color(text_muted));
            for (label, url) in [
                ("Portal bww", "bww://portal.bww"),
                ("Forum", "bww://forum.bww"),
                ("Arquivos", "bww://arquivos.bww"),
                ("Intranet", "bww://corp.bww/intranet"),
                ("CERN 1991", "http://info.cern.ch"),
                ("NPR Text", "https://text.npr.org"),
            ] {
                let resp = retro_button(ui, label, Vec2::new(0.0, 18.0), false);
                if resp.hovered() {
                    self.hovered_url = Some(url.to_string());
                }
                if resp.clicked() {
                    nav_target = Some(url.to_string());
                }
            }
        });

        ui.add_space(4.0);

        // 4. Viewport da Página
        let avail = ui.available_size();
        let page_h = (avail.y - 24.0).max(120.0);
        let (page_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, page_h), Sense::hover());
        draw_bevel_rect(ui.painter(), page_rect, input_bg, false, true);

        let inner = page_rect.shrink(10.0);
        let mut page_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        page_ui.set_clip_rect(inner);

        let mut download_clicked: Option<DownloadableItem> = None;
        let mut submitted_form: Option<(String, String, String, String, Option<String>)> = None;

        ScrollArea::vertical()
            .id_salt("bigobrowser_page_scroll")
            .auto_shrink([false, false])
            .show(&mut page_ui, |ui| {
                if self.loading {
                    ui.label(
                        RichText::new(format!("Carregando {} ...", self.current_url))
                            .monospace()
                            .strong()
                            .color(title_active),
                    );
                    ui.label(
                        RichText::new("Aguardando pacotes via modem 14.4k (nao trava a UI)...")
                            .small()
                            .color(text_muted),
                    );
                    return;
                }

                match &self.content {
                    PageContent::Bww { url, visit_count } => {
                        let page_opt = kernel.bww.get_page(url).cloned();
                        let Some(page) = page_opt else {
                            ui.label(
                                RichText::new("404 bww — Pagina nao encontrada na Bigode Wide Web")
                                    .heading()
                                    .color(Color32::from_rgb(176, 44, 40)),
                            );
                            ui.add_space(6.0);
                            ui.label(format!("O endereco '{url}' nao existe no registro bww."));
                            if retro_button(ui, "Voltar ao Portal bww", Vec2::new(160.0, 22.0), false)
                                .clicked()
                            {
                                nav_target = Some(HOME_URL.to_string());
                            }
                            return;
                        };

                        for block in &page.blocks {
                            match block {
                                BwwBlock::AsciiBanner(art) => {
                                    Frame::NONE
                                        .fill(palette::TERMINAL_BG)
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(egui::Margin::same(8))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(art)
                                                    .monospace()
                                                    .color(Color32::from_rgb(85, 255, 255)),
                                            );
                                        });
                                    ui.add_space(6.0);
                                }
                                BwwBlock::Heading(text) => {
                                    ui.label(
                                        RichText::new(text)
                                            .heading()
                                            .strong()
                                            .color(title_active),
                                    );
                                    ui.add_space(4.0);
                                }
                                BwwBlock::Subheading(text) => {
                                    ui.label(
                                        RichText::new(text)
                                            .monospace()
                                            .strong()
                                            .color(text_dark),
                                    );
                                    ui.add_space(2.0);
                                }
                                BwwBlock::Paragraph(text) => {
                                    ui.label(RichText::new(text).monospace().color(text_dark));
                                    ui.add_space(4.0);
                                }
                                BwwBlock::Link { label, url: target } => {
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(label)
                                                .monospace()
                                                .underline()
                                                .color(Color32::from_rgb(0, 60, 190)),
                                        )
                                        .sense(Sense::click()),
                                    );
                                    if resp.hovered() {
                                        self.hovered_url = Some(target.clone());
                                    }
                                    if resp.clicked() {
                                        nav_target = Some(target.clone());
                                    }
                                    ui.add_space(2.0);
                                }
                                BwwBlock::DownloadButton { item } => {
                                    Frame::NONE
                                        .fill(surface)
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(egui::Margin::same(6))
                                        .show(ui, |ui| {
                                            ui.horizontal_wrapped(|ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "[ARQUIVO] {} ({} KB)",
                                                        item.filename, item.size_kb
                                                    ))
                                                    .monospace()
                                                    .strong()
                                                    .color(text_dark),
                                                );
                                                if retro_button(
                                                    ui,
                                                    "Baixar para VFS",
                                                    Vec2::new(124.0, 20.0),
                                                    false,
                                                )
                                                .clicked()
                                                {
                                                    download_clicked = Some(item.clone());
                                                }
                                            });
                                            ui.label(
                                                RichText::new(&item.description)
                                                    .small()
                                                    .color(text_muted),
                                            );
                                        });
                                    ui.add_space(4.0);
                                }
                                BwwBlock::PasswordForm {
                                    prompt,
                                    expected_password,
                                    success_message,
                                    unlocked_url,
                                } => {
                                    ui.add_space(4.0);
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(prompt).monospace().strong().color(text_dark));
                                        let resp = ui.add_sized(
                                            Vec2::new(160.0, 22.0),
                                            TextEdit::singleline(&mut self.password_input)
                                                .password(true)
                                                .font(egui::TextStyle::Monospace),
                                        );
                                        let enter = resp.lost_focus()
                                            && ui.input(|i| i.key_pressed(Key::Enter));
                                        if enter
                                            || retro_button(ui, "Entrar", Vec2::new(66.0, 22.0), false)
                                                .clicked()
                                        {
                                            submitted_form = Some((
                                                url.clone(),
                                                self.password_input.clone(),
                                                expected_password.clone(),
                                                success_message.clone(),
                                                unlocked_url.clone(),
                                            ));
                                        }
                                    });
                                    if let Some((msg, ok)) = &self.form_feedback {
                                        let col = if *ok {
                                            Color32::from_rgb(24, 132, 60)
                                        } else {
                                            Color32::from_rgb(180, 36, 36)
                                        };
                                        ui.label(RichText::new(msg).small().strong().color(col));
                                    }
                                    ui.add_space(4.0);
                                }
                                BwwBlock::Divider => {
                                    ui.separator();
                                }
                                BwwBlock::VisitorCounter(_) => {
                                    ui.add_space(4.0);
                                    Frame::NONE
                                        .fill(palette::TERMINAL_BG)
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(egui::Margin::symmetric(8, 4))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new(format!(
                                                    "Voce e o visitante n° {:05}",
                                                    visit_count
                                                ))
                                                .monospace()
                                                .color(palette::TERMINAL_FG),
                                            );
                                        });
                                }
                            }
                        }
                    }
                    PageContent::Html { title, blocks } => {
                        ui.label(
                            RichText::new(format!("[WEB 1994] {title}"))
                                .heading()
                                .strong()
                                .color(title_active),
                        );
                        ui.separator();
                        for b in blocks {
                            match b {
                                HtmlBlock::Heading(h) => {
                                    ui.add_space(4.0);
                                    ui.label(
                                        RichText::new(h).monospace().strong().color(title_active),
                                    );
                                }
                                HtmlBlock::Text(t) => {
                                    ui.label(RichText::new(t).monospace().color(text_dark));
                                }
                                HtmlBlock::Link { label, url } => {
                                    let resp = ui.add(
                                        egui::Label::new(
                                            RichText::new(format!("-> {label}"))
                                                .monospace()
                                                .underline()
                                                .color(Color32::from_rgb(0, 60, 190)),
                                        )
                                        .sense(Sense::click()),
                                    );
                                    if resp.hovered() {
                                        self.hovered_url = Some(url.clone());
                                    }
                                    if resp.clicked() {
                                        nav_target = Some(url.clone());
                                    }
                                }
                            }
                        }
                    }
                    PageContent::Error(err) => {
                        ui.label(
                            RichText::new("Erro de Navegacao")
                                .heading()
                                .color(Color32::from_rgb(176, 44, 40)),
                        );
                        ui.add_space(6.0);
                        ui.label(RichText::new(err).monospace().color(text_dark));
                    }
                }
            });

        // Aplica submissão de formulário bww
        if let Some((form_url, input, expected, success_msg, unlocked_url)) = submitted_form {
            kernel.emit(KernelEvent::BwwFormSubmitted {
                url: form_url,
                input: input.clone(),
            });
            if input.trim() == expected {
                self.form_feedback = Some((success_msg, true));
                if let Some(next) = unlocked_url {
                    nav_target = Some(next);
                }
            } else {
                self.form_feedback = Some(("Senha incorreta! Acesso negado.".to_string(), false));
            }
        }

        if let Some(item) = download_clicked {
            let already = item
                .unlocks_app
                .as_deref()
                .map(|id| kernel.installed_apps.is_installed(id))
                .unwrap_or(false);
            self.download_modal = Some(BrowserDownload {
                item,
                progress: 0.0,
                completed: false,
                installed_now: already,
            });
        }

        if let Some(target) = nav_target {
            self.navigate(&target, true, kernel);
        }

        // 5. Barra de Status Inferior
        ui.add_space(3.0);
        let footer = self
            .hovered_url
            .clone()
            .unwrap_or_else(|| self.status_text.clone());
        ui.label(RichText::new(footer).small().color(text_muted));

        // Modais retrô (download bww e bloqueio 403-BIG)
        self.show_download_modal(ui.ctx(), kernel);
        self.show_blocked_modal(ui.ctx());
    }

    fn show_download_modal(&mut self, ctx: &egui::Context, kernel: &mut BigKernel) {
        let Some(dl) = self.download_modal.as_ref() else {
            return;
        };

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        let size = Vec2::new(420.0, 178.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5).max(8.0),
            (screen.center().y - size.y * 0.5).max(8.0),
        );

        let mut close = false;
        let mut open_path: Option<String> = None;
        let mut play_bgame_path: Option<String> = None;
        let mut install_app_id: Option<String> = None;
        let mut open_app_after: Option<crate::kernel::process::AppKind> = None;

        Area::new(Id::new("bigobrowser_dl_modal"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                ui.allocate_rect(rect, Sense::hover());
                draw_bevel_rect(ui.painter(), rect, surface, true, true);

                let title_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                    Vec2::new(size.x - 8.0, 24.0),
                );
                draw_bevel_rect(ui.painter(), title_rect, title_active, true, false);
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("BigoBrowser Download — {}", dl.item.filename),
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let close_rect = Rect::from_min_size(
                    Pos2::new(title_rect.right() - 21.0, title_rect.top() + 3.0),
                    Vec2::new(18.0, 18.0),
                );
                let painter = ui.painter().clone();
                if retro_titlebar_button(&painter, ui, close_rect, "X").clicked() {
                    close = true;
                }

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, title_rect.bottom() + 12.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 40.0),
                );
                let mut body = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );

                let pct = (dl.progress * 100.0).round() as u32;
                let blocks = 22usize;
                let filled = ((dl.progress * blocks as f32).round() as usize).min(blocks);
                body.label(
                    RichText::new(format!("Salvando em: {}", dl.item.target_vfs_path))
                        .small()
                        .color(text_dark),
                );
                body.add_space(6.0);
                body.label(
                    RichText::new(format!(
                        "[{}{}] {:>3}%",
                        "█".repeat(filled),
                        "░".repeat(blocks - filled),
                        pct
                    ))
                    .monospace()
                    .color(title_active),
                );
                if dl.completed {
                    body.add_space(6.0);
                    let msg = if dl.installed_now {
                        "Aplicativo instalado! Disponivel em Programas -> Jogos e no Desktop."
                    } else {
                        "Download concluido com sucesso!"
                    };
                    body.label(RichText::new(msg).small().strong().color(text_dark));
                }

                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if retro_button(&mut btn_ui, "Fechar", Vec2::new(74.0, 24.0), false).clicked() {
                    close = true;
                }
                if dl.completed {
                    if let Some(ref app_id) = dl.item.unlocks_app {
                        if !dl.installed_now {
                            if retro_button(
                                &mut btn_ui,
                                "Executar Instalador Agora",
                                Vec2::new(196.0, 24.0),
                                true,
                            )
                            .clicked()
                            {
                                install_app_id = Some(app_id.clone());
                            }
                        } else if app_id == "big_snake"
                            && retro_button(
                                &mut btn_ui,
                                "Abrir BigSnake 97",
                                Vec2::new(146.0, 24.0),
                                false,
                            )
                            .clicked()
                        {
                            open_app_after = Some(crate::kernel::process::AppKind::Snake);
                            close = true;
                        }
                    } else if dl.item.filename.ends_with(".bgame") {
                        if retro_button(&mut btn_ui, "Jogar Agora", Vec2::new(112.0, 24.0), true)
                            .clicked()
                        {
                            play_bgame_path = Some(dl.item.target_vfs_path.clone());
                            close = true;
                        }
                    } else if retro_button(&mut btn_ui, "Abrir Arquivo", Vec2::new(112.0, 24.0), false)
                        .clicked()
                    {
                        open_path = Some(dl.item.target_vfs_path.clone());
                        close = true;
                    }
                }
            });

        if let Some(app_id) = install_app_id {
            kernel.install_app(&app_id);
            if let Some(dl) = self.download_modal.as_mut() {
                dl.installed_now = true;
            }
        }
        if let Some(kind) = open_app_after {
            kernel.dispatch(SystemCommand::OpenApp(kind));
        }
        if let Some(bgame) = play_bgame_path {
            kernel.dispatch(SystemCommand::RunBgame(bgame));
        }
        if let Some(p) = open_path {
            kernel.dispatch(SystemCommand::OpenFile(p));
        }
        if close {
            self.download_modal = None;
        }
    }

    fn show_blocked_modal(&mut self, ctx: &egui::Context) {
        let Some(url) = self.blocked_download_url.clone() else {
            return;
        };

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        let size = Vec2::new(430.0, 174.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5).max(8.0),
            (screen.center().y - size.y * 0.5).max(8.0),
        );

        let mut close = false;
        Area::new(Id::new("bigobrowser_403_modal"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                ui.allocate_rect(rect, Sense::hover());
                draw_bevel_rect(ui.painter(), rect, surface, true, true);

                let title_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                    Vec2::new(size.x - 8.0, 24.0),
                );
                draw_bevel_rect(
                    ui.painter(),
                    title_rect,
                    Color32::from_rgb(154, 40, 40),
                    true,
                    false,
                );
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    "Erro 403-BIG — Download Bloqueado",
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, title_rect.bottom() + 12.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 40.0),
                );
                let mut body = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                body.label(
                    RichText::new("Erro 403-BIG: O modem de 14.4k nao aguenta baixar a internet moderna. Fique nos arquivos autorizados da bww!")
                        .monospace()
                        .color(text_dark),
                );
                body.add_space(6.0);
                body.label(
                    RichText::new(format!("URL bloqueada: {url}"))
                        .small()
                        .color(SystemAppearance::color(app.text_muted)),
                );

                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if retro_button(&mut btn_ui, "Entendido", Vec2::new(92.0, 24.0), false).clicked() {
                    close = true;
                }
            });

        if close {
            self.blocked_download_url = None;
        }
    }
}

/// Throbber animado do BigoBrowser: um bigode retrô que pisca/balança enquanto carrega.
fn draw_mustache_throbber(
    painter: &egui::Painter,
    rect: Rect,
    loading: bool,
    time: f32,
    title_active: Color32,
    accent: Color32,
) {
    let bg = if loading && ((time * 6.0) as u64) % 2 == 0 {
        accent
    } else {
        title_active
    };
    draw_bevel_rect(painter, rect, bg, true, true);
    let dy = if loading { (time * 16.0).sin() * 2.0 } else { 0.0 };
    let bar = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.center().y + dy),
        Vec2::new(18.0, 5.0),
    );
    painter.rect_filled(bar, CornerRadius::ZERO, Color32::from_rgb(30, 22, 18));
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(bar.left() - 3.0, bar.top() + 2.0), Vec2::new(4.0, 4.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(30, 22, 18),
    );
    painter.rect_filled(
        Rect::from_min_size(Pos2::new(bar.right() - 1.0, bar.top() + 2.0), Vec2::new(4.0, 4.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(30, 22, 18),
    );
}

/// Executa requisição HTTP real em thread dedicada usando `ureq` (Rust puro)
/// e converte o HTML em blocos básicos estilo Mosaic/Lynx 1994.
fn fetch_http_page(url: &str) -> HttpFetchResult {
    let config = ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(10)))
        .build();
    let agent = ureq::Agent::new_with_config(config);

    let mut resp = match agent
        .get(url)
        .header("User-Agent", "BigoBrowser/1.0 (BigOS 1997; Mosaic-like)")
        .call()
    {
        Ok(r) => r,
        Err(e) => {
            return HttpFetchResult::Error {
                url: url.to_string(),
                message: e.to_string(),
            }
        }
    };

    let content_type = resp
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("text/html")
        .to_lowercase();

    if !content_type.contains("text/") && !content_type.contains("xhtml") {
        return HttpFetchResult::BlockedBinary {
            url: url.to_string(),
        };
    }

    match resp.body_mut().read_to_string() {
        Ok(html) => {
            let (title, blocks) = parse_html_to_blocks(&html, url);
            HttpFetchResult::Html {
                url: url.to_string(),
                title,
                blocks,
            }
        }
        Err(e) => HttpFetchResult::Error {
            url: url.to_string(),
            message: e.to_string(),
        },
    }
}

/// Conversor leve de HTML para blocos/links clicáveis estilo navegadores de 1994.
fn parse_html_to_blocks(html: &str, base_url: &str) -> (String, Vec<HtmlBlock>) {
    let title = extract_tag_text(html, "title").unwrap_or_else(|| base_url.to_string());
    let cleaned = strip_tag_block(&strip_tag_block(html, "script"), "style");

    let mut blocks = Vec::new();
    let bytes = cleaned.as_bytes();
    let mut i = 0usize;
    let mut text_buf = String::new();

    let flush_text = |buf: &mut String, out: &mut Vec<HtmlBlock>| {
        let collapsed: String = buf.split_whitespace().collect::<Vec<_>>().join(" ");
        buf.clear();
        let decoded = decode_entities(&collapsed);
        if !decoded.is_empty() {
            out.push(HtmlBlock::Text(decoded));
        }
    };

    while i < bytes.len() && blocks.len() < 120 {
        if bytes[i] == b'<' {
            if let Some(rel_end) = cleaned[i..].find('>') {
                let tag_raw = &cleaned[i + 1..i + rel_end];
                let tag_lower = tag_raw.trim().to_lowercase();

                if tag_lower.starts_with("h1") || tag_lower.starts_with("h2") || tag_lower.starts_with("h3") {
                    flush_text(&mut text_buf, &mut blocks);
                    let close_tag = format!("</{}", &tag_lower[..2]);
                    if let Some(close_rel) = cleaned[i + rel_end + 1..].to_lowercase().find(&close_tag) {
                        let inner = &cleaned[i + rel_end + 1..i + rel_end + 1 + close_rel];
                        let plain = decode_entities(&strip_all_tags(inner));
                        if !plain.trim().is_empty() {
                            blocks.push(HtmlBlock::Heading(plain.trim().to_string()));
                        }
                        i = i + rel_end + 1 + close_rel + close_tag.len() + 1;
                        continue;
                    }
                } else if tag_lower.starts_with("a ") || tag_lower == "a" {
                    flush_text(&mut text_buf, &mut blocks);
                    if let Some(href) = extract_href(tag_raw) {
                        if let Some(close_rel) = cleaned[i + rel_end + 1..].to_lowercase().find("</a>") {
                            let inner = &cleaned[i + rel_end + 1..i + rel_end + 1 + close_rel];
                            let label = decode_entities(&strip_all_tags(inner));
                            let resolved = resolve_url(base_url, &href);
                            if !label.trim().is_empty() {
                                blocks.push(HtmlBlock::Link {
                                    label: label.trim().to_string(),
                                    url: resolved,
                                });
                            }
                            i = i + rel_end + 1 + close_rel + 4;
                            continue;
                        }
                    }
                } else if tag_lower.starts_with("p")
                    || tag_lower.starts_with("/p")
                    || tag_lower.starts_with("br")
                    || tag_lower.starts_with("li")
                    || tag_lower.starts_with("div")
                {
                    flush_text(&mut text_buf, &mut blocks);
                }

                i += rel_end + 1;
                continue;
            }
        }
        if let Some(ch) = cleaned[i..].chars().next() {
            text_buf.push(ch);
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    flush_text(&mut text_buf, &mut blocks);

    (decode_entities(title.trim()), blocks)
}

fn extract_tag_text(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let open = format!("<{tag}");
    let close = format!("</{tag}>");
    let start = lower.find(&open)?;
    let after_open = html[start..].find('>')? + start + 1;
    let end = lower[after_open..].find(&close)? + after_open;
    Some(strip_all_tags(&html[after_open..end]))
}

fn strip_tag_block(html: &str, tag: &str) -> String {
    let mut out = html.to_string();
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}>");
    loop {
        let lower = out.to_lowercase();
        let Some(s) = lower.find(&open_pat) else {
            break;
        };
        let end = lower[s..]
            .find(&close_pat)
            .map(|e| s + e + close_pat.len())
            .unwrap_or(out.len());
        out.replace_range(s..end, " ");
    }
    out
}

fn strip_all_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                out.push(' ');
            }
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn extract_href(tag: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let pos = lower.find("href=")?;
    let rest = tag[pos + 5..].trim_start();
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped.find('"')?;
        Some(stripped[..end].to_string())
    } else if let Some(stripped) = rest.strip_prefix('\'') {
        let end = stripped.find('\'')?;
        Some(stripped[..end].to_string())
    } else {
        Some(rest.split_whitespace().next()?.to_string())
    }
}

fn resolve_url(base: &str, href: &str) -> String {
    let h = href.trim();
    if h.starts_with("http://") || h.starts_with("https://") || h.starts_with("bww://") {
        return h.to_string();
    }
    if let Some(stripped) = h.strip_prefix("//") {
        return format!("https://{stripped}");
    }
    // Extrai esquema + host da base
    if let Some(scheme_end) = base.find("://") {
        let after = &base[scheme_end + 3..];
        let host = after.split('/').next().unwrap_or(after);
        let origin = format!("{}://{host}", &base[..scheme_end]);
        if h.starts_with('/') {
            return format!("{origin}{h}");
        }
        return format!("{origin}/{h}");
    }
    h.to_string()
}

fn decode_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}
