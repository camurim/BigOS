use egui::{
    Align2, Area, Color32, CornerRadius, FontFamily, FontId, Frame, Id, Key, Order, Pos2, Rect,
    RichText, ScrollArea, Sense, Stroke, StrokeKind, TextEdit, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::mail::{EmailAttachment, MailFolder, ReplyChoice};
use crate::kernel::process::AppKind;
use crate::kernel::vfs::VirtualFileSystem;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button, retro_titlebar_button};

/// Destino onde um arquivo selecionado no seletor do VFS será anexado.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AttachmentTarget {
    Composer,
    ReplyModal,
}

/// Estado do seletor de arquivos retrô do VFS para anexar em e-mails.
struct VfsFilePickerModal {
    target: AttachmentTarget,
    current_dir: String,
    selected_file: Option<String>,
    error_msg: Option<String>,
}

/// Estado do modal de resposta narrativa com escolhas de tom.
struct NarrativeReplyModal {
    email_id: String,
    to_address: String,
    subject: String,
    choices: Vec<ReplyChoice>,
    selected_idx: usize,
    attachments: Vec<String>,
}

/// Estado do aplicativo nativo BigMail (estilo Eudora / Netscape Mail / IRIX MediaMail).
pub struct MailClientState {
    active_folder: MailFolder,
    selected_id: Option<String>,
    composing: bool,
    compose_to: String,
    compose_subject: String,
    compose_body: String,
    compose_attachments: Vec<String>,
    reply_modal: Option<NarrativeReplyModal>,
    vfs_picker: Option<VfsFilePickerModal>,
    dialup_timer: f32,
    status_line: String,
}

impl Default for MailClientState {
    fn default() -> Self {
        Self {
            active_folder: MailFolder::Inbox,
            selected_id: Some("rh_boas_vindas".to_string()),
            composing: false,
            compose_to: String::new(),
            compose_subject: String::new(),
            compose_body: String::new(),
            compose_attachments: Vec::new(),
            reply_modal: None,
            vfs_picker: None,
            dialup_timer: 0.0,
            status_line: "Pronto — conectado via BigNet POP3".to_string(),
        }
    }
}

impl MailClientState {
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        // Ao abrir/usar o BigMail, limpa o alerta piscante de novo correio na barra de tarefas
        kernel.has_new_mail_notification = false;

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

        // Atualiza animação de conexão discada ("Checar Correio")
        if self.dialup_timer > 0.0 {
            let dt = ui.input(|i| i.stable_dt.clamp(0.016, 0.1));
            self.dialup_timer = (self.dialup_timer - dt).max(0.0);
            ui.ctx().request_repaint();
            if self.dialup_timer > 1.0 {
                self.status_line = "Modem 33.6k: Discando 555-0197 (BEEP-BOOP)...".to_string();
            } else if self.dialup_timer > 0.35 {
                self.status_line =
                    "POP3: Handshaking KSHHHHHH... autenticando usuario...".to_string();
            } else if self.dialup_timer == 0.0 {
                let unread = kernel.mail.total_unread_inbox();
                self.status_line = format!(
                    "Checagem concluida — {} mensagem(ns) nao lida(s) na Caixa de Entrada.",
                    unread
                );
            }
        }

        // 1. Barra de Ferramentas Superior
        let mut trigger_reply = false;
        let mut trigger_delete = false;
        let mut trigger_spam = false;

        ui.horizontal_wrapped(|ui| {
            if retro_button(ui, "Nova Mensagem", Vec2::new(112.0, 22.0), self.composing).clicked() {
                self.composing = true;
                self.reply_modal = None;
                self.compose_to.clear();
                self.compose_subject.clear();
                self.compose_body.clear();
                self.compose_attachments.clear();
                self.status_line = "Redigindo nova mensagem livre...".to_string();
            }
            if retro_button(ui, "Responder", Vec2::new(84.0, 22.0), false).clicked() {
                trigger_reply = true;
            }
            if retro_button(ui, "Excluir", Vec2::new(70.0, 22.0), false).clicked() {
                trigger_delete = true;
            }
            if retro_button(
                ui,
                "Checar Correio",
                Vec2::new(114.0, 22.0),
                self.dialup_timer > 0.0,
            )
            .clicked()
            {
                self.dialup_timer = 1.6;
                self.status_line = "Modem 33.6k: Discando 555-0197...".to_string();
            }
            if retro_button(ui, "Mover para Spam", Vec2::new(124.0, 22.0), false).clicked() {
                trigger_spam = true;
            }
            let active_orders = kernel.work_orders.active_count();
            let tasks_label = if active_orders > 0 {
                format!("Demandas ({active_orders})")
            } else {
                "Demandas".to_string()
            };
            if retro_button(ui, &tasks_label, Vec2::new(104.0, 22.0), false).clicked() {
                kernel.dispatch(SystemCommand::OpenApp(AppKind::WorkOrders));
                self.status_line = "Abrindo Quadro de Tarefas / Minhas Demandas...".to_string();
            }
        });

