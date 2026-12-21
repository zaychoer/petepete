//! Tipe domain double-entry ledger 3-akun (`member:<id>`, `kas`, `holding`).

use serde::{Deserialize, Serialize};

use crate::money::{encode_rupiah_for_d1, MoneyError};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LedgerAccount {
    Member(String),
    Kas,
    Holding,
}

impl LedgerAccount {
    pub fn as_db_key(&self) -> String {
        match self {
            LedgerAccount::Member(id) => format!("member:{id}"),
            LedgerAccount::Kas => "kas".to_string(),
            LedgerAccount::Holding => "holding".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerTxnKind {
    SessionIssue,
    SessionRevision,
    BillPayment,
    Reimbursement,
    KasIncome,
    KasExpense,
    Reversal,
}

impl LedgerTxnKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            LedgerTxnKind::SessionIssue => "session_issue",
            LedgerTxnKind::SessionRevision => "session_revision",
            LedgerTxnKind::BillPayment => "bill_payment",
            LedgerTxnKind::Reimbursement => "reimbursement",
            LedgerTxnKind::KasIncome => "kas_income",
            LedgerTxnKind::KasExpense => "kas_expense",
            LedgerTxnKind::Reversal => "reversal",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntryDraft {
    pub account: LedgerAccount,
    pub amount: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerError {
    TooFewEntries { count: usize },
    ZeroAmountEntry { account: String },
    Unbalanced { sum: i128 },
    MissingReason { kind: LedgerTxnKind },
    MissingReversalTarget,
    UnexpectedReversalTarget,
    Money(MoneyError),
}

impl std::fmt::Display for LedgerError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LedgerError::TooFewEntries { count } => {
                write!(f, "transaksi ledger butuh minimal 2 entri (ditemukan {count})")
            }
            LedgerError::ZeroAmountEntry { account } => {
                write!(f, "entri ledger untuk akun {account} tidak boleh bernilai 0")
            }
            LedgerError::Unbalanced { sum } => {
                write!(f, "transaksi ledger tidak seimbang (jumlah = {sum}, wajib 0)")
            }
            LedgerError::MissingReason { kind } => {
                write!(f, "alasan wajib diisi untuk transaksi {}", kind.as_str())
            }
            LedgerError::MissingReversalTarget => {
                write!(f, "transaksi reversal wajib menyertakan reverses_txn_id")
            }
            LedgerError::UnexpectedReversalTarget => {
                write!(f, "reverses_txn_id hanya boleh diisi untuk transaksi reversal")
            }
            LedgerError::Money(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for LedgerError {}

/// Transaksi double-entry yang telah terverifikasi secara domain:
/// - minimal 2 entri
/// - tidak ada entri bernilai 0
/// - seluruh nominal dalam rentang integer aman D1
/// - jumlah total seluruh entri tepat 0
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BalancedLedgerTxn {
    kind: LedgerTxnKind,
    reverses_txn_id: Option<String>,
    reason: Option<String>,
    entries: Vec<LedgerEntryDraft>,
}

impl BalancedLedgerTxn {
    pub fn new(
        kind: LedgerTxnKind,
        entries: Vec<LedgerEntryDraft>,
        reverses_txn_id: Option<String>,
        reason: Option<String>,
    ) -> Result<Self, LedgerError> {
        if entries.len() < 2 {
            return Err(LedgerError::TooFewEntries {
                count: entries.len(),
            });
        }

        match kind {
            LedgerTxnKind::Reversal => {
                if reverses_txn_id
                    .as_deref()
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    return Err(LedgerError::MissingReversalTarget);
                }
                if reason
                    .as_deref()
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    return Err(LedgerError::MissingReason { kind });
                }
            }
            LedgerTxnKind::KasIncome
            | LedgerTxnKind::KasExpense
            | LedgerTxnKind::SessionRevision => {
                if reverses_txn_id.is_some() {
                    return Err(LedgerError::UnexpectedReversalTarget);
                }
                if reason
                    .as_deref()
                    .map(|s| s.trim().is_empty())
                    .unwrap_or(true)
                {
                    return Err(LedgerError::MissingReason { kind });
                }
            }
            _ => {
                if reverses_txn_id.is_some() {
                    return Err(LedgerError::UnexpectedReversalTarget);
                }
            }
        }

        let mut sum: i128 = 0;
        for entry in &entries {
            if entry.amount == 0 {
                return Err(LedgerError::ZeroAmountEntry {
                    account: entry.account.as_db_key(),
                });
            }
            encode_rupiah_for_d1(entry.amount).map_err(LedgerError::Money)?;
            sum += entry.amount as i128;
        }

        if sum != 0 {
            return Err(LedgerError::Unbalanced { sum });
        }

        Ok(Self {
            kind,
            reverses_txn_id,
            reason,
            entries,
        })
    }

    pub fn kind(&self) -> LedgerTxnKind {
        self.kind
    }

    pub fn reverses_txn_id(&self) -> Option<&str> {
        self.reverses_txn_id.as_deref()
    }

    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }

    pub fn entries(&self) -> &[LedgerEntryDraft] {
        &self.entries
    }

    /// Builder transaksi `bill_payment` (`+amount` ke `member:<id>`, `-amount` ke `holding`).
    pub fn bill_payment(member_id: impl Into<String>, amount: i64) -> Result<Self, LedgerError> {
        if amount <= 0 {
            return Err(LedgerError::ZeroAmountEntry {
                account: "bill_payment".into(),
            });
        }
        Self::new(
            LedgerTxnKind::BillPayment,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Member(member_id.into()),
                    amount,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount: -amount,
                },
            ],
            None,
            None,
        )
    }

