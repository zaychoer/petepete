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
        build_session_issue_ledger_txn, compute_fifo_allocations, plan_session_revision,
        preview_session, CostItemInput, CostScope, ExistingBillSnapshot, OpenPriorBill,
        ParticipantInput, PriorSessionLedgerEffect, RevisionError, SessionCalcInput,
        SessionPreviewResult,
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
    pub revision_count: i64,
    pub last_revised_at: Option<String>,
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
                    s.target_budget, s.status, s.rsvp_token, s.revision_count, s.last_revised_at, s.created_at,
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
    group_status: String,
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
    revision_count: i64,
    last_revised_at: Option<String>,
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
                g.plan AS group_plan, g.status AS group_status, g.share_token AS group_share_token,
                g.rounding_unit, s.schedule_id, s.title, s.starts_at, s.ends_at,
                s.target_budget, s.status, s.rsvp_token, s.rsvp_version, s.issued_txn_id,
                s.revision_count, s.last_revised_at, s.created_at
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
                    CASE WHEN b.status = 'void' THEN 0 ELSE MAX(0, b.amount_due - b.paid_amount - b.fifo_credit_applied) END AS remaining_due,
                    b.status, b.bill_token, b.created_at
             FROM bills b
             JOIN group_members gm ON gm.id = b.member_id
             WHERE b.session_id = ?1
               AND (
                   b.status != 'void'
                   OR (
                       ?2 != 'draft'
                       AND b.id = (
                           SELECT b_last.id FROM bills b_last
                           WHERE b_last.session_id = b.session_id AND b_last.member_id = b.member_id
                           ORDER BY b_last.created_at DESC, b_last.id DESC
                           LIMIT 1
                       )
                   )
               )
             ORDER BY gm.display_name ASC",
        )
        .bind(&[sid.clone().into(), hdr.status.clone().into()])?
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
        .bind(&[sid.clone().into()])?
        .all()
        .await?
        .results()?;

    #[derive(Deserialize, Serialize)]
    struct SessionRevisionSummaryRow {
        id: String,
        revision_no: i64,
        reason: String,
        ledger_txn_id: Option<String>,
        prev_total_cost: i64,
        new_total_cost: i64,
        kas_delta_change: i64,
        created_at: String,
    }
    let revisions: Vec<SessionRevisionSummaryRow> = if hdr.revision_count > 0 {
        db.prepare(
            "SELECT id, revision_no, reason, ledger_txn_id, prev_total_cost, new_total_cost,
                    kas_delta_change, created_at
             FROM session_revisions
             WHERE session_id = ?1
             ORDER BY revision_no DESC",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?
    } else {
        Vec::new()
    };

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
            "group_status": hdr.group_status,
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
            "revision_count": hdr.revision_count,
            "last_revised_at": hdr.last_revised_at,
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
        "revisions": revisions,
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
    let quota_settings = crate::routes::insights::load_plan_quota_settings(&db).await;
    let max_cap = if hdr.group_plan == "pro" {
        quota_settings.pro_max_participants_per_session
    } else {
        quota_settings.free_max_participants_per_session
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

#[derive(Deserialize)]
pub struct ApplyCustomToBilledRequest {
    pub custom_amount: Option<i64>,
}

/// `POST /api/sessions/:sid/participants/apply-custom` - terapkan tarif patungan tetap (Biaya Kustom)
/// atau reset kembali ke bagi rata (`custom_amount: null`) untuk seluruh peserta aktif di sesi Draf.
#[worker::send]
pub async fn apply_custom_to_billed_participants(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<ApplyCustomToBilledRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;
    if hdr.status != "draft" {
        return Err(ApiError::conflict(
            "SESSION_LOCKED",
            "Gunakan Revisi Tagihan untuk mengubah tarif peserta pada sesi yang sudah terbit.",
            None,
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

    let mut stmts = vec![db
        .prepare(
            "UPDATE session_participants
             SET custom_amount = ?1
             WHERE session_id = ?2 AND is_billed = 1",
        )
        .bind(&[custom_val, sid.clone().into()])?];

    if body.custom_amount.is_some() {
        stmts.push(
            db.prepare(
                "DELETE FROM cost_item_members
                 WHERE cost_item_id IN (SELECT id FROM cost_items WHERE session_id = ?1)",
            )
            .bind(&[sid.clone().into()])?,
        );
    }

    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    );

    db.batch(stmts).await?;
    Ok(ok_json(json!({
        "updated": true,
        "custom_amount": body.custom_amount
    })))
}

async fn cleanup_orphan_guest_member(
    db: &D1Database,
    group_id: &str,
    member_id: &str,
) -> Result<bool, ApiError> {
    #[derive(Deserialize)]
    struct RefsRow {
        refs: i64,
    }
    let account = format!("member:{member_id}");
    let refs: i64 = db
        .prepare(
            "SELECT
                (SELECT COUNT(*) FROM session_participants WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM cost_items WHERE paid_by_member_id = ?1)
              + (SELECT COUNT(*) FROM cost_item_members WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM bills WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM payments WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM session_revision_member_deltas WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM ledger_entries WHERE group_id = ?2 AND account = ?3)
              AS refs",
        )
        .bind(&[member_id.into(), group_id.into(), account.into()])?
        .first::<RefsRow>(None)
        .await?
        .map(|r| r.refs)
        .unwrap_or(1);

    if refs == 0 {
        db.prepare("DELETE FROM group_members WHERE id = ?1 AND group_id = ?2 AND role = 'guest'")
            .bind(&[member_id.into(), group_id.into()])?
            .run()
            .await?;
        return Ok(true);
    }
    Ok(false)
}

/// `DELETE /api/sessions/:sid/participants/:mid` - hapus anggota tamu dari sesi
/// (dan bersihkan baris `group_members` otomatis jika tamu belum memiliki riwayat keuangan lain).
#[worker::send]
pub async fn delete_session_participant(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((sid, mid)): Path<(String, String)>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    #[derive(Deserialize)]
    struct TargetParticipantRow {
        display_name: String,
        role: String,
        is_billed: i64,
    }
    let target: Option<TargetParticipantRow> = db
        .prepare(
            "SELECT gm.display_name, gm.role, sp.is_billed
             FROM session_participants sp
             JOIN group_members gm ON gm.id = sp.member_id
             WHERE sp.session_id = ?1 AND sp.member_id = ?2 AND gm.group_id = ?3
             LIMIT 1",
        )
        .bind(&[sid.clone().into(), mid.clone().into(), hdr.group_id.clone().into()])?
        .first(None)
        .await?;

    let Some(target) = target else {
        return Err(ApiError::not_found("Peserta tidak ditemukan pada sesi ini."));
    };

    if target.role != "guest" {
        return Err(ApiError::bad_request(
            "ONLY_GUEST_CAN_BE_REMOVED",
            "Hanya anggota tamu yang dapat dihapus dari sesi. Untuk anggota tetap, cukup hapus centang keikutsertaannya.",
        ));
    }

    #[derive(Deserialize)]
    struct SessionUsageRow {
        cost_payer_cnt: i64,
        bill_cnt: i64,
        rev_delta_cnt: i64,
    }
    let usage = db
        .prepare(
            "SELECT
                (SELECT COUNT(*) FROM cost_items WHERE session_id = ?1 AND paid_by_member_id = ?2) AS cost_payer_cnt,
                (SELECT COUNT(*) FROM bills WHERE session_id = ?1 AND member_id = ?2) AS bill_cnt,
                (SELECT COUNT(*) FROM session_revision_member_deltas d
                 JOIN session_revisions r ON r.id = d.revision_id
                 WHERE r.session_id = ?1 AND d.member_id = ?2) AS rev_delta_cnt",
        )
        .bind(&[sid.clone().into(), mid.clone().into()])?
        .first::<SessionUsageRow>(None)
        .await?
        .unwrap_or(SessionUsageRow {
            cost_payer_cnt: 0,
            bill_cnt: 0,
            rev_delta_cnt: 0,
        });

    if usage.cost_payer_cnt > 0 {
        return Err(ApiError::conflict(
            "GUEST_IS_COST_PAYER",
            "Tamu ini tercatat sebagai penalang pada salah satu pos biaya sesi ini. Ubah atau hapus pos biaya tersebut terlebih dahulu.",
            None,
        ));
    }

    if hdr.status != "draft"
        && (target.is_billed != 0 || usage.bill_cnt > 0 || usage.rev_delta_cnt > 0)
    {
        return Err(ApiError::conflict(
            "GUEST_HAS_FINANCIAL_RECORD",
            "Tamu ini sudah tercatat pada tagihan sesi yang terbit. Gunakan Revisi Tagihan untuk mengeluarkan peserta.",
            None,
        ));
    }

    db.batch(vec![
        db.prepare(
            "DELETE FROM cost_item_members
             WHERE member_id = ?1 AND cost_item_id IN (SELECT id FROM cost_items WHERE session_id = ?2)",
        )
        .bind(&[mid.clone().into(), sid.clone().into()])?,
        db.prepare("DELETE FROM session_participants WHERE session_id = ?1 AND member_id = ?2")
            .bind(&[sid.clone().into(), mid.clone().into()])?,
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    ])
    .await?;

    let deleted_member = cleanup_orphan_guest_member(&db, &hdr.group_id, &mid).await?;

    Ok(ok_json(json!({
        "removed_from_session": true,
        "deleted_member": deleted_member,
        "display_name": target.display_name
    })))
}

/// `POST /api/sessions/:sid/participants/cleanup-absent-guests` - hapus sekaligus semua anggota tamu
/// yang tidak hadir (`rsvp = 'no'` atau `is_billed = 0`) dan aman dihapus dari sesi ini.
#[worker::send]
pub async fn cleanup_absent_guests(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr = load_session_header(&db, &sid).await?;
    let _ = require_group_host(&db, &user.user_id, &hdr.group_id).await?;

    #[derive(Deserialize)]
    struct AbsentGuestRow {
        member_id: String,
        display_name: String,
    }

    let query = if hdr.status == "draft" {
        "SELECT sp.member_id, gm.display_name
         FROM session_participants sp
         JOIN group_members gm ON gm.id = sp.member_id
         WHERE sp.session_id = ?1
           AND gm.group_id = ?2
           AND gm.role = 'guest'
           AND (sp.rsvp = 'no' OR sp.is_billed = 0)
           AND NOT EXISTS (
             SELECT 1 FROM cost_items ci
             WHERE ci.session_id = ?1 AND ci.paid_by_member_id = sp.member_id
           )
         ORDER BY gm.display_name ASC"
    } else {
        "SELECT sp.member_id, gm.display_name
         FROM session_participants sp
         JOIN group_members gm ON gm.id = sp.member_id
         WHERE sp.session_id = ?1
           AND gm.group_id = ?2
           AND gm.role = 'guest'
           AND sp.is_billed = 0
           AND NOT EXISTS (
             SELECT 1 FROM cost_items ci
             WHERE ci.session_id = ?1 AND ci.paid_by_member_id = sp.member_id
           )
           AND NOT EXISTS (
             SELECT 1 FROM bills b
             WHERE b.session_id = ?1 AND b.member_id = sp.member_id
           )
           AND NOT EXISTS (
             SELECT 1 FROM session_revision_member_deltas d
             JOIN session_revisions r ON r.id = d.revision_id
             WHERE r.session_id = ?1 AND d.member_id = sp.member_id
           )
         ORDER BY gm.display_name ASC"
    };

    let candidates: Vec<AbsentGuestRow> = db
        .prepare(query)
        .bind(&[sid.clone().into(), hdr.group_id.clone().into()])?
        .all()
        .await?
        .results()?;

    if candidates.is_empty() {
        return Ok(ok_json(json!({
            "removed_count": 0,
            "deleted_members_count": 0,
            "removed_names": []
        })));
    }

    let mut stmts = Vec::with_capacity(candidates.len() * 2 + 1);
    for c in &candidates {
        stmts.push(
            db.prepare(
                "DELETE FROM cost_item_members
                 WHERE member_id = ?1 AND cost_item_id IN (SELECT id FROM cost_items WHERE session_id = ?2)",
            )
            .bind(&[c.member_id.clone().into(), sid.clone().into()])?,
        );
        stmts.push(
            db.prepare("DELETE FROM session_participants WHERE session_id = ?1 AND member_id = ?2")
                .bind(&[sid.clone().into(), c.member_id.clone().into()])?,
        );
    }
    stmts.push(
        db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
            .bind(&[sid.into()])?,
    );
    db.batch(stmts).await?;

    let mut deleted_members_count = 0usize;
    let mut removed_names = Vec::with_capacity(candidates.len());
    for c in candidates {
        if cleanup_orphan_guest_member(&db, &hdr.group_id, &c.member_id).await? {
            deleted_members_count += 1;
        }
        removed_names.push(c.display_name);
    }

    Ok(ok_json(json!({
        "removed_count": removed_names.len(),
        "deleted_members_count": deleted_members_count,
        "removed_names": removed_names
    })))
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

    // 2. Ambil seluruh transaksi `session_issue` + `session_revision` sesi ini yang belum pernah di-reverse
    #[derive(Deserialize)]
    struct UnreversedSessionTxnRow {
        id: String,
    }
    let unreversed_txns: Vec<UnreversedSessionTxnRow> = db
        .prepare(
            "SELECT t.id
             FROM ledger_txns t
             WHERE t.group_id = ?1
               AND t.kind = 'session_issue'
               AND t.ref_id = ?2
               AND t.ref_type IN ('session', 'session_revision')
               AND t.sealed = 1
               AND NOT EXISTS (SELECT 1 FROM ledger_txns r WHERE r.reverses_txn_id = t.id)
             ORDER BY t.created_at ASC, t.id ASC",
        )
        .bind(&[hdr.group_id.clone().into(), sid.clone().into()])?
        .all()
        .await?
        .results()?;

    let txn_ids_to_reverse: Vec<String> = if unreversed_txns.is_empty() {
        vec![orig_txn_id.clone()]
    } else {
        unreversed_txns.into_iter().map(|r| r.id).collect()
    };

    #[derive(Deserialize)]
    struct OrigEntryRow {
        account: String,
        amount: i64,
    }
    let mut entries_by_txn: Vec<(String, Vec<OrigEntryRow>)> = Vec::new();
    for tid in &txn_ids_to_reverse {
        let rows: Vec<OrigEntryRow> = db
            .prepare("SELECT account, amount FROM ledger_entries WHERE txn_id = ?1")
            .bind(&[tid.clone().into()])?
            .all()
            .await?
            .results()?;
        if !rows.is_empty() {
            entries_by_txn.push((tid.clone(), rows));
        }
    }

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

    // 4. Jalankan reverse seluruh txn issue+revision + rollback FIFO + void bills + reset revisi + kembali ke draft
    let now_str = now_iso8601_utc();
    let mut stmts = Vec::new();
    let mut first_rev_txn_id = String::new();

    for (orig_tid, orig_entries) in entries_by_txn {
        let rev_txn_id = new_id("txn")?;
        if first_rev_txn_id.is_empty() {
            first_rev_txn_id = rev_txn_id.clone();
        }
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reverses_txn_id, reason, created_by_user_id, sealed, created_at)
                 VALUES (?1, ?2, 'reversal', 'session', ?3, ?4, ?5, ?6, 0, ?7)",
            )
            .bind(&[
                rev_txn_id.clone().into(),
                hdr.group_id.clone().into(),
                sid.clone().into(),
                orig_tid.into(),
                reason.into(),
                user.user_id.clone().into(),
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
                .bind(&[rev_txn_id.into()])?,
        );
    }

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
                         WHEN status = 'void' THEN 'void'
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
        db.prepare("DELETE FROM session_revisions WHERE session_id = ?1")
            .bind(&[sid.clone().into()])?,
    );
    stmts.push(
        db.prepare(
            "UPDATE sessions
             SET status = 'draft', issued_txn_id = NULL, revision_count = 0, last_revised_at = NULL,
                 rsvp_version = rsvp_version + 1
             WHERE id = ?1",
        )
        .bind(&[sid.clone().into()])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "session_id": sid,
        "status": "draft",
        "reversal_txn_id": first_rev_txn_id,
        "reversed_txn_count": txn_ids_to_reverse.len(),
        "reverted_fifo_count": active_allocs.len(),
    })))
}

