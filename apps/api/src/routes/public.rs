//! Endpoint Publik Tanpa Login & Bebas PII:
//! - `GET /api/public/bills/:bill_token` (`PP-PAY-04`)
//! - `GET /api/public/share/:share_token` (`PP-LDG-03`)

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::Env;

use crate::{
    error::{ok_json, ApiError},
    routes::{
        groups::PaymentInstructions,
        ledger::{compute_group_balances, load_group_ledger_history},
    },
};

fn apply_public_privacy_headers(resp: &mut Response) {
    resp.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    resp.headers_mut().insert(
        header::HeaderName::from_static("x-robots-tag"),
        HeaderValue::from_static("noindex, nofollow"),
    );
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-store"),
    );
}

#[derive(Deserialize)]
struct PublicBillRow {
    bill_id: String,
    session_id: String,
    group_id: String,
    group_name: String,
    group_status: String,
    rounding_unit: i64,
    payment_instructions_json: Option<String>,
    session_title: String,
    starts_at: String,
    ends_at: Option<String>,
    session_status: String,
    revision_count: i64,
    last_revised_at: Option<String>,
    member_id: String,
    display_name: String,
    share: i64,
    credit_applied: i64,
    amount_due: i64,
    paid_amount: i64,
    fifo_credit_applied: i64,
    status: String,
    custom_amount: Option<i64>,
    weight_centi: Option<i64>,
}

#[derive(Deserialize, Serialize)]
struct PublicCostItemRow {
    id: String,
    category: String,
    label: String,
    quantity: i64,
    unit_price: i64,
    total_amount: i64,
    paid_by_name: String,
    scope: String,
    notes: Option<String>,
}

#[derive(Deserialize)]
struct SubsetRow {
    cost_item_id: String,
    member_id: String,
}

