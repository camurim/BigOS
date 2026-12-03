use std::collections::VecDeque;

use crate::kernel::events::KernelEvent;
use crate::kernel::process::{AppKind, WindowId, WindowState};

/// Capacidade do histórico circular para os gráficos do BigMonitor 97.
pub const RESOURCE_HISTORY_LEN: usize = 60;
/// Memória RAM física total simulada (64 MB = 65.536 KB, compatível com a BigBIOS).
pub const DEFAULT_RAM_TOTAL_KB: u32 = 65_536;
/// Intervalo entre amostras do histórico de desempenho.
const SAMPLE_INTERVAL_SECS: f64 = 0.5;
/// Limiar de CPU (%) para disparar `SystemOverloaded`.
pub const OVERLOAD_TRIGGER_CPU: f32 = 85.0;
/// Limiar de CPU (%) abaixo do qual `SystemLoadNormalized` é disparado.
pub const OVERLOAD_NORMALIZE_CPU: f32 = 50.0;

/// Processo simulado exibido na tabela do BigMonitor 97.
#[derive(Debug, Clone)]
pub struct SimulatedProcess {
    pub pid: u32,
    pub name: String,
    pub cpu_percent: f32,
    pub ram_kb: u32,
    pub can_kill: bool,
    pub is_narrative: bool,
    pub window_id: Option<WindowId>,
}

/// Modificador narrativo de sobrecarga (vírus, scripts ou eventos da história).
#[derive(Debug, Clone)]
pub struct StressModifier {
    pub id: String,
    pub process_name: String,
    pub pid: u32,
    pub cpu_boost: f32,
    pub ram_kb: u32,
    pub disk_boost: f32,
    pub net_boost: f32,
    pub can_kill: bool,
}

/// Carga anônima de recursos (não gera entrada na lista de processos, ideal para mistérios).
#[derive(Debug, Clone)]
pub struct AnonymousStress {
    pub id: String,
    pub cpu_extra: f32,
    pub ram_extra_kb: u32,
}

/// Transição de estado de sobrecarga detectada pelo simulador (com histerese >85% / <50%).
#[derive(Debug, Clone, PartialEq)]
pub enum LoadTransition {
    Overloaded {
        cpu_percent: f32,
        ram_percent: f32,
        cause: String,
    },
    Normalized,
}

/// Resultado da tentativa de finalizar um processo pelo BigMonitor 97.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KillProcessOutcome {
    ProtectedSystemProcess {
        pid: u32,
        name: String,
    },
    NarrativeProcessKilled {
        pid: u32,
        name: String,
        modifier_id: String,
    },
    AppProcessKilled {
        pid: u32,
        name: String,
        window_id: WindowId,
    },
    NotFound,
}

/// Simulador de recursos de hardware e tabela de processos do `BigKernel`.
#[derive(Debug, Clone)]
pub struct SystemResources {
    pub cpu_usage: f32,
    pub cpu_history: VecDeque<f32>,
    pub ram_used_kb: u32,
    pub ram_total_kb: u32,
    pub ram_history: VecDeque<u32>,
    pub disk_io_activity: f32,
    pub network_activity: f32,
    pub processes: Vec<SimulatedProcess>,
    pub modifiers: Vec<StressModifier>,
    pub anonymous_stress: Vec<AnonymousStress>,
    overload_announced: bool,
    av_scan_active: bool,
    av_scan_timeout: f64,
    sample_accum: f64,
    tick_counter: u64,
    next_narrative_pid: u32,
    disk_burst: f32,
    net_burst: f32,
}

impl Default for SystemResources {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemResources {
    pub fn new() -> Self {
        let mut cpu_history = VecDeque::with_capacity(RESOURCE_HISTORY_LEN);
        let mut ram_history = VecDeque::with_capacity(RESOURCE_HISTORY_LEN);
        for i in 0..RESOURCE_HISTORY_LEN {
            let wave = ((i as f32) * 0.35).sin() * 1.8;
            cpu_history.push_back((7.5 + wave).clamp(4.0, 15.0));
            ram_history.push_back(18_432);
        }

        let mut res = Self {
            cpu_usage: 7.5,
            cpu_history,
            ram_used_kb: 18_432,
            ram_total_kb: DEFAULT_RAM_TOTAL_KB,
            ram_history,
            disk_io_activity: 4.0,
            network_activity: 0.0,
            processes: Vec::new(),
            modifiers: Vec::new(),
            anonymous_stress: Vec::new(),
            overload_announced: false,
            av_scan_active: false,
            av_scan_timeout: 0.0,
            sample_accum: 0.0,
            tick_counter: 0,
            next_narrative_pid: 660,
            disk_burst: 0.0,
            net_burst: 0.0,
        };
        res.recompute(&[]);
        res
    }

