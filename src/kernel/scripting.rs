use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{Function, Lua, LuaOptions, RegistryKey, StdLib, Table};

use crate::kernel::events::KernelEvent;

/// Ações emitidas por scripts Lua (`mods/*.lua`) através da API `bigos.*`.
/// São coletadas e aplicadas de forma segura pelo `BigOsApp` / `BigKernel`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScriptAction {
    BigSay { text: String, mood: Option<String> },
    VfsWrite { path: String, content: String },
    ShowAlert { title: String, message: String },
    OpenFile(String),
    Log(String),
}

type CallbackMap = Rc<RefCell<HashMap<String, Vec<RegistryKey>>>>;
type ActionQueue = Rc<RefCell<Vec<ScriptAction>>>;

/// Motor de scripting Lua 5.4 (sandboxed e 100% vendored) do BigOS.
/// Permite estender o SO com histórias, missões e eventos em `./mods/*.lua`
/// sem recompilar o binário Rust.
pub struct ScriptEngine {
    lua: Lua,
    callbacks: CallbackMap,
    actions: ActionQueue,
    loaded_mods: Vec<String>,
}

impl ScriptEngine {
    pub fn new() -> Result<Self, String> {
        // Sandbox: apenas bibliotecas puras seguras (sem io, os, package ou debug)
        let safe_libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
        let lua = Lua::new_with(safe_libs, LuaOptions::default())
            .map_err(|e| format!("Falha ao inicializar VM Lua: {e}"))?;

        let callbacks: CallbackMap = Rc::new(RefCell::new(HashMap::new()));
        let actions: ActionQueue = Rc::new(RefCell::new(Vec::new()));

        let bigos_table = lua
            .create_table()
            .map_err(|e| format!("Falha ao criar tabela bigos: {e}"))?;

        // bigos.on_event(event_name, function(data) ... end)
        {
            let cbs = Rc::clone(&callbacks);
            let f = lua
                .create_function(move |lua, (event_name, func): (String, Function)| {
                    let key = lua.create_registry_value(func)?;
                    cbs.borrow_mut().entry(event_name).or_default().push(key);
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.on_event: {e}"))?;
            bigos_table
                .set("on_event", f)
                .map_err(|e| format!("Erro expondo bigos.on_event: {e}"))?;
        }

        // bigos.big_say(text, mood?)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, (text, mood): (String, Option<String>)| {
                    q.borrow_mut().push(ScriptAction::BigSay { text, mood });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.big_say: {e}"))?;
            bigos_table
                .set("big_say", f)
                .map_err(|e| format!("Erro expondo bigos.big_say: {e}"))?;
        }

        // bigos.vfs_write(path, content)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, (path, content): (String, String)| {
                    q.borrow_mut().push(ScriptAction::VfsWrite { path, content });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.vfs_write: {e}"))?;
            bigos_table
                .set("vfs_write", f)
                .map_err(|e| format!("Erro expondo bigos.vfs_write: {e}"))?;
        }

        // bigos.alert(title, message) e alias bigos.show_alert(title, message)
        {
            let q1 = Rc::clone(&actions);
            let f1 = lua
                .create_function(move |_, (title, message): (String, String)| {
                    q1.borrow_mut()
                        .push(ScriptAction::ShowAlert { title, message });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.alert: {e}"))?;
            bigos_table
                .set("alert", f1.clone())
                .map_err(|e| format!("Erro expondo bigos.alert: {e}"))?;
            bigos_table
                .set("show_alert", f1)
                .map_err(|e| format!("Erro expondo bigos.show_alert: {e}"))?;
        }

        // bigos.open_file(path)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, path: String| {
                    q.borrow_mut().push(ScriptAction::OpenFile(path));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.open_file: {e}"))?;
            bigos_table
                .set("open_file", f)
                .map_err(|e| format!("Erro expondo bigos.open_file: {e}"))?;
        }

        // bigos.log(message)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, message: String| {
                    q.borrow_mut().push(ScriptAction::Log(message));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.log: {e}"))?;
            bigos_table
                .set("log", f)
                .map_err(|e| format!("Erro expondo bigos.log: {e}"))?;
        }

        lua.globals()
            .set("bigos", bigos_table)
            .map_err(|e| format!("Erro registrando global bigos: {e}"))?;

        Ok(Self {
            lua,
            callbacks,
            actions,
            loaded_mods: Vec::new(),
        })
    }

