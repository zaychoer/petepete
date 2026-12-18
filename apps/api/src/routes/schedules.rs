//! Manajemen Jadwal Rutin (`Schedule`) per Grup (`PP-GRP-04`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use settlement_core::schedule::{parse_rrule, parse_wib_time};
use worker::Env;

use crate::{
    authz::{require_auth_user, require_csrf_origin, require_group_host},
    db::{bind_rupiah, new_id, now_iso8601_utc},
    error::{ok_json, ApiEnvelope, ApiError},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostTemplateItem {
    pub category: String,
    pub label: String,
    #[serde(default = "default_qty")]
    pub quantity: i64,
    pub unit_price: i64,
}

fn default_qty() -> i64 {
    1
}

#[derive(Debug, Deserialize)]
struct ScheduleDbRow {
    id: String,
    group_id: String,
    name: String,
    rrule: String,
    default_start_time: String,
    cost_template_json: String,
    lead_days: i64,
    active: i64,
    created_at: String,
}

#[derive(Debug, Serialize)]
pub struct ScheduleResponse {
    pub id: String,
    pub group_id: String,
    pub name: String,
    pub rrule: String,
    pub default_start_time: String,
    pub cost_template: Vec<CostTemplateItem>,
    pub lead_days: i64,
    pub active: bool,
    pub created_at: String,
}

impl From<ScheduleDbRow> for ScheduleResponse {
    fn from(r: ScheduleDbRow) -> Self {
        let cost_template =
            serde_json::from_str::<Vec<CostTemplateItem>>(&r.cost_template_json).unwrap_or_default();
        Self {
            id: r.id,
            group_id: r.group_id,
            name: r.name,
            rrule: r.rrule,
            default_start_time: r.default_start_time,
            cost_template,
            lead_days: r.lead_days,
            active: r.active == 1,
            created_at: r.created_at,
        }
    }
}

fn validate_cost_template(items: &[CostTemplateItem]) -> Result<String, ApiError> {
    if items.len() > 20 {
        return Err(ApiError::bad_request(
            "TOO_MANY_TEMPLATE_ITEMS",
            "Maksimal 20 pos biaya bawaan per jadwal.",
        ));
    }
    for item in items {
        if item.category.trim().is_empty() || item.label.trim().is_empty() {
            return Err(ApiError::bad_request(
                "INVALID_COST_TEMPLATE",
                "Kategori dan nama pos biaya bawaan wajib diisi.",
            ));
        }
        if item.quantity < 1 || item.unit_price < 0 {
            return Err(ApiError::bad_request(
                "INVALID_COST_TEMPLATE",
                "Jumlah minimal 1 dan harga satuan tidak boleh negatif.",
            ));
        }
        let total = item
            .quantity
            .checked_mul(item.unit_price)
            .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Nominal terlalu besar."))?;
        let _ = bind_rupiah(total)?;
    }
    serde_json::to_string(items)
        .map_err(|_| ApiError::internal("Gagal serialisasi template biaya"))
}

/// `GET /api/groups/:gid/schedules`
#[worker::send]
pub async fn list_schedules(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<Vec<ScheduleResponse>>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let rows: Vec<ScheduleDbRow> = db
        .prepare(
            "SELECT id, group_id, name, rrule, default_start_time, cost_template_json, lead_days, active, created_at
             FROM schedules WHERE group_id = ?1 ORDER BY created_at DESC",
        )
        .bind(&[gid.into()])?
        .all()
        .await?
        .results()?;

    Ok(ok_json(rows.into_iter().map(ScheduleResponse::from).collect()))
}

#[derive(Deserialize)]
pub struct CreateScheduleRequest {
    pub name: String,
    pub rrule: String,
    pub default_start_time: String,
    #[serde(default)]
    pub cost_template: Vec<CostTemplateItem>,
    pub lead_days: Option<i64>,
}

/// `POST /api/groups/:gid/schedules`
#[worker::send]
pub async fn create_schedule(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<CreateScheduleRequest>,
) -> Result<Json<ApiEnvelope<ScheduleResponse>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::bad_request(
            "INVALID_SCHEDULE_NAME",
            "Nama jadwal wajib diisi (maksimal 80 karakter).",
        ));
    }
    parse_rrule(&body.rrule)
        .map_err(|e| ApiError::bad_request("INVALID_RRULE", e.to_string()))?;
    parse_wib_time(&body.default_start_time)
        .map_err(|e| ApiError::bad_request("INVALID_START_TIME", e.to_string()))?;

    let lead_days = body.lead_days.unwrap_or(3);
    if !(1..=7).contains(&lead_days) {
        return Err(ApiError::bad_request(
            "INVALID_LEAD_DAYS",
            "Jendela pembuatan sesi (lead_days) harus 1 sampai 7 hari.",
        ));
    }
    let cost_json = validate_cost_template(&body.cost_template)?;

    // Guardrail paket Gratis (`PP-REL-02`): maks 1 jadwal rutin aktif pada grup plan = 'free'
    #[derive(Deserialize)]
    struct ScheduleQuotaRow {
        plan: String,
        active_schedules: i64,
    }
    let sq: Option<ScheduleQuotaRow> = db
        .prepare(
            "SELECT g.plan,
                    (SELECT COUNT(*) FROM schedules s WHERE s.group_id = g.id AND s.active = 1) AS active_schedules
             FROM groups g WHERE g.id = ?1 LIMIT 1",
        )
        .bind(&[gid.clone().into()])?
        .first(None)
        .await?;
    if let Some(sq) = sq {
        let quota_settings = crate::routes::insights::load_plan_quota_settings(&db).await;
        if sq.plan == "free" && sq.active_schedules >= quota_settings.free_max_active_schedules {
            return Err(ApiError::forbidden(
                "PLAN_LIMIT_SCHEDULES",
                format!(
                    "Paket Gratis dibatasi maksimal {} jadwal rutin aktif per grup. Nonaktifkan jadwal lama atau aktifkan Host Pro.",
                    quota_settings.free_max_active_schedules
                ),
            ));
        }
    }

    let sc_id = new_id("sch")?;
    let now_str = now_iso8601_utc();
    db.prepare(
        "INSERT INTO schedules (id, group_id, name, rrule, default_start_time, cost_template_json, lead_days, active, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1, ?8)",
    )
    .bind(&[
        sc_id.clone().into(),
        gid.clone().into(),
        name.into(),
        body.rrule.trim().into(),
        body.default_start_time.trim().into(),
        cost_json.into(),
        (lead_days as i32).into(),
        now_str.clone().into(),
    ])?
    .run()
    .await?;

    Ok(ok_json(ScheduleResponse {
        id: sc_id,
        group_id: gid,
        name: name.to_string(),
        rrule: body.rrule.trim().to_string(),
        default_start_time: body.default_start_time.trim().to_string(),
        cost_template: body.cost_template,
        lead_days,
        active: true,
        created_at: now_str,
    }))
}

