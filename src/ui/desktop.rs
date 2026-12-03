use egui::{
    Align2, Color32, ColorImage, Context, CornerRadius, FontFamily, FontId, Pos2, Rect, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};

use crate::kernel::config::{SystemAppearance, WallpaperMode, WallpaperPattern};
use crate::kernel::events::SystemCommand;
use crate::kernel::process::AppKind;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesktopIconKind {
    Terminal,
    Files,
    Notes,
    BigMail,
    Bbbs,
    BigoBrowser,
    Minesweeper,
    Snake,
    Antivirus,
    Finance,
    Settings,
    Assistant,
}

struct DesktopIconDef {
    kind: DesktopIconKind,
    label: &'static str,
}

const DESKTOP_ICONS: &[DesktopIconDef] = &[
    DesktopIconDef {
        kind: DesktopIconKind::Terminal,
        label: "Terminal",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Files,
        label: "Arquivos",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Notes,
        label: "Notas.txt",
    },
    DesktopIconDef {
        kind: DesktopIconKind::BigMail,
        label: "BigMail",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Bbbs,
        label: "BBBS",
    },
    DesktopIconDef {
        kind: DesktopIconKind::BigoBrowser,
        label: "BigoBrowser",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Minesweeper,
        label: "BigMines",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Snake,
        label: "BigSnake",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Antivirus,
        label: "BigDefender",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Finance,
        label: "BigMoney 97",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Settings,
        label: "Aparencia",
    },
    DesktopIconDef {
        kind: DesktopIconKind::Assistant,
        label: "Big AI",
    },
];

/// Estado visual da área de trabalho (ícone selecionado e cache de papel de parede externo).
#[derive(Default)]
pub struct DesktopState {
    pub selected_icon: Option<DesktopIconKind>,
    cached_wallpaper_path: Option<String>,
    wallpaper_texture: Option<TextureHandle>,
}

