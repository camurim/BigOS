use std::time::Duration;

use egui::{CentralPanel, Context, Frame};

use crate::apps::AppRegistry;
use crate::assistant::brain::BigMood;
use crate::assistant::BigAssistant;
use crate::kernel::antivirus::{AntivirusDatabase, AV_DEFS_VFS_PATH};
use crate::kernel::apps_registry::{
    GamesSaveData, InstalledAppsRegistry, GAMES_SAVE_VFS_PATH, INSTALLED_APPS_VFS_PATH,
};
use crate::kernel::config::{SystemAppearance, UserPrefs, APPEARANCE_VFS_PATH, USER_PREFS_VFS_PATH};
use crate::kernel::dev_challenges::{DevChallengesRegistry, DEV_PROGRESS_VFS_PATH};
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::finance::{FinanceManager, FINANCE_VFS_PATH};
use crate::kernel::scripting::{ScriptAction, ScriptEngine};
use crate::kernel::work_orders::{WorkOrdersDatabase, WORK_ORDERS_VFS_PATH};
use crate::kernel::BigKernel;
use crate::ui::alert::{show_retro_alerts, RetroAlert};
use crate::ui::boot_screen::{BootOutcome, BootScreenState};
use crate::ui::desktop::DesktopState;
use crate::ui::start_menu::{
    FactoryResetModalAction, FactoryResetModalState, ShutdownModalAction, ShutdownModalState,
    ShutdownScreenState, StartMenuOutcome, StartMenuState,
};
use crate::ui::theme::{apply_appearance, apply_retro_theme};
use crate::ui::toolchest::{show_taskbar, ToolchestState};
use crate::ui::tutorial::{TutorialRegions, TutorialState};
use crate::ui::window::show_os_window;

/// Máquina de estados do ciclo de vida da sessão do BigOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemLifecycle {
    Booting,
    Running,
    ShuttingDown,
}

/// Aplicação principal do BigOS executada pelo `eframe`, conectada ao `BigKernel`
/// e ao motor de scripting Lua (`ScriptEngine`).
pub struct BigOsApp {
    lifecycle: SystemLifecycle,
    boot_screen: BootScreenState,
    kernel: BigKernel,
    scripts: Option<ScriptEngine>,
    alerts: Vec<RetroAlert>,
    next_alert_id: u64,
    desktop: DesktopState,
    toolchest: ToolchestState,
    start_menu: StartMenuState,
    shutdown_modal: ShutdownModalState,
    factory_reset_modal: FactoryResetModalState,
    shutdown_screen: ShutdownScreenState,
    tutorial: TutorialState,
    apps: AppRegistry,
    assistant: BigAssistant,
}