// ============================================================================
// SESSION REVISION (Revisi Tagihan — Preview & Apply Atomik + Rekonsiliasi FIFO)
// ============================================================================

#[derive(Debug, Deserialize)]
pub struct RevisionCostItemDraft {
    pub id: Option<String>,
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

#[derive(Debug, Deserialize)]
pub struct RevisionParticipantDraft {
    pub member_id: String,
    pub is_billed: bool,
    pub weight_centi: i64,
    pub custom_amount: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PreviewSessionRevisionRequest {
    pub cost_items: Vec<RevisionCostItemDraft>,
    pub participants: Vec<RevisionParticipantDraft>,
}

#[derive(Debug, Deserialize)]
pub struct ApplySessionRevisionRequest {
    pub cost_items: Vec<RevisionCostItemDraft>,
    pub participants: Vec<RevisionParticipantDraft>,
    pub reason: String,
    pub expected_rsvp_version: i64,
}

struct NormalizedRevisionCost {
    id: String,
    category: String,
    label: String,
    quantity: i64,
    unit_price: i64,
    total_amount: i64,
    paid_by_member_id: String,
    scope: CostScope,
    subset_member_ids: Vec<String>,
    notes: Option<String>,
}

struct ExistingBillDbRow {
    id: String,
    status: String,
}

#[derive(Deserialize)]
struct ExistingBillDbRowSerde {
    id: String,
    member_id: String,
    share: i64,
    amount_due: i64,
    paid_amount: i64,
    fifo_credit_applied: i64,
    status: String,
}

#[derive(Deserialize)]
struct ActiveFifoAllocRow {
    id: String,
    target_bill_id: String,
    target_session_id: String,
    target_session_title: String,
    amount: i64,
}

struct RevisionComputedContext {
    hdr: SessionHeaderRow,
    prev_total_cost: i64,
    prev_kas_delta: i64,
    normalized_costs: Vec<NormalizedRevisionCost>,
    participants: Vec<RevisionParticipantDraft>,
    member_names: BTreeMap<String, String>,
    existing_bill_rows: BTreeMap<String, ExistingBillDbRow>,
    old_active_fifo: Vec<ActiveFifoAllocRow>,
    new_fifo_ops: Vec<(String, String, String, i64)>, // (target_bill_id, target_session_id, target_session_title, amount)
    plan: settlement_core::calc::SessionRevisionPlan,
    over_reimbursed_warnings: Vec<serde_json::Value>,
    prior_credit_warnings: Vec<serde_json::Value>,
    fifo_impacted_sessions: Vec<String>,
}

async fn compute_revision_context(
    db: &D1Database,
    sid: &str,
    host_member_id: &str,
    cost_drafts: &[RevisionCostItemDraft],
    part_drafts: &[RevisionParticipantDraft],
    reason_for_plan: &str,
) -> Result<RevisionComputedContext, ApiError> {
    let hdr = load_session_header(db, sid).await?;
    if hdr.status == "draft" {
        return Err(ApiError::conflict(
            "SESSION_IS_DRAFT",
            "Sesi masih berstatus Draf. Edit langsung di tab Biaya & Peserta tanpa Revisi Tagihan.",
            None,
        ));
    }
    if hdr.group_status != "active" {
        return Err(ApiError::conflict(
            "GROUP_ARCHIVED",
            "Grup ini sudah diarsipkan sehingga tagihan tidak dapat direvisi.",
            None,
        ));
    }

    // 1. Validasi daftar anggota milik grup ini
    #[derive(Deserialize)]
    struct GroupMemberLookup {
        id: String,
        display_name: String,
    }
    let group_members: Vec<GroupMemberLookup> = db
        .prepare("SELECT id, display_name FROM group_members WHERE group_id = ?1")
        .bind(&[hdr.group_id.clone().into()])?
        .all()
        .await?
        .results()?;
    let member_names: BTreeMap<String, String> = group_members
        .into_iter()
        .map(|m| (m.id, m.display_name))
        .collect();

    // 2. Validasi & normalisasi usulan peserta
    let mut part_seen: BTreeSet<String> = BTreeSet::new();
    let mut normalized_parts: Vec<RevisionParticipantDraft> = Vec::with_capacity(part_drafts.len());
    for p in part_drafts {
        let mid = p.member_id.trim().to_string();
        if !member_names.contains_key(&mid) {
            return Err(ApiError::bad_request(
                "INVALID_PARTICIPANT",
                "Salah satu peserta tidak ditemukan di grup ini.",
            ));
        }
        if !part_seen.insert(mid.clone()) {
            continue;
        }
        if p.weight_centi < 1 {
            return Err(ApiError::bad_request(
                "INVALID_WEIGHT",
                "Bobot porsi peserta minimal 1.",
            ));
        }
        if let Some(ca) = p.custom_amount {
            if ca < 0 {
                return Err(ApiError::bad_request(
                    "INVALID_CUSTOM_AMOUNT",
                    "Biaya kustom tidak boleh negatif.",
                ));
            }
            let _ = bind_rupiah(ca)?;
        }
        normalized_parts.push(RevisionParticipantDraft {
            member_id: mid,
            is_billed: p.is_billed,
            weight_centi: p.weight_centi,
            custom_amount: p.custom_amount,
        });
    }

    // 3. Validasi & normalisasi usulan pos biaya
    let mut normalized_costs: Vec<NormalizedRevisionCost> = Vec::with_capacity(cost_drafts.len());
    for (idx, c) in cost_drafts.iter().enumerate() {
        let category = c.category.trim().to_string();
        let label = c.label.trim().to_string();
        if category.is_empty() || label.is_empty() {
            return Err(ApiError::bad_request(
                "INVALID_COST_ITEM",
                "Kategori dan nama setiap pos biaya wajib diisi.",
            ));
        }
        let qty = c.quantity.unwrap_or(1);
        if qty < 1 || c.unit_price < 0 {
            return Err(ApiError::bad_request(
                "INVALID_COST_AMOUNT",
                "Jumlah minimal 1 dan harga satuan tidak boleh negatif.",
            ));
        }
        let total = qty
            .checked_mul(c.unit_price)
            .ok_or_else(|| ApiError::bad_request("INVALID_AMOUNT", "Nominal pos biaya terlalu besar."))?;
        let _ = bind_rupiah(total)?;
        let payer_id = c
            .paid_by_member_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(host_member_id)
            .to_string();
        if !member_names.contains_key(&payer_id) {
            return Err(ApiError::bad_request(
                "INVALID_PAYER",
                "Penalang pada pos biaya tidak ditemukan di grup ini.",
            ));
        }
        let scope = match c.scope.as_deref().unwrap_or("all") {
            "all" => CostScope::All,
            "subset" => CostScope::Subset,
            _ => {
                return Err(ApiError::bad_request(
                    "INVALID_SCOPE",
                    "Cakupan pos biaya harus 'all' atau 'subset'.",
                ));
            }
        };
        let subset_ids: Vec<String> = if scope == CostScope::Subset {
            let mut u = BTreeSet::new();
            let mut out = Vec::new();
            for sm in &c.subset_member_ids {
                if !member_names.contains_key(sm) {
                    return Err(ApiError::bad_request(
                        "INVALID_SUBSET_MEMBER",
                        "Peserta sebagian tidak ditemukan di grup ini.",
                    ));
                }
                if u.insert(sm.clone()) {
                    out.push(sm.clone());
                }
            }
            out
        } else {
            Vec::new()
        };
        let notes = c
            .notes
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| s.chars().take(200).collect::<String>());
        let cid = c
            .id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(String::from)
            .unwrap_or_else(|| format!("new_cost_{idx}"));

        normalized_costs.push(NormalizedRevisionCost {
            id: cid,
            category,
            label,
            quantity: qty,
            unit_price: c.unit_price,
            total_amount: total,
            paid_by_member_id: payer_id,
            scope,
            subset_member_ids: subset_ids,
            notes,
        });
    }

