use serde::{Deserialize, Serialize};

/// Caminho no VFS onde os dados bancários do BigMoney 97 são persistidos.
pub const FINANCE_VFS_PATH: &str = "/sys/finance.json";

/// Um lançamento contábil registrado no Livro-Razão do BigMoney 97.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub timestamp: String,
    pub counterparty: String,
    pub category: String,
    pub memo: String,
    /// Positivo para créditos/entradas, negativo para débitos/saídas.
    pub amount: f64,
    pub balance_after: f64,
}

/// Uma fatura ou cobrança pendente em "Contas a Pagar".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PendingBill {
    pub id: String,
    pub creditor: String,
    pub account_target: String,
    pub amount: f64,
    pub description: String,
    pub is_overdue: bool,
}

/// Motor financeiro pessoal e bancário do `BigKernel`, persistido em `/sys/finance.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FinanceManager {
    pub account_number: String,
    pub account_holder: String,
    pub balance: f64,
    pub transactions: Vec<Transaction>,
    pub pending_bills: Vec<PendingBill>,
    #[serde(default = "default_tx_seq")]
    next_tx_seq: u64,
}

fn default_tx_seq() -> u64 {
    10
}

impl Default for FinanceManager {
    fn default() -> Self {
        Self::default_seeded()
    }
}

