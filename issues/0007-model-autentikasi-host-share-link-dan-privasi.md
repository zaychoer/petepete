---
id: WF-7
title: Menentukan model autentikasi host, share link read-only, dan privasi (tanpa WA OTP)
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by:
  - WF-3
  - WF-4
---

## Question

Bergantung pada temuan [Riset opsi autentikasi zero/low-cost untuk Web SPA di Cloudflare Workers](./0003-riset-autentikasi-zero-cost-web-spa-cloudflare.md) dan batas peran dari [Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md](./0004-model-domain-terpadu-dan-adopsi-fitur-acara.md).

Memilih arsitektur autentikasi, manajemen sesi, dan kontrol akses untuk Web-only SPA tanpa WhatsApp OTP lokal ([ADR-0003](../docs/adr/0003-skip-local-whatsapp-otp-for-auth.md)):

1. **Metode login Host:** Berdasarkan perbandingan fakta opsi zero/low-cost, metode mana yang dikunci untuk Host di MVP (Google OAuth, Email Magic Link, Passkey, PIN/Passcode, atau kombinasi utama + cadangan) agar onboarding tetap cepat (≤ 3 langkah) dan aman dipakai dari browser HP maupun in-app browser WhatsApp?
2. **Akses peserta via Share Link Read-Only:** Apa cakupan tautan yang dibagikan ke grup WA? Apakah peserta tanpa login bisa melihat: (a) halaman RSVP sesi, (b) halaman dasbor anggaran & kas grup/sesi secara read-only (seperti `brainstroming.md` dan `PP-LDG-02`), dan (c) halaman rincian tagihan pribadi? Bagaimana mencegah tautan menampilkan PII sensitif seperti nomor HP/WA anggota lain?
3. **Otorisasi & pemulihan akses:** Bagaimana pembatasan tulis (hanya host grup yang dapat mengubah sesi, pos biaya, tagihan, dan pembayaran), reset token undangan/share link, serta pemenuhan hak hapus akun & anonimisasi ledger ("Mantan anggota") sesuai UU PDP?

## Resolution

Keputusan autentikasi, akses publik, dan privasi dikunci melalui diskusi dua ronde ([ADR-0006](../docs/adr/0006-google-oauth-and-email-otp-same-origin-auth.md), kosakata diperbarui di [GLOSSARY.md](../GLOSSARY.md)):

1. **Metode login Host (Google OAuth + Email OTP 6 digit):**
   - **Utama:** Google OAuth 2.0 / OIDC (Authorization Code + PKCE `S256` + `state` + `nonce`, verifikasi `id_token` via Web Crypto `RSASSA-PKCS1-v1_5` dengan cache JWKS, `sub` sebagai pengenal permanen).
   - **Fallback & WebView WhatsApp:** Email OTP 6 digit lewat **Resend Free** (100/hari, 3.000/bln, butuh custom domain SPF+DKIM) di belakang adapter email tipis agar mudah dipindah ke **Brevo** (300/hari) bila kuota harian terasa sempit.
   - **Guardrail Email OTP:** 6 digit acak kriptografis, berlaku **10 menit**, disimpan sebagai **SHA-256 + salt per-OTP** (< 1 ms CPU), **maksimal 5 percobaan salah** (langsung hangus), cooldown kirim ulang **60 detik**, dan rate limit **maks 5 permintaan/email/jam** (+ batas per IP).
   - **UX & Account Linking:** Svelte mendeteksi in-app WebView (WA/IG/TikTok) untuk mengutamakan tombol Email OTP + panduan *"Buka di Chrome/Safari untuk login Google"*. Email terverifikasi yang sama otomatis ditautkan ke satu `user_id` (`email_verified == true`). Login pertama via Email OTP meminta Nama Tampilan; via Google mengisi otomatis dari klaim `name` (dapat diedit saat onboarding).
   - Passkey/WebAuthn ditunda ke P1/P2; PIN-only dan Email Magic Link ditolak.

2. **Akses peserta 100% tanpa login lewat 3 tautan publik (dapat di-reset Host):**
   - Di MVP hanya **Host** yang memiliki akun login (`group_members.user_id` tetap nullable untuk P1 login Member; alur `invite_token` terpisah tidak dibangun di MVP).
   - **Share Link (`group_share_token`, read-only):** Dasbor grup & sesi read-only (ringkasan anggaran/kategori, kolom *Perlu Diganti* vs *Tagihan*, Layar Kas & riwayat ledger kronologis). Peserta dapat **mengklik namanya sendiri** di daftar tagihan untuk melihat rincian pos biaya, Instruksi Pembayaran Host, dan tombol *"Konfirmasi Bayar via WA"* (tetap bebas PII).
   - **RSVP Link (`rsvp_token`):** Halaman RSVP sesi (aktif hanya saat `draft`, mutasi wajib `POST` dengan rate limit ringan) untuk memilih nama anggota atau mendaftar sebagai tamu baru.
   - **Bill Link (`bill_token`, read-only):** Halaman tagihan pribadi untuk pengingat personal lewat `wa.me` (rincian pos biaya, progres cicilan, sisa tagihan, Instruksi Pembayaran Host, tombol salin nominal/rekening & konfirmasi WA).

3. **Privasi tautan publik & hardening crawler WhatsApp:**
   - **Nol PII anggota lain** di seluruh endpoint publik (`email`, `google_sub`, dan nomor HP/WA anggota tidak pernah dikembalikan — hanya `display_name`).
   - Nomor WA Host pada tombol *"Konfirmasi Bayar via WA"* bersifat **opt-in** di Instruksi Pembayaran Grup (bila kosong, tombol tetap membuka `wa.me/?text=...` siap kirim ke grup).
   - Semua token publik berentropi **≥ 128-bit** acak kriptografis, header respons wajib `Referrer-Policy: no-referrer` + `X-Robots-Tag: noindex, nofollow`, dan tidak ada mutasi via `GET`.

4. **Sesi same-origin, otorisasi per grup, arsip grup & UU PDP:**
   - **Sesi Host:** Workers Route same-origin `<domain>/api/*` memakai cookie **`__Host-session`** (`HttpOnly; Secure; SameSite=Lax; Path=/`), sesi tersimpan di D1 dengan TTL **30 hari *sliding*** (dapat dicabut saat logout/hapus akun) + pengecekan header `Origin` untuk anti-CSRF.
   - **Otorisasi per Grup:** Seluruh endpoint baca privat & mutasi memverifikasi `user_id` berstatus `Host` pada `group_id` terkait (uji otomatis isolasi 2 grup).
   - **Arsip Grup & Hapus Akun (UU PDP No. 27 Tahun 2022):** Host dapat mengarsipkan Grup (`status = archived`, menghentikan cron `Schedule` & menonaktifkan seluruh tautan publik). Hapus akun mensyaratkan tidak ada sesi berstatus `billed` (atau mengarsipkan grup selesai dalam satu alur konfirmasi), lalu menjalankan **anonimisasi permanen** (`email = NULL`, `google_sub = NULL`, `phone = NULL`, `display_name = "Mantan anggota"`, tanpa tabel pemetaan balik, cabut seluruh sesi) sambil menjaga keutuhan baris angka ledger.
