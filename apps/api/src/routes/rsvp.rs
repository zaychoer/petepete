//! Endpoint Publik RSVP Web (`/api/public/rsvp/:rsvp_token`) tanpa login & 100% bebas PII (`PP-SES-04`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::Env;

use crate::{
    db::{new_id, now_iso8601_utc},
    error::{ok_json, ApiError},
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
struct PublicRsvpSessionRow {
    session_id: String,
    group_id: String,
    group_name: String,
    group_status: String,
    group_plan: String,
    title: String,
    starts_at: String,
    ends_at: Option<String>,
    status: String,
}

#[derive(Deserialize, Serialize)]
pub struct PublicRsvpMemberRow {
    pub member_id: String,
    pub display_name: String,
    pub role: String,
    pub rsvp: String,
}

/// `GET /api/public/rsvp/:rsvp_token` — baca daftar RSVP tanpa PII (aman terhadap crawler WhatsApp).
#[worker::send]
pub async fn get_public_rsvp(
    State(env): State<Arc<Env>>,
    Path(rsvp_token): Path<String>,
) -> Result<Response, ApiError> {
    let db = env.d1("DB")?;

    let sess: Option<PublicRsvpSessionRow> = db
        .prepare(
            "SELECT s.id AS session_id, s.group_id, g.name AS group_name, g.status AS group_status,
                    g.plan AS group_plan, s.title, s.starts_at, s.ends_at, s.status
             FROM sessions s
             JOIN groups g ON g.id = s.group_id
             WHERE s.rsvp_token = ?1 LIMIT 1",
        )
        .bind(&[rsvp_token.into()])?
        .first(None)
        .await?;

    let Some(sess) = sess else {
        return Err(ApiError::not_found("Tautan RSVP tidak ditemukan atau sudah direset."));
    };
    if sess.group_status != "active" {
        return Err(ApiError::not_found("Grup ini sudah diarsipkan."));
    }

    // Hanya mengembalikan display_name & rsvp (NOL email, NOL nomor HP/WA!)
    let members: Vec<PublicRsvpMemberRow> = db
        .prepare(
            "SELECT gm.id AS member_id, gm.display_name, gm.role,
                    COALESCE(sp.rsvp, 'none') AS rsvp
             FROM group_members gm
             LEFT JOIN session_participants sp
               ON sp.member_id = gm.id AND sp.session_id = ?1
             WHERE gm.group_id = ?2 AND gm.is_active = 1
             ORDER BY CASE gm.role WHEN 'host' THEN 0 WHEN 'member' THEN 1 ELSE 2 END, gm.display_name ASC",
        )
        .bind(&[sess.session_id.clone().into(), sess.group_id.clone().into()])?
        .all()
        .await?
        .results()?;

    // Catat kunjungan tautan publik RSVP tanpa PII (PP-REL-02)
    crate::routes::insights::record_public_link_view(&db, &sess.group_id, "rsvp").await;

    let payload = json!({
        "group_name": sess.group_name,
        "session_title": sess.title,
        "starts_at": sess.starts_at,
        "ends_at": sess.ends_at,
        "status": sess.status,
        "read_only": sess.status != "draft",
        "members": members,
    });

    let mut resp = (StatusCode::OK, ok_json(payload)).into_response();
    apply_public_privacy_headers(&mut resp);
    Ok(resp)
}

#[derive(Deserialize)]
pub struct SubmitRsvpRequest {
    pub member_id: Option<String>,
    pub guest_name: Option<String>,
    /// `"yes"` | `"no"` | `"maybe"`
    pub rsvp: String,
}

/// `POST /api/public/rsvp/:rsvp_token` — kirim jawaban RSVP anggota atau tamu baru (`draft` only).
#[worker::send]
pub async fn post_public_rsvp(
    State(env): State<Arc<Env>>,
    Path(rsvp_token): Path<String>,
    Json(body): Json<SubmitRsvpRequest>,
) -> Result<Response, ApiError> {
    let rsvp = body.rsvp.trim();
    if !matches!(rsvp, "yes" | "no" | "maybe") {
        return Err(ApiError::bad_request(
            "INVALID_RSVP",
            "Jawaban RSVP harus 'yes' (Ikut), 'no' (Tidak), atau 'maybe' (Ragu).",
        ));
    }

    let db = env.d1("DB")?;
    let sess: Option<PublicRsvpSessionRow> = db
        .prepare(
            "SELECT s.id AS session_id, s.group_id, g.name AS group_name, g.status AS group_status,
                    g.plan AS group_plan, s.title, s.starts_at, s.ends_at, s.status
             FROM sessions s
             JOIN groups g ON g.id = s.group_id
             WHERE s.rsvp_token = ?1 LIMIT 1",
        )
        .bind(&[rsvp_token.into()])?
        .first(None)
        .await?;

    let Some(sess) = sess else {
        return Err(ApiError::not_found("Tautan RSVP tidak ditemukan atau sudah direset."));
    };
    if sess.group_status != "active" {
        return Err(ApiError::not_found("Grup ini sudah diarsipkan."));
    }
    if sess.status != "draft" {
        return Err(ApiError::conflict(
            "RSVP_CLOSED",
            "Sesi sudah ditagih — RSVP sudah ditutup.",
            None,
        ));
    }

    let is_billed: i32 = if rsvp == "yes" { 1 } else { 0 };
    let now_str = now_iso8601_utc();

    let chosen_member_id = if let Some(mid) = body
        .member_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        #[derive(Deserialize)]
        struct MemberWeightRow {
            default_weight_centi: i64,
        }
        let m: Option<MemberWeightRow> = db
            .prepare(
                "SELECT default_weight_centi FROM group_members
                 WHERE id = ?1 AND group_id = ?2 AND is_active = 1 LIMIT 1",
            )
            .bind(&[mid.into(), sess.group_id.clone().into()])?
            .first(None)
            .await?;
        let Some(m) = m else {
            return Err(ApiError::bad_request(
                "MEMBER_NOT_FOUND",
                "Nama anggota tidak ditemukan di grup ini.",
            ));
        };

        db.batch(vec![
            db.prepare(
                "INSERT INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(session_id, member_id) DO UPDATE SET
                     rsvp = excluded.rsvp,
                     is_billed = excluded.is_billed",
            )
            .bind(&[
                sess.session_id.clone().into(),
                mid.into(),
                rsvp.into(),
                is_billed.into(),
                (m.default_weight_centi.max(1) as i32).into(),
            ])?,
            db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
                .bind(&[sess.session_id.clone().into()])?,
        ])
        .await?;
        mid.to_string()
    } else if let Some(gname) = body
        .guest_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        if gname.chars().count() > 60 {
            return Err(ApiError::bad_request(
                "INVALID_GUEST_NAME",
                "Nama tamu maksimal 60 karakter.",
            ));
        }

        // Batas pengaman anti-spam tamu baru per sesi (maks 60 peserta per sesi via publik)
        #[derive(Deserialize)]
        struct CountRow {
            cnt: i64,
        }
        let current_count: i64 = db
            .prepare("SELECT COUNT(*) AS cnt FROM session_participants WHERE session_id = ?1")
            .bind(&[sess.session_id.clone().into()])?
            .first::<CountRow>(None)
            .await?
            .map(|r| r.cnt)
            .unwrap_or(0);
        let quota_settings = crate::routes::insights::load_plan_quota_settings(&db).await;
        let max_cap = if sess.group_plan == "pro" {
            quota_settings.pro_max_participants_per_session
        } else {
            quota_settings.free_max_participants_per_session
        };
        if current_count >= max_cap {
            return Err(ApiError::too_many_requests(
                "SESSION_PARTICIPANT_CAP",
                format!(
                    "Daftar peserta sesi ini sudah penuh (maks {max_cap} peserta). Hubungi Host untuk pendaftaran manual."
                ),
                None,
            ));
        }

        let new_guest_id = new_id("mem")?;
        db.batch(vec![
            db.prepare(
                "INSERT INTO group_members (id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at)
                 VALUES (?1, ?2, NULL, ?3, NULL, 'guest', 100, 1, ?4)",
            )
            .bind(&[
                new_guest_id.clone().into(),
                sess.group_id.into(),
                gname.into(),
                now_str.into(),
            ])?,
            db.prepare(
                "INSERT INTO session_participants (session_id, member_id, rsvp, is_billed, weight_centi)
                 VALUES (?1, ?2, ?3, ?4, 100)",
            )
            .bind(&[
                sess.session_id.clone().into(),
                new_guest_id.clone().into(),
                rsvp.into(),
                is_billed.into(),
            ])?,
            db.prepare("UPDATE sessions SET rsvp_version = rsvp_version + 1 WHERE id = ?1")
                .bind(&[sess.session_id.clone().into()])?,
        ])
        .await?;
        new_guest_id
    } else {
        return Err(ApiError::bad_request(
            "MISSING_PARTICIPANT",
            "Pilih nama Anda dari daftar atau ketik nama tamu baru.",
        ));
    };

    let mut resp = (
        StatusCode::OK,
        ok_json(json!({
            "saved": true,
            "member_id": chosen_member_id,
            "rsvp": rsvp,
        })),
    )
        .into_response();
    apply_public_privacy_headers(&mut resp);
    Ok(resp)
}
