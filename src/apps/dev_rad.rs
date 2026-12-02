use std::sync::{Arc, Mutex};

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, StrokeKind, TextEdit, Ui, Vec2,
};
use mlua::Function;

use crate::kernel::config::SystemAppearance;
use crate::kernel::dev_challenges::DevChallenge;
use crate::kernel::events::KernelEvent;
use crate::kernel::scripting::{create_sandboxed_lua, install_instruction_timeout};
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

const RAD_INSTRUCTION_LIMIT: u32 = 25_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RadControl {
    ReadButton,
    ProcessButton,
    TransmitButton,
}

impl RadControl {
    fn label(self) -> &'static str {
        match self {
            RadControl::ReadButton => "btnLerSinal [Ler Sinal]",
            RadControl::ProcessButton => "btnProcessar [Processar]",
            RadControl::TransmitButton => "btnTransmitir [Transmitir]",
        }
    }
}

/// Resultado da execução de um handler `on_click()` no sandbox do BigStudio RAD.
#[derive(Debug, Clone)]
pub struct RadExecResult {
    pub output: Vec<i32>,
    pub display_text: String,
    pub led_on: bool,
    pub lines_used: usize,
}

struct RadSandboxState {
    input_queue: Vec<i32>,
    input_cursor: usize,
    output: Vec<i32>,
    display_text: String,
    led_on: bool,
}

/// Executa o código Lua de um componente RAD (`function on_click() ... end`) em sandbox
/// com timeout de instruções via `lua.set_hook` para nunca travar a UI.
pub fn run_rad_handler(
    source: &str,
    input_stream: &[i32],
    initial_display: &str,
    initial_led: bool,
) -> Result<RadExecResult, String> {
    let lua = create_sandboxed_lua()?;
    install_instruction_timeout(&lua, RAD_INSTRUCTION_LIMIT)?;

    let shared = Arc::new(Mutex::new(RadSandboxState {
        input_queue: input_stream.to_vec(),
        input_cursor: 0,
        output: Vec::new(),
        display_text: initial_display.to_string(),
        led_on: initial_led,
    }));

    let form_tbl = lua
        .create_table()
        .map_err(|_| "Erro interno preparando objeto 'form'.".to_string())?;

    // form.read_in() -> integer | nil
    {
        let st = Arc::clone(&shared);
        let f = lua
            .create_function(move |_, ()| {
                let mut g = st.lock().unwrap();
                if g.input_cursor < g.input_queue.len() {
                    let v = g.input_queue[g.input_cursor];
                    g.input_cursor += 1;
                    Ok(Some(v))
                } else {
                    Ok(None)
                }
            })
            .map_err(|_| "Erro expondo form.read_in.".to_string())?;
        form_tbl
            .set("read_in", f)
            .map_err(|_| "Erro registrando form.read_in.".to_string())?;
    }

    // form.write_out(val)
    {
        let st = Arc::clone(&shared);
        let f = lua
            .create_function(move |_, val: i32| {
                st.lock().unwrap().output.push(val);
                Ok(())
            })
            .map_err(|_| "Erro expondo form.write_out.".to_string())?;
        form_tbl
            .set("write_out", f)
            .map_err(|_| "Erro registrando form.write_out.".to_string())?;
    }

    // form.set_display(texto)
    {
        let st = Arc::clone(&shared);
        let f = lua
            .create_function(move |_, text: String| {
                st.lock().unwrap().display_text = text;
                Ok(())
            })
            .map_err(|_| "Erro expondo form.set_display.".to_string())?;
        form_tbl
            .set("set_display", f)
            .map_err(|_| "Erro registrando form.set_display.".to_string())?;
    }

    // form.set_led(bool)
    {
        let st = Arc::clone(&shared);
        let f = lua
            .create_function(move |_, on: bool| {
                st.lock().unwrap().led_on = on;
                Ok(())
            })
            .map_err(|_| "Erro expondo form.set_led.".to_string())?;
        form_tbl
            .set("set_led", f)
            .map_err(|_| "Erro registrando form.set_led.".to_string())?;
    }

    lua.globals()
        .set("form", form_tbl)
        .map_err(|_| "Erro registrando tabela global form.".to_string())?;

    let map_lua_err = |err: mlua::Error| -> String {
        let msg = err.to_string();
        if msg.contains("BIGOS_LUA_TIMEOUT") {
            "TIMEOUT DE CICLO: Loop infinito detectado no BigStudio RAD! Execucao abortada."
                .to_string()
        } else {
            format!("Erro de script RAD: {msg}")
        }
    };

    lua.load(source)
        .set_name("bigrad_form.lua")
        .exec()
        .map_err(map_lua_err)?;

    let on_click: Function = lua.globals().get("on_click").map_err(|_| {
        "Defina a funcao 'function on_click() ... end' para este botao.".to_string()
    })?;

    on_click.call::<()>(()).map_err(map_lua_err)?;

    let lines_used = source
        .lines()
        .filter(|l| {
            let t = l.trim();
            !t.is_empty() && !t.starts_with("--")
        })
        .count();

    let guard = shared.lock().unwrap();
    Ok(RadExecResult {
        output: guard.output.clone(),
        display_text: guard.display_text.clone(),
        led_on: guard.led_on,
        lines_used,
    })
}

