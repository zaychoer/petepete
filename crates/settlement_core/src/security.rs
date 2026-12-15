//! Helper keamanan murni Rust: validasi anti-CSRF `Origin` & PII scrubbing untuk Sentry/log.

use std::collections::BTreeMap;

/// Memastikan mutasi cookie-authenticated hanya diterima dari origin aplikasi yang sah.
pub fn is_allowed_origin(origin_header: Option<&str>, allowed_base_url: &str) -> bool {
    let Some(origin) = origin_header.map(str::trim).filter(|s| !s.is_empty()) else {
        return false;
    };
    let expected = normalize_origin(allowed_base_url);
    let actual = normalize_origin(origin);
    !expected.is_empty() && actual == expected
}

fn normalize_origin(url: &str) -> String {
    let trimmed = url.trim().trim_end_matches('/');
    // Ambil scheme://host[:port] tanpa path
    if let Some(scheme_idx) = trimmed.find("://") {
        let rest = &trimmed[scheme_idx + 3..];
        let host_end = rest.find('/').unwrap_or(rest.len());
        format!("{}{}", &trimmed[..scheme_idx + 3], &rest[..host_end]).to_ascii_lowercase()
    } else {
        trimmed.to_ascii_lowercase()
    }
}

const SENSITIVE_KEY_FRAGMENTS: &[&str] = &[
    "email",
    "phone",
    "wa",
    "whatsapp",
    "token",
    "cookie",
    "authorization",
    "secret",
    "code",
    "otp",
    "password",
    "google_sub",
];

/// Membersihkan peta key-value sebelum dikirim ke Sentry/log agar nol PII bocor.
pub fn scrub_pii_map(input: &BTreeMap<String, String>) -> BTreeMap<String, String> {
    input
        .iter()
        .map(|(k, v)| {
            let lower = k.to_ascii_lowercase();
            let sensitive = SENSITIVE_KEY_FRAGMENTS
                .iter()
                .any(|frag| lower.contains(frag));
            if sensitive {
                (k.clone(), "[REDACTED]".to_string())
            } else {
                (k.clone(), scrub_pii_text(v))
            }
        })
        .collect()
}

/// Membersihkan email, nomor HP Indonesia (`+62...`, `628...`, `08...`), dan pola cookie/bearer
/// dari teks pesan error sebelum dikirim ke Sentry atau log.
pub fn scrub_pii_text(input: &str) -> String {
    let mut tokens: Vec<String> = Vec::new();
    let mut current = String::new();

    for ch in input.chars() {
        if ch.is_whitespace() || matches!(ch, ',' | ';' | '"' | '\'' | '(' | ')' | '<' | '>') {
            if !current.is_empty() {
                tokens.push(redact_token(&current));
                current.clear();
            }
            tokens.push(ch.to_string());
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(redact_token(&current));
    }

    tokens.concat()
}

fn redact_token(tok: &str) -> String {
    let lower = tok.to_ascii_lowercase();

    // 1. Cookie / Bearer / query token sensitif
    if lower.starts_with("__host-session=")
        || lower.starts_with("session=")
        || lower.starts_with("bearer")
        || lower.contains("token=")
        || lower.contains("code=")
    {
        return "[REDACTED_SECRET]".to_string();
    }

    // 2. Alamat email sederhana (a@b.c)
    if let Some(at) = tok.find('@') {
        let local = &tok[..at];
        let domain = &tok[at + 1..];
        if !local.is_empty() && domain.contains('.') && domain.len() >= 3 {
            return "[REDACTED_EMAIL]".to_string();
        }
    }

    // 3. Nomor HP Indonesia (+628..., 628..., 08..., panjang digit 9..=15)
    let digits: String = tok.chars().filter(|c| c.is_ascii_digit()).collect();
    let looks_like_phone = tok
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '.'));
    if looks_like_phone
        && (9..=15).contains(&digits.len())
        && (digits.starts_with("628") || digits.starts_with("08"))
    {
        return "[REDACTED_PHONE]".to_string();
    }

    tok.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_same_origin_strictly() {
        assert!(is_allowed_origin(
            Some("https://app.petepete.id"),
            "https://app.petepete.id/api/me"
        ));
        assert!(is_allowed_origin(
            Some("http://localhost:5173/"),
            "http://localhost:5173"
        ));
        assert!(!is_allowed_origin(
            Some("https://evil.example"),
            "https://app.petepete.id"
        ));
        assert!(!is_allowed_origin(None, "https://app.petepete.id"));
    }

    #[test]
    fn scrubs_email_phone_and_secrets_from_text_and_map() {
        let raw = "Gagal kirim ke budi@gmail.com atau +62812-3456-7890 (081398765432) cookie __Host-session=abc123";
        let scrubbed = scrub_pii_text(raw);
        assert!(!scrubbed.contains("budi@gmail.com"));
        assert!(!scrubbed.contains("62812"));
        assert!(!scrubbed.contains("081398765432"));
        assert!(!scrubbed.contains("abc123"));
        assert!(scrubbed.contains("[REDACTED_EMAIL]"));
        assert!(scrubbed.contains("[REDACTED_PHONE]"));
        assert!(scrubbed.contains("[REDACTED_SECRET]"));

        let mut map = BTreeMap::new();
        map.insert("Cookie".into(), "__Host-session=secret".into());
        map.insert("user_email".into(), "host@petepete.id".into());
        map.insert("route".into(), "/api/groups/g1".into());
        let clean = scrub_pii_map(&map);
        assert_eq!(clean.get("Cookie").map(String::as_str), Some("[REDACTED]"));
        assert_eq!(
            clean.get("user_email").map(String::as_str),
            Some("[REDACTED]")
        );
        assert_eq!(
            clean.get("route").map(String::as_str),
            Some("/api/groups/g1")
        );
    }
}
