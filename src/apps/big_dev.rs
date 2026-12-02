use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    TextEdit, Ui, Vec2,
};

use crate::apps::dev_basic::DevBasicState;
use crate::apps::dev_flow::DevFlowState;
use crate::apps::dev_rad::DevRadState;
use crate::kernel::big_asm::{Big86Program, Big86Vm, StepOutcome, MAX_CYCLES};
use crate::kernel::config::SystemAppearance;
use crate::kernel::dev_challenges::DevToolType;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

/// Dados exibidos na modal retrô de conclusão de desafio.
#[derive(Debug, Clone)]
struct SolvedModalInfo {
    challenge_id: String,
    title: String,
    lines_used: usize,
    cycles_used: usize,
}

/// Estado da IDE nativa **BigDev Studio** (BigFlow 97, BigBASIC, BigASM).
pub struct BigDevState {
    active_tool: DevToolType,
    selected_challenge_id: String,
    code_buffer: String,
    vm: Option<Big86Vm>,
    flow: DevFlowState,
    basic: DevBasicState,
    rad: DevRadState,
    show_manual: bool,
    status_line: String,
    is_error: bool,
    solved_modal: Option<SolvedModalInfo>,
    initialized: bool,
}

impl Default for BigDevState {
    fn default() -> Self {
        Self {
            active_tool: DevToolType::BigFlow,
            selected_challenge_id: "flow_01_filtro_spam".to_string(),
            code_buffer: String::new(),
            vm: None,
            flow: DevFlowState::default(),
            basic: DevBasicState::default(),
            rad: DevRadState::default(),
            show_manual: false,
            status_line: "Pronto. Edite o codigo BigASM e clique em '> Rodar' ou '>> Passo'."
                .to_string(),
            is_error: false,
            solved_modal: None,
            initialized: false,
        }
    }
}

impl BigDevState {
    fn select_tool(&mut self, tool: DevToolType, kernel: &mut BigKernel) {
        self.active_tool = tool;
        self.show_manual = false;
        self.solved_modal = None;
        let first_for_tool = kernel
            .dev_challenges
            .challenges_for_tool(tool)
            .first()
            .map(|c| c.id.clone());
        if let Some(id) = first_for_tool {
            self.select_challenge(&id, kernel);
        } else {
            kernel.emit(KernelEvent::DevChallengeOpened {
                challenge_id: String::new(),
                tool: tool.as_str().to_string(),
            });
        }
    }

