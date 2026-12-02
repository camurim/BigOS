# BigOS

Ambiente de desktop retrô inspirado em estações de trabalho clássicas dos anos 90 (**SGI IRIX 4Dwm**, **CDE** e **Amiga Workbench**), construído em **100% Rust puro** com `eframe` e `egui` para compilar em um único binário portável em **Linux** e **Windows**, sem dependências externas em tempo de execução.

## Recursos desta etapa

- **Tema retrô anos 90**:
  - Zero cantos arredondados (`CornerRadius::ZERO` em todos os elementos).
  - Bordas chanfradas em alto e baixo relevo 3D clássico (luz, sombra e contorno externo).
  - Paleta cinza ardósia, azul petróleo/cobalto e terminal CRT fósforo verde.
  - Tipografia monoespaçada nítida embutida no binário.
- **Ciclo de Vida e Boot Retrô (`ui/boot_screen.rs`)**:
  - Estados `Booting`, `Running` e `ShuttingDown` no `BigOsApp`.
  - Sequência de boot em 2 fases (~3s, pulável com `ESC`/`Espaço`/`Enter`/clique): **POST/BIOS** (`BigBIOS v1.97`, contagem animada de RAM até `65536K OK`, detecção de módulos e easter egg na tecla `DEL`) seguido de **Splash Screen BigOS Workstation** com barra segmentada e emissão de `KernelEvent::SystemBooted` no `EventBus`.
- **Desktop interativo**:
  - Menu flutuante arrastável estilo **SGI IRIX Toolchest** (com opção de recolher/expandir).
  - Barra inferior retrô (CDE/Workbench) com **Menu Iniciar estilo Windows 95** (`ui/start_menu.rs` com faixa vertical `"BigOS 95"`, submenus de Programas e Documentos, atalho para chamar o Big, Sobre e fluxo completo de Desligamento/Reinício com tela clássica de encerramento), lista de janelas abertas e relógio digital em tempo real.
  - Ícones clicáveis na área de trabalho (`Terminal`, `Arquivos`, `Notas.txt` e `Big AI`) com seleção e abertura por duplo clique.
  - Janelas internas estilo SO com suporte a abrir, arrastar pela barra de título, focar (Z-order), redimensionar, minimizar e fechar.
- **Núcleo simulado (`BigKernel`)**:
  - **EventBus centralizado** (`kernel/events.rs`) com `KernelEvent` (`AppOpened`, `CommandExecuted`, `FileRead`, `FileWritten`, `FileDeleted`, `FileUnlocked`, `FileAccessDenied`, `WindowCloseAttempted`, `IdleTick`) entregue por frame a ouvintes desacoplados (como o assistente Big).
  - **VFS em memória** (`kernel/vfs.rs`) isolado do disco real, com permissões (`readonly`, `hidden`, `locked`), metadados, estrutura padrão (`/bin`, `/home/usuario`, `/sys`, `/docs`), `LEIA-ME.txt`, arquivo oculto/protegido `/sys/.segredo` e serialização completa em JSON (`serde` / `serde_json`) para Save/Load.
  - **Scripting Lua 5.4 embutido** (`kernel/scripting.rs` com `mlua` vendored): sandbox seguro com API `bigos.*` (`bigos.on_event`, `bigos.big_say`, `bigos.vfs_write`, `bigos.alert`, `bigos.send_email`, `bigos.schedule_email`, `bigos.add_bbs_file`, `bigos.register_bww_page`, `bigos.get_game_high_score`, `bigos.is_game_milestone_done`, `bigos.open_file`, `bigos.log`) que carrega automaticamente scripts `./mods/*.lua`. Veja a referência completa em [docs/LUA_API.md](docs/LUA_API.md).
