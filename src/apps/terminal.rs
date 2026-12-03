use egui::{Color32, CornerRadius, Frame, Key, RichText, ScrollArea, TextEdit, Ui, Vec2};

use crate::assistant::engine;
use crate::kernel::events::KernelEvent;
use crate::kernel::vfs::VirtualFileSystem;
use crate::kernel::BigKernel;
use crate::ui::theme::{draw_bevel_rect, palette, retro_button};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PhosphorMode {
    Green,
    Amber,
}

impl PhosphorMode {
    fn text_color(self) -> Color32 {
        match self {
            PhosphorMode::Green => palette::TERMINAL_FG,
            PhosphorMode::Amber => palette::ACCENT_AMBER,
        }
    }

    fn prompt_color(self) -> Color32 {
        match self {
            PhosphorMode::Green => palette::TERMINAL_PROMPT,
            PhosphorMode::Amber => Color32::from_rgb(245, 204, 110),
        }
    }
}

/// Estado de uma instância do Terminal (`bigsh`).
pub struct TerminalState {
    cwd: String,
    input: String,
    lines: Vec<String>,
    command_history: Vec<String>,
    history_cursor: Option<usize>,
    draft_input: String,
    phosphor: PhosphorMode,
    praise_count: u32,
}

impl Default for TerminalState {
    fn default() -> Self {
        Self {
            cwd: "/home/usuario".to_string(),
            input: String::new(),
            lines: vec![
                "BigOS Console (bigsh) v0.1.0 — CRT Phosphor Terminal".to_string(),
                "Digite 'help', 'neofetch', 'ls -a /sys' ou 'elogiar-big'.".to_string(),
                "Use as setas Cima/Baixo para navegar no historico de comandos.".to_string(),
                String::new(),
            ],
            command_history: Vec::new(),
            history_cursor: None,
            draft_input: String::new(),
            phosphor: PhosphorMode::Green,
            praise_count: 0,
        }
    }
}

impl TerminalState {
    fn prompt_string(&self) -> String {
        let display_dir = if self.cwd == "/home/usuario" {
            "~".to_string()
        } else if let Some(rest) = self.cwd.strip_prefix("/home/usuario/") {
            format!("~/{rest}")
        } else {
            self.cwd.clone()
        };
        format!("bigos@root:{display_dir}$")
    }

