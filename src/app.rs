use std::time::Duration;

use egui::{CentralPanel, Context, Frame};

use crate::apps::AppRegistry;
use crate::assistant::brain::BigMood;
use crate::assistant::BigAssistant;
use crate::kernel::apps_registry::{
    GamesSaveData, InstalledAppsRegistry, GAMES_SAVE_VFS_PATH, INSTALLED_APPS_VFS_PATH,
};
use crate::kernel::config::{SystemAppearance, APPEARANCE_VFS_PATH};
use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::scripting::{ScriptAction, ScriptEngine};
use crate::kernel::BigKernel;
use crate::ui::alert::{show_retro_alerts, RetroAlert};
use crate::ui::boot_screen::{BootOutcome, BootScreenState};
use crate::ui::desktop::DesktopState;
use crate::ui::start_menu::{
    ShutdownModalAction, ShutdownModalState, ShutdownScreenState, StartMenuOutcome, StartMenuState,
};
use crate::ui::theme::{apply_appearance, apply_retro_theme};
use crate::ui::toolchest::{show_taskbar, ToolchestState};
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
    shutdown_screen: ShutdownScreenState,
    apps: AppRegistry,
    assistant: BigAssistant,
}

impl BigOsApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let app = Self::build_fresh_session(false, None, None, None);
        apply_retro_theme(&cc.egui_ctx, &app.kernel.appearance);
        app
    }

    fn build_fresh_session(
        is_restart: bool,
        persisted_appearance: Option<SystemAppearance>,
        persisted_apps: Option<InstalledAppsRegistry>,
        persisted_games: Option<GamesSaveData>,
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
            shutdown_screen: ShutdownScreenState::default(),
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

        *self = Self::build_fresh_session(true, saved_appearance, saved_apps, saved_games);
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

        // Modo econômico sob demanda no desktop (atualiza mais rápido se houver e-mails agendados)
        if self.kernel.scheduled_emails.is_empty() {
            ctx.request_repaint_after(Duration::from_secs(1));
        } else {
            ctx.request_repaint_after(Duration::from_millis(250));
        }
        self.kernel.update_idle(dt, user_active);
        self.kernel.update_scheduled_emails(dt);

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

            self.assistant.on_events(&frame_events);

            if let Some(engine) = self.scripts.as_mut() {
                engine.sync_games_save(&self.kernel.games_save);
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