    // 4. Muat efek kumulatif ledger sesi ini (`session_issue` + semua `session_revision` yang belum di-reverse)
    #[derive(Deserialize)]
    struct AcctSumRow {
        account: String,
        total: i64,
    }
    let prior_session_entries: Vec<AcctSumRow> = db
        .prepare(
            "SELECT le.account, COALESCE(SUM(le.amount), 0) AS total
             FROM ledger_entries le
             JOIN ledger_txns lt ON lt.id = le.txn_id
             WHERE lt.group_id = ?1
               AND lt.kind = 'session_issue'
               AND lt.ref_id = ?2
               AND lt.ref_type IN ('session', 'session_revision')
               AND lt.sealed = 1
               AND NOT EXISTS (SELECT 1 FROM ledger_txns r WHERE r.reverses_txn_id = lt.id)
             GROUP BY le.account",
        )
        .bind(&[hdr.group_id.clone().into(), sid.into()])?
        .all()
        .await?
        .results()?;

    let mut prior_effect = PriorSessionLedgerEffect::default();
    for r in prior_session_entries {
        if r.account == "kas" {
            prior_effect.kas_delta = r.total;
        } else if let Some(mid) = r.account.strip_prefix("member:") {
            prior_effect.member_net_effects.insert(mid.to_string(), r.total);
        }
    }

