//! Endpoint Pengingat H+1 (`PP-SHR-02`) & Metrik Validasi MVP + Kuota Paket (`PP-REL-02`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{D1Database, Env};

use crate::{
    authz::{require_auth_user, require_group_host},
    cron::parse_iso8601_utc_to_unix,
    db::{format_iso8601_utc, new_id, now_iso8601_utc, now_unix_secs},
    error::{ok_json, ApiEnvelope, ApiError},
};

pub const FREE_MAX_ACTIVE_GROUPS: i64 = 1;
pub const FREE_MAX_ACTIVE_SCHEDULES: i64 = 1;
pub const FREE_MAX_PARTICIPANTS_PER_SESSION: i64 = 20;
pub const PRO_MAX_PARTICIPANTS_PER_SESSION: i64 = 60;

#[derive(Debug, Clone, Serialize)]
pub struct PlanQuotaSettings {
    pub free_max_active_groups: i64,
    pub free_max_active_schedules: i64,
    pub free_max_participants_per_session: i64,
    pub pro_max_participants_per_session: i64,
}

impl Default for PlanQuotaSettings {
    fn default() -> Self {
        Self {
            free_max_active_groups: FREE_MAX_ACTIVE_GROUPS,
            free_max_active_schedules: FREE_MAX_ACTIVE_SCHEDULES,
            free_max_participants_per_session: FREE_MAX_PARTICIPANTS_PER_SESSION,
            pro_max_participants_per_session: PRO_MAX_PARTICIPANTS_PER_SESSION,
        }
    }
}

/// Memuat pengaturan kuota paket dinamis dari tabel `app_settings` dengan fallback aman ke nilai bawaan.
pub async fn load_plan_quota_settings(db: &D1Database) -> PlanQuotaSettings {
    let mut cfg = PlanQuotaSettings::default();
    #[derive(Deserialize)]
    struct SettingRow {
        key: String,
        value: String,
    }
    let Ok(res) = db
        .prepare(
            "SELECT key, value FROM app_settings
             WHERE key IN (
                 'free_max_active_groups',
                 'free_max_active_schedules',
                 'free_max_participants_per_session',
                 'pro_max_participants_per_session'
             )",
        )
        .all()
        .await
    else {
        return cfg;
    };
    let Ok(rows) = res.results::<SettingRow>() else {
        return cfg;
    };
    for r in rows {
        if let Ok(v) = r.value.trim().parse::<i64>() {
            match r.key.as_str() {
                "free_max_active_groups" if (1..=1000).contains(&v) => {
                    cfg.free_max_active_groups = v;
                }
                "free_max_active_schedules" if (1..=100).contains(&v) => {
                    cfg.free_max_active_schedules = v;
                }
                "free_max_participants_per_session" if (2..=500).contains(&v) => {
                    cfg.free_max_participants_per_session = v;
                }
                "pro_max_participants_per_session" if (2..=1000).contains(&v) => {
                    cfg.pro_max_participants_per_session = v;
                }
                _ => {}
            }
        }
    }
    if cfg.pro_max_participants_per_session < cfg.free_max_participants_per_session {
        cfg.pro_max_participants_per_session = cfg.free_max_participants_per_session;
    }
    cfg
}