    /// Pulsa temporariamente a atividade de Disco (VFS).
    pub fn pulse_disk_io(&mut self, amount: f32) {
        self.disk_burst = (self.disk_burst + amount).clamp(0.0, 100.0);
        self.disk_io_activity = self.disk_io_activity.max(self.disk_burst).clamp(0.0, 100.0);
    }

    /// Pulsa temporariamente a atividade de Modem / Rede.
    pub fn pulse_network_io(&mut self, amount: f32) {
        self.net_burst = (self.net_burst + amount).clamp(0.0, 100.0);
        self.network_activity = self.network_activity.max(self.net_burst).clamp(0.0, 100.0);
    }

    /// Reage automaticamente a eventos do `EventBus` (antivírus, VFS, BBBS, BigoBrowser).
    pub fn on_kernel_events(&mut self, events: &[KernelEvent], windows: &[WindowState]) {
        let mut needs_recompute = false;
        let mut disk_pulse = 0.0_f32;
        let mut net_pulse = 0.0_f32;

        for ev in events {
            match ev {
                KernelEvent::AntivirusScanStarted { .. } => {
                    self.av_scan_active = true;
                    self.av_scan_timeout = 18.0;
                    disk_pulse += 62.0;
                    needs_recompute = true;
                }
                KernelEvent::AntivirusScanFinished => {
                    self.av_scan_active = false;
                    self.av_scan_timeout = 0.0;
                    needs_recompute = true;
                }
                KernelEvent::ThreatDetected { threat_id, .. } => {
                    let (proc_name, cpu_boost, ram_kb, disk_boost, net_boost) =
                        threat_process_profile(threat_id);
                    self.add_stress_modifier(
                        format!("threat:{threat_id}"),
                        proc_name,
                        cpu_boost,
                        ram_kb,
                        disk_boost,
                        net_boost,
                        true,
                        windows,
                    );
                    disk_pulse += 35.0;
                }
                KernelEvent::ThreatResolved { threat_id, .. } => {
                    let mod_id = format!("threat:{threat_id}");
                    if self.remove_stress_modifier(&mod_id, windows) {
                        needs_recompute = true;
                    }
                    if threat_id == "WORM.CANAL09.GLITCH"
                        && self.remove_stress_modifier("glitch_worm_canal09", windows)
                    {
                        needs_recompute = true;
                    }
                    disk_pulse += 20.0;
                }
                KernelEvent::FileRead { .. }
                | KernelEvent::FileWritten { .. }
                | KernelEvent::FileDeleted { .. } => {
                    disk_pulse += 18.0;
                }
                KernelEvent::BbsConnected
                | KernelEvent::WebPageVisited { .. }
                | KernelEvent::FileDownloaded { .. }
                | KernelEvent::EmailReceived { .. } => {
                    net_pulse += 42.0;
                }
                _ => {}
            }
        }

        if disk_pulse > 0.0 {
            self.pulse_disk_io(disk_pulse);
        }
        if net_pulse > 0.0 {
            self.pulse_network_io(net_pulse);
        }
        if needs_recompute {
            self.recompute(windows);
            self.push_history_point();
        }
    }

    /// Adiciona (ou substitui pelo `id`) uma carga narrativa que eleva CPU/RAM e injeta um processo.
    #[allow(clippy::too_many_arguments)]
    pub fn add_stress_modifier(
        &mut self,
        id: impl Into<String>,
        process_name: impl Into<String>,
        cpu_boost: f32,
        ram_kb: u32,
        disk_boost: f32,
        net_boost: f32,
        can_kill: bool,
        windows: &[WindowState],
    ) {
        let id = id.into();
        let process_name = process_name.into();
        if let Some(existing) = self.modifiers.iter_mut().find(|m| m.id == id) {
            existing.process_name = process_name;
            existing.cpu_boost = cpu_boost.clamp(0.0, 95.0);
            existing.ram_kb = ram_kb;
            existing.disk_boost = disk_boost.clamp(0.0, 100.0);
            existing.net_boost = net_boost.clamp(0.0, 100.0);
            existing.can_kill = can_kill;
        } else {
            let pid = self.next_narrative_pid;
            self.next_narrative_pid = self.next_narrative_pid.saturating_add(3);
            self.modifiers.push(StressModifier {
                id,
                process_name,
                pid,
                cpu_boost: cpu_boost.clamp(0.0, 95.0),
                ram_kb,
                disk_boost: disk_boost.clamp(0.0, 100.0),
                net_boost: net_boost.clamp(0.0, 100.0),
                can_kill,
            });
        }
        self.recompute(windows);
        self.push_history_point();
    }