    // 5. Muat saldo ledger grup live & total pembayaran aktif sesi ini (untuk mencegah double-counting)
    let group_balances = load_group_member_balances(db, &hdr.group_id).await?;
    let current_kas_balance = group_balances.get("kas").copied().unwrap_or(0);
    let mut current_member_balances: BTreeMap<String, i64> = BTreeMap::new();
    for (acct, bal) in &group_balances {
        if let Some(mid) = acct.strip_prefix("member:") {
            current_member_balances.insert(mid.to_string(), *bal);
        }
    }

    #[derive(Deserialize)]
    struct MemberSumRow {
        member_id: String,
        total: i64,
    }
    let active_pay_rows: Vec<MemberSumRow> = db
        .prepare(
            "SELECT p.member_id, COALESCE(SUM(p.amount), 0) AS total
             FROM payments p
             JOIN bills b ON b.id = p.bill_id
             WHERE b.session_id = ?1 AND p.reversed_by_txn_id IS NULL
             GROUP BY p.member_id",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;
    let active_session_payments: BTreeMap<String, i64> = active_pay_rows
        .into_iter()
        .map(|r| (r.member_id, r.total))
        .collect();

    // 6. Muat total biaya & talangan lama sesi ini serta snapshot `bills` eksisting (termasuk `void`)
    let old_cost_rows: Vec<MemberSumRow> = db
        .prepare(
            "SELECT paid_by_member_id AS member_id, COALESCE(SUM(total_amount), 0) AS total
             FROM cost_items
             WHERE session_id = ?1
             GROUP BY paid_by_member_id",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;
    let mut old_talangan_map: BTreeMap<String, i64> = BTreeMap::new();
    let mut prev_total_cost: i64 = 0;
    for r in old_cost_rows {
        prev_total_cost += r.total;
        old_talangan_map.insert(r.member_id, r.total);
    }

    let raw_bill_rows: Vec<ExistingBillDbRowSerde> = db
        .prepare(
            "SELECT id, member_id, share, amount_due, paid_amount, fifo_credit_applied, status
             FROM bills
             WHERE session_id = ?1
             ORDER BY CASE WHEN status != 'void' THEN 0 ELSE 1 END, created_at DESC",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;

    let mut existing_bill_rows: BTreeMap<String, ExistingBillDbRow> = BTreeMap::new();
    let mut existing_bill_snapshots: BTreeMap<String, ExistingBillSnapshot> = BTreeMap::new();
    for b in raw_bill_rows {
        if existing_bill_rows.contains_key(&b.member_id) {
            continue;
        }
        let tal_old = old_talangan_map.get(&b.member_id).copied().unwrap_or(0);
        existing_bill_snapshots.insert(
            b.member_id.clone(),
            ExistingBillSnapshot {
                member_id: b.member_id.clone(),
                is_billed: b.status != "void",
                share: b.share,
                talangan_in_session: tal_old,
                amount_due: b.amount_due,
                paid_amount: b.paid_amount,
                fifo_credit_applied: b.fifo_credit_applied,
                status: b.status.clone(),
            },
        );
        existing_bill_rows.insert(
            b.member_id,
            ExistingBillDbRow {
                id: b.id,
                status: b.status,
            },
        );
    }

    // 7. Bangun `SessionCalcInput` dengan `prior_balance = base_prior_credit` (tanpa hitung ganda `paid_amount` sesi ini)
    let calc_parts: Vec<ParticipantInput> = normalized_parts
        .iter()
        .map(|p| {
            let cur_bal = current_member_balances
                .get(&p.member_id)
                .copied()
                .unwrap_or(0);
            let old_net = prior_effect
                .member_net_effects
                .get(&p.member_id)
                .copied()
                .unwrap_or(0);
            let paid_here = active_session_payments
                .get(&p.member_id)
                .copied()
                .unwrap_or(0);
            let base_prior_credit = cur_bal - old_net - paid_here;
            ParticipantInput {
                member_id: p.member_id.clone(),
                is_billed: p.is_billed,
                weight_centi: p.weight_centi,
                custom_amount: p.custom_amount,
                prior_balance: base_prior_credit,
            }
        })
        .collect();

    let calc_costs: Vec<CostItemInput> = normalized_costs
        .iter()
        .map(|c| CostItemInput {
            id: c.id.clone(),
            category: c.category.clone(),
            label: c.label.clone(),
            quantity: c.quantity,
            unit_price: c.unit_price,
            paid_by_member_id: c.paid_by_member_id.clone(),
            scope: c.scope,
            subset_member_ids: c.subset_member_ids.clone(),
        })
        .collect();

    let calc_input = SessionCalcInput {
        rounding_unit: hdr.rounding_unit,
        participants: calc_parts,
        cost_items: calc_costs,
    };

    let prev_kas_delta = prior_effect.kas_delta;
    let plan = plan_session_revision(
        &calc_input,
        &prior_effect,
        &existing_bill_snapshots,
        &current_member_balances,
        current_kas_balance,
        reason_for_plan,
    )
    .map_err(|e| match e {
        RevisionError::KasWouldBeNegative { .. } => {
            ApiError::bad_request("KAS_WOULD_BE_NEGATIVE", e.to_string())
        }
        RevisionError::Calc(_) => ApiError::bad_request("CALC_VALIDATION_FAILED", e.to_string()),
        RevisionError::Ledger(_) => ApiError::bad_request("LEDGER_INVALID", e.to_string()),
    })?;

    // 8. Hitung rollback FIFO lama & alokasi FIFO baru (memperhitungkan saldo tagihan lama pasca-rollback!)
    let old_active_fifo: Vec<ActiveFifoAllocRow> = db
        .prepare(
            "SELECT bca.id, bca.target_bill_id, b.session_id AS target_session_id,
                    s.title AS target_session_title, bca.amount
             FROM bill_credit_allocations bca
             JOIN bills b ON b.id = bca.target_bill_id
             JOIN sessions s ON s.id = b.session_id
             WHERE bca.source_session_id = ?1 AND bca.reverted_at IS NULL",
        )
        .bind(&[sid.into()])?
        .all()
        .await?
        .results()?;

    let mut reverted_by_target_bill: BTreeMap<String, i64> = BTreeMap::new();
    let mut fifo_impacted_set: BTreeSet<String> = BTreeSet::new();
    for alloc in &old_active_fifo {
        *reverted_by_target_bill
            .entry(alloc.target_bill_id.clone())
            .or_insert(0) += alloc.amount;
        fifo_impacted_set.insert(alloc.target_session_title.clone());
    }

    #[derive(Deserialize)]
    struct OtherBillCandidateRow {
        id: String,
        session_id: String,
        session_title: String,
        amount_due: i64,
        paid_amount: i64,
        fifo_credit_applied: i64,
    }
    let mut new_fifo_ops: Vec<(String, String, String, i64)> = Vec::new();
    for ms in &plan.member_states {
        if ms.session_excess_talangan <= 0 {
            continue;
        }
        let candidates: Vec<OtherBillCandidateRow> = db
            .prepare(
                "SELECT b.id, b.session_id, s.title AS session_title,
                        b.amount_due, b.paid_amount, b.fifo_credit_applied
                 FROM bills b
                 JOIN sessions s ON s.id = b.session_id
                 WHERE s.group_id = ?1 AND b.member_id = ?2
                   AND b.session_id != ?3
                   AND b.status != 'void'
                 ORDER BY b.created_at ASC",
            )
            .bind(&[
                hdr.group_id.clone().into(),
                ms.member_id.clone().into(),
                sid.into(),
            ])?
            .all()
            .await?
            .results()?;

        let mut meta_by_bill: BTreeMap<String, (String, String)> = BTreeMap::new();
        let mut prior_bills: Vec<OpenPriorBill> = Vec::new();
        for c in candidates {
            let reverted_here = reverted_by_target_bill.get(&c.id).copied().unwrap_or(0);
            let adj_fifo = (c.fifo_credit_applied - reverted_here).max(0);
            let rem = (c.amount_due - c.paid_amount - adj_fifo).max(0);
            if rem > 0 {
                meta_by_bill.insert(c.id.clone(), (c.session_id, c.session_title));
                prior_bills.push(OpenPriorBill {
                    bill_id: c.id,
                    remaining_due: rem,
                });
            }
        }
        for alloc in compute_fifo_allocations(ms.session_excess_talangan, &prior_bills) {
            if let Some((target_sid, target_title)) = meta_by_bill.get(&alloc.target_bill_id) {
                fifo_impacted_set.insert(target_title.clone());
                new_fifo_ops.push((
                    alloc.target_bill_id,
                    target_sid.clone(),
                    target_title.clone(),
                    alloc.amount,
                ));
            }
        }
    }

    // 9. Deteksi peringatan `over_reimbursed` & `prior_credit_consumed`
    let mut over_reimbursed_warnings = Vec::new();
    let mut prior_credit_warnings = Vec::new();

    #[derive(Deserialize)]
    struct ReimbSumRow {
        total: i64,
    }
    #[derive(Deserialize)]
    struct LaterSessionCreditRow {
        session_title: String,
        credit_applied: i64,
    }

    for ms in &plan.member_states {
        if ms.ledger_delta >= 0 {
            continue;
        }
        let dname = member_names
            .get(&ms.member_id)
            .cloned()
            .unwrap_or_else(|| "Anggota".to_string());

        if ms.projected_balance < -ms.new_remaining_due {
            let acct = format!("member:{}", ms.member_id);
            let reimb_total: i64 = db
                .prepare(
                    "SELECT COALESCE(SUM(-le.amount), 0) AS total
                     FROM ledger_entries le
                     JOIN ledger_txns lt ON lt.id = le.txn_id
                     WHERE lt.group_id = ?1 AND lt.kind = 'reimbursement' AND lt.sealed = 1
                       AND le.account = ?2
                       AND NOT EXISTS (SELECT 1 FROM ledger_txns r WHERE r.reverses_txn_id = lt.id)",
                )
                .bind(&[hdr.group_id.clone().into(), acct.into()])?
                .first::<ReimbSumRow>(None)
                .await?
                .map(|r| r.total)
                .unwrap_or(0);
            if reimb_total > 0 {
                over_reimbursed_warnings.push(json!({
                    "member_id": ms.member_id,
                    "display_name": dname,
                    "total_reimbursed": reimb_total,
                    "projected_balance": ms.projected_balance,
                }));
            }
        }

        let later_credits: Vec<LaterSessionCreditRow> = db
            .prepare(
                "SELECT s.title AS session_title, b.credit_applied
                 FROM bills b
                 JOIN sessions s ON s.id = b.session_id
                 WHERE s.group_id = ?1 AND b.member_id = ?2
                   AND s.id != ?3 AND s.created_at > ?4
                   AND b.status != 'void' AND b.credit_applied > 0
                 ORDER BY s.created_at ASC",
            )
            .bind(&[
                hdr.group_id.clone().into(),
                ms.member_id.clone().into(),
                sid.into(),
                hdr.created_at.clone().into(),
            ])?
            .all()
            .await?
            .results()?;
        for lc in later_credits {
            prior_credit_warnings.push(json!({
                "member_id": ms.member_id,
                "display_name": dname,
                "session_title": lc.session_title,
                "credit_applied": lc.credit_applied,
            }));
        }
    }

    Ok(RevisionComputedContext {
        hdr,
        prev_total_cost,
        prev_kas_delta,
        normalized_costs,
        participants: normalized_parts,
        member_names,
        existing_bill_rows,
        old_active_fifo,
        new_fifo_ops,
        plan,
        over_reimbursed_warnings,
        prior_credit_warnings,
        fifo_impacted_sessions: fifo_impacted_set.into_iter().collect(),
    })
}

/// `POST /api/sessions/:sid/revise/preview` — pratinjau perbandingan Sebelum vs Sesudah sebelum menerapkan Revisi Tagihan.
#[worker::send]
pub async fn preview_session_revision(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<PreviewSessionRevisionRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let hdr_check = load_session_header(&db, &sid).await?;
    let host_member_id = require_group_host(&db, &user.user_id, &hdr_check.group_id).await?;

    match compute_revision_context(
        &db,
        &sid,
        &host_member_id,
        &body.cost_items,
        &body.participants,
        "Pratinjau revisi",
    )
    .await
    {
        Ok(ctx) => {
            let member_diffs: Vec<serde_json::Value> = ctx
                .plan
                .member_states
                .iter()
                .map(|ms| {
                    let display_name = ctx
                        .member_names
                        .get(&ms.member_id)
                        .cloned()
                        .unwrap_or_else(|| "Anggota".to_string());
                    json!({
                        "member_id": ms.member_id,
                        "display_name": display_name,
                        "prev_is_billed": ms.prev_is_billed,
                        "new_is_billed": ms.new_is_billed,
                        "prev_share": ms.prev_share,
                        "new_share": ms.new_share,
                        "prev_talangan": ms.prev_talangan,
                        "new_talangan": ms.new_talangan,
                        "paid_amount": ms.paid_amount,
                        "prev_remaining_due": ms.prev_remaining_due,
                        "new_remaining_due": ms.new_remaining_due,
                        "prev_status": ms.prev_status,
                        "new_status": ms.new_status,
                        "ledger_delta": ms.ledger_delta,
                        "projected_balance": ms.projected_balance,
                    })
                })
                .collect();

            Ok(ok_json(json!({
                "valid": true,
                "validation_error": null,
                "kas_negative_blocked": false,
                "summary": {
                    "prev_total_cost": ctx.prev_total_cost,
                    "new_total_cost": ctx.plan.preview.total_cost,
                    "prev_kas_delta": ctx.prev_kas_delta,
                    "new_kas_delta": ctx.plan.preview.kas_delta,
                    "delta_kas": ctx.plan.delta_kas,
                    "has_ledger_changes": ctx.plan.ledger_txn.is_some(),
                    "next_session_status": ctx.plan.next_session_status,
                },
                "member_diffs": member_diffs,
                "warnings": {
                    "over_reimbursed": ctx.over_reimbursed_warnings,
                    "prior_credit_consumed": ctx.prior_credit_warnings,
                    "fifo_impacted_sessions": ctx.fifo_impacted_sessions,
                }
            })))
        }
        Err(err) => {
            let kas_blocked = err.code == "KAS_WOULD_BE_NEGATIVE";
            if kas_blocked || err.code == "CALC_VALIDATION_FAILED" || err.code == "INVALID_COST_ITEM" || err.code == "INVALID_COST_AMOUNT" {
                Ok(ok_json(json!({
                    "valid": false,
                    "validation_error": err.message,
                    "kas_negative_blocked": kas_blocked,
                    "summary": null,
                    "member_diffs": [],
                    "warnings": {
                        "over_reimbursed": [],
                        "prior_credit_consumed": [],
                        "fifo_impacted_sessions": [],
                    }
                })))
            } else {
                Err(err)
            }
        }
    }
}

/// `POST /api/sessions/:sid/revise` — terapkan **Revisi Tagihan** secara atomik (1 batch D1 + delta ledger + FIFO + idempoten).
#[worker::send]
pub async fn apply_session_revision(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(sid): Path<String>,
    Json(body): Json<ApplySessionRevisionRequest>,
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
                "Header Idempotency-Key wajib disertakan saat menerapkan revisi tagihan.",
            )
        })?
        .to_string();

