use egui::{Color32, CornerRadius, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, Ui, Vec2};

use crate::kernel::events::SystemCommand;
use crate::kernel::vfs::{DirEntry, VirtualFileSystem};
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, palette, retro_button};

/// Estado do Explorador de Arquivos integrado ao VFS.
pub struct FileManagerState {
    current_dir: String,
    selected_path: Option<String>,
    show_hidden: bool,
    status_msg: Option<String>,
}

impl Default for FileManagerState {
    fn default() -> Self {
        Self::new_at("/home/usuario".to_string())
    }
}

impl FileManagerState {
    pub fn new_at(initial_dir: String) -> Self {
        Self {
            current_dir: initial_dir,
            selected_path: None,
            show_hidden: false,
            status_msg: None,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        ui.horizontal(|ui| {
            if retro_button(ui, "Subir", Vec2::new(54.0, 22.0), false).clicked() {
                self.current_dir = VirtualFileSystem::normalize_path(&self.current_dir, "..");
                self.selected_path = None;
                self.status_msg = None;
            }
            if retro_button(ui, "Home", Vec2::new(50.0, 22.0), false).clicked() {
                self.current_dir = "/home/usuario".to_string();
                self.selected_path = None;
                self.status_msg = None;
            }
            if retro_button(ui, "/", Vec2::new(26.0, 22.0), false).clicked() {
                self.current_dir = "/".to_string();
                self.selected_path = None;
                self.status_msg = None;
            }
            if retro_button(ui, "Ocultos", Vec2::new(66.0, 22.0), self.show_hidden).clicked() {
                self.show_hidden = !self.show_hidden;
            }

            let path_w = ui.available_width().max(60.0);
            let (path_rect, _) = ui.allocate_exact_size(Vec2::new(path_w, 22.0), Sense::hover());
            draw_bevel_rect(ui.painter(), path_rect, palette::INPUT_BG, false, true);
            ui.painter().text(
                Pos2::new(path_rect.left() + 6.0, path_rect.center().y),
                egui::Align2::LEFT_CENTER,
                &self.current_dir,
                egui::FontId::new(12.0, egui::FontFamily::Monospace),
                palette::TEXT_DARK,
            );
        });

        ui.add_space(4.0);

        let avail = ui.available_size();
        let list_h = (avail.y - 26.0).max(80.0);
        let (list_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, list_h), Sense::hover());
        draw_bevel_rect(ui.painter(), list_rect, palette::INPUT_BG, false, true);

        let inner = list_rect.shrink(4.0);
        let mut list_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        list_ui.set_clip_rect(inner);

        let entries = kernel
            .vfs
            .list_dir(&self.current_dir, self.show_hidden)
            .unwrap_or_default();
        let count = entries.len();

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut list_ui, |ui| {
                for entry in entries {
                    let is_selected = self.selected_path.as_deref() == Some(entry.path.as_str());
                    let row_size = Vec2::new(ui.available_width(), 28.0);
                    let (row_rect, resp) = ui.allocate_exact_size(row_size, Sense::click());

                    if is_selected {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            palette::SELECTION_BG,
                        );
                    } else if resp.hovered() {
                        ui.painter().rect_filled(
                            row_rect,
                            CornerRadius::ZERO,
                            palette::SURFACE_LIGHT,
                        );
                    }

                    // Ícone retrô chanfrado (pasta, disquete ou folha de texto)
                    let icon_rect = Rect::from_min_size(
                        Pos2::new(row_rect.left() + 6.0, row_rect.top() + 4.0),
                        Vec2::new(22.0, 20.0),
                    );
                    draw_vfs_entry_icon(ui.painter(), icon_rect, &entry);

                    let text_color = if is_selected {
                        palette::TEXT_LIGHT
                    } else {
                        palette::TEXT_DARK
                    };

                    let perms = &entry.metadata.permissions;
                    let tag = if entry.is_dir {
                        ""
                    } else if perms.locked {
                        " [BLOQUEADO]"
                    } else if entry.name.ends_with(".bgame") {
                        " [GAME]"
                    } else if entry.name.ends_with(".bmusic") {
                        " [MUS]"
                    } else if perms.readonly {
                        " [RO]"
                    } else {
                        ""
                    };

                    let meta = if entry.is_dir {
                        format!("{} itens", entry.size)
                    } else {
                        format!("{} | {} B", perms.flags_string(), entry.size)
                    };

                    ui.painter().text(
                        Pos2::new(icon_rect.right() + 8.0, row_rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        format!("{}{tag}", entry.name),
                        egui::FontId::new(12.5, egui::FontFamily::Monospace),
                        text_color,
                    );
                    ui.painter().text(
                        Pos2::new(row_rect.right() - 8.0, row_rect.center().y),
                        egui::Align2::RIGHT_CENTER,
                        meta,
                        egui::FontId::new(11.0, egui::FontFamily::Monospace),
                        text_color,
                    );

                    if resp.clicked() {
                        self.selected_path = Some(entry.path.clone());
                        self.status_msg = None;
                    }
                    if resp.double_clicked() {
                        if entry.is_dir {
                            self.current_dir = entry.path;
                            self.selected_path = None;
                            self.status_msg = None;
                        } else {
                            match kernel.read_vfs_file(&entry.path) {
                                Ok(_) => {
                                    self.status_msg = None;
                                    if entry.name.ends_with(".bgame") {
                                        kernel.dispatch(SystemCommand::RunBgame(entry.path));
                                    } else if entry.name.ends_with(".bmusic") {
                                        kernel.dispatch(SystemCommand::PlayMusic(entry.path));
                                    } else {
                                        kernel.dispatch(SystemCommand::OpenFile(entry.path));
                                    }
                                }
                                Err(err) => {
                                    self.status_msg = Some(err.to_string());
                                }
                            }
                        }
                    }
                }
            });

        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let footer = self
                .status_msg
                .clone()
                .unwrap_or_else(|| format!("{count} item(ns) — duplo clique para abrir"));
            ui.label(RichText::new(footer).small().color(palette::TEXT_MUTED));
        });
    }
}

