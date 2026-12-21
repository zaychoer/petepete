//! Endpoint Pembayaran Manual/Cicilan (`PP-PAY-01`), Penggantian Penalang (`PP-PAY-03`),
//! dan Pengeluaran Kas Grup (`PP-LDG-02`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::Deserialize;
use serde_json::json;
use settlement_core::ledger::BalancedLedgerTxn;
use worker::Env;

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

fn require_idempotency_key(headers: &HeaderMap) -> Result<String, ApiError> {
    let key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty() && s.len() <= 128)
        .ok_or_else(|| {
            ApiError::bad_request(
                "MISSING_IDEMPOTENCY_KEY",
                "Header Idempotency-Key wajib disertakan untuk pencatatan transaksi keuangan.",
            )
        })?;
    Ok(key.to_string())
}

#[derive(Deserialize)]
struct ExistingTxnRow {
    id: String,
}

#[derive(Deserialize)]
struct BalanceSumRow {
    total: i64,
}

#[derive(Deserialize)]
pub struct RecordPaymentRequest {
    pub amount: i64,
    pub method: String,
    pub paid_at: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub allow_overpayment: bool,
}

/// `POST /api/bills/:bid/payments` — catat pembayaran penuh atau cicilan bertahap (`PP-PAY-01`).
#[worker::send]
pub async fn record_bill_payment(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(bid): Path<String>,
    Json(body): Json<RecordPaymentRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idem_key = require_idempotency_key(&headers)?;

    let method = body.method.trim();
    if !matches!(method, "bank_transfer" | "cash" | "ewallet_qris" | "other") {
        return Err(ApiError::bad_request(
            "INVALID_PAYMENT_METHOD",
            "Metode pembayaran harus salah satu dari: bank_transfer, cash, ewallet_qris, atau other.",
        ));
    }

    let db = env.d1("DB")?;

    #[derive(Deserialize)]
    struct BillInfoRow {
        id: String,
        session_id: String,
        group_id: String,
        member_id: String,
        amount_due: i64,
        paid_amount: i64,
        fifo_credit_applied: i64,
        status: String,
    }

    let bill: BillInfoRow = db
        .prepare(
            "SELECT b.id, b.session_id, s.group_id, b.member_id, b.amount_due,
                    b.paid_amount, b.fifo_credit_applied, b.status
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             WHERE b.id = ?1 LIMIT 1",
        )
        .bind(&[bid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Tagihan tidak ditemukan."))?;

    let _ = require_group_host(&db, &user.user_id, &bill.group_id).await?;

    // Cek idempotency terlebih dahulu
    let existing: Option<ExistingTxnRow> = db
        .prepare(
            "SELECT id FROM ledger_txns
             WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[bill.group_id.clone().into(), idem_key.clone().into()])?
        .first(None)
        .await?;
    if let Some(ex) = existing {
        return Ok(ok_json(json!({
            "bill_id": bill.id,
            "ledger_txn_id": ex.id,
            "bill_status": bill.status,
            "idempotent_replay": true
        })));
    }

    if bill.status == "void" {
        return Err(ApiError::conflict(
            "BILL_VOID",
            "Tagihan ini sudah dibatalkan sehingga tidak bisa menerima pembayaran.",
            None,
        ));
    }

    let remaining_due = (bill.amount_due - bill.paid_amount - bill.fifo_credit_applied).max(0);
    if bill.status == "paid" || remaining_due <= 0 {
        return Err(ApiError::conflict(
            "BILL_ALREADY_PAID",
            "Tagihan ini sudah lunas.",
            None,
        ));
    }

    if body.amount <= 0 {
        return Err(ApiError::bad_request(
            "INVALID_PAYMENT_AMOUNT",
            "Nominal pembayaran harus lebih dari Rp0.",
        ));
    }
    if !body.allow_overpayment && body.amount > remaining_due {
        return Err(ApiError::bad_request(
            "INVALID_PAYMENT_AMOUNT",
            format!(
                "Nominal pembayaran harus lebih dari Rp0 dan maksimal sisa tagihan (Rp {}). Aktifkan opsi kelebihan bayar jika peserta memang sudah membayar lebih.",
                remaining_due
            ),
        ));
    }

    let overpayment_credit = (body.amount - remaining_due).max(0);

    let txn = BalancedLedgerTxn::bill_payment(&bill.member_id, body.amount)
        .map_err(|e| ApiError::bad_request("INVALID_LEDGER_TXN", e.to_string()))?;

    let new_paid_amount = bill.paid_amount + body.amount;
    let new_remaining = (bill.amount_due - new_paid_amount - bill.fifo_credit_applied).max(0);
    let new_bill_status = if new_remaining == 0 {
        "paid"
    } else {
        "partial"
    };

    // Cek apakah seluruh tagihan aktif sesi ini menjadi lunas -> otomatis 'settled'
    let mut should_settle_session = false;
    if new_bill_status == "paid" {
        #[derive(Deserialize)]
        struct CountRow {
            cnt: i64,
        }
        let other_open: i64 = db
            .prepare(
                "SELECT COUNT(*) AS cnt FROM bills
                 WHERE session_id = ?1 AND id != ?2 AND status IN ('unpaid', 'partial')",
            )
            .bind(&[bill.session_id.clone().into(), bill.id.clone().into()])?
            .first::<CountRow>(None)
            .await?
            .map(|r| r.cnt)
            .unwrap_or(0);
        if other_open == 0 {
            should_settle_session = true;
        }
    }

    let txn_id = new_id("txn")?;
    let payment_id = new_id("pay")?;
    let now_str = now_iso8601_utc();
    let paid_at = body
        .paid_at
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&now_str)
        .to_string();
    let notes_param: worker::wasm_bindgen::JsValue = match body.notes.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => n.chars().take(200).collect::<String>().into(),
        _ => worker::wasm_bindgen::JsValue::NULL,
    };

    let mut stmts = Vec::new();
    stmts.push(
        db.prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'bill_payment', 'bill', ?3, ?4, ?5, 0, ?6)",
        )
        .bind(&[
            txn_id.clone().into(),
            bill.group_id.clone().into(),
            bill.id.clone().into(),
            idem_key.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?,
    );

    for entry in txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                txn_id.clone().into(),
                bill.group_id.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[txn_id.clone().into()])?,
    );

    stmts.push(
        db.prepare(
            "INSERT INTO payments (id, group_id, bill_id, member_id, amount, method, source, paid_at, notes, ledger_txn_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'manual', ?7, ?8, ?9, ?10)",
        )
        .bind(&[
            payment_id.clone().into(),
            bill.group_id.clone().into(),
            bill.id.clone().into(),
            bill.member_id.clone().into(),
            d1_rupiah_js(body.amount)?,
            method.into(),
            paid_at.clone().into(),
            notes_param,
            txn_id.clone().into(),
            now_str.into(),
        ])?,
    );

    stmts.push(
        db.prepare("UPDATE bills SET paid_amount = ?1, status = ?2 WHERE id = ?3")
            .bind(&[
                d1_rupiah_js(new_paid_amount)?,
                new_bill_status.into(),
                bill.id.clone().into(),
            ])?,
    );

    if should_settle_session {
        stmts.push(
            db.prepare("UPDATE sessions SET status = 'settled', rsvp_version = rsvp_version + 1 WHERE id = ?1")
                .bind(&[bill.session_id.clone().into()])?,
        );
    } else {
        stmts.push(
            db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
                .bind(&[bill.session_id.clone().into()])?,
        );
    }

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "payment_id": payment_id,
        "bill_id": bill.id,
        "ledger_txn_id": txn_id,
        "amount": body.amount,
        "paid_amount": new_paid_amount,
        "remaining_due": new_remaining,
        "overpayment_credit": overpayment_credit,
        "bill_status": new_bill_status,
        "session_settled": should_settle_session,
        "idempotent_replay": false
    })))
}

