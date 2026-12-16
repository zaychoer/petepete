//! Adapter pengiriman Email OTP tipis (Zoho ZeptoMail, Resend, Brevo, atau Console dev - PP-AUTH-02).

use serde_json::json;
use worker::{Env, Fetch, Headers, Method, Request, RequestInit};

use crate::error::ApiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmailProvider {
    ZeptoMail,
    Resend,
    Brevo,
    Console,
}

pub fn resolve_provider(raw: &str) -> EmailProvider {
    match raw.trim().to_ascii_lowercase().as_str() {
        "zeptomail" | "zoho" => EmailProvider::ZeptoMail,
        "brevo" => EmailProvider::Brevo,
        "console" => EmailProvider::Console,
        _ => EmailProvider::Resend,
    }
}

fn format_zeptomail_auth_header(raw_key: &str) -> String {
    let trimmed = raw_key.trim();
    let lower = trimmed.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("zoho-enczapikey") {
        let prefix_len = trimmed.len() - rest.len();
        let token = trimmed[prefix_len..].trim();
        format!("Zoho-enczapikey {token}")
    } else {
        format!("Zoho-enczapikey {trimmed}")
    }
}

pub fn is_valid_email(email: &str) -> bool {
    let trimmed = email.trim();
    if trimmed.len() < 5 || trimmed.len() > 254 || trimmed.contains(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = trimmed.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !domain.is_empty()
        && !domain.contains('@')
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
}

pub async fn send_otp_email(env: &Env, to_email: &str, code: &str) -> Result<(), ApiError> {
    let provider_str = env
        .var("EMAIL_PROVIDER")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "resend".to_string());
    let provider = resolve_provider(&provider_str);

    let from_addr = env
        .var("EMAIL_FROM")
        .map(|v| v.to_string())
        .unwrap_or_else(|_| "Petepete <auth@petepete.id>".to_string());

    let subject = format!("{code} adalah kode masuk Petepete Anda");
    let text = format!(
        "Halo,\n\nKode masuk Petepete Anda: {code}\nBerlaku selama 10 menit dan hanya bisa digunakan sekali.\n\nJangan bagikan kode ini ke siapa pun. Jika Anda tidak meminta kode ini, abaikan email ini."
    );
    let html = format!(
        "<div style=\"font-family:sans-serif;max-width:420px;margin:0 auto;padding:16px;\">\
         <h2 style=\"margin:0 0 8px;\">Kode Masuk Petepete</h2>\
         <p style=\"margin:0 0 16px;color:#334155;\">Masukkan 6 digit kode berikut di halaman login Petepete:</p>\
         <div style=\"font-size:32px;font-weight:700;letter-spacing:6px;padding:14px 18px;background:#f1f5f9;border-radius:10px;text-align:center;\">{code}</div>\
         <p style=\"margin:16px 0 0;font-size:12px;color:#64748b;\">Kode berlaku 10 menit. Jangan bagikan kode ini ke siapa pun.</p>\
         </div>"
    );

    match provider {
        EmailProvider::Console => {
            let is_local_dev = env
                .var("COOKIE_SECURE")
                .map(|v| v.to_string() == "false")
                .unwrap_or(false)
                && env
                    .var("SENTRY_ENVIRONMENT")
                    .map(|v| v.to_string() == "development")
                    .unwrap_or(false);
            if is_local_dev {
                worker::console_log!(
                    "EMAIL_PROVIDER=console [DEV]: Kode OTP = {} (PII email tidak dicatat ke log)",
                    code
                );
            } else {
                worker::console_log!(
                    "EMAIL_PROVIDER=console: OTP 6 digit diterbitkan (PII email & kode tidak dicatat ke log)"
                );
            }
            Ok(())
        }
        EmailProvider::ZeptoMail => {
            let api_key = env
                .secret("ZEPTOMAIL_API_KEY")
                .or_else(|_| env.var("ZEPTOMAIL_API_KEY"))
                .map(|v| v.to_string())
                .map_err(|_| ApiError::internal("Konfigurasi ZEPTOMAIL_API_KEY belum diatur."))?;

            let api_url = env
                .var("ZEPTOMAIL_API_URL")
                .map(|v| v.to_string())
                .unwrap_or_else(|_| "https://api.zeptomail.com/v1.1/email".to_string());

            let (sender_name, sender_email) = parse_from_header(&from_addr);
            let payload = json!({
                "from": {
                    "address": sender_email,
                    "name": sender_name,
                },
                "to": [
                    {
                        "email_address": {
                            "address": to_email,
                        }
                    }
                ],
                "subject": subject,
                "textbody": text,
                "htmlbody": html,
            });

            let headers = Headers::new();
            let _ = headers.set("Accept", "application/json");
            let _ = headers.set("Content-Type", "application/json");
            let _ = headers.set("Authorization", &format_zeptomail_auth_header(&api_key));

            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(headers)
                .with_body(Some(payload.to_string().into()));

            let req = Request::new_with_init(api_url.trim(), &init)?;
            let resp = Fetch::Request(req).send().await?;
            if resp.status_code() >= 400 {
                return Err(ApiError::internal(
                    "Gagal mengirim email OTP melalui ZeptoMail. Coba lagi beberapa saat.",
                ));
            }
            Ok(())
        }
        EmailProvider::Resend => {
            let api_key = env
                .secret("RESEND_API_KEY")
                .or_else(|_| env.var("RESEND_API_KEY"))
                .map(|v| v.to_string())
                .map_err(|_| ApiError::internal("Konfigurasi RESEND_API_KEY belum diatur."))?;

            let payload = json!({
                "from": from_addr,
                "to": [to_email],
                "subject": subject,
                "text": text,
                "html": html,
            });

            let headers = Headers::new();
            let _ = headers.set("Content-Type", "application/json");
            let _ = headers.set("Authorization", &format!("Bearer {api_key}"));

            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(headers)
                .with_body(Some(payload.to_string().into()));

            let req = Request::new_with_init("https://api.resend.com/emails", &init)?;
            let resp = Fetch::Request(req).send().await?;
            if resp.status_code() >= 400 {
                return Err(ApiError::internal(
                    "Gagal mengirim email OTP melalui Resend. Coba lagi beberapa saat.",
                ));
            }
            Ok(())
        }
        EmailProvider::Brevo => {
            let api_key = env
                .secret("BREVO_API_KEY")
                .or_else(|_| env.var("BREVO_API_KEY"))
                .map(|v| v.to_string())
                .map_err(|_| ApiError::internal("Konfigurasi BREVO_API_KEY belum diatur."))?;

            let (sender_name, sender_email) = parse_from_header(&from_addr);
            let payload = json!({
                "sender": { "name": sender_name, "email": sender_email },
                "to": [{ "email": to_email }],
                "subject": subject,
                "textContent": text,
                "htmlContent": html,
            });

            let headers = Headers::new();
            let _ = headers.set("Content-Type", "application/json");
            let _ = headers.set("api-key", &api_key);

            let mut init = RequestInit::new();
            init.with_method(Method::Post)
                .with_headers(headers)
                .with_body(Some(payload.to_string().into()));

            let req = Request::new_with_init("https://api.brevo.com/v3/smtp/email", &init)?;
            let resp = Fetch::Request(req).send().await?;
            if resp.status_code() >= 400 {
                return Err(ApiError::internal(
                    "Gagal mengirim email OTP melalui Brevo. Coba lagi beberapa saat.",
                ));
            }
            Ok(())
        }
    }
}

