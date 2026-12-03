use crate::kernel::events::{KernelEvent, SystemCommand};
use crate::kernel::process::AppKind;

/// Estados de humor do assistente virtual "Big".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BigMood {
    Entediado,
    Sarcastico,
    Irritado,
    Ranzinza,
    Surpreso,
}

impl BigMood {
    pub fn label(self) -> &'static str {
        match self {
            BigMood::Entediado => "ENTEDIADO",
            BigMood::Sarcastico => "SARCASTICO",
            BigMood::Irritado => "IRRITADO",
            BigMood::Ranzinza => "RANZINZA",
            BigMood::Surpreso => "SURPRESO",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_lowercase().as_str() {
            "entediado" => Some(BigMood::Entediado),
            "sarcastico" | "sarcástico" => Some(BigMood::Sarcastico),
            "irritado" => Some(BigMood::Irritado),
            "ranzinza" => Some(BigMood::Ranzinza),
            "surpreso" => Some(BigMood::Surpreso),
            _ => None,
        }
    }
}

/// Ações rápidas sarcásticas que o usuário pode clicar no balão do Big.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuickReplyAction {
    CalmDown,
    OpenTerminal,
    NeedHelp,
    ShutUp,
    MockBack,
    AskSys,
}

#[derive(Debug, Clone)]
pub struct QuickReply {
    pub label: &'static str,
    pub action: QuickReplyAction,
}

/// Mensagem no histórico de conversa da janela completa do Big.
#[derive(Debug, Clone)]
pub struct ChatMessage {
    pub sender: &'static str,
    pub text: String,
}

/// Máquina de estados e personalidade do assistente virtual "Big":
/// teimoso, ranzinza, sarcástico e disposto à zoeira.
pub struct BigBrain {
    pub humor: BigMood,
    pub paciencia: u8,
    pub speech_version: u64,
    pub current_speech: String,
    pub quick_replies: Vec<QuickReply>,
    pub history: Vec<ChatMessage>,
    invalid_cmd_streak: u32,
    idle_count: u32,
    praise_count: u32,
    theme_change_count: u32,
    visited_real_web: bool,
}

impl Default for BigBrain {
    fn default() -> Self {
        Self::new()
    }
}

impl BigBrain {
    pub fn new() -> Self {
        let intro = "Parece que voce ligou o BigOS sem ler o manual. De novo. Precisa de ajuda ou vai so ficar clicando em tudo aleatoriamente?".to_string();
        Self {
            humor: BigMood::Sarcastico,
            paciencia: 75,
            speech_version: 1,
            current_speech: intro.clone(),
            quick_replies: Self::default_replies(),
            history: vec![ChatMessage {
                sender: "Big",
                text: intro,
            }],
            invalid_cmd_streak: 0,
            idle_count: 0,
            praise_count: 0,
            theme_change_count: 0,
            visited_real_web: false,
        }
    }

    fn default_replies() -> Vec<QuickReply> {
        vec![
            QuickReply {
                label: "Abre o Terminal",
                action: QuickReplyAction::OpenTerminal,
            },
            QuickReply {
                label: "Me ajuda ai",
                action: QuickReplyAction::NeedHelp,
            },
            QuickReply {
                label: "Cala a boca, Big",
                action: QuickReplyAction::ShutUp,
            },
        ]
    }

    fn adjust_patience(&mut self, delta: i16) {
        let next = (self.paciencia as i16 + delta).clamp(0, 100);
        self.paciencia = next as u8;
    }

    /// Define uma nova fala no balão (disparando o efeito typewriter) e registra no chat.
    pub fn say(&mut self, mood: BigMood, text: impl Into<String>, replies: Vec<QuickReply>) {
        let msg = text.into();
        self.humor = mood;
        self.current_speech = msg.clone();
        self.speech_version = self.speech_version.wrapping_add(1);
        self.quick_replies = replies;
        self.history.push(ChatMessage {
            sender: "Big",
            text: msg,
        });
    }

