use chrono::Local;
use serde::{Deserialize, Serialize};

pub const AV_DEFS_VFS_PATH: &str = "/sys/av_defs.json";
pub const QUARANTINE_VFS_DIR: &str = "/sys/quarantine";

/// Nível de severidade de uma ameaça detectada pelo BigDefender 97.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThreatSeverity {
    Baixa,
    Alta,
    Critica,
}

impl ThreatSeverity {
    pub fn label(self) -> &'static str {
        match self {
            ThreatSeverity::Baixa => "BAIXA",
            ThreatSeverity::Alta => "ALTA",
            ThreatSeverity::Critica => "CRITICA",
        }
    }

    pub fn from_name(s: &str) -> Self {
        match s.trim().to_lowercase().as_str() {
            "critica" | "crítica" | "critical" => ThreatSeverity::Critica,
            "alta" | "high" => ThreatSeverity::Alta,
            _ => ThreatSeverity::Baixa,
        }
    }
}

/// Definição de assinatura de vírus narrativo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThreatDefinition {
    pub threat_id: String,
    pub threat_name: String,
    pub severity: ThreatSeverity,
    pub signature_pattern: String,
    pub description: String,
    pub can_cure: bool,
}

/// Registro de um arquivo isolado em `/sys/quarantine/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuarantineEntry {
    pub original_path: String,
    pub quarantine_path: String,
    pub threat_id: String,
    pub threat_name: String,
    pub severity: ThreatSeverity,
    pub quarantined_at: String,
}

/// Banco de definições de vírus e registros de quarentena persistido em `/sys/av_defs.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AntivirusDatabase {
    pub version: String,
    pub definitions: Vec<ThreatDefinition>,
    #[serde(default)]
    pub quarantine: Vec<QuarantineEntry>,
    #[serde(default)]
    pub system_glitched: bool,
    #[serde(default)]
    pub glitch_intensity: f32,
}

impl Default for AntivirusDatabase {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl AntivirusDatabase {
    pub fn default_seeded() -> Self {
        Self {
            version: "Definicoes de Virus: 14/10/1997 (v1.04)".to_string(),
            definitions: vec![
                ThreatDefinition {
                    threat_id: "TROJAN.BIGODE.97".to_string(),
                    threat_name: "Cavalo de Troia Bigode97".to_string(),
                    severity: ThreatSeverity::Alta,
                    signature_pattern: "SIG::BIGODE_TROJAN_97".to_string(),
                    description: "Anexa payload fraudulento a utilitarios baixados da intranet."
                        .to_string(),
                    can_cure: true,
                },
                ThreatDefinition {
                    threat_id: "WORM.BBBS.X".to_string(),
                    threat_name: "Verme Discador BBBS-X".to_string(),
                    severity: ThreatSeverity::Critica,
                    signature_pattern: "SIG::WORM_BBBS_DIAL".to_string(),
                    description: "Tenta sequestrar o modem 14.4k para discar chamadas internacionais."
                        .to_string(),
                    can_cure: true,
                },
                ThreatDefinition {
                    threat_id: "MALWARE.CORP.SPY".to_string(),
                    threat_name: "Spyware Corporativo Setor 7G".to_string(),
                    severity: ThreatSeverity::Baixa,
                    signature_pattern: "SIG::CORP_TELEMETRY_SPY".to_string(),
                    description: "Monitora ociosidade do funcionario e envia relatorios ao RH."
                        .to_string(),
                    can_cure: true,
                },
            ],
            quarantine: Vec::new(),
            system_glitched: false,
            glitch_intensity: 0.0,
        }
    }

    pub fn register_threat(&mut self, def: ThreatDefinition) {
        if let Some(existing) = self
            .definitions
            .iter_mut()
            .find(|d| d.threat_id == def.threat_id)
        {
            *existing = def;
        } else {
            self.definitions.push(def);
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Verifica se o conteúdo de um arquivo contém alguma assinatura conhecida.
    pub fn scan_content(&self, content: &str) -> Option<&ThreatDefinition> {
        self.definitions
            .iter()
            .find(|def| content.contains(&def.signature_pattern))
    }

    /// Remove apenas as linhas contendo a assinatura maliciosa, preservando
    /// conteúdo legítimo ou pistas escondidas no arquivo!
    pub fn cure_content(content: &str, def: &ThreatDefinition) -> String {
        let kept: Vec<&str> = content
            .lines()
            .filter(|line| !line.contains(&def.signature_pattern))
            .collect();
        let mut out = kept.join("\n");
        if !out.ends_with('\n') {
            out.push('\n');
        }
        out.push_str(&format!(
            "\n# [BigDefender 97] Arquivo desinfetado de {} com sucesso.\n",
            def.threat_id
        ));
        out
    }

    /// Aplica um arquivo `.def` baixado da BBBS ou da bww.
    /// Formato aceito: linhas `VERSION=<texto>` e `DEF|id|nome|severidade|assinatura|can_cure|desc`.
    pub fn apply_def_file(&mut self, content: &str) -> Result<usize, String> {
        let mut added = 0usize;
        for line in content.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some(ver) = trimmed.strip_prefix("VERSION=") {
                self.version = ver.trim().to_string();
                continue;
            }
            if let Some(rest) = trimmed.strip_prefix("DEF|") {
                let parts: Vec<&str> = rest.split('|').collect();
                if parts.len() >= 6 {
                    let def = ThreatDefinition {
                        threat_id: parts[0].trim().to_string(),
                        threat_name: parts[1].trim().to_string(),
                        severity: ThreatSeverity::from_name(parts[2]),
                        signature_pattern: parts[3].trim().to_string(),
                        can_cure: parts[4].trim().eq_ignore_ascii_case("true"),
                        description: parts[5].trim().to_string(),
                    };
                    if let Some(existing) = self
                        .definitions
                        .iter_mut()
                        .find(|d| d.threat_id == def.threat_id)
                    {
                        *existing = def;
                    } else {
                        self.definitions.push(def);
                        added += 1;
                    }
                }
            }
        }
        Ok(added)
    }

    pub fn make_quarantine_entry(
        original_path: String,
        quarantine_path: String,
        def: &ThreatDefinition,
    ) -> QuarantineEntry {
        QuarantineEntry {
            original_path,
            quarantine_path,
            threat_id: def.threat_id.clone(),
            threat_name: def.threat_name.clone(),
            severity: def.severity,
            quarantined_at: Local::now().format("%d/%m/%Y %H:%M:%S").to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_cures_and_updates_definitions_from_def_file() {
        let mut db = AntivirusDatabase::default_seeded();
        let infected = "Dica legitima: senha bigos95\nSIG::BIGODE_TROJAN_97 payload\nFim.\n";

        let found = db.scan_content(infected).unwrap().clone();
        assert_eq!(found.threat_id, "TROJAN.BIGODE.97");

        let cured = AntivirusDatabase::cure_content(infected, &found);
        assert!(db.scan_content(&cured).is_none());
        assert!(cured.contains("Dica legitima: senha bigos95"));

        let def_update = "\
            VERSION=Definicoes de Virus: 15/10/1997 (v1.05)\n\
            DEF|ROOTKIT.CANAL09.Z|Rootkit Canal 09|Critica|SIG::ROOTKIT_C09|true|Oculta logs\n";
        let added = db.apply_def_file(def_update).unwrap();
        assert_eq!(added, 1);
        assert!(db.version.contains("v1.05"));
        assert!(db.scan_content("abc SIG::ROOTKIT_C09 xyz").is_some());
    }
}
