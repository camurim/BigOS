use std::collections::HashMap;

use crate::kernel::apps_registry::{BbsCategory, DownloadableItem};
use crate::kernel::mail::DOWNLOADS_VFS_DIR;

/// Blocos estruturados renderizados nativamente no BigoBrowser 1.0 para páginas `bww://`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BwwBlock {
    Heading(String),
    Subheading(String),
    Paragraph(String),
    AsciiBanner(String),
    Link {
        label: String,
        url: String,
    },
    DownloadButton {
        item: DownloadableItem,
    },
    PasswordForm {
        prompt: String,
        expected_password: String,
        success_message: String,
        unlocked_url: Option<String>,
    },
    Divider,
    VisitorCounter(u32),
}

/// Página da Bigode Wide Web (`bww://...`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BwwPage {
    pub url: String,
    pub title: String,
    pub blocks: Vec<BwwBlock>,
}

/// Registro de páginas da `bww` gerenciado pelo `BigKernel` (extensível via Lua).
#[derive(Debug, Clone)]
pub struct BwwRegistry {
    pages: HashMap<String, BwwPage>,
    visit_counts: HashMap<String, u32>,
}

impl Default for BwwRegistry {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl BwwRegistry {
    pub fn normalize_bww_url(raw: &str) -> String {
        let trimmed = raw.trim().to_lowercase();
        let stripped = trimmed.trim_end_matches('/');
        if stripped.starts_with("bww://") {
            stripped.to_string()
        } else if stripped.ends_with(".bww") || stripped.contains(".bww/") {
            format!("bww://{stripped}")
        } else {
            stripped.to_string()
        }
    }

    pub fn is_bww_url(raw: &str) -> bool {
        let lower = raw.trim().to_lowercase();
        lower.starts_with("bww://") || lower.ends_with(".bww") || lower.contains(".bww/")
    }

