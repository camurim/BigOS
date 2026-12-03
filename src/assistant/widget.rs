use egui::{
    Align2, Area, Color32, ColorImage, Context, CornerRadius, FontFamily, FontId, Id, Order, Pos2,
    Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};

use crate::assistant::brain::{BigBrain, BigMood};
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, palette, retro_button};

const EXTERNAL_SPRITESHEET_PATH: &str = "assets/big_spritesheet.png";
const EMBEDDED_SPRITESHEET_PNG: &[u8] = include_bytes!("../../assets/big_spritesheet.png");

const SHEET_COLS: usize = 4;
const SHEET_ROWS: usize = 3;
const TYPEWRITER_CHARS_PER_SEC: f32 = 48.0;

/// Widget flutuante do assistente "Big" (estilo Clippit retrô) com suporte a
/// spritesheet 4x3 de expressões (`assets/big_spritesheet.png`, embutida no binário
/// ou sobrescrita externamente), fallback vetorial chibi e balão de fala typewriter.
pub struct BigFloatingWidget {
    /// Offset relativo ao canto inferior direito do desktop (permite arrastar o Big).
    offset: Vec2,
    minimized: bool,
    sprite_checked: bool,
    spritesheet_texture: Option<TextureHandle>,
    last_speech_version: u64,
    revealed_chars: f32,
    anim_time: f32,
}

impl Default for BigFloatingWidget {
    fn default() -> Self {
        Self {
            offset: Vec2::new(-18.0, -14.0),
            minimized: false,
            sprite_checked: false,
            spritesheet_texture: None,
            last_speech_version: 0,
            revealed_chars: 0.0,
            anim_time: 0.0,
        }
    }
}

impl BigFloatingWidget {
    /// Carrega a spritesheet 4x3 (priorizando `assets/big_spritesheet.png` externo
    /// para facilitar customização por mods, com fallback para a versão embutida no binário).
    fn ensure_sprite_loaded(&mut self, ctx: &Context) {
        if self.sprite_checked {
            return;
        }
        self.sprite_checked = true;

        let external_bytes = std::fs::read(EXTERNAL_SPRITESHEET_PATH).ok();
        let bytes: &[u8] = external_bytes
            .as_deref()
            .unwrap_or(EMBEDDED_SPRITESHEET_PNG);

        let Ok(img) = image::load_from_memory(bytes) else {
            return;
        };
        let rgba = img.to_rgba8();
        let size = [rgba.width() as usize, rgba.height() as usize];
        let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
        let handle = ctx.load_texture("big_spritesheet", color_image, TextureOptions::LINEAR);
        self.spritesheet_texture = Some(handle);
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        desktop_rect: Rect,
        brain: &mut BigBrain,
        kernel: &mut BigKernel,
        dt: f32,
    ) {
        self.ensure_sprite_loaded(ctx);
        self.anim_time += dt.max(0.0);

        // Reinicia o efeito typewriter quando chega uma nova fala do BigBrain
        if self.last_speech_version != brain.speech_version {
            let had_previous = self.last_speech_version != 0;
            self.last_speech_version = brain.speech_version;
            self.revealed_chars = 0.0;
            // Se estava minimizado e chegou uma fala nova (ex: Chamar o Big ou Shutdown), expande!
            if had_previous && self.minimized {
                self.minimized = false;
            }
        }

        let total_chars = brain.current_speech.chars().count();
        let is_typing = (self.revealed_chars as usize) < total_chars;
        if is_typing && !self.minimized {
            self.revealed_chars = (self.revealed_chars
                + dt.max(0.016) * TYPEWRITER_CHARS_PER_SEC)
                .min(total_chars as f32);
            ctx.request_repaint();
        }

        let widget_size = if self.minimized {
            Vec2::new(112.0, 34.0)
        } else {
            Vec2::new(336.0, 310.0)
        };

        let anchor = Pos2::new(
            desktop_rect.right() - widget_size.x + self.offset.x,
            desktop_rect.bottom() - widget_size.y + self.offset.y,
        );
        let pos = Pos2::new(
            anchor.x.clamp(
                desktop_rect.left() + 6.0,
                (desktop_rect.right() - widget_size.x - 6.0).max(6.0),
            ),
            anchor.y.clamp(
                desktop_rect.top() + 6.0,
                (desktop_rect.bottom() - widget_size.y - 6.0).max(6.0),
            ),
        );

        Area::new(Id::new("bigos_floating_big"))
            .order(Order::Foreground)
            .fixed_pos(pos)
            .show(ctx, |ui| {
                if self.minimized {
                    self.show_minimized_pill(ui, pos, widget_size, brain);
                } else {
                    self.show_full_overlay(ui, pos, widget_size, brain, kernel, is_typing);
                }
            });
    }

