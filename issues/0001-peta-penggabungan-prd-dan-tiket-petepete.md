---
id: WF-1
title: Peta Penggabungan PRD & Tiket MVP Petepete
status: closed
labels:
  - wayfinder:map
parent: null
assignee: null
---

## Destination

Menghasilkan satu **PRD & Spec Teknis terpadu + backlog tiket MVP yang sudah direkonsiliasi** (dilengkapi `GLOSSARY.md` dan ADR untuk keputusan kunci) dengan menggabungkan tulang punggung [Petepete MVP](../Petepete%20MVP%20%E2%80%94%20Spec%20Teknis%20%26%20Tiket%20Pengembangan%20%281%29.md) dan fitur pilihan dari [brainstroming.md](../brainstroming.md), siap untuk hand-off ke implementasi (tanpa menulis kode produksi di dalam peta ini).

## Notes

- **Domain & Segmen:** Manajemen patungan biaya kelompok & kas bersama di Indonesia. Segmen peluncuran pertama (*beachhead*) adalah **host grup rutin** (olahraga/komunitas seperti futsal, badminton, padel) dengan dukungan kuat untuk **acara sekali jalan (`one_off`)** (sewa vila, outing, panitia acara) di atas tulang punggung **`Group → Session` (dengan `Schedule` opsional)** + double-entry ledger. Kosakata kanonis ada di [GLOSSARY.md](../GLOSSARY.md).
- **Keputusan yang sudah dikunci (lihat ADR):**
  - Tech stack: **Web-only SPA (Svelte + TypeScript + Vite + Tailwind CSS di Cloudflare Pages) + Rust (`workers-rs` / Axum di Cloudflare Workers) + Cloudflare D1 (SQLite)** — [ADR-0001](../docs/adr/0001-web-only-cloudflare-stack.md).
  - Pembayaran MVP: **Manual dulu**, Payment Gateway di-skip ke P1 — [ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md).
  - Autentikasi MVP: **Skip WhatsApp OTP lokal** untuk memangkas biaya — [ADR-0003](../docs/adr/0003-skip-local-whatsapp-otp-for-auth.md).
  - Hierarki domain: **`Group → Session` dengan `Schedule` opsional** (memensiunkan istilah `Event`) — [ADR-0004](../docs/adr/0004-group-session-optional-schedule.md).
  - Buku kas: **Double-entry ledger 3-akun (`member:<id>`, `kas`, `holding`)** — [ADR-0005](../docs/adr/0005-three-account-double-entry-ledger.md).
  - Autentikasi & akses: **Google OAuth + Email OTP 6 digit (same-origin `__Host-session`), peserta tanpa login lewat 3 tautan publik bebas PII** — [ADR-0006](../docs/adr/0006-google-oauth-and-email-otp-same-origin-auth.md).
  - Integritas ledger di D1: **Pola *Transaction Seal* + trigger *append-only* + `D1Database::batch()` + `bind_rupiah(i64)`** — [ADR-0007](../docs/adr/0007-d1-transaction-seal-and-batch-ledger.md).
- **Kendala kapasitas:** Solo developer + bantuan AI, anggaran scope ketat ~8–12 minggu (setara ≤ ~120 SP). Prinsip kurasi wajib berlaku: memasukkan fitur baru berarti menyederhanakan atau menggeser fitur lain ke P1.
- **Konvensi tracker:** Local-markdown tracker di folder `issues/`. Tiket anak menyimpan `parent: WF-1` dan `blocked_by` pada frontmatter YAML.
- **Skills wajib per sesi:** Konsultasikan `grilling` dan `domain-modeling` untuk setiap tiket `wayfinder:grilling`; konsultasikan `research` untuk tiket `wayfinder:research`. Buat dan perbarui `GLOSSARY.md` secara inline sejak istilah domain pertama disepakati; tambahkan ADR di `docs/adr/` hanya jika keputusan sulit dibalik, mengejutkan tanpa konteks, dan merupakan hasil trade-off nyata.
- **Referensi sumber:** [Petepete MVP — Spec Teknis & Tiket Pengembangan (1).md](../Petepete%20MVP%20%E2%80%94%20Spec%20Teknis%20%26%20Tiket%20Pengembangan%20%281%29.md) dan [brainstroming.md](../brainstroming.md).

## Decisions so far

<!-- the index: one line per closed ticket, enough to judge relevance, then zoom the link for the detail the ticket holds -->

