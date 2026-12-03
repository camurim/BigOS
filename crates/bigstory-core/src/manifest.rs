use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

pub const DEFAULT_MANIFEST_FILENAME: &str = "bigos_manifest.json";

/// Contrato de um aplicativo existente no BigOS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppContract {
    pub name: String,
    pub process_name: String,
    pub description: String,
}

/// Contrato de um evento do `EventBus` do BigOS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventContract {
    pub name: String,
    pub fields: Vec<String>,
    pub description: String,
}

/// Contrato de uma função exposta na tabela global `bigos.*` da VM Lua.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LuaFunctionContract {
    /// Nome da função sem o prefixo `bigos.` (ex: `"on_event"`).
    pub name: String,
    pub signature: String,
    pub returns: String,
    pub description: String,
}

/// Manifesto completo do contrato real do motor do BigOS.
/// Pode ser carregado de um `bigos_manifest.json` externo ou usado a partir da versão embutida.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BigOsManifest {
    pub version: String,
    pub apps: Vec<AppContract>,
    pub events: Vec<EventContract>,
    pub lua_api: Vec<LuaFunctionContract>,
    pub vfs_directories: Vec<String>,
    #[serde(default)]
    pub installable_app_ids: Vec<String>,
    #[serde(default)]
    pub bbs_categories: Vec<String>,
    pub constraints: Vec<String>,
}

impl Default for BigOsManifest {
    fn default() -> Self {
        Self::embedded_default()
    }
}

impl BigOsManifest {
    /// Carrega de `external_path` (se fornecido) ou de `./bigos_manifest.json` (se existir);
    /// caso contrário, retorna o manifesto embutido.
    pub fn load_from_file_or_default(external_path: Option<&Path>) -> Result<Self, String> {
        if let Some(path) = external_path {
            return Self::load_from_file(path);
        }
        let default_path = Path::new(DEFAULT_MANIFEST_FILENAME);
        if default_path.is_file() {
            return Self::load_from_file(default_path);
        }
        Ok(Self::embedded_default())
    }

