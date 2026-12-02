use std::time::Duration;

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Stroke, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::resources::KillProcessOutcome;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MonitorTab {
    Performance,
    Processes,
}

/// Estado da janela nativa do **BigMonitor 97** (Monitor de Recursos e Processos).
pub struct ResourceMonitorState {
    active_tab: MonitorTab,
    selected_pid: Option<u32>,
    status_message: String,
    blocked_kill_modal: Option<String>,
}

impl Default for ResourceMonitorState {
    fn default() -> Self {
        Self {
            active_tab: MonitorTab::Performance,
            selected_pid: None,
            status_message: "Monitoramento em tempo real ativo (amostragem: 500 ms).".to_string(),
            blocked_kill_modal: None,
        }
    }
}

impl ResourceMonitorState {
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        // Atualiza a cada 500 ms apenas enquanto o BigMonitor 97 estiver aberto
        ui.ctx().request_repaint_after(Duration::from_millis(500));

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);

        let overloaded = kernel.resources.is_overloaded();
        let pulse_on = ((ui.ctx().input(|i| i.time) * 2.0) as u64) % 2 == 0;

        // Cabeçalho compacto com estado geral da máquina
        ui.horizontal(|ui| {
            let tab_perf = self.active_tab == MonitorTab::Performance;
            let tab_proc = self.active_tab == MonitorTab::Processes;
            if retro_button(ui, "Desempenho (Graficos)", Vec2::new(166.0, 24.0), tab_perf).clicked()
            {
                self.active_tab = MonitorTab::Performance;
            }
            if retro_button(
                ui,
                &format!("Processos ({})", kernel.resources.processes.len()),
                Vec2::new(134.0, 24.0),
                tab_proc,
            )
            .clicked()
            {
                self.active_tab = MonitorTab::Processes;
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (badge_rect, _) =
                    ui.allocate_exact_size(Vec2::new(188.0, 22.0), Sense::hover());
                let (bg, fg, label) = if overloaded {
                    let bg = if pulse_on {
                        Color32::from_rgb(180, 28, 28)
                    } else {
                        Color32::from_rgb(140, 74, 12)
                    };
                    (bg, Color32::from_rgb(255, 240, 180), "! SISTEMA SOBRECARREGADO !")
                } else {
                    (
                        Color32::from_rgb(12, 46, 18),
                        Color32::from_rgb(90, 255, 110),
                        "STATUS: OPERACAO NORMAL",
                    )
                };
                draw_bevel_rect(ui.painter(), badge_rect, bg, false, true);
                ui.painter().text(
                    badge_rect.center(),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::new(10.0, FontFamily::Monospace),
                    fg,
                );
            });
        });

        ui.add_space(6.0);

        // Corpo principal conforme a aba ativa
        match self.active_tab {
            MonitorTab::Performance => {
                self.show_performance_tab(ui, kernel, overloaded, pulse_on, text_dark);
            }
            MonitorTab::Processes => {
                self.show_processes_tab(
                    ui,
                    kernel,
                    surface,
                    surface_light,
                    surface_dark,
                    title_active,
                    text_dark,
                    text_light,
                );
            }
        }

        // Modal retrô de bloqueio quando o usuário tenta encerrar um processo vital
        if let Some(msg) = self.blocked_kill_modal.clone() {
            ui.add_space(4.0);
            let modal_w = ui.available_width().max(260.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(modal_w, 72.0), Sense::hover());
            draw_bevel_rect(ui.painter(), rect, Color32::from_rgb(168, 36, 36), true, true);
            let inner = rect.shrink(6.0);
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new("ACESSO NEGADO // PROTECAO DO BIGKERNEL")
                                .monospace()
                                .strong()
                                .size(11.0)
                                .color(Color32::from_rgb(255, 232, 160)),
                        );
                        ui.label(
                            RichText::new(msg)
                                .monospace()
                                .size(10.5)
                                .color(Color32::WHITE),
                        );
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if retro_button(ui, "OK", Vec2::new(54.0, 24.0), false).clicked() {
                            self.blocked_kill_modal = None;
                        }
                    });
                });
            });
        }
    }

    fn show_performance_tab(
        &self,
        ui: &mut Ui,
        kernel: &BigKernel,
        overloaded: bool,
        pulse_on: bool,
        text_dark: Color32,
    ) {
        let res = &kernel.resources;
        let width = ui.available_width().max(280.0);

        // 1. Gráfico de Uso de CPU (%)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Uso de CPU: {:5.1}%", res.cpu_usage))
                    .monospace()
                    .strong()
                    .size(11.5)
                    .color(text_dark),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("Historico: ultimos 60 ciclos")
                        .monospace()
                        .size(10.0)
                        .color(text_dark),
                );
            });
        });

        let cpu_color = if overloaded {
            if pulse_on {
                Color32::from_rgb(255, 56, 36)
            } else {
                Color32::from_rgb(255, 176, 24)
            }
        } else {
            Color32::from_rgb(0, 255, 0)
        };
        let cpu_values: Vec<f32> = res.cpu_history.iter().copied().collect();
        draw_oscilloscope_graph(
            ui,
            Vec2::new(width, 108.0),
            &cpu_values,
            100.0,
            cpu_color,
            if overloaded {
                Some("SISTEMA SOBRECARREGADO (>80% CPU)")
            } else {
                None
            },
            &format!("{:.0}%", res.cpu_usage),
        );

        ui.add_space(8.0);

        // 2. Gráfico de Memória Física (KB)
        let ram_pct = (res.ram_used_kb as f32 / res.ram_total_kb.max(1) as f32) * 100.0;
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Memoria Fisica: {} KB / {} KB ({:.1}%)",
                    res.ram_used_kb, res.ram_total_kb, ram_pct
                ))
                .monospace()
                .strong()
                .size(11.5)
                .color(text_dark),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new("64 MB EDO RAM")
                        .monospace()
                        .size(10.0)
                        .color(text_dark),
                );
            });
        });

        let ram_color = if ram_pct >= 80.0 {
            Color32::from_rgb(255, 176, 24)
        } else {
            Color32::from_rgb(0, 255, 0)
        };
        let ram_values: Vec<f32> = res.ram_history.iter().map(|v| *v as f32).collect();
        draw_oscilloscope_graph(
            ui,
            Vec2::new(width, 96.0),
            &ram_values,
            res.ram_total_kb as f32,
            ram_color,
            None,
            &format!("{} KB", res.ram_used_kb),
        );

        ui.add_space(10.0);

        // 3. Medidores de barra segmentada estilo LED para Disco (VFS) e Modem / Rede
        let half_w = ((width - 12.0) * 0.5).max(120.0);
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width(half_w);
                ui.label(
                    RichText::new(format!("Disco (VFS I/O): {:4.0}%", res.disk_io_activity))
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(text_dark),
                );
                draw_segmented_bar(
                    ui,
                    Vec2::new(half_w, 22.0),
                    res.disk_io_activity,
                    Color32::from_rgb(0, 235, 70),
                );
            });
            ui.add_space(10.0);
            ui.vertical(|ui| {
                ui.set_width(half_w);
                ui.label(
                    RichText::new(format!("Modem / Rede: {:4.0}%", res.network_activity))
                        .monospace()
                        .strong()
                        .size(11.0)
                        .color(text_dark),
                );
                draw_segmented_bar(
                    ui,
                    Vec2::new(half_w, 22.0),
                    res.network_activity,
                    Color32::from_rgb(40, 235, 220),
                );
            });
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_processes_tab(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        surface_light: Color32,
        surface_dark: Color32,
        title_active: Color32,
        text_dark: Color32,
        text_light: Color32,
    ) {
        let width = ui.available_width().max(300.0);

        // Cabeçalho chanfrado da tabela
        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
        draw_bevel_rect(ui.painter(), hdr_rect, surface_dark, true, true);
        let col_pid = hdr_rect.left() + 8.0;
        let col_name = hdr_rect.left() + 62.0;
        let col_cpu = hdr_rect.right() - 210.0;
        let col_ram = hdr_rect.right() - 140.0;
        let col_tag = hdr_rect.right() - 62.0;
        let hdr_font = FontId::new(11.0, FontFamily::Monospace);

        for (x, label) in [
            (col_pid, "PID"),
            (col_name, "Nome do Processo"),
            (col_cpu, "CPU %"),
            (col_ram, "Mem (KB)"),
            (col_tag, "Origem"),
        ] {
            ui.painter().text(
                Pos2::new(x, hdr_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                hdr_font.clone(),
                text_dark,
            );
        }

        // Lista rolável de processos em quadro chanfrado rebaixado
        let list_h = if self.blocked_kill_modal.is_some() {
            165.0
        } else {
            238.0
        };
        let (list_outer, _) = ui.allocate_exact_size(Vec2::new(width, list_h), Sense::hover());
        draw_bevel_rect(ui.painter(), list_outer, surface_light, false, true);

        let procs_snapshot = kernel.resources.processes.clone();
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_outer.shrink(3.0)), |ui| {
            ScrollArea::vertical()
                .id_salt("bigmonitor_proc_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let row_w = ui.available_width().max(260.0);
                    let row_font = FontId::new(11.0, FontFamily::Monospace);

                    for proc_item in &procs_snapshot {
                        let is_selected = self.selected_pid == Some(proc_item.pid);
                        let (row_rect, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 21.0), Sense::click());

                        let (row_bg, row_fg) = if is_selected {
                            (title_active, text_light)
                        } else if proc_item.is_narrative {
                            (Color32::from_rgb(76, 20, 20), Color32::from_rgb(255, 210, 120))
                        } else {
                            (surface_light, text_dark)
                        };

                        ui.painter()
                            .rect_filled(row_rect, CornerRadius::ZERO, row_bg);

                        let r_pid = row_rect.left() + 5.0;
                        let r_name = row_rect.left() + 59.0;
                        let r_cpu = row_rect.right() - 207.0;
                        let r_ram = row_rect.right() - 137.0;
                        let r_tag = row_rect.right() - 59.0;

                        let tag = if proc_item.is_narrative {
                            "SUSPEITO"
                        } else if !proc_item.can_kill {
                            "SISTEMA"
                        } else {
                            "APP"
                        };

                        ui.painter().text(
                            Pos2::new(r_pid, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{:>4}", proc_item.pid),
                            row_font.clone(),
                            row_fg,
                        );
                        ui.painter().text(
                            Pos2::new(r_name, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            &proc_item.name,
                            row_font.clone(),
                            row_fg,
                        );
                        ui.painter().text(
                            Pos2::new(r_cpu, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{:5.1}%", proc_item.cpu_percent),
                            row_font.clone(),
                            row_fg,
                        );
                        ui.painter().text(
                            Pos2::new(r_ram, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            format!("{:>6}", proc_item.ram_kb),
                            row_font.clone(),
                            row_fg,
                        );
                        ui.painter().text(
                            Pos2::new(r_tag, row_rect.center().y),
                            Align2::LEFT_CENTER,
                            tag,
                            row_font.clone(),
                            row_fg,
                        );

                        if resp.clicked() {
                            self.selected_pid = Some(proc_item.pid);
                        }
                    }
                });
        });

        ui.add_space(6.0);

        // Barra inferior de ações e status
        ui.horizontal(|ui| {
            let kill_enabled = self.selected_pid.is_some();
            if ui
                .add_enabled_ui(kill_enabled, |ui| {
                    retro_button(ui, "Finalizar Tarefa", Vec2::new(142.0, 26.0), false)
                })
                .inner
                .clicked()
            {
                if let Some(pid) = self.selected_pid {
                    match kernel.kill_simulated_process(pid) {
                        KillProcessOutcome::ProtectedSystemProcess { pid, name } => {
                            self.blocked_kill_modal = Some(format!(
                                "Nao e possivel encerrar '{name}' (PID {pid}). Este e um processo vital do BigOS."
                            ));
                            self.status_message = format!(
                                "Bloqueado: '{name}' (PID {pid}) protegido pelo kernel."
                            );
                        }
                        KillProcessOutcome::NarrativeProcessKilled { pid, name, .. } => {
                            self.selected_pid = None;
                            self.blocked_kill_modal = None;
                            self.status_message = format!(
                                "Processo suspeito '{name}' (PID {pid}) encerrado! Carga normalizada."
                            );
                        }
                        KillProcessOutcome::AppProcessKilled { pid, name, .. } => {
                            self.selected_pid = None;
                            self.blocked_kill_modal = None;
                            self.status_message =
                                format!("Tarefa '{name}' (PID {pid}) finalizada.");
                        }
                        KillProcessOutcome::NotFound => {
                            self.selected_pid = None;
                            self.status_message = "Processo nao encontrado.".to_string();
                        }
                    }
                }
            }

            let status_w = ui.available_width().max(120.0);
            let (st_rect, _) = ui.allocate_exact_size(Vec2::new(status_w, 26.0), Sense::hover());
            draw_bevel_rect(ui.painter(), st_rect, surface, false, true);
            ui.painter().text(
                Pos2::new(st_rect.left() + 8.0, st_rect.center().y),
                Align2::LEFT_CENTER,
                &self.status_message,
                FontId::new(10.5, FontFamily::Monospace),
                text_dark,
            );
        });
    }
}

