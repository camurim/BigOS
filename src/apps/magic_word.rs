use std::io::Cursor;
use std::time::Duration;

use egui::{
    Align2, Color32, ColorImage, CornerRadius, FontFamily, FontId, Key, Pos2, Rect, RichText,
    Sense, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, Vec2,
};
use rodio::{Decoder, OutputStream, Sink, Source};

use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, retro_button};

const FRAME_01_PNG: &[u8] = include_bytes!("../../assets/magicword/frame_01.png");
const FRAME_02_PNG: &[u8] = include_bytes!("../../assets/magicword/frame_02.png");
const FRAME_03_PNG: &[u8] = include_bytes!("../../assets/magicword/frame_03.png");
const APPROVED_PNG: &[u8] = include_bytes!("../../assets/magicword/approved.png");
const MAGIC_WORD_WAV: &[u8] = include_bytes!("../../assets/magicword/magic_word.wav");

const PING_PONG_SEQ: [usize; 4] = [0, 1, 2, 1];
const KONAMI_SEQ: [Key; 10] = [
    Key::ArrowUp,
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::B,
    Key::A,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MagicPhase {
    Terminal,
    PendingLock { remaining: u32 }, // em milissegundos para ser Copy/Eq
    Locked,
    Approved,
}

struct MagicTextures {
    frames: [TextureHandle; 3],
    approved: TextureHandle,
}

struct MagicAudio {
    _stream: OutputStream,
    sink: Sink,
}

impl MagicAudio {
    fn try_start() -> Option<Self> {
        let (stream, handle) = OutputStream::try_default().ok()?;
        let sink = Sink::try_new(&handle).ok()?;
        let source = Decoder::new_wav(Cursor::new(MAGIC_WORD_WAV))
            .ok()?
            .convert_samples::<f32>()
            .repeat_infinite();
        sink.set_volume(0.65);
        sink.append(source);
        sink.play();
        Some(Self {
            _stream: stream,
            sink,
        })
    }
}

/// Estado do aplicativo/vírus falso **MagicWord (Jurassic Park 1993)** integrado ao BigOS.
pub struct MagicWordState {
    phase: MagicPhase,
    terminal_lines: Vec<(String, Color32)>,
    terminal_input: String,
    failed_attempts: u32,
    textures: Option<MagicTextures>,
    audio: Option<MagicAudio>,
    anim_timer: f32,
    anim_step: usize,
    shake_timer: f32,
    extra_fake_windows: u32,
    seen_close_attempts: u32,
    // Easter eggs
    typed_secret_buffer: String,
    konami_progress: usize,
    disco_mode: bool,
    busted_mode: bool,
    deal_with_it: bool,
    glasses_progress: f32,
    show_mute_btn: bool,
    muted: bool,
    approved_timer: f32,
    initialized: bool,
}

impl Default for MagicWordState {
    fn default() -> Self {
        Self {
            phase: MagicPhase::Terminal,
            terminal_lines: vec![
                (
                    "Jurassic Park, System Security Interface".to_string(),
                    Color32::from_rgb(190, 218, 232),
                ),
                (
                    "Version 4.0.5, Alpha E".to_string(),
                    Color32::from_rgb(160, 195, 215),
                ),
                (
                    "Ready...".to_string(),
                    Color32::from_rgb(180, 235, 195),
                ),
            ],
            terminal_input: String::new(),
            failed_attempts: 0,
            textures: None,
            audio: None,
            anim_timer: 0.0,
            anim_step: 0,
            shake_timer: 0.0,
            extra_fake_windows: 0,
            seen_close_attempts: 0,
            typed_secret_buffer: String::new(),
            konami_progress: 0,
            disco_mode: false,
            busted_mode: false,
            deal_with_it: false,
            glasses_progress: 0.0,
            show_mute_btn: false,
            muted: false,
            approved_timer: 0.0,
            initialized: false,
        }
    }
}

impl MagicWordState {
    fn ensure_textures(&mut self, ctx: &egui::Context) {
        if self.textures.is_some() {
            return;
        }
        let load = |name: &str, bytes: &[u8]| -> Option<TextureHandle> {
            let img = image::load_from_memory(bytes).ok()?.to_rgba8();
            let size = [img.width() as usize, img.height() as usize];
            let color_img = ColorImage::from_rgba_unmultiplied(size, img.as_raw());
            Some(ctx.load_texture(name, color_img, TextureOptions::NEAREST))
        };

        if let (Some(f1), Some(f2), Some(f3), Some(app)) = (
            load("magicword_f1", FRAME_01_PNG),
            load("magicword_f2", FRAME_02_PNG),
            load("magicword_f3", FRAME_03_PNG),
            load("magicword_approved", APPROVED_PNG),
        ) {
            self.textures = Some(MagicTextures {
                frames: [f1, f2, f3],
                approved: app,
            });
        }
    }

    fn enter_locked_phase(&mut self, kernel: &mut BigKernel, reason: &str) {
        self.phase = MagicPhase::Locked;
        self.anim_timer = 0.0;
        self.anim_step = 0;
        kernel.activate_magic_word_lock(reason);
        if self.audio.is_none() {
            self.audio = MagicAudio::try_start();
        }
        self.sync_audio_state();
    }

    fn sync_audio_state(&self) {
        if let Some(audio) = &self.audio {
            audio.sink.set_speed(if self.disco_mode { 1.45 } else { 1.0 });
            if self.busted_mode || self.muted || self.phase != MagicPhase::Locked {
                audio.sink.pause();
            } else {
                audio.sink.play();
            }
        }
    }

    fn trigger_close_prank(&mut self) {
        self.shake_timer = 0.42;
        self.extra_fake_windows = (self.extra_fake_windows + 1).min(3);
    }

    pub fn show(&mut self, ui: &mut Ui, is_focused: bool, kernel: &mut BigKernel) {
        self.ensure_textures(ui.ctx());

        if !self.initialized {
            self.initialized = true;
            if kernel.magic_word_pending_immediate {
                kernel.magic_word_pending_immediate = false;
                self.enter_locked_phase(kernel, "script_lua");
            }
        }

        let dt = ui.input(|i| i.stable_dt.clamp(0.01, 0.1));

        // 1. Atalhos globais/easter eggs (quando a janela está focada ou em modo trava)
        if is_focused || self.phase == MagicPhase::Locked {
            self.handle_shortcuts_and_eggs(ui, kernel);
        }

        // Detecta tentativas de fechar pelo botão X da barra de título do BigOS
        if kernel.magic_word_close_attempts > self.seen_close_attempts {
            self.seen_close_attempts = kernel.magic_word_close_attempts;
            if self.phase == MagicPhase::Locked && !self.busted_mode {
                self.trigger_close_prank();
            }
        }

        // 2. Modo Busted (F12): Planilha Financeira Corporativa instantânea!
        if self.busted_mode {
            self.show_busted_spreadsheet(ui);
            return;
        }

        // 3. Atualização de timers e animações
        match self.phase {
            MagicPhase::Terminal => {
                ui.ctx().request_repaint_after(Duration::from_millis(350));
            }
            MagicPhase::PendingLock { remaining } => {
                ui.ctx().request_repaint_after(Duration::from_millis(32));
                let step_ms = (dt * 1000.0) as u32;
                if step_ms >= remaining {
                    self.enter_locked_phase(kernel, "terminal_3_falhas");
                } else {
                    self.phase = MagicPhase::PendingLock {
                        remaining: remaining - step_ms,
                    };
                }
            }
            MagicPhase::Locked => {
                ui.ctx().request_repaint_after(Duration::from_millis(32));
                let frame_dur = if self.disco_mode { 0.085 } else { 0.140 };
                self.anim_timer += dt;
                if self.anim_timer >= frame_dur {
                    self.anim_timer -= frame_dur;
                    self.anim_step = (self.anim_step + 1) % PING_PONG_SEQ.len();
                }
                if self.shake_timer > 0.0 {
                    self.shake_timer = (self.shake_timer - dt).max(0.0);
                }
                if self.deal_with_it && self.glasses_progress < 1.0 {
                    self.glasses_progress = (self.glasses_progress + dt * 2.8).min(1.0);
                }
            }
            MagicPhase::Approved => {
                ui.ctx().request_repaint_after(Duration::from_millis(50));
                self.approved_timer += dt;
                if self.approved_timer >= 2.6 {
                    self.audio = None;
                    kernel.dispatch(SystemCommand::DismissMagicWord {
                        method: "magic_word".to_string(),
                    });
                }
            }
        }

        // 4. Renderização principal (Terminal IRIX ao fundo + janelas animadas por cima)
        let full_rect = ui.available_rect_before_wrap();
        let (canvas_rect, _) = ui.allocate_exact_size(
            Vec2::new(full_rect.width().max(420.0), full_rect.height().max(320.0)),
            Sense::hover(),
        );

        let bg_color = if self.phase == MagicPhase::Locked && self.disco_mode {
            let t = (ui.ctx().input(|i| i.time) * 6.0) as usize;
            let palette = [
                Color32::from_rgb(130, 18, 120),
                Color32::from_rgb(18, 118, 138),
                Color32::from_rgb(148, 92, 16),
                Color32::from_rgb(24, 134, 58),
            ];
            palette[t % palette.len()]
        } else {
            Color32::from_rgb(26, 36, 48)
        };

        let painter = ui.painter_at(canvas_rect);
        painter.rect_filled(canvas_rect, CornerRadius::ZERO, bg_color);

        // Scanlines CRT sutis
        let scan_col = Color32::from_rgba_unmultiplied(0, 0, 0, 42);
        let mut sy = canvas_rect.top();
        while sy < canvas_rect.bottom() {
            painter.line_segment(
                [Pos2::new(canvas_rect.left(), sy), Pos2::new(canvas_rect.right(), sy)],
                Stroke::new(1.0_f32, scan_col),
            );
            sy += 4.0;
        }

        // Texto do Terminal IRIX / NeXTSTEP
        self.render_irix_terminal(ui, canvas_rect);

        // Fase 2 (Locked): Janela(s) animada(s) do Dennis Nedry sobre o terminal
        if self.phase == MagicPhase::Locked {
            let shake_offset = if self.shake_timer > 0.0 {
                let s = (self.shake_timer * 75.0).sin() * 9.0;
                Vec2::new(s, (self.shake_timer * 55.0).cos() * 5.0)
            } else {
                Vec2::ZERO
            };

            // Clones falsos em cascata atrás da janela principal (até 3)
            for clone_idx in 0..self.extra_fake_windows {
                let shift = Vec2::new(
                    -48.0 + clone_idx as f32 * 38.0,
                    -32.0 + clone_idx as f32 * 24.0,
                );
                let clone_rect = Rect::from_center_size(
                    canvas_rect.center() + shift + shake_offset * 0.5,
                    Vec2::new(268.0, 268.0),
                );
                self.draw_nedry_popup(ui, clone_rect, false, kernel);
            }

            // Janela principal animada
            let main_popup = Rect::from_center_size(
                canvas_rect.center() + shake_offset,
                Vec2::new(286.0, 286.0),
            );
            self.draw_nedry_popup(ui, main_popup, true, kernel);

            // Botão discreto de Mute (revelado com Ctrl+M)
            if self.show_mute_btn {
                let mute_rect = Rect::from_min_size(
                    Pos2::new(canvas_rect.right() - 82.0, canvas_rect.bottom() - 28.0),
                    Vec2::new(74.0, 22.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(mute_rect), |ui| {
                    let lbl = if self.muted { "SOM: OFF" } else { "SOM: ON" };
                    if retro_button(ui, lbl, Vec2::new(74.0, 22.0), self.muted).clicked() {
                        self.muted = !self.muted;
                        self.sync_audio_state();
                    }
                });
            }
        }

        // Fase 3 (Approved): Sprite com joinha!
        if self.phase == MagicPhase::Approved {
            let ok_rect = Rect::from_center_size(canvas_rect.center(), Vec2::new(280.0, 276.0));
            draw_bevel_rect(
                ui.painter(),
                ok_rect,
                Color32::from_rgb(198, 206, 212),
                true,
                true,
            );
            let hdr = Rect::from_min_size(
                Pos2::new(ok_rect.left() + 3.0, ok_rect.top() + 3.0),
                Vec2::new(ok_rect.width() - 6.0, 22.0),
            );
            draw_bevel_rect(
                ui.painter(),
                hdr,
                Color32::from_rgb(24, 134, 62),
                true,
                false,
            );
            ui.painter().text(
                hdr.center(),
                Align2::CENTER_CENTER,
                "ACESSO CONCEDIDO!",
                FontId::new(11.5, FontFamily::Monospace),
                Color32::WHITE,
            );

            if let Some(tex) = self.textures.as_ref().map(|t| &t.approved) {
                let img_rect = Rect::from_center_size(
                    Pos2::new(ok_rect.center().x, ok_rect.center().y - 4.0),
                    Vec2::new(186.0, 186.0),
                );
                ui.painter().image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            ui.painter().text(
                Pos2::new(ok_rect.center().x, ok_rect.bottom() - 18.0),
                Align2::CENTER_CENTER,
                "Educacao abre portas! Encerrando...",
                FontId::new(10.5, FontFamily::Monospace),
                Color32::from_rgb(20, 90, 35),
            );
        }
    }

    fn render_irix_terminal(&mut self, ui: &mut Ui, canvas_rect: Rect) {
        let inner = canvas_rect.shrink(12.0);
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(inner), |ui| {
            for (line, color) in &self.terminal_lines {
                ui.label(
                    RichText::new(line)
                        .monospace()
                        .size(13.0)
                        .color(*color),
                );
            }

            if self.phase == MagicPhase::Terminal {
                ui.add_space(4.0);
                let submitted = ui
                    .horizontal(|ui| {
                        ui.label(
                            RichText::new(">")
                                .monospace()
                                .strong()
                                .size(13.5)
                                .color(Color32::from_rgb(180, 235, 195)),
                        );
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut self.terminal_input)
                                .font(FontId::new(13.0, FontFamily::Monospace))
                                .text_color(Color32::from_rgb(220, 245, 225))
                                .frame(false)
                                .desired_width(inner.width() - 28.0),
                        );
                        resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                    })
                    .inner;

                if submitted {
                    let cmd = self.terminal_input.trim().to_string();
                    self.terminal_input.clear();
                    self.terminal_lines.push((
                        format!("> {cmd}"),
                        Color32::from_rgb(220, 240, 225),
                    ));

                    let lower = cmd.to_lowercase();
                    if lower.contains("por favor") || lower.contains("please") {
                        self.phase = MagicPhase::Approved;
                        self.approved_timer = 0.0;
                    } else {
                        self.failed_attempts += 1;
                        if self.failed_attempts >= 3
                            || lower.contains("access main security grid")
                        {
                            self.terminal_lines.push((
                                "access: PERMISSION DENIED....and....".to_string(),
                                Color32::from_rgb(255, 78, 72),
                            ));
                            self.phase = MagicPhase::PendingLock { remaining: 1000 };
                        } else {
                            self.terminal_lines.push((
                                "access: PERMISSION DENIED.".to_string(),
                                Color32::from_rgb(255, 78, 72),
                            ));
                        }
                    }
                }
            }
        });
    }

    fn draw_nedry_popup(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        interactive: bool,
        kernel: &mut BigKernel,
    ) {
        draw_bevel_rect(
            ui.painter(),
            rect,
            Color32::from_rgb(192, 198, 204),
            true,
            true,
        );

        let title_rect = Rect::from_min_size(
            Pos2::new(rect.left() + 3.0, rect.top() + 3.0),
            Vec2::new(rect.width() - 6.0, 22.0),
        );
        draw_bevel_rect(
            ui.painter(),
            title_rect,
            Color32::from_rgb(24, 52, 118),
            true,
            false,
        );
        ui.painter().text(
            Pos2::new(title_rect.left() + 8.0, title_rect.center().y),
            Align2::LEFT_CENTER,
            "the_magic_word.exe",
            FontId::new(11.0, FontFamily::Monospace),
            Color32::WHITE,
        );

        // Botão X falso na barra interna (clicar nele treme e multiplica!)
        let x_rect = Rect::from_min_size(
            Pos2::new(title_rect.right() - 19.0, title_rect.top() + 3.0),
            Vec2::new(16.0, 16.0),
        );
        draw_bevel_rect(
            ui.painter(),
            x_rect,
            Color32::from_rgb(198, 202, 206),
            true,
            true,
        );
        ui.painter().text(
            x_rect.center(),
            Align2::CENTER_CENTER,
            "X",
            FontId::new(10.0, FontFamily::Monospace),
            Color32::BLACK,
        );
        if interactive
            && ui
                .interact(x_rect, ui.id().with("magic_fake_x"), Sense::click())
                .clicked()
        {
            self.trigger_close_prank();
            kernel.magic_word_close_attempts = kernel.magic_word_close_attempts.saturating_add(1);
            self.seen_close_attempts = kernel.magic_word_close_attempts;
            kernel.emit(KernelEvent::MagicWordCloseBlocked {
                attempt: kernel.magic_word_close_attempts,
            });
        }

        // Quadro interno com sprite ping-pong
        let img_area = Rect::from_min_max(
            Pos2::new(rect.left() + 12.0, title_rect.bottom() + 8.0),
            Pos2::new(rect.right() - 12.0, rect.bottom() - 34.0),
        );
        let sprite_bg = if self.disco_mode {
            Color32::from_rgb(36, 12, 54)
        } else {
            Color32::from_rgb(226, 232, 238)
        };
        draw_bevel_rect(ui.painter(), img_area, sprite_bg, false, true);

        let frame_idx = PING_PONG_SEQ[self.anim_step];
        if let Some(tex) = self.textures.as_ref().map(|t| &t.frames[frame_idx]) {
            let sprite_rect = img_area.shrink(6.0);
            ui.painter().image(
                tex.id(),
                sprite_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );

            // Hitbox invisível no nariz/óculos -> Deal With It!
            if interactive {
                let nose_rect = Rect::from_center_size(
                    Pos2::new(
                        sprite_rect.center().x,
                        sprite_rect.top() + sprite_rect.height() * 0.34,
                    ),
                    Vec2::new(72.0, 40.0),
                );
                if ui
                    .interact(nose_rect, ui.id().with("magic_nose_egg"), Sense::click())
                    .clicked()
                {
                    self.deal_with_it = !self.deal_with_it;
                    self.glasses_progress = 0.0;
                    kernel.emit(KernelEvent::MagicWordEasterEgg {
                        kind: "deal_with_it".to_string(),
                    });
                }

                if self.deal_with_it {
                    let target_y = sprite_rect.top() + sprite_rect.height() * 0.30;
                    let start_y = sprite_rect.top() - 10.0;
                    let gy = start_y + (target_y - start_y) * self.glasses_progress;
                    let cx = sprite_rect.center().x;
                    // Óculos escuros pixelados retrô
                    let left_lens = Rect::from_min_size(Pos2::new(cx - 32.0, gy), Vec2::new(26.0, 12.0));
                    let right_lens = Rect::from_min_size(Pos2::new(cx + 6.0, gy), Vec2::new(26.0, 12.0));
                    let bridge = Rect::from_min_size(Pos2::new(cx - 6.0, gy + 3.0), Vec2::new(12.0, 4.0));
                    ui.painter().rect_filled(left_lens, CornerRadius::ZERO, Color32::BLACK);
                    ui.painter().rect_filled(right_lens, CornerRadius::ZERO, Color32::BLACK);
                    ui.painter().rect_filled(bridge, CornerRadius::ZERO, Color32::BLACK);
                    // Reflexo branco pixelado
                    ui.painter().rect_filled(
                        Rect::from_min_size(Pos2::new(cx - 28.0, gy + 2.0), Vec2::new(6.0, 3.0)),
                        CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                    ui.painter().rect_filled(
                        Rect::from_min_size(Pos2::new(cx + 10.0, gy + 2.0), Vec2::new(6.0, 3.0)),
                        CornerRadius::ZERO,
                        Color32::WHITE,
                    );
                }
            }
        }

        // Legenda clássica na base
        ui.painter().text(
            Pos2::new(rect.center().x, rect.bottom() - 17.0),
            Align2::CENTER_CENTER,
            "AH AH AH! YOU DIDN'T SAY THE MAGIC WORD!",
            FontId::new(10.0, FontFamily::Monospace),
            Color32::from_rgb(168, 18, 18),
        );
    }

    fn handle_shortcuts_and_eggs(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        let mut trigger_panic = false;
        let mut toggle_busted = false;
        let mut toggle_mute_btn = false;
        let mut toggle_mute = false;
        let mut pressed_esc = false;
        let mut typed_chars = String::new();
        let mut konami_keys = Vec::new();

        ui.input(|i| {
            // Ctrl + Shift + Q (Panic Button)
            if i.modifiers.ctrl && i.modifiers.shift && i.key_pressed(Key::Q) {
                trigger_panic = true;
            }
            // F12 (Modo Busted / Planilha)
            if i.key_pressed(Key::F12) {
                toggle_busted = true;
            }
            // Ctrl + M (revela/oculta botão Mute)
            if i.modifiers.ctrl && i.key_pressed(Key::M) {
                toggle_mute_btn = true;
            } else if self.show_mute_btn && self.phase == MagicPhase::Locked && i.key_pressed(Key::M)
            {
                toggle_mute = true;
            }
            if i.key_pressed(Key::Escape) && self.phase == MagicPhase::Locked && !self.busted_mode {
                pressed_esc = true;
            }

            // Captura texto digitado para "por favor" / "please" na fase Locked
            if self.phase == MagicPhase::Locked && !self.busted_mode {
                for ev in &i.events {
                    if let egui::Event::Text(t) = ev {
                        typed_chars.push_str(t);
                    }
                }
            }

            // Konami code
            for key in [
                Key::ArrowUp,
                Key::ArrowDown,
                Key::ArrowLeft,
                Key::ArrowRight,
                Key::B,
                Key::A,
            ] {
                if i.key_pressed(key) {
                    konami_keys.push(key);
                }
            }
        });

        if trigger_panic {
            self.audio = None;
            kernel.dispatch(SystemCommand::DismissMagicWord {
                method: "panic_button".to_string(),
            });
            return;
        }

        if toggle_busted {
            self.busted_mode = !self.busted_mode;
            self.sync_audio_state();
            if self.busted_mode {
                kernel.emit(KernelEvent::MagicWordEasterEgg {
                    kind: "busted_f12".to_string(),
                });
            }
        }

        if toggle_mute_btn {
            self.show_mute_btn = !self.show_mute_btn;
        }
        if toggle_mute {
            self.muted = !self.muted;
            self.sync_audio_state();
        }

        if pressed_esc {
            self.trigger_close_prank();
            kernel.magic_word_close_attempts = kernel.magic_word_close_attempts.saturating_add(1);
            self.seen_close_attempts = kernel.magic_word_close_attempts;
            kernel.emit(KernelEvent::MagicWordCloseBlocked {
                attempt: kernel.magic_word_close_attempts,
            });
        }

        if !typed_chars.is_empty() {
            self.typed_secret_buffer.push_str(&typed_chars.to_lowercase());
            if self.typed_secret_buffer.len() > 32 {
                let keep = self.typed_secret_buffer.len() - 32;
                self.typed_secret_buffer.drain(..keep);
            }
            if self.typed_secret_buffer.contains("por favor")
                || self.typed_secret_buffer.contains("please")
            {
                self.typed_secret_buffer.clear();
                self.phase = MagicPhase::Approved;
                self.approved_timer = 0.0;
                self.sync_audio_state();
            }
        }

        for k in konami_keys {
            if k == KONAMI_SEQ[self.konami_progress] {
                self.konami_progress += 1;
                if self.konami_progress >= KONAMI_SEQ.len() {
                    self.konami_progress = 0;
                    self.disco_mode = !self.disco_mode;
                    self.sync_audio_state();
                    kernel.emit(KernelEvent::MagicWordEasterEgg {
                        kind: "konami_disco".to_string(),
                    });
                }
            } else {
                self.konami_progress = usize::from(k == KONAMI_SEQ[0]);
            }
        }
    }

    fn show_busted_spreadsheet(&self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        let (box_rect, _) = ui.allocate_exact_size(
            Vec2::new(rect.width().max(420.0), rect.height().max(320.0)),
            Sense::hover(),
        );
        ui.painter()
            .rect_filled(box_rect, CornerRadius::ZERO, Color32::WHITE);
        let hdr = Rect::from_min_size(box_rect.min, Vec2::new(box_rect.width(), 26.0));
        ui.painter()
            .rect_filled(hdr, CornerRadius::ZERO, Color32::from_rgb(28, 108, 62));
        ui.painter().text(
            Pos2::new(hdr.left() + 10.0, hdr.center().y),
            Align2::LEFT_CENTER,
            "BigCalc 97 — Q4_Financial_Forecast_2026.xlsx  (Pressione F12 para voltar)",
            FontId::new(11.0, FontFamily::Monospace),
            Color32::WHITE,
        );

        let table_rect = Rect::from_min_max(
            Pos2::new(box_rect.left() + 8.0, hdr.bottom() + 8.0),
            Pos2::new(box_rect.right() - 8.0, box_rect.bottom() - 8.0),
        );
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(table_rect), |ui| {
            let rows = [
                ("Departamento", "Q1 (USD)", "Q2 (USD)", "Q3 (USD)", "Q4 Proj."),
                ("Engenharia BigOS", "142.500", "158.200", "164.900", "189.000"),
                ("Suporte & Cafe", "38.400", "41.100", "44.800", "52.300"),
                ("Modems 14.4k", "19.800", "22.400", "21.900", "24.100"),
                ("Seguranca /sys", "95.000", "98.500", "102.000", "115.000"),
                ("TOTAL LIQUID.", "295.700", "320.200", "333.600", "380.400"),
            ];
            for (r_idx, (c0, c1, c2, c3, c4)) in rows.iter().enumerate() {
                let (r, _) =
                    ui.allocate_exact_size(Vec2::new(table_rect.width(), 24.0), Sense::hover());
                let bg = if r_idx == 0 {
                    Color32::from_rgb(225, 232, 228)
                } else if r_idx == rows.len() - 1 {
                    Color32::from_rgb(235, 245, 238)
                } else {
                    Color32::WHITE
                };
                ui.painter().rect_filled(r, CornerRadius::ZERO, bg);
                ui.painter().rect_stroke(
                    r,
                    CornerRadius::ZERO,
                    Stroke::new(1.0_f32, Color32::from_rgb(195, 200, 198)),
                    StrokeKind::Inside,
                );
                let col_w = r.width() / 5.0;
                for (ci, txt) in [c0, c1, c2, c3, c4].iter().enumerate() {
                    ui.painter().text(
                        Pos2::new(r.left() + ci as f32 * col_w + 6.0, r.center().y),
                        Align2::LEFT_CENTER,
                        *txt,
                        FontId::new(10.5, FontFamily::Monospace),
                        Color32::BLACK,
                    );
                }
            }
        });
    }
}