    fn show_minimized_pill(&mut self, ui: &mut Ui, pos: Pos2, size: Vec2, brain: &BigBrain) {
        let rect = Rect::from_min_size(pos, size);
        let resp = ui.allocate_rect(rect, Sense::click_and_drag());
        if resp.dragged() {
            self.offset += resp.drag_delta();
        }
        if resp.clicked() {
            self.minimized = false;
        }
        draw_bevel_rect(ui.painter(), rect, palette::SURFACE, true, true);
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            format!("Big [{}%]", brain.paciencia),
            FontId::new(12.0, FontFamily::Monospace),
            palette::TEXT_DARK,
        );
    }

    fn show_full_overlay(
        &mut self,
        ui: &mut Ui,
        pos: Pos2,
        size: Vec2,
        brain: &mut BigBrain,
        kernel: &mut BigKernel,
        is_typing: bool,
    ) {
        let root_rect = Rect::from_min_size(pos, size);
        ui.allocate_rect(root_rect, Sense::hover());

        // 1. Balão de fala retrô (estilo Office 97 papel creme, sem cantos arredondados)
        let bubble_h = 158.0;
        let bubble_rect = Rect::from_min_size(pos, Vec2::new(size.x, bubble_h));
        let bubble_bg = Color32::from_rgb(248, 243, 212);

        draw_bevel_rect(ui.painter(), bubble_rect, bubble_bg, true, true);

        // Pontinha triangular do balão apontando para o personagem Big abaixo à direita
        let tail_base_x = bubble_rect.right() - 62.0;
        let tail_y = bubble_rect.bottom();
        let tail_pts = vec![
            Pos2::new(tail_base_x - 10.0, tail_y - 1.0),
            Pos2::new(tail_base_x + 8.0, tail_y - 1.0),
            Pos2::new(tail_base_x + 4.0, tail_y + 13.0),
        ];
        ui.painter().add(egui::Shape::convex_polygon(
            tail_pts,
            bubble_bg,
            Stroke::new(1.0_f32, palette::BORDER_DARK),
        ));
        ui.painter().line_segment(
            [
                Pos2::new(tail_base_x - 8.0, tail_y - 1.0),
                Pos2::new(tail_base_x + 6.0, tail_y - 1.0),
            ],
            Stroke::new(2.0_f32, bubble_bg),
        );

        // Conteúdo interno do balão de fala
        let inner_bubble = bubble_rect.shrink2(Vec2::new(8.0, 6.0));
        let mut bubble_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_bubble)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        bubble_ui.set_clip_rect(inner_bubble);

        // Cabeçalho discreto do balão (humor + botão recolher)
        bubble_ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("BIG // {}", brain.humor.label()))
                    .small()
                    .strong()
                    .color(mood_accent(brain.humor)),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if retro_button(ui, "_", Vec2::new(20.0, 16.0), false).clicked() {
                    self.minimized = true;
                }
            });
        });

        bubble_ui.add_space(2.0);

        // Texto com efeito typewriter (clique no texto completa instantaneamente)
        let visible_count = self.revealed_chars as usize;
        let visible_text: String = brain.current_speech.chars().take(visible_count).collect();
        let display_text = if is_typing {
            format!("{visible_text}_")
        } else {
            visible_text
        };

        let replies_height = 48.0;
        let text_area = Rect::from_min_max(
            bubble_ui.cursor().min,
            Pos2::new(inner_bubble.right(), inner_bubble.bottom() - replies_height - 4.0),
        );
        let text_resp = bubble_ui.allocate_rect(text_area, Sense::click());
        if text_resp.clicked() && is_typing {
            self.revealed_chars = brain.current_speech.chars().count() as f32;
        }
        let mut text_ui = bubble_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(text_area)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        text_ui.set_clip_rect(text_area);
        text_ui.label(
            RichText::new(display_text)
                .monospace()
                .size(11.5)
                .color(palette::TEXT_DARK),
        );

        // Botões de resposta rápida sarcásticos na base do balão (com wrap automático para nunca cortar!)
        let replies_rect = Rect::from_min_max(
            Pos2::new(inner_bubble.left(), inner_bubble.bottom() - replies_height),
            inner_bubble.max,
        );
        let mut replies_ui = bubble_ui.new_child(
            egui::UiBuilder::new()
                .max_rect(replies_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        replies_ui.set_clip_rect(replies_rect);
        replies_ui.spacing_mut().item_spacing = Vec2::new(5.0, 4.0);

        let replies = brain.quick_replies.clone();
        let mut chosen_action = None;
        replies_ui.horizontal_wrapped(|ui| {
            for reply in replies.iter().take(3) {
                if retro_button(ui, reply.label, Vec2::new(0.0, 20.0), false).clicked() {
                    chosen_action = Some(reply.action.clone());
                }
            }
        });
        if let Some(action) = chosen_action {
            if let Some(cmd) = brain.handle_quick_reply(action) {
                kernel.dispatch(cmd);
            }
        }

        // 2. Personagem Big (arrastável) + barra de paciência retrô
        let char_area = Rect::from_min_size(
            Pos2::new(root_rect.right() - 122.0, bubble_rect.bottom() + 12.0),
            Vec2::new(118.0, 138.0),
        );
        let drag_resp = ui.allocate_rect(char_area, Sense::drag());
        if drag_resp.dragged() {
            self.offset += drag_resp.drag_delta();
        }

        let bob = if is_typing {
            (self.anim_time * 12.0).sin() * 1.5
        } else {
            0.0
        };
        let sprite_rect = Rect::from_min_size(
            Pos2::new(char_area.left() + 4.0, char_area.top() + bob),
            Vec2::new(110.0, 110.0),
        );

        if let Some(tex) = &self.spritesheet_texture {
            let (col, row) =
                select_sprite_cell(brain.humor, brain.paciencia, is_typing, self.anim_time);
            let uv = sprite_uv(col, row);
            ui.painter()
                .image(tex.id(), sprite_rect, uv, Color32::WHITE);
        } else {
            draw_chibi_big(
                ui.painter(),
                sprite_rect,
                brain.humor,
                is_typing,
                self.anim_time,
            );
        }

        // Placa retrô de paciência abaixo do personagem
        let meter_bg = Rect::from_min_size(
            Pos2::new(char_area.left(), char_area.bottom() - 20.0),
            Vec2::new(char_area.width(), 20.0),
        );
        draw_bevel_rect(ui.painter(), meter_bg, palette::SURFACE, true, true);

        let bar_track = meter_bg.shrink2(Vec2::new(4.0, 4.0));
        draw_bevel_rect(ui.painter(), bar_track, palette::TERMINAL_BG, false, false);

        let ratio = (brain.paciencia as f32 / 100.0).clamp(0.0, 1.0);
        let fill_w = (bar_track.width() - 2.0) * ratio;
        let fill_color = if brain.paciencia > 60 {
            palette::TERMINAL_FG
        } else if brain.paciencia > 30 {
            palette::ACCENT_AMBER
        } else {
            Color32::from_rgb(214, 72, 66)
        };
        if fill_w > 0.5 {
            ui.painter().rect_filled(
                Rect::from_min_size(
                    Pos2::new(bar_track.left() + 1.0, bar_track.top() + 1.0),
                    Vec2::new(fill_w, bar_track.height() - 2.0),
                ),
                CornerRadius::ZERO,
                fill_color,
            );
        }
        ui.painter().text(
            bar_track.center(),
            Align2::CENTER_CENTER,
            format!("PAC {}%", brain.paciencia),
            FontId::new(9.5, FontFamily::Monospace),
            palette::TEXT_LIGHT,
        );
    }
}

