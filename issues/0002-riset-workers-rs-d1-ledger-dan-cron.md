---
id: WF-2
title: Riset pola dan batasan workers-rs + Cloudflare D1 untuk double-entry ledger dan cron
status: closed
labels:
  - wayfinder:research
parent: WF-1
assignee: research-subagent
blocked_by: []
---

## Question

Verifikasi fakta primer dari dokumentasi resmi Cloudflare dan ekosistem `workers-rs` untuk memastikan tulang punggung double-entry ledger dan penjadwalan sesi rutin dari `Petepete MVP` bisa berjalan bersih di stack baru (Rust di Cloudflare Workers + Cloudflare D1 SQLite):

1. **Transaksi atomik & penegakan invarian ledger di D1:** Bagaimana cara kerja `D1Database::batch` dibanding SQL `BEGIN TRANSACTION` / `SAVEPOINT` di Cloudflare D1? Apakah D1 mendukung SQLite `TRIGGER` untuk menegakkan (a) proteksi append-only (menolak `UPDATE`/`DELETE` pada `ledger_entries`) dan (b) jaminan saldo per transaksi = 0 (`SUM(amount) = 0`), atau ada batasan D1 (seperti tidak mendukung `DEFERRABLE` constraint trigger seperti PostgreSQL) sehingga pengecekan nol-seimbang harus diterapkan dengan pola alternatif?
2. **`workers-rs` + Axum di WASM (`wasm32-unknown-unknown`):** Bagaimana dukungan terbaru `worker` crate (workers-rs) terhadap D1 bindings, router Axum (jika dipakai), batasan ukuran bundle/CPU time free & paid plan, serta pemisahan crate murni Rust (`settlement_core`) untuk unit test lokal tanpa runtime Workers.
3. **Cloudflare Cron Triggers di `workers-rs`:** Apakah Cron Triggers berjalan mulus di handler Rust `#[event(scheduled)]` untuk membuat sesi rutin (menggantikan Oban Cron), dan bagaimana pola idempotensi/deduplikasi jika cron berjalan ulang?
4. **Update RSVP web tanpa Phoenix Channels:** Bandingkan kesederhanaan & biaya polling ringan ke D1 vs Cloudflare Durable Objects / WebSocket untuk kebutuhan RSVP peserta di halaman web.

## Resolution

Riset primer selesai dan didokumentasikan lengkap di [docs/research/workers-rs-d1-ledger-dan-cron.md](../docs/research/workers-rs-d1-ledger-dan-cron.md). Ringkasan hasil terverifikasi:

1. **Transaksi atomik & invarian ledger di D1:** D1 menolak explicit SQL `BEGIN`/`COMMIT`/`SAVEPOINT`; seluruh transaksi atomik wajib melalui `D1Database::batch()` (statis, 1 batch = 1 query terhadap batas invokasi, *auto-rollback* jika ada statement gagal, batas 100 *bound parameters* per query). SQLite mendukung trigger `BEFORE UPDATE`/`BEFORE DELETE` + `RAISE(ABORT, ...)` untuk proteksi *append-only*, tetapi **tidak** memiliki `DEFERRABLE` constraint trigger atau `FOR EACH STATEMENT` trigger seperti PostgreSQL. Penegakan `SUM(amount) = 0` di level DB diterapkan lewat **pola *Transaction Seal*** (`BEFORE UPDATE` pada `ledger_txns` saat transisi `sealed: 0 -> 1` memverifikasi `COUNT(*) >= 2` & `SUM(amount) = 0`) + **`DEFERRABLE INITIALLY DEFERRED` FK `ledger_seal_guard`** (mencegah commit tanpa seal), diperkuat tipe domain `BalancedLedgerTxn` di `settlement_core`.
2. **`workers-rs` + Axum + `settlement_core`:** `worker` `0.8.7` mendukung D1 (`features = ["http", "d1"]`) dan Axum `0.8` (`default-features = false`), dengan macro `#[worker::send]` untuk mengatasi binding Cloudflare yang `!Send`. Cloudflare telah mengganti batas ukuran bundle lama (3/10 MiB gzip) menjadi **64 MiB *uncompressed*** untuk Free & Paid (tetap ada batas 1 dtk startup, 128 MB RAM, dan **10 ms CPU time di Free plan** vs 30 dtk–5 mnt di Paid). **Temuan kritis:** D1 menolak JS `BigInt` dan `D1Type::Integer` hanya menerima `i32` (`workers-rs#1158`), sehingga adapter D1 harus memakai helper `bind_rupiah(i64)` (aman hingga $2^{53}-1$ via `i32`/`Real(f64)` → SQLite `INTEGER` affinity) dan timestamp memakai ISO-8601 UTC `TEXT`. `crates/settlement_core` dipisahkan sebagai crate Rust murni di Cargo workspace agar `cargo test` berjalan native.
3. **Cloudflare Cron Triggers di `workers-rs`:** Berjalan via `#[event(scheduled)]` + `[triggers] crons` di `wrangler.toml`, selalu **UTC** (`00:05 WIB` = `"5 17 * * *"`), **tanpa *auto-retry*** jika gagal, dan tetap dapat mengalami duplikasi langka. Gunakan 1 jadwal *catch-up* berkala (`"5 */6 * * *"` — hemat kuota 5 cron di Free plan) + `UNIQUE(event_id, starts_at)` + `INSERT ... ON CONFLICT DO NOTHING` di D1 agar idempoten sekaligus *self-healing*.
4. **Update RSVP web:** **Polling ringan ke D1** dipilih untuk MVP (khusus layar host, interval 15 dtk, jeda otomatis via *Page Visibility API*, dan `sessions.rsvp_version`/`ETag` `304 Not Modified` = 1 `rows_read`). Jauh di bawah kuota Free (100k req/hari, 5M rows read/hari) tanpa kompleksitas dual-state D1↔Durable Objects, sementara DO WebSocket Hibernation tetap terbuka sebagai jalur upgrade P1.