    let reason = body.reason.trim();
    if reason.is_empty() || reason.chars().count() > 200 {
        return Err(ApiError::bad_request(
            "REASON_REQUIRED",
            "Alasan revisi wajib diisi (1 sampai 200 karakter).",
        ));
    }

    let db = env.d1("DB")?;
    let hdr_check = load_session_header(&db, &sid).await?;
    let host_member_id = require_group_host(&db, &user.user_id, &hdr_check.group_id).await?;

    // 1. Cek idempotensi revisi pada sesi ini (termasuk revisi non-nominal Rp 0)
    #[derive(Deserialize)]
    struct ExistingRevRow {
        id: String,
        revision_no: i64,
        ledger_txn_id: Option<String>,
    }
    if let Some(ex) = db
        .prepare(
            "SELECT id, revision_no, ledger_txn_id FROM session_revisions
             WHERE session_id = ?1 AND idempotency_key = ?2 LIMIT 1",
        )
        .bind(&[sid.clone().into(), idempotency_key.clone().into()])?
        .first::<ExistingRevRow>(None)
        .await?
    {
        return Ok(ok_json(json!({
            "revision_id": ex.id,
            "revision_no": ex.revision_no,
            "ledger_txn_id": ex.ledger_txn_id,
            "has_ledger_changes": ex.ledger_txn_id.is_some(),
            "idempotent_replay": true,
            "session_id": sid,
        })));
    }

