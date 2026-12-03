use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{Function, HookTriggers, Lua, LuaOptions, RegistryKey, StdLib, Table, VmState};

use crate::kernel::antivirus::{ThreatDefinition, ThreatSeverity};
use crate::kernel::apps_registry::{BbsCategory, DownloadableItem, GamesSaveData};
use crate::kernel::bww::{BwwBlock, BwwPage};
use crate::kernel::dev_challenges::{DevChallenge, DevChallengesRegistry, DevToolType};
use crate::kernel::events::KernelEvent;
use crate::kernel::finance::{round_cents, PendingBill};
use crate::kernel::mail::{
    EmailAttachment, EmailMessage, MailFolder, ReplyChoice, DOWNLOADS_VFS_DIR,
};

/// Ações emitidas por scripts Lua (`mods/*.lua`) através da API `bigos.*`.
/// São coletadas e aplicadas de forma segura pelo `BigOsApp` / `BigKernel`.
#[derive(Debug, Clone, PartialEq)]
pub enum ScriptAction {
    BigSay { text: String, mood: Option<String> },
    VfsWrite { path: String, content: String },
    ShowAlert { title: String, message: String },
    OpenFile(String),
    SendEmail(EmailMessage),
    ScheduleEmail { delay_secs: f64, message: EmailMessage },
    AddBbsFile(DownloadableItem),
    RegisterBwwPage(BwwPage),
    RegisterThreat(ThreatDefinition),
    InfectFile {
        vfs_path: String,
        threat_id: String,
        payload_extra: String,
    },
    SetSystemGlitched {
        enabled: bool,
        intensity: f32,
    },
    SpawnProcess {
        name: String,
        cpu: f32,
        ram_kb: u32,
        can_kill: bool,
    },
    KillProcessByName(String),
    SetResourceStress {
        stress_id: String,
        cpu_extra: f32,
        ram_extra_kb: u32,
    },
    PlayMusic(String),
    StopMusic,
    UnlockApp(String),
    UnlockDevTool(DevToolType),
    RegisterDevChallenge(DevChallenge),
    OpenDevChallenge(String),
    TriggerMagicWord {
        immediate_lock: bool,
        reason: String,
    },
    DismissMagicWord,
    AddFunds {
        sender: String,
        category: String,
        memo: String,
        amount: f64,
    },
    DeductFunds {
        recipient: String,
        category: String,
        memo: String,
        amount: f64,
    },
    AddBill(PendingBill),
    Log(String),
}

type CallbackMap = Rc<RefCell<HashMap<String, Vec<RegistryKey>>>>;
type ActionQueue = Rc<RefCell<Vec<ScriptAction>>>;
type SharedGamesSave = Rc<RefCell<GamesSaveData>>;
type SharedDevChallenges = Rc<RefCell<DevChallengesRegistry>>;
type SharedFinanceBalance = Rc<RefCell<f64>>;

/// Motor de scripting Lua 5.4 (sandboxed e 100% vendored) do BigOS.
/// Permite estender o SO com histórias, missões e eventos em `./mods/*.lua`
/// sem recompilar o binário Rust.
pub struct ScriptEngine {
    lua: Lua,
    callbacks: CallbackMap,
    actions: ActionQueue,
    games_save: SharedGamesSave,
    dev_challenges: SharedDevChallenges,
    finance_balance: SharedFinanceBalance,
    loaded_mods: Vec<String>,
}

/// Cria uma VM Lua 5.4 sandboxed (sem io, os, package ou debug),
/// compartilhada entre o motor de mods e o BigArcade Runtime.
pub fn create_sandboxed_lua() -> Result<Lua, String> {
    let safe_libs = StdLib::TABLE | StdLib::STRING | StdLib::MATH | StdLib::UTF8;
    Lua::new_with(safe_libs, LuaOptions::default())
        .map_err(|e| format!("Falha ao inicializar VM Lua: {e}"))
}

/// Instala um limite determinístico de instruções Lua via `lua.set_hook`
/// para impedir que loops infinitos (`while true do end`) travem a UI.
pub fn install_instruction_timeout(lua: &Lua, max_instructions: u32) -> Result<(), String> {
    let triggers = HookTriggers::new().every_nth_instruction(max_instructions.max(1));
    lua.set_hook(triggers, |_, _| {
        Err(mlua::Error::RuntimeError("BIGOS_LUA_TIMEOUT".to_string()))
            .map(|_: ()| VmState::Continue)
    })
    .map_err(|e| format!("Falha ao instalar hook de timeout Lua: {e}"))
}

impl ScriptEngine {
    pub fn new() -> Result<Self, String> {
        let lua = create_sandboxed_lua()?;

        let callbacks: CallbackMap = Rc::new(RefCell::new(HashMap::new()));
        let actions: ActionQueue = Rc::new(RefCell::new(Vec::new()));
        let games_save: SharedGamesSave = Rc::new(RefCell::new(GamesSaveData::default()));
        let dev_challenges: SharedDevChallenges =
            Rc::new(RefCell::new(DevChallengesRegistry::default()));
        let finance_balance: SharedFinanceBalance = Rc::new(RefCell::new(150.00));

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

        // bigos.send_email(tabela_dados)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let msg = parse_lua_email(&tbl)?;
                    q.borrow_mut().push(ScriptAction::SendEmail(msg));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.send_email: {e}"))?;
            bigos_table
                .set("send_email", f)
                .map_err(|e| format!("Erro expondo bigos.send_email: {e}"))?;
        }

