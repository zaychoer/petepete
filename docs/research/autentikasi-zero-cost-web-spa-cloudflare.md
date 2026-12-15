# Riset Autentikasi Zero/Low-Cost untuk Web SPA di Cloudflare Workers

**Tiket terkait:** [WF-3 — Riset opsi autentikasi zero/low-cost untuk Web SPA di Cloudflare Workers](../../issues/0003-riset-autentikasi-zero-cost-web-spa-cloudflare.md)  
**Konteks keputusan:** [ADR-0001 (Web-only Cloudflare Stack)](../adr/0001-web-only-cloudflare-stack.md), [ADR-0003 (Skip WhatsApp OTP Lokal)](../adr/0003-skip-local-whatsapp-otp-for-auth.md)  
**Target pembaca hilir:** [WF-7 (Model autentikasi host, share link, privasi)](../../issues/0007-model-autentikasi-host-share-link-dan-privasi.md), [WF-8 (Skema D1 & kontrak API)](../../issues/0008-skema-d1-kontrak-api-dan-struktur-ui-web-spa.md)

---

## Ringkasan Eksekutif

Berdasarkan verifikasi sumber primer terhadap dokumentasi resmi Google Identity, Cloudflare Workers, Resend, Brevo, Mailgun, Android/W3C WebAuthn, OWASP, dan naskah UU No. 27 Tahun 2022 (UU PDP), berikut temuan kunci untuk arsitektur **Svelte SPA (Cloudflare Pages) + Rust (`workers-rs` di Cloudflare Workers) + Cloudflare D1**:

1. **Google OAuth 2.0 / OIDC langsung di Workers 100% gratis**, tanpa biaya per MAU dan tanpa kewajiban verifikasi aplikasi berat jika hanya meminta scope non-sensitif (`openid`, `email`, `profile`). **Namun ada jebakan besar:** kebijakan `disallowed_useragent` Google (RFC 8252) memblokir login Google di dalam **embedded WebView** (seperti in-app browser WhatsApp Android, Instagram, Facebook, TikTok) dengan `Error 403: disallowed_useragent`. Google OAuth **tidak boleh** menjadi satu-satunya cara login Host tanpa fallback.
2. **Email OTP 6 digit jauh lebih aman dan stabil di HP Indonesia dibandingkan Email Magic Link.** Magic Link rentan terhadap *session split* (buka dari WebView WA → klik link di Gmail → terbuka di Chrome dengan cookie terpisah) serta risiko token sekali pakai dihabiskan otomatis oleh *email security scanner* / *link preview crawler*. Untuk pengiriman zero-cost lewat HTTP `fetch` dari Workers: **Brevo Free** (300 email/hari, ada footer branding) atau **Resend Free** (3.000/bulan, maks 100/hari, **wajib custom domain** untuk mengirim ke luar). **Cloudflare Email Sending tidak bisa dipakai di Workers Free Plan** untuk mengirim ke alamat eksternal (hanya ke alamat terverifikasi milik sendiri).
3. **Passkey / WebAuthn secara teknis sudah bisa dikompilasi ke Rust/WASM (`webauthn-rs >= 0.6.0` bebas OpenSSL)**, tetapi **berisiko tinggi sebagai login tunggal di MVP**: dukungan WebView in-app browser sangat rapuh/absen pada aplikasi sosial pihak ketiga, bergantung pada Android 9+ dengan *screen lock* & sinkronisasi Google Password Manager, dan wajib memiliki metode pemulihan akun cadangan jika pengguna ganti HP lintas ekosistem atau kehilangan akses Google Account.
4. **PIN/Passcode + Magic URL per acara tidak memadai untuk Host multi-grup dan berbenturan dengan limit runtime Cloudflare Workers Free Plan.** OWASP mewajibkan Argon2id atau PBKDF2-HMAC-SHA256 ≥ 600.000 iterasi untuk rahasia berentropi rendah seperti PIN, sedangkan **Cloudflare Workers membatasi PBKDF2 di Web Crypto maksimal 100.000 iterasi** (`NotSupportedError` di produksi, meski lolos di `wrangler dev` lokal!) dan **Workers Free Plan membatasi CPU time 10 ms/request**. Selain itu, tautan admin yang dibagikan di grup WA rentan di-prefetch oleh crawler pratinjau WhatsApp dan rentan bocor lewat fitur *forward*.
5. **UU PDP (UU No. 27 Tahun 2022) telah berlaku penuh sejak 17 Oktober 2024 (Pasal 74).** `email`, Google `sub`, `display_name`, dan nomor WA termasuk Data Pribadi (Pasal 1 angka 1 & Pasal 4). Penghapusan akun dengan **anonimisasi permanen (irreversible)** seluruh PII sambil mempertahankan baris angka *double-entry ledger* berlabel `"Mantan anggota"` selaras dengan Pasal 8, Pasal 43, dan Pasal 44 selama tidak ada tautan balik (*re-identification*) ke subjek data.

---

## Matriks Perbandingan Opsi Autentikasi

| Dimensi | 1. Google OAuth 2.0 / OIDC (Langsung di Workers) | 2. Email OTP 6 Digit (via Resend / Brevo) | 3. Passkey / WebAuthn (`webauthn-rs` ≥ 0.6) | 4. PIN / Passcode + Magic URL |
| :--- | :--- | :--- | :--- | :--- |
| **Biaya Operasional Awal** | **Rp0 / $0** (gratis tanpa batas MAU untuk scope dasar) | **Rp0 / $0** di free tier (butuh biaya domain ~Rp150rb–250rb/thn) | **Rp0 / $0** (self-hosted di Workers + D1) | **Rp0 / $0** |
| **Batas Kuota Gratis** | Tanpa batas MAU; ada *dynamic new-user rate limit* anti-abuse | Resend: **100/hari** (3.000/bln); Brevo: **300/hari**; Mailgun: **100/hari** | Tidak ada batas vendor eksternal | Tidak ada batas vendor eksternal |
| **Jalan di In-App Browser WA/IG/FB?** | **GAGAL di WebView** (`Error 403: disallowed_useragent`); jalan hanya di Chrome/Safari/Custom Tabs | **BERJALAN MULUS** (OTP 6 digit diketik di tab/WebView asal; *Magic Link* rawan pecah sesi) | **RAPUH / GAGAL** di WebView sosial pihak ketiga; butuh Chrome/Safari | Jalan, tetapi crawler pratinjau WA mengirim `GET` otomatis ke URL |
| **Kompatibilitas Workers Free (10 ms CPU) & WASM** | **Baik** (validasi `id_token` via Web Crypto `RSASSA-PKCS1-v1_5` saat callback + cache JWKS) | **Sangat Baik** (hanya HTTP `fetch` + HMAC-SHA256 / SHA-256) | **Sedang** (`webauthn-rs >= 0.6.0` pakai RustCrypto + `getrandom/js`; hati-hati ukuran bundle WASM ≤ 1 MB) | **Bermasalah untuk PIN** (PBKDF2 Workers cap 100k iterasi vs OWASP 600k; Argon2id lewat 10 ms CPU) |
| **Dukungan Host Multi-Grup & Pemulihan Akun** | **Sangat Baik** (1 akun Google = semua grup; pemulihan dikelola Google) | **Sangat Baik** (1 email = semua grup; pemulihan via inbox email) | **Perlu cadangan** (risiko terkunci jika pindah ekosistem Android↔iOS atau lupa screen lock/PIN GPM) | **Buruk** (per-acara, tanpa dasbor lintas grup, tanpa recovery lupa PIN/URL) |
| **Friksi UX Pengguna Indonesia** | Sangat rendah (1–2 tap di Chrome), **kecuali** jika masuk dari WebView WA | Rendah–sedang (salin 6 digit dari notif Gmail; familier bagi pengguna Indonesia) | Rendah saat sudah daftar, tinggi saat ganti HP / kena WebView | Rendah untuk 1 acara sekali pakai, tinggi untuk penggunaan rutin |
| **PII Minimum Disimpan** | `google_sub`, `email` (opsional/terverifikasi), `display_name` | `email`, `display_name` | `credential_id`, `public_key`, `display_name` (+ identifier recovery) | Tidak ada PII akun (hanya `admin_pin_hash`), tetapi tidak terhubung ke identitas host |

