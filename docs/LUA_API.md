# Documentação da API Lua — BigOS, Motor Narrativo e BigArcade

O **BigOS** possui um motor de extensibilidade baseado em **Lua 5.4** (embutido estaticamente via `mlua` com feature `vendored`), permitindo criar histórias, missões, e-mails dinâmicos (**BigMail**), sites na **Bigode Wide Web (`bww://`)** (**BigoBrowser 1.0**), arquivos na **BBBS**, ameaças/vírus narrativos (**BigDefender 97**), sobrecargas e processos suspeitos (**BigMonitor 97**), músicas chiptune programáveis **`.bmusic`** (**BigAmp 97**) e minigames **`.bgame`** (**BigArcade Runtime**) sem precisar recompilar o binário Rust.

Esta documentação cobre os três ambientes Lua do BigOS:
1. **Mods Narrativos (`./mods/*.lua`)** — expostos pela API global **`bigos.*`** e conectados ao `EventBus`.
2. **BigScript Arcade / BigArcade Runtime (`*.bgame`)** — minigames 2D interpretados no VFS com a API global **`game.*`**.
3. **BigAmp 97 (`*.bmusic`)** — músicas chiptune 8-bit programáveis em Lua com sintetizador PCM real e gatilhos narrativos (`music.*`).

