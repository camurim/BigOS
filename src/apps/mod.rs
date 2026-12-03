pub mod antivirus;
pub mod arcade_runtime;
pub mod bbs_client;
pub mod big_dev;
pub mod browser;
pub mod dev_basic;
pub mod dev_flow;
pub mod dev_rad;
pub mod file_manager;
pub mod finance;
pub mod games;
pub mod magic_word;
pub mod mail_client;
pub mod music_player;
pub mod notepad;
pub mod resource_monitor;
pub mod settings;
pub mod terminal;
pub mod work_orders;

use std::collections::HashMap;

use egui::{RichText, Ui, Vec2};

use crate::apps::antivirus::AntivirusState;
use crate::apps::arcade_runtime::BigArcadeState;
use crate::apps::bbs_client::BbsClientState;
use crate::apps::big_dev::BigDevState;
use crate::apps::browser::BigoBrowserState;
use crate::apps::file_manager::FileManagerState;
use crate::apps::finance::FinanceAppState;
use crate::apps::games::minesweeper::MinesweeperState;
use crate::apps::games::snake::SnakeState;
use crate::apps::magic_word::MagicWordState;
use crate::apps::mail_client::MailClientState;
use crate::apps::music_player::MusicPlayerState;
use crate::apps::notepad::NotepadState;
use crate::apps::resource_monitor::ResourceMonitorState;
use crate::apps::settings::SettingsState;
use crate::apps::terminal::TerminalState;
use crate::apps::work_orders::WorkOrdersState;
use crate::assistant::BigAssistant;
use crate::kernel::events::SystemCommand;
use crate::kernel::process::{AppKind, WindowId};
use crate::kernel::BigKernel;
use crate::ui::theme::{app_icon_texture, draw_bevel_rect, palette, retro_button};

/// Registro de estado dos aplicativos internos ativos por `WindowId`.
#[derive(Default)]
pub struct AppRegistry {
    terminals: HashMap<WindowId, TerminalState>,
    file_managers: HashMap<WindowId, FileManagerState>,
    notepads: HashMap<WindowId, NotepadState>,
    mail_clients: HashMap<WindowId, MailClientState>,
    bbs_clients: HashMap<WindowId, BbsClientState>,
    browsers: HashMap<WindowId, BigoBrowserState>,
    minesweepers: HashMap<WindowId, MinesweeperState>,
    snakes: HashMap<WindowId, SnakeState>,
    arcades: HashMap<WindowId, BigArcadeState>,
    antiviruses: HashMap<WindowId, AntivirusState>,
    resource_monitors: HashMap<WindowId, ResourceMonitorState>,
    music_players: HashMap<WindowId, MusicPlayerState>,
    big_devs: HashMap<WindowId, BigDevState>,
    magic_words: HashMap<WindowId, MagicWordState>,
    work_orders: HashMap<WindowId, WorkOrdersState>,
    finance_apps: HashMap<WindowId, FinanceAppState>,
    settings: HashMap<WindowId, SettingsState>,
}

impl AppRegistry {
    pub fn cleanup_closed(&mut self, closed: &[WindowId]) {
        for id in closed {
            self.terminals.remove(id);
            self.file_managers.remove(id);
            self.notepads.remove(id);
            self.mail_clients.remove(id);
            self.bbs_clients.remove(id);
            self.browsers.remove(id);
            self.minesweepers.remove(id);
            self.snakes.remove(id);
            self.arcades.remove(id);
            self.antiviruses.remove(id);
            self.resource_monitors.remove(id);
            self.music_players.remove(id);
            self.big_devs.remove(id);
            self.magic_words.remove(id);
            self.work_orders.remove(id);
            self.finance_apps.remove(id);
            self.settings.remove(id);
        }
    }

