use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const DEV_PROGRESS_VFS_PATH: &str = "/sys/dev_progress.json";

/// Ferramenta de desenvolvimento exigida por um desafio do BigDev Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DevToolType {
    BigAsm,
    BigFlow,
    BigBasic,
    BigRad,
}

impl DevToolType {
    pub const ALL: &'static [DevToolType] = &[
        DevToolType::BigFlow,
        DevToolType::BigBasic,
        DevToolType::BigAsm,
        DevToolType::BigRad,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            DevToolType::BigAsm => "BigASM",
            DevToolType::BigFlow => "BigFlow",
            DevToolType::BigBasic => "BigBASIC",
            DevToolType::BigRad => "BigRAD",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DevToolType::BigFlow => "BigFlow 97",
            DevToolType::BigBasic => "BigBASIC",
            DevToolType::BigAsm => "BigASM",
            DevToolType::BigRad => "BigStudio RAD",
        }
    }

    pub fn from_name(name: &str) -> Self {
        let lower = name.trim().to_lowercase();
        if lower.contains("flow") {
            DevToolType::BigFlow
        } else if lower.contains("basic") {
            DevToolType::BigBasic
        } else if lower.contains("rad") || lower.contains("studio") {
            DevToolType::BigRad
        } else {
            DevToolType::BigAsm
        }
    }

    pub fn app_id(self) -> &'static str {
        match self {
            DevToolType::BigFlow => "bigdev_flow",
            DevToolType::BigBasic => "bigdev_basic",
            DevToolType::BigAsm => "bigdev_asm",
            DevToolType::BigRad => "bigdev_rad",
        }
    }
}

/// Definição de um desafio algorítmico/narrativo do BigDev Studio.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DevChallenge {
    pub id: String,
    pub title: String,
    pub briefing: String,
    pub required_tool: DevToolType,
    pub input_stream: Vec<i32>,
    pub expected_output: Vec<i32>,
    pub starter_code: String,
    pub manual_hint: String,
    pub solved: bool,
}

/// Progresso persistido de um desafio específico em `/sys/dev_progress.json`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct DevChallengeProgress {
    pub solved: bool,
    pub best_lines: Option<usize>,
    pub best_cycles: Option<usize>,
    pub saved_code: Option<String>,
}

/// Registro unificado de desafios de desenvolvimento e progresso do jogador.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DevChallengesRegistry {
    pub challenges: Vec<DevChallenge>,
    pub progress: HashMap<String, DevChallengeProgress>,
}

