//! Endpoint Sesi, Pos Biaya, Peserta, Pratinjau, Terbit Tagihan (atomik + FIFO) & Batalkan Tagihan
//! (`PP-SES-01..03`, `PP-SES-05`, `PP-CALC-02`, `PP-CALC-03`).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use settlement_core::{
    calc::{
        build_session_issue_ledger_txn, compute_fifo_allocations, preview_session, CostItemInput,
        CostScope, OpenPriorBill, ParticipantInput, SessionCalcInput, SessionPreviewResult,
    },
    templates::find_template,
};
use worker::{D1Database, Env};

use crate::{
    authz::{require_auth_user, require_csrf_origin, require_group_host},
    db::{bind_rupiah, new_id, now_iso8601_utc, random_token_b64url},
    error::{ok_json, ApiEnvelope, ApiError},
};

fn d1_rupiah_js(amount: i64) -> Result<worker::wasm_bindgen::JsValue, ApiError> {
    match bind_rupiah(amount)? {
        worker::d1::D1Type::Integer(v) => Ok(v.into()),
        worker::d1::D1Type::Real(v) => Ok(v.into()),
        _ => Ok(0i32.into()),
    }
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SessionListItem {
    pub id: String,
    pub group_id: String,
    pub schedule_id: Option<String>,
    pub title: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub target_budget: Option<i64>,
    pub status: String,
    pub rsvp_token: String,
    pub total_cost: i64,
    pub billed_count: i64,
    pub paid_count: i64,
    pub created_at: String,
}

/// `GET /api/groups/:gid/sessions` — daftar sesi pada grup untuk Beranda Grup (`PP-SES-01`).
#[worker::send]
pub async fn list_group_sessions(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<Vec<SessionListItem>>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let rows: Vec<SessionListItem> = db
        .prepare(
            "SELECT s.id, s.group_id, s.schedule_id, s.title, s.starts_at, s.ends_at,
                    s.target_budget, s.status, s.rsvp_token, s.created_at,
                    COALESCE((SELECT SUM(ci.total_amount) FROM cost_items ci WHERE ci.session_id = s.id), 0) AS total_cost,
                    COALESCE((SELECT COUNT(*) FROM bills b WHERE b.session_id = s.id AND b.status != 'void'), 0) AS billed_count,
                    COALESCE((SELECT COUNT(*) FROM bills b WHERE b.session_id = s.id AND b.status = 'paid'), 0) AS paid_count
             FROM sessions s
             WHERE s.group_id = ?1
             ORDER BY s.starts_at DESC, s.created_at DESC",
        )
        .bind(&[gid.into()])?
        .all()
        .await?
        .results()?;

    Ok(ok_json(rows))
}

#[derive(Deserialize)]
pub struct CreateSessionRequest {
    pub title: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub target_budget: Option<i64>,
}

/// `POST /api/groups/:gid/sessions` — buat sesi sekali jalan (1 hari / multi-hari) (`PP-SES-02`).
#[worker::send]
pub async fn create_session(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<CreateSessionRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let title = body.title.trim();
    if title.is_empty() || title.chars().count() > 80 {
        return Err(ApiError::bad_request(
            "INVALID_SESSION_TITLE",
            "Judul sesi/acara wajib diisi (maksimal 80 karakter).",
        ));
    }
    let starts_at = body.starts_at.trim();
    if starts_at.is_empty() {
        return Err(ApiError::bad_request(
            "INVALID_STARTS_AT",
            "Tanggal mulai sesi wajib diisi.",
        ));
    }

    let budget_val: worker::wasm_bindgen::JsValue = match body.target_budget {
        Some(tb) => {
            if tb < 0 {
                return Err(ApiError::bad_request(
                    "INVALID_TARGET_BUDGET",
                    "Target anggaran tidak boleh negatif.",
                ));
            }
            d1_rupiah_js(tb)?
        }
        None => worker::wasm_bindgen::JsValue::NULL,
    };
    let ends_val: worker::wasm_bindgen::JsValue = match body.ends_at.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => s.into(),
        _ => worker::wasm_bindgen::JsValue::NULL,
    };

    #[derive(Deserialize)]
    struct ActiveMemberSeed {
        id: String,
        default_weight_centi: i64,
    }
    let active_members: Vec<ActiveMemberSeed> = db
        .prepare(
            "SELECT id, default_weight_centi FROM group_members
             WHERE group_id = ?1 AND is_active = 1",
        )
        .bind(&[gid.clone().into()])?
        .all()
        .await?
        .results()?;

    let sid = new_id("ses")?;
    let rsvp_token = random_token_b64url(24)?;
    let now_str = now_iso8601_utc();

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO sessions (id, group_id, title, starts_at, ends_at, target_budget, status, rsvp_token, rsvp_version, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'draft', ?7, 1, ?8)",
        )
        .bind(&[
            sid.clone().into(),
            gid.clone().into(),
            title.into(),
            starts_at.into(),
            ends_val,
            budget_val,
            rsvp_token.clone().into(),
            now_str.into(),
        ])?];

    for m in active_members {
        stmts.push(
            db.prepare(
                "INSERT OR IGNORE INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi)
                 VALUES (?1, ?2, 'none', 1, ?3)",
            )
            .bind(&[
                sid.clone().into(),
                m.id.into(),
                (m.default_weight_centi.max(1) as i32).into(),
            ])?,
        );
    }

    db.batch(stmts).await?;
    Ok(ok_json(json!({
        "id": sid,
        "group_id": gid,
        "rsvp_token": rsvp_token,
        "status": "draft"
    })))
}

#[derive(Deserialize)]
struct SessionHeaderRow {
    id: String,
    group_id: String,
    group_name: String,
    group_template: String,
    group_plan: String,
    group_share_token: String,
    rounding_unit: i64,
    schedule_id: Option<String>,
    title: String,
    starts_at: String,
    ends_at: Option<String>,
    target_budget: Option<i64>,
    status: String,
    rsvp_token: String,
    rsvp_version: i64,
    issued_txn_id: Option<String>,
    created_at: String,
}