impl FinanceManager {
    /// Cria a conta inicial do jogador com saldo modesto (`B$ 150.00`), histórico
    /// coerente de 1997 e faturas pendentes iniciais.
    pub fn default_seeded() -> Self {
        let transactions = vec![
            Transaction {
                id: "tx_001".to_string(),
                timestamp: "10/10/1997".to_string(),
                counterparty: "Bigode Corp RH".to_string(),
                category: "Honorarios".to_string(),
                memo: "Adiantamento de integracao (Semana 1)".to_string(),
                amount: 220.00,
                balance_after: 220.00,
            },
            Transaction {
                id: "tx_002".to_string(),
                timestamp: "12/10/1997".to_string(),
                counterparty: "Cafeteria da Intranet".to_string(),
                category: "Servicos / Rede".to_string(),
                memo: "Cafe expresso + cracha magnetico".to_string(),
                amount: -25.00,
                balance_after: 195.00,
            },
            Transaction {
                id: "tx_003".to_string(),
                timestamp: "13/10/1997".to_string(),
                counterparty: "BigNet Telecom 97".to_string(),
                category: "Servicos / Rede".to_string(),
                memo: "Taxa de ativacao modem 33.6k".to_string(),
                amount: -45.00,
                balance_after: 150.00,
            },
        ];

        let pending_bills = vec![
            PendingBill {
                id: "bill_bbbs_mensal".to_string(),
                creditor: "Provedor BBBS".to_string(),
                account_target: "4401-1440-BBS".to_string(),
                amount: 45.00,
                description: "Linha Discada BBBS - Mensalidade (Out/97)".to_string(),
                is_overdue: false,
            },
            PendingBill {
                id: "bill_seguro_crt".to_string(),
                creditor: "Bigode Corp TI".to_string(),
                account_target: "0001-0097-TI".to_string(),
                amount: 35.00,
                description: "Taxa de Manutencao Monitor CRT 15\" (Vencida)".to_string(),
                is_overdue: true,
            },
        ];

        Self {
            account_number: "0097-4210-BIG".to_string(),
            account_holder: "Operador BigOS".to_string(),
            balance: 150.00,
            transactions,
            pending_bills,
            next_tx_seq: 4,
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Adiciona fundos à conta e registra o crédito no extrato.
    #[allow(dead_code)]
    pub fn deposit(
        &mut self,
        counterparty: &str,
        category: &str,
        memo: &str,
        amount: f64,
    ) -> Result<Transaction, String> {
        if !amount.is_finite() || amount <= 0.0 {
            return Err("O valor do deposito deve ser maior que zero.".to_string());
        }
        let amount = round_cents(amount);
        self.balance = round_cents(self.balance + amount);
        let tx = Transaction {
            id: self.next_id(),
            timestamp: "15/10/1997".to_string(),
            counterparty: counterparty.trim().to_string(),
            category: category.trim().to_string(),
            memo: memo.trim().to_string(),
            amount,
            balance_after: self.balance,
        };
        self.transactions.push(tx.clone());
        Ok(tx)
    }

    /// Transfere fundos para outra conta validando saldo suficiente.
    pub fn transfer(
        &mut self,
        target_account: &str,
        recipient_name: &str,
        category: &str,
        memo: &str,
        amount: f64,
    ) -> Result<Transaction, String> {
        let target = target_account.trim();
        let recipient = recipient_name.trim();
        if target.is_empty() {
            return Err("Informe a Conta Destino para a transferencia.".to_string());
        }
        if recipient.is_empty() {
            return Err("Informe o nome do Favorecido.".to_string());
        }
        if !amount.is_finite() || amount <= 0.0 {
            return Err("Informe um valor valido maior que B$ 0,00.".to_string());
        }
        let amount = round_cents(amount);
        if self.balance + 1e-6 < amount {
            return Err(format!(
                "Saldo insuficiente! Saldo atual: {}, necessario: {}.",
                format_bigbucks(self.balance),
                format_bigbucks(amount)
            ));
        }

        self.balance = round_cents(self.balance - amount);
        let memo_clean = memo.trim();
        let full_memo = if memo_clean.is_empty() {
            format!("TED para conta {target}")
        } else {
            format!("{memo_clean} [Conta {target}]")
        };

        let tx = Transaction {
            id: self.next_id(),
            timestamp: "15/10/1997".to_string(),
            counterparty: recipient.to_string(),
            category: if category.trim().is_empty() {
                "Transferencia".to_string()
            } else {
                category.trim().to_string()
            },
            memo: full_memo,
            amount: -amount,
            balance_after: self.balance,
        };
        self.transactions.push(tx.clone());
        Ok(tx)
    }

    /// Paga uma fatura pendente (`PendingBill`) usando o saldo atual.
    pub fn pay_bill(&mut self, bill_id: &str) -> Result<Transaction, String> {
        let Some(idx) = self.pending_bills.iter().position(|b| b.id == bill_id) else {
            return Err(format!("Fatura '{bill_id}' nao encontrada ou ja paga."));
        };

        let bill = self.pending_bills[idx].clone();
        let amount = round_cents(bill.amount);
        if self.balance + 1e-6 < amount {
            return Err(format!(
                "Saldo insuficiente para pagar '{}' ({}). Saldo atual: {}.",
                bill.description,
                format_bigbucks(amount),
                format_bigbucks(self.balance)
            ));
        }

        self.balance = round_cents(self.balance - amount);
        self.pending_bills.remove(idx);

        let tx = Transaction {
            id: self.next_id(),
            timestamp: "15/10/1997".to_string(),
            counterparty: bill.creditor,
            category: "Servicos / Rede".to_string(),
            memo: format!("Pgto fatura: {} [{}]", bill.description, bill.account_target),
            amount: -amount,
            balance_after: self.balance,
        };
        self.transactions.push(tx.clone());
        Ok(tx)
    }

    pub fn total_income(&self) -> f64 {
        round_cents(
            self.transactions
                .iter()
                .filter(|t| t.amount > 0.0)
                .map(|t| t.amount)
                .sum(),
        )
    }

    pub fn total_expenses(&self) -> f64 {
        round_cents(
            self.transactions
                .iter()
                .filter(|t| t.amount < 0.0)
                .map(|t| -t.amount)
                .sum(),
        )
    }

    /// Adiciona (ou atualiza por `id`) uma nova fatura pendente em "Contas a Pagar".
    pub fn add_bill(&mut self, bill: PendingBill) {
        if let Some(existing) = self.pending_bills.iter_mut().find(|b| b.id == bill.id) {
            *existing = bill;
        } else {
            self.pending_bills.push(bill);
        }
    }

    fn next_id(&mut self) -> String {
        let id = format!("tx_{:03}", self.next_tx_seq);
        self.next_tx_seq += 1;
        id
    }
}

pub fn round_cents(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// Formata um valor em BigBucks com vírgula decimal (ex: `B$ 150,00`).
pub fn format_bigbucks(value: f64) -> String {
    let rounded = round_cents(value);
    if rounded < 0.0 {
        let abs = (-rounded).abs();
        format!("-B$ {:.2}", abs).replace('.', ",")
    } else {
        format!("B$ {:.2}", rounded).replace('.', ",")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finance_seeds_and_roundtrips_json() {
        let mgr = FinanceManager::default_seeded();
        assert_eq!(mgr.balance, 150.00);
        assert_eq!(mgr.transactions.len(), 3);
        assert_eq!(mgr.pending_bills.len(), 2);
        assert_eq!(mgr.total_income(), 220.00);
        assert_eq!(mgr.total_expenses(), 70.00);

        let json = mgr.to_json().unwrap();
        let restored = FinanceManager::from_json(&json).unwrap();
        assert_eq!(mgr, restored);
    }

    #[test]
    fn deposit_transfer_and_pay_bill_enforce_balance() {
        let mut mgr = FinanceManager::default_seeded();

        // Transferência acima do saldo falha
        assert!(mgr
            .transfer("9912-0001-SYS", "Conta #77", "Transferencia", "Teste", 200.0)
            .is_err());
        assert_eq!(mgr.balance, 150.00);

        // Depósito soma corretamente
        let dep = mgr
            .deposit("Bigode Corp", "Honorarios", "Bonus", 50.0)
            .unwrap();
        assert_eq!(dep.amount, 50.0);
        assert_eq!(mgr.balance, 200.00);

        // Pagar fatura BBBS (45.00) debita e remove da lista
        let bill_tx = mgr.pay_bill("bill_bbbs_mensal").unwrap();
        assert_eq!(bill_tx.amount, -45.00);
        assert_eq!(mgr.balance, 155.00);
        assert_eq!(mgr.pending_bills.len(), 1);

        // Transferência válida funciona
        let tr = mgr
            .transfer("9912-0001-SYS", "Conta #77", "Software", "Licenca", 55.0)
            .unwrap();
        assert_eq!(tr.amount, -55.00);
        assert_eq!(mgr.balance, 100.00);
    }
}