    // 2. Optimistic locking check
    if body.expected_rsvp_version != hdr_check.rsvp_version {
        return Err(ApiError::conflict(
            "STALE_SESSION_VERSION",
            "Data sesi ini baru saja diperbarui dari perangkat atau tab lain. Muat ulang halaman lalu ulangi revisi.",
            Some(json!({
                "expected": body.expected_rsvp_version,
                "current": hdr_check.rsvp_version
            })),
        ));
    }

    let ctx = compute_revision_context(
        &db,
        &sid,
        &host_member_id,
        &body.cost_items,
        &body.participants,
        reason,
    )
    .await?;

    // 3. Rangkai seluruh perubahan ke dalam 1 `D1Database::batch()` atomik
    let now_str = now_iso8601_utc();
    let rev_id = new_id("rev")?;
    let next_rev_no = ctx.hdr.revision_count + 1;
    let mut stmts = Vec::new();

    // 3a. Ganti `cost_items` & `cost_item_members` untuk sesi ini
    stmts.push(
        db.prepare(
            "DELETE FROM cost_item_members
             WHERE cost_item_id IN (SELECT id FROM cost_items WHERE session_id = ?1)",
        )
        .bind(&[sid.clone().into()])?,
    );
    stmts.push(
        db.prepare("DELETE FROM cost_items WHERE session_id = ?1")
            .bind(&[sid.clone().into()])?,
    );
    for c in &ctx.normalized_costs {
        let new_cid = new_id("cst")?;
        let scope_str = match c.scope {
            CostScope::All => "all",
            CostScope::Subset => "subset",
        };
        let notes_val: worker::wasm_bindgen::JsValue = match &c.notes {
            Some(n) => n.clone().into(),
            None => worker::wasm_bindgen::JsValue::NULL,
        };
        stmts.push(
            db.prepare(
                "INSERT INTO cost_items (id, session_id, category, label, quantity, unit_price, total_amount, paid_by_member_id, scope, notes, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )
            .bind(&[
                new_cid.clone().into(),
                sid.clone().into(),
                c.category.clone().into(),
                c.label.clone().into(),
                (c.quantity as i32).into(),
                d1_rupiah_js(c.unit_price)?,
                d1_rupiah_js(c.total_amount)?,
                c.paid_by_member_id.clone().into(),
                scope_str.into(),
                notes_val,
                now_str.clone().into(),
            ])?,
        );
        for sm in &c.subset_member_ids {
            stmts.push(
                db.prepare(
                    "INSERT OR IGNORE INTO cost_item_members (cost_item_id, member_id) VALUES (?1, ?2)",
                )
                .bind(&[new_cid.clone().into(), sm.clone().into()])?,
            );
        }
    }

    // 3b. Perbarui `session_participants`
    let mut updated_part_ids: BTreeSet<String> = BTreeSet::new();
    for p in &ctx.participants {
        updated_part_ids.insert(p.member_id.clone());
        let custom_val: worker::wasm_bindgen::JsValue = match p.custom_amount {
            Some(ca) => d1_rupiah_js(ca)?,
            None => worker::wasm_bindgen::JsValue::NULL,
        };
        stmts.push(
            db.prepare(
                "INSERT INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi, custom_amount)
                 VALUES (?1, ?2, 'none', ?3, ?4, ?5)
                 ON CONFLICT(session_id, member_id) DO UPDATE SET
                   is_billed = excluded.is_billed,
                   weight_centi = excluded.weight_centi,
                   custom_amount = excluded.custom_amount",
            )
            .bind(&[
                sid.clone().into(),
                p.member_id.clone().into(),
                (if p.is_billed { 1i32 } else { 0i32 }).into(),
                (p.weight_centi as i32).into(),
                custom_val,
            ])?,
        );
    }
    for existing_mid in ctx.existing_bill_rows.keys() {
        if !updated_part_ids.contains(existing_mid) {
            stmts.push(
                db.prepare(
                    "UPDATE session_participants SET is_billed = 0 WHERE session_id = ?1 AND member_id = ?2",
                )
                .bind(&[sid.clone().into(), existing_mid.clone().into()])?,
            );
        }
    }

    // 3c. Sisipkan transaksi ledger `session_revision` (disimpan sebagai kind='session_issue', ref_type='session_revision') bila ada delta nominal
    let ledger_txn_id: Option<String> = if let Some(ref balanced_txn) = ctx.plan.ledger_txn {
        let tid = new_id("txn")?;
        stmts.push(
            db.prepare(
                "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, reason, created_by_user_id, sealed, created_at)
                 VALUES (?1, ?2, 'session_issue', 'session_revision', ?3, ?4, ?5, ?6, 0, ?7)",
            )
            .bind(&[
                tid.clone().into(),
                ctx.hdr.group_id.clone().into(),
                sid.clone().into(),
                idempotency_key.clone().into(),
                reason.into(),
                user.user_id.clone().into(),
                now_str.clone().into(),
            ])?,
        );
        for entry in balanced_txn.entries() {
            let eid = new_id("ent")?;
            stmts.push(
                db.prepare(
                    "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                )
                .bind(&[
                    eid.into(),
                    tid.clone().into(),
                    ctx.hdr.group_id.clone().into(),
                    entry.account.as_db_key().into(),
                    d1_rupiah_js(entry.amount)?,
                    now_str.clone().into(),
                ])?,
            );
        }
        stmts.push(
            db.prepare("UPDATE ledger_txns SET sealed = 1 WHERE id = ?1")
                .bind(&[tid.clone().into()])?,
        );
        Some(tid)
    } else {
        None
    };

    // 3d. Perbarui `bills` di tempat (jaga `id`, `bill_token`, `paid_amount`) atau sisipkan `Bill` baru untuk peserta tambahan
    for ms in &ctx.plan.member_states {
        if let Some(ex_bill) = ctx.existing_bill_rows.get(&ms.member_id) {
            if ms.new_is_billed {
                let st = ms.new_status.as_deref().unwrap_or("unpaid");
                stmts.push(
                    db.prepare(
                        "UPDATE bills
                         SET share = ?1, credit_applied = ?2, amount_due = ?3, status = ?4
                         WHERE id = ?5",
                    )
                    .bind(&[
                        d1_rupiah_js(ms.new_share)?,
                        d1_rupiah_js(ms.new_credit_applied)?,
                        d1_rupiah_js(ms.new_amount_due)?,
                        st.into(),
                        ex_bill.id.clone().into(),
                    ])?,
                );
            } else if ex_bill.status != "void" {
                stmts.push(
                    db.prepare(
                        "UPDATE bills
                         SET share = 0, credit_applied = 0, amount_due = 0, status = 'void'
                         WHERE id = ?1",
                    )
                    .bind(&[ex_bill.id.clone().into()])?,
                );
            }
        } else if ms.new_is_billed {
            let bid = new_id("bil")?;
            let btok = random_token_b64url(24)?;
            let st = ms.new_status.as_deref().unwrap_or("unpaid");
            stmts.push(
                db.prepare(
                    "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, paid_amount, fifo_credit_applied, status, bill_token, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, 0, ?7, ?8, ?9)",
                )
                .bind(&[
                    bid.into(),
                    sid.clone().into(),
                    ms.member_id.clone().into(),
                    d1_rupiah_js(ms.new_share)?,
                    d1_rupiah_js(ms.new_credit_applied)?,
                    d1_rupiah_js(ms.new_amount_due)?,
                    st.into(),
                    btok.into(),
                    now_str.clone().into(),
                ])?,
            );
        }
    }

    // 3e. Rekonsiliasi FIFO atomik: tarik balik alokasi lama + terapkan alokasi baru + sinkronkan status sesi terdampak
    let mut touched_other_sessions: BTreeSet<String> = BTreeSet::new();
    for alloc in &ctx.old_active_fifo {
        stmts.push(
            db.prepare("UPDATE bill_credit_allocations SET reverted_at = ?1 WHERE id = ?2")
                .bind(&[now_str.clone().into(), alloc.id.clone().into()])?,
        );
        stmts.push(
            db.prepare(
                "UPDATE bills
                 SET fifo_credit_applied = MAX(0, fifo_credit_applied - ?1),
                     status = CASE
                         WHEN status = 'void' THEN 'void'
                         WHEN amount_due = 0 OR paid_amount + MAX(0, fifo_credit_applied - ?1) >= amount_due THEN 'paid'
                         WHEN paid_amount + MAX(0, fifo_credit_applied - ?1) > 0 THEN 'partial'
                         ELSE 'unpaid'
                     END
                 WHERE id = ?2",
            )
            .bind(&[d1_rupiah_js(alloc.amount)?, alloc.target_bill_id.clone().into()])?,
        );
        touched_other_sessions.insert(alloc.target_session_id.clone());
    }

    for (target_bill_id, target_sid, _, alloc_amount) in &ctx.new_fifo_ops {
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
                         WHEN status = 'void' THEN 'void'
                         WHEN paid_amount + fifo_credit_applied + ?1 >= amount_due THEN 'paid'
                         ELSE 'partial'
                     END
                 WHERE id = ?2",
            )
            .bind(&[d1_rupiah_js(*alloc_amount)?, target_bill_id.clone().into()])?,
        );
        touched_other_sessions.insert(target_sid.clone());
    }