impl DesktopState {
    fn sync_wallpaper_texture(&mut self, ctx: &Context, appearance: &SystemAppearance) {
        if self.cached_wallpaper_path == appearance.wallpaper_vfs_path {
            return;
        }
        self.cached_wallpaper_path = appearance.wallpaper_vfs_path.clone();
        self.wallpaper_texture = None;

        let Some(ref raw_path) = appearance.wallpaper_vfs_path else {
            return;
        };
        let trimmed = raw_path.trim();
        if trimmed.is_empty() {
            return;
        }

        // Tenta carregar como caminho relativo ao projeto ou absoluto no disco (ex: assets/...)
        let candidate = trimmed.trim_start_matches('/');
        let bytes = std::fs::read(trimmed).or_else(|_| std::fs::read(candidate));
        if let Ok(data) = bytes {
            if let Ok(img) = image::load_from_memory(&data) {
                let rgba = img.to_rgba8();
                let size = [rgba.width() as usize, rgba.height() as usize];
                let color_image = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                self.wallpaper_texture = Some(ctx.load_texture(
                    "bigos_custom_wallpaper",
                    color_image,
                    TextureOptions::LINEAR,
                ));
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, desktop_rect: Rect, kernel: &mut BigKernel) {
        let appearance = active_appearance(ui.ctx());
        self.sync_wallpaper_texture(ui.ctx(), &appearance);

        let painter = ui.painter_at(desktop_rect);
        draw_wallpaper(
            &painter,
            desktop_rect,
            &appearance,
            self.wallpaper_texture.as_ref(),
        );

        // Marca d'água sutil no canto inferior direito do desktop
        painter.text(
            Pos2::new(desktop_rect.right() - 14.0, desktop_rect.bottom() - 12.0),
            Align2::RIGHT_BOTTOM,
            format!("BigOS 0.1.0 // {}", appearance.theme_name),
            FontId::new(11.0, FontFamily::Monospace),
            Color32::from_rgba_unmultiplied(235, 240, 246, 130),
        );

        let icon_origin = Pos2::new(desktop_rect.right() - 102.0, desktop_rect.top() + 18.0);
        let tile_size = Vec2::new(84.0, 74.0);
        let vertical_gap = 10.0;

        let mut any_icon_clicked = false;
        let sel_bg = SystemAppearance::color(appearance.title_active);
        let bevel_light = SystemAppearance::color(appearance.bevel_light);
        let unread_mail = kernel.mail.total_unread_inbox();
        let browser_installed = kernel.installed_apps.is_installed("bigobrowser");
        let mines_installed = kernel.installed_apps.is_installed("big_mines");
        let snake_installed = kernel.installed_apps.is_installed("big_snake");

        let mut visible_slot = 0usize;
        for icon_def in DESKTOP_ICONS.iter() {
            if (icon_def.kind == DesktopIconKind::BigoBrowser && !browser_installed)
                || (icon_def.kind == DesktopIconKind::Minesweeper && !mines_installed)
                || (icon_def.kind == DesktopIconKind::Snake && !snake_installed)
            {
                continue;
            }
            let max_rows = ((desktop_rect.height() - 36.0) / (tile_size.y + vertical_gap))
                .floor()
                .max(1.0) as usize;
            let col = visible_slot / max_rows;
            let row = visible_slot % max_rows;
            visible_slot += 1;

            let pos = Pos2::new(
                icon_origin.x - col as f32 * (tile_size.x + 12.0),
                icon_origin.y + row as f32 * (tile_size.y + vertical_gap),
            );
            let rect = Rect::from_min_size(pos, tile_size);
            let response = ui.allocate_rect(rect, Sense::click());

            let selected = self.selected_icon == Some(icon_def.kind);
            if response.clicked() {
                self.selected_icon = Some(icon_def.kind);
                any_icon_clicked = true;
            }

            if response.double_clicked() {
                self.selected_icon = Some(icon_def.kind);
                any_icon_clicked = true;
                match icon_def.kind {
                    DesktopIconKind::Terminal => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Terminal))
                    }
                    DesktopIconKind::Files => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::file_manager_home()))
                    }
                    DesktopIconKind::Notes => kernel.dispatch(SystemCommand::OpenFile(
                        "/home/usuario/Notas.txt".to_string(),
                    )),
                    DesktopIconKind::BigMail => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::MailClient))
                    }
                    DesktopIconKind::Bbbs => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::BbsClient))
                    }
                    DesktopIconKind::BigoBrowser => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::BigoBrowser))
                    }
                    DesktopIconKind::Minesweeper => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Minesweeper))
                    }
                    DesktopIconKind::Snake => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Snake))
                    }
                    DesktopIconKind::Antivirus => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Antivirus))
                    }
                    DesktopIconKind::Finance => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Finance))
                    }
                    DesktopIconKind::Settings => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Settings))
                    }
                    DesktopIconKind::Assistant => {
                        kernel.dispatch(SystemCommand::OpenApp(AppKind::Assistant))
                    }
                }
            }

            if selected || response.hovered() {
                let bg = if selected {
                    Color32::from_rgba_unmultiplied(sel_bg.r(), sel_bg.g(), sel_bg.b(), 190)
                } else {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 28)
                };
                painter.rect_filled(rect, CornerRadius::ZERO, bg);
                painter.rect_stroke(
                    rect,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, bevel_light),
                    StrokeKind::Inside,
                );
            }

            let glyph_rect = Rect::from_center_size(
                Pos2::new(rect.center().x, rect.top() + 27.0),
                Vec2::new(46.0, 38.0),
            );
            draw_retro_icon(&painter, glyph_rect, icon_def.kind, &appearance, unread_mail);

            let label_rect = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.bottom() - 20.0),
                Pos2::new(rect.right() - 2.0, rect.bottom() - 3.0),
            );
            let label_bg = if selected {
                sel_bg
            } else {
                Color32::from_rgba_unmultiplied(20, 30, 38, 195)
            };
            painter.rect_filled(label_rect, CornerRadius::ZERO, label_bg);
            painter.text(
                label_rect.center(),
                Align2::CENTER_CENTER,
                icon_def.label,
                FontId::new(11.5, FontFamily::Monospace),
                palette::TEXT_LIGHT,
            );

            response.on_hover_text("Duplo clique para abrir");
        }

        let bg_clicked = ui.input(|i| i.pointer.primary_clicked());
        if bg_clicked && !any_icon_clicked {
            if let Some(pos) = ui.input(|i| i.pointer.interact_pos()) {
                if desktop_rect.contains(pos) {
                    self.selected_icon = None;
                }
            }
        }
    }
}

