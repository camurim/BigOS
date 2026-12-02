use egui::{
    Align2, Color32, FontFamily, FontId, Pos2, RichText, ScrollArea, Sense, TextEdit, Ui, Vec2,
};

use crate::kernel::big_basic::{run_big_basic, transpile_big_basic, MAX_BASIC_STEPS};
use crate::kernel::config::SystemAppearance;
use crate::kernel::dev_challenges::DevChallenge;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

/// Estado da aba **BigBASIC** (BASIC clássico com números de linha transpilado para Lua).
pub struct DevBasicState {
    loaded_challenge_id: String,
    code_buffer: String,
    last_output: Vec<i32>,
    last_steps: usize,
    last_lines: usize,
    show_manual: bool,
    show_lua_preview: bool,
    status_line: String,
    is_error: bool,
    solved_now: bool,
}

impl Default for DevBasicState {
    fn default() -> Self {
        Self {
            loaded_challenge_id: String::new(),
            code_buffer: String::new(),
            last_output: Vec::new(),
            last_steps: 0,
            last_lines: 0,
            show_manual: false,
            show_lua_preview: false,
            status_line: "Pronto. Escreva instrucoes numeradas (10, 20, 30...) e clique em '> Rodar'."
                .to_string(),
            is_error: false,
            solved_now: false,
        }
    }
}

