use egui::{CornerRadius, Frame, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, palette, retro_button};

/// Estado do Bloco de Notas retrô (`bignote`) integrado ao VFS.
pub struct NotepadState {
    file_path: String,
    buffer: String,
    readonly: bool,
    dirty: bool,
    status: String,
}

impl NotepadState {
    pub fn open(file_path: String, kernel: &mut BigKernel) -> Self {
        let readonly = kernel
            .vfs
            .stat(&file_path)
            .map(|st| st.metadata.permissions.readonly)
            .unwrap_or(false);

        match kernel.read_vfs_file(&file_path) {
            Ok(content) => Self {
                file_path,
                buffer: content,
                readonly,
                dirty: false,
                status: if readonly {
                    "Somente leitura (protegido)".to_string()
                } else {
                    "Pronto".to_string()
                },
            },
            Err(err) => Self {
                file_path,
                buffer: format!("[ERRO DE ACESSO]\n{err}"),
                readonly: true,
                dirty: false,
                status: "Acesso negado".to_string(),
            },
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        ui.horizontal(|ui| {
            if retro_button(ui, "Salvar", Vec2::new(66.0, 22.0), false).clicked() {
                match kernel.write_vfs_file(&self.file_path, &self.buffer) {
                    Ok(()) => {
                        self.dirty = false;
                        self.status = "Salvo no VFS".to_string();
                    }
                    Err(err) => {
                        self.status = format!("Bloqueado: {err}");
                    }
                }
            }
            if retro_button(ui, "Recarregar", Vec2::new(86.0, 22.0), false).clicked() {
                match kernel.read_vfs_file(&self.file_path) {
                    Ok(content) => {
                        self.buffer = content;
                        self.dirty = false;
                        self.status = if self.readonly {
                            "Recarregado (somente leitura)".to_string()
                        } else {
                            "Recarregado".to_string()
                        };
                    }
                    Err(err) => {
                        self.status = format!("Erro: {err}");
                    }
                }
            }

            let badge = if self.readonly {
                "[SOMENTE LEITURA]"
            } else {
                "[EDITAVEL]"
            };
            let badge_color = if self.readonly {
                palette::ACCENT_AMBER
            } else {
                palette::TITLE_ACTIVE
            };
            ui.label(RichText::new(badge).small().strong().color(badge_color));
        });

        ui.add_space(4.0);

        let avail = ui.available_size();
        let editor_h = (avail.y - 24.0).max(80.0);
        let (editor_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, editor_h), egui::Sense::hover());
        let bg = if self.readonly {
            palette::SURFACE_LIGHT
        } else {
            palette::INPUT_BG
        };
        draw_bevel_rect(ui.painter(), editor_rect, bg, false, true);

        let inner = editor_rect.shrink(4.0);
        let mut editor_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        editor_ui.set_clip_rect(inner);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut editor_ui, |ui| {
                let mut scratch = if self.readonly {
                    self.buffer.clone()
                } else {
                    String::new()
                };

                let target_buf = if self.readonly {
                    &mut scratch
                } else {
                    &mut self.buffer
                };

                let resp = Frame::NONE
                    .fill(bg)
                    .corner_radius(CornerRadius::ZERO)
                    .show(ui, |ui| {
                        ui.add_sized(
                            ui.available_size(),
                            TextEdit::multiline(target_buf)
                                .frame(false)
                                .font(egui::TextStyle::Monospace),
                        )
                    })
                    .inner;

                if resp.changed() {
                    if self.readonly {
                        // Descarta alteração e dispara evento no EventBus
                        self.status = "Alteracao bloqueada: arquivo somente leitura!".to_string();
                        kernel.emit(KernelEvent::FileAccessDenied {
                            path: self.file_path.clone(),
                            reason: "Tentativa de editar arquivo somente leitura no Bloco de Notas"
                                .to_string(),
                        });
                    } else {
                        self.dirty = true;
                        self.status = "Modificado (nao salvo)".to_string();
                    }
                }
            });

        ui.add_space(3.0);
        ui.horizontal(|ui| {
            let state_label = if self.dirty {
                format!("* {}", self.status)
            } else {
                self.status.clone()
            };
            ui.label(
                RichText::new(format!(
                    "{} | {state_label} | {} bytes",
                    self.file_path,
                    self.buffer.len()
                ))
                .small()
                .color(palette::TEXT_MUTED),
            );
        });
    }
}
