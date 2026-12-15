//! Primitif kriptografi ringan (< 1 ms CPU Workers Free):
//! - SHA-256 & PKCE S256
//! - Cookie state OAuth bertanda tangan HMAC-SHA256
//! - Validasi klaim & verifikasi tanda tangan RS256 Google `id_token` via Web Crypto JWKS

use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::ApiError;

type HmacSha256 = Hmac<Sha256>;

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Menghasilkan kode OTP 6 digit acak kriptografis (`000000`..=`999999`) bebas modulo bias.
pub fn random_6_digit_otp() -> Result<String, ApiError> {
    const LIMIT: u32 = (u32::MAX / 1_000_000) * 1_000_000;
    loop {
        let mut buf = [0u8; 4];
        getrandom::getrandom(&mut buf)
            .map_err(|_| ApiError::internal("Gagal membangkitkan kode OTP"))?;
        let val = u32::from_be_bytes(buf);
        if val < LIMIT {
            return Ok(format!("{:06}", val % 1_000_000));
        }
    }
}

/// Hash Email OTP memakai SHA-256 + salt per-OTP (< 1 ms CPU di Workers Free).
pub fn hash_email_otp(salt: &str, code: &str) -> String {
    sha256_hex(format!("{salt}:{code}").as_bytes())
}

/// Perbandingan string konstan waktu (mencegah timing side-channel pada hash OTP).
pub fn constant_time_eq_str(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (x, y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Menghitung PKCE `code_challenge` metode `S256` (RFC 7636).
pub fn pkce_s256_challenge(code_verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hasher.finalize())
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct OAuthStatePayload {
    pub state: String,
    pub nonce: String,
    pub code_verifier: String,
    pub exp: i64,
}

/// Menandatangani payload JSON OAuth state memakai HMAC-SHA256.
pub fn sign_oauth_state(secret: &str, payload: &OAuthStatePayload) -> Result<String, ApiError> {
    let json = serde_json::to_vec(payload)
        .map_err(|_| ApiError::internal("Gagal serialisasi state OAuth"))?;
    let encoded = URL_SAFE_NO_PAD.encode(json);
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| ApiError::internal("OAUTH_COOKIE_SECRET tidak valid"))?;
    mac.update(encoded.as_bytes());
    let sig = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());
    Ok(format!("{encoded}.{sig}"))
}

/// Memverifikasi tanda tangan HMAC-SHA256 & kedaluwarsa cookie state OAuth.
pub fn verify_oauth_state(
    secret: &str,
    cookie_val: &str,
    now_unix: i64,
) -> Result<OAuthStatePayload, ApiError> {
    let Some((encoded, sig_b64)) = cookie_val.split_once('.') else {
        return Err(ApiError::bad_request(
            "INVALID_OAUTH_STATE",
            "Sesi login Google tidak valid. Silakan coba masuk lagi.",
        ));
    };

    let sig_bytes = URL_SAFE_NO_PAD.decode(sig_b64).map_err(|_| {
        ApiError::bad_request("INVALID_OAUTH_STATE", "Tanda tangan state OAuth rusak.")
    })?;

    let mut mac = HmacSha256::new_from_slice(secret.as_bytes())
        .map_err(|_| ApiError::internal("OAUTH_COOKIE_SECRET tidak valid"))?;
    mac.update(encoded.as_bytes());
    mac.verify_slice(&sig_bytes).map_err(|_| {
        ApiError::bad_request(
            "INVALID_OAUTH_STATE",
            "Verifikasi state OAuth gagal. Silakan coba masuk lagi.",
        )
    })?;

    let raw_json = URL_SAFE_NO_PAD
        .decode(encoded)
        .map_err(|_| ApiError::bad_request("INVALID_OAUTH_STATE", "Payload state OAuth rusak."))?;
    let payload: OAuthStatePayload = serde_json::from_slice(&raw_json)
        .map_err(|_| ApiError::bad_request("INVALID_OAUTH_STATE", "Format state OAuth rusak."))?;

    if payload.exp <= now_unix {
        return Err(ApiError::bad_request(
            "OAUTH_STATE_EXPIRED",
            "Permintaan login Google sudah kedaluwarsa. Silakan ulangi.",
        ));
    }

    Ok(payload)
}

