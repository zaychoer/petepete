# Petepete MVP — Panduan Deploy & Checklist Kesiapan Beta Tertutup (`PP-REL-03`)

Dokumen ini menjadi panduan operasional untuk meluncurkan beta tertutup **5–10 grup** di domain produksi Cloudflare (campuran grup olahraga rutin + minimal 2–3 acara sekali jalan) dengan error rate < 1% dan integritas buku kas 3-akun terverifikasi seimbang.

---

## 1. Prasyarat Lingkungan Lokal & CI
- [ ] **Node.js ≥ v22.19.0** (syarat Wrangler v4)
- [ ] **Rust toolchain** (`cargo`, target `wasm32-unknown-unknown`, `worker-build`)
- [ ] Seluruh pengujian otomatis hijau:
  ```bash
  cargo test --workspace --offline
  cargo check -p petepete-api --target wasm32-unknown-unknown --offline
  npm run check:web
  npm run build:web
  ```

---

## 2. Provisioning Cloudflare (Staging & Produksi)

### 2.1 Database D1 & Migrasi Berurut
Buat 2 database terpisah (`petepete-staging`, `petepete-prod`) lalu masukkan `database_id` ke `apps/api/wrangler.toml`:
```bash
npx wrangler d1 create petepete-staging
npx wrangler d1 create petepete-prod

# Terapkan migrasi 0001_init.sql & 0002_metrics.sql
npx wrangler d1 migrations apply petepete-staging --remote --config apps/api/wrangler.toml --env staging
npx wrangler d1 migrations apply petepete-prod --remote --config apps/api/wrangler.toml --env production
```

### 2.2 Secret Worker (`wrangler secret put`)
Setel seluruh secret berikut per environment (`--env staging` dan `--env production`):
- [ ] `OAUTH_COOKIE_SECRET` (string acak >= 32 byte untuk tanda tangan HMAC cookie OAuth)
- [ ] `GOOGLE_CLIENT_ID` & `GOOGLE_CLIENT_SECRET` (redirect URI: `https://<domain>/api/auth/google/callback`)
- [ ] `EMAIL_PROVIDER` (`zeptomail`, `resend`, atau `brevo`), `ZEPTOMAIL_API_KEY` (atau `RESEND_API_KEY` / `BREVO_API_KEY`), `EMAIL_FROM` (subdomain/domain terverifikasi DKIM + Bounce/SPF)
- [ ] `SENTRY_DSN` (opsional, PII-scrubbed)

### 2.3 Topologi Same-Origin Cloudflare Pages + Workers Route
- [ ] Deploy `apps/web/dist` ke **Cloudflare Pages** pada domain utama `https://<domain>` (gunakan `public/_redirects` untuk SPA routing).
- [ ] Pasang **Workers Route** `https://<domain>/api/*` ke Worker `petepete-api` agar cookie `__Host-session` bekerja *first-party* dan *same-origin*.
- [ ] Verifikasi Cron Trigger `"5 */6 * * *"` aktif di Cloudflare Dashboard Workers → Triggers.
- [ ] Aktifkan GitHub Actions secrets untuk `.github/workflows/ci.yml` dan `.github/workflows/d1-backup.yml` (uji restore 1× ke DB staging).

---

## 3. Verifikasi Manual Beta (HP Android Kelas Menengah Bawah)

### 3.1 Autentikasi & WebView WhatsApp
- [ ] **Chrome/Safari Android:** Login Google OAuth 1-tap berhasil, cookie `__Host-session` bertahan 30 hari, logout mencabut sesi.
- [ ] **In-App Browser WhatsApp:** Deteksi WebView otomatis mempromosikan **Email OTP 6 digit** sebagai opsi utama + menampilkan panduan *"Buka di Chrome/Safari"*.
- [ ] **Account Linking:** Login Email OTP dengan email yang sama menautkan ke akun Google yang sudah ada tanpa duplikasi `user_id`.
- [ ] **Halaman Legal (`/privacy`, `/terms`) & PWA:** Tombol *Add to Home Screen* Android muncul, kebijakan UU PDP lengkap.

### 3.2 Alur Inti Patungan & Buku Kas
- [ ] **Onboarding Grup Rutin (≤ 3 langkah):** Buat grup Futsal + jadwal rutin → verifikasi sesi dibuat & biaya template tersalin.
- [ ] **Onboarding Acara Sekali Jalan:** Buat grup Liburan / Outing → langsung masuk Ruang Kerja Sesi dengan kartu *Target Budget* adaptif.
- [ ] **Biaya & Peserta:** Tambah `Cost Item` ≤ 3 tap, coba `qty × harga`, Penalang non-Host, `subset` (mengecualikan `Custom Share`), bobot `0,5× / 1× / 2×`, dan *Custom Share*.
- [ ] **RSVP Web (`/rsvp/:token`):** Buka di WebView WhatsApp tanpa login, kirim RSVP, verifikasi layar Host ter-update otomatis dalam ≤ 15 dtk via ETag `304 Not Modified`.
- [ ] **Terbit & Batalkan Tagihan:** Terbitkan tagihan → cek alokasi FIFO otomatis pada tagihan lama → uji *Batalkan Tagihan* (hanya saat 0 pembayaran aktif) → terbitkan ulang.
- [ ] **Pembayaran Manual, Cicilan & Penggantian:** Catat cicilan bertahap (`partial`), lalu 1-klik *Tandai Lunas* (`paid` → sesi otomatis `settled`); catat *Penggantian Penalang* dan *Pengeluaran Kas*; uji *Koreksi / Reversal* dengan alasan wajib (memulihkan status tagihan & sesi).
- [ ] **Berbagi WA, H+1 & PNG Canvas 2D:** Uji tombol *Bagikan WA*, *Salin Teks* + toast, kartu *"Ingatkan X orang"*, dan render **Kartu PNG (`1080 × auto`)** + *Unduh* / `navigator.share`.

### 3.3 Audit Nol PII & Integritas Buku Kas
- [ ] Periksa respons JSON `/api/public/share/:token`, `/api/public/rsvp/:token`, `/api/public/bills/:token`: **nol `email`, `google_sub`, `phone` anggota lain**, dan header `Referrer-Policy: no-referrer` + `X-Robots-Tag: noindex, nofollow`.
- [ ] Verifikasi keseimbangan buku kas global di D1 produksi (harus selalu `0` baris tak seimbang):
  ```sql
  SELECT txn_id, SUM(amount) AS total
  FROM ledger_entries
  GROUP BY txn_id
  HAVING total != 0;
  ```
- [ ] Verifikasi tidak ada transaksi belum tersegel:
  ```sql
  SELECT COUNT(*) AS unsealed_count FROM ledger_txns WHERE sealed != 1;
  ```

---

## 4. Aktivasi Manual Paket Host Pro (`PP-REL-02`)
Paket Gratis menerapkan batas `1 grup aktif`, `1 jadwal rutin aktif`, dan `20 peserta/sesi`. Untuk mengaktifkan Host Pro secara manual pada grup beta terpilih:
```bash
npx wrangler d1 execute petepete-prod --remote \
  --command "UPDATE groups SET plan = 'pro' WHERE id = 'grp_xxx';"
```
Untuk memantau 4 metrik validasi MVP suatu grup, buka tab **Pengaturan** di `/g/:gid` atau panggil `GET /api/groups/:gid/metrics`.
