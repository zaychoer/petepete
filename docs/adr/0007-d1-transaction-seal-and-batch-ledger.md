# 0007 — Tegakkan Invarian Double-Entry Ledger di Cloudflare D1 lewat Pola Transaction Seal & Batch

Status: accepted

Cloudflare D1 (SQLite) menolak SQL `BEGIN TRANSACTION`/`SAVEPOINT`, tidak memiliki `DEFERRABLE` constraint trigger seperti PostgreSQL, menolak JS `BigInt` (`workers-rs#1158`), dan membatasi 100 *bound parameters* per query. Untuk tetap menegakkan invarian double-entry (`SUM(amount) = 0`, `COUNT >= 2`, *append-only*) di level basis data—bukan sekadar kepercayaan kode aplikasi—kita mengunci pola **Transaction Seal** di dalam `D1Database::batch()` disertai helper adapter `bind_rupiah(i64)` dan chunking ≤ 15 baris per statement `INSERT`.

## Considered Options

- **Validasi murni di kode aplikasi (`settlement_core`) tanpa proteksi DB** — sederhana, tetapi bug mutasi atau migrasi manual di masa depan dapat meninggalkan transaksi ledger yang tidak seimbang atau mengubah baris historis.
- **Pindah ke PostgreSQL / Durable Objects SQLite** — melanggar keputusan biaya & arsitektur Cloudflare D1 ([ADR-0001](./0001-web-only-cloudflare-stack.md)).
- **Pola *Transaction Seal* + trigger *append-only* + `D1Database::batch()`** *(dipilih)* — memverifikasi `SUM(amount) = 0` & `COUNT(*) >= 2` lewat trigger `BEFORE UPDATE` pada transisi satu kali `sealed: 0 -> 1` yang dijamin wajib terjadi sebelum `COMMIT` melalui `DEFERRABLE INITIALLY DEFERRED` FK ke `ledger_seal_guard(ok = 1)`.

## Consequences

- Setiap mutasi ledger (penerbitan tagihan, pembayaran/cicilan, penggantian, pengeluaran kas, pembatalan) wajib dikirim dalam satu `D1Database::batch()` statis yang diakhiri `UPDATE ledger_txns SET sealed = 1 WHERE id = ?`.
- Seluruh nilai Rupiah `i64` (batas aman `|amount| <= 2^53 - 1`) wajib di-bind via helper `bind_rupiah(i64)` (menghindari JS `BigInt`), semua timestamp menggunakan ISO-8601 UTC `TEXT`, dan pola `DEFERRABLE` FK ini wajib diverifikasi sejak tiket fondasi pada `wrangler d1 --local` maupun staging remote D1.
