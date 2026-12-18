//! Endpoint Pengaturan Admin (`/api/admin/*`): kuota paket dinamis & manajemen paket Free/Host Pro.

use std::sync::Arc;

use axum::{
    extract::{Path, Query, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::Env;

use crate::{
    authz::{require_admin_user, require_csrf_origin},
    db::now_iso8601_utc,
    error::{ok_json, ApiEnvelope, ApiError},
    routes::insights::{
        load_plan_quota_settings, PlanQuotaSettings, FREE_MAX_ACTIVE_GROUPS,
        FREE_MAX_ACTIVE_SCHEDULES, FREE_MAX_PARTICIPANTS_PER_SESSION,
        PRO_MAX_PARTICIPANTS_PER_SESSION,
    },
};

#[derive(Deserialize)]
struct AdminSummaryRow {
    total_users: i64,
    total_groups: i64,
    active_groups: i64,
    pro_groups: i64,
    free_groups: i64,
}

#[derive(Deserialize)]
struct UpdatedAtRow {
    updated_at: Option<String>,
}

/// `GET /api/admin/settings` - mengambil pengaturan kuota paket & ringkasan platform.
#[worker::send]
pub async fn get_admin_settings(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    let _admin = require_admin_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    let settings = load_plan_quota_settings(&db).await;
    let updated_at = db
        .prepare("SELECT MAX(updated_at) AS updated_at FROM app_settings")
        .first::<UpdatedAtRow>(None)
        .await
        .ok()
        .flatten()
        .and_then(|r| r.updated_at);

    let summary = db
        .prepare(
            "SELECT
                (SELECT COUNT(*) FROM users WHERE anonymized_at IS NULL) AS total_users,
                (SELECT COUNT(*) FROM groups) AS total_groups,
                (SELECT COUNT(*) FROM groups WHERE status = 'active') AS active_groups,
                (SELECT COUNT(*) FROM groups WHERE plan = 'pro') AS pro_groups,
                (SELECT COUNT(*) FROM groups WHERE plan = 'free') AS free_groups",
        )
        .first::<AdminSummaryRow>(None)
        .await?
        .unwrap_or(AdminSummaryRow {
            total_users: 0,
            total_groups: 0,
            active_groups: 0,
            pro_groups: 0,
            free_groups: 0,
        });

    Ok(ok_json(json!({
        "settings": settings,
        "defaults": {
            "free_max_active_groups": FREE_MAX_ACTIVE_GROUPS,
            "free_max_active_schedules": FREE_MAX_ACTIVE_SCHEDULES,
            "free_max_participants_per_session": FREE_MAX_PARTICIPANTS_PER_SESSION,
            "pro_max_participants_per_session": PRO_MAX_PARTICIPANTS_PER_SESSION,
        },
        "updated_at": updated_at,
        "summary": {
            "total_users": summary.total_users,
            "total_groups": summary.total_groups,
            "active_groups": summary.active_groups,
            "pro_groups": summary.pro_groups,
            "free_groups": summary.free_groups,
        }
    })))
}

#[derive(Deserialize)]
pub struct UpdateAdminSettingsRequest {
    pub free_max_active_groups: i64,
    pub free_max_active_schedules: i64,
    pub free_max_participants_per_session: i64,
    pub pro_max_participants_per_session: i64,
}

/// `PATCH /api/admin/settings` - memperbarui batas kuota Paket Gratis & Host Pro secara atomik.
#[worker::send]
pub async fn patch_admin_settings(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Json(body): Json<UpdateAdminSettingsRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let admin = require_admin_user(&env, &headers).await?;

    if !(1..=1000).contains(&body.free_max_active_groups) {
        return Err(ApiError::bad_request(
            "INVALID_SETTING_VALUE",
            "Maksimal grup aktif (Paket Gratis) harus antara 1 sampai 1.000.",
        ));
    }
    if !(1..=100).contains(&body.free_max_active_schedules) {
        return Err(ApiError::bad_request(
            "INVALID_SETTING_VALUE",
            "Maksimal jadwal rutin aktif per grup (Paket Gratis) harus antara 1 sampai 100.",
        ));
    }
    if !(2..=500).contains(&body.free_max_participants_per_session) {
        return Err(ApiError::bad_request(
            "INVALID_SETTING_VALUE",
            "Maksimal peserta per sesi (Paket Gratis) harus antara 2 sampai 500.",
        ));
    }
    if !(2..=1000).contains(&body.pro_max_participants_per_session) {
        return Err(ApiError::bad_request(
            "INVALID_SETTING_VALUE",
            "Maksimal peserta per sesi (Host Pro) harus antara 2 sampai 1.000.",
        ));
    }
    if body.pro_max_participants_per_session < body.free_max_participants_per_session {
        return Err(ApiError::bad_request(
            "INVALID_SETTING_VALUE",
            "Batas peserta Host Pro tidak boleh lebih kecil dari batas peserta Paket Gratis.",
        ));
    }

    let db = env.d1("DB")?;
    let now_str = now_iso8601_utc();
    let pairs = [
        ("free_max_active_groups", body.free_max_active_groups.to_string()),
        (
            "free_max_active_schedules",
            body.free_max_active_schedules.to_string(),
        ),
        (
            "free_max_participants_per_session",
            body.free_max_participants_per_session.to_string(),
        ),
        (
            "pro_max_participants_per_session",
            body.pro_max_participants_per_session.to_string(),
        ),
    ];

    let mut stmts = Vec::with_capacity(pairs.len());
    for (k, v) in pairs {
        stmts.push(
            db.prepare(
                "INSERT INTO app_settings (key, value, updated_at, updated_by_user_id)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(key) DO UPDATE SET
                   value = excluded.value,
                   updated_at = excluded.updated_at,
                   updated_by_user_id = excluded.updated_by_user_id",
            )
            .bind(&[
                k.into(),
                v.into(),
                now_str.clone().into(),
                admin.user_id.clone().into(),
            ])?,
        );
    }
    db.batch(stmts).await?;

    let updated = PlanQuotaSettings {
        free_max_active_groups: body.free_max_active_groups,
        free_max_active_schedules: body.free_max_active_schedules,
        free_max_participants_per_session: body.free_max_participants_per_session,
        pro_max_participants_per_session: body.pro_max_participants_per_session,
    };

    Ok(ok_json(json!({
        "settings": updated,
        "updated_at": now_str,
    })))
}

#[derive(Deserialize, Default)]
pub struct AdminOverviewQuery {
    pub q: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct AdminHostRow {
    id: String,
    email: Option<String>,
    display_name: String,
    created_at: String,
    active_group_count: i64,
    pro_group_count: i64,
    total_group_count: i64,
}

#[derive(Serialize, Deserialize)]
struct AdminGroupRow {
    id: String,
    name: String,
    template: String,
    status: String,
    plan: String,
    created_at: String,
    host_user_id: Option<String>,
    host_name: Option<String>,
    host_email: Option<String>,
    session_count: i64,
    active_schedules_count: i64,
}

/// `GET /api/admin/overview` - daftar Host & Grup untuk aktivasi/nonaktifkan Host Pro.
#[worker::send]
pub async fn get_admin_overview(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Query(query): Query<AdminOverviewQuery>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    let _admin = require_admin_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    let q_clean = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase());

    let hosts: Vec<AdminHostRow> = db
        .prepare(
            "SELECT u.id, u.email, u.display_name, u.created_at,
                    (SELECT COUNT(*) FROM groups g
                     JOIN group_members gm ON gm.group_id = g.id
                     WHERE gm.user_id = u.id AND gm.role = 'host' AND gm.is_active = 1 AND g.status = 'active') AS active_group_count,
                    (SELECT COUNT(*) FROM groups g
                     JOIN group_members gm ON gm.group_id = g.id
                     WHERE gm.user_id = u.id AND gm.role = 'host' AND gm.is_active = 1 AND g.plan = 'pro') AS pro_group_count,
                    (SELECT COUNT(*) FROM groups g
                     JOIN group_members gm ON gm.group_id = g.id
                     WHERE gm.user_id = u.id AND gm.role = 'host' AND gm.is_active = 1) AS total_group_count
             FROM users u
             WHERE u.anonymized_at IS NULL
             ORDER BY u.created_at DESC
             LIMIT 200",
        )
        .all()
        .await?
        .results()?;

    let groups: Vec<AdminGroupRow> = db
        .prepare(
            "SELECT g.id, g.name, g.template, g.status, g.plan, g.created_at,
                    u.id AS host_user_id,
                    COALESCE(u.display_name, gm.display_name) AS host_name,
                    u.email AS host_email,
                    (SELECT COUNT(*) FROM sessions s WHERE s.group_id = g.id) AS session_count,
                    (SELECT COUNT(*) FROM schedules sc WHERE sc.group_id = g.id AND sc.active = 1) AS active_schedules_count
             FROM groups g
             LEFT JOIN group_members gm ON gm.group_id = g.id AND gm.role = 'host' AND gm.is_active = 1
             LEFT JOIN users u ON u.id = gm.user_id
             ORDER BY g.created_at DESC
             LIMIT 300",
        )
        .all()
        .await?
        .results()?;

    let (filtered_hosts, filtered_groups) = if let Some(ref q) = q_clean {
        let fg: Vec<AdminGroupRow> = groups
            .into_iter()
            .filter(|g| {
                g.name.to_ascii_lowercase().contains(q)
                    || g.host_name
                        .as_deref()
                        .map(|n| n.to_ascii_lowercase().contains(q))
                        .unwrap_or(false)
                    || g.host_email
                        .as_deref()
                        .map(|e| e.to_ascii_lowercase().contains(q))
                        .unwrap_or(false)
            })
            .collect();
        let matched_host_ids: std::collections::BTreeSet<String> = fg
            .iter()
            .filter_map(|g| g.host_user_id.clone())
            .collect();
        let fh: Vec<AdminHostRow> = hosts
            .into_iter()
            .filter(|h| {
                h.display_name.to_ascii_lowercase().contains(q)
                    || h.email
                        .as_deref()
                        .map(|e| e.to_ascii_lowercase().contains(q))
                        .unwrap_or(false)
                    || matched_host_ids.contains(&h.id)
            })
            .collect();
        (fh, fg)
    } else {
        (hosts, groups)
    };

    Ok(ok_json(json!({
        "hosts": filtered_hosts,
        "groups": filtered_groups,
    })))
}

#[derive(Deserialize)]
pub struct UpdatePlanRequest {
    pub plan: String,
}

fn validate_plan(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        "free" => Ok("free"),
        "pro" => Ok("pro"),
        _ => Err(ApiError::bad_request(
            "INVALID_PLAN",
            "Paket harus bernilai 'free' atau 'pro'.",
        )),
    }
}

/// `PATCH /api/admin/groups/:gid/plan` - ubah paket `free` <-> `pro` pada 1 grup.
#[worker::send]
pub async fn patch_admin_group_plan(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<UpdatePlanRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let _admin = require_admin_user(&env, &headers).await?;
    let plan = validate_plan(&body.plan)?;
    let db = env.d1("DB")?;

    #[derive(Deserialize)]
    struct GroupCheckRow {
        id: String,
        name: String,
    }
    let grp: GroupCheckRow = db
        .prepare("SELECT id, name FROM groups WHERE id = ?1 LIMIT 1")
        .bind(&[gid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Grup tidak ditemukan."))?;

    db.prepare("UPDATE groups SET plan = ?1 WHERE id = ?2")
        .bind(&[plan.into(), grp.id.clone().into()])?
        .run()
        .await?;

    Ok(ok_json(json!({
        "group_id": grp.id,
        "group_name": grp.name,
        "plan": plan,
    })))
}

/// `PATCH /api/admin/users/:uid/plan` - ubah paket `free` <-> `pro` untuk seluruh grup milik seorang Host.
#[worker::send]
pub async fn patch_admin_user_plan(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(uid): Path<String>,
    Json(body): Json<UpdatePlanRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let _admin = require_admin_user(&env, &headers).await?;
    let plan = validate_plan(&body.plan)?;
    let db = env.d1("DB")?;

    #[derive(Deserialize)]
    struct UserCheckRow {
        id: String,
        display_name: String,
    }
    let user_row: UserCheckRow = db
        .prepare("SELECT id, display_name FROM users WHERE id = ?1 AND anonymized_at IS NULL LIMIT 1")
        .bind(&[uid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Akun Host tidak ditemukan."))?;

    #[derive(Deserialize)]
    struct CountRow {
        cnt: i64,
    }
    let group_count = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1",
        )
        .bind(&[user_row.id.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    db.prepare(
        "UPDATE groups
         SET plan = ?1
         WHERE id IN (
             SELECT group_id FROM group_members
             WHERE user_id = ?2 AND role = 'host' AND is_active = 1
         )",
    )
    .bind(&[plan.into(), user_row.id.clone().into()])?
    .run()
    .await?;

    Ok(ok_json(json!({
        "user_id": user_row.id,
        "display_name": user_row.display_name,
        "plan": plan,
        "updated_groups_count": group_count,
    })))
}