#[derive(Deserialize)]
pub struct RecordReimbursementRequest {
    pub member_id: String,
    pub amount: i64,
    pub notes: Option<String>,
}

/// `POST /api/groups/:gid/reimbursements` — catat penggantian talangan ke anggota (`PP-PAY-03`).
/// Validasi: `0 < amount <= saldo positif anggota`; TIDAK diblokir oleh saldo `holding`.
#[worker::send]
pub async fn record_reimbursement(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<RecordReimbursementRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idem_key = require_idempotency_key(&headers)?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let existing: Option<ExistingTxnRow> = db
        .prepare(
            "SELECT id FROM ledger_txns
             WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[gid.clone().into(), idem_key.clone().into()])?
        .first(None)
        .await?;
    if let Some(ex) = existing {
        return Ok(ok_json(json!({
            "ledger_txn_id": ex.id,
            "idempotent_replay": true
        })));
    }

    let member_id = body.member_id.trim();
    if member_id.is_empty() {
        return Err(ApiError::bad_request(
            "INVALID_MEMBER_ID",
            "Anggota penerima penggantian wajib dipilih.",
        ));
    }

    #[derive(Deserialize)]
    struct MemberRow {
        display_name: String,
    }
    let member: MemberRow = db
        .prepare("SELECT display_name FROM group_members WHERE id = ?1 AND group_id = ?2 LIMIT 1")
        .bind(&[member_id.into(), gid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Anggota tidak ditemukan di grup ini."))?;

    let acct = format!("member:{member_id}");
    let member_balance: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = ?2",
        )
        .bind(&[gid.clone().into(), acct.into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    if member_balance <= 0 {
        return Err(ApiError::bad_request(
            "NO_CREDIT_BALANCE",
            format!(
                "{} tidak memiliki saldo kredit/talangan yang perlu diganti.",
                member.display_name
            ),
        ));
    }

    if body.amount <= 0 || body.amount > member_balance {
        return Err(ApiError::bad_request(
            "INVALID_REIMBURSEMENT_AMOUNT",
            format!(
                "Nominal penggantian harus lebih dari Rp0 dan maksimal saldo kredit {} (Rp {}).",
                member.display_name, member_balance
            ),
        ));
    }

    let txn = BalancedLedgerTxn::reimbursement(member_id, body.amount)
        .map_err(|e| ApiError::bad_request("INVALID_LEDGER_TXN", e.to_string()))?;

    let txn_id = new_id("txn")?;
    let now_str = now_iso8601_utc();
    let reason_param: worker::wasm_bindgen::JsValue = match body.notes.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => n.chars().take(200).collect::<String>().into(),
        _ => worker::wasm_bindgen::JsValue::NULL,
    };

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, reason, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'reimbursement', 'member', ?3, ?4, ?5, ?6, 0, ?7)",
        )
        .bind(&[
            txn_id.clone().into(),
            gid.clone().into(),
            member_id.into(),
            idem_key.into(),
            reason_param,
            user.user_id.into(),
            now_str.clone().into(),
        ])?];

    for entry in txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                txn_id.clone().into(),
                gid.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[txn_id.clone().into()])?,
    );
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE group_id = ?1")
            .bind(&[gid.clone().into()])?,
    );

    db.batch(stmts).await?;

    // Hitung Dana di Bendahara setelah penggantian untuk info ramah UI (PP-PAY-03)
    let raw_holding: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'holding'",
        )
        .bind(&[gid.into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);
    let treasury_balance = -raw_holding;
    let treasury_notice = if treasury_balance < 0 {
        Some(format!(
            "Info: Dana di Bendahara sementara minus Rp {} karena penggantian didahulukan sebelum seluruh setoran masuk.",
            treasury_balance.abs()
        ))
    } else {
        None
    };

    Ok(ok_json(json!({
        "ledger_txn_id": txn_id,
        "member_id": member_id,
        "amount": body.amount,
        "remaining_credit": member_balance - body.amount,
        "treasury_balance": treasury_balance,
        "treasury_notice": treasury_notice,
        "idempotent_replay": false
    })))
}

