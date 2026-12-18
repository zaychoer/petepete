//! Endpoint Autentikasi Google OAuth 2.0/OIDC (`PP-AUTH-01`) & Profil/Hapus Akun UU PDP (`PP-AUTH-03`).

use std::sync::Arc;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Redirect, Response},
    Json,
};
use serde::{Deserialize, Serialize};
use serde_json::json;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

use crate::{
    authz::{
        build_clear_session_cookie, build_session_set_cookie, extract_cookie, is_cookie_secure,
        require_auth_user, require_csrf_origin, SESSION_TTL_SECS,
    },
    crypto::{
        constant_time_eq_str, hash_email_otp, pkce_s256_challenge, random_6_digit_otp, sha256_hex,
        sign_oauth_state, verify_google_id_token, verify_oauth_state, OAuthStatePayload,
    },
    db::{
        format_iso8601_utc, future_iso8601_utc, new_id, now_iso8601_utc, now_unix_secs,
        random_token_b64url,
    },
    email::{is_valid_email, send_otp_email},
    error::{ok_json, ApiEnvelope, ApiError},
};

const OAUTH_STATE_COOKIE_NAME: &str = "petepete_oauth_state";
const OAUTH_STATE_TTL_SECS: i64 = 600; // 10 menit

fn env_required(env: &Env, key: &str) -> Result<String, ApiError> {
    env.secret(key)
        .or_else(|_| env.var(key))
        .map(|v| v.to_string())
        .map_err(|_| ApiError::internal(format!("Konfigurasi {key} belum diatur.")))
}

fn app_base_url(env: &Env) -> String {
    env.var("APP_BASE_URL")
        .map(|v| v.to_string().trim_end_matches('/').to_string())
        .unwrap_or_else(|_| "http://localhost:5173".to_string())
}

fn build_oauth_state_cookie(env: &Env, signed_val: &str, max_age: i64) -> String {
    if is_cookie_secure(env) {
        format!(
            "{OAUTH_STATE_COOKIE_NAME}={signed_val}; HttpOnly; Secure; SameSite=Lax; Path=/api/auth/google; Max-Age={max_age}"
        )
    } else {
        format!(
            "{OAUTH_STATE_COOKIE_NAME}={signed_val}; HttpOnly; SameSite=Lax; Path=/api/auth/google; Max-Age={max_age}"
        )
    }
}

/// `GET /api/auth/google/start` — BFF Authorization Code + PKCE (`S256`) + `state` + `nonce`.
#[worker::send]
pub async fn google_start(State(env): State<Arc<Env>>) -> Result<Response, ApiError> {
    let client_id = env_required(&env, "GOOGLE_CLIENT_ID")?;
    let cookie_secret = env_required(&env, "OAUTH_COOKIE_SECRET")?;
    let base_url = app_base_url(&env);
    let redirect_uri = format!("{base_url}/api/auth/google/callback");

    let state = random_token_b64url(24)?;
    let nonce = random_token_b64url(24)?;
    let code_verifier = random_token_b64url(32)?;
    let code_challenge = pkce_s256_challenge(&code_verifier);

    let payload = OAuthStatePayload {
        state: state.clone(),
        nonce: nonce.clone(),
        code_verifier,
        exp: now_unix_secs() + OAUTH_STATE_TTL_SECS,
    };
    let signed_cookie = sign_oauth_state(&cookie_secret, &payload)?;

    let auth_url = format!(
        "https://accounts.google.com/o/oauth2/v2/auth?response_type=code&client_id={}&redirect_uri={}&scope={}&state={}&nonce={}&code_challenge={}&code_challenge_method=S256&prompt=select_account",
        urlencoding::encode(&client_id),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode("openid email profile"),
        urlencoding::encode(&state),
        urlencoding::encode(&nonce),
        urlencoding::encode(&code_challenge),
    );

    let mut resp = Redirect::temporary(&auth_url).into_response();
    let cookie_val = build_oauth_state_cookie(&env, &signed_cookie, OAUTH_STATE_TTL_SECS);
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&cookie_val)
            .map_err(|_| ApiError::internal("Header cookie OAuth tidak valid"))?,
    );
    Ok(resp)
}

#[derive(Deserialize)]
pub struct GoogleCallbackQuery {
    pub code: Option<String>,
    pub state: Option<String>,
    pub error: Option<String>,
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    id_token: String,
}

#[derive(Deserialize)]
struct ExistingUserRow {
    id: String,
}

