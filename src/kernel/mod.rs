pub mod antivirus;
pub mod apps_registry;
pub mod audio;
pub mod big_asm;
pub mod big_basic;
pub mod bww;
pub mod config;
pub mod dev_challenges;
pub mod events;
pub mod finance;
pub mod mail;
pub mod process;
pub mod resources;
pub mod scripting;
pub mod vfs;
pub mod work_orders;

use antivirus::{AntivirusDatabase, ThreatDefinition, AV_DEFS_VFS_PATH, QUARANTINE_VFS_DIR};
use audio::ChiptuneEngine;
use apps_registry::{
    BbsRepository, DownloadableItem, GamesSaveData, InstalledAppsRegistry, GAMES_SAVE_VFS_PATH,
    INSTALLED_APPS_VFS_PATH,
};
use bww::{BwwPage, BwwRegistry};
use config::{SystemAppearance, UserPrefs, APPEARANCE_VFS_PATH, USER_PREFS_VFS_PATH};
use dev_challenges::{DevChallenge, DevChallengesRegistry, DevToolType, DEV_PROGRESS_VFS_PATH};
use events::{EventBus, KernelEvent, SystemCommand};
use finance::{FinanceManager, PendingBill, Transaction, FINANCE_VFS_PATH};
use mail::{EmailAttachment, EmailMessage, MailDatabase, ScheduledEmail, MAIL_DB_VFS_PATH};
use process::{AppKind, ProcessManager, WindowId};
use resources::{KillProcessOutcome, LoadTransition, SystemResources};
use vfs::{VfsError, VirtualFileSystem};
use work_orders::{WorkOrderStatus, WorkOrdersDatabase, WORK_ORDERS_VFS_PATH};

const IDLE_TICK_INTERVAL_SECS: f64 = 30.0;

/// Núcleo simulado central do BigOS (`BigKernel`).
/// Coordena EventBus, VFS isolado em memória, gerenciador de processos/janelas
/// e contador de ociosidade para futuros gatilhos narrativos.
pub struct BigKernel {
    pub events: EventBus,
    pub vfs: VirtualFileSystem,
    pub processes: ProcessManager,
    pub appearance: SystemAppearance,
    pub user_prefs: UserPrefs,
    pub mail: MailDatabase,
    pub work_orders: WorkOrdersDatabase,
    pub finance: FinanceManager,
    pub installed_apps: InstalledAppsRegistry,
    pub games_save: GamesSaveData,
    pub antivirus: AntivirusDatabase,
    pub dev_challenges: DevChallengesRegistry,
    pub pending_dev_challenge: Option<String>,
    pub magic_word_lock_active: bool,
    pub magic_word_pending_immediate: bool,
    pub magic_word_close_attempts: u32,
    pub resources: SystemResources,
    pub audio: ChiptuneEngine,
    pub bbs_repo: BbsRepository,
    pub bww: BwwRegistry,
    pub scheduled_emails: Vec<ScheduledEmail>,
    pub has_new_mail_notification: bool,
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
        let user_prefs = vfs
            .read_file(USER_PREFS_VFS_PATH)
            .ok()
            .and_then(|json| UserPrefs::from_json(&json).ok())
            .unwrap_or_default();
        let mail = vfs
            .read_file(MAIL_DB_VFS_PATH)
            .ok()
            .and_then(|json| MailDatabase::from_json(&json).ok())
            .unwrap_or_default();
        let work_orders = vfs
            .read_file(WORK_ORDERS_VFS_PATH)
            .ok()
            .and_then(|json| WorkOrdersDatabase::from_json(&json).ok())
            .unwrap_or_default();
        let finance = vfs
            .read_file(FINANCE_VFS_PATH)
            .ok()
            .and_then(|json| FinanceManager::from_json(&json).ok())
            .unwrap_or_default();
        let installed_apps = vfs
            .read_file(INSTALLED_APPS_VFS_PATH)
            .ok()
            .and_then(|json| InstalledAppsRegistry::from_json(&json).ok())
            .unwrap_or_default();
        let games_save = vfs
            .read_file(GAMES_SAVE_VFS_PATH)
            .ok()
            .and_then(|json| GamesSaveData::from_json(&json).ok())
            .unwrap_or_default();
        let antivirus = vfs
            .read_file(AV_DEFS_VFS_PATH)
            .ok()
            .and_then(|json| AntivirusDatabase::from_json(&json).ok())
            .unwrap_or_default();
        let dev_challenges = vfs
            .read_file(DEV_PROGRESS_VFS_PATH)
            .ok()
            .and_then(|json| DevChallengesRegistry::from_json(&json).ok())
            .unwrap_or_default();

        let mut kernel = Self {
            events: EventBus::new(),
            vfs,
            processes: ProcessManager::new(),
            appearance,
            user_prefs,
            mail,
            work_orders,
            finance,
            installed_apps,
            games_save,
            antivirus,
            dev_challenges,
            pending_dev_challenge: None,
            magic_word_lock_active: false,
            magic_word_pending_immediate: false,
            magic_word_close_attempts: 0,
            resources: SystemResources::new(),
            audio: ChiptuneEngine::new(),
            bbs_repo: BbsRepository::default_seeded(),
            bww: BwwRegistry::default_seeded(),
            scheduled_emails: Vec::new(),
            has_new_mail_notification: false,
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
        kernel.resources.recompute(kernel.processes.windows());

        kernel
    }