#[derive(Deserialize)]
pub struct RecordKasExpenseRequest {
    pub amount: i64,
    pub reason: String,
    pub entry_date: Option<String>,
}

fn days_in_month_gregorian(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn parse_entry_date_ymd(raw: &str) -> Result<(i32, u32, u32), ApiError> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 3 || parts[0].len() != 4 || parts[1].len() != 2 || parts[2].len() != 2 {
        return Err(ApiError::bad_request(
            "INVALID_ENTRY_DATE",
            "Format tanggal transaksi harus YYYY-MM-DD.",
        ));
    }
    let y: i32 = parts[0].parse().map_err(|_| {
        ApiError::bad_request("INVALID_ENTRY_DATE", "Tahun pada tanggal transaksi tidak valid.")
    })?;
    let m: u32 = parts[1].parse().map_err(|_| {
        ApiError::bad_request("INVALID_ENTRY_DATE", "Bulan pada tanggal transaksi tidak valid.")
    })?;
    let d: u32 = parts[2].parse().map_err(|_| {
        ApiError::bad_request("INVALID_ENTRY_DATE", "Hari pada tanggal transaksi tidak valid.")
    })?;
    if !(1970..=2100).contains(&y) || !(1..=12).contains(&m) {
        return Err(ApiError::bad_request(
            "INVALID_ENTRY_DATE",
            "Tanggal transaksi di luar rentang yang didukung (1970-2100).",
        ));
    }
    let max_day = days_in_month_gregorian(y, m);
    if d == 0 || d > max_day {
        return Err(ApiError::bad_request(
            "INVALID_ENTRY_DATE",
            format!("Tanggal {trimmed} tidak valid di kalender."),
        ));
    }
    Ok((y, m, d))
}