/// `GET /api/auth/google/callback` — tukar `code`, verifikasi RS256 `id_token` via Web Crypto JWKS,
/// tautkan/buat `users`, terbitkan sesi D1 + cookie `__Host-session`.
#[worker::send]
pub async fn google_callback(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Query(query): Query<GoogleCallbackQuery>,
) -> Result<Response, ApiError> {
    let base_url = app_base_url(&env);

    if let Some(err_code) = query.error {
        let target = format!(
            "{base_url}/login?error={}",
            urlencoding::encode(&err_code)
        );
        return Ok(Redirect::temporary(&target).into_response());
    }

    let Some(code) = query.code.filter(|s| !s.is_empty()) else {
        return Err(ApiError::bad_request(
            "MISSING_CODE",
            "Kode otorisasi Google tidak ditemukan.",
        ));
    };
    let Some(state_param) = query.state.filter(|s| !s.is_empty()) else {
        return Err(ApiError::bad_request(
            "MISSING_STATE",
            "Parameter state OAuth tidak ditemukan.",
        ));
    };

    let cookie_secret = env_required(&env, "OAUTH_COOKIE_SECRET")?;
    let Some(state_cookie) = extract_cookie(&headers, OAUTH_STATE_COOKIE_NAME) else {
        return Err(ApiError::bad_request(
            "MISSING_OAUTH_STATE",
            "Cookie sesi OAuth tidak ditemukan. Pastikan cookie aktif lalu coba lagi.",
        ));
    };

    let now = now_unix_secs();
    let saved = verify_oauth_state(&cookie_secret, &state_cookie, now)?;
    if saved.state != state_param {
        return Err(ApiError::bad_request(
            "STATE_MISMATCH",
            "State OAuth tidak cocok. Silakan coba masuk ulang.",
        ));
    }

    let client_id = env_required(&env, "GOOGLE_CLIENT_ID")?;
    let client_secret = env_required(&env, "GOOGLE_CLIENT_SECRET")?;
    let redirect_uri = format!("{base_url}/api/auth/google/callback");

    // Tukar authorization code dengan token Google
    let form_body = format!(
        "code={}&client_id={}&client_secret={}&redirect_uri={}&grant_type=authorization_code&code_verifier={}",
        urlencoding::encode(&code),
        urlencoding::encode(&client_id),
        urlencoding::encode(&client_secret),
        urlencoding::encode(&redirect_uri),
        urlencoding::encode(&saved.code_verifier),
    );

    let req_headers = Headers::new();
    let _ = req_headers.set("Content-Type", "application/x-www-form-urlencoded");
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(req_headers)
        .with_body(Some(form_body.into()));
    let token_req = Request::new_with_init("https://oauth2.googleapis.com/token", &init)?;
    let mut token_resp = Fetch::Request(token_req).send().await?;

    if token_resp.status_code() != 200 {
        return Err(ApiError::unauthorized(
            "Gagal menukar kode otorisasi dengan Google. Silakan ulangi.",
        ));
    }
    let token_json: GoogleTokenResponse = serde_json::from_str(&token_resp.text().await?)
        .map_err(|_| ApiError::unauthorized("Respons token Google tidak valid."))?;

    // Verifikasi RS256 + semua klaim (`iss`, `aud`, `exp`, `nonce`, `email_verified`, `sub`)
    let claims = verify_google_id_token(&token_json.id_token, &client_id, &saved.nonce, now).await?;
    let email = claims
        .email
        .as_deref()
        .map(|s| s.trim().to_ascii_lowercase())
        .ok_or_else(|| ApiError::unauthorized("Email Google tidak tersedia."))?;
    let display_name = claims
        .name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Host Petepete")
        .to_string();

    let db = env.d1("DB")?;

    // 1. Cari user berdasarkan `google_sub` (kunci primer permanen)
    let by_sub: Option<ExistingUserRow> = db
        .prepare("SELECT id FROM users WHERE google_sub = ?1 AND anonymized_at IS NULL LIMIT 1")
        .bind(&[claims.sub.clone().into()])?
        .first(None)
        .await?;

    let user_id = if let Some(u) = by_sub {
        u.id
    } else {
        // 2. Account linking otomatis bila email terverifikasi sudah terdaftar (mis. dari Email OTP)
        let by_email: Option<ExistingUserRow> = db
            .prepare("SELECT id FROM users WHERE email = ?1 AND anonymized_at IS NULL LIMIT 1")
            .bind(&[email.clone().into()])?
            .first(None)
            .await?;

        if let Some(u) = by_email {
            db.prepare("UPDATE users SET google_sub = ?1 WHERE id = ?2")
                .bind(&[claims.sub.clone().into(), u.id.clone().into()])?
                .run()
                .await?;
            u.id
        } else {
            let new_uid = new_id("usr")?;
            let now_str = now_iso8601_utc();
            db.prepare(
                "INSERT INTO users (id, email, google_sub, display_name, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
            )
            .bind(&[
                new_uid.clone().into(),
                email.into(),
                claims.sub.into(),
                display_name.into(),
                now_str.into(),
            ])?
            .run()
            .await?;
            new_uid
        }
    };

    // Terbitkan sesi 30 hari sliding
    let raw_session_token = random_token_b64url(32)?;
    let session_hash = sha256_hex(raw_session_token.as_bytes());
    let now_str = now_iso8601_utc();
    let expires_at = future_iso8601_utc(SESSION_TTL_SECS);

    db.prepare(
        "INSERT INTO auth_sessions (id, user_id, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&[
        session_hash.into(),
        user_id.into(),
        expires_at.into(),
        now_str.into(),
    ])?
    .run()
    .await?;

    let mut resp = Redirect::temporary(&format!("{base_url}/")).into_response();
    let set_session = build_session_set_cookie(&env, &raw_session_token);
    let clear_oauth = build_oauth_state_cookie(&env, "", 0);
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&set_session)
            .map_err(|_| ApiError::internal("Header cookie sesi tidak valid"))?,
    );
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&clear_oauth)
            .map_err(|_| ApiError::internal("Header clear cookie tidak valid"))?,
    );
    Ok(resp)
}

