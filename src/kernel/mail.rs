use serde::{Deserialize, Serialize};

pub const MAIL_DB_VFS_PATH: &str = "/sys/mail_db.json";
pub const DOWNLOADS_VFS_DIR: &str = "/home/usuario/downloads";

/// Pastas clássicas do cliente de e-mail BigMail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MailFolder {
    Inbox,
    Sent,
    Drafts,
    Spam,
    Trash,
}

impl MailFolder {
    pub const ALL: &'static [MailFolder] = &[
        MailFolder::Inbox,
        MailFolder::Sent,
        MailFolder::Drafts,
        MailFolder::Spam,
        MailFolder::Trash,
    ];

    pub fn label(self) -> &'static str {
        match self {
            MailFolder::Inbox => "Caixa de Entrada",
            MailFolder::Sent => "Enviados",
            MailFolder::Drafts => "Rascunhos",
            MailFolder::Spam => "Spam",
            MailFolder::Trash => "Lixeira",
        }
    }

    pub fn api_name(self) -> &'static str {
        match self {
            MailFolder::Inbox => "Inbox",
            MailFolder::Sent => "Sent",
            MailFolder::Drafts => "Drafts",
            MailFolder::Spam => "Spam",
            MailFolder::Trash => "Trash",
        }
    }

    pub fn from_name(name: &str) -> Self {
        match name.trim().to_lowercase().as_str() {
            "sent" | "enviados" => MailFolder::Sent,
            "drafts" | "rascunhos" => MailFolder::Drafts,
            "spam" => MailFolder::Spam,
            "trash" | "lixeira" => MailFolder::Trash,
            _ => MailFolder::Inbox,
        }
    }
}

/// Anexo virtual associado a um e-mail, pronto para ser extraído para o VFS.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailAttachment {
    pub filename: String,
    pub vfs_path: String,
    pub content: String,
    pub mime_hint: String,
}

/// Opção de resposta narrativa pré-definida com tom explícito (Educado, Sarcástico, Desconfiado).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyChoice {
    pub choice_id: String,
    pub tone: String,
    pub label: String,
    pub reply_body: String,
}

/// Mensagem de correio eletrônico no BigMail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailMessage {
    pub id: String,
    pub sender_name: String,
    pub sender_address: String,
    pub subject: String,
    pub timestamp: String,
    pub body: String,
    pub read: bool,
    pub starred: bool,
    pub folder: MailFolder,
    #[serde(default)]
    pub attachments: Vec<EmailAttachment>,
    #[serde(default)]
    pub reply_options: Vec<ReplyChoice>,
}

/// E-mail agendado (ex: via `bigos.schedule_email`) aguardando entrega na Caixa de Entrada.
#[derive(Debug, Clone)]
pub struct ScheduledEmail {
    pub remaining_secs: f64,
    pub message: EmailMessage,
}

/// Base completa da caixa postal serializada em `/sys/mail_db.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MailDatabase {
    pub next_seq: u64,
    pub messages: Vec<EmailMessage>,
}

