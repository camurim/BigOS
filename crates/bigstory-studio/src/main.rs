use std::fs;
use std::path::Path;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::thread;
use std::time::Duration;

use bigstory_core::{
    default_gemini_model, validate_lua_syntax_with_manifest, BigOsManifest, CritiqueSeverity,
    GeminiClient, GeminiConfig, NarrativeCritique, StoryGenerationResult,
};
use egui::{
    Align2, Area, CentralPanel, Color32, ComboBox, Context, CornerRadius, FontFamily, FontId,
    Frame, Id, Key, Order, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit,
    TopBottomPanel, Ui, Vec2,
};

const SURFACE: Color32 = Color32::from_rgb(198, 204, 210);
const SURFACE_LIGHT: Color32 = Color32::from_rgb(228, 232, 236);
const SURFACE_DARK: Color32 = Color32::from_rgb(164, 172, 180);
const BEVEL_LIGHT: Color32 = Color32::from_rgb(244, 246, 248);
const BEVEL_SHADOW: Color32 = Color32::from_rgb(94, 102, 112);
const TITLE_BLUE: Color32 = Color32::from_rgb(28, 66, 128);
const TEXT_DARK: Color32 = Color32::from_rgb(18, 24, 30);

const GEMINI_MODELS: &[&str] = &["gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash"];

const EXAMPLE_STORY: &str = "\
Cena: Invasao do Canal 09 (Exemplo com Inconsistencia Proposital)

1. Quando o jogador ler o e-mail 'op_zero_01' no BigMail, o Operador Zero
   envia 3 segundos depois um novo e-mail com um anexo chamado 'pacote_oculto.dat'.
2. Assim que o jogador extrair esse anexo para o VFS, um virus chamado
   'WORM.CANAL09.TESTE' infecta '/home/usuario/downloads/pacote_oculto.dat'
   e o Big reclama irritado pedindo para passar o BigDefender 97.
3. Logo em seguida, o chefe faz uma ligacao de video no BigSkype cobrando
   o relatorio trimestral.
4. Quando o jogador curar o arquivo no BigDefender 97, o sistema libera um
   desafio no BigDev Studio e grava '/home/usuario/downloads/recompensa.txt'.
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileModalMode {
    OpenStory,
    LoadManifest,
    SaveLua,
}

struct FileModalState {
    mode: FileModalMode,
    path_input: String,
    feedback: Option<String>,
}

struct BigStoryStudioApp {
    manifest: BigOsManifest,
    manifest_source: String,
    api_key: String,
    selected_model: String,
    story_text: String,
    lua_code: String,
    suggested_filename: String,
    summary: String,
    critiques: Vec<NarrativeCritique>,
    lua_validation: Result<(), String>,
    status_line: String,
    pending_rx: Option<Receiver<Result<StoryGenerationResult, String>>>,
    file_modal: Option<FileModalState>,
}