    pub fn load_from_file(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path)
            .map_err(|e| format!("Falha ao ler manifesto '{}': {e}", path.display()))?;
        serde_json::from_str(&raw)
            .map_err(|e| format!("Erro ao interpretar JSON do manifesto '{}': {e}", path.display()))
    }

    pub fn to_json_pretty(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    /// Retorna o contrato oficial embutido refletindo o estado real atual do BigOS.
    pub fn embedded_default() -> Self {
        Self {
            version: "0.1.0".to_string(),
            apps: vec![
                app("Terminal", "bigsh", "Shell retro com comandos VFS (ls, cat, unlock, rm, neofetch, logs, play)."),
                app("Explorador de Arquivos", "bigfm", "Navegador visual do VFS em memoria; duplo clique abre .txt, .bgame e .bmusic."),
                app("Bloco de Notas", "bignote", "Editor de texto simples para arquivos do VFS."),
                app("BigMail", "bigmail", "Cliente de e-mail anos 90 com anexos bidirecionais do VFS (recebimento, composicao e resposta) e respostas narrativas."),
                app("Minhas Demandas", "bigtasks", "Quadro de Tarefas/Demandas de Trabalho persistido em /sys/work_orders.json, integrado aos anexos do BigMail."),
                app("BigMoney 97", "bigmoney", "Aplicativo financeiro retro estilo MS Money 95/Quicken em BigBucks (B$), persistido em /sys/finance.json (Livro-Razao, TED e Contas a Pagar)."),
                app("BBBS", "bbbs", "Bulletin Board System (14400 bps) com area de downloads ZMODEM e instaladores."),
                app("BigoBrowser 1.0", "bigobrowser", "Navegador hibrido para paginas bww:// (Bigode Wide Web) e web textual basica."),
                app("BigDefender 97", "bigdefender", "Antivirus retro com varredura no VFS, quarentena (/sys/quarantine), cura e vacinas .def."),
                app("BigMonitor 97", "bigmonitor", "Monitor de CPU/RAM (64 MB)/Disco/Rede e gerenciador de processos (Finalizar Tarefa)."),
                app("BigAmp 97", "bigamp", "Tocador de chiptunes programaveis .bmusic estilo Winamp com cues narrativos."),
                app("BigDev Studio", "bigdev", "IDE retro unificada com 4 modos: BigFlow 97, BigBASIC, BigStudio RAD e BigASM (chip Big86)."),
                app("MagicWord (Sec. Sim)", "magicword", "Aplicativo/virus falso interativo ('Ah ah ah, voce nao disse a palavra magica!')."),
                app("Campo Minado do Bigode", "big_mines", "Jogo classico 9x9 instalavel via BBBS."),
                app("BigSnake 97", "big_snake", "Jogo arcade Snake instalavel via BBBS/bww."),
                app("BigArcade", "bigarcade", "Runtime de minigames 2D interpretados em Lua (.bgame)."),
                app("Painel de Aparencia", "bigstyle", "Personalizacao de temas (BigOS Padrao, IRIX Indigo, Amiga Workbench, Terminal Fosforo, Hot Dog Stand)."),
                app("Assistente Big", "big-assistant", "Assistente virtual ranzinza/sarcastico conectado ao EventBus com balao flutuante."),
                app("Sobre o BigOS", "big-about", "Janela informativa sobre o sistema operacional BigOS."),
            ],
            events: vec![
                ev("SystemBooted", &["is_restart"], "Ao concluir o boot frio ou reinicio."),
                ev("ShutdownRequested", &[], "Ao solicitar desligamento no Menu Iniciar."),
                ev("FactoryResetRequested", &[], "Ao solicitar restauracao de fabrica."),
                ev("AppOpened", &["window_id", "app"], "Ao abrir qualquer janela interna."),
                ev("WindowCloseAttempted", &["window_id", "app", "allowed"], "Ao tentar fechar uma janela."),
                ev("IdleTick", &["elapsed_secs"], "A cada 30s de inatividade."),
                ev("BigSummoned", &[], "Ao clicar em Chamar o Big."),
                ev("CoffeeBreakChosen", &[], "Ao escolher pausa pro cafe no modal de desligamento."),
                ev("AppearanceChanged", &["theme_name", "is_ugly"], "Ao aplicar tema no Painel de Aparencia."),
                ev("BigCommentRequested", &["text"], "Quando um .bgame ou .bmusic solicita um comentario do Big."),
                ev("CommandExecuted", &["command", "args", "cwd", "success"], "Apos executar comando no Terminal bigsh."),
                ev("FileRead", &["path", "success"], "Ao ler arquivo no VFS."),
                ev("FileWritten", &["path"], "Ao gravar arquivo ou pasta no VFS."),
                ev("FileDeleted", &["path", "success"], "Ao remover arquivo no VFS."),
                ev("FileUnlocked", &["path"], "Ao destravar arquivo protegido com unlock."),
                ev("FileAccessDenied", &["path", "reason"], "Ao tentar acessar arquivo bloqueado ou readonly."),
                ev("EmailReceived", &["id", "sender", "subject"], "Quando um e-mail chega no BigMail."),
                ev("EmailRead", &["id", "subject", "folder"], "Ao abrir um e-mail no BigMail."),
                ev("EmailReplied", &["id", "choice_id", "tone"], "Ao responder via modal narrativo no BigMail."),
                ev("CustomEmailSent", &["to", "subject", "body"], "Ao enviar e-mail livre no BigMail."),
                ev("AttachmentExtracted", &["filename", "vfs_path"], "Ao salvar/abrir um anexo do BigMail no VFS."),
                ev("BbsConnected", &[], "Ao conectar na BBBS."),
                ev("FileDownloaded", &["source", "filename", "vfs_path"], "Ao baixar arquivo na BBBS ou BigoBrowser."),
                ev("AppInstalled", &["app_id"], "Ao instalar app baixado."),
                ev("WebPageVisited", &["url", "is_bww"], "Ao navegar para pagina bww:// ou web no BigoBrowser."),
                ev("BwwFormSubmitted", &["url", "input"], "Ao enviar formulario em pagina bww://."),
                ev("ExternalDownloadBlocked", &["url"], "Quando download externo HTTP e bloqueado (403-BIG)."),
                ev("AntivirusScanStarted", &["scan_type"], "Ao iniciar varredura no BigDefender 97."),
                ev("AntivirusScanFinished", &[], "Ao concluir varredura no BigDefender 97."),
                ev("ThreatDetected", &["vfs_path", "threat_id", "threat_name"], "Ao detectar ameaca no VFS."),
                ev("ThreatResolved", &["vfs_path", "threat_id", "action"], "Ao colocar em quarentena, curar ou excluir ameaca."),
                ev("ThreatRestored", &["vfs_path", "threat_id"], "Ao restaurar arquivo da quarentena."),
                ev("VirusDefsUpdated", &["new_version"], "Ao atualizar vacinas .def no BigDefender 97."),
                ev("SystemOverloaded", &["cpu_percent", "ram_percent", "cause"], "Quando a CPU ultrapassa 85%."),
                ev("SystemLoadNormalized", &[], "Quando a CPU volta abaixo de 50%."),
                ev("ProcessKilled", &["pid", "process_name", "was_narrative"], "Ao finalizar um processo no BigMonitor 97."),
                ev("ProcessKillBlocked", &["pid", "process_name"], "Ao tentar matar processo vital do kernel."),
                ev("GameStarted", &["game_id"], "Ao iniciar jogo nativo ou .bgame."),
                ev("GameScoreUpdated", &["game_id", "score", "level"], "Ao atualizar pontuacao de jogo."),
                ev("GameMilestoneReached", &["game_id", "milestone_id", "value"], "Ao atingir marco narrativo em jogo."),
                ev("GameOver", &["game_id", "final_score", "won"], "Ao encerrar partida."),
                ev("MusicStarted", &["track_path", "title"], "Ao iniciar faixa .bmusic no BigAmp 97."),
                ev("MusicStopped", &["track_path", "title"], "Ao parar faixa no BigAmp 97."),
                ev("MusicCueTriggered", &["track_path", "title", "cue_id", "step", "payload"], "Quando um cue narrativo dispara numa faixa .bmusic."),
                ev("DevChallengeOpened", &["challenge_id", "tool"], "Ao abrir desafio no BigDev Studio."),
                ev("DevChallengeSolved", &["challenge_id", "lines_used", "cycles_used"], "Ao resolver desafio no BigDev Studio."),
                ev("DevChallengeFailed", &["challenge_id", "reason"], "Quando desafio falha por erro ou loop infinito."),
                ev("MagicWordTriggered", &["reason"], "Quando a trava do MagicWord e ativada."),
                ev("MagicWordCloseBlocked", &["attempt"], "Quando usuario tenta fechar janela do MagicWord."),
                ev("MagicWordEasterEgg", &["kind"], "Quando easter egg do MagicWord e acionado."),
                ev("MagicWordDismissed", &["method"], "Quando o MagicWord e encerrado."),
                ev("TutorialStarted", &[], "Quando o tutorial interativo BigTour 97 e iniciado."),
                ev("TutorialCompleted", &["skipped"], "Ao concluir ou pular o BigTour 97 (salvo em /sys/user_prefs.json)."),
                ev("FundsReceived", &["sender", "amount", "memo", "new_balance"], "Ao receber BigBucks na conta do BigMoney 97 (ex: pagamento de WorkOrder ou bigos.add_funds)."),
                ev("FundsSent", &["target_account", "recipient", "amount", "memo", "new_balance"], "Ao enviar TED no BigMoney 97 ou debitar via bigos.deduct_funds."),
                ev("BillPaid", &["bill_id", "creditor", "amount"], "Ao quitar uma fatura pendente em Contas a Pagar no BigMoney 97."),
                ev("InsufficientFundsAttempted", &["attempted_amount", "current_balance"], "Ao tentar transferir, pagar conta ou debitar sem saldo suficiente."),
            ],
            lua_api: vec![
                func("on_event", "bigos.on_event(event_name, function(data) ... end)", "nil", "Registra listener no EventBus (aceita '*' para todos)."),
                func("log", "bigos.log(mensagem)", "nil", "Grava linha no log do kernel (visivel no comando 'logs')."),
                func("big_say", "bigos.big_say(texto, humor?)", "nil", "Faz o Big falar no balao. Humores: Entediado, Sarcastico, Irritado, Ranzinza, Surpreso."),
                func("alert", "bigos.alert(titulo, mensagem)", "nil", "Exibe popup de alerta retro no desktop."),
                func("show_alert", "bigos.show_alert(titulo, mensagem)", "nil", "Alias de bigos.alert."),
                func("vfs_write", "bigos.vfs_write(caminho, conteudo)", "nil", "Grava ou sobrescreve arquivo no VFS em memoria."),
                func("open_file", "bigos.open_file(caminho)", "nil", "Abre arquivo do VFS no Bloco de Notas."),
                func("send_email", "bigos.send_email({ id?, sender_name?, sender_address?, subject?, timestamp?, body, folder?, starred?, attachments?, reply_options? })", "nil", "Entrega e-mail imediatamente no BigMail (folder: Inbox|Sent|Drafts|Trash|Spam)."),
                func("schedule_email", "bigos.schedule_email(delay_secs, { id?, sender_name?, sender_address?, subject?, timestamp?, body, folder?, starred?, attachments?, reply_options? })", "nil", "Agenda e-mail no BigMail apos N segundos."),
                func("add_bbs_file", "bigos.add_bbs_file({ id?, category?, filename, size_kb?, description?, target_vfs_path?, payload_content?, unlocks_app? })", "nil", "Adiciona arquivo baixavel na BBBS (category: Utilitarios | Internet & Rede | Jogos & Lazer | Documentos Confidenciais)."),
                func("register_bww_page", "bigos.register_bww_page(url, { title?, body?, blocks?: [{ type: heading|subheading|paragraph|banner|link|download|divider, ... }] })", "nil", "Cria ou atualiza pagina bww:// no BigoBrowser."),
                func("register_threat", "bigos.register_threat({ threat_id, threat_name?, severity?, signature_pattern?, description?, can_cure? })", "nil", "Registra assinatura de virus no BigDefender 97 (severity: Baixa | Alta | Critica)."),
                func("infect_file", "bigos.infect_file(vfs_path, threat_id, payload_extra?)", "nil", "Injeta assinatura de virus em arquivo do VFS."),
                func("set_system_glitched", "bigos.set_system_glitched(ativo, intensidade?)", "nil", "Ativa/desativa overlay CRT de glitch narrativo (intensidade 0.05..1.0, padrao 0.45)."),
                func("spawn_process", "bigos.spawn_process({ name, cpu?, ram_kb?, can_kill? })", "nil", "Injeta processo narrativo no BigMonitor 97 (padrao cpu=50, ram_kb=8192, can_kill=true)."),
                func("kill_process", "bigos.kill_process(process_name)", "nil", "Remove processo narrativo pelo nome."),
                func("set_resource_stress", "bigos.set_resource_stress(stress_id, cpu_extra, ram_extra_kb?)", "nil", "Aplica ou remove carga anonima de CPU/RAM (passe 0, 0 para remover)."),
                func("play_music", "bigos.play_music(vfs_path)", "nil", "Abre o BigAmp 97 e toca faixa .bmusic do VFS."),
                func("stop_music", "bigos.stop_music()", "nil", "Para a musica atual no BigAmp 97."),
                func("unlock_app", "bigos.unlock_app(app_id)", "nil", "Desbloqueia app/modulo no InstalledAppsRegistry (ex: bigobrowser, big_mines, big_snake, bigdev_basic)."),
                func("unlock_dev_tool", "bigos.unlock_dev_tool(tool_name)", "nil", "Desbloqueia BigFlow, BigBasic, BigRad ou BigAsm no BigDev Studio."),
                func("register_dev_challenge", "bigos.register_dev_challenge({ id, title?, briefing?, tool?, input?, expected_output?, starter_code?, manual_hint? })", "nil", "Registra desafio de programacao no BigDev Studio (tool: BigFlow|BigBasic|BigRad|BigAsm)."),
                func("open_dev_challenge", "bigos.open_dev_challenge(challenge_id)", "nil", "Abre o BigDev Studio diretamente no desafio especificado."),
                func("is_challenge_solved", "bigos.is_challenge_solved(challenge_id)", "boolean", "Retorna true se o desafio ja foi concluido."),
                func("get_game_high_score", "bigos.get_game_high_score(game_id)", "number", "Retorna maior pontuacao registrada do jogo."),
                func("is_game_milestone_done", "bigos.is_game_milestone_done(game_id, milestone_id)", "boolean", "Retorna true se o marco do jogo foi concluido."),
                func("trigger_magic_word", "bigos.trigger_magic_word(reason_ou_tabela?: { immediate?, reason? })", "nil", "Aciona o aplicativo/virus falso MagicWord."),
                func("dismiss_magic_word", "bigos.dismiss_magic_word()", "nil", "Encerra o MagicWord imediatamente."),
                func("get_balance", "bigos.get_balance()", "number", "Retorna o saldo atual do jogador em BigBucks (B$)."),
                func("add_funds", "bigos.add_funds(sender, category, memo, amount)", "nil", "Deposita BigBucks na conta do jogador e dispara FundsReceived."),
                func("deduct_funds", "bigos.deduct_funds(recipient, category, memo, amount)", "boolean", "Debita BigBucks da conta retornando true se houve saldo ou false caso contrario."),
                func("add_bill", "bigos.add_bill({ id, creditor, account_target, amount, description, is_overdue? })", "nil", "Adiciona uma conta a pagar pendente no BigMoney 97."),
            ],
            vfs_directories: vec![
                "/bin".to_string(),
                "/sys".to_string(),
                "/docs".to_string(),
                "/home/usuario".to_string(),
                "/home/usuario/downloads".to_string(),
                "/home/usuario/musicas".to_string(),
                "/sys/quarantine".to_string(),
            ],
            installable_app_ids: vec![
                "bigobrowser".to_string(),
                "big_mines".to_string(),
                "big_snake".to_string(),
                "bigdev".to_string(),
                "bigdev_flow".to_string(),
                "bigdev_basic".to_string(),
                "bigdev_rad".to_string(),
                "bigdev_asm".to_string(),
            ],
            bbs_categories: vec![
                "Utilitarios".to_string(),
                "Internet & Rede".to_string(),
                "Jogos & Lazer".to_string(),
                "Documentos Confidenciais".to_string(),
            ],
            constraints: vec![
                "A VM Lua do BigOS e sandboxed: bibliotecas io, os, package/require e debug NAO existem.".to_string(),
                "O BigOS roda exclusivamente sobre um VFS em memoria; scripts NUNCA podem acessar arquivos reais do Windows/Linux (ex: C:\\ ou /etc).".to_string(),
                "Nao existem chamadas de voz/video, webcam, microfone, planilhas editaveis ou aplicativos fora da lista oficial do manifesto.".to_string(),
            ],
        }
    }

    /// Serializa o manifesto em texto claro e estruturado para o `systemInstruction` do Gemini.
    pub fn to_prompt_context(&self) -> String {
        let mut out = String::new();
        let _ = writeln!(out, "=== CONTRATO OFICIAL DO MOTOR BIGOS (v{}) ===", self.version);

        let _ = writeln!(out, "\n## 1. Aplicativos Existentes:");
        for a in &self.apps {
            let _ = writeln!(out, "- {} (process_name: `{}`): {}", a.name, a.process_name, a.description);
        }

        let _ = writeln!(out, "\n## 2. Diretorios Validos do VFS (somente em memoria):");
        for d in &self.vfs_directories {
            let _ = writeln!(out, "- `{d}`");
        }

        let _ = writeln!(out, "\n## 3. Eventos Suportados pelo EventBus:");
        for e in &self.events {
            let fields = if e.fields.is_empty() {
                "apenas type".to_string()
            } else {
                e.fields.join(", ")
            };
            let _ = writeln!(out, "- `{}` ({}): {}", e.name, fields, e.description);
        }

        let _ = writeln!(out, "\n## 4. Funcoes Expostas na Tabela Global `bigos.*`:");
        for f in &self.lua_api {
            let _ = writeln!(out, "- `{}` -> {}: {}", f.signature, f.returns, f.description);
        }

        if !self.installable_app_ids.is_empty() {
            let _ = writeln!(
                out,
                "\n## 5. IDs de Aplicativos/Modulos Instalaveis (`unlock_app` / `unlocks_app`):"
            );
            let _ = writeln!(out, "- {}", self.installable_app_ids.join(", "));
        }

        if !self.bbs_categories.is_empty() {
            let _ = writeln!(out, "\n## 6. Categorias Validas da BBBS:");
            let _ = writeln!(out, "- {}", self.bbs_categories.join(", "));
        }

        let _ = writeln!(out, "\n## 7. Restricoes Inviolaveis do Sandbox:");
        for c in &self.constraints {
            let _ = writeln!(out, "- {c}");
        }

        out
    }
}

