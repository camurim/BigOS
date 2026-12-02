use egui::{
    Align2, ComboBox, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Slider, TextEdit, Ui, Vec2,
};

use crate::kernel::config::{
    BevelDepth, FontScale, SystemAppearance, ThemePreset, WallpaperMode, WallpaperPattern,
};
use crate::kernel::events::SystemCommand;
use crate::kernel::process::WindowId;
use crate::kernel::BigKernel;
use crate::ui::desktop::draw_wallpaper;
use crate::ui::theme::{draw_bevel_rect, draw_bevel_rect_styled, palette, retro_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SettingsTab {
    Wallpaper,
    ColorsAndThemes,
    StyleAndBorder,
}

/// Aplicativo "Painel de Controle / Aparência" inspirado no CDE Style Manager e Win95 Display Properties.
pub struct SettingsState {
    tab: SettingsTab,
    draft: SystemAppearance,
    wallpaper_path_input: String,
    dirty: bool,
}

impl SettingsState {
    pub fn from_kernel(kernel: &BigKernel) -> Self {
        let current = kernel.appearance.clone();
        let wallpaper_path_input = current.wallpaper_vfs_path.clone().unwrap_or_default();
        Self {
            tab: SettingsTab::ColorsAndThemes,
            draft: current,
            wallpaper_path_input,
            dirty: false,
        }
    }

    pub fn show(&mut self, ui: &mut Ui, window_id: WindowId, kernel: &mut BigKernel) {
        // 1. Abas retrô no topo
        ui.horizontal(|ui| {
            if retro_button(
                ui,
                "Papel de Parede",
                Vec2::new(124.0, 22.0),
                self.tab == SettingsTab::Wallpaper,
            )
            .clicked()
            {
                self.tab = SettingsTab::Wallpaper;
            }
            if retro_button(
                ui,
                "Cores & Temas",
                Vec2::new(118.0, 22.0),
                self.tab == SettingsTab::ColorsAndThemes,
            )
            .clicked()
            {
                self.tab = SettingsTab::ColorsAndThemes;
            }
            if retro_button(
                ui,
                "Estilo & Borda",
                Vec2::new(118.0, 22.0),
                self.tab == SettingsTab::StyleAndBorder,
            )
            .clicked()
            {
                self.tab = SettingsTab::StyleAndBorder;
            }
        });

        ui.add_space(4.0);

        // 2. Janela de Pré-visualização (Preview) em miniatura em tempo real
        self.render_preview(ui);

        ui.add_space(6.0);

        // 3. Conteúdo da aba selecionada dentro de um painel rebaixado
        let avail = ui.available_size();
        let body_h = (avail.y - 34.0).max(110.0);
        let (body_rect, _) = ui.allocate_exact_size(Vec2::new(avail.x, body_h), Sense::hover());
        draw_bevel_rect(
            ui.painter(),
            body_rect,
            SystemAppearance::color(kernel.appearance.surface_light),
            false,
            true,
        );

        let inner = body_rect.shrink(8.0);
        let mut body_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        body_ui.set_clip_rect(inner);

        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut body_ui, |ui| match self.tab {
                SettingsTab::Wallpaper => self.show_wallpaper_tab(ui),
                SettingsTab::ColorsAndThemes => self.show_colors_tab(ui),
                SettingsTab::StyleAndBorder => self.show_style_tab(ui),
            });

        ui.add_space(6.0);

        // 4. Botões clássicos na base: OK, Cancelar e Aplicar
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if retro_button(ui, "Aplicar", Vec2::new(78.0, 24.0), false).clicked() {
                self.apply_draft(kernel);
            }
            if retro_button(ui, "Cancelar", Vec2::new(82.0, 24.0), false).clicked() {
                kernel.dispatch(SystemCommand::CloseWindow(window_id));
            }
            if retro_button(ui, "OK", Vec2::new(72.0, 24.0), false).clicked() {
                self.apply_draft(kernel);
                kernel.dispatch(SystemCommand::CloseWindow(window_id));
            }

            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if retro_button(ui, "Resetar Fabrica...", Vec2::new(138.0, 24.0), false).clicked()
                {
                    kernel.dispatch(SystemCommand::RequestFactoryReset);
                }
                let status = if self.dirty {
                    format!("Preview: {} (nao aplicado)", self.draft.theme_name)
                } else {
                    format!("Ativo: {}", kernel.appearance.theme_name)
                };
                ui.label(RichText::new(status).small().color(palette::TEXT_MUTED));
            });
        });
    }

    fn apply_draft(&mut self, kernel: &mut BigKernel) {
        let trimmed = self.wallpaper_path_input.trim().to_string();
        self.draft.wallpaper_vfs_path = if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        };
        self.dirty = false;
        kernel.dispatch(SystemCommand::ApplyAppearance(self.draft.clone()));
    }

    fn render_preview(&self, ui: &mut Ui) {
        let preview_size = Vec2::new(ui.available_width(), 118.0);
        let (rect, _) = ui.allocate_exact_size(preview_size, Sense::hover());

        // Moldura de monitor retrô ao redor do preview
        draw_bevel_rect(ui.painter(), rect, palette::SURFACE_DARK, false, true);
        let screen = rect.shrink(5.0);
        let painter = ui.painter_at(screen);

        // Papel de parede usando o rascunho atual
        draw_wallpaper(&painter, screen, &self.draft, None);

        // Mini janela dentro do preview
        let mini_win = Rect::from_center_size(
            Pos2::new(screen.center().x - 24.0, screen.center().y + 2.0),
            Vec2::new(220.0, 82.0),
        );
        let surface = SystemAppearance::color(self.draft.surface);
        let title_active = SystemAppearance::color(self.draft.title_active);
        let text_dark = SystemAppearance::color(self.draft.text_dark);
        let text_light = SystemAppearance::color(self.draft.text_light);
        let accent = SystemAppearance::color(self.draft.accent);
        let scale = self.draft.font_scale.multiplier();

        draw_bevel_rect_styled(&painter, mini_win, surface, true, true, &self.draft);

        let mini_title = Rect::from_min_size(
            Pos2::new(mini_win.left() + 3.0, mini_win.top() + 3.0),
            Vec2::new(mini_win.width() - 6.0, 18.0),
        );
        draw_bevel_rect_styled(&painter, mini_title, title_active, true, false, &self.draft);
        painter.text(
            Pos2::new(mini_title.left() + 6.0, mini_title.center().y),
            Align2::LEFT_CENTER,
            format!("Janela - {}", self.draft.theme_name),
            FontId::new(10.5 * scale, FontFamily::Monospace),
            text_light,
        );

        painter.text(
            Pos2::new(mini_win.left() + 10.0, mini_title.bottom() + 14.0),
            Align2::LEFT_CENTER,
            "Exemplo de texto retrô",
            FontId::new(10.5 * scale, FontFamily::Monospace),
            text_dark,
        );

        let mini_btn = Rect::from_min_size(
            Pos2::new(mini_win.right() - 72.0, mini_win.bottom() - 24.0),
            Vec2::new(62.0, 18.0),
        );
        draw_bevel_rect_styled(&painter, mini_btn, surface, true, true, &self.draft);
        painter.text(
            mini_btn.center(),
            Align2::CENTER_CENTER,
            "Botao",
            FontId::new(10.0 * scale, FontFamily::Monospace),
            text_dark,
        );

        // Pequeno chip de cor de destaque ao lado da mini janela
        let badge = Rect::from_min_size(
            Pos2::new(mini_win.right() + 14.0, mini_win.top() + 10.0),
            Vec2::new(72.0, 22.0),
        );
        draw_bevel_rect_styled(&painter, badge, accent, true, true, &self.draft);
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Destaque",
            FontId::new(10.0, FontFamily::Monospace),
            text_dark,
        );
    }

    fn show_wallpaper_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Padrao procedural:");
            ComboBox::from_id_salt("wallpaper_pattern_combo")
                .selected_text(self.draft.wallpaper_pattern.label())
                .show_ui(ui, |ui| {
                    for &pat in WallpaperPattern::ALL {
                        if ui
                            .selectable_value(&mut self.draft.wallpaper_pattern, pat, pat.label())
                            .changed()
                        {
                            self.dirty = true;
                        }
                    }
                });
        });

        ui.add_space(6.0);

        ui.horizontal(|ui| {
            ui.label("Cor de fundo:");
            if ui
                .color_edit_button_srgb(&mut self.draft.desktop_bg)
                .changed()
            {
                self.draft.theme_name = "Personalizado".to_string();
                self.dirty = true;
            }

            ui.add_space(12.0);
            ui.label("Cor do padrao:");
            if ui
                .color_edit_button_srgb(&mut self.draft.desktop_pattern_color)
                .changed()
            {
                self.draft.theme_name = "Personalizado".to_string();
                self.dirty = true;
            }
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label("Modo da imagem:");
            ComboBox::from_id_salt("wallpaper_mode_combo")
                .selected_text(self.draft.wallpaper_mode.label())
                .show_ui(ui, |ui| {
                    for &mode in WallpaperMode::ALL {
                        if ui
                            .selectable_value(&mut self.draft.wallpaper_mode, mode, mode.label())
                            .changed()
                        {
                            self.dirty = true;
                        }
                    }
                });
        });

        ui.add_space(6.0);
        ui.label("Imagem externa/VFS (opcional, ex: assets/bigos_icon.png ou /docs/wallpapers/img.png):");
        let resp = ui.add_sized(
            Vec2::new(ui.available_width(), 22.0),
            TextEdit::singleline(&mut self.wallpaper_path_input)
                .hint_text("Deixe vazio para usar apenas o padrao procedural"),
        );
        if resp.changed() {
            self.dirty = true;
        }
    }

    fn show_colors_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Esquema de cores:");
            ComboBox::from_id_salt("theme_preset_combo")
                .selected_text(&self.draft.theme_name)
                .width(210.0)
                .show_ui(ui, |ui| {
                    for &preset in ThemePreset::ALL {
                        let selected = self.draft.theme_name == preset.name();
                        if ui.selectable_label(selected, preset.name()).clicked() {
                            let keep_rounding = self.draft.rounding;
                            let keep_bevel = self.draft.bevel_depth;
                            let keep_font = self.draft.font_scale;
                            self.draft = SystemAppearance::from_preset(preset);
                            self.draft.rounding = keep_rounding;
                            self.draft.bevel_depth = keep_bevel;
                            self.draft.font_scale = keep_font;
                            self.dirty = true;
                        }
                    }
                });
        });

        ui.add_space(8.0);
        ui.label("Personalizacao fina das cores:");
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            ui.label("Barra de titulo ativa:");
            if ui
                .color_edit_button_srgb(&mut self.draft.title_active)
                .changed()
            {
                self.draft.theme_name = "Personalizado".to_string();
                self.dirty = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Fundo de janela:      ");
            if ui
                .color_edit_button_srgb(&mut self.draft.surface)
                .changed()
            {
                self.draft.sync_derived_surface_colors();
                self.draft.theme_name = "Personalizado".to_string();
                self.dirty = true;
            }
        });

        ui.horizontal(|ui| {
            ui.label("Cor de destaque:      ");
            if ui
                .color_edit_button_srgb(&mut self.draft.accent)
                .changed()
            {
                self.draft.theme_name = "Personalizado".to_string();
                self.dirty = true;
            }
        });

        if self.draft.is_ugly() {
            ui.add_space(6.0);
            ui.label(
                RichText::new("Aviso: o Big provavelmente vai reclamar dessa combinacao de cores!")
                    .small()
                    .color(palette::ACCENT_AMBER),
            );
        }
    }

    fn show_style_tab(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label("Arredondamento das bordas:");
            if ui
                .add(Slider::new(&mut self.draft.rounding, 0.0..=6.0).suffix(" px"))
                .changed()
            {
                self.dirty = true;
            }
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label("Profundidade do chanfro 3D:");
            for &depth in BevelDepth::ALL {
                if retro_button(
                    ui,
                    depth.label(),
                    Vec2::new(0.0, 22.0),
                    self.draft.bevel_depth == depth,
                )
                .clicked()
                {
                    self.draft.bevel_depth = depth;
                    self.dirty = true;
                }
            }
        });

        ui.add_space(8.0);

        ui.horizontal(|ui| {
            ui.label("Escala da fonte:");
            for &scale in FontScale::ALL {
                if retro_button(
                    ui,
                    scale.label(),
                    Vec2::new(0.0, 22.0),
                    self.draft.font_scale == scale,
                )
                .clicked()
                {
                    self.draft.font_scale = scale;
                    self.dirty = true;
                }
            }
        });

        ui.add_space(8.0);
        if retro_button(ui, "Restaurar Padrao 90s (rounding=0)", Vec2::new(0.0, 22.0), false)
            .clicked()
        {
            self.draft = SystemAppearance::default();
            self.wallpaper_path_input.clear();
            self.dirty = true;
        }
    }
}

// Re-export não utilizado apenas evita warning caso CornerRadius seja necessário no futuro
#[allow(dead_code)]
const _ZERO_CORNER: CornerRadius = CornerRadius::ZERO;