impl BigOsApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Self::build_fresh_session(false, None, None, None, None, None, None, None, None);
        apply_retro_theme(&cc.egui_ctx, &app.kernel.appearance);
        app
    }

    #[allow(clippy::too_many_arguments)]
    fn build_fresh_session(
        is_restart: bool,
        persisted_appearance: Option<SystemAppearance>,
        persisted_apps: Option<InstalledAppsRegistry>,
        persisted_games: Option<GamesSaveData>,
        persisted_antivirus: Option<AntivirusDatabase>,
        persisted_dev: Option<DevChallengesRegistry>,
        persisted_prefs: Option<UserPrefs>,
        persisted_work_orders: Option<WorkOrdersDatabase>,
        persisted_finance: Option<FinanceManager>,
    ) -> Self {
        let mut kernel = BigKernel::new();
        if let Some(saved) = persisted_appearance {
            if let Ok(json) = saved.to_json() {
                let _ = kernel.vfs.write_system_file(APPEARANCE_VFS_PATH, &json);
            }
            kernel.appearance = saved;
        }
        if let Some(saved_apps) = persisted_apps {
            if let Ok(json) = saved_apps.to_json() {
                let _ = kernel
                    .vfs
                    .write_system_file(INSTALLED_APPS_VFS_PATH, &json);
            }
            kernel.installed_apps = saved_apps;
        }
        if let Some(saved_games) = persisted_games {
            if let Ok(json) = saved_games.to_json() {
                let _ = kernel.vfs.write_system_file(GAMES_SAVE_VFS_PATH, &json);
            }
            kernel.games_save = saved_games;
        }
        if let Some(saved_av) = persisted_antivirus {
            if let Ok(json) = saved_av.to_json() {
                let _ = kernel.vfs.write_system_file(AV_DEFS_VFS_PATH, &json);
            }
            kernel.antivirus = saved_av;
        }
        if let Some(saved_dev) = persisted_dev {
            if let Ok(json) = saved_dev.to_json() {
                let _ = kernel.vfs.write_system_file(DEV_PROGRESS_VFS_PATH, &json);
            }
            kernel.dev_challenges = saved_dev;
        }
        if let Some(saved_prefs) = persisted_prefs {
            if let Ok(json) = saved_prefs.to_json() {
                let _ = kernel.vfs.write_system_file(USER_PREFS_VFS_PATH, &json);
            }
            kernel.user_prefs = saved_prefs;
        }
        if let Some(saved_orders) = persisted_work_orders {
            if let Ok(json) = saved_orders.to_json() {
                let _ = kernel.vfs.write_system_file(WORK_ORDERS_VFS_PATH, &json);
            }
            kernel.work_orders = saved_orders;
        }
        if let Some(saved_finance) = persisted_finance {
            if let Ok(json) = saved_finance.to_json() {
                let _ = kernel.vfs.write_system_file(FINANCE_VFS_PATH, &json);
            }
            kernel.finance = saved_finance;
        }
        let mut assistant = BigAssistant::new();
        let mut alerts = Vec::new();
        let mut next_alert_id = 1;

        if is_restart {
            kernel
                .system_log
                .push("[BOOT] Reinicio de sessao solicitado pelo usuario.".to_string());
        }

        let scripts = match ScriptEngine::new() {
            Ok(mut engine) => {
                engine.sync_finance_balance(kernel.finance.balance);
                let startup_actions = engine.load_default_mods();
                apply_script_actions(
                    startup_actions,
                    &mut kernel,
                    &mut assistant,
                    &mut alerts,
                    &mut next_alert_id,
                );
                Some(engine)
            }
            Err(err) => {
                kernel
                    .system_log
                    .push(format!("[LUA]  Falha ao iniciar ScriptEngine: {err}"));
                None
            }
        };

        Self {
            lifecycle: SystemLifecycle::Booting,
            boot_screen: BootScreenState::new(is_restart),
            kernel,
            scripts,
            alerts,
            next_alert_id,
            desktop: DesktopState::default(),
            toolchest: ToolchestState::default(),
            start_menu: StartMenuState::default(),
            shutdown_modal: ShutdownModalState::default(),
            factory_reset_modal: FactoryResetModalState::default(),
            shutdown_screen: ShutdownScreenState::default(),
            tutorial: TutorialState::default(),
            apps: AppRegistry::default(),
            assistant,
        }
    }

    fn restart_session(&mut self, ctx: &Context) {
        // Preserva /sys/appearance.json e /sys/installed_apps.json através do reinício
        let saved_appearance = self
            .kernel
            .vfs
            .read_file(APPEARANCE_VFS_PATH)
            .ok()
            .and_then(|json| SystemAppearance::from_json(&json).ok())
            .or_else(|| Some(self.kernel.appearance.clone()));
        let saved_apps = self
            .kernel
            .vfs
            .read_file(INSTALLED_APPS_VFS_PATH)
            .ok()
            .and_then(|json| InstalledAppsRegistry::from_json(&json).ok())
            .or_else(|| Some(self.kernel.installed_apps.clone()));
        let saved_games = self
            .kernel
            .vfs
            .read_file(GAMES_SAVE_VFS_PATH)
            .ok()
            .and_then(|json| GamesSaveData::from_json(&json).ok())
            .or_else(|| Some(self.kernel.games_save.clone()));
        let saved_av = self
            .kernel
            .vfs
            .read_file(AV_DEFS_VFS_PATH)
            .ok()
            .and_then(|json| AntivirusDatabase::from_json(&json).ok())
            .or_else(|| Some(self.kernel.antivirus.clone()));
        let saved_dev = self
            .kernel
            .vfs
            .read_file(DEV_PROGRESS_VFS_PATH)
            .ok()
            .and_then(|json| DevChallengesRegistry::from_json(&json).ok())
            .or_else(|| Some(self.kernel.dev_challenges.clone()));
        let saved_prefs = self
            .kernel
            .vfs
            .read_file(USER_PREFS_VFS_PATH)
            .ok()
            .and_then(|json| UserPrefs::from_json(&json).ok())
            .or_else(|| Some(self.kernel.user_prefs.clone()));
        let saved_work_orders = self
            .kernel
            .vfs
            .read_file(WORK_ORDERS_VFS_PATH)
            .ok()
            .and_then(|json| WorkOrdersDatabase::from_json(&json).ok())
            .or_else(|| Some(self.kernel.work_orders.clone()));
        let saved_finance = self
            .kernel
            .vfs
            .read_file(FINANCE_VFS_PATH)
            .ok()
            .and_then(|json| FinanceManager::from_json(&json).ok())
            .or_else(|| Some(self.kernel.finance.clone()));

        *self = Self::build_fresh_session(
            true,
            saved_appearance,
            saved_apps,
            saved_games,
            saved_av,
            saved_dev,
            saved_prefs,
            saved_work_orders,
            saved_finance,
        );
        apply_appearance(ctx, &self.kernel.appearance);
    }

    fn factory_reset_session(&mut self, ctx: &Context) {
        // Restaura completamente o computador ao estado original de fábrica,
        // descartando todas as personalizações, apps instalados, saves, VFS e AV.
        *self = Self::build_fresh_session(false, None, None, None, None, None, None, None, None);
        self.kernel.system_log.push(
            "[BOOT] Restauracao de fabrica concluida: sistema restaurado ao estado original."
                .to_string(),
        );
        apply_appearance(ctx, &self.kernel.appearance);
    }
}