/// `POST /api/auth/logout` — mencabut sesi aktif & menghapus cookie `__Host-session`.
#[worker::send]
pub async fn logout(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    require_csrf_origin(&env, &headers)?;
    if let Ok(user) = require_auth_user(&env, &headers).await {
        let db = env.d1("DB")?;
        let now_str = now_iso8601_utc();
        let _ = db
            .prepare("UPDATE auth_sessions SET revoked_at = ?1 WHERE id = ?2")
            .bind(&[now_str.into(), user.session_id.into()])?
            .run()
            .await;
    }

    let mut resp = (StatusCode::OK, ok_json(json!({ "logged_out": true }))).into_response();
    let clear_cookie = build_clear_session_cookie(&env);
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&clear_cookie)
            .map_err(|_| ApiError::internal("Header clear cookie tidak valid"))?,
    );
    Ok(resp)
}

#[derive(Serialize)]
pub struct MeResponse {
    pub id: String,
    pub email: Option<String>,
    pub display_name: String,
    pub active_group_count: i64,
    pub billed_session_count: i64,
    pub is_admin: bool,
}

#[derive(Deserialize)]
struct CountRow {
    cnt: i64,
}

/// `GET /api/me` — profil Host yang sedang masuk.
#[worker::send]
pub async fn get_me(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
) -> Result<Json<ApiEnvelope<MeResponse>>, ApiError> {
    let user = require_auth_user(&env, &headers).await?;
    let db = env.d1("DB")?;

    let active_groups: Option<CountRow> = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND g.status = 'active'",
        )
        .bind(&[user.user_id.clone().into()])?
        .first(None)
        .await?;

    let billed_sessions: Option<CountRow> = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM sessions s
             JOIN group_members gm ON gm.group_id = s.group_id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND s.status = 'billed'",
        )
        .bind(&[user.user_id.clone().into()])?
        .first(None)
        .await?;

    let is_admin = crate::authz::is_admin_email(&env, user.email.as_deref());

    Ok(ok_json(MeResponse {
        id: user.user_id,
        email: user.email,
        display_name: user.display_name,
        active_group_count: active_groups.map(|r| r.cnt).unwrap_or(0),
        billed_session_count: billed_sessions.map(|r| r.cnt).unwrap_or(0),
        is_admin,
    }))
}

#[derive(Deserialize)]
pub struct UpdateMeRequest {
    pub display_name: String,
}

