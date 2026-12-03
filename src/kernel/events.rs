use std::collections::VecDeque;

use crate::kernel::config::SystemAppearance;
use crate::kernel::process::{AppKind, WindowId};

const MAX_HISTORY: usize = 128;

/// Comandos de controle enviados ao `BigKernel` para alterar janelas ou estado do sistema.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum SystemCommand {
    OpenApp(AppKind),
    OpenFile(String),
    OpenFileManagerAt(String),
    RunBgame(String),
    PlayMusic(String),
    TriggerMagicWord {
        immediate_lock: bool,
        reason: String,
    },
    DismissMagicWord {
        method: String,
    },
    CloseWindow(WindowId),
    FocusWindow(WindowId),
    ToggleMinimizeWindow(WindowId),
    ArrangeWindows,
    RequestShutdown,
    RequestFactoryReset,
    StartTutorial,
    ApplyAppearance(SystemAppearance),
    Log(String),
}

/// Eventos de domínio emitidos no barramento centralizado do BigOS.
/// Qualquer módulo (Terminal, Apps, Assistente Big, futuro motor narrativo)
/// pode emitir e reagir a estes eventos a cada frame sem acoplamento direto.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum KernelEvent {
    AppOpened {
        window_id: WindowId,
        app: AppKind,
    },
    CommandExecuted {
        command: String,
        args: Vec<String>,
        cwd: String,
        success: bool,
    },
    FileRead {
        path: String,
        success: bool,
    },
    FileWritten {
        path: String,
    },
    FileDeleted {
        path: String,
        success: bool,
    },
    FileUnlocked {
        path: String,
    },
    FileAccessDenied {
        path: String,
        reason: String,
    },
    WindowCloseAttempted {
        window_id: WindowId,
        app: AppKind,
        allowed: bool,
    },
    IdleTick {
        elapsed_secs: f64,
    },
    ShutdownRequested,
    BigSummoned,
    CoffeeBreakChosen,
    SystemBooted {
        is_restart: bool,
    },
    AppearanceChanged {
        theme_name: String,
        is_ugly: bool,
    },
    EmailReceived {
        id: String,
        sender: String,
        subject: String,
    },
    EmailRead {
        id: String,
        subject: String,
        folder: String,
    },
    EmailReplied {
        id: String,
        choice_id: String,
        tone: String,
    },
    CustomEmailSent {
        to: String,
        subject: String,
        body: String,
    },
    AttachmentExtracted {
        filename: String,
        vfs_path: String,
    },
    BbsConnected,
    FileDownloaded {
        source: String,
        filename: String,
        vfs_path: String,
    },
    AppInstalled {
        app_id: String,
    },
    WebPageVisited {
        url: String,
        is_bww: bool,
    },
    BwwFormSubmitted {
        url: String,
        input: String,
    },
    ExternalDownloadBlocked {
        url: String,
    },
    GameStarted {
        game_id: String,
    },
    GameScoreUpdated {
        game_id: String,
        score: u32,
        level: u32,
    },
    GameMilestoneReached {
        game_id: String,
        milestone_id: String,
        value: u32,
    },
    GameOver {
        game_id: String,
        final_score: u32,
        won: bool,
    },
    BigCommentRequested {
        text: String,
    },
    AntivirusScanStarted {
        scan_type: String,
    },
    ThreatDetected {
        vfs_path: String,
        threat_id: String,
        threat_name: String,
    },
    ThreatResolved {
        vfs_path: String,
        threat_id: String,
        action: String,
    },
    ThreatRestored {
        vfs_path: String,
        threat_id: String,
    },
    VirusDefsUpdated {
        new_version: String,
    },
    AntivirusScanFinished,
    SystemOverloaded {
        cpu_percent: f32,
        ram_percent: f32,
        cause: String,
    },
    SystemLoadNormalized,
    ProcessKilled {
        pid: u32,
        process_name: String,
        was_narrative: bool,
    },
    ProcessKillBlocked {
        pid: u32,
        process_name: String,
    },
    MusicStarted {
        track_path: String,
        title: String,
    },
    MusicStopped {
        track_path: String,
        title: String,
    },
    MusicCueTriggered {
        track_path: String,
        title: String,
        cue_id: String,
        step: u32,
        payload: String,
    },
    DevChallengeOpened {
        challenge_id: String,
        tool: String,
    },
    DevChallengeSolved {
        challenge_id: String,
        lines_used: usize,
        cycles_used: usize,
    },
    DevChallengeFailed {
        challenge_id: String,
        reason: String,
    },
    MagicWordTriggered {
        reason: String,
    },
    MagicWordCloseBlocked {
        attempt: u32,
    },
    MagicWordEasterEgg {
        kind: String,
    },
    MagicWordDismissed {
        method: String,
    },
    TutorialStarted,
    TutorialCompleted {
        skipped: bool,
    },
    FundsReceived {
        sender: String,
        amount: f64,
        memo: String,
        new_balance: f64,
    },
    FundsSent {
        target_account: String,
        recipient: String,
        amount: f64,
        memo: String,
        new_balance: f64,
    },
    BillPaid {
        bill_id: String,
        creditor: String,
        amount: f64,
    },
    InsufficientFundsAttempted {
        attempted_amount: f64,
        current_balance: f64,
    },
    FactoryResetRequested,
}

/// Barramento de eventos centralizado (por frame) do `BigKernel`.
#[derive(Debug, Default)]
pub struct EventBus {
    pending_commands: VecDeque<SystemCommand>,
    pending_events: VecDeque<KernelEvent>,
    frame_events: Vec<KernelEvent>,
    history: VecDeque<KernelEvent>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    /// Enfileira um comando de sistema para ser processado pelo `BigKernel`.
    pub fn dispatch(&mut self, command: SystemCommand) {
        self.pending_commands.push_back(command);
    }

    /// Emite um evento de domínio que será visível aos ouvintes no próximo ciclo de entrega.
    pub fn emit(&mut self, event: KernelEvent) {
        self.pending_events.push_back(event);
    }

    /// Drena todos os comandos pendentes para execução pelo `BigKernel`.
    pub fn drain_commands(&mut self) -> Vec<SystemCommand> {
        self.pending_commands.drain(..).collect()
    }

    /// Promove os eventos pendentes para o buffer do frame atual (`frame_events`)
    /// e os arquiva no histórico circular.
    pub fn flush_frame(&mut self) {
        self.frame_events.clear();
        while let Some(ev) = self.pending_events.pop_front() {
            if self.history.len() >= MAX_HISTORY {
                self.history.pop_front();
            }
            self.history.push_back(ev.clone());
            self.frame_events.push(ev);
        }
    }

    /// Eventos entregues no frame atual (leitura compartilhada sem acoplamento).
    pub fn frame_events(&self) -> &[KernelEvent] {
        &self.frame_events
    }

    /// Histórico recente de eventos do sistema.
    pub fn history(&self) -> &VecDeque<KernelEvent> {
        &self.history
    }
}