fn format_entry_timestamp(y: i32, m: u32, d: u32, hour_utc: u32, seq: usize) -> String {
    let min = ((seq / 60) % 60) as u32;
    let sec = (seq % 60) as u32;
    format!("{y:04}-{m:02}-{d:02}T{hour_utc:02}:{min:02}:{sec:02}Z")
}

fn resolve_optional_entry_timestamp(entry_date: Option<&str>) -> Result<String, ApiError> {
    match entry_date.map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => {
            let (y, m, d) = parse_entry_date_ymd(raw)?;
            Ok(format_entry_timestamp(y, m, d, 5, 0))
        }
        None => Ok(now_iso8601_utc()),
    }
}

/// `POST /api/groups/:gid/kas-expenses` — catat pengeluaran dari Kas Grup (`PP-LDG-02`).
/// Validasi: `0 < amount <= saldo(kas)` dan `reason` wajib diisi.
#[worker::send]
pub async fn record_kas_expense(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<RecordKasExpenseRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idem_key = require_idempotency_key(&headers)?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let existing: Option<ExistingTxnRow> = db
        .prepare(
            "SELECT id FROM ledger_txns
             WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[gid.clone().into(), idem_key.clone().into()])?
        .first(None)
        .await?;
    if let Some(ex) = existing {
        return Ok(ok_json(json!({
            "ledger_txn_id": ex.id,
            "idempotent_replay": true
        })));
    }

    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "MISSING_REASON",
            "Keterangan pengeluaran kas wajib diisi (maksimal 200 karakter).",
        ));
    }

    let kas_balance: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'kas'",
        )
        .bind(&[gid.clone().into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    if kas_balance <= 0 {
        return Err(ApiError::bad_request(
            "EMPTY_KAS",
            "Saldo Kas Grup saat ini Rp0 sehingga belum dapat digunakan.",
        ));
    }
    if body.amount <= 0 || body.amount > kas_balance {
        return Err(ApiError::bad_request(
            "INVALID_KAS_EXPENSE_AMOUNT",
            format!(
                "Nominal pengeluaran kas harus lebih dari Rp0 dan maksimal saldo kas (Rp {}).",
                kas_balance
            ),
        ));
    }

    let txn = BalancedLedgerTxn::kas_expense(body.amount, reason)
        .map_err(|e| ApiError::bad_request("INVALID_LEDGER_TXN", e.to_string()))?;

    let txn_id = new_id("txn")?;
    let now_str = resolve_optional_entry_timestamp(body.entry_date.as_deref())?;

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, reason, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'kas_expense', 'kas', ?2, ?3, ?4, ?5, 0, ?6)",
        )
        .bind(&[
            txn_id.clone().into(),
            gid.clone().into(),
            idem_key.into(),
            reason.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?];

    for entry in txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                txn_id.clone().into(),
                gid.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[txn_id.clone().into()])?,
    );
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE group_id = ?1")
            .bind(&[gid.clone().into()])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "ledger_txn_id": txn_id,
        "amount": body.amount,
        "remaining_kas": kas_balance - body.amount,
        "reason": reason,
        "idempotent_replay": false
    })))
}

