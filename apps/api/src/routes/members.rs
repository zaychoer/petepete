//! Manajemen Anggota & Tamu Grup (`PP-GRP-02`).

use std::sync::Arc;

use axum::{
    extract::{Path, State},
    http::HeaderMap,
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::Env;

use crate::{
    authz::{require_auth_user, require_csrf_origin, require_group_host},
    db::{new_id, now_iso8601_utc},
    error::{ok_json, ApiEnvelope, ApiError},
};

/// Normalisasi nomor WhatsApp Indonesia ke format `628...` (hanya disimpan privat untuk Host).
pub fn normalize_wa_phone(raw: &str) -> Option<String> {
    let digits: String = raw.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 9 || digits.len() > 15 {
        return None;
    }
    if let Some(rest) = digits.strip_prefix('0') {
        Some(format!("62{rest}"))
    } else if digits.starts_with("62") {
        Some(digits)
    } else {
        Some(digits)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct MemberResponse {
    pub id: String,
    pub group_id: String,
    pub user_id: Option<String>,
    pub display_name: String,
    pub phone: Option<String>,
    pub role: String,
    pub default_weight_centi: i64,
    pub is_active: i64,
    pub created_at: String,
}

/// `GET /api/groups/:gid/members` — daftar anggota & tamu grup (Host-only, termasuk nomor WA privat).
#[worker::send]
pub async fn list_members(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
) -> Result<Json<ApiEnvelope<Vec<MemberResponse>>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let rows: Vec<MemberResponse> = db
        .prepare(
            "SELECT id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at
             FROM group_members
             WHERE group_id = ?1
             ORDER BY CASE role WHEN 'host' THEN 0 WHEN 'member' THEN 1 ELSE 2 END, display_name ASC",
        )
        .bind(&[gid.into()])?
        .all()
        .await?
        .results()?;

    Ok(ok_json(rows))
}

#[derive(Deserialize)]
pub struct CreateMemberRequest {
    pub display_name: String,
    pub phone: Option<String>,
    /// `"member"` (default) atau `"guest"` (tamu cukup nama, nomor WA opsional).
    pub role: Option<String>,
    pub default_weight_centi: Option<i64>,
}

/// `POST /api/groups/:gid/members` — tambah Anggota atau Tamu baru.
#[worker::send]
pub async fn create_member(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path(gid): Path<String>,
    Json(body): Json<CreateMemberRequest>,
) -> Result<Json<ApiEnvelope<MemberResponse>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let display_name = body.display_name.trim();
    if display_name.is_empty() || display_name.chars().count() > 60 {
        return Err(ApiError::bad_request(
            "INVALID_DISPLAY_NAME",
            "Nama anggota/tamu wajib diisi (maksimal 60 karakter).",
        ));
    }

    let role = body.role.as_deref().unwrap_or("member");
    if role != "member" && role != "guest" {
        return Err(ApiError::bad_request(
            "INVALID_ROLE",
            "Peran anggota baru harus 'member' atau 'guest'.",
        ));
    }

    let weight_centi = body.default_weight_centi.unwrap_or(100);
    if !(1..=10_000).contains(&weight_centi) {
        return Err(ApiError::bad_request(
            "INVALID_WEIGHT",
            "Bobot porsi minimal 0,01× (1) dan maksimal 100× (10000).",
        ));
    }

    let phone = match body.phone.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(raw) => Some(normalize_wa_phone(raw).ok_or_else(|| {
            ApiError::bad_request(
                "INVALID_PHONE",
                "Format nomor WhatsApp tidak valid (9–15 digit, mis. 0812... atau 62812...).",
            )
        })?),
        None => None,
    };

    let member_id = new_id("mem")?;
    let now_str = now_iso8601_utc();
    let phone_val: worker::wasm_bindgen::JsValue = match &phone {
        Some(p) => p.clone().into(),
        None => worker::wasm_bindgen::JsValue::NULL,
    };

    db.prepare(
        "INSERT INTO group_members (id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at)
         VALUES (?1, ?2, NULL, ?3, ?4, ?5, ?6, 1, ?7)",
    )
    .bind(&[
        member_id.clone().into(),
        gid.clone().into(),
        display_name.into(),
        phone_val,
        role.into(),
        (weight_centi as i32).into(),
        now_str.clone().into(),
    ])?
    .run()
    .await?;

    Ok(ok_json(MemberResponse {
        id: member_id,
        group_id: gid,
        user_id: None,
        display_name: display_name.to_string(),
        phone,
        role: role.to_string(),
        default_weight_centi: weight_centi,
        is_active: 1,
        created_at: now_str,
    }))
}

#[derive(Deserialize)]
pub struct PatchMemberRequest {
    pub display_name: Option<String>,
    /// `Some("")` menghapus nomor WA; `None` tidak mengubah.
    pub phone: Option<String>,
    pub role: Option<String>,
    pub default_weight_centi: Option<i64>,
    pub is_active: Option<bool>,
}