#[derive(Deserialize)]
pub struct PatchScheduleRequest {
    pub name: Option<String>,
    pub rrule: Option<String>,
    pub default_start_time: Option<String>,
    pub cost_template: Option<Vec<CostTemplateItem>>,
    pub lead_days: Option<i64>,
    pub active: Option<bool>,
}

/// `PATCH /api/groups/:gid/schedules/:sid`
#[worker::send]
pub async fn patch_schedule(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((gid, sid)): Path<(String, String)>,
    Json(body): Json<PatchScheduleRequest>,
) -> Result<Json<ApiEnvelope<ScheduleResponse>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let mut stmts = Vec::new();
    if let Some(ref raw_name) = body.name {
        let name = raw_name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(ApiError::bad_request(
                "INVALID_SCHEDULE_NAME",
                "Nama jadwal wajib diisi (maksimal 80 karakter).",
            ));
        }
        stmts.push(
            db.prepare("UPDATE schedules SET name = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[name.into(), sid.clone().into(), gid.clone().into()])?,
        );
    }
    if let Some(ref rrule) = body.rrule {
        parse_rrule(rrule)
            .map_err(|e| ApiError::bad_request("INVALID_RRULE", e.to_string()))?;
        stmts.push(
            db.prepare("UPDATE schedules SET rrule = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[rrule.trim().into(), sid.clone().into(), gid.clone().into()])?,
        );
    }
    if let Some(ref start_time) = body.default_start_time {
        parse_wib_time(start_time)
            .map_err(|e| ApiError::bad_request("INVALID_START_TIME", e.to_string()))?;
        stmts.push(
            db.prepare(
                "UPDATE schedules SET default_start_time = ?1 WHERE id = ?2 AND group_id = ?3",
            )
            .bind(&[start_time.trim().into(), sid.clone().into(), gid.clone().into()])?,
        );
    }
    if let Some(ref items) = body.cost_template {
        let cost_json = validate_cost_template(items)?;
        stmts.push(
            db.prepare(
                "UPDATE schedules SET cost_template_json = ?1 WHERE id = ?2 AND group_id = ?3",
            )
            .bind(&[cost_json.into(), sid.clone().into(), gid.clone().into()])?,
        );
    }
    if let Some(ld) = body.lead_days {
        if !(1..=7).contains(&ld) {
            return Err(ApiError::bad_request(
                "INVALID_LEAD_DAYS",
                "lead_days harus 1 sampai 7 hari.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE schedules SET lead_days = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[(ld as i32).into(), sid.clone().into(), gid.clone().into()])?,
        );
    }
    if let Some(active) = body.active {
        stmts.push(
            db.prepare("UPDATE schedules SET active = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[
                    (if active { 1i32 } else { 0i32 }).into(),
                    sid.clone().into(),
                    gid.clone().into(),
                ])?,
        );
    }

    if !stmts.is_empty() {
        db.batch(stmts).await?;
    }

    let updated: ScheduleDbRow = db
        .prepare(
            "SELECT id, group_id, name, rrule, default_start_time, cost_template_json, lead_days, active, created_at
             FROM schedules WHERE id = ?1 AND group_id = ?2 LIMIT 1",
        )
        .bind(&[sid.into(), gid.into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Jadwal rutin tidak ditemukan."))?;

    Ok(ok_json(ScheduleResponse::from(updated)))
}

#[derive(Deserialize)]
struct CountRow {
    cnt: i64,
}

/// `DELETE /api/groups/:gid/schedules/:sid`
#[worker::send]
pub async fn delete_schedule(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((gid, sid)): Path<(String, String)>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let session_count: i64 = db
        .prepare("SELECT COUNT(*) AS cnt FROM sessions WHERE schedule_id = ?1")
        .bind(&[sid.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    if session_count > 0 {
        db.prepare("UPDATE schedules SET active = 0 WHERE id = ?1 AND group_id = ?2")
            .bind(&[sid.into(), gid.into()])?
            .run()
            .await?;
        Ok(ok_json(json!({ "deleted": false, "deactivated": true })))
    } else {
        db.prepare("DELETE FROM schedules WHERE id = ?1 AND group_id = ?2")
            .bind(&[sid.into(), gid.into()])?
            .run()
            .await?;
        Ok(ok_json(json!({ "deleted": true, "deactivated": false })))
    }
}
