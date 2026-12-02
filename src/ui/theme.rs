use egui::{
    Color32, ColorImage, Context, CornerRadius, FontDefinitions, FontFamily, FontId, IconData, Id,
    Pos2, Rect, Response, Sense, Shadow, Stroke, StrokeKind, TextStyle, TextureHandle,
    TextureOptions, Ui, Vec2, Visuals,
};

use crate::kernel::config::{BevelDepth, SystemAppearance};

/// Bytes PNG do ícone oficial do BigOS embutidos no binário (portabilidade 100%).
pub const APP_ICON_PNG: &[u8] = include_bytes!("../../assets/bigos_icon.png");

/// Paleta base estática (usada em telas fixas como Terminal CRT e constantes de fallback).
pub mod palette {
    use egui::Color32;

    pub const SURFACE: Color32 = Color32::from_rgb(184, 189, 196);
    pub const SURFACE_DARK: Color32 = Color32::from_rgb(154, 160, 168);
    pub const SURFACE_LIGHT: Color32 = Color32::from_rgb(206, 211, 218);
    pub const INPUT_BG: Color32 = Color32::from_rgb(232, 235, 240);

    pub const BEVEL_LIGHT: Color32 = Color32::from_rgb(240, 243, 248);
    pub const BEVEL_SHADOW: Color32 = Color32::from_rgb(82, 90, 100);
    pub const BORDER_DARK: Color32 = Color32::from_rgb(30, 34, 40);

    pub const TITLE_ACTIVE: Color32 = Color32::from_rgb(43, 91, 132);

    pub const TEXT_DARK: Color32 = Color32::from_rgb(20, 24, 28);
    pub const TEXT_LIGHT: Color32 = Color32::from_rgb(242, 245, 248);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(76, 84, 94);

    // Terminal retrô (CRT fósforo verde)
    pub const TERMINAL_BG: Color32 = Color32::from_rgb(18, 24, 30);
    pub const TERMINAL_FG: Color32 = Color32::from_rgb(120, 238, 145);
    pub const TERMINAL_PROMPT: Color32 = Color32::from_rgb(104, 196, 232);

    pub const ACCENT_AMBER: Color32 = Color32::from_rgb(218, 152, 54);
    pub const SELECTION_BG: Color32 = Color32::from_rgb(43, 91, 132);
}