/// `PATCH /api/me` — memperbarui Nama Tampilan Host.
#[worker::send]
pub async fn patch_me(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Json(body): Json<UpdateMeRequest>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let trimmed = body.display_name.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 60 {
        return Err(ApiError::bad_request(
            "INVALID_DISPLAY_NAME",
            "Nama tampilan harus diisi (maksimal 60 karakter).",
        ));
    }

    let db = env.d1("DB")?;
    let stmts = vec![
        db.prepare("UPDATE users SET display_name = ?1 WHERE id = ?2")
            .bind(&[trimmed.into(), user.user_id.clone().into()])?,
        db.prepare("UPDATE group_members SET display_name = ?1 WHERE user_id = ?2")
            .bind(&[trimmed.into(), user.user_id.clone().into()])?,
    ];
    db.batch(stmts).await?;

    Ok(ok_json(json!({ "display_name": trimmed })))
}

#[derive(Deserialize, Default)]
pub struct DeleteMeRequest {
    #[serde(default)]
    pub archive_active_groups: bool,
}

/// `DELETE /api/me` — Hapus Akun & Anonimisasi Permanen `"Mantan anggota"` sesuai UU PDP (`PP-AUTH-03`).
#[worker::send]
pub async fn delete_me(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    body: Option<Json<DeleteMeRequest>>,
) -> Result<Response, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let user = require_auth_user(&env, &headers).await?;
    let req = body.map(|b| b.0).unwrap_or_default();
    let db = env.d1("DB")?;

    // 1. Tolak jika masih ada Sesi berstatus `billed` (tagihan aktif belum beres)
    let billed_sessions: i64 = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM sessions s
             JOIN group_members gm ON gm.group_id = s.group_id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND s.status = 'billed'",
        )
        .bind(&[user.user_id.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    if billed_sessions > 0 {
        return Err(ApiError::conflict(
            "ACTIVE_BILLED_SESSIONS",
            "Masih ada sesi berstatus Ditagih yang belum selesai. Selesaikan atau batalkan tagihannya dulu sebelum menghapus akun.",
            Some(json!({ "billed_session_count": billed_sessions })),
        ));
    }

    // 2. Cek apakah masih ada grup aktif; minta konfirmasi arsip eksplisit
    let active_groups: i64 = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM groups g
             JOIN group_members gm ON gm.group_id = g.id
             WHERE gm.user_id = ?1 AND gm.role = 'host' AND gm.is_active = 1 AND g.status = 'active'",
        )
        .bind(&[user.user_id.clone().into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);

    if active_groups > 0 && !req.archive_active_groups {
        return Err(ApiError::conflict(
            "ACTIVE_GROUPS_EXIST",
            "Anda masih mengelola grup aktif. Arsipkan grup terlebih dahulu atau centang konfirmasi 'Arsipkan semua grup saya & hapus akun'.",
            Some(json!({ "active_group_count": active_groups })),
        ));
    }

    // 3. Jalankan anonimisasi permanen + arsip grup + cabut sesi dalam satu `D1Database::batch()` atomik
    let now_str = now_iso8601_utc();
    let stmts = vec![
        db.prepare(
            "UPDATE groups SET status = 'archived'
             WHERE id IN (SELECT group_id FROM group_members WHERE user_id = ?1 AND role = 'host')",
        )
        .bind(&[user.user_id.clone().into()])?,
        db.prepare(
            "UPDATE schedules SET active = 0
             WHERE group_id IN (SELECT group_id FROM group_members WHERE user_id = ?1 AND role = 'host')",
        )
        .bind(&[user.user_id.clone().into()])?,
        db.prepare("DELETE FROM auth_sessions WHERE user_id = ?1")
            .bind(&[user.user_id.clone().into()])?,
        db.prepare(
            "UPDATE group_members
             SET display_name = 'Mantan anggota', phone = NULL, user_id = NULL, is_active = 0
             WHERE user_id = ?1",
        )
        .bind(&[user.user_id.clone().into()])?,
        db.prepare(
            "UPDATE users
             SET email = NULL, google_sub = NULL, display_name = 'Mantan anggota', anonymized_at = ?1
             WHERE id = ?2",
        )
        .bind(&[now_str.into(), user.user_id.into()])?,
    ];
    db.batch(stmts).await?;

    let mut resp = (
        StatusCode::OK,
        ok_json(json!({
            "deleted": true,
            "anonymized_label": "Mantan anggota"
        })),
    )
        .into_response();
    let clear_cookie = build_clear_session_cookie(&env);
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&clear_cookie)
            .map_err(|_| ApiError::internal("Header clear cookie tidak valid"))?,
    );
    Ok(resp)
}