/// Mapeamento das 12 células da spritesheet 4x3 (`assets/big_spritesheet.png`):
/// - Linha 0: (0,0) Neutro | (1,0) Dedo em riste falando | (2,0) Explicando | (3,0) Sorriso maroto
/// - Linha 1: (0,1) Braços cruzados bravo | (1,1) Coçando cabeça | (2,1) Rindo apontando | (3,1) Chocado
/// - Linha 2: (0,2) De costas ignorando | (1,2) Olhos fechados suspirando | (2,2) Dando bronca | (3,2) Acenando
pub fn select_sprite_cell(
    mood: BigMood,
    paciencia: u8,
    is_talking: bool,
    anim_time: f32,
) -> (usize, usize) {
    let talk_frame = ((anim_time / 0.28) as usize) % 2;

    if is_talking {
        match mood {
            BigMood::Sarcastico => {
                if paciencia < 50 {
                    if talk_frame == 0 { (2, 1) } else { (3, 0) }
                } else if talk_frame == 0 {
                    (1, 0)
                } else {
                    (2, 0)
                }
            }
            BigMood::Irritado => {
                if talk_frame == 0 { (2, 2) } else { (0, 1) }
            }
            BigMood::Ranzinza => {
                if talk_frame == 0 { (1, 1) } else { (0, 1) }
            }
            BigMood::Entediado => {
                if talk_frame == 0 { (1, 2) } else { (1, 1) }
            }
            BigMood::Surpreso => {
                if talk_frame == 0 { (3, 1) } else { (3, 2) }
            }
        }
    } else {
        // Se a paciência despencou, vira de costas ignorando o usuário!
        if paciencia <= 20 {
            return (0, 2);
        }
        match mood {
            BigMood::Sarcastico => {
                // Piscadinha marota breve a cada ~6 segundos
                if (anim_time % 6.0) > 5.4 {
                    (3, 0)
                } else {
                    (0, 0)
                }
            }
            BigMood::Irritado => (0, 1),
            BigMood::Ranzinza => (1, 2),
            BigMood::Entediado => {
                if (anim_time % 8.0) > 5.0 {
                    (0, 2)
                } else {
                    (1, 2)
                }
            }
            BigMood::Surpreso => (3, 1),
        }
    }
}

