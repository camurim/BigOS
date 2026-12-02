use std::time::Duration;

use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Pos2, Rect, RichText, ScrollArea, Sense,
    Ui, Vec2,
};

use crate::kernel::audio::{MUSICS_VFS_DIR, SPECTRUM_BANDS};
use crate::kernel::config::SystemAppearance;
use crate::kernel::events::SystemCommand;
use crate::kernel::mail::DOWNLOADS_VFS_DIR;
use crate::kernel::BigKernel;
use crate::ui::theme::{active_appearance, draw_bevel_rect, retro_button};

/// Estado da janela nativa do **BigAmp 97** (Player de Chiptunes `.bmusic` estilo Winamp).
pub struct MusicPlayerState {
    selected_path: Option<String>,
    peaks: [f32; SPECTRUM_BANDS],
    status_line: String,
    marquee_offset: f32,
}

impl Default for MusicPlayerState {
    fn default() -> Self {
        Self {
            selected_path: Some(format!("{MUSICS_VFS_DIR}/bigode_97.bmusic")),
            peaks: [0.0; SPECTRUM_BANDS],
            status_line: "Pronto. Clique em '>' ou dê duplo clique numa faixa .bmusic.".to_string(),
            marquee_offset: 0.0,
        }
    }
}

impl MusicPlayerState {
    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        let snap = kernel.audio.snapshot();
        if snap.playing {
            ui.ctx().request_repaint_after(Duration::from_millis(50));
            self.marquee_offset = (self.marquee_offset + 1.4) % 1000.0;
        } else {
            ui.ctx().request_repaint_after(Duration::from_millis(450));
        }

        // Atualiza picos com queda suave (clássico do Winamp)
        for i in 0..SPECTRUM_BANDS {
            let level = snap.spectrum[i];
            if level >= self.peaks[i] {
                self.peaks[i] = level;
            } else {
                self.peaks[i] = (self.peaks[i] - 0.045).max(0.0);
            }
        }

        // Descobre arquivos `.bmusic` em `/home/usuario/musicas/` e `/home/usuario/downloads/`
        let playlist = collect_playlist(kernel);
        if self.selected_path.is_none() {
            self.selected_path = snap
                .track_path
                .clone()
                .or_else(|| playlist.first().map(|(p, _)| p.clone()));
        }

        let app = active_appearance(ui.ctx());
        let surface = SystemAppearance::color(app.surface);
        let surface_dark = SystemAppearance::color(app.surface_dark);
        let text_dark = SystemAppearance::color(app.text_dark);

        let full_w = ui.available_width().max(320.0);