const OTP_TTL_SECS: i64 = 10 * 60; // 10 menit
const OTP_COOLDOWN_SECS: i64 = 60; // 60 detik antar kirim ulang
const OTP_MAX_PER_HOUR: i64 = 5;
const OTP_MAX_ATTEMPTS: i64 = 5;

#[derive(Deserialize)]
pub struct EmailOtpRequestBody {
    pub email: String,
}

#[derive(Deserialize)]
struct LatestOtpTimeRow {
    #[allow(dead_code)]
    created_at: String,
}

/// `POST /api/auth/email-otp/request` — kirim kode OTP 6 digit via Resend/Brevo (`PP-AUTH-02`).
#[worker::send]
pub async fn email_otp_request(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Json(body): Json<EmailOtpRequestBody>,
) -> Result<Json<ApiEnvelope<serde_json::Value>>, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let email = body.email.trim().to_ascii_lowercase();
    if !is_valid_email(&email) {
        return Err(ApiError::bad_request(
            "INVALID_EMAIL",
            "Format alamat email tidak valid.",
        ));
    }

    let db = env.d1("DB")?;
    let now_secs = now_unix_secs();
    let cooldown_cutoff = format_iso8601_utc(now_secs - OTP_COOLDOWN_SECS);
    let hour_cutoff = format_iso8601_utc(now_secs - 3600);

    // 1. Cooldown 60 detik per email
    let recent: Option<LatestOtpTimeRow> = db
        .prepare(
            "SELECT created_at FROM email_otps
             WHERE email = ?1 AND created_at > ?2
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&[email.clone().into(), cooldown_cutoff.into()])?
        .first(None)
        .await?;
    if recent.is_some() {
        return Err(ApiError::too_many_requests(
            "OTP_COOLDOWN",
            "Tunggu 60 detik sebelum meminta kode OTP baru.",
            Some(json!({ "retry_after_seconds": OTP_COOLDOWN_SECS })),
        ));
    }

    // 2. Maks 5 permintaan per email per jam
    let hour_count: i64 = db
        .prepare(
            "SELECT COUNT(*) AS cnt FROM email_otps
             WHERE email = ?1 AND created_at >= ?2",
        )
        .bind(&[email.clone().into(), hour_cutoff.into()])?
        .first::<CountRow>(None)
        .await?
        .map(|r| r.cnt)
        .unwrap_or(0);
    if hour_count >= OTP_MAX_PER_HOUR {
        return Err(ApiError::too_many_requests(
            "OTP_RATE_LIMITED",
            "Terlalu banyak permintaan kode OTP dalam 1 jam terakhir. Coba lagi nanti.",
            Some(json!({ "max_per_hour": OTP_MAX_PER_HOUR })),
        ));
    }

    // 3. Bangkitkan OTP 6 digit + salt + simpan hash SHA-256 ke D1
    let code = random_6_digit_otp()?;
    let salt = random_token_b64url(16)?;
    let code_hash = hash_email_otp(&salt, &code);
    let otp_id = new_id("otp")?;
    let now_str = format_iso8601_utc(now_secs);
    let expires_at = format_iso8601_utc(now_secs + OTP_TTL_SECS);

    db.prepare(
        "INSERT INTO email_otps (id, email, code_hash, salt, attempts, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4, 0, ?5, ?6)",
    )
    .bind(&[
        otp_id.into(),
        email.clone().into(),
        code_hash.into(),
        salt.into(),
        expires_at.into(),
        now_str.into(),
    ])?
    .run()
    .await?;

    send_otp_email(&env, &email, &code).await?;

    Ok(ok_json(json!({
        "sent": true,
        "expires_in_seconds": OTP_TTL_SECS,
        "cooldown_seconds": OTP_COOLDOWN_SECS,
    })))
}

#[derive(Deserialize)]
pub struct EmailOtpVerifyBody {
    pub email: String,
    pub code: String,
    pub display_name: Option<String>,
}

#[derive(Deserialize)]
struct ActiveOtpRow {
    id: String,
    code_hash: String,
    salt: String,
    attempts: i64,
}