/// Estado da aba **BigStudio RAD** (construtor visual estilo Visual Basic 3.0 / HyperCard).
pub struct DevRadState {
    loaded_challenge_id: String,
    selected_control: RadControl,
    interactive_mode: bool,
    read_code: String,
    process_code: String,
    transmit_code: String,
    display_text: String,
    led_on: bool,
    last_output: Vec<i32>,
    status_line: String,
    is_error: bool,
    solved_now: bool,
}

impl Default for DevRadState {
    fn default() -> Self {
        Self {
            loaded_challenge_id: String::new(),
            selected_control: RadControl::ProcessButton,
            interactive_mode: false,
            read_code: "function on_click()\n  local v = form.read_in()\n  if v ~= nil then\n    form.set_display(\"LIDO: \" .. tostring(v))\n  end\nend\n"
                .to_string(),
            process_code: String::new(),
            transmit_code: "function on_click()\n  form.set_display(\"TRANSMITINDO...\")\n  form.set_led(true)\nend\n"
                .to_string(),
            display_text: "AGUARDANDO...".to_string(),
            led_on: false,
            last_output: Vec::new(),
            status_line: "Clique num botao do painel para editar seu evento on_click() ou clique em '> Testar Aplicativo'."
                .to_string(),
            is_error: false,
            solved_now: false,
        }
    }
}

