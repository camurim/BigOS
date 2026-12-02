use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::kernel::mail::DOWNLOADS_VFS_DIR;

pub const INSTALLED_APPS_VFS_PATH: &str = "/sys/installed_apps.json";
pub const GAMES_SAVE_VFS_PATH: &str = "/sys/games_save.json";

/// Categorias da Área de Arquivos (Filebase) da BBBS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BbsCategory {
    Utilities,
    InternetAndNetwork,
    GamesAndLeisure,
    ConfidentialDocs,
}

impl BbsCategory {
    pub const ALL: &'static [BbsCategory] = &[
        BbsCategory::Utilities,
        BbsCategory::InternetAndNetwork,
        BbsCategory::GamesAndLeisure,
        BbsCategory::ConfidentialDocs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BbsCategory::Utilities => "Utilitarios",
            BbsCategory::InternetAndNetwork => "Internet & Rede",
            BbsCategory::GamesAndLeisure => "Jogos & Lazer",
            BbsCategory::ConfidentialDocs => "Documentos Confidenciais",
        }
    }

    pub fn from_name(name: &str) -> Self {
        let lower = name.trim().to_lowercase();
        if lower.contains("internet") || lower.contains("rede") || lower.contains("net") {
            BbsCategory::InternetAndNetwork
        } else if lower.contains("jogo") || lower.contains("game") || lower.contains("lazer") {
            BbsCategory::GamesAndLeisure
        } else if lower.contains("confid") || lower.contains("secret") || lower.contains("doc") {
            BbsCategory::ConfidentialDocs
        } else {
            BbsCategory::Utilities
        }
    }
}

/// Progresso persistido de um jogo nativo no BigOS.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GameProgress {
    pub high_score: u32,
    pub best_level: u32,
    pub games_played: u32,
    pub wins: u32,
    pub milestones: BTreeSet<String>,
}

/// Base de recordes e conquistas dos jogos persistida em `/sys/games_save.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct GamesSaveData {
    pub games: BTreeMap<String, GameProgress>,
}

impl GamesSaveData {
    pub fn high_score(&self, game_id: &str) -> u32 {
        self.games.get(game_id).map(|g| g.high_score).unwrap_or(0)
    }

    pub fn is_milestone_done(&self, game_id: &str, milestone_id: &str) -> bool {
        self.games
            .get(game_id)
            .map(|g| g.milestones.contains(milestone_id))
            .unwrap_or(false)
    }

    pub fn record_score(&mut self, game_id: &str, score: u32, level: u32) {
        let entry = self.games.entry(game_id.to_string()).or_default();
        if score > entry.high_score {
            entry.high_score = score;
        }
        if level > entry.best_level {
            entry.best_level = level;
        }
    }

    /// Registra um marco narrativo; retorna `true` se for inédito.
    pub fn record_milestone(&mut self, game_id: &str, milestone_id: &str) -> bool {
        let entry = self.games.entry(game_id.to_string()).or_default();
        entry.milestones.insert(milestone_id.to_string())
    }

    pub fn record_game_over(&mut self, game_id: &str, final_score: u32, won: bool) {
        let entry = self.games.entry(game_id.to_string()).or_default();
        entry.games_played += 1;
        if won {
            entry.wins += 1;
        }
        if final_score > entry.high_score {
            entry.high_score = final_score;
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }
}

/// Item baixável na BBBS (e futuramente na Bigode Wide Web).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadableItem {
    pub id: String,
    pub category: BbsCategory,
    pub filename: String,
    pub size_kb: u32,
    pub description: String,
    pub target_vfs_path: String,
    pub payload_content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unlocks_app: Option<String>,
}

/// Registro persistente de aplicativos instalados no BigOS (`/sys/installed_apps.json`).
/// Aplicativos como `bigobrowser` começam não instalados até serem baixados e instalados via BBBS,
/// enquanto ferramentas base como `bigdev` já vêm pré-instaladas.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledAppsRegistry {
    pub installed: BTreeSet<String>,
}

