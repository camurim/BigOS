use chrono::Local;
use egui::{
    Align2, Area, Context, CornerRadius, FontFamily, FontId, Id, Order, Pos2, Rect, Sense, Stroke,
    TopBottomPanel, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::SystemCommand;
use crate::kernel::process::AppKind;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, app_icon_texture, draw_bevel_rect, retro_button};

pub const TASKBAR_HEIGHT: f32 = 34.0;

/// Estado do menu flutuante lateral estilo SGI IRIX Toolchest.
pub struct ToolchestState {
    pub pos: Pos2,
    pub collapsed: bool,
}

impl Default for ToolchestState {
    fn default() -> Self {
        Self {
            pos: Pos2::new(14.0, 16.0),
            collapsed: false,
        }
    }
}

impl ToolchestState {
    /// Renderiza o menu flutuante estilo SGI IRIX Toolchest.
    pub fn show(&mut self, ctx: &Context, desktop_rect: Rect, kernel: &mut BigKernel) {
        let width = 166.0;
        let header_h = 24.0;
        let item_h = 26.0;
        let item_count = 7;
        let height = if self.collapsed {
            header_h + 6.0
        } else {
            header_h + 8.0 + (item_count as f32) * (item_h + 3.0) + 6.0
        };

        // Mantém o Toolchest dentro da área visível
        self.pos.x = self
            .pos
            .x
            .clamp(desktop_rect.left() + 4.0, (desktop_rect.right() - width - 4.0).max(4.0));
        self.pos.y = self
            .pos
            .y
            .clamp(desktop_rect.top() + 4.0, (desktop_rect.bottom() - height - 4.0).max(4.0));

        Area::new(Id::new("bigos_toolchest"))
            .order(Order::Middle)
            .fixed_pos(self.pos)
            .show(ctx, |ui| {
                let panel_rect = Rect::from_min_size(self.pos, Vec2::new(width, height));
                ui.allocate_rect(panel_rect, Sense::hover());

                let app = active_appearance(ui.ctx());
                let surface = SystemAppearance::color(app.surface);
                let surface_light = SystemAppearance::color(app.surface_light);
                let surface_dark = SystemAppearance::color(app.surface_dark);
                let title_active = SystemAppearance::color(app.title_active);
                let text_dark = SystemAppearance::color(app.text_dark);
                let text_light = SystemAppearance::color(app.text_light);

                let painter = ui.painter().clone();
                draw_bevel_rect(&painter, panel_rect, surface, true, true);

                // Barra de título do Toolchest (arrastável)
                let title_rect = Rect::from_min_size(
                    Pos2::new(panel_rect.left() + 3.0, panel_rect.top() + 3.0),
                    Vec2::new(width - 6.0, header_h),
                );
                let toggle_rect = Rect::from_min_size(
                    Pos2::new(title_rect.right() - 20.0, title_rect.top() + 3.0),
                    Vec2::new(17.0, 17.0),
                );
                let drag_rect = Rect::from_min_max(
                    title_rect.min,
                    Pos2::new(toggle_rect.left() - 2.0, title_rect.bottom()),
                );

                draw_bevel_rect(&painter, title_rect, title_active, true, false);
                painter.text(
                    Pos2::new(title_rect.left() + 7.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    "Toolchest",
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let drag_resp = ui.allocate_rect(drag_rect, Sense::drag());
                if drag_resp.dragged() {
                    self.pos += drag_resp.drag_delta();
                }

                let toggle_resp = ui.allocate_rect(toggle_rect, Sense::click());
                draw_bevel_rect(
                    &painter,
                    toggle_rect,
                    surface,
                    !toggle_resp.is_pointer_button_down_on(),
                    true,
                );
                painter.text(
                    toggle_rect.center(),
                    Align2::CENTER_CENTER,
                    if self.collapsed { "+" } else { "-" },
                    FontId::new(11.0, FontFamily::Monospace),
                    text_dark,
                );
                if toggle_resp.clicked() {
                    self.collapsed = !self.collapsed;
                }

                if !self.collapsed {
                    let entries: [(&str, SystemCommand); 7] = [
                        ("Terminal", SystemCommand::OpenApp(AppKind::Terminal)),
                        (
                            "Arquivos",
                            SystemCommand::OpenApp(AppKind::file_manager_home()),
                        ),
                        ("BigMail", SystemCommand::OpenApp(AppKind::MailClient)),
                        (
                            "LEIA-ME.txt",
                            SystemCommand::OpenFile("/home/usuario/LEIA-ME.txt".to_string()),
                        ),
                        ("Assistente Big", SystemCommand::OpenApp(AppKind::Assistant)),
                        ("Aparencia", SystemCommand::OpenApp(AppKind::Settings)),
                        ("Organizar", SystemCommand::ArrangeWindows),
                    ];

                    let mut y = title_rect.bottom() + 6.0;
                    for (label, command) in entries {
                        let btn_rect = Rect::from_min_size(
                            Pos2::new(panel_rect.left() + 6.0, y),
                            Vec2::new(width - 12.0, item_h),
                        );
                        let resp = ui.allocate_rect(btn_rect, Sense::click());
                        let pressed = resp.is_pointer_button_down_on();
                        let fill = if pressed {
                            surface_dark
                        } else if resp.hovered() {
                            surface_light
                        } else {
                            surface
                        };
                        draw_bevel_rect(&painter, btn_rect, fill, !pressed, true);

                        // Pequeno marcador retrô à direita (estilo menu IRIX)
                        let marker = Rect::from_min_size(
                            Pos2::new(btn_rect.right() - 12.0, btn_rect.center().y - 3.0),
                            Vec2::new(6.0, 6.0),
                        );
                        painter.rect_filled(marker, CornerRadius::ZERO, title_active);

                        let offset = if pressed {
                            Vec2::new(1.0, 1.0)
                        } else {
                            Vec2::ZERO
                        };
                        painter.text(
                            Pos2::new(btn_rect.left() + 8.0, btn_rect.center().y) + offset,
                            Align2::LEFT_CENTER,
                            label,
                            FontId::new(12.0, FontFamily::Monospace),
                            text_dark,
                        );

                        if resp.clicked() {
                            kernel.dispatch(command);
                        }
                        y += item_h + 3.0;
                    }
                }
            });
    }
}

/// Barra inferior retrô estilo CDE / Amiga Workbench com Menu Iniciar, lista de janelas e relógio.
/// Retorna `(clicked_start, start_button_rect)`.
pub fn show_taskbar(
    ctx: &Context,
    kernel: &mut BigKernel,
    start_menu_open: bool,
) -> (bool, Rect) {
    let mut start_clicked = false;
    let mut start_rect = Rect::NOTHING;

    let app = active_appearance(ctx);
    let surface = SystemAppearance::color(app.surface);
    let surface_light = SystemAppearance::color(app.surface_light);
    let surface_dark = SystemAppearance::color(app.surface_dark);
    let text_dark = SystemAppearance::color(app.text_dark);

    TopBottomPanel::bottom("bigos_taskbar")
        .exact_height(TASKBAR_HEIGHT)
        .frame(egui::Frame::NONE.fill(surface))
        .show(ctx, |ui| {
            let rect = ui.max_rect();
            draw_bevel_rect(ui.painter(), rect, surface, true, true);

            ui.allocate_new_ui(
                egui::UiBuilder::new().max_rect(rect.shrink2(Vec2::new(6.0, 4.0))),
                |ui| {
                    ui.horizontal_centered(|ui| {
                        // Botão principal "BigOS" (Menu Iniciar) com mini-ícone oficial
                        let (btn_rect, btn_resp) =
                            ui.allocate_exact_size(Vec2::new(86.0, 24.0), Sense::click());
                        start_rect = btn_rect;
                        let pressed = btn_resp.is_pointer_button_down_on() || start_menu_open;
                        let fill = if start_menu_open {
                            surface_dark
                        } else if btn_resp.is_pointer_button_down_on() {
                            surface_dark
                        } else if btn_resp.hovered() {
                            surface_light
                        } else {
                            surface
                        };
                        draw_bevel_rect(ui.painter(), btn_rect, fill, !pressed, true);
                        let offset = if pressed {
                            Vec2::new(1.0, 1.0)
                        } else {
                            Vec2::ZERO
                        };
                        if let Some(tex) = app_icon_texture(ui.ctx()) {
                            let icon_rect = Rect::from_min_size(
                                Pos2::new(btn_rect.left() + 5.0, btn_rect.top() + 3.0) + offset,
                                Vec2::new(18.0, 18.0),
                            );
                            ui.painter().image(
                                tex.id(),
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                egui::Color32::WHITE,
                            );
                        }
                        ui.painter().text(
                            Pos2::new(btn_rect.left() + 28.0, btn_rect.center().y) + offset,
                            Align2::LEFT_CENTER,
                            "BigOS",
                            FontId::new(12.5, FontFamily::Monospace),
                            text_dark,
                        );
                        if btn_resp.clicked() {
                            start_clicked = true;
                        }

                        draw_vertical_separator(ui);

                        // Botões das janelas abertas
                        let focused = kernel.processes.focused();
                        let windows_snapshot: Vec<_> = kernel
                            .processes
                            .windows()
                            .iter()
                            .map(|w| (w.id, w.title.clone(), w.minimized))
                            .collect();

                        for (id, title, minimized) in windows_snapshot {
                            let is_active = focused == Some(id) && !minimized;
                            let short_title = if title.chars().count() > 18 {
                                let truncated: String = title.chars().take(16).collect();
                                format!("{truncated}..")
                            } else {
                                title
                            };
                            let label = if minimized {
                                format!("[{short_title}]")
                            } else {
                                short_title
                            };

                            if retro_button(ui, &label, Vec2::new(110.0, 24.0), is_active).clicked()
                            {
                                if is_active {
                                    kernel.dispatch(SystemCommand::ToggleMinimizeWindow(id));
                                } else {
                                    kernel.dispatch(SystemCommand::FocusWindow(id));
                                }
                            }
                        }

                        // Lado direito: atalho do assistente Big + relógio digital em baixo relevo
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let now = Local::now().format("%H:%M:%S").to_string();
                            let clock_size = Vec2::new(78.0, 24.0);
                            let (clock_rect, _) = ui.allocate_exact_size(clock_size, Sense::hover());
                            draw_bevel_rect(
                                ui.painter(),
                                clock_rect,
                                surface_dark,
                                false,
                                true,
                            );
                            ui.painter().text(
                                clock_rect.center(),
                                Align2::CENTER_CENTER,
                                now,
                                FontId::new(12.5, FontFamily::Monospace),
                                text_dark,
                            );

                            // Mini-medidor clicável de CPU ao lado do relógio (abre o BigMonitor 97)
                            let (cpu_rect, cpu_resp) =
                                ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
                            draw_bevel_rect(
                                ui.painter(),
                                cpu_rect,
                                egui::Color32::BLACK,
                                false,
                                true,
                            );
                            let plot = cpu_rect.shrink(3.0);
                            let overloaded = kernel.resources.is_overloaded();
                            let bar_color = if overloaded {
                                egui::Color32::from_rgb(255, 56, 36)
                            } else if kernel.resources.cpu_usage >= 50.0 {
                                egui::Color32::from_rgb(245, 196, 32)
                            } else {
                                egui::Color32::from_rgb(0, 255, 0)
                            };
                            let samples = &kernel.resources.cpu_history;
                            let sample_count = samples.len().min(18);
                            if sample_count > 0 {
                                let start = samples.len() - sample_count;
                                let bar_w = (plot.width() / sample_count as f32).max(1.0);
                                for (idx, val) in samples.iter().skip(start).enumerate() {
                                    let h = ((val.clamp(0.0, 100.0) / 100.0) * plot.height())
                                        .max(1.0);
                                    let x = plot.left() + idx as f32 * bar_w;
                                    let bar = Rect::from_min_max(
                                        Pos2::new(x, plot.bottom() - h),
                                        Pos2::new((x + bar_w - 0.5).max(x + 1.0), plot.bottom()),
                                    );
                                    ui.painter().rect_filled(bar, CornerRadius::ZERO, bar_color);
                                }
                            }
                            if cpu_resp
                                .on_hover_text(format!(
                                    "BigMonitor 97 — CPU: {:.1}% | RAM: {} / {} KB (Clique para abrir)",
                                    kernel.resources.cpu_usage,
                                    kernel.resources.ram_used_kb,
                                    kernel.resources.ram_total_kb
                                ))
                                .clicked()
                            {
                                kernel.dispatch(SystemCommand::OpenApp(AppKind::ResourceMonitor));
                            }

                            // Indicador clicável de saldo BigBucks (abre BigMoney 97)
                            let bal_text = crate::kernel::finance::format_bigbucks(kernel.finance.balance);
                            let (bal_rect, bal_resp) =
                                ui.allocate_exact_size(Vec2::new(82.0, 24.0), Sense::click());
                            let bal_fill = if bal_resp.hovered() {
                                surface_light
                            } else {
                                surface_dark
                            };
                            draw_bevel_rect(ui.painter(), bal_rect, bal_fill, false, true);
                            let bal_color = if kernel.finance.balance <= 40.0 {
                                egui::Color32::from_rgb(210, 44, 44)
                            } else if app.dark_mode {
                                egui::Color32::from_rgb(122, 234, 148)
                            } else {
                                egui::Color32::from_rgb(18, 96, 48)
                            };
                            ui.painter().text(
                                bal_rect.center(),
                                Align2::CENTER_CENTER,
                                &bal_text,
                                FontId::new(10.5, FontFamily::Monospace),
                                bal_color,
                            );
                            if bal_resp
                                .on_hover_text(format!(
                                    "BigMoney 97 — Conta {} | Saldo: {} (Clique para abrir)",
                                    kernel.finance.account_number, bal_text
                                ))
                                .clicked()
                            {
                                kernel.dispatch(SystemCommand::OpenApp(AppKind::Finance));
                            }

                            // Indicador piscante de glitch narrativo (clique abre o BigDefender 97)
                            if kernel.antivirus.system_glitched {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(220));
                                let glitch_blink =
                                    ((ui.ctx().input(|i| i.time) * 4.0) as u64) % 2 == 0;
                                let (g_rect, g_resp) =
                                    ui.allocate_exact_size(Vec2::new(76.0, 24.0), Sense::click());
                                let g_bg = if glitch_blink {
                                    egui::Color32::from_rgb(176, 36, 36)
                                } else {
                                    egui::Color32::from_rgb(64, 18, 18)
                                };
                                draw_bevel_rect(ui.painter(), g_rect, g_bg, true, true);
                                ui.painter().text(
                                    g_rect.center(),
                                    Align2::CENTER_CENTER,
                                    "!GLITCH!",
                                    FontId::new(10.5, FontFamily::Monospace),
                                    egui::Color32::from_rgb(255, 232, 160),
                                );
                                if g_resp
                                    .on_hover_text(
                                        "Anomalia detectada no sistema! Clique para abrir o BigDefender 97",
                                    )
                                    .clicked()
                                {
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::Antivirus));
                                }
                            }

                            // Notificação visual retrô: envelope piscante ao lado do relógio quando chega e-mail novo
                            if kernel.has_new_mail_notification {
                                ui.ctx().request_repaint_after(std::time::Duration::from_millis(350));
                                let blink_on = ((ui.ctx().input(|i| i.time) * 2.4) as u64) % 2 == 0;
                                let (env_rect, env_resp) =
                                    ui.allocate_exact_size(Vec2::new(28.0, 24.0), Sense::click());
                                let env_bg = if blink_on {
                                    SystemAppearance::color(app.accent)
                                } else {
                                    surface_light
                                };
                                draw_bevel_rect(ui.painter(), env_rect, env_bg, true, true);
                                let inner = env_rect.shrink(4.0);
                                let stroke = Stroke::new(1.2_f32, text_dark);
                                ui.painter().rect_stroke(
                                    inner,
                                    CornerRadius::ZERO,
                                    stroke,
                                    egui::StrokeKind::Inside,
                                );
                                ui.painter().line_segment(
                                    [inner.left_top(), inner.center()],
                                    stroke,
                                );
                                ui.painter().line_segment(
                                    [inner.right_top(), inner.center()],
                                    stroke,
                                );
                                if env_resp
                                    .on_hover_text("Novo correio no BigMail! Clique para abrir")
                                    .clicked()
                                {
                                    kernel.has_new_mail_notification = false;
                                    kernel.dispatch(SystemCommand::OpenApp(AppKind::MailClient));
                                }
                            }

                            if retro_button(ui, "Big AI", Vec2::new(66.0, 24.0), false).clicked() {
                                kernel.dispatch(SystemCommand::OpenApp(AppKind::Assistant));
                            }
                        });
                    });
                },
            );
        });

    (start_clicked, start_rect)
}

fn draw_vertical_separator(ui: &mut Ui) {
    let app = active_appearance(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(Vec2::new(6.0, 22.0), Sense::hover());
    let x = rect.center().x;
    ui.painter().line_segment(
        [Pos2::new(x - 1.0, rect.top()), Pos2::new(x - 1.0, rect.bottom())],
        Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_shadow)),
    );
    ui.painter().line_segment(
        [Pos2::new(x + 1.0, rect.top()), Pos2::new(x + 1.0, rect.bottom())],
        Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_light)),
    );
}