impl BigStoryStudioApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        apply_retro_style(&cc.egui_ctx);

        let manifest = BigOsManifest::load_from_file_or_default(None)
            .unwrap_or_else(|_| BigOsManifest::embedded_default());
        let manifest_source = if Path::new("bigos_manifest.json").is_file() {
            "bigos_manifest.json".to_string()
        } else {
            format!("Embutido (v{})", manifest.version)
        };

        let (api_key, selected_model) = match GeminiConfig::resolve(None) {
            Ok(cfg) => (cfg.api_key, cfg.model),
            Err(_) => (String::new(), default_gemini_model()),
        };

        let initial_lua = "\
-- BigStory Studio — Mod Lua para o BigOS\n\
-- Escreva seu roteiro no painel esquerdo e pressione Ctrl+Enter para gerar.\n\
bigos.on_event(\"SystemBooted\", function(data)\n\
    bigos.log(\"[MOD] Novo capitulo carregado!\")\n\
end)\n"
            .to_string();
        let lua_validation = validate_lua_syntax_with_manifest(&initial_lua, &manifest);

        Self {
            manifest,
            manifest_source,
            api_key,
            selected_model,
            story_text: String::new(),
            lua_code: initial_lua,
            suggested_filename: "novo_capitulo.lua".to_string(),
            summary: String::new(),
            critiques: Vec::new(),
            lua_validation,
            status_line: "Pronto. Carregue um roteiro ou clique em 'Carregar Exemplo'.".to_string(),
            pending_rx: None,
            file_modal: None,
        }
    }

    fn revalidate_lua(&mut self) {
        self.lua_validation = validate_lua_syntax_with_manifest(&self.lua_code, &self.manifest);
    }

    fn save_api_config(&mut self) {
        let cfg = GeminiConfig::new(self.api_key.trim()).with_model(self.selected_model.clone());
        match serde_json::to_string_pretty(&cfg) {
            Ok(json) => match fs::write("bigstory.json", json) {
                Ok(()) => {
                    self.status_line =
                        "Configuracao salva em 'bigstory.json' (modelo e API Key).".to_string();
                }
                Err(e) => {
                    self.status_line = format!("Falha ao salvar bigstory.json: {e}");
                }
            },
            Err(e) => {
                self.status_line = format!("Erro serializando configuracao: {e}");
            }
        }
    }

    fn start_generation(&mut self) {
        if self.pending_rx.is_some() {
            return;
        }
        if self.story_text.trim().is_empty() {
            self.status_line = "Escreva ou carregue um roteiro antes de gerar.".to_string();
            return;
        }
        let key = self.api_key.trim().to_string();
        if key.is_empty() {
            self.status_line =
                "Informe sua GEMINI_API_KEY na barra superior antes de gerar.".to_string();
            return;
        }

        let cfg = GeminiConfig::new(key).with_model(self.selected_model.clone());
        let client = GeminiClient::new(cfg);
        let story = self.story_text.clone();
        let manifest = self.manifest.clone();

        let (tx, rx) = mpsc::channel();
        self.pending_rx = Some(rx);
        self.status_line = format!(
            "Consultando Gemini ({}) com o contrato do BigOS...",
            self.selected_model
        );

        thread::spawn(move || {
            let res = client.generate_story_mod(&story, &manifest);
            let _ = tx.send(res);
        });
    }

    fn poll_generation(&mut self, ctx: &Context) {
        let Some(rx) = self.pending_rx.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(80));

        match rx.try_recv() {
            Ok(Ok(result)) => {
                self.pending_rx = None;
                self.summary = result.summary;
                self.critiques = result.critiques;
                self.lua_code = result.lua_code;
                if !result.suggested_filename.trim().is_empty() {
                    self.suggested_filename = result.suggested_filename;
                }
                self.revalidate_lua();
                let err_count = self
                    .critiques
                    .iter()
                    .filter(|c| c.severity == CritiqueSeverity::Erro)
                    .count();
                self.status_line = format!(
                    "Geracao concluida: {} critica(s) ({err_count} erro(s)).",
                    self.critiques.len()
                );
            }
            Ok(Err(err)) => {
                self.pending_rx = None;
                self.status_line = format!("Erro na API Gemini: {err}");
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.pending_rx = None;
                self.status_line = "Thread de geracao encerrada inesperadamente.".to_string();
            }
        }
    }

    fn apply_critique_suggestion(&mut self, idx: usize) {
        let Some(critique) = self.critiques.get(idx).cloned() else {
            return;
        };
        if !critique.excerpt.is_empty() && self.story_text.contains(&critique.excerpt) {
            self.story_text = self
                .story_text
                .replacen(&critique.excerpt, &critique.suggestion, 1);
            self.status_line = format!(
                "Sugestao #{} aplicada no roteiro! Pressione Ctrl+Enter para regerar.",
                idx + 1
            );
        } else {
            if !self.story_text.ends_with('\n') {
                self.story_text.push('\n');
            }
            self.story_text
                .push_str(&format!("\n[Ajuste sugerido]: {}\n", critique.suggestion));
            self.status_line = format!(
                "Trecho original ja alterado; sugestao #{} anexada ao final do roteiro.",
                idx + 1
            );
        }
    }

    fn show_file_modal(&mut self, ctx: &Context) {
        let Some(mut modal) = self.file_modal.take() else {
            return;
        };

        let screen = ctx.screen_rect();
        let mut keep_open = true;

        Area::new(Id::new("bigstory_file_modal_backdrop"))
            .order(Order::Tooltip)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(10, 14, 20, 140),
                );
            });

        let modal_w = 480.0;
        let modal_h = 168.0;
        let modal_pos = Pos2::new(
            (screen.center().x - modal_w * 0.5).max(12.0),
            (screen.center().y - modal_h * 0.5).max(12.0),
        );
        let modal_rect = Rect::from_min_size(modal_pos, Vec2::new(modal_w, modal_h));

        let (title, action_label) = match modal.mode {
            FileModalMode::OpenStory => ("Abrir Roteiro (.txt / .md)", "Abrir"),
            FileModalMode::LoadManifest => ("Carregar Manifesto JSON", "Carregar"),
            FileModalMode::SaveLua => ("Salvar Mod Lua em /mods/", "Salvar"),
        };

        Area::new(Id::new("bigstory_file_modal"))
            .order(Order::Tooltip)
            .fixed_pos(modal_pos)
            .show(ctx, |ui| {
                ui.allocate_rect(modal_rect, Sense::hover());
                draw_bevel_rect(ui.painter(), modal_rect, SURFACE, true, true);

                let hdr = Rect::from_min_size(
                    Pos2::new(modal_rect.left() + 3.0, modal_rect.top() + 3.0),
                    Vec2::new(modal_w - 6.0, 22.0),
                );
                draw_bevel_rect(ui.painter(), hdr, TITLE_BLUE, true, false);
                ui.painter().text(
                    Pos2::new(hdr.left() + 8.0, hdr.center().y),
                    Align2::LEFT_CENTER,
                    title,
                    FontId::new(11.5, FontFamily::Monospace),
                    Color32::WHITE,
                );

                let body = Rect::from_min_max(
                    Pos2::new(modal_rect.left() + 12.0, hdr.bottom() + 10.0),
                    Pos2::new(modal_rect.right() - 12.0, modal_rect.bottom() - 10.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body), |ui| {
                    ui.label(
                        RichText::new("Caminho do arquivo:")
                            .monospace()
                            .size(11.0)
                            .color(TEXT_DARK),
                    );
                    ui.add_space(4.0);
                    let enter_pressed = ui
                        .add(
                            TextEdit::singleline(&mut modal.path_input)
                                .font(FontId::new(12.0, FontFamily::Monospace))
                                .desired_width(f32::INFINITY),
                        )
                        .lost_focus()
                        && ui.input(|i| i.key_pressed(Key::Enter));

                    if let Some(fb) = &modal.feedback {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(fb)
                                .monospace()
                                .size(10.0)
                                .color(Color32::from_rgb(176, 26, 26)),
                        );
                    }

                    ui.add_space(14.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if retro_button(ui, "Cancelar", Vec2::new(86.0, 24.0), false).clicked()
                            || ui.input(|i| i.key_pressed(Key::Escape))
                        {
                            keep_open = false;
                        }
                        if retro_button(ui, action_label, Vec2::new(96.0, 24.0), false).clicked()
                            || enter_pressed
                        {
                            let path_str = modal.path_input.trim().to_string();
                            match modal.mode {
                                FileModalMode::OpenStory => match fs::read_to_string(&path_str) {
                                    Ok(content) => {
                                        self.story_text = content;
                                        self.status_line =
                                            format!("Roteiro carregado de '{path_str}'.");
                                        keep_open = false;
                                    }
                                    Err(e) => {
                                        modal.feedback = Some(format!("Erro ao abrir: {e}"));
                                    }
                                },
                                FileModalMode::LoadManifest => {
                                    match BigOsManifest::load_from_file(Path::new(&path_str)) {
                                        Ok(m) => {
                                            self.manifest = m;
                                            self.manifest_source = path_str.clone();
                                            self.revalidate_lua();
                                            self.status_line = format!(
                                                "Manifesto carregado de '{path_str}' ({} apps, {} eventos).",
                                                self.manifest.apps.len(),
                                                self.manifest.events.len()
                                            );
                                            keep_open = false;
                                        }
                                        Err(e) => {
                                            modal.feedback = Some(e);
                                        }
                                    }
                                }
                                FileModalMode::SaveLua => {
                                    let p = Path::new(&path_str);
                                    if let Some(parent) = p.parent() {
                                        if !parent.as_os_str().is_empty() {
                                            let _ = fs::create_dir_all(parent);
                                        }
                                    }
                                    match fs::write(p, &self.lua_code) {
                                        Ok(()) => {
                                            self.status_line =
                                                format!("Mod Lua salvo em '{path_str}'!");
                                            keep_open = false;
                                        }
                                        Err(e) => {
                                            modal.feedback = Some(format!("Erro ao salvar: {e}"));
                                        }
                                    }
                                }
                            }
                        }
                    });
                });
            });

        if keep_open {
            self.file_modal = Some(modal);
        }
    }
}