fn parse_from_header(from: &str) -> (&str, &str) {
    if let (Some(lt), Some(gt)) = (from.find('<'), from.find('>')) {
        if lt < gt {
            return (from[..lt].trim(), from[lt + 1..gt].trim());
        }
    }
    ("Petepete", from.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_email_and_parses_provider() {
        assert!(is_valid_email("budi@gmail.com"));
        assert!(!is_valid_email("budi"));
        assert!(!is_valid_email("a b@gmail.com"));
        assert_eq!(resolve_provider("zeptomail"), EmailProvider::ZeptoMail);
        assert_eq!(resolve_provider("zoho"), EmailProvider::ZeptoMail);
        assert_eq!(resolve_provider("brevo"), EmailProvider::Brevo);
        assert_eq!(resolve_provider("resend"), EmailProvider::Resend);
        assert_eq!(
            parse_from_header("Petepete <noreply@auth.petepete.zaycho.id>"),
            ("Petepete", "noreply@auth.petepete.zaycho.id")
        );
        assert_eq!(
            format_zeptomail_auth_header("wSsWdt123"),
            "Zoho-enczapikey wSsWdt123"
        );
        assert_eq!(
            format_zeptomail_auth_header("Zoho-enczapikey wSsWdt123"),
            "Zoho-enczapikey wSsWdt123"
        );
        assert_eq!(
            format_zeptomail_auth_header("  zoho-enczapikey   wSsWdt123  "),
            "Zoho-enczapikey wSsWdt123"
        );
    }
}
