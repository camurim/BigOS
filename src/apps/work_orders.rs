use egui::{Color32, CornerRadius, Frame, RichText, ScrollArea, Stroke, StrokeKind, Ui, Vec2};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::SystemCommand;
use crate::kernel::process::AppKind;
use crate::kernel::work_orders::{WorkOrder, WorkOrderStatus, WORK_ORDERS_VFS_PATH};
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum FilterTab {
    #[default]
    All,
    Active,
    Submitted,
    Completed,
    Rejected,
}

impl FilterTab {
    fn matches(self, status: WorkOrderStatus) -> bool {
        match self {
            FilterTab::All => true,
            FilterTab::Active => status == WorkOrderStatus::Active,
            FilterTab::Submitted => status == WorkOrderStatus::Submitted,
            FilterTab::Completed => status == WorkOrderStatus::Completed,
            FilterTab::Rejected => status == WorkOrderStatus::Rejected,
        }
    }
}

/// Estado da janela retrô "Minhas Demandas / Quadro de Tarefas".
#[derive(Default)]
pub struct WorkOrdersState {
    filter: FilterTab,
    status_line: String,
}

impl WorkOrdersState {
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let accent = SystemAppearance::color(app.accent);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);
        let text_muted = SystemAppearance::color(app.text_muted);

        let total = kernel.work_orders.orders.len();
        let active_n = kernel.work_orders.active_count();

        // Cabeçalho com resumo e atalho para o BigMail
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("Quadro de Tarefas")
                    .strong()
                    .monospace()
                    .color(text_dark),
            );
            ui.label(
                RichText::new(format!("| Ativas: {active_n} / Total: {total}"))
                    .small()
                    .monospace()
                    .color(text_muted),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if retro_button(ui, "Abrir BigMail", Vec2::new(108.0, 22.0), false).clicked() {
                    kernel.dispatch(SystemCommand::OpenApp(AppKind::MailClient));
                    self.status_line = "BigMail aberto para enviar entregas.".to_string();
                }
            });
        });

        ui.add_space(4.0);

        // Abas de filtro por status
        ui.horizontal_wrapped(|ui| {
            let tabs = [
                (FilterTab::All, "Todas"),
                (FilterTab::Active, "Ativas"),
                (FilterTab::Submitted, "Enviadas"),
                (FilterTab::Completed, "Concluidas"),
                (FilterTab::Rejected, "Rejeitadas"),
            ];
            for (tab, label) in tabs {
                if retro_button(ui, label, Vec2::new(84.0, 22.0), self.filter == tab).clicked() {
                    self.filter = tab;
                }
            }
        });

        ui.add_space(5.0);

        // Lista de demandas filtradas
        let orders: Vec<WorkOrder> = kernel
            .work_orders
            .orders
            .iter()
            .filter(|o| self.filter.matches(o.status))
            .cloned()
            .collect();

        let footer_h = 22.0;
        let list_h = (ui.available_height() - footer_h - 6.0).max(120.0);

        let mut open_file_req: Option<String> = None;
        let mut open_mail_req = false;

        Frame::NONE
            .fill(surface_dark)
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::same(4))
            .show(ui, |ui| {
                ui.set_min_height(list_h);
                ui.set_max_height(list_h);

                ScrollArea::vertical()
                    .id_salt("bigtasks_orders_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if orders.is_empty() {
                            ui.add_space(16.0);
                            ui.label(
                                RichText::new("Nenhuma demanda encontrada neste filtro.")
                                    .monospace()
                                    .color(text_muted),
                            );
                            return;
                        }

                        for order in &orders {
                            let (badge_bg, badge_fg) = match order.status {
                                WorkOrderStatus::Active => (title_active, text_light),
                                WorkOrderStatus::Submitted => (accent, text_light),
                                WorkOrderStatus::Completed => (
                                    Color32::from_rgb(40, 128, 68),
                                    Color32::from_rgb(245, 250, 245),
                                ),
                                WorkOrderStatus::Rejected => (
                                    Color32::from_rgb(168, 48, 48),
                                    Color32::from_rgb(252, 244, 244),
                                ),
                            };

                            let card_frame = Frame::NONE
                                .fill(surface)
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(egui::Margin::same(8))
                                .stroke(Stroke::new(1.0_f32, surface_light));

                            let resp = card_frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(&order.title)
                                            .strong()
                                            .monospace()
                                            .color(text_dark),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            Frame::NONE
                                                .fill(badge_bg)
                                                .corner_radius(CornerRadius::ZERO)
                                                .inner_margin(egui::Margin::symmetric(6, 2))
                                                .show(ui, |ui| {
                                                    ui.label(
                                                        RichText::new(order.status.label())
                                                            .small()
                                                            .strong()
                                                            .monospace()
                                                            .color(badge_fg),
                                                    );
                                                });
                                        },
                                    );
                                });

                                ui.label(
                                    RichText::new(format!(
                                        "Solicitante: {} <{}>  |  ID: {}",
                                        order.client_name, order.client_email, order.id
                                    ))
                                    .small()
                                    .monospace()
                                    .color(text_muted),
                                );

                                ui.add_space(4.0);

                                // Caixa interna rebaixada com descrição
                                Frame::NONE
                                    .fill(input_bg)
                                    .corner_radius(CornerRadius::ZERO)
                                    .inner_margin(egui::Margin::same(6))
                                    .stroke(Stroke::new(
                                        1.0_f32,
                                        SystemAppearance::color(app.bevel_shadow),
                                    ))
                                    .show(ui, |ui| {
                                        ui.set_width(ui.available_width());
                                        ui.label(
                                            RichText::new(&order.description)
                                                .small()
                                                .monospace()
                                                .color(text_dark),
                                        );
                                    });

                                ui.add_space(5.0);

                                ui.horizontal_wrapped(|ui| {
                                    if let Some(hint) = &order.expected_filename_hint {
                                        ui.label(
                                            RichText::new(format!("Arquivo esperado: {hint}"))
                                                .small()
                                                .strong()
                                                .monospace()
                                                .color(title_active),
                                        );

                                        if let Some(found_path) =
                                            resolve_hint_in_vfs(kernel, hint)
                                        {
                                            if retro_button(
                                                ui,
                                                "Abrir Arquivo",
                                                Vec2::new(102.0, 20.0),
                                                false,
                                            )
                                            .clicked()
                                            {
                                                open_file_req = Some(found_path);
                                            }
                                        }
                                    }

                                    if retro_button(
                                        ui,
                                        "Responder no BigMail",
                                        Vec2::new(146.0, 20.0),
                                        false,
                                    )
                                    .clicked()
                                    {
                                        open_mail_req = true;
                                    }
                                });

                                if let Some(reward) = order.reward_amount {
                                    ui.add_space(3.0);
                                    ui.label(
                                        RichText::new(format!(
                                            "Honorarios: {}",
                                            crate::kernel::finance::format_bigbucks(reward)
                                        ))
                                        .small()
                                        .strong()
                                        .monospace()
                                        .color(Color32::from_rgb(36, 132, 68)),
                                    );
                                }

                                if !order.reward_or_note.trim().is_empty() {
                                    ui.add_space(3.0);
                                    ui.label(
                                        RichText::new(&order.reward_or_note)
                                            .small()
                                            .monospace()
                                            .color(text_muted),
                                    );
                                }
                            });

                            draw_bevel_rect(
                                ui.painter(),
                                resp.response.rect,
                                Color32::TRANSPARENT,
                                true,
                                false,
                            );
                            ui.painter().rect_stroke(
                                resp.response.rect,
                                CornerRadius::ZERO,
                                Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_shadow)),
                                StrokeKind::Inside,
                            );
                            ui.add_space(6.0);
                        }
                    });
            });

        if let Some(path) = open_file_req {
            self.status_line = format!("Abrindo {path}...");
            kernel.dispatch(SystemCommand::OpenFile(path));
        }
        if open_mail_req {
            self.status_line = "Abrindo BigMail...".to_string();
            kernel.dispatch(SystemCommand::OpenApp(AppKind::MailClient));
        }

        ui.add_space(4.0);
        let footer_text = if self.status_line.is_empty() {
            format!("Persistido em {WORK_ORDERS_VFS_PATH} | Anexe entregas pelo BigMail")
        } else {
            self.status_line.clone()
        };
        ui.label(RichText::new(footer_text).small().monospace().color(text_muted));
    }
}

/// Tenta localizar no VFS o arquivo sugerido pelo `expected_filename_hint`.
fn resolve_hint_in_vfs(kernel: &BigKernel, hint: &str) -> Option<String> {
    let trimmed = hint.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with('/') && kernel.vfs.stat(trimmed).is_ok() {
        return Some(trimmed.to_string());
    }
    let candidates = [
        format!("/docs/{trimmed}"),
        format!("/home/usuario/{trimmed}"),
        format!("/home/usuario/downloads/{trimmed}"),
    ];
    candidates
        .into_iter()
        .find(|p| kernel.vfs.stat(p).is_ok())
}