#[derive(Deserialize, Serialize)]
struct PublicBillPaymentRow {
    id: String,
    amount: i64,
    method: String,
    paid_at: String,
    notes: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct PublicBillRevisionRow {
    revision_no: i64,
    reason: String,
    created_at: String,
    prev_is_billed: i64,
    new_is_billed: i64,
    prev_share: i64,
    new_share: i64,
    prev_talangan: i64,
    new_talangan: i64,
    prev_status: Option<String>,
    new_status: Option<String>,
}

#[derive(Deserialize)]
struct MemberBalanceRow {
    balance: i64,
}

/// `GET /api/public/bills/:bill_token` — halaman tagihan pribadi tanpa login & bebas PII anggota lain (`PP-PAY-04`).
#[worker::send]
pub async fn get_public_bill(
    State(env): State<Arc<Env>>,
    Path(bill_token): Path<String>,
) -> Result<Response, ApiError> {
    let db = env.d1("DB")?;

    let row: Option<PublicBillRow> = db
        .prepare(
            "SELECT b.id AS bill_id, b.session_id, s.group_id, g.name AS group_name,
                    g.status AS group_status, g.rounding_unit, g.payment_instructions_json,
                    s.title AS session_title, s.starts_at, s.ends_at, s.status AS session_status,
                    s.revision_count, s.last_revised_at,
                    b.member_id, gm.display_name, b.share, b.credit_applied, b.amount_due,
                    b.paid_amount, b.fifo_credit_applied, b.status,
                    sp.custom_amount, sp.weight_centi
             FROM bills b
             JOIN sessions s ON s.id = b.session_id
             JOIN groups g ON g.id = s.group_id
             JOIN group_members gm ON gm.id = b.member_id
             LEFT JOIN session_participants sp
               ON sp.session_id = b.session_id AND sp.member_id = b.member_id
             WHERE b.bill_token = ?1
             LIMIT 1",
        )
        .bind(&[bill_token.into()])?
        .first(None)
        .await?;

    let Some(bill) = row else {
        return Err(ApiError::not_found("Tautan tagihan tidak ditemukan."));
    };
    if bill.group_status != "active" {
        return Err(ApiError::not_found("Grup ini sudah diarsipkan."));
    }

    // Ambil pos biaya sesi (hanya display_name penalang, NOL PII)
    let all_costs: Vec<PublicCostItemRow> = db
        .prepare(
            "SELECT ci.id, ci.category, ci.label, ci.quantity, ci.unit_price, ci.total_amount,
                    gm.display_name AS paid_by_name, ci.scope, ci.notes
             FROM cost_items ci
             JOIN group_members gm ON gm.id = ci.paid_by_member_id
             WHERE ci.session_id = ?1
             ORDER BY ci.created_at ASC",
        )
        .bind(&[bill.session_id.clone().into()])?
        .all()
        .await?
        .results()?;

    let subset_rows: Vec<SubsetRow> = db
        .prepare(
            "SELECT cim.cost_item_id, cim.member_id
             FROM cost_item_members cim
             JOIN cost_items ci ON ci.id = cim.cost_item_id
             WHERE ci.session_id = ?1",
        )
        .bind(&[bill.session_id.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut subset_map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for s in subset_rows {
        subset_map
            .entry(s.cost_item_id)
            .or_default()
            .insert(s.member_id);
    }

    let is_custom = bill.custom_amount.is_some();
    let borne_items: Vec<serde_json::Value> = all_costs
        .iter()
        .filter(|c| {
            if is_custom {
                true
            } else if c.scope == "all" {
                true
            } else {
                subset_map
                    .get(&c.id)
                    .map(|set| set.contains(&bill.member_id))
                    .unwrap_or(false)
            }
        })
        .map(|c| {
            json!({
                "id": c.id,
                "category": c.category,
                "label": c.label,
                "quantity": c.quantity,
                "unit_price": c.unit_price,
                "total_amount": c.total_amount,
                "paid_by_name": c.paid_by_name,
                "scope": c.scope,
                "notes": c.notes,
            })
        })
        .collect();

    // Riwayat cicilan aktif (non-reversed) untuk tagihan ini
    let payments: Vec<PublicBillPaymentRow> = db
        .prepare(
            "SELECT id, amount, method, paid_at, notes
             FROM payments
             WHERE bill_id = ?1 AND reversed_by_txn_id IS NULL
             ORDER BY paid_at ASC, created_at ASC",
        )
        .bind(&[bill.bill_id.clone().into()])?
        .all()
        .await?
        .results()?;

    let payment_instructions = bill
        .payment_instructions_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<PaymentInstructions>(s).ok());

    let total_session_cost: i64 = all_costs.iter().map(|c| c.total_amount).sum();
    let covered = bill.paid_amount + bill.fifo_credit_applied;
    let remaining_due = if bill.status == "void" {
        0
    } else {
        (bill.amount_due - covered).max(0)
    };

    // Riwayat revisi khusus pemilik tagihan ini (bebas PII anggota lain)
    let revision_rows: Vec<PublicBillRevisionRow> = if bill.revision_count > 0 {
        db.prepare(
            "SELECT sr.revision_no, sr.reason, sr.created_at,
                    COALESCE(d.prev_is_billed, 1) AS prev_is_billed,
                    COALESCE(d.new_is_billed, 1) AS new_is_billed,
                    COALESCE(d.prev_share, ?3) AS prev_share,
                    COALESCE(d.new_share, ?3) AS new_share,
                    COALESCE(d.prev_talangan, 0) AS prev_talangan,
                    COALESCE(d.new_talangan, 0) AS new_talangan,
                    d.prev_status, d.new_status
             FROM session_revisions sr
             LEFT JOIN session_revision_member_deltas d
               ON d.revision_id = sr.id AND d.member_id = ?2
             WHERE sr.session_id = ?1
             ORDER BY sr.revision_no DESC",
        )
        .bind(&[
            bill.session_id.clone().into(),
            bill.member_id.clone().into(),
            (bill.share as f64).into(),
        ])?
        .all()
        .await?
        .results()?
    } else {
        Vec::new()
    };

    let member_ledger_balance: i64 = db
        .prepare(
            "SELECT COALESCE(SUM(amount), 0) AS balance
             FROM ledger_entries
             WHERE group_id = ?1 AND account = ?2",
        )
        .bind(&[
            bill.group_id.clone().into(),
            format!("member:{}", bill.member_id).into(),
        ])?
        .first::<MemberBalanceRow>(None)
        .await?
        .map(|r| r.balance)
        .unwrap_or(0);

    let revision_history: Vec<serde_json::Value> = revision_rows
        .iter()
        .map(|r| {
            json!({
                "revision_no": r.revision_no,
                "reason": r.reason,
                "created_at": r.created_at,
                "prev_is_billed": r.prev_is_billed == 1,
                "new_is_billed": r.new_is_billed == 1,
                "prev_share": r.prev_share,
                "new_share": r.new_share,
                "share_delta": r.new_share - r.prev_share,
                "prev_talangan": r.prev_talangan,
                "new_talangan": r.new_talangan,
                "prev_status": r.prev_status,
                "new_status": r.new_status,
            })
        })
        .collect();
    let latest_revision = revision_history.first().cloned();

    // Catat kunjungan tautan publik Bill tanpa PII (PP-REL-02)
    crate::routes::insights::record_public_link_view(&db, &bill.group_id, "bill").await;

    let payload = json!({
        "group_name": bill.group_name,
        "rounding_unit": bill.rounding_unit,
        "session_title": bill.session_title,
        "starts_at": bill.starts_at,
        "ends_at": bill.ends_at,
        "session_status": bill.session_status,
        "revision_count": bill.revision_count,
        "last_revised_at": bill.last_revised_at,
        "latest_revision": latest_revision,
        "revision_history": revision_history,
        "member_credit_balance": member_ledger_balance.max(0),
        "total_session_cost": total_session_cost,
        "bill": {
            "id": bill.bill_id,
            "display_name": bill.display_name,
            "share": bill.share,
            "credit_applied": bill.credit_applied,
            "amount_due": bill.amount_due,
            "paid_amount": bill.paid_amount,
            "fifo_credit_applied": bill.fifo_credit_applied,
            "remaining_due": remaining_due,
            "status": bill.status,
            "is_custom": is_custom,
            "weight_centi": bill.weight_centi.unwrap_or(100),
        },
        "cost_items": borne_items,
        "payments": payments,
        "payment_instructions": payment_instructions,
    });

    let mut resp = (StatusCode::OK, ok_json(payload)).into_response();
    apply_public_privacy_headers(&mut resp);
    Ok(resp)
}

#[derive(Deserialize)]
struct PublicGroupRow {
    id: String,
    name: String,
    template: String,
    status: String,
    rounding_unit: i64,
    payment_instructions_json: Option<String>,
}

#[derive(Deserialize)]
struct PublicSessionRow {
    id: String,
    title: String,
    starts_at: String,
    ends_at: Option<String>,
    target_budget: Option<i64>,
    status: String,
    revision_count: i64,
    last_revised_at: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct PublicSessionRevisionRow {
    session_id: String,
    revision_no: i64,
    reason: String,
    prev_total_cost: i64,
    new_total_cost: i64,
    created_at: String,
}

#[derive(Deserialize)]
struct PublicSessionCostRow {
    id: String,
    session_id: String,
    category: String,
    label: String,
    quantity: i64,
    unit_price: i64,
    total_amount: i64,
    paid_by_name: String,
    scope: String,
}

#[derive(Deserialize)]
struct PublicSessionBillRow {
    id: String,
    session_id: String,
    member_id: String,
    display_name: String,
    share: i64,
    credit_applied: i64,
    amount_due: i64,
    paid_amount: i64,
    fifo_credit_applied: i64,
    status: String,
    bill_token: String,
}

/// `GET /api/public/share/:share_token` — dasbor grup/sesi read-only + buku kas bebas PII (`PP-LDG-03`).
#[worker::send]
pub async fn get_public_share(
    State(env): State<Arc<Env>>,
    Path(share_token): Path<String>,
) -> Result<Response, ApiError> {
    let db = env.d1("DB")?;

    let grp: Option<PublicGroupRow> = db
        .prepare(
            "SELECT id, name, template, status, rounding_unit, payment_instructions_json
             FROM groups
             WHERE share_token = ?1 LIMIT 1",
        )
        .bind(&[share_token.into()])?
        .first(None)
        .await?;

    let Some(grp) = grp else {
        return Err(ApiError::not_found(
            "Tautan berbagi grup tidak ditemukan atau sudah direset.",
        ));
    };
    if grp.status != "active" {
        return Err(ApiError::not_found("Grup ini sudah diarsipkan."));
    }

    let balances = compute_group_balances(&db, &grp.id).await?;
    let ledger = load_group_ledger_history(&db, &grp.id, None, None, None, 30).await?;

    // Ambil maksimal 12 sesi terbaru (bebas PII)
    let sessions: Vec<PublicSessionRow> = db
        .prepare(
            "SELECT id, title, starts_at, ends_at, target_budget, status, revision_count, last_revised_at
             FROM sessions
             WHERE group_id = ?1
             ORDER BY starts_at DESC, created_at DESC
             LIMIT 12",
        )
        .bind(&[grp.id.clone().into()])?
        .all()
        .await?
        .results()?;

    let mut costs_by_session: BTreeMap<String, Vec<PublicSessionCostRow>> = BTreeMap::new();
    let mut bills_by_session: BTreeMap<String, Vec<PublicSessionBillRow>> = BTreeMap::new();
    let mut revisions_by_session: BTreeMap<String, Vec<PublicSessionRevisionRow>> = BTreeMap::new();

    if !sessions.is_empty() {
        let placeholders: Vec<String> = (1..=sessions.len()).map(|i| format!("?{i}")).collect();
        let binds: Vec<worker::wasm_bindgen::JsValue> =
            sessions.iter().map(|s| s.id.clone().into()).collect();

        let cost_sql = format!(
            "SELECT ci.id, ci.session_id, ci.category, ci.label, ci.quantity, ci.unit_price,
                    ci.total_amount, gm.display_name AS paid_by_name, ci.scope
             FROM cost_items ci
             JOIN group_members gm ON gm.id = ci.paid_by_member_id
             WHERE ci.session_id IN ({})
             ORDER BY ci.created_at ASC",
            placeholders.join(", ")
        );
        let cost_rows: Vec<PublicSessionCostRow> = db
            .prepare(&cost_sql)
            .bind(&binds)?
            .all()
            .await?
            .results()?;
        for c in cost_rows {
            costs_by_session.entry(c.session_id.clone()).or_default().push(c);
        }

        let bill_sql = format!(
            "SELECT b.id, b.session_id, b.member_id, gm.display_name, b.share,
                    b.credit_applied, b.amount_due, b.paid_amount, b.fifo_credit_applied,
                    b.status, b.bill_token
             FROM bills b
             JOIN group_members gm ON gm.id = b.member_id
             WHERE b.session_id IN ({}) AND b.status != 'void'
             ORDER BY gm.display_name ASC",
            placeholders.join(", ")
        );
        let bill_rows: Vec<PublicSessionBillRow> = db
            .prepare(&bill_sql)
            .bind(&binds)?
            .all()
            .await?
            .results()?;
        for b in bill_rows {
            bills_by_session.entry(b.session_id.clone()).or_default().push(b);
        }

        let rev_sql = format!(
            "SELECT session_id, revision_no, reason, prev_total_cost, new_total_cost, created_at
             FROM session_revisions
             WHERE session_id IN ({})
             ORDER BY revision_no DESC",
            placeholders.join(", ")
        );
        let rev_rows: Vec<PublicSessionRevisionRow> = db
            .prepare(&rev_sql)
            .bind(&binds)?
            .all()
            .await?
            .results()?;
        for r in rev_rows {
            revisions_by_session.entry(r.session_id.clone()).or_default().push(r);
        }
    }

    let session_items: Vec<serde_json::Value> = sessions
        .into_iter()
        .map(|s| {
            let costs = costs_by_session.remove(&s.id).unwrap_or_default();
            let bills = bills_by_session.remove(&s.id).unwrap_or_default();
            let revisions = revisions_by_session.remove(&s.id).unwrap_or_default();
            let total_cost: i64 = costs.iter().map(|c| c.total_amount).sum();
            let mut category_totals: BTreeMap<String, i64> = BTreeMap::new();
            for c in &costs {
                *category_totals.entry(c.category.clone()).or_insert(0) += c.total_amount;
            }
            let paid_count = bills.iter().filter(|b| b.status == "paid").count();
            let billed_count = bills.len();

            json!({
                "id": s.id,
                "title": s.title,
                "starts_at": s.starts_at,
                "ends_at": s.ends_at,
                "target_budget": s.target_budget,
                "status": s.status,
                "revision_count": s.revision_count,
                "last_revised_at": s.last_revised_at,
                "revisions": revisions.into_iter().map(|r| json!({
                    "revision_no": r.revision_no,
                    "reason": r.reason,
                    "prev_total_cost": r.prev_total_cost,
                    "new_total_cost": r.new_total_cost,
                    "created_at": r.created_at,
                })).collect::<Vec<_>>(),
                "total_cost": total_cost,
                "category_totals": category_totals,
                "billed_count": billed_count,
                "paid_count": paid_count,
                "cost_items": costs.into_iter().map(|c| json!({
                    "id": c.id,
                    "category": c.category,
                    "label": c.label,
                    "quantity": c.quantity,
                    "unit_price": c.unit_price,
                    "total_amount": c.total_amount,
                    "paid_by_name": c.paid_by_name,
                    "scope": c.scope,
                })).collect::<Vec<_>>(),
                "bills": bills.into_iter().map(|b| {
                    let remaining = (b.amount_due - b.paid_amount - b.fifo_credit_applied).max(0);
                    json!({
                        "id": b.id,
                        "member_id": b.member_id,
                        "display_name": b.display_name,
                        "share": b.share,
                        "credit_applied": b.credit_applied,
                        "amount_due": b.amount_due,
                        "paid_amount": b.paid_amount,
                        "fifo_credit_applied": b.fifo_credit_applied,
                        "remaining_due": remaining,
                        "status": b.status,
                        "bill_token": b.bill_token,
                    })
                }).collect::<Vec<_>>(),
            })
        })
        .collect();

    let payment_instructions = grp
        .payment_instructions_json
        .as_deref()
        .and_then(|s| serde_json::from_str::<PaymentInstructions>(s).ok());

    // Catat kunjungan tautan publik Share Link tanpa PII (PP-REL-02)
    crate::routes::insights::record_public_link_view(&db, &grp.id, "share").await;

    let payload = json!({
        "group": {
            "name": grp.name,
            "template": grp.template,
            "rounding_unit": grp.rounding_unit,
            "payment_instructions": payment_instructions,
        },
        "balances": {
            "kas_balance": balances.kas_balance,
            "treasury_balance": balances.treasury_balance,
            "total_to_reimburse": balances.total_to_reimburse,
            "total_open_bills": balances.total_open_bills,
            "members": balances.members,
        },
        "sessions": session_items,
        "ledger": ledger.items,
    });

    let mut resp = (StatusCode::OK, ok_json(payload)).into_response();
    apply_public_privacy_headers(&mut resp);
    Ok(resp)
}