impl Default for DevChallengesRegistry {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl DevChallengesRegistry {
    pub fn default_seeded() -> Self {
        let challenges = vec![
            DevChallenge {
                id: "flow_01_filtro_spam".to_string(),
                title: "01. Filtro Anti-Spam (BigFlow 97)".to_string(),
                briefing: "O servidor de correio precisa descartar pacotes pequenos de spam.\n\
                           Monte o fluxograma conectando os blocos:\n\
                           - Leia cada valor de IN.\n\
                           - Se o valor for MAIOR que 10 (> 10), envie para OUT.\n\
                           - Caso contrario, ignore e volte ao inicio."
                    .to_string(),
                required_tool: DevToolType::BigFlow,
                input_stream: vec![4, 15, 10, 22, 3, 18, 9],
                expected_output: vec![15, 22, 18],
                starter_code: String::new(),
                manual_hint: "Conecte: [Ler IN] -> [Condicao > 10]. Saida [Sim] -> [Enviar OUT] -> [Repetir]. Saida [Nao] -> [Repetir]."
                    .to_string(),
                solved: false,
            },
            DevChallenge {
                id: "basic_01_decodificador".to_string(),
                title: "01. Decodificador Offset +7 (BigBASIC)".to_string(),
                briefing: "Uma mensagem numerica da intranet foi deslocada em -7.\n\
                           Escreva um programa BigBASIC com numeros de linha:\n\
                           - Leia cada numero de IN (LER X).\n\
                           - Some 7 ao valor (LET X = X + 7).\n\
                           - Envie o resultado para OUT (ENVIAR X) e volte para a linha 10."
                    .to_string(),
                required_tool: DevToolType::BigBasic,
                input_stream: vec![3, 10, -2, 18, 0],
                expected_output: vec![10, 17, 5, 25, 7],
                starter_code: "10 LER X\n\
                               20 ' Complete somando 7 em X\n\
                               30 ENVIAR X\n\
                               40 IRPARA 10\n"
                    .to_string(),
                manual_hint: "Troque a linha 20 por '20 LET X = X + 7' (ou '20 X = X + 7') e clique em Rodar."
                    .to_string(),
                solved: false,
            },
            DevChallenge {
                id: "rad_01_painel_intranet".to_string(),
                title: "01. Painel de Diagnostico Intranet (BigRAD)".to_string(),
                briefing: "O painel de diagnostico da Bigode Corp precisa amplificar o sinal.\n\
                           Clique no botao [Processar] no painel e programe 'on_click()' em Lua:\n\
                           - Leia cada valor com form.read_in() ate retornar nil.\n\
                           - Multiplique por 3 e envie com form.write_out(val).\n\
                           - Atualize o visor com form.set_display(...) e acenda o LED (form.set_led(true))."
                    .to_string(),
                required_tool: DevToolType::BigRad,
                input_stream: vec![2, 5, 10, -4, 7],
                expected_output: vec![6, 15, 30, -12, 21],
                starter_code: "function on_click()\n\
                                 -- Leia a entrada, multiplique por 3 e envie para OUT:\n\
                                 local v = form.read_in()\n\
                                 while v ~= nil do\n\
                                   form.write_out(v)\n\
                                   form.set_display(\"SINAL: \" .. tostring(v))\n\
                                   v = form.read_in()\n\
                                 end\n\
                                 form.set_led(true)\n\
                               end\n"
                    .to_string(),
                manual_hint: "Troque form.write_out(v) por form.write_out(v * 3) e clique em '> Testar Aplicativo'."
                    .to_string(),
                solved: false,
            },
            DevChallenge {
                id: "asm_01_filtro_modem".to_string(),
                title: "01. Filtro de Sinal do Modem 14.4k".to_string(),
                briefing: "A placa do modem 14.4k esta recebendo ruido negativo na linha.\n\
                           Leia cada valor da entrada (IN):\n\
                           - Se o valor for POSITIVO (> 0), dobre-o (valor * 2) e envie para OUT.\n\
                           - Se for ZERO ou NEGATIVO (<= 0), descarte-o e leia o proximo."
                    .to_string(),
                required_tool: DevToolType::BigAsm,
                input_stream: vec![3, -2, 7, 0, 5, -9, 12],
                expected_output: vec![6, 14, 10, 24],
                starter_code: "; Desafio 01: Filtro de Sinal do Modem\n\
                               ; Dobre apenas os valores positivos (> 0) de IN e envie para OUT.\n\
                               loop:\n\
                                 MOV IN ACC\n\
                                 JGZ positivo\n\
                                 JMP loop\n\
                               positivo:\n\
                                 ; Dica: use SAV e ADD DAT para dobrar ACC!\n\
                                 MOV ACC OUT\n\
                                 JMP loop\n"
                    .to_string(),
                manual_hint: "Use SAV para copiar ACC em DAT, depois ADD DAT para dobrar ACC antes de enviar com MOV ACC OUT."
                    .to_string(),
                solved: false,
            },
            DevChallenge {
                id: "asm_02_quebra_tranca".to_string(),
                title: "02. Somador da Tranca Eletronica".to_string(),
                briefing: "O controlador da porta do servidor exige a soma de pares de codigos.\n\
                           Leia o primeiro numero do par em IN:\n\
                           - Se ele for 0, encerre o processamento (pule para 'fim:').\n\
                           - Caso contrario, leia o segundo numero de IN, some os dois\n\
                             e envie o resultado para OUT. Repita ate encontrar 0."
                    .to_string(),
                required_tool: DevToolType::BigAsm,
                input_stream: vec![4, 6, 10, 15, -3, 8, 0],
                expected_output: vec![10, 25, 5],
                starter_code: "; Desafio 02: Somador de Pares ate 0\n\
                               ; Leia pares (A, B) de IN, envie A+B em OUT e pare se A == 0.\n\
                               loop:\n\
                                 MOV IN ACC\n\
                                 JEZ fim\n\
                                 SAV\n\
                                 MOV IN ACC\n\
                                 ; Complete somando DAT em ACC e enviando para OUT\n\
                                 JMP loop\n\
                               fim:\n\
                                 NOP\n"
                    .to_string(),
                manual_hint: "Apos MOV IN ACC (segundo valor), faca ADD DAT e MOV ACC OUT, depois JMP loop."
                    .to_string(),
                solved: false,
            },
        ];

        Self {
            challenges,
            progress: HashMap::new(),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        let mut loaded: Self = serde_json::from_str(json).map_err(|e| e.to_string())?;
        // Garante que desafios padrão existam mesmo em saves mais antigos
        let defaults = Self::default_seeded();
        for def in defaults.challenges {
            if !loaded.challenges.iter().any(|c| c.id == def.id) {
                loaded.challenges.push(def);
            }
        }
        for ch in &mut loaded.challenges {
            if let Some(p) = loaded.progress.get(&ch.id) {
                ch.solved = p.solved;
            }
        }
        Ok(loaded)
    }

    pub fn register_challenge(&mut self, mut challenge: DevChallenge) {
        if let Some(p) = self.progress.get(&challenge.id) {
            challenge.solved = p.solved;
        }
        if let Some(existing) = self.challenges.iter_mut().find(|c| c.id == challenge.id) {
            *existing = challenge;
        } else {
            self.challenges.push(challenge);
        }
    }

    pub fn is_solved(&self, id: &str) -> bool {
        self.progress
            .get(id)
            .map(|p| p.solved)
            .or_else(|| self.get(id).map(|c| c.solved))
            .unwrap_or(false)
    }

    pub fn get(&self, id: &str) -> Option<&DevChallenge> {
        self.challenges.iter().find(|c| c.id == id)
    }

    pub fn challenges_for_tool(&self, tool: DevToolType) -> Vec<&DevChallenge> {
        self.challenges
            .iter()
            .filter(|c| c.required_tool == tool)
            .collect()
    }

    pub fn code_for(&self, id: &str) -> String {
        if let Some(code) = self
            .progress
            .get(id)
            .and_then(|p| p.saved_code.as_ref())
            .filter(|s| !s.trim().is_empty())
        {
            return code.clone();
        }
        self.get(id)
            .map(|c| c.starter_code.clone())
            .unwrap_or_default()
    }

    pub fn save_code(&mut self, id: &str, code: &str) {
        let entry = self.progress.entry(id.to_string()).or_default();
        entry.saved_code = Some(code.to_string());
    }

    pub fn mark_solved(&mut self, id: &str, lines_used: usize, cycles_used: usize, code: &str) {
        if let Some(ch) = self.challenges.iter_mut().find(|c| c.id == id) {
            ch.solved = true;
        }
        let entry = self.progress.entry(id.to_string()).or_default();
        entry.solved = true;
        entry.saved_code = Some(code.to_string());
        entry.best_lines = Some(match entry.best_lines {
            Some(prev) => prev.min(lines_used),
            None => lines_used,
        });
        entry.best_cycles = Some(match entry.best_cycles {
            Some(prev) => prev.min(cycles_used),
            None => cycles_used,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_challenges_seed_and_roundtrip_json() {
        let mut reg = DevChallengesRegistry::default_seeded();
        assert_eq!(reg.challenges.len(), 5);
        assert!(!reg.get("asm_01_filtro_modem").unwrap().solved);

        reg.mark_solved("asm_01_filtro_modem", 7, 32, "MOV IN ACC\n");
        let json = reg.to_json().unwrap();
        let restored = DevChallengesRegistry::from_json(&json).unwrap();
        assert!(restored.get("asm_01_filtro_modem").unwrap().solved);
        assert_eq!(
            restored.progress["asm_01_filtro_modem"].best_lines,
            Some(7)
        );
    }
}