    fn select_challenge(&mut self, challenge_id: &str, kernel: &mut BigKernel) {
        self.selected_challenge_id = challenge_id.to_string();
        self.code_buffer = kernel.dev_challenges.code_for(challenge_id);
        self.vm = None;
        self.is_error = false;
        self.solved_modal = None;
        self.status_line = format!("Desafio '{challenge_id}' carregado.");

        let tool = kernel
            .dev_challenges
            .get(challenge_id)
            .map(|c| c.required_tool.as_str().to_string())
            .unwrap_or_else(|| self.active_tool.as_str().to_string());
        kernel.emit(KernelEvent::DevChallengeOpened {
            challenge_id: challenge_id.to_string(),
            tool,
        });
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        // Lista apenas as ferramentas já desbloqueadas no `InstalledAppsRegistry`
        let unlocked_tools: Vec<DevToolType> = DevToolType::ALL
            .iter()
            .copied()
            .filter(|t| kernel.installed_apps.is_installed(t.app_id()))
            .collect();

        if let Some(target_id) = kernel.pending_dev_challenge.take() {
            if let Some(tool) = kernel
                .dev_challenges
                .get(&target_id)
                .map(|c| c.required_tool)
            {
                self.active_tool = tool;
                self.initialized = true;
                self.select_challenge(&target_id, kernel);
            }
        }

        if !self.initialized {
            self.initialized = true;
            let initial_tool = unlocked_tools
                .first()
                .copied()
                .unwrap_or(DevToolType::BigAsm);
            self.select_tool(initial_tool, kernel);
        } else if !unlocked_tools.is_empty() && !unlocked_tools.contains(&self.active_tool) {
            self.select_tool(unlocked_tools[0], kernel);
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        // 0. Barra de abas de ferramentas desbloqueadas (BigFlow 97 | BigBASIC | BigASM)
        ui.horizontal(|ui| {
            for &tool in &unlocked_tools {
                let is_curr = self.active_tool == tool;
                if retro_button(ui, tool.label(), Vec2::new(112.0, 24.0), is_curr).clicked()
                    && !is_curr
                {
                    if self.active_tool == DevToolType::BigAsm {
                        kernel
                            .dev_challenges
                            .save_code(&self.selected_challenge_id, &self.code_buffer);
                        kernel.save_dev_progress();
                    }
                    self.select_tool(tool, kernel);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if !kernel.installed_apps.is_installed(DevToolType::BigBasic.app_id()) {
                    ui.label(
                        RichText::new("Dica: Baixe BigBASIC na BBBS (Utilitarios)")
                            .monospace()
                            .size(9.5)
                            .color(title_active),
                    );
                }
            });
        });

        ui.add_space(4.0);

        // 1. Barra de seleção de desafios filtrada pelo modo ativo
        let challenges_list: Vec<(String, String, bool)> = kernel
            .dev_challenges
            .challenges_for_tool(self.active_tool)
            .into_iter()
            .map(|c| (c.id.clone(), c.title.clone(), c.solved))
            .collect();

        ui.horizontal(|ui| {
            for (idx, (id, _title, solved)) in challenges_list.iter().enumerate() {
                let active = self.selected_challenge_id == *id;
                let short = if *solved {
                    format!("Desafio 0{} [OK]", idx + 1)
                } else {
                    format!("Desafio 0{}", idx + 1)
                };
                if retro_button(ui, &short, Vec2::new(124.0, 22.0), active).clicked() && !active {
                    if self.active_tool == DevToolType::BigAsm {
                        kernel
                            .dev_challenges
                            .save_code(&self.selected_challenge_id, &self.code_buffer);
                        kernel.save_dev_progress();
                    }
                    self.select_challenge(id, kernel);
                }
            }

            if self.active_tool == DevToolType::BigAsm {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if retro_button(
                        ui,
                        if self.show_manual {
                            "Fechar Manual"
                        } else {
                            "Manual BigASM"
                        },
                        Vec2::new(122.0, 22.0),
                        self.show_manual,
                    )
                    .clicked()
                    {
                        self.show_manual = !self.show_manual;
                    }

                    let (chip_rect, _) =
                        ui.allocate_exact_size(Vec2::new(128.0, 20.0), Sense::hover());
                    draw_bevel_rect(
                        ui.painter(),
                        chip_rect,
                        Color32::from_rgb(12, 30, 18),
                        false,
                        true,
                    );
                    ui.painter().text(
                        chip_rect.center(),
                        Align2::CENTER_CENTER,
                        "CHIP: Big86-ASM",
                        FontId::new(9.5, FontFamily::Monospace),
                        Color32::from_rgb(90, 255, 130),
                    );
                });
            }
        });

        ui.add_space(5.0);

        let Some(challenge) = kernel.dev_challenges.get(&self.selected_challenge_id).cloned()
        else {
            ui.label("Nenhum desafio disponivel para esta ferramenta.");
            return;
        };

        // Delega para BigFlow 97 ou BigBASIC conforme a aba selecionada
        match self.active_tool {
            DevToolType::BigFlow => {
                self.flow.show(ui, &challenge, kernel);
                return;
            }
            DevToolType::BigBasic => {
                self.basic.show(ui, &challenge, kernel);
                return;
            }
            DevToolType::BigRad => {
                self.rad.show(ui, &challenge, kernel);
                return;
            }
            DevToolType::BigAsm => {}
        }