/// Calcula o retângulo UV normalizado `[0..1]` para uma célula `(col, row)` da spritesheet 4x3.
pub fn sprite_uv(col: usize, row: usize) -> Rect {
    let c = col.min(SHEET_COLS - 1) as f32;
    let r = row.min(SHEET_ROWS - 1) as f32;
    let cell_w = 1.0 / SHEET_COLS as f32;
    let cell_h = 1.0 / SHEET_ROWS as f32;
    let pad = 0.002;

    Rect::from_min_max(
        Pos2::new(c * cell_w + pad, r * cell_h + pad),
        Pos2::new((c + 1.0) * cell_w - pad, (r + 1.0) * cell_h - pad),
    )
}

fn mood_accent(mood: BigMood) -> Color32 {
    match mood {
        BigMood::Entediado => palette::TEXT_MUTED,
        BigMood::Sarcastico => palette::TITLE_ACTIVE,
        BigMood::Irritado => Color32::from_rgb(176, 44, 40),
        BigMood::Ranzinza => Color32::from_rgb(138, 76, 24),
        BigMood::Surpreso => Color32::from_rgb(42, 118, 86),
    }
}

/// Fallback vetorial desenhado via `egui::Painter` caso a spritesheet não possa ser carregada.
fn draw_chibi_big(
    painter: &egui::Painter,
    rect: Rect,
    mood: BigMood,
    is_talking: bool,
    anim_time: f32,
) {
    let outline = Stroke::new(2.0_f32, palette::BORDER_DARK);
    let bob = if is_talking {
        (anim_time * 14.0).sin() * 1.5
    } else {
        (anim_time * 2.5).sin() * 0.8
    };

    let skin = Color32::from_rgb(240, 206, 174);
    let hair = Color32::from_rgb(52, 42, 38);
    let shirt_a = palette::TITLE_ACTIVE;
    let shirt_b = Color32::from_rgb(236, 232, 214);

    let body_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.bottom() - 22.0 + bob * 0.5),
        Vec2::new(48.0, 30.0),
    );
    painter.rect_filled(body_rect, CornerRadius::ZERO, shirt_a);
    for stripe in 0..3 {
        let y = body_rect.top() + 5.0 + stripe as f32 * 8.0;
        let stripe_rect = Rect::from_min_max(
            Pos2::new(body_rect.left() + 1.0, y),
            Pos2::new(
                body_rect.right() - 1.0,
                (y + 3.5).min(body_rect.bottom() - 1.0),
            ),
        );
        painter.rect_filled(stripe_rect, CornerRadius::ZERO, shirt_b);
    }
    painter.rect_stroke(body_rect, CornerRadius::ZERO, outline, StrokeKind::Inside);

    let head_rect = Rect::from_center_size(
        Pos2::new(rect.center().x, rect.top() + 36.0 + bob),
        Vec2::new(56.0, 46.0),
    );
    painter.rect_filled(head_rect, CornerRadius::ZERO, skin);
    painter.rect_stroke(head_rect, CornerRadius::ZERO, outline, StrokeKind::Inside);

    let eye_y = head_rect.top() + 20.0;
    let eye_h = match mood {
        BigMood::Entediado => 3.0,
        BigMood::Surpreso => 7.0,
        _ => 5.0,
    };
    for dx in [-10.0, 10.0] {
        painter.rect_filled(
            Rect::from_center_size(Pos2::new(head_rect.center().x + dx, eye_y), Vec2::new(5.0, eye_h)),
            CornerRadius::ZERO,
            palette::BORDER_DARK,
        );
    }

    let mustache = Rect::from_center_size(
        Pos2::new(head_rect.center().x, head_rect.top() + 32.0),
        Vec2::new(34.0, 9.0),
    );
    painter.rect_filled(mustache, CornerRadius::ZERO, hair);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spritesheet_uv_and_mood_mapping_are_within_bounds() {
        let moods = [
            BigMood::Entediado,
            BigMood::Sarcastico,
            BigMood::Irritado,
            BigMood::Ranzinza,
            BigMood::Surpreso,
        ];

        for mood in moods {
            for talking in [false, true] {
                for patience in [10, 40, 80] {
                    let (c, r) = select_sprite_cell(mood, patience, talking, 0.5);
                    assert!(c < SHEET_COLS);
                    assert!(r < SHEET_ROWS);
                    let uv = sprite_uv(c, r);
                    assert!(uv.min.x >= 0.0 && uv.max.x <= 1.0);
                    assert!(uv.min.y >= 0.0 && uv.max.y <= 1.0);
                    assert!(uv.width() > 0.2 && uv.height() > 0.3);
                }
            }
        }
    }
}