/// Catat kunjungan tautan publik tanpa PII (`share` | `rsvp` | `bill`) secara best-effort.
pub async fn record_public_link_view(db: &D1Database, group_id: &str, link_kind: &str) {
    if !matches!(link_kind, "share" | "rsvp" | "bill") {
        return;
    }
    let Ok(id) = new_id("plv") else {
        return;
    };
    let now_str = now_iso8601_utc();
    if let Ok(stmt) = db
        .prepare(
            "INSERT INTO public_link_views (id, group_id, link_kind, viewed_at)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&[id.into(), group_id.into(), link_kind.into(), now_str.into()])
    {
        let _ = stmt.run().await;
    }
}

pub fn compute_median_i64(values: &mut [i64]) -> Option<i64> {
    if values.is_empty() {
        return None;
    }
    values.sort_unstable();
    let mid = values.len() / 2;
    if values.len() % 2 == 1 {
        Some(values[mid])
    } else {
        Some((values[mid - 1] + values[mid]) / 2)
    }
}

#[derive(Debug, Deserialize)]
struct OverdueBillDbRow {
    bill_id: String,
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
pub struct OverdueBillReminder {
    pub bill_id: String,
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

/// `GET /api/groups/:gid/reminders` — daftar tagihan terbuka > 24 jam (H+1) untuk kartu *"Ingatkan X orang"* (`PP-SHR-02`).
#[worker::send]
pub async fn list_group_reminders(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<Vec<OverdueBillReminder>>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let now_secs = now_unix_secs();
    let cutoff_iso = format_iso8601_utc(now_secs - 86_400);

    let rows: Vec<OverdueBillDbRow> = db
        .prepare(
            "SELECT b.id AS bill_id, b.session_id, s.title AS session_title,
                    b.member_id, gm.display_name, gm.phone,
                    MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied) AS remaining_due,
                    b.status, b.bill_token, b.created_at AS issued_at
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             JOIN group_members gm ON gm.id = b.member_id
             WHERE s.group_id = ?1
               AND b.status IN ('unpaid', 'partial')
               AND b.created_at <= ?2
             ORDER BY b.created_at ASC, gm.display_name ASC",
        )
        .bind(&[gid.into(), cutoff_iso.into()])?
        .all()
        .await?
        .results()?;

    let reminders = rows
        .into_iter()
        .filter(|r| r.remaining_due > 0)
        .map(|r| {
            let issued_secs = parse_iso8601_utc_to_unix(&r.issued_at);
            let hours_overdue = if issued_secs > 0 {
                ((now_secs - issued_secs) / 3600).max(24)
            } else {
                24
            };
            OverdueBillReminder {
                bill_id: r.bill_id,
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

    Ok(ok_json(reminders))
}

/// `GET /api/groups/:gid/metrics` — 4 metrik validasi MVP + kuota paket Gratis/Pro (`PP-REL-02`).
#[worker::send]
pub async fn get_group_metrics(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    #[derive(Deserialize)]
    struct PlanRow {
        plan: String,
    }
    let plan = db
        .prepare("SELECT plan FROM groups WHERE id = ?1 LIMIT 1")
        .bind(&[gid.clone().into()])?
        .first::<PlanRow>(None)
        .await?
        .map(|r| r.plan)
        .unwrap_or_else(|| "free".to_string());

    // Metrik 1: Durasi buat sesi -> terbit (menit)
    #[derive(Deserialize)]
    struct SessionIssueTimingRow {
        session_created_at: String,
        issued_at: String,
    }
    let session_timings: Vec<SessionIssueTimingRow> = db
        .prepare(
            "SELECT s.created_at AS session_created_at, t.created_at AS issued_at
             FROM sessions s
             JOIN ledger_txns t ON t.id = s.issued_txn_id
             WHERE s.group_id = ?1 AND s.issued_txn_id IS NOT NULL",
        )
        .bind(&[gid.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut create_to_issue_mins: Vec<i64> = session_timings
        .iter()
        .filter_map(|r| {
            let start = parse_iso8601_utc_to_unix(&r.session_created_at);
            let end = parse_iso8601_utc_to_unix(&r.issued_at);
            if start <= 0 || end <= 0 {
                return None;
            }
            Some(((end - start).max(0)) / 60)
        })
        .collect();
    let median_create_to_issue_minutes = compute_median_i64(&mut create_to_issue_mins);

    // Metrik 2: Jumlah tagihan terbit
    #[derive(Deserialize)]
    struct CountRow {
        cnt: i64,
    }
    let total_issued_bills = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM bills b
             JOIN sessions s ON s.id = b.session_id
             WHERE s.group_id = ?1 AND b.status != 'void'",
        )
        .bind(&[gid.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    // Metrik 3: Median waktu menuju lunas (jam)
    #[derive(Deserialize)]
    struct PaidBillTimingRow {
        bill_created_at: String,
        last_paid_at: String,
    }
    let paid_timings: Vec<PaidBillTimingRow> = db
        .prepare(
            "SELECT b.created_at AS bill_created_at, MAX(p.paid_at) AS last_paid_at
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             JOIN payments p ON p.bill_id = b.id AND p.reversed_by_txn_id IS NULL
             WHERE s.group_id = ?1 AND b.status = 'paid'
             GROUP BY b.id",
        )
        .bind(&[gid.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut hours_to_paid: Vec<i64> = paid_timings
        .iter()
        .filter_map(|r| {
            let start = parse_iso8601_utc_to_unix(&r.bill_created_at);
            let end = parse_iso8601_utc_to_unix(&r.last_paid_at);
            if start <= 0 || end <= 0 {
                return None;
            }
            Some(((end - start).max(0)) / 3600)
        })
        .collect();
    let median_hours_to_paid = compute_median_i64(&mut hours_to_paid);

    // Metrik 4: Rasio akses tautan publik tanpa login
    #[derive(Deserialize)]
    struct ViewKindRow {
        link_kind: String,
        cnt: i64,
    }
    let view_rows: Vec<ViewKindRow> = match db
        .prepare(
            "SELECT link_kind, COUNT(*) AS cnt FROM public_link_views
             WHERE group_id = ?1
             GROUP BY link_kind",
        )
        .bind(&[gid.clone().into()])
    {
        Ok(stmt) => stmt
            .all()
            .await
            .ok()
            .and_then(|res| res.results::<ViewKindRow>().ok())
            .unwrap_or_default(),
        Err(_) => Vec::new(),
    };

    let mut share_views = 0i64;
    let mut rsvp_views = 0i64;
    let mut bill_views = 0i64;
    for r in view_rows {
        match r.link_kind.as_str() {
            "share" => share_views = r.cnt,
            "rsvp" => rsvp_views = r.cnt,
            "bill" => bill_views = r.cnt,
            _ => {}
        }
    }
    let public_views_total = share_views + rsvp_views + bill_views;
    let public_access_ratio = if total_issued_bills > 0 {
        ((public_views_total as f64 / total_issued_bills as f64) * 100.0).round() / 100.0
    } else {
        0.0
    };

    // Kuota penggunaan aktif untuk guardrail paket Gratis/Pro
    let active_groups = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND g.status = 'active'",
        )
        .bind(&[user.user_id.into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    let active_schedules = db
        .prepare("SELECT COUNT(*) AS cnt FROM schedules WHERE group_id = ?1 AND active = 1")
        .bind(&[gid.into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    let is_pro = plan == "pro";
    let quota_settings = load_plan_quota_settings(&db).await;

    Ok(ok_json(json!({
        "plan": plan,
        "metrics": {
            "median_create_to_issue_minutes": median_create_to_issue_minutes,
            "issued_sessions_count": session_timings.len(),
            "total_issued_bills": total_issued_bills,
            "median_hours_to_paid": median_hours_to_paid,
            "paid_bills_measured": paid_timings.len(),
            "public_views_total": public_views_total,
            "public_views_by_kind": {
                "share": share_views,
                "rsvp": rsvp_views,
                "bill": bill_views,
            },
            "public_access_ratio": public_access_ratio,
        },
        "quota": {
            "active_groups": active_groups,
            "max_active_groups": if is_pro { serde_json::Value::Null } else { json!(quota_settings.free_max_active_groups) },
            "active_schedules": active_schedules,
            "max_active_schedules": if is_pro { serde_json::Value::Null } else { json!(quota_settings.free_max_active_schedules) },
            "max_participants_per_session": if is_pro { quota_settings.pro_max_participants_per_session } else { quota_settings.free_max_participants_per_session },
        }
    })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_median_for_empty_odd_and_even_slices() {
        assert_eq!(compute_median_i64(&mut []), None);
        assert_eq!(compute_median_i64(&mut [12]), Some(12));
        assert_eq!(compute_median_i64(&mut [30, 5, 10]), Some(10));
        assert_eq!(compute_median_i64(&mut [40, 10, 20, 30]), Some(25));
    }
}
