use serde::{Deserialize, Serialize};

use crate::kernel::mail::EmailAttachment;

/// Caminho no VFS onde o banco de demandas de trabalho é persistido.
pub const WORK_ORDERS_VFS_PATH: &str = "/sys/work_orders.json";

/// Caminho do arquivo inicial de demonstração da primeira demanda.
pub const DEMO_REPORT_VFS_PATH: &str = "/docs/relatorio_pendente.txt";

/// E-mail do supervisor responsável pela demanda inicial de demonstração.
pub const DEMO_SUPERVISOR_EMAIL: &str = "supervisor@bigodecorp.intranet";

/// Estado atual de uma demanda de trabalho (`WorkOrder`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkOrderStatus {
    Active,
    Submitted,
    Completed,
    Rejected,
}

impl WorkOrderStatus {
    pub fn label(self) -> &'static str {
        match self {
            WorkOrderStatus::Active => "ATIVA",
            WorkOrderStatus::Submitted => "ENVIADA",
            WorkOrderStatus::Completed => "CONCLUIDA",
            WorkOrderStatus::Rejected => "REJEITADA",
        }
    }
}

/// Uma demanda de trabalho / tarefa narrativa atribuída ao jogador.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkOrder {
    pub id: String,
    pub title: String,
    pub client_name: String,
    pub client_email: String,
    pub description: String,
    pub status: WorkOrderStatus,
    pub expected_filename_hint: Option<String>,
    #[serde(default)]
    pub reward_amount: Option<f64>,
    pub reward_or_note: String,
}

/// Banco persistente de demandas de trabalho do `BigKernel` (`/sys/work_orders.json`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkOrdersDatabase {
    pub orders: Vec<WorkOrder>,
}

impl Default for WorkOrdersDatabase {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl WorkOrdersDatabase {
    /// Popula o sistema com a demanda inicial de demonstração do Supervisor de TI.
    pub fn default_seeded() -> Self {
        Self {
            orders: vec![WorkOrder {
                id: "job_01_relatorio_pendente".to_string(),
                title: "Revisao do Relatorio Trimestral de TI".to_string(),
                client_name: "Supervisor Carlos (TI)".to_string(),
                client_email: DEMO_SUPERVISOR_EMAIL.to_string(),
                description: "Edite o arquivo /docs/relatorio_pendente.txt usando o Bloco de Notas \
                              ou o Terminal, preencha o parecer tecnico e sua assinatura no final \
                              do documento, salve no VFS e envie-o anexado em resposta ao e-mail \
                              do Supervisor no BigMail."
                    .to_string(),
                status: WorkOrderStatus::Active,
                expected_filename_hint: Some("relatorio_pendente.txt".to_string()),
                reward_amount: Some(85.00),
                reward_or_note:
                    "Recompensa: B$ 85,00 creditados no BigMoney 97 apos entrega."
                        .to_string(),
            }],
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    pub fn active_count(&self) -> usize {
        self.orders
            .iter()
            .filter(|o| o.status == WorkOrderStatus::Active)
            .count()
    }

    #[allow(dead_code)]
    pub fn add_or_update(&mut self, order: WorkOrder) {
        if let Some(existing) = self.orders.iter_mut().find(|o| o.id == order.id) {
            *existing = order;
        } else {
            self.orders.insert(0, order);
        }
    }

    #[allow(dead_code)]
    pub fn set_status(&mut self, id: &str, status: WorkOrderStatus) -> bool {
        if let Some(existing) = self.orders.iter_mut().find(|o| o.id == id) {
            existing.status = status;
            true
        } else {
            false
        }
    }

    /// Atualiza demandas ativas cujo `client_email` corresponda ao destinatário de um e-mail
    /// enviado com anexo(s) do VFS. Se `expected_filename_hint` estiver definido, verifica se
    /// algum anexo corresponde ao nome esperado (case-insensitive).
    /// Retorna os IDs das demandas que passaram para `Submitted`.
    pub fn record_email_submission(
        &mut self,
        to_email: &str,
        attachments: &[EmailAttachment],
    ) -> Vec<String> {
        if attachments.is_empty() {
            return Vec::new();
        }
        let target = to_email.trim().to_lowercase();
        let mut updated = Vec::new();

        for order in &mut self.orders {
            if order.status != WorkOrderStatus::Active {
                continue;
            }
            if order.client_email.trim().to_lowercase() != target {
                continue;
            }
            let filename_ok = match order.expected_filename_hint.as_deref() {
                Some(hint) if !hint.trim().is_empty() => {
                    let hint_lower = hint.trim().to_lowercase();
                    attachments.iter().any(|att| {
                        att.filename.to_lowercase() == hint_lower
                            || att.vfs_path.to_lowercase().ends_with(&hint_lower)
                    })
                }
                _ => true,
            };

            if filename_ok {
                order.status = WorkOrderStatus::Submitted;
                updated.push(order.id.clone());
            }
        }

        updated
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_orders_seed_and_roundtrip_json() {
        let db = WorkOrdersDatabase::default_seeded();
        assert_eq!(db.orders.len(), 1);
        assert_eq!(db.active_count(), 1);
        assert_eq!(db.orders[0].id, "job_01_relatorio_pendente");

        let json = db.to_json().unwrap();
        let restored = WorkOrdersDatabase::from_json(&json).unwrap();
        assert_eq!(db, restored);
    }

    #[test]
    fn submitting_email_with_matching_attachment_marks_order_submitted() {
        let mut db = WorkOrdersDatabase::default_seeded();

        // Sem anexos não altera status
        assert!(db
            .record_email_submission(DEMO_SUPERVISOR_EMAIL, &[])
            .is_empty());
        assert_eq!(db.orders[0].status, WorkOrderStatus::Active);

        // Anexo com nome diferente não satisfaz expected_filename_hint
        let wrong_att = vec![EmailAttachment {
            filename: "notas.txt".to_string(),
            vfs_path: "/home/usuario/Notas.txt".to_string(),
            content: "oi".to_string(),
            mime_hint: "text/plain".to_string(),
        }];
        assert!(db
            .record_email_submission(DEMO_SUPERVISOR_EMAIL, &wrong_att)
            .is_empty());
        assert_eq!(db.orders[0].status, WorkOrderStatus::Active);

        // Anexo correto marca como Submitted
        let ok_att = vec![EmailAttachment {
            filename: "relatorio_pendente.txt".to_string(),
            vfs_path: DEMO_REPORT_VFS_PATH.to_string(),
            content: "Relatorio revisado".to_string(),
            mime_hint: "text/plain".to_string(),
        }];
        let updated = db.record_email_submission(DEMO_SUPERVISOR_EMAIL, &ok_att);
        assert_eq!(updated, vec!["job_01_relatorio_pendente".to_string()]);
        assert_eq!(db.orders[0].status, WorkOrderStatus::Submitted);
        assert_eq!(db.active_count(), 0);
    }
}