#[derive(Debug, Clone, Deserialize)]
pub struct JwtHeader {
    pub alg: String,
    pub kid: String,
}

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub struct GoogleIdTokenClaims {
    pub iss: String,
    pub aud: String,
    pub sub: String,
    pub email: Option<String>,
    pub email_verified: Option<bool>,
    pub name: Option<String>,
    pub nonce: Option<String>,
    pub exp: i64,
}

/// Memecah JWT menjadi `(signing_input, signature_bytes, header, claims)` & memvalidasi semua klaim OIDC Google.
pub fn parse_and_validate_google_claims(
    id_token: &str,
    expected_client_id: &str,
    expected_nonce: &str,
    now_unix: i64,
) -> Result<(String, Vec<u8>, JwtHeader, GoogleIdTokenClaims), ApiError> {
    let parts: Vec<&str> = id_token.split('.').collect();
    if parts.len() != 3 {
        return Err(ApiError::unauthorized("Format ID token Google tidak valid."));
    }

    let header_bytes = URL_SAFE_NO_PAD
        .decode(parts[0])
        .map_err(|_| ApiError::unauthorized("Header ID token Google tidak valid."))?;
    let header: JwtHeader = serde_json::from_slice(&header_bytes)
        .map_err(|_| ApiError::unauthorized("Header JWT Google tidak terbaca."))?;
    if header.alg != "RS256" {
        return Err(ApiError::unauthorized("Algoritma ID token Google tidak didukung."));
    }

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(parts[1])
        .map_err(|_| ApiError::unauthorized("Payload ID token Google tidak valid."))?;
    let claims: GoogleIdTokenClaims = serde_json::from_slice(&payload_bytes)
        .map_err(|_| ApiError::unauthorized("Klaim ID token Google tidak terbaca."))?;

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(parts[2])
        .map_err(|_| ApiError::unauthorized("Tanda tangan ID token Google tidak valid."))?;

    if claims.iss != "https://accounts.google.com" && claims.iss != "accounts.google.com" {
        return Err(ApiError::unauthorized("Issuer ID token Google tidak sesuai."));
    }
    if claims.aud != expected_client_id {
        return Err(ApiError::unauthorized("Audience ID token Google tidak sesuai."));
    }
    if claims.exp <= now_unix {
        return Err(ApiError::unauthorized("ID token Google sudah kedaluwarsa."));
    }
    if claims.nonce.as_deref() != Some(expected_nonce) {
        return Err(ApiError::unauthorized("Nonce ID token Google tidak cocok."));
    }
    if claims.email_verified != Some(true) || claims.email.as_deref().unwrap_or("").is_empty() {
        return Err(ApiError::unauthorized(
            "Akun Google wajib memiliki alamat email yang terverifikasi.",
        ));
    }
    if claims.sub.trim().is_empty() {
        return Err(ApiError::unauthorized("Identitas akun Google (sub) kosong."));
    }

    let signing_input = format!("{}.{}", parts[0], parts[1]);
    Ok((signing_input, sig_bytes, header, claims))
}

