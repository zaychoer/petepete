//! Endpoint agregasi lintas grup untuk Petepete v2:
//! - `GET /api/dashboard` (Hero Saldo aktif, daftar grup terperkaya, aktivitas terbaru, pengingat H+1)
//! - `GET /api/activity` (Feed aktivitas lintas grup dengan filter & cursor pagination)

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use settlement_core::templates::find_template;
use worker::{D1Database, Env};

use crate::{
    authz::{require_auth_user, require_group_host},
    cron::parse_iso8601_utc_to_unix,
    db::{format_iso8601_utc, now_unix_secs},
    error::{ok_json, ApiEnvelope, ApiError},
    routes::{groups::PaymentInstructions, ledger::format_rupiah_id},
};

#[derive(Debug, Deserialize)]
struct DashboardGroupDbRow {
    id: String,
    name: String,
    template: String,
    status: String,
    rounding_unit: i64,
    payment_instructions_json: Option<String>,
    share_token: String,
    plan: String,
    created_at: String,
    member_count: i64,
    active_schedules_count: i64,
    open_bills_count: i64,
    open_bills_remaining: i64,
}

#[derive(Debug, Deserialize)]
struct GroupAccountBalanceRow {
    group_id: String,
    account: String,
    balance: i64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupLedgerMetrics {
    pub kas_balance: i64,
    pub raw_holding_balance: i64,
    pub treasury_balance: i64,
    pub total_to_reimburse: i64,
}

#[derive(Debug, Serialize)]
pub struct DashboardTotals {
    pub kas_balance: i64,
    pub treasury_balance: i64,
    pub total_to_reimburse: i64,
    pub total_open_bills: i64,
    pub open_bills_count: i64,
    pub active_groups_count: i64,
    pub archived_groups_count: i64,
    pub overdue_reminders_count: i64,
}

#[derive(Debug, Serialize)]
pub struct DashboardGroupSummary {
    pub id: String,
    pub name: String,
    pub template: String,
    pub status: String,
    pub rounding_unit: i64,
    pub payment_instructions: Option<PaymentInstructions>,
    pub share_token: String,
    pub plan: String,
    pub suggested_categories: Vec<&'static str>,
    pub created_at: String,
    pub member_count: i64,
    pub active_schedules_count: i64,
    pub open_bills_count: i64,
    pub open_bills_remaining: i64,
    pub kas_balance: i64,
    pub treasury_balance: i64,
    pub total_to_reimburse: i64,
}

#[derive(Debug, Deserialize)]
struct CrossOverdueDbRow {
    bill_id: String,
    group_id: String,
    group_name: String,
    session_id: String,
    session_title: String,
    member_id: String,
    display_name: String,
    phone: Option<String>,
    remaining_due: i64,
    status: String,
    bill_token: String,
    issued_at: String,
}

#[derive(Debug, Serialize)]
pub struct CrossGroupOverdueReminder {
    pub bill_id: String,
    pub group_id: String,
    pub group_name: String,
    pub session_id: String,
    pub session_title: String,
    pub member_id: String,
    pub display_name: String,
    pub phone: Option<String>,
    pub remaining_due: i64,
    pub status: String,
    pub bill_token: String,
    pub issued_at: String,
    pub hours_overdue: i64,
}

#[derive(Debug, Serialize)]
pub struct CrossGroupActivityItem {
    pub id: String,
    pub group_id: String,
    pub group_name: String,
    pub kind: String,
    pub ref_type: Option<String>,
    pub ref_id: Option<String>,
    pub is_reversed: bool,
    pub reason: Option<String>,
    pub summary_text: String,
    pub kas_delta: i64,
    pub amount_display: i64,
    pub direction: String,
    pub created_at: String,
}

#[derive(Debug, Serialize)]
pub struct DashboardPayload {
    pub totals: DashboardTotals,
    pub groups: Vec<DashboardGroupSummary>,
    pub recent_activity: Vec<CrossGroupActivityItem>,
    pub overdue_reminders: Vec<CrossGroupOverdueReminder>,
}

#[derive(Debug, Deserialize)]
pub struct ActivityQuery {
    pub group_id: Option<String>,
    pub direction: Option<String>,
    pub kind: Option<String>,
    pub cursor: Option<String>,
    pub limit: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct ActivityPagePayload {
    pub items: Vec<CrossGroupActivityItem>,
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
struct CrossTxnDbRow {
    id: String,
    group_id: String,
    group_name: String,
    kind: String,
    ref_type: Option<String>,
    ref_id: Option<String>,
    reason: Option<String>,
    created_at: String,
    reversed_by_txn_id: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EntryDbRow {
    txn_id: String,
    account: String,
    amount: i64,
}

#[derive(Debug, Deserialize)]
struct IdNameRow {
    id: String,
    name: String,
}

/// Menghitung metrik saldo 3-akun per grup dari agregasi `ledger_entries`.
pub fn aggregate_group_ledgers(
    rows: &[(String, String, i64)],
) -> BTreeMap<String, GroupLedgerMetrics> {
    let mut map: BTreeMap<String, GroupLedgerMetrics> = BTreeMap::new();
    for (group_id, account, balance) in rows {
        let entry = map.entry(group_id.clone()).or_default();
        if account == "kas" {
            entry.kas_balance += *balance;
        } else if account == "holding" {
            entry.raw_holding_balance += *balance;
            entry.treasury_balance = -entry.raw_holding_balance;
        } else if account.starts_with("member:") && *balance > 0 {
            entry.total_to_reimburse += *balance;
        }
    }
    map
}

/// Menentukan arah arus uang (`in` | `out` | `neutral`), `kas_delta`, dan nominal tampil.
pub fn classify_activity_flow(
    effective_kind: &str,
    entries: &[(String, i64)],
) -> (&'static str, i64, i64) {
    let kas_delta: i64 = entries
        .iter()
        .filter(|(a, _)| a == "kas")
        .map(|(_, v)| *v)
        .sum();
    let holding_delta: i64 = entries
        .iter()
        .filter(|(a, _)| a == "holding")
        .map(|(_, v)| *v)
        .sum();
    let member_abs: i64 = entries
        .iter()
        .find(|(a, _)| a.starts_with("member:"))
        .map(|(_, v)| v.abs())
        .unwrap_or(0);
    let total_pos: i64 = entries.iter().filter(|(_, v)| *v > 0).map(|(_, v)| *v).sum();

    match effective_kind {
        "bill_payment" => ("in", kas_delta, member_abs.max(holding_delta.abs())),
        "kas_income" => ("in", kas_delta, kas_delta.abs()),
        "kas_expense" => ("out", kas_delta, kas_delta.abs()),
        "reimbursement" => ("out", kas_delta, member_abs.max(holding_delta.abs())),
        "reversal" => {
            let amt = kas_delta
                .abs()
                .max(holding_delta.abs())
                .max(total_pos);
            if holding_delta < 0 || kas_delta > 0 {
                ("in", kas_delta, amt)
            } else if holding_delta > 0 || kas_delta < 0 {
                ("out", kas_delta, amt)
            } else {
                ("neutral", kas_delta, amt)
            }
        }
        _ => ("neutral", kas_delta, total_pos),
    }
}

fn describe_cross_activity(
    effective_kind: &str,
    ref_id: Option<&str>,
    reason: Option<&str>,
    entries: &[(String, i64)],
    member_names: &BTreeMap<String, String>,
    session_titles: &BTreeMap<String, String>,
) -> String {
    let first_member_name = entries
        .iter()
        .find(|(a, _)| a.starts_with("member:"))
        .and_then(|(a, _)| a.strip_prefix("member:"))
        .and_then(|mid| member_names.get(mid))
        .map(String::as_str)
        .unwrap_or("Anggota");

    match effective_kind {
        "session_issue" => {
            let title = ref_id
                .and_then(|id| session_titles.get(id))
                .map(String::as_str)
                .unwrap_or("Sesi");
            let total_pos: i64 = entries.iter().filter(|(_, v)| *v > 0).map(|(_, v)| *v).sum();
            format!(
                "Tagihan sesi \"{title}\" diterbitkan ({})",
                format_rupiah_id(total_pos)
            )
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
            let amt = entries
                .iter()
                .find(|(a, _)| a.starts_with("member:"))
                .map(|(_, v)| v.abs())
                .unwrap_or(0);
            format!("{first_member_name} bayar {}", format_rupiah_id(amt))
        }
        "reimbursement" => {
            let amt = entries
                .iter()
                .find(|(a, _)| a.starts_with("member:"))
                .map(|(_, v)| v.abs())
                .unwrap_or(0);
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!(
                    "Ganti talangan ke {first_member_name} {} ({r})",
                    format_rupiah_id(amt)
                ),
                None => format!(
                    "Ganti talangan ke {first_member_name} {}",
                    format_rupiah_id(amt)
                ),
            }
        }
        "kas_income" => {
            let amt = entries
                .iter()
                .find(|(a, _)| a == "kas")
                .map(|(_, v)| v.abs())
                .unwrap_or(0);
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!("Kas masuk {}: {r}", format_rupiah_id(amt)),
                None => format!("Kas masuk {}", format_rupiah_id(amt)),
            }
        }
        "kas_expense" => {
            let amt = entries
                .iter()
                .find(|(a, _)| a == "kas")
                .map(|(_, v)| v.abs())
                .unwrap_or(0);
            match reason.filter(|s| !s.trim().is_empty()) {
                Some(r) => format!("Kas keluar {}: {r}", format_rupiah_id(amt)),
                None => format!("Kas keluar {}", format_rupiah_id(amt)),
            }
        }
        "reversal" => match reason.filter(|s| !s.trim().is_empty()) {
            Some(r) => format!("Koreksi transaksi: {r}"),
            None => "Koreksi transaksi".to_string(),
        },
        _ => "Transaksi buku kas".to_string(),
    }
}

async fn load_cross_group_activity(
    db: &D1Database,
    user_id: &str,
    active_groups_only: bool,
    group_id: Option<&str>,
    direction: Option<&str>,
    kind: Option<&str>,
    cursor: Option<&str>,
    limit: i64,
) -> Result<ActivityPagePayload, ApiError> {
    let clamped_limit = limit.clamp(1, 100);
    let fetch_limit = clamped_limit + 1;

    let mut sql = String::from(
        "SELECT t.id, t.group_id, g.name AS group_name, t.kind, t.ref_type, t.ref_id,
                t.reason, t.created_at,
                (SELECT r.id FROM ledger_txns r WHERE r.reverses_txn_id = t.id LIMIT 1) AS reversed_by_txn_id
         FROM ledger_txns t
         JOIN groups g ON g.id = t.group_id
         JOIN group_members host_gm ON host_gm.group_id = g.id
         WHERE host_gm.user_id = ?1 AND host_gm.role = 'host' AND host_gm.is_active = 1
           AND t.sealed = 1",
    );
    let mut binds: Vec<worker::wasm_bindgen::JsValue> = vec![user_id.into()];
    let mut idx = 2usize;

    if active_groups_only {
        sql.push_str(" AND g.status = 'active'");
    }

    if let Some(gid) = group_id.map(str::trim).filter(|s| !s.is_empty()) {
        sql.push_str(&format!(" AND t.group_id = ?{idx}"));
        binds.push(gid.into());
        idx += 1;
    }

    if let Some(dir) = direction.map(str::trim).filter(|s| !s.is_empty()) {
        match dir {
            "in" => {
                sql.push_str(
                    " AND (t.kind = 'bill_payment' OR (t.kind = 'kas_expense' AND t.ref_type = 'kas_income'))",
                );
            }
            "out" => {
                sql.push_str(
                    " AND (t.kind = 'reimbursement' OR (t.kind = 'kas_expense' AND (t.ref_type IS NULL OR t.ref_type != 'kas_income')))",
                );
            }
            _ => {
                return Err(ApiError::bad_request(
                    "INVALID_DIRECTION",
                    "Filter arah transaksi harus 'in' atau 'out'.",
                ));
            }
        }
    }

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
            sql.push_str(
                " AND t.kind = 'session_issue' AND (t.ref_type IS NULL OR t.ref_type != 'session_revision')",
            );
        } else if k == "kas_income" {
            sql.push_str(" AND t.kind = 'kas_expense' AND t.ref_type = 'kas_income'");
        } else if k == "kas_expense" {
            sql.push_str(
                " AND t.kind = 'kas_expense' AND (t.ref_type IS NULL OR t.ref_type != 'kas_income')",
            );
        } else {
            sql.push_str(&format!(" AND t.kind = ?{idx}"));
            binds.push(k.into());
            idx += 1;
        }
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