/// Decodifica o ícone oficial para `egui::IconData` (barra de título/dock do SO).
pub fn load_app_icon_data() -> Option<IconData> {
    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (width, height) = img.dimensions();
    Some(IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}

/// Retorna (carregando na primeira chamada) a textura do ícone oficial do BigOS.
pub fn app_icon_texture(ctx: &Context) -> Option<TextureHandle> {
    let cache_id = Id::new("bigos_app_icon_texture");
    if let Some(existing) = ctx.data(|d| d.get_temp::<TextureHandle>(cache_id)) {
        return Some(existing);
    }

    let img = image::load_from_memory(APP_ICON_PNG).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let color_image = ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    let handle = ctx.load_texture("bigos_app_icon", color_image, TextureOptions::NEAREST);
    ctx.data_mut(|d| d.insert_temp(cache_id, handle.clone()));
    Some(handle)
}

/// Retorna a `SystemAppearance` ativa armazenada no contexto do `egui`.
pub fn active_appearance(ctx: &Context) -> SystemAppearance {
    ctx.data(|d| d.get_temp::<SystemAppearance>(Id::new("bigos_active_appearance")))
        .unwrap_or_default()
}

/// Inicializa fontes monoespaçadas e aplica a aparência inicial.
pub fn apply_retro_theme(ctx: &Context, appearance: &SystemAppearance) {
    let mut fonts = FontDefinitions::default();
    if let Some(mono_fonts) = fonts.families.get(&FontFamily::Monospace).cloned() {
        fonts.families.insert(FontFamily::Proportional, mono_fonts);
    }
    ctx.set_fonts(fonts);
    apply_appearance(ctx, appearance);
}

/// Aplica dinamicamente qualquer `SystemAppearance` ao `egui::Context`
/// (cores, arredondamento, escala de fonte e cache global para os widgets).
pub fn apply_appearance(ctx: &Context, appearance: &SystemAppearance) {
    ctx.data_mut(|d| {
        d.insert_temp(Id::new("bigos_active_appearance"), appearance.clone());
    });

    let scale = appearance.font_scale.multiplier();
    let corner = CornerRadius::same(appearance.rounding.clamp(0.0, 6.0).round() as u8);

    let surface = SystemAppearance::color(appearance.surface);
    let surface_light = SystemAppearance::color(appearance.surface_light);
    let surface_dark = SystemAppearance::color(appearance.surface_dark);
    let input_bg = SystemAppearance::color(appearance.input_bg);
    let text_dark = SystemAppearance::color(appearance.text_dark);
    let text_light = SystemAppearance::color(appearance.text_light);
    let bevel_shadow = SystemAppearance::color(appearance.bevel_shadow);
    let border_dark = SystemAppearance::color(appearance.border_dark);
    let selection_bg = SystemAppearance::color(appearance.title_active);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.0);
    style.spacing.window_margin = egui::Margin::same(6);
    style.spacing.scroll.bar_width = 12.0;

    style.text_styles = [
        (
            TextStyle::Small,
            FontId::new(11.0 * scale, FontFamily::Monospace),
        ),
        (
            TextStyle::Body,
            FontId::new(13.0 * scale, FontFamily::Monospace),
        ),
        (
            TextStyle::Button,
            FontId::new(13.0 * scale, FontFamily::Monospace),
        ),
        (
            TextStyle::Heading,
            FontId::new(15.0 * scale, FontFamily::Monospace),
        ),
        (
            TextStyle::Monospace,
            FontId::new(13.0 * scale, FontFamily::Monospace),
        ),
    ]
    .into();

    let mut visuals = if appearance.dark_mode {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    visuals.dark_mode = appearance.dark_mode;
    visuals.override_text_color = Some(text_dark);
    visuals.panel_fill = surface;
    visuals.window_fill = surface;
    visuals.faint_bg_color = surface_light;
    visuals.extreme_bg_color = input_bg;
    visuals.code_bg_color = palette::TERMINAL_BG;

    visuals.window_corner_radius = corner;
    visuals.menu_corner_radius = corner;
    visuals.window_shadow = Shadow::NONE;
    visuals.popup_shadow = Shadow::NONE;
    visuals.window_stroke = Stroke::new(1.0_f32, border_dark);

    visuals.selection.bg_fill = selection_bg;
    visuals.selection.stroke = Stroke::new(1.0_f32, text_light);

    visuals.widgets.noninteractive.corner_radius = corner;
    visuals.widgets.noninteractive.bg_fill = surface;
    visuals.widgets.noninteractive.weak_bg_fill = surface;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, bevel_shadow);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, text_dark);

    visuals.widgets.inactive.corner_radius = corner;
    visuals.widgets.inactive.bg_fill = surface;
    visuals.widgets.inactive.weak_bg_fill = surface;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, bevel_shadow);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, text_dark);

    visuals.widgets.hovered.corner_radius = corner;
    visuals.widgets.hovered.bg_fill = surface_light;
    visuals.widgets.hovered.weak_bg_fill = surface_light;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, border_dark);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, text_dark);

    visuals.widgets.active.corner_radius = corner;
    visuals.widgets.active.bg_fill = surface_dark;
    visuals.widgets.active.weak_bg_fill = surface_dark;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0_f32, border_dark);
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, text_dark);

    visuals.widgets.open.corner_radius = corner;
    visuals.widgets.open.bg_fill = surface_dark;
    visuals.widgets.open.weak_bg_fill = surface_dark;
    visuals.widgets.open.bg_stroke = Stroke::new(1.0_f32, border_dark);
    visuals.widgets.open.fg_stroke = Stroke::new(1.0_f32, text_dark);

    style.visuals = visuals;
    ctx.set_style(style);
}

