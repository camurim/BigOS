# Documentação da API Lua — BigOS, Motor Narrativo e BigArcade

O **BigOS** possui um motor de extensibilidade baseado em **Lua 5.4** (embutido estaticamente via `mlua` com feature `vendored`), permitindo criar histórias, missões, e-mails dinâmicos, sites na **Bigode Wide Web (`bww://`)**, arquivos na **BBBS** e minigames **`.bgame`** sem precisar recompilar o binário Rust.

Esta documentação cobre os dois ambientes Lua do BigOS:
1. **Mods Narrativos (`./mods/*.lua`)** — expostos pela API global **`bigos.*`** e conectados ao `EventBus`.
2. **BigScript Arcade / BigArcade Runtime (`*.bgame`)** — minigames 2D interpretados no VFS com a API global **`game.*`**.

---

## 1. Arquitetura e Sandbox de Segurança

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
Ação do Jogador (Terminal / BigMail / BBBS / BigoBrowser / Jogos)
        │
        ▼
  BigKernel EventBus  ──►  Assistente Big (reações de humor/paciência)
        │
        ▼
  ScriptEngine (Lua)  ──►  Callbacks bigos.on_event(...)
        │
        ▼
  Fila de ScriptAction ──► VFS, BigMail, BBBS, bww://, Alertas, BigSay
```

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

> **Dica narrativa**: Se o jogador escolher uma `reply_option` com `tone = "Sarcastico"`, o assistente Big reage automaticamente elogiando o tom!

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
Ativa (`true`) ou desativa (`false`) um overlay visual não-bloqueante de interferência CRT (scanlines, faixas de ruído e indicador piscante `!GLITCH!` na barra de tarefas). `intensidade` varia de `0.1` a `1.0` (padrão `0.5`).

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

Permite que scripts em `./mods/` manipulem CPU, RAM e processos em tempo real para criar puzzles de sobrecarga (acima de 85% dispara `SystemOverloaded`; abaixo de 50% dispara `SystemLoadNormalized`).

- `bigos.spawn_process(tabela_proc)`: injeta um processo narrativo na tabela do BigMonitor 97 (`{ name = "crypto_leak.exe", cpu = 78.5, ram_kb = 24000, can_kill = true }`).
- `bigos.kill_process(process_name)`: remove um processo narrativo pelo nome via script.
- `bigos.set_resource_stress(stress_id, cpu_extra, ram_extra_kb)`: adiciona ou atualiza uma carga **anônima** (sem aparecer na lista de processos); passe `0, 0` para removê-la.

```lua
bigos.spawn_process({
    name = "leak_sys_segredo.exe",
    cpu = 86.0,
    ram_kb = 22528,
    can_kill = true
})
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
| `BigSummoned` | *(apenas `type`)* | Ao clicar em **Chamar o Big** no Menu Iniciar. |
| `CoffeeBreakChosen` | *(apenas `type`)* | Ao confirmar a opção de café no modal de desligamento. |
| `AppearanceChanged` | `theme_name` (`string`), `is_ugly` (`bool`) | Ao aplicar tema/aparência no Painel de Controle. |
| `BigCommentRequested` | `text` (`string`) | Quando um `.bgame` chama `game.big_comment(texto)`. |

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

## 5. Exemplo Completo: Conectando Browser, BigArcade e BigMail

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