impl Default for InstalledAppsRegistry {
    fn default() -> Self {
        let mut installed = BTreeSet::new();
        installed.insert("bigdev".to_string());
        installed.insert("bigdev_flow".to_string());
        installed.insert("bigdev_rad".to_string());
        installed.insert("bigdev_asm".to_string());
        Self { installed }
    }
}

impl InstalledAppsRegistry {
    pub fn is_installed(&self, app_id: &str) -> bool {
        self.installed.contains(app_id)
    }

    /// Marca um aplicativo como instalado; retorna `true` se foi uma nova instalação.
    pub fn install(&mut self, app_id: impl Into<String>) -> bool {
        self.installed.insert(app_id.into())
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }
}

/// Repositório fictício de arquivos disponíveis na BBBS.
#[derive(Debug, Clone)]
pub struct BbsRepository {
    pub files: Vec<DownloadableItem>,
}

impl Default for BbsRepository {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl BbsRepository {
    pub fn default_seeded() -> Self {
        Self {
            files: vec![
                DownloadableItem {
                    id: "bigobrowser_1_0".to_string(),
                    category: BbsCategory::InternetAndNetwork,
                    filename: "bigobrowser_1.0.exe".to_string(),
                    size_kb: 340,
                    description: "BigoBrowser v1.0 — Navegue na revolucionaria bww (Bigode Wide Web)!"
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/bigobrowser_1.0.exe"),
                    payload_content: "#!/bigos/installer\n\
                                      APP_ID=bigobrowser\n\
                                      VERSION=1.0\n\
                                      TITLE=BigoBrowser 1.0 (Bigode Wide Web)\n\
                                      STATUS=Instalador verificado pelo SysOp Bigode.\n"
                        .to_string(),
                    unlocks_app: Some("bigobrowser".to_string()),
                },
                DownloadableItem {
                    id: "guia_bww".to_string(),
                    category: BbsCategory::InternetAndNetwork,
                    filename: "guia_bww_1997.txt".to_string(),
                    size_kb: 18,
                    description: "Manual do iniciante na Bigode Wide Web (enderecos bww://)."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/guia_bww_1997.txt"),
                    payload_content: "=== GUIA DA BIGODE WIDE WEB (1997) ===\n\n\
                                      Para acessar paginas bww://, instale o BigoBrowser v1.0\n\
                                      disponivel na categoria 'Internet & Rede' da BBBS.\n\n\
                                      Enderecos recomendados:\n\
                                      - bww://inicio.bigos\n\
                                      - bww://noticias.bigodecorp\n"
                        .to_string(),
                    unlocks_app: None,
                },
                DownloadableItem {
                    id: "av_vacinas_v105".to_string(),
                    category: BbsCategory::Utilities,
                    filename: "vacinas_v105.def".to_string(),
                    size_kb: 42,
                    description: "Pacote oficial de vacinas v1.05 para o BigDefender 97!"
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/vacinas_v105.def"),
                    payload_content: "# BigDefender 97 - Pacote Oficial de Vacinas\n\
                                      VERSION=Definicoes de Virus: 15/10/1997 (v1.05)\n\
                                      DEF|ROOTKIT.CANAL09.Z|Rootkit Canal 09|Critica|SIG::ROOTKIT_C09|true|Oculta logs de rede do kernel.\n\
                                      DEF|ADWARE.DISQUETE.97|Adware Disquete de Ouro|Baixa|AUMENTE SUA RAM PARA 128MB|true|Propaganda enganosa de 1997.\n"
                        .to_string(),
                    unlocks_app: None,
                },
                DownloadableItem {
                    id: "patch_seguranca".to_string(),
                    category: BbsCategory::Utilities,
                    filename: "patch_seguranca.bin".to_string(),
                    size_kb: 64,
                    description: "Patch cumulativo de seguranca v1.97 (nao silencia o Big)."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/patch_seguranca.bin"),
                    payload_content: "BIGOS_PATCH_V197\n\
                                      CHECKSUM=0xB160DE97\n\
                                      NOTES=Corrige vazamento de sarcasmo em 4%.\n"
                        .to_string(),
                    unlocks_app: None,
                },
                DownloadableItem {
                    id: "ascii_pack".to_string(),
                    category: BbsCategory::Utilities,
                    filename: "ascii_sysop_pack.txt".to_string(),
                    size_kb: 24,
                    description: "Colecao de banners ANSI/ASCII feitos pelo SysOp Bigode."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/ascii_sysop_pack.txt"),
                    payload_content: "   ____  ____  ____  ____ \n\
                                      | __ )| __ )| __ )/ ___|\n\
                                      |  _ \\|  _ \\|  _ \\\\___ \\\n\
                                      | |_) | |_) | |_) |___) |\n\
                                      |____/|____/|____/|____/ \n\
                                      Bigode Bulletin Board System — 14400 bps!\n"
                        .to_string(),
                    unlocks_app: None,
                },
                DownloadableItem {
                    id: "bigbasic_sdk".to_string(),
                    category: BbsCategory::Utilities,
                    filename: "bigbasic_97_setup.exe".to_string(),
                    size_kb: 240,
                    description: "Modulo BigBASIC 97 para o BigDev Studio (BASIC com numeros de linha)."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/bigbasic_97_setup.exe"),
                    payload_content: "#!/bigos/installer\n\
                                      APP_ID=bigdev_basic\n\
                                      VERSION=1.0\n\
                                      TITLE=BigBASIC 97 SDK\n"
                        .to_string(),
                    unlocks_app: Some("bigdev_basic".to_string()),
                },
                DownloadableItem {
                    id: "big_mines_installer".to_string(),
                    category: BbsCategory::GamesAndLeisure,
                    filename: "big_mines.exe".to_string(),
                    size_kb: 180,
                    description: "Campo Minado do Bigode — Classico 9x9 com segredos ocultos."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/big_mines.exe"),
                    payload_content: "#!/bigos/installer\n\
                                      APP_ID=big_mines\n\
                                      VERSION=1.0\n\
                                      TITLE=Campo Minado do Bigode\n"
                        .to_string(),
                    unlocks_app: Some("big_mines".to_string()),
                },
                DownloadableItem {
                    id: "dossie_secreto".to_string(),
                    category: BbsCategory::ConfidentialDocs,
                    filename: "dossie_secreto.txt".to_string(),
                    size_kb: 12,
                    description: "Arquivo vazado da engenharia sobre o Projeto BIG e /sys."
                        .to_string(),
                    target_vfs_path: format!("{DOWNLOADS_VFS_DIR}/dossie_secreto.txt"),
                    payload_content: "=== DOSSIE CONFIDENCIAL — PROJETO BIG ===\n\n\
                                      Classificacao: SOMENTE OLHOS DO SYSOP\n\n\
                                      O assistente 'Big' foi compilado diretamente no microkernel\n\
                                      para vigiar acessos nao autorizados em /sys/.segredo.\n\
                                      Curiosamente, ele tambem vigia o modem quando alguem disca\n\
                                      para a BBBS em horario comercial.\n"
                        .to_string(),
                    unlocks_app: None,
                },
            ],
        }
    }

    pub fn add_file(&mut self, item: DownloadableItem) {
        if let Some(existing) = self.files.iter_mut().find(|f| f.id == item.id) {
            *existing = item;
        } else {
            self.files.push(item);
        }
    }

    pub fn files_in_category(&self, category: BbsCategory) -> Vec<&DownloadableItem> {
        self.files
            .iter()
            .filter(|f| f.category == category)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bigobrowser_starts_uninstalled_and_persists_json() {
        let mut reg = InstalledAppsRegistry::default();
        assert!(!reg.is_installed("bigobrowser"));

        assert!(reg.install("bigobrowser"));
        assert!(!reg.install("bigobrowser")); // já instalado
        assert!(reg.is_installed("bigobrowser"));

        let json = reg.to_json().unwrap();
        let restored = InstalledAppsRegistry::from_json(&json).unwrap();
        assert!(restored.is_installed("bigobrowser"));
    }

    #[test]
    fn bbs_repository_contains_bigobrowser_installer() {
        let repo = BbsRepository::default_seeded();
        let net_files = repo.files_in_category(BbsCategory::InternetAndNetwork);
        assert!(net_files
            .iter()
            .any(|f| f.unlocks_app.as_deref() == Some("bigobrowser")));
    }
}