fn app(name: &str, process_name: &str, description: &str) -> AppContract {
    AppContract {
        name: name.to_string(),
        process_name: process_name.to_string(),
        description: description.to_string(),
    }
}

fn ev(name: &str, fields: &[&str], description: &str) -> EventContract {
    EventContract {
        name: name.to_string(),
        fields: fields.iter().map(|s| s.to_string()).collect(),
        description: description.to_string(),
    }
}

fn func(name: &str, signature: &str, returns: &str, description: &str) -> LuaFunctionContract {
    LuaFunctionContract {
        name: name.to_string(),
        signature: signature.to_string(),
        returns: returns.to_string(),
        description: description.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_manifest_roundtrips_json_and_contains_core_contracts() {
        let manifest = BigOsManifest::embedded_default();
        assert!(manifest.apps.iter().any(|a| a.name == "BigMail"));
        assert!(manifest.apps.iter().any(|a| a.name == "BigDev Studio"));
        assert!(manifest.events.iter().any(|e| e.name == "DevChallengeSolved"));
        assert!(manifest.lua_api.iter().any(|f| f.name == "open_dev_challenge"));
        assert!(manifest
            .vfs_directories
            .iter()
            .any(|d| d == "/sys/quarantine"));

        let json = manifest.to_json_pretty().unwrap();
        let parsed: BigOsManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, manifest);
    }
}