        // 1. Painel LCD estilo Winamp (Relógio + Espectro 16 bandas + Letreiro + Badges)
        let (lcd_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, 98.0), Sense::hover());
        draw_bevel_rect(
            ui.painter(),
            lcd_rect,
            Color32::from_rgb(8, 12, 10),
            false,
            true,
        );

        let lcd_inner = lcd_rect.shrink(6.0);
        let left_w = 148.0_f32.min(lcd_inner.width() * 0.42);

        // Relógio digital verde fósforo (MM:SS / MM:SS)
        let mins = (snap.elapsed_secs as u32) / 60;
        let secs = (snap.elapsed_secs as u32) % 60;
        let total_mins = (snap.total_secs as u32) / 60;
        let total_secs = (snap.total_secs as u32) % 60;
        let status_tag = if snap.playing { ">" } else { "[]" };
        ui.painter().text(
            Pos2::new(lcd_inner.left() + 4.0, lcd_inner.top() + 14.0),
            Align2::LEFT_CENTER,
            format!("{status_tag} {:02}:{:02}", mins, secs),
            FontId::new(20.0, FontFamily::Monospace),
            Color32::from_rgb(0, 255, 72),
        );
        ui.painter().text(
            Pos2::new(lcd_inner.left() + left_w, lcd_inner.top() + 16.0),
            Align2::RIGHT_CENTER,
            format!("/{:02}:{:02}", total_mins, total_secs),
            FontId::new(10.0, FontFamily::Monospace),
            Color32::from_rgb(0, 175, 56),
        );

        // Analisador de espectro de 16 barras logo abaixo do relógio
        let spec_rect = Rect::from_min_max(
            Pos2::new(lcd_inner.left() + 2.0, lcd_inner.top() + 34.0),
            Pos2::new(lcd_inner.left() + left_w, lcd_inner.bottom() - 2.0),
        );
        draw_spectrum_analyzer(ui.painter(), spec_rect, &snap.spectrum, &self.peaks);

        // Coluna direita do LCD: letreiro do título + badges técnicos
        let info_left = lcd_inner.left() + left_w + 10.0;
        let info_w = (lcd_inner.right() - info_left).max(100.0);
        let marquee_rect = Rect::from_min_size(
            Pos2::new(info_left, lcd_inner.top() + 2.0),
            Vec2::new(info_w, 22.0),
        );
        ui.painter().rect_filled(
            marquee_rect,
            CornerRadius::ZERO,
            Color32::from_rgb(12, 24, 16),
        );
        let full_title = format!("{} - {}", snap.title, snap.artist);
        let clipped_title = if full_title.chars().count() > 28 {
            let truncated: String = full_title.chars().take(26).collect();
            format!("{truncated}..")
        } else {
            full_title
        };
        ui.painter().text(
            Pos2::new(marquee_rect.left() + 5.0, marquee_rect.center().y),
            Align2::LEFT_CENTER,
            clipped_title,
            FontId::new(11.0, FontFamily::Monospace),
            Color32::from_rgb(64, 255, 110),
        );

        // Badges técnicos (BPM, 44 kHz, canais, 8-BIT)
        let badges_y = marquee_rect.bottom() + 12.0;
        let badges = [
            format!("{:.0} BPM", snap.bpm),
            format!("{} CH", snap.channel_count.max(1)),
            "44 kHz".to_string(),
            "8-BIT".to_string(),
        ];
        let mut bx = info_left;
        for badge in badges {
            let bw = (badge.len() as f32 * 6.5 + 8.0).max(40.0);
            if bx + bw > lcd_inner.right() + 2.0 {
                break;
            }
            let br = Rect::from_min_size(Pos2::new(bx, badges_y), Vec2::new(bw, 18.0));
            ui.painter()
                .rect_filled(br, CornerRadius::ZERO, Color32::from_rgb(16, 36, 22));
            ui.painter().text(
                br.center(),
                Align2::CENTER_CENTER,
                badge,
                FontId::new(9.5, FontFamily::Monospace),
                Color32::from_rgb(140, 255, 160),
            );
            bx += bw + 4.0;
        }

        // Indicador de passo atual e modo de áudio
        let audio_mode = if snap.audio_backend_ok {
            "PCM ATIVO"
        } else {
            "CHIPTUNE READY"
        };
        ui.painter().text(
            Pos2::new(info_left, lcd_inner.bottom() - 10.0),
            Align2::LEFT_CENTER,
            format!(
                "STEP {:02}/{:02}  |  {}",
                snap.current_step + 1,
                snap.total_steps.max(1),
                audio_mode
            ),
            FontId::new(10.0, FontFamily::Monospace),
            Color32::from_rgb(240, 210, 80),
        );

        ui.add_space(6.0);

        // 2. Barra de progresso / Seek clicável
        let progress = if snap.total_steps > 1 {
            snap.current_step as f32 / (snap.total_steps - 1) as f32
        } else {
            0.0
        };
        let (bar_rect, bar_resp) =
            ui.allocate_exact_size(Vec2::new(full_w, 16.0), Sense::click());
        draw_bevel_rect(ui.painter(), bar_rect, surface_dark, false, true);
        let fill_inner = bar_rect.shrink(3.0);
        let knob_x = fill_inner.left() + progress.clamp(0.0, 1.0) * fill_inner.width();
        let filled = Rect::from_min_max(
            fill_inner.min,
            Pos2::new(knob_x, fill_inner.bottom()),
        );
        ui.painter()
            .rect_filled(filled, CornerRadius::ZERO, Color32::from_rgb(24, 152, 64));
        let knob = Rect::from_center_size(
            Pos2::new(knob_x.clamp(fill_inner.left() + 5.0, fill_inner.right() - 5.0), fill_inner.center().y),
            Vec2::new(10.0, 12.0),
        );
        draw_bevel_rect(ui.painter(), knob, surface, true, true);
        if bar_resp.clicked() {
            if let Some(pos) = bar_resp.interact_pointer_pos() {
                let ratio = ((pos.x - fill_inner.left()) / fill_inner.width().max(1.0))
                    .clamp(0.0, 1.0);
                let target_step = (ratio * snap.total_steps.saturating_sub(1) as f32).round() as usize;
                kernel.audio.seek_step(target_step);
            }
        }

        ui.add_space(6.0);

        // 3. Botões de transporte clássicos do Winamp + Volume + Loop
        ui.horizontal(|ui| {
            if retro_button(ui, "|<", Vec2::new(34.0, 24.0), false).clicked() {
                self.play_adjacent(kernel, &playlist, -1);
            }
            if retro_button(ui, ">", Vec2::new(34.0, 24.0), snap.playing).clicked() {
                if snap.track_path.is_some() && !snap.playing {
                    kernel.audio.play_or_resume();
                    self.status_line = format!("Tocando: {}", snap.title);
                } else if let Some(path) = self.selected_path.clone() {
                    self.start_track(kernel, &path);
                }
            }
            if retro_button(ui, "||", Vec2::new(34.0, 24.0), false).clicked() {
                kernel.audio.pause();
                self.status_line = "Pausado.".to_string();
            }
            if retro_button(ui, "[]", Vec2::new(34.0, 24.0), false).clicked() {
                kernel.stop_music();
                self.status_line = "Parado.".to_string();
            }
            if retro_button(ui, ">|", Vec2::new(34.0, 24.0), false).clicked() {
                self.play_adjacent(kernel, &playlist, 1);
            }

            if retro_button(ui, "LOOP", Vec2::new(48.0, 24.0), snap.loop_enabled).clicked() {
                kernel.audio.set_loop(!snap.loop_enabled);
            }

            ui.add_space(4.0);
            let mut vol = (snap.volume * 100.0).round() as i32;
            ui.label(
                RichText::new("Vol:")
                    .monospace()
                    .size(10.5)
                    .color(text_dark),
            );
            if ui
                .add_sized(
                    Vec2::new(82.0, 18.0),
                    egui::Slider::new(&mut vol, 0..=100).show_value(false),
                )
                .changed()
            {
                kernel.audio.set_volume(vol as f32 / 100.0);
            }
        });

        ui.add_space(6.0);

        // 4. Playlist Editor estilo Winamp (arquivos `.bmusic` do VFS)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("PLAYLIST (.bmusic — {} faixas)", playlist.len()))
                    .monospace()
                    .strong()
                    .size(10.5)
                    .color(text_dark),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if retro_button(ui, "Recarregar", Vec2::new(82.0, 20.0), false).clicked() {
                    if let Some(path) = snap
                        .track_path
                        .clone()
                        .or_else(|| self.selected_path.clone())
                    {
                        self.start_track(kernel, &path);
                    }
                }
                if retro_button(ui, "Editar Lua", Vec2::new(82.0, 20.0), false).clicked() {
                    if let Some(path) = self
                        .selected_path
                        .clone()
                        .or_else(|| snap.track_path.clone())
                    {
                        kernel.dispatch(SystemCommand::OpenFile(path));
                    }
                }
            });
        });

        let (list_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, 152.0), Sense::hover());
        draw_bevel_rect(
            ui.painter(),
            list_rect,
            Color32::from_rgb(10, 14, 12),
            false,
            true,
        );

        let active_path = snap.track_path.clone();
        ui.allocate_new_ui(egui::UiBuilder::new().max_rect(list_rect.shrink(4.0)), |ui| {
            ScrollArea::vertical()
                .id_salt("bigamp_playlist_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let row_w = ui.available_width().max(240.0);
                    let font = FontId::new(11.0, FontFamily::Monospace);

                    if playlist.is_empty() {
                        ui.label(
                            RichText::new("Nenhum arquivo .bmusic em /home/usuario/musicas/")
                                .monospace()
                                .size(10.5)
                                .color(Color32::from_rgb(120, 160, 130)),
                        );
                    }

                    for (idx, (path, name)) in playlist.iter().enumerate() {
                        let is_playing_this = active_path.as_deref() == Some(path.as_str());
                        let is_selected = self.selected_path.as_deref() == Some(path.as_str());
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::new(row_w, 20.0), Sense::click());

                        let (bg, fg) = if is_playing_this {
                            (Color32::from_rgb(20, 74, 148), Color32::WHITE)
                        } else if is_selected {
                            (Color32::from_rgb(24, 48, 32), Color32::from_rgb(160, 255, 175))
                        } else {
                            (Color32::from_rgb(10, 14, 12), Color32::from_rgb(48, 224, 96))
                        };

                        ui.painter().rect_filled(r, CornerRadius::ZERO, bg);
                        let marker = if is_playing_this { ">" } else { " " };
                        ui.painter().text(
                            Pos2::new(r.left() + 4.0, r.center().y),
                            Align2::LEFT_CENTER,
                            format!("{marker} {:02}. {name}", idx + 1),
                            font.clone(),
                            fg,
                        );

                        if resp.clicked() {
                            self.selected_path = Some(path.clone());
                        }
                        if resp.double_clicked() {
                            self.selected_path = Some(path.clone());
                            self.start_track(kernel, path);
                        }
                    }
                });
        });

        ui.add_space(4.0);

        // 5. Barra de status inferior
        let (st_rect, _) = ui.allocate_exact_size(Vec2::new(full_w, 22.0), Sense::hover());
        draw_bevel_rect(ui.painter(), st_rect, surface, false, true);
        ui.painter().text(
            Pos2::new(st_rect.left() + 6.0, st_rect.center().y),
            Align2::LEFT_CENTER,
            &self.status_line,
            FontId::new(10.0, FontFamily::Monospace),
            text_dark,
        );
    }

    fn start_track(&mut self, kernel: &mut BigKernel, path: &str) {
        match kernel.play_music_file(path) {
            Ok(title) => {
                self.status_line = format!("Tocando: {title}");
            }
            Err(err) => {
                self.status_line = format!("Erro: {err}");
            }
        }
    }

    fn play_adjacent(&mut self, kernel: &mut BigKernel, playlist: &[(String, String)], delta: i32) {
        if playlist.is_empty() {
            return;
        }
        let current = self
            .selected_path
            .as_deref()
            .and_then(|sel| playlist.iter().position(|(p, _)| p == sel))
            .unwrap_or(0);
        let len = playlist.len() as i32;
        let next = ((current as i32 + delta).rem_euclid(len)) as usize;
        let path = playlist[next].0.clone();
        self.selected_path = Some(path.clone());
        self.start_track(kernel, &path);
    }
}