fn apply_script_actions(
    actions: Vec<ScriptAction>,
    kernel: &mut BigKernel,
    assistant: &mut BigAssistant,
    alerts: &mut Vec<RetroAlert>,
    next_alert_id: &mut u64,
) {
    for action in actions {
        match action {
            ScriptAction::BigSay { text, mood } => {
                let target_mood = mood
                    .as_deref()
                    .and_then(BigMood::from_name)
                    .unwrap_or(BigMood::Sarcastico);
                let replies = assistant.brain.quick_replies.clone();
                assistant.brain.say(target_mood, text, replies);
            }
            ScriptAction::VfsWrite { path, content } => {
                if let Err(err) = kernel.write_vfs_file(&path, &content) {
                    kernel
                        .system_log
                        .push(format!("[LUA]  Falha em vfs_write('{path}'): {err}"));
                }
            }
            ScriptAction::ShowAlert { title, message } => {
                let id = *next_alert_id;
                *next_alert_id += 1;
                alerts.push(RetroAlert { id, title, message });
            }
            ScriptAction::OpenFile(path) => {
                kernel.dispatch(SystemCommand::OpenFile(path));
            }
            ScriptAction::SendEmail(msg) => {
                kernel.deliver_email(msg);
            }
            ScriptAction::ScheduleEmail {
                delay_secs,
                message,
            } => {
                kernel.schedule_email(delay_secs, message);
            }
            ScriptAction::AddBbsFile(item) => {
                kernel.add_bbs_file(item);
            }
            ScriptAction::RegisterBwwPage(page) => {
                kernel.register_bww_page(page);
            }
            ScriptAction::RegisterThreat(def) => {
                kernel.register_threat(def);
            }
            ScriptAction::InfectFile {
                vfs_path,
                threat_id,
                payload_extra,
            } => {
                kernel.infect_file(&vfs_path, &threat_id, &payload_extra);
            }
            ScriptAction::SetSystemGlitched { enabled, intensity } => {
                kernel.set_system_glitched(enabled, intensity);
            }
            ScriptAction::SpawnProcess {
                name,
                cpu,
                ram_kb,
                can_kill,
            } => {
                kernel.spawn_narrative_process(&name, cpu, ram_kb, can_kill);
            }
            ScriptAction::KillProcessByName(name) => {
                kernel.kill_narrative_process_by_name(&name);
            }
            ScriptAction::SetResourceStress {
                stress_id,
                cpu_extra,
                ram_extra_kb,
            } => {
                kernel.set_resource_stress(&stress_id, cpu_extra, ram_extra_kb);
            }
            ScriptAction::PlayMusic(vfs_path) => {
                kernel.dispatch(SystemCommand::PlayMusic(vfs_path));
            }
            ScriptAction::StopMusic => {
                kernel.stop_music();
            }
            ScriptAction::UnlockApp(app_id) => {
                kernel.install_app(&app_id);
            }
            ScriptAction::UnlockDevTool(tool) => {
                if kernel.unlock_dev_tool(tool) {
                    let id = *next_alert_id;
                    *next_alert_id += 1;
                    alerts.push(RetroAlert {
                        id,
                        title: "BIGDEV STUDIO // NOVA FERRAMENTA".to_string(),
                        message: format!(
                            "A ferramenta '{}' foi desbloqueada no BigDev Studio!",
                            tool.label()
                        ),
                    });
                }
            }
            ScriptAction::RegisterDevChallenge(challenge) => {
                kernel.register_dev_challenge(challenge);
            }
            ScriptAction::OpenDevChallenge(challenge_id) => {
                kernel.open_dev_challenge(&challenge_id);
            }
            ScriptAction::TriggerMagicWord {
                immediate_lock,
                reason,
            } => {
                kernel.dispatch(SystemCommand::TriggerMagicWord {
                    immediate_lock,
                    reason,
                });
            }
            ScriptAction::DismissMagicWord => {
                kernel.dispatch(SystemCommand::DismissMagicWord {
                    method: "script".to_string(),
                });
            }
            ScriptAction::AddFunds {
                sender,
                category,
                memo,
                amount,
            } => {
                let _ = kernel.finance_deposit(&sender, &category, &memo, amount);
            }
            ScriptAction::DeductFunds {
                recipient,
                category,
                memo,
                amount,
            } => {
                let _ = kernel.finance_deduct(&recipient, &category, &memo, amount);
            }
            ScriptAction::AddBill(bill) => {
                kernel.finance_add_bill(bill);
            }
            ScriptAction::Log(msg) => {
                kernel.system_log.push(msg);
            }
        }
    }
}