#[derive(Deserialize)]
struct CostItemDbRow {
    id: String,
    category: String,
    label: String,
    quantity: i64,
    unit_price: i64,
    total_amount: i64,
    paid_by_member_id: String,
    paid_by_name: String,
    scope: String,
    notes: Option<String>,
}

#[derive(Deserialize)]
struct CostItemMemberRow {
    cost_item_id: String,
    member_id: String,
}

#[derive(Deserialize)]
struct ParticipantDbRow {
    member_id: String,
    display_name: String,
    role: String,
    rsvp: String,
    is_billed: i64,
    weight_centi: i64,
    custom_amount: Option<i64>,
}

#[derive(Deserialize)]
struct BalanceDbRow {
    account: String,
    balance: i64,
}

#[derive(Serialize)]
pub struct CostItemResponse {
    pub id: String,
    pub category: String,
    pub label: String,
    pub quantity: i64,
    pub unit_price: i64,
    pub total_amount: i64,
    pub paid_by_member_id: String,
    pub paid_by_name: String,
    pub scope: String,
    pub subset_member_ids: Vec<String>,
    pub notes: Option<String>,
}

#[derive(Serialize)]
pub struct SessionParticipantResponse {
    pub member_id: String,
    pub display_name: String,
    pub role: String,
    pub rsvp: String,
    pub is_billed: bool,
    pub weight_centi: i64,
    pub custom_amount: Option<i64>,
    pub prior_balance: i64,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct BillResponse {
    pub id: String,
    pub session_id: String,
    pub member_id: String,
    pub display_name: String,
    pub phone: Option<String>,
    pub share: i64,
    pub credit_applied: i64,
    pub amount_due: i64,
    pub paid_amount: i64,
    pub fifo_credit_applied: i64,
    pub remaining_due: i64,
    pub status: String,
    pub bill_token: String,
    pub created_at: String,
}

#[derive(Debug, Deserialize, Serialize)]
pub struct SessionPaymentResponse {
    pub id: String,
    pub bill_id: String,
    pub member_id: String,
    pub display_name: String,
    pub amount: i64,
    pub method: String,
    pub source: String,
    pub paid_at: String,
    pub notes: Option<String>,
    pub ledger_txn_id: String,
    pub reversed_by_txn_id: Option<String>,
    pub created_at: String,
}

async fn load_session_header(
    db: &D1Database,
    sid: &str,
) -> Result<SessionHeaderRow, ApiError> {
    db.prepare(
        "SELECT s.id, s.group_id, g.name AS group_name, g.template AS group_template,
                g.plan AS group_plan, g.share_token AS group_share_token,
                g.rounding_unit, s.schedule_id, s.title, s.starts_at, s.ends_at,
                s.target_budget, s.status, s.rsvp_token, s.rsvp_version, s.issued_txn_id, s.created_at
         FROM sessions s
         JOIN groups g ON g.id = s.group_id
         WHERE s.id = ?1 LIMIT 1",
    )
    .bind(&[sid.into()])?
    .first(None)
    .await?
    .ok_or_else(|| ApiError::not_found("Sesi tidak ditemukan."))
}

async fn load_group_member_balances(
    db: &D1Database,
    group_id: &str,
) -> Result<BTreeMap<String, i64>, ApiError> {
    let rows: Vec<BalanceDbRow> = db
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

    let mut map = BTreeMap::new();
    for r in rows {
        map.insert(r.account, r.balance);
    }
    Ok(map)
}

async fn build_calc_input(
    db: &D1Database,
    hdr: &SessionHeaderRow,
) -> Result<
    (
        SessionCalcInput,
        Vec<CostItemResponse>,
        Vec<SessionParticipantResponse>,
        BTreeMap<String, i64>,
    ),
    ApiError,
> {
    let cost_rows: Vec<CostItemDbRow> = db
        .prepare(
            "SELECT ci.id, ci.category, ci.label, ci.quantity, ci.unit_price, ci.total_amount,
                    ci.paid_by_member_id, gm.display_name AS paid_by_name, ci.scope, ci.notes
             FROM cost_items ci
             JOIN group_members gm ON gm.id = ci.paid_by_member_id
             WHERE ci.session_id = ?1
             ORDER BY ci.created_at ASC",
        )
        .bind(&[hdr.id.clone().into()])?
        .all()
        .await?
        .results()?;

    let subset_rows: Vec<CostItemMemberRow> = db
        .prepare(
            "SELECT cim.cost_item_id, cim.member_id
             FROM cost_item_members cim
             JOIN cost_items ci ON ci.id = cim.cost_item_id
             WHERE ci.session_id = ?1",
        )
        .bind(&[hdr.id.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut subset_map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for sr in subset_rows {
        subset_map
            .entry(sr.cost_item_id)
            .or_default()
            .push(sr.member_id);
    }

    let part_rows: Vec<ParticipantDbRow> = db
        .prepare(
            "SELECT sp.member_id, gm.display_name, gm.role, sp.rsvp, sp.is_billed,
                    sp.weight_centi, sp.custom_amount
             FROM session_participants sp
             JOIN group_members gm ON gm.id = sp.member_id
             WHERE sp.session_id = ?1
             ORDER BY CASE gm.role WHEN 'host' THEN 0 WHEN 'member' THEN 1 ELSE 2 END, gm.display_name ASC",
        )
        .bind(&[hdr.id.clone().into()])?
        .all()
        .await?
        .results()?;

    let balances = load_group_member_balances(db, &hdr.group_id).await?;

    let mut cost_responses = Vec::with_capacity(cost_rows.len());
    let mut calc_costs = Vec::with_capacity(cost_rows.len());
    for c in cost_rows {
        let sub_ids = subset_map.remove(&c.id).unwrap_or_default();
        let scope_enum = if c.scope == "subset" {
            CostScope::Subset
        } else {
            CostScope::All
        };
        calc_costs.push(CostItemInput {
            id: c.id.clone(),
            category: c.category.clone(),
            label: c.label.clone(),
            quantity: c.quantity,
            unit_price: c.unit_price,
            paid_by_member_id: c.paid_by_member_id.clone(),
            scope: scope_enum,
            subset_member_ids: sub_ids.clone(),
        });
        cost_responses.push(CostItemResponse {
            id: c.id,
            category: c.category,
            label: c.label,
            quantity: c.quantity,
            unit_price: c.unit_price,
            total_amount: c.total_amount,
            paid_by_member_id: c.paid_by_member_id,
            paid_by_name: c.paid_by_name,
            scope: c.scope,
            subset_member_ids: sub_ids,
            notes: c.notes,
        });
    }

    let mut part_responses = Vec::with_capacity(part_rows.len());
    let mut calc_parts = Vec::with_capacity(part_rows.len());
    for p in part_rows {
        let acct = format!("member:{}", p.member_id);
        let prior_balance = balances.get(&acct).copied().unwrap_or(0);
        calc_parts.push(ParticipantInput {
            member_id: p.member_id.clone(),
            is_billed: p.is_billed == 1,
            weight_centi: p.weight_centi,
            custom_amount: p.custom_amount,
            prior_balance,
        });
        part_responses.push(SessionParticipantResponse {
            member_id: p.member_id,
            display_name: p.display_name,
            role: p.role,
            rsvp: p.rsvp,
            is_billed: p.is_billed == 1,
            weight_centi: p.weight_centi,
            custom_amount: p.custom_amount,
            prior_balance,
        });
    }

    let calc_input = SessionCalcInput {
        rounding_unit: hdr.rounding_unit,
        participants: calc_parts,
        cost_items: calc_costs,
    };

    Ok((calc_input, cost_responses, part_responses, balances))
}

/// `GET /api/sessions/:sid` — agregat Ruang Kerja Sesi + ETag `W/"v{rsvp_version}"` (`PP-SES-01`, `PP-SES-04`).
#[worker::send]
pub async fn get_session(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
) -> Result<Response, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    // Fast-path cek versi + otorisasi (1 baris read D1 bila ETag cocok!)
    #[derive(Deserialize)]
    struct VersionCheckRow {
        group_id: String,
        rsvp_version: i64,
    }
    let ver_row: VersionCheckRow = db
        .prepare("SELECT group_id, rsvp_version FROM sessions WHERE id = ?1 LIMIT 1")
        .bind(&[sid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Sesi tidak ditemukan."))?;

    let host_member_id = require_group_host(&db, &user.user_id, &ver_row.group_id).await?;
    let etag = format!("W/\"v{}\"", ver_row.rsvp_version);

    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm.trim() == etag {
            let mut resp = StatusCode::NOT_MODIFIED.into_response();
            resp.headers_mut()
                .insert(header::ETAG, HeaderValue::from_str(&etag).unwrap());
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("no-store"),
            );
            return Ok(resp);
        }
    }

    let hdr = load_session_header(&db, &sid).await?;
    let (calc_input, cost_items, participants, balances) = build_calc_input(&db, &hdr).await?;

    let total_cost: i64 = cost_items.iter().map(|c| c.total_amount).sum();
    let mut category_totals: BTreeMap<String, i64> = BTreeMap::new();
    for c in &cost_items {
        *category_totals.entry(c.category.clone()).or_insert(0) += c.total_amount;
    }

    let bills: Vec<BillResponse> = db
        .prepare(
            "SELECT b.id, b.session_id, b.member_id, gm.display_name, gm.phone, b.share,
                    b.credit_applied, b.amount_due, b.paid_amount, b.fifo_credit_applied,
                    MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied) AS remaining_due,
                    b.status, b.bill_token, b.created_at
             FROM bills b
             JOIN group_members gm ON gm.id = b.member_id
             WHERE b.session_id = ?1 AND b.status != 'void'
             ORDER BY gm.display_name ASC",
        )
        .bind(&[sid.clone().into()])?
        .all()
        .await?
        .results()?;

    let payments: Vec<SessionPaymentResponse> = db
        .prepare(
            "SELECT p.id, p.bill_id, p.member_id, gm.display_name, p.amount, p.method,
                    p.source, p.paid_at, p.notes, p.ledger_txn_id, p.reversed_by_txn_id, p.created_at
             FROM payments p
             JOIN bills b ON b.id = p.bill_id
             JOIN group_members gm ON gm.id = p.member_id
             WHERE b.session_id = ?1
             ORDER BY p.paid_at DESC, p.created_at DESC",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;

    // Daftar anggota dengan saldo positif (Perlu Diganti / Kredit) dari ledger live
    #[derive(Deserialize)]
    struct GroupMemberNameRow {
        id: String,
        display_name: String,
        role: String,
    }
    let all_members: Vec<GroupMemberNameRow> = db
        .prepare(
            "SELECT id, display_name, role FROM group_members
             WHERE group_id = ?1
             ORDER BY CASE role WHEN 'host' THEN 0 WHEN 'member' THEN 1 ELSE 2 END, display_name ASC",
        )
        .bind(&[hdr.group_id.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut credit_members = Vec::new();
    for m in all_members {
        let bal = balances.get(&format!("member:{}", m.id)).copied().unwrap_or(0);
        if bal > 0 {
            credit_members.push(json!({
                "member_id": m.id,
                "display_name": m.display_name,
                "role": m.role,
                "balance": bal,
            }));
        }
    }

    let preview = if hdr.status == "draft" {
        match preview_session(&calc_input) {
            Ok(p) => json!({ "valid": true, "result": p, "error": null }),
            Err(e) => json!({ "valid": false, "result": null, "error": e.to_string() }),
        }
    } else {
        json!(null)
    };

    let suggested_categories = find_template(&hdr.group_template)
        .map(|t| t.categories.to_vec())
        .unwrap_or_else(|| vec!["Lainnya"]);

    let kas_balance = balances.get("kas").copied().unwrap_or(0);
    let holding_balance = -balances.get("holding").copied().unwrap_or(0);

    let payload = json!({
        "session": {
            "id": hdr.id,
            "group_id": hdr.group_id,
            "group_name": hdr.group_name,
            "group_plan": hdr.group_plan,
            "group_share_token": hdr.group_share_token,
            "rounding_unit": hdr.rounding_unit,
            "schedule_id": hdr.schedule_id,
            "title": hdr.title,
            "starts_at": hdr.starts_at,
            "ends_at": hdr.ends_at,
            "target_budget": hdr.target_budget,
            "status": hdr.status,
            "rsvp_token": hdr.rsvp_token,
            "rsvp_version": hdr.rsvp_version,
            "issued_txn_id": hdr.issued_txn_id,
            "created_at": hdr.created_at,
        },
        "host_member_id": host_member_id,
        "suggested_categories": suggested_categories,
        "total_cost": total_cost,
        "category_totals": category_totals,
        "kas_balance": kas_balance,
        "treasury_balance": holding_balance,
        "cost_items": cost_items,
        "participants": participants,
        "bills": bills,
        "payments": payments,
        "credit_members": credit_members,
        "preview": preview,
    });

    let mut resp = (StatusCode::OK, ok_json(payload)).into_response();
    resp.headers_mut()
        .insert(header::ETAG, HeaderValue::from_str(&etag).unwrap());
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
    Ok(resp)
}

#[derive(Deserialize)]
pub struct PatchSessionRequest {
    pub title: Option<String>,
    pub starts_at: Option<String>,
    pub ends_at: Option<String>,
    pub target_budget: Option<i64>,
    #[serde(default)]
    pub clear_target_budget: bool,
}

/// `PATCH /api/sessions/:sid` — ubah detail sesi (`PP-SES-02`).
#[worker::send]
pub async fn patch_session(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<PatchSessionRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    let mut stmts = Vec::new();
    if let Some(ref raw_title) = body.title {
        let title = raw_title.trim();
        if title.is_empty() || title.chars().count() > 80 {
            return Err(ApiError::bad_request(
                "INVALID_SESSION_TITLE",
                "Judul sesi wajib diisi (maksimal 80 karakter).",
            ));
        }
        stmts.push(
            db.prepare("UPDATE sessions SET title = ?1 WHERE id = ?2")
                .bind(&[title.into(), sid.clone().into()])?,
        );
    }
    if let Some(ref starts) = body.starts_at {
        let s = starts.trim();
        if !s.is_empty() {
            stmts.push(
                db.prepare("UPDATE sessions SET starts_at = ?1 WHERE id = ?2")
                    .bind(&[s.into(), sid.clone().into()])?,
            );
        }
    }
    if let Some(ref ends) = body.ends_at {
        let val: worker::wasm_bindgen::JsValue = if ends.trim().is_empty() {
            worker::wasm_bindgen::JsValue::NULL
        } else {
            ends.trim().into()
        };
        stmts.push(
            db.prepare("UPDATE sessions SET ends_at = ?1 WHERE id = ?2")
                .bind(&[val, sid.clone().into()])?,
        );
    }
    if body.clear_target_budget {
        stmts.push(
            db.prepare("UPDATE sessions SET target_budget = NULL WHERE id = ?1")
                .bind(&[sid.clone().into()])?,
        );
    } else if let Some(tb) = body.target_budget {
        if tb < 0 {
            return Err(ApiError::bad_request(
                "INVALID_TARGET_BUDGET",
                "Target anggaran tidak boleh negatif.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE sessions SET target_budget = ?1 WHERE id = ?2")
                .bind(&[d1_rupiah_js(tb)?, sid.clone().into()])?,
        );
    }

    if !stmts.is_empty() {
        stmts.push(
            db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
                .bind(&[sid.clone().into()])?,
        );
        db.batch(stmts).await?;
    }

    Ok(ok_json(json!({ "updated": true, "id": sid })))
}

/// `POST /api/sessions/:sid/reset-rsvp-token` — putar ulang *RSVP Link* sesi.
#[worker::send]
pub async fn reset_rsvp_token(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    let token = random_token_b64url(24)?;
    db.prepare("UPDATE sessions SET rsvp_token = ?1, rsvp_version = rsvp_version + 1 WHERE id = ?2")
        .bind(&[token.clone().into(), sid.into()])?
        .run()
        .await?;

    Ok(ok_json(json!({ "rsvp_token": token })))
}

#[derive(Deserialize)]
pub struct UpsertCostItemRequest {
    pub category: String,
    pub label: String,
    pub quantity: Option<i64>,
    pub unit_price: i64,
    pub paid_by_member_id: Option<String>,
    pub scope: Option<String>,
    #[serde(default)]
    pub subset_member_ids: Vec<String>,
    pub notes: Option<String>,
}

async fn validate_cost_item_members(
    db: &D1Database,
    sid: &str,
    scope: &str,
    subset_member_ids: &[String],
) -> Result<Vec<String>, ApiError> {
    if scope != "subset" {
        return Ok(Vec::new());
    }
    let unique: BTreeSet<String> = subset_member_ids.iter().cloned().collect();
    if unique.is_empty() {
        return Err(ApiError::bad_request(
            "EMPTY_SUBSET_MEMBERS",
            "Pos biaya 'Hanya untuk sebagian' wajib memilih minimal 1 peserta.",
        ));
    }

    #[derive(Deserialize)]
    struct CustomRow {
        member_id: String,
    }
    let custom_rows: Vec<CustomRow> = db
        .prepare(
            "SELECT member_id FROM session_participants
             WHERE session_id = ?1 AND custom_amount IS NOT NULL",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;
    let custom_set: BTreeSet<String> = custom_rows.into_iter().map(|r| r.member_id).collect();
    for mid in &unique {
        if custom_set.contains(mid) {
            return Err(ApiError::bad_request(
                "CUSTOM_SHARE_IN_SUBSET",
                "Peserta yang memakai Biaya Kustom tidak bisa dimasukkan ke pos sebagian.",
            ));
        }
    }
    Ok(unique.into_iter().collect())
}

/// `POST /api/sessions/:sid/costs` — tambah `Cost Item` (`draft` only, `PP-SES-03`).
#[worker::send]
pub async fn create_cost_item(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<UpsertCostItemRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let host_member_id = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_LOCKED",
            "Biaya sesi yang sudah ditagih tidak bisa diubah langsung. Gunakan 'Batalkan Tagihan' terlebih dahulu.",
            None,
        ));
    }

    let category = body.category.trim();
    let label = body.label.trim();
    if category.is_empty() || label.is_empty() {
        return Err(ApiError::bad_request(
            "INVALID_COST_ITEM",
            "Kategori dan nama pos biaya wajib diisi.",
        ));
    }
    let qty = body.quantity.unwrap_or(1);
    if qty < 1 || body.unit_price < 0 {
        return Err(ApiError::bad_request(
            "INVALID_COST_AMOUNT",
            "Jumlah minimal 1 (bilangan bulat) dan harga satuan tidak boleh negatif.",
        ));
    }
    let total = qty
        .checked_mul(body.unit_price)
        .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Nominal terlalu besar."))?;
    let _ = bind_rupiah(total)?;

    let scope = body.scope.as_deref().unwrap_or("all");
    if scope != "all" && scope != "subset" {
        return Err(ApiError::bad_request(
            "INVALID_SCOPE",
            "Cakupan pos biaya harus 'all' atau 'subset'.",
        ));
    }
    let subset_ids = validate_cost_item_members(&db, &sid, scope, &body.subset_member_ids).await?;

    let payer_id = body
        .paid_by_member_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&host_member_id);

    // Pastikan penalang berada di grup yang sama
    #[derive(Deserialize)]
    struct IdRow {
        #[allow(dead_code)]
        id: String,
    }
    let payer_ok: Option<IdRow> = db
        .prepare("SELECT id FROM group_members WHERE id = ?1 AND group_id = ?2 LIMIT 1")
        .bind(&[payer_id.into(), hdr.group_id.clone().into()])?
        .first(None)
        .await?;
    if payer_ok.is_none() {
        return Err(ApiError::bad_request(
            "INVALID_PAYER",
            "Penalang tidak ditemukan di grup ini.",
        ));
    }

    let cid = new_id("cst")?;
    let now_str = now_iso8601_utc();
    let notes_val: worker::wasm_bindgen::JsValue = match body.notes.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => s.into(),
        _ => worker::wasm_bindgen::JsValue::NULL,
    };

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO cost_items (id, session_id, category, label, quantity, unit_price, total_amount, paid_by_member_id, scope, notes, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&[
            cid.clone().into(),
            sid.clone().into(),
            category.into(),
            label.into(),
            (qty as i32).into(),
            d1_rupiah_js(body.unit_price)?,
            d1_rupiah_js(total)?,
            payer_id.into(),
            scope.into(),
            notes_val,
            now_str.into(),
        ])?];