    let mut txn_rows: Vec<CrossTxnDbRow> = db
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
        return Ok(ActivityPagePayload {
            items: Vec::new(),
            next_cursor: None,
        });
    }

    let mut entries_by_txn: BTreeMap<String, Vec<(String, i64)>> = BTreeMap::new();
    let mut member_ids: BTreeSet<String> = BTreeSet::new();
    let mut session_ids: BTreeSet<String> = BTreeSet::new();

    for t in &txn_rows {
        if t.kind == "session_issue" {
            if let Some(ref sid) = t.ref_id {
                session_ids.insert(sid.clone());
            }
        }
    }

    for chunk in txn_rows.chunks(15) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{i}")).collect();
        let entry_sql = format!(
            "SELECT txn_id, account, amount FROM ledger_entries
             WHERE txn_id IN ({})
             ORDER BY id ASC",
            placeholders.join(", ")
        );
        let entry_binds: Vec<worker::wasm_bindgen::JsValue> =
            chunk.iter().map(|t| t.id.clone().into()).collect();
        let rows: Vec<EntryDbRow> = db
            .prepare(&entry_sql)
            .bind(&entry_binds)?
            .all()
            .await?
            .results()?;

        for e in rows {
            if let Some(mid) = e.account.strip_prefix("member:") {
                member_ids.insert(mid.to_string());
            }
            entries_by_txn
                .entry(e.txn_id)
                .or_default()
                .push((e.account, e.amount));
        }
    }

    let mut member_names: BTreeMap<String, String> = BTreeMap::new();
    let member_vec: Vec<String> = member_ids.into_iter().collect();
    for chunk in member_vec.chunks(15) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{i}")).collect();
        let m_sql = format!(
            "SELECT id, display_name AS name FROM group_members WHERE id IN ({})",
            placeholders.join(", ")
        );
        let m_binds: Vec<worker::wasm_bindgen::JsValue> =
            chunk.iter().map(|id| id.clone().into()).collect();
        let rows: Vec<IdNameRow> = db
            .prepare(&m_sql)
            .bind(&m_binds)?
            .all()
            .await?
            .results()?;
        for r in rows {
            member_names.insert(r.id, r.name);
        }
    }

    let mut session_titles: BTreeMap<String, String> = BTreeMap::new();
    let session_vec: Vec<String> = session_ids.into_iter().collect();
    for chunk in session_vec.chunks(15) {
        let placeholders: Vec<String> = (1..=chunk.len()).map(|i| format!("?{i}")).collect();
        let s_sql = format!(
            "SELECT id, title AS name FROM sessions WHERE id IN ({})",
            placeholders.join(", ")
        );
        let s_binds: Vec<worker::wasm_bindgen::JsValue> =
            chunk.iter().map(|id| id.clone().into()).collect();
        let rows: Vec<IdNameRow> = db
            .prepare(&s_sql)
            .bind(&s_binds)?
            .all()
            .await?
            .results()?;
        for r in rows {
            session_titles.insert(r.id, r.name);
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
            let (direction, kas_delta, amount_display) =
                classify_activity_flow(&effective_kind, &entries);
            let summary_text = describe_cross_activity(
                &effective_kind,
                t.ref_id.as_deref(),
                t.reason.as_deref(),
                &entries,
                &member_names,
                &session_titles,
            );
            CrossGroupActivityItem {
                id: t.id,
                group_id: t.group_id,
                group_name: t.group_name,
                kind: effective_kind,
                ref_type: t.ref_type,
                ref_id: t.ref_id,
                is_reversed: t.reversed_by_txn_id.is_some(),
                reason: t.reason,
                summary_text,
                kas_delta,
                amount_display,
                direction: direction.to_string(),
                created_at: t.created_at,
            }
        })
        .collect();

    Ok(ActivityPagePayload { items, next_cursor })
}

