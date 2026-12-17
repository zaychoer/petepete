---
id: WF-16
title: Merancang skema migrasi D1, kontrak REST API, dan transaksi batch untuk Revisi Tagihan
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by:
  - WF-15
---

## Question

Menyelaraskan seluruh keputusan domain ([Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal](./0011-model-siklus-hidup-sesi-revisi-tagihan-dan-evaluasi-dp.md)), kalkulasi delta ledger ([Merumuskan aturan kalkulasi delta dan pembukuan append-only 3-akun saat Revisi Tagihan](./0012-aturan-kalkulasi-delta-dan-ledger-revisi-tagihan.md)), rekonsiliasi FIFO ([Menetapkan interaksi Revisi Tagihan dengan alokasi FIFO dan Penggantian Talangan](./0013-interaksi-revisi-tagihan-dengan-fifo-dan-penggantian-talangan.md)), UX mode Revisi ([Merancang alur UX proses input data, guardrail penerbitan, dan pengalaman mode Revisi](./0014-alur-ux-proses-input-data-guardrail-dan-mode-revisi.md)), dan transparansi riwayat publik ([Menentukan transparansi riwayat revisi pada Tautan Tagihan, Tautan Berbagi, dan pesan WhatsApp](./0015-transparansi-riwayat-revisi-tautan-publik-dan-wa.md)) ke dalam skema database Cloudflare D1 dan kontrak REST API `workers-rs`:

1. **Skema migrasi D1 (`0003_session_revisions.sql`):**
   - Bagaimana memperluas constraint `CHECK` pada `ledger_txns.kind` di SQLite/D1 untuk menambahkan `'session_revision'` (karena SQLite tidak mendukung `ALTER TABLE ... ALTER CONSTRAINT` tanpa recreate table atau strategi aman lain tanpa merusak trigger *append-only* dan data produksi)?
   - Tabel & kolom apa yang dibutuhkan untuk menyimpan riwayat revisi (`session_revisions` dengan `revision_no`, `reason`, `ledger_txn_id` nullable, `created_by_user_id`, `created_at`, plus ringkasan delta per peserta untuk `Bill Link` & `Share Link`)?
   - Kolom baru apa pada `sessions` (`revision_count` / `last_revised_at`) atau `bills` (`last_revision_delta`, `previous_share`) agar pembacaan publik tetap cepat?
2. **Kontrak REST API (`workers-rs`):**
   - Endpoint **Pratinjau Revisi** (`POST /api/sessions/:sid/revise/preview`): bentuk payload usulan perubahan (`cost_items` & `participants` penuh vs patch), respons perbandingan Sebelum vs Sesudah per peserta, serta daftar peringatan (`over_reimbursed_warnings`, `prior_credit_consumed_warnings`, `kas_negative_blocked`).
   - Endpoint **Terapkan Revisi** (`POST /api/sessions/:sid/revise`, wajib `Idempotency-Key` & `reason`): respons atomik & idempoten.
   - Pembaruan respons `GET /api/sessions/:sid`, `GET /api/public/bills/:token`, `GET /api/public/share/:token`, dan `GET /api/groups/:gid/ledger` untuk menyertakan riwayat revisi bebas PII.
3. **Batas `D1Database::batch()` & atomisitas:** Bagaimana menyusun urutan statement dalam 1 `D1Database::batch()` (update `cost_items` & `session_participants` + insert `session_revision` ledger txn + seal `0->1` + update/insert/void `bills` + rollback & apply ulang `bill_credit_allocations` + insert `session_revisions`) agar setiap statement jauh di bawah batas 100 parameter D1 dan aman terhadap replay idempoten?

## Resolution

Keputusan disahkan dalam satu ronde:

1. **Migrasi D1 `0003_session_revisions.sql`:**
   - Membangun ulang tabel `ledger_txns` secara aman (`PRAGMA foreign_keys = OFF`, salin data ke `ledger_txns_new` dengan tambahan `'session_revision'` di `CHECK(kind IN ...)` dan kewajiban `reason` pada `('reversal', 'kas_expense', 'session_revision')`, rename, buat ulang index + 3 trigger *append-only/seal*, lalu `PRAGMA foreign_keys = ON`) dan menambahkan index `idx_ledger_txns_ref ON ledger_txns(ref_type, ref_id, kind)`.
   - Menambahkan tabel `session_revisions` (`id`, `session_id`, `revision_no`, `reason`, `ledger_txn_id` nullable, `prev_total_cost`, `new_total_cost`, `kas_delta_change`, `idempotency_key` dengan `UNIQUE(session_id, idempotency_key) WHERE idempotency_key IS NOT NULL`, `created_by_user_id`, `created_at`) agar revisi nominal maupun non-nominal Rp 0 sama-sama idempoten.
   - Menambahkan tabel `session_revision_member_deltas` (`id`, `revision_id`, `member_id`, `prev_is_billed`, `new_is_billed`, `prev_share`, `new_share`, `prev_talangan`, `new_talangan`, `prev_status`, `new_status`, `UNIQUE(revision_id, member_id)`).
   - Menambahkan kolom `revision_count INTEGER NOT NULL DEFAULT 0` dan `last_revised_at TEXT` pada tabel `sessions`.
   - Migrasi wajib diuji di D1 lokal (`db:migrate:local`) pada data eksisting sebelum dijalankan ke produksi.
2. **Kontrak Endpoint Revisi (`workers-rs`):**
   - `POST /api/sessions/:sid/revise/preview`: menerima snapshot penuh `cost_items` & `participants`, mengembalikan `valid`, `validation_error`, `kas_negative_blocked`, `summary` (`prev_total_cost`, `new_total_cost`, `prev_kas_delta`, `new_kas_delta`, `delta_kas`, `has_ledger_changes`), `member_diffs` (sebelum vs sesudah per anggota), serta `warnings` (`over_reimbursed`, `prior_credit_consumed`, `fifo_impacted_sessions`).
   - `POST /api/sessions/:sid/revise`: menerima snapshot penuh yang sama + `reason` (1 sampai 200 karakter) + `expected_rsvp_version` (*optimistic locking*, mengembalikan `409 STALE_SESSION_VERSION` bila versi sesi sudah berubah) + wajib header `Idempotency-Key`.
3. **Perluasan Payload Baca (Non-Breaking):**
   - `GET /api/sessions/:sid`: menambah `session.revision_count`, `session.last_revised_at`, dan `revisions`.
   - `GET /api/public/bills/:token`: menambah `revision_count`, `latest_revision`, dan `revision_history` (khusus delta pemilik token, bebas PII), serta tetap mengembalikan `200 OK` untuk tagihan `void`.
   - `GET /api/public/share/:token`: menambah `revision_count` & `revisions` ringkas bebas PII individu per sesi.
   - `GET /api/groups/:gid/ledger`: mengenali `kind = 'session_revision'` (label `"Revisi Tagihan"`, tanpa opsi reverse langsung).
4. **Atomisitas `D1Database::batch()` & `cancel-issue`:**
   - `POST /api/sessions/:sid/revise` mengeksekusi seluruh penulisan dalam 1 `D1Database::batch()` atomik (tiap statement <= 12 parameter): update `cost_items`/`cost_item_members`/`session_participants` -> (jika ada delta nominal) insert `ledger_txns(kind='session_revision', sealed=0)` + `ledger_entries` + seal `0->1` -> update/insert/void `bills` di tempat -> rollback & apply ulang FIFO `bill_credit_allocations` + sinkronkan status sesi terdampak -> insert `session_revisions` + `session_revision_member_deltas` -> update `sessions`.
   - `POST /api/sessions/:sid/cancel-issue` (0 pembayaran aktif) menjumlahkan efek bersih `session_issue` + seluruh `session_revision` sesi tersebut lalu membalik penuh dalam 1 batch dan mereset `revision_count = 0` saat kembali ke `draft`.