        // Ações da barra de ferramentas aplicadas à mensagem selecionada
        if trigger_reply {
            if let Some(msg) = self
                .selected_id
                .as_ref()
                .and_then(|id| kernel.mail.messages.iter().find(|m| &m.id == id))
                .cloned()
            {
                if !msg.reply_options.is_empty() {
                    // Abre janela modal de resposta narrativa com escolhas de tom
                    self.reply_modal = Some(NarrativeReplyModal {
                        email_id: msg.id,
                        to_address: msg.sender_address,
                        subject: if msg.subject.starts_with("Re:") {
                            msg.subject
                        } else {
                            format!("Re: {}", msg.subject)
                        },
                        choices: msg.reply_options,
                        selected_idx: 0,
                        attachments: Vec::new(),
                    });
                } else {
                    self.composing = true;
                    self.compose_to = msg.sender_address;
                    self.compose_attachments.clear();
                    self.compose_subject = if msg.subject.starts_with("Re:") {
                        msg.subject
                    } else {
                        format!("Re: {}", msg.subject)
                    };
                    self.compose_body =
                        format!("\n\n--- Mensagem original de {} ---\n", msg.sender_name);
                }
            }
        }
        if trigger_delete {
            if let Some(id) = self.selected_id.clone() {
                if let Some(idx) = kernel.mail.messages.iter().position(|m| m.id == id) {
                    if kernel.mail.messages[idx].folder == MailFolder::Trash {
                        kernel.mail.messages.remove(idx);
                        self.selected_id = None;
                        self.status_line = "Mensagem removida permanentemente.".to_string();
                    } else {
                        kernel.mail.messages[idx].folder = MailFolder::Trash;
                        self.selected_id = None;
                        self.status_line = "Mensagem movida para a Lixeira.".to_string();
                    }
                    kernel.save_mail_db();
                }
            }
        }
        if trigger_spam {
            if let Some(id) = self.selected_id.clone() {
                if let Some(msg) = kernel.mail.messages.iter_mut().find(|m| m.id == id) {
                    msg.folder = MailFolder::Spam;
                    self.selected_id = None;
                    self.status_line = "Mensagem movida para Spam.".to_string();
                    kernel.save_mail_db();
                }
            }
        }

        ui.add_space(4.0);

        // 2. Área principal dividida: Pastas (esquerda) + Lista/Leitura (direita)
        let avail = ui.available_size();
        let main_h = (avail.y - 22.0).max(160.0);
        let main_rect = Rect::from_min_size(ui.cursor().min, Vec2::new(avail.x, main_h));
        ui.allocate_rect(main_rect, Sense::hover());

        let left_w = 152.0;
        let left_rect = Rect::from_min_size(main_rect.min, Vec2::new(left_w, main_h));
        let right_rect = Rect::from_min_max(
            Pos2::new(left_rect.right() + 6.0, main_rect.top()),
            main_rect.max,
        );