impl DevBasicState {
    pub fn show(&mut self, ui: &mut Ui, challenge: &DevChallenge, kernel: &mut BigKernel) {
        if self.loaded_challenge_id != challenge.id {
            self.loaded_challenge_id = challenge.id.clone();
            self.code_buffer = kernel.dev_challenges.code_for(&challenge.id);
            self.last_output.clear();
            self.last_steps = 0;
            self.last_lines = 0;
            self.is_error = false;
            self.solved_now = false;
            self.status_line = format!("Desafio '{}' carregado no BigBASIC.", challenge.id);
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);

        let total_w = ui.available_width().max(640.0);
        let main_h = (ui.available_height() - 32.0).max(300.0);
        let left_w = 246.0;
        let right_w = 186.0;
        let center_w = (total_w - left_w - right_w - 16.0).max(220.0);

        if self.show_manual {
            ui.horizontal(|ui| {
                if retro_button(ui, "<- Voltar ao Editor", Vec2::new(142.0, 22.0), false).clicked()
                {
                    self.show_manual = false;
                }
            });
            ui.add_space(4.0);
            show_bigbasic_manual(ui, surface_light, text_dark);
            return;
        }

        ui.horizontal_top(|ui| {
            // === PAINEL ESQUERDO: Briefing & I/O ===
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new(&challenge.title)
                        .monospace()
                        .strong()
                        .size(10.5)
                        .color(text_dark),
                );
                let (br_rect, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 124.0), Sense::hover());
                draw_bevel_rect(ui.painter(), br_rect, surface_light, false, true);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(br_rect.shrink(6.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigbasic_brief_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(&challenge.briefing)
                                    .monospace()
                                    .size(9.5)
                                    .color(text_dark),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("Dica: {}", challenge.manual_hint))
                                    .monospace()
                                    .size(9.5)
                                    .color(title_active),
                            );
                        });
                });

                ui.add_space(6.0);
                let io_h = (main_h - 150.0).max(120.0);
                let (io_rect, _) = ui.allocate_exact_size(Vec2::new(left_w, io_h), Sense::hover());
                draw_bevel_rect(
                    ui.painter(),
                    io_rect,
                    Color32::from_rgb(10, 14, 12),
                    false,
                    true,
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(io_rect.shrink(5.0)), |ui| {
                    ui.label(
                        RichText::new(" # |  IN  | ESP. | OUT")
                            .monospace()
                            .strong()
                            .size(9.5)
                            .color(Color32::from_rgb(160, 230, 175)),
                    );
                    ScrollArea::vertical()
                        .id_salt("bigbasic_io_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let rows = challenge
                                .input_stream
                                .len()
                                .max(challenge.expected_output.len())
                                .max(self.last_output.len());
                            for i in 0..rows {
                                let in_s = challenge
                                    .input_stream
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let exp_s = challenge
                                    .expected_output
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let out_opt = self.last_output.get(i).copied();
                                let out_s = out_opt
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   .".to_string());
                                let out_col = match (out_opt, challenge.expected_output.get(i)) {
                                    (Some(a), Some(&e)) if a == e => {
                                        Color32::from_rgb(60, 255, 110)
                                    }
                                    (Some(_), _) => Color32::from_rgb(255, 84, 72),
                                    (None, _) => Color32::from_rgb(130, 150, 135),
                                };
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{i:02} | {in_s} | {exp_s} |"))
                                            .monospace()
                                            .size(9.5)
                                            .color(Color32::from_rgb(190, 220, 195)),
                                    );
                                    ui.label(
                                        RichText::new(out_s)
                                            .monospace()
                                            .strong()
                                            .size(9.5)
                                            .color(out_col),
                                    );
                                });
                            }
                        });
                });
            });

            ui.add_space(6.0);

            // === PAINEL CENTRAL: Editor BigBASIC (ou preview Lua transpilado) ===
            ui.vertical(|ui| {
                ui.set_width(center_w);
                ui.set_height(main_h);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if self.show_lua_preview {
                            "LUA GERADO (READ-ONLY)"
                        } else {
                            "EDITOR BigBASIC (.bas)"
                        })
                        .monospace()
                        .strong()
                        .size(10.5)
                        .color(text_dark),
                    );
                });

                let ed_h = (main_h - 22.0).max(200.0);
                let (ed_rect, _) = ui.allocate_exact_size(Vec2::new(center_w, ed_h), Sense::hover());
                draw_bevel_rect(ui.painter(), ed_rect, surface_light, false, true);

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ed_rect.shrink(6.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigbasic_code_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if self.show_lua_preview {
                                let preview = match transpile_big_basic(&self.code_buffer) {
                                    Ok(c) => c.lua_source,
                                    Err(e) => format!("-- Erro de transpilacao:\n-- {e}"),
                                };
                                ui.label(
                                    RichText::new(preview)
                                        .monospace()
                                        .size(11.0)
                                        .color(text_dark),
                                );
                            } else {
                                let resp = ui.add(
                                    TextEdit::multiline(&mut self.code_buffer)
                                        .font(FontId::new(12.5, FontFamily::Monospace))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(18)
                                        .frame(false)
                                        .lock_focus(true),
                                );
                                if resp.changed() {
                                    self.is_error = false;
                                    self.solved_now = false;
                                    kernel.dev_challenges.save_code(
                                        &challenge.id,
                                        &self.code_buffer,
                                    );
                                }
                            }
                        });
                });
            });

            ui.add_space(6.0);

            // === PAINEL DIREITO: Métricas & Controles ===
            ui.vertical(|ui| {
                ui.set_width(right_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new("INTERPRETADOR BigBASIC")
                        .monospace()
                        .strong()
                        .size(10.0)
                        .color(text_dark),
                );
                ui.add_space(4.0);

                draw_metric_box(
                    ui,
                    right_w,
                    "LINHAS NUMERICAS",
                    &format!("{}", self.last_lines),
                    Color32::from_rgb(0, 255, 110),
                );
                ui.add_space(4.0);
                draw_metric_box(
                    ui,
                    right_w,
                    "PASSOS / LIMITE",
                    &format!("{} / {MAX_BASIC_STEPS}", self.last_steps),
                    Color32::from_rgb(90, 235, 255),
                );
                ui.add_space(4.0);
                draw_metric_box(
                    ui,
                    right_w,
                    "MOTOR DE EXECUCAO",
                    "Lua 5.4 Sandbox",
                    Color32::from_rgb(245, 220, 85),
                );

                ui.add_space(10.0);

                if retro_button(ui, "> Rodar BigBASIC", Vec2::new(right_w, 28.0), false).clicked() {
                    self.run_program(challenge, kernel);
                }
                ui.add_space(4.0);
                if retro_button(ui, "[] Limpar Saida", Vec2::new(right_w, 24.0), false).clicked() {
                    self.last_output.clear();
                    self.last_steps = 0;
                    self.is_error = false;
                    self.solved_now = false;
                    self.status_line = "Saida limpa.".to_string();
                }
                ui.add_space(4.0);
                if retro_button(ui, "Restaurar Modelo", Vec2::new(right_w, 24.0), false).clicked() {
                    self.code_buffer = challenge.starter_code.clone();
                    self.is_error = false;
                    self.solved_now = false;
                    self.status_line = "Codigo inicial restaurado.".to_string();
                }
                ui.add_space(4.0);
                if retro_button(
                    ui,
                    if self.show_lua_preview {
                        "Voltar p/ BASIC"
                    } else {
                        "Ver Lua Gerado"
                    },
                    Vec2::new(right_w, 24.0),
                    self.show_lua_preview,
                )
                .clicked()
                {
                    self.show_lua_preview = !self.show_lua_preview;
                }
                ui.add_space(4.0);
                if retro_button(ui, "Manual BigBASIC", Vec2::new(right_w, 24.0), false).clicked() {
                    self.show_manual = true;
                }
            });
        });

        ui.add_space(4.0);

        let (st_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), Sense::hover());
        let (bg, fg) = if self.solved_now {
            (Color32::from_rgb(24, 128, 54), Color32::WHITE)
        } else if self.is_error {
            (Color32::from_rgb(164, 34, 34), Color32::from_rgb(255, 240, 180))
        } else {
            (surface, text_dark)
        };
        draw_bevel_rect(ui.painter(), st_rect, bg, false, true);
        ui.painter().text(
            Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            &self.status_line,
            FontId::new(10.0, FontFamily::Monospace),
            fg,
        );
    }

    fn run_program(&mut self, challenge: &DevChallenge, kernel: &mut BigKernel) {
        match run_big_basic(&self.code_buffer, &challenge.input_stream) {
            Ok(res) => {
                self.last_output = res.output.clone();
                self.last_steps = res.steps_used;
                self.last_lines = res.lines_used;

                if res.output == challenge.expected_output {
                    self.is_error = false;
                    self.solved_now = true;
                    self.status_line = format!(
                        "SUCESSO! BigBASIC validado em {} linhas e {} passos — salvo em /sys/dev_progress.json!",
                        res.lines_used, res.steps_used
                    );
                    kernel.solve_dev_challenge(
                        &challenge.id,
                        res.lines_used,
                        res.steps_used,
                        &self.code_buffer,
                    );
                } else {
                    let reason = format!(
                        "Saida divergente: esperado {:?}, obtido {:?}.",
                        challenge.expected_output, res.output
                    );
                    self.is_error = true;
                    self.solved_now = false;
                    self.status_line = reason.clone();
                    kernel.emit(KernelEvent::DevChallengeFailed {
                        challenge_id: challenge.id.clone(),
                        reason,
                    });
                }
            }
            Err(err) => {
                self.is_error = true;
                self.solved_now = false;
                self.status_line = err.clone();
                kernel.emit(KernelEvent::DevChallengeFailed {
                    challenge_id: challenge.id.clone(),
                    reason: err,
                });
            }
        }
    }
}

