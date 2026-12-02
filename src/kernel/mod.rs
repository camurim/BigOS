pub mod config;
pub mod events;
pub mod process;
pub mod scripting;
pub mod vfs;

use config::{SystemAppearance, APPEARANCE_VFS_PATH};
use events::{EventBus, KernelEvent, SystemCommand};
use process::{AppKind, ProcessManager, WindowId};
use vfs::{VfsError, VirtualFileSystem};

const IDLE_TICK_INTERVAL_SECS: f64 = 30.0;

/// Núcleo simulado central do BigOS (`BigKernel`).
/// Coordena EventBus, VFS isolado em memória, gerenciador de processos/janelas
/// e contador de ociosidade para futuros gatilhos narrativos.
pub struct BigKernel {
    pub events: EventBus,
    pub vfs: VirtualFileSystem,
    pub processes: ProcessManager,
    pub appearance: SystemAppearance,
    pub system_log: Vec<String>,
    idle_seconds: f64,
    next_idle_threshold: f64,
}

impl Default for BigKernel {
    fn default() -> Self {
        Self::new()
    }
}

impl BigKernel {
    pub fn new() -> Self {
        let vfs = VirtualFileSystem::new();
        let appearance = vfs
            .read_file(APPEARANCE_VFS_PATH)
            .ok()
            .and_then(|json| SystemAppearance::from_json(&json).ok())
            .unwrap_or_default();

        let mut kernel = Self {
            events: EventBus::new(),
            vfs,
            processes: ProcessManager::new(),
            appearance,
            system_log: vec![
                "[BOOT] BigKernel 0.1.0 inicializado.".to_string(),
                "[VFS]  Sistema de arquivos virtual montado em '/'.".to_string(),
                "[BUS]  Barramento centralizado de eventos ativo.".to_string(),
                "[WM]   Gerenciador de janelas 4Dwm/CDE pronto.".to_string(),
            ],
            idle_seconds: 0.0,
            next_idle_threshold: IDLE_TICK_INTERVAL_SECS,
        };

        // Abre LEIA-ME.txt inicialmente no desktop retrô.
        let initial_app = AppKind::Notepad {
            file_path: "/home/usuario/LEIA-ME.txt".to_string(),
        };
        let win_id = kernel.processes.spawn(initial_app.clone());
        kernel.events.emit(KernelEvent::AppOpened {
            window_id: win_id,
            app: initial_app,
        });

        kernel
    }

    /// Envia um comando de sistema ao `BigKernel`.
    pub fn dispatch(&mut self, command: SystemCommand) {
        self.events.dispatch(command);
    }

    /// Emite um evento de domínio no barramento centralizado.
    pub fn emit(&mut self, event: KernelEvent) {
        self.events.emit(event);
    }

