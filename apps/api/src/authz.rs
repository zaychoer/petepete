//! Middleware & policy helper untuk sesi `__Host-session`, anti-CSRF `Origin`, dan otorisasi per grup (PP-FND-03).

use axum::http::HeaderMap;
use serde::Deserialize;
use settlement_core::security::is_allowed_origin;
use worker::{D1Database, Env};

use crate::{
    crypto::sha256_hex,
    db::{future_iso8601_utc, now_iso8601_utc},
    error::ApiError,
};

pub const SESSION_TTL_SECS: i64 = 30 * 24 * 60 * 60; // 30 hari sliding

#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: String,
    pub session_id: String,
    pub email: Option<String>,
    pub display_name: String,
}

#[derive(Debug, Deserialize)]
struct SessionLookupRow {
    user_id: String,
    email: Option<String>,
    display_name: String,
    anonymized_at: Option<String>,
    expires_at: String,
    revoked_at: Option<String>,
}

pub fn is_cookie_secure(env: &Env) -> bool {
    env.var("COOKIE_SECURE")
        .map(|v| v.to_string().eq_ignore_ascii_case("true"))
        .unwrap_or(true)
}

pub fn session_cookie_name(env: &Env) -> &'static str {
    if is_cookie_secure(env) {
        "__Host-session"
    } else {
        "petepete_session"
    }
}

pub fn build_session_set_cookie(env: &Env, raw_token: &str) -> String {
    let name = session_cookie_name(env);
    if is_cookie_secure(env) {
        format!(
            "{name}={raw_token}; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}"
        )
    } else {
        format!("{name}={raw_token}; HttpOnly; SameSite=Lax; Path=/; Max-Age={SESSION_TTL_SECS}")
    }
}

pub fn build_clear_session_cookie(env: &Env) -> String {
    let name = session_cookie_name(env);
    if is_cookie_secure(env) {
        format!("{name}=; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=0")
    } else {
        format!("{name}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0")
    }
}

/// Mengambil nilai cookie tertentu dari header `Cookie`.
pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

/// Validasi anti-CSRF `Origin` untuk seluruh mutasi terautentikasi cookie (`POST`/`PATCH`/`PUT`/`DELETE`).
pub fn require_csrf_origin(env: &Env, headers: &HeaderMap) -> Result<(), ApiError> {
    let allowed = env
        .var("APP_BASE_URL")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "http://localhost:5173".to_string());
    let origin = headers
        .get(axum::http::header::ORIGIN)
        .and_then(|v| v.to_str().ok());
    if !is_allowed_origin(origin, &allowed) {
        return Err(ApiError::forbidden(
            "CSRF_ORIGIN_MISMATCH",
            "Permintaan ditolak karena asal halaman tidak sesuai.",
        ));
    }
    Ok(())
}

/// Memverifikasi cookie sesi pada D1 dan memperpanjang TTL 30 hari (*sliding*).
pub async fn require_auth_user(env: &Env, headers: &HeaderMap) -> Result<AuthUser, ApiError> {
    let cookie_name = session_cookie_name(env);
    let Some(raw_token) = extract_cookie(headers, cookie_name) else {
        return Err(ApiError::unauthorized("Silakan masuk terlebih dahulu."));
    };
    if raw_token.len() < 16 {
        return Err(ApiError::unauthorized("Sesi tidak valid."));
    }

    let session_id = sha256_hex(raw_token.as_bytes());
    let db = env.d1("DB")?;

    let row: Option<SessionLookupRow> = db
        .prepare(
            "SELECT s.user_id, u.email, u.display_name, u.anonymized_at, s.expires_at, s.revoked_at
             FROM auth_sessions s
             JOIN users u ON u.id = s.user_id
             WHERE s.id = ?1",
        )
        .bind(&[session_id.clone().into()])?
        .first(None)
        .await?;

    let Some(row) = row else {
        return Err(ApiError::unauthorized(
            "Sesi sudah berakhir. Silakan masuk ulang.",
        ));
    };

    let now = now_iso8601_utc();
    if row.revoked_at.is_some() || row.anonymized_at.is_some() || row.expires_at <= now {
        return Err(ApiError::unauthorized(
            "Sesi sudah berakhir. Silakan masuk ulang.",
        ));
    }

    // Sliding TTL: perpanjang expires_at ke 30 hari ke depan
    let next_exp = future_iso8601_utc(SESSION_TTL_SECS);
    let _ = db
        .prepare("UPDATE auth_sessions SET expires_at = ?1 WHERE id = ?2")
        .bind(&[next_exp.into(), session_id.clone().into()])?
        .run()
        .await;

    Ok(AuthUser {
        user_id: row.user_id,
        session_id,
        email: row.email,
        display_name: row.display_name,
    })
}

