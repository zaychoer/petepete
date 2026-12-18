//! Endpoint Grup, Onboarding Adaptif (`PP-GRP-01`), Pengaturan Grup (`PP-GRP-03`), & Arsip (`PP-AUTH-03`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use settlement_core::{
    schedule::{parse_rrule, parse_wib_time},
    templates::{find_template, GroupTemplatePreset, GROUP_TEMPLATES},
};
use worker::Env;

use crate::{
    authz::{require_auth_user, require_csrf_origin, require_group_host},
    db::{bind_rupiah, new_id, now_iso8601_utc, random_token_b64url},
    error::{ok_json, ApiEnvelope, ApiError},
    routes::members::normalize_wa_phone,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentAccountInfo {
    pub label: String,
    pub number: String,
    pub holder: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PaymentInstructions {
    #[serde(default)]
    pub accounts: Vec<PaymentAccountInfo>,
    pub host_wa_opt_in: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
struct GroupDbRow {
    id: String,
    name: String,
    template: String,
    status: String,
    rounding_unit: i64,
    payment_instructions_json: Option<String>,
    share_token: String,
    plan: String,
    created_at: String,
}

#[derive(Debug, Serialize)]
pub struct GroupSummary {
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
}

impl From<GroupDbRow> for GroupSummary {
    fn from(r: GroupDbRow) -> Self {
        let payment_instructions = r
            .payment_instructions_json
            .as_deref()
            .and_then(|s| serde_json::from_str::<PaymentInstructions>(s).ok());
        let suggested_categories = find_template(&r.template)
            .map(|t| t.categories.to_vec())
            .unwrap_or_else(|| vec!["Lainnya"]);
        Self {
            id: r.id,
            name: r.name,
            template: r.template,
            status: r.status,
            rounding_unit: r.rounding_unit,
            payment_instructions,
            share_token: r.share_token,
            plan: r.plan,
            suggested_categories,
            created_at: r.created_at,
        }
    }
}

/// `GET /api/templates` — daftar 6 preset template onboarding (`PP-GRP-01`).
#[worker::send]
pub async fn list_templates() -> Json<ApiEnvelope<&'static [GroupTemplatePreset]>> {
    ok_json(GROUP_TEMPLATES)
}

/// `GET /api/groups` — daftar grup yang dikelola Host yang sedang login (scoped per `user_id`).
#[worker::send]
pub async fn list_groups(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<Vec<GroupSummary>>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    let rows: Vec<GroupDbRow> = db
        .prepare(
            "SELECT g.id, g.name, g.template, g.status, g.rounding_unit,
                    g.payment_instructions_json, g.share_token, g.plan, g.created_at
             FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1
             ORDER BY g.created_at DESC",
        )
        .bind(&[user.user_id.into()])?
        .all()
        .await?
        .results()?;

    Ok(ok_json(rows.into_iter().map(GroupSummary::from).collect()))
}

#[derive(Deserialize)]
pub struct InitialSessionInput {
    pub title: Option<String>,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub target_budget: Option<i64>,
}

#[derive(Deserialize)]
pub struct InitialScheduleInput {
    pub name: Option<String>,
    pub rrule: String,
    pub default_start_time: String,
    pub lead_days: Option<i64>,
}

#[derive(Deserialize)]
pub struct CreateGroupRequest {
    pub name: String,
    pub template: String,
    /// `"recurring"` (default) atau `"one_off"` (langsung buat 1 `Session` dalam 1 batch).
    pub mode: Option<String>,
    pub rounding_unit: Option<i64>,
    pub initial_session: Option<InitialSessionInput>,
    pub initial_schedule: Option<InitialScheduleInput>,
}

#[derive(Serialize)]
pub struct CreateGroupResponse {
    pub group: GroupSummary,
    pub initial_session_id: Option<String>,
    pub initial_schedule_id: Option<String>,
}

/// `POST /api/groups` — onboarding adaptif Grup Rutin maupun Acara Sekali Jalan (`PP-GRP-01`).
#[worker::send]
pub async fn create_group(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Json(body): Json<CreateGroupRequest>,
) -> Result<Json<ApiEnvelope<CreateGroupResponse>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;

    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(ApiError::bad_request(
            "INVALID_GROUP_NAME",
            "Nama grup wajib diisi (maksimal 80 karakter).",
        ));
    }

    let template = body.template.trim();
    let Some(preset) = find_template(template) else {
        return Err(ApiError::bad_request(
            "INVALID_TEMPLATE",
            "Template grup tidak dikenali.",
        ));
    };

    let rounding_unit = body.rounding_unit.unwrap_or(preset.default_rounding_unit);
    if !matches!(rounding_unit, 1 | 100 | 500 | 1000) {
        return Err(ApiError::bad_request(
            "INVALID_ROUNDING_UNIT",
            "Satuan pembulatan harus salah satu dari Rp1, Rp100, Rp500, atau Rp1.000.",
        ));
    }

    let mode = body.mode.as_deref().unwrap_or(preset.default_mode);
    if mode != "recurring" && mode != "one_off" {
        return Err(ApiError::bad_request(
            "INVALID_MODE",
            "Mode pembuatan harus 'recurring' atau 'one_off'.",
        ));
    }

    let group_id = new_id("grp")?;
    let host_member_id = new_id("mem")?;
    let share_token = random_token_b64url(24)?;
    let now_str = now_iso8601_utc();

    let db = env.d1("DB")?;

    // Guardrail paket Gratis (`PP-REL-02`): maks 1 grup aktif kecuali Host sudah memiliki grup Host Pro
    #[derive(Deserialize)]
    struct HostQuotaRow {
        active_groups: i64,
        pro_groups: i64,
    }
    let quota = db
        .prepare(
            "SELECT COUNT(*) AS active_groups,
                    COALESCE(SUM(CASE WHEN g.plan = 'pro' THEN 1 ELSE 0 END), 0) AS pro_groups
             FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND g.status = 'active'",
        )
        .bind(&[user.user_id.clone().into()])?
        .first::<HostQuotaRow>(None)
        .await?
        .unwrap_or(HostQuotaRow {
            active_groups: 0,
            pro_groups: 0,
        });
    let quota_settings = crate::routes::insights::load_plan_quota_settings(&db).await;
    if quota.pro_groups == 0 && quota.active_groups >= quota_settings.free_max_active_groups {
        return Err(ApiError::forbidden(
            "PLAN_LIMIT_ACTIVE_GROUPS",
            format!(
                "Paket Gratis dibatasi maksimal {} grup aktif. Arsipkan grup yang sudah selesai terlebih dahulu atau aktifkan Host Pro.",
                quota_settings.free_max_active_groups
            ),
        ));
    }

    let initial_plan = if quota.pro_groups > 0 { "pro" } else { "free" };

    let mut stmts = vec![
        db.prepare(
            "INSERT INTO groups (id, name, template, status, rounding_unit, share_token, plan, created_at)
             VALUES (?1, ?2, ?3, 'active', ?4, ?5, ?6, ?7)",
        )
        .bind(&[
            group_id.clone().into(),
            name.into(),
            template.into(),
            (rounding_unit as i32).into(),
            share_token.clone().into(),
            initial_plan.into(),
            now_str.clone().into(),
        ])?,
        db.prepare(
            "INSERT INTO group_members (id, group_id, user_id, display_name, role, default_weight_centi, is_active, created_at)
             VALUES (?1, ?2, ?3, ?4, 'host', 100, 1, ?5)",
        )
        .bind(&[
            host_member_id.clone().into(),
            group_id.clone().into(),
            user.user_id.into(),
            user.display_name.into(),
            now_str.clone().into(),
        ])?,
    ];

    let mut initial_session_id: Option<String> = None;
    let mut initial_schedule_id: Option<String> = None;

    if mode == "one_off" {
        let sess_in = body.initial_session.unwrap_or(InitialSessionInput {
            title: Some(name.to_string()),
            starts_at: now_str.clone(),
            ends_at: None,
            target_budget: None,
        });
        let sess_title = sess_in
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name);
        if let Some(tb) = sess_in.target_budget {
            if tb < 0 {
                return Err(ApiError::bad_request(
                    "INVALID_TARGET_BUDGET",
                    "Target anggaran tidak boleh negatif.",
                ));
            }
            let _ = bind_rupiah(tb)?;
        }

        let sid = new_id("ses")?;
        let rsvp_token = random_token_b64url(24)?;
        let budget_param: worker::wasm_bindgen::JsValue = match sess_in.target_budget {
            Some(b) => match bind_rupiah(b)? {
                worker::d1::D1Type::Integer(v) => v.into(),
                worker::d1::D1Type::Real(v) => v.into(),
                _ => worker::wasm_bindgen::JsValue::NULL,
            },
            None => worker::wasm_bindgen::JsValue::NULL,
        };
        let ends_param: worker::wasm_bindgen::JsValue = match sess_in.ends_at {
            Some(ref e) if !e.trim().is_empty() => e.trim().into(),
            _ => worker::wasm_bindgen::JsValue::NULL,
        };

        stmts.push(
            db.prepare(
                "INSERT INTO sessions (id, group_id, title, starts_at, ends_at, target_budget, status, rsvp_token, rsvp_version, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'draft', ?7, 1, ?8)",
            )
            .bind(&[
                sid.clone().into(),
                group_id.clone().into(),
                sess_title.into(),
                sess_in.starts_at.trim().into(),
                ends_param,
                budget_param,
                rsvp_token.into(),
                now_str.clone().into(),
            ])?,
        );
        stmts.push(
            db.prepare(
                "INSERT INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi)
                 VALUES (?1, ?2, 'yes', 1, 100)",
            )
            .bind(&[sid.clone().into(), host_member_id.into()])?,
        );
        initial_session_id = Some(sid);
    } else if let Some(sched) = body.initial_schedule {
        parse_rrule(&sched.rrule)
            .map_err(|e| ApiError::bad_request("INVALID_RRULE", e.to_string()))?;
        parse_wib_time(&sched.default_start_time)
            .map_err(|e| ApiError::bad_request("INVALID_START_TIME", e.to_string()))?;
        let lead_days = sched.lead_days.unwrap_or(3);
        if !(1..=7).contains(&lead_days) {
            return Err(ApiError::bad_request(
                "INVALID_LEAD_DAYS",
                "Jadwal pembuatan sesi (lead_days) harus antara 1 sampai 7 hari.",
            ));
        }

        let sc_id = new_id("sch")?;
        let sc_name = sched
            .name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(name);

        stmts.push(
            db.prepare(
                "INSERT INTO schedules (id, group_id, name, rrule, default_start_time, cost_template_json, lead_days, active, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, '[]', ?6, 1, ?7)",
            )
            .bind(&[
                sc_id.clone().into(),
                group_id.clone().into(),
                sc_name.into(),
                sched.rrule.trim().into(),
                sched.default_start_time.trim().into(),
                (lead_days as i32).into(),
                now_str.clone().into(),
            ])?,
        );
        initial_schedule_id = Some(sc_id);
    }

    db.batch(stmts).await?;

    let group = GroupSummary {
        id: group_id,
        name: name.to_string(),
        template: template.to_string(),
        status: "active".to_string(),
        rounding_unit,
        payment_instructions: None,
        share_token,
        plan: initial_plan.to_string(),
        suggested_categories: preset.categories.to_vec(),
        created_at: now_str,
    };

    Ok(ok_json(CreateGroupResponse {
        group,
        initial_session_id,
        initial_schedule_id,
    }))
}