/// Desenha um retângulo chanfrado 3D respeitando uma `SystemAppearance` específica
/// (útil tanto para a UI ativa quanto para o Preview do Painel de Controle).
pub fn draw_bevel_rect_styled(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    raised: bool,
    outer_border: bool,
    appearance: &SystemAppearance,
) {
    let corner = CornerRadius::same(appearance.rounding.clamp(0.0, 6.0).round() as u8);
    painter.rect_filled(rect, corner, fill);

    let bevel_w = appearance.bevel_depth.stroke_width();
    if bevel_w > 0.0 && appearance.bevel_depth != BevelDepth::Flat {
        let light = SystemAppearance::color(appearance.bevel_light);
        let shadow = SystemAppearance::color(appearance.bevel_shadow);
        let (top_left, bottom_right) = if raised {
            (light, shadow)
        } else {
            (shadow, light)
        };

        let inset = if outer_border { 1.0 } else { 0.0 };
        let r = rect.shrink(inset);

        painter.line_segment(
            [Pos2::new(r.left(), r.top()), Pos2::new(r.right(), r.top())],
            Stroke::new(bevel_w, top_left),
        );
        painter.line_segment(
            [
                Pos2::new(r.left(), r.top()),
                Pos2::new(r.left(), r.bottom()),
            ],
            Stroke::new(bevel_w, top_left),
        );
        painter.line_segment(
            [
                Pos2::new(r.left(), r.bottom()),
                Pos2::new(r.right(), r.bottom()),
            ],
            Stroke::new(bevel_w, bottom_right),
        );
        painter.line_segment(
            [
                Pos2::new(r.right(), r.top()),
                Pos2::new(r.right(), r.bottom()),
            ],
            Stroke::new(bevel_w, bottom_right),
        );
    }

    if outer_border {
        let border = SystemAppearance::color(appearance.border_dark);
        painter.rect_stroke(
            rect,
            corner,
            Stroke::new(1.0_f32, border),
            StrokeKind::Inside,
        );
    }
}

/// Desenha um retângulo com bordas chanfradas 3D lendo automaticamente a `SystemAppearance` ativa.
pub fn draw_bevel_rect(
    painter: &egui::Painter,
    rect: Rect,
    fill: Color32,
    raised: bool,
    outer_border: bool,
) {
    let appearance = active_appearance(painter.ctx());
    draw_bevel_rect_styled(painter, rect, fill, raised, outer_border, &appearance);
}

/// Botão retrô dinâmico com chanfro 3D lendo a `SystemAppearance` ativa.
pub fn retro_button(ui: &mut Ui, label: &str, min_size: Vec2, active_state: bool) -> Response {
    let app = active_appearance(ui.ctx());
    let scale = app.font_scale.multiplier();
    let text_color = if active_state {
        SystemAppearance::color(app.text_light)
    } else {
        SystemAppearance::color(app.text_dark)
    };

    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(12.5 * scale, FontFamily::Monospace),
        text_color,
    );

    let desired_size = Vec2::new(
        (galley.size().x + 18.0).max(min_size.x),
        (galley.size().y + 8.0).max(min_size.y),
    );

    let (rect, response) = ui.allocate_exact_size(desired_size, Sense::click());

    if ui.is_rect_visible(rect) {
        let pressed = response.is_pointer_button_down_on() || active_state;
        let fill = if active_state {
            SystemAppearance::color(app.title_active)
        } else if response.is_pointer_button_down_on() {
            SystemAppearance::color(app.surface_dark)
        } else if response.hovered() {
            SystemAppearance::color(app.surface_light)
        } else {
            SystemAppearance::color(app.surface)
        };

        draw_bevel_rect_styled(ui.painter(), rect, fill, !pressed, true, &app);

        let offset = if pressed {
            Vec2::new(1.0, 1.0)
        } else {
            Vec2::ZERO
        };
        let text_pos = rect.center() - galley.size() * 0.5 + offset;
        ui.painter().galley(text_pos, galley, text_color);
    }

    response
}

/// Botão quadrado compacto chanfrado usado na barra de título das janelas (`_` e `X`).
pub fn retro_titlebar_button(
    painter: &egui::Painter,
    ui: &mut Ui,
    rect: Rect,
    symbol: &str,
) -> Response {
    let app = active_appearance(ui.ctx());
    let response = ui.allocate_rect(rect, Sense::click());
    let pressed = response.is_pointer_button_down_on();
    let fill = if pressed {
        SystemAppearance::color(app.surface_dark)
    } else if response.hovered() {
        SystemAppearance::color(app.surface_light)
    } else {
        SystemAppearance::color(app.surface)
    };

    draw_bevel_rect_styled(painter, rect, fill, !pressed, true, &app);

    let offset = if pressed {
        Vec2::new(1.0, 1.0)
    } else {
        Vec2::ZERO
    };
    painter.text(
        rect.center() + offset,
        egui::Align2::CENTER_CENTER,
        symbol,
        FontId::new(11.0, FontFamily::Monospace),
        SystemAppearance::color(app.text_dark),
    );

    response
}