/// `GET /api/dashboard` (Host-only, scoped per `user_id`, grup arsip dikecualikan dari total aktif).
#[worker::send]
pub async fn get_dashboard(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<DashboardPayload>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    // Query 1: Semua grup milik Host beserta hitungan anggota, jadwal aktif, dan tagihan terbuka.
    let group_rows: Vec<DashboardGroupDbRow> = db
        .prepare(
            "SELECT g.id, g.name, g.template, g.status, g.rounding_unit,
                    g.payment_instructions_json, g.share_token, g.plan, g.created_at,
                    (SELECT COUNT(*) FROM group_members m WHERE m.group_id = g.id AND m.is_active = 1) AS member_count,
                    (SELECT COUNT(*) FROM schedules sc WHERE sc.group_id = g.id AND sc.active = 1) AS active_schedules_count,
                    (SELECT COUNT(*) FROM bills b JOIN sessions s ON s.id = b.session_id
                     WHERE s.group_id = g.id AND b.status IN ('unpaid', 'partial')) AS open_bills_count,
                    (SELECT COALESCE(SUM(MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied)), 0)
                     FROM bills b JOIN sessions s ON s.id = b.session_id
                     WHERE s.group_id = g.id AND b.status IN ('unpaid', 'partial')) AS open_bills_remaining
             FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1
             ORDER BY CASE g.status WHEN 'active' THEN 0 ELSE 1 END, g.created_at DESC",
        )
        .bind(&[user.user_id.clone().into()])?
        .all()
        .await?
        .results()?;

    // Query 2: Agregasi saldo 3-akun seluruh grup milik Host dalam satu query.
    let ledger_rows: Vec<GroupAccountBalanceRow> = db
        .prepare(
            "SELECT le.group_id, le.account, COALESCE(SUM(le.amount), 0) AS balance
             FROM ledger_entries le
             JOIN group_members gm ON gm.group_id = le.group_id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1
             GROUP BY le.group_id, le.account",
        )
        .bind(&[user.user_id.clone().into()])?
        .all()
        .await?
        .results()?;

    let ledger_tuples: Vec<(String, String, i64)> = ledger_rows
        .into_iter()
        .map(|r| (r.group_id, r.account, r.balance))
        .collect();
    let ledger_map = aggregate_group_ledgers(&ledger_tuples);

    // Query 3: Daftar pengingat tagihan H+1 lintas grup aktif.
    let now_secs = now_unix_secs();
    let cutoff_iso = format_iso8601_utc(now_secs - 86_400);
    let overdue_rows: Vec<CrossOverdueDbRow> = db
        .prepare(
            "SELECT b.id AS bill_id, s.group_id, g.name AS group_name,
                    b.session_id, s.title AS session_title,
                    b.member_id, m.display_name, m.phone,
                    MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied) AS remaining_due,
                    b.status, b.bill_token, b.created_at AS issued_at
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             JOIN groups g ON g.id = s.group_id
             JOIN group_members host_gm ON host_gm.group_id = g.id
             JOIN group_members m ON m.id = b.member_id
             WHERE host_gm.user_id = ?1 AND host_gm.role = 'host' AND host_gm.is_active = 1
               AND g.status = 'active'
               AND b.status IN ('unpaid', 'partial')
               AND b.created_at <= ?2
             ORDER BY b.created_at ASC, m.display_name ASC
             LIMIT 50",
        )
        .bind(&[user.user_id.clone().into(), cutoff_iso.into()])?
        .all()
        .await?
        .results()?;

    let overdue_reminders: Vec<CrossGroupOverdueReminder> = overdue_rows
        .into_iter()
        .filter(|r| r.remaining_due > 0)
        .map(|r| {
            let issued_secs = parse_iso8601_utc_to_unix(&r.issued_at);
            let hours_overdue = if issued_secs > 0 {
                ((now_secs - issued_secs) / 3600).max(24)
            } else {
                24
            };
            CrossGroupOverdueReminder {
                bill_id: r.bill_id,
                group_id: r.group_id,
                group_name: r.group_name,
                session_id: r.session_id,
                session_title: r.session_title,
                member_id: r.member_id,
                display_name: r.display_name,
                phone: r.phone,
                remaining_due: r.remaining_due,
                status: r.status,
                bill_token: r.bill_token,
                issued_at: r.issued_at,
                hours_overdue,
            }
        })
        .collect();

    let mut totals = DashboardTotals {
        kas_balance: 0,
        treasury_balance: 0,
        total_to_reimburse: 0,
        total_open_bills: 0,
        open_bills_count: 0,
        active_groups_count: 0,
        archived_groups_count: 0,
        overdue_reminders_count: overdue_reminders.len() as i64,
    };

    let mut groups = Vec::with_capacity(group_rows.len());
    for g in group_rows {
        let metrics = ledger_map.get(&g.id).cloned().unwrap_or_default();
        let payment_instructions = g
            .payment_instructions_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<PaymentInstructions>(s).ok());
        let suggested_categories = find_template(&g.template)
            .map(|t| t.categories.to_vec())
            .unwrap_or_else(|| vec!["Lainnya"]);

        if g.status == "active" {
            totals.active_groups_count += 1;
            totals.kas_balance += metrics.kas_balance;
            totals.treasury_balance += metrics.treasury_balance;
            totals.total_to_reimburse += metrics.total_to_reimburse;
            totals.total_open_bills += g.open_bills_remaining;
            totals.open_bills_count += g.open_bills_count;
        } else {
            totals.archived_groups_count += 1;
        }

        groups.push(DashboardGroupSummary {
            id: g.id,
            name: g.name,
            template: g.template,
            status: g.status,
            rounding_unit: g.rounding_unit,
            payment_instructions,
            share_token: g.share_token,
            plan: g.plan,
            suggested_categories,
            created_at: g.created_at,
            member_count: g.member_count,
            active_schedules_count: g.active_schedules_count,
            open_bills_count: g.open_bills_count,
            open_bills_remaining: g.open_bills_remaining,
            kas_balance: metrics.kas_balance,
            treasury_balance: metrics.treasury_balance,
            total_to_reimburse: metrics.total_to_reimburse,
        });
    }

    // Query 4: 20 aktivitas terbaru lintas grup aktif.
    let recent_page =
        load_cross_group_activity(&db, &user.user_id, true, None, None, None, None, 20).await?;

    Ok(ok_json(DashboardPayload {
        totals,
        groups,
        recent_activity: recent_page.items,
        overdue_reminders,
    }))
}