#[derive(Deserialize)]
pub struct RecordKasIncomeRequest {
    pub amount: i64,
    pub reason: String,
    pub entry_date: Option<String>,
}

/// `POST /api/groups/:gid/kas-incomes` - catat saldo kas awal (mis. migrasi Google Sheet)
/// atau pemasukan kas tambahan (`+amount` ke `kas`, `-amount` ke `holding`).
#[worker::send]
pub async fn record_kas_income(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<RecordKasIncomeRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idem_key = require_idempotency_key(&headers)?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let existing: Option<ExistingTxnRow> = db
        .prepare(
            "SELECT id FROM ledger_txns
             WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[gid.clone().into(), idem_key.clone().into()])?
        .first(None)
        .await?;
    if let Some(ex) = existing {
        return Ok(ok_json(json!({
            "ledger_txn_id": ex.id,
            "idempotent_replay": true
        })));
    }

    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "MISSING_REASON",
            "Keterangan pemasukan / saldo kas awal wajib diisi (maksimal 200 karakter).",
        ));
    }

    if body.amount <= 0 {
        return Err(ApiError::bad_request(
            "INVALID_KAS_INCOME_AMOUNT",
            "Nominal pemasukan kas harus lebih dari Rp0.",
        ));
    }

    let txn = BalancedLedgerTxn::kas_income(body.amount, reason)
        .map_err(|e| ApiError::bad_request("INVALID_LEDGER_TXN", e.to_string()))?;

    let txn_id = new_id("txn")?;
    let now_str = resolve_optional_entry_timestamp(body.entry_date.as_deref())?;

    // Disimpan dengan `kind = 'kas_expense'` + `ref_type = 'kas_income'` agar non-destruktif terhadap
    // constraint CHECK `ledger_txns` sekaligus tetap mewajibkan `reason` di level database.
    let mut stmts = vec![db
        .prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, reason, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'kas_expense', 'kas_income', ?2, ?3, ?4, ?5, 0, ?6)",
        )
        .bind(&[
            txn_id.clone().into(),
            gid.clone().into(),
            idem_key.into(),
            reason.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?];

    for entry in txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                txn_id.clone().into(),
                gid.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[txn_id.clone().into()])?,
    );
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE group_id = ?1")
            .bind(&[gid.clone().into()])?,
    );

    db.batch(stmts).await?;

    let kas_balance: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'kas'",
        )
        .bind(&[gid.clone().into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    let raw_holding: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'holding'",
        )
        .bind(&[gid.into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    Ok(ok_json(json!({
        "ledger_txn_id": txn_id,
        "amount": body.amount,
        "kas_balance": kas_balance,
        "treasury_balance": -raw_holding,
        "reason": reason,
        "idempotent_replay": false
    })))
}

#[derive(Deserialize)]
pub struct KasBatchRowInput {
    pub entry_date: Option<String>,
    pub description: String,
    #[serde(default)]
    pub debit: i64,
    #[serde(default)]
    pub credit: i64,
}

#[derive(Deserialize)]
pub struct RecordKasBatchRequest {
    pub rows: Vec<KasBatchRowInput>,
}

/// `POST /api/groups/:gid/kas-batch` - impor/input massal baris mutasi kas ala Google Sheet
/// (mendukung tanggal historis, kolom Debit/Kredit terpisah maupun neto pada 1 baris saldo awal).
#[worker::send]
pub async fn record_kas_batch(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<RecordKasBatchRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idem_key = require_idempotency_key(&headers)?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    if body.rows.is_empty() || body.rows.len() > 100 {
        return Err(ApiError::bad_request(
            "INVALID_KAS_BATCH_SIZE",
            "Jumlah baris mutasi kas harus antara 1 sampai 100 baris per penyimpanan.",
        ));
    }

    let first_idem_key = format!("{idem_key}:0");
    let existing: Option<ExistingTxnRow> = db
        .prepare(
            "SELECT id FROM ledger_txns
             WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[gid.clone().into(), first_idem_key.into()])?
        .first(None)
        .await?;
    if existing.is_some() {
        let kas_balance: i64 = db
            .prepare(
                "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
                 WHERE group_id = ?1 AND account = 'kas'",
            )
            .bind(&[gid.clone().into()])?
            .first::<BalanceSumRow>(None)
            .await?
            .map(|r| r.total)
            .unwrap_or(0);
        let raw_holding: i64 = db
            .prepare(
                "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
                 WHERE group_id = ?1 AND account = 'holding'",
            )
            .bind(&[gid.into()])?
            .first::<BalanceSumRow>(None)
            .await?
            .map(|r| r.total)
            .unwrap_or(0);
        return Ok(ok_json(json!({
            "imported_count": body.rows.len(),
            "kas_balance": kas_balance,
            "treasury_balance": -raw_holding,
            "idempotent_replay": true
        })));
    }

    let initial_kas: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'kas'",
        )
        .bind(&[gid.clone().into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    // Parse semua tanggal terlebih dulu agar baris pembuka tanpa tanggal (mis. "-")
    // dapat ditempatkan rapi di awal tanggal paling tua.
    let mut parsed_dates: Vec<Option<(i32, u32, u32)>> = Vec::with_capacity(body.rows.len());
    let mut earliest_date: Option<(i32, u32, u32)> = None;
    for (idx, row) in body.rows.iter().enumerate() {
        let parsed = match row.entry_date.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(raw) => {
                let ymd = parse_entry_date_ymd(raw).map_err(|_| {
                    ApiError::bad_request(
                        "INVALID_ENTRY_DATE",
                        format!("Tanggal pada baris ke-{} tidak valid ({raw}). Gunakan format YYYY-MM-DD.", idx + 1),
                    )
                })?;
                if earliest_date.is_none_or(|cur| ymd < cur) {
                    earliest_date = Some(ymd);
                }
                Some(ymd)
            }
            None => None,
        };
        parsed_dates.push(parsed);
    }

    struct PreparedKasRow {
        is_income: bool,
        amount: i64,
        reason: String,
        created_at: String,
        idem_key: String,
    }

    let now_fallback = now_iso8601_utc();
    let mut running_kas = initial_kas;
    let mut total_debit: i64 = 0;
    let mut total_credit: i64 = 0;
    let mut prepared: Vec<PreparedKasRow> = Vec::with_capacity(body.rows.len());

    for (idx, row) in body.rows.iter().enumerate() {
        let row_no = idx + 1;
        let desc = row.description.trim();
        if desc.is_empty() || desc.chars().count() > 200 {
            return Err(ApiError::bad_request(
                "MISSING_REASON",
                format!("Keterangan pada baris ke-{row_no} wajib diisi (maksimal 200 karakter)."),
            ));
        }
        if row.debit < 0 || row.credit < 0 {
            return Err(ApiError::bad_request(
                "INVALID_KAS_ROW",
                format!("Nominal Debit/Kredit pada baris ke-{row_no} tidak boleh negatif."),
            ));
        }
        if row.debit == 0 && row.credit == 0 {
            return Err(ApiError::bad_request(
                "INVALID_KAS_ROW",
                format!("Baris ke-{row_no} (\"{desc}\") harus memiliki nominal Debit atau Kredit lebih dari Rp0."),
            ));
        }

        let net = row
            .debit
            .checked_sub(row.credit)
            .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Nominal terlalu besar."))?;
        if net == 0 {
            return Err(ApiError::bad_request(
                "INVALID_KAS_ROW",
                format!("Baris ke-{row_no} (\"{desc}\") memiliki Debit dan Kredit yang sama (selisih Rp0)."),
            ));
        }

        let next_kas = running_kas
            .checked_add(net)
            .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Akumulasi saldo terlalu besar."))?;
        if next_kas < 0 {
            return Err(ApiError::bad_request(
                "KAS_WOULD_BE_NEGATIVE",
                format!(
                    "Baris ke-{row_no} (\"{desc}\") membuat saldo Kas Grup minus ({}). Catat saldo awal atau pemasukan terlebih dahulu.",
                    crate::routes::ledger::format_rupiah_id(next_kas)
                ),
            ));
        }
        running_kas = next_kas;

        let is_income = net > 0;
        let amount = net.abs();
        if is_income {
            total_debit = total_debit
                .checked_add(amount)
                .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Total debit terlalu besar."))?;
        } else {
            total_credit = total_credit
                .checked_add(amount)
                .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Total kredit terlalu besar."))?;
        }

        let reason = if row.debit > 0 && row.credit > 0 {
            let full = format!(
                "{desc} (Debit {} · Kredit {})",
                crate::routes::ledger::format_rupiah_id(row.debit),
                crate::routes::ledger::format_rupiah_id(row.credit)
            );
            full.chars().take(200).collect::<String>()
        } else {
            desc.to_string()
        };

        let created_at = match parsed_dates[idx] {
            Some((y, m, d)) => format_entry_timestamp(y, m, d, 5, idx),
            None => match earliest_date {
                Some((y, m, d)) => format_entry_timestamp(y, m, d, 0, idx),
                None => now_fallback.clone(),
            },
        };

        prepared.push(PreparedKasRow {
            is_income,
            amount,
            reason,
            created_at,
            idem_key: format!("{idem_key}:{idx}"),
        });
    }

    let mut stmts = Vec::with_capacity(prepared.len() * 4 + 1);
    for item in &prepared {
        let txn = if item.is_income {
            BalancedLedgerTxn::kas_income(item.amount, &item.reason)
        } else {
            BalancedLedgerTxn::kas_expense(item.amount, &item.reason)
        }
        .map_err(|e| ApiError::bad_request("INVALID_LEDGER_TXN", e.to_string()))?;

        let txn_id = new_id("txn")?;
        let ref_type = if item.is_income { "kas_income" } else { "kas" };

        stmts.push(
            db.prepare(
                "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, reason, created_by_user_id, sealed, created_at)
                 VALUES (?1, ?2, 'kas_expense', ?3, ?2, ?4, ?5, ?6, 0, ?7)",
            )
            .bind(&[
                txn_id.clone().into(),
                gid.clone().into(),
                ref_type.into(),
                item.idem_key.clone().into(),
                item.reason.clone().into(),
                user.user_id.clone().into(),
                item.created_at.clone().into(),
            ])?,
        );

        for entry in txn.entries() {
            let eid = new_id("ent")?;
            stmts.push(
                db.prepare(
                    "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .bind(&[
                    eid.into(),
                    txn_id.clone().into(),
                    gid.clone().into(),
                    entry.account.as_db_key().into(),
                    d1_rupiah_js(entry.amount)?,
                    item.created_at.clone().into(),
                ])?,
            );
        }

        stmts.push(
            db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
                .bind(&[txn_id.into()])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE group_id = ?1")
            .bind(&[gid.clone().into()])?,
    );

    db.batch(stmts).await?;

    let raw_holding: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS total FROM ledger_entries
             WHERE group_id = ?1 AND account = 'holding'",
        )
        .bind(&[gid.into()])?
        .first::<BalanceSumRow>(None)
        .await?
        .map(|r| r.total)
        .unwrap_or(0);

    Ok(ok_json(json!({
        "imported_count": prepared.len(),
        "total_debit": total_debit,
        "total_credit": total_credit,
        "net_kas_delta": running_kas - initial_kas,
        "kas_balance": running_kas,
        "treasury_balance": -raw_holding,
        "idempotent_replay": false
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_and_rejects_invalid_entry_dates() {
        assert_eq!(parse_entry_date_ymd("2026-01-31").unwrap(), (2026, 1, 31));
        assert_eq!(parse_entry_date_ymd("2024-02-29").unwrap(), (2024, 2, 29));
        assert!(parse_entry_date_ymd("2026-02-29").is_err());
        assert!(parse_entry_date_ymd("2026-09-31").is_err());
        assert!(parse_entry_date_ymd("31-01-2026").is_err());
        assert_eq!(
            format_entry_timestamp(2026, 9, 26, 5, 11),
            "2026-09-26T05:00:11Z"
        );
    }
}
