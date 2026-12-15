---
id: WF-8
title: Menyelaraskan skema Cloudflare D1, kontrak API workers-rs, dan struktur UI Svelte SPA
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by:
  - WF-2
  - WF-6
  - WF-7
---

## Question

Bergantung pada hasil [Riset pola dan batasan workers-rs + Cloudflare D1 untuk double-entry ledger dan cron](./0002-riset-workers-rs-d1-ledger-dan-cron.md), [Merancang alur pembayaran manual, cicilan bertahap, dan arus Perlu Diganti di atas double-entry ledger](./0006-pembayaran-manual-cicilan-dan-arus-perlu-diganti.md), dan [Menentukan model autentikasi host, share link read-only, dan privasi (tanpa WA OTP)](./0007-model-autentikasi-host-share-link-dan-privasi.md).

Menerjemahkan seluruh keputusan domain, mesin kalkulasi, pembayaran manual/cicilan, dan autentikasi ke cetak biru teknis di stack **Svelte + TS + Tailwind (CF Pages) + Rust (`workers-rs`/Axum) + Cloudflare D1 (SQLite)**:

1. **Skema basis data D1 & integritas ledger:** Menetapkan daftar tabel, kolom utama, tipe data SQLite (semua uang `INTEGER` Rupiah), indeks, dukungan alokasi kredit FIFO & kesiapan kolom non-destruktif untuk P1 Payment Gateway pada `payments`, serta mekanisme penegakan double-entry ledger 3-akun (`member`, `kas`, `holding`) menggunakan *Transaction Seal* + `D1Database::batch()` sesuai hasil verifikasi batasan D1.
2. **Kontrak REST API (`workers-rs`):** Menyelaraskan daftar endpoint JSON (envelope respons, endpoint muat agregat cepat untuk dasbor/sesi/halaman peserta, endpoint mutasi CRUD & aksi transaksi `issue`, `payment`, `reimburse`, `kas-expense`, `reverse`), serta strategi penjadwalan sesi rutin via Cloudflare Cron Triggers dan update RSVP web (polling vs realtime).
3. **Arsitektur & alur layar Web SPA (Svelte):** Menyatukan struktur navigasi *mobile-first* agar terasa cepat untuk host grup rutin (Beranda Grup, Check-in & RSVP, Input Biaya ≤ 3 tap, Pratinjau & Terbitkan Tagihan, Layar Kas) sekaligus jelas untuk acara besar (Ringkasan Budget/Kategori, Tab Dasbor *Perlu Diganti* vs *Tagihan*, Pengeluaran, Peserta, Pemasukan/Cicilan, serta Modal Cepat + tombol salin/kirim WA).

## Resolution

Cetak biru teknis terpadu untuk stack **Svelte + TS + Tailwind (CF Pages) + Rust (`workers-rs`/Axum) + Cloudflare D1** dikunci beserta [ADR-0007](../docs/adr/0007-d1-transaction-seal-and-batch-ledger.md):

1. **Skema Cloudflare D1 (16 tabel inti) & integritas ledger:**
   - **Auth (3 tabel):** `users` (`email`, `google_sub`, `display_name`, `anonymized_at`), `auth_sessions` (hash SHA-256 `__Host-session`, TTL 30 hari *sliding*), `email_otps` (`code_hash`, `salt`, `attempts`, `expires_at`). State OAuth Google (`state`, `nonce`, `code_verifier`) memakai cookie `HttpOnly` bertanda tangan HMAC 10 menit (0 tabel ekstra).
   - **Domain inti (7 tabel):** `groups` (`template`, `status: active|archived`, `rounding_unit`, `payment_instructions_json`, `share_token`), `group_members` (`user_id` nullable, `phone` privat, `role`, `default_weight_centi`), `schedules` (`rrule` subset ringan WIB→UTC, `default_start_time`, `cost_template_json`, `lead_days`, `active`), `sessions` (`schedule_id` nullable, `starts_at`, `ends_at` nullable, `target_budget` nullable, `status`, `rsvp_token`, `rsvp_version`, `issued_txn_id` + partial unique index `(schedule_id, starts_at)`), `cost_items` (`quantity >= 1`, `unit_price`, `total_amount`, `paid_by_member_id`, `scope`, `notes`), `cost_item_members`, dan `session_participants` (`rsvp`, `is_billed`, `weight_centi`, `custom_amount` nullable).
   - **Billing, FIFO & Ledger 3-akun (6 tabel):** `bills` (`share`, `credit_applied`, `amount_due`, `paid_amount`, `fifo_credit_applied`, `status`, `bill_token`), `payments` (`amount`, `method`, `source` default `'manual'` & `gateway_ref` nullable untuk P1, `ledger_txn_id`, `reversed_by_txn_id`), `bill_credit_allocations` (`source_session_id`, `target_bill_id`, `amount`, `reverted_at`), `ledger_seal_guard` (`ok = 1`), `ledger_txns` (`kind`, `idempotency_key` unique per grup, `reverses_txn_id` **UNIQUE**, `reason`, `sealed` deferred FK ke `ledger_seal_guard`), dan `ledger_entries` (`account`: `member:<id>` | `kas` | `holding`, `amount` `INTEGER != 0`, indeks `(group_id, account)` untuk menghitung saldo langsung dari entri tanpa cache).
   - **Pengaman adapter D1:** Trigger *append-only* pada `ledger_entries`, trigger *Transaction Seal* (`sealed: 0 -> 1` cek `COUNT >= 2` & `SUM = 0`), semua mutasi via `D1Database::batch()` dengan chunk ≤ 15 baris/statement (< 100 param D1), helper `bind_rupiah(i64)` (bukan `BigInt`), dan timestamp ISO-8601 UTC `TEXT`.