        // bigos.schedule_email(segundos, tabela_dados)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, (delay_secs, tbl): (f64, Table)| {
                    let msg = parse_lua_email(&tbl)?;
                    q.borrow_mut().push(ScriptAction::ScheduleEmail {
                        delay_secs,
                        message: msg,
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.schedule_email: {e}"))?;
            bigos_table
                .set("schedule_email", f)
                .map_err(|e| format!("Erro expondo bigos.schedule_email: {e}"))?;
        }

        // bigos.add_bbs_file(tabela_dados)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let item = parse_lua_bbs_file(&tbl)?;
                    q.borrow_mut().push(ScriptAction::AddBbsFile(item));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.add_bbs_file: {e}"))?;
            bigos_table
                .set("add_bbs_file", f)
                .map_err(|e| format!("Erro expondo bigos.add_bbs_file: {e}"))?;
        }

        // bigos.register_bww_page(url, tabela_pagina)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, (url, tbl): (String, Table)| {
                    let page = parse_lua_bww_page(url, &tbl)?;
                    q.borrow_mut().push(ScriptAction::RegisterBwwPage(page));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.register_bww_page: {e}"))?;
            bigos_table
                .set("register_bww_page", f)
                .map_err(|e| format!("Erro expondo bigos.register_bww_page: {e}"))?;
        }

        // bigos.get_game_high_score(game_id) -> u32
        {
            let gs = Rc::clone(&games_save);
            let f = lua
                .create_function(move |_, game_id: String| Ok(gs.borrow().high_score(&game_id)))
                .map_err(|e| format!("Erro registrando bigos.get_game_high_score: {e}"))?;
            bigos_table
                .set("get_game_high_score", f)
                .map_err(|e| format!("Erro expondo bigos.get_game_high_score: {e}"))?;
        }

        // bigos.is_game_milestone_done(game_id, milestone_id) -> bool
        {
            let gs = Rc::clone(&games_save);
            let f = lua
                .create_function(move |_, (game_id, milestone_id): (String, String)| {
                    Ok(gs.borrow().is_milestone_done(&game_id, &milestone_id))
                })
                .map_err(|e| format!("Erro registrando bigos.is_game_milestone_done: {e}"))?;
            bigos_table
                .set("is_game_milestone_done", f)
                .map_err(|e| format!("Erro expondo bigos.is_game_milestone_done: {e}"))?;
        }

        // bigos.register_threat(tabela_definicao)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let def = parse_lua_threat(&tbl)?;
                    q.borrow_mut().push(ScriptAction::RegisterThreat(def));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.register_threat: {e}"))?;
            bigos_table
                .set("register_threat", f)
                .map_err(|e| format!("Erro expondo bigos.register_threat: {e}"))?;
        }

        // bigos.infect_file(vfs_path, threat_id, payload_extra?)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(
                    move |_, (vfs_path, threat_id, payload_extra): (String, String, Option<String>)| {
                        q.borrow_mut().push(ScriptAction::InfectFile {
                            vfs_path,
                            threat_id,
                            payload_extra: payload_extra.unwrap_or_default(),
                        });
                        Ok(())
                    },
                )
                .map_err(|e| format!("Erro registrando bigos.infect_file: {e}"))?;
            bigos_table
                .set("infect_file", f)
                .map_err(|e| format!("Erro expondo bigos.infect_file: {e}"))?;
        }

        // bigos.set_system_glitched(bool, intensidade?)
        {
            let q = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, (enabled, intensity): (bool, Option<f32>)| {
                    q.borrow_mut().push(ScriptAction::SetSystemGlitched {
                        enabled,
                        intensity: intensity.unwrap_or(0.45),
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.set_system_glitched: {e}"))?;
            bigos_table
                .set("set_system_glitched", f)
                .map_err(|e| format!("Erro expondo bigos.set_system_glitched: {e}"))?;
        }

        // bigos.spawn_process({ name = "...", cpu = 78.5, ram_kb = 24000, can_kill = true })
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let name: String = tbl
                        .get("name")
                        .or_else(|_| tbl.get("process_name"))
                        .unwrap_or_else(|_| "unknown_proc.exe".to_string());
                    let cpu: f32 = tbl.get("cpu").unwrap_or(50.0);
                    let ram_kb: u32 = tbl.get("ram_kb").unwrap_or(8_192);
                    let can_kill: bool = tbl.get("can_kill").unwrap_or(true);
                    acts.borrow_mut().push(ScriptAction::SpawnProcess {
                        name,
                        cpu,
                        ram_kb,
                        can_kill,
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.spawn_process: {e}"))?;
            bigos_table
                .set("spawn_process", f)
                .map_err(|e| format!("Erro expondo bigos.spawn_process: {e}"))?;
        }

        // bigos.kill_process(process_name)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, process_name: String| {
                    acts.borrow_mut()
                        .push(ScriptAction::KillProcessByName(process_name));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.kill_process: {e}"))?;
            bigos_table
                .set("kill_process", f)
                .map_err(|e| format!("Erro expondo bigos.kill_process: {e}"))?;
        }

        // bigos.set_resource_stress(stress_id, cpu_extra, ram_extra_kb)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(
                    move |_, (stress_id, cpu_extra, ram_extra_kb): (String, f32, Option<u32>)| {
                        acts.borrow_mut().push(ScriptAction::SetResourceStress {
                            stress_id,
                            cpu_extra,
                            ram_extra_kb: ram_extra_kb.unwrap_or(0),
                        });
                        Ok(())
                    },
                )
                .map_err(|e| format!("Erro registrando bigos.set_resource_stress: {e}"))?;
            bigos_table
                .set("set_resource_stress", f)
                .map_err(|e| format!("Erro expondo bigos.set_resource_stress: {e}"))?;
        }

        // bigos.play_music(vfs_path)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, vfs_path: String| {
                    acts.borrow_mut().push(ScriptAction::PlayMusic(vfs_path));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.play_music: {e}"))?;
            bigos_table
                .set("play_music", f)
                .map_err(|e| format!("Erro expondo bigos.play_music: {e}"))?;
        }

        // bigos.stop_music()
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, ()| {
                    acts.borrow_mut().push(ScriptAction::StopMusic);
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.stop_music: {e}"))?;
            bigos_table
                .set("stop_music", f)
                .map_err(|e| format!("Erro expondo bigos.stop_music: {e}"))?;
        }

        // bigos.unlock_app(app_id) — desbloqueia apps ou módulos do BigDev (ex: "bigdev_basic")
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, app_id: String| {
                    acts.borrow_mut().push(ScriptAction::UnlockApp(app_id));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.unlock_app: {e}"))?;
            bigos_table
                .set("unlock_app", f)
                .map_err(|e| format!("Erro expondo bigos.unlock_app: {e}"))?;
        }

        // bigos.unlock_dev_tool(tool_name) — "BigFlow" | "BigBasic" | "BigRad" | "BigAsm"
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tool_name: String| {
                    let tool = DevToolType::from_name(&tool_name);
                    acts.borrow_mut().push(ScriptAction::UnlockDevTool(tool));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.unlock_dev_tool: {e}"))?;
            bigos_table
                .set("unlock_dev_tool", f)
                .map_err(|e| format!("Erro expondo bigos.unlock_dev_tool: {e}"))?;
        }

        // bigos.register_dev_challenge(tabela_desafio)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let ch = parse_lua_dev_challenge(&tbl)?;
                    acts.borrow_mut()
                        .push(ScriptAction::RegisterDevChallenge(ch));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.register_dev_challenge: {e}"))?;
            bigos_table
                .set("register_dev_challenge", f)
                .map_err(|e| format!("Erro expondo bigos.register_dev_challenge: {e}"))?;
        }

        // bigos.open_dev_challenge(challenge_id)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, challenge_id: String| {
                    acts.borrow_mut()
                        .push(ScriptAction::OpenDevChallenge(challenge_id));
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.open_dev_challenge: {e}"))?;
            bigos_table
                .set("open_dev_challenge", f)
                .map_err(|e| format!("Erro expondo bigos.open_dev_challenge: {e}"))?;
        }

        // bigos.is_challenge_solved(challenge_id) -> bool
        {
            let devs = Rc::clone(&dev_challenges);
            let f = lua
                .create_function(move |_, challenge_id: String| {
                    Ok(devs.borrow().is_solved(&challenge_id))
                })
                .map_err(|e| format!("Erro registrando bigos.is_challenge_solved: {e}"))?;
            bigos_table
                .set("is_challenge_solved", f)
                .map_err(|e| format!("Erro expondo bigos.is_challenge_solved: {e}"))?;
        }

        // bigos.trigger_magic_word(opcoes?) — string reason ou { immediate = true, reason = "..." }
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, arg: Option<mlua::Value>| {
                    let (immediate_lock, reason) = match arg {
                        Some(mlua::Value::String(s)) => {
                            (true, s.to_str().map(|x| x.to_string()).unwrap_or_default())
                        }
                        Some(mlua::Value::Table(tbl)) => {
                            let imm: bool = tbl.get("immediate").unwrap_or(true);
                            let r: String = tbl
                                .get("reason")
                                .unwrap_or_else(|_| "script_lua".to_string());
                            (imm, r)
                        }
                        _ => (true, "script_lua".to_string()),
                    };
                    acts.borrow_mut().push(ScriptAction::TriggerMagicWord {
                        immediate_lock,
                        reason,
                    });
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.trigger_magic_word: {e}"))?;
            bigos_table
                .set("trigger_magic_word", f)
                .map_err(|e| format!("Erro expondo bigos.trigger_magic_word: {e}"))?;
        }

        // bigos.dismiss_magic_word()
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, ()| {
                    acts.borrow_mut().push(ScriptAction::DismissMagicWord);
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.dismiss_magic_word: {e}"))?;
            bigos_table
                .set("dismiss_magic_word", f)
                .map_err(|e| format!("Erro expondo bigos.dismiss_magic_word: {e}"))?;
        }

        // bigos.get_balance() -> number
        {
            let bal = Rc::clone(&finance_balance);
            let f = lua
                .create_function(move |_, ()| Ok(*bal.borrow()))
                .map_err(|e| format!("Erro registrando bigos.get_balance: {e}"))?;
            bigos_table
                .set("get_balance", f)
                .map_err(|e| format!("Erro expondo bigos.get_balance: {e}"))?;
        }

        // bigos.add_funds(sender, category, memo, amount)
        {
            let acts = Rc::clone(&actions);
            let bal = Rc::clone(&finance_balance);
            let f = lua
                .create_function(
                    move |_, (sender, category, memo, amount): (String, String, String, f64)| {
                        if amount.is_finite() && amount > 0.0 {
                            let amt = round_cents(amount);
                            {
                                let mut b = bal.borrow_mut();
                                *b = round_cents(*b + amt);
                            }
                            acts.borrow_mut().push(ScriptAction::AddFunds {
                                sender,
                                category,
                                memo,
                                amount: amt,
                            });
                        }
                        Ok(())
                    },
                )
                .map_err(|e| format!("Erro registrando bigos.add_funds: {e}"))?;
            bigos_table
                .set("add_funds", f)
                .map_err(|e| format!("Erro expondo bigos.add_funds: {e}"))?;
        }

        // bigos.deduct_funds(recipient, category, memo, amount) -> bool
        {
            let acts = Rc::clone(&actions);
            let bal = Rc::clone(&finance_balance);
            let f = lua
                .create_function(
                    move |_, (recipient, category, memo, amount): (String, String, String, f64)| {
                        if !amount.is_finite() || amount <= 0.0 {
                            return Ok(false);
                        }
                        let amt = round_cents(amount);
                        let has_funds = {
                            let mut b = bal.borrow_mut();
                            if *b + 1e-6 >= amt {
                                *b = round_cents(*b - amt);
                                true
                            } else {
                                false
                            }
                        };
                        acts.borrow_mut().push(ScriptAction::DeductFunds {
                            recipient,
                            category,
                            memo,
                            amount: amt,
                        });
                        Ok(has_funds)
                    },
                )
                .map_err(|e| format!("Erro registrando bigos.deduct_funds: {e}"))?;
            bigos_table
                .set("deduct_funds", f)
                .map_err(|e| format!("Erro expondo bigos.deduct_funds: {e}"))?;
        }

        // bigos.add_bill(tabela_fatura)
        {
            let acts = Rc::clone(&actions);
            let f = lua
                .create_function(move |_, tbl: Table| {
                    let id: String = tbl
                        .get("id")
                        .unwrap_or_else(|_| "bill_lua_custom".to_string());
                    let creditor: String = tbl
                        .get("creditor")
                        .unwrap_or_else(|_| "Cobranca Externa".to_string());
                    let account_target: String = tbl
                        .get("account_target")
                        .unwrap_or_else(|_| "0000-0000-EXT".to_string());
                    let amount: f64 = tbl.get("amount").unwrap_or(0.0);
                    let description: String = tbl
                        .get("description")
                        .unwrap_or_else(|_| "Fatura pendente".to_string());
                    let is_overdue: bool = tbl.get("is_overdue").unwrap_or(false);
                    if amount.is_finite() && amount > 0.0 {
                        acts.borrow_mut().push(ScriptAction::AddBill(PendingBill {
                            id,
                            creditor,
                            account_target,
                            amount: round_cents(amount),
                            description,
                            is_overdue,
                        }));
                    }
                    Ok(())
                })
                .map_err(|e| format!("Erro registrando bigos.add_bill: {e}"))?;
            bigos_table
                .set("add_bill", f)
                .map_err(|e| format!("Erro expondo bigos.add_bill: {e}"))?;
        }

        lua.globals()
            .set("bigos", bigos_table)
            .map_err(|e| format!("Erro registrando global bigos: {e}"))?;

        Ok(Self {
            lua,
            callbacks,
            actions,
            games_save,
            dev_challenges,
            finance_balance,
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

    /// Sincroniza o estado atual de recordes/conquistas dos jogos para consulta síncrona em Lua.
    pub fn sync_games_save(&self, save: &GamesSaveData) {
        *self.games_save.borrow_mut() = save.clone();
    }

    /// Sincroniza o estado atual dos desafios de programação para `bigos.is_challenge_solved`.
    pub fn sync_dev_challenges(&self, reg: &DevChallengesRegistry) {
        *self.dev_challenges.borrow_mut() = reg.clone();
    }

    /// Sincroniza o saldo atual do BigMoney 97 para consulta síncrona em `bigos.get_balance()`.
    pub fn sync_finance_balance(&self, balance: f64) {
        *self.finance_balance.borrow_mut() = balance;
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
        KernelEvent::EmailReceived { .. } => "EmailReceived",
        KernelEvent::EmailRead { .. } => "EmailRead",
        KernelEvent::EmailReplied { .. } => "EmailReplied",
        KernelEvent::CustomEmailSent { .. } => "CustomEmailSent",
        KernelEvent::AttachmentExtracted { .. } => "AttachmentExtracted",
        KernelEvent::BbsConnected => "BbsConnected",
        KernelEvent::FileDownloaded { .. } => "FileDownloaded",
        KernelEvent::AppInstalled { .. } => "AppInstalled",
        KernelEvent::WebPageVisited { .. } => "WebPageVisited",
        KernelEvent::BwwFormSubmitted { .. } => "BwwFormSubmitted",
        KernelEvent::ExternalDownloadBlocked { .. } => "ExternalDownloadBlocked",
        KernelEvent::GameStarted { .. } => "GameStarted",
        KernelEvent::GameScoreUpdated { .. } => "GameScoreUpdated",
        KernelEvent::GameMilestoneReached { .. } => "GameMilestoneReached",
        KernelEvent::GameOver { .. } => "GameOver",
        KernelEvent::BigCommentRequested { .. } => "BigCommentRequested",
        KernelEvent::AntivirusScanStarted { .. } => "AntivirusScanStarted",
        KernelEvent::ThreatDetected { .. } => "ThreatDetected",
        KernelEvent::ThreatResolved { .. } => "ThreatResolved",
        KernelEvent::ThreatRestored { .. } => "ThreatRestored",
        KernelEvent::VirusDefsUpdated { .. } => "VirusDefsUpdated",
        KernelEvent::AntivirusScanFinished => "AntivirusScanFinished",
        KernelEvent::SystemOverloaded { .. } => "SystemOverloaded",
        KernelEvent::SystemLoadNormalized => "SystemLoadNormalized",
        KernelEvent::ProcessKilled { .. } => "ProcessKilled",
        KernelEvent::ProcessKillBlocked { .. } => "ProcessKillBlocked",
        KernelEvent::MusicStarted { .. } => "MusicStarted",
        KernelEvent::MusicStopped { .. } => "MusicStopped",
        KernelEvent::MusicCueTriggered { .. } => "MusicCueTriggered",
        KernelEvent::DevChallengeOpened { .. } => "DevChallengeOpened",
        KernelEvent::DevChallengeSolved { .. } => "DevChallengeSolved",
        KernelEvent::DevChallengeFailed { .. } => "DevChallengeFailed",
        KernelEvent::MagicWordTriggered { .. } => "MagicWordTriggered",
        KernelEvent::MagicWordCloseBlocked { .. } => "MagicWordCloseBlocked",
        KernelEvent::MagicWordEasterEgg { .. } => "MagicWordEasterEgg",
        KernelEvent::MagicWordDismissed { .. } => "MagicWordDismissed",
        KernelEvent::TutorialStarted => "TutorialStarted",
        KernelEvent::TutorialCompleted { .. } => "TutorialCompleted",
        KernelEvent::FundsReceived { .. } => "FundsReceived",
        KernelEvent::FundsSent { .. } => "FundsSent",
        KernelEvent::BillPaid { .. } => "BillPaid",
        KernelEvent::InsufficientFundsAttempted { .. } => "InsufficientFundsAttempted",
        KernelEvent::FactoryResetRequested => "FactoryResetRequested",
    }
}

fn parse_lua_dev_challenge(tbl: &Table) -> mlua::Result<DevChallenge> {
    let id: String = tbl
        .get("id")
        .unwrap_or_else(|_| "mod_challenge_custom".to_string());
    let title: String = tbl.get("title").unwrap_or_else(|_| id.clone());
    let briefing: String = tbl
        .get("briefing")
        .unwrap_or_else(|_| "Desafio registrado via script Lua.".to_string());
    let tool_str: String = tbl
        .get("tool")
        .or_else(|_| tbl.get("required_tool"))
        .unwrap_or_else(|_| "BigASM".to_string());
    let starter_code: String = tbl.get("starter_code").unwrap_or_default();
    let manual_hint: String = tbl.get("manual_hint").unwrap_or_default();

    let mut input_stream = Vec::new();
    if let Ok(in_tbl) = tbl
        .get::<Table>("input")
        .or_else(|_| tbl.get::<Table>("input_stream"))
    {
        for v in in_tbl.sequence_values::<i32>().flatten() {
            input_stream.push(v);
        }
    }
    let mut expected_output = Vec::new();
    if let Ok(out_tbl) = tbl
        .get::<Table>("expected_output")
        .or_else(|_| tbl.get::<Table>("output"))
    {
        for v in out_tbl.sequence_values::<i32>().flatten() {
            expected_output.push(v);
        }
    }

    Ok(DevChallenge {
        id,
        title,
        briefing,
        required_tool: DevToolType::from_name(&tool_str),
        input_stream,
        expected_output,
        starter_code,
        manual_hint,
        solved: false,
    })
}

fn parse_lua_threat(tbl: &Table) -> mlua::Result<ThreatDefinition> {
    let threat_id: String = tbl
        .get("threat_id")
        .or_else(|_| tbl.get("id"))
        .unwrap_or_else(|_| "MALWARE.LUA.CUSTOM".to_string());
    let threat_name: String = tbl
        .get("threat_name")
        .or_else(|_| tbl.get("name"))
        .unwrap_or_else(|_| threat_id.clone());
    let sev_str: String = tbl
        .get("severity")
        .unwrap_or_else(|_| "Alta".to_string());
    let signature_pattern: String = tbl
        .get("signature_pattern")
        .or_else(|_| tbl.get("signature"))
        .unwrap_or_else(|_| format!("SIG::{threat_id}"));
    let description: String = tbl
        .get("description")
        .unwrap_or_else(|_| "Ameaca registrada via script Lua.".to_string());
    let can_cure: bool = tbl.get("can_cure").unwrap_or(true);

    Ok(ThreatDefinition {
        threat_id,
        threat_name,
        severity: ThreatSeverity::from_name(&sev_str),
        signature_pattern,
        description,
        can_cure,
    })
}

fn parse_lua_bww_page(url: String, tbl: &Table) -> mlua::Result<BwwPage> {
    let title: String = tbl.get("title").unwrap_or_else(|_| url.clone());
    let mut blocks = Vec::new();

    if let Ok(blocks_tbl) = tbl.get::<Table>("blocks") {
        for entry in blocks_tbl.sequence_values::<Table>() {
            if let Ok(b) = entry {
                let kind: String = b.get("type").unwrap_or_else(|_| "paragraph".to_string());
                match kind.as_str() {
                    "heading" => {
                        let text: String = b.get("text").unwrap_or_default();
                        blocks.push(BwwBlock::Heading(text));
                    }
                    "subheading" => {
                        let text: String = b.get("text").unwrap_or_default();
                        blocks.push(BwwBlock::Subheading(text));
                    }
                    "banner" => {
                        let text: String = b.get("text").unwrap_or_default();
                        blocks.push(BwwBlock::AsciiBanner(text));
                    }
                    "link" => {
                        let label: String = b.get("label").unwrap_or_else(|_| "Link".to_string());
                        let target: String = b.get("url").unwrap_or_else(|_| "bww://portal.bww".to_string());
                        blocks.push(BwwBlock::Link { label, url: target });
                    }
                    "download" => {
                        let item = parse_lua_bbs_file(&b)?;
                        blocks.push(BwwBlock::DownloadButton { item });
                    }
                    "divider" => {
                        blocks.push(BwwBlock::Divider);
                    }
                    _ => {
                        let text: String = b.get("text").unwrap_or_default();
                        blocks.push(BwwBlock::Paragraph(text));
                    }
                }
            }
        }
    } else if let Ok(body) = tbl.get::<String>("body") {
        blocks.push(BwwBlock::Paragraph(body));
    }

    Ok(BwwPage { url, title, blocks })
}

fn parse_lua_bbs_file(tbl: &Table) -> mlua::Result<DownloadableItem> {
    let filename: String = tbl
        .get("filename")
        .unwrap_or_else(|_| "arquivo_bbs.txt".to_string());
    let id: String = tbl.get("id").unwrap_or_else(|_| filename.clone());
    let category_str: String = tbl
        .get("category")
        .unwrap_or_else(|_| "Documentos Confidenciais".to_string());
    let size_kb: u32 = tbl.get("size_kb").unwrap_or(16);
    let description: String = tbl
        .get("description")
        .unwrap_or_else(|_| "Arquivo liberado via script Lua.".to_string());
    let target_vfs_path: String = tbl
        .get("target_vfs_path")
        .unwrap_or_else(|_| format!("{DOWNLOADS_VFS_DIR}/{filename}"));
    let payload_content: String = tbl
        .get("payload_content")
        .or_else(|_| tbl.get("content"))
        .unwrap_or_default();
    let unlocks_app: Option<String> = tbl.get("unlocks_app").ok();

    Ok(DownloadableItem {
        id,
        category: BbsCategory::from_name(&category_str),
        filename,
        size_kb,
        description,
        target_vfs_path,
        payload_content,
        unlocks_app,
    })
}

fn parse_lua_email(tbl: &Table) -> mlua::Result<EmailMessage> {
    let id: String = tbl.get("id").unwrap_or_default();
    let sender_name: String = tbl
        .get("sender_name")
        .or_else(|_| tbl.get("sender"))
        .unwrap_or_else(|_| "Desconhecido".to_string());
    let sender_address: String = tbl
        .get("sender_address")
        .or_else(|_| tbl.get("from"))
        .unwrap_or_else(|_| "anonimo@bigodecorp.intranet".to_string());
    let subject: String = tbl
        .get("subject")
        .unwrap_or_else(|_| "(Sem assunto)".to_string());
    let timestamp: String = tbl
        .get("timestamp")
        .unwrap_or_else(|_| "14/10/1997 10:15".to_string());
    let body: String = tbl.get("body").unwrap_or_default();
    let starred: bool = tbl.get("starred").unwrap_or(false);
    let folder_str: String = tbl
        .get("folder")
        .unwrap_or_else(|_| "Inbox".to_string());

    let mut attachments = Vec::new();
    if let Ok(att_tbl) = tbl.get::<Table>("attachments") {
        for pair in att_tbl.sequence_values::<Table>() {
            if let Ok(a) = pair {
                let filename: String = a
                    .get("filename")
                    .unwrap_or_else(|_| "anexo.txt".to_string());
                let vfs_path: String = a
                    .get("vfs_path")
                    .unwrap_or_else(|_| format!("{DOWNLOADS_VFS_DIR}/{filename}"));
                let content: String = a.get("content").unwrap_or_default();
                let mime_hint: String = a
                    .get("mime_hint")
                    .unwrap_or_else(|_| "text/plain".to_string());
                attachments.push(EmailAttachment {
                    filename,
                    vfs_path,
                    content,
                    mime_hint,
                });
            }
        }
    }

    let mut reply_options = Vec::new();
    if let Ok(rep_tbl) = tbl.get::<Table>("reply_options") {
        for pair in rep_tbl.sequence_values::<Table>() {
            if let Ok(r) = pair {
                let choice_id: String = r
                    .get("choice_id")
                    .or_else(|_| r.get("id"))
                    .unwrap_or_else(|_| "reply_opt".to_string());
                let tone: String = r
                    .get("tone")
                    .unwrap_or_else(|_| "Educado".to_string());
                let label: String = r
                    .get("label")
                    .unwrap_or_else(|_| "Responder".to_string());
                let reply_body: String = r
                    .get("reply_body")
                    .or_else(|_| r.get("body"))
                    .unwrap_or_default();
                reply_options.push(ReplyChoice {
                    choice_id,
                    tone,
                    label,
                    reply_body,
                });
            }
        }
    }

    Ok(EmailMessage {
        id,
        sender_name,
        sender_address,
        subject,
        timestamp,
        body,
        read: false,
        starred,
        folder: MailFolder::from_name(&folder_str),
        attachments,
        reply_options,
    })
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
        KernelEvent::EmailReceived {
            id,
            sender,
            subject,
        } => {
            tbl.set("id", id.as_str())?;
            tbl.set("sender", sender.as_str())?;
            tbl.set("subject", subject.as_str())?;
        }
        KernelEvent::EmailRead {
            id,
            subject,
            folder,
        } => {
            tbl.set("id", id.as_str())?;
            tbl.set("subject", subject.as_str())?;
            tbl.set("folder", folder.as_str())?;
        }
        KernelEvent::EmailReplied {
            id,
            choice_id,
            tone,
        } => {
            tbl.set("id", id.as_str())?;
            tbl.set("choice_id", choice_id.as_str())?;
            tbl.set("tone", tone.as_str())?;
        }
        KernelEvent::CustomEmailSent { to, subject, body } => {
            tbl.set("to", to.as_str())?;
            tbl.set("subject", subject.as_str())?;
            tbl.set("body", body.as_str())?;
        }
        KernelEvent::AttachmentExtracted { filename, vfs_path } => {
            tbl.set("filename", filename.as_str())?;
            tbl.set("vfs_path", vfs_path.as_str())?;
        }
        KernelEvent::BbsConnected => {}
        KernelEvent::FileDownloaded {
            source,
            filename,
            vfs_path,
        } => {
            tbl.set("source", source.as_str())?;
            tbl.set("filename", filename.as_str())?;
            tbl.set("vfs_path", vfs_path.as_str())?;
        }
        KernelEvent::AppInstalled { app_id } => {
            tbl.set("app_id", app_id.as_str())?;
        }
        KernelEvent::WebPageVisited { url, is_bww } => {
            tbl.set("url", url.as_str())?;
            tbl.set("is_bww", *is_bww)?;
        }
        KernelEvent::BwwFormSubmitted { url, input } => {
            tbl.set("url", url.as_str())?;
            tbl.set("input", input.as_str())?;
        }
        KernelEvent::ExternalDownloadBlocked { url } => {
            tbl.set("url", url.as_str())?;
        }
        KernelEvent::GameStarted { game_id } => {
            tbl.set("game_id", game_id.as_str())?;
        }
        KernelEvent::GameScoreUpdated {
            game_id,
            score,
            level,
        } => {
            tbl.set("game_id", game_id.as_str())?;
            tbl.set("score", *score)?;
            tbl.set("level", *level)?;
        }
        KernelEvent::GameMilestoneReached {
            game_id,
            milestone_id,
            value,
        } => {
            tbl.set("game_id", game_id.as_str())?;
            tbl.set("milestone_id", milestone_id.as_str())?;
            tbl.set("value", *value)?;
        }
        KernelEvent::GameOver {
            game_id,
            final_score,
            won,
        } => {
            tbl.set("game_id", game_id.as_str())?;
            tbl.set("final_score", *final_score)?;
            tbl.set("won", *won)?;
        }
        KernelEvent::BigCommentRequested { text } => {
            tbl.set("text", text.as_str())?;
        }
        KernelEvent::AntivirusScanStarted { scan_type } => {
            tbl.set("scan_type", scan_type.as_str())?;
        }
        KernelEvent::ThreatDetected {
            vfs_path,
            threat_id,
            threat_name,
        } => {
            tbl.set("vfs_path", vfs_path.as_str())?;
            tbl.set("threat_id", threat_id.as_str())?;
            tbl.set("threat_name", threat_name.as_str())?;
        }
        KernelEvent::ThreatResolved {
            vfs_path,
            threat_id,
            action,
        } => {
            tbl.set("vfs_path", vfs_path.as_str())?;
            tbl.set("threat_id", threat_id.as_str())?;
            tbl.set("action", action.as_str())?;
        }
        KernelEvent::ThreatRestored {
            vfs_path,
            threat_id,
        } => {
            tbl.set("vfs_path", vfs_path.as_str())?;
            tbl.set("threat_id", threat_id.as_str())?;
        }
        KernelEvent::VirusDefsUpdated { new_version } => {
            tbl.set("new_version", new_version.as_str())?;
        }
        KernelEvent::AntivirusScanFinished
        | KernelEvent::SystemLoadNormalized
        | KernelEvent::TutorialStarted
        | KernelEvent::FactoryResetRequested => {}
        KernelEvent::SystemOverloaded {
            cpu_percent,
            ram_percent,
            cause,
        } => {
            tbl.set("cpu_percent", *cpu_percent)?;
            tbl.set("ram_percent", *ram_percent)?;
            tbl.set("cause", cause.as_str())?;
        }
        KernelEvent::ProcessKilled {
            pid,
            process_name,
            was_narrative,
        } => {
            tbl.set("pid", *pid)?;
            tbl.set("process_name", process_name.as_str())?;
            tbl.set("was_narrative", *was_narrative)?;
        }
        KernelEvent::ProcessKillBlocked { pid, process_name } => {
            tbl.set("pid", *pid)?;
            tbl.set("process_name", process_name.as_str())?;
        }
        KernelEvent::MusicStarted { track_path, title }
        | KernelEvent::MusicStopped { track_path, title } => {
            tbl.set("track_path", track_path.as_str())?;
            tbl.set("title", title.as_str())?;
        }
        KernelEvent::MusicCueTriggered {
            track_path,
            title,
            cue_id,
            step,
            payload,
        } => {
            tbl.set("track_path", track_path.as_str())?;
            tbl.set("title", title.as_str())?;
            tbl.set("cue_id", cue_id.as_str())?;
            tbl.set("step", *step)?;
            tbl.set("payload", payload.as_str())?;
        }
        KernelEvent::DevChallengeOpened { challenge_id, tool } => {
            tbl.set("challenge_id", challenge_id.as_str())?;
            tbl.set("tool", tool.as_str())?;
        }
        KernelEvent::DevChallengeSolved {
            challenge_id,
            lines_used,
            cycles_used,
        } => {
            tbl.set("challenge_id", challenge_id.as_str())?;
            tbl.set("lines_used", *lines_used)?;
            tbl.set("cycles_used", *cycles_used)?;
        }
        KernelEvent::DevChallengeFailed {
            challenge_id,
            reason,
        } => {
            tbl.set("challenge_id", challenge_id.as_str())?;
            tbl.set("reason", reason.as_str())?;
        }
        KernelEvent::MagicWordTriggered { reason } => {
            tbl.set("reason", reason.as_str())?;
        }
        KernelEvent::MagicWordCloseBlocked { attempt } => {
            tbl.set("attempt", *attempt)?;
        }
        KernelEvent::MagicWordEasterEgg { kind } => {
            tbl.set("kind", kind.as_str())?;
        }
        KernelEvent::MagicWordDismissed { method } => {
            tbl.set("method", method.as_str())?;
        }
        KernelEvent::TutorialCompleted { skipped } => {
            tbl.set("skipped", *skipped)?;
        }
        KernelEvent::FundsReceived {
            sender,
            amount,
            memo,
            new_balance,
        } => {
            tbl.set("sender", sender.as_str())?;
            tbl.set("amount", *amount)?;
            tbl.set("memo", memo.as_str())?;
            tbl.set("new_balance", *new_balance)?;
        }
        KernelEvent::FundsSent {
            target_account,
            recipient,
            amount,
            memo,
            new_balance,
        } => {
            tbl.set("target_account", target_account.as_str())?;
            tbl.set("recipient", recipient.as_str())?;
            tbl.set("amount", *amount)?;
            tbl.set("memo", memo.as_str())?;
            tbl.set("new_balance", *new_balance)?;
        }
        KernelEvent::BillPaid {
            bill_id,
            creditor,
            amount,
        } => {
            tbl.set("bill_id", bill_id.as_str())?;
            tbl.set("creditor", creditor.as_str())?;
            tbl.set("amount", *amount)?;
        }
        KernelEvent::InsufficientFundsAttempted {
            attempted_amount,
            current_balance,
        } => {
            tbl.set("attempted_amount", *attempted_amount)?;
            tbl.set("current_balance", *current_balance)?;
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
            .any(|m| m == "eventos.lua"));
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

        // Testa o mini-arco narrativo do BigMail: responder ao op_zero_01 agenda novo e-mail com anexo
        let mail_actions = engine.on_events(&[KernelEvent::EmailReplied {
            id: "op_zero_01".to_string(),
            choice_id: "op_zero_sarcastico".to_string(),
            tone: "Sarcastico".to_string(),
        }]);
        assert!(mail_actions.iter().any(|a| matches!(
            a,
            ScriptAction::ScheduleEmail { delay_secs, message }
                if *delay_secs > 0.0 && !message.attachments.is_empty()
        )));

        // Testa o arco narrativo do BigDefender 97: extrair anexo dispara infecção + glitch
        let infect_actions = engine.on_events(&[KernelEvent::AttachmentExtracted {
            filename: "turbo_ram_97.sh".to_string(),
            vfs_path: "/home/usuario/downloads/turbo_ram_97.sh".to_string(),
        }]);
        assert!(infect_actions.iter().any(|a| matches!(
            a,
            ScriptAction::RegisterThreat(def) if def.threat_id == "WORM.CANAL09.GLITCH"
        )));
        assert!(infect_actions.iter().any(|a| matches!(
            a,
            ScriptAction::InfectFile { threat_id, .. } if threat_id == "WORM.CANAL09.GLITCH"
        )));
        assert!(infect_actions.iter().any(|a| matches!(
            a,
            ScriptAction::SetSystemGlitched { enabled: true, .. }
        )));

        // Curar a ameaça desativa o glitch, grava código secreto e agenda e-mail
        let cure_actions = engine.on_events(&[KernelEvent::ThreatResolved {
            vfs_path: "/home/usuario/downloads/pacote_canal09.tmp".to_string(),
            threat_id: "WORM.CANAL09.GLITCH".to_string(),
            action: "cured".to_string(),
        }]);
        assert!(cure_actions.iter().any(|a| matches!(
            a,
            ScriptAction::SetSystemGlitched { enabled: false, .. }
        )));
        assert!(cure_actions.iter().any(|a| matches!(
            a,
            ScriptAction::VfsWrite { path, .. } if path == "/home/usuario/codigo_recuperado.txt"
        )));
        assert!(cure_actions.iter().any(|a| matches!(
            a,
            ScriptAction::ScheduleEmail { message, .. } if message.id == "op_zero_av_cured"
        )));

        // Testa o arco narrativo do BigMonitor 97: visitar bww suspeita spawna processo armadilha
        let trap_actions = engine.on_events(&[KernelEvent::WebPageVisited {
            url: "bww://secreto.bww".to_string(),
            is_bww: true,
        }]);
        assert!(trap_actions.iter().any(|a| matches!(
            a,
            ScriptAction::SpawnProcess { name, cpu, .. }
                if name == "leak_sys_segredo.exe" && *cpu >= 80.0
        )));

        // Matar o processo narrativo grava a pista e dispara alerta
        let killed_actions = engine.on_events(&[KernelEvent::ProcessKilled {
            pid: 660,
            process_name: "leak_sys_segredo.exe".to_string(),
            was_narrative: true,
        }]);
        assert!(killed_actions.iter().any(|a| matches!(
            a,
            ScriptAction::VfsWrite { path, .. } if path == "/home/usuario/pista_processo.txt"
        )));

        // Testa o arco narrativo do BigAmp 97: cue oculto na música grava arquivo decodificado
        let music_actions = engine.on_events(&[KernelEvent::MusicCueTriggered {
            track_path: "/home/usuario/musicas/transmissao_canal09.bmusic".to_string(),
            title: "Transmissao Canal 09 (Sinal)".to_string(),
            cue_id: "frequencia_oculta".to_string(),
            step: 16,
            payload: "COORDS: /sys/.segredo".to_string(),
        }]);
        assert!(music_actions.iter().any(|a| matches!(
            a,
            ScriptAction::VfsWrite { path, .. }
                if path == "/home/usuario/sinal_audio_decodificado.txt"
        )));

        // Testa o arco financeiro do BigMoney 97: TED >= 50 para 9912-0001-SYS libera dossie + BigASM
        engine.sync_finance_balance(100.0);
        let finance_actions = engine.on_events(&[KernelEvent::FundsSent {
            target_account: "9912-0001-SYS".to_string(),
            recipient: "Conta Anonima #77".to_string(),
            amount: 50.0,
            memo: "Chave underground".to_string(),
            new_balance: 100.0,
        }]);
        assert!(finance_actions.iter().any(|a| matches!(
            a,
            ScriptAction::VfsWrite { path, .. }
                if path == "/home/usuario/downloads/dossie_underground.txt"
        )));
        assert!(finance_actions.iter().any(|a| matches!(
            a,
            ScriptAction::UnlockDevTool(DevToolType::BigAsm)
        )));
    }

    #[test]
    fn finance_lua_api_supports_balance_add_deduct_and_bills() {
        let engine = ScriptEngine::new().unwrap();
        engine.sync_finance_balance(150.0);

        engine
            .eval_script(
                "finance_api_test.lua",
                r#"
                assert(bigos.get_balance() == 150.0)
                bigos.add_funds("RH", "Honorarios", "Bonus", 50.0)
                assert(bigos.get_balance() == 200.0)
                local ok = bigos.deduct_funds("Loja", "Software", "Disco", 75.0)
                assert(ok == true)
                assert(bigos.get_balance() == 125.0)
                local fail = bigos.deduct_funds("Loja", "Software", "Caro", 500.0)
                assert(fail == false)
                bigos.add_bill({
                    id = "bill_mod_01",
                    creditor = "Provedor X",
                    account_target = "8888-0001-NET",
                    amount = 30.0,
                    description = "Taxa extra"
                })
                "#,
            )
            .unwrap();

        let actions = engine.drain_actions();
        assert!(actions.iter().any(|a| matches!(
            a,
            ScriptAction::AddFunds { amount, .. } if (*amount - 50.0).abs() < 0.01
        )));
        assert!(actions.iter().any(|a| matches!(
            a,
            ScriptAction::AddBill(bill) if bill.id == "bill_mod_01"
        )));
    }
}