---

## 1. Google OAuth 2.0 / OpenID Connect Langsung di Cloudflare Workers

### 1.1 Biaya, Kuota, dan Verifikasi Layar Persetujuan (OAuth Consent Screen)

* **100% Gratis (bukan Google Cloud Identity Platform):** Implementasi langsung protokol standar **OAuth 2.0 / OpenID Connect ("Sign in with Google")** melalui Google Cloud Console / Google Auth Platform tidak dikenakan biaya per pengguna (MAU) untuk scope dasar identitas (`openid`, `email`, `profile`). Sebaliknya, layanan terkelola *Google Cloud Identity Platform* memiliki skema harga terpisah (Tier 1 gratis 50.000 MAU/bulan; Tier 2 OIDC/SAML enterprise hanya gratis 50 MAU/bulan lalu $0,015/MAU).  
  *Sumber:* [Google Identity — OpenID Connect](https://developers.google.com/identity/protocols/oauth2/openid-connect), [Google Cloud Identity Platform Pricing](https://cloud.google.com/identity-platform/pricing).
* **Status *Testing* (batas 100 pengguna) vs *In Production* (tanpa verifikasi berat untuk scope non-sensitif):**
  * Saat status publikasi OAuth consent screen berada di mode **Testing**, Google menerapkan batas keras **100 pengguna uji** (dan daftar allowlist untuk scope sensitif).
  * Jika Petepete **hanya meminta scope non-sensitif** (`openid`, `email`, `profile`), aplikasi **tidak wajib** menjalani proses *OAuth App Verification* penuh (yang membutuhkan video demo dan audit keamanan). Developer cukup memindahkan status publikasi dari **Testing** ke **In Production** di Google Cloud Console untuk mencabut batas 100 pengguna.
  * **Brand Verification (opsional tapi disarankan):** Untuk menampilkan nama produk dan logo resmi Petepete secara tepercaya di layar consent Google, diperlukan verifikasi brand ringan yang mensyaratkan domain terverifikasi, halaman beranda publik, dan tautan **Kebijakan Privasi** (selaras dengan tiket `PP-REL-01`).
  * **Rate limit dinamis:** Google menerapkan batas kecepatan otorisasi pengguna baru secara dinamis (`Error 403: rate_limit_exceeded`) berdasarkan reputasi proyek dan riwayat trafik; kuota dapat diajukan peningkatannya lewat Google Cloud Console bila diperlukan.  
  *Sumber:* [Google Cloud Help — OAuth App Verification FAQ](https://support.google.com/cloud/answer/13463073), [Google Identity — OAuth 2.0 Policies](https://developers.google.com/identity/protocols/oauth2/policies).

### 1.2 Alur Teknis di Rust (`workers-rs`) + Svelte SPA + Cookie `HttpOnly`

Untuk SPA + backend Workers, pola paling aman adalah **Backend-for-Frontend (BFF) Authorization Code Flow** dengan **PKCE + `state` + `nonce`** yang dijalankan sepenuhnya di Rust Worker (sehingga `GOOGLE_CLIENT_SECRET` tidak pernah menyentuh browser):

1. **Inisiasi (`GET /api/auth/google/start`):**
   * Worker membangkitkan nilai acak kriptografis: `state` (anti-CSRF), `nonce` (anti-replay ID token), dan pasangan **PKCE** (`code_verifier` + `code_challenge = BASE64URL(SHA256(code_verifier))`, metode `S256` sesuai [RFC 7636](https://datatracker.ietf.org/doc/html/rfc7636)).
   * Simpan ketiganya pada cookie sementara yang terenkripsi/ditandatangani (`HttpOnly; Secure; SameSite=Lax; Max-Age=600; Path=/api/auth/google`) atau baris sementara di D1.
   * Redirect `302` ke `https://accounts.google.com/o/oauth2/v2/auth` dengan parameter `response_type=code`, `scope=openid email profile`, `state`, `nonce`, `code_challenge`, `code_challenge_method=S256`.
2. **Callback (`GET /api/auth/google/callback`):**
   * Validasi kesamaan `state` dari query parameter terhadap cookie/store. Jika tidak cocok → tolak `400/403`.
   * Tukar `code` + `code_verifier` + `client_secret` via `POST` ke `https://oauth2.googleapis.com/token` (endpoint ditemukan dari dokumen OIDC Discovery `https://accounts.google.com/.well-known/openid-configuration`).
   * **Validasi kriptografis `id_token` (JWT):**
     * Ambil dan cache kunci publik JWKS dari `https://www.googleapis.com/oauth2/v3/certs` (hormati header `Cache-Control` agar tidak *fetch* ulang setiap login).
     * Verifikasi tanda tangan RS256 menggunakan **Web Crypto API (`crypto.subtle.verify` dengan `RSASSA-PKCS1-v1_5`)** — jauh lebih cepat dan hemat CPU dibanding implementasi RSA pure-Rust di WASM, penting untuk tetap di bawah batas **10 ms CPU time** Workers Free Plan.
     * Verifikasi klaim: `iss` ∈ `{ "https://accounts.google.com", "accounts.google.com" }`, `aud == GOOGLE_CLIENT_ID`, `exp > now`, `nonce` cocok, dan **`email_verified == true`**.
   * **Identitas primer wajib memakai klaim `sub`**, bukan `email`, karena `sub` bersifat unik secara global dan imutabel sedangkan alamat email pengguna dapat berubah.
3. **Penerbitan Sesi & Syarat Same-Origin Cookie:**
   * Agar Svelte SPA dan Rust API berbagi cookie *first-party* tanpa benturan CORS maupun pemblokiran cookie pihak ketiga (seperti Safari ITP), **pasang Rust Worker pada Workers Route di origin yang sama**, misalnya `https://app.petepete.id/api/*` (sementara aset statis SPA disajikan oleh Cloudflare Pages atau Cloudflare Workers Static Assets di `https://app.petepete.id/*`).
   * Terbitkan token sesi acak (disimpan hash-nya di tabel `sessions` D1 untuk mendukung *revoke* instan saat logout/hapus akun) atau JWT bertanda tangan HS256/Ed25519 melalui header:
     ```http
     Set-Cookie: __Host-session=<opaque_token>; HttpOnly; Secure; SameSite=Lax; Path=/; Max-Age=2592000
     ```
   * **Penting mengenai `SameSite` dan prefiks `__Host-`:**
     * Wajib **`SameSite=Lax`** (bukan `Strict`): `SameSite=Strict` akan menyebabkan browser menahan cookie `state` saat redirect balik top-level `GET` dari Google ke `/api/auth/google/callback`, memicu kegagalan login atau *redirect loop*.
     * Prefiks **`__Host-`** (dengan `Secure`, `Path=/`, dan **tanpa** atribut `Domain`) mengunci cookie ke hostname persisnya sehingga subdomain lain tidak dapat membaca atau menimpa sesi.  
   *Sumber:* [Google Identity — OpenID Connect](https://developers.google.com/identity/protocols/oauth2/openid-connect), [Google Identity — OAuth 2.0 for Web Server Applications](https://developers.google.com/identity/protocols/oauth2/web-server), [Cloudflare Workers — Routes & Custom Domains](https://developers.cloudflare.com/workers/configuration/routing/routes/), [Cloudflare Workers — Static Assets](https://developers.cloudflare.com/workers/static-assets/), [Cloudflare Workers — Limits](https://developers.cloudflare.com/workers/platform/limits/).

### 1.3 KRITIS: Kebijakan `disallowed_useragent` Google pada In-App Browser (WebView)

* **Aturan resmi Google:** Berdasarkan [Google OAuth 2.0 Policies](https://developers.google.com/identity/protocols/oauth2/policies) dan standar [IETF RFC 8252 (OAuth 2.0 for Native Apps)](https://datatracker.ietf.org/doc/html/rfc8252), Google **melarang keras** permintaan otorisasi OAuth 2.0 yang berasal dari *embedded user-agent* (WebView tertanam seperti `Android WebView` dan iOS `WKWebView`), karena aplikasi induk secara teknis dapat menyuntikkan skrip, menyadap ketukan tombol/kata sandi, dan membaca cookie sesi. Permintaan dari WebView akan diblokir dengan:
  > **`Error 403: disallowed_useragent`**
* **Tidak bisa diakali dengan *User-Agent spoofing*:** Google mendeteksi tanda tangan terprogram dari WebView tertanam, bukan sekadar string `User-Agent` biasa.
* **Realitas di ekosistem HP Indonesia (WhatsApp, Instagram, Facebook, TikTok):**
  * **Android:** Saat pengguna mengetuk tautan di dalam WhatsApp, Instagram, Facebook, atau Line, aplikasi induk kerap membukanya di **in-app browser berbasis WebView** alih-alih meluncurkan Chrome atau *Chrome Custom Tabs* secara langsung. Di dalam WebView tersebut, tombol *"Masuk dengan Google"* akan **langsung gagal dengan Error 403**. Bahkan jika pengguna mencoba berpindah aplikasi untuk mengambil kode, WebView ringan di Android sering menutup otomatis atau kehilangan state halaman.
  * **iOS:** WhatsApp umumnya melimpahkan tautan ke `SFSafariViewController` (yang diizinkan oleh Google karena terisolasi dari aplikasi induk), tetapi in-app browser aplikasi sosial lain seperti Instagram dan TikTok masih menggunakan `WKWebView` yang diblokir Google.
* **Implikasi wajib bagi desain Petepete:**
  1. **Peserta tidak boleh diwajibkan login Google** untuk RSVP, melihat dasbor anggaran/kas read-only, maupun melihat tagihan pribadi.
  2. **Host wajib memiliki jalur keluar & fallback:** Deteksi WebView di frontend (mis. pola `wv`, `FBAN`, `FBAV`, `Instagram`, `Line`, `MicroMessenger`) untuk menampilkan spanduk instruksi jelas *"Buka di Chrome / Safari untuk masuk dengan Google"*, **sekaligus menyediakan metode login cadangan yang berjalan mulus di dalam WebView** (seperti Email OTP 6 digit).  
  *Sumber:* [Google Developers Blog — Modernizing OAuth Interactions in Native Apps](https://developers.googleblog.com/en/modernizing-oauth-interactions-in-native-apps-for-better-usability-and-security/), [IETF RFC 8252](https://datatracker.ietf.org/doc/html/rfc8252), [Google Identity — OAuth 2.0 Policies](https://developers.google.com/identity/protocols/oauth2/policies).

---

## 2. Email Magic Link / Email OTP via HTTP API dari Cloudflare Workers

Karena Cloudflare Workers berbasis V8 isolate tanpa dukungan koneksi SMTP TCP konvensional yang praktis untuk Rust WASM, pengiriman email transaksional paling bersih dilakukan melalui **REST API berbasis HTTP `fetch()`**.

### 2.1 Perbandingan Layanan Email Transaksional Zero/Low-Cost (Verifikasi Kuota & Syarat)

| Penyedia | Kuota Gratis | Batas Harian / Rate Limit | Syarat Custom Domain & DNS | Catatan & Gotcha untuk MVP Petepete |
| :--- | :--- | :--- | :--- | :--- |
| **Resend** | **3.000 email/bulan** (termasuk inbound + outbound; multi-penerima dihitung terpisah) | **Maks 100 email/hari** (reset `00:00 UTC`, bukan rolling 24 jam); API **10 req/detik**; tanpa overage (`429` saat habis) | Hingga **3 domain terverifikasi** (`SPF` + `DKIM` wajib; `DMARC` disarankan) | **Gotcha:** alamat uji `onboarding@resend.dev` **hanya bisa mengirim ke email pemilik akun Resend sendiri** (`403 Forbidden` ke penerima lain). **Wajib punya custom domain sendiri** bahkan untuk uji coba beta tertutup! API sangat bersih (`POST https://api.resend.com/emails`). |
| **Brevo** *(dulu Sendinblue)* | **~9.000 email/bulan** (300/hari × 30 hari, gabungan marketing + transaksional) | **Maks 300 email/hari** (tidak rollover); jika melewati batas, hingga 1.000 email transaksional masuk antrean retry | Mendukung autentikasi domain kustom (`SPF`, `DKIM`, `DMARC`) | Akses penuh REST API v3 (`POST https://api.brevo.com/v3/smtp/email`) di Free plan. **Gotcha:** menyertakan footer/stiker *"Sent with Brevo"* di Free plan. Kuota harian 3× lebih longgar dari Resend. |
| **Mailgun** | **~3.000 email/bulan** (tanpa kartu kredit di Free tier) | **Maks 100 email/hari** (tidak rollover; tanpa overage) | **1 custom sending domain** (`SPF` + `DKIM` + CNAME tracking) | Sandbox domain hanya untuk maks 5 penerima terotorisasi. Paket berbayar berikutnya mulai $15/bln (10.000 email). |
| **Cloudflare Email Service (Email Sending)** | **TIDAK GRATIS untuk penerima eksternal** | Workers Free: **hanya bisa kirim ke alamat tujuan terverifikasi di akun sendiri** (`E_RECIPIENT_NOT_ALLOWED` ke luar). Workers Paid (**$5/bln**): **3.000 email/bln** (+ **$0,35 / 1.000 email** tambahan); batas harian awal konservatif berbasis reputasi | Wajib onboarding domain di dashboard (`MX` `cf-bounce.<domain>`, `SPF`, `DKIM`, `DMARC`) | *Email Routing* (inbound) gratis tak terbatas, tetapi *outbound* ke alamat pengguna luar via binding `send_email` **terkunci di Workers Paid Plan ($5/bln)**. Cocok dipertimbangkan bila nanti sudah upgrade ke Workers Paid. |

*Sumber:* [Resend Pricing & Limits](https://resend.com/pricing), [Resend API Rate Limits](https://resend.com/docs/api-reference/rate-limit), [Resend Domains Setup](https://resend.com/docs/dashboard/domains/introduction), [Brevo Pricing & Free Plan Limits](https://www.brevo.com/pricing/), [Brevo Transactional Email API](https://developers.brevo.com/reference/sendtransacemail), [Mailgun Pricing](https://www.mailgun.com/pricing/), [Cloudflare Email Service / Email Sending Docs & Pricing](https://developers.cloudflare.com/email-routing/email-workers/send-email-workers/).

### 2.2 Syarat DNS & Deliverability untuk Pengguna Gmail Indonesia

Mayoritas pengguna HP Android di Indonesia menggunakan alamat `@gmail.com`. Sesuai [Google Email Sender Guidelines](https://support.google.com/mail/answer/81126) (berlaku ketat sejak Februari 2024):
* **Semua pengirim (< 5.000 email/hari):** Wajib memasang **SPF atau DKIM** (sangat disarankan **keduanya**), valid forward/reverse DNS (ditangani infrastruktur Resend/Brevo), enkripsi TLS, domain alignment pada header `From:`, dan menjaga *spam rate* di Google Postmaster Tools **< 0,3%** (ideal < 0,1%).
* **Bulk sender (≥ 5.000 email/hari ke Gmail):** Wajib **SPF + DKIM + DMARC** (minimal `p=none`) serta header *one-click unsubscribe* untuk email non-transaksional.
* **Praktik terbaik domain:** Gunakan subdomain khusus email transaksional (mis. `auth.petepete.id` atau `mail.petepete.id`) agar reputasi pengiriman terisolasi dari domain utama `petepete.id`.

### 2.3 Friksi UX di Indonesia: Mengapa **Email OTP 6 Digit** Mengungguli **Magic Link**

Meskipun Magic Link tampak "1 klik", riset arsitektur mobile menunjukkan **dua kegagalan struktural Magic Link** yang berdampak besar bagi pengguna mobile Indonesia:

1. **Perpecahan Sesi Lintas Browser (*Cross-Browser / WebView Cookie Jar Split*):**
   * Host membuka tautan Petepete dari grup WhatsApp (masuk ke WebView WA) → meminta Magic Link → membuka aplikasi Gmail → mengetuk tautan Magic Link.
   * Android/iOS sering membuka tautan dari Gmail di **Chrome / Safari / Custom Tab**, **bukan** kembali ke WebView WhatsApp asal. Akibatnya cookie sesi tercipta di Chrome, sementara layar asal di WA tetap mandek pada *"Cek email Anda"*.
2. **Penghangusan Token oleh Scanner Email (*Email Scanner Prefetching*):**
   * Filter keamanan email (Gmail, Microsoft Defender Safe Links, gateway email kantor) melakukan *prefetch* HTTP `GET` otomatis ke URL di dalam email sebelum pengguna membukanya. Jika endpoint Magic Link langsung menukar token pada `GET`, token sekali pakai akan **hangus sebelum pengguna mengklik**. (Jika tetap memakai Magic Link, `GET` wajib hanya merender halaman HTML dengan tombol *"Lanjutkan Masuk"* yang mengirim `POST`).

**Keunggulan Email OTP 6 Digit:**
* Pengguna membaca 6 digit dari notifikasi push Gmail (sering kali tanpa perlu membuka penuh aplikasi Gmail) lalu mengetikkannya ke **tab/WebView asal** — sesi tetap utuh, berjalan mulus di dalam WebView WhatsApp/Instagram/Facebook, serta kebal terhadap *link prefetching*.
* UX memasukkan 6 digit OTP sudah sangat familier bagi pengguna Indonesia (pola sama seperti OTP perbankan/e-wallet/WA), namun **berbiaya Rp0** dibandingkan WA/SMS OTP.
* **Syarat keamanan wajib Email OTP (OWASP):** masa berlaku singkat (5–10 menit), hanya disimpan sebagai hash (`HMAC-SHA256` dengan *server secret* di Workers Secrets, bukan plaintext di D1), sekali pakai (*single-use*), dibatasi maks **5 percobaan salah** per kode (lalu hangus), serta *rate limit* ketat pengiriman (mis. maks 1 permintaan/60 detik dan maks 5 permintaan/jam per email/IP) guna mencegah *email bombing* dan pengurasan kuota gratis 100–300 email/hari.  
  *Sumber:* [OWASP Authentication Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html), [OWASP Forgot Password Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Forgot_Password_Cheat_Sheet.html).

---

## 3. Passkey / WebAuthn di Rust (`workers-rs`) + Cloudflare Workers

### 3.1 Kompatibilitas Rust / WebAssembly (`wasm32-unknown-unknown`)

* **Hambatan historis telah teratasi di `webauthn-rs >= 0.6.0`:** Versi lama `webauthn-rs <= 0.5.5` bergantung pada pustaka C **`openssl-sys`**, yang **gagal dikompilasi ke target `wasm32-unknown-unknown`** (tidak ada libc/OS di Cloudflare Workers). Mulai **`webauthn-rs 0.6.0`**, proyek `kanidm/webauthn-rs` **melepas ketergantungan OpenSSL sepenuhnya** dan bermigrasi ke **RustCrypto (pure Rust)**.
* **Syarat teknis di Cloudflare Workers:**
  * Aktifkan fitur `"js"` pada `getrandom` agar sumber entropi terhubung ke `crypto.getRandomValues()` milik runtime V8.
  * Perhatikan **batas ukuran bundle Workers Free Plan (1 MB terkompresi)** dan **CPU time 10 ms/request**: dependensi CBOR/attestation penuh di `webauthn-rs` berpotensi membesarkan ukuran `.wasm`, sehingga memerlukan `lto = true`, `opt-level = "z"`, serta pemangkasan fitur yang tidak dipakai (atau memakai primitif WASM-safe minimal seperti `p256`, `sha2`, `ciborium`, dan `coset` jika hanya memverifikasi *passkey assertion* dasar).  
  *Sumber:* [webauthn-rs di crates.io / docs.rs](https://docs.rs/webauthn-rs), [Cloudflare Workers — Rust & Limits](https://developers.cloudflare.com/workers/platform/limits/).

### 3.2 Dukungan HP Android Kelas Menengah Bawah & In-App Browser

* **Cakupan Browser Standar:** Secara global, Web Authentication API didukung oleh ~95–99% pengguna browser modern (Chrome for Android, Samsung Internet, Safari iOS).  
  *Sumber:* [Can I use — Web Authentication API](https://caniuse.com/webauthn).
* **Syarat OS Android:** Passkey pada Android memerlukan **Android 9 (API 28) atau lebih baru** dengan Google Play Services aktif dan **kunci layar (*screen lock*: sidik jari/wajah/PIN/pola)** terpasang. Penyedia passkey pihak ketiga baru didukung mulai Android 14+. Perangkat Android lama (< Android 9) atau perangkat tanpa Google Mobile Services (seperti beberapa ponsel Huawei HMS) tidak mendapatkan dukungan sinkronisasi Google Password Manager.  
  *Sumber:* [Android Developers — Credential Manager & Passkeys](https://developer.android.com/identity/sign-in/credential-manager), [passkeys.dev — Device Support](https://passkeys.dev/device-support/).
* **Keterbatasan Berat di In-App Browser (WebView):**
  * Secara historis dan praktis di lapangan, **WebView tertanam aplikasi pihak ketiga (WhatsApp Android, Instagram, TikTok, Facebook)** dan **`WKWebView` iOS** kerap gagal menjalankan `navigator.credentials.create()` / `.get()` (melempar error atau *hang* tanpa memunculkan prompt biometrik).
  * Meskipun dokumentasi Android terbaru telah menambahkan jembatan WebAuthn di WebView (`androidx.webkit` ≥ 1.14.0 / `WebView` ≥ 1.12.0 + Credential Manager + `assetlinks.json`), **dukungan tersebut harus diaktifkan secara eksplisit oleh kode aplikasi induk** (di luar kendali Petepete sebagai aplikasi web!) dan **Conditional UI tetap tidak didukung** di WebView. Dukungan WebAuthn penuh hanya dijamin di browser sistem (Chrome, Samsung Internet, Safari) dan *Chrome Custom Tabs / Auth Tab*.  
  *Sumber:* [Android Developers — Integrate Credential Manager with WebView](https://developer.android.com/identity/sign-in/credential-manager-webview), [passkeys.dev](https://passkeys.dev/).

### 3.3 Risiko *Recovery* Saat Ganti HP atau Kehilangan Perangkat

* Passkey Android secara default disinkronkan secara *end-to-end encrypted* (E2EE) ke **Google Password Manager**. Namun untuk mendekripsi dan memulihkan passkey di HP baru, Google mewajibkan faktor pemulihan tambahan (**kunci layar HP Android lama** atau **PIN Google Password Manager** — kata sandi akun Google saja tidak cukup!).
* **Skenario kegagalan nyata pada target pengguna Petepete:**
  * Host mengganti HP dari Android ke iPhone (atau sebaliknya) dan tidak lagi memegang HP lama untuk *Cross-Device Authentication* (QR + Bluetooth/caBLE).
  * Host di HP kelas menengah bawah tidak menyalakan sinkronisasi Google Password Manager, berganti akun Google saat ganti HP, atau lupa PIN layar HP lama yang rusak/hilang.
* **Kesimpulan praktik terbaik (`passkeys.dev`):** Passkey **tidak boleh berdiri sendiri** tanpa metode autentikasi/pemulihan cadangan (Email OTP atau Google OAuth). Untuk MVP solo 8–12 minggu, membangun Passkey sejak awal menambah kompleksitas (manajemen credential, recovery flow, edukasi pengguna awam, debugging WebView) tanpa menghilangkan kebutuhan Email OTP/Google OAuth. Lebih tepat dijadikan **peningkatan P1/P2 opsional** bagi akun yang sudah terverifikasi.  
  *Sumber:* [Google Security Blog — Passkey E2EE Sync & Recovery](https://security.googleblog.com/), [Android Developers — Passkeys](https://developer.android.com/identity/sign-in/credential-manager), [passkeys.dev](https://passkeys.dev/).

---

## 4. Model Ringan Berbasis PIN / Passcode + Magic URL

Dalam `brainstroming.md`, model autentikasi awal menyimpan `share_token` (untuk akses baca peserta) dan `admin_pin_hash` (untuk izin edit admin) langsung pada tabel `events`, tanpa tabel `users`.

### 4.1 Batas Keamanan untuk Host Multi-Grup & Benturan Limit Cloudflare Workers

1. **Tidak Mendukung Host Multi-Grup & Siklus Hidup Produk Petepete:**
   * Petepete mengelola **Grup rutin** (`groups` → `events` → `sessions` berulang tiap minggu) sekaligus batas paket Gratis vs Host Pro (`PP-REL-04`: maks 1 grup gratis, dst.). Tanpa entitas akun `users`, seorang Host yang mengelola beberapa grup (mis. Futsal Kamis + Badminton Minggu + Liburan Tim) terpaksa menyimpan URL dan PIN terpisah untuk tiap grup, tanpa beranda terpadu dan tanpa cara memulihkan akses jika lupa PIN atau menghapus riwayat chat tempat ia menyimpan link admin.
2. **Entropi PIN Rendah & Benturan Keras dengan Limit Runtime Cloudflare Workers (GOTCHA KRITIS):**
   * PIN 4 digit hanya memiliki $10^4$ kombinasi; PIN 6 digit hanya $10^6$ kombinasi. Jika basis data D1 bocor atau endpoint verifikasi kurang dibatasi, PIN 4–6 digit dapat dipecahkan dalam hitungan detik tanpa KDF (*Key Derivation Function*) berbiaya tinggi.
   * **[OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)** menetapkan standar minimum: **Argon2id** (pilihan utama), `scrypt`, atau **PBKDF2-HMAC-SHA256 minimal 600.000 iterasi** (PBKDF2-HMAC-SHA512 minimal 220.000 iterasi) disertai *unique random salt* dan *server pepper*.
   * **Batasan keras platform Cloudflare Workers (`workerd`):**
     * **Batas 100.000 iterasi PBKDF2:** Runtime produksi Cloudflare Workers menolak `crypto.subtle.deriveBits/deriveKey` PBKDF2 dengan iterasi > **100.000** menggunakan `NotSupportedError` (*"iteration counts above 100000 are not supported"*). **Bahaya tersembunyi:** `wrangler dev` lokal / Node.js *tidak* selalu menerapkan batas ini, sehingga kode yang lulus tes lokal akan gagal di produksi!
     * **Batas 10 ms CPU time (Workers Free Plan):** Menjalankan Argon2id di WASM atau PBKDF2 iterasi tinggi dalam Workers Free Plan akan memicu kegagalan *CPU time limit exceeded* (Error 1102). Menurunkan iterasi PBKDF2 ke 20.000–50.000 demi muat di 10 ms berarti mengorbankan ketahanan terhadap *offline brute-force* bila terjadi kebocoran DB.  
   *Sumber:* [OWASP Password Storage Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html), [Cloudflare Workers — Web Crypto API](https://developers.cloudflare.com/workers/runtime-apis/web-crypto/), [Cloudflare Workers — Limits](https://developers.cloudflare.com/workers/platform/limits/).

### 4.2 Risiko Kebocoran Token di Grup WhatsApp

* **Kebocoran lewat *Forward*, Screenshot, & Riwayat Chat:** Jika tautan admin (*Magic Admin URL*) bersifat *bearer capability* (siapa pun yang punya link bisa edit), satu kesalahan menempel tautan admin alih-alih tautan baca ke grup WhatsApp akan membuka akses penuh tulis/hapus buku kas ke seluruh grup dan ke siapa pun yang menerima pesan terusan (*forward*).
* **Konsumsi Prematur oleh Crawler Pratinjau WhatsApp:** Saat tautan ditempel di kolom ketik atau dikirim di WhatsApp, crawler Meta (`WhatsApp/...` atau `facebookexternalhit/...`) otomatis mengirim permintaan HTTP `GET` untuk mengambil metadata Open Graph (`og:title`, `og:description`). Jika Magic URL bersifat sekali pakai dan langsung dieksekusi di handler `GET`, crawler akan menghanguskannya seketika.
* **Kebocoran Header `Referer` dan Riwayat Browser:** Token yang berada di path atau query URL (`?token=...`) tercatat di riwayat browser, proxy jaringan, dan dapat bocor ke domain eksternal jika halaman memuat aset/tautan luar tanpa `Referrer-Policy: no-referrer`.
* **Mitigasi wajib untuk *Share Link Read-Only* Peserta (`share_token`, `rsvp_token`, `pay_token`):**
  1. **Pisahkan tegas peran token:** Share link yang dikirim ke grup WA **hanya boleh bersifat read-only** (lihat kas/anggaran, rincian tagihan, atau RSVP terbatas), **tidak pernah** membawa hak edit kas/pengeluaran/status lunas.
  2. Gunakan token acak berentropi tinggi (≥ 128-bit, mis. 22 karakter base64url / UUIDv4 / nanoid kriptografis), simpan hash-nya atau indeks terpisah, serta sediakan tombol **"Reset / Putar Ulang Link"** bagi Host (`PP-GRP-02`).
  3. Terapkan header `Referrer-Policy: no-referrer`, `X-Robots-Tag: noindex, nofollow`, dan pastikan **tidak pernah mengekspos nomor HP/WA atau email peserta** di halaman publik share link (`PP-PAY-04`).
  4. Untuk tautan yang memicu mutasi (seperti RSVP atau klaim undangan), `GET` hanya boleh merender halaman UI; aksi tulis wajib lewat `POST` yang dipicu klik pengguna sehingga kebal terhadap crawler WhatsApp.

### 4.3 Pola *Upgrade* ke Akun Penuh (*Deferred Registration / Claim Flow*)

Jika produk tetap ingin menyediakan pengalaman "coba buat 1 acara dulu tanpa login" (seperti `brainstroming.md`), pola yang aman bukanlah PIN 4 digit, melainkan:
1. Buat sesi *guest host* berbasis cookie **`__Host-session`** acak berentropi tinggi (128-bit+) yang tersimpan di perangkat pembuat saja (tidak pernah dibagikan lewat URL WA).
2. Saat Host ingin mengelola > 1 grup, mengaktifkan event rutin, atau mengakses dari perangkat lain, tawarkan langkah **"Simpan Akun agar Data Tidak Hilang"** → jalankan login Google OAuth atau Email OTP → ikat (`UPDATE groups SET owner_user_id = ?`) grup draf tersebut ke akun terverifikasi secara atomik dalam satu transaksi D1.

---

## 5. Kepatuhan UU PDP Indonesia (UU No. 27 Tahun 2022)

### 5.1 Dasar Hukum & Status Keberlakuan

* **Undang-Undang Nomor 27 Tahun 2022 tentang Pelindungan Data Pribadi (UU PDP)** diundangkan pada 17 Oktober 2022 ([JDIH BPK — UU No. 27 Tahun 2022](https://peraturan.bpk.go.id/Home/Details/233039/uu-no-27-tahun-2022)).
* Berdasarkan **Pasal 74 (Ketentuan Peralihan)**, masa penyesuaian maksimal 2 tahun telah berakhir pada **17 Oktober 2024**; seluruh ketentuan kewajiban Pengendali Data Pribadi kini **berlaku penuh**.

### 5.2 Klasifikasi Data Pribadi pada Tiap Opsi Autentikasi

* **Pasal 1 angka 1 (Definisi Data Pribadi):** Data tentang orang perseorangan yang teridentifikasi atau dapat diidentifikasi secara tersendiri atau dikombinasikan dengan informasi lainnya baik secara langsung maupun tidak langsung melalui sistem elektronik dan/atau nonelektronik.
* **Pasal 4 ayat (3) — Data Pribadi Bersifat Umum:** Nama lengkap, jenis kelamin, kewarganegaraan, agama, status perkawinan, dan/atau **Data Pribadi yang dikombinasikan untuk mengidentifikasi seseorang**.
* **Pasal 4 ayat (2) — Data Pribadi Bersifat Spesifik:** Termasuk **data keuangan pribadi**, data biometrik, data anak, dsb.

Pemetaan data pada arsitektur Petepete:

| Field Data | Opsi Auth Terkait | Kategori UU PDP | Kewajiban Proteksi & Minimisasi |
| :--- | :--- | :--- | :--- |
| **`email`** | Google OAuth, Email OTP | Data Pribadi Umum (Pasal 4 ayat (3)) | Simpan hanya untuk login/notifikasi akun; **jangan** tampilkan di share link publik atau ke peserta lain; masking di log/Sentry. |
| **Google `sub`** | Google OAuth | Data Pribadi Umum (identifier unik tertaut individu, Pasal 1 angka 1) | Simpan internal di tabel `users`; **wajib dihapus/di-NULL** saat hapus akun agar tidak lagi bisa mengidentifikasi subjek. |
| **`display_name`** | Semua opsi (Host & Peserta/Tamu) | Data Pribadi Umum (nama lengkap/panggilan yang mengidentifikasi orang di konteks grup) | Cukup nama panggilan/tampilan; saat hapus akun ditimpa menjadi `"Mantan anggota"`. |
| **Nomor HP / WA** *(opsional)* | Terpisah dari login (`ADR-0003`, hanya untuk tombol `wa.me`) | Data Pribadi Umum (pengenal langsung sangat sensitif) | Opsional; **dilarang keras** tampil di halaman share link read-only (`PP-PAY-04`) maupun di log error/Sentry (`PP-FND-04`). |
| **Passkey `public_key` & `credential_id`** | Passkey / WebAuthn | Data Pribadi Umum (pengenal perangkat/akun; *bukan* data biometrik karena biometrik tidak pernah meninggalkan perangkat!) | Hapus seluruh baris credential saat pengguna menghapus akun. *(Catatan positif: WebAuthn tidak memproses data biometrik di server, sehingga menghindari klasifikasi Data Biometrik Pasal 4 ayat (2)).* |
| **Riwayat tagihan & pembayaran per anggota** | Semua opsi (buku kas & ledger) | Beririsan dengan **Data Keuangan Pribadi** (Pasal 4 ayat (2)) selama masih tertaut ke orang yang teridentifikasi | Terapkan kontrol akses ketat per grup (otorisasi host vs share link read-only ter-tokenisasi), enkripsi saat transit (TLS), dan hindari paparan di mesin pencari (`noindex`). |

### 5.3 Prinsip Minimisasi Data, Persetujuan, dan Kewajiban Keamanan

* **Minimisasi Data & Transparansi (Pasal 16 ayat (2)):** Pemrosesan wajib dilakukan secara terbatas, spesifik, sah secara hukum, dan transparan sesuai tujuan. Untuk Google OAuth, **jangan meminta scope tambahan** di luar `openid email profile` dan **jangan menyimpan URL foto profil Google** jika tidak dibutuhkan oleh fitur inti MVP.
* **Dasar Pemrosesan Sah (Pasal 20 ayat (2)):** Sediakan pernyataan **Persetujuan Eksplisit** dan tautan **Kebijakan Privasi** yang jelas sebelum Host membuat akun (`PP-REL-01`), menjelaskan data apa yang disimpan, tujuannya (pengelolaan patungan & pencatatan kas, bukan penyimpanan dana), masa retensi, serta cara mengajukan penghapusan akun.
* **Keamanan Teknis & Notifikasi Insiden (Pasal 35 & Pasal 46):**
  * **Pasal 35:** Pengendali Data Pribadi wajib melindungi keamanan data lewat langkah teknis operasional sesuai sifat dan risikonya (cookie `HttpOnly`/`Secure`, otorisasi ketat antar grup `PP-FND-03`, tanpa PII di log/Sentry).
  * **Pasal 46:** Jika terjadi kegagalan pelindungan data pribadi (kebocoran data), Pengendali Data wajib menyampaikan pemberitahuan tertulis paling lambat **3 × 24 jam** kepada Subjek Data Pribadi dan lembaga pengawas.

### 5.4 Keselarasan Hapus Akun & Anonimisasi Ledger (`"Mantan anggota"`) dengan Pasal 8, 15, 43, dan 44

* **Hak & Kewajiban Hapus/Musnahkan Data:**
  * **Pasal 8:** Subjek Data Pribadi berhak mengakhiri pemrosesan, menghapus, dan/atau memusnahkan Data Pribadi tentang dirinya.
  * **Pasal 43 ayat (1):** Pengendali wajib **menghapus** Data Pribadi apabila tidak lagi diperlukan untuk tujuan pemrosesan, terdapat penarikan persetujuan, terdapat permintaan dari Subjek Data, atau diproses secara melawan hukum.
  * **Pasal 44 ayat (1):** Pengendali wajib **memusnahkan** Data Pribadi (melenyapkan sehingga tidak dapat lagi diidentifikasi) apabila masa retensi habis, ada permintaan Subjek Data, dan tidak berkaitan dengan penyelesaian proses hukum suatu perkara.
  * **Pasal 15 (Pengecualian):** Pengecualian hak subjek data hanya berlaku untuk kepentingan pertahanan/keamanan nasional, penegakan hukum, kepentingan umum penyelenggaraan negara, pengawasan sektor jasa keuangan/moneter/sistem pembayaran, atau statistik/penelitian ilmiah — **tidak dapat dipakai** oleh aplikasi patungan privat untuk menolak permintaan hapus akun pengguna.
* **Mengapa Anonimisasi Permanen pada Ledger Double-Entry Selaras dengan UU PDP:**
  * Dalam buku kas *append-only* double-entry (`ledger_entries` berjumlah nol per transaksi), menghapus baris angka nominal akan merusak keseimbangan buku kas dan saldo anggota lain dalam grup.
  * Berdasarkan **Pasal 1 angka 1**, suatu informasi hanya berstatus Data Pribadi jika merujuk pada orang perseorangan yang **teridentifikasi atau dapat diidentifikasi**. Apabila tautan ke identitas orang dihapus secara **permanen dan tidak dapat dibalik (*irreversible anonymization*)**, baris catatan angka agregat/historis tersebut **bukan lagi Data Pribadi**.
* **Prosedur Teknis Hapus Akun (`PP-AUTH-03`) yang Direkomendasikan di D1:**
  1. **Prasyarat integritas grup:** Jika pengguna masih menjadi satu-satunya Host aktif pada suatu grup, tampilkan panduan untuk mentransfer peran Host (bila fitur multi-admin sudah ada) atau menutup/mengarsipkan grup terlebih dahulu agar grup tidak menjadi *orphan*.
  2. **Cabut seluruh sesi aktif:** Hapus seluruh baris di tabel `sessions` dan `otp_codes` milik `user_id` tersebut.
  3. **Hapus / timpa seluruh PII dalam satu transaksi D1 (`batch`):**
     * Di tabel `users`: set `email = NULL`, `google_sub = NULL`, `display_name = 'Mantan anggota'`, `deleted_at = CURRENT_TIMESTAMP`, hapus kredensial passkey (jika ada).
     * Di tabel `group_members` yang terkait `user_id` (atau peserta/tamu yang meminta penghapusan): set `display_name = 'Mantan anggota'`, `phone = NULL`, `user_id = NULL`.
     * Audit teks bebas (seperti kolom `reason`/`notes` bila menyimpan nama) agar tidak menyimpan PII mentah; **jangan pernah menyimpan tabel pemetaan balik (*re-identification lookup table*)**.
  4. **Pertahankan integritas ledger:** `ledger_txns` dan `ledger_entries` tetap utuh dan seimbang (`SUM(amount) = 0`), kini hanya merujuk ID internal yang tampil di UI sebagai `"Mantan anggota"`.
  5. **Transparansi Backup:** Jelaskan dalam Kebijakan Privasi bahwa salinan cadangan otomatis (mis. *Cloudflare D1 Time Travel* — 7 hari di Free Plan, 30 hari di Paid Plan) akan terhapus bergulir secara otomatis sesuai jendela retensi backup.

---

## 6. Sintesis Temuan untuk Keputusan Hilir (WF-7 & WF-8)

Fakta primer di atas mengerucut pada pola arsitektur autentikasi zero-cost yang paling tangguh untuk Web-only SPA Petepete (untuk dievaluasi dan dikunci di [WF-7](../../issues/0007-model-autentikasi-host-share-link-dan-privasi.md)):

1. **Login Host (Kombinasi Utama + Cadangan Wajib):**
   * **Utama:** **Google OAuth 2.0 / OIDC** (implementasi langsung di Rust Worker dengan PKCE + `state` + `nonce`, validasi JWKS via Web Crypto API, gratis tanpa batas MAU).
   * **Cadangan Wajib (untuk In-App Browser WA/IG/FB & pengguna non-Google):** **Email OTP 6 Digit** via **Resend Free** (100/hari, 3.000/bln — butuh custom domain sejak hari ke-1) atau **Brevo Free** (300/hari, ada footer branding). Hindari Magic Link sebagai mekanisme utama karena rentan *session split* WebView dan *email scanner prefetching*.
   * **UI Guardrail WebView:** Deteksi in-app browser di Svelte SPA untuk menyembunyikan/memberi peringatan pada tombol Google Sign-In (*"Buka di Chrome/Safari"*) dan menonjolkan **Masuk dengan Kode Email (OTP)** agar onboarding tetap ≤ 3 langkah tanpa membentur `Error 403: disallowed_useragent`.
2. **Akses Peserta (Tanpa Login):**
   * Gunakan **Share Link Read-Only** berentropi tinggi (`≥ 128-bit`) yang **bebas PII sensitif** (tanpa nomor HP/WA, tanpa email), dilengkapi `Referrer-Policy: no-referrer`, `X-Robots-Tag: noindex`, fitur reset token oleh Host, dan mutasi (seperti RSVP) selalu lewat `POST` agar tidak terpicu crawler pratinjau WhatsApp.
3. **Topologi Cookie Same-Origin:**
   * Pasang Rust API pada Workers Route **`<domain>/api/*`** di domain yang sama dengan SPA Svelte sehingga cookie sesi **`__Host-session`** (`HttpOnly; Secure; SameSite=Lax; Path=/`) bekerja *first-party* tanpa masalah CORS atau Safari ITP.
4. **Tunda Passkey & Hindari PIN per Acara sebagai Login Utama:**
   * Passkey (`webauthn-rs >= 0.6.0`) lebih cocok sebagai fitur **P1/P2** setelah akun Host memiliki email/Google untuk pemulihan.
   * PIN 4–6 digit per acara tidak direkomendasikan untuk autentikasi Host karena gagal di multi-grup dan terbentur limit **100.000 iterasi PBKDF2** serta **10 ms CPU time** di Cloudflare Workers Free Plan.

---

## Daftar Sumber Primer

1. **Google Identity — OpenID Connect:** https://developers.google.com/identity/protocols/oauth2/openid-connect
2. **Google Identity — OAuth 2.0 for Web Server Applications:** https://developers.google.com/identity/protocols/oauth2/web-server
3. **Google Identity — OAuth 2.0 Policies (termasuk larangan embedded WebView):** https://developers.google.com/identity/protocols/oauth2/policies
4. **Google Cloud Help — OAuth API Verification FAQ (non-sensitive scopes & batas 100 user testing):** https://support.google.com/cloud/answer/13463073
5. **Google Cloud Identity Platform Pricing:** https://cloud.google.com/identity-platform/pricing
6. **Google Developers Blog — Modernizing OAuth Interactions in Native Apps (`disallowed_useragent`):** https://developers.googleblog.com/en/modernizing-oauth-interactions-in-native-apps-for-better-usability-and-security/
7. **IETF RFC 8252 — OAuth 2.0 for Native Apps:** https://datatracker.ietf.org/doc/html/rfc8252
8. **IETF RFC 7636 — Proof Key for Code Exchange (PKCE):** https://datatracker.ietf.org/doc/html/rfc7636
9. **Google Workspace / Gmail — Email Sender Guidelines (SPF, DKIM, DMARC):** https://support.google.com/mail/answer/81126
10. **Resend — Pricing, Rate Limits, & Domains:** https://resend.com/pricing · https://resend.com/docs/api-reference/rate-limit · https://resend.com/docs/dashboard/domains/introduction
11. **Brevo — Pricing & Transactional Email API v3:** https://www.brevo.com/pricing/ · https://developers.brevo.com/reference/sendtransacemail
12. **Mailgun — Pricing:** https://www.mailgun.com/pricing/
13. **Cloudflare Workers — Platform Limits, Web Crypto API, Routes, Static Assets, & Email Sending:** https://developers.cloudflare.com/workers/platform/limits/ · https://developers.cloudflare.com/workers/runtime-apis/web-crypto/ · https://developers.cloudflare.com/workers/configuration/routing/routes/ · https://developers.cloudflare.com/workers/static-assets/ · https://developers.cloudflare.com/email-routing/email-workers/send-email-workers/
14. **W3C WebAuthn / Can I use / passkeys.dev:** https://www.w3.org/TR/webauthn-2/ · https://caniuse.com/webauthn · https://passkeys.dev/device-support/
15. **Android Developers — Credential Manager & WebView WebAuthn Integration:** https://developer.android.com/identity/sign-in/credential-manager · https://developer.android.com/identity/sign-in/credential-manager-webview
16. **Rust `webauthn-rs` Documentation (migrasi RustCrypto v0.6):** https://docs.rs/webauthn-rs
17. **OWASP Cheat Sheet Series — Password Storage & Authentication:** https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html · https://cheatsheetseries.owasp.org/cheatsheets/Authentication_Cheat_Sheet.html
18. **Undang-Undang Nomor 27 Tahun 2022 tentang Pelindungan Data Pribadi (JDIH BPK):** https://peraturan.bpk.go.id/Home/Details/233039/uu-no-27-tahun-2022
