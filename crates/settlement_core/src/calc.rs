//! Mesin kalkulasi patungan deterministik 100% integer Rupiah tanpa floating-point (`PP-CALC-01`).
//!
//! Aturan inti (lihat `issues/0005-aturan-mesin-kalkulasi-settlement-core.md`):
//! - Bobot porsi disimpan dalam `weight_centi` (`1,00x = 100`, minimum `1`).
//! - Akumulasi lintas `CostItem` memakai pecahan rasional eksak `(num: i128, den: i128)`
//!   sebelum dibulatkan ke atas (`ceil`) satu kali ke `rounding_unit ∈ {1, 100, 500, 1000}`.
//! - `Custom Share` (`custom_amount`) = Total Final Sesi (tidak dibulatkan, dikecualikan dari `subset`).
//! - Penalang (`Payer`) tidak wajib `is_billed = true`.
//! - `amount_due = share - min(share, max(0, prior_balance) + talangan_sesi_ini)`.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::ledger::{BalancedLedgerTxn, LedgerAccount, LedgerEntryDraft, LedgerError, LedgerTxnKind};
use crate::money::{encode_rupiah_for_d1, MoneyError};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CostScope {
    All,
    Subset,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CostItemInput {
    pub id: String,
    pub category: String,
    pub label: String,
    pub quantity: i64,
    pub unit_price: i64,
    pub paid_by_member_id: String,
    pub scope: CostScope,
    /// Diisi hanya ketika `scope == CostScope::Subset`.
    pub subset_member_ids: Vec<String>,
}

impl CostItemInput {
    pub fn total_amount(&self) -> Result<i64, CalcError> {
        if self.quantity < 1 {
            return Err(CalcError::InvalidCostItemQuantity {
                item_id: self.id.clone(),
                quantity: self.quantity,
            });
        }
        if self.unit_price < 0 {
            return Err(CalcError::NegativeUnitPrice {
                item_id: self.id.clone(),
                unit_price: self.unit_price,
            });
        }
        let total = self
            .quantity
            .checked_mul(self.unit_price)
            .ok_or(CalcError::ArithmeticOverflow)?;
        encode_rupiah_for_d1(total).map_err(CalcError::Money)?;
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantInput {
    pub member_id: String,
    pub is_billed: bool,
    /// Bobot porsi perseratus (`1,00x = 100`). Wajib `>= 1` bagi peserta non-kustom yang `is_billed`.
    pub weight_centi: i64,
    /// Biaya Kustom opsional (`Custom Share`) sebagai total final sesi dalam Rupiah integer.
    pub custom_amount: Option<i64>,
    /// Saldo ledger anggota sebelum sesi ini diterbitkan (`< 0` utang lama, `> 0` kredit lama).
    pub prior_balance: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionCalcInput {
    pub rounding_unit: i64,
    pub participants: Vec<ParticipantInput>,
    pub cost_items: Vec<CostItemInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParticipantShareResult {
    pub member_id: String,
    pub is_billed: bool,
    pub is_custom: bool,
    pub share: i64,
    pub talangan_in_session: i64,
    pub prior_balance: i64,
    pub credit_applied: i64,
    pub amount_due: i64,
    /// Proyeksi saldo ledger sesudah sesi ini diterbitkan: `prior_balance + talangan - share`.
    pub projected_balance: i64,
    /// Kelebihan talangan sesi ini di atas `share`: `max(0, talangan_in_session - share)`.
    /// Digunakan untuk rekonsiliasi FIFO ke `Bill` lama yang masih terbuka.
    pub session_excess_talangan: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionPreviewResult {
    pub total_cost: i64,
    pub total_billed_shares: i64,
    pub kas_delta: i64,
    pub category_totals: BTreeMap<String, i64>,
    pub participants: Vec<ParticipantShareResult>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CalcError {
    InvalidRoundingUnit { unit: i64 },
    ZeroTotalCost,
    NoBilledParticipants,
    InvalidCostItemQuantity { item_id: String, quantity: i64 },
    NegativeUnitPrice { item_id: String, unit_price: i64 },
    InvalidWeight { member_id: String, weight_centi: i64 },
    NegativeCustomAmount { member_id: String, custom_amount: i64 },
    CustomShareInSubset { item_id: String, member_id: String },
    EmptyCostItemScope { item_id: String },
    CustomShareExceedsCommonPool { custom_total: i64, common_pool: i64 },
    CustomShareUnderfunded { custom_total: i64, total_cost: i64 },
    ArithmeticOverflow,
    Money(MoneyError),
}

impl std::fmt::Display for CalcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CalcError::InvalidRoundingUnit { unit } => {
                write!(f, "satuan pembulatan {unit} tidak valid (pilih 1, 100, 500, atau 1000)")
            }
            CalcError::ZeroTotalCost => write!(f, "total biaya sesi harus lebih dari Rp0"),
            CalcError::NoBilledParticipants => {
                write!(f, "minimal 1 peserta harus ikut patungan")
            }
            CalcError::InvalidCostItemQuantity { item_id, quantity } => {
                write!(f, "jumlah item {item_id} ({quantity}) minimal 1")
            }
            CalcError::NegativeUnitPrice { item_id, .. } => {
                write!(f, "harga satuan item {item_id} tidak boleh negatif")
            }
            CalcError::InvalidWeight {
                member_id,
                weight_centi,
            } => write!(
                f,
                "bobot peserta {member_id} ({weight_centi}) harus lebih dari 0"
            ),
            CalcError::NegativeCustomAmount {
                member_id,
                custom_amount,
            } => write!(
                f,
                "biaya kustom peserta {member_id} ({custom_amount}) tidak boleh negatif"
            ),
            CalcError::CustomShareInSubset { item_id, member_id } => write!(
                f,
                "peserta {member_id} memakai Biaya Kustom sehingga tidak bisa dimasukkan ke pos sebagian ({item_id})"
            ),
            CalcError::EmptyCostItemScope { item_id } => {
                write!(f, "pos biaya {item_id} harus memiliki minimal 1 penanggung non-kustom yang ikut patungan")
            }
            CalcError::CustomShareExceedsCommonPool {
                custom_total,
                common_pool,
            } => write!(
                f,
                "total biaya kustom (Rp{custom_total}) melebihi total pos umum (Rp{common_pool})"
            ),
            CalcError::CustomShareUnderfunded {
                custom_total,
                total_cost,
            } => write!(
                f,
                "total biaya kustom (Rp{custom_total}) lebih kecil dari total biaya sesi (Rp{total_cost})"
            ),
            CalcError::ArithmeticOverflow => write!(f, "terjadi overflow perhitungan nominal"),
            CalcError::Money(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for CalcError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rational {
    num: i128,
    den: i128,
}

impl Rational {
    fn zero() -> Self {
        Self { num: 0, den: 1 }
    }

    fn add_fraction(self, num: i128, den: i128) -> Result<Self, CalcError> {
        debug_assert!(den > 0);
        if num == 0 {
            return Ok(self);
        }
        let g_add = gcd(num.unsigned_abs(), den.unsigned_abs()) as i128;
        let rn = num / g_add;
        let rd = den / g_add;

        let g_den = gcd(self.den.unsigned_abs(), rd.unsigned_abs()) as i128;
        let lhs = self
            .num
            .checked_mul(rd / g_den)
            .ok_or(CalcError::ArithmeticOverflow)?;
        let rhs = rn
            .checked_mul(self.den / g_den)
            .ok_or(CalcError::ArithmeticOverflow)?;
        let new_num = lhs.checked_add(rhs).ok_or(CalcError::ArithmeticOverflow)?;
        let new_den = (self.den / g_den)
            .checked_mul(rd)
            .ok_or(CalcError::ArithmeticOverflow)?;

        if new_num == 0 {
            return Ok(Self::zero());
        }
        let g_final = gcd(new_num.unsigned_abs(), new_den.unsigned_abs()) as i128;
        Ok(Self {
            num: new_num / g_final,
            den: new_den / g_final,
        })
    }

    fn ceil_to_unit(self, unit: i64) -> Result<i64, CalcError> {
        if self.num <= 0 {
            return Ok(0);
        }
        let scaled_den = self
            .den
            .checked_mul(unit as i128)
            .ok_or(CalcError::ArithmeticOverflow)?;
        let blocks = (self
            .num
            .checked_add(scaled_den - 1)
            .ok_or(CalcError::ArithmeticOverflow)?)
            / scaled_den;
        let rounded = blocks
            .checked_mul(unit as i128)
            .ok_or(CalcError::ArithmeticOverflow)?;
        let as_i64 = i64::try_from(rounded).map_err(|_| CalcError::ArithmeticOverflow)?;
        encode_rupiah_for_d1(as_i64).map_err(CalcError::Money)?;
        Ok(as_i64)
    }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

/// Menghitung pratinjau pembagian biaya sesi secara deterministik tanpa floating-point.
pub fn preview_session(input: &SessionCalcInput) -> Result<SessionPreviewResult, CalcError> {
    if !matches!(input.rounding_unit, 1 | 100 | 500 | 1000) {
        return Err(CalcError::InvalidRoundingUnit {
            unit: input.rounding_unit,
        });
    }

    // 1. Validasi peserta & klasifikasi billed (custom vs non-custom)
    let mut participants_by_id: BTreeMap<String, &ParticipantInput> = BTreeMap::new();
    let mut non_custom_billed: Vec<&ParticipantInput> = Vec::new();
    let mut custom_billed: Vec<&ParticipantInput> = Vec::new();
    let mut custom_ids: BTreeSet<String> = BTreeSet::new();
    let mut total_custom_amount: i128 = 0;

    for p in &input.participants {
        participants_by_id.insert(p.member_id.clone(), p);
        if !p.is_billed {
            continue;
        }
        if let Some(ca) = p.custom_amount {
            if ca < 0 {
                return Err(CalcError::NegativeCustomAmount {
                    member_id: p.member_id.clone(),
                    custom_amount: ca,
                });
            }
            encode_rupiah_for_d1(ca).map_err(CalcError::Money)?;
            total_custom_amount += ca as i128;
            custom_billed.push(p);
            custom_ids.insert(p.member_id.clone());
        } else {
            if p.weight_centi < 1 {
                return Err(CalcError::InvalidWeight {
                    member_id: p.member_id.clone(),
                    weight_centi: p.weight_centi,
                });
            }
            non_custom_billed.push(p);
        }
    }

    if non_custom_billed.is_empty() && custom_billed.is_empty() {
        return Err(CalcError::NoBilledParticipants);
    }

    // 2. Validasi seluruh pos biaya, hitung total biaya, pool `all`, rekap kategori, & talangan per penalang
    let mut total_cost: i128 = 0;
    let mut total_all_pool: i128 = 0;
    let mut category_totals: BTreeMap<String, i64> = BTreeMap::new();
    let mut talangan_by_member: BTreeMap<String, i64> = BTreeMap::new();
    let mut subset_items: Vec<(&CostItemInput, i64, Vec<&ParticipantInput>)> = Vec::new();

    for item in &input.cost_items {
        let item_total = item.total_amount()?;
        total_cost += item_total as i128;

        let cat_entry = category_totals.entry(item.category.clone()).or_insert(0);
        *cat_entry = cat_entry
            .checked_add(item_total)
            .ok_or(CalcError::ArithmeticOverflow)?;

        let pay_entry = talangan_by_member
            .entry(item.paid_by_member_id.clone())
            .or_insert(0);
        *pay_entry = pay_entry
            .checked_add(item_total)
            .ok_or(CalcError::ArithmeticOverflow)?;

        match item.scope {
            CostScope::All => {
                total_all_pool += item_total as i128;
            }
            CostScope::Subset => {
                // Pastikan tidak ada peserta berkustom di pos subset & minimal 1 penanggung non-kustom billed
                let mut seen = BTreeSet::new();
                let mut bearers = Vec::new();
                for mid in &item.subset_member_ids {
                    if !seen.insert(mid.as_str()) {
                        continue;
                    }
                    if custom_ids.contains(mid) {
                        return Err(CalcError::CustomShareInSubset {
                            item_id: item.id.clone(),
                            member_id: mid.clone(),
                        });
                    }
                    if let Some(p) = participants_by_id.get(mid) {
                        if p.is_billed && p.custom_amount.is_none() {
                            bearers.push(*p);
                        }
                    }
                }
                if bearers.is_empty() {
                    return Err(CalcError::EmptyCostItemScope {
                        item_id: item.id.clone(),
                    });
                }
                subset_items.push((item, item_total, bearers));
            }
        }
    }

    if total_cost <= 0 {
        return Err(CalcError::ZeroTotalCost);
    }
    let total_cost_i64 = i64::try_from(total_cost).map_err(|_| CalcError::ArithmeticOverflow)?;
    encode_rupiah_for_d1(total_cost_i64).map_err(CalcError::Money)?;

    // 3. Validasi interaksi Custom Share vs pool `all` vs total biaya
    let mut raw_shares: BTreeMap<String, Rational> = BTreeMap::new();
    for p in &non_custom_billed {
        raw_shares.insert(p.member_id.clone(), Rational::zero());
    }

    if non_custom_billed.is_empty() {
        // Semua peserta billed memakai Custom Share: wajib total_custom >= total_cost (dan tidak ada subset)
        if total_custom_amount < total_cost {
            return Err(CalcError::CustomShareUnderfunded {
                custom_total: total_custom_amount as i64,
                total_cost: total_cost_i64,
            });
        }
    } else {
        // Ada peserta non-kustom: wajib total_custom <= pool `all`
        if total_custom_amount > total_all_pool {
            return Err(CalcError::CustomShareExceedsCommonPool {
                custom_total: total_custom_amount as i64,
                common_pool: total_all_pool as i64,
            });
        }

        let sisa_all = total_all_pool - total_custom_amount;
        let total_non_custom_weight: i128 = non_custom_billed
            .iter()
            .map(|p| p.weight_centi as i128)
            .sum();

        if sisa_all > 0 {
            for p in &non_custom_billed {
                let cur = raw_shares[&p.member_id];
                let num = sisa_all
                    .checked_mul(p.weight_centi as i128)
                    .ok_or(CalcError::ArithmeticOverflow)?;
                raw_shares.insert(
                    p.member_id.clone(),
                    cur.add_fraction(num, total_non_custom_weight)?,
                );
            }
        }

        // Bagi setiap pos `subset` ke penanggung non-kustomnya sesuai bobot
        for (_, item_total, bearers) in &subset_items {
            let sub_weight: i128 = bearers.iter().map(|p| p.weight_centi as i128).sum();
            for p in bearers {
                let cur = raw_shares[&p.member_id];
                let num = (*item_total as i128)
                    .checked_mul(p.weight_centi as i128)
                    .ok_or(CalcError::ArithmeticOverflow)?;
                raw_shares.insert(p.member_id.clone(), cur.add_fraction(num, sub_weight)?);
            }
        }
    }

    // 4. Pembulatan satu kali per peserta non-kustom + bangun hasil peserta (termasuk penalang non-billed!)
    let mut member_order: Vec<String> = Vec::new();
    let mut seen_members: BTreeSet<String> = BTreeSet::new();
    for p in &input.participants {
        if seen_members.insert(p.member_id.clone()) {
            member_order.push(p.member_id.clone());
        }
    }
    for payer_id in talangan_by_member.keys() {
        if seen_members.insert(payer_id.clone()) {
            member_order.push(payer_id.clone());
        }
    }

    let mut total_billed_shares: i128 = 0;
    let mut results = Vec::with_capacity(member_order.len());

    for mid in member_order {
        let p_opt = participants_by_id.get(&mid).copied();
        let is_billed = p_opt.map(|p| p.is_billed).unwrap_or(false);
        let prior_balance = p_opt.map(|p| p.prior_balance).unwrap_or(0);
        let custom_opt = p_opt.and_then(|p| if p.is_billed { p.custom_amount } else { None });
        let talangan = talangan_by_member.get(&mid).copied().unwrap_or(0);

        let (share, is_custom) = if !is_billed {
            (0_i64, false)
        } else if let Some(ca) = custom_opt {
            (ca, true)
        } else {
            let rat = raw_shares.get(&mid).copied().unwrap_or_else(Rational::zero);
            (rat.ceil_to_unit(input.rounding_unit)?, false)
        };

        total_billed_shares += share as i128;

        let offset_available = prior_balance.max(0).saturating_add(talangan);
        let credit_applied = share.min(offset_available);
        let amount_due = share - credit_applied;
        let projected_balance = prior_balance
            .checked_add(talangan)
            .and_then(|v| v.checked_sub(share))
            .ok_or(CalcError::ArithmeticOverflow)?;
        let session_excess_talangan = (talangan - share).max(0);

        results.push(ParticipantShareResult {
            member_id: mid,
            is_billed,
            is_custom,
            share,
            talangan_in_session: talangan,
            prior_balance,
            credit_applied,
            amount_due,
            projected_balance,
            session_excess_talangan,
        });
    }

    let total_billed_i64 =
        i64::try_from(total_billed_shares).map_err(|_| CalcError::ArithmeticOverflow)?;
    let kas_delta = total_billed_i64 - total_cost_i64;
    debug_assert!(kas_delta >= 0);

    Ok(SessionPreviewResult {
        total_cost: total_cost_i64,
        total_billed_shares: total_billed_i64,
        kas_delta,
        category_totals,
        participants: results,
    })
}

/// Menghasilkan transaksi double-entry terverifikasi (`SUM = 0`) untuk penerbitan tagihan sesi (`session_issue`).
/// Entri bernilai 0 dilewati agar sesuai constraint `CHECK (amount != 0)`.
pub fn build_session_issue_ledger_txn(
    preview: &SessionPreviewResult,
) -> Result<BalancedLedgerTxn, LedgerError> {
    let mut entries: Vec<LedgerEntryDraft> = Vec::new();

    for p in &preview.participants {
        // Gabungkan efek bersih per anggota (+talangan - share) ATAU catat terpisah bila keduanya > 0
        // Mencatat terpisah (-share & +talangan) menjaga keterbacaan buku kas kronologis
        if p.share > 0 {
            entries.push(LedgerEntryDraft {
                account: LedgerAccount::Member(p.member_id.clone()),
                amount: -p.share,
            });
        }
        if p.talangan_in_session > 0 {
            entries.push(LedgerEntryDraft {
                account: LedgerAccount::Member(p.member_id.clone()),
                amount: p.talangan_in_session,
            });
        }
    }

    if preview.kas_delta > 0 {
        entries.push(LedgerEntryDraft {
            account: LedgerAccount::Kas,
            amount: preview.kas_delta,
        });
    }

    BalancedLedgerTxn::new(LedgerTxnKind::SessionIssue, entries, None, None)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPriorBill {
    pub bill_id: String,
    pub remaining_due: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoAllocation {
    pub target_bill_id: String,
    pub amount: i64,
}

/// Menghitung alokasi FIFO kelebihan talangan sesi baru (`session_excess_talangan`)
/// untuk melunasi sebagian/penuh `Bill` lama milik anggota yang sama (urutan tertua).
pub fn compute_fifo_allocations(
    excess_talangan: i64,
    oldest_open_bills: &[OpenPriorBill],
) -> Vec<FifoAllocation> {
    let mut remaining_excess = excess_talangan.max(0);
    let mut out = Vec::new();
    for bill in oldest_open_bills {
        if remaining_excess <= 0 {
            break;
        }
        if bill.remaining_due <= 0 {
            continue;
        }
        let alloc = remaining_excess.min(bill.remaining_due);
        out.push(FifoAllocation {
            target_bill_id: bill.bill_id.clone(),
            amount: alloc,
        });
        remaining_excess -= alloc;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn regular(id: &str) -> ParticipantInput {
        ParticipantInput {
            member_id: id.into(),
            is_billed: true,
            weight_centi: 100,
            custom_amount: None,
            prior_balance: 0,
        }
    }

    fn find_p<'a>(res: &'a SessionPreviewResult, id: &str) -> &'a ParticipantShareResult {
        res.participants
            .iter()
            .find(|p| p.member_id == id)
            .expect("participant present")
    }

    /// GC-1 — Futsal Rutin (`all` + `subset`, `rounding = 1.000`)
    #[test]
    fn gc1_futsal_all_and_subset() {
        let participants: Vec<ParticipantInput> =
            (1..=10).map(|i| regular(&format!("A{i}"))).collect();
        let input = SessionCalcInput {
            rounding_unit: 1000,
            participants,
            cost_items: vec![
                CostItemInput {
                    id: "c1".into(),
                    category: "Lapangan".into(),
                    label: "Sewa lapangan".into(),
                    quantity: 1,
                    unit_price: 350_000,
                    paid_by_member_id: "A1".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
                CostItemInput {
                    id: "c2".into(),
                    category: "Wasit".into(),
                    label: "Wasit".into(),
                    quantity: 1,
                    unit_price: 100_000,
                    paid_by_member_id: "A2".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
                CostItemInput {
                    id: "c3".into(),
                    category: "Minum".into(),
                    label: "Air & isotonik".into(),
                    quantity: 1,
                    unit_price: 60_000,
                    paid_by_member_id: "A3".into(),
                    scope: CostScope::Subset,
                    subset_member_ids: (1..=6).map(|i| format!("A{i}")).collect(),
                },
            ],
        };

        let res = preview_session(&input).unwrap();
        assert_eq!(res.total_cost, 510_000);
        assert_eq!(res.total_billed_shares, 510_000);
        assert_eq!(res.kas_delta, 0);

        for i in 1..=6 {
            assert_eq!(find_p(&res, &format!("A{i}")).share, 55_000);
        }
        for i in 7..=10 {
            assert_eq!(find_p(&res, &format!("A{i}")).share, 45_000);
        }

        assert_eq!(find_p(&res, "A1").amount_due, 0);
        assert_eq!(find_p(&res, "A1").projected_balance, 295_000);
        assert_eq!(find_p(&res, "A2").amount_due, 0);
        assert_eq!(find_p(&res, "A2").projected_balance, 45_000);
        assert_eq!(find_p(&res, "A3").amount_due, 0);
        assert_eq!(find_p(&res, "A3").projected_balance, 5_000);
        assert_eq!(find_p(&res, "A4").amount_due, 55_000);
        assert_eq!(find_p(&res, "A10").amount_due, 45_000);

        assert!(build_session_issue_ledger_txn(&res).is_ok());
    }

    /// GC-2a & GC-2b — Anti double-rounding & pembulatan ke atas ke `kas`
    #[test]
    fn gc2_anti_double_rounding_and_kas_surplus() {
        // 2a: 100k/3 + 50k/3 = 50k tepat (bukan 51k!)
        let input_2a = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![regular("P1"), regular("P2"), regular("P3")],
            cost_items: vec![
                CostItemInput {
                    id: "c1".into(),
                    category: "Lapangan".into(),
                    label: "Pos 1".into(),
                    quantity: 1,
                    unit_price: 100_000,
                    paid_by_member_id: "P1".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
                CostItemInput {
                    id: "c2".into(),
                    category: "Minum".into(),
                    label: "Pos 2".into(),
                    quantity: 1,
                    unit_price: 50_000,
                    paid_by_member_id: "P1".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
            ],
        };
        let res_2a = preview_session(&input_2a).unwrap();
        assert_eq!(find_p(&res_2a, "P1").share, 50_000);
        assert_eq!(res_2a.kas_delta, 0);

        // 2b: 100k/3 = 33.333,33 -> ceil(1000) = 34.000, kas = +2.000
        let input_2b = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![regular("P1"), regular("P2"), regular("P3")],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "Lapangan".into(),
                label: "Lapangan".into(),
                quantity: 1,
                unit_price: 100_000,
                paid_by_member_id: "P1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        let res_2b = preview_session(&input_2b).unwrap();
        assert_eq!(find_p(&res_2b, "P1").share, 34_000);
        assert_eq!(find_p(&res_2b, "P2").share, 34_000);
        assert_eq!(find_p(&res_2b, "P3").share, 34_000);
        assert_eq!(res_2b.total_billed_shares, 102_000);
        assert_eq!(res_2b.kas_delta, 2_000);
        assert_eq!(find_p(&res_2b, "P1").projected_balance, 66_000);

        let txn = build_session_issue_ledger_txn(&res_2b).unwrap();
        assert_eq!(txn.entries().iter().map(|e| e.amount as i128).sum::<i128>(), 0);
    }

    /// GC-3 — Liburan Vila (bobot 2,00x + Custom Share + subset + qty x unit_price, rounding 500)
    #[test]
    fn gc3_liburan_vila_mixed_rules() {
        let input = SessionCalcInput {
            rounding_unit: 500,
            participants: vec![
                regular("Andi"),
                ParticipantInput {
                    member_id: "Budi".into(),
                    is_billed: true,
                    weight_centi: 200,
                    custom_amount: None,
                    prior_balance: 0,
                },
                regular("Citra"),
                ParticipantInput {
                    member_id: "Dedi".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(150_000),
                    prior_balance: 0,
                },
            ],
            cost_items: vec![
                CostItemInput {
                    id: "vila".into(),
                    category: "Penginapan".into(),
                    label: "Sewa Vila".into(),
                    quantity: 1,
                    unit_price: 1_000_000,
                    paid_by_member_id: "Budi".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
                CostItemInput {
                    id: "air".into(),
                    category: "Logistik".into(),
                    label: "Air Galon".into(),
                    quantity: 4,
                    unit_price: 25_000,
                    paid_by_member_id: "Andi".into(),
                    scope: CostScope::All,
                    subset_member_ids: vec![],
                },
                CostItemInput {
                    id: "kopi".into(),
                    category: "Logistik".into(),
                    label: "Kopi Spesial".into(),
                    quantity: 1,
                    unit_price: 90_000,
                    paid_by_member_id: "Citra".into(),
                    scope: CostScope::Subset,
                    subset_member_ids: vec!["Andi".into(), "Citra".into()],
                },
            ],
        };

        let res = preview_session(&input).unwrap();
        assert_eq!(res.total_cost, 1_190_000);
        assert_eq!(res.kas_delta, 0);

        assert_eq!(find_p(&res, "Dedi").share, 150_000);
        assert_eq!(find_p(&res, "Dedi").amount_due, 150_000);

        assert_eq!(find_p(&res, "Budi").share, 475_000);
        assert_eq!(find_p(&res, "Budi").amount_due, 0);
        assert_eq!(find_p(&res, "Budi").projected_balance, 525_000);

        assert_eq!(find_p(&res, "Andi").share, 282_500);
        assert_eq!(find_p(&res, "Andi").amount_due, 182_500);

        assert_eq!(find_p(&res, "Citra").share, 282_500);
        assert_eq!(find_p(&res, "Citra").amount_due, 192_500);

        assert_eq!(res.category_totals.get("Logistik"), Some(&190_000));
        assert!(build_session_issue_ledger_txn(&res).is_ok());
    }

    /// GC-4 — Penalang tidak ikut patungan + kredit saldo lama + utang lama
    #[test]
    fn gc4_non_billed_payer_and_prior_balances() {
        let input = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![
                ParticipantInput {
                    member_id: "Raka".into(),
                    is_billed: false,
                    weight_centi: 100,
                    custom_amount: None,
                    prior_balance: 0,
                },
                ParticipantInput {
                    member_id: "Eko".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: None,
                    prior_balance: 60_000,
                },
                ParticipantInput {
                    member_id: "Fajar".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: None,
                    prior_balance: 20_000,
                },
                ParticipantInput {
                    member_id: "Gilang".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: None,
                    prior_balance: -30_000,
                },
                regular("Hadi"),
            ],
            cost_items: vec![CostItemInput {
                id: "lap".into(),
                category: "Lapangan".into(),
                label: "Lapangan".into(),
                quantity: 1,
                unit_price: 200_000,
                paid_by_member_id: "Raka".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };

        let res = preview_session(&input).unwrap();
        assert_eq!(find_p(&res, "Raka").share, 0);
        assert_eq!(find_p(&res, "Raka").amount_due, 0);
        assert_eq!(find_p(&res, "Raka").projected_balance, 200_000);

        assert_eq!(find_p(&res, "Eko").credit_applied, 50_000);
        assert_eq!(find_p(&res, "Eko").amount_due, 0);
        assert_eq!(find_p(&res, "Eko").projected_balance, 10_000);

        assert_eq!(find_p(&res, "Fajar").credit_applied, 20_000);
        assert_eq!(find_p(&res, "Fajar").amount_due, 30_000);

        assert_eq!(find_p(&res, "Gilang").credit_applied, 0);
        assert_eq!(find_p(&res, "Gilang").amount_due, 50_000);
        assert_eq!(find_p(&res, "Gilang").projected_balance, -80_000);

        assert_eq!(find_p(&res, "Hadi").amount_due, 50_000);
        assert!(build_session_issue_ledger_txn(&res).is_ok());
    }

    /// GC-5 — Mode semua kustom (surplus masuk kas), custom_amount = 0, & semua kasus error validasi
    #[test]
    fn gc5_all_custom_surplus_zero_custom_and_validation_errors() {
        // 5a: Semua kustom dengan surplus +50k ke kas
        let input_5a = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![
                ParticipantInput {
                    member_id: "A1".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(400_000),
                    prior_balance: 0,
                },
                ParticipantInput {
                    member_id: "A2".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(400_000),
                    prior_balance: 0,
                },
                ParticipantInput {
                    member_id: "A3".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(250_000),
                    prior_balance: 0,
                },
            ],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "Acara".into(),
                label: "Paket Acara".into(),
                quantity: 1,
                unit_price: 1_000_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        let res_5a = preview_session(&input_5a).unwrap();
        assert_eq!(res_5a.kas_delta, 50_000);
        assert!(build_session_issue_ledger_txn(&res_5a).is_ok());

        // 5b: custom_amount = 0 sah (tamu gratis)
        let input_5b = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![
                regular("A1"),
                regular("A2"),
                ParticipantInput {
                    member_id: "VIP".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(0),
                    prior_balance: 0,
                },
            ],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "Makan".into(),
                label: "Makan".into(),
                quantity: 1,
                unit_price: 100_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        let res_5b = preview_session(&input_5b).unwrap();
        assert_eq!(find_p(&res_5b, "VIP").share, 0);
        assert_eq!(find_p(&res_5b, "A1").share, 50_000);
        assert_eq!(find_p(&res_5b, "A2").share, 50_000);

        // 5c: Underfunded
        let mut underfunded = input_5a.clone();
        underfunded.participants[2].custom_amount = Some(150_000);
        assert_eq!(
            preview_session(&underfunded),
            Err(CalcError::CustomShareUnderfunded {
                custom_total: 950_000,
                total_cost: 1_000_000,
            })
        );

        // 5c: ExceedsCommonPool
        let exceeds = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![
                regular("A1"),
                ParticipantInput {
                    member_id: "A2".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(120_000),
                    prior_balance: 0,
                },
            ],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "Makan".into(),
                label: "Makan".into(),
                quantity: 1,
                unit_price: 100_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        assert_eq!(
            preview_session(&exceeds),
            Err(CalcError::CustomShareExceedsCommonPool {
                custom_total: 120_000,
                common_pool: 100_000,
            })
        );

        // 5c: CustomShareInSubset & EmptyCostItemScope
        let custom_in_subset = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![
                regular("A1"),
                ParticipantInput {
                    member_id: "Dedi".into(),
                    is_billed: true,
                    weight_centi: 100,
                    custom_amount: Some(50_000),
                    prior_balance: 0,
                },
            ],
            cost_items: vec![CostItemInput {
                id: "kopi".into(),
                category: "Minum".into(),
                label: "Kopi".into(),
                quantity: 1,
                unit_price: 60_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::Subset,
                subset_member_ids: vec!["Dedi".into()],
            }],
        };
        assert_eq!(
            preview_session(&custom_in_subset),
            Err(CalcError::CustomShareInSubset {
                item_id: "kopi".into(),
                member_id: "Dedi".into(),
            })
        );

        let empty_subset = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![regular("A1")],
            cost_items: vec![CostItemInput {
                id: "kopi".into(),
                category: "Minum".into(),
                label: "Kopi".into(),
                quantity: 1,
                unit_price: 60_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::Subset,
                subset_member_ids: vec![],
            }],
        };
        assert_eq!(
            preview_session(&empty_subset),
            Err(CalcError::EmptyCostItemScope {
                item_id: "kopi".into(),
            })
        );
    }

    #[test]
    fn rejects_invalid_weight_negative_custom_and_bad_rounding() {
        let bad_weight = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![ParticipantInput {
                member_id: "A1".into(),
                is_billed: true,
                weight_centi: 0,
                custom_amount: None,
                prior_balance: 0,
            }],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "X".into(),
                label: "X".into(),
                quantity: 1,
                unit_price: 10_000,
                paid_by_member_id: "A1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        assert!(matches!(
            preview_session(&bad_weight),
            Err(CalcError::InvalidWeight { .. })
        ));

        let neg_custom = SessionCalcInput {
            rounding_unit: 1000,
            participants: vec![ParticipantInput {
                member_id: "A1".into(),
                is_billed: true,
                weight_centi: 100,
                custom_amount: Some(-5_000),
                prior_balance: 0,
            }],
            cost_items: bad_weight.cost_items.clone(),
        };
        assert!(matches!(
            preview_session(&neg_custom),
            Err(CalcError::NegativeCustomAmount { .. })
        ));

        let bad_round = SessionCalcInput {
            rounding_unit: 250,
            participants: vec![regular("A1")],
            cost_items: bad_weight.cost_items,
        };
        assert_eq!(
            preview_session(&bad_round),
            Err(CalcError::InvalidRoundingUnit { unit: 250 })
        );
    }

    #[test]
    fn rounding_unit_1_and_100_preserve_fairness_without_negative_kas() {
        let input = SessionCalcInput {
            rounding_unit: 1,
            participants: vec![regular("P1"), regular("P2"), regular("P3")],
            cost_items: vec![CostItemInput {
                id: "c1".into(),
                category: "Makan".into(),
                label: "Nasi".into(),
                quantity: 1,
                unit_price: 100_000,
                paid_by_member_id: "P1".into(),
                scope: CostScope::All,
                subset_member_ids: vec![],
            }],
        };
        let res = preview_session(&input).unwrap();
        assert_eq!(find_p(&res, "P1").share, 33_334);
        assert_eq!(res.kas_delta, 2);
        assert!(build_session_issue_ledger_txn(&res).is_ok());
    }

    #[test]
    fn computes_fifo_allocations_in_oldest_order() {
        let bills = vec![
            OpenPriorBill {
                bill_id: "bill_1".into(),
                remaining_due: 50_000,
            },
            OpenPriorBill {
                bill_id: "bill_2".into(),
                remaining_due: 40_000,
            },
        ];
        // Gilang excess talangan = 55.000 -> tutup penuh bill_1 (50k) & 5k di bill_2
        let allocs = compute_fifo_allocations(55_000, &bills);
        assert_eq!(
            allocs,
            vec![
                FifoAllocation {
                    target_bill_id: "bill_1".into(),
                    amount: 50_000,
                },
                FifoAllocation {
                    target_bill_id: "bill_2".into(),
                    amount: 5_000,
                },
            ]
        );
    }
}