    pub fn default_seeded() -> Self {
        let mut reg = Self {
            pages: HashMap::new(),
            visit_counts: HashMap::new(),
        };
        reg.visit_counts.insert("bww://portal.bww".to_string(), 41);

        // 1. bww://portal.bww — Página inicial estilo Yahoo!/Cadê dos anos 90
        reg.register_page(BwwPage {
            url: "bww://portal.bww".to_string(),
            title: "Portal Bigode Wide Web (bww)".to_string(),
            blocks: vec![
                BwwBlock::AsciiBanner(
                    "╔══════════════════════════════════════════════════════════╗\n\
                     ║   * * *  PORTAL BIGODE WIDE WEB (bww://) — 1997  * * *   ║\n\
                     ║       O maior diretorio da intranet em 14.4 kbps!        ║\n\
                     ╚══════════════════════════════════════════════════════════╝"
                        .to_string(),
                ),
                BwwBlock::Heading("Diretorio Principal da bww".to_string()),
                BwwBlock::Link {
                    label: "[FORUM]   Forum Underground BigOS (bww://forum.bww)".to_string(),
                    url: "bww://forum.bww".to_string(),
                },
                BwwBlock::Link {
                    label: "[FILES]   Repositorio Underground de Arquivos (bww://arquivos.bww)"
                        .to_string(),
                    url: "bww://arquivos.bww".to_string(),
                },
                BwwBlock::Link {
                    label: "[JOGOS]   Clube Shareware 97 — Jogos Gratis! (bww://jogos.bww)"
                        .to_string(),
                    url: "bww://jogos.bww".to_string(),
                },
                BwwBlock::Link {
                    label: "[CORP]    Intranet Restrita Bigode Corp. (bww://corp.bww/intranet)"
                        .to_string(),
                    url: "bww://corp.bww/intranet".to_string(),
                },
                BwwBlock::Divider,
                BwwBlock::Subheading("Ultimas Noticias do Setor 7G".to_string()),
                BwwBlock::Paragraph(
                    "• 14/10/1997: BigoBrowser 1.0 atinge a marca historica de 1 instalacao!\n\
                     • 13/10/1997: Departamento de TI nega rumores sobre arquivos ocultos em /sys.\n\
                     • 12/10/1997: Assistente 'Big' solicita aumento de memoria RAM para reclamar em estereo."
                        .to_string(),
                ),
                BwwBlock::Divider,
                BwwBlock::VisitorCounter(42),
            ],
        });

        // 2. bww://forum.bww
        reg.register_page(BwwPage {
            url: "bww://forum.bww".to_string(),
            title: "Forum Underground — bww://forum.bww".to_string(),
            blocks: vec![
                BwwBlock::Heading("Forum Underground BigOS — Topicos Recentes".to_string()),
                BwwBlock::Subheading(
                    "[Topico #404] Alguem conseguiu entrar na Intranet?".to_string(),
                ),
                BwwBlock::Paragraph(
                    "Autor: HackerDeDisquete97\n\
                     Tentei entrar em bww://corp.bww/intranet mas pede senha! Ouvi dizer que o\n\
                     codinome de build em /sys/bigos.conf funciona em quase tudo na Bigode Corp."
                        .to_string(),
                ),
                BwwBlock::Divider,
                BwwBlock::Subheading(
                    "[Topico #405] Arquivos vazados em bww://arquivos.bww".to_string(),
                ),
                BwwBlock::Paragraph(
                    "Autor: Operador_Zero\n\
                     Subi o manual_secreto.txt e a chave_acesso.key no repositorio underground.\n\
                     Baixem pelo BigoBrowser antes que o Big bloqueie o servidor!"
                        .to_string(),
                ),
                BwwBlock::Divider,
                BwwBlock::Link {
                    label: "-> Ir para Repositorio de Arquivos (bww://arquivos.bww)".to_string(),
                    url: "bww://arquivos.bww".to_string(),
                },
                BwwBlock::Link {
                    label: "<- Voltar ao Portal (bww://portal.bww)".to_string(),
                    url: "bww://portal.bww".to_string(),
                },
            ],
        });

        // 3. bww://arquivos.bww
        reg.register_page(BwwPage {
            url: "bww://arquivos.bww".to_string(),
            title: "Repositorio Underground — bww://arquivos.bww".to_string(),
            blocks: vec![
                BwwBlock::Heading("Repositorio Underground da bww".to_string()),
                BwwBlock::Paragraph(
                    "Arquivos hospedados em servidor clandestino no porao do Setor 7G.\n\
                     Todos os downloads sao gravados em /home/usuario/downloads/ no VFS."
                        .to_string(),
                ),
                BwwBlock::Divider,
                BwwBlock::DownloadButton {
                    item: DownloadableItem {
                        id: "bww_manual_secreto".to_string(),
                        category: BbsCategory::ConfidentialDocs,
                        filename: "manual_secreto.txt".to_string(),
                        size_kb: 28,
                        description:
                            "Manual nao oficial de manutencao do BigKernel e senhas padrao."
                                .to_string(),
                        target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/manual_secreto.txt"),
                        payload_content: "=== MANUAL SECRETO DO BIGKERNEL (USO INTERNO) ===\n\n\
                                          1. A senha padrao da Intranet (bww://corp.bww/intranet) e\n\
                                             o mesmo codinome de build encontrado em /sys/bigos.conf:\n\
                                             'bigos95'\n\
                                          2. Nunca mencione o tema 'Hot Dog Stand' perto do Big.\n"
                            .to_string(),
                        unlocks_app: None,
                    },
                },
                BwwBlock::DownloadButton {
                    item: DownloadableItem {
                        id: "bww_chave_acesso".to_string(),
                        category: BbsCategory::ConfidentialDocs,
                        filename: "chave_acesso.key".to_string(),
                        size_kb: 4,
                        description: "Chave criptografica de 1997 (Canal 09 / Intranet)."
                            .to_string(),
                        target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/chave_acesso.key"),
                        payload_content: "-----BEGIN BIGOS KEY 1997-----\n\
                                          KEY_ID=CANAL09-INTRANET\n\
                                          PASS_HINT=bigos95\n\
                                          -----END BIGOS KEY 1997-----\n"
                            .to_string(),
                        unlocks_app: None,
                    },
                },
                BwwBlock::Divider,
                BwwBlock::Link {
                    label: "-> Testar acesso na Intranet (bww://corp.bww/intranet)".to_string(),
                    url: "bww://corp.bww/intranet".to_string(),
                },
                BwwBlock::Link {
                    label: "<- Voltar ao Portal (bww://portal.bww)".to_string(),
                    url: "bww://portal.bww".to_string(),
                },
            ],
        });

        // 4. bww://jogos.bww — Clube Shareware 97 (download do BigSnake 97)
        reg.register_page(BwwPage {
            url: "bww://jogos.bww".to_string(),
            title: "Clube Shareware 97 — bww://jogos.bww".to_string(),
            blocks: vec![
                BwwBlock::AsciiBanner(
                    "╔══════════════════════════════════════════════════════════╗\n\
                     ║       CLUBE SHAREWARE 97 — JOGOS PARA BigOS 0.1.0        ║\n\
                     ╚══════════════════════════════════════════════════════════╝"
                        .to_string(),
                ),
                BwwBlock::Heading("Destaque da Semana: BigSnake 97".to_string()),
                BwwBlock::Paragraph(
                    "O classico jogo da cobrinha em fosforo CRT verde ou azul IRIX!\n\
                     Rumores dizem que chegar a 300 pontos ou a Fase 3 revela um codigo\n\
                     secreto escondido no microkernel da Bigode Corp."
                        .to_string(),
                ),
                BwwBlock::DownloadButton {
                    item: DownloadableItem {
                        id: "big_snake_installer".to_string(),
                        category: BbsCategory::GamesAndLeisure,
                        filename: "big_snake.exe".to_string(),
                        size_kb: 210,
                        description:
                            "BigSnake 97 — Cobrinha retrô com fases, obstaculos e glitch secreto!"
                                .to_string(),
                        target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/big_snake.exe"),
                        payload_content: "#!/bigos/installer\n\
                                          APP_ID=big_snake\n\
                                          VERSION=1.97\n\
                                          TITLE=BigSnake 97\n"
                            .to_string(),
                        unlocks_app: Some("big_snake".to_string()),
                    },
                },
                BwwBlock::Divider,
                BwwBlock::Heading("BigArcade (.bgame em Lua): Firewall Breaker 97".to_string()),
                BwwBlock::Paragraph(
                    "Clone retrô de Breakout/Arkanoid rodando direto no BigArcade Runtime!\n\
                     Quebre todos os blocos do Firewall na Fase 2 para extrair um dump confidencial."
                        .to_string(),
                ),
                BwwBlock::DownloadButton {
                    item: DownloadableItem {
                        id: "bgame_firewall_breaker".to_string(),
                        category: BbsCategory::GamesAndLeisure,
                        filename: "firewall_breaker.bgame".to_string(),
                        size_kb: 32,
                        description:
                            "Firewall Breaker 97 (.bgame) — Arkanoid em Lua; quebre a Fase 2!"
                                .to_string(),
                        target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/firewall_breaker.bgame"),
                        payload_content: crate::apps::arcade_runtime::FIREWALL_BREAKER_LUA
                            .to_string(),
                        unlocks_app: None,
                    },
                },
                BwwBlock::Divider,
                BwwBlock::Paragraph(
                    "Procurando o Campo Minado do Bigode (big_mines.exe)?\n\
                     Ele esta disponivel na BBBS em [F] -> Jogos & Lazer!"
                        .to_string(),
                ),
                BwwBlock::Link {
                    label: "<- Voltar ao Portal (bww://portal.bww)".to_string(),
                    url: "bww://portal.bww".to_string(),
                },
            ],
        });

        // 5. bww://corp.bww/intranet
        reg.register_page(BwwPage {
            url: "bww://corp.bww/intranet".to_string(),
            title: "Intranet Restrita — Bigode Corp.".to_string(),
            blocks: vec![
                BwwBlock::AsciiBanner(
                    "╔══════════════════════════════════════════════════════════╗\n\
                     ║       BIGODE CORP. — AREA RESTRITA DA INTRANET           ║\n\
                     ╚══════════════════════════════════════════════════════════╝"
                        .to_string(),
                ),
                BwwBlock::Paragraph(
                    "Acesso restrito a engenheiros credenciados do Projeto BIG.\n\
                     Insira a senha de acesso (dica: veja /sys/bigos.conf, bww://arquivos.bww ou BigSnake 97):"
                        .to_string(),
                ),
                BwwBlock::PasswordForm {
                    prompt: "Senha da Intranet:".to_string(),
                    expected_password: "bigos95".to_string(),
                    success_message:
                        "ACESSO CONCEDIDO! Redirecionando para bww://corp.bww/confidencial..."
                            .to_string(),
                    unlocked_url: Some("bww://corp.bww/confidencial".to_string()),
                },
                BwwBlock::Divider,
                BwwBlock::Link {
                    label: "<- Voltar ao Portal (bww://portal.bww)".to_string(),
                    url: "bww://portal.bww".to_string(),
                },
            ],
        });

        // 6. bww://corp.bww/confidencial
        reg.register_page(BwwPage {
            url: "bww://corp.bww/confidencial".to_string(),
            title: "Diretoria Confidencial — Projeto BIG".to_string(),
            blocks: vec![
                BwwBlock::Heading("MEMORANDO DA DIRETORIA — PROJETO BIG (1997)".to_string()),
                BwwBlock::Paragraph(
                    "Autenticacao confirmada!\n\n\
                     Registro #042: O prototipo 'Big' demonstrou autonomia acima do previsto.\n\
                     Ele passou a monitorar o EventBus, interceptar downloads da BBBS e\n\
                     criticar a paleta de cores escolhida pelos funcionarios.\n\n\
                     Recomendacao oficial: manter o Big ocupado respondendo e-mails e nunca\n\
                     dar acesso de escrita ao disco real do usuario."
                        .to_string(),
                ),
                BwwBlock::DownloadButton {
                    item: DownloadableItem {
                        id: "bww_relatorio_diretoria".to_string(),
                        category: BbsCategory::ConfidentialDocs,
                        filename: "relatorio_diretoria_big.txt".to_string(),
                        size_kb: 14,
                        description:
                            "Copia oficial do memorando da diretoria sobre o Projeto BIG."
                                .to_string(),
                        target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/relatorio_diretoria_big.txt"),
                        payload_content: "=== MEMORANDO CONFIDENCIAL — BIGODE CORP. ===\n\n\
                                          Voce acessou a area restrita da Intranet via BigoBrowser 1.0!\n\
                                          O Projeto BIG agora sabe que voce chegou ate aqui.\n"
                            .to_string(),
                        unlocks_app: None,
                    },
                },
                BwwBlock::Divider,
                BwwBlock::Link {
                    label: "<- Voltar ao Portal (bww://portal.bww)".to_string(),
                    url: "bww://portal.bww".to_string(),
                },
            ],
        });

        reg
    }