    pub fn show_app(
        &mut self,
        ui: &mut Ui,
        window_id: WindowId,
        app: &AppKind,
        is_focused: bool,
        kernel: &mut BigKernel,
        assistant: &mut BigAssistant,
    ) {
        match app {
            AppKind::Terminal => {
                let state = self.terminals.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::FileManager { initial_dir } => {
                let state = self
                    .file_managers
                    .entry(window_id)
                    .or_insert_with(|| FileManagerState::new_at(initial_dir.clone()));
                state.show(ui, kernel);
            }
            AppKind::Notepad { file_path } => {
                let state = self
                    .notepads
                    .entry(window_id)
                    .or_insert_with(|| NotepadState::open(file_path.clone(), kernel));
                state.show(ui, kernel);
            }
            AppKind::Settings => {
                let state = self
                    .settings
                    .entry(window_id)
                    .or_insert_with(|| SettingsState::from_kernel(kernel));
                state.show(ui, window_id, kernel);
            }
            AppKind::MailClient => {
                let state = self.mail_clients.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::BbsClient => {
                let state = self.bbs_clients.entry(window_id).or_default();
                state.show(ui, window_id, kernel);
            }
            AppKind::BigoBrowser => {
                let state = self.browsers.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::Minesweeper => {
                let state = self.minesweepers.entry(window_id).or_default();
                state.show(ui, is_focused, kernel);
            }
            AppKind::Snake => {
                let state = self.snakes.entry(window_id).or_default();
                state.show(ui, is_focused, kernel);
            }
            AppKind::BigArcade { script_path } => {
                let state = self
                    .arcades
                    .entry(window_id)
                    .or_insert_with(|| BigArcadeState::open(script_path.clone(), kernel));
                state.show(ui, is_focused, kernel);
            }
            AppKind::Antivirus => {
                let state = self.antiviruses.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::ResourceMonitor => {
                let state = self.resource_monitors.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::MusicPlayer => {
                let state = self.music_players.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::BigDev => {
                let state = self.big_devs.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::MagicWord => {
                let state = self.magic_words.entry(window_id).or_default();
                state.show(ui, is_focused, kernel);
            }
            AppKind::WorkOrders => {
                let state = self.work_orders.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::Finance => {
                let state = self.finance_apps.entry(window_id).or_default();
                state.show(ui, kernel);
            }
            AppKind::Assistant => {
                assistant.show(ui, kernel);
            }
            AppKind::About => {
                show_about_window(ui, window_id, kernel);
            }
        }
    }
}

fn show_about_window(ui: &mut Ui, window_id: WindowId, kernel: &mut BigKernel) {
    let banner_size = Vec2::new(ui.available_width(), 64.0);
    let (banner_rect, _) = ui.allocate_exact_size(banner_size, egui::Sense::hover());
    draw_bevel_rect(ui.painter(), banner_rect, palette::TITLE_ACTIVE, false, true);

    let mut text_x = banner_rect.left() + 12.0;
    if let Some(tex) = app_icon_texture(ui.ctx()) {
        let icon_rect = egui::Rect::from_min_size(
            egui::Pos2::new(banner_rect.left() + 8.0, banner_rect.top() + 8.0),
            Vec2::new(48.0, 48.0),
        );
        ui.painter().image(
            tex.id(),
            icon_rect,
            egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
            egui::Color32::WHITE,
        );
        text_x = icon_rect.right() + 12.0;
    }

    ui.painter().text(
        egui::Pos2::new(text_x, banner_rect.center().y - 9.0),
        egui::Align2::LEFT_CENTER,
        "BigOS 0.1.0",
        egui::FontId::new(16.0, egui::FontFamily::Monospace),
        palette::TEXT_LIGHT,
    );
    ui.painter().text(
        egui::Pos2::new(text_x, banner_rect.center().y + 11.0),
        egui::Align2::LEFT_CENTER,
        "Retro Workstation Environment (100% Rust)",
        egui::FontId::new(11.0, egui::FontFamily::Monospace),
        palette::BEVEL_LIGHT,
    );

    ui.add_space(8.0);
    ui.label("Inspirado em: SGI IRIX 4Dwm, CDE e Amiga Workbench.");
    ui.label("Arquitetura: kernel / ui / apps / assistant.");
    ui.label(format!(
        "Processos ativos: {}",
        kernel.processes.windows().len()
    ));
    ui.add_space(6.0);
    ui.label(
        RichText::new("Zero cantos arredondados. Bordas 3D chanfradas. Binario portavel.")
            .small()
            .color(palette::TEXT_MUTED),
    );

    ui.add_space(12.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if retro_button(ui, "Fechar", Vec2::new(72.0, 24.0), false).clicked() {
            kernel.dispatch(SystemCommand::CloseWindow(window_id));
        }
    });
}
