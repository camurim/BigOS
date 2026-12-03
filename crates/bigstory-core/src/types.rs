use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Severidade de uma inconsistência narrativa apontada pelo Crítico BigStory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CritiqueSeverity {
    Erro,
    Aviso,
}

/// Crítica estruturada sobre um trecho impossível ou ambíguo do roteiro.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NarrativeCritique {
    pub severity: CritiqueSeverity,
    pub excerpt: String,
    pub reason: String,
    pub suggestion: String,
}

/// Resposta estruturada retornada pelo Gemini via `responseSchema`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoryGenerationResult {
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub suggested_filename: String,
    #[serde(default)]
    pub critiques: Vec<NarrativeCritique>,
    pub lua_code: String,
}

impl StoryGenerationResult {
    pub fn has_errors(&self) -> bool {
        self.critiques
            .iter()
            .any(|c| c.severity == CritiqueSeverity::Erro)
    }
}

/// Configuração do cliente Gemini (`GEMINI_API_KEY` do ambiente ou arquivo JSON).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeminiConfig {
    pub api_key: String,
    #[serde(default = "default_gemini_model")]
    pub model: String,
}

pub fn default_gemini_model() -> String {
    "gemini-2.5-flash".to_string()
}

impl GeminiConfig {
    pub fn new(api_key: impl Into<String>) -> Self {
        Self {
            api_key: api_key.into(),
            model: default_gemini_model(),
        }
    }

    pub fn with_model(mut self, model: impl Into<String>) -> Self {
        self.model = model.into();
        self
    }

    /// Resolve a configuração priorizando `GEMINI_API_KEY` no ambiente e, em seguida,
    /// um arquivo JSON opcional (`config_path`, `./bigstory.json` ou `~/.config/bigstory/config.json`).
    pub fn resolve(config_path: Option<&Path>) -> Result<Self, String> {
        let env_model = std::env::var("BIGSTORY_GEMINI_MODEL")
            .ok()
            .filter(|s| !s.trim().is_empty());

        if let Ok(key) = std::env::var("GEMINI_API_KEY") {
            let trimmed = key.trim();
            if !trimmed.is_empty() {
                return Ok(Self {
                    api_key: trimmed.to_string(),
                    model: env_model.unwrap_or_else(default_gemini_model),
                });
            }
        }

        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(p) = config_path {
            candidates.push(p.to_path_buf());
        }
        candidates.push(PathBuf::from("bigstory.json"));
        if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
            candidates.push(
                PathBuf::from(home)
                    .join(".config")
                    .join("bigstory")
                    .join("config.json"),
            );
        }

        for path in candidates {
            if path.is_file() {
                let raw = std::fs::read_to_string(&path)
                    .map_err(|e| format!("Falha ao ler '{}': {e}", path.display()))?;
                let mut cfg: GeminiConfig = serde_json::from_str(&raw)
                    .map_err(|e| format!("JSON invalido em '{}': {e}", path.display()))?;
                if cfg.api_key.trim().is_empty() {
                    return Err(format!(
                        "O campo 'api_key' esta vazio em '{}'.",
                        path.display()
                    ));
                }
                if let Some(m) = env_model {
                    cfg.model = m;
                }
                return Ok(cfg);
            }
        }

        Err(
            "GEMINI_API_KEY nao encontrada. Defina a variavel de ambiente GEMINI_API_KEY ou crie 'bigstory.json' com {\"api_key\": \"...\"}."
                .to_string(),
        )
    }
}