impl eframe::App for BigStoryStudioApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.poll_generation(ctx);

        // Atalho global Ctrl+Enter para gerar script Lua
        if self.file_modal.is_none()
            && ctx.input(|i| i.modifiers.ctrl && i.key_pressed(Key::Enter))
        {
            self.start_generation();
        }

        // === BARRA SUPERIOR (TOOLBAR) ===
        TopBottomPanel::top("bigstory_toolbar")
            .frame(Frame::NONE.fill(SURFACE).inner_margin(6.0))
            .show(ctx, |ui| {
                // Linha 1: Ações principais + status Lua
                ui.horizontal_wrapped(|ui| {
                    if retro_button(ui, "Abrir Roteiro", Vec2::new(110.0, 24.0), false).clicked() {
                        self.file_modal = Some(FileModalState {
                            mode: FileModalMode::OpenStory,
                            path_input: "roteiro.txt".to_string(),
                            feedback: None,
                        });
                    }
                    if retro_button(ui, "Manifesto JSON", Vec2::new(118.0, 24.0), false).clicked()
                    {
                        self.file_modal = Some(FileModalState {
                            mode: FileModalMode::LoadManifest,
                            path_input: "bigos_manifest.json".to_string(),
                            feedback: None,
                        });
                    }

                    let busy = self.pending_rx.is_some();
                    let gen_label = if busy {
                        "Gerando..."
                    } else {
                        "Gerar Lua (Ctrl+Enter)"
                    };
                    if ui
                        .add_enabled_ui(!busy, |ui| {
                            retro_button(ui, gen_label, Vec2::new(172.0, 24.0), busy)
                        })
                        .inner
                        .clicked()
                    {
                        self.start_generation();
                    }

                    if retro_button(ui, "Validar Offline", Vec2::new(116.0, 24.0), false).clicked()
                    {
                        self.revalidate_lua();
                        self.status_line = match &self.lua_validation {
                            Ok(()) => "Validacao offline concluida: sintaxe Lua 5.4 e contrato bigos.* validos!".to_string(),
                            Err(e) => e.clone(),
                        };
                    }

                    if retro_button(ui, "Salvar em /mods/", Vec2::new(132.0, 24.0), false).clicked()
                    {
                        let fname = if self.suggested_filename.ends_with(".lua") {
                            self.suggested_filename.clone()
                        } else {
                            format!("{}.lua", self.suggested_filename)
                        };
                        self.file_modal = Some(FileModalState {
                            mode: FileModalMode::SaveLua,
                            path_input: format!("mods/{fname}"),
                            feedback: None,
                        });
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (badge_bg, badge_fg, badge_text) = match &self.lua_validation {
                            Ok(()) => (
                                Color32::from_rgb(20, 118, 50),
                                Color32::WHITE,
                                "[OK] Sintaxe Lua Valida".to_string(),
                            ),
                            Err(e) => {
                                let short: String = e.chars().take(40).collect();
                                (
                                    Color32::from_rgb(176, 32, 32),
                                    Color32::from_rgb(255, 240, 180),
                                    format!("[ERRO] {short}"),
                                )
                            }
                        };
                        let (b_rect, _) =
                            ui.allocate_exact_size(Vec2::new(236.0, 24.0), Sense::hover());
                        draw_bevel_rect(ui.painter(), b_rect, badge_bg, false, true);
                        ui.painter().text(
                            b_rect.center(),
                            Align2::CENTER_CENTER,
                            badge_text,
                            FontId::new(10.0, FontFamily::Monospace),
                            badge_fg,
                        );
                    });
                });

                ui.add_space(4.0);

                // Linha 2: API Key mascarada + Modelo Gemini + Manifesto ativo
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("GEMINI_API_KEY:")
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(TEXT_DARK),
                    );
                    ui.add(
                        TextEdit::singleline(&mut self.api_key)
                            .password(true)
                            .font(FontId::new(11.0, FontFamily::Monospace))
                            .desired_width(180.0)
                            .hint_text("Cole sua chave Gemini..."),
                    );
                    if retro_button(ui, "Salvar Key", Vec2::new(82.0, 20.0), false).clicked() {
                        self.save_api_config();
                    }

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("Modelo:")
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(TEXT_DARK),
                    );
                    ComboBox::from_id_salt("bigstory_model_combo")
                        .selected_text(&self.selected_model)
                        .width(156.0)
                        .show_ui(ui, |ui| {
                            for &m in GEMINI_MODELS {
                                ui.selectable_value(&mut self.selected_model, m.to_string(), m);
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Manifesto: {} ({} apps / {} eventos)",
                                self.manifest_source,
                                self.manifest.apps.len(),
                                self.manifest.events.len()
                            ))
                            .monospace()
                            .size(10.0)
                            .color(TITLE_BLUE),
                        );
                    });
                });
            });

        // === BARRA DE STATUS INFERIOR ===
        TopBottomPanel::bottom("bigstory_status")
            .exact_height(26.0)
            .frame(Frame::NONE.fill(SURFACE).inner_margin(4.0))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                draw_bevel_rect(ui.painter(), rect, SURFACE_DARK, false, true);
                let busy_prefix = if self.pending_rx.is_some() {
                    "[AGUARDE] "
                } else {
                    ""
                };
                ui.painter().text(
                    Pos2::new(rect.left() + 8.0, rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("{busy_prefix}{}", self.status_line),
                    FontId::new(10.5, FontFamily::Monospace),
                    TEXT_DARK,
                );
            });

        // === LAYOUT PRINCIPAL EM 3 PAINÉIS (40% Esq | 60% Dir: 65% Lua + 35% Crítico) ===
        CentralPanel::default()
            .frame(Frame::NONE.fill(SURFACE).inner_margin(6.0))
            .show(ctx, |ui| {
                let avail = ui.available_size();
                let left_w = (avail.x * 0.40 - 4.0).max(260.0);
                let right_w = (avail.x - left_w - 8.0).max(340.0);
                let total_h = avail.y.max(360.0);

                ui.horizontal_top(|ui| {
                    // PAINEL ESQUERDO (40%): Roteiro em Linguagem Natural
                    ui.vertical(|ui| {
                        ui.set_width(left_w);
                        ui.set_height(total_h);

                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("ROTEIRO EM LINGUAGEM NATURAL")
                                    .monospace()
                                    .strong()
                                    .size(11.0)
                                    .color(TITLE_BLUE),
                            );
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if retro_button(
                                        ui,
                                        "Carregar Exemplo",
                                        Vec2::new(124.0, 20.0),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        self.story_text = EXAMPLE_STORY.to_string();
                                        self.status_line =
                                            "Roteiro de exemplo carregado (inclui inconsistencia proposital 'BigSkype')."
                                                .to_string();
                                    }
                                },
                            );
                        });
                        ui.add_space(4.0);

                        let ed_h = (total_h - 26.0).max(200.0);
                        let (box_rect, _) =
                            ui.allocate_exact_size(Vec2::new(left_w, ed_h), Sense::hover());
                        draw_bevel_rect(ui.painter(), box_rect, SURFACE_LIGHT, false, true);

                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(box_rect.shrink(6.0)),
                            |ui| {
                                ScrollArea::vertical()
                                    .id_salt("bigstory_story_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.add(
                                            TextEdit::multiline(&mut self.story_text)
                                                .font(FontId::new(12.0, FontFamily::Monospace))
                                                .hint_text(
                                                    "Descreva aqui a missao, e-mails, virus, desafios ou reacoes do Big...",
                                                )
                                                .desired_width(f32::INFINITY)
                                                .desired_rows(28)
                                                .frame(false),
                                        );
                                    });
                            },
                        );
                    });

                    ui.add_space(6.0);

                    // COLUNA DIREITA (60%): Superior 65% Lua + Inferior 35% Crítico
                    ui.vertical(|ui| {
                        ui.set_width(right_w);
                        ui.set_height(total_h);

                        let top_h = (total_h * 0.64).max(200.0);
                        let bottom_h = (total_h - top_h - 8.0).max(130.0);

                        // PAINEL DIREITO SUPERIOR (65%): Código Lua Gerado & Editável
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "CODIGO LUA GERADO ({})",
                                    self.suggested_filename
                                ))
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(TITLE_BLUE),
                            );
                        });
                        ui.add_space(3.0);

                        let lua_box_h = (top_h - 24.0).max(160.0);
                        let (lua_rect, _) =
                            ui.allocate_exact_size(Vec2::new(right_w, lua_box_h), Sense::hover());
                        draw_bevel_rect(
                            ui.painter(),
                            lua_rect,
                            Color32::from_rgb(16, 22, 26),
                            false,
                            true,
                        );

                        let lines_meta: Vec<bool> = self
                            .lua_code
                            .lines()
                            .map(|l| {
                                let u = l.to_uppercase();
                                u.contains("TODO [INCONSIST") || u.contains("-- TODO")
                            })
                            .collect();
                        let line_count = lines_meta.len().max(1);

                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(lua_rect.shrink(6.0)),
                            |ui| {
                                ScrollArea::vertical()
                                    .id_salt("bigstory_lua_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        ui.horizontal_top(|ui| {
                                            // Coluna de numeração destacando linhas com `-- TODO [INCONSISTENCIA]`
                                            ui.vertical(|ui| {
                                                ui.set_width(36.0);
                                                for idx in 0..line_count {
                                                    let is_todo =
                                                        lines_meta.get(idx).copied().unwrap_or(false);
                                                    let txt = if is_todo {
                                                        format!("!{:02}", idx + 1)
                                                    } else {
                                                        format!(" {:02}", idx + 1)
                                                    };
                                                    let col = if is_todo {
                                                        Color32::from_rgb(255, 188, 42)
                                                    } else {
                                                        Color32::from_rgb(100, 128, 138)
                                                    };
                                                    ui.label(
                                                        RichText::new(txt)
                                                            .monospace()
                                                            .size(12.0)
                                                            .color(col),
                                                    );
                                                }
                                            });

                                            let resp = ui.add(
                                                TextEdit::multiline(&mut self.lua_code)
                                                    .font(FontId::new(12.0, FontFamily::Monospace))
                                                    .text_color(Color32::from_rgb(190, 245, 200))
                                                    .desired_width(f32::INFINITY)
                                                    .desired_rows(line_count.max(18))
                                                    .frame(false)
                                                    .lock_focus(true),
                                            );
                                            if resp.changed() {
                                                self.revalidate_lua();
                                            }
                                        });
                                    });
                            },
                        );

                        ui.add_space(6.0);

                        // PAINEL DIREITO INFERIOR (35%): Crítico de Roteiro & Log de Validação
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "CRITICO DE ROTEIRO & LOG DE VALIDACAO ({} critica(s))",
                                    self.critiques.len()
                                ))
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(TITLE_BLUE),
                            );
                        });
                        ui.add_space(3.0);

                        let crit_box_h = (bottom_h - 24.0).max(96.0);
                        let (crit_rect, _) =
                            ui.allocate_exact_size(Vec2::new(right_w, crit_box_h), Sense::hover());
                        draw_bevel_rect(ui.painter(), crit_rect, SURFACE_LIGHT, false, true);

                        let mut apply_idx: Option<usize> = None;
                        ui.allocate_new_ui(
                            egui::UiBuilder::new().max_rect(crit_rect.shrink(6.0)),
                            |ui| {
                                ScrollArea::vertical()
                                    .id_salt("bigstory_critiques_scroll")
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| {
                                        if let Err(lua_err) = &self.lua_validation {
                                            ui.label(
                                                RichText::new(format!("Validador Lua: {lua_err}"))
                                                    .monospace()
                                                    .strong()
                                                    .size(10.5)
                                                    .color(Color32::from_rgb(176, 26, 26)),
                                            );
                                            ui.add_space(4.0);
                                        }

                                        if !self.summary.is_empty() {
                                            ui.label(
                                                RichText::new(format!("Resumo: {}", self.summary))
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(TEXT_DARK),
                                            );
                                            ui.add_space(4.0);
                                        }

                                        if self.critiques.is_empty() {
                                            ui.label(
                                                RichText::new(
                                                    "Nenhuma inconsistencia apontada. Clique em 'Gerar Lua (Ctrl+Enter)' para auditar o roteiro atual.",
                                                )
                                                .monospace()
                                                .size(10.5)
                                                .color(Color32::from_rgb(42, 92, 52)),
                                            );
                                        } else {
                                            for (idx, c) in self.critiques.iter().enumerate() {
                                                let (badge_txt, badge_col) = match c.severity {
                                                    CritiqueSeverity::Erro => {
                                                        ("[ERRO]", Color32::from_rgb(176, 28, 28))
                                                    }
                                                    CritiqueSeverity::Aviso => {
                                                        ("[AVISO]", Color32::from_rgb(186, 118, 14))
                                                    }
                                                };

                                                Frame::NONE
                                                    .fill(SURFACE)
                                                    .inner_margin(6.0)
                                                    .stroke(Stroke::new(1.0_f32, BEVEL_SHADOW))
                                                    .show(ui, |ui| {
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(badge_txt)
                                                                    .monospace()
                                                                    .strong()
                                                                    .size(10.5)
                                                                    .color(badge_col),
                                                            );
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "\"{}\"",
                                                                    c.excerpt
                                                                ))
                                                                .monospace()
                                                                .size(10.0)
                                                                .color(TEXT_DARK),
                                                            );
                                                        });
                                                        ui.label(
                                                            RichText::new(format!(
                                                                "Motivo: {}",
                                                                c.reason
                                                            ))
                                                            .monospace()
                                                            .size(10.0)
                                                            .color(TEXT_DARK),
                                                        );
                                                        ui.horizontal(|ui| {
                                                            ui.label(
                                                                RichText::new(format!(
                                                                    "Sugestao: {}",
                                                                    c.suggestion
                                                                ))
                                                                .monospace()
                                                                .size(10.0)
                                                                .color(TITLE_BLUE),
                                                            );
                                                            ui.with_layout(
                                                                egui::Layout::right_to_left(
                                                                    egui::Align::Center,
                                                                ),
                                                                |ui| {
                                                                    if retro_button(
                                                                        ui,
                                                                        "Aplicar Sugestao no Roteiro",
                                                                        Vec2::new(204.0, 20.0),
                                                                        false,
                                                                    )
                                                                    .clicked()
                                                                    {
                                                                        apply_idx = Some(idx);
                                                                    }
                                                                },
                                                            );
                                                        });
                                                    });
                                                ui.add_space(4.0);
                                            }
                                        }
                                    });
                            },
                        );

                        if let Some(idx) = apply_idx {
                            self.apply_critique_suggestion(idx);
                        }
                    });
                });
            });

        self.show_file_modal(ctx);
    }
}