    for mid in &subset_ids {
        stmts.push(
            db.prepare("INSERT OR IGNORE INTO cost_item_members (cost_item_id, member_id) VALUES (?1, ?2)")
                .bind(&[cid.clone().into(), mid.clone().into()])?,
        );
    }
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    );

    db.batch(stmts).await?;
    Ok(ok_json(json!({ "id": cid, "total_amount": total })))
}

/// `PATCH /api/sessions/:sid/costs/:cid` — ubah `Cost Item` (`draft` only).
#[worker::send]
pub async fn patch_cost_item(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((sid, cid)): Path<(String, String)>,
    Json(body): Json<UpsertCostItemRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let host_member_id = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_LOCKED",
            "Biaya sesi yang sudah ditagih terkunci.",
            None,
        ));
    }

    let category = body.category.trim();
    let label = body.label.trim();
    if category.is_empty() || label.is_empty() {
        return Err(ApiError::bad_request(
            "INVALID_COST_ITEM",
            "Kategori dan nama pos biaya wajib diisi.",
        ));
    }
    let qty = body.quantity.unwrap_or(1);
    if qty < 1 || body.unit_price < 0 {
        return Err(ApiError::bad_request(
            "INVALID_COST_AMOUNT",
            "Jumlah minimal 1 dan harga satuan tidak boleh negatif.",
        ));
    }
    let total = qty
        .checked_mul(body.unit_price)
        .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Nominal terlalu besar."))?;
    let _ = bind_rupiah(total)?;

    let scope = body.scope.as_deref().unwrap_or("all");
    if scope != "all" && scope != "subset" {
        return Err(ApiError::bad_request(
            "INVALID_SCOPE",
            "Cakupan pos biaya harus 'all' atau 'subset'.",
        ));
    }
    let subset_ids = validate_cost_item_members(&db, &sid, scope, &body.subset_member_ids).await?;
    let payer_id = body
        .paid_by_member_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&host_member_id);
    let notes_val: worker::wasm_bindgen::JsValue = match body.notes.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => s.into(),
        _ => worker::wasm_bindgen::JsValue::NULL,
    };

    let mut stmts = vec![
        db.prepare(
            "UPDATE cost_items
             SET category = ?1, label = ?2, quantity = ?3, unit_price = ?4, total_amount = ?5,
                 paid_by_member_id = ?6, scope = ?7, notes = ?8
             WHERE id = ?9 AND session_id = ?10",
        )
        .bind(&[
            category.into(),
            label.into(),
            (qty as i32).into(),
            d1_rupiah_js(body.unit_price)?,
            d1_rupiah_js(total)?,
            payer_id.into(),
            scope.into(),
            notes_val,
            cid.clone().into(),
            sid.clone().into(),
        ])?,
        db.prepare("DELETE FROM cost_item_members WHERE cost_item_id = ?1")
            .bind(&[cid.clone().into()])?,
    ];
    for mid in &subset_ids {
        stmts.push(
            db.prepare("INSERT OR IGNORE INTO cost_item_members (cost_item_id, member_id) VALUES (?1, ?2)")
                .bind(&[cid.clone().into(), mid.clone().into()])?,
        );
    }
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    );

    db.batch(stmts).await?;
    Ok(ok_json(json!({ "id": cid, "total_amount": total })))
}

