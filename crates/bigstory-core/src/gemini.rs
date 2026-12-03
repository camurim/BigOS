use std::time::Duration;

use serde_json::{json, Value};

use crate::manifest::BigOsManifest;
use crate::types::{GeminiConfig, StoryGenerationResult};

const GEMINI_API_BASE: &str = "https://generativelanguage.googleapis.com/v1beta/models";

/// Monta o `systemInstruction` rigoroso que transforma o Gemini no
/// **Crítico de Inconsistências Narrativas + Gerador de Mods Lua** do BigOS.
pub fn build_system_instruction(manifest: &BigOsManifest) -> String {
    let contract = manifest.to_prompt_context();
    format!(
        "Voce e o Arquiteto Narrativo e Critico Tecnico oficial do jogo BigOS (um simulador retro de desktop anos 90 com motor Lua 5.4 sandboxed).\n\n\
         REGRAS ABSOLUTAS:\n\
         1. Voce NUNCA pode inventar aplicativos, eventos do EventBus, funcoes da tabela `bigos.*`, diretorios ou capacidades que NAO estejam explicitamente listados no CONTRATO OFICIAL abaixo.\n\
         2. Antes de escrever codigo Lua, audite rigorosamente o roteiro enviado pelo roteirista:\n\
            - Se o roteiro mencionar qualquer aplicativo inexistente (ex: 'BigSkype', 'BigExcel', 'BigPhotoshop'), acao impossivel no sandbox (ex: apagar arquivos reais do C:\\ do Windows, usar webcam/microfone, usar `io`/`os`/`require`), evento inexistente ou funcao inventada, adicione um item em `critiques` com:\n\
              * `severity`: \"Erro\" (impossivel no motor atual) ou \"Aviso\" (ambiguo / requer ajuste do roteirista).\n\
              * `excerpt`: trecho EXATO copiado do roteiro que gerou o problema.\n\
              * `reason`: explicacao objetiva de por que nao funciona no BigOS.\n\
              * `suggestion`: alternativa criativa 100% compativel com os aplicativos e eventos existentes do BigOS.\n\
         3. Mesmo quando houver itens em `critiques`, SEMPRE gere o melhor rascunho funcional possivel em `lua_code` (sintaxe Lua 5.4 valida usando APENAS `bigos.*` do contrato), inserindo comentarios explicativos no formato `-- TODO [INCONSISTENCIA]: <descricao>` exatamente nos pontos que dependem de decisao do roteirista.\n\
         4. O codigo em `lua_code` deve ser Lua puro (sem cercas markdown ```lua), usar apenas bibliotecas seguras (`table`, `string`, `math`, `utf8`) e nunca chamar `os`, `io`, `require` ou `debug`.\n\
         5. Responda estritamente no JSON definido pelo `responseSchema`.\n\n\
         {contract}"
    )
}

/// Schema JSON (`responseSchema`) para a API `generateContent` do Gemini.
pub fn response_schema() -> Value {
    json!({
        "type": "OBJECT",
        "properties": {
            "summary": {
                "type": "STRING",
                "description": "Resumo conciso em portugues do Brasil do arco gerado e do status da auditoria."
            },
            "suggested_filename": {
                "type": "STRING",
                "description": "Nome de arquivo sugerido para salvar em ./mods/ (ex: 'missao_canal09.lua')."
            },
            "critiques": {
                "type": "ARRAY",
                "description": "Lista de inconsistencias narrativas ou tecnicas encontradas no roteiro (vazia se tudo for 100% compativel).",
                "items": {
                    "type": "OBJECT",
                    "properties": {
                        "severity": {
                            "type": "STRING",
                            "enum": ["Erro", "Aviso"]
                        },
                        "excerpt": {
                            "type": "STRING",
                            "description": "Trecho exato do roteiro que causou o problema."
                        },
                        "reason": {
                            "type": "STRING",
                            "description": "Explicacao clara do motivo da incompatibilidade no BigOS."
                        },
                        "suggestion": {
                            "type": "STRING",
                            "description": "Alternativa pratica usando os aplicativos e eventos reais do BigOS."
                        }
                    },
                    "required": ["severity", "excerpt", "reason", "suggestion"]
                }
            },
            "lua_code": {
                "type": "STRING",
                "description": "Codigo Lua 5.4 valido pronto para ./mods/*.lua, com comentarios '-- TODO [INCONSISTENCIA]: ...' nos trechos que exigem revisao."
            }
        },
        "required": ["summary", "suggested_filename", "critiques", "lua_code"]
    })
}

/// Monta o payload completo da requisição `generateContent` do Gemini.
pub fn build_generate_request_body(story_script: &str, manifest: &BigOsManifest) -> Value {
    json!({
        "systemInstruction": {
            "parts": [
                { "text": build_system_instruction(manifest) }
            ]
        },
        "contents": [
            {
                "role": "user",
                "parts": [
                    {
                        "text": format!(
                            "Audite o roteiro abaixo quanto a inconsistencias com o motor do BigOS e gere o script Lua correspondente:\n\n{story_script}"
                        )
                    }
                ]
            }
        ],
        "generationConfig": {
            "temperature": 0.25,
            "responseMimeType": "application/json",
            "responseSchema": response_schema()
        }
    })
}

