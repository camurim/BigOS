use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, Sense, Ui, Vec2,
};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::KernelEvent;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, palette};

const GRID_W: usize = 9;
const GRID_H: usize = 9;
const MINE_COUNT: usize = 10;

#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    has_mine: bool,
    revealed: bool,
    flagged: bool,
    adjacent: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MinesStatus {
    Ready,
    Playing,
    Won,
    Lost,
}

/// Campo Minado do Bigode (9x9 clássico chanfrado com rosto do Bigode e gancho narrativo).
pub struct MinesweeperState {
    cells: [[Cell; GRID_W]; GRID_H],
    status: MinesStatus,
    elapsed_secs: f32,
    rng_seed: u64,
    started_emitted: bool,
    secret_revealed: bool,
}

impl Default for MinesweeperState {
    fn default() -> Self {
        Self {
            cells: [[Cell::default(); GRID_W]; GRID_H],
            status: MinesStatus::Ready,
            elapsed_secs: 0.0,
            rng_seed: 0xB160_DE97_1997,
            started_emitted: false,
            secret_revealed: false,
        }
    }
}

impl MinesweeperState {
    fn next_rand(&mut self) -> usize {
        self.rng_seed = self
            .rng_seed
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng_seed >> 33) as usize
    }

    fn reset(&mut self) {
        self.cells = [[Cell::default(); GRID_W]; GRID_H];
        self.status = MinesStatus::Ready;
        self.elapsed_secs = 0.0;
        self.rng_seed = self.rng_seed.wrapping_add(0x9E37_79B9);
    }

    fn place_mines_avoiding(&mut self, safe_x: usize, safe_y: usize) {
        let mut placed = 0;
        while placed < MINE_COUNT {
            let x = self.next_rand() % GRID_W;
            let y = self.next_rand() % GRID_H;
            if (x == safe_x && y == safe_y) || self.cells[y][x].has_mine {
                continue;
            }
            self.cells[y][x].has_mine = true;
            placed += 1;
        }

        for y in 0..GRID_H {
            for x in 0..GRID_W {
                let mut count = 0u8;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        if dx == 0 && dy == 0 {
                            continue;
                        }
                        let nx = x as i32 + dx;
                        let ny = y as i32 + dy;
                        if nx >= 0
                            && ny >= 0
                            && (nx as usize) < GRID_W
                            && (ny as usize) < GRID_H
                            && self.cells[ny as usize][nx as usize].has_mine
                        {
                            count += 1;
                        }
                    }
                }
                self.cells[y][x].adjacent = count;
            }
        }
    }

    fn reveal(&mut self, x: usize, y: usize, kernel: &mut BigKernel) {
        if matches!(self.status, MinesStatus::Won | MinesStatus::Lost) {
            return;
        }
        if self.cells[y][x].flagged || self.cells[y][x].revealed {
            return;
        }

        if self.status == MinesStatus::Ready {
            self.place_mines_avoiding(x, y);
            self.status = MinesStatus::Playing;
            if !self.started_emitted {
                self.started_emitted = true;
                kernel.emit(KernelEvent::GameStarted {
                    game_id: "big_mines".to_string(),
                });
            }
        }

        if self.cells[y][x].has_mine {
            self.cells[y][x].revealed = true;
            for row in &mut self.cells {
                for c in row {
                    if c.has_mine {
                        c.revealed = true;
                    }
                }
            }
            self.status = MinesStatus::Lost;
            let revealed_safe = self.revealed_safe_count() as u32 * 10;
            kernel.record_game_over("big_mines", revealed_safe, false);
            return;
        }

        // Flood-fill BFS
        let mut stack = vec![(x, y)];
        while let Some((cx, cy)) = stack.pop() {
            if self.cells[cy][cx].revealed || self.cells[cy][cx].flagged {
                continue;
            }
            self.cells[cy][cx].revealed = true;
            if self.cells[cy][cx].adjacent == 0 {
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = cx as i32 + dx;
                        let ny = cy as i32 + dy;
                        if nx >= 0 && ny >= 0 && (nx as usize) < GRID_W && (ny as usize) < GRID_H {
                            let (ux, uy) = (nx as usize, ny as usize);
                            if !self.cells[uy][ux].revealed && !self.cells[uy][ux].has_mine {
                                stack.push((ux, uy));
                            }
                        }
                    }
                }
            }
        }

        let safe_revealed = self.revealed_safe_count();
        let score = (safe_revealed as u32) * 10;
        kernel.record_game_score("big_mines", score, 1);

        if safe_revealed == GRID_W * GRID_H - MINE_COUNT {
            self.status = MinesStatus::Won;
            let bonus = 500u32.saturating_sub(self.elapsed_secs as u32 * 2);
            let final_score = score + bonus;
            self.secret_revealed = true;
            kernel.record_game_milestone("big_mines", "campo_limpo", 1);
            kernel.record_game_over("big_mines", final_score, true);
        }
    }

    fn revealed_safe_count(&self) -> usize {
        self.cells
            .iter()
            .flatten()
            .filter(|c| c.revealed && !c.has_mine)
            .count()
    }

    fn flags_count(&self) -> usize {
        self.cells.iter().flatten().filter(|c| c.flagged).count()
    }

    pub fn show(&mut self, ui: &mut Ui, is_focused: bool, kernel: &mut BigKernel) {
        if !self.started_emitted {
            self.started_emitted = true;
            kernel.emit(KernelEvent::GameStarted {
                game_id: "big_mines".to_string(),
            });
        }

        if is_focused && self.status == MinesStatus::Playing {
            let dt = ui.input(|i| i.stable_dt.clamp(0.0, 0.1));
            self.elapsed_secs += dt;
            ui.ctx().request_repaint();
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let title_active = SystemAppearance::color(app.title_active);
        let text_dark = SystemAppearance::color(app.text_dark);
        let text_muted = SystemAppearance::color(app.text_muted);

        // Cabeçalho LED + botão do rosto do Bigode
        let header_size = Vec2::new(ui.available_width(), 44.0);
        let (header_rect, _) = ui.allocate_exact_size(header_size, Sense::hover());
        draw_bevel_rect(ui.painter(), header_rect, surface_dark, false, true);

        let mines_left = (MINE_COUNT as i32) - (self.flags_count() as i32);
        let left_led = Rect::from_min_size(
            Pos2::new(header_rect.left() + 8.0, header_rect.top() + 8.0),
            Vec2::new(56.0, 28.0),
        );
        draw_led_display(ui.painter(), left_led, &format!("{mines_left:03}"));

        let right_led = Rect::from_min_size(
            Pos2::new(header_rect.right() - 64.0, header_rect.top() + 8.0),
            Vec2::new(56.0, 28.0),
        );
        let secs = (self.elapsed_secs as u32).min(999);
        draw_led_display(ui.painter(), right_led, &format!("{secs:03}"));

        // Botão central com rosto pixelado do Bigode
        let face_rect = Rect::from_center_size(header_rect.center(), Vec2::new(34.0, 32.0));
        let face_resp = ui.allocate_rect(face_rect, Sense::click());
        let pressed = face_resp.is_pointer_button_down_on();
        draw_bevel_rect(ui.painter(), face_rect, surface, !pressed, true);
        let any_down = ui.input(|i| i.pointer.primary_down());
        draw_bigode_face(ui.painter(), face_rect, self.status, any_down);
        if face_resp.clicked() {
            self.reset();
        }

        ui.add_space(6.0);

        // Tabuleiro 9x9 centralizado
        let cell_px = 28.0;
        let board_w = cell_px * GRID_W as f32 + 6.0;
        let board_h = cell_px * GRID_H as f32 + 6.0;
        let avail_w = ui.available_width();
        let left_pad = ((avail_w - board_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            ui.add_space(left_pad);
            let (board_rect, _) = ui.allocate_exact_size(Vec2::new(board_w, board_h), Sense::hover());
            draw_bevel_rect(ui.painter(), board_rect, surface_dark, false, true);

            let origin = board_rect.min + Vec2::splat(3.0);
            let mut left_click: Option<(usize, usize)> = None;
            let mut right_click: Option<(usize, usize)> = None;

            for y in 0..GRID_H {
                for x in 0..GRID_W {
                    let r = Rect::from_min_size(
                        Pos2::new(origin.x + x as f32 * cell_px, origin.y + y as f32 * cell_px),
                        Vec2::splat(cell_px),
                    );
                    let resp = ui.allocate_rect(r, Sense::click());
                    let cell = self.cells[y][x];

                    if cell.revealed {
                        let bg = if cell.has_mine {
                            Color32::from_rgb(204, 48, 44)
                        } else {
                            surface_dark
                        };
                        ui.painter().rect_filled(r, CornerRadius::ZERO, bg);
                        ui.painter().rect_stroke(
                            r,
                            CornerRadius::ZERO,
                            egui::Stroke::new(1.0_f32, SystemAppearance::color(app.bevel_shadow)),
                            egui::StrokeKind::Inside,
                        );

                        if cell.has_mine {
                            ui.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                "*",
                                FontId::new(16.0, FontFamily::Monospace),
                                Color32::BLACK,
                            );
                        } else if cell.adjacent > 0 {
                            ui.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                format!("{}", cell.adjacent),
                                FontId::new(13.5, FontFamily::Monospace),
                                number_color(cell.adjacent),
                            );
                        }
                    } else {
                        draw_bevel_rect(ui.painter(), r, surface, true, true);
                        if cell.flagged {
                            ui.painter().text(
                                r.center(),
                                Align2::CENTER_CENTER,
                                "P",
                                FontId::new(13.0, FontFamily::Monospace),
                                Color32::from_rgb(200, 32, 32),
                            );
                        }
                    }

                    if resp.clicked() {
                        left_click = Some((x, y));
                    }
                    if resp.secondary_clicked() {
                        right_click = Some((x, y));
                    }
                }
            }

            if let Some((x, y)) = left_click {
                self.reveal(x, y, kernel);
            }
            if let Some((x, y)) = right_click {
                if !self.cells[y][x].revealed
                    && matches!(self.status, MinesStatus::Ready | MinesStatus::Playing)
                {
                    self.cells[y][x].flagged = !self.cells[y][x].flagged;
                    // Célula secreta (4,4) marcada após revelar >= 12 células também dispara o marco!
                    if x == 4
                        && y == 4
                        && self.cells[y][x].flagged
                        && self.revealed_safe_count() >= 12
                    {
                        self.secret_revealed = true;
                        kernel.record_game_milestone("big_mines", "campo_limpo", 1);
                    }
                }
            }
        });

        ui.add_space(6.0);
        let high = kernel.games_save.high_score("big_mines");
        if self.secret_revealed || kernel.games_save.is_milestone_done("big_mines", "campo_limpo") {
            ui.label(
                RichText::new("SINAL OCULTO: [CANAL09-MINAS] -> bww://corp.bww/intranet (bigos95)")
                    .small()
                    .strong()
                    .color(title_active),
            );
        } else {
            ui.label(
                RichText::new(format!(
                    "Recorde: {high} pts | Esq: abrir | Dir: bandeira"
                ))
                .small()
                .color(if self.status == MinesStatus::Lost {
                    Color32::from_rgb(186, 40, 40)
                } else {
                    text_muted
                }),
            );
        }
        let _ = text_dark;
    }
}

