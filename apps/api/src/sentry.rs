//! Pelapor error Sentry ringan untuk Cloudflare Workers dengan PII scrubbing ketat (PP-FND-04).

use std::collections::BTreeMap;

use serde_json::json;
use settlement_core::security::{scrub_pii_map, scrub_pii_text};
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

/// Mengurai Sentry DSN (`https://<public_key>@<host>/<project_id>`) menjadi URL envelope.
pub fn parse_sentry_envelope_url(dsn: &str) -> Option<(String, String)> {
    let trimmed = dsn.trim();
    let (scheme, rest) = trimmed.split_once("://")?;
    let (public_key, host_and_path) = rest.split_once('@')?;
    let (host, project_id) = host_and_path.rsplit_once('/')?;
    if public_key.is_empty() || host.is_empty() || project_id.is_empty() {
        return None;
    }
    let url = format!("{scheme}://{host}/api/{project_id}/envelope/");
    let auth_header = format!("Sentry sentry_version=7, sentry_key={public_key}");
    Some((url, auth_header))
}

/// Mengirim event error yang sudah dibersihkan dari PII (`email`, `phone`, `token`, `Cookie`).
/// Kegagalan pengiriman Sentry tidak pernah menggagalkan respons utama.
pub async fn capture_error(
    env: &Env,
    message: &str,
    route: &str,
    extra_tags: BTreeMap<String, String>,
) {
    let dsn = env
        .secret("SENTRY_DSN")
        .or_else(|_| env.var("SENTRY_DSN"))
        .map(|v| v.to_string())
        .unwrap_or_default();

    let Some((envelope_url, sentry_auth)) = parse_sentry_envelope_url(&dsn) else {
        return;
    };

    let environment = env
        .var("SENTRY_ENVIRONMENT")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "development".to_string());

    let clean_message = scrub_pii_text(message);
    let clean_route = scrub_pii_text(route);
    let mut tags = scrub_pii_map(&extra_tags);
    tags.insert("layer".to_string(), "API".to_string());
    tags.insert("route".to_string(), clean_route);

    let event_id = crate::db::random_token_b64url(16)
        .unwrap_or_else(|_| "00000000000000000000000000000000".to_string());
    let hex_event_id: String = hex::encode(event_id.as_bytes()).chars().take(32).collect();

    let header_line = json!({
        "event_id": hex_event_id,
        "dsn": dsn,
    });
    let item_header = json!({ "type": "event" });
    let payload = json!({
        "event_id": hex_event_id,
        "level": "error",
        "platform": "rust",
        "environment": environment,
        "message": clean_message,
        "tags": tags,
    });

    let envelope = format!("{header_line}\n{item_header}\n{payload}");
    let headers = Headers::new();
    let _ = headers.set("Content-Type", "application/x-sentry-envelope");
    let _ = headers.set("X-Sentry-Auth", &sentry_auth);

    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(envelope.into()));

    if let Ok(req) = Request::new_with_init(&envelope_url, &init) {
        let _ = Fetch::Request(req).send().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_sentry_dsn() {
        let parsed = parse_sentry_envelope_url("https://abc123@o99.ingest.sentry.io/42");
        assert_eq!(
            parsed,
            Some((
                "https://o99.ingest.sentry.io/api/42/envelope/".to_string(),
                "Sentry sentry_version=7, sentry_key=abc123".to_string()
            ))
        );
        assert_eq!(parse_sentry_envelope_url(""), None);
    }
}