    /// Remove um modificador narrativo pelo `id`.
    pub fn remove_stress_modifier(&mut self, id: &str, windows: &[WindowState]) -> bool {
        let before = self.modifiers.len();
        self.modifiers.retain(|m| m.id != id);
        let removed = self.modifiers.len() != before;
        if removed {
            self.recompute(windows);
            self.push_history_point();
        }
        removed
    }

    /// Adiciona, atualiza ou remove (se `cpu_extra <= 0 && ram_extra_kb == 0`) uma carga anônima.
    pub fn set_anonymous_stress(
        &mut self,
        stress_id: impl Into<String>,
        cpu_extra: f32,
        ram_extra_kb: u32,
        windows: &[WindowState],
    ) {
        let id = stress_id.into();
        if cpu_extra <= 0.0 && ram_extra_kb == 0 {
            self.anonymous_stress.retain(|s| s.id != id);
        } else if let Some(existing) = self.anonymous_stress.iter_mut().find(|s| s.id == id) {
            existing.cpu_extra = cpu_extra.clamp(0.0, 95.0);
            existing.ram_extra_kb = ram_extra_kb;
        } else {
            self.anonymous_stress.push(AnonymousStress {
                id,
                cpu_extra: cpu_extra.clamp(0.0, 95.0),
                ram_extra_kb,
            });
        }
        self.recompute(windows);
        self.push_history_point();
    }

    /// Remove um processo narrativo pelo nome (usado por `bigos.kill_process(name)`).
    pub fn kill_narrative_by_name(
        &mut self,
        process_name: &str,
        windows: &[WindowState],
    ) -> Option<KillProcessOutcome> {
        let needle = process_name.trim().to_lowercase();
        let pos = self
            .modifiers
            .iter()
            .position(|m| m.process_name.to_lowercase() == needle)?;
        let removed = self.modifiers.remove(pos);
        self.recompute(windows);
        self.push_history_point();
        Some(KillProcessOutcome::NarrativeProcessKilled {
            pid: removed.pid,
            name: removed.process_name,
            modifier_id: removed.id,
        })
    }

    /// Tenta finalizar um processo pelo PID.
    pub fn kill_process(&mut self, pid: u32, windows: &[WindowState]) -> KillProcessOutcome {
        let Some(proc_info) = self.processes.iter().find(|p| p.pid == pid).cloned() else {
            return KillProcessOutcome::NotFound;
        };

        if !proc_info.can_kill {
            return KillProcessOutcome::ProtectedSystemProcess {
                pid: proc_info.pid,
                name: proc_info.name,
            };
        }

        if proc_info.is_narrative {
            if let Some(pos) = self.modifiers.iter().position(|m| m.pid == pid) {
                let removed = self.modifiers.remove(pos);
                self.recompute(windows);
                self.push_history_point();
                return KillProcessOutcome::NarrativeProcessKilled {
                    pid: removed.pid,
                    name: removed.process_name,
                    modifier_id: removed.id,
                };
            }
        }

        if let Some(window_id) = proc_info.window_id {
            return KillProcessOutcome::AppProcessKilled {
                pid: proc_info.pid,
                name: proc_info.name,
                window_id,
            };
        }

        KillProcessOutcome::NotFound
    }

    /// Verifica se houve transição de estado de sobrecarga (>85% -> Overloaded, <50% -> Normalized).
    pub fn take_load_transition(&mut self) -> Option<LoadTransition> {
        if !self.overload_announced && self.cpu_usage > OVERLOAD_TRIGGER_CPU {
            self.overload_announced = true;
            let ram_percent =
                (self.ram_used_kb as f32 / self.ram_total_kb.max(1) as f32) * 100.0;
            let cause = self.dominant_overload_cause();
            return Some(LoadTransition::Overloaded {
                cpu_percent: self.cpu_usage,
                ram_percent,
                cause,
            });
        }

        if self.overload_announced && self.cpu_usage < OVERLOAD_NORMALIZE_CPU {
            self.overload_announced = false;
            return Some(LoadTransition::Normalized);
        }

        None
    }