    /// Resolve a pasta `mods/`: prioriza `mods/` ao lado do executável e,
    /// caso não exista (ex: durante `cargo run`), verifica `./mods` no diretório atual.
    pub fn discover_mods_dir() -> Option<PathBuf> {
        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let beside_exe = exe_dir.join("mods");
                if beside_exe.is_dir() {
                    return Some(beside_exe);
                }
            }
        }
        if let Ok(cwd) = std::env::current_dir() {
            let local_mods = cwd.join("mods");
            if local_mods.is_dir() {
                return Some(local_mods);
            }
        }
        None
    }

    /// Carrega todos os arquivos `.lua` da pasta `mods/` descoberta automaticamente.
    pub fn load_default_mods(&mut self) -> Vec<ScriptAction> {
        if let Some(dir) = Self::discover_mods_dir() {
            self.load_mods_from_dir(&dir)
        } else {
            Vec::new()
        }
    }

    /// Carrega todos os scripts `.lua` ordenados alfabeticamente de um diretório específico.
    pub fn load_mods_from_dir(&mut self, dir: &Path) -> Vec<ScriptAction> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Vec::new();
        };

        let mut lua_files: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("lua"))
            .collect();
        lua_files.sort();

        for path in lua_files {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("desconhecido.lua")
                .to_string();

            match std::fs::read_to_string(&path) {
                Ok(source) => {
                    if let Err(err) = self.eval_script(&name, &source) {
                        self.actions
                            .borrow_mut()
                            .push(ScriptAction::Log(format!("[LUA]  Erro em '{name}': {err}")));
                    } else {
                        self.loaded_mods.push(name.clone());
                        self.actions
                            .borrow_mut()
                            .push(ScriptAction::Log(format!("[LUA]  Mod carregado: {name}")));
                    }
                }
                Err(err) => {
                    self.actions.borrow_mut().push(ScriptAction::Log(format!(
                        "[LUA]  Falha ao ler '{name}': {err}"
                    )));
                }
            }
        }

        self.drain_actions()
    }

    /// Executa um script Lua diretamente na VM sandboxed.
    pub fn eval_script(&self, chunk_name: &str, source: &str) -> Result<(), String> {
        self.lua
            .load(source)
            .set_name(chunk_name)
            .exec()
            .map_err(|e| e.to_string())
    }

    /// Dispara os callbacks Lua registrados para os eventos do frame atual
    /// e retorna as ações produzidas pelos scripts.
    pub fn on_events(&mut self, events: &[KernelEvent]) -> Vec<ScriptAction> {
        for ev in events {
            let event_name = event_type_name(ev);
            let Ok(data_table) = event_to_lua_table(&self.lua, ev) else {
                continue;
            };

            self.invoke_callbacks_for(event_name, &data_table);
            self.invoke_callbacks_for("*", &data_table);
        }

        self.drain_actions()
    }

    fn invoke_callbacks_for(&self, event_name: &str, data: &Table) {
        let count = self
            .callbacks
            .borrow()
            .get(event_name)
            .map(Vec::len)
            .unwrap_or(0);

        for idx in 0..count {
            let func_opt = {
                let map = self.callbacks.borrow();
                map.get(event_name)
                    .and_then(|keys| keys.get(idx))
                    .and_then(|key| self.lua.registry_value::<Function>(key).ok())
            };

            if let Some(func) = func_opt {
                if let Err(err) = func.call::<()>(data.clone()) {
                    self.actions.borrow_mut().push(ScriptAction::Log(format!(
                        "[LUA]  Erro no callback '{event_name}': {err}"
                    )));
                }
            }
        }
    }

    pub fn drain_actions(&self) -> Vec<ScriptAction> {
        self.actions.borrow_mut().drain(..).collect()
    }

    #[allow(dead_code)]
    pub fn loaded_mods(&self) -> &[String] {
        &self.loaded_mods
    }
}

fn event_type_name(ev: &KernelEvent) -> &'static str {
    match ev {
        KernelEvent::AppOpened { .. } => "AppOpened",
        KernelEvent::CommandExecuted { .. } => "CommandExecuted",
        KernelEvent::FileRead { .. } => "FileRead",
        KernelEvent::FileWritten { .. } => "FileWritten",
        KernelEvent::FileDeleted { .. } => "FileDeleted",
        KernelEvent::FileUnlocked { .. } => "FileUnlocked",
        KernelEvent::FileAccessDenied { .. } => "FileAccessDenied",
        KernelEvent::WindowCloseAttempted { .. } => "WindowCloseAttempted",
        KernelEvent::IdleTick { .. } => "IdleTick",
        KernelEvent::ShutdownRequested => "ShutdownRequested",
        KernelEvent::BigSummoned => "BigSummoned",
        KernelEvent::CoffeeBreakChosen => "CoffeeBreakChosen",
        KernelEvent::SystemBooted { .. } => "SystemBooted",
        KernelEvent::AppearanceChanged { .. } => "AppearanceChanged",
    }
}