fn apply_retro_style(ctx: &Context) {
    let mut style = (*ctx.style()).clone();
    style.visuals.window_corner_radius = CornerRadius::ZERO;
    style.visuals.menu_corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.noninteractive.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.inactive.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.hovered.corner_radius = CornerRadius::ZERO;
    style.visuals.widgets.active.corner_radius = CornerRadius::ZERO;
    ctx.set_style(style);
}

fn draw_bevel_rect(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    raised: bool,
    draw_border: bool,
) {
    painter.rect_filled(rect, CornerRadius::ZERO, fill);
    if !draw_border {
        return;
    }
    let (top_col, bot_col) = if raised {
        (BEVEL_LIGHT, BEVEL_SHADOW)
    } else {
        (BEVEL_SHADOW, BEVEL_LIGHT)
    };
    let s1 = Stroke::new(1.0_f32, top_col);
    let s2 = Stroke::new(1.0_f32, bot_col);
    painter.line_segment([rect.left_top(), rect.right_top()], s1);
    painter.line_segment([rect.left_top(), rect.left_bottom()], s1);
    painter.line_segment([rect.left_bottom(), rect.right_bottom()], s2);
    painter.line_segment([rect.right_top(), rect.right_bottom()], s2);
}

fn retro_button(ui: &mut Ui, label: &str, size: Vec2, active: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let pressed = resp.is_pointer_button_down_on() || active;
    let fill = if pressed {
        SURFACE_DARK
    } else if resp.hovered() {
        SURFACE_LIGHT
    } else {
        SURFACE
    };
    draw_bevel_rect(ui.painter(), rect, fill, !pressed, true);
    let offset = if pressed {
        Vec2::new(1.0, 1.0)
    } else {
        Vec2::ZERO
    };
    ui.painter().text(
        rect.center() + offset,
        Align2::CENTER_CENTER,
        label,
        FontId::new(11.0, FontFamily::Monospace),
        TEXT_DARK,
    );
    resp
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("BigStory Studio — Editor Narrativo & Critico Lua do BigOS")
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([840.0, 520.0]),
        ..Default::default()
    };

    eframe::run_native(
        "BigStory Studio",
        options,
        Box::new(|cc| Ok(Box::new(BigStoryStudioApp::new(cc)))),
    )
}
