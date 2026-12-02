use std::f32::consts::TAU;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use mlua::{Function, Table, Value};
use rodio::{OutputStream, OutputStreamHandle, Sink, Source};

use crate::kernel::scripting::create_sandboxed_lua;

pub const MUSICS_VFS_DIR: &str = "/home/usuario/musicas";
const SAMPLE_RATE: u32 = 44_100;
pub const SPECTRUM_BANDS: usize = 16;

/// Formas de onda retrô suportadas pelo sintetizador chiptune do BigAmp 97.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Waveform {
    Square,
    Triangle,
    Saw,
    Sine,
    Noise,
}

impl Waveform {
    pub fn from_name(name: &str) -> Self {
        match name.trim().to_lowercase().as_str() {
            "triangle" | "tri" => Self::Triangle,
            "saw" | "sawtooth" => Self::Saw,
            "sine" | "sin" => Self::Sine,
            "noise" | "drum" | "perc" => Self::Noise,
            _ => Self::Square,
        }
    }
}

/// Ação de um canal em um passo (step) do sequenciador.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum NoteStep {
    Rest,
    Hold,
    Note(f32),
}

/// Canal polifônico de uma faixa `.bmusic`.
#[derive(Debug, Clone)]
pub struct MusicChannel {
    pub wave: Waveform,
    pub volume: f32,
    pub steps: Vec<NoteStep>,
}

/// Gatilho narrativo programado em um passo específico da música.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MusicCue {
    pub step: usize,
    pub cue_id: String,
    pub payload: String,
    pub big_say: Option<String>,
}

/// Evento de cue disparado durante a reprodução, pronto para ser emitido no `EventBus`.
#[derive(Debug, Clone)]
pub struct TriggeredCue {
    pub track_path: String,
    pub title: String,
    pub cue_id: String,
    pub step: u32,
    pub payload: String,
    pub big_say: Option<String>,
}

/// Faixa chiptune compilada a partir de um script Lua `.bmusic`.
#[derive(Debug, Clone)]
pub struct ChiptuneTrack {
    pub vfs_path: String,
    pub title: String,
    pub artist: String,
    pub bpm: f32,
    pub steps_per_beat: u32,
    pub loop_track: bool,
    pub channels: Vec<MusicChannel>,
    pub cues: Vec<MusicCue>,
    pub total_steps: usize,
}

impl ChiptuneTrack {
    /// Duração de um passo (step) em segundos.
    pub fn step_duration_secs(&self) -> f32 {
        let bpm = self.bpm.clamp(40.0, 280.0);
        let spb = self.steps_per_beat.clamp(1, 8) as f32;
        60.0 / (bpm * spb)
    }

    /// Duração total da faixa em segundos.
    pub fn total_duration_secs(&self) -> f32 {
        self.total_steps as f32 * self.step_duration_secs()
    }