/// `POST /api/auth/email-otp/verify` — verifikasi 6 digit OTP, auto-link akun email, terbitkan `__Host-session`.
#[worker::send]
pub async fn email_otp_verify(
    State(env): State<Arc<Env>>,
    headers: HeaderMap,
    Json(body): Json<EmailOtpVerifyBody>,
) -> Result<Response, ApiError> {
    require_csrf_origin(&env, &headers)?;
    let email = body.email.trim().to_ascii_lowercase();
    let code = body.code.trim();
    if !is_valid_email(&email) || code.len() != 6 || !code.chars().all(|c| c.is_ascii_digit()) {
        return Err(ApiError::bad_request(
            "INVALID_OTP_INPUT",
            "Masukkan email valid dan kode OTP 6 digit angka.",
        ));
    }

    let db = env.d1("DB")?;
    let now_str = now_iso8601_utc();

    let otp: Option<ActiveOtpRow> = db
        .prepare(
            "SELECT id, code_hash, salt, attempts FROM email_otps
             WHERE email = ?1 AND consumed_at IS NULL AND expires_at > ?2
             ORDER BY created_at DESC LIMIT 1",
        )
        .bind(&[email.clone().into(), now_str.clone().into()])?
        .first(None)
        .await?;

    let Some(otp) = otp else {
        return Err(ApiError::unauthorized(
            "Kode OTP tidak ditemukan atau sudah kedaluwarsa. Minta kode baru.",
        ));
    };

    if otp.attempts >= OTP_MAX_ATTEMPTS {
        return Err(ApiError::unauthorized(
            "Kode OTP ini sudah hangus karena 5 kali salah. Silakan minta kode baru.",
        ));
    }

    let candidate_hash = hash_email_otp(&otp.salt, code);
    if !constant_time_eq_str(&candidate_hash, &otp.code_hash) {
        let next_attempts = otp.attempts + 1;
        db.prepare("UPDATE email_otps SET attempts = ?1 WHERE id = ?2")
            .bind(&[(next_attempts as i32).into(), otp.id.into()])?
            .run()
            .await?;
        let remaining = (OTP_MAX_ATTEMPTS - next_attempts).max(0);
        let msg = if remaining == 0 {
            "Kode OTP salah dan kini hangus. Silakan minta kode baru.".to_string()
        } else {
            format!("Kode OTP tidak cocok. Sisa {remaining} kali percobaan.")
        };
        return Err(ApiError::unauthorized(msg));
    }

    // Tandai OTP terpakai
    db.prepare("UPDATE email_otps SET consumed_at = ?1 WHERE id = ?2")
        .bind(&[now_str.clone().into(), otp.id.into()])?
        .run()
        .await?;

    // Cari atau buat user (otomatis tertaut jika sudah pernah masuk lewat Google dengan email sama)
    let existing: Option<ExistingUserRow> = db
        .prepare("SELECT id FROM users WHERE email = ?1 AND anonymized_at IS NULL LIMIT 1")
        .bind(&[email.clone().into()])?
        .first(None)
        .await?;

    let (user_id, is_new_user) = if let Some(u) = existing {
        (u.id, false)
    } else {
        let provided_name = body
            .display_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.chars().count() <= 60);
        let fallback_name = email
            .split('@')
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or("Host Petepete");
        let final_name = provided_name.unwrap_or(fallback_name).to_string();

        let new_uid = new_id("usr")?;
        db.prepare(
            "INSERT INTO users (id, email, display_name, created_at)
             VALUES (?1, ?2, ?3, ?4)",
        )
        .bind(&[
            new_uid.clone().into(),
            email.into(),
            final_name.into(),
            now_str.clone().into(),
        ])?
        .run()
        .await?;
        (new_uid, provided_name.is_none())
    };

    // Terbitkan sesi 30 hari sliding
    let raw_session_token = random_token_b64url(32)?;
    let session_hash = sha256_hex(raw_session_token.as_bytes());
    let expires_at = future_iso8601_utc(SESSION_TTL_SECS);

    db.prepare(
        "INSERT INTO auth_sessions (id, user_id, expires_at, created_at)
         VALUES (?1, ?2, ?3, ?4)",
    )
    .bind(&[
        session_hash.into(),
        user_id.into(),
        expires_at.into(),
        now_str.into(),
    ])?
    .run()
    .await?;

    let mut resp = (
        StatusCode::OK,
        ok_json(json!({
            "authenticated": true,
            "needs_display_name": is_new_user,
        })),
    )
        .into_response();
    let set_session = build_session_set_cookie(&env, &raw_session_token);
    resp.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_str(&set_session)
            .map_err(|_| ApiError::internal("Header cookie sesi tidak valid"))?,
    );
    Ok(resp)
}