fn draw_metric_box(ui: &mut Ui, width: f32, label: &str, value: &str, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 38.0), Sense::hover());
    draw_bevel_rect(
        ui.painter(),
        rect,
        Color32::from_rgb(8, 16, 10),
        false,
        true,
    );
    ui.painter().text(
        Pos2::new(rect.left() + 6.0, rect.top() + 9.0),
        Align2::LEFT_CENTER,
        label,
        FontId::new(8.5, FontFamily::Monospace),
        Color32::from_rgb(130, 175, 140),
    );
    ui.painter().text(
        Pos2::new(rect.right() - 8.0, rect.bottom() - 12.0),
        Align2::RIGHT_CENTER,
        value,
        FontId::new(13.0, FontFamily::Monospace),
        color,
    );
}

fn show_bigbasic_manual(ui: &mut Ui, surface_light: Color32, text_dark: Color32) {
    let rect = ui.available_rect_before_wrap();
    let (box_rect, _) = ui.allocate_exact_size(
        Vec2::new(rect.width().max(400.0), rect.height().max(260.0)),
        Sense::hover(),
    );
    draw_bevel_rect(ui.painter(), box_rect, surface_light, false, true);

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(box_rect.shrink(12.0)), |ui| {
        ui.label(
            RichText::new("MANUAL RAPIDO — BigBASIC 97 (Transpilado para Lua)")
                .monospace()
                .strong()
                .size(12.5)
                .color(text_dark),
        );
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "COMANDOS (Portugues ou Ingles, sempre precedidos por numero de linha):\n\
                 - 10 LER X              : Le o proximo valor de IN para X (encerra se IN acabar).\n\
                 - 20 LET X = X + 7      : Atribui expressao (+, -, *, /, parenteses). 'LET' e opcional.\n\
                 - 30 SE X > 20 ENTAO IRPARA 50 : Salto condicional (=, <>, >, <, >=, <=).\n\
                 - 40 ENVIAR X           : Envia o valor calculado para OUT.\n\
                 - 50 IRPARA 10          : Salta para a linha informada (tambem aceita GOTO).\n\
                 - 60 FIM                : Encerra o programa (tambem aceita END).\n\
                 - 70 REM comentario     : Comentario (tambem aceita apostrofo ').",
            )
            .monospace()
            .size(11.0)
            .color(text_dark),
        );
    });
}