/// Extrai e desserializa `StoryGenerationResult` a partir do JSON bruto retornado pela API Gemini.
pub fn parse_gemini_response_body(raw_body: &str) -> Result<StoryGenerationResult, String> {
    let root: Value = serde_json::from_str(raw_body)
        .map_err(|e| format!("Resposta HTTP do Gemini nao e um JSON valido: {e}"))?;

    if let Some(err_msg) = root
        .get("error")
        .and_then(|e| e.get("message"))
        .and_then(Value::as_str)
    {
        return Err(format!("Erro da API Gemini: {err_msg}"));
    }

    let text = root
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
        .and_then(|parts| parts.first())
        .and_then(|p| p.get("text"))
        .and_then(Value::as_str)
        .ok_or_else(|| {
            "Resposta do Gemini sem texto em candidates[0].content.parts[0].text.".to_string()
        })?;

    serde_json::from_str::<StoryGenerationResult>(text)
        .map_err(|e| format!("Falha ao desserializar JSON estruturado do Gemini: {e}"))
}

/// Cliente HTTP leve (via `ureq` 3 + rustls) para a API Gemini.
#[derive(Debug, Clone)]
pub struct GeminiClient {
    config: GeminiConfig,
}

impl GeminiClient {
    pub fn new(config: GeminiConfig) -> Self {
        Self { config }
    }

    /// Envia um roteiro em linguagem natural para auditoria + geração de mod Lua do BigOS.
    pub fn generate_story_mod(
        &self,
        story_script: &str,
        manifest: &BigOsManifest,
    ) -> Result<StoryGenerationResult, String> {
        if story_script.trim().is_empty() {
            return Err("O roteiro de entrada esta vazio.".to_string());
        }

        let endpoint = format!(
            "{GEMINI_API_BASE}/{}:generateContent?key={}",
            self.config.model, self.config.api_key
        );
        let payload = build_generate_request_body(story_script, manifest);
        let payload_json = serde_json::to_string(&payload)
            .map_err(|e| format!("Falha ao serializar payload JSON: {e}"))?;

        let agent = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();

        let mut response = agent
            .post(&endpoint)
            .header("Content-Type", "application/json")
            .send(payload_json.as_str())
            .map_err(|e| format!("Falha de rede ao chamar API Gemini: {e}"))?;

        let status = response.status().as_u16();
        let body_text = response
            .body_mut()
            .read_to_string()
            .map_err(|e| format!("Falha ao ler corpo da resposta Gemini: {e}"))?;

        if !(200..300).contains(&status) {
            return match parse_gemini_response_body(&body_text) {
                Err(api_err) => Err(format!("HTTP {status} — {api_err}")),
                Ok(_) => Err(format!("HTTP {status} ao chamar API Gemini.")),
            };
        }

        parse_gemini_response_body(&body_text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::CritiqueSeverity;

    #[test]
    fn builds_request_with_schema_and_manifest_contract() {
        let manifest = BigOsManifest::embedded_default();
        let req = build_generate_request_body("O usuario abre o BigSkype.", &manifest);

        let sys_text = req["systemInstruction"]["parts"][0]["text"]
            .as_str()
            .unwrap();
        assert!(sys_text.contains("BigMail"));
        assert!(sys_text.contains("bigos.open_dev_challenge"));
        assert_eq!(
            req["generationConfig"]["responseMimeType"],
            "application/json"
        );
        assert_eq!(
            req["generationConfig"]["responseSchema"]["properties"]["critiques"]["type"],
            "ARRAY"
        );
    }

    #[test]
    fn parses_structured_critiques_and_lua_code_from_gemini_payload() {
        let inner = json!({
            "summary": "Inconsistencia encontrada: BigSkype nao existe.",
            "suggested_filename": "missao_skype_adaptada.lua",
            "critiques": [
                {
                    "severity": "Erro",
                    "excerpt": "O usuario faz uma chamada de video no BigSkype",
                    "reason": "O aplicativo 'BigSkype' nao existe no BigOS.",
                    "suggestion": "Substituir por uma troca de mensagens no BigMail ou mural na BBBS."
                }
            ],
            "lua_code": "-- TODO [INCONSISTENCIA]: BigSkype nao existe\nbigos.on_event(\"SystemBooted\", function(data)\n  bigos.big_say(\"Oi!\", \"Sarcastico\")\nend)\n"
        });
        let raw_api_resp = json!({
            "candidates": [{
                "content": {
                    "parts": [{ "text": inner.to_string() }]
                }
            }]
        })
        .to_string();

        let parsed = parse_gemini_response_body(&raw_api_resp).unwrap();
        assert!(parsed.has_errors());
        assert_eq!(parsed.critiques.len(), 1);
        assert_eq!(parsed.critiques[0].severity, CritiqueSeverity::Erro);
        assert!(parsed.lua_code.contains("-- TODO [INCONSISTENCIA]"));
    }
}