### Sumário
- [1. Arquitetura, Sandbox e Persistência no VFS](#1-arquitetura-sandbox-e-persistência-no-vfs)
- [2. API de Mods Narrativos (`bigos.*`)](#2-api-de-mods-narrativos-bigos)
  - [2.1. Eventos e Logs](#21-eventos-e-logs)
  - [2.2. Assistente Big, Pop-ups e VFS](#22-assistente-big-pop-ups-e-vfs)
  - [2.3. BigMail (Correio Eletrônico Narrativo)](#23-bigmail-correio-eletrônico-narrativo)
  - [2.4. BBBS (Área de Arquivos / Filebase)](#24-bbbs-área-de-arquivos--filebase)
  - [2.5. BigoBrowser 1.0 e Bigode Wide Web (`bww://`)](#25-bigobrowser-10-e-bigode-wide-web-bww)
  - [2.6. Consulta de Recordes e Conquistas de Jogos](#26-consulta-de-recordes-e-conquistas-de-jogos)
  - [2.7. BigDefender 97 (Antivírus Narrativo e Efeito Glitch)](#27-bigdefender-97-antivírus-narrativo-e-efeito-glitch)
  - [2.8. BigMonitor 97 (Processos Narrativos e Estresse de Recursos)](#28-bigmonitor-97-processos-narrativos-e-estresse-de-recursos)
  - [2.9. BigAmp 97 (Controle de Música por Mods)](#29-bigamp-97-controle-de-música-por-mods)
  - [2.10. BigDev Studio (Desafios de Programação: BigFlow 97, BigBASIC, BigStudio RAD e BigASM)](#210-bigdev-studio-desafios-de-programação-bigflow-97-bigbasic-bigstudio-rad-e-bigasm)
  - [2.11. MagicWord (Vírus Falso / Trava de Segurança 1993)](#211-magicword-vírus-falso--trava-de-segurança-1993)
  - [2.12. BigMoney 97 (Economia, Transferências e Contas a Pagar)](#212-bigmoney-97-economia-transferências-e-contas-a-pagar)
- [3. Catálogo Completo de Eventos do `EventBus`](#3-catálogo-completo-de-eventos-do-eventbus)
- [4. BigScript Arcade — Runtime de Minigames `.bgame` (`game.*`)](#4-bigscript-arcade--runtime-de-minigames-bgame-game)
- [5. BigAmp 97 — Chiptunes Programáveis `.bmusic` (`music.*`)](#5-bigamp-97--chiptunes-programáveis-bmusic-music)
- [6. Exemplos Completos de Integração Multi-App](#6-exemplos-completos-de-integração-multi-app)

---

## 1. Arquitetura, Sandbox e Persistência no VFS

Tanto os mods em `./mods/` quanto os minigames `.bgame` rodam em VMs Lua **sandboxed** (`create_sandboxed_lua()`):

- **Bibliotecas habilitadas**: `table`, `string`, `math`, `utf8`.
- **Bibliotecas bloqueadas**: `io`, `os`, `package`/`require`, `debug`.
- Scripts **não têm acesso ao disco real** nem a comandos do sistema operacional hospedeiro — toda interação ocorre exclusivamente pelo **VFS em memória** e pelas APIs `bigos.*` / `game.*`.

### Carregamento Automático de Mods (`./mods/*.lua`)

Ao iniciar o BigOS (ou ao reiniciar a sessão), o `ScriptEngine` procura a pasta `mods/` nesta ordem:
1. `mods/` ao lado do executável compilado (ideal para distribuição portável);
2. `./mods/` no diretório de trabalho atual (ideal durante `cargo run`).

Todos os arquivos `.lua` encontrados são carregados em **ordem alfabética**. Erros de sintaxe ou runtime em um mod são registrados no log do kernel (visível com `logs` no Terminal) sem derrubar o BigOS.

### Fluxo Reativo do Motor Narrativo

```text
Ação do Jogador (Terminal / BigMail / BBBS / BigoBrowser / Jogos / BigDefender 97 / BigMonitor 97 / BigAmp 97 / BigDev Studio)
        │
        ▼
  BigKernel EventBus  ──►  Assistente Big (reações de humor/paciência)
        │              └──► SystemResources (CPU/RAM/Disco/Rede + processos de malware)
        ▼
  ScriptEngine (Lua)  ──►  Callbacks bigos.on_event(...)
        │
        ▼
  Fila de ScriptAction ──► VFS, BigMail, BBBS, bww://, BigDefender 97, BigMonitor 97, BigAmp 97, BigDev Studio, Alertas, BigSay
```

### Aplicativos Integrados e Persistência no VFS

Os aplicativos do BigOS emitem eventos no `EventBus` usando seus nomes de processo (`data.app`) e persistem estado no VFS em `/sys/`:

| Aplicativo | `process_name` (`data.app`) | Persistência no VFS | Principais integrações Lua |
| :--- | :--- | :--- | :--- |
| **Terminal (`bigsh`)** | `bigsh` | — | `CommandExecuted`, `FileUnlocked`, `logs` |
| **Explorador / Bloco de Notas** | `bigfm` / `bignote` | Todo o VFS | `FileRead`, `FileWritten`, `FileDeleted`, `bigos.open_file` |
| **BigMail** | `bigmail` | `/sys/mail_db.json` | `bigos.send_email`, `bigos.schedule_email`, `EmailRead`, `EmailReplied`, `CustomEmailSent`, `AttachmentExtracted`, anexos do VFS em composição/resposta |
| **Minhas Demandas (Quadro de Tarefas)** | `bigtasks` | `/sys/work_orders.json` | Gestão de demandas de trabalho (`Active`/`Submitted`/`Completed`/`Rejected`) integradas ao envio de anexos do VFS no BigMail |
| **BigMoney 97** | `bigmoney` | `/sys/finance.json` | `bigos.get_balance`, `bigos.add_funds`, `bigos.deduct_funds`, `bigos.add_bill`, `FundsReceived`, `FundsSent`, `BillPaid`, `InsufficientFundsAttempted` |
| **BBBS (14400 bps)** | `bbbs` | `/sys/installed_apps.json` | `bigos.add_bbs_file`, `BbsConnected`, `FileDownloaded`, `AppInstalled` |
| **BigoBrowser 1.0 (`bww://`)** | `bigobrowser` | `/sys/installed_apps.json` | `bigos.register_bww_page`, `WebPageVisited`, `BwwFormSubmitted`, `ExternalDownloadBlocked` |
| **Jogos & BigArcade** | `big_mines`, `big_snake`, `bigarcade` | `/sys/games_save.json` | `bigos.get_game_high_score`, `bigos.is_game_milestone_done`, `GameMilestoneReached`, API `game.*` |
| **BigDefender 97** | `bigdefender` | `/sys/av_defs.json`, `/sys/quarantine/` | `bigos.register_threat`, `bigos.infect_file`, `bigos.set_system_glitched`, `ThreatDetected`, `ThreatResolved` |
| **BigMonitor 97** | `bigmonitor` | Memória (tempo real) | `bigos.spawn_process`, `bigos.kill_process`, `bigos.set_resource_stress`, `SystemOverloaded`, `ProcessKilled` |
| **BigAmp 97** | `bigamp` | `/home/usuario/musicas/*.bmusic` | `bigos.play_music`, `bigos.stop_music`, `MusicStarted`, `MusicStopped`, `MusicCueTriggered`, formato `.bmusic` |
| **BigDev Studio** | `bigdev` | `/sys/dev_progress.json` | `bigos.unlock_dev_tool`, `bigos.register_dev_challenge`, `bigos.open_dev_challenge`, `bigos.is_challenge_solved`, `DevChallengeSolved` |
| **MagicWord (Sec. Sim)** | `magicword` | Assets embutidos (PNG/WAV) | `bigos.trigger_magic_word`, `bigos.dismiss_magic_word`, `MagicWordTriggered`, `MagicWordDismissed`, `MagicWordEasterEgg` |
| **Painel de Controle** | `bigstyle` | `/sys/appearance.json`, `/sys/user_prefs.json` | `AppearanceChanged`, `TutorialStarted`, `TutorialCompleted` |
| **Assistente Big** | `big-assistant` | — | `bigos.big_say`, `BigSummoned`, `BigCommentRequested` |

---

## 2. API de Mods Narrativos (`bigos.*`)

### 2.1. Eventos e Logs

#### `bigos.on_event(event_name, callback)`
Registra uma função Lua para ser executada sempre que o evento `event_name` for emitido no `EventBus`. Use `"*"` para escutar **todos** os eventos.

```lua
bigos.on_event("CommandExecuted", function(data)
    if data.command == "whoami" then
        bigos.big_say("Voce realmente precisa perguntar quem voce e?", "Sarcastico")
    end
end)
```

#### `bigos.log(mensagem)`
Grava uma mensagem no log interno do `BigKernel` (inspecionável via comando `logs` no Terminal `bigsh`).

```lua
bigos.log("[MOD] Capitulo 1 inicializado.")
```

---

### 2.2. Assistente Big, Pop-ups e VFS

#### `bigos.big_say(texto, humor?)`
Faz o assistente **Big** falar no balão retrô (com efeito *typewriter* e animação da spritesheet 4×3) e altera seu humor.

- `humor` *(opcional)*: `"Entediado"`, `"Sarcastico"` *(padrão)*, `"Irritado"`, `"Ranzinza"` ou `"Surpreso"`.

```lua
bigos.big_say("Ei! Quem autorizou esse arquivo novo no VFS?!", "Irritado")
```

#### `bigos.alert(titulo, mensagem)` *(alias: `bigos.show_alert`)*
Dispara uma caixa de diálogo de alerta retrô chanfrada centralizada no desktop.

```lua
bigos.alert(
    "TRANSMISSAO INTERCEPTADA",
    "Um novo dossie foi gravado em /home/usuario/downloads/pista.txt."
)
```

#### `bigos.vfs_write(caminho, conteudo)`
Cria ou sobrescreve um arquivo no Sistema de Arquivos Virtual (respeitando permissões `readonly` e `locked`).

```lua
bigos.vfs_write("/home/usuario/nota_secreta.txt", "Procure em bww://corp.bww/intranet")
```

#### `bigos.open_file(caminho)`
Abre um arquivo do VFS diretamente no **Bloco de Notas**.

```lua
bigos.open_file("/home/usuario/nota_secreta.txt")
```

---

### 2.3. BigMail (Correio Eletrônico Narrativo)

#### `bigos.send_email(tabela)`
Injeta imediatamente um novo e-mail na caixa postal, persiste em `/sys/mail_db.json`, ativa o **ícone de envelope piscante** na barra de tarefas e dispara `EmailReceived`.

#### `bigos.schedule_email(segundos, tabela)`
Agenda a entrega do e-mail após `segundos` (ideal para simular respostas de NPCs alguns segundos após o jogador ler ou responder uma mensagem).

#### Campos aceitos em `tabela`:

| Campo | Tipo | Obrigatório | Descrição |
| :--- | :--- | :---: | :--- |
| `id` | `string` | Não | Identificador único (ex: `"op_zero_02"`). Se omitido, gera automaticamente. |
| `sender_name` *(ou `sender`)* | `string` | Não | Nome exibido do remetente. |
| `sender_address` *(ou `from`)* | `string` | Não | Endereço de e-mail do remetente. |
| `subject` | `string` | Não | Assunto do e-mail. |
| `timestamp` | `string` | Não | Data/hora fictícia (padrão `"14/10/1997 10:15"`). |
| `body` | `string` | Sim | Corpo textual da mensagem. |
| `folder` | `string` | Não | `"Inbox"` *(padrão)*, `"Sent"`, `"Drafts"`, `"Spam"` ou `"Trash"`. |
| `starred` | `boolean` | Não | Marca a mensagem com estrela (`★`). |
| `attachments` | `table[]` | Não | Lista de anexos (`filename`, `vfs_path`, `content`, `mime_hint`). |
| `reply_options` | `table[]` | Não | Escolhas do modal narrativo (`choice_id`/`id`, `tone`, `label`, `reply_body`/`body`). |

> **Dicas narrativas do BigMail**:
> - Quando `bigos.send_email` ou `bigos.schedule_email` entrega uma mensagem, um **envelope piscante** aparece ao lado do relógio na barra de tarefas e o evento `EmailReceived` é disparado.
> - Se o jogador escolher uma `reply_option` com `tone = "Sarcastico"`, o assistente **Big** reage automaticamente elogiando o tom.
> - Clicar em **Salvar no VFS** ou **Abrir Anexo** dispara `AttachmentExtracted` — ótimo gancho para acionar infecções narrativas no **BigDefender 97** ou novos e-mails.
> - Enviar um e-mail livre pelo botão **Nova Mensagem** dispara `CustomEmailSent` (`to`, `subject`, `body`), permitindo que mods criem respostas dinâmicas a endereços secretos (ex: `op.zero@bigodecorp.intranet`).

```lua
bigos.schedule_email(4.0, {
    id = "missao_02",
    sender_name = "Operador Zero",
    sender_address = "op.zero@bigodecorp.intranet",
    subject = "Nova pista no BigoBrowser",
    starred = true,
    body = "Acabei de subir uma pagina secreta em bww://canal09.bww.",
    attachments = {
        {
            filename = "chave.txt",
            vfs_path = "/home/usuario/downloads/chave.txt",
            content = "SENHA=bigos95\n"
        }
    },
    reply_options = {
        {
            choice_id = "m02_ok",
            tone = "Educado",
            label = "Confirmar recebimento",
            reply_body = "Recebido! Abrindo o BigoBrowser agora."
        },
        {
            choice_id = "m02_sarc",
            tone = "Sarcastico",
            label = "Zombar do sigilo",
            reply_body = "Super secreto mesmo, mandando senha por e-mail de 1997."
        }
    }
})
```

---

### 2.4. BBBS (Área de Arquivos / Filebase)

#### `bigos.add_bbs_file(tabela)`
Adiciona (ou substitui pelo `id`) um arquivo baixável via ZMODEM na **BBBS**.

| Campo | Tipo | Padrão / Observação |
| :--- | :--- | :--- |
| `id` | `string` | Usa `filename` se omitido. |
| `category` | `string` | `"Utilitarios"`, `"Internet & Rede"`, `"Jogos & Lazer"` ou `"Documentos Confidenciais"`. |
| `filename` | `string` | Nome do arquivo (se terminar em `.bgame`, exibe botão **"Jogar Agora"** ao concluir o download). |
| `size_kb` | `number` | Tamanho simulado em KB (influencia a duração da barra ZMODEM). |
| `description` | `string` | Descrição exibida na Filebase. |
| `target_vfs_path` | `string` | Padrão: `/home/usuario/downloads/<filename>`. |
| `payload_content` *(ou `content`)* | `string` | Conteúdo gravado no VFS ao concluir o download. |
| `unlocks_app` | `string?` | Opcional: se preenchido (`"bigobrowser"`, `"big_mines"`, `"big_snake"`), exibe **"Executar Instalador Agora"**. |

```lua
bigos.add_bbs_file({
    id = "pong_secreto",
    category = "Jogos & Lazer",
    filename = "pong_97.bgame",
    size_kb = 18,
    description = "Pong clandestino da engenharia (.bgame).",
    payload_content = [[
        function on_draw()
            game.clear("#000022")
            game.draw_text(140, 150, "PONG 97!", "#55FFFF")
        end
    ]]
})
```

---

### 2.5. BigoBrowser 1.0 e Bigode Wide Web (`bww://`)

O **BigoBrowser 1.0** possui um **motor híbrido**:
- URLs `bww://...` (ou `*.bww`) são renderizadas nativamente a partir do `BwwRegistry`, suportando blocos interativos, formulários de senha e downloads narrativos para `/home/usuario/downloads/`.
- URLs `http://` e `https://` reais são buscadas em thread separada via `ureq` (sem travar a UI), convertendo HTML em texto/links estilo 1994 e bloqueando downloads binários externos com o **Erro 403-BIG**.

#### `bigos.register_bww_page(url, tabela_pagina)`
Cria uma nova página na `bww` ou sobrescreve uma página existente (ex: atualizar `bww://portal.bww` com novas notícias conforme o jogador avança na história!).

`tabela_pagina` aceita:
- `title` (`string`): título da página.
- `body` (`string`, atalho simples): cria um único bloco de parágrafo se `blocks` não for fornecido.
- `blocks` (`table[]`): lista ordenada de blocos estruturados:

| `type` | Campos | Renderização no BigoBrowser |
| :--- | :--- | :--- |
| `"banner"` | `text` | Caixa escura CRT com texto ASCII em ciano. |
| `"heading"` | `text` | Título principal em destaque. |
| `"subheading"` | `text` | Subtítulo em negrito. |
| `"paragraph"` | `text` | Parágrafo monoespaçado. |
| `"link"` | `label`, `url` | Link clicável (`bww://...` ou `http(s)://...`). |
| `"download"` | Mesmos campos de `add_bbs_file` | Cartão retrô com botão **"Baixar para VFS"** (e **"Jogar Agora"** para `.bgame`). |
| `"divider"` | *(nenhum)* | Separador horizontal. |

```lua
bigos.register_bww_page("bww://canal09.bww", {
    title = "Canal 09 — Servidor Oculto",
    blocks = {
        { type = "banner", text = "=== CANAL 09 // ACESSO CONCEDIDO ===" },
        { type = "heading", text = "Arquivos da Fase 2" },
        { type = "paragraph", text = "Voce provou seu valor quebrando o Firewall." },
        {
            type = "download",
            id = "dossie_final",
            filename = "verdade_sobre_big.txt",
            size_kb = 12,
            description = "Dossie final do Capitulo 1.",
            content = "O Big foi programado para proteger voce... do RH."
        },
        { type = "divider" },
        { type = "link", label = "<- Voltar ao Portal", url = "bww://portal.bww" }
    }
})
```

---

### 2.6. Consulta de Recordes e Conquistas de Jogos

Os recordes e marcos são salvos em `/sys/games_save.json` e sincronizados automaticamente antes de cada entrega de eventos à VM Lua.

- `bigos.get_game_high_score(game_id) -> number`: retorna a maior pontuação registrada para `game_id` (ex: `"big_snake"`, `"big_mines"`, `"firewall_breaker"`).
- `bigos.is_game_milestone_done(game_id, milestone_id) -> boolean`: retorna `true` se o marco já foi concluído.

```lua
bigos.on_event("GameMilestoneReached", function(data)
    if bigos.is_game_milestone_done("big_snake", "fase_3_ou_300pts")
       and bigos.is_game_milestone_done("firewall_breaker", "firewall_quebrado") then
        bigos.alert("DESBLOQUEIO SECRETO", "Voce completou todos os desafios arcade!")
    end
end)
```

---

### 2.7. BigDefender 97 (Antivírus Narrativo e Efeito Glitch)

Permite que scripts em `./mods/` criem ameaças dinâmicas, plantem arquivos infectados no VFS e ativem um efeito visual sutil de interferência CRT / glitch até o jogador desinfectar a ameaça no **BigDefender 97**. O estado da base de definições, quarentena e glitch é persistido em `/sys/av_defs.json` e preservado entre reinícios da sessão.

#### `bigos.register_threat(tabela_definicao)`
Registra (ou atualiza pelo `threat_id`) uma assinatura de vírus em tempo de execução no BigDefender 97.

| Campo | Tipo | Padrão / Observação |
| :--- | :--- | :--- |
| `threat_id` *(ou `id`)* | `string` | Identificador único (ex: `"WORM.CANAL09.GLITCH"`). |
| `threat_name` *(ou `name`)* | `string` | Nome exibido na tabela do BigDefender 97. |
| `severity` | `string` | `"Baixa"`, `"Alta"` ou `"Critica"`. |
| `signature_pattern` *(ou `signature`)* | `string` | Padrão textual procurado nos arquivos do VFS durante a varredura. |
| `description` | `string` | Descrição exibida nos detalhes da ameaça. |
| `can_cure` | `boolean` | Se `true`, permite clicar em **Desinfectar (Curar)** preservando o restante do arquivo. |

#### `bigos.infect_file(vfs_path, threat_id, payload_extra?)`
Injeta a assinatura da ameaça `threat_id` (previamente registrada) em um arquivo existente do VFS ou cria um novo arquivo em `vfs_path` com `payload_extra` opcional.

#### `bigos.set_system_glitched(ativo, intensidade?)`
Ativa (`true`) ou desativa (`false`) um overlay visual não-bloqueante de interferência CRT (scanlines, faixas de ruído e indicador piscante `!GLITCH!` na barra de tarefas — clicar nele abre o BigDefender 97). `intensidade` varia de `0.1` a `1.0` (padrão `0.5`). Quando ativado, também injeta automaticamente o processo suspeito `canal09_worm.exe` no **BigMonitor 97**.

> **Integração automática BigDefender 97 ↔ BigMonitor 97**:
> - Durante uma varredura (`AntivirusScanStarted`), o **BigMonitor 97** eleva temporariamente o uso de **Disco (VFS)** e **CPU (~45%)** até `AntivirusScanFinished`.
> - Ao detectar uma ameaça (`ThreatDetected`), o kernel injeta automaticamente um processo malicioso associado (ex: `bigode_miner.exe` para `TROJAN.BIGODE.97`, `net_sniffer.sys` para `MALWARE.CORP.SPY`, `bbbs_worm.exe` para `WORM.BBBS.X`).
> - Ao resolver a ameaça (`ThreatResolved`: quarentena, cura ou exclusão), a carga associada é removida imediatamente do **BigMonitor 97**.
> - Pacotes de atualização `.def` colocados em `/home/usuario/downloads/` (ex: `vacinas_v105.def` via BBBS ou `bigos.vfs_write`) podem ser aplicados pelo botão **Atualizar Vacinas** do BigDefender 97, disparando `VirusDefsUpdated`.

```lua
bigos.register_threat({
    threat_id = "WORM.CANAL09.GLITCH",
    threat_name = "Canal09.VideoGlitch.Worm",
    severity = "Critica",
    signature_pattern = "BIGOS_SIG::WORM_CANAL09_GLITCH_97",
    description = "Worm de interferencia CRT originado no Canal 09.",
    can_cure = true
})
bigos.infect_file("/home/usuario/downloads/pacote_canal09.tmp", "WORM.CANAL09.GLITCH", "# payload oculto")
bigos.set_system_glitched(true, 0.45)
```

---

### 2.8. BigMonitor 97 (Processos Narrativos e Estresse de Recursos)

Permite que scripts em `./mods/` manipulem CPU, RAM (`65.536 KB` = 64 MB) e processos em tempo real para criar puzzles de investigação e sobrecarga. O `SystemResources` usa **histerese**:
- Ao ultrapassar **85% de CPU** pela primeira vez no ciclo, dispara `SystemOverloaded { cpu_percent, ram_percent, cause }` (fazendo o **Big** reclamar e os gráficos do BigMonitor 97 pulsarem em âmbar/vermelho).
- Quando a CPU retorna abaixo de **50%**, dispara `SystemLoadNormalized`.

#### `bigos.spawn_process(tabela_proc)`
Injeta (ou atualiza pelo nome) um processo narrativo na aba **Processos** do BigMonitor 97, elevando imediatamente os gráficos de CPU, RAM, Disco e Rede.

| Campo | Tipo | Padrão / Observação |
| :--- | :--- | :--- |
| `name` *(ou `process_name`)* | `string` | Nome exibido na tabela (ex: `"leak_sys_segredo.exe"`). Pode servir como pista de arquivo no VFS! |
| `cpu` | `number` | Carga adicional de CPU em % (`0.0` a `95.0`, padrão `50.0`). |
| `ram_kb` | `number` | Memória física consumida em KB (padrão `8192`). |
| `can_kill` | `boolean` | Se `true` *(padrão)*, o jogador pode encerrá-lo pelo botão **Finalizar Tarefa** (disparando `ProcessKilled`). Se `false`, exibe alerta de processo protegido (disparando `ProcessKillBlocked`). |

#### `bigos.kill_process(process_name)`
Remove um processo narrativo pelo nome via script (case-insensitive), aliviando a sobrecarga e disparando `ProcessKilled` (`was_narrative = true`).

#### `bigos.set_resource_stress(stress_id, cpu_extra, ram_extra_kb?)`
Adiciona ou atualiza uma **carga anônima** de recursos que eleva os gráficos de CPU/RAM **sem aparecer na tabela de processos** (ideal para mistérios onde o jogador precisa investigar o VFS ou o BigDefender 97). Passe `0, 0` para remover a carga pelo `stress_id`.

> **Processos vitais protegidos**: `bigkernel.sys` (PID 1), `vfs_daemon.sys` (PID 4), `desktop_wm.exe` (PID 12) e `big_assistant.exe` (PID 28) possuem `can_kill = false`. Tentar finalizar `big_assistant.exe` dispara `ProcessKillBlocked` e faz o **Big** reagir imediatamente!

```lua
-- Processo narrativo que eleva a CPU acima de 92% e dá pista de um arquivo no VFS
bigos.spawn_process({
    name = "leak_sys_segredo.exe",
    cpu = 86.0,
    ram_kb = 22528,
    can_kill = true
})

-- Exemplo de carga anônima (e como removê-la depois)
bigos.set_resource_stress("vazamento_oculto", 40.0, 12288)
-- Para remover:
-- bigos.set_resource_stress("vazamento_oculto", 0, 0)
```

---

### 2.9. BigAmp 97 (Controle de Música por Mods)

Permite que scripts em `./mods/` iniciem trilhas chiptune `.bmusic` do VFS ou interrompam a reprodução em momentos-chave da história:

- `bigos.play_music(vfs_path)`: abre o **BigAmp 97** e inicia imediatamente a faixa `.bmusic` informada (ex: `"/home/usuario/musicas/transmissao_canal09.bmusic"`), disparando `MusicStarted`.
- `bigos.stop_music()`: interrompe a reprodução atual e dispara `MusicStopped`.

```lua
bigos.on_event("FileUnlocked", function(data)
    if data.path == "/sys/.segredo" then
        bigos.play_music("/home/usuario/musicas/transmissao_canal09.bmusic")
    end
end)
```

---

### 2.10. BigDev Studio (Desafios de Programação: BigFlow 97, BigBASIC, BigStudio RAD e BigASM)

O **BigDev Studio** unifica 4 ambientes de programação retrô com desbloqueio progressivo (`bigdev_flow`, `bigdev_basic`, `bigdev_rad`, `bigdev_asm`) e progresso salvo em `/sys/dev_progress.json`:

- **BigFlow 97**: programação visual por fluxograma com nós conectáveis (`Ler IN`, `Somar/Sub`, `Condição > X / == 0`, `Enviar OUT`, `Repetir`).
- **BigBASIC**: BASIC clássico com números de linha (`10 LER X`, `20 LET X = X + 7`, `30 SE ... ENTAO IRPARA`, `40 ENVIAR X`, `50 FIM`) transpilado para Lua sandboxed.
- **BigStudio RAD**: formulários retrô estilo Visual Basic 3.0 / HyperCard onde o jogador programa eventos `function on_click() ... end` usando a API local `form.*` (`form.read_in()`, `form.write_out(val)`, `form.set_display(texto)`, `form.set_led(bool)`).
- **BigASM**: micro-assembly determinístico para o chip `Big86` (`ACC`, `DAT`, `IN`, `OUT`, `MOV`, `ADD`, `SUB`, `SWP`, `SAV`, `JMP`, `JEZ`, `JNZ`, `JGZ`, `JLZ`, `NOP`, limite de `500` ciclos).

> **Proteção contra loop infinito**: tanto o **BigBASIC** quanto o **BigStudio RAD** utilizam `lua.set_hook` (`install_instruction_timeout`) para interromper loops infinitos (`while true do end`) sem travar a interface, disparando `DevChallengeFailed` e uma bronca do assistente **Big**.

#### Funções expostas em `bigos.*`:
- `bigos.unlock_app(app_id)`: instala/desbloqueia qualquer aplicativo ou módulo no `InstalledAppsRegistry`.
- `bigos.unlock_dev_tool(tool_name)`: desbloqueia `"BigFlow"`, `"BigBasic"`, `"BigRad"` ou `"BigAsm"` no **BigDev Studio** e exibe alerta retrô ao jogador.
- `bigos.register_dev_challenge(tabela_desafio)`: registra ou atualiza um desafio dinamicamente.
- `bigos.open_dev_challenge(challenge_id)`: abre imediatamente o **BigDev Studio** já carregado no desafio e na ferramenta correspondente.
- `bigos.is_challenge_solved(challenge_id) -> boolean`: consulta síncrona indicando se o desafio já foi resolvido.

#### Campos aceitos em `bigos.register_dev_challenge(tabela_desafio)`:

| Campo | Tipo | Padrão / Observação |
| :--- | :--- | :--- |
| `id` | `string` | Identificador único do desafio (ex: `"mod_decodificador_canal09"`). |
| `title` | `string` | Título exibido no painel esquerdo do BigDev Studio. |
| `briefing` | `string` | Descrição narrativa do problema. |
| `tool` *(ou `required_tool`)* | `string` | `"BigFlow"`, `"BigBasic"`, `"BigRad"` ou `"BigAsm"`. |
| `input` *(ou `input_stream`)* | `number[]` | Lista de inteiros fornecidos em `IN` / `LER` / `form.read_in()`. |
| `expected_output` *(ou `output`)* | `number[]` | Sequência exata esperada em `OUT` para validar o desafio. |
| `starter_code` | `string` | Código inicial pré-preenchido no editor. |
| `manual_hint` | `string` | Dica exibida abaixo do briefing. |

```lua
bigos.unlock_dev_tool("BigBasic")
bigos.register_dev_challenge({
    id = "mod_decodificador_canal09",
    title = "Missao Canal 09: Decodificador +10 (BigBASIC)",
    briefing = "Some 10 a cada numero recebido em IN e envie para OUT.",
    tool = "BigBasic",
    input = { 5, 12, -3, 20 },
    expected_output = { 15, 22, 7, 30 },
    starter_code = "10 LER X\n20 ' Some 10 em X\n30 ENVIAR X\n40 IRPARA 10\n",
    manual_hint = "Substitua a linha 20 por: 20 LET X = X + 10"
})
bigos.open_dev_challenge("mod_decodificador_canal09")
```

---

### 2.11. MagicWord (Vírus Falso / Trava de Segurança 1993)

Réplica integrada da sequência *"Ah ah ah! Você não disse a palavra mágica!"* (terminal IRIX/NeXTSTEP + janela animada ping-pong com áudio `.wav` em loop, bloqueio do botão `X` com tremor/multiplicação de até 3 janelas e integração com o **BigMonitor 97** via processo `magicword_lock.exe`).

- `bigos.trigger_magic_word(opcoes?)`: abre o **MagicWord**. Aceita uma string `reason` ou uma tabela `{ immediate = true/false, reason = "..." }` (se `immediate = true`, abre direto na tela animada bloqueada; se `false`, abre primeiro o terminal IRIX).
- `bigos.dismiss_magic_word()`: desativa a trava, encerra o áudio, remove `magicword_lock.exe` e fecha a janela.

> **Como o jogador encerra a trava**: digitando **`por favor`** ou **`please`**, pressionando **`Ctrl + Shift + Q`** (*Panic Button*), finalizando `magicword_lock.exe` no **BigMonitor 97**, ou via `bigos.dismiss_magic_word()`. Easter eggs suportados: **`F12`** (Modo Planilha Corporativa), **Konami Code** (Modo Disco com áudio acelerado), clique no nariz/óculos (*Deal With It*) e **`Ctrl + M`** (botão Mute).

```lua
bigos.on_event("FileAccessDenied", function(data)
    if data.path == "/sys/.segredo" then
        bigos.trigger_magic_word({ immediate = true, reason = "invasao_segredo" })
    end
end)
```

---

### 2.12. BigMoney 97 (Economia, Transferências e Contas a Pagar)

Controla a conta bancária do jogador em **BigBucks (`B$`)**, persistida em `/sys/finance.json` e integrada ao pagamento automático de demandas (`WorkOrders` com `reward_amount`):

- `bigos.get_balance() -> number`: retorna o saldo atual do jogador em `B$`.
- `bigos.add_funds(sender, category, memo, amount)`: credita `amount` na conta, registra no Livro-Razão e emite `FundsReceived`.
- `bigos.deduct_funds(recipient, category, memo, amount) -> boolean`: tenta debitar `amount` da conta; retorna `true` (e emite `FundsSent`) se houver saldo, ou `false` (e emite `InsufficientFundsAttempted`) caso contrário.
- `bigos.add_bill(tabela_fatura)`: registra/atualiza uma conta pendente em **Contas a Pagar** (`id`, `creditor`, `account_target`, `amount`, `description`, `is_overdue?`).

```lua
bigos.on_event("FundsSent", function(data)
    if data.target_account == "9912-0001-SYS" and data.amount >= 50.0 then
        bigos.vfs_write("/home/usuario/downloads/dossie_underground.txt", "Acesso liberado!")
        bigos.unlock_dev_tool("BigAsm")
    end
end)
```

---

## 3. Catálogo Completo de Eventos do `EventBus`

Todo callback recebe `data` com o campo `data.type` (igual ao nome do evento) mais os campos específicos abaixo:

### Sistema, Ciclo de Vida e Assistente
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `SystemBooted` | `is_restart` (`bool`) | Ao finalizar o boot (frio ou reinício). |
| `AppOpened` | `window_id` (`number`), `app` (`string`) | Ao abrir qualquer janela interna. |
| `WindowCloseAttempted` | `window_id`, `app`, `allowed` (`bool`) | Ao fechar uma janela. |
| `IdleTick` | `elapsed_secs` (`number`) | A cada 30s de inatividade do usuário. |
| `ShutdownRequested` | *(apenas `type`)* | Ao clicar em **Desligar...** no Menu Iniciar. |
| `FactoryResetRequested` | *(apenas `type`)* | Ao abrir a confirmação de **Resetar de Fábrica** no Menu Configurações ou Painel de Controle. |
| `BigSummoned` | *(apenas `type`)* | Ao clicar em **Chamar o Big** no Menu Iniciar. |
| `CoffeeBreakChosen` | *(apenas `type`)* | Ao confirmar a opção de café no modal de desligamento. |
| `AppearanceChanged` | `theme_name` (`string`), `is_ugly` (`bool`) | Ao aplicar tema/aparência no Painel de Controle. |
| `BigCommentRequested` | `text` (`string`) | Quando um `.bgame` ou `.bmusic` solicita comentário do Big. |
| `TutorialStarted` | *(apenas `type`)* | Quando o tutorial interativo **BigTour 97** é iniciado (Menu Ajuda ou comando `tour`). |
| `TutorialCompleted` | `skipped` (`bool`) | Ao concluir todos os 6 passos ou pular (`ESC`) o **BigTour 97** (persiste em `/sys/user_prefs.json`). |

### Terminal (`bigsh`) e VFS
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `CommandExecuted` | `command`, `args` (`string[]`), `cwd`, `success` (`bool`) | Após **todo** comando no Terminal (válido ou inválido). |
| `FileRead` | `path`, `success` (`bool`) | Ao ler um arquivo no VFS. |
| `FileWritten` | `path` | Ao gravar/criar arquivo ou diretório no VFS. |
| `FileDeleted` | `path`, `success` (`bool`) | Ao executar `rm` no VFS. |
| `FileUnlocked` | `path` | Ao destravar arquivo protegido com `unlock`. |
| `FileAccessDenied` | `path`, `reason` | Ao tentar ler/alterar/apagar arquivo bloqueado ou `readonly`. |

### BigMail
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `EmailReceived` | `id`, `sender`, `subject` | Quando um e-mail é entregue (imediato ou agendado). |
| `EmailRead` | `id`, `subject`, `folder` | Ao abrir um e-mail na lista do BigMail. |
| `EmailReplied` | `id`, `choice_id`, `tone` | Ao enviar uma resposta pelo modal narrativo. |
| `CustomEmailSent` | `to`, `subject`, `body` | Ao enviar um e-mail livre via **Nova Mensagem**. |
| `AttachmentExtracted` | `filename`, `vfs_path` | Ao clicar em **Salvar no VFS** ou **Abrir Anexo**. |

### BBBS, BigoBrowser (`bww://`) e Pacotes
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `BbsConnected` | *(apenas `type`)* | Ao completar a discagem na BBBS. |
| `FileDownloaded` | `source` (`"BBBS"` ou `"BigoBrowser"`), `filename`, `vfs_path` | Ao concluir download na BBBS ou na `bww`. |
| `AppInstalled` | `app_id` (`"bigobrowser"`, `"big_mines"`, `"big_snake"`) | Ao executar um instalador baixado. |
| `WebPageVisited` | `url`, `is_bww` (`bool`) | Ao navegar no BigoBrowser (bww ou web real). |
| `BwwFormSubmitted` | `url`, `input` | Ao submeter um formulário de senha em página `bww://`. |
| `ExternalDownloadBlocked` | `url` | Ao tentar baixar binário externo em site `http(s)://`. |

### Jogos Nativos e BigArcade
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `GameStarted` | `game_id` | Ao abrir um jogo nativo ou `.bgame`. |
| `GameScoreUpdated` | `game_id`, `score`, `level` | Ao atualizar pontuação ou fase. |
| `GameMilestoneReached` | `game_id`, `milestone_id`, `value` | Ao atingir um marco narrativo do jogo. |
| `GameOver` | `game_id`, `final_score`, `won` (`bool`) | Ao encerrar uma partida (vitória ou derrota). |

### BigDefender 97 (Antivírus)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `AntivirusScanStarted` | `scan_type` (`"quick"`, `"full"`, `"custom"`) | Ao iniciar uma varredura no BigDefender 97. |
| `AntivirusScanFinished` | *(apenas `type`)* | Ao concluir uma varredura no BigDefender 97. |
| `ThreatDetected` | `vfs_path`, `threat_id`, `threat_name` | Quando a varredura encontra uma assinatura de vírus no VFS. |
| `ThreatResolved` | `vfs_path`, `threat_id`, `action` (`"quarantined"`, `"cured"`, `"deleted"`) | Ao colocar em quarentena, curar ou excluir uma ameaça. |
| `ThreatRestored` | `vfs_path`, `threat_id` | Ao restaurar um arquivo infectado da quarentena. |
| `VirusDefsUpdated` | `new_version` | Ao atualizar a base de definições de vírus em `/sys/av_defs.json`. |

### BigMonitor 97 (Recursos e Processos)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `SystemOverloaded` | `cpu_percent`, `ram_percent`, `cause` | Quando a CPU ultrapassa 85% pela primeira vez em um ciclo de sobrecarga. |
| `SystemLoadNormalized` | *(apenas `type`)* | Quando a carga volta abaixo de 50% de CPU após uma sobrecarga. |
| `ProcessKilled` | `pid`, `process_name`, `was_narrative` (`bool`) | Ao finalizar um processo no BigMonitor 97 ou via `bigos.kill_process`. |
| `ProcessKillBlocked` | `pid`, `process_name` | Ao tentar finalizar um processo vital protegido pelo kernel (ex: `big_assistant.exe`). |

### BigAmp 97 (Áudio Chiptune)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `MusicStarted` | `track_path`, `title` | Ao iniciar a reprodução de um arquivo `.bmusic` no BigAmp 97. |
| `MusicStopped` | `track_path`, `title` | Ao parar a reprodução no BigAmp 97 ou via `bigos.stop_music()`. |
| `MusicCueTriggered` | `track_path`, `title`, `cue_id`, `step`, `payload` | Quando a música atinge um `cue` declarativo ou `music.emit_cue(...)` em `on_step`. |

### BigDev Studio (Desafios de Programação)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `DevChallengeOpened` | `challenge_id`, `tool` (`"BigFlow"`, `"BigBASIC"`, `"BigRAD"`, `"BigASM"`) | Ao abrir o BigDev Studio ou alternar de desafio/ferramenta. |
| `DevChallengeSolved` | `challenge_id`, `lines_used`, `cycles_used` | Ao validar com sucesso a sequência `expected_output` em qualquer modo. |
| `DevChallengeFailed` | `challenge_id`, `reason` | Ao ocorrer erro de sintaxe, divergência de saída ou timeout de loop infinito. |

### MagicWord (Vírus Falso / Trava de Segurança)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `MagicWordTriggered` | `reason` | Quando a trava animada + áudio em loop do MagicWord é ativada. |
| `MagicWordCloseBlocked` | `attempt` (`number`) | Ao tentar fechar a janela travada pelo botão `X` ou `Esc` (dispara tremor e clonagem). |
| `MagicWordEasterEgg` | `kind` (`"busted_f12"`, `"konami_disco"`, `"deal_with_it"`) | Ao acionar um dos easter eggs secretos do MagicWord. |
| `MagicWordDismissed` | `method` (`"magic_word"`, `"panic_button"`, `"process_killed"`, `"script"`) | Ao encerrar a trava por qualquer um dos métodos suportados. |

### BigMoney 97 (Economia & Contas)
| Evento | Campos em `data` | Quando dispara |
| :--- | :--- | :--- |
| `FundsReceived` | `sender`, `amount` (`number`), `memo`, `new_balance` (`number`) | Ao receber crédito na conta (via `bigos.add_funds` ou conclusão de `WorkOrder` com `reward_amount`). |
| `FundsSent` | `target_account`, `recipient`, `amount` (`number`), `memo`, `new_balance` (`number`) | Ao realizar uma TED no BigMoney 97 ou débito via `bigos.deduct_funds`. |
| `BillPaid` | `bill_id`, `creditor`, `amount` (`number`) | Ao quitar uma fatura pendente na aba **Contas a Pagar**. |
| `InsufficientFundsAttempted` | `attempted_amount` (`number`), `current_balance` (`number`) | Ao tentar transferir, pagar fatura ou debitar valor superior ao saldo disponível. |

---

## 4. BigScript Arcade — Runtime de Minigames `.bgame` (`game.*`)

O **BigArcade Runtime** (`src/apps/arcade_runtime.rs`) executa qualquer arquivo `.bgame` armazenado no VFS dentro de uma janela dedicada com sua própria VM Lua isolada.

### Como abrir um `.bgame`
- Clicando em **"Jogar Agora"** na modal de conclusão de download da **BBBS** ou do **BigoBrowser**.
- Com **duplo clique** no **Explorador de Arquivos** (arquivos `.bgame` aparecem com a tag `[GAME]`).
- Pelo **Terminal (`bigsh`)**: `play /home/usuario/downloads/firewall_breaker.bgame`.

### Ciclo de Vida do Script `.bgame`

Um script `.bgame` define até 3 funções globais opcionais:

```lua
function on_init()
    -- Executado 1 vez ao carregar ou clicar em [Recarregar]
end

function on_update(dt)
    -- Executado a ~60 FPS quando a janela esta focada e nao pausada
    -- dt: delta time em segundos (clampado entre 0.001 e 0.05)
end

function on_draw()
    -- Executado todo frame para emitir comandos de desenho 2D no canvas 480x320
end
```

### Canvas Lógico e Cores
- Resolução lógica fixa: **`480 × 320`** (escalada automaticamente para o tamanho da janela).
- Origem `(0, 0)` no canto **superior esquerdo**.
- Cores aceitas como strings hexadecimais `"#RRGGBB"` (ex: `"#0A1022"`, `"#55FFFF"`, `"#FFFF55"`).

### Referência da API `game.*`

#### Desenho 2D (`egui::Painter`)
- `game.clear(cor_hex)` — limpa todo o canvas com a cor informada.
- `game.draw_rect(x, y, w, h, cor_hex)` — desenha um retângulo sólido sem arredondamento.
- `game.draw_circle(x, y, r, cor_hex)` — desenha um círculo sólido centrado em `(x, y)` com raio `r`.
- `game.draw_text(x, y, texto, cor_hex)` — desenha texto monoespaçado alinhado no canto superior esquerdo `(x, y)`.

#### Entrada de Teclado
- `game.is_key_down(tecla) -> boolean` — retorna `true` enquanto a tecla estiver pressionada **e a janela do BigArcade estiver focada**.
  - Teclas suportadas: `"Left"` *(ou `"A"`)*, `"Right"` *(ou `"D"`)*, `"Up"` *(ou `"W"`)*, `"Down"` *(ou `"S"`)*, `"Space"`, `"Z"`.

#### Integração Narrativa e Recompensas
- `game.set_score(pts)` — atualiza a pontuação no HUD, persiste o recorde em `/sys/games_save.json` e dispara `GameScoreUpdated`.
- `game.set_level(fase)` — atualiza a fase atual no HUD e em `/sys/games_save.json`.
- `game.trigger_milestone(milestone_id, valor)` — registra o marco em `/sys/games_save.json` e dispara `GameMilestoneReached` no `EventBus` (capturável por mods em `./mods/*.lua` e pelo assistente **Big**).
- `game.big_comment(texto)` — faz o **Big** comentar no balão flutuante sem pausar nem interromper o jogo.
- `game.drop_reward(filename, content)` — grava com segurança um arquivo de recompensa exclusivamente em `/home/usuario/downloads/<filename>`.

### Isolamento de Erros (BSOD Retrô)
Se um arquivo `.bgame` contiver erro de sintaxe ou falhar em `on_init`, `on_update` ou `on_draw`, a janela exibe uma **Tela Azul Retrô (`#0000AA`)** com a mensagem exata do interpretador Lua. Você pode editar o arquivo `.bgame` no **Bloco de Notas**, salvar no VFS e clicar em **`[Recarregar]`** na própria janela do BigArcade para testar ao vivo!

---

## 5. BigAmp 97 — Chiptunes Programáveis `.bmusic` (`music.*`)

O **BigAmp 97** (`src/apps/music_player.rs` + `src/kernel/audio.rs`) é um tocador retrô estilo Winamp 2.x com **sintetizador chiptune 8-bit em tempo real** (PCM 44.1 kHz via `rodio`, com fallback visual automático em ambientes sem placa de som) e analisador de espectro de 16 bandas.

### Como abrir ou editar uma faixa `.bmusic`
- **Menu Iniciar -> Programas -> BigAmp 97** (lista automaticamente todas as faixas `.bmusic` em `/home/usuario/musicas/` e `/home/usuario/downloads/`).
- **Duplo clique** em qualquer arquivo `.bmusic` (tag `[MUS]`) no **Explorador de Arquivos**.
- **Edição ao vivo**: clique em **`Editar Lua`** dentro do BigAmp 97 para abrir a partitura no **Bloco de Notas**, salve e clique em **`Recarregar`** para ouvir na hora!

### Estrutura de um Arquivo `.bmusic`

Um arquivo `.bmusic` é um script Lua sandboxed que retorna uma tabela (`return { ... }`):

| Campo | Tipo | Padrão / Observação |
| :--- | :--- | :--- |
| `title` | `string` | Título exibido no visor LCD do BigAmp 97. |
| `artist` | `string` | Artista fictício exibido no visor. |
| `bpm` | `number` | Andamento em batidas por minuto (`40` a `280`, padrão `120`). |
| `steps_per_beat` | `number` | Subdivisão por batida (`1` a `8`, padrão `4` = semicolcheias). |
| `loop_track` | `boolean` | Se `true` *(padrão)*, repete a faixa continuamente. |
| `channels` | `table[]` | Canais polifônicos simultâneos (`wave`, `volume`, `notes`). |
| `cues` | `table[]` | Gatilhos narrativos declarativos por passo (`step`, `event`/`cue_id`, `payload`/`message`, `big_say?`). |
| `on_step` | `function(step, total_steps)` | Callback Lua opcional para gerar gatilhos dinamicamente com `music.emit_cue(cue_id, payload?)` e `music.big_comment(texto)`. |

#### Formas de Onda (`wave`) e Notação Musical (`notes`)
- **Ondas**: `"square"` (lead/melodia NES), `"triangle"` (baixo clássico), `"saw"` (synthwave), `"sine"` (tom puro), `"noise"` (percussão 8-bit via LFSR).
- **Tokens em `notes`**:
  - Nota musical: `"C0"` até `"B8"`, com sustenido (`"F#4"`) ou bemol (`"Bb3"`), afinado em `A4 = 440 Hz`.
  - Pausa: `"-"` ou `"."`.
  - Sustentar a nota anterior: `"~"` ou `"_"`.
  - Tabela com duração: `{ note = "C5", dur = 4 }`.

```lua
-- Exemplo: /home/usuario/musicas/transmissao_canal09.bmusic
return {
    title = "Transmissao Canal 09 (Sinal)",
    artist = "Operador Zero",
    bpm = 116,
    steps_per_beat = 4,
    loop_track = true,
    channels = {
        {
            wave = "square",
            volume = 0.30,
            notes = {
                "D4", "-", "F4", "-", "A4", "-", "G4", "-",
                "F4", "-", "E4", "-", "D4", "~", "-", "-",
                "A5", "-", "D5", "-", "A5", "-", "D5", "-"
            }
        },
        {
            wave = "triangle",
            volume = 0.45,
            notes = {
                "D2", "~", "D2", "-", "A2", "~", "A2", "-",
                "D2", "~", "A2", "-", "D2", "~", "-", "-",
                "Bb2", "~", "Bb2", "-", "A2", "~", "A2", "-"
            }
        }
    },
    cues = {
        {
            step = 16,
            event = "frequencia_oculta",
            payload = "COORDS: /sys/.segredo // CHAVE=bigos95",
            big_say = "Espera ai... voce ouviu esse bipe agudo no meio da faixa?"
        }
    },
    on_step = function(step, total)
        if step == total - 1 then
            music.emit_cue("fim_da_transmissao", "loop_completo")
        end
    end
}
```

---

## 6. Exemplos Completos de Integração Multi-App

### 5.1. BigoBrowser + BigArcade + BigMail

Exemplo de mod em `./mods/arco_firewall.lua` que reage à vitória no minigame `firewall_breaker.bgame` (baixado em `bww://jogos.bww`), libera uma nova página na `bww` e agenda um e-mail do Operador Zero:

```lua
bigos.on_event("GameMilestoneReached", function(data)
    if data.game_id == "firewall_breaker" and data.milestone_id == "firewall_quebrado" then
        -- 1. Registra uma nova página secreta no BigoBrowser
        bigos.register_bww_page("bww://cofre.bww", {
            title = "Cofre Desbloqueado — bww://cofre.bww",
            blocks = {
                { type = "banner", text = "=== COFRE DA ENGENHARIA (DESBLOQUEADO) ===" },
                {
                    type = "paragraph",
                    text = "Pontuacao registrada no Firewall Breaker: "
                        .. tostring(bigos.get_game_high_score("firewall_breaker"))
                },
                { type = "link", label = "<- Voltar ao Portal", url = "bww://portal.bww" }
            }
        })

        -- 2. Agenda um e-mail no BigMail 3 segundos depois
        bigos.schedule_email(3.0, {
            id = "op_zero_cofre",
            sender_name = "Operador Zero",
            sender_address = "op.zero@bigodecorp.intranet",
            subject = "Voce derrubou o Firewall! Acesse bww://cofre.bww",
            starred = true,
            body = "Incrivel! O cofre abriu em bww://cofre.bww. Abra no BigoBrowser agora."
        })
    end
end)
```

### 5.2. BigMail + BigDefender 97 + BigMonitor 97 (Incidente de Segurança)

Exemplo de arco completo (inspirado em `mods/eventos.lua`) conectando extração de anexo no **BigMail**, infecção dinâmica + glitch no **BigDefender 97** e sobrecarga de CPU no **BigMonitor 97**:

```lua
local incidente_ativo = false

-- 1. Ao extrair um anexo suspeito no BigMail, injeta vírus + glitch CRT + processo de CPU
bigos.on_event("AttachmentExtracted", function(data)
    if data.filename == "turbo_ram_97.sh" and not incidente_ativo then
        incidente_ativo = true

        bigos.register_threat({
            threat_id = "WORM.CANAL09.GLITCH",
            threat_name = "Canal09.VideoGlitch.Worm",
            severity = "Critica",
            signature_pattern = "BIGOS_SIG::WORM_CANAL09_GLITCH_97",
            description = "Worm de interferencia CRT originado no Canal 09.",
            can_cure = true
        })

        bigos.infect_file(
            "/home/usuario/downloads/pacote_canal09.tmp",
            "WORM.CANAL09.GLITCH",
            "# Codigo oculto liberado apos desinfeccao no BigDefender 97."
        )

        bigos.set_system_glitched(true, 0.45)
        bigos.spawn_process({
            name = "leak_sys_segredo.exe",
            cpu = 86.0,
            ram_kb = 22528,
            can_kill = true
        })
    end
end)

-- 2. Ao finalizar o processo suspeito no BigMonitor 97, entrega uma pista no VFS
bigos.on_event("ProcessKilled", function(data)
    if data.was_narrative and data.process_name == "leak_sys_segredo.exe" then
        bigos.vfs_write(
            "/home/usuario/pista_processo.txt",
            "Processo encerrado (PID " .. tostring(data.pid) .. "). Verifique /sys/.segredo e rode o BigDefender 97.\n"
        )
    end
end)

-- 3. Ao curar o arquivo no BigDefender 97, remove o glitch e agenda e-mail de recompensa
bigos.on_event("ThreatResolved", function(data)
    if data.action == "cured" and data.threat_id == "WORM.CANAL09.GLITCH" then
        bigos.set_system_glitched(false, 0.0)
        bigos.schedule_email(3.0, {
            id = "op_zero_av_cured",
            sender_name = "Operador Zero",
            sender_address = "op.zero@bigodecorp.intranet",
            subject = "Bom trabalho com o BigDefender 97",
            starred = true,
            body = "Voce desinfectou o worm e normalizou a CPU. Codigo: BGD-97-OMEGA-404."
        })
    end
end)
```

### 6.3. BigMail + BigDev Studio (Puzzle Dinâmico de Programação)

Exemplo de mod que desbloqueia o **BigBASIC**, registra e abre um desafio dinâmico quando o jogador lê um e-mail específico, e libera um arquivo secreto ao escutar `DevChallengeSolved`:

```lua
bigos.on_event("EmailRead", function(data)
    if data.id == "op_zero_02" and not bigos.is_challenge_solved("mod_decodificador_canal09") then
        bigos.unlock_dev_tool("BigBasic")
        bigos.register_dev_challenge({
            id = "mod_decodificador_canal09",
            title = "Missao Canal 09: Decodificador +10 (BigBASIC)",
            briefing = "Some 10 a cada numero recebido em IN e envie para OUT.",
            tool = "BigBasic",
            input = { 5, 12, -3, 20 },
            expected_output = { 15, 22, 7, 30 },
            starter_code = "10 LER X\n20 ' Some 10 em X aqui\n30 ENVIAR X\n40 IRPARA 10\n",
            manual_hint = "Substitua a linha 20 por: 20 LET X = X + 10"
        })
        bigos.open_dev_challenge("mod_decodificador_canal09")
    end
end)

bigos.on_event("DevChallengeSolved", function(data)
    if data.challenge_id == "mod_decodificador_canal09" then
        bigos.vfs_write(
            "/home/usuario/downloads/chave_mestra_canal09.txt",
            "CHAVE_MESTRA=BIGOS-97-DEV-MASTER\n"
        )
        bigos.big_say("Uau! Voce resolveu o decodificador e liberou a chave mestra!", "Surpreso")
    end
end)
```