/// `DELETE /api/sessions/:sid/costs/:cid` — hapus `Cost Item` (`draft` only).
#[worker::send]
pub async fn delete_cost_item(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((sid, cid)): Path<(String, String)>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_LOCKED",
            "Biaya sesi yang sudah ditagih tidak bisa dihapus.",
            None,
        ));
    }

    db.batch(vec![
        db.prepare("DELETE FROM cost_item_members WHERE cost_item_id = ?1")
            .bind(&[cid.clone().into()])?,
        db.prepare("DELETE FROM cost_items WHERE id = ?1 AND session_id = ?2")
            .bind(&[cid.into(), sid.clone().into()])?,
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    ])
    .await?;

    Ok(ok_json(json!({ "deleted": true })))
}

#[derive(Deserialize)]
pub struct UpsertParticipantRequest {
    pub is_billed: bool,
    pub weight_centi: Option<i64>,
    pub custom_amount: Option<i64>,
}

/// `PUT /api/sessions/:sid/participants/:mid` — atur keikutsertaan, bobot & `Custom Share` (`PP-SES-05`).
#[worker::send]
pub async fn upsert_participant(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((sid, mid)): Path<(String, String)>,
    Json(body): Json<UpsertParticipantRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_LOCKED",
            "Daftar peserta sesi yang sudah ditagih tidak bisa diubah langsung.",
            None,
        ));
    }

    let weight_centi = body.weight_centi.unwrap_or(100);
    if !(1..=10_000).contains(&weight_centi) {
        return Err(ApiError::bad_request(
            "INVALID_WEIGHT",
            "Bobot porsi harus lebih dari 0.",
        ));
    }

    let custom_val: worker::wasm_bindgen::JsValue = match body.custom_amount {
        Some(ca) => {
            if ca < 0 {
                return Err(ApiError::bad_request(
                    "INVALID_CUSTOM_AMOUNT",
                    "Biaya kustom tidak boleh negatif.",
                ));
            }
            d1_rupiah_js(ca)?
        }
        None => worker::wasm_bindgen::JsValue::NULL,
    };

    // Guardrail paket Gratis (`PP-REL-02`): maks 20 peserta/sesi untuk plan 'free' (60 untuk 'pro')
    #[derive(Deserialize)]
    struct CapCheckRow {
        exists_flag: i64,
        total_cnt: i64,
    }
    let cap_check = db
        .prepare(
            "SELECT EXISTS(SELECT 1 FROM session_participants WHERE session_id = ?1 AND member_id = ?2) AS exists_flag,
                    (SELECT COUNT(*) FROM session_participants WHERE session_id = ?1) AS total_cnt",
        )
        .bind(&[sid.clone().into(), mid.clone().into()])?
        .first::<CapCheckRow>(None)
        .await?
        .unwrap_or(CapCheckRow {
            exists_flag: 0,
            total_cnt: 0,
        });
    let max_cap = if hdr.group_plan == "pro" {
        crate::routes::insights::PRO_MAX_PARTICIPANTS_PER_SESSION
    } else {
        crate::routes::insights::FREE_MAX_PARTICIPANTS_PER_SESSION
    };
    if cap_check.exists_flag == 0 && cap_check.total_cnt >= max_cap {
        return Err(ApiError::forbidden(
            "PLAN_LIMIT_PARTICIPANTS",
            format!(
                "Batas peserta sesi ({max_cap} orang untuk paket {}) telah tercapai.",
                if hdr.group_plan == "pro" { "Host Pro" } else { "Gratis" }
            ),
        ));
    }

    let mut stmts = vec![db
        .prepare(
            "INSERT INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi, custom_amount)
             VALUES (?1, ?2, 'none', ?3, ?4, ?5)
             ON CONFLICT(session_id, member_id) DO UPDATE SET
                 is_billed = excluded.is_billed,
                 weight_centi = excluded.weight_centi,
                 custom_amount = excluded.custom_amount",
        )
        .bind(&[
            sid.clone().into(),
            mid.clone().into(),
            (if body.is_billed { 1i32 } else { 0i32 }).into(),
            (weight_centi as i32).into(),
            custom_val,
        ])?];

    // Jika peserta memakai Custom Share atau tidak ikut patungan, otomatis keluarkan dari pos subset sesi ini
    if body.custom_amount.is_some() || !body.is_billed {
        stmts.push(
            db.prepare(
                "DELETE FROM cost_item_members
                 WHERE member_id = ?1 AND cost_item_id IN (SELECT id FROM cost_items WHERE session_id = ?2)",
            )
            .bind(&[mid.into(), sid.clone().into()])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    );

    db.batch(stmts).await?;
    Ok(ok_json(json!({ "updated": true })))
}