    /// Lê um arquivo do VFS e emite automaticamente `FileRead` ou `FileAccessDenied`.
    pub fn read_vfs_file(&mut self, path: &str) -> Result<String, VfsError> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        match self.vfs.read_file(&normalized) {
            Ok(content) => {
                self.events.emit(KernelEvent::FileRead {
                    path: normalized,
                    success: true,
                });
                Ok(content)
            }
            Err(err) => {
                if matches!(err, VfsError::Locked { .. } | VfsError::ReadOnly(_)) {
                    self.events.emit(KernelEvent::FileAccessDenied {
                        path: normalized.clone(),
                        reason: err.to_string(),
                    });
                }
                self.events.emit(KernelEvent::FileRead {
                    path: normalized,
                    success: false,
                });
                Err(err)
            }
        }
    }

    /// Escreve em um arquivo do VFS e emite `FileWritten` ou `FileAccessDenied`.
    pub fn write_vfs_file(&mut self, path: &str, content: &str) -> Result<(), VfsError> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        match self.vfs.write_file(&normalized, content) {
            Ok(()) => {
                self.system_log
                    .push(format!("[VFS]  Arquivo salvo: {normalized}"));
                self.events
                    .emit(KernelEvent::FileWritten { path: normalized });
                Ok(())
            }
            Err(err) => {
                if matches!(err, VfsError::Locked { .. } | VfsError::ReadOnly(_)) {
                    self.events.emit(KernelEvent::FileAccessDenied {
                        path: normalized,
                        reason: err.to_string(),
                    });
                }
                Err(err)
            }
        }
    }

    /// Cria um diretório no VFS e emite `FileAccessDenied` caso bloqueado por permissão.
    pub fn create_vfs_dir(&mut self, path: &str) -> Result<(), VfsError> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        match self.vfs.create_dir(&normalized) {
            Ok(()) => {
                self.system_log
                    .push(format!("[VFS]  Diretorio criado: {normalized}"));
                self.events
                    .emit(KernelEvent::FileWritten { path: normalized });
                Ok(())
            }
            Err(err) => {
                if matches!(err, VfsError::Locked { .. } | VfsError::ReadOnly(_)) {
                    self.events.emit(KernelEvent::FileAccessDenied {
                        path: normalized,
                        reason: err.to_string(),
                    });
                }
                Err(err)
            }
        }
    }

    /// Remove um nó do VFS e emite `FileDeleted` ou `FileAccessDenied`.
    pub fn delete_vfs_path(&mut self, path: &str) -> Result<(), VfsError> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        match self.vfs.delete(&normalized) {
            Ok(()) => {
                self.system_log
                    .push(format!("[VFS]  Removido: {normalized}"));
                self.events.emit(KernelEvent::FileDeleted {
                    path: normalized,
                    success: true,
                });
                Ok(())
            }
            Err(err) => {
                if matches!(err, VfsError::Locked { .. } | VfsError::ReadOnly(_)) {
                    self.events.emit(KernelEvent::FileAccessDenied {
                        path: normalized.clone(),
                        reason: err.to_string(),
                    });
                }
                self.events.emit(KernelEvent::FileDeleted {
                    path: normalized,
                    success: false,
                });
                Err(err)
            }
        }
    }

    /// Tenta desbloquear um arquivo protegido do VFS.
    pub fn unlock_vfs_path(&mut self, path: &str, password: &str) -> Result<(), VfsError> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        match self.vfs.unlock(&normalized, password) {
            Ok(()) => {
                self.system_log
                    .push(format!("[SEC]  Desbloqueado: {normalized}"));
                self.events
                    .emit(KernelEvent::FileUnlocked { path: normalized });
                Ok(())
            }
            Err(err) => {
                self.events.emit(KernelEvent::FileAccessDenied {
                    path: normalized,
                    reason: err.to_string(),
                });
                Err(err)
            }
        }
    }

    /// Atualiza o temporizador de ociosidade com base no `dt` do frame e na atividade do usuário.
    pub fn update_idle(&mut self, dt_secs: f64, user_active: bool) {
        if user_active {
            self.idle_seconds = 0.0;
            self.next_idle_threshold = IDLE_TICK_INTERVAL_SECS;
            return;
        }

        self.idle_seconds += dt_secs.max(0.0);
        if self.idle_seconds >= self.next_idle_threshold {
            self.events.emit(KernelEvent::IdleTick {
                elapsed_secs: self.idle_seconds,
            });
            self.next_idle_threshold += IDLE_TICK_INTERVAL_SECS;
        }
    }

    /// Processa os comandos pendentes e promove os eventos do frame no `EventBus`.
    /// Retorna os IDs das janelas efetivamente fechadas neste ciclo.
    pub fn tick(&mut self) -> Vec<WindowId> {
        let mut closed_windows = Vec::new();
        for command in self.events.drain_commands() {
            match command {
                SystemCommand::OpenApp(app) => {
                    let name = app.process_name();
                    let id = self.processes.spawn(app.clone());
                    self.system_log
                        .push(format!("[PROC] Iniciado '{name}' (win #{})", id.0));
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app,
                    });
                }
                SystemCommand::OpenFile(path) => {
                    let normalized = VirtualFileSystem::normalize_path("/", &path);
                    let app = AppKind::Notepad {
                        file_path: normalized.clone(),
                    };
                    let id = self.processes.spawn(app.clone());
                    self.system_log
                        .push(format!("[VFS]  Aberto '{normalized}' (win #{})", id.0));
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app,
                    });
                }
                SystemCommand::OpenFileManagerAt(dir) => {
                    let normalized = VirtualFileSystem::normalize_path("/", &dir);
                    let app = AppKind::FileManager {
                        initial_dir: normalized.clone(),
                    };
                    let id = self.processes.spawn(app.clone());
                    self.system_log.push(format!(
                        "[VFS]  Explorador aberto em '{normalized}' (win #{})",
                        id.0
                    ));
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app,
                    });
                }
                SystemCommand::RequestShutdown => {
                    self.system_log
                        .push("[SYS]  Solicitacao de desligamento recebida.".to_string());
                    self.events.emit(KernelEvent::ShutdownRequested);
                }
                SystemCommand::ApplyAppearance(new_appearance) => {
                    let theme_name = new_appearance.theme_name.clone();
                    let is_ugly = new_appearance.is_ugly();
                    self.appearance = new_appearance;
                    if let Ok(json) = self.appearance.to_json() {
                        let _ = self.vfs.write_system_file(APPEARANCE_VFS_PATH, &json);
                    }
                    self.system_log.push(format!(
                        "[CFG]  Aparencia atualizada para '{theme_name}' (salvo em {APPEARANCE_VFS_PATH})."
                    ));
                    self.events.emit(KernelEvent::AppearanceChanged {
                        theme_name,
                        is_ugly,
                    });
                }
                SystemCommand::CloseWindow(id) => {
                    if let Some(app) = self
                        .processes
                        .windows()
                        .iter()
                        .find(|w| w.id == id)
                        .map(|w| w.app.clone())
                    {
                        self.events.emit(KernelEvent::WindowCloseAttempted {
                            window_id: id,
                            app,
                            allowed: true,
                        });
                    }
                    self.processes.close(id);
                    closed_windows.push(id);
                    self.system_log
                        .push(format!("[PROC] Janela #{} encerrada.", id.0));
                }
                SystemCommand::FocusWindow(id) => {
                    self.processes.focus(id);
                }
                SystemCommand::ToggleMinimizeWindow(id) => {
                    self.processes.toggle_minimize(id);
                }
                SystemCommand::ArrangeWindows => {
                    self.processes.arrange_cascade();
                    self.system_log
                        .push("[WM]   Janelas reorganizadas em cascata.".to_string());
                }
                SystemCommand::Log(msg) => {
                    self.system_log.push(msg);
                }
            }
        }

        // Promove eventos emitidos para o snapshot do frame atual
        self.events.flush_frame();
        closed_windows
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_bus_delivers_events_per_frame_without_coupling() {
        let mut kernel = BigKernel::new();
        kernel.dispatch(SystemCommand::OpenApp(AppKind::Terminal));
        kernel.tick();

        assert!(kernel.events.frame_events().iter().any(|ev| matches!(
            ev,
            KernelEvent::AppOpened {
                app: AppKind::Terminal,
                ..
            }
        )));

        // Próximo frame sem novos eventos limpa frame_events mas mantém histórico
        kernel.tick();
        assert!(kernel.events.frame_events().is_empty());
        assert!(!kernel.events.history().is_empty());
    }

    #[test]
    fn idle_tick_emits_after_threshold() {
        let mut kernel = BigKernel::new();
        kernel.tick(); // limpa evento de boot

        kernel.update_idle(31.0, false);
        kernel.tick();

        assert!(kernel
            .events
            .frame_events()
            .iter()
            .any(|ev| matches!(ev, KernelEvent::IdleTick { .. })));
    }
}
