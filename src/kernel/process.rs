/// Identificador único de uma janela/processo interno do BigOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(pub u64);

/// Tipo de aplicativo associado a uma janela interna do BigOS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppKind {
    Terminal,
    FileManager { initial_dir: String },
    Notepad { file_path: String },
    MailClient,
    BbsClient,
    BigoBrowser,
    Minesweeper,
    Snake,
    BigArcade { script_path: String },
    Antivirus,
    ResourceMonitor,
    MusicPlayer,
    BigDev,
    MagicWord,
    WorkOrders,
    Finance,
    Settings,
    Assistant,
    About,
}

impl AppKind {
    pub fn file_manager_home() -> Self {
        Self::FileManager {
            initial_dir: "/home/usuario".to_string(),
        }
    }

    pub fn default_title(&self) -> String {
        match self {
            AppKind::Terminal => "Terminal - bigsh".to_string(),
            AppKind::FileManager { initial_dir } => format!("Arquivos - {initial_dir}"),
            AppKind::Notepad { file_path } => {
                let name = file_path.rsplit('/').next().unwrap_or(file_path);
                format!("Notas - {name}")
            }
            AppKind::Settings => "Painel de Controle - Aparencia".to_string(),
            AppKind::MailClient => "BigMail - Correio Eletronico".to_string(),
            AppKind::BbsClient => "BBBS Terminal - 14400 bps".to_string(),
            AppKind::BigoBrowser => "BigoBrowser 1.0 - Bigode Wide Web".to_string(),
            AppKind::Minesweeper => "Campo Minado do Bigode".to_string(),
            AppKind::Snake => "BigSnake 97".to_string(),
            AppKind::BigArcade { script_path } => {
                let name = script_path.rsplit('/').next().unwrap_or(script_path);
                format!("BigArcade - {name}")
            }
            AppKind::Antivirus => "BigDefender 97 - Antivirus".to_string(),
            AppKind::ResourceMonitor => "BigMonitor 97 - Monitor de Recursos".to_string(),
            AppKind::MusicPlayer => "BigAmp 97 - Chiptune Player".to_string(),
            AppKind::BigDev => "BigDev Studio 97".to_string(),
            AppKind::MagicWord => "System Security Interface — v4.0.5".to_string(),
            AppKind::WorkOrders => "Minhas Demandas - Quadro de Tarefas".to_string(),
            AppKind::Finance => "BigMoney 97 - Gestao Financeira".to_string(),
            AppKind::Assistant => "Big - Assistente Virtual".to_string(),
            AppKind::About => "Sobre o BigOS".to_string(),
        }
    }

    pub fn default_size(&self) -> [f32; 2] {
        match self {
            AppKind::Terminal => [540.0, 340.0],
            AppKind::FileManager { .. } => [480.0, 330.0],
            AppKind::Notepad { .. } => [500.0, 360.0],
            AppKind::Settings => [560.0, 440.0],
            AppKind::MailClient => [680.0, 460.0],
            AppKind::BbsClient => [660.0, 460.0],
            AppKind::BigoBrowser => [640.0, 440.0],
            AppKind::Minesweeper => [340.0, 415.0],
            AppKind::Snake => [460.0, 480.0],
            AppKind::BigArcade { .. } => [520.0, 445.0],
            AppKind::Antivirus => [620.0, 455.0],
            AppKind::ResourceMonitor => [560.0, 425.0],
            AppKind::MusicPlayer => [438.0, 420.0],
            AppKind::BigDev => [820.0, 520.0],
            AppKind::MagicWord => [580.0, 440.0],
            AppKind::WorkOrders => [580.0, 420.0],
            AppKind::Finance => [680.0, 465.0],
            AppKind::Assistant => [430.0, 380.0],
            AppKind::About => [390.0, 260.0],
        }
    }

    pub fn process_name(&self) -> &'static str {
        match self {
            AppKind::Terminal => "bigsh",
            AppKind::FileManager { .. } => "bigfm",
            AppKind::Notepad { .. } => "bignote",
            AppKind::Settings => "bigstyle",
            AppKind::MailClient => "bigmail",
            AppKind::BbsClient => "bbbs",
            AppKind::BigoBrowser => "bigobrowser",
            AppKind::Minesweeper => "big_mines",
            AppKind::Snake => "big_snake",
            AppKind::BigArcade { .. } => "bigarcade",
            AppKind::Antivirus => "bigdefender",
            AppKind::ResourceMonitor => "bigmonitor",
            AppKind::MusicPlayer => "bigamp",
            AppKind::BigDev => "bigdev",
            AppKind::MagicWord => "magicword",
            AppKind::WorkOrders => "bigtasks",
            AppKind::Finance => "bigmoney",
            AppKind::Assistant => "big-assistant",
            AppKind::About => "big-about",
        }
    }
}

/// Estado de uma janela/processo gerenciado pelo Kernel.
#[derive(Debug, Clone)]
pub struct WindowState {
    pub id: WindowId,
    pub pid: u32,
    pub title: String,
    pub app: AppKind,
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub min_size: [f32; 2],
    pub minimized: bool,
    pub z_index: u64,
}