#[derive(Serialize)]
pub struct PreviewEndpointResponse {
    pub valid: bool,
    pub preview: Option<SessionPreviewResult>,
    pub validation_error: Option<String>,
}

/// `GET /api/sessions/:sid/preview` — pratinjau kalkulasi `settlement_core` (`PP-CALC-02`).
#[worker::send]
pub async fn get_session_preview(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
) -> Result<Json<ApiEnvelope<PreviewEndpointResponse>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    let (calc_input, _, _, _) = build_calc_input(&db, &hdr).await?;
    match preview_session(&calc_input) {
        Ok(p) => Ok(ok_json(PreviewEndpointResponse {
            valid: true,
            preview: Some(p),
            validation_error: None,
        })),
        Err(err) => Ok(ok_json(PreviewEndpointResponse {
            valid: false,
            preview: None,
            validation_error: Some(err.to_string()),
        })),
    }
}

/// `POST /api/sessions/:sid/issue` — terbitkan tagihan atomik (*Transaction Seal* + FIFO + idempoten) (`PP-CALC-03`).
#[worker::send]
pub async fn issue_session(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let idempotency_key = headers
        .get("Idempotency-Key")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| {
            ApiError::bad_request(
                "MISSING_IDEMPOTENCY_KEY",
                "Header Idempotency-Key wajib disertakan saat menerbitkan tagihan.",
            )
        })?
        .to_string();

    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    // 1. Cek idempotency: jika key ini sudah pernah sukses pada grup ini, kembalikan hasil yang sama
    #[derive(Deserialize)]
    struct ExistingTxnRow {
        id: String,
    }
    if let Some(existing_txn) = db
        .prepare("SELECT id FROM ledger_txns WHERE group_id = ?1 AND idempotency_key = ?2 LIMIT 1")
        .bind(&[hdr.group_id.clone().into(), idempotency_key.clone().into()])?
        .first::<ExistingTxnRow>(None)
        .await?
    {
        return Ok(ok_json(json!({
            "txn_id": existing_txn.id,
            "idempotent_replay": true,
            "session_id": sid,
        })));
    }

    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_NOT_DRAFT",
            "Hanya sesi berstatus Draf yang dapat diterbitkan tagihannya.",
            None,
        ));
    }

    // 2. Hitung pratinjau + buat BalancedLedgerTxn
    let (calc_input, _, _, _) = build_calc_input(&db, &hdr).await?;
    let preview = preview_session(&calc_input)
        .map_err(|e| ApiError::bad_request("CALC_VALIDATION_FAILED", e.to_string()))?;
    let balanced_txn = build_session_issue_ledger_txn(&preview)
        .map_err(|e| ApiError::bad_request("LEDGER_INVALID", e.to_string()))?;

    // 3. Kumpulkan alokasi FIFO untuk setiap penalang yang memiliki `session_excess_talangan > 0`
    #[derive(Deserialize)]
    struct OpenBillRow {
        id: String,
        session_id: String,
        remaining_due: i64,
    }
    let mut fifo_ops: Vec<(String, String, i64)> = Vec::new(); // (target_bill_id, target_session_id, alloc_amount)
    for p in &preview.participants {
        if p.session_excess_talangan <= 0 {
            continue;
        }
        let open_rows: Vec<OpenBillRow> = db
            .prepare(
                "SELECT b.id, b.session_id,
                        MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied) AS remaining_due
                 FROM bills b
                 JOIN sessions s ON s.id = b.session_id
                 WHERE s.group_id = ?1 AND b.member_id = ?2
                   AND b.status IN ('unpaid', 'partial')
                   AND b.session_id != ?3
                 ORDER BY b.created_at ASC",
            )
            .bind(&[
                hdr.group_id.clone().into(),
                p.member_id.clone().into(),
                sid.clone().into(),
            ])?
            .all()
            .await?
            .results()?;

        let session_by_bill: BTreeMap<String, String> = open_rows
            .iter()
            .map(|r| (r.id.clone(), r.session_id.clone()))
            .collect();
        let prior_bills: Vec<OpenPriorBill> = open_rows
            .into_iter()
            .map(|r| OpenPriorBill {
                bill_id: r.id,
                remaining_due: r.remaining_due,
            })
            .collect();

        for alloc in compute_fifo_allocations(p.session_excess_talangan, &prior_bills) {
            if let Some(target_sid) = session_by_bill.get(&alloc.target_bill_id) {
                fifo_ops.push((alloc.target_bill_id, target_sid.clone(), alloc.amount));
            }
        }
    }

    // 4. Rangkai 1 `D1Database::batch()` atomik (setiap statement jauh di bawah batas 100 param D1!)
    let txn_id = new_id("txn")?;
    let now_str = now_iso8601_utc();
    let mut stmts = Vec::new();

    // 4a. Insert ledger_txns (sealed = 0)
    stmts.push(
        db.prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'session_issue', 'session', ?3, ?4, ?5, 0, ?6)",
        )
        .bind(&[
            txn_id.clone().into(),
            hdr.group_id.clone().into(),
            sid.clone().into(),
            idempotency_key.into(),
            user.user_id.clone().into(),
            now_str.clone().into(),
        ])?,
    );

    // 4b. Insert tiap ledger_entries
    for entry in balanced_txn.entries() {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                txn_id.clone().into(),
                hdr.group_id.clone().into(),
                entry.account.as_db_key().into(),
                d1_rupiah_js(entry.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    // 4c. Transaction Seal (`sealed: 0 -> 1` memicu verifikasi SUM(amount)=0 & COUNT>=2 di D1!)
    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[txn_id.clone().into()])?,
    );

    // 4d. Insert `bills` untuk seluruh peserta `is_billed = true`
    let mut all_paid_immediately = true;
    for p in &preview.participants {
        if !p.is_billed {
            continue;
        }
        let bid = new_id("bil")?;
        let btok = random_token_b64url(24)?;
        let status = if p.amount_due == 0 { "paid" } else { "unpaid" };
        if status != "paid" {
            all_paid_immediately = false;
        }
        stmts.push(
            db.prepare(
                "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, paid_amount, fifo_credit_applied, status, bill_token, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7, ?8, ?9)",
            )
            .bind(&[
                bid.into(),
                sid.clone().into(),
                p.member_id.clone().into(),
                d1_rupiah_js(p.share)?,
                d1_rupiah_js(p.credit_applied)?,
                d1_rupiah_js(p.amount_due)?,
                status.into(),
                btok.into(),
                now_str.clone().into(),
            ])?,
        );
    }

    // 4e. Terapkan alokasi FIFO ke `Bill` lama & perbarui status `Session` lama bila semua tagihannya lunas
    let mut touched_prior_sessions = BTreeSet::new();
    for (target_bill_id, target_sid, alloc_amount) in &fifo_ops {
        let bca_id = new_id("bca")?;
        stmts.push(
            db.prepare(
                "INSERT INTO bill_credit_allocations (id, source_session_id, target_bill_id, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(&[
                bca_id.into(),
                sid.clone().into(),
                target_bill_id.clone().into(),
                d1_rupiah_js(*alloc_amount)?,
                now_str.clone().into(),
            ])?,
        );
        stmts.push(
            db.prepare(
                "UPDATE bills
                 SET fifo_credit_applied = fifo_credit_applied + ?1,
                     status = CASE
                         WHEN paid_amount + fifo_credit_applied + ?1 >= amount_due THEN 'paid'
                         ELSE 'partial'
                     END
                 WHERE id = ?2",
            )
            .bind(&[d1_rupiah_js(*alloc_amount)?, target_bill_id.clone().into()])?,
        );
        touched_prior_sessions.insert(target_sid.clone());
    }

    for prior_sid in touched_prior_sessions {
        stmts.push(
            db.prepare(
                "UPDATE sessions
                 SET status = 'settled', rsvp_version = rsvp_version + 1
                 WHERE id = ?1 AND status = 'billed'
                   AND NOT EXISTS (
                       SELECT 1 FROM bills WHERE session_id = ?1 AND status IN ('unpaid', 'partial')
                   )",
            )
            .bind(&[prior_sid.into()])?,
        );
    }

    // 4f. Pindahkan status sesi ini ke `billed` (atau langsung `settled` bila semua Rp0)
    let next_status = if all_paid_immediately {
        "settled"
    } else {
        "billed"
    };
    stmts.push(
        db.prepare(
            "UPDATE sessions
             SET status = ?1, issued_txn_id = ?2, rsvp_version = rsvp_version + 1
             WHERE id = ?3 AND status = 'draft'",
        )
        .bind(&[next_status.into(), txn_id.clone().into(), sid.clone().into()])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "txn_id": txn_id,
        "session_id": sid,
        "status": next_status,
        "fifo_allocations_count": fifo_ops.len(),
        "kas_delta": preview.kas_delta,
    })))
}