        // Se o Manual de 1 página do BigASM estiver aberto, exibe-o no espaço principal
        if self.show_manual {
            show_bigasm_manual(ui, surface_light, text_dark);
            return;
        }

        // 2. Layout de 3 painéis chanfrados (Esquerdo: Briefing/IO | Centro: Editor | Direito: LCD/Controles)
        let total_w = ui.available_width().max(640.0);
        let main_h = (ui.available_height() - 34.0).max(320.0);
        let left_w = 246.0;
        let right_w = 186.0;
        let center_w = (total_w - left_w - right_w - 16.0).max(220.0);

        ui.horizontal_top(|ui| {
            // === PAINEL ESQUERDO: Briefing & Tabela de I/O ===
            ui.vertical(|ui| {
                ui.set_width(left_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new(&challenge.title)
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(text_dark),
                );
                ui.add_space(3.0);

                let (brief_rect, _) =
                    ui.allocate_exact_size(Vec2::new(left_w, 128.0), Sense::hover());
                draw_bevel_rect(ui.painter(), brief_rect, surface_light, false, true);
                ui.allocate_new_ui(
                    egui::UiBuilder::new().max_rect(brief_rect.shrink(6.0)),
                    |ui| {
                        ScrollArea::vertical()
                            .id_salt("bigdev_briefing_scroll")
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(&challenge.briefing)
                                        .monospace()
                                        .size(10.0)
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
                    },
                );

                ui.add_space(6.0);
                ui.label(
                    RichText::new("TABELA I/O (IN vs OUT)")
                        .monospace()
                        .strong()
                        .size(10.5)
                        .color(text_dark),
                );

                let io_h = (main_h - 168.0).max(120.0);
                let (io_rect, _) = ui.allocate_exact_size(Vec2::new(left_w, io_h), Sense::hover());
                draw_bevel_rect(ui.painter(), io_rect, Color32::from_rgb(10, 14, 12), false, true);

                let in_cursor = self.vm.as_ref().map(|v| v.input_cursor).unwrap_or(0);
                let actual_out = self
                    .vm
                    .as_ref()
                    .map(|v| v.output.as_slice())
                    .unwrap_or(&[]);

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(io_rect.shrink(5.0)), |ui| {
                    ui.label(
                        RichText::new(" #  |   IN  |  ESP. |  OUT")
                            .monospace()
                            .strong()
                            .size(10.0)
                            .color(Color32::from_rgb(160, 230, 175)),
                    );
                    ScrollArea::vertical()
                        .id_salt("bigdev_io_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            let rows = challenge
                                .input_stream
                                .len()
                                .max(challenge.expected_output.len())
                                .max(actual_out.len());
                            for i in 0..rows {
                                let in_str = challenge
                                    .input_stream
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let exp_str = challenge
                                    .expected_output
                                    .get(i)
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   -".to_string());
                                let out_opt = actual_out.get(i).copied();
                                let out_str = out_opt
                                    .map(|v| format!("{v:>4}"))
                                    .unwrap_or_else(|| "   .".to_string());

                                let marker = if i == in_cursor
                                    && self.vm.as_ref().is_some_and(|v| !v.halted)
                                {
                                    ">"
                                } else {
                                    " "
                                };

                                let out_color = match (out_opt, challenge.expected_output.get(i)) {
                                    (Some(a), Some(&e)) if a == e => {
                                        Color32::from_rgb(60, 255, 110)
                                    }
                                    (Some(_), _) => Color32::from_rgb(255, 84, 72),
                                    (None, _) => Color32::from_rgb(130, 150, 135),
                                };

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "{marker}{i:02} | {in_str} | {exp_str} |"
                                        ))
                                        .monospace()
                                        .size(10.0)
                                        .color(Color32::from_rgb(190, 220, 195)),
                                    );
                                    ui.label(
                                        RichText::new(out_str)
                                            .monospace()
                                            .strong()
                                            .size(10.0)
                                            .color(out_color),
                                    );
                                });
                            }
                        });
                });
            });

            ui.add_space(6.0);

            // === PAINEL CENTRAL: Editor BigASM com numeração e destaque da linha PC ===
            ui.vertical(|ui| {
                ui.set_width(center_w);
                ui.set_height(main_h);

                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("EDITOR BigASM (.asm)")
                            .monospace()
                            .strong()
                            .size(10.5)
                            .color(text_dark),
                    );
                    if let Some(pc_line) = self.vm.as_ref().and_then(|v| v.current_source_line()) {
                        ui.label(
                            RichText::new(format!("[PC -> Linha {pc_line}]"))
                                .monospace()
                                .strong()
                                .size(10.0)
                                .color(Color32::from_rgb(18, 128, 44)),
                        );
                    }
                });

                let editor_h = (main_h - 22.0).max(200.0);
                let (ed_rect, _) =
                    ui.allocate_exact_size(Vec2::new(center_w, editor_h), Sense::hover());
                draw_bevel_rect(ui.painter(), ed_rect, surface_light, false, true);

                let current_pc_line = self.vm.as_ref().and_then(|v| v.current_source_line());
                let line_count = self.code_buffer.lines().count().max(1);

                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(ed_rect.shrink(4.0)), |ui| {
                    ScrollArea::vertical()
                        .id_salt("bigdev_code_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.horizontal_top(|ui| {
                                // Coluna de numeração de linhas + indicador de PC
                                ui.vertical(|ui| {
                                    ui.set_width(34.0);
                                    for line_no in 1..=line_count {
                                        let is_pc = current_pc_line == Some(line_no);
                                        let text = if is_pc {
                                            format!(">{line_no:02}")
                                        } else {
                                            format!(" {line_no:02}")
                                        };
                                        let color = if is_pc {
                                            Color32::from_rgb(200, 32, 32)
                                        } else {
                                            Color32::from_rgb(100, 108, 118)
                                        };
                                        ui.label(
                                            RichText::new(text)
                                                .monospace()
                                                .size(12.0)
                                                .color(color),
                                        );
                                    }
                                });

                                // Editor de texto monoespaçado
                                let resp = ui.add(
                                    TextEdit::multiline(&mut self.code_buffer)
                                        .font(FontId::new(12.0, FontFamily::Monospace))
                                        .desired_width(f32::INFINITY)
                                        .desired_rows(line_count.max(18))
                                        .frame(false)
                                        .lock_focus(true),
                                );
                                if resp.changed() {
                                    self.vm = None;
                                    self.is_error = false;
                                    kernel.dev_challenges.save_code(
                                        &self.selected_challenge_id,
                                        &self.code_buffer,
                                    );
                                }
                            });
                        });
                });
            });

            ui.add_space(6.0);

            // === PAINEL DIREITO: Registradores LCD & Controles ===
            ui.vertical(|ui| {
                ui.set_width(right_w);
                ui.set_height(main_h);

                ui.label(
                    RichText::new("REGISTRADORES Big86")
                        .monospace()
                        .strong()
                        .size(10.5)
                        .color(text_dark),
                );
                ui.add_space(3.0);

                let acc = self.vm.as_ref().map(|v| v.acc).unwrap_or(0);
                let dat = self.vm.as_ref().map(|v| v.dat).unwrap_or(0);
                let cycles = self.vm.as_ref().map(|v| v.cycles).unwrap_or(0);
                let lines_compiled = self
                    .vm
                    .as_ref()
                    .map(|v| v.program.code_lines())
                    .unwrap_or_else(|| {
                        Big86Program::compile(&self.code_buffer)
                            .map(|p| p.code_lines())
                            .unwrap_or(0)
                    });
                let next_in = self
                    .vm
                    .as_ref()
                    .and_then(|v| v.peek_input())
                    .or_else(|| challenge.input_stream.first().copied());

                draw_lcd_register(
                    ui,
                    right_w,
                    "ACC (Acumulador)",
                    &format!("{acc}"),
                    Color32::from_rgb(0, 255, 100),
                );
                ui.add_space(4.0);
                draw_lcd_register(
                    ui,
                    right_w,
                    "DAT (Backup)",
                    &format!("{dat}"),
                    Color32::from_rgb(80, 235, 255),
                );
                ui.add_space(4.0);
                draw_lcd_register(
                    ui,
                    right_w,
                    "PROXIMO IN",
                    &next_in
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "FIM".to_string()),
                    Color32::from_rgb(255, 215, 70),
                );
                ui.add_space(4.0);
                draw_lcd_register(
                    ui,
                    right_w,
                    "CICLOS / LIMITE",
                    &format!("{cycles} / {MAX_CYCLES}"),
                    if cycles >= MAX_CYCLES {
                        Color32::from_rgb(255, 70, 60)
                    } else {
                        Color32::from_rgb(0, 255, 100)
                    },
                );
                ui.add_space(4.0);
                draw_lcd_register(
                    ui,
                    right_w,
                    "LINHAS DE CODIGO",
                    &format!("{lines_compiled}"),
                    Color32::from_rgb(180, 255, 180),
                );

                ui.add_space(10.0);

                // Botões de execução
                if retro_button(ui, "> Rodar", Vec2::new(right_w, 28.0), false).clicked() {
                    self.run_all(&challenge, kernel);
                }
                ui.add_space(4.0);
                if retro_button(ui, ">> Passo (Step)", Vec2::new(right_w, 28.0), false).clicked() {
                    self.step_once(&challenge, kernel);
                }
                ui.add_space(4.0);
                if retro_button(ui, "[] Resetar VM", Vec2::new(right_w, 26.0), false).clicked() {
                    self.vm = None;
                    self.is_error = false;
                    self.solved_modal = None;
                    self.status_line = "Registradores zerados (ACC=0, DAT=0, PC=0).".to_string();
                }
                ui.add_space(4.0);
                if retro_button(ui, "Restaurar Modelo", Vec2::new(right_w, 24.0), false).clicked() {
                    self.code_buffer = challenge.starter_code.clone();
                    self.vm = None;
                    self.is_error = false;
                    self.status_line = "Codigo inicial restaurado.".to_string();
                }
            });
        });

        ui.add_space(6.0);

        // 3. Barra de status / erro inferior
        let (st_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), Sense::hover());
        let st_bg = if self.is_error {
            Color32::from_rgb(164, 34, 34)
        } else {
            surface
        };
        let st_fg = if self.is_error {
            Color32::from_rgb(255, 240, 180)
        } else {
            text_dark
        };
        draw_bevel_rect(ui.painter(), st_rect, st_bg, false, true);
        ui.painter().text(
            Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            &self.status_line,
            FontId::new(10.5, FontFamily::Monospace),
            st_fg,
        );

        // 4. Modal retrô de Sucesso ao concluir um desafio
        if let Some(info) = self.solved_modal.clone() {
            let modal_w = 370.0;
            let modal_h = 152.0;
            let center = ui.max_rect().center();
            let modal_rect = Rect::from_center_size(center, Vec2::new(modal_w, modal_h));
            draw_bevel_rect(ui.painter(), modal_rect, surface, true, true);

            let hdr = Rect::from_min_size(
                Pos2::new(modal_rect.left() + 3.0, modal_rect.top() + 3.0),
                Vec2::new(modal_w - 6.0, 22.0),
            );
            draw_bevel_rect(
                ui.painter(),
                hdr,
                Color32::from_rgb(24, 128, 54),
                true,
                false,
            );
            ui.painter().text(
                Pos2::new(hdr.left() + 8.0, hdr.center().y),
                Align2::LEFT_CENTER,
                "BigDev Studio // DESAFIO CONCLUIDO!",
                FontId::new(11.5, FontFamily::Monospace),
                text_light,
            );

            let body_rect = Rect::from_min_max(
                Pos2::new(modal_rect.left() + 12.0, hdr.bottom() + 10.0),
                Pos2::new(modal_rect.right() - 12.0, modal_rect.bottom() - 10.0),
            );
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(body_rect), |ui| {
                ui.label(
                    RichText::new(format!("Sinal validado em '{}'!", info.title))
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(text_dark),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(format!(
                        "Linhas de codigo: {}\nCiclos executados: {} / {MAX_CYCLES}\nProgresso salvo em /sys/dev_progress.json",
                        info.lines_used, info.cycles_used
                    ))
                    .monospace()
                    .size(10.5)
                    .color(text_dark),
                );
                ui.add_space(10.0);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if retro_button(ui, "Fechar", Vec2::new(84.0, 24.0), false).clicked() {
                        self.solved_modal = None;
                    }
                    if let Some(next_id) = next_challenge_id(&info.challenge_id, &challenges_list) {
                        if retro_button(ui, "Proximo Desafio ->", Vec2::new(146.0, 24.0), false)
                            .clicked()
                        {
                            self.select_challenge(&next_id, kernel);
                        }
                    }
                });
            });
            let _ = surface_dark;
        }
    }

    fn ensure_vm(
        &mut self,
        challenge: &crate::kernel::dev_challenges::DevChallenge,
        kernel: &mut BigKernel,
    ) -> bool {
        if self.vm.is_some() {
            return true;
        }
        match Big86Program::compile(&self.code_buffer) {
            Ok(prog) => {
                self.vm = Some(Big86Vm::new(prog, challenge.input_stream.clone()));
                self.is_error = false;
                true
            }
            Err(err) => {
                self.is_error = true;
                self.status_line = format!("Erro de compilacao: {err}");
                kernel.emit(KernelEvent::DevChallengeFailed {
                    challenge_id: challenge.id.clone(),
                    reason: err,
                });
                false
            }
        }
    }

    fn run_all(
        &mut self,
        challenge: &crate::kernel::dev_challenges::DevChallenge,
        kernel: &mut BigKernel,
    ) {
        self.vm = None;
        if !self.ensure_vm(challenge, kernel) {
            return;
        }
        let outcome = self.vm.as_mut().unwrap().run_to_completion();
        self.evaluate_outcome(outcome, challenge, kernel);
    }

    fn step_once(
        &mut self,
        challenge: &crate::kernel::dev_challenges::DevChallenge,
        kernel: &mut BigKernel,
    ) {
        if self.vm.as_ref().is_some_and(|v| v.halted) {
            self.vm = None;
        }
        if !self.ensure_vm(challenge, kernel) {
            return;
        }
        let outcome = self.vm.as_mut().unwrap().step();
        match outcome {
            StepOutcome::Running => {
                let vm = self.vm.as_ref().unwrap();
                self.is_error = false;
                self.status_line = format!(
                    "Ciclo {} executado (ACC={}, DAT={}, OUT={:?}).",
                    vm.cycles, vm.acc, vm.dat, vm.output
                );
            }
            done => self.evaluate_outcome(done, challenge, kernel),
        }
    }

    fn evaluate_outcome(
        &mut self,
        outcome: StepOutcome,
        challenge: &crate::kernel::dev_challenges::DevChallenge,
        kernel: &mut BigKernel,
    ) {
        match outcome {
            StepOutcome::Error(reason) => {
                self.is_error = true;
                self.status_line = reason.clone();
                kernel.emit(KernelEvent::DevChallengeFailed {
                    challenge_id: challenge.id.clone(),
                    reason,
                });
            }
            StepOutcome::Halted => {
                let Some(vm) = self.vm.as_ref() else {
                    return;
                };
                if vm.output == challenge.expected_output {
                    let lines_used = vm.program.code_lines();
                    let cycles_used = vm.cycles;
                    self.is_error = false;
                    self.status_line = format!(
                        "SUCESSO! Saida validada em {lines_used} linhas e {cycles_used} ciclos."
                    );
                    kernel.solve_dev_challenge(
                        &challenge.id,
                        lines_used,
                        cycles_used,
                        &self.code_buffer,
                    );
                    self.solved_modal = Some(SolvedModalInfo {
                        challenge_id: challenge.id.clone(),
                        title: challenge.title.clone(),
                        lines_used,
                        cycles_used,
                    });
                } else {
                    let reason = format!(
                        "Saida divergente: esperado {:?}, obtido {:?}.",
                        challenge.expected_output, vm.output
                    );
                    self.is_error = true;
                    self.status_line = reason.clone();
                    kernel.emit(KernelEvent::DevChallengeFailed {
                        challenge_id: challenge.id.clone(),
                        reason,
                    });
                }
            }
            StepOutcome::Running => {}
        }
    }
}