fn collect_playlist(kernel: &BigKernel) -> Vec<(String, String)> {
    let mut items = Vec::new();
    for dir in [MUSICS_VFS_DIR, DOWNLOADS_VFS_DIR] {
        if let Ok(entries) = kernel.vfs.list_dir(dir, false) {
            for e in entries {
                if !e.is_dir && e.name.ends_with(".bmusic") {
                    items.push((e.path, e.name));
                }
            }
        }
    }
    items
}

fn draw_spectrum_analyzer(
    painter: &egui::Painter,
    rect: Rect,
    levels: &[f32; SPECTRUM_BANDS],
    peaks: &[f32; SPECTRUM_BANDS],
) {
    painter.rect_filled(rect, CornerRadius::ZERO, Color32::from_rgb(4, 8, 6));
    let gap = 2.0_f32;
    let bar_w = ((rect.width() - gap * (SPECTRUM_BANDS as f32 - 1.0)) / SPECTRUM_BANDS as f32)
        .max(2.0);
    let segments = 10usize;
    let seg_h = ((rect.height() - (segments as f32 - 1.0)) / segments as f32).max(2.0);

    for i in 0..SPECTRUM_BANDS {
        let x = rect.left() + i as f32 * (bar_w + gap);
        let lit = (levels[i].clamp(0.0, 1.0) * segments as f32).round() as usize;
        for s in 0..lit {
            let y_bottom = rect.bottom() - s as f32 * (seg_h + 1.0);
            let seg_rect = Rect::from_min_max(
                Pos2::new(x, (y_bottom - seg_h).max(rect.top())),
                Pos2::new(x + bar_w, y_bottom),
            );
            let color = if s >= 8 {
                Color32::from_rgb(248, 52, 36)
            } else if s >= 5 {
                Color32::from_rgb(245, 212, 36)
            } else {
                Color32::from_rgb(0, 232, 68)
            };
            painter.rect_filled(seg_rect, CornerRadius::ZERO, color);
        }

        // Pico branco/amarelo caindo lentamente
        let peak_y = rect.bottom() - peaks[i].clamp(0.0, 1.0) * (rect.height() - 2.0);
        if peaks[i] > 0.05 {
            let peak_rect = Rect::from_min_size(
                Pos2::new(x, (peak_y - 2.0).max(rect.top())),
                Vec2::new(bar_w, 2.0),
            );
            painter.rect_filled(
                peak_rect,
                CornerRadius::ZERO,
                Color32::from_rgb(220, 255, 220),
            );
        }
    }
}
