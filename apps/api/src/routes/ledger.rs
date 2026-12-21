//! Endpoint Buku Kas 3-Akun: Saldo Langsung (`PP-LDG-01`), Riwayat Ledger (`PP-LDG-01`),
//! dan Koreksi / Reversal (`PP-LDG-02`).

use std::collections::BTreeMap;
use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use settlement_core::ledger::BalancedLedgerTxn;
use worker::{D1Database, Env};

use crate::{
    authz::{require_auth_user, require_csrf_origin, require_group_host},
    db::{bind_rupiah, new_id, now_iso8601_utc},
    error::{ok_json, ApiEnvelope, ApiError},
};

fn d1_rupiah_js(amount: i64) -> Result<worker::wasm_bindgen::JsValue, ApiError> {
    match bind_rupiah(amount)? {
        worker::d1::D1Type::Integer(v) => Ok(v.into()),
        worker::d1::D1Type::Real(v) => Ok(v.into()),
        _ => Ok(0i32.into()),
    }
}

pub fn format_rupiah_id(amount: i64) -> String {
    let abs = amount.unsigned_abs().to_string();
    let mut out = String::with_capacity(abs.len() + abs.len() / 3);
    for (idx, ch) in abs.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push('.');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if amount < 0 {
        format!("-Rp {formatted}")
    } else {
        format!("Rp {formatted}")
    }
}

#[derive(Debug, Deserialize)]
struct AccountBalanceRow {
    account: String,
    balance: i64,
}

#[derive(Debug, Deserialize)]
struct MemberInfoRow {
    id: String,
    display_name: String,
    role: String,
    is_active: i64,
}

#[derive(Debug, Deserialize)]
struct OpenBillAggRow {
    member_id: String,
    open_count: i64,
    open_remaining: i64,
}

#[derive(Debug, Serialize)]
pub struct MemberBalanceSummary {
    pub member_id: String,
    pub display_name: String,
    pub role: String,
    pub is_active: bool,
    pub balance: i64,
    pub open_bills_count: i64,
    pub open_bills_remaining: i64,
}

#[derive(Debug, Serialize)]
pub struct GroupBalancesPayload {
    pub kas_balance: i64,
    pub treasury_balance: i64,
    pub raw_holding_balance: i64,
    pub total_to_reimburse: i64,
    pub total_open_bills: i64,
    pub members: Vec<MemberBalanceSummary>,
}

/// Menghitung saldo 3-akun grup secara langsung dari `SUM(amount)` pada `ledger_entries` (tanpa cache).
pub async fn compute_group_balances(
    db: &D1Database,
    group_id: &str,
) -> Result<GroupBalancesPayload, ApiError> {
    let acct_rows: Vec<AccountBalanceRow> = db
        .prepare(
            "SELECT account, COALESCE(SUM(amount), 0) AS balance
             FROM ledger_entries
             WHERE group_id = ?1
             GROUP BY account",
        )
        .bind(&[group_id.into()])?
        .all()
        .await?
        .results()?;

    let mut acct_map: BTreeMap<String, i64> = BTreeMap::new();
    for r in acct_rows {
        acct_map.insert(r.account, r.balance);
    }

    let member_rows: Vec<MemberInfoRow> = db
        .prepare(
            "SELECT id, display_name, role, is_active
             FROM group_members
             WHERE group_id = ?1
             ORDER BY CASE role WHEN 'host' THEN 0 WHEN 'member' THEN 1 ELSE 2 END, display_name ASC",
        )
        .bind(&[group_id.into()])?
        .all()
        .await?
        .results()?;

    let open_bill_rows: Vec<OpenBillAggRow> = db
        .prepare(
            "SELECT b.member_id,
                    COUNT(*) AS open_count,
                    COALESCE(SUM(MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied)), 0) AS open_remaining
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             WHERE s.group_id = ?1 AND b.status IN ('unpaid', 'partial')
             GROUP BY b.member_id",
        )
        .bind(&[group_id.into()])?
        .all()
        .await?
        .results()?;

    let mut open_map: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    for r in open_bill_rows {
        open_map.insert(r.member_id, (r.open_count, r.open_remaining));
    }

    let kas_balance = acct_map.get("kas").copied().unwrap_or(0);
    let raw_holding_balance = acct_map.get("holding").copied().unwrap_or(0);
    let treasury_balance = -raw_holding_balance;

    let mut total_to_reimburse = 0i64;
    let mut total_open_bills = 0i64;
    let mut members = Vec::with_capacity(member_rows.len());

    for m in member_rows {
        let acct = format!("member:{}", m.id);
        let balance = acct_map.get(&acct).copied().unwrap_or(0);
        let (open_bills_count, open_bills_remaining) = open_map.get(&m.id).copied().unwrap_or((0, 0));
        if balance > 0 {
            total_to_reimburse += balance;
        }
        total_open_bills += open_bills_remaining;
        if m.is_active == 1 || balance != 0 || open_bills_count > 0 {
            members.push(MemberBalanceSummary {
                member_id: m.id,
                display_name: m.display_name,
                role: m.role,
                is_active: m.is_active == 1,
                balance,
                open_bills_count,
                open_bills_remaining,
            });
        }
    }

    Ok(GroupBalancesPayload {
        kas_balance,
        treasury_balance,
        raw_holding_balance,
        total_to_reimburse,
        total_open_bills,
        members,
    })
}

