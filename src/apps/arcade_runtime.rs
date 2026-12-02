use std::cell::RefCell;
use std::rc::Rc;

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Key, Pos2, Rect, RichText, Sense, Ui, Vec2,
};
use mlua::{Function, Lua};

use crate::kernel::config::SystemAppearance;
use crate::kernel::events::KernelEvent;
use crate::kernel::mail::DOWNLOADS_VFS_DIR;
use crate::kernel::scripting::create_sandboxed_lua;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

const CANVAS_W: f32 = 480.0;
const CANVAS_H: f32 = 320.0;

/// Jogo de exemplo completo em Lua (`firewall_breaker.bgame`):
/// Clone retrô de Breakout/Arkanoid onde destruir o Firewall na Fase 2 dispara o marco
/// `firewall_quebrado` e grava um arquivo confidencial em `/home/usuario/downloads/`.
pub const FIREWALL_BREAKER_LUA: &str = r##"-- Firewall Breaker 97 (.bgame) — Clone Breakout/Arkanoid em Lua para BigArcade
local paddle_x = 200
local paddle_w = 80
local paddle_y = 294
local ball_x = 240
local ball_y = 260
local ball_vx = 175
local ball_vy = -185
local ball_r = 6
local score = 0
local level = 1
local lives = 3
local bricks = {}
local won_all = false
local lost = false
local started = false