    /// Persiste a caixa postal atual em `/sys/mail_db.json` no VFS.
    pub fn save_mail_db(&mut self) {
        if let Ok(json) = self.mail.to_json() {
            let _ = self.vfs.write_system_file(MAIL_DB_VFS_PATH, &json);
        }
    }

    /// Persiste as demandas de trabalho atuais em `/sys/work_orders.json` no VFS.
    pub fn save_work_orders(&mut self) {
        if let Ok(json) = self.work_orders.to_json() {
            let _ = self.vfs.write_system_file(WORK_ORDERS_VFS_PATH, &json);
        }
    }

    /// Persiste os dados bancários do BigMoney 97 em `/sys/finance.json` no VFS.
    pub fn save_finance(&mut self) {
        if let Ok(json) = self.finance.to_json() {
            let _ = self.vfs.write_system_file(FINANCE_VFS_PATH, &json);
        }
    }

    /// Credita fundos na conta do jogador, persiste `/sys/finance.json` e dispara `FundsReceived`.
    pub fn finance_deposit(
        &mut self,
        counterparty: &str,
        category: &str,
        memo: &str,
        amount: f64,
    ) -> Result<Transaction, String> {
        let tx = self.finance.deposit(counterparty, category, memo, amount)?;
        self.save_finance();
        self.system_log.push(format!(
            "[BANK] Deposito de {} de '{}' ({})",
            finance::format_bigbucks(tx.amount),
            tx.counterparty,
            tx.category
        ));
        self.events.emit(KernelEvent::FundsReceived {
            sender: tx.counterparty.clone(),
            amount: tx.amount,
            memo: tx.memo.clone(),
            new_balance: tx.balance_after,
        });
        Ok(tx)
    }

    /// Transfere fundos da conta do jogador validando saldo, persiste `/sys/finance.json`
    /// e dispara `FundsSent` ou `InsufficientFundsAttempted`.
    pub fn finance_transfer(
        &mut self,
        target_account: &str,
        recipient_name: &str,
        category: &str,
        memo: &str,
        amount: f64,
    ) -> Result<Transaction, String> {
        let current_balance = self.finance.balance;
        match self
            .finance
            .transfer(target_account, recipient_name, category, memo, amount)
        {
            Ok(tx) => {
                self.save_finance();
                self.system_log.push(format!(
                    "[BANK] Transferencia de {} para '{}' (conta {})",
                    finance::format_bigbucks(-tx.amount),
                    tx.counterparty,
                    target_account.trim()
                ));
                self.events.emit(KernelEvent::FundsSent {
                    target_account: target_account.trim().to_string(),
                    recipient: tx.counterparty.clone(),
                    amount: -tx.amount,
                    memo: tx.memo.clone(),
                    new_balance: tx.balance_after,
                });
                Ok(tx)
            }
            Err(err) => {
                if amount.is_finite()
                    && amount > 0.0
                    && !target_account.trim().is_empty()
                    && !recipient_name.trim().is_empty()
                    && current_balance + 1e-6 < finance::round_cents(amount)
                {
                    self.events.emit(KernelEvent::InsufficientFundsAttempted {
                        attempted_amount: finance::round_cents(amount),
                        current_balance,
                    });
                }
                Err(err)
            }
        }
    }

    /// Debita fundos diretamente (usado por `bigos.deduct_funds`), emitindo `FundsSent`
    /// ou `InsufficientFundsAttempted`.
    pub fn finance_deduct(
        &mut self,
        recipient: &str,
        category: &str,
        memo: &str,
        amount: f64,
    ) -> bool {
        self.finance_transfer("DEBITO-AUTOMATICO", recipient, category, memo, amount)
            .is_ok()
    }

    /// Paga uma fatura pendente usando o saldo atual, persiste `/sys/finance.json`
    /// e dispara `BillPaid` ou `InsufficientFundsAttempted`.
    pub fn finance_pay_bill(&mut self, bill_id: &str) -> Result<Transaction, String> {
        let bill_amount = self
            .finance
            .pending_bills
            .iter()
            .find(|b| b.id == bill_id)
            .map(|b| finance::round_cents(b.amount));
        let current_balance = self.finance.balance;

        match self.finance.pay_bill(bill_id) {
            Ok(tx) => {
                self.save_finance();
                self.system_log.push(format!(
                    "[BANK] Fatura '{}' paga ({}) para {}",
                    bill_id,
                    finance::format_bigbucks(-tx.amount),
                    tx.counterparty
                ));
                self.events.emit(KernelEvent::BillPaid {
                    bill_id: bill_id.to_string(),
                    creditor: tx.counterparty.clone(),
                    amount: -tx.amount,
                });
                Ok(tx)
            }
            Err(err) => {
                if let Some(attempted) = bill_amount {
                    if current_balance + 1e-6 < attempted {
                        self.events.emit(KernelEvent::InsufficientFundsAttempted {
                            attempted_amount: attempted,
                            current_balance,
                        });
                    }
                }
                Err(err)
            }
        }
    }

