---
id: WF-3
title: Riset opsi autentikasi zero/low-cost untuk Web SPA di Cloudflare Workers
status: closed
labels:
  - wayfinder:research
parent: WF-1
assignee: research-subagent
blocked_by: []
---

## Question

Karena autentikasi WhatsApp OTP lokal dan fallback SMS di-skip untuk memangkas biaya ([ADR-0003](../docs/adr/0003-skip-local-whatsapp-otp-for-auth.md)), kumpulkan fakta primer mengenai opsi autentikasi zero/low-cost yang berjalan mulus pada arsitektur **Svelte SPA (Cloudflare Pages) + Rust (`workers-rs` di Cloudflare Workers) + Cloudflare D1**:

1. **Google OAuth 2.0 / OIDC** (implementasi langsung di Workers tanpa vendor auth berbayar, atau dengan Cloudflare/open-source): biaya (gratis?), kuota, alur redirect/PKCE dengan SPA + cookie `HttpOnly` / JWT di Workers, serta UX di HP Android Indonesia (browser in-app WhatsApp/Chrome!).
2. **Email Magic Link / OTP Email** (misalnya Resend free tier, Brevo, atau layanan email transaksional yang bisa dipanggil via `fetch` dari Workers): batas kuota gratis per hari/bulan, syarat domain DNS, dan friksi UX bagi pengguna Indonesia.
3. **Passkey / WebAuthn** (diimplementasikan di Rust/Workers): dukungan browser HP Android kelas menengah bawah & in-app browser WhatsApp, serta risiko recovery saat ganti HP.
4. **Model ringan berbasis PIN / Passcode + Magic URL** (seperti di `brainstroming.md`): batas keamanan jika satu host mengelola beberapa grup rutin sekaligus, risiko tautan bocor di grup WA, dan pola *upgrade* ke akun penuh nanti.
5. **Kepatuhan UU PDP Indonesia (UU No. 27 Tahun 2022):** Data pribadi minimum apa yang wajib dilindungi/dihapus pada tiap opsi di atas (email, Google sub, nama tampilan, nomor WA opsional) agar tetap selaras dengan ketentuan hapus akun dan anonimisasi entri ledger.

## Resolution

Riset sumber primer selesai dan didokumentasikan lengkap di [autentikasi-zero-cost-web-spa-cloudflare.md](../docs/research/autentikasi-zero-cost-web-spa-cloudflare.md). Ringkasan temuan terverifikasi:

1. **Google OAuth 2.0 / OIDC di Cloudflare Workers:** **100% gratis** untuk scope non-sensitif (`openid`, `email`, `profile`) tanpa wajib verifikasi OAuth berat (cukup ubah status *Testing* → *In Production*; *brand verification* ringan opsional dengan Kebijakan Privasi). Implementasi aman memakai BFF Authorization Code + PKCE (`S256`) + `state` + `nonce`, verifikasi `id_token` lewat Web Crypto `RSASSA-PKCS1-v1_5` dengan cache JWKS, memakai `sub` sebagai kunci primer, dan cookie same-origin `__Host-session` (`HttpOnly; Secure; SameSite=Lax`) melalui Workers Route `<domain>/api/*`. **Gotcha kritis:** Google memblokir keras embedded WebView (in-app browser WhatsApp Android, IG, FB, TikTok) dengan `Error 403: disallowed_useragent` (RFC 8252), sehingga Google OAuth **tidak boleh menjadi metode login tunggal** tanpa fallback.
2. **Email OTP 6 Digit vs Magic Link (via HTTP `fetch` dari Workers):** **Email OTP 6 digit jauh lebih andal** daripada Magic Link pada mobile/WebView karena tidak mengalami *session split* (WebView WA → klik link di Gmail → buka Chrome) dan kebal terhadap *email scanner prefetching*. Kuota gratis HTTP API: **Resend** (3.000/bln, maks 100/hari, wajib custom domain SPF+DKIM karena `onboarding@resend.dev` hanya kirim ke email pemilik akun), **Brevo** (300/hari, ada footer branding), **Mailgun** (100/hari, 1 custom domain). **Cloudflare Email Sending tidak bisa dipakai di Workers Free Plan** untuk penerima eksternal (baru terbuka di Workers Paid $5/bln: 3.000 email/bln + $0,35/1.000).
3. **Passkey / WebAuthn di Rust/Workers:** `webauthn-rs >= 0.6.0` sudah lepas dari OpenSSL (pakai RustCrypto, bisa dikompilasi ke `wasm32-unknown-unknown` dengan `getrandom/js`), namun dukungan WebView aplikasi sosial pihak ketiga sangat rapuh, butuh Android 9+ dengan *screen lock* & sinkronisasi GPM, dan berisiko terkunci saat ganti HP lintas ekosistem — sehingga **tidak cocok sebagai login tunggal MVP** (lebih tepat menjadi opsi P1/P2 di atas akun email/Google).
4. **PIN/Passcode + Magic URL:** Tidak memadai untuk Host multi-grup & manajemen paket, rentan kebocoran/prefetch crawler WhatsApp jika tautan edit tersebar di chat, dan **terbentur keras limit runtime Cloudflare Workers** (Web Crypto membatasi PBKDF2 maksimal **100.000 iterasi** vs standar OWASP **600.000 iterasi**, serta **10 ms CPU time** di Free Plan yang menolak Argon2id/KDF berat). Share link di grup WA sebaiknya ketat **read-only** berentropi tinggi (`≥ 128-bit`), bebas PII, dengan `Referrer-Policy: no-referrer`, dan mutasi (seperti RSVP) selalu lewat `POST`.
5. **UU PDP (UU No. 27 Tahun 2022, berlaku penuh sejak 17 Okt 2024 — Pasal 74):** `email`, Google `sub`, `display_name`, dan nomor WA opsional adalah Data Pribadi (Pasal 1 angka 1 & Pasal 4), dan riwayat tagihan teridentifikasi beririsan dengan data keuangan pribadi. Anonimisasi **permanen (irreversible)** saat hapus akun (`email = NULL`, `google_sub = NULL`, `phone = NULL`, `display_name = "Mantan anggota"`, tanpa tabel pemetaan balik, cabut sesi) sambil mempertahankan baris angka *double-entry ledger* selaras dengan Pasal 8, Pasal 43, dan Pasal 44 UU PDP.