/// Desenha um gráfico retrô estilo osciloscópio CRT (`#000000` + grade `#002200` + traço fósforo).
fn draw_oscilloscope_graph(
    ui: &mut Ui,
    size: Vec2,
    values: &[f32],
    max_val: f32,
    line_color: Color32,
    warning_banner: Option<&str>,
    value_label: &str,
) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    draw_bevel_rect(painter, rect, Color32::BLACK, false, true);

    let plot = rect.shrink(3.0);
    let grid_color = Color32::from_rgb(0, 34, 0); // #002200
    let grid_stroke = Stroke::new(1.0_f32, grid_color);

    // Linhas horizontais da grade (25%, 50%, 75%)
    for i in 1..4 {
        let y = plot.top() + plot.height() * (i as f32 / 4.0);
        painter.line_segment([Pos2::new(plot.left(), y), Pos2::new(plot.right(), y)], grid_stroke);
    }
    // Linhas verticais da grade
    let v_step = 24.0;
    let mut x = plot.left() + v_step;
    while x < plot.right() {
        painter.line_segment([Pos2::new(x, plot.top()), Pos2::new(x, plot.bottom())], grid_stroke);
        x += v_step;
    }

    // Curva principal em verde fósforo (ou âmbar/vermelho em sobrecarga)
    if values.len() >= 2 && max_val > 0.0 {
        let count = values.len();
        let dx = plot.width() / (count - 1) as f32;
        let line_stroke = Stroke::new(1.6_f32, line_color);
        let fill_stroke = Stroke::new(
            1.0_f32,
            Color32::from_rgba_unmultiplied(line_color.r(), line_color.g(), line_color.b(), 36),
        );

        let mut prev_pos: Option<Pos2> = None;
        for (i, &val) in values.iter().enumerate() {
            let norm = (val / max_val).clamp(0.0, 1.0);
            let px = plot.left() + i as f32 * dx;
            let py = plot.bottom() - norm * (plot.height() - 4.0) - 2.0;
            let pos = Pos2::new(px, py);

            // Haste vertical sutil sob a linha para dar textura retrô
            painter.line_segment([Pos2::new(px, plot.bottom()), pos], fill_stroke);
            if let Some(prev) = prev_pos {
                painter.line_segment([prev, pos], line_stroke);
            }
            prev_pos = Some(pos);
        }
    }

    // Leitura numérica no canto superior direito
    painter.text(
        Pos2::new(plot.right() - 6.0, plot.top() + 5.0),
        Align2::RIGHT_TOP,
        value_label,
        FontId::new(11.0, FontFamily::Monospace),
        line_color,
    );

    // Aviso pulsante em caso de sobrecarga (>80%)
    if let Some(banner) = warning_banner {
        painter.text(
            Pos2::new(plot.left() + 6.0, plot.top() + 5.0),
            Align2::LEFT_TOP,
            banner,
            FontId::new(10.5, FontFamily::Monospace),
            line_color,
        );
    }
}