2. **Monorepo, deployment same-origin, kontrak REST API & cron:**
   - **Monorepo:** `apps/web` (Svelte + TS + Vite + Tailwind), `apps/api` (`worker 0.8.7` + `axum 0.8` `default-features = false` + `#[worker::send]`), `crates/settlement_core` (crate murni Rust untuk `cargo test` native), `migrations/` (SQL D1).
   - **Deployment:** SPA di **Cloudflare Pages** + Rust API di **Workers Route `<domain>/api/*`** (same-origin untuk `__Host-session` + preview deployments).
   - **REST API** (envelope `{ "data": ..., "error": { "code", "message", "details?" } }`):
     - `/api/auth/{google/start,google/callback,email-otp/request,email-otp/verify,logout}`, `GET/PATCH/DELETE /api/me`.
     - Host: endpoint agregat cepat (`GET /api/groups/:gid`, `GET /api/sessions/:sid` dengan `ETag`/`rsvp_version` bagi polling host 15 dtk saat `draft`), CRUD `groups`, `members`, `schedules`, `sessions`, `costs`, `participants`, `GET /api/sessions/:sid/preview`, aksi atomik ber-`Idempotency-Key` (`issue`, `cancel-issue`, `payments`, `reimbursements`, `kas-expenses`, `reverse`), serta `GET /api/groups/:gid/ledger`.
     - Publik bebas PII (`/api/public/*`): `GET /share/:token`, `GET/POST /rsvp/:token` (rate-limited), `GET /bills/:token`.
   - **Cron:** 1 Cloudflare Cron Trigger *catch-up* `"5 */6 * * *"` (`#[event(scheduled)]`) dengan `INSERT ... ON CONFLICT DO NOTHING`.

3. **Struktur UI Svelte SPA *mobile-first*:**
   - **Onboarding adaptif (≤ 3 langkah):** Pilih *"Grup Rutin"* (template olahraga + jadwal opsional) atau *"Acara Sekali Jalan"* (otomatis buat 1 `Group` + 1 `Session` dan langsung masuk Ruang Kerja Sesi).
   - **Beranda Grup (`/g/:gid`):** 3 kartu ringkas (`Kas Grup`, `Dana di Bendahara`, status tagihan/perlu diganti), tombol *Bagikan Share Link (WA)*, dan 2 tab (**Sesi** | **Kas & Saldo**).
   - **Ruang Kerja Sesi (`/g/:gid/s/:sid`):** Header sticky adaptif (`+ Pos Biaya ≤ 3 tap` & `Pratinjau & Tagih` saat `draft`; `+ Catat Bayar/Cicilan` & `Bagikan WA` saat `billed`/`settled`), kartu *Target Budget & Rekap Kategori* otomatis tampil hanya bila `target_budget` diisi, dan **4 tab konten** (**Ringkasan** *Perlu Diganti* vs *Tagihan*, **Biaya**, **Peserta**, **Pemasukan**).
   - **3 Halaman Publik Tanpa Login:** `/share/:token` (dengan drill-down rincian tagihan bebas PII), `/rsvp/:token`, `/bill/:token`.

4. **Operasional Cloudflare & PWA ringan (2 item kabut ditutup):**
   - **Operasional:** Pemisahan `staging` & `production` (2 DB D1 di `wrangler.toml`), backup harian via GitHub Actions `wrangler d1 export --remote` + D1 Time Travel bawaan, serta Sentry (Svelte + Workers) dengan **PII scrubbing** ketat (tanpa `email`, `phone`, `token`, `Cookie`).
   - **PWA ringan:** `manifest.webmanifest` + ikon (*Add to Home Screen* di Android), **tanpa Service Worker offline cache** di MVP.