- [Riset pola dan batasan workers-rs + Cloudflare D1 untuk double-entry ledger dan cron](./0002-riset-workers-rs-d1-ledger-dan-cron.md): D1 menolak `BEGIN`/`SAVEPOINT` dan `BigInt` (`workers-rs#1158`, batas 100 param/query), sehingga ledger memakai `D1Database::batch()` + pola *Transaction Seal* (`sealed: 0->1` mengecek `SUM(amount)=0` & `COUNT>=2` + deferred FK + trigger *append-only*); `worker 0.8.7` + `axum 0.8` aman di batas 64 MiB *uncompressed* (CPU Free 10 ms) dengan `settlement_core` terpisah; cron pakai jadwal UTC *catch-up* `"5 */6 * * *"` + `UNIQUE(event_id, starts_at)`; RSVP MVP memakai polling ringan host (15 dtk + `rsvp_version`/ETag).
- [Riset opsi autentikasi zero/low-cost untuk Web SPA di Cloudflare Workers](./0003-riset-autentikasi-zero-cost-web-spa-cloudflare.md): Google OAuth 2.0/OIDC gratis tetapi diblokir di WebView WhatsApp (`403 disallowed_useragent`), sehingga perlu dipasangkan dengan Email OTP 6 digit (Resend 100/hari atau Brevo 300/hari) memakai cookie same-origin `__Host-session`, tunda Passkey, hindari PIN-only (terbentur batas PBKDF2 100k & CPU 10ms Workers Free), dan anonimisasi permanen `"Mantan anggota"` selaras UU PDP.
- [Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md](./0004-model-domain-terpadu-dan-adopsi-fitur-acara.md): Hierarki disederhanakan ke `Group → Session` + `Schedule` opsional ([ADR-0004](../docs/adr/0004-group-session-optional-schedule.md), [GLOSSARY.md](../GLOSSARY.md)); `target_budget` opsional, rekap kategori, `qty × unit_price` opsional (`qty` integer `≥ 1`), RSVP Web (aktif saat `draft` dengan tinjauan Host), dan `Custom Share` (`custom_amount`) masuk MVP; `vendor_payment_status` ditunda ke P1.
- [Merumuskan aturan mesin kalkulasi settlement_core (biaya kustom, subset, bobot, dan pembulatan ke kas)](./0005-aturan-mesin-kalkulasi-settlement-core.md): `settlement_core` memakai `weight_centi` (`1,00× = 100`) & akumulasi rasional eksak `i128` tanpa float; `Custom Share` = total final sesi (tidak ikut `subset`, tidak dibulatkan); `rounding_unit ∈ {1, 100, 500, 1000}` selalu `ceil` dengan selisih masuk `kas`; `amount_due` memotong kredit lama (`> 0`) + talangan sesi ini; penalang boleh tidak ikut patungan; 5 *golden test cases* & aturan validasi dikunci.
- [Merancang alur pembayaran manual, cicilan bertahap, dan arus Perlu Diganti di atas double-entry ledger](./0006-pembayaran-manual-cicilan-dan-arus-perlu-diganti.md): Ledger 3-akun (`member:<id>`, `kas`, `holding`) dengan 5 transaksi *append-only* (`session_issue`, `bill_payment`, `reimbursement`, `kas_expense`, `reversal`) tanpa batas keras 24 jam ([ADR-0005](../docs/adr/0005-three-account-double-entry-ledger.md)); 1 `Bill` mendukung banyak `Payment` cicilan (`0 < nominal <= sisa`) + shortcut 1-klik *Tandai Lunas*; carry-over & *Perlu Diganti* bersatu di `saldo(member) > 0` dengan rekonsiliasi FIFO (rollback atomik saat *Batalkan Tagihan*); Instruksi Pembayaran manual + tombol salin & konfirmasi WA di halaman tagihan peserta; kompatibel non-destruktif untuk P1 Gateway.
- [Menentukan model autentikasi host, share link read-only, dan privasi (tanpa WA OTP)](./0007-model-autentikasi-host-share-link-dan-privasi.md): Login Host memakai Google OAuth + Email OTP 6 digit (Resend Free 100/hari, adapter mudah pindah Brevo; 10 menit, SHA-256+salt, maks 5 salah, 5/jam/email) pada same-origin `__Host-session` (`<domain>/api/*`) ([ADR-0006](../docs/adr/0006-google-oauth-and-email-otp-same-origin-auth.md)); peserta 100% tanpa login lewat *Share Link* (dengan drill-down rincian tagihan bebas PII), *RSVP Link* (`POST`), dan *Bill Link* (token ≥ 128-bit, opt-in WA Host); tambah fitur Arsip Grup agar hapus akun anonimisasi permanen `"Mantan anggota"` memenuhi UU PDP.
- [Menyelaraskan skema Cloudflare D1, kontrak API workers-rs, dan struktur UI Svelte SPA](./0008-skema-d1-kontrak-api-dan-struktur-ui-web-spa.md): Skema 16 tabel D1 + *Transaction Seal* & `UNIQUE(reverses_txn_id)` ([ADR-0007](../docs/adr/0007-d1-transaction-seal-and-batch-ledger.md)); monorepo (`apps/web`, `apps/api`, `crates/settlement_core`, `migrations/`) pada CF Pages + Workers Route `<domain>/api/*`; REST API agregat + aksi idempoten + cron `"5 */6 * * *"` + polling RSVP 15 dtk; UI Svelte 2 level + 4 tab Sesi adaptif + 3 halaman publik; staging/prod D1 + backup harian `wrangler d1 export` + Sentry bebas PII + PWA manifest ringan tanpa Service Worker cache.
- [Kurasi scope akhir MVP, monetisasi/pengingat web, dan rekomposisi backlog tiket terpadu](./0009-kurasi-scope-akhir-dan-rekomposisi-backlog-tiket-mvp.md): Pengingat WA (`wa.me` + salin teks + kartu "Ingatkan X orang" H+1) & render kartu ringkasan sesi PNG via HTML5 Canvas 2D client-side; `lead_days` default H-3 (1–7 hari); flag `groups.plan` ringan manual tanpa billing; beta web 5–10 grup + 4 metrik; rekomposisi backlog menjadi **9 Epic, 32 Tiket (89 SP, 5 sprint / 10 minggu)** diterbitkan di [PRD-dan-Spec-Teknis-Petepete-MVP.md](../docs/PRD-dan-Spec-Teknis-Petepete-MVP.md).

