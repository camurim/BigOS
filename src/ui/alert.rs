use egui::{Align2, Area, Color32, Context, FontFamily, FontId, Id, Order, Pos2, Rect, RichText, Sense, Vec2};

use crate::ui::theme::{draw_bevel_rect, palette, retro_button, retro_titlebar_button};

/// Pop-up de alerta retrô disparado pelo sistema ou por scripts Lua (`bigos.alert`).
#[derive(Debug, Clone)]
pub struct RetroAlert {
    pub id: u64,
    pub title: String,
    pub message: String,
}

/// Renderiza os pop-ups de alerta retrô ativos e retorna `true` se o alerta do topo foi fechado.
pub fn show_retro_alerts(ctx: &Context, desktop_rect: Rect, alerts: &mut Vec<RetroAlert>) {
    let Some(alert) = alerts.first().cloned() else {
        return;
    };

    let size = Vec2::new(410.0, 178.0);
    let pos = Pos2::new(
        (desktop_rect.center().x - size.x * 0.5).max(desktop_rect.left() + 8.0),
        (desktop_rect.center().y - size.y * 0.5).max(desktop_rect.top() + 8.0),
    );

    let mut close = false;

    Area::new(Id::new(("bigos_retro_alert", alert.id)))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let rect = Rect::from_min_size(pos, size);
            ui.allocate_rect(rect, Sense::hover());

            draw_bevel_rect(ui.painter(), rect, palette::SURFACE, true, true);

            // Barra de título do alerta (vermelho/vinho retrô ou azul cobalto)
            let title_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 4.0, rect.top() + 4.0),
                Vec2::new(size.x - 8.0, 24.0),
            );
            draw_bevel_rect(
                ui.painter(),
                title_rect,
                Color32::from_rgb(142, 44, 44),
                true,
                false,
            );
            ui.painter().text(
                Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
                Align2::LEFT_CENTER,
                &alert.title,
                FontId::new(12.5, FontFamily::Monospace),
                palette::TEXT_LIGHT,
            );

            let close_rect = Rect::from_min_size(
                Pos2::new(title_rect.right() - 21.0, title_rect.top() + 3.0),
                Vec2::new(18.0, 18.0),
            );
            let painter = ui.painter().clone();
            if retro_titlebar_button(&painter, ui, close_rect, "X").clicked() {
                close = true;
            }

            // Ícone retrô de alerta [!] à esquerda
            let icon_rect = Rect::from_min_size(
                Pos2::new(rect.left() + 16.0, title_rect.bottom() + 18.0),
                Vec2::new(42.0, 42.0),
            );
            draw_bevel_rect(ui.painter(), icon_rect, palette::ACCENT_AMBER, true, true);
            ui.painter().text(
                icon_rect.center(),
                Align2::CENTER_CENTER,
                "!",
                FontId::new(24.0, FontFamily::Monospace),
                palette::TEXT_DARK,
            );

            // Mensagem do alerta
            let text_rect = Rect::from_min_max(
                Pos2::new(icon_rect.right() + 14.0, title_rect.bottom() + 14.0),
                Pos2::new(rect.right() - 14.0, rect.bottom() - 42.0),
            );
            let mut text_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(text_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            text_ui.set_clip_rect(text_rect);
            text_ui.label(
                RichText::new(&alert.message)
                    .monospace()
                    .size(12.0)
                    .color(palette::TEXT_DARK),
            );

            // Botão OK chanfrado na base
            let btn_area = Rect::from_min_max(
                Pos2::new(rect.left() + 10.0, rect.bottom() - 36.0),
                Pos2::new(rect.right() - 10.0, rect.bottom() - 8.0),
            );
            let mut btn_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(btn_area)
                    .layout(egui::Layout::right_to_left(egui::Align::Center)),
            );
            if retro_button(&mut btn_ui, "OK", Vec2::new(82.0, 24.0), false).clicked() {
                close = true;
            }
        });

    if close {
        alerts.remove(0);
    }
}