    fn dominant_overload_cause(&self) -> String {
        if let Some(top_mod) = self
            .modifiers
            .iter()
            .max_by(|a, b| a.cpu_boost.total_cmp(&b.cpu_boost))
        {
            return top_mod.process_name.clone();
        }
        if let Some(top_anon) = self
            .anonymous_stress
            .iter()
            .max_by(|a, b| a.cpu_extra.total_cmp(&b.cpu_extra))
        {
            return format!("anomalia:{}", top_anon.id);
        }
        "Sobrecarga de processos".to_string()
    }

    /// Atualiza a simulação com o delta de tempo `dt` (segundos) e janelas atualmente abertas.
    pub fn update(&mut self, dt: f64, windows: &[WindowState]) {
        if dt <= 0.0 {
            return;
        }
        if self.av_scan_active {
            self.av_scan_timeout -= dt;
            if self.av_scan_timeout <= 0.0 {
                self.av_scan_active = false;
                self.av_scan_timeout = 0.0;
            }
        }

        self.sample_accum += dt;
        if self.sample_accum < SAMPLE_INTERVAL_SECS {
            return;
        }
        self.sample_accum %= SAMPLE_INTERVAL_SECS;
        self.tick_counter = self.tick_counter.wrapping_add(1);

        // Decaimento suave dos pulsos de Disco e Rede
        self.disk_burst = (self.disk_burst - 14.0).max(0.0);
        self.net_burst = (self.net_burst - 12.0).max(0.0);

        self.recompute(windows);
        self.push_history_point();
    }

    /// Recalcula a lista de processos, CPU total, RAM total, Disco e Rede instantaneamente.
    pub fn recompute(&mut self, windows: &[WindowState]) {
        let t = self.tick_counter as f32;
        let osc_a = (t * 0.43).sin();
        let osc_b = (t * 0.79 + 1.2).cos();
        let osc_c = (t * 0.27 + 0.5).sin();

        let mut procs = Vec::with_capacity(6 + windows.len() + self.modifiers.len());

        // Processos vitais do núcleo (não podem ser encerrados)
        procs.push(SimulatedProcess {
            pid: 1,
            name: "bigkernel.sys".to_string(),
            cpu_percent: (2.0 + osc_a * 0.5).clamp(1.0, 4.0),
            ram_kb: 6_144,
            can_kill: false,
            is_narrative: false,
            window_id: None,
        });
        procs.push(SimulatedProcess {
            pid: 4,
            name: "vfs_daemon.sys".to_string(),
            cpu_percent: (0.8 + (self.disk_burst * 0.04) + osc_b * 0.2).clamp(0.4, 8.0),
            ram_kb: 2_560,
            can_kill: false,
            is_narrative: false,
            window_id: None,
        });
        procs.push(SimulatedProcess {
            pid: 12,
            name: "desktop_wm.exe".to_string(),
            cpu_percent: (2.6 + osc_c * 0.7).clamp(1.4, 5.0),
            ram_kb: 5_120,
            can_kill: false,
            is_narrative: false,
            window_id: None,
        });
        procs.push(SimulatedProcess {
            pid: 28,
            name: "big_assistant.exe".to_string(),
            cpu_percent: (1.5 + osc_b * 0.4).clamp(0.8, 3.2),
            ram_kb: 3_072,
            can_kill: false,
            is_narrative: false,
            window_id: None,
        });

        let mut active_disk_base = 3.0 + (osc_a.abs() * 3.5);
        let mut active_net_base = 0.0_f32;
        let mut av_scan_applied_to_window = false;

        // Processos correspondentes às janelas abertas no ProcessManager
        for (idx, win) in windows.iter().enumerate() {
            let (base_cpu, ram_kb, disk_hint, net_hint) = app_resource_profile(&win.app);
            let jitter = ((t * 0.55 + idx as f32 * 1.7).sin()) * 0.45;
            let mut cpu = (base_cpu + jitter).max(0.2);

            if self.av_scan_active && matches!(win.app, AppKind::Antivirus) {
                cpu += 36.0;
                active_disk_base += 52.0;
                av_scan_applied_to_window = true;
            }

            active_disk_base += disk_hint;
            active_net_base += net_hint;

            let can_kill = !matches!(win.app, AppKind::Assistant);
            procs.push(SimulatedProcess {
                pid: win.pid,
                name: format!("{}.exe", win.app.process_name()),
                cpu_percent: cpu,
                ram_kb,
                can_kill,
                is_narrative: false,
                window_id: Some(win.id),
            });
        }

        // Processos narrativos (modificadores de estresse/sobrecarga)
        for (idx, m) in self.modifiers.iter().enumerate() {
            let jitter = ((t * 1.15 + idx as f32 * 2.1).sin()) * 2.4;
            let cpu = (m.cpu_boost + jitter).clamp(1.0, 96.0);
            active_disk_base += m.disk_boost;
            active_net_base += m.net_boost;

            procs.push(SimulatedProcess {
                pid: m.pid,
                name: m.process_name.clone(),
                cpu_percent: cpu,
                ram_kb: m.ram_kb,
                can_kill: m.can_kill,
                is_narrative: true,
                window_id: None,
            });
        }

        let mut total_cpu: f32 = procs.iter().map(|p| p.cpu_percent).sum();
        let mut total_ram: u32 = procs.iter().map(|p| p.ram_kb).sum();

        // Se varredura do BigDefender está ativa sem janela listada (ex: teste unitário)
        if self.av_scan_active && !av_scan_applied_to_window {
            total_cpu += 36.0;
            active_disk_base += 52.0;
        }

        // Cargas anônimas de recursos (invisíveis na lista de processos)
        for anon in &self.anonymous_stress {
            total_cpu += anon.cpu_extra;
            total_ram = total_ram.saturating_add(anon.ram_extra_kb);
        }

        self.cpu_usage = total_cpu.clamp(1.0, 100.0);
        self.ram_used_kb = total_ram.min(self.ram_total_kb);
        self.disk_io_activity = (active_disk_base + self.disk_burst).clamp(0.0, 100.0);
        self.network_activity = (active_net_base + self.net_burst).clamp(0.0, 100.0);
        self.processes = procs;
    }