    /// Builder transaksi `reimbursement` (`-amount` ke `member:<id>`, `+amount` ke `holding`).
    pub fn reimbursement(member_id: impl Into<String>, amount: i64) -> Result<Self, LedgerError> {
        if amount <= 0 {
            return Err(LedgerError::ZeroAmountEntry {
                account: "reimbursement".into(),
            });
        }
        Self::new(
            LedgerTxnKind::Reimbursement,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Member(member_id.into()),
                    amount: -amount,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount,
                },
            ],
            None,
            None,
        )
    }

    /// Builder transaksi `kas_income` (`+amount` ke `kas`, `-amount` ke `holding`, wajib `reason`).
    /// Digunakan untuk mencatat saldo kas awal (mis. migrasi Google Sheet) atau pemasukan kas tambahan.
    pub fn kas_income(amount: i64, reason: impl Into<String>) -> Result<Self, LedgerError> {
        if amount <= 0 {
            return Err(LedgerError::ZeroAmountEntry {
                account: "kas_income".into(),
            });
        }
        Self::new(
            LedgerTxnKind::KasIncome,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Kas,
                    amount,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount: -amount,
                },
            ],
            None,
            Some(reason.into()),
        )
    }

    /// Builder transaksi `kas_expense` (`-amount` ke `kas`, `+amount` ke `holding`, wajib `reason`).
    pub fn kas_expense(amount: i64, reason: impl Into<String>) -> Result<Self, LedgerError> {
        if amount <= 0 {
            return Err(LedgerError::ZeroAmountEntry {
                account: "kas_expense".into(),
            });
        }
        Self::new(
            LedgerTxnKind::KasExpense,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Kas,
                    amount: -amount,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount,
                },
            ],
            None,
            Some(reason.into()),
        )
    }

    /// Builder transaksi `reversal` (membalik tanda 100% seluruh entri asal, wajib `reason`).
    pub fn reversal_of(
        original_txn_id: impl Into<String>,
        original_entries: &[(String, i64)],
        reason: impl Into<String>,
    ) -> Result<Self, LedgerError> {
        let mut flipped = Vec::with_capacity(original_entries.len());
        for (acct_key, amt) in original_entries {
            let account = if acct_key == "kas" {
                LedgerAccount::Kas
            } else if acct_key == "holding" {
                LedgerAccount::Holding
            } else if let Some(mid) = acct_key.strip_prefix("member:") {
                LedgerAccount::Member(mid.to_string())
            } else {
                return Err(LedgerError::ZeroAmountEntry {
                    account: acct_key.clone(),
                });
            };
            let neg = amt.checked_neg().ok_or(LedgerError::Money(
                MoneyError::ExceedsD1SafeInt { amount: *amt },
            ))?;
            flipped.push(LedgerEntryDraft {
                account,
                amount: neg,
            });
        }
        Self::new(
            LedgerTxnKind::Reversal,
            flipped,
            Some(original_txn_id.into()),
            Some(reason.into()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_balanced_three_account_txn() {
        let txn = BalancedLedgerTxn::new(
            LedgerTxnKind::SessionIssue,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Member("raka".into()),
                    amount: 66_000,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Member("andi".into()),
                    amount: -34_000,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Member("budi".into()),
                    amount: -34_000,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Kas,
                    amount: 2_000,
                },
            ],
            None,
            None,
        );
        assert!(txn.is_ok());
    }

    #[test]
    fn rejects_unbalanced_or_missing_reason_reversal() {
        let unbalanced = BalancedLedgerTxn::new(
            LedgerTxnKind::BillPayment,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Member("andi".into()),
                    amount: 34_000,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount: -30_000,
                },
            ],
            None,
            None,
        );
        assert_eq!(unbalanced, Err(LedgerError::Unbalanced { sum: 4_000 }));

        let no_reason = BalancedLedgerTxn::new(
            LedgerTxnKind::Reversal,
            vec![
                LedgerEntryDraft {
                    account: LedgerAccount::Member("andi".into()),
                    amount: -34_000,
                },
                LedgerEntryDraft {
                    account: LedgerAccount::Holding,
                    amount: 34_000,
                },
            ],
            Some("txn_1".into()),
            Some("   ".into()),
        );
        assert_eq!(
            no_reason,
            Err(LedgerError::MissingReason {
                kind: LedgerTxnKind::Reversal
            })
        );
    }

    #[test]
    fn builder_helpers_produce_balanced_transactions() {
        let pay = BalancedLedgerTxn::bill_payment("m_andi", 45_000).unwrap();
        assert_eq!(pay.kind(), LedgerTxnKind::BillPayment);
        assert_eq!(pay.entries()[0].amount, 45_000);
        assert_eq!(pay.entries()[1].amount, -45_000);

        let reimb = BalancedLedgerTxn::reimbursement("m_raka", 120_000).unwrap();
        assert_eq!(reimb.kind(), LedgerTxnKind::Reimbursement);
        assert_eq!(reimb.entries()[0].amount, -120_000);
        assert_eq!(reimb.entries()[1].amount, 120_000);

        let kas_exp = BalancedLedgerTxn::kas_expense(30_000, "Beli bola futsal").unwrap();
        assert_eq!(kas_exp.kind(), LedgerTxnKind::KasExpense);
        assert_eq!(kas_exp.entries()[0].amount, -30_000);
        assert_eq!(kas_exp.entries()[1].amount, 30_000);

        let rev = BalancedLedgerTxn::reversal_of(
            "txn_pay_1",
            &[
                ("member:m_andi".into(), 45_000),
                ("holding".into(), -45_000),
            ],
            "Salah input nominal",
        )
        .unwrap();
        assert_eq!(rev.kind(), LedgerTxnKind::Reversal);
        assert_eq!(rev.reverses_txn_id(), Some("txn_pay_1"));
        assert_eq!(rev.entries()[0].amount, -45_000);
        assert_eq!(rev.entries()[1].amount, 45_000);
    }
}