/// `GET /api/activity` (Feed aktivitas lintas grup dengan cursor pagination & filter).
#[worker::send]
pub async fn list_activity(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Query(query): Query<ActivityQuery>,
) -> Result<Json<ApiEnvelope<ActivityPagePayload>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    if let Some(gid) = query.group_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let _ = require_group_host(&db, &user.user_id, gid).await?;
    }

    let page = load_cross_group_activity(
        &db,
        &user.user_id,
        false,
        query.group_id.as_deref(),
        query.direction.as_deref(),
        query.kind.as_deref(),
        query.cursor.as_deref(),
        query.limit.unwrap_or(30),
    )
    .await?;

    Ok(ok_json(page))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregate_group_ledgers_computes_three_accounts_and_reimbursements() {
        let rows = vec![
            ("g1".to_string(), "kas".to_string(), 431_822),
            ("g1".to_string(), "holding".to_string(), -550_000),
            ("g1".to_string(), "member:m1".to_string(), 120_000),
            ("g1".to_string(), "member:m2".to_string(), -50_000),
            ("g2".to_string(), "kas".to_string(), 200_000),
            ("g2".to_string(), "holding".to_string(), -200_000),
        ];

        let map = aggregate_group_ledgers(&rows);
        let g1 = map.get("g1").expect("g1 metrics");
        assert_eq!(g1.kas_balance, 431_822);
        assert_eq!(g1.treasury_balance, 550_000);
        assert_eq!(g1.total_to_reimburse, 120_000);

        let g2 = map.get("g2").expect("g2 metrics");
        assert_eq!(g2.kas_balance, 200_000);
        assert_eq!(g2.treasury_balance, 200_000);
        assert_eq!(g2.total_to_reimburse, 0);
    }

    #[test]
    fn classify_activity_flow_maps_directions_and_amounts() {
        let pay = vec![
            ("holding".to_string(), -50_000),
            ("member:m1".to_string(), 50_000),
        ];
        assert_eq!(classify_activity_flow("bill_payment", &pay), ("in", 0, 50_000));

        let kas_in = vec![
            ("kas".to_string(), 150_000),
            ("holding".to_string(), -150_000),
        ];
        assert_eq!(
            classify_activity_flow("kas_income", &kas_in),
            ("in", 150_000, 150_000)
        );

        let kas_out = vec![
            ("kas".to_string(), -80_000),
            ("holding".to_string(), 80_000),
        ];
        assert_eq!(
            classify_activity_flow("kas_expense", &kas_out),
            ("out", -80_000, 80_000)
        );

        let reimb = vec![
            ("member:m1".to_string(), -450_000),
            ("holding".to_string(), 450_000),
        ];
        assert_eq!(
            classify_activity_flow("reimbursement", &reimb),
            ("out", 0, 450_000)
        );
    }
}
