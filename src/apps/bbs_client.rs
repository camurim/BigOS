use egui::{
    Align2, Area, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::kernel::apps_registry::{BbsCategory, DownloadableItem};
use crate::kernel::config::SystemAppearance;
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::process::{AppKind, WindowId};
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button, retro_titlebar_button};

const ANSI_BG: Color32 = Color32::from_rgb(8, 16, 36);
const ANSI_CYAN: Color32 = Color32::from_rgb(85, 255, 255);
const ANSI_YELLOW: Color32 = Color32::from_rgb(255, 255, 85);
const ANSI_GREEN: Color32 = Color32::from_rgb(85, 255, 85);
const ANSI_WHITE: Color32 = Color32::from_rgb(236, 240, 246);
const ANSI_MUTED: Color32 = Color32::from_rgb(124, 152, 186);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BbsScreen {
    Dialing,
    MainMenu,
    MessageBoard,
    Filebase,
}

/// Estado da transferência ZMODEM/XMODEM em andamento ou concluída.
struct ZmodemTransfer {
    item: DownloadableItem,
    progress: f32,
    cps: u32,
    completed: bool,
    installed_now: bool,
}

/// Estado do cliente ANSI BBBS (Bigode Bulletin Board System).
pub struct BbsClientState {
    screen: BbsScreen,
    dial_elapsed: f32,
    connected_emitted: bool,
    selected_category: BbsCategory,
    prompt_input: String,
    feedback: String,
    transfer: Option<ZmodemTransfer>,
}

impl Default for BbsClientState {
    fn default() -> Self {
        Self {
            screen: BbsScreen::Dialing,
            dial_elapsed: 0.0,
            connected_emitted: false,
            selected_category: BbsCategory::InternetAndNetwork,
            prompt_input: String::new(),
            feedback: "Digite [M], [F], [G] ou use os botoes acima.".to_string(),
            transfer: None,
        }
    }
}

impl BbsClientState {
    fn finish_dialing(&mut self, kernel: &mut BigKernel) {
        self.screen = BbsScreen::MainMenu;
        if !self.connected_emitted {
            self.connected_emitted = true;
            kernel.emit(KernelEvent::BbsConnected);
        }
    }

    pub fn show(&mut self, ui: &mut Ui, window_id: WindowId, kernel: &mut BigKernel) {
        let dt = ui.input(|i| i.stable_dt.clamp(0.016, 0.1));

        // Atualiza timer de discagem
        if self.screen == BbsScreen::Dialing {
            self.dial_elapsed += dt;
            ui.ctx().request_repaint();
            if self.dial_elapsed >= 2.2 {
                self.finish_dialing(kernel);
            }
        }

        // Atualiza transferência ZMODEM se em andamento
        if let Some(tx) = self.transfer.as_mut() {
            if !tx.completed {
                let duration = (tx.item.size_kb as f32 / 140.0).clamp(1.2, 2.8);
                tx.progress = (tx.progress + dt / duration).min(1.0);
                tx.cps = 1480 + ((tx.progress * 320.0) as u32 % 240);
                ui.ctx().request_repaint();

                if tx.progress >= 1.0 {
                    tx.completed = true;
                    let _ = kernel.write_vfs_file(&tx.item.target_vfs_path, &tx.item.payload_content);
                    kernel.emit(KernelEvent::FileDownloaded {
                        source: "BBBS".to_string(),
                        filename: tx.item.filename.clone(),
                        vfs_path: tx.item.target_vfs_path.clone(),
                    });
                    self.feedback = format!(
                        "Download ZMODEM concluido: {} salvo em {}",
                        tx.item.filename, tx.item.target_vfs_path
                    );
                }
            }
        }

        // Barra superior de navegação rápida retrô
        ui.horizontal_wrapped(|ui| {
            if self.screen == BbsScreen::Dialing {
                if retro_button(ui, "Pular / Conectar Agora", Vec2::new(168.0, 22.0), false)
                    .clicked()
                {
                    self.finish_dialing(kernel);
                }
            } else {
                if retro_button(
                    ui,
                    "[M] Mural",
                    Vec2::new(86.0, 22.0),
                    self.screen == BbsScreen::MessageBoard,
                )
                .clicked()
                {
                    self.screen = BbsScreen::MessageBoard;
                }
                if retro_button(
                    ui,
                    "[F] Arquivos",
                    Vec2::new(104.0, 22.0),
                    self.screen == BbsScreen::Filebase,
                )
                .clicked()
                {
                    self.screen = BbsScreen::Filebase;
                }
                if retro_button(
                    ui,
                    "Menu Principal",
                    Vec2::new(112.0, 22.0),
                    self.screen == BbsScreen::MainMenu,
                )
                .clicked()
                {
                    self.screen = BbsScreen::MainMenu;
                }
                if retro_button(ui, "[G] Logoff", Vec2::new(92.0, 22.0), false).clicked() {
                    kernel.dispatch(SystemCommand::CloseWindow(window_id));
                }
            }
        });

        ui.add_space(4.0);

        // Tela ANSI principal
        let avail = ui.available_size();
        let screen_h = (avail.y - 32.0).max(120.0);
        let (screen_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, screen_h), Sense::hover());
        draw_bevel_rect(ui.painter(), screen_rect, ANSI_BG, false, true);

