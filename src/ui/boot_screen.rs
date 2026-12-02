use egui::{
    Align2, Area, Color32, Context, CornerRadius, FontFamily, FontId, Id, Key, Order, Pos2, Rect,
    Sense, Stroke, Ui, Vec2,
};

use crate::ui::theme::{app_icon_texture, draw_bevel_rect, palette};

const POST_DURATION_SECS: f32 = 2.0;
const SPLASH_DURATION_SECS: f32 = 1.0;
const TOTAL_BOOT_SECS: f32 = POST_DURATION_SECS + SPLASH_DURATION_SECS;

/// Resultado de um frame da sequência de inicialização.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootOutcome {
    InProgress,
    Finished,
}

/// Estado da sequência de boot em duas fases:
/// - Fase 1 (0.0s .. 2.0s): POST / BIOS clássica anos 80/90
/// - Fase 2 (2.0s .. 3.0s): Splash Screen BigOS Workstation com barra segmentada
pub struct BootScreenState {
    pub elapsed_secs: f32,
    pub is_restart: bool,
    del_denied_timer: f32,
}

impl BootScreenState {
    pub fn new(is_restart: bool) -> Self {
        Self {
            elapsed_secs: 0.0,
            is_restart,
            del_denied_timer: 0.0,
        }
    }

    pub fn show(&mut self, ctx: &Context, dt: f32) -> BootOutcome {
        let safe_dt = dt.clamp(0.0, 0.1);

        // Permite pular imediatamente com ESC, Espaço, Enter ou clique
        let skip_requested = ctx.input(|i| {
            i.key_pressed(Key::Escape)
                || i.key_pressed(Key::Space)
                || i.key_pressed(Key::Enter)
                || i.pointer.any_pressed()
        });
        if skip_requested {
            return BootOutcome::Finished;
        }

        // Easter egg: apertar DEL durante o POST exibe bronca do Big por 1 segundo
        if self.elapsed_secs < POST_DURATION_SECS
            && self.del_denied_timer <= 0.0
            && ctx.input(|i| i.key_pressed(Key::Delete))
        {
            self.del_denied_timer = 1.0;
        }

        if self.del_denied_timer > 0.0 {
            self.del_denied_timer = (self.del_denied_timer - safe_dt).max(0.0);
        } else {
            self.elapsed_secs += safe_dt;
        }

        if self.elapsed_secs >= TOTAL_BOOT_SECS {
            return BootOutcome::Finished;
        }

        // Mantém animação suave durante o boot (volta ao modo econômico em Running)
        ctx.request_repaint();

        let screen = ctx.screen_rect();
        Area::new(Id::new("bigos_boot_screen"))
            .order(Order::Tooltip)
            .fixed_pos(screen.min)
            .show(ctx, |ui| {
                ui.allocate_rect(screen, Sense::click());
                if self.elapsed_secs < POST_DURATION_SECS {
                    self.render_post_bios(ui, screen);
                } else {
                    self.render_splash_screen(ui, screen);
                }
            });

        BootOutcome::InProgress
    }