    /// Adiciona (ou atualiza) uma fatura pendente no BigMoney 97 e persiste `/sys/finance.json`.
    pub fn finance_add_bill(&mut self, bill: PendingBill) {
        let desc = bill.description.clone();
        let amount = bill.amount;
        self.finance.add_bill(bill);
        self.save_finance();
        self.system_log.push(format!(
            "[BANK] Nova conta a pagar registrada: '{}' ({}).",
            desc,
            finance::format_bigbucks(amount)
        ));
    }

    /// Marca uma `WorkOrder` como `Completed`; se possuir `reward_amount`, credita
    /// automaticamente no `FinanceManager` em nome de `client_name` e dispara `FundsReceived`.
    pub fn complete_work_order(&mut self, id: &str) -> bool {
        let payout_info = if let Some(order) = self.work_orders.orders.iter_mut().find(|o| o.id == id)
        {
            if order.status == WorkOrderStatus::Completed {
                return false;
            }
            order.status = WorkOrderStatus::Completed;
            Some((
                order.client_name.clone(),
                order.title.clone(),
                order.reward_amount,
            ))
        } else {
            None
        };

        let Some((client_name, title, reward_amount)) = payout_info else {
            return false;
        };

        self.save_work_orders();
        self.system_log
            .push(format!("[TASK] Demanda '{id}' concluida ({title})."));

        if let Some(amount) = reward_amount {
            if amount > 0.0 {
                let memo = format!("Pagamento Contrato: {title}");
                let _ = self.finance_deposit(&client_name, "Honorarios", &memo, amount);
            }
        }

        true
    }

    /// Atualiza demandas ativas correspondentes ao destinatário e anexos de um e-mail enviado.
    pub fn record_work_order_submission(
        &mut self,
        to_email: &str,
        attachments: &[EmailAttachment],
    ) -> Vec<String> {
        let updated = self
            .work_orders
            .record_email_submission(to_email, attachments);
        if !updated.is_empty() {
            self.save_work_orders();
            for id in &updated {
                self.system_log.push(format!(
                    "[TASK] Demanda '{id}' entregue (anexo encaminhado para {to_email})."
                ));
                // Conclui a entrega validada e dispara o pagamento automático dos honorários
                self.complete_work_order(id);
            }
        }
        updated
    }

    /// Persiste `/sys/user_prefs.json` no VFS.
    pub fn save_user_prefs(&mut self) {
        if let Ok(json) = self.user_prefs.to_json() {
            let _ = self.vfs.write_system_file(USER_PREFS_VFS_PATH, &json);
        }
    }

    /// Marca o tutorial BigTour 97 como concluído/pulado, persiste e emite `TutorialCompleted`.
    pub fn complete_tutorial(&mut self, skipped: bool) {
        self.user_prefs.tutorial_completed = true;
        self.save_user_prefs();
        self.system_log.push(format!(
            "[TOUR] BigTour 97 encerrado (pulado={skipped}) e salvo em {USER_PREFS_VFS_PATH}."
        ));
        self.events.emit(KernelEvent::TutorialCompleted { skipped });
    }

    /// Instala um aplicativo dinâmico, persiste `/sys/installed_apps.json` e emite `AppInstalled`.
    pub fn install_app(&mut self, app_id: &str) -> bool {
        let newly_installed = self.installed_apps.install(app_id);
        if let Ok(json) = self.installed_apps.to_json() {
            let _ = self.vfs.write_system_file(INSTALLED_APPS_VFS_PATH, &json);
        }
        if newly_installed {
            self.system_log
                .push(format!("[PKG]  Aplicativo '{app_id}' instalado no BigOS."));
            self.events.emit(KernelEvent::AppInstalled {
                app_id: app_id.to_string(),
            });
        }
        newly_installed
    }

    /// Persiste `/sys/av_defs.json` no VFS.
    pub fn save_antivirus_db(&mut self) {
        if let Ok(json) = self.antivirus.to_json() {
            let _ = self.vfs.write_system_file(AV_DEFS_VFS_PATH, &json);
        }
    }

    /// Move um arquivo infectado para `/sys/quarantine/` e registra na base do BigDefender 97.
    pub fn quarantine_file(
        &mut self,
        path: &str,
        threat: &ThreatDefinition,
    ) -> Result<String, String> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        let content = self
            .vfs
            .read_file(&normalized)
            .map_err(|e| e.to_string())?;
        let fname = normalized.rsplit('/').next().unwrap_or("arquivo");
        let q_path = format!("{QUARANTINE_VFS_DIR}/{fname}.qtn");

        self.vfs
            .write_system_file(&q_path, &content)
            .map_err(|e| e.to_string())?;
        let _ = self.vfs.delete(&normalized);