/// Desenha ícones retrô (pastas chanfradas, disquetes 3.5" e folhas de texto) via `Painter`.
fn draw_vfs_entry_icon(painter: &egui::Painter, rect: Rect, entry: &DirEntry) {
    if entry.is_dir {
        // Pasta chanfrada estilo IRIX/Amiga
        let tab = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 1.0),
            Pos2::new(rect.left() + 10.0, rect.top() + 6.0),
        );
        draw_bevel_rect(painter, tab, Color32::from_rgb(206, 174, 102), true, true);
        let body = Rect::from_min_max(
            Pos2::new(rect.left() + 1.0, rect.top() + 5.0),
            Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
        );
        draw_bevel_rect(painter, body, Color32::from_rgb(222, 190, 116), true, true);
    } else if !entry.name.ends_with(".txt") {
        // Disquete 3.5" retrô para binários, configs e logs do sistema
        let shell = rect.shrink(1.0);
        draw_bevel_rect(painter, shell, palette::TITLE_ACTIVE, true, true);
        // Obturador metálico superior
        let shutter = Rect::from_min_max(
            Pos2::new(shell.left() + 5.0, shell.top() + 1.0),
            Pos2::new(shell.right() - 4.0, shell.top() + 7.0),
        );
        painter.rect_filled(shutter, CornerRadius::ZERO, palette::SURFACE_LIGHT);
        // Etiqueta inferior clara
        let label = Rect::from_min_max(
            Pos2::new(shell.left() + 3.0, shell.bottom() - 7.0),
            Pos2::new(shell.right() - 3.0, shell.bottom() - 2.0),
        );
        painter.rect_filled(label, CornerRadius::ZERO, palette::INPUT_BG);
    } else {
        // Folha de documento de texto chanfrada
        let page = Rect::from_min_max(
            Pos2::new(rect.left() + 3.0, rect.top() + 1.0),
            Pos2::new(rect.right() - 3.0, rect.bottom() - 1.0),
        );
        draw_bevel_rect(painter, page, palette::INPUT_BG, true, true);
        for row in 0..3 {
            let y = page.top() + 5.0 + row as f32 * 4.0;
            painter.line_segment(
                [Pos2::new(page.left() + 3.0, y), Pos2::new(page.right() - 3.0, y)],
                Stroke::new(1.0_f32, palette::TITLE_ACTIVE),
            );
        }
    }

    // Selo visual de cadeado quando o arquivo está bloqueado
    if entry.metadata.permissions.locked {
        let lock_badge = Rect::from_min_size(
            Pos2::new(rect.right() - 8.0, rect.bottom() - 8.0),
            Vec2::new(8.0, 8.0),
        );
        painter.rect_filled(lock_badge, CornerRadius::ZERO, palette::ACCENT_AMBER);
        painter.rect_stroke(
            lock_badge,
            CornerRadius::ZERO,
            Stroke::new(1.0_f32, palette::BORDER_DARK),
            egui::StrokeKind::Inside,
        );
    }
}