    for other_sid in touched_other_sessions {
        stmts.push(
            db.prepare(
                "UPDATE sessions
                 SET status = CASE
                     WHEN EXISTS (SELECT 1 FROM bills WHERE session_id = ?1 AND status IN ('unpaid', 'partial')) THEN 'billed'
                     ELSE 'settled'
                 END,
                 rsvp_version = rsvp_version + 1
                 WHERE id = ?1 AND status IN ('billed', 'settled')",
            )
            .bind(&[other_sid.into()])?,
        );
    }

    // 3f. Catat riwayat `session_revisions` & `session_revision_member_deltas`
    let ledger_txn_val: worker::wasm_bindgen::JsValue = match &ledger_txn_id {
        Some(tid) => tid.clone().into(),
        None => worker::wasm_bindgen::JsValue::NULL,
    };
    stmts.push(
        db.prepare(
            "INSERT INTO session_revisions (id, session_id, revision_no, reason, ledger_txn_id, prev_total_cost, new_total_cost, kas_delta_change, idempotency_key, created_by_user_id, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
        )
        .bind(&[
            rev_id.clone().into(),
            sid.clone().into(),
            (next_rev_no as i32).into(),
            reason.into(),
            ledger_txn_val,
            d1_rupiah_js(ctx.prev_total_cost)?,
            d1_rupiah_js(ctx.plan.preview.total_cost)?,
            d1_rupiah_js(ctx.plan.delta_kas)?,
            idempotency_key.into(),
            user.user_id.into(),
            now_str.clone().into(),
        ])?,
    );