/// Desenha o papel de parede procedural (ou imagem externa) em qualquer `Rect`
/// (usado tanto no Desktop real quanto na pré-visualização do Painel de Controle).
pub fn draw_wallpaper(
    painter: &egui::Painter,
    rect: Rect,
    appearance: &SystemAppearance,
    wallpaper_tex: Option<&TextureHandle>,
) {
    let bg = SystemAppearance::color(appearance.desktop_bg);
    let pat = SystemAppearance::color(appearance.desktop_pattern_color);

    painter.rect_filled(rect, CornerRadius::ZERO, bg);

    match appearance.wallpaper_pattern {
        WallpaperPattern::Solid => {}
        WallpaperPattern::TechGrid => {
            let step = 24.0;
            let mut x = rect.left();
            while x < rect.right() {
                painter.line_segment(
                    [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
                    Stroke::new(1.0_f32, pat),
                );
                x += step;
            }
            let mut y = rect.top();
            while y < rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.0_f32, pat),
                );
                y += step;
            }
        }
        WallpaperPattern::Dither90s => {
            let step = 8.0;
            let mut row = 0usize;
            let mut y = rect.top();
            while y < rect.bottom() {
                let offset = if row % 2 == 0 { 0.0 } else { step * 0.5 };
                let mut x = rect.left() + offset;
                while x < rect.right() {
                    painter.rect_filled(
                        Rect::from_min_size(Pos2::new(x, y), Vec2::new(2.0, 2.0)),
                        CornerRadius::ZERO,
                        pat,
                    );
                    x += step;
                }
                y += step * 0.5;
                row += 1;
            }
        }
        WallpaperPattern::Scanlines => {
            let mut y = rect.top();
            while y < rect.bottom() {
                painter.line_segment(
                    [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
                    Stroke::new(1.0_f32, pat),
                );
                y += 4.0;
            }
        }
        WallpaperPattern::Checkerboard => {
            let tile = 16.0;
            let mut row = 0usize;
            let mut y = rect.top();
            while y < rect.bottom() {
                let mut col = row % 2;
                let mut x = rect.left();
                while x < rect.right() {
                    if col % 2 == 0 {
                        let tile_rect = Rect::from_min_size(Pos2::new(x, y), Vec2::new(tile, tile))
                            .intersect(rect);
                        painter.rect_filled(tile_rect, CornerRadius::ZERO, pat);
                    }
                    x += tile;
                    col += 1;
                }
                y += tile;
                row += 1;
            }
        }
    }

    if let Some(tex) = wallpaper_tex {
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        match appearance.wallpaper_mode {
            WallpaperMode::Stretched => {
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
            WallpaperMode::Centered => {
                let sz = tex.size_vec2();
                let scale = (rect.width() / sz.x).min(rect.height() / sz.y).min(1.0);
                let draw_rect = Rect::from_center_size(rect.center(), sz * scale);
                painter.image(tex.id(), draw_rect, uv, Color32::WHITE);
            }
            WallpaperMode::Tile => {
                let sz = tex.size_vec2().max(Vec2::splat(32.0));
                let mut y = rect.top();
                while y < rect.bottom() {
                    let mut x = rect.left();
                    while x < rect.right() {
                        let tile = Rect::from_min_size(Pos2::new(x, y), sz);
                        painter.image(tex.id(), tile, uv, Color32::WHITE);
                        x += sz.x;
                    }
                    y += sz.y;
                }
            }
        }
    }
}