/// Verifikasi kriptografis RS256 menggunakan Web Crypto API (`crypto.subtle.verify`) + cache JWKS Google.
#[cfg(target_arch = "wasm32")]
pub async fn verify_google_id_token(
    id_token: &str,
    expected_client_id: &str,
    expected_nonce: &str,
    now_unix: i64,
) -> Result<GoogleIdTokenClaims, ApiError> {
    use std::cell::RefCell;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    #[derive(Deserialize)]
    struct JwksDoc {
        keys: Vec<serde_json::Value>,
    }

    thread_local! {
        // Cache JWKS di isolate memory selama 1 jam agar tidak fetch setiap login
        static JWKS_CACHE: RefCell<Option<(i64, Vec<serde_json::Value>)>> = const { RefCell::new(None) };
    }

    let (signing_input, sig_bytes, header, claims) =
        parse_and_validate_google_claims(id_token, expected_client_id, expected_nonce, now_unix)?;

    // 1. Cari JWK dari cache, atau fetch ulang jika kosong/kedaluwarsa/kid tidak ditemukan
    let mut jwk = JWKS_CACHE.with(|cache| {
        cache.borrow().as_ref().and_then(|(exp, keys)| {
            if *exp > now_unix {
                keys.iter()
                    .find(|k| k.get("kid").and_then(|v| v.as_str()) == Some(header.kid.as_str()))
                    .cloned()
            } else {
                None
            }
        })
    });

    if jwk.is_none() {
        let mut resp = worker::Fetch::Url(
            "https://www.googleapis.com/oauth2/v3/certs"
                .parse()
                .map_err(|_| ApiError::internal("URL JWKS Google tidak valid"))?,
        )
        .send()
        .await?;

        if resp.status_code() != 200 {
            return Err(ApiError::internal("Gagal mengambil kunci publik Google (JWKS)."));
        }
        let body = resp.text().await?;
        let doc: JwksDoc = serde_json::from_str(&body)
            .map_err(|_| ApiError::internal("Format JWKS Google tidak valid."))?;

        jwk = doc
            .keys
            .iter()
            .find(|k| k.get("kid").and_then(|v| v.as_str()) == Some(header.kid.as_str()))
            .cloned();

        JWKS_CACHE.with(|cache| {
            *cache.borrow_mut() = Some((now_unix + 3600, doc.keys));
        });
    }

    let Some(jwk_val) = jwk else {
        return Err(ApiError::unauthorized(
            "Kunci tanda tangan Google tidak dikenali.",
        ));
    };

    // 2. Import JWK ke Web Crypto SubtleCrypto (`RSASSA-PKCS1-v1_5`, SHA-256)
    let global = js_sys::global();
    let crypto_val = js_sys::Reflect::get(&global, &"crypto".into())
        .map_err(|_| ApiError::internal("Web Crypto tidak tersedia di runtime"))?;
    let crypto: web_sys::Crypto = crypto_val
        .dyn_into()
        .map_err(|_| ApiError::internal("Objek Web Crypto tidak valid"))?;
    let subtle = crypto.subtle();

    let jwk_str = serde_json::to_string(&jwk_val)
        .map_err(|_| ApiError::internal("Gagal serialisasi JWK"))?;
    let jwk_js = js_sys::JSON::parse(&jwk_str)
        .map_err(|_| ApiError::internal("Gagal parse JWK di JS"))?;
    let jwk_obj: js_sys::Object = jwk_js
        .dyn_into()
        .map_err(|_| ApiError::internal("JWK bukan objek JS"))?;

    let algo = js_sys::Object::new();
    let _ = js_sys::Reflect::set(&algo, &"name".into(), &"RSASSA-PKCS1-v1_5".into());
    let _ = js_sys::Reflect::set(&algo, &"hash".into(), &"SHA-256".into());

    let usages = js_sys::Array::of1(&"verify".into());
    let import_promise = subtle
        .import_key_with_object("jwk", &jwk_obj, &algo, false, &usages)
        .map_err(|_| ApiError::internal("Gagal import JWK Google"))?;
    let key_js = JsFuture::from(import_promise)
        .await
        .map_err(|_| ApiError::unauthorized("Kunci publik Google tidak valid."))?;
    let crypto_key: web_sys::CryptoKey = key_js
        .dyn_into()
        .map_err(|_| ApiError::internal("CryptoKey tidak valid"))?;

    let mut sig_copy = sig_bytes;
    let mut data_copy = signing_input.into_bytes();
    let verify_promise = subtle
        .verify_with_str_and_u8_array_and_u8_array(
            "RSASSA-PKCS1-v1_5",
            &crypto_key,
            &mut sig_copy,
            &mut data_copy,
        )
        .map_err(|_| ApiError::internal("Gagal memanggil SubtleCrypto.verify"))?;
    let verified = JsFuture::from(verify_promise)
        .await
        .map_err(|_| ApiError::unauthorized("Verifikasi tanda tangan Google gagal."))?;

    if verified.as_bool() != Some(true) {
        return Err(ApiError::unauthorized("Tanda tangan ID token Google tidak sah."));
    }

    Ok(claims)
}