        // --- Painel Esquerdo: Pastas ---
        draw_bevel_rect(ui.painter(), left_rect, input_bg, false, true);
        let folders_inner = left_rect.shrink(4.0);
        let mut folders_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(folders_inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        folders_ui.set_clip_rect(folders_inner);

        folders_ui.label(RichText::new("PASTAS").small().strong().color(text_muted));
        folders_ui.add_space(3.0);

        for &folder in MailFolder::ALL {
            let unread = kernel.mail.unread_in_folder(folder);
            let label = if unread > 0 {
                format!("{} ({})", folder.label(), unread)
            } else {
                folder.label().to_string()
            };
            let is_active = self.active_folder == folder;
            let (row_rect, resp) = folders_ui
                .allocate_exact_size(Vec2::new(folders_ui.available_width(), 24.0), Sense::click());
            if is_active {
                folders_ui
                    .painter()
                    .rect_filled(row_rect, CornerRadius::ZERO, title_active);
            } else if resp.hovered() {
                folders_ui
                    .painter()
                    .rect_filled(row_rect, CornerRadius::ZERO, surface_light);
            }
            let fg = if is_active {
                text_light
            } else if unread > 0 {
                title_active
            } else {
                text_dark
            };
            folders_ui.painter().text(
                Pos2::new(row_rect.left() + 6.0, row_rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::new(11.5, FontFamily::Monospace),
                fg,
            );
            if resp.clicked() {
                self.active_folder = folder;
                self.composing = false;
                self.selected_id = kernel
                    .mail
                    .messages
                    .iter()
                    .find(|m| m.folder == folder)
                    .map(|m| m.id.clone());
            }
        }

        // --- Painel Direito dividido verticalmente: Lista (topo) + Leitura/Compositor (base) ---
        let list_h = (main_h * 0.40).max(96.0);
        let list_rect = Rect::from_min_size(right_rect.min, Vec2::new(right_rect.width(), list_h));
        let read_rect = Rect::from_min_max(
            Pos2::new(right_rect.left(), list_rect.bottom() + 6.0),
            right_rect.max,
        );

        // Painel Superior Direito: Lista de Mensagens
        draw_bevel_rect(ui.painter(), list_rect, input_bg, false, true);
        let list_inner = list_rect.shrink(3.0);

        let header_h = 20.0;
        let header_rect =
            Rect::from_min_size(list_inner.min, Vec2::new(list_inner.width(), header_h));
        draw_bevel_rect(ui.painter(), header_rect, surface, true, false);

        let col_status = header_rect.left() + 6.0;
        let col_from = header_rect.left() + 56.0;
        let col_subject = header_rect.left() + 190.0;
        let col_date = header_rect.right() - 8.0;

        for (x, align, title) in [
            (col_status, Align2::LEFT_CENTER, "St."),
            (col_from, Align2::LEFT_CENTER, "De"),
            (col_subject, Align2::LEFT_CENTER, "Assunto"),
            (col_date, Align2::RIGHT_CENTER, "Data"),
        ] {
            ui.painter().text(
                Pos2::new(x, header_rect.center().y),
                align,
                title,
                FontId::new(11.0, FontFamily::Monospace),
                text_dark,
            );
        }

        let rows_rect = Rect::from_min_max(
            Pos2::new(list_inner.left(), header_rect.bottom() + 2.0),
            list_inner.max,
        );
        let mut list_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rows_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        list_ui.set_clip_rect(rows_rect);

        let folder_msgs: Vec<_> = kernel
            .mail
            .messages
            .iter()
            .filter(|m| m.folder == self.active_folder)
            .cloned()
            .collect();

        let mut newly_selected: Option<String> = None;

        ScrollArea::vertical()
            .id_salt("bigmail_list_scroll")
            .auto_shrink([false, false])
            .show(&mut list_ui, |ui| {
                if folder_msgs.is_empty() {
                    ui.label(
                        RichText::new("  (Nenhuma mensagem nesta pasta)")
                            .small()
                            .color(text_muted),
                    );
                }
                for msg in &folder_msgs {
                    let is_sel = self.selected_id.as_deref() == Some(msg.id.as_str());
                    let (r, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 22.0),
                        Sense::click(),
                    );

                    if is_sel {
                        ui.painter()
                            .rect_filled(r, CornerRadius::ZERO, title_active);
                    } else if resp.hovered() {
                        ui.painter()
                            .rect_filled(r, CornerRadius::ZERO, surface_light);
                    }

                    let row_fg = if is_sel {
                        text_light
                    } else if !msg.read {
                        title_active
                    } else {
                        text_dark
                    };

                    let status_str = format!(
                        "{}{}",
                        if msg.read { "  " } else { "● " },
                        if !msg.attachments.is_empty() {
                            "@"
                        } else if msg.starred {
                            "*"
                        } else {
                            " "
                        }
                    );
                    let from_short = truncate(&msg.sender_name, 16);
                    let subj_short = truncate(&msg.subject, 24);
                    let date_short = msg
                        .timestamp
                        .split_whitespace()
                        .next()
                        .unwrap_or(&msg.timestamp);

                    ui.painter().text(
                        Pos2::new(col_status, r.center().y),
                        Align2::LEFT_CENTER,
                        status_str,
                        FontId::new(11.5, FontFamily::Monospace),
                        if !msg.read && !is_sel { accent } else { row_fg },
                    );
                    ui.painter().text(
                        Pos2::new(col_from, r.center().y),
                        Align2::LEFT_CENTER,
                        from_short,
                        FontId::new(11.5, FontFamily::Monospace),
                        row_fg,
                    );
                    ui.painter().text(
                        Pos2::new(col_subject, r.center().y),
                        Align2::LEFT_CENTER,
                        subj_short,
                        FontId::new(11.5, FontFamily::Monospace),
                        row_fg,
                    );
                    ui.painter().text(
                        Pos2::new(col_date, r.center().y),
                        Align2::RIGHT_CENTER,
                        date_short,
                        FontId::new(10.5, FontFamily::Monospace),
                        row_fg,
                    );

                    if resp.clicked() {
                        newly_selected = Some(msg.id.clone());
                    }
                }
            });

        if let Some(id) = newly_selected {
            self.selected_id = Some(id.clone());
            self.composing = false;
            if let Some(msg) = kernel.mail.messages.iter_mut().find(|m| m.id == id) {
                let subject = msg.subject.clone();
                let folder_name = msg.folder.api_name().to_string();
                let was_unread = !msg.read;
                msg.read = true;
                if was_unread {
                    kernel.save_mail_db();
                }
                kernel.emit(KernelEvent::EmailRead {
                    id,
                    subject,
                    folder: folder_name,
                });
            }
        }

        // --- Painel Inferior Direito: Compositor ou Leitura + Anexos ---
        draw_bevel_rect(ui.painter(), read_rect, input_bg, false, true);
        let read_inner = read_rect.shrink(6.0);
        let mut read_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(read_inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        read_ui.set_clip_rect(read_inner);

        if self.composing {
            self.show_composer(&mut read_ui, kernel, surface, surface_dark, text_dark, text_muted);
        } else {
            self.show_reader(&mut read_ui, kernel, surface, text_dark, text_muted);
        }

        // 3. Barra de status inferior
        ui.add_space(3.0);
        ui.label(RichText::new(&self.status_line).small().color(text_muted));

        // 4. Modal de Resposta Narrativa Retrô (quando ativo)
        self.show_narrative_reply_modal(ui.ctx(), kernel);

        // 5. Modal Seletor de Arquivos do VFS (renderizado acima dos demais modais)
        self.show_vfs_picker_modal(ui.ctx(), kernel);
    }

    fn show_composer(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        border_col: Color32,
        text_dark: Color32,
        text_muted: Color32,
    ) {
        ui.horizontal(|ui| {
            ui.label("Para:   ");
            ui.add_sized(
                Vec2::new(ui.available_width(), 20.0),
                TextEdit::singleline(&mut self.compose_to)
                    .hint_text("destinatario@bigodecorp.intranet"),
            );
        });
        ui.horizontal(|ui| {
            ui.label("Assunto:");
            ui.add_sized(
                Vec2::new(ui.available_width(), 20.0),
                TextEdit::singleline(&mut self.compose_subject).hint_text("Assunto da mensagem"),
            );
        });
        ui.add_space(4.0);

        let attach_reserve = if self.compose_attachments.is_empty() {
            34.0
        } else {
            58.0
        };
        let body_h = (ui.available_height() - attach_reserve - 34.0).max(42.0);
        Frame::NONE
            .stroke(Stroke::new(1.0_f32, border_col))
            .corner_radius(CornerRadius::ZERO)
            .show(ui, |ui| {
                ScrollArea::vertical()
                    .id_salt("bigmail_compose_scroll")
                    .max_height(body_h)
                    .show(ui, |ui| {
                        ui.add_sized(
                            Vec2::new(ui.available_width(), body_h),
                            TextEdit::multiline(&mut self.compose_body)
                                .frame(false)
                                .font(egui::TextStyle::Monospace),
                        );
                    });
            });

        ui.add_space(4.0);
        let open_picker = show_attachments_section(
            ui,
            &mut self.compose_attachments,
            surface,
            border_col,
            text_dark,
            text_muted,
        );
        if open_picker {
            self.vfs_picker = Some(VfsFilePickerModal {
                target: AttachmentTarget::Composer,
                current_dir: "/docs".to_string(),
                selected_file: None,
                error_msg: None,
            });
        }

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if retro_button(ui, "Enviar", Vec2::new(76.0, 22.0), false).clicked() {
                let to = if self.compose_to.trim().is_empty() {
                    "destinatario@bigodecorp.intranet".to_string()
                } else {
                    self.compose_to.trim().to_string()
                };
                let subj = if self.compose_subject.trim().is_empty() {
                    "(Sem assunto)".to_string()
                } else {
                    self.compose_subject.trim().to_string()
                };
                let body = self.compose_body.clone();
                let attachments = collect_vfs_attachments(kernel, &self.compose_attachments);
                let att_count = attachments.len();
                let new_id = kernel
                    .mail
                    .push_sent_with_attachments(&to, &subj, &body, attachments.clone());
                kernel.save_mail_db();
                let submitted_orders = kernel.record_work_order_submission(&to, &attachments);
                kernel.emit(KernelEvent::CustomEmailSent {
                    to: to.clone(),
                    subject: subj,
                    body,
                });
                self.composing = false;
                self.compose_attachments.clear();
                self.active_folder = MailFolder::Sent;
                self.selected_id = Some(new_id);
                self.status_line = if !submitted_orders.is_empty() {
                    format!(
                        "Mensagem enviada para {to} com {att_count} anexo(s) — demanda(s) {} marcada(s) como ENVIADA!",
                        submitted_orders.join(", ")
                    )
                } else if att_count > 0 {
                    format!("Mensagem enviada para {to} com {att_count} anexo(s) do VFS.")
                } else {
                    format!("Mensagem enviada para {to} (salva em Enviados).")
                };
            }
            if retro_button(ui, "Cancelar", Vec2::new(78.0, 22.0), false).clicked() {
                self.composing = false;
                self.compose_attachments.clear();
                self.status_line = "Rascunho descartado.".to_string();
            }
        });
    }

    fn show_reader(
        &mut self,
        ui: &mut Ui,
        kernel: &mut BigKernel,
        surface: Color32,
        text_dark: Color32,
        text_muted: Color32,
    ) {
        let Some(msg) = self
            .selected_id
            .as_ref()
            .and_then(|id| kernel.mail.messages.iter().find(|m| &m.id == id))
            .cloned()
        else {
            ui.label(
                RichText::new("Selecione uma mensagem acima para ler.")
                    .small()
                    .color(text_muted),
            );
            return;
        };

        // Cabeçalho completo
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("De: {} <{}>", msg.sender_name, msg.sender_address))
                    .small()
                    .strong()
                    .color(text_dark),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let star_label = if msg.starred { "★" } else { "☆" };
                if retro_button(ui, star_label, Vec2::new(26.0, 18.0), msg.starred).clicked() {
                    if let Some(m) = kernel.mail.messages.iter_mut().find(|m| m.id == msg.id) {
                        m.starred = !m.starred;
                        kernel.save_mail_db();
                    }
                }
                ui.label(RichText::new(&msg.timestamp).small().color(text_muted));
            });
        });
        ui.label(
            RichText::new(format!("Assunto: {}", msg.subject))
                .small()
                .color(text_dark),
        );

        // Barra de anexos clicáveis
        if !msg.attachments.is_empty() {
            ui.add_space(3.0);
            Frame::NONE
                .fill(surface)
                .corner_radius(CornerRadius::ZERO)
                .inner_margin(egui::Margin::symmetric(6, 3))
                .show(ui, |ui| {
                    for att in &msg.attachments {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(
                                RichText::new(format!("[Anexo: {}]", att.filename))
                                    .small()
                                    .strong()
                                    .color(text_dark),
                            );
                            if retro_button(ui, "Salvar no VFS", Vec2::new(98.0, 18.0), false)
                                .clicked()
                            {
                                self.save_attachment(att, kernel, false);
                            }
                            if retro_button(ui, "Abrir Anexo", Vec2::new(88.0, 18.0), false)
                                .clicked()
                            {
                                self.save_attachment(att, kernel, true);
                            }
                        });
                    }
                });
        }

        ui.add_space(4.0);

        // Corpo do e-mail com scroll + botão de abrir resposta narrativa
        ScrollArea::vertical()
            .id_salt(("bigmail_body_scroll", &msg.id))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.label(RichText::new(&msg.body).monospace().color(text_dark));

                if !msg.reply_options.is_empty() {
                    ui.add_space(10.0);
                    if retro_button(
                        ui,
                        "Responder com Opcoes Narrativas...",
                        Vec2::new(230.0, 22.0),
                        false,
                    )
                    .clicked()
                    {
                        self.reply_modal = Some(NarrativeReplyModal {
                            email_id: msg.id.clone(),
                            to_address: msg.sender_address.clone(),
                            subject: if msg.subject.starts_with("Re:") {
                                msg.subject.clone()
                            } else {
                                format!("Re: {}", msg.subject)
                            },
                            choices: msg.reply_options.clone(),
                            selected_idx: 0,
                            attachments: Vec::new(),
                        });
                    }
                }
            });
    }

    fn show_narrative_reply_modal(&mut self, ctx: &egui::Context, kernel: &mut BigKernel) {
        let picker_open = self.vfs_picker.is_some();
        let Some(modal) = self.reply_modal.as_mut() else {
            return;
        };

        if !picker_open && ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.reply_modal = None;
            return;
        }

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);
        let text_muted = SystemAppearance::color(app.text_muted);

        // Backdrop escurecido bloqueando cliques atrás do modal
        Area::new(Id::new("bigmail_reply_backdrop"))
            .order(Order::Foreground)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                ui.painter().rect_filled(
                    screen,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(10, 14, 20, 130),
                );
            });

        let size = Vec2::new(510.0, 395.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5).max(8.0),
            (screen.center().y - size.y * 0.5).max(8.0),
        );

        let mut close_modal = false;
        let mut open_picker = false;
        let mut send_choice: Option<(String, String, String, ReplyChoice, Vec<String>)> = None;

        Area::new(Id::new("bigmail_reply_modal"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                ui.allocate_rect(rect, Sense::hover());
                draw_bevel_rect(ui.painter(), rect, surface, true, true);

                // Barra de título
                let title_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                    Vec2::new(size.x - 8.0, 24.0),
                );
                draw_bevel_rect(ui.painter(), title_rect, title_active, true, false);
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    format!("BigMail - Responder ({})", truncate(&modal.subject, 44)),
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let close_rect = Rect::from_min_size(
                    Pos2::new(title_rect.right() - 21.0, title_rect.top() + 3.0),
                    Vec2::new(18.0, 18.0),
                );
                let painter = ui.painter().clone();
                if retro_titlebar_button(&painter, ui, close_rect, "X").clicked() {
                    close_modal = true;
                }

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + 12.0, title_rect.bottom() + 10.0),
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 42.0),
                );
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                body_ui.set_clip_rect(inner);

                body_ui.label(
                    RichText::new(format!("Para: {}", modal.to_address))
                        .small()
                        .color(text_muted),
                );
                body_ui.add_space(4.0);
                body_ui.label(
                    RichText::new("Escolha o tom da sua resposta:")
                        .small()
                        .strong()
                        .color(text_dark),
                );
                body_ui.add_space(4.0);

                for (idx, choice) in modal.choices.iter().enumerate() {
                    let selected = modal.selected_idx == idx;
                    let row_size = Vec2::new(body_ui.available_width(), 22.0);
                    let (r, resp) = body_ui.allocate_exact_size(row_size, Sense::click());
                    let box_rect = Rect::from_min_size(
                        Pos2::new(r.left() + 2.0, r.center().y - 6.0),
                        Vec2::new(12.0, 12.0),
                    );
                    draw_bevel_rect(body_ui.painter(), box_rect, input_bg, false, true);
                    if selected {
                        body_ui.painter().rect_filled(
                            box_rect.shrink(3.0),
                            CornerRadius::ZERO,
                            title_active,
                        );
                    }
                    body_ui.painter().text(
                        Pos2::new(box_rect.right() + 8.0, r.center().y),
                        Align2::LEFT_CENTER,
                        format!("[{}] {}", choice.tone, choice.label),
                        FontId::new(11.5, FontFamily::Monospace),
                        text_dark,
                    );
                    if resp.hovered() {
                        body_ui.painter().rect_stroke(
                            r,
                            CornerRadius::ZERO,
                            Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_shadow)),
                            StrokeKind::Inside,
                        );
                    }
                    if resp.clicked() {
                        modal.selected_idx = idx;
                    }
                }

                body_ui.add_space(6.0);
                body_ui.label(
                    RichText::new("Pre-visualizacao da mensagem:")
                        .small()
                        .color(text_muted),
                );
                let prev_h = 72.0;
                let (prev_rect, _) = body_ui.allocate_exact_size(
                    Vec2::new(body_ui.available_width(), prev_h),
                    Sense::hover(),
                );
                draw_bevel_rect(body_ui.painter(), prev_rect, input_bg, false, true);
                let prev_inner = prev_rect.shrink(6.0);
                let mut prev_ui = body_ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(prev_inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                prev_ui.set_clip_rect(prev_inner);
                if let Some(choice) = modal.choices.get(modal.selected_idx) {
                    prev_ui.label(RichText::new(&choice.reply_body).monospace().color(text_dark));
                }

                body_ui.add_space(6.0);
                if show_attachments_section(
                    &mut body_ui,
                    &mut modal.attachments,
                    surface,
                    surface_dark,
                    text_dark,
                    text_muted,
                ) {
                    open_picker = true;
                }

                // Botões Enviar / Cancelar
                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 12.0, rect.bottom() - 36.0),
                    Pos2::new(rect.right() - 12.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if retro_button(&mut btn_ui, "Cancelar", Vec2::new(82.0, 24.0), false).clicked() {
                    close_modal = true;
                }
                if retro_button(&mut btn_ui, "Enviar", Vec2::new(82.0, 24.0), false).clicked() {
                    if let Some(choice) = modal.choices.get(modal.selected_idx).cloned() {
                        send_choice = Some((
                            modal.email_id.clone(),
                            modal.to_address.clone(),
                            modal.subject.clone(),
                            choice,
                            modal.attachments.clone(),
                        ));
                    }
                    close_modal = true;
                }
            });

        if open_picker {
            self.vfs_picker = Some(VfsFilePickerModal {
                target: AttachmentTarget::ReplyModal,
                current_dir: "/docs".to_string(),
                selected_file: None,
                error_msg: None,
            });
        }

        if let Some((email_id, to, subj, choice, att_paths)) = send_choice {
            let attachments = collect_vfs_attachments(kernel, &att_paths);
            let att_count = attachments.len();
            kernel.mail.push_sent_with_attachments(
                &to,
                &subj,
                &choice.reply_body,
                attachments.clone(),
            );
            kernel.save_mail_db();
            let submitted_orders = kernel.record_work_order_submission(&to, &attachments);
            kernel.emit(KernelEvent::EmailReplied {
                id: email_id,
                choice_id: choice.choice_id,
                tone: choice.tone,
            });
            self.status_line = if !submitted_orders.is_empty() {
                format!(
                    "Resposta enviada para {to} com {att_count} anexo(s) — demanda(s) {} marcada(s) como ENVIADA!",
                    submitted_orders.join(", ")
                )
            } else if att_count > 0 {
                format!("Resposta enviada para {to} com {att_count} anexo(s) do VFS.")
            } else {
                format!("Resposta enviada para {to} (salva em Enviados).")
            };
        }

        if close_modal {
            self.reply_modal = None;
        }
    }

    fn show_vfs_picker_modal(&mut self, ctx: &egui::Context, kernel: &BigKernel) {
        let Some(mut picker) = self.vfs_picker.take() else {
            return;
        };

        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            return;
        }

        let screen = ctx.screen_rect();
        let app = active_appearance(ctx);
        let surface = SystemAppearance::color(app.surface);
        let input_bg = SystemAppearance::color(app.input_bg);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_light = SystemAppearance::color(app.text_light);
        let text_muted = SystemAppearance::color(app.text_muted);

        let size = Vec2::new(450.0, 340.0);
        let pos = Pos2::new(
            (screen.center().x - size.x * 0.5 + 18.0).max(8.0),
            (screen.center().y - size.y * 0.5 + 18.0).max(8.0),
        );

        let mut close_picker = false;
        let mut confirm_attach: Option<String> = None;

        Area::new(Id::new("bigmail_vfs_picker_modal"))
            .order(Order::Tooltip)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                let rect = Rect::from_min_size(pos, size);
                ui.allocate_rect(rect, Sense::hover());
                draw_bevel_rect(ui.painter(), rect, surface, true, true);

                // Barra de título
                let title_rect = Rect::from_min_size(
                    Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                    Vec2::new(size.x - 8.0, 24.0),
                );
                draw_bevel_rect(ui.painter(), title_rect, title_active, true, false);
                ui.painter().text(
                    Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                    Align2::LEFT_CENTER,
                    "BigMail - Anexar Arquivo do VFS",
                    FontId::new(12.0, FontFamily::Monospace),
                    text_light,
                );

                let close_rect = Rect::from_min_size(
                    Pos2::new(title_rect.right() - 21.0, title_rect.top() + 3.0),
                    Vec2::new(18.0, 18.0),
                );
                let painter = ui.painter().clone();
                if retro_titlebar_button(&painter, ui, close_rect, "X").clicked() {
                    close_picker = true;
                }

                let inner = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, title_rect.bottom() + 8.0),
                    Pos2::new(rect.right() - 10.0, rect.bottom() - 40.0),
                );
                let mut body_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                body_ui.set_clip_rect(inner);

                // Atalhos rápidos de diretórios do VFS
                body_ui.horizontal_wrapped(|ui| {
                    let shortcuts = [
                        ("Home", "/home/usuario"),
                        ("Downloads", "/home/usuario/downloads"),
                        ("Docs", "/docs"),
                        ("/", "/"),
                    ];
                    for (label, path) in shortcuts {
                        if retro_button(
                            ui,
                            label,
                            Vec2::new(72.0, 20.0),
                            picker.current_dir == path,
                        )
                        .clicked()
                        {
                            picker.current_dir = path.to_string();
                            picker.selected_file = None;
                            picker.error_msg = None;
                        }
                    }
                    if retro_button(ui, ".. Subir", Vec2::new(70.0, 20.0), false).clicked() {
                        picker.current_dir =
                            VirtualFileSystem::normalize_path(&picker.current_dir, "..");
                        picker.selected_file = None;
                        picker.error_msg = None;
                    }
                });

                body_ui.add_space(4.0);
                body_ui.label(
                    RichText::new(format!("Diretorio: {}", picker.current_dir))
                        .small()
                        .monospace()
                        .color(text_muted),
                );
                body_ui.add_space(4.0);

                // Lista de arquivos e pastas no diretório atual
                let list_h = (body_ui.available_height() - 22.0).max(120.0);
                let (list_rect, _) = body_ui.allocate_exact_size(
                    Vec2::new(body_ui.available_width(), list_h),
                    Sense::hover(),
                );
                draw_bevel_rect(body_ui.painter(), list_rect, input_bg, false, true);
                let list_inner = list_rect.shrink(4.0);
                let mut list_ui = body_ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(list_inner)
                        .layout(egui::Layout::top_down(egui::Align::LEFT)),
                );
                list_ui.set_clip_rect(list_inner);

                ScrollArea::vertical()
                    .id_salt(("bigmail_vfs_picker_scroll", &picker.current_dir))
                    .auto_shrink([false, false])
                    .show(&mut list_ui, |ui| {
                        match kernel.vfs.list_dir(&picker.current_dir, false) {
                            Ok(entries) => {
                                if entries.is_empty() {
                                    ui.label(
                                        RichText::new("(Diretorio vazio)")
                                            .small()
                                            .monospace()
                                            .color(text_muted),
                                    );
                                }
                                for entry in entries {
                                    let is_selected =
                                        picker.selected_file.as_deref() == Some(&entry.path);
                                    let row_size = Vec2::new(ui.available_width(), 20.0);
                                    let (r, resp) = ui.allocate_exact_size(row_size, Sense::click());
                                    if is_selected {
                                        ui.painter().rect_filled(
                                            r,
                                            CornerRadius::ZERO,
                                            title_active,
                                        );
                                    }
                                    let label = if entry.is_dir {
                                        format!("[DIR]  {}/", entry.name)
                                    } else {
                                        format!("[ARQ]  {} ({} bytes)", entry.name, entry.size)
                                    };
                                    let fg = if is_selected { text_light } else { text_dark };
                                    ui.painter().text(
                                        Pos2::new(r.left() + 6.0, r.center().y),
                                        Align2::LEFT_CENTER,
                                        label,
                                        FontId::new(11.5, FontFamily::Monospace),
                                        fg,
                                    );
                                    if resp.clicked() {
                                        picker.error_msg = None;
                                        if entry.is_dir {
                                            picker.current_dir = entry.path;
                                            picker.selected_file = None;
                                        } else {
                                            picker.selected_file = Some(entry.path);
                                        }
                                    } else if resp.double_clicked() && !entry.is_dir {
                                        confirm_attach = Some(entry.path);
                                    }
                                }
                            }
                            Err(err) => {
                                ui.label(
                                    RichText::new(format!("Erro ao listar VFS: {err}"))
                                        .small()
                                        .monospace()
                                        .color(Color32::from_rgb(180, 40, 40)),
                                );
                            }
                        }
                    });

                if let Some(err) = &picker.error_msg {
                    body_ui.add_space(2.0);
                    body_ui.label(
                        RichText::new(err)
                            .small()
                            .monospace()
                            .color(Color32::from_rgb(180, 40, 40)),
                    );
                } else if let Some(sel) = &picker.selected_file {
                    body_ui.add_space(2.0);
                    body_ui.label(
                        RichText::new(format!("Selecionado: {sel}"))
                            .small()
                            .monospace()
                            .color(text_dark),
                    );
                }

                // Rodapé com botões Anexar / Cancelar
                let btn_area = Rect::from_min_max(
                    Pos2::new(rect.left() + 10.0, rect.bottom() - 34.0),
                    Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0),
                );
                let mut btn_ui = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(btn_area)
                        .layout(egui::Layout::right_to_left(egui::Align::Center)),
                );
                if retro_button(&mut btn_ui, "Cancelar", Vec2::new(82.0, 22.0), false).clicked() {
                    close_picker = true;
                }
                if retro_button(&mut btn_ui, "Anexar", Vec2::new(82.0, 22.0), false).clicked() {
                    if let Some(path) = picker.selected_file.clone() {
                        confirm_attach = Some(path);
                    } else {
                        picker.error_msg = Some("Selecione um arquivo antes de anexar.".to_string());
                    }
                }
            });

        if let Some(path) = confirm_attach {
            match kernel.vfs.read_file(&path) {
                Ok(_) => {
                    let target_list = match picker.target {
                        AttachmentTarget::Composer => Some(&mut self.compose_attachments),
                        AttachmentTarget::ReplyModal => {
                            self.reply_modal.as_mut().map(|m| &mut m.attachments)
                        }
                    };
                    if let Some(list) = target_list {
                        if !list.iter().any(|p| p == &path) {
                            list.push(path.clone());
                        }
                    }
                    self.status_line = format!("Arquivo anexado do VFS: {path}");
                    close_picker = true;
                }
                Err(err) => {
                    picker.error_msg = Some(format!("Nao foi possivel anexar: {err}"));
                }
            }
        }

        if !close_picker {
            self.vfs_picker = Some(picker);
        }
    }

    fn save_attachment(&mut self, att: &EmailAttachment, kernel: &mut BigKernel, open_after: bool) {
        match kernel.write_vfs_file(&att.vfs_path, &att.content) {
            Ok(()) => {
                self.status_line = format!("Anexo salvo no VFS: {}", att.vfs_path);
                kernel.emit(KernelEvent::AttachmentExtracted {
                    filename: att.filename.clone(),
                    vfs_path: att.vfs_path.clone(),
                });
                if open_after {
                    kernel.dispatch(SystemCommand::OpenFile(att.vfs_path.clone()));
                }
            }
            Err(err) => {
                self.status_line = format!("Erro ao salvar anexo: {err}");
            }
        }
    }
}

