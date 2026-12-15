# 0006 — Autentikasi Host via Google OAuth + Email OTP 6 Digit di Same-Origin Cookie (Peserta Tanpa Login)

Status: accepted

Setelah meniadakan WhatsApp OTP lokal ([ADR-0003](./0003-skip-local-whatsapp-otp-for-auth.md)), kita mengunci **Google OAuth 2.0/OIDC (utama, 1-tap)** yang dipasangkan dengan **Email OTP 6 digit lewat Resend Free (fallback, dengan adapter tipis agar mudah pindah ke Brevo)** untuk login Host, menggunakan cookie same-origin **`__Host-session`** melalui Workers Route `<domain>/api/*`, sementara seluruh peserta mengakses **100% tanpa login** lewat tiga tautan publik bebas PII (*Share Link*, *RSVP Link*, dan *Bill Link*).

## Considered Options

- **Google OAuth saja** — 100% gratis dan paling cepat, tetapi diblokir keras oleh Google di in-app browser WhatsApp/IG/TikTok (`Error 403: disallowed_useragent`, RFC 8252).
- **Email Magic Link** — rentan *session split* saat dibuka dari WebView WhatsApp lalu tautan diklik di aplikasi email (membuka Chrome/Custom Tab dengan cookie jar berbeda) dan rentan hangus oleh *email scanner prefetching*.
- **PIN / Passcode saja (`brainstroming.md`)** — tidak cocok untuk Host multi-grup dan terbentur batasan produksi Cloudflare Workers (`workerd` membatasi Web Crypto PBKDF2 maksimal 100.000 iterasi vs standar OWASP 600.000, dan CPU Free Plan 10 ms menolak Argon2id).
- **Passkey / WebAuthn** — rapuh di WebView sosial dan membutuhkan alur recovery perangkat lintas ekosistem; ditunda ke P1/P2.
- **Google OAuth + Email OTP 6 digit (host-only login)** *(dipilih)* — gratis untuk skala MVP, Google OAuth menghemat kuota 100 email/hari Resend di browser normal, dan Email OTP 6 digit berjalan mulus di dalam WebView WhatsApp dengan verifikasi hash SHA-256 + salt di bawah 1 ms CPU.

## Consequences

- SPA Svelte dan Rust Worker (`workers-rs`) wajib terpasang pada origin domain yang sama (`<domain>/api/*`) agar cookie `__Host-session` (`HttpOnly; Secure; SameSite=Lax; Path=/`) berfungsi *first-party* sekaligus memungkinkan callback `GET` OAuth Google tanpa terblokir `SameSite=Strict`.
- Membutuhkan satu custom domain dengan DNS SPF/DKIM sejak beta tertutup karena `onboarding@resend.dev` tidak diizinkan mengirim ke alamat eksternal.
- Akun login hanya diwajibkan bagi Host di MVP (`group_members.user_id` tetap nullable untuk P1 login Member); Host dapat mengarsipkan grup (`status = archived`) agar hak hapus akun & anonimisasi permanen (`"Mantan anggota"`) tetap dapat dipenuhi sesuai UU PDP meski belum ada fitur co-host.