/// `PATCH /api/groups/:gid/members/:mid` — ubah detail anggota/tamu.
#[worker::send]
pub async fn patch_member(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((gid, mid)): Path<(String, String)>,
    Json(body): Json<PatchMemberRequest>,
) -> Result<Json<ApiEnvelope<MemberResponse>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let existing: MemberResponse = db
        .prepare(
            "SELECT id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at
             FROM group_members WHERE id = ?1 AND group_id = ?2 LIMIT 1",
        )
        .bind(&[mid.clone().into(), gid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Anggota tidak ditemukan di grup ini."))?;

    let mut stmts = Vec::new();

    if let Some(ref raw_name) = body.display_name {
        let name = raw_name.trim();
        if name.is_empty() || name.chars().count() > 60 {
            return Err(ApiError::bad_request(
                "INVALID_DISPLAY_NAME",
                "Nama anggota/tamu wajib diisi (maksimal 60 karakter).",
            ));
        }
        stmts.push(
            db.prepare("UPDATE group_members SET display_name = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[name.into(), mid.clone().into(), gid.clone().into()])?,
        );
    }

    if let Some(ref raw_phone) = body.phone {
        let trimmed = raw_phone.trim();
        let phone_val: worker::wasm_bindgen::JsValue = if trimmed.is_empty() {
            worker::wasm_bindgen::JsValue::NULL
        } else {
            let norm = normalize_wa_phone(trimmed).ok_or_else(|| {
                ApiError::bad_request(
                    "INVALID_PHONE",
                    "Format nomor WhatsApp tidak valid.",
                )
            })?;
            norm.into()
        };
        stmts.push(
            db.prepare("UPDATE group_members SET phone = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[phone_val, mid.clone().into(), gid.clone().into()])?,
        );
    }

    if let Some(ref role) = body.role {
        if existing.role == "host" {
            return Err(ApiError::bad_request(
                "CANNOT_DEMOTE_HOST",
                "Peran Host grup tidak dapat diubah.",
            ));
        }
        if role != "member" && role != "guest" {
            return Err(ApiError::bad_request(
                "INVALID_ROLE",
                "Peran hanya boleh 'member' atau 'guest'.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE group_members SET role = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[role.as_str().into(), mid.clone().into(), gid.clone().into()])?,
        );
    }

    if let Some(wc) = body.default_weight_centi {
        if !(1..=10_000).contains(&wc) {
            return Err(ApiError::bad_request(
                "INVALID_WEIGHT",
                "Bobot porsi harus antara 0,01× (1) sampai 100× (10000).",
            ));
        }
        stmts.push(
            db.prepare(
                "UPDATE group_members SET default_weight_centi = ?1 WHERE id = ?2 AND group_id = ?3",
            )
            .bind(&[(wc as i32).into(), mid.clone().into(), gid.clone().into()])?,
        );
    }

    if let Some(active) = body.is_active {
        if existing.role == "host" && !active {
            return Err(ApiError::bad_request(
                "CANNOT_DEACTIVATE_HOST",
                "Host grup tidak dapat dinonaktifkan.",
            ));
        }
        stmts.push(
            db.prepare("UPDATE group_members SET is_active = ?1 WHERE id = ?2 AND group_id = ?3")
                .bind(&[(if active { 1i32 } else { 0i32 }).into(), mid.clone().into(), gid.clone().into()])?,
        );
    }

    if !stmts.is_empty() {
        db.batch(stmts).await?;
    }

    let updated: MemberResponse = db
        .prepare(
            "SELECT id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at
             FROM group_members WHERE id = ?1 AND group_id = ?2 LIMIT 1",
        )
        .bind(&[mid.into(), gid.into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Anggota tidak ditemukan."))?;

    Ok(ok_json(updated))
}

#[derive(Deserialize)]
struct RefCountRow {
    cnt: i64,
}

/// `DELETE /api/groups/:gid/members/:mid` — nonaktifkan (jika sudah pernah dipakai) atau hapus jika belum pernah dipakai.
#[worker::send]
pub async fn delete_member(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Path((gid, mid)): Path<(String, String)>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;
    let _ = require_group_host(&db, &user.user_id, &gid).await?;

    let existing: MemberResponse = db
        .prepare(
            "SELECT id, group_id, user_id, display_name, phone, role, default_weight_centi, is_active, created_at
             FROM group_members WHERE id = ?1 AND group_id = ?2 LIMIT 1",
        )
        .bind(&[mid.clone().into(), gid.clone().into()])?
        .first(None)
        .await?
        .ok_or_else(|| ApiError::not_found("Anggota tidak ditemukan di grup ini."))?;

    if existing.role == "host" {
        return Err(ApiError::bad_request(
            "CANNOT_DELETE_HOST",
            "Host grup tidak dapat dihapus dari daftar anggota.",
        ));
    }

    let refs: i64 = db
        .prepare(
            "SELECT (
                (SELECT COUNT(*) FROM session_participants WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM cost_items WHERE paid_by_member_id = ?1)
              + (SELECT COUNT(*) FROM bills WHERE member_id = ?1)
              + (SELECT COUNT(*) FROM payments WHERE member_id = ?1)
             ) AS cnt",
        )
        .bind(&[mid.clone().into()])?
        .first::<RefCountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    if refs > 0 {
        db.prepare("UPDATE group_members SET is_active = 0 WHERE id = ?1 AND group_id = ?2")
            .bind(&[mid.into(), gid.into()])?
            .run()
            .await?;
        Ok(ok_json(json!({ "deleted": false, "deactivated": true })))
    } else {
        db.prepare("DELETE FROM group_members WHERE id = ?1 AND group_id = ?2")
            .bind(&[mid.into(), gid.into()])?
            .run()
            .await?;
        Ok(ok_json(json!({ "deleted": true, "deactivated": false })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_indonesian_whatsapp_numbers() {
        assert_eq!(
            normalize_wa_phone("0812-3456-7890"),
            Some("6281234567890".to_string())
        );
        assert_eq!(
            normalize_wa_phone("+62 813 9876 5432"),
            Some("6281398765432".to_string())
        );
        assert_eq!(normalize_wa_phone("123"), None);
    }
}