    for ms in &ctx.plan.member_states {
        let did = new_id("rvd")?;
        let prev_st: worker::wasm_bindgen::JsValue = match &ms.prev_status {
            Some(s) => s.clone().into(),
            None => worker::wasm_bindgen::JsValue::NULL,
        };
        let new_st: worker::wasm_bindgen::JsValue = match &ms.new_status {
            Some(s) => s.clone().into(),
            None => worker::wasm_bindgen::JsValue::NULL,
        };
        stmts.push(
            db.prepare(
                "INSERT INTO session_revision_member_deltas (id, revision_id, member_id, prev_is_billed, new_is_billed, prev_share, new_share, prev_talangan, new_talangan, prev_status, new_status)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            )
            .bind(&[
                did.into(),
                rev_id.clone().into(),
                ms.member_id.clone().into(),
                (if ms.prev_is_billed { 1i32 } else { 0i32 }).into(),
                (if ms.new_is_billed { 1i32 } else { 0i32 }).into(),
                d1_rupiah_js(ms.prev_share)?,
                d1_rupiah_js(ms.new_share)?,
                d1_rupiah_js(ms.prev_talangan)?,
                d1_rupiah_js(ms.new_talangan)?,
                prev_st,
                new_st,
            ])?,
        );
    }

    // 3g. Perbarui header sesi (`status`, `revision_count`, `last_revised_at`, `rsvp_version`)
    stmts.push(
        db.prepare(
            "UPDATE sessions
             SET status = ?1, revision_count = ?2, last_revised_at = ?3, rsvp_version = rsvp_version + 1
             WHERE id = ?4",
        )
        .bind(&[
            ctx.plan.next_session_status.clone().into(),
            (next_rev_no as i32).into(),
            now_str.into(),
            sid.clone().into(),
        ])?,
    );

    db.batch(stmts).await?;

    Ok(ok_json(json!({
        "revision_id": rev_id,
        "revision_no": next_rev_no,
        "ledger_txn_id": ledger_txn_id,
        "has_ledger_changes": ledger_txn_id.is_some(),
        "session_id": sid,
        "status": ctx.plan.next_session_status,
        "delta_kas": ctx.plan.delta_kas,
        "reverted_fifo_count": ctx.old_active_fifo.len(),
        "applied_fifo_count": ctx.new_fifo_ops.len(),
    })))
}