        let inner = screen_rect.shrink(8.0);
        let mut ansi_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        ansi_ui.set_clip_rect(inner);

        ScrollArea::vertical()
            .id_salt("bbbs_ansi_scroll")
            .auto_shrink([false, false])
            .show(&mut ansi_ui, |ui| match self.screen {
                BbsScreen::Dialing => self.render_dialing(ui),
                BbsScreen::MainMenu => self.render_main_menu(ui, kernel),
                BbsScreen::MessageBoard => self.render_message_board(ui),
                BbsScreen::Filebase => self.render_filebase(ui, kernel),
            });

        ui.add_space(4.0);

        // Prompt inferior de navegação por letras/números
        let mut submit = false;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("BBBS>")
                    .monospace()
                    .strong()
                    .color(SystemAppearance::color(
                        active_appearance(ui.ctx()).title_active,
                    )),
            );
            let input_w = (ui.available_width() - 72.0).max(80.0);
            let resp = Frame::NONE
                .fill(ANSI_BG)
                .corner_radius(CornerRadius::ZERO)
                .stroke(Stroke::new(
                    1.0_f32,
                    SystemAppearance::color(active_appearance(ui.ctx()).bevel_shadow),
                ))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(input_w, 22.0),
                        TextEdit::singleline(&mut self.prompt_input)
                            .text_color(ANSI_GREEN)
                            .hint_text("Digite M, F, 1..3 ou G...")
                            .frame(false)
                            .font(egui::TextStyle::Monospace),
                    )
                })
                .inner;

            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
                resp.request_focus();
            }
            if retro_button(ui, "Enviar", Vec2::new(60.0, 22.0), false).clicked() {
                submit = true;
            }
        });

        if submit {
            let cmd = self.prompt_input.trim().to_uppercase();
            self.prompt_input.clear();
            self.handle_prompt_command(&cmd, window_id, kernel);
        }

        // Modal ZMODEM/XMODEM sobreposta quando houver download ativo
        self.show_zmodem_modal(ui.ctx(), kernel);
    }

    fn handle_prompt_command(&mut self, cmd: &str, window_id: WindowId, kernel: &mut BigKernel) {
        if self.screen == BbsScreen::Dialing {
            self.finish_dialing(kernel);
            return;
        }
        match cmd {
            "M" => {
                self.screen = BbsScreen::MessageBoard;
                self.feedback = "Mural de Mensagens carregado.".to_string();
            }
            "F" => {
                self.screen = BbsScreen::Filebase;
                self.feedback = "Area de Arquivos (Filebase) aberta.".to_string();
            }
            "G" | "LOGOFF" | "QUIT" | "EXIT" => {
                kernel.dispatch(SystemCommand::CloseWindow(window_id));
            }
            "1" if self.screen == BbsScreen::Filebase => {
                self.selected_category = BbsCategory::Utilities;
            }
            "2" if self.screen == BbsScreen::Filebase => {
                self.selected_category = BbsCategory::InternetAndNetwork;
            }
            "3" if self.screen == BbsScreen::Filebase => {
                self.selected_category = BbsCategory::ConfidentialDocs;
            }
            "V" | "MENU" => {
                self.screen = BbsScreen::MainMenu;
            }
            "" => {}
            other => {
                self.feedback = format!("Opcao desconhecida '{other}'. Use M, F, V ou G.");
            }
        }
    }

    fn render_dialing(&self, ui: &mut Ui) {
        ui.label(
            RichText::new("╔══════════════════════════════════════════════════════════╗")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.label(
            RichText::new("║      USROBOTICS SPORTSTER 14400 — DISCAGEM MODEM         ║")
                .monospace()
                .color(ANSI_YELLOW),
        );
        ui.label(
            RichText::new("╚══════════════════════════════════════════════════════════╝")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.add_space(10.0);

        let steps = [
            (0.0, "ATZ", ANSI_WHITE),
            (0.3, "OK", ANSI_GREEN),
            (0.6, "ATDT 555-BIGODE", ANSI_YELLOW),
            (1.1, "RINGING... (BEEP-BOOP-KSHHHHHH-SKREEEEE)", ANSI_CYAN),
            (1.6, "CONNECT 14400 BPS / ARQ / V.32BIS", ANSI_GREEN),
            (1.9, "Autenticando terminal ANSI-BBS...", ANSI_WHITE),
        ];

        for (t, line, col) in steps {
            if self.dial_elapsed >= t {
                ui.label(RichText::new(line).monospace().color(col));
            }
        }
    }

    fn render_main_menu(&self, ui: &mut Ui, kernel: &BigKernel) {
        let banner = [
            "╔══════════════════════════════════════════════════════════════╗",
            "║  BBBS — BIGODE BULLETIN BOARD SYSTEM  (Node #01 // 14400bps) ║",
            "╠══════════════════════════════════════════════════════════════╣",
            "║  SysOp: Bigode | Horario: 24h | Chamadores hoje: 1997        ║",
            "╚══════════════════════════════════════════════════════════════╝",
        ];
        for (i, line) in banner.iter().enumerate() {
            let col = if i == 1 { ANSI_YELLOW } else { ANSI_CYAN };
            ui.label(RichText::new(*line).monospace().color(col));
        }

        ui.add_space(10.0);
        ui.label(
            RichText::new("  MENU PRINCIPAL DA BBBS:")
                .monospace()
                .strong()
                .color(ANSI_GREEN),
        );
        ui.add_space(4.0);
        ui.label(
            RichText::new("    [M]  Mural de Mensagens (SysOp & Usuarios)")
                .monospace()
                .color(ANSI_WHITE),
        );
        ui.label(
            RichText::new("    [F]  Area de Arquivos (Filebase — Downloads ZMODEM)")
                .monospace()
                .color(ANSI_WHITE),
        );
        ui.label(
            RichText::new("    [G]  Desconectar (Logoff)")
                .monospace()
                .color(ANSI_WHITE),
        );

        ui.add_space(12.0);
        let browser_status = if kernel.installed_apps.is_installed("bigobrowser") {
            "BigoBrowser v1.0: [INSTALADO] — disponivel no Desktop e Menu Iniciar!"
        } else {
            "DESTAQUE DA SEMANA: Baixe o BigoBrowser v1.0 em [F] -> Internet & Rede!"
        };
        ui.label(RichText::new(browser_status).monospace().color(ANSI_YELLOW));
        ui.add_space(6.0);
        ui.label(RichText::new(&self.feedback).monospace().color(ANSI_MUTED));
    }

    fn render_message_board(&self, ui: &mut Ui) {
        ui.label(
            RichText::new("╔══════════════════════════════════════════════════════════════╗")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.label(
            RichText::new("║          MURAL DE MENSAGENS — SYSOP & USUARIOS               ║")
                .monospace()
                .color(ANSI_YELLOW),
        );
        ui.label(
            RichText::new("╚══════════════════════════════════════════════════════════════╝")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.add_space(6.0);

        let posts = [
            (
                "#101 | SysOp Bigode | 13/10/1997",
                "BEM-VINDOS A BBBS! Acabamos de subir o BigoBrowser v1.0 na secao\n\
                 'Internet & Rede' da Filebase. Baixem via ZMODEM para explorar\n\
                 a novissima bww (Bigode Wide Web)!",
            ),
            (
                "#102 | Estagiario_97 | 14/10/1997",
                "Alguem sabe como deixar o assistente Big menos rabugento?\n\
                 Eu digitei 3 comandos errados no bigsh e ele quase formatou meu orgulho.",
            ),
            (
                "#103 | Operador_Zero | 14/10/1997",
                "Subi um arquivo na categoria 'Documentos Confidenciais'.\n\
                 Nao deixem o RH saber. A verdade esta entre /sys/bigos.conf e o BigMail.",
            ),
        ];

        for (header, body) in posts {
            ui.label(RichText::new(header).monospace().strong().color(ANSI_GREEN));
            ui.label(RichText::new(body).monospace().color(ANSI_WHITE));
            ui.label(
                RichText::new("--------------------------------------------------------------")
                    .monospace()
                    .color(ANSI_MUTED),
            );
        }
    }

    fn render_filebase(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        ui.label(
            RichText::new("╔══════════════════════════════════════════════════════════════╗")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.label(
            RichText::new("║              AREA DE ARQUIVOS (FILEBASE ZMODEM)              ║")
                .monospace()
                .color(ANSI_YELLOW),
        );
        ui.label(
            RichText::new("╚══════════════════════════════════════════════════════════════╝")
                .monospace()
                .color(ANSI_CYAN),
        );
        ui.add_space(6.0);

        // Categorias
        ui.horizontal_wrapped(|ui| {
            for (idx, &cat) in BbsCategory::ALL.iter().enumerate() {
                let label = format!("[{}] {}", idx + 1, cat.label());
                if retro_button(ui, &label, Vec2::new(0.0, 20.0), self.selected_category == cat)
                    .clicked()
                {
                    self.selected_category = cat;
                }
            }
        });

        ui.add_space(8.0);

        let files: Vec<DownloadableItem> = kernel
            .bbs_repo
            .files_in_category(self.selected_category)
            .into_iter()
            .cloned()
            .collect();

        if files.is_empty() {
            ui.label(
                RichText::new("  (Nenhum arquivo nesta categoria)")
                    .monospace()
                    .color(ANSI_MUTED),
            );
            return;
        }

        for item in files {
            let is_browser = item.unlocks_app.as_deref() == Some("bigobrowser");
            let already_installed = item
                .unlocks_app
                .as_deref()
                .map(|id| kernel.installed_apps.is_installed(id))
                .unwrap_or(false);

            let title_col = if is_browser { ANSI_YELLOW } else { ANSI_GREEN };
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!("► {} ({} KB)", item.filename, item.size_kb))
                        .monospace()
                        .strong()
                        .color(title_col),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let btn_label = if already_installed {
                        "Rebaixar"
                    } else {
                        "Baixar (ZMODEM)"
                    };
                    if retro_button(ui, btn_label, Vec2::new(124.0, 20.0), false).clicked() {
                        self.transfer = Some(ZmodemTransfer {
                            item: item.clone(),
                            progress: 0.0,
                            cps: 1520,
                            completed: false,
                            installed_now: already_installed,
                        });
                    }
                    if already_installed {
                        ui.label(
                            RichText::new("[INSTALADO]")
                                .monospace()
                                .small()
                                .color(ANSI_CYAN),
                        );
                    }
                });
            });
            ui.label(
                RichText::new(format!("    {}", item.description))
                    .monospace()
                    .color(ANSI_WHITE),
            );
            ui.label(
                RichText::new("──────────────────────────────────────────────────────────────")
                    .monospace()
                    .color(ANSI_MUTED),
            );
        }
    }

    fn show_zmodem_modal(&mut self, ctx: &egui::Context, kernel: &mut BigKernel) {
        let Some(tx) = self.transfer.as_mut() else {
            return;
        };

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        // Backdrop leve
        Area::new(Id::new("bbbs_zmodem_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(6, 10, 18, 130),
                );
            });

        let size = Vec2::new(450.0, 215.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5).max(8.0),
            (screen.center().y - size.y * 0.5).max(8.0),
        );

        let mut close = false;
        let mut install_app_id: Option<String> = None;
        let mut open_app_after: Option<AppKind> = None;
        let mut play_bgame_path: Option<String> = None;

        Area::new(Id::new("bbbs_zmodem_modal"))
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
                    format!("ZMODEM Transfer — {}", tx.item.filename),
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
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 42.0),
                );
                let mut body = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );

                let pct = (tx.progress * 100.0).round() as u32;
                let done_kb = (tx.item.size_kb as f32 * tx.progress).round() as u32;
                let blocks = 24usize;
                let filled = ((tx.progress * blocks as f32).round() as usize).min(blocks);
                let bar_str = format!(
                    "[{}{}] {:>3}%",
                    "█".repeat(filled),
                    "░".repeat(blocks - filled),
                    pct
                );

                body.label(
                    RichText::new(format!("Destino VFS: {}", tx.item.target_vfs_path))
                        .small()
                        .color(text_dark),
                );
                body.add_space(6.0);

                let (bar_rect, _) =
                    body.allocate_exact_size(Vec2::new(body.available_width(), 26.0), Sense::hover());
                draw_bevel_rect(body.painter(), bar_rect, ANSI_BG, false, true);
                body.painter().text(
                    bar_rect.center(),
                    Align2::CENTER_CENTER,
                    bar_str,
                    FontId::new(12.5, FontFamily::Monospace),
                    if tx.completed { ANSI_GREEN } else { ANSI_CYAN },
                );

                body.add_space(6.0);
                body.label(
                    RichText::new(format!(
                        "Transferido: {done_kb} KB / {} KB  |  Taxa: {} CPS (14400 bps)",
                        tx.item.size_kb, tx.cps
                    ))
                    .small()
                    .color(text_dark),
                );

                if tx.completed {
                    body.add_space(6.0);
                    let done_msg = if tx.installed_now {
                        "Aplicativo instalado! Atalho adicionado ao Desktop e Menu Iniciar."
                    } else {
                        "Arquivo salvo com sucesso em /home/usuario/downloads/."
                    };
                    body.label(
                        RichText::new(done_msg)
                            .small()
                            .strong()
                            .color(title_active),
                    );
                }

                // Botões na base
                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 14.0, rect.bottom() - 36.0),
                    Pos2::new(rect.right() - 14.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );

                if retro_button(&mut btn_ui, "Fechar", Vec2::new(76.0, 24.0), false).clicked() {
                    close = true;
                }

                if tx.completed {
                    if let Some(ref app_id) = tx.item.unlocks_app {
                        if !tx.installed_now {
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
                        } else if app_id == "bigobrowser"
                            && retro_button(
                                &mut btn_ui,
                                "Abrir BigoBrowser 1.0",
                                Vec2::new(168.0, 24.0),
                                false,
                            )
                            .clicked()
                        {
                            open_app_after = Some(AppKind::BigoBrowser);
                            close = true;
                        } else if app_id == "big_mines"
                            && retro_button(
                                &mut btn_ui,
                                "Abrir Campo Minado",
                                Vec2::new(158.0, 24.0),
                                false,
                            )
                            .clicked()
                        {
                            open_app_after = Some(AppKind::Minesweeper);
                            close = true;
                        }
                    } else if tx.item.filename.ends_with(".bgame")
                        && retro_button(&mut btn_ui, "Jogar Agora", Vec2::new(112.0, 24.0), true)
                            .clicked()
                    {
                        play_bgame_path = Some(tx.item.target_vfs_path.clone());
                        close = true;
                    }
                }
            });

        if let Some(app_id) = install_app_id {
            kernel.install_app(&app_id);
            if let Some(tx) = self.transfer.as_mut() {
                tx.installed_now = true;
            }
        }
        if let Some(kind) = open_app_after {
            kernel.dispatch(SystemCommand::OpenApp(kind));
        }
        if let Some(bgame) = play_bgame_path {
            kernel.dispatch(SystemCommand::RunBgame(bgame));
        }
        if close {
            self.transfer = None;
        }
    }
}