/// `GET /api/groups/:gid/balances` — saldo langsung 3-akun (`PP-LDG-01`).
#[worker::send]
pub async fn get_group_balances(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<GroupBalancesPayload>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let payload = compute_group_balances(&db, &gid).await?;
    Ok(ok_json(payload))
}

#[derive(Debug, Deserialize)]
pub struct LedgerQuery {
    pub member_id: Option<String>,
    pub kind: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
struct LedgerTxnDbRow {
    id: String,
    kind: String,
    ref_type: Option<String>,
    ref_id: Option<String>,
    reverses_txn_id: Option<String>,
    reason: Option<String>,
    created_at: String,
    reversed_by_txn_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct LedgerEntryDbRow {
    id: String,
    txn_id: String,
    account: String,
    amount: i64,
}

#[derive(Debug, Serialize)]
pub struct LedgerEntryItem {
    pub id: String,
    pub account: String,
    pub account_label: String,
    pub amount: i64,
}

#[derive(Debug, Serialize)]
pub struct LedgerTxnItem {
    pub id: String,
    pub kind: String,
    pub ref_type: Option<String>,
    pub ref_id: Option<String>,
    pub reverses_txn_id: Option<String>,
    pub reversed_by_txn_id: Option<String>,
    pub is_reversed: bool,
    pub can_reverse: bool,
    pub reason: Option<String>,
    pub summary_text: String,
    pub created_at: String,
    pub entries: Vec<LedgerEntryItem>,
}

#[derive(Debug, Serialize)]
pub struct LedgerHistoryPayload {
    pub items: Vec<LedgerTxnItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct NameLookupRow {
    id: String,
    name: String,
}

fn describe_ledger_txn(
    kind: &str,
    ref_id: Option<&str>,
    reason: Option<&str>,
    entries: &[LedgerEntryItem],
    session_titles: &BTreeMap<String, String>,
) -> String {
    match kind {
        "session_issue" => {
            let title = ref_id
                .and_then(|id| session_titles.get(id))
                .map(String::as_str)
                .unwrap_or("Sesi");
            let total_pos: i64 = entries.iter().filter(|e| e.amount > 0).map(|e| e.amount).sum();
            format!("Tagihan sesi \"{title}\" diterbitkan ({})", format_rupiah_id(total_pos))
        }
        "session_revision" => {
            let title = ref_id
                .and_then(|id| session_titles.get(id))
                .map(String::as_str)
                .unwrap_or("Sesi");
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!("Revisi tagihan \"{title}\" ({r})"),
                None => format!("Revisi tagihan \"{title}\""),
            }
        }
        "bill_payment" => {
            if let Some(m) = entries.iter().find(|e| e.account.starts_with("member:")) {
                format!("{} bayar {}", m.account_label, format_rupiah_id(m.amount.abs()))
            } else {
                "Pembayaran tagihan dicatat".to_string()
            }
        }
        "reimbursement" => {
            if let Some(m) = entries.iter().find(|e| e.account.starts_with("member:")) {
                let mut text = format!(
                    "Penggantian talangan ke {} sebesar {}",
                    m.account_label,
                    format_rupiah_id(m.amount.abs())
                );
                if let Some(r) = reason.filter(|s| !s.trim().is_empty()) {
                    text.push_str(&format!(" — {r}"));
                }
                text
            } else {
                "Penggantian talangan dicatat".to_string()
            }
        }
        "kas_income" => {
            let amt = entries
                .iter()
                .find(|e| e.account == "kas")
                .map(|e| e.amount.abs())
                .unwrap_or(0);
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!("Pemasukan kas {}: {r}", format_rupiah_id(amt)),
                None => format!("Pemasukan kas {}", format_rupiah_id(amt)),
            }
        }
        "kas_expense" => {
            let amt = entries
                .iter()
                .find(|e| e.account == "kas")
                .map(|e| e.amount.abs())
                .unwrap_or(0);
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!("Pengeluaran kas {} — {r}", format_rupiah_id(amt)),
                None => format!("Pengeluaran kas {}", format_rupiah_id(amt)),
            }
        }
        "reversal" => match reason.filter(|s| !s.trim().is_empty()) {
            Some(r) => format!("Koreksi / pembatalan transaksi — {r}"),
            None => "Koreksi / pembatalan transaksi".to_string(),
        },
        _ => "Transaksi buku kas".to_string(),
    }
}