/// `GET /api/groups/:gid` — baca detail grup (wajib Host grup terkait).
#[worker::send]
pub async fn get_group(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<GroupSummary>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _host_member_id = require_group_host(&db, &user.user_id, &gid).await?;

    let row: Option<GroupDbRow> = db
        .prepare(
            "SELECT id, name, template, status, rounding_unit,
                    payment_instructions_json, share_token, plan, created_at
             FROM groups WHERE id = ?1 LIMIT 1",
        )
        .bind(&[gid.into()])?
        .first(None)
        .await?;

    let Some(row) = row else {
        return Err(ApiError::not_found("Grup tidak ditemukan."));
    };
    Ok(ok_json(GroupSummary::from(row)))
}

#[derive(Deserialize)]
pub struct PatchGroupRequest {
    pub name: Option<String>,
    pub status: Option<String>,
    pub rounding_unit: Option<i64>,
    pub payment_instructions: Option<PaymentInstructions>,
}

/// `PATCH /api/groups/:gid` — ubah pengaturan grup (`rounding_unit`, Instruksi Pembayaran, nama, arsip — `PP-GRP-03`).
#[worker::send]
pub async fn patch_group(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<PatchGroupRequest>,
) -> Result<Json<ApiEnvelope<GroupSummary>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _host_member_id = require_group_host(&db, &user.user_id, &gid).await?;

    let mut stmts = Vec::new();

    if let Some(ref raw_name) = body.name {
        let name = raw_name.trim();
        if name.is_empty() || name.chars().count() > 80 {
            return Err(ApiError::bad_request(
                "INVALID_GROUP_NAME",
                "Nama grup wajib diisi (maksimal 80 karakter).",
            ));
        }
        stmts.push(
            db.prepare("UPDATE groups SET name = ?1 WHERE id = ?2")
                .bind(&[name.into(), gid.clone().into()])?,
        );
    }

    if let Some(ru) = body.rounding_unit {
        if !matches!(ru, 1 | 100 | 500 | 1000) {
            return Err(ApiError::bad_request(
                "INVALID_ROUNDING_UNIT",
                "Satuan pembulatan harus Rp1, Rp100, Rp500, atau Rp1.000.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE groups SET rounding_unit = ?1 WHERE id = ?2")
                .bind(&[(ru as i32).into(), gid.clone().into()])?,
        );
    }

    if let Some(mut instr) = body.payment_instructions {
        if instr.accounts.len() > 5 {
            return Err(ApiError::bad_request(
                "TOO_MANY_ACCOUNTS",
                "Maksimal 5 rekening/e-wallet dalam Instruksi Pembayaran.",
            ));
        }
        for acc in &mut instr.accounts {
            acc.label = acc.label.trim().to_string();
            acc.number = acc.number.trim().to_string();
            acc.holder = acc.holder.trim().to_string();
            if acc.label.is_empty() || acc.number.is_empty() {
                return Err(ApiError::bad_request(
                    "INVALID_PAYMENT_ACCOUNT",
                    "Nama bank/e-wallet dan nomor tujuan wajib diisi.",
                ));
            }
        }
        instr.host_wa_opt_in = instr
            .host_wa_opt_in
            .as_deref()
            .and_then(normalize_wa_phone);
        instr.note = instr
            .note
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from);

        let serialized = serde_json::to_string(&instr)
            .map_err(|_| ApiError::internal("Gagal serialisasi Instruksi Pembayaran"))?;
        stmts.push(
            db.prepare("UPDATE groups SET payment_instructions_json = ?1 WHERE id = ?2")
                .bind(&[serialized.into(), gid.clone().into()])?,
        );
    }

    if let Some(ref status) = body.status {
        if status != "active" && status != "archived" {
            return Err(ApiError::bad_request(
                "INVALID_STATUS",
                "Status grup harus 'active' atau 'archived'.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE groups SET status = ?1 WHERE id = ?2")
                .bind(&[status.as_str().into(), gid.clone().into()])?,
        );
        if status == "archived" {
            stmts.push(
                db.prepare("UPDATE schedules SET active = 0 WHERE group_id = ?1")
                    .bind(&[gid.clone().into()])?,
            );
        }
    }

    if !stmts.is_empty() {
        db.batch(stmts).await?;
    }

    let updated: GroupDbRow = db
        .prepare(
            "SELECT id, name, template, status, rounding_unit,
                    payment_instructions_json, share_token, plan, created_at
             FROM groups WHERE id = ?1 LIMIT 1",
        )
        .bind(&[gid.into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Grup tidak ditemukan."))?;

    Ok(ok_json(GroupSummary::from(updated)))
}

/// `POST /api/groups/:gid/reset-share-token` — putar ulang *Share Link* grup (`PP-GRP-03`).
#[worker::send]
pub async fn reset_share_token(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _host_member_id = require_group_host(&db, &user.user_id, &gid).await?;

    let new_token = random_token_b64url(24)?;
    db.prepare("UPDATE groups SET share_token = ?1 WHERE id = ?2")
        .bind(&[new_token.clone().into(), gid.into()])?
        .run()
        .await?;

    Ok(ok_json(json!({ "share_token": new_token })))
}