## Not yet specified

<!-- in-scope fog you can't ticket yet; graduates as the frontier advances -->

*(Kosong — seluruh kabut menuju destinasi telah terselesaikan.)*

## Out of scope

<!-- work ruled beyond the destination; closed, never graduates -->

- **Payment Gateway & settlement otomatis (Xendit/Midtrans, sub-account host, KYC perorangan, webhook pembayaran, QRIS/VA/e-wallet dinamis, pembagian `fee_bearer`)** — di-skip dari MVP untuk memangkas 22 SP jalur kritis & friksi KYC; masuk P1 ([ADR-0002](../docs/adr/0002-manual-payment-first-skip-gateway.md)).
- **Autentikasi WhatsApp OTP lokal & fallback SMS** — di-skip untuk memangkas biaya operasional per OTP dan kompleksitas vendor/Meta ([ADR-0003](../docs/adr/0003-skip-local-whatsapp-otp-for-auth.md)).
- **Aplikasi mobile native (Flutter Android & iOS, FCM native push, rilis Google Play Store)** — digantikan oleh Web-only SPA *mobile-first* di Cloudflare Pages ([ADR-0001](../docs/adr/0001-web-only-cloudflare-stack.md)).
- **Stack Elixir/Phoenix, PostgreSQL, Oban, Phoenix Channels, Next.js/Vercel, dan Fly.io** — digantikan oleh Svelte + Rust (`workers-rs`/Axum) + Cloudflare D1 ([ADR-0001](../docs/adr/0001-web-only-cloudflare-stack.md)).
- **Unggah foto struk/nota (Cloudflare R2) & scan struk OCR** — diparkir ke V2/P1.
- **Ekspor laporan CSV / Excel / PDF** — diparkir ke V2/P1.
- **Optimasi saran transfer otomatis (*who-pays-whom*)** — diparkir ke Fase 3 / P2.
- **Multi-admin / co-host & deposit / top-up saldo kas** — diparkir ke P1.
- **Status pembayaran ke vendor (`Lunas / DP / Belum Bayar` pada `Cost Item` / Accounts Payable)** — ditunda ke P1 (cukup `notes` opsional di MVP) agar tidak merusak semantik kredit penalang di double-entry ledger ([Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md](./0004-model-domain-terpadu-dan-adopsi-fitur-acara.md)).
- **Passkey/WebAuthn, login Member (peserta biasa), alur `invite_token` terpisah, Email Magic Link, & PIN-only** — Passkey & login Member ditunda ke P1/P2; PIN-only & Magic Link ditolak karena batas runtime Workers & WebView WhatsApp ([Menentukan model autentikasi host, share link read-only, dan privasi (tanpa WA OTP)](./0007-model-autentikasi-host-share-link-dan-privasi.md), [ADR-0006](../docs/adr/0006-google-oauth-and-email-otp-same-origin-auth.md)).
- **Service Worker offline cache (PWA)** — ditunda ke P1/P2 agar tidak menimbulkan risiko state buku kas/tagihan stale di MVP; MVP cukup `manifest.webmanifest` + ikon *Add to Home Screen* ([Menyelaraskan skema Cloudflare D1, kontrak API workers-rs, dan struktur UI Svelte SPA](./0008-skema-d1-kontrak-api-dan-struktur-ui-web-spa.md)).
- **Web Push notification, kartu ringkasan PNG rekap bulanan, & billing langganan otomatis Host Pro** — ditunda ke P1; MVP memakai berbagi WA + kartu "Ingatkan X orang" H+1, Canvas 2D PNG per sesi, dan flag `groups.plan` dengan aktivasi Pro manual ([Kurasi scope akhir MVP, monetisasi/pengingat web, dan rekomposisi backlog tiket terpadu](./0009-kurasi-scope-akhir-dan-rekomposisi-backlog-tiket-mvp.md)).