/// Membaca riwayat ledger kronologis grup (dipakai oleh API Host maupun Share Link publik bebas PII).
pub async fn load_group_ledger_history(
    db: &D1Database,
    group_id: &str,
    member_id: Option<&str>,
    kind: Option<&str>,
    cursor: Option<&str>,
    limit: i64,
) -> Result<LedgerHistoryPayload, ApiError> {
    let clamped_limit = limit.clamp(1, 100);
    let fetch_limit = clamped_limit + 1;

    let mut sql = String::from(
        "SELECT t.id, t.kind, t.ref_type, t.ref_id, t.reverses_txn_id, t.reason, t.created_at,
                (SELECT r.id FROM ledger_txns r WHERE r.reverses_txn_id = t.id LIMIT 1) AS reversed_by_txn_id
         FROM ledger_txns t
         WHERE t.group_id = ?1 AND t.sealed = 1",
    );
    let mut binds: Vec<worker::wasm_bindgen::JsValue> = vec![group_id.into()];
    let mut idx = 2usize;

    if let Some(k) = kind.map(str::trim).filter(|s| !s.is_empty()) {
        if !matches!(
            k,
            "session_issue"
                | "session_revision"
                | "bill_payment"
                | "reimbursement"
                | "kas_income"
                | "kas_expense"
                | "reversal"
        ) {
            return Err(ApiError::bad_request(
                "INVALID_LEDGER_KIND",
                "Filter jenis transaksi tidak dikenali.",
            ));
        }
        if k == "session_revision" {
            sql.push_str(" AND t.kind = 'session_issue' AND t.ref_type = 'session_revision'");
        } else if k == "session_issue" {
            sql.push_str(" AND t.kind = 'session_issue' AND (t.ref_type IS NULL OR t.ref_type != 'session_revision')");
        } else if k == "kas_income" {
            sql.push_str(" AND t.kind = 'kas_expense' AND t.ref_type = 'kas_income'");
        } else if k == "kas_expense" {
            sql.push_str(" AND t.kind = 'kas_expense' AND (t.ref_type IS NULL OR t.ref_type != 'kas_income')");
        } else {
            sql.push_str(&format!(" AND t.kind = ?{idx}"));
            binds.push(k.into());
            idx += 1;
        }
    }

    if let Some(mid) = member_id.map(str::trim).filter(|s| !s.is_empty()) {
        let acct = format!("member:{mid}");
        sql.push_str(&format!(
            " AND EXISTS (SELECT 1 FROM ledger_entries le WHERE le.txn_id = t.id AND le.account = ?{idx})"
        ));
        binds.push(acct.into());
        idx += 1;
    }

    if let Some(cur) = cursor.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((cur_ts, cur_id)) = cur.split_once('|') {
            sql.push_str(&format!(
                " AND (t.created_at < ?{idx} OR (t.created_at = ?{idx} AND t.id < ?{}))",
                idx + 1
            ));
            binds.push(cur_ts.into());
            binds.push(cur_id.into());
            idx += 2;
        }
    }

    sql.push_str(&format!(
        " ORDER BY t.created_at DESC, t.id DESC LIMIT ?{idx}"
    ));
    binds.push((fetch_limit as i32).into());

    let mut txn_rows: Vec<LedgerTxnDbRow> = db
        .prepare(&sql)
        .bind(&binds)?
        .all()
        .await?
        .results()?;

    let has_more = txn_rows.len() as i64 > clamped_limit;
    if has_more {
        txn_rows.truncate(clamped_limit as usize);
    }

    let next_cursor = if has_more {
        txn_rows
            .last()
            .map(|last| format!("{}|{}", last.created_at, last.id))
    } else {
        None
    };

    if txn_rows.is_empty() {
        return Ok(LedgerHistoryPayload {
            items: Vec::new(),
            next_cursor: None,
        });
    }

    // Lookup nama anggota & judul sesi grup (zero PII: hanya display_name & title)
    let member_names: BTreeMap<String, String> = db
        .prepare("SELECT id, display_name AS name FROM group_members WHERE group_id = ?1")
        .bind(&[group_id.into()])?
        .all()
        .await?
        .results::<NameLookupRow>()?
        .into_iter()
        .map(|r| (r.id, r.name))
        .collect();

    let session_titles: BTreeMap<String, String> = db
        .prepare("SELECT id, title AS name FROM sessions WHERE group_id = ?1")
        .bind(&[group_id.into()])?
        .all()
        .await?
        .results::<NameLookupRow>()?
        .into_iter()
        .map(|r| (r.id, r.name))
        .collect();

    // Ambil entri ledger untuk txn pada halaman ini (chunk <= 15 agar aman dari batas 100 param D1)
    let mut entries_by_txn: BTreeMap<String, Vec<LedgerEntryItem>> = BTreeMap::new();
    for chunk in txn_rows.chunks(15) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{i}")).collect();
        let entry_sql = format!(
            "SELECT id, txn_id, account, amount FROM ledger_entries
             WHERE txn_id IN ({})
             ORDER BY id ASC",
            placeholders.join(", ")
        );
        let entry_binds: Vec<worker::wasm_bindgen::JsValue> =
            chunk.iter().map(|t| t.id.clone().into()).collect();
        let rows: Vec<LedgerEntryDbRow> = db
            .prepare(&entry_sql)
            .bind(&entry_binds)?
            .all()
            .await?
            .results()?;

        for e in rows {
            let account_label = if e.account == "kas" {
                "Kas Grup".to_string()
            } else if e.account == "holding" {
                "Dana di Bendahara".to_string()
            } else if let Some(mid) = e.account.strip_prefix("member:") {
                member_names
                    .get(mid)
                    .cloned()
                    .unwrap_or_else(|| "Anggota".to_string())
            } else {
                e.account.clone()
            };
            entries_by_txn
                .entry(e.txn_id)
                .or_default()
                .push(LedgerEntryItem {
                    id: e.id,
                    account: e.account,
                    account_label,
                    amount: e.amount,
                });
        }
    }

    let items = txn_rows
        .into_iter()
        .map(|t| {
            let effective_kind =
                if t.kind == "session_issue" && t.ref_type.as_deref() == Some("session_revision") {
                    "session_revision".to_string()
                } else if t.kind == "kas_expense" && t.ref_type.as_deref() == Some("kas_income") {
                    "kas_income".to_string()
                } else {
                    t.kind
                };
            let entries = entries_by_txn.remove(&t.id).unwrap_or_default();
            let is_reversed = t.reversed_by_txn_id.is_some();
            let can_reverse = !is_reversed
                && matches!(
                    effective_kind.as_str(),
                    "bill_payment" | "reimbursement" | "kas_income" | "kas_expense"
                );
            let summary_text = describe_ledger_txn(
                &effective_kind,
                t.ref_id.as_deref(),
                t.reason.as_deref(),
                &entries,
                &session_titles,
            );
            LedgerTxnItem {
                id: t.id,
                kind: effective_kind,
                ref_type: t.ref_type,
                ref_id: t.ref_id,
                reverses_txn_id: t.reverses_txn_id,
                reversed_by_txn_id: t.reversed_by_txn_id,
                is_reversed,
                can_reverse,
                reason: t.reason,
                summary_text,
                created_at: t.created_at,
                entries,
            }
        })
        .collect();

    Ok(LedgerHistoryPayload { items, next_cursor })
}