- **Aplicativos internos e Assistente Big**:
  - **Terminal (`bigsh`)**: shell integrado ao VFS e `EventBus` com `help`, `ls [-a]`, `cd`, `pwd`, `cat`, `stat`, `touch`, `rm`, `unlock`, `vfs-json`, `echo`, `ps`, `logs`, `events`, `uname`, `big` e `clear`.
  - **Arquivos (`bigfm`)**: navegador do VFS com exibição de permissões (`[RO]`, `[LOCK]`) e opção para exibir arquivos ocultos.
  - **Notas (`bignote`)**: editor de texto integrado ao VFS respeitando permissões de leitura/escrita.
  - **BigMail (`bigmail` em `apps/mail_client.rs` e `kernel/mail.rs`)**: cliente de e-mail retrô (Eudora / Netscape Mail / MediaMail) com pastas (`Caixa de Entrada`, `Enviados`, `Rascunhos`, `Spam`, `Lixeira`), badge de não lidos no ícone do Desktop, notificação de envelope piscante na barra de tarefas, modal de respostas narrativas por tom, anexos extraíveis para `/home/usuario/downloads/` e persistência em `/sys/mail_db.json`.
  - **BBBS Terminal (`bbbs` em `apps/bbs_client.rs` e `kernel/apps_registry.rs`)**: cliente ANSI/ASCII clássico dos anos 90 com discagem 14400 bps, Mural de Mensagens do SysOp Bigode, Filebase por categorias, transferência **ZMODEM/XMODEM** para `/home/usuario/downloads/` e instalador dinâmico do **BigoBrowser 1.0** (oculto até ser baixado/instalado e persistido em `/sys/installed_apps.json`).
  - **BigoBrowser 1.0 (`bigobrowser` em `apps/browser.rs` e `kernel/bww.rs`)**: navegador híbrido retrô (Netscape 1.0 / Mosaic) desbloqueável via BBBS, com motor narrativo para a **bww (Bigode Wide Web)** (`bww://portal.bww`, `bww://forum.bww`, `bww://arquivos.bww`, `bww://jogos.bww`, `bww://corp.bww/intranet`, extensível via `bigos.register_bww_page`), downloads narrativos, bloqueio imersivo **Erro 403-BIG** para downloads externos e navegação HTTP/HTTPS real não-bloqueante via `ureq` em thread dedicada.
  - **Jogos Instaláveis (`apps/games/minesweeper.rs` e `apps/games/snake.rs`)**: **Campo Minado do Bigode** (baixável na BBBS -> `Jogos & Lazer`) e **BigSnake 97** (baixável em `bww://jogos.bww`), ocultos até serem instalados, com recordes/marcos persistidos em `/sys/games_save.json`, ganchos narrativos (`GameMilestoneReached`), API Lua (`bigos.get_game_high_score`, `bigos.is_game_milestone_done`) e provocações do assistente Big.
  - **BigArcade Runtime (`apps/arcade_runtime.rs`)**: executa minigames `.bgame` escritos em Lua 5.4 sandboxed com API 2D (`game.clear`, `game.draw_rect`, `game.draw_circle`, `game.draw_text`), teclado (`game.is_key_down`), marcos narrativos (`game.trigger_milestone`, `game.big_comment`), tela azul retrô isolada para erros de script e exemplo completo **`firewall_breaker.bgame`** (Breakout/Arkanoid) baixável em `bww://jogos.bww` e executável via botão **Jogar Agora**, duplo clique no Explorador ou `play <arq.bgame>` no Terminal.
  - **BigDefender 97 (`apps/antivirus.rs` e `kernel/antivirus.rs`)**: antivírus retrô estilo Norton AntiVirus / McAfee dos anos 90 com definições em `/sys/av_defs.json`, atualização de vacinas `.def` (baixável na BBBS), varredura rápida/completa/específica com barra segmentada, quarentena em `/sys/quarantine/`, desinfecção preservando pistas ocultas e acesso pelo Desktop e `Programas -> Utilitarios -> BigDefender 97`.
  - **Painel de Controle / Aparência (`bigstyle` em `apps/settings.rs` e `kernel/config.rs`)**: temas prontos (`BigOS Padrao`, `IRIX Indigo`, `Amiga Workbench`, `Terminal Fosforo`, `Hot Dog Stand`), papéis de parede procedurais (`Liso`, `Grade Tecnica`, `Dithering 90s`, `Scanlines`, `Xadrez Classico`) ou imagem externa, arredondamento, profundidade de chanfro, escala de fonte, preview em tempo real e persistência em `/sys/appearance.json`.
  - **Assistente Big** (`assistant/brain.rs` e `assistant/widget.rs`): assistente flutuante retrô estilo Clippit com máquina de estados (`humor` e `paciencia`), balão de fala com efeito *typewriter*, respostas rápidas sarcásticas, spritesheet 4×3 animada (`assets/big_spritesheet.png`, embutida no binário ou sobrescrita externamente) e fallback chibi vetorial via `egui::Painter`.

