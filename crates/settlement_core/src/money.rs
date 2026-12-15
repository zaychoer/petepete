//! Rupiah integer helpers & Cloudflare D1 binding safeguards (ADR-0007).

use serde::{Deserialize, Serialize};

/// JavaScript `Number.MAX_SAFE_INTEGER` (2^53 - 1 = Rp 9.007.199.254.740.991).
/// Cloudflare D1 binding API menolak JS `BigInt`, sehingga nilai Rupiah dibatasi
/// pada rentang integer aman IEEE-754.
pub const MAX_D1_SAFE_INT: i64 = 9_007_199_254_740_991;

/// Batas konservatif baris per statement multi-row INSERT agar selalu di bawah
/// batas 100 bound parameters per query di Cloudflare D1.
pub const MAX_D1_INSERT_CHUNK_ROWS: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum D1BoundRupiah {
    /// Nilai yang muat dalam `i32` (dikirim via `D1Type::Integer(i32)`).
    Integer32(i32),
    /// Nilai di luar `i32` tetapi dalam `[-MAX_D1_SAFE_INT, MAX_D1_SAFE_INT]`.
    /// Dikirim via `D1Type::Real(f64)` dan disimpan SQLite sebagai storage class
    /// `INTEGER` eksak pada kolom berafinitas `INTEGER`.
    SafeFloat64(f64),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MoneyError {
    ExceedsD1SafeInt { amount: i64 },
}

impl std::fmt::Display for MoneyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MoneyError::ExceedsD1SafeInt { amount } => {
                write!(
                    f,
                    "nominal {amount} melewati batas integer aman Cloudflare D1 (±{MAX_D1_SAFE_INT})"
                )
            }
        }
    }
}

impl std::error::Error for MoneyError {}

/// Memvalidasi dan mengonversi nominal Rupiah `i64` menjadi representasi aman
/// bagi `workers-rs` D1 binding tanpa pernah memicu JS `BigInt`.
pub fn encode_rupiah_for_d1(amount: i64) -> Result<D1BoundRupiah, MoneyError> {
    if amount.unsigned_abs() > MAX_D1_SAFE_INT as u64 {
        return Err(MoneyError::ExceedsD1SafeInt { amount });
    }
    if let Ok(v) = i32::try_from(amount) {
        Ok(D1BoundRupiah::Integer32(v))
    } else {
        Ok(D1BoundRupiah::SafeFloat64(amount as f64))
    }
}

/// Memecah irisan data menjadi potongan paling banyak `MAX_D1_INSERT_CHUNK_ROWS`
/// (atau batas lebih kecil bila jumlah kolom per baris besar sehingga `rows * cols <= 100`).
pub fn chunk_rows_for_d1<T>(rows: &[T], params_per_row: usize) -> impl Iterator<Item = &[T]> {
    assert!(params_per_row > 0, "params_per_row must be >= 1");
    let max_by_params = (100 / params_per_row).max(1);
    let chunk_size = MAX_D1_INSERT_CHUNK_ROWS.min(max_by_params);
    rows.chunks(chunk_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_small_and_large_rupiah_safely() {
        assert_eq!(encode_rupiah_for_d1(0), Ok(D1BoundRupiah::Integer32(0)));
        assert_eq!(
            encode_rupiah_for_d1(-45_000),
            Ok(D1BoundRupiah::Integer32(-45_000))
        );
        assert_eq!(
            encode_rupiah_for_d1(i32::MAX as i64),
            Ok(D1BoundRupiah::Integer32(i32::MAX))
        );

        let fifty_billion: i64 = 50_000_000_000;
        assert_eq!(
            encode_rupiah_for_d1(fifty_billion),
            Ok(D1BoundRupiah::SafeFloat64(50_000_000_000.0))
        );
        assert_eq!(
            encode_rupiah_for_d1(-fifty_billion),
            Ok(D1BoundRupiah::SafeFloat64(-50_000_000_000.0))
        );

        assert_eq!(
            encode_rupiah_for_d1(MAX_D1_SAFE_INT + 1),
            Err(MoneyError::ExceedsD1SafeInt {
                amount: MAX_D1_SAFE_INT + 1
            })
        );
    }

    #[test]
    fn chunks_rows_respecting_d1_100_param_limit() {
        let items: Vec<usize> = (0..35).collect();
        // 5 kolom/baris -> 100/5 = 20, dibatasi MAX_D1_INSERT_CHUNK_ROWS = 15
        let chunks: Vec<usize> = chunk_rows_for_d1(&items, 5).map(|c| c.len()).collect();
        assert_eq!(chunks, vec![15, 15, 5]);

        // 8 kolom/baris -> 100/8 = 12 (< 15) -> 12 * 8 = 96 <= 100
        let chunks_wide: Vec<usize> = chunk_rows_for_d1(&items, 8).map(|c| c.len()).collect();
        assert_eq!(chunks_wide, vec![12, 12, 11]);
    }
}