fn draw_led_display(painter: &egui::Painter, rect: Rect, text: &str) {
    draw_bevel_rect(painter, rect, Color32::from_rgb(16, 8, 8), false, true);
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::new(15.0, FontFamily::Monospace),
        Color32::from_rgb(248, 56, 48),
    );
}

fn draw_bigode_face(
    painter: &egui::Painter,
    rect: Rect,
    status: MinesStatus,
    pointer_down: bool,
) {
    let face = Rect::from_center_size(rect.center(), Vec2::new(20.0, 20.0));
    painter.rect_filled(face, CornerRadius::ZERO, Color32::from_rgb(245, 208, 120));
    painter.rect_stroke(
        face,
        CornerRadius::ZERO,
        egui::Stroke::new(1.0_f32, palette::BORDER_DARK),
        egui::StrokeKind::Inside,
    );

    let (eyes, mouth_y) = match status {
        MinesStatus::Won => ("B", face.bottom() - 5.0),
        MinesStatus::Lost => ("X", face.bottom() - 5.0),
        _ if pointer_down => ("O", face.bottom() - 4.0),
        _ => (".", face.bottom() - 5.0),
    };

    if eyes == "B" {
        // Óculos escuros de vitória
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(face.left() + 3.0, face.top() + 5.0), Vec2::new(14.0, 4.0)),
            CornerRadius::ZERO,
            Color32::BLACK,
        );
    } else if eyes == "X" {
        painter.text(
            Pos2::new(face.center().x, face.top() + 7.0),
            Align2::CENTER_CENTER,
            "x x",
            FontId::new(9.0, FontFamily::Monospace),
            Color32::BLACK,
        );
    } else {
        for dx in [-4.0, 4.0] {
            painter.rect_filled(
                Rect::from_center_size(Pos2::new(face.center().x + dx, face.top() + 7.0), Vec2::splat(2.5)),
                CornerRadius::ZERO,
                Color32::BLACK,
            );
        }
    }

    // Bigode marcante no rosto do botão!
    painter.rect_filled(
        Rect::from_center_size(Pos2::new(face.center().x, mouth_y), Vec2::new(12.0, 3.0)),
        CornerRadius::ZERO,
        Color32::from_rgb(52, 38, 30),
    );
}

fn number_color(n: u8) -> Color32 {
    match n {
        1 => Color32::from_rgb(0, 40, 210),
        2 => Color32::from_rgb(0, 128, 32),
        3 => Color32::from_rgb(200, 24, 24),
        4 => Color32::from_rgb(0, 0, 128),
        5 => Color32::from_rgb(128, 0, 0),
        _ => Color32::from_rgb(0, 128, 128),
    }
}