fn next_challenge_id(current: &str, list: &[(String, String, bool)]) -> Option<String> {
    let pos = list.iter().position(|(id, _, _)| id == current)?;
    list.get(pos + 1).map(|(id, _, _)| id.clone())
}

fn draw_lcd_register(ui: &mut Ui, width: f32, label: &str, value: &str, color: Color32) {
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
        FontId::new(15.0, FontFamily::Monospace),
        color,
    );
}

fn show_bigasm_manual(ui: &mut Ui, surface_light: Color32, text_dark: Color32) {
    let rect = ui.available_rect_before_wrap();
    let (box_rect, _) = ui.allocate_exact_size(
        Vec2::new(rect.width().max(400.0), rect.height().max(300.0)),
        Sense::hover(),
    );
    draw_bevel_rect(ui.painter(), box_rect, surface_light, false, true);

    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(box_rect.shrink(12.0)), |ui| {
        ScrollArea::vertical()
            .id_salt("bigasm_manual_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(
                    RichText::new("MANUAL DE REFERENCIA RAPIDA — MICROCONTROLADOR Big86 (BigASM)")
                        .monospace()
                        .strong()
                        .size(12.5)
                        .color(text_dark),
                );
                ui.add_space(6.0);
                ui.label(
                    RichText::new(
                        "REGISTRADORES:\n\
                         - ACC : Acumulador principal (recebe resultados de ADD e SUB).\n\
                         - DAT : Registrador auxiliar de backup.\n\
                         - IN  : Le o proximo inteiro da fila de entrada (encerra o chip se acabar).\n\
                         - OUT : Envia um inteiro para a fila de saida.\n\n\
                         INSTRUCOES:\n\
                         - MOV <src> <dst> : Copia valor (ACC, DAT, IN ou inteiro) para ACC, DAT ou OUT.\n\
                         - ADD <src>       : Soma <src> em ACC (ACC = ACC + src).\n\
                         - SUB <src>       : Subtrai <src> de ACC (ACC = ACC - src).\n\
                         - SAV             : Copia ACC para DAT.\n\
                         - SWP             : Troca os valores de ACC e DAT.\n\
                         - JMP <label>     : Pula incondicionalmente para <label>.\n\
                         - JEZ <label>     : Pula para <label> se ACC == 0.\n\
                         - JNZ <label>     : Pula para <label> se ACC != 0.\n\
                         - JGZ <label>     : Pula para <label> se ACC > 0.\n\
                         - JLZ <label>     : Pula para <label> se ACC < 0.\n\
                         - NOP             : Nao faz nada (consome 1 ciclo).\n\n\
                         SINTAXE & LIMITES:\n\
                         - Labels terminam com dois-pontos (ex: 'loop:').\n\
                         - Comentarios comecam com ponto-e-virgula (ex: '; dobra o valor').\n\
                         - Limite de seguranca: 500 ciclos por execucao (protecao contra loop infinito).",
                    )
                    .monospace()
                    .size(11.0)
                    .color(text_dark),
                );
            });
    });
    let _ = CornerRadius::ZERO;
}