impl DevRadState {
    pub fn show(&mut self, ui: &mut Ui, challenge: &DevChallenge, kernel: &mut BigKernel) {
        if self.loaded_challenge_id != challenge.id {
            self.loaded_challenge_id = challenge.id.clone();
            self.process_code = kernel.dev_challenges.code_for(&challenge.id);
            self.selected_control = RadControl::ProcessButton;
            self.interactive_mode = false;
            self.display_text = "AGUARDANDO...".to_string();
            self.led_on = false;
            self.last_output.clear();
            self.is_error = false;
            self.solved_now = false;
            self.status_line = format!("Formulario '{}' pronto em modo Design.", challenge.id);
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        let total_w = ui.available_width().max(640.0);
        let main_h = (ui.available_height() - 32.0).max(300.0);
        let left_w = 224.0;
        let form_w = 248.0;
        let code_w = (total_w - left_w - form_w - 16.0).max(200.0);

        ui.horizontal_top(|ui| {
            // === PAINEL ESQUERDO: Briefing & Tabela I/O ===
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new(&challenge.title)
                        .monospace()
                        .strong()
                        .size(10.0)
                        .color(text_dark),
                );
                let (br_rect, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 122.0), Sense::hover());
                draw_bevel_rect(ui.painter(), br_rect, surface_light, false, true);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(br_rect.shrink(5.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigrad_brief_scroll")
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
                                    .size(9.0)
                                    .color(title_active),
                            );
                        });
                });

                ui.add_space(6.0);
                let io_h = (main_h - 148.0).max(120.0);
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
                        .id_salt("bigrad_io_scroll")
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

            // === PAINEL CENTRAL: Formulário Visual Retrô (VB3 / HyperCard) ===
            ui.vertical(|ui| {
                ui.set_width(form_w);
                ui.set_height(main_h);

                ui.horizontal(|ui| {
                    if retro_button(
                        ui,
                        "Design",
                        Vec2::new(66.0, 22.0),
                        !self.interactive_mode,
                    )
                    .clicked()
                    {
                        self.interactive_mode = false;
                    }
                    if retro_button(
                        ui,
                        "Interativo",
                        Vec2::new(82.0, 22.0),
                        self.interactive_mode,
                    )
                    .clicked()
                    {
                        self.interactive_mode = true;
                        self.status_line =
                            "Modo Interativo: clique nos botoes do painel para executar seu Lua!"
                                .to_string();
                    }
                });

                ui.add_space(4.0);

                // Janela simulada do Formulário RAD
                let (form_rect, _) =
                    ui.allocate_exact_size(Vec2::new(form_w, 226.0), Sense::hover());
                draw_bevel_rect(ui.painter(), form_rect, surface, true, true);

                let f_hdr = Rect::from_min_size(
                    Pos2::new(form_rect.left() + 3.0, form_rect.top() + 3.0),
                    Vec2::new(form_w - 6.0, 20.0),
                );
                draw_bevel_rect(ui.painter(), f_hdr, title_active, true, false);
                ui.painter().text(
                    Pos2::new(f_hdr.left() + 6.0, f_hdr.center().y),
                    Align2::LEFT_CENTER,
                    "Form1 — Painel Intranet",
                    FontId::new(10.0, FontFamily::Monospace),
                    text_light,
                );

                let inner = Rect::from_min_max(
                    Pos2::new(form_rect.left() + 10.0, f_hdr.bottom() + 10.0),
                    Pos2::new(form_rect.right() - 10.0, form_rect.bottom() - 10.0),
                );
                let mut clicked_control: Option<RadControl> = None;

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                    // Visor LCD + Indicador LED
                    ui.horizontal(|ui| {
                        let (lcd_rect, _) =
                            ui.allocate_exact_size(Vec2::new(172.0, 34.0), Sense::hover());
                        draw_bevel_rect(
                            ui.painter(),
                            lcd_rect,
                            Color32::from_rgb(8, 16, 10),
                            false,
                            true,
                        );
                        ui.painter().text(
                            lcd_rect.center(),
                            Align2::CENTER_CENTER,
                            &self.display_text,
                            FontId::new(11.5, FontFamily::Monospace),
                            Color32::from_rgb(0, 255, 110),
                        );

                        let (led_rect, _) =
                            ui.allocate_exact_size(Vec2::new(42.0, 34.0), Sense::hover());
                        draw_bevel_rect(
                            ui.painter(),
                            led_rect,
                            Color32::from_rgb(16, 20, 18),
                            false,
                            true,
                        );
                        let led_col = if self.led_on {
                            Color32::from_rgb(40, 255, 85)
                        } else {
                            Color32::from_rgb(48, 62, 52)
                        };
                        ui.painter().rect_filled(
                            led_rect.shrink(7.0),
                            CornerRadius::ZERO,
                            led_col,
                        );
                    });

                    ui.add_space(12.0);

                    for (ctrl, text) in [
                        (RadControl::ReadButton, "Ler Sinal"),
                        (RadControl::ProcessButton, "Processar"),
                        (RadControl::TransmitButton, "Transmitir"),
                    ] {
                        let resp = retro_button(
                            ui,
                            text,
                            Vec2::new(inner.width(), 30.0),
                            !self.interactive_mode && self.selected_control == ctrl,
                        );
                        if !self.interactive_mode && self.selected_control == ctrl {
                            ui.painter().rect_stroke(
                                resp.rect.expand(1.5),
                                CornerRadius::ZERO,
                                Stroke::new(1.5_f32, Color32::from_rgb(240, 195, 40)),
                                StrokeKind::Outside,
                            );
                        }
                        if resp.clicked() {
                            clicked_control = Some(ctrl);
                        }
                        ui.add_space(6.0);
                    }
                });

                if let Some(ctrl) = clicked_control {
                    if self.interactive_mode {
                        self.execute_control(ctrl, challenge, kernel, false);
                    } else {
                        self.selected_control = ctrl;
                    }
                }

                ui.add_space(8.0);
                if retro_button(ui, "> Testar Aplicativo", Vec2::new(form_w, 28.0), false).clicked()
                {
                    self.execute_control(RadControl::ProcessButton, challenge, kernel, true);
                }
                ui.add_space(4.0);
                if retro_button(ui, "Restaurar Modelo", Vec2::new(form_w, 24.0), false).clicked() {
                    self.process_code = challenge.starter_code.clone();
                    self.display_text = "AGUARDANDO...".to_string();
                    self.led_on = false;
                    self.last_output.clear();
                    self.is_error = false;
                    self.solved_now = false;
                    self.status_line = "Codigo do botao [Processar] restaurado.".to_string();
                }
            });

            ui.add_space(6.0);

            // === PAINEL DIREITO: Editor Lua do Componente Selecionado ===
            ui.vertical(|ui| {
                ui.set_width(code_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new(format!("EVENTO: {}", self.selected_control.label()))
                        .monospace()
                        .strong()
                        .size(10.0)
                        .color(text_dark),
                );

                let ed_h = (main_h - 86.0).max(160.0);
                let (ed_rect, _) = ui.allocate_exact_size(Vec2::new(code_w, ed_h), Sense::hover());
                draw_bevel_rect(ui.painter(), ed_rect, surface_light, false, true);

                let active_buf = match self.selected_control {
                    RadControl::ReadButton => &mut self.read_code,
                    RadControl::ProcessButton => &mut self.process_code,
                    RadControl::TransmitButton => &mut self.transmit_code,
                };
                let is_proc = self.selected_control == RadControl::ProcessButton;

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ed_rect.shrink(6.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigrad_code_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let resp = ui.add(
                                TextEdit::multiline(active_buf)
                                    .font(FontId::new(11.5, FontFamily::Monospace))
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(14)
                                    .frame(false)
                                    .lock_focus(true),
                            );
                            if resp.changed() && is_proc {
                                kernel
                                    .dev_challenges
                                    .save_code(&challenge.id, active_buf);
                            }
                        });
                });

                ui.add_space(4.0);
                let (ref_rect, _) =
                    ui.allocate_exact_size(Vec2::new(code_w, 60.0), Sense::hover());
                draw_bevel_rect(ui.painter(), ref_rect, surface, false, true);
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ref_rect.shrink(5.0)), |ui| {
                    ui.label(
                        RichText::new(
                            "API form.*:\n\
                             form.read_in() | form.write_out(n)\n\
                             form.set_display(txt) | form.set_led(bool)",
                        )
                        .monospace()
                        .size(9.5)
                        .color(text_dark),
                    );
                });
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

    fn execute_control(
        &mut self,
        ctrl: RadControl,
        challenge: &DevChallenge,
        kernel: &mut BigKernel,
        validate_challenge: bool,
    ) {
        let code = match ctrl {
            RadControl::ReadButton => self.read_code.clone(),
            RadControl::ProcessButton => self.process_code.clone(),
            RadControl::TransmitButton => self.transmit_code.clone(),
        };

        match run_rad_handler(&code, &challenge.input_stream, &self.display_text, self.led_on) {
            Ok(res) => {
                self.display_text = res.display_text;
                self.led_on = res.led_on;
                self.last_output = res.output.clone();

                if validate_challenge {
                    if res.output == challenge.expected_output && self.led_on {
                        self.is_error = false;
                        self.solved_now = true;
                        self.status_line = format!(
                            "SUCESSO! Painel RAD validado ({} linhas) — LED verde ativo e salvo em /sys/dev_progress.json!",
                            res.lines_used
                        );
                        kernel.solve_dev_challenge(
                            &challenge.id,
                            res.lines_used,
                            res.output.len().max(1),
                            &self.process_code,
                        );
                    } else if res.output == challenge.expected_output && !self.led_on {
                        let reason =
                            "Saida correta, mas faltou acender o LED verde com form.set_led(true)!"
                                .to_string();
                        self.is_error = true;
                        self.solved_now = false;
                        self.status_line = reason.clone();
                        kernel.emit(KernelEvent::DevChallengeFailed {
                            challenge_id: challenge.id.clone(),
                            reason,
                        });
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
                } else {
                    self.is_error = false;
                    self.status_line = format!(
                        "Evento '{}' executado (Visor='{}', LED={}).",
                        ctrl.label(),
                        self.display_text,
                        if self.led_on { "ON" } else { "OFF" }
                    );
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kernel::dev_challenges::DevChallengesRegistry;

    #[test]
    fn rad_handler_solves_rad_01_painel_intranet() {
        let reg = DevChallengesRegistry::default_seeded();
        let ch = reg.get("rad_01_painel_intranet").unwrap();
        let code = r#"
            function on_click()
                local v = form.read_in()
                while v ~= nil do
                    form.write_out(v * 3)
                    form.set_display("OK:" .. tostring(v * 3))
                    v = form.read_in()
                end
                form.set_led(true)
            end
        "#;
        let res = run_rad_handler(code, &ch.input_stream, "AGUARDANDO...", false).unwrap();
        assert_eq!(res.output, ch.expected_output);
        assert!(res.led_on);
    }

    #[test]
    fn rad_handler_aborts_infinite_loop_via_lua_hook() {
        let code = "function on_click() while true do end end";
        let err = run_rad_handler(code, &[], "", false).unwrap_err();
        assert!(err.contains("Loop infinito"));
    }
}
