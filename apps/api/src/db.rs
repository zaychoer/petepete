use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use settlement_core::money::{encode_rupiah_for_d1, D1BoundRupiah};
use worker::d1::D1Type;

use crate::error::ApiError;

/// Mengonversi nominal Rupiah `i64` menjadi `D1Type` tanpa pernah memicu JS `BigInt`
/// (ADR-0007 / workers-rs#1158).
pub fn bind_rupiah(amount: i64) -> Result<D1Type<'static>, ApiError> {
    match encode_rupiah_for_d1(amount)
        .map_err(|e| ApiError::bad_request("INVALID_AMOUNT", e.to_string()))?
    {
        D1BoundRupiah::Integer32(v) => Ok(D1Type::Integer(v)),
        D1BoundRupiah::SafeFloat64(v) => Ok(D1Type::Real(v)),
    }
}

/// Menghasilkan token acak kriptografis URL-safe base64 (mis. 24 byte = 192-bit entropi).
pub fn random_token_b64url(num_bytes: usize) -> Result<String, ApiError> {
    let mut buf = vec![0u8; num_bytes];
    getrandom::getrandom(&mut buf)
        .map_err(|_| ApiError::internal("Gagal menghasilkan token acak"))?;
    Ok(URL_SAFE_NO_PAD.encode(buf))
}

/// Menghasilkan ID unik URL-safe berentropi 128-bit dengan prefiks domain (mis. `usr_`, `grp_`).
pub fn new_id(prefix: &str) -> Result<String, ApiError> {
    Ok(format!("{prefix}_{}", random_token_b64url(16)?))
}

/// Mengembalikan epoch detik UTC saat ini.
pub fn now_unix_secs() -> i64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() / 1000.0) as i64
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        use std::time::{SystemTime, UNIX_EPOCH};
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }
}

/// Format epoch detik UTC menjadi string ISO-8601 `YYYY-MM-DDTHH:MM:SSZ` tanpa crate berat.
pub fn format_iso8601_utc(unix_secs: i64) -> String {
    let days = unix_secs.div_euclid(86_400);
    let secs_of_day = unix_secs.rem_euclid(86_400);
    let hour = secs_of_day / 3600;
    let minute = (secs_of_day % 3600) / 60;
    let second = secs_of_day % 60;

    // Algoritma sipil Howard Hinnant (exact Gregorian)
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

pub fn now_iso8601_utc() -> String {
    format_iso8601_utc(now_unix_secs())
}

pub fn future_iso8601_utc(add_secs: i64) -> String {
    format_iso8601_utc(now_unix_secs() + add_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_iso8601_utc_accurately() {
        assert_eq!(format_iso8601_utc(0), "1970-01-01T00:00:00Z");
        // 2026-12-15T04:00:00Z
        assert_eq!(format_iso8601_utc(1_797_307_200), "2026-12-15T04:00:00Z");
    }
}
