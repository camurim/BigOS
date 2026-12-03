use egui::{
    Align2, Area, Color32, ComboBox, CornerRadius, FontFamily, FontId, Frame, Id, Key, Order,
    Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::finance::{format_bigbucks, FINANCE_VFS_PATH};
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button, retro_titlebar_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum FinanceTab {
    #[default]
    Ledger,
    Transfer,
    Bills,
}

struct FinanceAlert {
    title: String,
    message: String,
    is_error: bool,
}

const TRANSFER_CATEGORIES: &[&str] = &[
    "Transferencia",
    "Servicos / Rede",
    "Software",
    "Honorarios",
    "Multa / Taxa",
];

/// Estado do aplicativo nativo **BigMoney 97** (estilo MS Money 95/97 & Quicken).
pub struct FinanceAppState {
    active_tab: FinanceTab,
    target_account: String,
    recipient_name: String,
    category: String,
    memo: String,
    amount_input: String,
    alert: Option<FinanceAlert>,
    status_line: String,
}

impl Default for FinanceAppState {
    fn default() -> Self {
        Self {
            active_tab: FinanceTab::Ledger,
            target_account: String::new(),
            recipient_name: String::new(),
            category: "Transferencia".to_string(),
            memo: String::new(),
            amount_input: String::new(),
            alert: None,
            status_line: format!("Conta conectada — livro persistido em {FINANCE_VFS_PATH}"),
        }
    }
}

impl FinanceAppState {
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_light = SystemAppearance::color(app.surface_light);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);
        let text_muted = SystemAppearance::color(app.text_muted);
        let bevel_shadow = SystemAppearance::color(app.bevel_shadow);

        // Paleta contábil inspirada no MS Money 95/97 (verde-musgo + azul-marinho), adaptada ao tema
        let money_banner_bg = if app.dark_mode {
            Color32::from_rgb(20, 48, 38)
        } else {
            Color32::from_rgb(30, 74, 58)
        };
        let money_banner_fg = Color32::from_rgb(236, 246, 238);
        let positive_color = if app.dark_mode {
            Color32::from_rgb(104, 224, 138)
        } else {
            Color32::from_rgb(20, 110, 52)
        };
        let low_balance_color = if app.dark_mode {
            Color32::from_rgb(255, 118, 118)
        } else {
            Color32::from_rgb(180, 32, 32)
        };
        let credit_color = if app.dark_mode {
            Color32::from_rgb(112, 200, 255)
        } else {
            Color32::from_rgb(20, 88, 152)
        };

        // 1. Cabeçalho de Resumo da Conta
        let balance = kernel.finance.balance;
        let income = kernel.finance.total_income();
        let expenses = kernel.finance.total_expenses();
        let bills_count = kernel.finance.pending_bills.len();

        let header_frame = Frame::NONE
            .fill(money_banner_bg)
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::symmetric(10, 7))
            .stroke(Stroke::new(1.0_f32, bevel_shadow));

        header_frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("BIGMONEY 97 // BANCO INTERNO BIGODE")
                            .small()
                            .strong()
                            .monospace()
                            .color(Color32::from_rgb(186, 224, 196)),
                    );
                    ui.label(
                        RichText::new(format!(
                            "Titular: {}  |  Conta: {}",
                            kernel.finance.account_holder, kernel.finance.account_number
                        ))
                        .small()
                        .monospace()
                        .color(money_banner_fg),
                    );
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let balance_fg = if balance <= 40.0 {
                        Color32::from_rgb(255, 132, 132)
                    } else {
                        Color32::from_rgb(142, 245, 168)
                    };
                    Frame::NONE
                        .fill(Color32::from_rgb(14, 30, 24))
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(egui::Margin::symmetric(10, 4))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(90, 140, 112)))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("SALDO ATUAL")
                                        .small()
                                        .monospace()
                                        .color(Color32::from_rgb(176, 206, 186)),
                                );
                                ui.label(
                                    RichText::new(format_bigbucks(balance))
                                        .strong()
                                        .size(16.0)
                                        .monospace()
                                        .color(balance_fg),
                                );
                            });
                        });
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("Receitas: +{}", format_bigbucks(income)))
                        .small()
                        .monospace()
                        .color(Color32::from_rgb(154, 236, 178)),
                );
                ui.label(
                    RichText::new("|")
                        .small()
                        .monospace()
                        .color(Color32::from_rgb(120, 164, 138)),
                );
                ui.label(
                    RichText::new(format!("Despesas: -{}", format_bigbucks(expenses)))
                        .small()
                        .monospace()
                        .color(Color32::from_rgb(255, 174, 162)),
                );
                ui.label(
                    RichText::new("|")
                        .small()
                        .monospace()
                        .color(Color32::from_rgb(120, 164, 138)),
                );
                ui.label(
                    RichText::new(format!("Contas pendentes: {bills_count}"))
                        .small()
                        .monospace()
                        .color(money_banner_fg),
                );
            });
        });

        ui.add_space(6.0);

        // 2. Barra de Abas Retrô
        ui.horizontal_wrapped(|ui| {
            if retro_button(
                ui,
                "Livro-Razao (Extrato)",
                Vec2::new(164.0, 24.0),
                self.active_tab == FinanceTab::Ledger,
            )
            .clicked()
            {
                self.active_tab = FinanceTab::Ledger;
            }
            if retro_button(
                ui,
                "Transferir Fundos (TED)",
                Vec2::new(172.0, 24.0),
                self.active_tab == FinanceTab::Transfer,
            )
            .clicked()
            {
                self.active_tab = FinanceTab::Transfer;
            }
            let bills_label = if bills_count > 0 {
                format!("Contas a Pagar ({bills_count})")
            } else {
                "Contas a Pagar".to_string()
            };
            if retro_button(
                ui,
                &bills_label,
                Vec2::new(148.0, 24.0),
                self.active_tab == FinanceTab::Bills,
            )
            .clicked()
            {
                self.active_tab = FinanceTab::Bills;
            }
        });

        ui.add_space(5.0);

        // 3. Conteúdo Principal da Aba Ativa
        let footer_h = 20.0;
        let body_h = (ui.available_height() - footer_h - 6.0).max(160.0);

        Frame::NONE
            .fill(surface_dark)
            .corner_radius(CornerRadius::ZERO)
            .inner_margin(egui::Margin::same(5))
            .show(ui, |ui| {
                ui.set_min_height(body_h);
                ui.set_max_height(body_h);

                match self.active_tab {
                    FinanceTab::Ledger => self.show_ledger_tab(
                        ui,
                        kernel,
                        surface,
                        surface_light,
                        input_bg,
                        title_active,
                        text_dark,
                        text_light,
                        text_muted,
                        credit_color,
                        low_balance_color,
                        bevel_shadow,
                    ),
                    FinanceTab::Transfer => self.show_transfer_tab(
                        ui,
                        kernel,
                        surface,
                        input_bg,
                        text_dark,
                        text_muted,
                        positive_color,
                        low_balance_color,
                        bevel_shadow,
                    ),
                    FinanceTab::Bills => self.show_bills_tab(
                        ui,
                        kernel,
                        surface,
                        input_bg,
                        text_dark,
                        text_muted,
                        positive_color,
                        low_balance_color,
                        bevel_shadow,
                    ),
                }
            });

        // 4. Barra de status inferior
        ui.add_space(4.0);
        ui.label(
            RichText::new(&self.status_line)
                .small()
                .monospace()
                .color(text_muted),
        );

        // 5. Modal de Alerta Retrô (erro de saldo insuficiente / confirmação de operação)
        self.show_alert_modal(ui.ctx());
    }

    #[allow(clippy::too_many_arguments)]
    fn show_ledger_tab(
        &self,
        ui: &mut Ui,
        kernel: &BigKernel,
        surface: Color32,
        surface_light: Color32,
        input_bg: Color32,
        title_active: Color32,
        text_dark: Color32,
        text_light: Color32,
        text_muted: Color32,
        credit_color: Color32,
        debit_color: Color32,
        bevel_shadow: Color32,
    ) {
        let total_w = ui.available_width();
        let (hdr_rect, _) = ui.allocate_exact_size(Vec2::new(total_w, 22.0), Sense::hover());
        draw_bevel_rect(ui.painter(), hdr_rect, title_active, true, false);

        // Colunas contábeis proporcionais
        let cols = [
            (0.00, 0.13, "Data"),
            (0.13, 0.34, "Favorecido / Origem"),
            (0.34, 0.50, "Categoria"),
            (0.50, 0.74, "Descricao"),
            (0.74, 0.87, "Valor (B$)"),
            (0.87, 1.00, "Saldo"),
        ];
        for (start, _end, label) in cols {
            ui.painter().text(
                Pos2::new(hdr_rect.left() + total_w * start + 5.0, hdr_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::new(11.0, FontFamily::Monospace),
                text_light,
            );
        }

        let scroll_h = (ui.available_height() - 2.0).max(100.0);
        Frame::NONE
            .fill(input_bg)
            .corner_radius(CornerRadius::ZERO)
            .stroke(Stroke::new(1.0_f32, bevel_shadow))
            .show(ui, |ui| {
                ui.set_min_height(scroll_h);
                ui.set_max_height(scroll_h);

                ScrollArea::vertical()
                    .id_salt("bigmoney_ledger_scroll")
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if kernel.finance.transactions.is_empty() {
                            ui.add_space(12.0);
                            ui.label(
                                RichText::new("Nenhum lancamento registrado no livro-razao.")
                                    .monospace()
                                    .color(text_muted),
                            );
                            return;
                        }

                        // Exibe do mais recente para o mais antigo (como extrato bancário)
                        for (idx, tx) in kernel.finance.transactions.iter().rev().enumerate() {
                            let row_w = ui.available_width();
                            let (row_rect, _) =
                                ui.allocate_exact_size(Vec2::new(row_w, 21.0), Sense::hover());
                            let row_bg = if idx % 2 == 0 {
                                input_bg
                            } else if surface_light == input_bg {
                                surface
                            } else {
                                Color32::from_rgba_unmultiplied(
                                    surface.r(),
                                    surface.g(),
                                    surface.b(),
                                    90,
                                )
                            };
                            ui.painter().rect_filled(row_rect, CornerRadius::ZERO, row_bg);
                            ui.painter().line_segment(
                                [
                                    Pos2::new(row_rect.left(), row_rect.bottom()),
                                    Pos2::new(row_rect.right(), row_rect.bottom()),
                                ],
                                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(120, 130, 125, 65)),
                            );

                            let amount_str = if tx.amount < 0.0 {
                                format!("({:.2})", -tx.amount).replace('.', ",")
                            } else {
                                format!("+{:.2}", tx.amount).replace('.', ",")
                            };
                            let amount_col = if tx.amount < 0.0 {
                                debit_color
                            } else {
                                credit_color
                            };
                            let bal_str = format!("{:.2}", tx.balance_after).replace('.', ",");

                            let values = [
                                (0.00, truncate(&tx.timestamp, 10), text_muted),
                                (0.13, truncate(&tx.counterparty, 19), text_dark),
                                (0.34, truncate(&tx.category, 14), text_muted),
                                (0.50, truncate(&tx.memo, 22), text_dark),
                                (0.74, amount_str, amount_col),
                                (0.87, bal_str, text_dark),
                            ];

                            for (start, text, color) in values {
                                ui.painter().text(
                                    Pos2::new(row_rect.left() + row_w * start + 5.0, row_rect.center().y),
                                    Align2::LEFT_CENTER,
                                    text,
                                    FontId::new(11.0, FontFamily::Monospace),
                                    color,
                                );
                            }
                        }
                    });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_transfer_tab(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        input_bg: Color32,
        text_dark: Color32,
        text_muted: Color32,
        positive_color: Color32,
        low_balance_color: Color32,
        bevel_shadow: Color32,
    ) {
        ScrollArea::vertical()
            .id_salt("bigmoney_transfer_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                Frame::NONE
                    .fill(surface)
                    .corner_radius(CornerRadius::ZERO)
                    .inner_margin(egui::Margin::same(10))
                    .stroke(Stroke::new(1.0_f32, bevel_shadow))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(
                            RichText::new("Ordem de Pagamento / TED Intranet 1997")
                                .strong()
                                .monospace()
                                .color(text_dark),
                        );
                        ui.label(
                            RichText::new(format!(
                                "Saldo disponivel para transferencia: {}",
                                format_bigbucks(kernel.finance.balance)
                            ))
                            .small()
                            .monospace()
                            .color(if kernel.finance.balance <= 40.0 {
                                low_balance_color
                            } else {
                                positive_color
                            }),
                        );
                        ui.add_space(8.0);

                        egui::Grid::new("bigmoney_transfer_grid")
                            .num_columns(2)
                            .spacing([10.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Conta Destino:").monospace().color(text_dark));
                                ui.add_sized(
                                    Vec2::new(280.0, 22.0),
                                    TextEdit::singleline(&mut self.target_account)
                                        .hint_text("9912-0001-SYS")
                                        .background_color(input_bg),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Favorecido:").monospace().color(text_dark));
                                ui.add_sized(
                                    Vec2::new(280.0, 22.0),
                                    TextEdit::singleline(&mut self.recipient_name)
                                        .hint_text("Ex: Conta Anonima #77")
                                        .background_color(input_bg),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Categoria:").monospace().color(text_dark));
                                ComboBox::from_id_salt("bigmoney_category_combo")
                                    .width(280.0)
                                    .selected_text(&self.category)
                                    .show_ui(ui, |ui| {
                                        for cat in TRANSFER_CATEGORIES {
                                            ui.selectable_value(
                                                &mut self.category,
                                                (*cat).to_string(),
                                                *cat,
                                            );
                                        }
                                    });
                                ui.end_row();

                                ui.label(
                                    RichText::new("Descricao / Memo:").monospace().color(text_dark),
                                );
                                ui.add_sized(
                                    Vec2::new(280.0, 22.0),
                                    TextEdit::singleline(&mut self.memo)
                                        .hint_text("Motivo da ordem de pagamento")
                                        .background_color(input_bg),
                                );
                                ui.end_row();

                                ui.label(RichText::new("Valor (B$):").monospace().color(text_dark));
                                ui.add_sized(
                                    Vec2::new(140.0, 22.0),
                                    TextEdit::singleline(&mut self.amount_input)
                                        .hint_text("50.00")
                                        .background_color(input_bg),
                                );
                                ui.end_row();
                            });

                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            if retro_button(
                                ui,
                                "Enviar Transferencia",
                                Vec2::new(166.0, 26.0),
                                false,
                            )
                            .clicked()
                            {
                                let normalized = self.amount_input.trim().replace(',', ".");
                                match normalized.parse::<f64>() {
                                    Ok(amount) => match kernel.finance_transfer(
                                        &self.target_account,
                                        &self.recipient_name,
                                        &self.category,
                                        &self.memo,
                                        amount,
                                    ) {
                                        Ok(tx) => {
                                            let msg = format!(
                                                "Transferencia {} realizada com sucesso!\n\
                                                 Favorecido: {}\n\
                                                 Valor: {}\n\
                                                 Novo saldo: {}",
                                                tx.id,
                                                tx.counterparty,
                                                format_bigbucks(-tx.amount),
                                                format_bigbucks(tx.balance_after)
                                            );
                                            self.status_line = format!(
                                                "TED enviada para {} ({}).",
                                                tx.counterparty,
                                                format_bigbucks(-tx.amount)
                                            );
                                            self.alert = Some(FinanceAlert {
                                                title: "BigMoney 97 - Comprovante TED".to_string(),
                                                message: msg,
                                                is_error: false,
                                            });
                                            self.target_account.clear();
                                            self.recipient_name.clear();
                                            self.memo.clear();
                                            self.amount_input.clear();
                                        }
                                        Err(err) => {
                                            self.status_line = format!("Falha na TED: {err}");
                                            self.alert = Some(FinanceAlert {
                                                title: "BigMoney 97 - Transferencia Recusada"
                                                    .to_string(),
                                                message: err,
                                                is_error: true,
                                            });
                                        }
                                    },
                                    Err(_) => {
                                        let err =
                                            "Valor invalido. Use formato numerico como 50.00 ou 50,00."
                                                .to_string();
                                        self.status_line = err.clone();
                                        self.alert = Some(FinanceAlert {
                                            title: "BigMoney 97 - Valor Invalido".to_string(),
                                            message: err,
                                            is_error: true,
                                        });
                                    }
                                }
                            }

                            if retro_button(ui, "Limpar Campos", Vec2::new(118.0, 26.0), false)
                                .clicked()
                            {
                                self.target_account.clear();
                                self.recipient_name.clear();
                                self.memo.clear();
                                self.amount_input.clear();
                                self.status_line = "Formulario de transferencia limpo.".to_string();
                            }
                        });

                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(
                                "Dica: Todas as transferencias sao registradas no Livro-Razao e salvas em /sys/finance.json.",
                            )
                            .small()
                            .monospace()
                            .color(text_muted),
                        );
                    });
            });
    }

    #[allow(clippy::too_many_arguments)]
    fn show_bills_tab(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        input_bg: Color32,
        text_dark: Color32,
        text_muted: Color32,
        positive_color: Color32,
        low_balance_color: Color32,
        bevel_shadow: Color32,
    ) {
        let bills = kernel.finance.pending_bills.clone();
        let mut pay_bill_id: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("bigmoney_bills_scroll")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if bills.is_empty() {
                    ui.add_space(16.0);
                    ui.label(
                        RichText::new("Parabens! Nenhuma conta pendente no momento.")
                            .strong()
                            .monospace()
                            .color(positive_color),
                    );
                    return;
                }

                for bill in &bills {
                    Frame::NONE
                        .fill(surface)
                        .corner_radius(CornerRadius::ZERO)
                        .inner_margin(egui::Margin::same(8))
                        .stroke(Stroke::new(1.0_f32, bevel_shadow))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                ui.label(
                                    RichText::new(&bill.description)
                                        .strong()
                                        .monospace()
                                        .color(text_dark),
                                );
                                if bill.is_overdue {
                                    Frame::NONE
                                        .fill(Color32::from_rgb(172, 36, 36))
                                        .corner_radius(CornerRadius::ZERO)
                                        .inner_margin(egui::Margin::symmetric(5, 1))
                                        .show(ui, |ui| {
                                            ui.label(
                                                RichText::new("VENCIDA")
                                                    .small()
                                                    .strong()
                                                    .monospace()
                                                    .color(Color32::from_rgb(255, 245, 245)),
                                            );
                                        });
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if retro_button(
                                            ui,
                                            "Pagar Agora",
                                            Vec2::new(104.0, 22.0),
                                            false,
                                        )
                                        .clicked()
                                        {
                                            pay_bill_id = Some(bill.id.clone());
                                        }
                                        ui.label(
                                            RichText::new(format_bigbucks(bill.amount))
                                                .strong()
                                                .monospace()
                                                .color(low_balance_color),
                                        );
                                    },
                                );
                            });

                            ui.add_space(2.0);
                            Frame::NONE
                                .fill(input_bg)
                                .corner_radius(CornerRadius::ZERO)
                                .inner_margin(egui::Margin::symmetric(6, 3))
                                .show(ui, |ui| {
                                    ui.label(
                                        RichText::new(format!(
                                            "Credor: {}  |  Conta Destino: {}",
                                            bill.creditor, bill.account_target
                                        ))
                                        .small()
                                        .monospace()
                                        .color(text_muted),
                                    );
                                });
                        });
                    ui.add_space(5.0);
                }
            });

        if let Some(id) = pay_bill_id {
            match kernel.finance_pay_bill(&id) {
                Ok(tx) => {
                    let msg = format!(
                        "Fatura quitada com sucesso!\n\
                         Credor: {}\n\
                         Valor pago: {}\n\
                         Novo saldo: {}",
                        tx.counterparty,
                        format_bigbucks(-tx.amount),
                        format_bigbucks(tx.balance_after)
                    );
                    self.status_line = format!(
                        "Fatura '{}' paga ({}).",
                        id,
                        format_bigbucks(-tx.amount)
                    );
                    self.alert = Some(FinanceAlert {
                        title: "BigMoney 97 - Pagamento Confirmado".to_string(),
                        message: msg,
                        is_error: false,
                    });
                }
                Err(err) => {
                    self.status_line = format!("Erro ao pagar fatura: {err}");
                    self.alert = Some(FinanceAlert {
                        title: "BigMoney 97 - Pagamento Recusado".to_string(),
                        message: err,
                        is_error: true,
                    });
                }
            }
        }
    }

    fn show_alert_modal(&mut self, ctx: &egui::Context) {
        let Some(alert) = self.alert.as_ref() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape) || i.key_pressed(Key::Enter)) {
            self.alert = None;
            return;
        }

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let input_bg = SystemAppearance::color(app.input_bg);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);
        let title_bg = if alert.is_error {
            Color32::from_rgb(162, 36, 36)
        } else {
            Color32::from_rgb(30, 96, 56)
        };

        Area::new(Id::new("bigmoney_alert_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(8, 12, 16, 120),
                );
            });

        let size = Vec2::new(410.0, 178.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5).max(8.0),
            (screen.center().y - size.y * 0.5).max(8.0),
        );

        let title_text = alert.title.clone();
        let body_text = alert.message.clone();
        let mut close = false;

        Area::new(Id::new("bigmoney_alert_modal"))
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
                draw_bevel_rect(ui.painter(), title_rect, title_bg, true, false);
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    &title_text,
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

                let msg_rect = Rect::from_min_max(
                    Pos2::new(rect.left() + 12.0, title_rect.bottom() + 10.0),
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 42.0),
                );
                draw_bevel_rect(ui.painter(), msg_rect, input_bg, false, true);
                let msg_inner = msg_rect.shrink(8.0);
                let mut msg_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(msg_inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                msg_ui.set_clip_rect(msg_inner);
                msg_ui.label(RichText::new(&body_text).monospace().color(text_dark));

                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 12.0, rect.bottom() - 34.0),
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if retro_button(&mut btn_ui, "OK", Vec2::new(78.0, 22.0), false).clicked() {
                    close = true;
                }
            });

        if close {
            self.alert = None;
        }
    }
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(2)).collect();
        format!("{cut}..")
    }
}