#[derive(Deserialize)]
pub struct CancelIssueRequest {
    pub reason: String,
}

/// `POST /api/sessions/:sid/cancel-issue` — batalkan tagihan sesi (`billed`/`settled` → `draft`) + rollback FIFO atomik (`PP-CALC-03`).
#[worker::send]
pub async fn cancel_issue_session(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<CancelIssueRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "REASON_REQUIRED",
            "Alasan pembatalan tagihan wajib diisi (maksimal 200 karakter).",
        ));
    }

    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    if hdr.status == "draft" {
        return Err(ApiError::conflict(
            "SESSION_ALREADY_DRAFT",
            "Sesi ini masih berstatus Draf.",
            None,
        ));
    }
    let Some(orig_txn_id) = hdr.issued_txn_id else {
        return Err(ApiError::internal("issued_txn_id tidak ditemukan pada sesi."));
    };

    // 1. Tolak jika masih ada pembayaran aktif pada tagihan sesi ini
    #[derive(Deserialize)]
    struct CountRow {
        cnt: i64,
    }
    let active_payments: i64 = db
        .prepare(
            "SELECT COUNT(*) AS cnt
             FROM payments p
             JOIN bills b ON b.id = p.bill_id
             WHERE b.session_id = ?1 AND p.reversed_by_txn_id IS NULL",
        )
        .bind(&[sid.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    if active_payments > 0 {
        return Err(ApiError::conflict(
            "ACTIVE_PAYMENTS_EXIST",
            "Sudah ada pembayaran tercatat pada sesi ini. Batalkan pembayaran terkait dulu lewat tab Pemasukan sebelum membatalkan tagihan.",
            Some(json!({ "active_payments": active_payments })),
        ));
    }

    // 2. Ambil entri ledger asal untuk di-reverse 100%
    #[derive(Deserialize)]
    struct OrigEntryRow {
        account: String,
        amount: i64,
    }
    let orig_entries: Vec<OrigEntryRow> = db
        .prepare("SELECT account, amount FROM ledger_entries WHERE txn_id = ?1")
        .bind(&[orig_txn_id.clone().into()])?
        .all()
        .await?
        .results()?;

    // 3. Ambil seluruh alokasi FIFO aktif yang berasal dari sesi ini
    #[derive(Deserialize)]
    struct ActiveAllocRow {
        id: String,
        target_bill_id: String,
        target_session_id: String,
        amount: i64,
    }
    let active_allocs: Vec<ActiveAllocRow> = db
        .prepare(
            "SELECT bca.id, bca.target_bill_id, b.session_id AS target_session_id, bca.amount
             FROM bill_credit_allocations bca
             JOIN bills b ON b.id = bca.target_bill_id
             WHERE bca.source_session_id = ?1 AND bca.reverted_at IS NULL",
        )
        .bind(&[sid.clone().into()])?
        .all()
        .await?
        .results()?;

    // 4. Jalankan reverse txn + rollback FIFO + void bills + kembali ke draft dalam 1 batch atomik
    let rev_txn_id = new_id("txn")?;
    let now_str = now_iso8601_utc();
    let mut stmts = Vec::new();

    stmts.push(
        db.prepare(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reverses_txn_id, reason, created_by_user_id, sealed, created_at)
             VALUES (?1, ?2, 'reversal', 'session', ?3, ?4, ?5, ?6, 0, ?7)",
        )
        .bind(&[
            rev_txn_id.clone().into(),
            hdr.group_id.clone().into(),
            sid.clone().into(),
            orig_txn_id.into(),
            reason.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?,
    );

    for e in orig_entries {
        let eid = new_id("ent")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            )
            .bind(&[
                eid.into(),
                rev_txn_id.clone().into(),
                hdr.group_id.clone().into(),
                e.account.into(),
                d1_rupiah_js(-e.amount)?,
                now_str.clone().into(),
            ])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
            .bind(&[rev_txn_id.clone().into()])?,
    );

    let mut reverted_sessions = BTreeSet::new();
    for alloc in &active_allocs {
        stmts.push(
            db.prepare("UPDATE bill_credit_allocations SET reverted_at = ?1 WHERE id = ?2")
                .bind(&[now_str.clone().into(), alloc.id.clone().into()])?,
        );
        stmts.push(
            db.prepare(
                "UPDATE bills
                 SET fifo_credit_applied = MAX(0, fifo_credit_applied - ?1),
                     status = CASE
                         WHEN amount_due = 0 OR paid_amount + MAX(0, fifo_credit_applied - ?1) >= amount_due THEN 'paid'
                         WHEN paid_amount + MAX(0, fifo_credit_applied - ?1) > 0 THEN 'partial'
                         ELSE 'unpaid'
                     END
                 WHERE id = ?2",
            )
            .bind(&[d1_rupiah_js(alloc.amount)?, alloc.target_bill_id.clone().into()])?,
        );
        reverted_sessions.insert(alloc.target_session_id.clone());
    }

    for target_sid in reverted_sessions {
        stmts.push(
            db.prepare(
                "UPDATE sessions
                 SET status = 'billed', rsvp_version = rsvp_version + 1
                 WHERE id = ?1 AND status = 'settled'
                   AND EXISTS (SELECT 1 FROM bills WHERE session_id = ?1 AND status IN ('unpaid', 'partial'))",
            )
            .bind(&[target_sid.into()])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE bills SET status = 'void' WHERE session_id = ?1 AND status != 'void'")
            .bind(&[sid.clone().into()])?,
    );
    stmts.push(
        db.prepare(
            "UPDATE sessions
             SET status = 'draft', issued_txn_id = NULL, rsvp_version = rsvp_version + 1
             WHERE id = ?1",
        )
        .bind(&[sid.clone().into()])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "session_id": sid,
        "status": "draft",
        "reversal_txn_id": rev_txn_id,
        "reverted_fifo_count": active_allocs.len(),
    })))
}