fn draw_retro_icon(
    painter: &egui::Painter,
    rect: Rect,
    kind: DesktopIconKind,
    appearance: &SystemAppearance,
    unread_mail: usize,
) {
    let surface = SystemAppearance::color(appearance.surface);
    let surface_dark = SystemAppearance::color(appearance.surface_dark);
    let title_active = SystemAppearance::color(appearance.title_active);
    let accent = SystemAppearance::color(appearance.accent);

    match kind {
        DesktopIconKind::Terminal => {
            let monitor = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.top()),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 6.0),
            );
            draw_bevel_rect(painter, monitor, surface, true, true);
            let screen = monitor.shrink(5.0);
            draw_bevel_rect(painter, screen, palette::TERMINAL_BG, false, false);
            painter.text(
                Pos2::new(screen.left() + 4.0, screen.center().y),
                Align2::LEFT_CENTER,
                ">_",
                FontId::new(12.0, FontFamily::Monospace),
                palette::TERMINAL_FG,
            );
            let stand = Rect::from_min_max(
                Pos2::new(rect.center().x - 10.0, monitor.bottom()),
                Pos2::new(rect.center().x + 10.0, rect.bottom()),
            );
            draw_bevel_rect(painter, stand, surface_dark, true, true);
        }
        DesktopIconKind::Files => {
            let tab = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 3.0),
                Pos2::new(rect.left() + 20.0, rect.top() + 11.0),
            );
            draw_bevel_rect(painter, tab, Color32::from_rgb(206, 174, 102), true, true);
            let body = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 9.0),
                Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, body, Color32::from_rgb(220, 188, 114), true, true);
        }
        DesktopIconKind::Notes => {
            let page = Rect::from_min_max(
                Pos2::new(rect.left() + 8.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 8.0, rect.bottom() - 1.0),
            );
            draw_bevel_rect(painter, page, palette::INPUT_BG, true, true);
            for row in 0..4 {
                let y = page.top() + 9.0 + row as f32 * 6.0;
                painter.line_segment(
                    [
                        Pos2::new(page.left() + 5.0, y),
                        Pos2::new(page.right() - 6.0, y),
                    ],
                    Stroke::new(1.5_f32, title_active),
                );
            }
        }
        DesktopIconKind::BigMail => {
            // Envelope retrô: fechado com badge de não lidos ou aberto quando tudo lido
            let env = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 8.0),
                Pos2::new(rect.right() - 2.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, env, palette::INPUT_BG, true, true);
            let flap_stroke = Stroke::new(1.5_f32, title_active);
            if unread_mail > 0 {
                // Envelope fechado com aba em V
                painter.line_segment(
                    [Pos2::new(env.left() + 2.0, env.top() + 2.0), env.center()],
                    flap_stroke,
                );
                painter.line_segment(
                    [Pos2::new(env.right() - 2.0, env.top() + 2.0), env.center()],
                    flap_stroke,
                );
                // Badge numérico de mensagens não lidas no canto superior direito
                let badge = Rect::from_min_size(
                    Pos2::new(rect.right() - 18.0, rect.top()),
                    Vec2::new(18.0, 15.0),
                );
                painter.rect_filled(badge, CornerRadius::ZERO, Color32::from_rgb(204, 44, 40));
                painter.rect_stroke(
                    badge,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, palette::BORDER_DARK),
                    StrokeKind::Inside,
                );
                painter.text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    format!("{unread_mail}"),
                    FontId::new(10.0, FontFamily::Monospace),
                    palette::TEXT_LIGHT,
                );
            } else {
                // Envelope aberto (aba levantada para cima)
                let tip = Pos2::new(env.center().x, rect.top() + 1.0);
                painter.line_segment([Pos2::new(env.left() + 2.0, env.top()), tip], flap_stroke);
                painter.line_segment([Pos2::new(env.right() - 2.0, env.top()), tip], flap_stroke);
            }
        }
        DesktopIconKind::Bbbs => {
            // Modem / Terminal ANSI azul escuro com LEDs
            let box_rect = Rect::from_min_max(
                Pos2::new(rect.left() + 2.0, rect.top() + 3.0),
                Pos2::new(rect.right() - 2.0, rect.bottom() - 3.0),
            );
            draw_bevel_rect(painter, box_rect, Color32::from_rgb(8, 16, 44), true, true);
            painter.text(
                Pos2::new(box_rect.center().x, box_rect.top() + 12.0),
                Align2::CENTER_CENTER,
                "BBBS",
                FontId::new(11.0, FontFamily::Monospace),
                Color32::from_rgb(85, 255, 255),
            );
            // LEDs de modem na base (verde/amarelo/vermelho)
            for (i, col) in [
                Color32::from_rgb(85, 255, 85),
                Color32::from_rgb(255, 255, 85),
                Color32::from_rgb(255, 85, 85),
            ]
            .iter()
            .enumerate()
            {
                let led = Rect::from_min_size(
                    Pos2::new(box_rect.left() + 7.0 + i as f32 * 9.0, box_rect.bottom() - 8.0),
                    Vec2::new(5.0, 4.0),
                );
                painter.rect_filled(led, CornerRadius::ZERO, *col);
            }
        }
        DesktopIconKind::BigoBrowser => {
            let frame = Rect::from_min_max(
                Pos2::new(rect.left() + 4.0, rect.top() + 2.0),
                Pos2::new(rect.right() - 4.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, frame, title_active, true, true);
            painter.text(
                frame.center(),
                Align2::CENTER_CENTER,
                "bww",
                FontId::new(12.0, FontFamily::Monospace),
                Color32::from_rgb(255, 255, 110),
            );
        }
        DesktopIconKind::Minesweeper => {
            let tile = Rect::from_min_max(
                Pos2::new(rect.left() + 5.0, rect.top() + 2.0),
                Pos2::new(rect.right() - 5.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, tile, surface, true, true);
            painter.text(
                tile.center(),
                Align2::CENTER_CENTER,
                "*",
                FontId::new(20.0, FontFamily::Monospace),
                Color32::from_rgb(200, 32, 32),
            );
        }
        DesktopIconKind::Snake => {
            let screen = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.top() + 2.0),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, screen, palette::TERMINAL_BG, true, true);
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(screen.left() + 6.0, screen.center().y - 3.0), Vec2::new(20.0, 6.0)),
                CornerRadius::ZERO,
                palette::TERMINAL_FG,
            );
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(screen.right() - 10.0, screen.center().y - 3.0), Vec2::new(5.0, 5.0)),
                CornerRadius::ZERO,
                accent,
            );
        }
        DesktopIconKind::Antivirus => {
            // Escudo retrô chanfrado do BigDefender 97
            let shield = Rect::from_min_max(
                Pos2::new(rect.left() + 6.0, rect.top() + 2.0),
                Pos2::new(rect.right() - 6.0, rect.bottom() - 2.0),
            );
            draw_bevel_rect(painter, shield, Color32::from_rgb(38, 132, 72), true, true);
            painter.text(
                shield.center(),
                Align2::CENTER_CENTER,
                "AV",
                FontId::new(13.0, FontFamily::Monospace),
                palette::TEXT_LIGHT,
            );
        }
        DesktopIconKind::Finance => {
            // Cofre / Talão bancário retrô pixelado (BigMoney 97)
            let vault = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.top() + 3.0),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 3.0),
            );
            draw_bevel_rect(painter, vault, Color32::from_rgb(32, 84, 58), true, true);
            let door = vault.shrink(4.0);
            draw_bevel_rect(painter, door, Color32::from_rgb(20, 52, 38), false, true);
            // Dobradiças laterais
            for dy in [6.0, door.height() - 10.0] {
                painter.rect_filled(
                    Rect::from_min_size(
                        Pos2::new(vault.left() + 1.0, door.top() + dy),
                        Vec2::new(3.0, 5.0),
                    ),
                    CornerRadius::ZERO,
                    surface_dark,
                );
            }
            // Símbolo B$ em dourado/verde-claro
            painter.text(
                door.center(),
                Align2::CENTER_CENTER,
                "B$",
                FontId::new(13.5, FontFamily::Monospace),
                Color32::from_rgb(236, 224, 128),
            );
        }
        DesktopIconKind::Settings => {
            // Monitor com paleta de cores retrô (Style Manager / Propriedades de Vídeo)
            let frame = Rect::from_min_max(
                Pos2::new(rect.left() + 3.0, rect.top() + 1.0),
                Pos2::new(rect.right() - 3.0, rect.bottom() - 5.0),
            );
            draw_bevel_rect(painter, frame, surface, true, true);
            let screen = frame.shrink(5.0);
            let sw = screen.width() / 3.0;
            painter.rect_filled(
                Rect::from_min_size(screen.min, Vec2::new(sw, screen.height())),
                CornerRadius::ZERO,
                title_active,
            );
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(screen.left() + sw, screen.top()), Vec2::new(sw, screen.height())),
                CornerRadius::ZERO,
                accent,
            );
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(screen.left() + sw * 2.0, screen.top()), Vec2::new(sw, screen.height())),
                CornerRadius::ZERO,
                palette::TERMINAL_FG,
            );
            let stand = Rect::from_min_max(
                Pos2::new(rect.center().x - 10.0, frame.bottom()),
                Pos2::new(rect.center().x + 10.0, rect.bottom()),
            );
            draw_bevel_rect(painter, stand, surface_dark, true, true);
        }
        DesktopIconKind::Assistant => {
            let head = Rect::from_min_max(
                Pos2::new(rect.left() + 5.0, rect.top() + 3.0),
                Pos2::new(rect.right() - 5.0, rect.bottom() - 3.0),
            );
            draw_bevel_rect(painter, head, title_active, true, true);
            let visor = Rect::from_min_max(
                Pos2::new(head.left() + 5.0, head.top() + 7.0),
                Pos2::new(head.right() - 5.0, head.top() + 19.0),
            );
            draw_bevel_rect(painter, visor, palette::TERMINAL_BG, false, false);
            painter.text(
                visor.center(),
                Align2::CENTER_CENTER,
                "BIG",
                FontId::new(10.0, FontFamily::Monospace),
                accent,
            );
            painter.rect_filled(
                Rect::from_center_size(
                    Pos2::new(head.center().x, head.bottom() - 6.0),
                    Vec2::new(14.0, 3.0),
                ),
                CornerRadius::ZERO,
                palette::TERMINAL_FG,
            );
        }
    }
}