local function build_level(lv)
    bricks = {}
    local rows = (lv == 1) and 2 or 3
    local cols = 8
    local colors = { "#FF5555", "#FFAA33", "#55FFFF" }
    for r = 1, rows do
        for c = 1, cols do
            table.insert(bricks, {
                x = 18 + (c - 1) * 56,
                y = 36 + (r - 1) * 22,
                w = 50,
                h = 16,
                alive = true,
                color = colors[((r - 1) % #colors) + 1]
            })
        end
    end
    ball_x = 240
    ball_y = 250
    local speed = (lv == 1) and 1.0 or 1.22
    ball_vx = 175 * speed
    ball_vy = -185 * speed
    game.set_level(lv)
end

function on_init()
    score = 0
    level = 1
    lives = 3
    won_all = false
    lost = false
    started = false
    game.set_score(0)
    build_level(1)
end

function on_update(dt)
    if lost or won_all then
        if game.is_key_down("Space") or game.is_key_down("Z") then
            on_init()
        end
        return
    end

    if game.is_key_down("Left") then
        paddle_x = math.max(8, paddle_x - 300 * dt)
        started = true
    end
    if game.is_key_down("Right") then
        paddle_x = math.min(480 - paddle_w - 8, paddle_x + 300 * dt)
        started = true
    end
    if game.is_key_down("Space") then
        started = true
    end

    if not started then
        ball_x = paddle_x + paddle_w * 0.5
        ball_y = paddle_y - 10
        return
    end

    ball_x = ball_x + ball_vx * dt
    ball_y = ball_y + ball_vy * dt

    if ball_x - ball_r < 4 then
        ball_x = 4 + ball_r
        ball_vx = math.abs(ball_vx)
    elseif ball_x + ball_r > 476 then
        ball_x = 476 - ball_r
        ball_vx = -math.abs(ball_vx)
    end
    if ball_y - ball_r < 24 then
        ball_y = 24 + ball_r
        ball_vy = math.abs(ball_vy)
    end

    -- Colisao com a barra
    if ball_vy > 0 and ball_y + ball_r >= paddle_y and ball_y - ball_r <= paddle_y + 10 then
        if ball_x >= paddle_x - 4 and ball_x <= paddle_x + paddle_w + 4 then
            ball_vy = -math.abs(ball_vy)
            local rel = ((ball_x - (paddle_x + paddle_w * 0.5)) / (paddle_w * 0.5))
            ball_vx = rel * 230
        end
    end

    -- Queda da bola
    if ball_y > 326 then
        lives = lives - 1
        if lives <= 0 then
            lost = true
        else
            started = false
        end
        return
    end

    -- Colisao com blocos do Firewall
    local remaining = 0
    for i = 1, #bricks do
        local b = bricks[i]
        if b.alive then
            if ball_x + ball_r >= b.x and ball_x - ball_r <= b.x + b.w
               and ball_y + ball_r >= b.y and ball_y - ball_r <= b.y + b.h then
                b.alive = false
                ball_vy = -ball_vy
                score = score + 25
                game.set_score(score)
            else
                remaining = remaining + 1
            end
        end
    end

    if remaining == 0 then
        if level == 1 then
            level = 2
            started = false
            build_level(2)
            game.big_comment("Fase 2 do Firewall Breaker! Se voce quebrar todos os blocos agora, vai disparar o alarme da rede!")
        else
            won_all = true
            game.trigger_milestone("firewall_quebrado", score)
            game.big_comment("Ei! Voce acabou de derrubar o Firewall da Fase 2 jogando Arkanoid?! Olha o que caiu em /home/usuario/downloads/!")
            game.drop_reward(
                "firewall_dump_confidencial.txt",
                "=== DUMP DO FIREWALL CORPORATIVO (FASE 2 QUEBRADA) ===\n\n" ..
                "Evento: firewall_quebrado | Pontuacao: " .. tostring(score) .. "\n" ..
                "Credencial vazada: bww://corp.bww/intranet -> senha 'bigos95'\n" ..
                "Observacao: Nunca mais usar Arkanoid como sistema de seguranca.\n"
            )
        end
    end
end

function on_draw()
    game.clear("#0A1022")
    game.draw_text(10, 6, "FIREWALL BREAKER 97 | FASE " .. tostring(level) .. " | PTS: " .. tostring(score) .. " | VIDAS: " .. tostring(lives), "#55FFFF")

    for i = 1, #bricks do
        local b = bricks[i]
        if b.alive then
            game.draw_rect(b.x, b.y, b.w, b.h, b.color)
        end
    end

    game.draw_rect(paddle_x, paddle_y, paddle_w, 10, "#EEEEEE")
    game.draw_circle(ball_x, ball_y, ball_r, "#FFFF55")

    if not started and not lost and not won_all then
        game.draw_text(115, 210, "Use SETAS (Esq/Dir) ou ESPACO para lancar!", "#55FF55")
    elseif lost then
        game.draw_text(140, 160, "FIREWALL INTACTO — GAME OVER!", "#FF5555")
        game.draw_text(120, 184, "Pressione ESPACO ou Z para tentar de novo", "#CCCCCC")
    elseif won_all then
        game.draw_text(110, 150, "FIREWALL QUEBRADO! DUMP SALVO NO VFS!", "#55FF55")
        game.draw_text(90, 174, "Veja /home/usuario/downloads/firewall_dump_confidencial.txt", "#FFFF55")
    end
end
"##;

#[derive(Debug, Clone)]
enum DrawCmd {
    Clear(Color32),
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Color32,
    },
    Circle {
        x: f32,
        y: f32,
        r: f32,
        color: Color32,
    },
    Text {
        x: f32,
        y: f32,
        text: String,
        color: Color32,
    },
}

#[derive(Debug, Clone)]
enum ArcadeAction {
    SetScore(u32),
    SetLevel(u32),
    TriggerMilestone { milestone_id: String, value: u32 },
    BigComment(String),
    DropReward { filename: String, content: String },
}

#[derive(Default, Clone)]
struct InputSnapshot {
    left: bool,
    right: bool,
    up: bool,
    down: bool,
    space: bool,
    z: bool,
}

impl InputSnapshot {
    fn is_down(&self, name: &str) -> bool {
        match name.trim().to_lowercase().as_str() {
            "left" | "a" => self.left,
            "right" | "d" => self.right,
            "up" | "w" => self.up,
            "down" | "s" => self.down,
            "space" => self.space,
            "z" => self.z,
            _ => false,
        }
    }
}

/// Runtime de minigames `.bgame` interpretados em Lua 5.4 sandboxed.
pub struct BigArcadeState {
    script_path: String,
    game_id: String,
    lua: Option<Lua>,
    draw_cmds: Rc<RefCell<Vec<DrawCmd>>>,
    actions: Rc<RefCell<Vec<ArcadeAction>>>,
    keys: Rc<RefCell<InputSnapshot>>,
    score: u32,
    level: u32,
    paused: bool,
    crash_error: Option<String>,
    started_emitted: bool,
}

impl BigArcadeState {
    pub fn open(script_path: String, kernel: &mut BigKernel) -> Self {
        let game_id = script_path
            .rsplit('/')
            .next()
            .unwrap_or("bgame")
            .trim_end_matches(".bgame")
            .to_string();

        let mut state = Self {
            script_path,
            game_id,
            lua: None,
            draw_cmds: Rc::new(RefCell::new(Vec::new())),
            actions: Rc::new(RefCell::new(Vec::new())),
            keys: Rc::new(RefCell::new(InputSnapshot::default())),
            score: 0,
            level: 1,
            paused: false,
            crash_error: None,
            started_emitted: false,
        };
        state.reload_from_vfs(kernel);
        state
    }

    fn reload_from_vfs(&mut self, kernel: &mut BigKernel) {
        self.crash_error = None;
        self.lua = None;
        self.draw_cmds.borrow_mut().clear();
        self.actions.borrow_mut().clear();
        self.score = 0;
        self.level = 1;
        self.paused = false;

        let source = match kernel.read_vfs_file(&self.script_path) {
            Ok(s) => s,
            Err(err) => {
                self.crash_error = Some(format!("Erro ao ler '{}' no VFS:\n{err}", self.script_path));
                return;
            }
        };

        if let Err(err) = self.load_lua_source(&source) {
            self.crash_error = Some(err);
        }
    }

    fn load_lua_source(&mut self, source: &str) -> Result<(), String> {
        let lua = create_sandboxed_lua()?;
        let game_tbl = lua
            .create_table()
            .map_err(|e| format!("Erro criando tabela game: {e}"))?;

        // game.clear(cor_hex)
        {
            let cmds = Rc::clone(&self.draw_cmds);
            let f = lua
                .create_function(move |_, hex: String| {
                    cmds.borrow_mut().push(DrawCmd::Clear(parse_hex_color(&hex)));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("clear", f).map_err(|e| e.to_string())?;
        }

        // game.draw_rect(x, y, w, h, cor_hex)
        {
            let cmds = Rc::clone(&self.draw_cmds);
            let f = lua
                .create_function(move |_, (x, y, w, h, hex): (f32, f32, f32, f32, String)| {
                    cmds.borrow_mut().push(DrawCmd::Rect {
                        x,
                        y,
                        w,
                        h,
                        color: parse_hex_color(&hex),
                    });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("draw_rect", f).map_err(|e| e.to_string())?;
        }

        // game.draw_circle(x, y, r, cor_hex)
        {
            let cmds = Rc::clone(&self.draw_cmds);
            let f = lua
                .create_function(move |_, (x, y, r, hex): (f32, f32, f32, String)| {
                    cmds.borrow_mut().push(DrawCmd::Circle {
                        x,
                        y,
                        r,
                        color: parse_hex_color(&hex),
                    });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("draw_circle", f).map_err(|e| e.to_string())?;
        }

        // game.draw_text(x, y, texto, cor_hex)
        {
            let cmds = Rc::clone(&self.draw_cmds);
            let f = lua
                .create_function(move |_, (x, y, text, hex): (f32, f32, String, String)| {
                    cmds.borrow_mut().push(DrawCmd::Text {
                        x,
                        y,
                        text,
                        color: parse_hex_color(&hex),
                    });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("draw_text", f).map_err(|e| e.to_string())?;
        }

        // game.is_key_down("Left" | "Right" | "Up" | "Down" | "Space" | "Z")
        {
            let keys = Rc::clone(&self.keys);
            let f = lua
                .create_function(move |_, key_name: String| Ok(keys.borrow().is_down(&key_name)))
                .map_err(|e| e.to_string())?;
            game_tbl.set("is_key_down", f).map_err(|e| e.to_string())?;
        }

        // game.set_score(pts)
        {
            let acts = Rc::clone(&self.actions);
            let f = lua
                .create_function(move |_, pts: u32| {
                    acts.borrow_mut().push(ArcadeAction::SetScore(pts));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("set_score", f).map_err(|e| e.to_string())?;
        }

        // game.set_level(fase)
        {
            let acts = Rc::clone(&self.actions);
            let f = lua
                .create_function(move |_, lv: u32| {
                    acts.borrow_mut().push(ArcadeAction::SetLevel(lv));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("set_level", f).map_err(|e| e.to_string())?;
        }

        // game.trigger_milestone(milestone_id, valor)
        {
            let acts = Rc::clone(&self.actions);
            let f = lua
                .create_function(move |_, (milestone_id, value): (String, u32)| {
                    acts.borrow_mut().push(ArcadeAction::TriggerMilestone {
                        milestone_id,
                        value,
                    });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl
                .set("trigger_milestone", f)
                .map_err(|e| e.to_string())?;
        }

        // game.big_comment(texto)
        {
            let acts = Rc::clone(&self.actions);
            let f = lua
                .create_function(move |_, text: String| {
                    acts.borrow_mut().push(ArcadeAction::BigComment(text));
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("big_comment", f).map_err(|e| e.to_string())?;
        }

        // game.drop_reward(filename, content) — grava apenas em /home/usuario/downloads/
        {
            let acts = Rc::clone(&self.actions);
            let f = lua
                .create_function(move |_, (filename, content): (String, String)| {
                    acts.borrow_mut()
                        .push(ArcadeAction::DropReward { filename, content });
                    Ok(())
                })
                .map_err(|e| e.to_string())?;
            game_tbl.set("drop_reward", f).map_err(|e| e.to_string())?;
        }

        lua.globals()
            .set("game", game_tbl)
            .map_err(|e| e.to_string())?;

        lua.load(source)
            .set_name(&self.script_path)
            .exec()
            .map_err(|e| format!("Erro de sintaxe/carga Lua:\n{e}"))?;

        if let Ok(init_fn) = lua.globals().get::<Function>("on_init") {
            init_fn
                .call::<()>(())
                .map_err(|e| format!("Erro em on_init():\n{e}"))?;
        }

        self.lua = Some(lua);
        Ok(())
    }

    fn step_frame(&mut self, dt: f32) {
        let Some(lua) = &self.lua else {
            return;
        };

        if !self.paused {
            if let Ok(update_fn) = lua.globals().get::<Function>("on_update") {
                if let Err(err) = update_fn.call::<()>(dt) {
                    self.crash_error = Some(format!("Erro em on_update(dt):\n{err}"));
                    self.lua = None;
                    return;
                }
            }
        }

        self.draw_cmds.borrow_mut().clear();
        if let Ok(draw_fn) = lua.globals().get::<Function>("on_draw") {
            if let Err(err) = draw_fn.call::<()>(()) {
                self.crash_error = Some(format!("Erro em on_draw():\n{err}"));
                self.lua = None;
            }
        }
    }

    fn flush_actions(&mut self, kernel: &mut BigKernel) {
        let drained: Vec<ArcadeAction> = self.actions.borrow_mut().drain(..).collect();
        for act in drained {
            match act {
                ArcadeAction::SetScore(pts) => {
                    self.score = pts;
                    kernel.record_game_score(&self.game_id, self.score, self.level);
                }
                ArcadeAction::SetLevel(lv) => {
                    self.level = lv;
                    kernel.record_game_score(&self.game_id, self.score, self.level);
                }
                ArcadeAction::TriggerMilestone {
                    milestone_id,
                    value,
                } => {
                    kernel.record_game_milestone(&self.game_id, &milestone_id, value);
                }
                ArcadeAction::BigComment(text) => {
                    kernel.emit(KernelEvent::BigCommentRequested { text });
                }
                ArcadeAction::DropReward { filename, content } => {
                    let clean_name = filename.rsplit('/').next().unwrap_or("recompensa.txt");
                    let dest = format!("{DOWNLOADS_VFS_DIR}/{clean_name}");
                    let _ = kernel.write_vfs_file(&dest, &content);
                }
            }
        }
    }

    pub fn show(&mut self, ui: &mut Ui, is_focused: bool, kernel: &mut BigKernel) {
        if !self.started_emitted {
            self.started_emitted = true;
            kernel.emit(KernelEvent::GameStarted {
                game_id: self.game_id.clone(),
            });
        }

        // Captura snapshot de teclado quando a janela está focada
        {
            let mut k = self.keys.borrow_mut();
            if is_focused {
                ui.input(|i| {
                    k.left = i.key_down(Key::ArrowLeft) || i.key_down(Key::A);
                    k.right = i.key_down(Key::ArrowRight) || i.key_down(Key::D);
                    k.up = i.key_down(Key::ArrowUp) || i.key_down(Key::W);
                    k.down = i.key_down(Key::ArrowDown) || i.key_down(Key::S);
                    k.space = i.key_down(Key::Space);
                    k.z = i.key_down(Key::Z);
                });
            } else {
                *k = InputSnapshot::default();
            }
        }

        let app = active_appearance(ui.ctx());
        let title_active = SystemAppearance::color(app.title_active);
        let text_muted = SystemAppearance::color(app.text_muted);

        // Barra superior do BigArcade
        ui.horizontal(|ui| {
            if retro_button(
                ui,
                if self.paused { "Retomar" } else { "Pausar" },
                Vec2::new(72.0, 22.0),
                self.paused,
            )
            .clicked()
            {
                self.paused = !self.paused;
            }
            if retro_button(ui, "Recarregar", Vec2::new(88.0, 22.0), false).clicked() {
                self.reload_from_vfs(kernel);
            }
            ui.label(
                RichText::new(format!(
                    "Fase {} | Pts: {}",
                    self.level, self.score
                ))
                .monospace()
                .strong()
                .color(title_active),
            );
        });

        ui.add_space(4.0);

        let avail = ui.available_size();
        let canvas_h = (avail.y - 22.0).max(180.0);
        let (frame_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, canvas_h), Sense::hover());
        draw_bevel_rect(
            ui.painter(),
            frame_rect,
            Color32::from_rgb(8, 12, 22),
            false,
            true,
        );
        let inner = frame_rect.shrink(4.0);

        // Se houver erro de script, exibe Tela Azul Retrô amigável isolada na janela!
        if let Some(err) = self.crash_error.clone() {
            let painter = ui.painter_at(inner);
            painter.rect_filled(inner, CornerRadius::ZERO, Color32::from_rgb(0, 0, 170));
            painter.text(
                Pos2::new(inner.left() + 12.0, inner.top() + 14.0),
                Align2::LEFT_TOP,
                "*** BIGARCADE EXCEPTION // LUA SCRIPT ERROR ***",
                FontId::new(13.0, FontFamily::Monospace),
                Color32::WHITE,
            );
            let err_rect = Rect::from_min_max(
                Pos2::new(inner.left() + 12.0, inner.top() + 42.0),
                Pos2::new(inner.right() - 12.0, inner.bottom() - 28.0),
            );
            let mut err_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(err_rect)
                    .layout(egui::Layout::top_down(egui::Align::LEFT)),
            );
            err_ui.set_clip_rect(err_rect);
            err_ui.label(
                RichText::new(err)
                    .monospace()
                    .size(11.5)
                    .color(Color32::from_rgb(236, 240, 255)),
            );
            painter.text(
                Pos2::new(inner.left() + 12.0, inner.bottom() - 14.0),
                Align2::LEFT_BOTTOM,
                "O BigOS continua seguro. Corrija o .bgame e clique em [Recarregar].",
                FontId::new(11.0, FontFamily::Monospace),
                Color32::from_rgb(255, 255, 110),
            );
            return;
        }

        // Executa on_update(dt) e on_draw()
        let dt = ui.input(|i| i.stable_dt.clamp(0.001, 0.05));
        self.step_frame(dt);
        self.flush_actions(kernel);

        if is_focused && !self.paused && self.crash_error.is_none() {
            ui.ctx().request_repaint();
        }

        // Renderiza comandos 2D escalando do espaço lógico 480x320 para `inner`
        let sx = inner.width() / CANVAS_W;
        let sy = inner.height() / CANVAS_H;
        let painter = ui.painter_at(inner);

        for cmd in self.draw_cmds.borrow().iter() {
            match cmd {
                DrawCmd::Clear(col) => {
                    painter.rect_filled(inner, CornerRadius::ZERO, *col);
                }
                DrawCmd::Rect { x, y, w, h, color } => {
                    let r = Rect::from_min_size(
                        Pos2::new(inner.left() + x * sx, inner.top() + y * sy),
                        Vec2::new(w * sx, h * sy),
                    );
                    painter.rect_filled(r, CornerRadius::ZERO, *color);
                }
                DrawCmd::Circle { x, y, r, color } => {
                    let center = Pos2::new(inner.left() + x * sx, inner.top() + y * sy);
                    let radius = r * sx.min(sy);
                    painter.circle_filled(center, radius, *color);
                }
                DrawCmd::Text { x, y, text, color } => {
                    painter.text(
                        Pos2::new(inner.left() + x * sx, inner.top() + y * sy),
                        Align2::LEFT_TOP,
                        text,
                        FontId::new(12.0 * sx.min(sy).clamp(0.8, 1.3), FontFamily::Monospace),
                        *color,
                    );
                }
            }
        }

        ui.add_space(3.0);
        ui.label(
            RichText::new(format!("Script: {} | BigArcade Lua 5.4", self.script_path))
                .small()
                .color(text_muted),
        );
    }
}

fn parse_hex_color(hex: &str) -> Color32 {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() == 6 {
        if let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        ) {
            return Color32::from_rgb(r, g, b);
        }
    }
    Color32::WHITE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firewall_breaker_lua_runs_cleanly_in_arcade_runtime() {
        let mut kernel = BigKernel::new();
        kernel
            .write_vfs_file(
                "/home/usuario/downloads/firewall_breaker.bgame",
                FIREWALL_BREAKER_LUA,
            )
            .unwrap();

        let mut arcade = BigArcadeState::open(
            "/home/usuario/downloads/firewall_breaker.bgame".to_string(),
            &mut kernel,
        );
        assert!(arcade.crash_error.is_none());

        arcade.step_frame(0.016);
        assert!(arcade.crash_error.is_none());
        assert!(!arcade.draw_cmds.borrow().is_empty());
    }

    #[test]
    fn broken_bgame_triggers_isolated_bsod_without_panic() {
        let mut kernel = BigKernel::new();
        kernel
            .write_vfs_file(
                "/home/usuario/downloads/quebrado.bgame",
                "function on_init( erro de sintaxe !!!",
            )
            .unwrap();

        let arcade = BigArcadeState::open(
            "/home/usuario/downloads/quebrado.bgame".to_string(),
            &mut kernel,
        );
        assert!(arcade.crash_error.is_some());
    }
}