#[cfg(not(target_arch = "wasm32"))]
pub async fn verify_google_id_token(
    id_token: &str,
    expected_client_id: &str,
    expected_nonce: &str,
    now_unix: i64,
) -> Result<GoogleIdTokenClaims, ApiError> {
    let (_, _, _, claims) =
        parse_and_validate_google_claims(id_token, expected_client_id, expected_nonce, now_unix)?;
    Ok(claims)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pkce_s256_matches_rfc7636_vector() {
        // RFC 7636 Appendix B test vector
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let expected = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";
        assert_eq!(pkce_s256_challenge(verifier), expected);
    }

    #[test]
    fn hmac_oauth_state_roundtrips_and_rejects_tampering_or_expiry() {
        let secret = "super-secret-key-at-least-32-bytes-long";
        let payload = OAuthStatePayload {
            state: "st_123".into(),
            nonce: "nn_456".into(),
            code_verifier: "ver_789".into(),
            exp: 2000,
        };
        let cookie = sign_oauth_state(secret, &payload).unwrap();
        assert_eq!(verify_oauth_state(secret, &cookie, 1500).unwrap(), payload);

        // Kedaluwarsa
        assert!(verify_oauth_state(secret, &cookie, 2001).is_err());

        // Secret salah / tampered
        assert!(verify_oauth_state("wrong-secret", &cookie, 1500).is_err());
        let tampered = format!("x{cookie}");
        assert!(verify_oauth_state(secret, &tampered, 1500).is_err());
    }

    #[test]
    fn validates_google_id_token_claims_strictly() {
        let header = URL_SAFE_NO_PAD.encode(r#"{"alg":"RS256","kid":"k1"}"#);
        let payload = URL_SAFE_NO_PAD.encode(
            r#"{"iss":"https://accounts.google.com","aud":"cid-1","sub":"sub-99","email":"host@gmail.com","email_verified":true,"name":"Budi","nonce":"n1","exp":5000}"#,
        );
        let sig = URL_SAFE_NO_PAD.encode(b"fakesig");
        let jwt = format!("{header}.{payload}.{sig}");

        let (_, _, hdr, claims) =
            parse_and_validate_google_claims(&jwt, "cid-1", "n1", 4000).unwrap();
        assert_eq!(hdr.kid, "k1");
        assert_eq!(claims.sub, "sub-99");

        // Nonce salah
        assert!(parse_and_validate_google_claims(&jwt, "cid-1", "wrong", 4000).is_err());
        // Audience salah
        assert!(parse_and_validate_google_claims(&jwt, "other", "n1", 4000).is_err());
        // Kedaluwarsa
        assert!(parse_and_validate_google_claims(&jwt, "cid-1", "n1", 5001).is_err());
    }

    #[test]
    fn generates_and_verifies_6_digit_email_otp_hash() {
        let code = random_6_digit_otp().unwrap();
        assert_eq!(code.len(), 6);
        assert!(code.chars().all(|c| c.is_ascii_digit()));

        let h1 = hash_email_otp("salt_abc", &code);
        let h2 = hash_email_otp("salt_abc", &code);
        let h_wrong = hash_email_otp("salt_abc", "000000");
        assert!(constant_time_eq_str(&h1, &h2));
        if code != "000000" {
            assert!(!constant_time_eq_str(&h1, &h_wrong));
        }
    }
}