/// Medidor de barra segmentada estilo LED / `gr_osview`.
fn draw_segmented_bar(ui: &mut Ui, size: Vec2, percent: f32, base_color: Color32) {
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let painter = ui.painter();
    draw_bevel_rect(painter, rect, Color32::BLACK, false, true);

    let inner = rect.shrink(3.0);
    let segments = 20usize;
    let gap = 2.0_f32;
    let seg_w = ((inner.width() - gap * (segments as f32 - 1.0)) / segments as f32).max(2.0);
    let active_segments = ((percent.clamp(0.0, 100.0) / 100.0) * segments as f32).round() as usize;

    for i in 0..segments {
        let x = inner.left() + i as f32 * (seg_w + gap);
        let seg_rect = Rect::from_min_size(Pos2::new(x, inner.top()), Vec2::new(seg_w, inner.height()));
        let fill = if i < active_segments {
            let ratio = (i + 1) as f32 / segments as f32;
            if ratio >= 0.85 {
                Color32::from_rgb(240, 48, 36)
            } else if ratio >= 0.65 {
                Color32::from_rgb(245, 190, 28)
            } else {
                base_color
            }
        } else {
            Color32::from_rgb(10, 34, 14)
        };
        painter.rect_filled(seg_rect, CornerRadius::ZERO, fill);
    }
}