## Arquitetura do Projeto

```text
BigOS/
├── Cargo.toml
├── Makefile
├── README.md
├── .gitignore
├── scripts/
│   ├── build-bigos.sh      # Build do binário bigos (Linux/macOS)
│   ├── build-bigos.ps1     # Build do binário bigos (Windows)
│   ├── build-all.sh        # Build unificado do projeto (Linux/macOS)
│   └── build-all.ps1       # Build unificado do projeto (Windows)
└── src/
    ├── main.rs             # Ponto de entrada e janela nativa eframe
    ├── app.rs              # Orquestração do BigOsApp (eframe::App)
    ├── kernel/             # Eventos (EventBus), VFS em memória e ProcessManager/janelas
    ├── ui/                 # Tema retrô 3D, desktop, Toolchest, barra inferior e janelas
    ├── apps/               # Terminal, Gerenciador de Arquivos, Editor de Notas e Sobre
    └── assistant/          # Lógica local e interface do assistente virtual "Big"
```

## Pré-requisitos

- **Rust** (edition 2024, via `rustup`) e `cargo`.
- Nenhuma biblioteca externa de assets ou runtime adicional é necessária.

## Como Executar em Desenvolvimento

```bash
cargo run
```

Ou via `Makefile`:

```bash
make run
```

## Scripts de Build

Todos os scripts de build aceitam o modo `debug` (padrão) ou `release`.

### Linux / macOS

```bash
# Build do serviço/binário bigos
./scripts/build-bigos.sh debug
./scripts/build-bigos.sh release

# Build unificado do projeto completo
./scripts/build-all.sh debug
./scripts/build-all.sh release
```

### Windows (PowerShell)

```powershell
# Build do serviço/binário bigos
.\scripts\build-bigos.ps1 -Profile debug
.\scripts\build-bigos.ps1 -Profile release

# Build unificado do projeto completo
.\scripts\build-all.ps1 -Profile debug
.\scripts\build-all.ps1 -Profile release
```

### Makefile

```bash
make build           # Build debug
make build-release   # Build release otimizado (binário único)
make check           # Verificação rápida (cargo check)
make run             # Executa o BigOS em modo debug
make install-desktop # Instala o ícone oficial e o atalho .desktop no Linux
make clean           # Limpa artefatos de compilação
```

## Ícone e Atalhos de Desktop

O ícone oficial do BigOS fica em `assets/bigos_icon.png` (256×256, também embutido no binário para a janela nativa e UI) e `assets/bigos_icon.ico` (multi-resolução para Windows).

- **Linux (`.desktop`)**: execute `./scripts/install-desktop.sh` (ou `make install-desktop`) para instalar o ícone em `~/.local/share/icons/hicolor/256x256/apps/bigos.png` e o atalho em `~/.local/share/applications/bigos.desktop` (template em `packaging/bigos.desktop`).
- **Windows (`.lnk`)**: execute `.\scripts\install-shortcut.ps1 -Profile release` para criar os atalhos na Área de Trabalho e no Menu Iniciar usando `assets\bigos_icon.ico`.