    /// Escuta os eventos do `EventBus` a cada frame e reage dinamicamente.
    pub fn on_events(&mut self, events: &[KernelEvent]) {
        for ev in events {
            match ev {
                KernelEvent::CommandExecuted {
                    command, success, ..
                } => {
                    if command == "elogiar-big" {
                        self.invalid_cmd_streak = 0;
                        self.praise_count += 1;
                        self.adjust_patience(5);
                        let line = match self.praise_count {
                            1 => "O que voce quer em troca? Dinheiro eu nao tenho, e a senha de /sys voce nao vai tirar de mim com bajulacao barata.",
                            2 => "Outro elogio? Suspeito... voce quebrou alguma coisa no VFS e esta tentando me subornar, ne?",
                            _ => "Ok, continua elogiando que meu ego em 8 bits agradece. Mas continuo de olho em voce.",
                        };
                        self.say(
                            BigMood::Surpreso,
                            line,
                            vec![
                                QuickReply {
                                    label: "Nada, voce e legal",
                                    action: QuickReplyAction::CalmDown,
                                },
                                QuickReply {
                                    label: "Me conta sobre /sys",
                                    action: QuickReplyAction::AskSys,
                                },
                            ],
                        );
                    } else if !success {
                        self.invalid_cmd_streak += 1;
                        if self.invalid_cmd_streak >= 3 {
                            self.invalid_cmd_streak = 0;
                            self.adjust_patience(-18);
                            let mood = if self.paciencia <= 35 {
                                BigMood::Irritado
                            } else {
                                BigMood::Sarcastico
                            };
                            self.say(
                                mood,
                                format!(
                                    "Tres comandos errados seguidos! '{command}' nao existe nem em 1995. Tenta digitar 'help' ou 'ls' antes que o teclado peça demissao."
                                ),
                                vec![
                                    QuickReply {
                                        label: "Calma, Big!",
                                        action: QuickReplyAction::CalmDown,
                                    },
                                    QuickReply {
                                        label: "Me ajuda ai",
                                        action: QuickReplyAction::NeedHelp,
                                    },
                                    QuickReply {
                                        label: "Faz melhor entao",
                                        action: QuickReplyAction::MockBack,
                                    },
                                ],
                            );
                        }
                    } else {
                        self.invalid_cmd_streak = 0;
                        self.adjust_patience(1);
                    }
                }
                KernelEvent::FileAccessDenied { path, .. } if path.starts_with("/sys") => {
                    self.adjust_patience(-14);
                    let mood = if self.paciencia <= 30 {
                        BigMood::Irritado
                    } else {
                        BigMood::Ranzinza
                    };
                    let msg = if path == "/sys/.segredo" {
                        "Ei! Tira a mao de /sys/.segredo! Voce nao tem autorizacao pra fuçar ai... e nem pense em olhar o 'build_codename' em /sys/bigos.conf."
                    } else {
                        "Pare de tentar mexer nos arquivos protegidos de /sys! Se voce derrubar o BigKernel, quem vai ter que fazer hora extra sou eu."
                    };
                    self.say(
                        mood,
                        msg,
                        vec![
                            QuickReply {
                                label: "Desculpa, chefe",
                                action: QuickReplyAction::CalmDown,
                            },
                            QuickReply {
                                label: "O que tem em /sys?",
                                action: QuickReplyAction::AskSys,
                            },
                            QuickReply {
                                label: "Cala a boca, Big",
                                action: QuickReplyAction::ShutUp,
                            },
                        ],
                    );
                }
                KernelEvent::FileDeleted {
                    path,
                    success: false,
                } if path.starts_with("/sys") => {
                    self.adjust_patience(-15);
                    self.say(
                        BigMood::Irritado,
                        format!(
                            "Tentando apagar '{path}'?! Coragem de estagiario em sexta-feira a tarde. Acesso negado com sucesso."
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::FileDeleted {
                    path,
                    success: true,
                } => {
                    self.say(
                        BigMood::Sarcastico,
                        format!(
                            "La se foi '{path}'. Espero que voce tenha backup... ah, pera, aqui e tudo em memoria. Boa sorte!"
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::FileUnlocked { path } if path == "/sys/.segredo" => {
                    self.adjust_patience(-5);
                    self.say(
                        BigMood::Surpreso,
                        "Espera... VOCE DESBLOQUEOU /sys/.segredo?! Eu achei que ninguem lia /sys/bigos.conf! Finja que eu nao vi isso no EventBus.",
                        vec![
                            QuickReply {
                                label: "Eu sei de tudo",
                                action: QuickReplyAction::MockBack,
                            },
                            QuickReply {
                                label: "Relaxa, Big",
                                action: QuickReplyAction::CalmDown,
                            },
                        ],
                    );
                }
                KernelEvent::IdleTick { elapsed_secs } => {
                    self.idle_count += 1;
                    self.adjust_patience(-8);
                    let msg = match self.idle_count {
                        1 => format!(
                            "Ja se passaram {:.0}s sem um unico clique... voce congelou ou esta rodando em um 386?",
                            elapsed_secs
                        ),
                        2 => format!(
                            "{:.0}s de silencio absoluto. Meu bigode esta ficando grisalho esperando voce digitar alguma coisa.",
                            elapsed_secs
                        ),
                        _ => format!(
                            "{:.0}s parado. Se continuar nessa velocidade, vou abrir o Terminal eu mesmo e rodar 'neofetch' so pra me distrair.",
                            elapsed_secs
                        ),
                    };
                    self.say(
                        BigMood::Entediado,
                        msg,
                        vec![
                            QuickReply {
                                label: "To pensando!",
                                action: QuickReplyAction::CalmDown,
                            },
                            QuickReply {
                                label: "Abre o Terminal",
                                action: QuickReplyAction::OpenTerminal,
                            },
                            QuickReply {
                                label: "Cala a boca, Big",
                                action: QuickReplyAction::ShutUp,
                            },
                        ],
                    );
                }
                KernelEvent::WindowCloseAttempted {
                    app: AppKind::Assistant,
                    ..
                } => {
                    self.adjust_patience(-6);
                    self.say(
                        BigMood::Ranzinza,
                        "Fechou minha janela de chat, ne? Que pena que eu continuo aqui no cantinho te observando.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ShutdownRequested => {
                    self.adjust_patience(-4);
                    let line = if self.paciencia <= 40 {
                        "Finalmente um pouco de paz! Pode desligar logo antes que eu perca o resto da minha paciencia."
                    } else {
                        "Ja vai? Nem terminamos de baguncar o sistema... Ou voce esta fugindo antes de desvendar /sys/.segredo?"
                    };
                    self.say(
                        BigMood::Sarcastico,
                        line,
                        vec![
                            QuickReply {
                                label: "Calma, Big",
                                action: QuickReplyAction::CalmDown,
                            },
                            QuickReply {
                                label: "Cala a boca, Big",
                                action: QuickReplyAction::ShutUp,
                            },
                        ],
                    );
                }
                KernelEvent::BigSummoned => {
                    self.adjust_patience(-3);
                    self.say(
                        BigMood::Ranzinza,
                        "O que foi agora?! Eu estava quase tirando um cochilo em 8 bits. Fala logo o que voce quer.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::CoffeeBreakChosen => {
                    self.adjust_patience(6);
                    self.say(
                        BigMood::Sarcastico,
                        "Ah, claro... vai tomar cafe enquanto eu fico segurando a memoria RAM aqui sozinho. Traz um espresso pra mim tambem.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::SystemBooted { is_restart: false } => {
                    self.say(
                        BigMood::Sarcastico,
                        "Ah, e voce de novo. O que quebrou dessa vez? Ja avisei que nao dou suporte fora do horario comercial de 1995.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::SystemBooted { is_restart: true } => {
                    self.adjust_patience(-5);
                    self.say(
                        BigMood::Ranzinza,
                        "Reiniciar nao resolve falta de talento, sabia? Mas ja que estamos aqui de novo, tenta nao derrubar /sys.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::AppearanceChanged {
                    theme_name,
                    is_ugly,
                } => {
                    self.theme_change_count += 1;
                    if *is_ugly {
                        self.adjust_patience(-16);
                        let line = if self.theme_change_count % 2 == 1 {
                            format!(
                                "Meus olhos! Que crime estetico e esse ('{theme_name}')?! Voce tem zero senso de design, vou cobrar insalubridade."
                            )
                        } else {
                            "Voce ativou isso de proposito pra me cegar?! Ate um monitor CGA de 1984 tinha mais bom gosto!".to_string()
                        };
                        self.say(
                            BigMood::Irritado,
                            line,
                            vec![
                                QuickReply {
                                    label: "E arte, Big!",
                                    action: QuickReplyAction::MockBack,
                                },
                                QuickReply {
                                    label: "Desculpa, Big",
                                    action: QuickReplyAction::CalmDown,
                                },
                            ],
                        );
                    } else if self.theme_change_count >= 3 {
                        self.adjust_patience(-8);
                        self.say(
                            BigMood::Ranzinza,
                            format!(
                                "Decide logo! '{theme_name}' ja e a troca #{}. Isso aqui e um sistema operacional, nao um desfile de moda.",
                                self.theme_change_count
                            ),
                            Self::default_replies(),
                        );
                    } else {
                        self.say(
                            BigMood::Sarcastico,
                            format!(
                                "Tema '{theme_name}' aplicado. Ate que nao ficou horrivel... mas eu continuo preferindo cinza ardosia de 1995."
                            ),
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::EmailReceived { sender, .. } => {
                    self.say(
                        BigMood::Sarcastico,
                        format!(
                            "Chegou correio de '{sender}'. Aposto que e mais cobranca ou alguem reclamando do seu trabalho."
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::EmailRead { folder, .. } if folder.eq_ignore_ascii_case("Spam") => {
                    self.adjust_patience(-8);
                    self.say(
                        BigMood::Ranzinza,
                        "Voce realmente vai abrir um e-mail da pasta Spam? Depois nao diga que eu nao avisei quando o sistema der tela azul.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::AttachmentExtracted { filename, .. } => {
                    let lower = filename.to_lowercase();
                    if lower.contains("turbo_ram")
                        || lower.ends_with(".sh")
                        || lower.contains("pista")
                        || lower.contains("decodificador")
                        || lower.contains("segredo")
                    {
                        self.adjust_patience(-10);
                        self.say(
                            BigMood::Irritado,
                            format!(
                                "Voce realmente vai abrir '{filename}'? Depois nao diga que eu nao avisei quando o sistema der tela azul."
                            ),
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::EmailReplied { tone, .. } => {
                    if tone.to_lowercase().contains("sarcast") {
                        self.adjust_patience(6);
                        self.say(
                            BigMood::Sarcastico,
                            "Gostei do tom. Finalmente esta aprendendo comigo.",
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::BbsConnected => {
                    self.adjust_patience(-5);
                    self.say(
                        BigMood::Ranzinza,
                        "Cuidado para nao ocupar a linha telefonica o dia inteiro! E se o RH tentar passar um fax?!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::AppInstalled { app_id } if app_id == "bigobrowser" => {
                    self.adjust_patience(-6);
                    self.say(
                        BigMood::Sarcastico,
                        "Otimo, agora voce tem um navegador para perder tempo na rede. Adeus produtividade.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::FileDownloaded { filename, .. } => {
                    if filename.contains("dossie") || filename.contains("secreto") {
                        self.adjust_patience(-8);
                        self.say(
                            BigMood::Irritado,
                            format!(
                                "Baixando '{filename}' da BBBS?! Isso definitivamente nao estava aprovado no formulario em 3 vias."
                            ),
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::WebPageVisited { url, is_bww } => {
                    if !is_bww && !self.visited_real_web {
                        self.visited_real_web = true;
                        self.say(
                            BigMood::Surpreso,
                            "Ei, isso nao parece a Bigode Wide Web... onde voce esta se metendo? Cuidado com esse HTML moderno ai fora!",
                            Self::default_replies(),
                        );
                    } else if *is_bww && (url.contains("intranet") || url.contains("confidencial")) {
                        self.adjust_patience(-6);
                        self.say(
                            BigMood::Ranzinza,
                            format!(
                                "Bela tentativa acessando '{url}'. Essa area da bww e restrita a engenheiros autorizados!"
                            ),
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::ExternalDownloadBlocked { .. } => {
                    self.adjust_patience(-8);
                    self.say(
                        BigMood::Irritado,
                        "Erro 403-BIG: O modem de 14.4k nao aguenta baixar a internet moderna. Fique nos arquivos autorizados da bww!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::GameStarted { .. } => {
                    self.adjust_patience(-4);
                    self.say(
                        BigMood::Sarcastico,
                        "Trabalhar que e bom nada, ne? Pelo menos tenta nao passar vergonha.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::GameOver {
                    won: false,
                    final_score,
                    ..
                } if *final_score < 100 => {
                    self.adjust_patience(-5);
                    self.say(
                        BigMood::Sarcastico,
                        "Minha avo joga melhor que isso usando um mouse de bolinha sujo.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::GameMilestoneReached { .. } => {
                    self.say(
                        BigMood::Surpreso,
                        "Espera ai... o que foi esse sinal estranho que saiu do jogo? Acho que isso nao era so um passatempo.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::BigCommentRequested { text } => {
                    self.say(BigMood::Sarcastico, text.clone(), Self::default_replies());
                }
                KernelEvent::AntivirusScanStarted { scan_type } if scan_type == "full" => {
                    self.say(
                        BigMood::Ranzinza,
                        "La vamos nos vasculhar a bagunca que voce fez nesse disco...",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ThreatDetected { .. } => {
                    self.adjust_patience(-12);
                    self.say(
                        BigMood::Irritado,
                        "EU SABIA! Voce sai clicando em qualquer porcaria da rede e olha o resultado! Tira essa coisa daqui antes que ela contamine meu bigode!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ThreatResolved { action, .. } if action == "cured" => {
                    self.adjust_patience(8);
                    self.say(
                        BigMood::Surpreso,
                        "Olha so, ate que voce tem algum instinto de sobrevivencia. E o que e esse texto que sobrou no arquivo?",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ThreatRestored { .. } => {
                    self.adjust_patience(-10);
                    self.say(
                        BigMood::Irritado,
                        "Voce esta literalmente tirando o monstro da jaula. Nao diga que nao avisei.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::VirusDefsUpdated { new_version } => {
                    self.say(
                        BigMood::Sarcastico,
                        format!(
                            "Vacinas atualizadas ({new_version}). Agora so falta uma vacina contra curiosidade excessiva."
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::SystemOverloaded { .. } => {
                    self.adjust_patience(-14);
                    self.say(
                        BigMood::Irritado,
                        "Ei! O que voce fez?! Meu bigode esta quase derretendo aqui dentro! Abre o BigMonitor 97 e ve o que esta devorando a CPU!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ProcessKillBlocked { process_name, .. }
                    if process_name == "big_assistant.exe" =>
                {
                    self.adjust_patience(-15);
                    self.say(
                        BigMood::Irritado,
                        "Tira o dedo desse botao! Eu sou literalmente a unica coisa inteligente rodando nessa maquina!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::ProcessKilled {
                    was_narrative: true,
                    ..
                } => {
                    self.adjust_patience(6);
                    self.say(
                        BigMood::Sarcastico,
                        "Ufa... ate que enfim voce fez algo util. Mas e bom passar o BigDefender 97 para ter certeza de que isso nao deixou filhotes no disco.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::FactoryResetRequested => {
                    self.adjust_patience(-8);
                    self.say(
                        BigMood::Surpreso,
                        "Espera ai!! Resetar de fabrica?! Voce vai apagar toda a minha memoria e meu bigode junto?! Pensa bem antes de confirmar isso!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::MusicStarted { title, .. } => {
                    self.say(
                        BigMood::Sarcastico,
                        format!(
                            "Bips de 8 bits no BigAmp 97 ('{title}')?! Nao tinha nada mais moderno nao? ...Ta, ate que a batida e boa."
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::MusicCueTriggered { cue_id, .. } => {
                    self.say(
                        BigMood::Surpreso,
                        format!(
                            "Ei... voce ouviu esse sinal estranho ('{cue_id}') no meio da musica? Tem alguma coisa escondida nessa faixa!"
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeOpened { tool, .. } if tool == "BigASM" => {
                    self.say(
                        BigMood::Sarcastico,
                        "Mexendo direto nos registradores do Big86? Corajoso... ou inconsequente. Nao queime o chip.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeOpened { tool, .. } if tool == "BigFlow" => {
                    self.say(
                        BigMood::Sarcastico,
                        "Arrastar caixinhas coloridas e praticamente jardim de infancia da computacao, mas pelo menos voce nao erra ponto-e-virgula.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeOpened { tool, .. } if tool == "BigBASIC" => {
                    self.say(
                        BigMood::Ranzinza,
                        "Numeros de linha 10, 20, 30... Que nostalgia. So nao esqueca de deixar espaco caso precise enfiar uma linha 15 no meio.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeOpened { tool, .. } if tool == "BigRAD" => {
                    self.say(
                        BigMood::Sarcastico,
                        "Montando paineis no BigStudio RAD? So nao faca um 'while true do end' no botao, por favor.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeFailed { reason, .. }
                    if reason.contains("Loop infinito") || reason.contains("TIMEOUT") =>
                {
                    self.adjust_patience(-10);
                    self.say(
                        BigMood::Irritado,
                        "Parabens, voce criou um aquecedor de ambiente. Seu codigo entrou em loop infinito!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::DevChallengeSolved { .. } => {
                    self.adjust_patience(8);
                    self.say(
                        BigMood::Surpreso,
                        "Nada mal. O sinal estabilizou e voce nao fritou a placa-mae.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::MagicWordTriggered { .. } => {
                    self.adjust_patience(-12);
                    self.say(
                        BigMood::Irritado,
                        "Ah ah ah! Voce nao disse a palavra magica! ...Espera, esse cara invadiu o MEU sistema?!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::MagicWordCloseBlocked { .. } => {
                    self.say(
                        BigMood::Sarcastico,
                        "Clicar no X nao vai adiantar! Tente ser educado... ou mate o processo no BigMonitor 97.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::MagicWordEasterEgg { kind } if kind == "busted_f12" => {
                    self.say(
                        BigMood::Sarcastico,
                        "Planilha do Q4?! HAHA! Boa tentativa escondendo a bagunca do chefe!",
                        Self::default_replies(),
                    );
                }
                KernelEvent::MagicWordDismissed { method } if method == "magic_word" => {
                    self.adjust_patience(6);
                    self.say(
                        BigMood::Surpreso,
                        "Viu so o que um simples 'por favor' resolve? Educacao ainda funciona em 1997.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::TutorialCompleted { skipped: true } => {
                    self.adjust_patience(-5);
                    self.say(
                        BigMood::Sarcastico,
                        "Ah, o famoso 'eu ja sei mexer em tudo'. Depois nao venha chorar quando travar o kernel.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::TutorialCompleted { skipped: false } => {
                    self.adjust_patience(8);
                    self.say(
                        BigMood::Surpreso,
                        "Muito bem, voce sobreviveu ao BigTour 97! Agora vai explorar o sistema — mas fica longe de /sys/.segredo.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::FundsReceived { .. } => {
                    self.adjust_patience(6);
                    self.say(
                        BigMood::Surpreso,
                        "Olha so, pingou dinheiro na conta! Ja da pra pagar o aluguel dos meus pixels.",
                        Self::default_replies(),
                    );
                }
                KernelEvent::FundsSent { new_balance, .. } => {
                    if *new_balance < 20.0 {
                        self.adjust_patience(-6);
                        self.say(
                            BigMood::Ranzinza,
                            "Atencao, magnata: estamos quase no vermelho. Melhor aceitar uns trabalhos logo.",
                            Self::default_replies(),
                        );
                    } else {
                        self.say(
                            BigMood::Sarcastico,
                            "Transferindo dinheiro para desconhecidos na rede? Isso tem tudo para ser um golpe dos anos 90.",
                            Self::default_replies(),
                        );
                    }
                }
                KernelEvent::BillPaid { creditor, .. } => {
                    self.adjust_patience(4);
                    self.say(
                        BigMood::Sarcastico,
                        format!(
                            "Conta paga para '{creditor}'. Olha voce fingindo ser um adulto responsavel em 1997."
                        ),
                        Self::default_replies(),
                    );
                }
                KernelEvent::InsufficientFundsAttempted { .. } => {
                    self.adjust_patience(-8);
                    self.say(
                        BigMood::Sarcastico,
                        "Saldo insuficiente. Quem diria que ficar enrolando no terminal nao paga as contas?",
                        Self::default_replies(),
                    );
                }
                _ => {}
            }
        }
    }

    /// Processa um clique nos botões de resposta rápida sarcásticos do balão.
    pub fn handle_quick_reply(&mut self, action: QuickReplyAction) -> Option<SystemCommand> {
        match action {
            QuickReplyAction::CalmDown => {
                self.adjust_patience(10);
                self.say(
                    BigMood::Ranzinza,
                    "Humpf. Ta bom, subi sua nota de paciencia. Mas nao abusa.",
                    Self::default_replies(),
                );
                None
            }
            QuickReplyAction::OpenTerminal => {
                self.adjust_patience(2);
                self.say(
                    BigMood::Sarcastico,
                    "Abrindo o Terminal pra voce. Tenta nao errar 3 comandos seguidos dessa vez.",
                    Self::default_replies(),
                );
                Some(SystemCommand::OpenApp(AppKind::Terminal))
            }
            QuickReplyAction::NeedHelp => {
                self.say(
                    BigMood::Sarcastico,
                    "Dica gratuita: no Terminal, use 'ls -a /sys', 'cat /home/usuario/LEIA-ME.txt' ou 'neofetch'. E se quiser testar minha desconfianca, tente 'elogiar-big'.",
                    vec![
                        QuickReply {
                            label: "Abre o Terminal",
                            action: QuickReplyAction::OpenTerminal,
                        },
                        QuickReply {
                            label: "Valeu, rabugento",
                            action: QuickReplyAction::CalmDown,
                        },
                    ],
                );
                None
            }
            QuickReplyAction::ShutUp => {
                self.adjust_patience(-12);
                self.say(
                    BigMood::Irritado,
                    "Mandando o assistente nativo calar a boca? Que educacao de 1995. Vou continuar aqui so por pirraça.",
                    vec![
                        QuickReply {
                            label: "Desculpa, Big",
                            action: QuickReplyAction::CalmDown,
                        },
                        QuickReply {
                            label: "Abre o Terminal",
                            action: QuickReplyAction::OpenTerminal,
                        },
                    ],
                );
                None
            }
            QuickReplyAction::MockBack => {
                self.adjust_patience(-8);
                self.say(
                    BigMood::Sarcastico,
                    "Olha so, temos um comediante na estacao de trabalho! So cuidado pra nao apagar o proprio /home.",
                    Self::default_replies(),
                );
                None
            }
            QuickReplyAction::AskSys => {
                self.say(
                    BigMood::Ranzinza,
                    "Em /sys so tem arquivos chatos de configuracao... tipo bigos.conf. Definitivamente NAO tem nenhum arquivo oculto comecando com ponto. Esquece isso.",
                    vec![
                        QuickReply {
                            label: "Abre o Terminal",
                            action: QuickReplyAction::OpenTerminal,
                        },
                        QuickReply {
                            label: "Sei...",
                            action: QuickReplyAction::MockBack,
                        },
                    ],
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reacts_to_three_invalid_commands_in_a_row() {
        let mut brain = BigBrain::new();
        let initial_patience = brain.paciencia;

        for cmd in ["foo", "bar", "baz"] {
            brain.on_events(&[KernelEvent::CommandExecuted {
                command: cmd.to_string(),
                args: vec![],
                cwd: "/home/usuario".to_string(),
                success: false,
            }]);
        }

        assert!(brain.paciencia < initial_patience);
        assert!(matches!(brain.humor, BigMood::Sarcastico | BigMood::Irritado));
        assert!(brain.current_speech.contains("help"));
    }

    #[test]
    fn reacts_with_suspicion_to_elogiar_big() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::CommandExecuted {
            command: "elogiar-big".to_string(),
            args: vec![],
            cwd: "/home/usuario".to_string(),
            success: true,
        }]);

        assert_eq!(brain.humor, BigMood::Surpreso);
        assert!(brain.current_speech.contains("em troca"));
    }

    #[test]
    fn reacts_to_protected_sys_access_and_idle() {
        let mut brain = BigBrain::new();
        let p0 = brain.paciencia;

        brain.on_events(&[KernelEvent::FileAccessDenied {
            path: "/sys/.segredo".to_string(),
            reason: "locked".to_string(),
        }]);
        assert!(brain.paciencia < p0);
        assert!(matches!(brain.humor, BigMood::Ranzinza | BigMood::Irritado));

        let p1 = brain.paciencia;
        brain.on_events(&[KernelEvent::IdleTick { elapsed_secs: 30.0 }]);
        assert!(brain.paciencia < p1);
        assert_eq!(brain.humor, BigMood::Entediado);
    }

    #[test]
    fn reacts_to_shutdown_requested_and_coffee_break() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::ShutdownRequested]);
        assert_eq!(brain.humor, BigMood::Sarcastico);
        assert!(
            brain.current_speech.contains("Ja vai")
                || brain.current_speech.contains("paz")
        );

        brain.on_events(&[KernelEvent::CoffeeBreakChosen]);
        assert!(brain.current_speech.contains("cafe"));
    }

    #[test]
    fn reacts_to_cold_boot_and_restart() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::SystemBooted { is_restart: false }]);
        assert_eq!(brain.humor, BigMood::Sarcastico);
        assert!(brain.current_speech.contains("voce de novo"));

        brain.on_events(&[KernelEvent::SystemBooted { is_restart: true }]);
        assert_eq!(brain.humor, BigMood::Ranzinza);
        assert!(brain.current_speech.contains("Reiniciar"));
    }

    #[test]
    fn reacts_to_ugly_theme_and_repeated_theme_changes() {
        let mut brain = BigBrain::new();
        let p0 = brain.paciencia;
        brain.on_events(&[KernelEvent::AppearanceChanged {
            theme_name: "Hot Dog Stand".to_string(),
            is_ugly: true,
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.paciencia < p0);
        assert!(brain.current_speech.contains("olhos") || brain.current_speech.contains("cegar"));

        brain.on_events(&[KernelEvent::AppearanceChanged {
            theme_name: "IRIX Indigo".to_string(),
            is_ugly: false,
        }]);
        brain.on_events(&[KernelEvent::AppearanceChanged {
            theme_name: "Amiga Workbench".to_string(),
            is_ugly: false,
        }]);
        assert_eq!(brain.humor, BigMood::Ranzinza);
        assert!(brain.current_speech.contains("desfile de moda"));
    }

    #[test]
    fn reacts_to_email_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::EmailReceived {
            id: "x".to_string(),
            sender: "Chefe".to_string(),
            subject: "Urgente".to_string(),
        }]);
        assert!(brain.current_speech.contains("Chegou correio"));

        brain.on_events(&[KernelEvent::EmailRead {
            id: "spam_ram_97".to_string(),
            subject: "RAM".to_string(),
            folder: "Spam".to_string(),
        }]);
        assert!(brain.current_speech.contains("tela azul"));

        brain.on_events(&[KernelEvent::EmailReplied {
            id: "op_zero_01".to_string(),
            choice_id: "op_zero_sarcastico".to_string(),
            tone: "Sarcastico".to_string(),
        }]);
        assert!(brain.current_speech.contains("Gostei do tom"));
    }

    #[test]
    fn reacts_to_bbs_connected_and_bigobrowser_install() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::BbsConnected]);
        assert_eq!(brain.humor, BigMood::Ranzinza);
        assert!(brain.current_speech.contains("linha telefonica"));

        brain.on_events(&[KernelEvent::AppInstalled {
            app_id: "bigobrowser".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Sarcastico);
        assert!(brain.current_speech.contains("navegador"));
    }

    #[test]
    fn reacts_to_real_web_visit_and_blocked_external_download() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::WebPageVisited {
            url: "http://info.cern.ch".to_string(),
            is_bww: false,
        }]);
        assert_eq!(brain.humor, BigMood::Surpreso);
        assert!(brain.current_speech.contains("Bigode Wide Web"));

        brain.on_events(&[KernelEvent::ExternalDownloadBlocked {
            url: "https://example.com/app.zip".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("403-BIG"));
    }

    #[test]
    fn reacts_to_game_events() {
        let mut brain = BigBrain::new();
        brain.on_events(&[KernelEvent::GameStarted {
            game_id: "big_snake".to_string(),
        }]);
        assert!(brain.current_speech.contains("vergonha"));

        brain.on_events(&[KernelEvent::GameOver {
            game_id: "big_snake".to_string(),
            final_score: 20,
            won: false,
        }]);
        assert!(brain.current_speech.contains("mouse de bolinha"));

        brain.on_events(&[KernelEvent::GameMilestoneReached {
            game_id: "big_snake".to_string(),
            milestone_id: "fase_3_ou_300pts".to_string(),
            value: 300,
        }]);
        assert_eq!(brain.humor, BigMood::Surpreso);
        assert!(brain.current_speech.contains("sinal estranho"));
    }

    #[test]
    fn reacts_to_antivirus_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::AntivirusScanStarted {
            scan_type: "full".to_string(),
        }]);
        assert!(brain.current_speech.contains("vasculhar a bagunca"));

        brain.on_events(&[KernelEvent::ThreatDetected {
            vfs_path: "/home/usuario/downloads/utilitario_duvidoso.exe".to_string(),
            threat_id: "TROJAN.BIGODE.97".to_string(),
            threat_name: "Cavalo de Troia Bigode97".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("meu bigode"));

        brain.on_events(&[KernelEvent::ThreatResolved {
            vfs_path: "/home/usuario/downloads/utilitario_duvidoso.exe".to_string(),
            threat_id: "TROJAN.BIGODE.97".to_string(),
            action: "cured".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Surpreso);
        assert!(brain.current_speech.contains("instinto de sobrevivencia"));

        brain.on_events(&[KernelEvent::ThreatRestored {
            vfs_path: "/home/usuario/downloads/utilitario_duvidoso.exe".to_string(),
            threat_id: "TROJAN.BIGODE.97".to_string(),
        }]);
        assert!(brain.current_speech.contains("jaula"));
    }

    #[test]
    fn reacts_to_resource_monitor_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::SystemOverloaded {
            cpu_percent: 93.4,
            ram_percent: 62.0,
            cause: "leak_sys_segredo.exe".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("BigMonitor 97"));

        brain.on_events(&[KernelEvent::ProcessKillBlocked {
            pid: 28,
            process_name: "big_assistant.exe".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("unica coisa inteligente"));

        brain.on_events(&[KernelEvent::ProcessKilled {
            pid: 660,
            process_name: "leak_sys_segredo.exe".to_string(),
            was_narrative: true,
        }]);
        assert_eq!(brain.humor, BigMood::Sarcastico);
        assert!(brain.current_speech.contains("filhotes no disco"));
    }

    #[test]
    fn reacts_to_dev_challenge_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::DevChallengeOpened {
            challenge_id: "asm_01_filtro_modem".to_string(),
            tool: "BigASM".to_string(),
        }]);
        assert!(brain.current_speech.contains("Big86"));

        brain.on_events(&[KernelEvent::DevChallengeOpened {
            challenge_id: "flow_01_filtro_spam".to_string(),
            tool: "BigFlow".to_string(),
        }]);
        assert!(brain.current_speech.contains("jardim de infancia"));

        brain.on_events(&[KernelEvent::DevChallengeOpened {
            challenge_id: "basic_01_decodificador".to_string(),
            tool: "BigBASIC".to_string(),
        }]);
        assert!(brain.current_speech.contains("linha 15"));

        brain.on_events(&[KernelEvent::DevChallengeFailed {
            challenge_id: "asm_01_filtro_modem".to_string(),
            reason: "TIMEOUT DE CICLO: Loop infinito detectado no chip Big86".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("aquecedor de ambiente"));

        brain.on_events(&[KernelEvent::DevChallengeSolved {
            challenge_id: "asm_01_filtro_modem".to_string(),
            lines_used: 7,
            cycles_used: 34,
        }]);
        assert!(brain.current_speech.contains("placa-mae"));
    }

    #[test]
    fn reacts_to_magic_word_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::MagicWordTriggered {
            reason: "invasao".to_string(),
        }]);
        assert_eq!(brain.humor, BigMood::Irritado);
        assert!(brain.current_speech.contains("palavra magica"));

        brain.on_events(&[KernelEvent::MagicWordCloseBlocked { attempt: 1 }]);
        assert!(brain.current_speech.contains("educado"));

        brain.on_events(&[KernelEvent::MagicWordEasterEgg {
            kind: "busted_f12".to_string(),
        }]);
        assert!(brain.current_speech.contains("Planilha"));

        brain.on_events(&[KernelEvent::MagicWordDismissed {
            method: "magic_word".to_string(),
        }]);
        assert!(brain.current_speech.contains("por favor"));

        brain.on_events(&[KernelEvent::TutorialCompleted { skipped: true }]);
        assert!(brain.current_speech.contains("travar o kernel"));

        brain.on_events(&[KernelEvent::TutorialCompleted { skipped: false }]);
        assert!(brain.current_speech.contains("BigTour 97"));
    }

    #[test]
    fn reacts_to_finance_events() {
        let mut brain = BigBrain::new();

        brain.on_events(&[KernelEvent::FundsReceived {
            sender: "Supervisor Carlos".to_string(),
            amount: 85.0,
            memo: "Pagamento Contrato".to_string(),
            new_balance: 235.0,
        }]);
        assert!(brain.current_speech.contains("aluguel dos meus pixels"));

        brain.on_events(&[KernelEvent::FundsSent {
            target_account: "9912-0001-SYS".to_string(),
            recipient: "Conta Anonima #77".to_string(),
            amount: 50.0,
            memo: "Chave".to_string(),
            new_balance: 185.0,
        }]);
        assert!(brain.current_speech.contains("golpe dos anos 90"));

        brain.on_events(&[KernelEvent::FundsSent {
            target_account: "9912-0001-SYS".to_string(),
            recipient: "Conta Anonima #77".to_string(),
            amount: 170.0,
            memo: "Tudo".to_string(),
            new_balance: 15.0,
        }]);
        assert!(brain.current_speech.contains("quase no vermelho"));

        brain.on_events(&[KernelEvent::InsufficientFundsAttempted {
            attempted_amount: 500.0,
            current_balance: 15.0,
        }]);
        assert!(brain.current_speech.contains("Saldo insuficiente"));
    }
}