/// Otorisasi ketat per grup: hanya Host aktif pada `group_id` yang boleh membaca data privat
/// atau melakukan mutasi (PP-FND-03).
pub async fn require_group_host(
    db: &D1Database,
    user_id: &str,
    group_id: &str,
) -> Result<String, ApiError> {
    #[derive(Deserialize)]
    struct HostMemberRow {
        id: String,
    }

    let member: Option<HostMemberRow> = db
        .prepare(
            "SELECT id FROM group_members
             WHERE group_id = ?1 AND user_id = ?2 AND role = 'host' AND is_active = 1
             LIMIT 1",
        )
        .bind(&[group_id.into(), user_id.into()])?
        .first(None)
        .await?;

    match member {
        Some(m) => Ok(m.id),
        None => Err(ApiError::forbidden(
            "FORBIDDEN_GROUP",
            "Anda tidak memiliki akses Host ke grup ini.",
        )),
    }
}

/// Mengurai daftar email admin dari string `ADMIN_EMAILS` (dipisahkan koma, case-insensitive).
pub fn parse_admin_emails(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|s| s.trim().to_ascii_lowercase())
        .filter(|s| !s.is_empty() && s.contains('@'))
        .collect()
}

/// Mengecek apakah email pengguna terdaftar pada env var `ADMIN_EMAILS`.
pub fn is_admin_email(env: &Env, email: Option<&str>) -> bool {
    let Some(email) = email.map(|e| e.trim().to_ascii_lowercase()) else {
        return false;
    };
    if email.is_empty() {
        return false;
    }
    let Ok(raw) = env.var("ADMIN_EMAILS") else {
        return false;
    };
    parse_admin_emails(&raw.to_string())
        .iter()
        .any(|allowed| allowed == &email)
}

/// Otorisasi ketat Admin: wajib login dengan sesi valid dan email terdaftar di `ADMIN_EMAILS`.
pub async fn require_admin_user(env: &Env, headers: &HeaderMap) -> Result<AuthUser, ApiError> {
    let user = require_auth_user(env, headers).await?;
    if !is_admin_email(env, user.email.as_deref()) {
        return Err(ApiError::forbidden(
            "FORBIDDEN_ADMIN",
            "Halaman ini hanya dapat diakses oleh Admin Petepete.",
        ));
    }
    Ok(user)
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn extracts_named_cookie_cleanly() {
        let mut headers = HeaderMap::new();
        headers.insert(
            axum::http::header::COOKIE,
            HeaderValue::from_static("foo=bar; __Host-session=tok_12345; theme=light"),
        );
        assert_eq!(
            extract_cookie(&headers, "__Host-session").as_deref(),
            Some("tok_12345")
        );
        assert_eq!(extract_cookie(&headers, "missing"), None);
    }

    #[test]
    fn parses_admin_emails_case_insensitively() {
        let list = parse_admin_emails(" Admin@Petepete.id , ,zaycho25@gmail.com, invalid ");
        assert_eq!(list, vec!["admin@petepete.id", "zaycho25@gmail.com"]);
        assert!(parse_admin_emails("   ").is_empty());
    }
}