    /// Fase 1 (~2.0s): Tela de POST / BIOS retrô fundo preto puro.
    fn render_post_bios(&self, ui: &mut Ui, screen: Rect) {
        let painter = ui.painter();
        painter.rect_filled(screen, CornerRadius::ZERO, Color32::BLACK);

        let dos_fg = Color32::from_rgb(204, 204, 204);
        let dos_cyan = Color32::from_rgb(85, 238, 238);
        let dos_amber = Color32::from_rgb(238, 174, 52);
        let dos_ok = Color32::from_rgb(110, 235, 131);
        let dos_muted = Color32::from_rgb(130, 138, 146);

        let left_x = screen.left() + 28.0;
        let mut y = screen.top() + 26.0;

        // Cabeçalho BIOS
        painter.text(
            Pos2::new(left_x, y),
            Align2::LEFT_TOP,
            "BigBIOS v1.97 (C) 1989-1997 Bigode Corp.",
            FontId::new(15.0, FontFamily::Monospace),
            dos_cyan,
        );
        y += 22.0;
        let boot_tag = if self.is_restart {
            "Warm Reboot Sequence — Award-Style Modular BIOS (Pure Rust)"
        } else {
            "Cold Boot Sequence — Award-Style Modular BIOS (Pure Rust)"
        };
        painter.text(
            Pos2::new(left_x, y),
            Align2::LEFT_TOP,
            boot_tag,
            FontId::new(12.5, FontFamily::Monospace),
            dos_muted,
        );

        // Badge ASCII retrô no canto superior direito (estilo Energy Star 90s)
        let badge_lines = [
            "+------------------+",
            "|   BIGODE CORP.   |",
            "|   [o_o]   1997   |",
            "|  ENERGY  8-BIT   |",
            "+------------------+",
        ];
        let mut by = screen.top() + 24.0;
        for (idx, line) in badge_lines.iter().enumerate() {
            let color = if idx == 2 { dos_cyan } else { dos_amber };
            painter.text(
                Pos2::new(screen.right() - 28.0, by),
                Align2::RIGHT_TOP,
                *line,
                FontId::new(12.0, FontFamily::Monospace),
                color,
            );
            by += 15.0;
        }

        // Linha divisória
        y += 30.0;
        painter.line_segment(
            [
                Pos2::new(left_x, y),
                Pos2::new(screen.right() - 220.0, y),
            ],
            Stroke::new(1.0_f32, dos_muted),
        );
        y += 22.0;

        // Contagem animada de memória RAM: 00000K -> 65536K OK (0.0s .. 0.72s)
        let ram_progress = (self.elapsed_secs / 0.72).clamp(0.0, 1.0);
        let ram_kb = ((ram_progress * 65536.0) as u32 / 256) * 256;
        let ram_done = ram_progress >= 1.0;
        let ram_line = if ram_done {
            "Memory Test: 65536K OK".to_string()
        } else {
            format!("Memory Test: {:05}K", ram_kb)
        };
        painter.text(
            Pos2::new(left_x, y),
            Align2::LEFT_TOP,
            ram_line,
            FontId::new(14.0, FontFamily::Monospace),
            if ram_done { dos_ok } else { dos_fg },
        );
        y += 34.0;

        // Detecção progressiva de hardware e módulos simulados
        let checks: &[(f32, &str, &str, Color32)] = &[
            (0.75, "CPU:       Big86-DX4 @ 100MHz", "OK", dos_ok),
            (
                1.05,
                "VFS:       Montando sistema de arquivos virtual (/bin, /sys, /docs)",
                "OK",
                dos_ok,
            ),
            (
                1.35,
                "EVENT_BUS: Inicializando barramento de eventos",
                "OK",
                dos_ok,
            ),
            (
                1.65,
                "ASSISTANT: Acordando o Big (Humor inicial: Ranzinza)",
                "RELUTANTE",
                dos_amber,
            ),
        ];

        for (threshold, label, status, status_color) in checks {
            if self.elapsed_secs >= *threshold {
                painter.text(
                    Pos2::new(left_x, y),
                    Align2::LEFT_TOP,
                    format!("{label} ... "),
                    FontId::new(13.5, FontFamily::Monospace),
                    dos_fg,
                );
                let galley = painter.layout_no_wrap(
                    format!("{label} ... "),
                    FontId::new(13.5, FontFamily::Monospace),
                    dos_fg,
                );
                painter.text(
                    Pos2::new(left_x + galley.size().x, y),
                    Align2::LEFT_TOP,
                    *status,
                    FontId::new(13.5, FontFamily::Monospace),
                    *status_color,
                );
                y += 26.0;
            }
        }

        // Mensagem bem-humorada caso o usuário aperte DEL
        if self.del_denied_timer > 0.0 {
            let warn_rect = Rect::from_min_size(
                Pos2::new(left_x, y + 20.0),
                Vec2::new((screen.width() - 56.0).min(640.0), 38.0),
            );
            painter.rect_filled(
                warn_rect,
                CornerRadius::ZERO,
                Color32::from_rgb(76, 22, 18),
            );
            painter.rect_stroke(
                warn_rect,
                CornerRadius::ZERO,
                Stroke::new(1.5_f32, dos_amber),
                egui::StrokeKind::Inside,
            );
            painter.text(
                warn_rect.center(),
                Align2::CENTER_CENTER,
                "Acesso negado pelo Big: voce ia acabar estragando tudo.",
                FontId::new(13.5, FontFamily::Monospace),
                dos_amber,
            );
        }

        // Rodapé clássico
        painter.text(
            Pos2::new(left_x, screen.bottom() - 24.0),
            Align2::LEFT_BOTTOM,
            "Press DEL to enter SETUP",
            FontId::new(13.0, FontFamily::Monospace),
            dos_fg,
        );
        painter.text(
            Pos2::new(screen.right() - 28.0, screen.bottom() - 24.0),
            Align2::RIGHT_BOTTOM,
            "[Pressione ESC para pular]",
            FontId::new(12.0, FontFamily::Monospace),
            dos_muted,
        );
    }