fn event_to_lua_table(lua: &Lua, ev: &KernelEvent) -> mlua::Result<Table> {
    let tbl = lua.create_table()?;
    tbl.set("type", event_type_name(ev))?;

    match ev {
        KernelEvent::AppOpened { window_id, app } => {
            tbl.set("window_id", window_id.0)?;
            tbl.set("app", app.process_name())?;
        }
        KernelEvent::CommandExecuted {
            command,
            args,
            cwd,
            success,
        } => {
            tbl.set("command", command.as_str())?;
            let args_tbl = lua.create_table()?;
            for (i, arg) in args.iter().enumerate() {
                args_tbl.set(i + 1, arg.as_str())?;
            }
            tbl.set("args", args_tbl)?;
            tbl.set("cwd", cwd.as_str())?;
            tbl.set("success", *success)?;
        }
        KernelEvent::FileRead { path, success } => {
            tbl.set("path", path.as_str())?;
            tbl.set("success", *success)?;
        }
        KernelEvent::FileWritten { path } | KernelEvent::FileUnlocked { path } => {
            tbl.set("path", path.as_str())?;
        }
        KernelEvent::FileDeleted { path, success } => {
            tbl.set("path", path.as_str())?;
            tbl.set("success", *success)?;
        }
        KernelEvent::FileAccessDenied { path, reason } => {
            tbl.set("path", path.as_str())?;
            tbl.set("reason", reason.as_str())?;
        }
        KernelEvent::WindowCloseAttempted {
            window_id,
            app,
            allowed,
        } => {
            tbl.set("window_id", window_id.0)?;
            tbl.set("app", app.process_name())?;
            tbl.set("allowed", *allowed)?;
        }
        KernelEvent::IdleTick { elapsed_secs } => {
            tbl.set("elapsed_secs", *elapsed_secs)?;
        }
        KernelEvent::ShutdownRequested
        | KernelEvent::BigSummoned
        | KernelEvent::CoffeeBreakChosen => {}
        KernelEvent::SystemBooted { is_restart } => {
            tbl.set("is_restart", *is_restart)?;
        }
        KernelEvent::AppearanceChanged {
            theme_name,
            is_ugly,
        } => {
            tbl.set("theme_name", theme_name.as_str())?;
            tbl.set("is_ugly", *is_ugly)?;
        }
    }

    Ok(tbl)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lua_sandbox_blocks_os_and_io_and_exposes_bigos_api() {
        let mut engine = ScriptEngine::new().unwrap();

        // Verifica que os e io não estão disponíveis no sandbox
        engine
            .eval_script(
                "sandbox_check.lua",
                r#"
                assert(os == nil, "os deve estar bloqueado")
                assert(io == nil, "io deve estar bloqueado")
                bigos.on_event("CommandExecuted", function(data)
                    if data.command == "neofetch" then
                        bigos.vfs_write("/home/usuario/misterio.txt", "ola lua")
                        bigos.big_say("Flag ativada!", "Irritado")
                        bigos.alert("Alerta Lua", "Evento disparado!")
                    end
                end)
                "#,
            )
            .unwrap();

        let actions = engine.on_events(&[KernelEvent::CommandExecuted {
            command: "neofetch".to_string(),
            args: vec![],
            cwd: "/home/usuario".to_string(),
            success: true,
        }]);

        assert_eq!(actions.len(), 3);
        assert!(matches!(
            &actions[0],
            ScriptAction::VfsWrite { path, content }
                if path == "/home/usuario/misterio.txt" && content == "ola lua"
        ));
        assert!(matches!(
            &actions[1],
            ScriptAction::BigSay { text, mood }
                if text == "Flag ativada!" && mood.as_deref() == Some("Irritado")
        ));
        assert!(matches!(
            &actions[2],
            ScriptAction::ShowAlert { title, .. } if title == "Alerta Lua"
        ));
    }

    #[test]
    fn loads_example_welcome_mod_from_mods_dir() {
        let mut engine = ScriptEngine::new().unwrap();
        let startup = engine.load_mods_from_dir(Path::new("mods"));
        assert!(engine
            .loaded_mods()
            .iter()
            .any(|m| m == "evento_boas_vindas.lua"));
        assert!(!startup.is_empty());

        let actions = engine.on_events(&[KernelEvent::CommandExecuted {
            command: "neofetch".to_string(),
            args: vec![],
            cwd: "/home/usuario".to_string(),
            success: true,
        }]);

        assert!(actions.iter().any(|a| matches!(
            a,
            ScriptAction::VfsWrite { path, .. } if path == "/home/usuario/mensagem_misteriosa.txt"
        )));
        assert!(actions.iter().any(|a| matches!(
            a,
            ScriptAction::BigSay { mood, .. } if mood.as_deref() == Some("Irritado")
        )));
        assert!(actions
            .iter()
            .any(|a| matches!(a, ScriptAction::ShowAlert { .. })));
    }
}