impl eframe::App for BigOsApp {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        let (dt, user_active) = ctx.input(|i| {
            let active = i.pointer.any_pressed()
                || i.pointer.delta().length_sq() > 0.0
                || !i.events.is_empty();
            (i.stable_dt as f64, active)
        });

        match self.lifecycle {
            SystemLifecycle::Booting => {
                if self.boot_screen.show(ctx, dt as f32) == BootOutcome::Finished {
                    let is_restart = self.boot_screen.is_restart;
                    self.lifecycle = SystemLifecycle::Running;
                    self.kernel.emit(KernelEvent::SystemBooted { is_restart });
                    ctx.request_repaint();
                }
                return;
            }
            SystemLifecycle::ShuttingDown => {
                self.shutdown_screen.show(ctx, dt as f32);
                return;
            }
            SystemLifecycle::Running => {}
        }

        // Modo econômico sob demanda no desktop (atualiza mais rápido se houver e-mails agendados ou glitch ativo)
        if self.kernel.antivirus.system_glitched {
            ctx.request_repaint_after(Duration::from_millis(120));
        } else if self.kernel.scheduled_emails.is_empty() {
            ctx.request_repaint_after(Duration::from_secs(1));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.kernel.update_idle(dt, user_active);
        self.kernel.update_scheduled_emails(dt);
        self.kernel.update_resources(dt);
        self.kernel.update_audio(dt);

        // 1. Barra inferior retrô (CDE/Workbench) com botão Iniciar, lista de janelas e relógio
        let (start_clicked, start_btn_rect) =
            show_taskbar(ctx, &mut self.kernel, self.start_menu.open);
        if start_clicked {
            self.start_menu.toggle();
        }

        // 2. Área de trabalho ocupando o restante da tela
        let mut desktop_rect = ctx.screen_rect();
        CentralPanel::default()
            .frame(Frame::NONE.fill(SystemAppearance::color(self.kernel.appearance.desktop_bg)))
            .show(ctx, |ui| {
                desktop_rect = ui.max_rect();
                self.desktop.show(ui, desktop_rect, &mut self.kernel);
            });

        // 3. Menu flutuante estilo SGI IRIX Toolchest
        self.toolchest.show(ctx, desktop_rect, &mut self.kernel);

        // 4. Janelas internas estilo SO ordenadas por Z-index
        let visible_ids = self.kernel.processes.visible_ids_sorted();
        let focused_id = self.kernel.processes.focused();

        let mut focus_target = None;

        for win_id in visible_ids {
            let Some(win_snapshot) = self
                .kernel
                .processes
                .windows()
                .iter()
                .find(|w| w.id == win_id)
                .cloned()
            else {
                continue;
            };

            let is_focused = focused_id == Some(win_id);
            let app_kind = win_snapshot.app.clone();

            let interaction =
                show_os_window(ctx, desktop_rect, &win_snapshot, is_focused, |ui| {
                    self.apps.show_app(
                        ui,
                        win_id,
                        &app_kind,
                        is_focused,
                        &mut self.kernel,
                        &mut self.assistant,
                    );
                });

            if let Some(new_pos) = interaction.new_pos {
                if let Some(win) = self.kernel.processes.window_mut(win_id) {
                    win.pos = new_pos;
                }
            }
            if let Some(new_size) = interaction.new_size {
                if let Some(win) = self.kernel.processes.window_mut(win_id) {
                    win.size = new_size;
                }
            }
            if interaction.requested_focus {
                focus_target = Some(win_id);
            }
            if interaction.requested_minimize {
                self.kernel
                    .dispatch(SystemCommand::ToggleMinimizeWindow(win_id));
            }
            if interaction.requested_close {
                self.kernel.dispatch(SystemCommand::CloseWindow(win_id));
            }
        }

        if let Some(id) = focus_target {
            if self.kernel.processes.focused() != Some(id) {
                self.kernel.dispatch(SystemCommand::FocusWindow(id));
            }
        }

        // 5. Widget flutuante do assistente Big (sobreposto no canto inferior direito)
        self.assistant
            .show_floating(ctx, desktop_rect, &mut self.kernel, dt as f32);

        // 6. Menu Iniciar retrô ancorado acima do botão "BigOS"
        if self
            .start_menu
            .show(ctx, desktop_rect, start_btn_rect, &mut self.kernel)
            == StartMenuOutcome::OpenShutdownModal
        {
            self.shutdown_modal.open();
        }

        // 7. Pop-ups de alerta retrô disparados por scripts Lua ou sistema
        show_retro_alerts(ctx, desktop_rect, &mut self.alerts);

        // 7b. Overlay sutil de infecção/glitch narrativo (ativado via bigos.set_system_glitched)
        if self.kernel.antivirus.system_glitched {
            render_system_glitch_overlay(ctx, desktop_rect, self.kernel.antivirus.glitch_intensity);
        }

        // 8. Modal de desligamento retrô
        match self.shutdown_modal.show(ctx, ctx.screen_rect()) {
            ShutdownModalAction::PowerOff => {
                self.lifecycle = SystemLifecycle::ShuttingDown;
                self.shutdown_screen.begin();
                return;
            }
            ShutdownModalAction::Restart => {
                self.restart_session(ctx);
                return;
            }
            ShutdownModalAction::CoffeeBreak => {
                self.kernel.emit(KernelEvent::CoffeeBreakChosen);
            }
            ShutdownModalAction::None => {}
        }

        // 8b. Modal retrô de confirmação de Restauração de Fábrica
        if self.factory_reset_modal.show(ctx, ctx.screen_rect())
            == FactoryResetModalAction::ConfirmReset
        {
            self.factory_reset_session(ctx);
            return;
        }

        // 8c. Tutorial Interativo de Primeira Execução (BigTour 97)
        // Coordenadas espelhando exatamente o layout de `DesktopState` (icon_origin = right - 102, top + 18, step = 84px)
        let screen_rect = ctx.screen_rect();
        let icon_x = desktop_rect.right() - 102.0;
        let icon_y0 = desktop_rect.top() + 18.0;
        let regions = TutorialRegions {
            screen_rect,
            desktop_rect,
            start_btn_rect,
            taskbar_right_rect: egui::Rect::from_min_max(
                egui::Pos2::new(screen_rect.right() - 208.0, screen_rect.bottom() - 34.0),
                screen_rect.max,
            ),
            assistant_rect: egui::Rect::from_min_max(
                egui::Pos2::new(desktop_rect.right() - 250.0, desktop_rect.bottom() - 180.0),
                desktop_rect.max,
            ),
            // Slot 0: Terminal
            terminal_icon_rect: egui::Rect::from_min_size(
                egui::Pos2::new(icon_x, icon_y0),
                egui::Vec2::new(84.0, 74.0),
            ),
            // Slots 1 e 2: Arquivos + Notas.txt
            desktop_icons_rect: egui::Rect::from_min_size(
                egui::Pos2::new(icon_x, icon_y0 + 84.0),
                egui::Vec2::new(84.0, 158.0),
            ),
            // Slots 3 e 4: BigMail + BBBS
            mail_bbs_rect: egui::Rect::from_min_size(
                egui::Pos2::new(icon_x, icon_y0 + 84.0 * 3.0),
                egui::Vec2::new(84.0, 158.0),
            ),
        };
        self.tutorial
            .show(ctx, dt as f32, regions, &mut self.kernel);

        // 9. Processa comandos, promove eventos do frame e notifica ouvintes (Big + Mods Lua)
        let closed = self.kernel.tick();
        if !closed.is_empty() {
            self.apps.cleanup_closed(&closed);
        }

        let frame_events = self.kernel.events.frame_events().to_vec();
        if !frame_events.is_empty() {
            if frame_events
                .iter()
                .any(|ev| matches!(ev, KernelEvent::AppearanceChanged { .. }))
            {
                apply_appearance(ctx, &self.kernel.appearance);
            }
            if frame_events
                .iter()
                .any(|ev| matches!(ev, KernelEvent::FactoryResetRequested))
            {
                self.factory_reset_modal.open();
            }
            if frame_events
                .iter()
                .any(|ev| matches!(ev, KernelEvent::SystemBooted { .. }))
                && !self.kernel.user_prefs.tutorial_completed
            {
                self.tutorial.schedule_auto_start();
            }
            if frame_events
                .iter()
                .any(|ev| matches!(ev, KernelEvent::TutorialStarted))
            {
                self.tutorial.start();
            }

            self.assistant.on_events(&frame_events);

            if let Some(engine) = self.scripts.as_mut() {
                engine.sync_games_save(&self.kernel.games_save);
                engine.sync_dev_challenges(&self.kernel.dev_challenges);
                engine.sync_finance_balance(self.kernel.finance.balance);
                let actions = engine.on_events(&frame_events);
                apply_script_actions(
                    actions,
                    &mut self.kernel,
                    &mut self.assistant,
                    &mut self.alerts,
                    &mut self.next_alert_id,
                );
            }
        }
    }
}