    /// Compila um arquivo `.bmusic` (script Lua sandboxed) em uma `ChiptuneTrack`.
    pub fn from_lua_script(source: &str, vfs_path: &str) -> Result<Self, String> {
        let lua = create_sandboxed_lua()?;

        // Tabela auxiliar `music.*` disponível dentro do `.bmusic` (inclusive em `on_step`)
        let collected_cues: Arc<Mutex<Vec<MusicCue>>> = Arc::new(Mutex::new(Vec::new()));
        let current_eval_step: Arc<Mutex<usize>> = Arc::new(Mutex::new(0));

        let music_tbl = lua
            .create_table()
            .map_err(|e| format!("Erro criando tabela music: {e}"))?;

        {
            let cues_ref = Arc::clone(&collected_cues);
            let step_ref = Arc::clone(&current_eval_step);
            let f = lua
                .create_function(move |_, (cue_id, payload): (String, Option<String>)| {
                    let step = *step_ref.lock().unwrap();
                    cues_ref.lock().unwrap().push(MusicCue {
                        step,
                        cue_id,
                        payload: payload.unwrap_or_default(),
                        big_say: None,
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando music.emit_cue: {e}"))?;
            music_tbl
                .set("emit_cue", f)
                .map_err(|e| format!("Erro expondo music.emit_cue: {e}"))?;
        }

        {
            let cues_ref = Arc::clone(&collected_cues);
            let step_ref = Arc::clone(&current_eval_step);
            let f = lua
                .create_function(move |_, text: String| {
                    let step = *step_ref.lock().unwrap();
                    cues_ref.lock().unwrap().push(MusicCue {
                        step,
                        cue_id: format!("big_comment_{step}"),
                        payload: text.clone(),
                        big_say: Some(text),
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando music.big_comment: {e}"))?;
            music_tbl
                .set("big_comment", f)
                .map_err(|e| format!("Erro expondo music.big_comment: {e}"))?;
        }

        lua.globals()
            .set("music", music_tbl)
            .map_err(|e| format!("Erro registrando global music: {e}"))?;

        let val: Value = lua
            .load(source)
            .set_name(vfs_path)
            .eval()
            .map_err(|e| format!("Erro de sintaxe/execucao em '{vfs_path}': {e}"))?;

        let tbl: Table = match val {
            Value::Table(t) => t,
            _ => lua
                .globals()
                .get::<Table>("track")
                .map_err(|_| {
                    "O arquivo .bmusic deve retornar uma tabela Lua (return { ... }) ou definir a global 'track'."
                        .to_string()
                })?,
        };

        let fallback_name = vfs_path.rsplit('/').next().unwrap_or(vfs_path);
        let title: String = tbl
            .get("title")
            .unwrap_or_else(|_| fallback_name.to_string());
        let artist: String = tbl
            .get("artist")
            .unwrap_or_else(|_| "BigOS Chiptune Lab".to_string());
        let bpm: f32 = tbl.get::<f32>("bpm").unwrap_or(120.0).clamp(40.0, 280.0);
        let steps_per_beat: u32 = tbl.get::<u32>("steps_per_beat").unwrap_or(4).clamp(1, 8);
        let loop_track: bool = tbl.get::<bool>("loop_track").unwrap_or(true);

        let mut channels = Vec::new();
        if let Ok(ch_tbl) = tbl.get::<Table>("channels") {
            for ch_val in ch_tbl.sequence_values::<Table>() {
                let ch = ch_val.map_err(|e| format!("Canal invalido em .bmusic: {e}"))?;
                let wave_str: String = ch
                    .get("wave")
                    .unwrap_or_else(|_| "square".to_string());
                let volume: f32 = ch.get::<f32>("volume").unwrap_or(0.35).clamp(0.0, 1.0);
                let mut steps = Vec::new();

                if let Ok(notes_tbl) = ch.get::<Table>("notes") {
                    for note_val in notes_tbl.sequence_values::<Value>() {
                        let nv = note_val.map_err(|e| format!("Nota invalida: {e}"))?;
                        match nv {
                            Value::String(s) => {
                                let txt = s.to_str().map_err(|e| e.to_string())?;
                                steps.push(parse_note_token(&txt));
                            }
                            Value::Table(nt) => {
                                let note_s: String =
                                    nt.get("note").unwrap_or_else(|_| "-".to_string());
                                let dur: usize = nt.get::<usize>("dur").unwrap_or(1).clamp(1, 32);
                                let first = parse_note_token(&note_s);
                                steps.push(first);
                                for _ in 1..dur {
                                    steps.push(if matches!(first, NoteStep::Rest) {
                                        NoteStep::Rest
                                    } else {
                                        NoteStep::Hold
                                    });
                                }
                            }
                            _ => steps.push(NoteStep::Rest),
                        }
                    }
                }

                if !steps.is_empty() {
                    channels.push(MusicChannel {
                        wave: Waveform::from_name(&wave_str),
                        volume,
                        steps,
                    });
                }
            }
        }

        if channels.is_empty() {
            return Err("Nenhum canal com notas encontrado no arquivo .bmusic.".to_string());
        }

        let total_steps = channels
            .iter()
            .map(|c| c.steps.len())
            .max()
            .unwrap_or(0)
            .max(1);

        // Cues declarativos (`cues = { { step = 16, event = "...", payload = "...", big_say = "..." } }`)
        let mut cues = Vec::new();
        if let Ok(cues_tbl) = tbl.get::<Table>("cues") {
            for cue_res in cues_tbl.sequence_values::<Table>() {
                if let Ok(ct) = cue_res {
                    let step: usize = ct.get::<usize>("step").unwrap_or(0);
                    let cue_id: String = ct
                        .get("event")
                        .or_else(|_| ct.get("cue_id"))
                        .or_else(|_| ct.get("id"))
                        .unwrap_or_else(|_| format!("cue_{step}"));
                    let payload: String = ct
                        .get("payload")
                        .or_else(|_| ct.get("message"))
                        .unwrap_or_default();
                    let big_say: Option<String> = ct.get("big_say").ok();
                    cues.push(MusicCue {
                        step,
                        cue_id,
                        payload,
                        big_say,
                    });
                }
            }
        }

        // Callback programável opcional `on_step(step, total_steps)` (global ou dentro da tabela)
        let on_step_fn: Option<Function> = tbl
            .get::<Function>("on_step")
            .ok()
            .or_else(|| lua.globals().get::<Function>("on_step").ok());
        if let Some(func) = on_step_fn {
            for step in 0..total_steps {
                *current_eval_step.lock().unwrap() = step;
                if let Err(err) = func.call::<()>((step, total_steps)) {
                    return Err(format!("Erro em on_step({step}): {err}"));
                }
            }
            cues.extend(collected_cues.lock().unwrap().drain(..));
        }

        Ok(Self {
            vfs_path: vfs_path.to_string(),
            title,
            artist,
            bpm,
            steps_per_beat,
            loop_track,
            channels,
            cues,
            total_steps,
        })
    }
}

/// Converte um token textual de nota (`"C4"`, `"F#4"`, `"Bb3"`, `"-"`, `"~"`) em `NoteStep`.
pub fn parse_note_token(token: &str) -> NoteStep {
    let t = token.trim();
    if t.is_empty() || t == "-" || t == "." || t.eq_ignore_ascii_case("rest") {
        return NoteStep::Rest;
    }
    if t == "~" || t == "_" {
        return NoteStep::Hold;
    }
    match note_to_freq(t) {
        Some(f) => NoteStep::Note(f),
        None => NoteStep::Rest,
    }
}

/// Converte notação musical (`C0`–`B8`, com `#` ou `b`, `A4 = 440 Hz`) em frequência (Hz).
pub fn note_to_freq(note: &str) -> Option<f32> {
    let bytes = note.trim().as_bytes();
    if bytes.len() < 2 || bytes.len() > 3 {
        return None;
    }
    let base_semitone: i32 = match (bytes[0] as char).to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };

    let (accidental, octave_byte) = if bytes.len() == 3 {
        let acc = match bytes[1] as char {
            '#' => 1,
            'b' | 'B' => -1,
            _ => return None,
        };
        (acc, bytes[2])
    } else {
        (0, bytes[1])
    };

    if !octave_byte.is_ascii_digit() {
        return None;
    }
    let octave = (octave_byte - b'0') as i32;
    let midi = (octave + 1) * 12 + base_semitone + accidental;
    let freq = 440.0_f32 * 2.0_f32.powf((midi - 69) as f32 / 12.0);
    Some(freq)
}

/// Estado interno compartilhado entre a UI/Kernel e o thread de áudio `rodio`.
struct SynthSharedState {
    track: Option<ChiptuneTrack>,
    playing: bool,
    volume: f32,
    loop_enabled: bool,
    current_step: usize,
    step_sample_pos: usize,
    channel_phases: Vec<f32>,
    channel_freqs: Vec<f32>,
    channel_active: Vec<bool>,
    channel_env: Vec<f32>,
    noise_lfsr: u16,
    spectrum: [f32; SPECTRUM_BANDS],
    pending_cues: Vec<TriggeredCue>,
    last_fired_step: Option<usize>,
    headless_time_accum: f64,
}

impl Default for SynthSharedState {
    fn default() -> Self {
        Self {
            track: None,
            playing: false,
            volume: 0.65,
            loop_enabled: true,
            current_step: 0,
            step_sample_pos: 0,
            channel_phases: Vec::new(),
            channel_freqs: Vec::new(),
            channel_active: Vec::new(),
            channel_env: Vec::new(),
            noise_lfsr: 0xACE1,
            spectrum: [0.0; SPECTRUM_BANDS],
            pending_cues: Vec::new(),
            last_fired_step: None,
            headless_time_accum: 0.0,
        }
    }
}

impl SynthSharedState {
    fn load_track(&mut self, track: ChiptuneTrack, autoplay: bool) {
        let ch_count = track.channels.len();
        self.loop_enabled = track.loop_track;
        self.track = Some(track);
        self.playing = autoplay;
        self.current_step = 0;
        self.step_sample_pos = 0;
        self.channel_phases = vec![0.0; ch_count];
        self.channel_freqs = vec![0.0; ch_count];
        self.channel_active = vec![false; ch_count];
        self.channel_env = vec![0.0; ch_count];
        self.spectrum = [0.0; SPECTRUM_BANDS];
        self.last_fired_step = None;
        self.headless_time_accum = 0.0;
        if autoplay {
            self.enter_step(0);
        }
    }

    fn enter_step(&mut self, step: usize) {
        let Some(track) = self.track.as_ref() else {
            return;
        };
        self.current_step = step;
        self.step_sample_pos = 0;

        // Atualiza notas de cada canal neste passo
        for (idx, ch) in track.channels.iter().enumerate() {
            if idx >= self.channel_freqs.len() {
                break;
            }
            let token = ch.steps.get(step).copied().unwrap_or(NoteStep::Rest);
            match token {
                NoteStep::Rest => {
                    self.channel_active[idx] = false;
                    self.channel_env[idx] = 0.0;
                }
                NoteStep::Hold => {
                    // Mantém a nota e um leve decaimento
                    self.channel_env[idx] = (self.channel_env[idx] * 0.85).max(0.25);
                }
                NoteStep::Note(freq) => {
                    self.channel_freqs[idx] = freq;
                    self.channel_active[idx] = true;
                    self.channel_env[idx] = 1.0;
                }
            }
        }

        // Atualiza visualização de espectro baseada nas frequências ativas
        for band in &mut self.spectrum {
            *band *= 0.55;
        }
        for (idx, ch) in track.channels.iter().enumerate() {
            if idx < self.channel_active.len() && self.channel_active[idx] {
                let amp = (ch.volume * self.volume * 1.45).clamp(0.15, 1.0);
                if ch.wave == Waveform::Noise {
                    for b in (SPECTRUM_BANDS - 4)..SPECTRUM_BANDS {
                        self.spectrum[b] = self.spectrum[b].max(amp * 0.85);
                    }
                } else {
                    let freq = self.channel_freqs[idx].clamp(65.0, 2200.0);
                    let norm = ((freq.ln() - 65.0_f32.ln()) / (2200.0_f32.ln() - 65.0_f32.ln()))
                        .clamp(0.0, 0.99);
                    let center = (norm * (SPECTRUM_BANDS as f32 - 1.0)).round() as usize;
                    self.spectrum[center] = self.spectrum[center].max(amp);
                    if center > 0 {
                        self.spectrum[center - 1] = self.spectrum[center - 1].max(amp * 0.65);
                    }
                    if center + 1 < SPECTRUM_BANDS {
                        self.spectrum[center + 1] = self.spectrum[center + 1].max(amp * 0.65);
                    }
                }
            }
        }

        // Dispara cues narrativos registrados neste passo (evitando duplicação no mesmo passo)
        if self.last_fired_step != Some(step) {
            self.last_fired_step = Some(step);
            for cue in &track.cues {
                if cue.step == step {
                    self.pending_cues.push(TriggeredCue {
                        track_path: track.vfs_path.clone(),
                        title: track.title.clone(),
                        cue_id: cue.cue_id.clone(),
                        step: step as u32,
                        payload: cue.payload.clone(),
                        big_say: cue.big_say.clone(),
                    });
                }
            }
        }
    }

    fn advance_one_step(&mut self) {
        let Some(track) = self.track.as_ref() else {
            self.playing = false;
            return;
        };
        let total = track.total_steps.max(1);
        let next = self.current_step + 1;
        if next >= total {
            if self.loop_enabled {
                self.last_fired_step = None;
                self.enter_step(0);
            } else {
                self.playing = false;
                self.current_step = 0;
                self.spectrum = [0.0; SPECTRUM_BANDS];
            }
        } else {
            self.enter_step(next);
        }
    }

    fn next_sample(&mut self) -> f32 {
        if !self.playing {
            return 0.0;
        }
        let Some(track) = self.track.as_ref() else {
            return 0.0;
        };

        let samples_per_step = ((track.step_duration_secs() * SAMPLE_RATE as f32).round() as usize)
            .max(256);

        if self.step_sample_pos >= samples_per_step {
            self.advance_one_step();
            if !self.playing {
                return 0.0;
            }
        }
        self.step_sample_pos += 1;

        let track = self.track.as_ref().unwrap();
        let mut mix = 0.0_f32;
        let inv_sr = 1.0_f32 / SAMPLE_RATE as f32;

        for (idx, ch) in track.channels.iter().enumerate() {
            if idx >= self.channel_active.len() || !self.channel_active[idx] {
                continue;
            }

            let freq = self.channel_freqs[idx];
            let phase = &mut self.channel_phases[idx];
            *phase = (*phase + freq * inv_sr) % 1.0;

            let raw = match ch.wave {
                Waveform::Square => {
                    if *phase < 0.5 {
                        1.0
                    } else {
                        -1.0
                    }
                }
                Waveform::Triangle => 4.0 * (*phase - 0.5).abs() - 1.0,
                Waveform::Saw => 2.0 * *phase - 1.0,
                Waveform::Sine => (*phase * TAU).sin(),
                Waveform::Noise => {
                    // LFSR clássico de 16 bits para ruído 8-bit (percussão retrô)
                    if self.step_sample_pos % 8 == 0 {
                        let bit = ((self.noise_lfsr >> 0)
                            ^ (self.noise_lfsr >> 2)
                            ^ (self.noise_lfsr >> 3)
                            ^ (self.noise_lfsr >> 5))
                            & 1;
                        self.noise_lfsr = (self.noise_lfsr >> 1) | (bit << 15);
                    }
                    if (self.noise_lfsr & 1) == 1 {
                        0.7
                    } else {
                        -0.7
                    }
                }
            };

            // Envelope suave de decaimento por passo para soar mais limpo
            let env = self.channel_env[idx];
            self.channel_env[idx] = (env * 0.99975).max(0.08);
            mix += raw * ch.volume * env;
        }

        (mix * self.volume * 0.45).clamp(-0.95, 0.95)
    }
}

/// Fonte PCM contínua alimentada pelo `SynthSharedState` para o `rodio::Sink`.
struct ChiptuneSource {
    state: Arc<Mutex<SynthSharedState>>,
}

impl Iterator for ChiptuneSource {
    type Item = f32;

    fn next(&mut self) -> Option<Self::Item> {
        let sample = match self.state.lock() {
            Ok(mut guard) => guard.next_sample(),
            Err(_) => 0.0,
        };
        Some(sample)
    }
}

impl Source for ChiptuneSource {
    fn current_frame_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> u16 {
        1
    }

    fn sample_rate(&self) -> u32 {
        SAMPLE_RATE
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// Snapshot imutável do estado atual do BigAmp 97 para renderização na UI.
#[derive(Debug, Clone)]
pub struct AudioSnapshot {
    pub track_path: Option<String>,
    pub title: String,
    pub artist: String,
    pub bpm: f32,
    pub playing: bool,
    pub loop_enabled: bool,
    pub volume: f32,
    pub current_step: usize,
    pub total_steps: usize,
    pub elapsed_secs: f32,
    pub total_secs: f32,
    pub spectrum: [f32; SPECTRUM_BANDS],
    pub audio_backend_ok: bool,
    pub channel_count: usize,
}

/// Motor de áudio chiptune do `BigKernel` (usado pelo BigAmp 97 e pela API Lua).
pub struct ChiptuneEngine {
    state: Arc<Mutex<SynthSharedState>>,
    _stream: Option<OutputStream>,
    _stream_handle: Option<OutputStreamHandle>,
    _sink: Option<Sink>,
    audio_initialized: bool,
    audio_backend_ok: bool,
}

impl Default for ChiptuneEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ChiptuneEngine {
    pub fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(SynthSharedState::default())),
            _stream: None,
            _stream_handle: None,
            _sink: None,
            audio_initialized: false,
            audio_backend_ok: false,
        }
    }

    fn ensure_audio_backend(&mut self) {
        if self.audio_initialized {
            return;
        }
        self.audio_initialized = true;
        if let Ok((stream, handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&handle) {
                sink.append(ChiptuneSource {
                    state: Arc::clone(&self.state),
                });
                sink.play();
                self._stream = Some(stream);
                self._stream_handle = Some(handle);
                self._sink = Some(sink);
                self.audio_backend_ok = true;
            }
        }
    }

    /// Compila e inicia a reprodução de um script `.bmusic`.
    pub fn load_and_play(&mut self, source: &str, vfs_path: &str) -> Result<String, String> {
        let track = ChiptuneTrack::from_lua_script(source, vfs_path)?;
        let title = track.title.clone();
        self.ensure_audio_backend();
        if let Ok(mut guard) = self.state.lock() {
            guard.load_track(track, true);
        }
        Ok(title)
    }

    pub fn play_or_resume(&mut self) {
        self.ensure_audio_backend();
        if let Ok(mut guard) = self.state.lock() {
            if guard.track.is_some() {
                guard.playing = true;
                let step = guard.current_step;
                guard.enter_step(step);
            }
        }
    }

    pub fn pause(&mut self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.playing = false;
        }
    }

    /// Para a reprodução e retorna `(vfs_path, title)` se havia alguma faixa carregada.
    pub fn stop(&mut self) -> Option<(String, String)> {
        if let Ok(mut guard) = self.state.lock() {
            let was_playing = guard.playing;
            guard.playing = false;
            guard.current_step = 0;
            guard.step_sample_pos = 0;
            guard.last_fired_step = None;
            guard.spectrum = [0.0; SPECTRUM_BANDS];
            if was_playing {
                return guard
                    .track
                    .as_ref()
                    .map(|t| (t.vfs_path.clone(), t.title.clone()));
            }
        }
        None
    }

    pub fn seek_step(&mut self, step: usize) {
        if let Ok(mut guard) = self.state.lock() {
            let max_step = guard
                .track
                .as_ref()
                .map(|t| t.total_steps.saturating_sub(1))
                .unwrap_or(0);
            let target = step.min(max_step);
            guard.last_fired_step = None;
            guard.enter_step(target);
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        if let Ok(mut guard) = self.state.lock() {
            guard.volume = volume.clamp(0.0, 1.0);
        }
    }

    pub fn set_loop(&mut self, enabled: bool) {
        if let Ok(mut guard) = self.state.lock() {
            guard.loop_enabled = enabled;
        }
    }

    /// Atualiza fallback headless (caso não haja placa de som) e retorna cues disparados no frame.
    pub fn tick(&mut self, dt_secs: f64) -> Vec<TriggeredCue> {
        let Ok(mut guard) = self.state.lock() else {
            return Vec::new();
        };

        if !self.audio_backend_ok && guard.playing {
            if let Some(step_dur) = guard.track.as_ref().map(|t| t.step_duration_secs() as f64) {
                guard.headless_time_accum += dt_secs.max(0.0);
                while guard.headless_time_accum >= step_dur && guard.playing {
                    guard.headless_time_accum -= step_dur;
                    guard.advance_one_step();
                }
            }
        }

        // Decaimento visual suave quando pausado
        if !guard.playing {
            for b in &mut guard.spectrum {
                *b *= 0.82;
            }
        }

        guard.pending_cues.drain(..).collect()
    }

    pub fn snapshot(&self) -> AudioSnapshot {
        let Ok(guard) = self.state.lock() else {
            return AudioSnapshot {
                track_path: None,
                title: "Sem faixa carregada".to_string(),
                artist: "BigAmp 97".to_string(),
                bpm: 120.0,
                playing: false,
                loop_enabled: true,
                volume: 0.65,
                current_step: 0,
                total_steps: 1,
                elapsed_secs: 0.0,
                total_secs: 0.0,
                spectrum: [0.0; SPECTRUM_BANDS],
                audio_backend_ok: self.audio_backend_ok,
                channel_count: 0,
            };
        };

        if let Some(t) = guard.track.as_ref() {
            let step_dur = t.step_duration_secs();
            AudioSnapshot {
                track_path: Some(t.vfs_path.clone()),
                title: t.title.clone(),
                artist: t.artist.clone(),
                bpm: t.bpm,
                playing: guard.playing,
                loop_enabled: guard.loop_enabled,
                volume: guard.volume,
                current_step: guard.current_step,
                total_steps: t.total_steps,
                elapsed_secs: guard.current_step as f32 * step_dur,
                total_secs: t.total_duration_secs(),
                spectrum: guard.spectrum,
                audio_backend_ok: self.audio_backend_ok,
                channel_count: t.channels.len(),
            }
        } else {
            AudioSnapshot {
                track_path: None,
                title: "Selecione uma faixa .bmusic".to_string(),
                artist: "BigAmp 97 Chiptune".to_string(),
                bpm: 120.0,
                playing: false,
                loop_enabled: guard.loop_enabled,
                volume: guard.volume,
                current_step: 0,
                total_steps: 1,
                elapsed_secs: 0.0,
                total_secs: 0.0,
                spectrum: guard.spectrum,
                audio_backend_ok: self.audio_backend_ok,
                channel_count: 0,
            }
        }
    }
}

/// Faixas `.bmusic` padrão semeadas em `/home/usuario/musicas/` no VFS.
pub fn default_bmusic_files() -> Vec<(&'static str, &'static str)> {
    vec![
        (
            "bigode_97.bmusic",
            r#"-- BigAmp 97 Chiptune: Tema alegre de 1997 (3 canais: Square + Triangle + Noise)
return {
    title = "Bigode Synthwave 97",
    artist = "DJ Bigode (8-Bit)",
    bpm = 128,
    steps_per_beat = 4,
    loop_track = true,
    channels = {
        {
            wave = "square",
            volume = 0.34,
            notes = {
                "C5", "-", "E5", "-", "G5", "~", "E5", "-",
                "A4", "-", "C5", "-", "E5", "~", "C5", "-",
                "F4", "-", "A4", "-", "C5", "~", "A4", "-",
                "G4", "-", "B4", "-", "D5", "~", "G5", "-"
            }
        },
        {
            wave = "triangle",
            volume = 0.45,
            notes = {
                "C3", "~", "C3", "-", "G2", "~", "G2", "-",
                "A2", "~", "A2", "-", "E2", "~", "E2", "-",
                "F2", "~", "F2", "-", "C3", "~", "C3", "-",
                "G2", "~", "G2", "-", "D3", "~", "B2", "-"
            }
        },
        {
            wave = "noise",
            volume = 0.18,
            notes = {
                "C5", "-", "-", "-", "C6", "-", "-", "-",
                "C5", "-", "-", "-", "C6", "-", "C6", "-",
                "C5", "-", "-", "-", "C6", "-", "-", "-",
                "C5", "-", "C5", "-", "C6", "-", "C6", "-"
            }
        }
    }
}
"#,
        ),
        (
            "noite_no_bbs.bmusic",
            r#"-- BigAmp 97 Chiptune: Atmosfera noturna de modem 14.4k
return {
    title = "Noite na BBBS (14400 bps)",
    artist = "SysOp Fantasma",
    bpm = 104,
    steps_per_beat = 4,
    loop_track = true,
    channels = {
        {
            wave = "saw",
            volume = 0.24,
            notes = {
                "A4", "~", "-", "C5", "E5", "~", "-", "D5",
                "C5", "~", "-", "B4", "A4", "~", "-", "-",
                "F4", "~", "-", "A4", "C5", "~", "-", "B4",
                "E4", "~", "-", "G#4", "B4", "~", "-", "-"
            }
        },
        {
            wave = "triangle",
            volume = 0.46,
            notes = {
                "A2", "~", "~", "~", "A2", "~", "E2", "~",
                "A2", "~", "~", "~", "G2", "~", "E2", "~",
                "F2", "~", "~", "~", "F2", "~", "C3", "~",
                "E2", "~", "~", "~", "E2", "~", "G#2", "~"
            }
        },
        {
            wave = "square",
            volume = 0.16,
            notes = {
                "-", "E5", "-", "A5", "-", "E5", "-", "C5",
                "-", "E5", "-", "A5", "-", "E5", "-", "B4",
                "-", "C5", "-", "F5", "-", "C5", "-", "A4",
                "-", "B4", "-", "E5", "-", "G#5", "-", "B4"
            }
        }
    }
}
"#,
        ),
        (
            "transmissao_canal09.bmusic",
            r#"-- BigAmp 97 Chiptune Narrativo: contem um sinal oculto no passo 16!
return {
    title = "Transmissao Canal 09 (Sinal)",
    artist = "Operador Zero",
    bpm = 116,
    steps_per_beat = 4,
    loop_track = true,
    channels = {
        {
            wave = "square",
            volume = 0.30,
            notes = {
                "D4", "-", "F4", "-", "A4", "-", "G4", "-",
                "F4", "-", "E4", "-", "D4", "~", "-", "-",
                "A5", "-", "D5", "-", "A5", "-", "D5", "-",
                "Bb4", "-", "A4", "-", "G4", "-", "F4", "-"
            }
        },
        {
            wave = "triangle",
            volume = 0.45,
            notes = {
                "D2", "~", "D2", "-", "A2", "~", "A2", "-",
                "D2", "~", "A2", "-", "D2", "~", "-", "-",
                "Bb2", "~", "Bb2", "-", "A2", "~", "A2", "-",
                "G2", "~", "A2", "-", "D2", "~", "-", "-"
            }
        }
    },
    cues = {
        {
            step = 16,
            event = "frequencia_oculta",
            payload = "COORDS: /sys/.segredo // CHAVE=bigos95",
            big_say = "Espera ai... voce ouviu esse bipe agudo no meio da faixa? Tem dados escondidos nessa musica!"
        }
    }
}
"#,
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_musical_notes_to_accurate_frequencies() {
        let a4 = note_to_freq("A4").unwrap();
        assert!((a4 - 440.0).abs() < 0.05);
        let c4 = note_to_freq("C4").unwrap();
        assert!((c4 - 261.63).abs() < 0.1);
        let bb3 = note_to_freq("Bb3").unwrap();
        assert!((bb3 - 233.08).abs() < 0.1);
        assert_eq!(parse_note_token("-"), NoteStep::Rest);
        assert_eq!(parse_note_token("~"), NoteStep::Hold);
    }

    #[test]
    fn parses_bmusic_script_with_declarative_and_on_step_cues() {
        let script = r#"
            return {
                title = "Teste Narrativo",
                artist = "Lab",
                bpm = 120,
                channels = {
                    { wave = "square", volume = 0.4, notes = { "C4", "E4", "G4", "C5" } }
                },
                cues = {
                    { step = 2, event = "porta_aberta", payload = "ok" }
                },
                on_step = function(step, total)
                    if step == 3 then
                        music.emit_cue("fim_compasso", "step3")
                    end
                end
            }
        "#;

        let track = ChiptuneTrack::from_lua_script(script, "/home/usuario/musicas/teste.bmusic")
            .expect("script .bmusic valido deve compilar");
        assert_eq!(track.title, "Teste Narrativo");
        assert_eq!(track.total_steps, 4);
        assert!(track.cues.iter().any(|c| c.step == 2 && c.cue_id == "porta_aberta"));
        assert!(track.cues.iter().any(|c| c.step == 3 && c.cue_id == "fim_compasso"));
    }

    #[test]
    fn all_default_bmusic_tracks_parse_cleanly() {
        for (filename, content) in default_bmusic_files() {
            let path = format!("{MUSICS_VFS_DIR}/{filename}");
            let track = ChiptuneTrack::from_lua_script(content, &path)
                .unwrap_or_else(|e| panic!("Falha em {filename}: {e}"));
            assert!(track.total_steps >= 16);
            assert!(!track.channels.is_empty());
        }
    }
}