    pub fn show(&mut self, ui: &mut Ui, kernel: &mut BigKernel) {
        // Barra superior compacta do console (seletor de fósforo CRT)
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CRT:")
                    .small()
                    .color(palette::TEXT_MUTED),
            );
            if retro_button(
                ui,
                "Verde",
                Vec2::new(56.0, 18.0),
                self.phosphor == PhosphorMode::Green,
            )
            .clicked()
            {
                self.phosphor = PhosphorMode::Green;
            }
            if retro_button(
                ui,
                "Ambar",
                Vec2::new(56.0, 18.0),
                self.phosphor == PhosphorMode::Amber,
            )
            .clicked()
            {
                self.phosphor = PhosphorMode::Amber;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    RichText::new(format!("hist: {}", self.command_history.len()))
                        .small()
                        .color(palette::TEXT_MUTED),
                );
            });
        });

        ui.add_space(3.0);

        let avail = ui.available_size();
        let output_h = (avail.y - 34.0).max(80.0);

        let (screen_rect, _) =
            ui.allocate_exact_size(Vec2::new(avail.x, output_h), egui::Sense::hover());
        draw_bevel_rect(ui.painter(), screen_rect, palette::TERMINAL_BG, false, true);

        let inner_rect = screen_rect.shrink(6.0);
        let mut screen_ui = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(inner_rect)
                .layout(egui::Layout::top_down(egui::Align::LEFT)),
        );
        screen_ui.set_clip_rect(inner_rect);

        let fg = self.phosphor.text_color();
        let prompt_fg = self.phosphor.prompt_color();

        ScrollArea::vertical()
            .stick_to_bottom(true)
            .auto_shrink([false, false])
            .show(&mut screen_ui, |ui| {
                for line in &self.lines {
                    let color = if line.starts_with("bigos@root:") {
                        prompt_fg
                    } else {
                        fg
                    };
                    ui.label(RichText::new(line).monospace().color(color));
                }
            });

        ui.add_space(4.0);

        let mut submit = false;
        let prompt = self.prompt_string();

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(&prompt)
                    .monospace()
                    .strong()
                    .color(palette::TITLE_ACTIVE),
            );

            let input_width = (ui.available_width() - 68.0).max(80.0);
            let resp = Frame::NONE
                .fill(palette::TERMINAL_BG)
                .corner_radius(CornerRadius::ZERO)
                .stroke(egui::Stroke::new(1.0_f32, palette::BEVEL_SHADOW))
                .show(ui, |ui| {
                    ui.add_sized(
                        Vec2::new(input_width, 22.0),
                        TextEdit::singleline(&mut self.input)
                            .frame(false)
                            .text_color(fg)
                            .font(egui::TextStyle::Monospace),
                    )
                })
                .inner;

            // Navegação no histórico de comandos com as setas Cima/Baixo
            if resp.has_focus() {
                if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                    self.navigate_history_up();
                } else if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    self.navigate_history_down();
                }
            }

            if resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
                submit = true;
                resp.request_focus();
            }

            if retro_button(ui, "Exec", Vec2::new(56.0, 22.0), false).clicked() {
                submit = true;
            }
        });

        if submit {
            let cmd = self.input.trim().to_string();
            self.input.clear();
            self.history_cursor = None;
            self.draft_input.clear();

            if !cmd.is_empty() {
                if self.command_history.last().map(String::as_str) != Some(cmd.as_str()) {
                    self.command_history.push(cmd.clone());
                }
                self.lines.push(format!("{prompt} {cmd}"));
                self.execute(&cmd, kernel);
            }
        }
    }

    fn navigate_history_up(&mut self) {
        if self.command_history.is_empty() {
            return;
        }
        match self.history_cursor {
            None => {
                self.draft_input = self.input.clone();
                let last = self.command_history.len() - 1;
                self.history_cursor = Some(last);
                self.input = self.command_history[last].clone();
            }
            Some(idx) if idx > 0 => {
                let next = idx - 1;
                self.history_cursor = Some(next);
                self.input = self.command_history[next].clone();
            }
            Some(_) => {}
        }
    }

    fn navigate_history_down(&mut self) {
        let Some(idx) = self.history_cursor else {
            return;
        };
        if idx + 1 < self.command_history.len() {
            let next = idx + 1;
            self.history_cursor = Some(next);
            self.input = self.command_history[next].clone();
        } else {
            self.history_cursor = None;
            self.input = self.draft_input.clone();
        }
    }

    fn execute(&mut self, raw: &str, kernel: &mut BigKernel) {
        let mut parts = raw.split_whitespace();
        let Some(cmd) = parts.next() else {
            return;
        };
        let rest: Vec<&str> = parts.collect();
        let args_owned: Vec<String> = rest.iter().map(|s| (*s).to_string()).collect();
        let mut success = true;

        match cmd {
            "help" => {
                self.lines.push("Comandos disponiveis no bigsh:".to_string());
                self.lines.push("  help                  - Exibe esta ajuda".to_string());
                self.lines.push("  ls [-a] [dir]         - Lista VFS (-a inclui ocultos)".to_string());
                self.lines.push("  cd <dir>              - Muda de diretorio".to_string());
                self.lines.push("  pwd                   - Mostra diretorio atual".to_string());
                self.lines.push("  cat <arquivo>         - Le arquivo do VFS".to_string());
                self.lines.push("  mkdir <pasta>         - Cria diretorio no VFS".to_string());
                self.lines.push("  touch <arquivo>       - Cria arquivo vazio no VFS".to_string());
                self.lines.push("  rm <caminho>          - Remove arquivo/pasta vazia".to_string());
                self.lines.push("  stat <caminho>        - Mostra metadados e permissoes".to_string());
                self.lines.push("  unlock <arq> <senha>  - Desbloqueia arquivo protegido".to_string());
                self.lines.push("  whoami                - Identifica o usuario atual".to_string());
                self.lines.push("  neofetch              - Especificacoes da estacao BigOS".to_string());
                self.lines.push("  elogiar-big           - Envia um elogio oficial ao Big".to_string());
                self.lines.push("  tour                  - Abre o tutorial interativo BigTour 97".to_string());
                self.lines.push("  bigobrowser           - Abre o BigoBrowser 1.0 (se instalado)".to_string());
                self.lines.push("  play <arq.bgame>      - Executa minigame Lua no BigArcade".to_string());
                self.lines.push("  ps / logs / events    - Processos, logs e EventBus".to_string());
                self.lines.push("  vfs-json              - Serializa o VFS em JSON".to_string());
                self.lines.push("  clear                 - Limpa a tela do console".to_string());
            }
            "pwd" => {
                self.lines.push(self.cwd.clone());
            }
            "tour" => {
                self.lines
                    .push("Iniciando BigTour 97 — Tutorial Interativo do BigOS...".to_string());
                kernel.dispatch(crate::kernel::events::SystemCommand::StartTutorial);
            }
            "whoami" => {
                self.lines.push(
                    "root (tecnicamente voce, mas o Big discorda no EventBus)".to_string(),
                );
            }
            "neofetch" => {
                let proc_count = kernel.processes.windows().len();
                let ev_count = kernel.events.history().len();
                let art = [
                    "  +---------------+   bigos@root",
                    "  |  ____  _      |   ----------------------------",
                    "  | | __ )(_) __ _|   OS:      BigOS 0.1.0 (Edicao 1995)",
                    "  | |  _ \\| |/ _` |   Kernel:  BigKernel Rust (0% C, 100% Ego)",
                    "  | | |_) | | (_| |   WM:      4Dwm-CDE (rounding = 0.0px)",
                    "  | |____/|_|\\__, |   CPU:     MIPS R4400 Turbinado @ 150MHz",
                    "  |          |___/|   GPU:     RealityEngine CRT Phosphor",
                    "  +---------------+   RAM:     64 MB ECC (32 MB reservados pro Big)",
                ];
                for line in art {
                    self.lines.push(line.to_string());
                }
                self.lines.push(format!(
                    "                      Procs:   {proc_count} ativos | Eventos: {ev_count}"
                ));
                self.lines.push(
                    "                      Tema:    Cinza Ardosia & Azul Petroleo 90s".to_string(),
                );
            }
            "elogiar-big" => {
                self.praise_count += 1;
                let msg = match self.praise_count {
                    1 => "Elogio #1 protocolado no BigKernel. O ego do Big aumentou em +15%.",
                    2 => "Elogio #2 registrado. O Big agora esta considerando te promover a estagiario senior.",
                    _ => "Elogio recebido novamente. O Big sorriu em 8 bits (e salvou isso no EventBus).",
                };
                self.lines.push(msg.to_string());
            }
            "ls" => {
                let mut include_hidden = false;
                let mut target_arg: Option<&str> = None;
                for arg in &rest {
                    if *arg == "-a" || *arg == "--all" {
                        include_hidden = true;
                    } else {
                        target_arg = Some(arg);
                    }
                }
                let target = target_arg
                    .map(|p| VirtualFileSystem::normalize_path(&self.cwd, p))
                    .unwrap_or_else(|| self.cwd.clone());

                match kernel.vfs.list_dir(&target, include_hidden) {
                    Ok(entries) => {
                        if entries.is_empty() {
                            self.lines.push("(diretorio vazio)".to_string());
                        } else {
                            for e in entries {
                                let flags = e.metadata.permissions.flags_string();
                                if e.is_dir {
                                    self.lines.push(format!("[{flags}] [DIR]  {}/", e.name));
                                } else {
                                    self.lines.push(format!(
                                        "[{flags}] [FILE] {} ({} B)",
                                        e.name, e.size
                                    ));
                                }
                            }
                        }
                    }
                    Err(err) => {
                        success = false;
                        self.lines.push(format!("ls: {err}"));
                    }
                }
            }
            "cd" => {
                let target = rest.first().copied().unwrap_or("/home/usuario");
                let normalized = if target == "~" {
                    "/home/usuario".to_string()
                } else {
                    VirtualFileSystem::normalize_path(&self.cwd, target)
                };
                if kernel.vfs.exists_dir(&normalized) {
                    self.cwd = normalized;
                } else {
                    success = false;
                    self.lines
                        .push(format!("cd: diretorio nao encontrado: {normalized}"));
                }
            }
            "mkdir" => {
                if let Some(dir) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, dir);
                    match kernel.create_vfs_dir(&path) {
                        Ok(()) => self.lines.push(format!("Diretorio criado: {path}")),
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("mkdir: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: mkdir <diretorio>".to_string());
                }
            }
            "cat" => {
                if let Some(file) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, file);
                    match kernel.read_vfs_file(&path) {
                        Ok(content) => {
                            for line in content.lines() {
                                self.lines.push(line.to_string());
                            }
                        }
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("cat: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: cat <arquivo>".to_string());
                }
            }
            "stat" => {
                if let Some(target) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, target);
                    match kernel.vfs.stat(&path) {
                        Ok(st) => {
                            self.lines.push(format!("Caminho:    {}", st.path));
                            self.lines.push(format!(
                                "Tipo:       {}",
                                if st.is_dir { "Diretorio" } else { "Arquivo" }
                            ));
                            self.lines.push(format!("Tamanho:    {}", st.size));
                            self.lines.push(format!("Dono:       {}", st.metadata.owner));
                            self.lines.push(format!(
                                "Permissoes: {} (ro={}, hidden={}, locked={})",
                                st.metadata.permissions.flags_string(),
                                st.metadata.permissions.readonly,
                                st.metadata.permissions.hidden,
                                st.metadata.permissions.locked
                            ));
                            self.lines.push(format!("Modificado: {}", st.metadata.modified_at));
                        }
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("stat: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: stat <caminho>".to_string());
                }
            }
            "touch" => {
                if let Some(file) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, file);
                    match kernel.write_vfs_file(&path, "") {
                        Ok(()) => self.lines.push(format!("Arquivo criado: {path}")),
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("touch: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: touch <arquivo>".to_string());
                }
            }
            "rm" => {
                if let Some(target) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, target);
                    match kernel.delete_vfs_path(&path) {
                        Ok(()) => self.lines.push(format!("Removido: {path}")),
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("rm: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: rm <caminho>".to_string());
                }
            }
            "unlock" => {
                if rest.len() >= 2 {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, rest[0]);
                    let password = rest[1];
                    match kernel.unlock_vfs_path(&path, password) {
                        Ok(()) => {
                            self.lines.push(format!(
                                "Desbloqueado com sucesso: {path} (agora use 'cat {path}')"
                            ));
                        }
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("unlock: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: unlock <arquivo> <senha>".to_string());
                }
            }
            "vfs-json" => match kernel.vfs.to_json() {
                Ok(json) => {
                    self.lines.push(format!(
                        "VFS serializado em JSON ({} bytes). Amostra:",
                        json.len()
                    ));
                    for line in json.lines().take(12) {
                        self.lines.push(line.to_string());
                    }
                    self.lines.push("... (pronto para Save/Load)".to_string());
                }
                Err(err) => {
                    success = false;
                    self.lines.push(format!("vfs-json: {err}"));
                }
            },
            "echo" => {
                self.lines.push(rest.join(" "));
            }
            "logs" => {
                for entry in &kernel.system_log {
                    self.lines.push(entry.clone());
                }
            }
            "events" => {
                let hist = kernel.events.history();
                if hist.is_empty() {
                    self.lines.push("(nenhum evento no historico)".to_string());
                } else {
                    for ev in hist.iter().rev().take(10).rev() {
                        self.lines.push(format!("{ev:?}"));
                    }
                }
            }
            "uname" => {
                self.lines
                    .push("BigOS 0.1.0-rust (BigKernel + EventBus + VFS)".to_string());
            }
            "ps" => {
                self.lines.push("PID   NOME            ESTADO   TITULO".to_string());
                for win in kernel.processes.windows() {
                    let status = if win.minimized { "MIN" } else { "RUN" };
                    self.lines.push(format!(
                        "{:<5} {:<15} {:<8} {}",
                        win.pid,
                        win.app.process_name(),
                        status,
                        win.title
                    ));
                }
            }
            "big" => {
                let prompt = rest.join(" ");
                let (reply, command) = engine::respond(&prompt, kernel);
                if let Some(cmd_ev) = command {
                    kernel.dispatch(cmd_ev);
                }
                for line in reply.lines() {
                    self.lines.push(format!("[Big] {line}"));
                }
            }
            "bigobrowser" => {
                if kernel.installed_apps.is_installed("bigobrowser") {
                    kernel.dispatch(crate::kernel::events::SystemCommand::OpenApp(
                        crate::kernel::process::AppKind::BigoBrowser,
                    ));
                    self.lines
                        .push("Iniciando BigoBrowser 1.0 (bww://portal.bww)...".to_string());
                } else {
                    success = false;
                    self.lines.push(
                        "bigobrowser: aplicativo nao instalado! Baixe-o pela BBBS em [F] -> Internet & Rede."
                            .to_string(),
                    );
                }
            }
            "play" => {
                if let Some(file) = rest.first() {
                    let path = VirtualFileSystem::normalize_path(&self.cwd, file);
                    match kernel.vfs.stat(&path) {
                        Ok(st) if !st.is_dir => {
                            kernel.dispatch(crate::kernel::events::SystemCommand::RunBgame(
                                path.clone(),
                            ));
                            self.lines
                                .push(format!("Iniciando BigArcade Runtime para '{path}'..."));
                        }
                        Ok(_) => {
                            success = false;
                            self.lines
                                .push(format!("play: '{path}' e um diretorio, nao um .bgame."));
                        }
                        Err(err) => {
                            success = false;
                            self.lines.push(format!("play: {err}"));
                        }
                    }
                } else {
                    success = false;
                    self.lines.push("Uso: play <arquivo.bgame>".to_string());
                }
            }
            "clear" => {
                self.lines.clear();
            }
            other => {
                success = false;
                self.lines
                    .push(format!("bigsh: comando nao encontrado: '{other}' (use 'help')"));
            }
        }

        // Todo comando executado (válido ou inválido) dispara CommandExecuted no EventBus
        kernel.emit(KernelEvent::CommandExecuted {
            command: cmd.to_string(),
            args: args_owned,
            cwd: self.cwd.clone(),
            success,
        });
    }
}