/// Overlay sutil e não-bloqueante de interferência CRT / glitch narrativo
/// ativado por `bigos.set_system_glitched(true, intensidade)`.
fn render_system_glitch_overlay(ctx: &Context, desktop_rect: egui::Rect, intensity: f32) {
    let intensity = intensity.clamp(0.1, 1.0);
    let t = ctx.input(|i| i.time);
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("bigos_glitch_overlay"),
    ));

    // Scanlines translúcidas sutis sobre o desktop
    let scan_alpha = (18.0 * intensity).round().clamp(4.0, 42.0) as u8;
    let scan_color = egui::Color32::from_rgba_unmultiplied(12, 240, 120, scan_alpha);
    let mut y = desktop_rect.top() + ((t * 32.0) as f32 % 8.0);
    while y < desktop_rect.bottom() {
        painter.line_segment(
            [
                egui::Pos2::new(desktop_rect.left(), y),
                egui::Pos2::new(desktop_rect.right(), y),
            ],
            egui::Stroke::new(1.0_f32, scan_color),
        );
        y += 8.0;
    }

    // Faixas horizontais de interferência que mudam de posição periodicamente
    let tick = (t * 6.5) as u64;
    let band_count = (2 + (intensity * 3.0) as u64).min(5);
    for idx in 0..band_count {
        let seed = tick
            .wrapping_mul(2654435761)
            .wrapping_add(idx.wrapping_mul(1013904223));
        let norm_y = ((seed >> 8) % 1000) as f32 / 1000.0;
        let band_h = 2.0 + ((seed >> 18) % 8) as f32 * intensity;
        let band_y = desktop_rect.top() + norm_y * (desktop_rect.height() - band_h).max(1.0);
        let band_alpha = (28.0 * intensity).round().clamp(8.0, 72.0) as u8;
        let band_color = if seed % 2 == 0 {
            egui::Color32::from_rgba_unmultiplied(220, 40, 60, band_alpha)
        } else {
            egui::Color32::from_rgba_unmultiplied(40, 220, 200, band_alpha)
        };
        let band_rect = egui::Rect::from_min_size(
            egui::Pos2::new(desktop_rect.left(), band_y),
            egui::Vec2::new(desktop_rect.width(), band_h),
        );
        painter.rect_filled(band_rect, egui::CornerRadius::ZERO, band_color);
    }

    // Marca discreta de anomalia no topo direito da área de trabalho
    let blink = ((t * 3.5) as u64) % 2 == 0;
    if blink {
        painter.text(
            egui::Pos2::new(desktop_rect.right() - 12.0, desktop_rect.top() + 10.0),
            egui::Align2::RIGHT_TOP,
            "[! ANOMALIA DE MEMORIA // EXECUTE BIGDEFENDER 97 !]",
            egui::FontId::new(10.5, egui::FontFamily::Monospace),
            egui::Color32::from_rgba_unmultiplied(255, 80, 80, 195),
        );
    }
}
