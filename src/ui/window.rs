use egui::{
    Align2, Area, Context, FontFamily, FontId, Id, Order, Pos2, Rect, Sense, Stroke, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::process::WindowState;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_titlebar_button};

pub const TITLEBAR_HEIGHT: f32 = 24.0;
const BORDER_PAD: f32 = 4.0;

/// Ações retornadas pela interação do usuário com a moldura da janela.
#[derive(Default)]
pub struct WindowInteraction {
    pub requested_focus: bool,
    pub requested_close: bool,
    pub requested_minimize: bool,
    pub new_pos: Option<[f32; 2]>,
    pub new_size: Option<[f32; 2]>,
}

/// Renderiza uma janela interna estilo SO (SGI IRIX 4Dwm / CDE) com:
/// - Bordas chanfradas 3D em alto relevo e zero cantos arredondados
/// - Barra de título arrastável com botões minimizar (`_`) e fechar (`X`)
/// - Alça de redimensionamento chanfrada no canto inferior direito
pub fn show_os_window(
    ctx: &Context,
    desktop_rect: Rect,
    win: &WindowState,
    is_focused: bool,
    add_contents: impl FnOnce(&mut Ui),
) -> WindowInteraction {
    let mut interaction = WindowInteraction::default();

    let mut pos = Pos2::new(win.pos[0], win.pos[1]);
    let mut size = Vec2::new(win.size[0], win.size[1]);

    // Garante que a janela permaneça acessível dentro do desktop
    let max_x = (desktop_rect.right() - 80.0).max(desktop_rect.left());
    let max_y = (desktop_rect.bottom() - TITLEBAR_HEIGHT - 8.0).max(desktop_rect.top());
    pos.x = pos.x.clamp(desktop_rect.left(), max_x);
    pos.y = pos.y.clamp(desktop_rect.top(), max_y);

    let app = active_appearance(ctx);
    let surface = SystemAppearance::color(app.surface);
    let title_active = SystemAppearance::color(app.title_active);
    let title_active_accent = SystemAppearance::color(app.title_active_accent);
    let title_inactive = SystemAppearance::color(app.title_inactive);
    let text_light = SystemAppearance::color(app.text_light);
    let bevel_light = SystemAppearance::color(app.bevel_light);
    let bevel_shadow = SystemAppearance::color(app.bevel_shadow);

    let area_id = Id::new(("bigos_window", win.id.0));
    let area_resp = Area::new(area_id)
        .order(Order::Middle)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let window_rect = Rect::from_min_size(pos, size);
            ui.set_clip_rect(window_rect.intersect(desktop_rect));

            // Reserva o retângulo completo da janela
            let _bg_resp = ui.allocate_rect(window_rect, Sense::hover());

            // Moldura principal chanfrada em alto relevo
            draw_bevel_rect(ui.painter(), window_rect, surface, true, true);

            // Barra de título
            let titlebar_rect = Rect::from_min_size(
                Pos2::new(
                    window_rect.left() + BORDER_PAD,
                    window_rect.top() + BORDER_PAD,
                ),
                Vec2::new(size.x - BORDER_PAD * 2.0, TITLEBAR_HEIGHT),
            );

            let title_bg = if is_focused {
                title_active
            } else {
                title_inactive
            };
            draw_bevel_rect(ui.painter(), titlebar_rect, title_bg, true, false);

            // Detalhe retrô de linhas horizontais sutis na barra de título ativa (estilo CDE/Amiga)
            if is_focused {
                let line_y1 = titlebar_rect.top() + 3.0;
                let line_y2 = titlebar_rect.bottom() - 3.0;
                ui.painter().line_segment(
                    [
                        Pos2::new(titlebar_rect.left() + 4.0, line_y1),
                        Pos2::new(titlebar_rect.right() - 46.0, line_y1),
                    ],
                    Stroke::new(1.0_f32, title_active_accent),
                );
                ui.painter().line_segment(
                    [
                        Pos2::new(titlebar_rect.left() + 4.0, line_y2),
                        Pos2::new(titlebar_rect.right() - 46.0, line_y2),
                    ],
                    Stroke::new(1.0_f32, title_active_accent),
                );
            }

            // Botões da barra de título (Fechar e Minimizar)
            let btn_size = Vec2::new(18.0, 18.0);
            let close_rect = Rect::from_min_size(
                Pos2::new(titlebar_rect.right() - btn_size.x - 3.0, titlebar_rect.top() + 3.0),
                btn_size,
            );
            let min_rect = Rect::from_min_size(
                Pos2::new(close_rect.left() - btn_size.x - 3.0, titlebar_rect.top() + 3.0),
                btn_size,
            );

            // Área arrastável da barra de título
            let drag_rect = Rect::from_min_max(
                titlebar_rect.min,
                Pos2::new(min_rect.left() - 4.0, titlebar_rect.bottom()),
            );
            let drag_resp = ui.allocate_rect(drag_rect, Sense::click_and_drag());
            if drag_resp.dragged() {
                pos += drag_resp.drag_delta();
                pos.x = pos.x.clamp(desktop_rect.left(), max_x);
                pos.y = pos.y.clamp(desktop_rect.top(), max_y);
                interaction.new_pos = Some([pos.x, pos.y]);
                interaction.requested_focus = true;
            }
            if drag_resp.clicked() {
                interaction.requested_focus = true;
            }

            // Título da janela
            ui.painter().text(
                Pos2::new(titlebar_rect.left() + 8.0, titlebar_rect.center().y),
                Align2::LEFT_CENTER,
                &win.title,
                FontId::new(12.5, FontFamily::Monospace),
                if is_focused {
                    text_light
                } else {
                    bevel_light
                },
            );

            let title_painter = ui.painter().clone();
            if retro_titlebar_button(&title_painter, ui, min_rect, "_").clicked() {
                interaction.requested_minimize = true;
            }
            if retro_titlebar_button(&title_painter, ui, close_rect, "X").clicked() {
                interaction.requested_close = true;
            }

            // Área interna do conteúdo do aplicativo
            let content_rect = Rect::from_min_max(
                Pos2::new(
                    window_rect.left() + BORDER_PAD + 2.0,
                    titlebar_rect.bottom() + 4.0,
                ),
                Pos2::new(
                    window_rect.right() - BORDER_PAD - 2.0,
                    window_rect.bottom() - BORDER_PAD - 2.0,
                ),
            );

            let mut content_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(content_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            content_ui.set_clip_rect(content_rect);
            add_contents(&mut content_ui);

            // Alça de redimensionamento no canto inferior direito
            let grip_size = 14.0;
            let grip_rect = Rect::from_min_max(
                Pos2::new(
                    window_rect.right() - grip_size - 2.0,
                    window_rect.bottom() - grip_size - 2.0,
                ),
                Pos2::new(window_rect.right() - 2.0, window_rect.bottom() - 2.0),
            );
            let grip_resp = ui.allocate_rect(grip_rect, Sense::drag());
            if grip_resp.dragged() {
                size += grip_resp.drag_delta();
                size.x = size.x.clamp(win.min_size[0], desktop_rect.width() - 16.0);
                size.y = size.y.clamp(win.min_size[1], desktop_rect.height() - 16.0);
                interaction.new_size = Some([size.x, size.y]);
                interaction.requested_focus = true;
            }

            // Linhas diagonais do grip retrô
            for step in [4.0, 8.0, 12.0] {
                ui.painter().line_segment(
                    [
                        Pos2::new(grip_rect.right() - step, grip_rect.bottom()),
                        Pos2::new(grip_rect.right(), grip_rect.bottom() - step),
                    ],
                    Stroke::new(1.0_f32, bevel_shadow),
                );
            }

            // Detecta clique em qualquer área da janela para focar
            if ui.input(|i| i.pointer.any_pressed()) {
                if let Some(pointer_pos) = ui.input(|i| i.pointer.interact_pos()) {
                    if window_rect.contains(pointer_pos) {
                        interaction.requested_focus = true;
                    }
                }
            }
        });

    // Garante que a ordem de camadas do egui acompanhe o Z-order do Kernel
    ctx.move_to_top(area_resp.response.layer_id);

    interaction
}