    fn push_history_point(&mut self) {
        if self.cpu_history.len() >= RESOURCE_HISTORY_LEN {
            self.cpu_history.pop_front();
        }
        self.cpu_history.push_back(self.cpu_usage);

        if self.ram_history.len() >= RESOURCE_HISTORY_LEN {
            self.ram_history.pop_front();
        }
        self.ram_history.push_back(self.ram_used_kb);
    }

    pub fn is_overloaded(&self) -> bool {
        self.cpu_usage >= 80.0
    }
}

/// Mapeia uma ameaça do BigDefender 97 para um processo suspeito e perfil de carga.
fn threat_process_profile(threat_id: &str) -> (String, f32, u32, f32, f32) {
    match threat_id {
        "TROJAN.BIGODE.97" => ("bigode_miner.exe".to_string(), 78.0, 16_384, 38.0, 18.0),
        "MALWARE.CORP.SPY" => ("net_sniffer.sys".to_string(), 52.0, 10_240, 22.0, 64.0),
        "WORM.BBBS.X" => ("bbbs_worm.exe".to_string(), 64.0, 12_288, 30.0, 58.0),
        "WORM.CANAL09.GLITCH" => ("canal09_worm.exe".to_string(), 80.0, 14_336, 42.0, 28.0),
        other => {
            let slug: String = other
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(12)
                .collect::<String>()
                .to_lowercase();
            (format!("{slug}.exe"), 68.0, 12_288, 30.0, 20.0)
        }
    }
}

/// Perfil base `(cpu%, ram_kb, disk_hint, net_hint)` para cada aplicativo aberto.
fn app_resource_profile(app: &AppKind) -> (f32, u32, f32, f32) {
    match app {
        AppKind::Terminal => (0.9, 1_280, 1.0, 0.0),
        AppKind::FileManager { .. } => (1.1, 1_792, 4.0, 0.0),
        AppKind::Notepad { .. } => (0.7, 1_536, 1.0, 0.0),
        AppKind::MailClient => (1.4, 2_816, 2.0, 4.0),
        AppKind::BbsClient => (1.8, 2_304, 2.0, 14.0),
        AppKind::BigoBrowser => (2.9, 4_864, 3.0, 16.0),
        AppKind::Minesweeper => (1.2, 1_536, 0.0, 0.0),
        AppKind::Snake => (2.1, 1_920, 0.0, 0.0),
        AppKind::BigArcade { .. } => (2.6, 2_560, 1.0, 0.0),
        AppKind::Antivirus => (2.4, 3_328, 8.0, 0.0),
        AppKind::ResourceMonitor => (1.3, 1_664, 0.5, 0.0),
        AppKind::MusicPlayer => (1.6, 1_920, 0.5, 0.0),
        AppKind::BigDev => (2.2, 3_584, 2.0, 0.0),
        AppKind::MagicWord => (2.8, 2_048, 1.0, 0.0),
        AppKind::WorkOrders => (0.8, 1_408, 1.0, 0.0),
        AppKind::Finance => (1.1, 2_048, 1.5, 1.0),
        AppKind::Settings => (0.9, 1_408, 0.5, 0.0),
        AppKind::Assistant => (1.2, 1_024, 0.0, 0.0),
        AppKind::About => (0.4, 768, 0.0, 0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_idle_metrics_stay_within_retro_bounds() {
        let mut res = SystemResources::new();
        assert_eq!(res.ram_total_kb, 65_536);
        assert_eq!(res.cpu_history.len(), RESOURCE_HISTORY_LEN);

        for _ in 0..5 {
            res.update(0.5, &[]);
        }
        assert!(res.cpu_usage >= 4.0 && res.cpu_usage <= 15.0);
        assert!(res.ram_used_kb >= 16_000 && res.ram_used_kb <= 20_000);
        assert!(!res.is_overloaded());
        assert!(res.take_load_transition().is_none());
    }

    #[test]
    fn stress_modifier_raises_load_triggers_hysteresis_and_kill_normalizes() {
        let mut res = SystemResources::new();
        res.add_stress_modifier(
            "worm_test",
            "worm_miner97.exe",
            82.0,
            14_336,
            45.0,
            30.0,
            true,
            &[],
        );

        assert!(res.is_overloaded());
        let first = res.take_load_transition();
        assert!(matches!(
            first,
            Some(LoadTransition::Overloaded { cause, .. }) if cause == "worm_miner97.exe"
        ));
        // Não dispara novamente no mesmo ciclo de sobrecarga
        assert!(res.take_load_transition().is_none());

        let narrative_pid = res
            .processes
            .iter()
            .find(|p| p.is_narrative)
            .expect("processo narrativo deve aparecer")
            .pid;

        // Tentar matar bigkernel.sys (PID 1) deve ser bloqueado
        assert!(matches!(
            res.kill_process(1, &[]),
            KillProcessOutcome::ProtectedSystemProcess { pid: 1, .. }
        ));

        // Matar processo narrativo alivia imediatamente e gera transição Normalized
        let outcome = res.kill_process(narrative_pid, &[]);
        assert!(matches!(
            outcome,
            KillProcessOutcome::NarrativeProcessKilled {
                modifier_id,
                ..
            } if modifier_id == "worm_test"
        ));
        assert!(!res.is_overloaded());
        assert_eq!(res.take_load_transition(), Some(LoadTransition::Normalized));
    }

    #[test]
    fn antivirus_events_auto_inject_and_clean_threat_load() {
        let mut res = SystemResources::new();
        res.on_kernel_events(
            &[KernelEvent::AntivirusScanStarted {
                scan_type: "full".to_string(),
            }],
            &[],
        );
        assert!(res.cpu_usage >= 40.0);
        assert!(res.disk_io_activity >= 50.0);

        res.on_kernel_events(
            &[
                KernelEvent::ThreatDetected {
                    vfs_path: "/home/usuario/downloads/turbo.sh".to_string(),
                    threat_id: "TROJAN.BIGODE.97".to_string(),
                    threat_name: "Bigode.Trojan.97".to_string(),
                },
                KernelEvent::AntivirusScanFinished,
            ],
            &[],
        );
        assert!(res
            .processes
            .iter()
            .any(|p| p.name == "bigode_miner.exe" && p.is_narrative));

        res.on_kernel_events(
            &[KernelEvent::ThreatResolved {
                vfs_path: "/home/usuario/downloads/turbo.sh".to_string(),
                threat_id: "TROJAN.BIGODE.97".to_string(),
                action: "cured".to_string(),
            }],
            &[],
        );
        assert!(!res.processes.iter().any(|p| p.name == "bigode_miner.exe"));
    }
}