        let entry = AntivirusDatabase::make_quarantine_entry(
            normalized.clone(),
            q_path.clone(),
            threat,
        );
        self.antivirus.quarantine.push(entry);
        self.save_antivirus_db();
        self.system_log.push(format!(
            "[AV]   Arquivo '{normalized}' isolado em quarentena ({q_path})."
        ));
        self.events.emit(KernelEvent::ThreatResolved {
            vfs_path: normalized,
            threat_id: threat.threat_id.clone(),
            action: "quarantined".to_string(),
        });
        Ok(q_path)
    }

    /// Restaura um arquivo da quarentena de volta para seu caminho original no VFS.
    pub fn restore_from_quarantine(&mut self, quarantine_path: &str) -> Result<String, String> {
        let idx = self
            .antivirus
            .quarantine
            .iter()
            .position(|e| e.quarantine_path == quarantine_path)
            .ok_or_else(|| "Item nao encontrado na quarentena.".to_string())?;
        let entry = self.antivirus.quarantine[idx].clone();
        let content = self
            .vfs
            .read_file(&entry.quarantine_path)
            .map_err(|e| e.to_string())?;

        self.vfs
            .write_file(&entry.original_path, &content)
            .map_err(|e| e.to_string())?;
        let _ = self.vfs.delete_system_file(&entry.quarantine_path);
        self.antivirus.quarantine.remove(idx);
        self.save_antivirus_db();
        self.system_log.push(format!(
            "[AV]   Arquivo restaurado da quarentena: {}",
            entry.original_path
        ));
        self.events.emit(KernelEvent::ThreatRestored {
            vfs_path: entry.original_path.clone(),
            threat_id: entry.threat_id,
        });
        Ok(entry.original_path)
    }

    /// Desinfeta um arquivo removendo a assinatura maliciosa e preservando conteúdo legítimo/pistas.
    pub fn cure_file(&mut self, path: &str, threat: &ThreatDefinition) -> Result<(), String> {
        let normalized = VirtualFileSystem::normalize_path("/", path);
        let content = self
            .vfs
            .read_file(&normalized)
            .map_err(|e| e.to_string())?;
        let cured = AntivirusDatabase::cure_content(&content, threat);
        self.vfs
            .write_file(&normalized, &cured)
            .map_err(|e| e.to_string())?;
        self.system_log.push(format!(
            "[AV]   Arquivo '{normalized}' desinfetado de {}.",
            threat.threat_id
        ));
        self.events.emit(KernelEvent::ThreatResolved {
            vfs_path: normalized,
            threat_id: threat.threat_id.clone(),
            action: "cured".to_string(),
        });
        Ok(())
    }

    /// Registra uma nova assinatura de ameaça em tempo de execução (ex: via Lua `bigos.register_threat`).
    pub fn register_threat(&mut self, def: ThreatDefinition) {
        self.system_log.push(format!(
            "[AV]   Nova assinatura registrada: {} ({})",
            def.threat_id, def.threat_name
        ));
        self.antivirus.register_threat(def);
        self.save_antivirus_db();
    }

    /// Injeta a assinatura de uma ameaça em um arquivo existente ou novo no VFS.
    pub fn infect_file(&mut self, vfs_path: &str, threat_id: &str, payload_extra: &str) {
        let normalized = VirtualFileSystem::normalize_path("/", vfs_path);
        let signature = self
            .antivirus
            .definitions
            .iter()
            .find(|d| d.threat_id == threat_id)
            .map(|d| d.signature_pattern.clone())
            .unwrap_or_else(|| format!("SIG::{threat_id}"));

        let existing = self.vfs.read_file(&normalized).unwrap_or_default();
        if existing.contains(&signature) {
            return;
        }

        let mut new_content = existing;
        if !new_content.is_empty() && !new_content.ends_with('\n') {
            new_content.push('\n');
        }
        new_content.push_str(&format!("{signature} :: {threat_id}\n"));
        if !payload_extra.trim().is_empty() {
            new_content.push_str(payload_extra);
            if !new_content.ends_with('\n') {
                new_content.push('\n');
            }
        }

        if let Err(err) = self.vfs.write_file(&normalized, &new_content) {
            self.system_log
                .push(format!("[AV]   Falha ao infectar '{normalized}': {err}"));
        } else {
            self.system_log
                .push(format!("[AV]   Assinatura '{threat_id}' injetada em '{normalized}'."));
        }
    }

    /// Ativa ou desativa o estado visual leve de infecção narrativa (persistido em `/sys/av_defs.json`).
    pub fn set_system_glitched(&mut self, enabled: bool, intensity: f32) {
        self.antivirus.system_glitched = enabled;
        self.antivirus.glitch_intensity = if enabled {
            intensity.clamp(0.05, 1.0)
        } else {
            0.0
        };
        if enabled {
            let boost = (68.0 + self.antivirus.glitch_intensity * 18.0).clamp(72.0, 88.0);
            self.resources.add_stress_modifier(
                "glitch_worm_canal09",
                "canal09_worm.exe",
                boost,
                14_336,
                42.0,
                28.0,
                true,
                self.processes.windows(),
            );
        } else {
            self.resources
                .remove_stress_modifier("glitch_worm_canal09", self.processes.windows());
        }
        self.save_antivirus_db();
        self.check_resource_load_transitions();
    }

    /// Injeta um processo narrativo no BigMonitor 97 (via `bigos.spawn_process`).
    pub fn spawn_narrative_process(
        &mut self,
        name: &str,
        cpu: f32,
        ram_kb: u32,
        can_kill: bool,
    ) {
        let mod_id = format!("lua_proc:{}", name.to_lowercase());
        self.resources.add_stress_modifier(
            mod_id,
            name.to_string(),
            cpu,
            ram_kb,
            (cpu * 0.35).clamp(0.0, 80.0),
            (cpu * 0.20).clamp(0.0, 60.0),
            can_kill,
            self.processes.windows(),
        );
        self.system_log.push(format!(
            "[MON]  Processo narrativo injetado: '{name}' (CPU +{cpu:.1}%, RAM {ram_kb} KB)."
        ));
        self.check_resource_load_transitions();
    }

    /// Remove um processo narrativo pelo nome (via `bigos.kill_process`).
    pub fn kill_narrative_process_by_name(&mut self, process_name: &str) -> bool {
        if let Some(KillProcessOutcome::NarrativeProcessKilled { pid, name, .. }) = self
            .resources
            .kill_narrative_by_name(process_name, self.processes.windows())
        {
            self.system_log.push(format!(
                "[MON]  Processo narrativo '{name}' (PID {pid}) encerrado via script."
            ));
            self.events.emit(KernelEvent::ProcessKilled {
                pid,
                process_name: name,
                was_narrative: true,
            });
            self.check_resource_load_transitions();
            true
        } else {
            false
        }
    }

    /// Define ou remove uma carga anônima de recursos (via `bigos.set_resource_stress`).
    pub fn set_resource_stress(&mut self, stress_id: &str, cpu_extra: f32, ram_extra_kb: u32) {
        self.resources.set_anonymous_stress(
            stress_id,
            cpu_extra,
            ram_extra_kb,
            self.processes.windows(),
        );
        self.system_log.push(format!(
            "[MON]  Estresse anonimo '{stress_id}' atualizado (CPU +{cpu_extra:.1}%, RAM +{ram_extra_kb} KB)."
        ));
        self.check_resource_load_transitions();
    }

    /// Emite `SystemOverloaded` ou `SystemLoadNormalized` quando a CPU cruza os limiares (>85% / <50%).
    pub fn check_resource_load_transitions(&mut self) {
        if let Some(transition) = self.resources.take_load_transition() {
            match transition {
                LoadTransition::Overloaded {
                    cpu_percent,
                    ram_percent,
                    cause,
                } => {
                    self.system_log.push(format!(
                        "[MON]  ALERTA: Sistema sobrecarregado (CPU {cpu_percent:.1}%, RAM {ram_percent:.1}%, causa: {cause})."
                    ));
                    self.events.emit(KernelEvent::SystemOverloaded {
                        cpu_percent,
                        ram_percent,
                        cause,
                    });
                }
                LoadTransition::Normalized => {
                    self.system_log
                        .push("[MON]  Carga do sistema normalizada (<50% CPU).".to_string());
                    self.events.emit(KernelEvent::SystemLoadNormalized);
                }
            }
        }
    }

    /// Atualiza o simulador de recursos (CPU, RAM, Disco, Rede e processos).
    pub fn update_resources(&mut self, dt_secs: f64) {
        self.resources.update(dt_secs, self.processes.windows());
        self.check_resource_load_transitions();
    }

    /// Carrega e inicia a reprodução de um arquivo `.bmusic` armazenado no VFS.
    pub fn play_music_file(&mut self, vfs_path: &str) -> Result<String, String> {
        let normalized = VirtualFileSystem::normalize_path("/", vfs_path);
        let source = self
            .vfs
            .read_file(&normalized)
            .map_err(|e| format!("Falha ao ler '{normalized}': {e}"))?;
        let title = self.audio.load_and_play(&source, &normalized)?;
        self.system_log
            .push(format!("[AUD]  BigAmp 97 tocando '{title}' ({normalized})."));
        self.events.emit(KernelEvent::MusicStarted {
            track_path: normalized,
            title: title.clone(),
        });
        Ok(title)
    }

    /// Para a reprodução atual no BigAmp 97 e emite `MusicStopped` se estava tocando.
    pub fn stop_music(&mut self) {
        if let Some((track_path, title)) = self.audio.stop() {
            self.system_log
                .push(format!("[AUD]  BigAmp 97 parado: '{title}'."));
            self.events.emit(KernelEvent::MusicStopped { track_path, title });
        }
    }

    /// Atualiza o motor de áudio chiptune e emite no `EventBus` os cues disparados pela música.
    pub fn update_audio(&mut self, dt_secs: f64) {
        let cues = self.audio.tick(dt_secs);
        for cue in cues {
            self.system_log.push(format!(
                "[AUD]  Cue narrativo '{}' no passo {} de '{}'",
                cue.cue_id, cue.step, cue.title
            ));
            if let Some(comment) = cue.big_say {
                self.events
                    .emit(KernelEvent::BigCommentRequested { text: comment });
            }
            self.events.emit(KernelEvent::MusicCueTriggered {
                track_path: cue.track_path,
                title: cue.title,
                cue_id: cue.cue_id,
                step: cue.step,
                payload: cue.payload,
            });
        }
    }

    /// Tenta finalizar um processo pelo PID a partir do BigMonitor 97.
    pub fn kill_simulated_process(&mut self, pid: u32) -> KillProcessOutcome {
        let outcome = self.resources.kill_process(pid, self.processes.windows());
        match &outcome {
            KillProcessOutcome::ProtectedSystemProcess { pid, name } => {
                self.system_log.push(format!(
                    "[MON]  Tentativa bloqueada de encerrar processo vital '{name}' (PID {pid})."
                ));
                self.events.emit(KernelEvent::ProcessKillBlocked {
                    pid: *pid,
                    process_name: name.clone(),
                });
            }
            KillProcessOutcome::NarrativeProcessKilled {
                pid,
                name,
                modifier_id,
            } => {
                if modifier_id == "glitch_worm_canal09" {
                    self.antivirus.system_glitched = false;
                    self.antivirus.glitch_intensity = 0.0;
                    self.save_antivirus_db();
                }
                if modifier_id == "magicword_lock" {
                    self.dismiss_magic_word("process_killed");
                }
                self.system_log.push(format!(
                    "[MON]  Processo suspeito '{name}' (PID {pid}) finalizado — sobrecarga aliviada."
                ));
                self.events.emit(KernelEvent::ProcessKilled {
                    pid: *pid,
                    process_name: name.clone(),
                    was_narrative: true,
                });
                self.check_resource_load_transitions();
            }
            KillProcessOutcome::AppProcessKilled {
                pid,
                name,
                window_id,
            } => {
                self.dispatch(SystemCommand::CloseWindow(*window_id));
                self.system_log
                    .push(format!("[MON]  Tarefa '{name}' (PID {pid}) encerrada."));
                self.events.emit(KernelEvent::ProcessKilled {
                    pid: *pid,
                    process_name: name.clone(),
                    was_narrative: false,
                });
                self.check_resource_load_transitions();
            }
            KillProcessOutcome::NotFound => {}
        }
        outcome
    }

    /// Procura arquivos `.def` em `/home/usuario/downloads/` e atualiza as vacinas do BigDefender 97.
    pub fn update_av_definitions_from_downloads(&mut self) -> Result<(usize, String), String> {
        let entries = self
            .vfs
            .list_dir(mail::DOWNLOADS_VFS_DIR, false)
            .unwrap_or_default();
        let def_files: Vec<String> = entries
            .into_iter()
            .filter(|e| !e.is_dir && e.name.ends_with(".def"))
            .map(|e| e.path)
            .collect();

        if def_files.is_empty() {
            return Err(
                "Nenhum arquivo .def encontrado em /home/usuario/downloads/. Baixe 'vacinas_v105.def' na BBBS (Utilitarios)."
                    .to_string(),
            );
        }

        let mut total_added = 0usize;
        for path in def_files {
            if let Ok(content) = self.vfs.read_file(&path) {
                total_added += self.antivirus.apply_def_file(&content)?;
            }
        }
        self.save_antivirus_db();
        let ver = self.antivirus.version.clone();
        self.system_log.push(format!(
            "[AV]   Vacinas atualizadas (+{total_added} definicoes): {ver}"
        ));
        self.events.emit(KernelEvent::VirusDefsUpdated {
            new_version: ver.clone(),
        });
        Ok((total_added, ver))
    }

    /// Persiste `/sys/games_save.json` no VFS.
    pub fn save_games_data(&mut self) {
        if let Ok(json) = self.games_save.to_json() {
            let _ = self.vfs.write_system_file(GAMES_SAVE_VFS_PATH, &json);
        }
    }

    /// Persiste `/sys/dev_progress.json` no VFS.
    pub fn save_dev_progress(&mut self) {
        if let Ok(json) = self.dev_challenges.to_json() {
            let _ = self.vfs.write_system_file(DEV_PROGRESS_VFS_PATH, &json);
        }
    }

    /// Marca um desafio do BigDev Studio como resolvido, persiste e emite `DevChallengeSolved`.
    pub fn solve_dev_challenge(
        &mut self,
        challenge_id: &str,
        lines_used: usize,
        cycles_used: usize,
        code: &str,
    ) {
        self.dev_challenges
            .mark_solved(challenge_id, lines_used, cycles_used, code);
        self.save_dev_progress();
        self.system_log.push(format!(
            "[DEV]  Desafio '{challenge_id}' resolvido ({lines_used} linhas, {cycles_used} ciclos)."
        ));
        self.events.emit(KernelEvent::DevChallengeSolved {
            challenge_id: challenge_id.to_string(),
            lines_used,
            cycles_used,
        });
    }

    /// Desbloqueia uma ferramenta do BigDev Studio (`BigFlow`, `BigBasic`, `BigRad`, `BigAsm`).
    pub fn unlock_dev_tool(&mut self, tool: DevToolType) -> bool {
        self.install_app("bigdev");
        let is_new = self.install_app(tool.app_id());
        self.system_log.push(format!(
            "[DEV]  Ferramenta '{}' desbloqueada no BigDev Studio.",
            tool.label()
        ));
        is_new
    }

    /// Registra dinamicamente um novo desafio no BigDev Studio (ex: via Lua).
    pub fn register_dev_challenge(&mut self, challenge: DevChallenge) {
        self.system_log.push(format!(
            "[DEV]  Novo desafio registrado: '{}' ({}).",
            challenge.id,
            challenge.required_tool.as_str()
        ));
        self.dev_challenges.register_challenge(challenge);
        self.save_dev_progress();
    }

    /// Abre o BigDev Studio já focado em um desafio específico.
    pub fn open_dev_challenge(&mut self, challenge_id: &str) {
        if let Some(tool) = self
            .dev_challenges
            .get(challenge_id)
            .map(|c| c.required_tool)
        {
            self.unlock_dev_tool(tool);
        }
        self.pending_dev_challenge = Some(challenge_id.to_string());
        self.dispatch(SystemCommand::OpenApp(AppKind::BigDev));
    }

    /// Ativa a trava visual/sonora do MagicWord e injeta o processo `magicword_lock.exe` no BigMonitor 97.
    pub fn activate_magic_word_lock(&mut self, reason: &str) {
        if !self.magic_word_lock_active {
            self.magic_word_lock_active = true;
            self.magic_word_close_attempts = 0;
            self.resources.add_stress_modifier(
                "magicword_lock",
                "magicword_lock.exe",
                24.0,
                4_096,
                6.0,
                0.0,
                true,
                self.processes.windows(),
            );
            self.system_log.push(format!(
                "[SEC]  MagicWord ativado ('{reason}'): trava de janela e audio em loop."
            ));
            self.events.emit(KernelEvent::MagicWordTriggered {
                reason: reason.to_string(),
            });
        }
    }

    /// Encerra a trava do MagicWord, remove `magicword_lock.exe`, fecha a janela e emite `MagicWordDismissed`.
    pub fn dismiss_magic_word(&mut self, method: &str) {
        self.magic_word_lock_active = false;
        self.magic_word_pending_immediate = false;
        self.magic_word_close_attempts = 0;
        self.resources
            .remove_stress_modifier("magicword_lock", self.processes.windows());
        if let Some(win_id) = self
            .processes
            .windows()
            .iter()
            .find(|w| matches!(w.app, AppKind::MagicWord))
            .map(|w| w.id)
        {
            self.dispatch(SystemCommand::CloseWindow(win_id));
        }
        self.system_log.push(format!(
            "[SEC]  MagicWord encerrado (metodo: {method})."
        ));
        self.events.emit(KernelEvent::MagicWordDismissed {
            method: method.to_string(),
        });
    }

    pub fn record_game_score(&mut self, game_id: &str, score: u32, level: u32) {
        self.games_save.record_score(game_id, score, level);
        self.save_games_data();
        self.events.emit(KernelEvent::GameScoreUpdated {
            game_id: game_id.to_string(),
            score,
            level,
        });
    }

    pub fn record_game_milestone(&mut self, game_id: &str, milestone_id: &str, value: u32) -> bool {
        let is_new = self.games_save.record_milestone(game_id, milestone_id);
        self.save_games_data();
        if is_new {
            self.system_log.push(format!(
                "[GAME] Marco atingido em '{game_id}': {milestone_id} (valor={value})"
            ));
            self.events.emit(KernelEvent::GameMilestoneReached {
                game_id: game_id.to_string(),
                milestone_id: milestone_id.to_string(),
                value,
            });
        }
        is_new
    }

    pub fn record_game_over(&mut self, game_id: &str, final_score: u32, won: bool) {
        self.games_save
            .record_game_over(game_id, final_score, won);
        self.save_games_data();
        self.events.emit(KernelEvent::GameOver {
            game_id: game_id.to_string(),
            final_score,
            won,
        });
    }

    /// Registra ou atualiza uma página da Bigode Wide Web (`bww://`) via Lua.
    pub fn register_bww_page(&mut self, page: BwwPage) {
        self.system_log.push(format!(
            "[BWW]  Pagina registrada: {} ({})",
            page.url, page.title
        ));
        self.bww.register_page(page);
    }

    /// Adiciona um novo arquivo baixável à filebase da BBBS (ex: via Lua `bigos.add_bbs_file`).
    pub fn add_bbs_file(&mut self, item: DownloadableItem) {
        self.system_log.push(format!(
            "[BBBS] Novo arquivo adicionado a filebase: {} ({} KB)",
            item.filename, item.size_kb
        ));
        self.bbs_repo.add_file(item);
    }

    /// Injeta um novo e-mail na caixa postal, persiste em `/sys/mail_db.json`,
    /// ativa a notificação visual na barra de tarefas e emite `EmailReceived`.
    pub fn deliver_email(&mut self, msg: EmailMessage) {
        let sender = msg.sender_name.clone();
        let subject = msg.subject.clone();
        let id = self.mail.push_incoming(msg);
        self.save_mail_db();
        self.has_new_mail_notification = true;
        self.system_log
            .push(format!("[MAIL] Novo e-mail recebido de '{sender}': {subject}"));
        self.events.emit(KernelEvent::EmailReceived {
            id,
            sender,
            subject,
        });
    }

    /// Agenda o recebimento de um e-mail após `delay_secs` segundos.
    pub fn schedule_email(&mut self, delay_secs: f64, message: EmailMessage) {
        let clamped = delay_secs.max(0.0);
        if clamped <= 0.0 {
            self.deliver_email(message);
        } else {
            self.scheduled_emails.push(ScheduledEmail {
                remaining_secs: clamped,
                message,
            });
        }
    }

    /// Atualiza o temporizador de e-mails agendados e entrega os que venceram.
    pub fn update_scheduled_emails(&mut self, dt_secs: f64) {
        if self.scheduled_emails.is_empty() {
            return;
        }
        let dt = dt_secs.max(0.0);
        let mut ready = Vec::new();
        let mut i = 0;
        while i < self.scheduled_emails.len() {
            self.scheduled_emails[i].remaining_secs -= dt;
            if self.scheduled_emails[i].remaining_secs <= 0.0 {
                ready.push(self.scheduled_emails.remove(i).message);
            } else {
                i += 1;
            }
        }
        for msg in ready {
            self.deliver_email(msg);
        }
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
                SystemCommand::RunBgame(path) => {
                    let normalized = VirtualFileSystem::normalize_path("/", &path);
                    let app = AppKind::BigArcade {
                        script_path: normalized.clone(),
                    };
                    let id = self.processes.spawn(app.clone());
                    self.system_log.push(format!(
                        "[GAME] BigArcade iniciado: '{normalized}' (win #{})",
                        id.0
                    ));
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app,
                    });
                }
                SystemCommand::PlayMusic(path) => {
                    let id = self.processes.spawn(AppKind::MusicPlayer);
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app: AppKind::MusicPlayer,
                    });
                    if let Err(err) = self.play_music_file(&path) {
                        self.system_log
                            .push(format!("[AUD]  Erro ao abrir '{path}': {err}"));
                    }
                }
                SystemCommand::TriggerMagicWord {
                    immediate_lock,
                    reason,
                } => {
                    self.magic_word_pending_immediate = immediate_lock;
                    let id = self.processes.spawn(AppKind::MagicWord);
                    self.events.emit(KernelEvent::AppOpened {
                        window_id: id,
                        app: AppKind::MagicWord,
                    });
                    if immediate_lock {
                        self.activate_magic_word_lock(&reason);
                    }
                }
                SystemCommand::DismissMagicWord { method } => {
                    self.dismiss_magic_word(&method);
                }
                SystemCommand::RequestShutdown => {
                    self.system_log
                        .push("[SYS]  Solicitacao de desligamento recebida.".to_string());
                    self.events.emit(KernelEvent::ShutdownRequested);
                }
                SystemCommand::RequestFactoryReset => {
                    self.system_log.push(
                        "[SYS]  Solicitacao de restauracao de fabrica recebida.".to_string(),
                    );
                    self.events.emit(KernelEvent::FactoryResetRequested);
                }
                SystemCommand::StartTutorial => {
                    self.system_log
                        .push("[TOUR] BigTour 97 iniciado pelo usuario.".to_string());
                    self.events.emit(KernelEvent::TutorialStarted);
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
                        if matches!(app, AppKind::MagicWord) && self.magic_word_lock_active {
                            self.magic_word_close_attempts =
                                self.magic_word_close_attempts.saturating_add(1);
                            self.events.emit(KernelEvent::WindowCloseAttempted {
                                window_id: id,
                                app,
                                allowed: false,
                            });
                            self.events.emit(KernelEvent::MagicWordCloseBlocked {
                                attempt: self.magic_word_close_attempts,
                            });
                            continue;
                        }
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

        // Conecta o simulador de recursos automaticamente aos eventos do frame
        let frame_snapshot = self.events.frame_events().to_vec();
        if !frame_snapshot.is_empty() {
            self.resources
                .on_kernel_events(&frame_snapshot, self.processes.windows());
        }
        if !closed_windows.is_empty() {
            self.resources.recompute(self.processes.windows());
        }
        self.check_resource_load_transitions();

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

    #[test]
    fn completing_work_order_auto_credits_finance_and_emits_funds_received() {
        let mut kernel = BigKernel::new();
        kernel.tick(); // limpa evento de boot
        assert_eq!(kernel.finance.balance, 150.00);

        assert!(kernel.complete_work_order("job_01_relatorio_pendente"));
        assert_eq!(kernel.finance.balance, 235.00);

        kernel.tick();
        assert!(kernel.events.frame_events().iter().any(|ev| matches!(
            ev,
            KernelEvent::FundsReceived { amount, new_balance, memo, .. }
                if (*amount - 85.0).abs() < 0.01
                    && (*new_balance - 235.0).abs() < 0.01
                    && memo.contains("Pagamento Contrato:")
        )));

        // Tentar transferir acima do saldo emite InsufficientFundsAttempted
        assert!(kernel
            .finance_transfer("9912-0001-SYS", "Conta #77", "Transferencia", "Caro", 999.0)
            .is_err());
        kernel.tick();
        assert!(kernel.events.frame_events().iter().any(|ev| matches!(
            ev,
            KernelEvent::InsufficientFundsAttempted { attempted_amount, .. }
                if (*attempted_amount - 999.0).abs() < 0.01
        )));
    }
}