/// Gerenciador de processos e janelas internas do BigOS.
#[derive(Debug)]
pub struct ProcessManager {
    windows: Vec<WindowState>,
    next_id: u64,
    next_pid: u32,
    next_z: u64,
    cascade_step: u32,
    focused: Option<WindowId>,
}

impl Default for ProcessManager {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            windows: Vec::new(),
            next_id: 1,
            next_pid: 100,
            next_z: 1,
            cascade_step: 0,
            focused: None,
        }
    }

    /// Abre um aplicativo (ou foca a janela existente caso seja singleton como Assistant/About).
    pub fn spawn(&mut self, app: AppKind) -> WindowId {
        if matches!(
            app,
            AppKind::Assistant
                | AppKind::About
                | AppKind::Settings
                | AppKind::MailClient
                | AppKind::BbsClient
                | AppKind::BigoBrowser
                | AppKind::Minesweeper
                | AppKind::Snake
                | AppKind::Antivirus
                | AppKind::ResourceMonitor
                | AppKind::MusicPlayer
                | AppKind::BigDev
                | AppKind::MagicWord
                | AppKind::WorkOrders
                | AppKind::Finance
        ) {
            if let Some(existing_id) = self.windows.iter().find(|w| w.app == app).map(|w| w.id) {
                self.restore_and_focus(existing_id);
                return existing_id;
            }
        }

        if let AppKind::BigArcade { ref script_path } = app {
            if let Some(existing_id) = self
                .windows
                .iter()
                .find(|w| matches!(&w.app, AppKind::BigArcade { script_path: p } if p == script_path))
                .map(|w| w.id)
            {
                self.restore_and_focus(existing_id);
                return existing_id;
            }
        }

        if let AppKind::Notepad { ref file_path } = app {
            if let Some(existing_id) = self
                .windows
                .iter()
                .find(|w| matches!(&w.app, AppKind::Notepad { file_path: p } if p == file_path))
                .map(|w| w.id)
            {
                self.restore_and_focus(existing_id);
                return existing_id;
            }
        }

        let id = WindowId(self.next_id);
        self.next_id += 1;

        let pid = self.next_pid;
        self.next_pid += 1;

        let z_index = self.next_z;
        self.next_z += 1;

        let offset = (self.cascade_step % 6) as f32 * 28.0;
        self.cascade_step = self.cascade_step.wrapping_add(1);

        let pos = [220.0 + offset, 48.0 + offset];
        let size = app.default_size();

        let state = WindowState {
            id,
            pid,
            title: app.default_title(),
            app,
            pos,
            size,
            min_size: [260.0, 180.0],
            minimized: false,
            z_index,
        };

        self.windows.push(state);
        self.focused = Some(id);
        id
    }

    pub fn focus(&mut self, id: WindowId) {
        if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
            win.minimized = false;
            win.z_index = self.next_z;
            self.next_z += 1;
            self.focused = Some(id);
        }
    }

    pub fn restore_and_focus(&mut self, id: WindowId) {
        self.focus(id);
    }

    pub fn toggle_minimize(&mut self, id: WindowId) {
        if let Some(win) = self.windows.iter_mut().find(|w| w.id == id) {
            win.minimized = !win.minimized;
            if win.minimized {
                if self.focused == Some(id) {
                    self.focused = self.topmost_visible_id();
                }
            } else {
                win.z_index = self.next_z;
                self.next_z += 1;
                self.focused = Some(id);
            }
        }
    }

    pub fn close(&mut self, id: WindowId) {
        self.windows.retain(|w| w.id != id);
        if self.focused == Some(id) {
            self.focused = self.topmost_visible_id();
        }
    }

    pub fn arrange_cascade(&mut self) {
        for (idx, win) in self.windows.iter_mut().enumerate() {
            let offset = (idx % 7) as f32 * 28.0;
            win.pos = [210.0 + offset, 44.0 + offset];
            win.minimized = false;
        }
    }

    pub fn focused(&self) -> Option<WindowId> {
        self.focused
    }

    pub fn windows(&self) -> &[WindowState] {
        &self.windows
    }

    pub fn window_mut(&mut self, id: WindowId) -> Option<&mut WindowState> {
        self.windows.iter_mut().find(|w| w.id == id)
    }

    /// Retorna os IDs das janelas visíveis ordenados do fundo para o topo (Z-order).
    pub fn visible_ids_sorted(&self) -> Vec<WindowId> {
        let mut visible: Vec<&WindowState> = self.windows.iter().filter(|w| !w.minimized).collect();
        visible.sort_by_key(|w| w.z_index);
        visible.into_iter().map(|w| w.id).collect()
    }

    fn topmost_visible_id(&self) -> Option<WindowId> {
        self.windows
            .iter()
            .filter(|w| !w.minimized)
            .max_by_key(|w| w.z_index)
            .map(|w| w.id)
    }
}
