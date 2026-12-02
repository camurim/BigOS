use std::collections::VecDeque;

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense, Stroke,
    Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette, retro_button};

const COLS: i32 = 20;
const ROWS: i32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    fn opposite(self) -> Self {
        match self {
            Dir::Up => Dir::Down,
            Dir::Down => Dir::Up,
            Dir::Left => Dir::Right,
            Dir::Right => Dir::Left,
        }
    }

    fn delta(self) -> (i32, i32) {
        match self {
            Dir::Up => (0, -1),
            Dir::Down => (0, 1),
            Dir::Left => (-1, 0),
            Dir::Right => (1, 0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnakeStyle {
    PhosphorGreen,
    IrixBlue,
}

/// BigSnake 97 — Jogo da cobrinha CRT com fases, obstáculos e glitch narrativo nos 300 pts / Fase 3.
pub struct SnakeState {
    snake: VecDeque<(i32, i32)>,
    dir: Dir,
    pending_dir: Dir,
    food: (i32, i32),
    score: u32,
    level: u32,
    running: bool,
    game_over: bool,
    step_accum: f32,
    rng_seed: u64,
    style: SnakeStyle,
    started_emitted: bool,
    milestone_triggered: bool,
    glitch_timer: f32,
}

impl Default for SnakeState {
    fn default() -> Self {
        let mut s = Self {
            snake: VecDeque::new(),
            dir: Dir::Right,
            pending_dir: Dir::Right,
            food: (14, 8),
            score: 0,
            level: 1,
            running: false,
            game_over: false,
            step_accum: 0.0,
            rng_seed: 0x5A1E_1997,
            style: SnakeStyle::PhosphorGreen,
            started_emitted: false,
            milestone_triggered: false,
            glitch_timer: 0.0,
        };
        s.reset(false);
        s
    }
}

impl SnakeState {
    fn reset(&mut self, auto_start: bool) {
        self.snake.clear();
        self.snake.push_back((6, 8));
        self.snake.push_back((5, 8));
        self.snake.push_back((4, 8));
        self.dir = Dir::Right;
        self.pending_dir = Dir::Right;
        self.score = 0;
        self.level = 1;
        self.running = auto_start;
        self.game_over = false;
        self.step_accum = 0.0;
        self.spawn_food();
    }

    fn obstacles(&self) -> Vec<(i32, i32)> {
        let mut obs = Vec::new();
        if self.level >= 2 {
            for x in 6..=13 {
                obs.push((x, 4));
                obs.push((x, 11));
            }
        }
        if self.level >= 3 {
            for y in 6..=9 {
                obs.push((10, y));
            }
        }
        obs
    }

    fn next_rand(&mut self) -> i32 {
        self.rng_seed = self
            .rng_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng_seed >> 33) as i32).abs()
    }

    fn spawn_food(&mut self) {
        let obs = self.obstacles();
        for _ in 0..80 {
            let x = self.next_rand() % COLS;
            let y = self.next_rand() % ROWS;
            if !self.snake.contains(&(x, y)) && !obs.contains(&(x, y)) {
                self.food = (x, y);
                return;
            }
        }
        self.food = (2, 2);
    }

    fn step_interval(&self) -> f32 {
        match self.level {
            1 => 0.145,
            2 => 0.11,
            _ => 0.085,
        }
    }

    fn tick_game(&mut self, kernel: &mut BigKernel) {
        self.dir = self.pending_dir;
        let Some(&(hx, hy)) = self.snake.front() else {
            return;
        };
        let (dx, dy) = self.dir.delta();
        let next = (hx + dx, hy + dy);

        let obs = self.obstacles();
        let hit_wall = next.0 < 0 || next.0 >= COLS || next.1 < 0 || next.1 >= ROWS;
        let hit_self = self.snake.contains(&next);
        let hit_obs = obs.contains(&next);

        if hit_wall || hit_self || hit_obs {
            self.running = false;
            self.game_over = true;
            kernel.record_game_over("big_snake", self.score, false);
            return;
        }

        self.snake.push_front(next);
        if next == self.food {
            self.score += 30;
            let new_level = if self.score >= 300 {
                3
            } else if self.score >= 150 {
                2
            } else {
                1
            };
            self.level = new_level;
            kernel.record_game_score("big_snake", self.score, self.level);

            if !self.milestone_triggered && (self.score >= 300 || self.level >= 3) {
                self.milestone_triggered = true;
                self.glitch_timer = 1.6;
                kernel.record_game_milestone("big_snake", "fase_3_ou_300pts", self.score);
            }

            self.spawn_food();
        } else {
            self.snake.pop_back();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, is_focused: bool, kernel: &mut BigKernel) {
        if !self.started_emitted {
            self.started_emitted = true;
            kernel.emit(KernelEvent::GameStarted {
                game_id: "big_snake".to_string(),
            });
        }

        // Controles por Setas / WASD apenas quando a janela do jogo está focada
        if is_focused {
            ui.input(|i| {
                if (i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::W))
                    && self.dir != Dir::Up.opposite()
                {
                    self.pending_dir = Dir::Up;
                } else if (i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::S))
                    && self.dir != Dir::Down.opposite()
                {
                    self.pending_dir = Dir::Down;
                } else if (i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::A))
                    && self.dir != Dir::Left.opposite()
                {
                    self.pending_dir = Dir::Left;
                } else if (i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::D))
                    && self.dir != Dir::Right.opposite()
                {
                    self.pending_dir = Dir::Right;
                } else if i.key_pressed(Key::Space) && !self.game_over {
                    self.running = !self.running;
                }
            });
        }

        let dt = ui.input(|i| i.stable_dt.clamp(0.0, 0.1));
        if self.glitch_timer > 0.0 {
            self.glitch_timer = (self.glitch_timer - dt).max(0.0);
            ui.ctx().request_repaint();
        }

        // 60 FPS apenas enquanto a janela estiver focada e o jogo rodando
        if is_focused && self.running && !self.game_over {
            ui.ctx().request_repaint();
            self.step_accum += dt;
            let interval = self.step_interval();
            while self.step_accum >= interval && self.running {
                self.step_accum -= interval;
                self.tick_game(kernel);
            }
        }

        let app = active_appearance(ui.ctx());
        let title_active = SystemAppearance::color(app.title_active);
        let text_muted = SystemAppearance::color(app.text_muted);

        // Barra superior do jogo
        ui.horizontal_wrapped(|ui| {
            let play_label = if self.game_over {
                "Jogar Novamente"
            } else if self.running {
                "Pausar"
            } else {
                "Iniciar"
            };
            if retro_button(ui, play_label, Vec2::new(92.0, 22.0), self.running).clicked() {
                if self.game_over {
                    self.reset(true);
                } else {
                    self.running = !self.running;
                }
            }
            if retro_button(
                ui,
                "CRT Verde",
                Vec2::new(78.0, 22.0),
                self.style == SnakeStyle::PhosphorGreen,
            )
            .clicked()
            {
                self.style = SnakeStyle::PhosphorGreen;
            }
            if retro_button(
                ui,
                "IRIX Azul",
                Vec2::new(78.0, 22.0),
                self.style == SnakeStyle::IrixBlue,
            )
            .clicked()
            {
                self.style = SnakeStyle::IrixBlue;
            }
        });

        ui.add_space(4.0);

        let high = kernel.games_save.high_score("big_snake");
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "Pontos: {}  |  Fase: {}  |  Recorde: {}",
                    self.score, self.level, high
                ))
                .monospace()
                .strong()
                .color(title_active),
            );
        });

        ui.add_space(4.0);

        // Arena 20x16 renderizada via Painter
        let cell_px = 18.0;
        let board_w = COLS as f32 * cell_px + 6.0;
        let board_h = ROWS as f32 * cell_px + 6.0;
        let pad_x = ((ui.available_width() - board_w) * 0.5).max(0.0);

        let (bg_col, snake_head, snake_body, food_col, obs_col) = match self.style {
            SnakeStyle::PhosphorGreen => (
                Color32::from_rgb(10, 18, 12),
                Color32::from_rgb(150, 255, 165),
                Color32::from_rgb(64, 198, 92),
                palette::ACCENT_AMBER,
                Color32::from_rgb(48, 110, 62),
            ),
            SnakeStyle::IrixBlue => (
                Color32::from_rgb(10, 20, 42),
                Color32::from_rgb(120, 240, 255),
                Color32::from_rgb(56, 152, 224),
                Color32::from_rgb(255, 148, 48),
                Color32::from_rgb(90, 108, 172),
            ),
        };

        ui.horizontal(|ui| {
            ui.add_space(pad_x);
            let (board_rect, _) =
                ui.allocate_exact_size(Vec2::new(board_w, board_h), Sense::hover());
            draw_bevel_rect(ui.painter(), board_rect, bg_col, false, true);

            let origin = board_rect.min + Vec2::splat(3.0);
            let painter = ui.painter();

            // Obstáculos das fases 2 e 3
            for (ox, oy) in self.obstacles() {
                let r = Rect::from_min_size(
                    Pos2::new(origin.x + ox as f32 * cell_px, origin.y + oy as f32 * cell_px),
                    Vec2::splat(cell_px - 1.0),
                );
                painter.rect_filled(r, CornerRadius::ZERO, obs_col);
            }

            // Comida
            let food_r = Rect::from_min_size(
                Pos2::new(
                    origin.x + self.food.0 as f32 * cell_px + 2.0,
                    origin.y + self.food.1 as f32 * cell_px + 2.0,
                ),
                Vec2::splat(cell_px - 5.0),
            );
            painter.rect_filled(food_r, CornerRadius::ZERO, food_col);

            // Cobra
            for (idx, &(sx, sy)) in self.snake.iter().enumerate() {
                let r = Rect::from_min_size(
                    Pos2::new(origin.x + sx as f32 * cell_px + 1.0, origin.y + sy as f32 * cell_px + 1.0),
                    Vec2::splat(cell_px - 2.0),
                );
                painter.rect_filled(
                    r,
                    CornerRadius::ZERO,
                    if idx == 0 { snake_head } else { snake_body },
                );
            }

            // Efeito visual de glitch CRT ao atingir 300 pts / Fase 3
            if self.glitch_timer > 0.0 {
                let phase = (self.glitch_timer * 24.0) as i32;
                for i in 0..6 {
                    let y = board_rect.top() + ((i * 47 + phase * 19).rem_euclid(board_h as i32)) as f32;
                    let col = if i % 2 == 0 {
                        Color32::from_rgba_unmultiplied(85, 255, 255, 160)
                    } else {
                        Color32::from_rgba_unmultiplied(255, 64, 210, 150)
                    };
                    painter.line_segment(
                        [Pos2::new(board_rect.left() + 3.0, y), Pos2::new(board_rect.right() - 3.0, y)],
                        Stroke::new(3.0_f32, col),
                    );
                }
            }

            // Overlay de pausa / Game Over
            if self.game_over || !self.running {
                let msg = if self.game_over {
                    "GAME OVER — Clique em Jogar Novamente"
                } else {
                    "Clique em Iniciar ou use Setas/WASD"
                };
                let banner = Rect::from_center_size(board_rect.center(), Vec2::new(310.0, 32.0));
                painter.rect_filled(
                    banner,
                    CornerRadius::ZERO,
                    Color32::from_rgba_unmultiplied(8, 12, 16, 210),
                );
                painter.text(
                    banner.center(),
                    Align2::CENTER_CENTER,
                    msg,
                    FontId::new(11.5, FontFamily::Monospace),
                    palette::ACCENT_AMBER,
                );
            }
        });

        ui.add_space(6.0);
        if self.milestone_triggered
            || kernel
                .games_save
                .is_milestone_done("big_snake", "fase_3_ou_300pts")
        {
            ui.label(
                RichText::new("GLITCH DETECTADO // INTRANET bww://corp.bww/intranet -> SENHA: bigos95")
                    .small()
                    .strong()
                    .color(title_active),
            );
        } else {
            ui.label(
                RichText::new("Setas/WASD: mover | Espaco: pausar | Alcance 300 pts (Fase 3)!")
                    .small()
                    .color(text_muted),
            );
        }
    }
}