fn show_attachments_section(
    ui: &mut Ui,
    attachments: &mut Vec<String>,
    surface: Color32,
    border_col: Color32,
    text_dark: Color32,
    text_muted: Color32,
) -> bool {
    let mut open_picker = false;
    let mut remove_idx: Option<usize> = None;

    Frame::NONE
        .fill(surface)
        .stroke(Stroke::new(1.0_f32, border_col))
        .corner_radius(CornerRadius::ZERO)
        .inner_margin(egui::Margin::symmetric(6, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new("Anexos do VFS:")
                        .small()
                        .strong()
                        .monospace()
                        .color(text_dark),
                );
                if retro_button(
                    ui,
                    "Anexar Arquivo do VFS...",
                    Vec2::new(168.0, 20.0),
                    false,
                )
                .clicked()
                {
                    open_picker = true;
                }
                if attachments.is_empty() {
                    ui.label(
                        RichText::new("(nenhum arquivo anexado)")
                            .small()
                            .monospace()
                            .color(text_muted),
                    );
                }
            });

            if !attachments.is_empty() {
                ui.add_space(3.0);
                ui.horizontal_wrapped(|ui| {
                    for (idx, path) in attachments.iter().enumerate() {
                        let filename = path.rsplit('/').next().unwrap_or(path);
                        Frame::NONE
                            .stroke(Stroke::new(1.0_f32, border_col))
                            .corner_radius(CornerRadius::ZERO)
                            .inner_margin(egui::Margin::symmetric(5, 2))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("[{filename}]"))
                                            .small()
                                            .monospace()
                                            .color(text_dark),
                                    );
                                    if retro_button(ui, "X", Vec2::new(18.0, 16.0), false)
                                        .clicked()
                                    {
                                        remove_idx = Some(idx);
                                    }
                                });
                            });
                    }
                });
            }
        });

    if let Some(idx) = remove_idx {
        attachments.remove(idx);
    }

    open_picker
}

fn collect_vfs_attachments(kernel: &BigKernel, paths: &[String]) -> Vec<EmailAttachment> {
    let mut out = Vec::with_capacity(paths.len());
    for path in paths {
        if let Ok(content) = kernel.vfs.read_file(path) {
            let filename = path.rsplit('/').next().unwrap_or(path).to_string();
            let mime_hint = if filename.ends_with(".json") {
                "application/json"
            } else if filename.ends_with(".lua") {
                "text/x-lua"
            } else if filename.ends_with(".sh") {
                "application/x-bigos-script"
            } else {
                "text/plain"
            }
            .to_string();
            out.push(EmailAttachment {
                filename,
                vfs_path: path.clone(),
                content,
                mime_hint,
            });
        }
    }
    out
}

fn truncate(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let cut: String = s.chars().take(max_chars.saturating_sub(2)).collect();
        format!("{cut}..")
    }
}