impl Default for MailDatabase {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl MailDatabase {
    /// Inicializa o BigMail com 4 e-mails clássicos dos anos 90 e pistas narrativas.
    pub fn default_seeded() -> Self {
        let messages = vec![
            EmailMessage {
                id: "rh_boas_vindas".to_string(),
                sender_name: "Depto. de RH - Bigode Corp.".to_string(),
                sender_address: "rh@bigodecorp.intranet".to_string(),
                subject: "Bem-vindo ao Setor 7G (Leia antes do cafe)".to_string(),
                timestamp: "14/10/1997 08:15".to_string(),
                body: "Prezado(a) Operador(a),\n\n\
                       Seja bem-vindo(a) a sua nova estacao de trabalho BigOS!\n\
                       Lembramos que a politica interna proibe:\n\
                       1) Instalar protetores de tela com torradeiras voadoras;\n\
                       2) Contestar o humor do assistente nativo 'Big';\n\
                       3) Fucar no diretorio /sys sem formulario preenchido em 3 vias.\n\n\
                       Em anexo segue o resumo oficial de conduta.\n\n\
                       Atenciosamente,\n\
                       Gerencia de Recursos Humanos e Disquetes"
                    .to_string(),
                read: false,
                starred: false,
                folder: MailFolder::Inbox,
                attachments: vec![EmailAttachment {
                    filename: "politica_setor7g.txt".to_string(),
                    vfs_path: format!("{DOWNLOADS_VFS_DIR}/politica_setor7g.txt"),
                    content: "=== BIGODE CORP. - POLITICA DO SETOR 7G (1997) ===\n\n\
                              Art. 1: Todo cafe deve ser mantido a 50cm do teclado.\n\
                              Art. 2: O assistente Big tem prioridade sobre a CPU.\n\
                              Art. 3: Qualquer anomalia em /sys deve ser ignorada.\n"
                        .to_string(),
                    mime_hint: "text/plain".to_string(),
                }],
                reply_options: vec![
                    ReplyChoice {
                        choice_id: "rh_educado".to_string(),
                        tone: "Educado".to_string(),
                        label: "Agradecer e confirmar leitura".to_string(),
                        reply_body: "Muito obrigado pelas boas-vindas! Li todas as diretrizes do Setor 7G com atencao.".to_string(),
                    },
                    ReplyChoice {
                        choice_id: "rh_sarcastico".to_string(),
                        tone: "Sarcastico".to_string(),
                        label: "Perguntar se o formulario em 3 vias vem com cafe".to_string(),
                        reply_body: "Li tudo, mas o memorando esqueceu o mais importante: qual formulario em 3 vias preciso preencher para conseguir um cafe?".to_string(),
                    },
                ],
            },
            EmailMessage {
                id: "spam_ram_97".to_string(),
                sender_name: "SUPER PROMOCAO 97".to_string(),
                sender_address: "oferta@disquete-ouro.net".to_string(),
                subject: "!!! AUMENTE SUA RAM PARA 128MB VIA TELEFONE !!!".to_string(),
                timestamp: "14/10/1997 09:03".to_string(),
                body: "PARABENS VOCE FOI O VISITANTE #1.000.000 DA INTRANET!!!\n\n\
                       Cansado de esperar 4 minutos para abrir uma planilha?\n\
                       Basta baixar nosso INCRIVEL script em anexo e digitar\n\
                       o numero do seu cartao no Terminal!\n\n\
                       * 100% GARANTIDO POR ENGENHEIROS DA ATLANTIDA\n\
                       * COMPATIVEL COM 386, 486 E TORRADEIRAS\n\n\
                       Nao envie este e-mail para o Spam ou voce tera 7 anos\n\
                       de tela azul!!"
                    .to_string(),
                read: false,
                starred: false,
                folder: MailFolder::Spam,
                attachments: vec![EmailAttachment {
                    filename: "turbo_ram_97.sh".to_string(),
                    vfs_path: format!("{DOWNLOADS_VFS_DIR}/turbo_ram_97.sh"),
                    content: "#!/bigos/sh\n\
                              # Script 'milagroso' de 1997\n\
                              echo 'Baixando 128MB de RAM via modem 33.6k...'\n\
                              echo 'ERRO: Voce realmente acreditou nisso?'\n"
                        .to_string(),
                    mime_hint: "application/x-bigos-script".to_string(),
                }],
                reply_options: vec![],
            },
            EmailMessage {
                id: "op_zero_01".to_string(),
                sender_name: "Operador Zero".to_string(),
                sender_address: "op.zero@bigodecorp.intranet".to_string(),
                subject: "NAO confie no Big — leia o anexo antes que ele veja".to_string(),
                timestamp: "14/10/1997 09:42".to_string(),
                body: "Escute com atencao.\n\n\
                       Nao tenho muito tempo antes do proxy da intranet cortar\n\
                       esta conta. O assistente 'Big' nao e apenas um mascote\n\
                       ranzinza — ele monitora o barramento de eventos do kernel.\n\n\
                       Salvei uma anotacao rapida em anexo. Extraia para o VFS\n\
                       e me responda se estiver disposto a investigar /sys.\n\n\
                       -- Op. Zero"
                    .to_string(),
                read: false,
                starred: true,
                folder: MailFolder::Inbox,
                attachments: vec![EmailAttachment {
                    filename: "pista_canal09.txt".to_string(),
                    vfs_path: format!("{DOWNLOADS_VFS_DIR}/pista_canal09.txt"),
                    content: "=== ANOTACAO DO OPERADOR ZERO ===\n\n\
                              1. Abra o Terminal (bigsh).\n\
                              2. Liste arquivos ocultos com: ls -a /sys\n\
                              3. Leia /sys/bigos.conf para encontrar o 'build_codename'.\n\
                              4. Responda meu e-mail no BigMail para receber a proxima parte.\n"
                        .to_string(),
                    mime_hint: "text/plain".to_string(),
                }],
                reply_options: vec![
                    ReplyChoice {
                        choice_id: "op_zero_educado".to_string(),
                        tone: "Educado".to_string(),
                        label: "Aceitar ajudar na investigacao".to_string(),
                        reply_body: "Recebi sua mensagem. Pode mandar mais detalhes, vou verificar /sys com cuidado.".to_string(),
                    },
                    ReplyChoice {
                        choice_id: "op_zero_sarcastico".to_string(),
                        tone: "Sarcastico".to_string(),
                        label: "Zombar do drama de espionagem de 1997".to_string(),
                        reply_body: "Belo roteiro de filme B dos anos 90. Manda logo essa pista antes que o Big perceba.".to_string(),
                    },
                    ReplyChoice {
                        choice_id: "op_zero_desconfiado".to_string(),
                        tone: "Desconfiado".to_string(),
                        label: "Questionar quem e Operador Zero".to_string(),
                        reply_body: "Como posso saber que voce nao e um teste do RH ou o proprio Big disfarcado? Prove o que diz.".to_string(),
                    },
                ],
            },
            EmailMessage {
                id: "supervisor_job_01".to_string(),
                sender_name: "Supervisor Carlos (TI)".to_string(),
                sender_address: crate::kernel::work_orders::DEMO_SUPERVISOR_EMAIL.to_string(),
                subject: "[DEMANDA] Revisar /docs/relatorio_pendente.txt ainda hoje".to_string(),
                timestamp: "14/10/1997 09:50".to_string(),
                body: "Ola,\n\n\
                       Preciso de uma mao rapida antes das 18h.\n\
                       Deixei o rascunho em /docs/relatorio_pendente.txt no seu VFS.\n\n\
                       Por favor:\n\
                       1. Abra /docs/relatorio_pendente.txt (Bloco de Notas ou Terminal).\n\
                       2. Preencha seu parecer tecnico e assine no final.\n\
                       3. Salve e responda este e-mail com o arquivo anexado.\n\n\
                       Voce pode acompanhar esta e outras tarefas no Quadro de Demandas.\n\n\
                       Obrigado,\n\
                       Carlos - Supervisao de TI"
                    .to_string(),
                read: false,
                starred: false,
                folder: MailFolder::Inbox,
                attachments: vec![],
                reply_options: vec![
                    ReplyChoice {
                        choice_id: "sup_job01_formal".to_string(),
                        tone: "Profissional".to_string(),
                        label: "Enviar relatorio revisado conforme solicitado".to_string(),
                        reply_body: "Ola Carlos,\n\nSegue em anexo o arquivo relatorio_pendente.txt revisado e assinado.\n\nAtenciosamente,\nUsuario".to_string(),
                    },
                    ReplyChoice {
                        choice_id: "sup_job01_rapido".to_string(),
                        tone: "Direto".to_string(),
                        label: "Responder de forma curta com o anexo".to_string(),
                        reply_body: "Feito, Carlos. Relatorio editado e anexado aqui. Qualquer coisa chama.".to_string(),
                    },
                ],
            },
            EmailMessage {
                id: "big_aviso_01".to_string(),
                sender_name: "Big (Assistente Nativo)".to_string(),
                sender_address: "big@localhost.bigos".to_string(),
                subject: "Pare de ler e-mails e va trabalhar".to_string(),
                timestamp: "14/10/1997 09:45".to_string(),
                body: "Ola,\n\n\
                       So passando para avisar que eu consigo ver quando voce\n\
                       abre o BigMail em horario de expediente.\n\
                       Ah, e ignore qualquer e-mail dramatico de 'Operador Zero'.\n\
                       E claramente spam de estagiario com tempo livre demais.\n\n\
                       Sem mais,\n\
                       Big"
                    .to_string(),
                read: true,
                starred: false,
                folder: MailFolder::Inbox,
                attachments: vec![],
                reply_options: vec![
                    ReplyChoice {
                        choice_id: "big_educado".to_string(),
                        tone: "Educado".to_string(),
                        label: "Dizer que ja vai voltar ao trabalho".to_string(),
                        reply_body: "Calma, Big, so estou checando os avisos do RH.".to_string(),
                    },
                    ReplyChoice {
                        choice_id: "big_sarcastico".to_string(),
                        tone: "Sarcastico".to_string(),
                        label: "Mandar o Big cuidar da propria RAM".to_string(),
                        reply_body: "Para de bisbilhotar minha caixa de entrada e vai desfragmentar seu bigode, Big!".to_string(),
                    },
                ],
            },
        ];

        Self {
            next_seq: 10,
            messages,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    pub fn unread_in_folder(&self, folder: MailFolder) -> usize {
        self.messages
            .iter()
            .filter(|m| m.folder == folder && !m.read)
            .count()
    }

    pub fn total_unread_inbox(&self) -> usize {
        self.unread_in_folder(MailFolder::Inbox)
    }

    pub fn push_incoming(&mut self, mut msg: EmailMessage) -> String {
        if msg.id.trim().is_empty() {
            msg.id = format!("msg_{}", self.next_seq);
            self.next_seq += 1;
        }
        let id = msg.id.clone();
        // Insere no topo para aparecer primeiro na caixa de entrada
        self.messages.insert(0, msg);
        id
    }

    #[allow(dead_code)]
    pub fn push_sent(&mut self, to_address: &str, subject: &str, body: &str) -> String {
        self.push_sent_with_attachments(to_address, subject, body, vec![])
    }

    pub fn push_sent_with_attachments(
        &mut self,
        to_address: &str,
        subject: &str,
        body: &str,
        attachments: Vec<EmailAttachment>,
    ) -> String {
        let id = format!("sent_{}", self.next_seq);
        self.next_seq += 1;
        self.messages.insert(
            0,
            EmailMessage {
                id: id.clone(),
                sender_name: format!("Para: {to_address}"),
                sender_address: to_address.to_string(),
                subject: subject.to_string(),
                timestamp: "14/10/1997 10:02".to_string(),
                body: body.to_string(),
                read: true,
                starred: false,
                folder: MailFolder::Sent,
                attachments,
                reply_options: vec![],
            },
        );
        id
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mail_database_seeds_and_roundtrips_json() {
        let mut db = MailDatabase::default_seeded();
        assert_eq!(db.messages.len(), 5);
        assert_eq!(db.total_unread_inbox(), 3);
        assert_eq!(db.unread_in_folder(MailFolder::Spam), 1);

        db.push_sent("rh@bigodecorp.intranet", "Re: Teste", "Ola!");
        let json = db.to_json().unwrap();
        let restored = MailDatabase::from_json(&json).unwrap();
        assert_eq!(db, restored);
        assert_eq!(restored.messages.len(), 6);
    }
}