/// `GET /api/groups/:gid/ledger` — riwayat kronologis dengan filter anggota/jenis & cursor (`PP-LDG-01`).
#[worker::send]
pub async fn list_group_ledger(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Query(query): Query<LedgerQuery>,
) -> Result<Json<ApiEnvelope<LedgerHistoryPayload>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let payload = load_group_ledger_history(
        &db,
        &gid,
        query.member_id.as_deref(),
        query.kind.as_deref(),
        query.cursor.as_deref(),
        query.limit.unwrap_or(25),
    )
    .await?;

    Ok(ok_json(payload))
}

#[derive(Deserialize)]
pub struct ReverseLedgerTxnRequest {
    pub reason: String,
}

/// `POST /api/groups/:gid/ledger/:txn_id/reverse` — koreksi/pembatalan transaksi buku kas (`PP-LDG-02`).
/// Wajib `reason`, tanpa batas keras 24 jam, menolak reverse ganda, dan otomatis memulihkan
/// status `payments` / `bills` / `sessions` bila yang di-reverse adalah `bill_payment`.
#[worker::send]
pub async fn reverse_ledger_txn(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((gid, txn_id)): Path<(String, String)>,
    Json(body): Json<ReverseLedgerTxnRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "MISSING_REASON",
            "Alasan koreksi/pembatalan wajib diisi (maksimal 200 karakter).",
        ));
    }

    #[derive(Deserialize)]
    struct TargetTxnRow {
        id: String,
        kind: String,
        ref_type: Option<String>,
        ref_id: Option<String>,
        sealed: i64,
    }
    let target: TargetTxnRow = db
        .prepare(
            "SELECT id, kind, ref_type, ref_id, sealed FROM ledger_txns
             WHERE id = ?1 AND group_id = ?2 LIMIT 1",
        )
        .bind(&[txn_id.clone().into(), gid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Transaksi buku kas tidak ditemukan."))?;

    if target.sealed != 1 {
        return Err(ApiError::conflict(
            "TXN_NOT_SEALED",
            "Transaksi belum tersegel.",
            None,
        ));
    }

    if target.kind == "reversal" {
        return Err(ApiError::bad_request(
            "CANNOT_REVERSE_REVERSAL",
            "Transaksi koreksi (reversal) tidak dapat di-reverse kembali.",
        ));
    }

    if target.kind == "session_issue" {
        let code = if target.ref_type.as_deref() == Some("session_revision") {
            "USE_SESSION_REVISION_OR_CANCEL"
        } else {
            "USE_CANCEL_ISSUE"
        };
        return Err(ApiError::bad_request(
            code,
            "Transaksi penerbitan atau revisi tagihan tidak bisa dibatalkan langsung dari Buku Kas. Gunakan tombol \"Revisi Tagihan\" atau \"Batalkan Tagihan\" di Ruang Kerja Sesi agar status tagihan dan FIFO tetap sinkron.",
        ));
    }

    #[derive(Deserialize)]
    struct ExistingRevRow {
        #[serde(rename = "id")]
        _id: String,
    }
    let already_rev: Option<ExistingRevRow> = db
        .prepare("SELECT id FROM ledger_txns WHERE reverses_txn_id = ?1 LIMIT 1")
        .bind(&[target.id.clone().into()])?
        .first(None)
        .await?;
    if already_rev.is_some() {
        return Err(ApiError::conflict(
            "ALREADY_REVERSED",
            "Transaksi ini sudah pernah dibatalkan / dikoreksi sebelumnya.",
            None,
        ));
    }

    #[derive(Deserialize)]
    struct OrigEntryRow {
        account: String,
        amount: i64,
    }
    let orig_entries: Vec<OrigEntryRow> = db
        .prepare("SELECT account, amount FROM ledger_entries WHERE txn_id = ?1 ORDER BY id ASC")
        .bind(&[target.id.clone().into()])?
        .all()
        .await?
        .results()?;

    let orig_pairs: Vec<(String, i64)> = orig_entries
        .into_iter()
        .map(|e| (e.account, e.amount))
        .collect();
    let rev_txn = BalancedLedgerTxn::reversal_of(&target.id, &orig_pairs, reason)
        .map_err(|e| ApiError::bad_request("INVALID_REVERSAL", e.to_string()))?;

    let rev_txn_id = new_id("txn")?;
    let now_str = now_iso8601_utc();

    let ref_type_param: worker::wasm_bindgen::JsValue = match target.ref_type.as_deref() {
        Some(v) => v.into(),
        None => worker::wasm_bindgen::JsValue::NULL,
    };
    let ref_id_param: worker::wasm_bindgen::JsValue = match target.ref_id.as_deref() {
        Some(v) => v.into(),
        None => worker::wasm_bindgen::JsValue::NULL,
    };

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reverses_txn_id, reason, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'reversal', ?3, ?4, ?5, ?6, ?7, 0, ?8)",
        )
        .bind(&[
            rev_txn_id.clone().into(),
            gid.clone().into(),
            ref_type_param,
            ref_id_param,
            target.id.clone().into(),
            reason.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?];

    for entry in rev_txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                rev_txn_id.clone().into(),
                gid.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[rev_txn_id.clone().into()])?,
    );

    // Jika membatalkan `bill_payment`, rollback `payments`, `bills`, dan `sessions` secara atomik
    let mut restored_bill_id: Option<String> = None;
    let mut reopened_session_id: Option<String> = None;

    if target.kind == "bill_payment" {
        #[derive(Deserialize)]
        struct PaymentTargetRow {
            payment_id: String,
            bill_id: String,
            session_id: String,
            session_status: String,
            payment_amount: i64,
            amount_due: i64,
            paid_amount: i64,
            fifo_credit_applied: i64,
            bill_status: String,
        }
        let pay_row: Option<PaymentTargetRow> = db
            .prepare(
                "SELECT p.id AS payment_id, p.bill_id, b.session_id, s.status AS session_status,
                        p.amount AS payment_amount, b.amount_due, b.paid_amount,
                        b.fifo_credit_applied, b.status AS bill_status
                 FROM payments p
                 JOIN bills b ON b.id = p.bill_id
                 JOIN sessions s ON s.id = b.session_id
                 WHERE p.ledger_txn_id = ?1 AND p.reversed_by_txn_id IS NULL
                 LIMIT 1",
            )
            .bind(&[target.id.clone().into()])?
            .first(None)
            .await?;

        if let Some(p) = pay_row {
            stmts.push(
                db.prepare("UPDATE payments SET reversed_by_txn_id = ?1 WHERE id = ?2")
                    .bind(&[rev_txn_id.clone().into(), p.payment_id.into()])?,
            );

            if p.bill_status != "void" {
                let new_paid = (p.paid_amount - p.payment_amount).max(0);
                let covered = new_paid + p.fifo_credit_applied;
                let new_bill_status = if p.amount_due == 0 || covered >= p.amount_due {
                    "paid"
                } else if covered > 0 {
                    "partial"
                } else {
                    "unpaid"
                };
                stmts.push(
                    db.prepare("UPDATE bills SET paid_amount = ?1, status = ?2 WHERE id = ?3")
                        .bind(&[
                            d1_rupiah_js(new_paid)?,
                            new_bill_status.into(),
                            p.bill_id.clone().into(),
                        ])?,
                );
                restored_bill_id = Some(p.bill_id);

                if new_bill_status != "paid" && p.session_status == "settled" {
                    stmts.push(
                        db.prepare("UPDATE sessions SET status = 'billed' WHERE id = ?1")
                            .bind(&[p.session_id.clone().into()])?,
                    );
                    reopened_session_id = Some(p.session_id);
                }
            }
        }
    }

    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE group_id = ?1")
            .bind(&[gid.clone().into()])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "reversal_txn_id": rev_txn_id,
        "reverses_txn_id": target.id,
        "reason": reason,
        "restored_bill_id": restored_bill_id,
        "reopened_session_id": reopened_session_id,
    })))
}