    pub fn register_page(&mut self, mut page: BwwPage) {
        page.url = Self::normalize_bww_url(&page.url);
        self.pages.insert(page.url.clone(), page);
    }

    pub fn get_page(&self, raw_url: &str) -> Option<&BwwPage> {
        let key = Self::normalize_bww_url(raw_url);
        self.pages.get(&key)
    }

    pub fn record_visit(&mut self, raw_url: &str) -> u32 {
        let key = Self::normalize_bww_url(raw_url);
        let entry = self.visit_counts.entry(key).or_insert(0);
        *entry += 1;
        *entry
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bww_registry_contains_initial_pages_and_supports_dynamic_registration() {
        let mut reg = BwwRegistry::default_seeded();
        assert!(reg.get_page("bww://portal.bww").is_some());
        assert!(reg.get_page("bww://arquivos.bww").is_some());
        assert!(reg.get_page("bww://jogos.bww").is_some());
        assert!(reg.get_page("bww://corp.bww/intranet").is_some());

        let count = reg.record_visit("bww://portal.bww");
        assert_eq!(count, 42);

        reg.register_page(BwwPage {
            url: "bww://lua.bww".to_string(),
            title: "Pagina Lua".to_string(),
            blocks: vec![BwwBlock::Paragraph("Criada por script!".to_string())],
        });
        assert!(reg.get_page("bww://lua.bww").is_some());
    }
}