    /// Fase 2 (~1.0s): Splash Screen do BigOS Workstation com barra segmentada.
    fn render_splash_screen(&self, ui: &mut Ui, screen: Rect) {
        let painter = ui.painter();
        let splash_bg = Color32::from_rgb(0, 64, 128);
        painter.rect_filled(screen, CornerRadius::ZERO, splash_bg);

        let progress = ((self.elapsed_secs - POST_DURATION_SECS) / SPLASH_DURATION_SECS)
            .clamp(0.0, 1.0);

        // Janela centralizada em alto relevo
        let card_size = Vec2::new(450.0, 210.0);
        let card_rect = Rect::from_center_size(screen.center(), card_size);
        draw_bevel_rect(painter, card_rect, palette::SURFACE, true, true);

        // Barra de título da splash
        let title_rect = Rect::from_min_size(
            Pos2::new(card_rect.left() + 4.0, card_rect.top() + 4.0),
            Vec2::new(card_size.x - 8.0, 24.0),
        );
        draw_bevel_rect(painter, title_rect, palette::TITLE_ACTIVE, true, false);
        painter.text(
            Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
            Align2::LEFT_CENTER,
            "BigOS Workstation — Inicializando",
            FontId::new(12.5, FontFamily::Monospace),
            palette::TEXT_LIGHT,
        );

        // Banner interno com ícone oficial e logotipo
        let header_y = title_rect.bottom() + 18.0;
        let mut text_x = card_rect.left() + 24.0;
        if let Some(tex) = app_icon_texture(ui.ctx()) {
            let icon_rect = Rect::from_min_size(
                Pos2::new(card_rect.left() + 22.0, header_y),
                Vec2::new(64.0, 64.0),
            );
            draw_bevel_rect(painter, icon_rect.expand(2.0), palette::SURFACE_DARK, false, true);
            painter.image(
                tex.id(),
                icon_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
            text_x = icon_rect.right() + 18.0;
        }

        painter.text(
            Pos2::new(text_x, header_y + 16.0),
            Align2::LEFT_CENTER,
            "BigOS Workstation",
            FontId::new(20.0, FontFamily::Monospace),
            palette::TITLE_ACTIVE,
        );
        painter.text(
            Pos2::new(text_x, header_y + 40.0),
            Align2::LEFT_CENTER,
            "v0.1.0 // 4Dwm-CDE Retro Edition",
            FontId::new(12.0, FontFamily::Monospace),
            palette::TEXT_MUTED,
        );

        // Status dinâmico
        let status_text = if progress < 0.5 {
            "Carregando interface..."
        } else {
            "Preparando reclamacoes..."
        };
        painter.text(
            Pos2::new(card_rect.left() + 22.0, card_rect.bottom() - 56.0),
            Align2::LEFT_CENTER,
            status_text,
            FontId::new(12.5, FontFamily::Monospace),
            palette::TEXT_DARK,
        );

        // Barra de progresso segmentada em blocos azuis/ciano
        let bar_rect = Rect::from_min_max(
            Pos2::new(card_rect.left() + 22.0, card_rect.bottom() - 42.0),
            Pos2::new(card_rect.right() - 22.0, card_rect.bottom() - 18.0),
        );
        draw_bevel_rect(painter, bar_rect, palette::INPUT_BG, false, true);

        let inner = bar_rect.shrink(4.0);
        let total_blocks = 18usize;
        let gap = 3.0;
        let block_w = (inner.width() - gap * (total_blocks as f32 - 1.0)) / total_blocks as f32;
        let filled_blocks = ((progress * total_blocks as f32).ceil() as usize).min(total_blocks);

        for i in 0..filled_blocks {
            let x = inner.left() + i as f32 * (block_w + gap);
            let block_rect = Rect::from_min_size(
                Pos2::new(x, inner.top()),
                Vec2::new(block_w, inner.height()),
            );
            let color = if i % 2 == 0 {
                palette::TITLE_ACTIVE
            } else {
                Color32::from_rgb(46, 138, 178)
            };
            painter.rect_filled(block_rect, CornerRadius::ZERO, color);
        }

        // Aviso discreto para pular
        painter.text(
            Pos2::new(screen.right() - 24.0, screen.bottom() - 20.0),
            Align2::RIGHT_BOTTOM,
            "[Pressione ESC para pular]",
            FontId::new(12.0, FontFamily::Monospace),
            Color32::from_rgba_unmultiplied(220, 232, 244, 180),
        );
    }
}
