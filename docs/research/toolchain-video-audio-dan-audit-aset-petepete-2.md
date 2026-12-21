# Riset Teknis: Audit Aset `Petepete 2`, Kalibrasi Kontras WCAG AA, dan Toolchain Video/Audio Lokal

- **Tiket terkait:** [WF-19](../../issues/0019-riset-toolchain-video-audio-dan-audit-aset-petepete-2.md) (induk: [WF-18](../../issues/0018-peta-rebrand-uiux-piko-dan-interactive-video-marketing.md))
- **Konteks desain & stack:** [DESIGN.md](../../DESIGN.md), [apps/web/package.json](../../apps/web/package.json) (Svelte 5 + Tailwind CSS v4 + daisyUI v5)
- **Sumber primer:** Inspeksi empiris langsung terhadap seluruh berkas `/Users/zaycho/Downloads/Petepete 2` (Pillow 11.3.0, FFmpeg/FFprobe 9.0.2), kalkulasi sRGB relative luminance WCAG 2.1, dokumentasi skill lokal (`hyperframes`, `hyperframes-cli`, `media-use`, `remotion-best-practices`), kode sumber ter-cache `hyperframes@0.9.75` (`~/.npm/_npx/9d87f32c72696eff`) serta `create-video@4.0.543` (`~/.npm/_npx/f45e76a8b7cfddff`), dan diagnostik mesin lokal (`hyperframes doctor --json`, `say -v '?'`).

---

## Ringkasan Eksekutif

1. **Audit Aset `/Users/zaycho/Downloads/Petepete 2`:**
   - Keempat master PNG (`logo.png`, `piko.png`, `hitung.png`, `sukses.png`) berukuran `1254x1254` RGBA (`842.8 KiB` sampai `1,633.0 KiB`), sedangkan versi WebP (`400x400` RGBA, 1 frame non-animasi) hanya `28.2 KiB` sampai `31.2 KiB` (hemat **96.3% sampai 98.1%**).
   - **`logo.png` TIDAK aman langsung dipakai sebagai `icon-maskable` PWA atau favicon `16x16`:** kontur 3 panah luar mencapai radius `95.70%` (`max_radius_ratio = 0.9570`, `6.61%` piksel opaque keluar dari lingkaran aman `80%`), ditambah noise alpha samar (`alpha <= 10`) di tepi kanvas. Untuk `icon-maskable`, wajib bersihkan noise alpha, skala logo ke `~76-78%` di atas latar solid (`#FAF9F7` atau `#FFFFFF`), dan buat varian favicon `16px/32px` yang disederhanakan (lingkaran emas + huruf `p` Deep Teal saja).
   - **Asimetri horizontal `hitung.png/webp`:** margin kiri `6.30%` vs margin kanan `21.69%` (`bbox a>10: 79..982` pada `1254px`). Jika diratakan tengah mentah di UI atau video, Piko tampak bergeser ke kiri `~7.7%`; wajib dikompensasi dengan trim/re-center saat ekspor aset produksi.
   - **`Piko.mp4`** adalah video vertikal `1080x1920` (9:16), H.264 High (`yuv420p`), `25 fps` nominal (`600` frame, `23.80 s` video / `24.00 s` audio AAC mono `44.1 kHz`, bitrate total `300.7 kbps`, ukuran `880.8 KiB`, `mean_volume -26.4 dB`, `max_volume -11.7 dB`). Cocok sebagai referensi/preview prototipe, tetapi terlalu rendah bitrate dan terlalu senyap (`-26.4 dB` vs target `-14` sampai `-16 LUFS` media sosial) untuk materi final marketing.
2. **Audit Kontras WCAG 2.1 AA Palet Prototipe:**
   - **Deep Teal `#003F40`** (`11.76:1` di atas `#FFFFFF`, `11.18:1` di atas `#FAF9F7`), **Teal Alt `#004646`** (`10.69:1`), **Ink `#242321`** (`15.70:1`), dan **Muted `#706D68`** (`5.15:1` di `#FFFFFF`, `4.66:1` di `#FFF2DB`) **lolos WCAG AA** pada tema terang.
   - **Tiga warna prototipe GAGAL untuk teks normal WCAG AA (`>= 4.5:1`) di tema terang:**
     - **Coral Primary `#EF5516`:** hanya `3.51:1` dengan putih (`#FFFFFF`), `3.34:1` di `#FAF9F7`, dan `3.17:1` di `#FFF2DB`. Lolos hanya sebagai aksen grafis/UI (`>= 3.0:1`) atau teks besar (`>= 18pt` / `14pt bold`), **gagal untuk tombol CTA berteks putih ukuran normal (`14px-15px`)**.
     - **Coral Bright `#FF6525`:** `2.94:1` di `#FFFFFF`, `2.80:1` di `#FAF9F7`, `2.66:1` di `#FFF2DB` (**GAGAL** bahkan untuk batas UI `3.0:1`).
     - **Gold Accent `#FFB800`:** `1.73:1` di `#FFFFFF` dan `1.57:1` di `#FFF2DB` (**GAGAL** sebagai teks/ikon di permukaan terang), namun **sangat kuat** sebagai permukaan badge dengan teks gelap (`#242321` di atas `#FFB800` = `9.05:1`; `#003F40` di atas `#FFB800` = `6.78:1`) dan sangat tajam di tema gelap (`9.54:1` sampai `10.50:1`).
   - **Solusi terkalibrasi tanpa merusak identitas merek:** Gunakan **`#C23F0A`** (Coral Deep AA: `5.24:1` dengan `#FFFFFF`, `4.98:1` di `#FAF9F7`, `4.73:1` di `#FFF2DB`) untuk tombol/teks Coral di tema terang, pertahankan `#EF5516` khusus elemen dekoratif/ikon (`>= 3.0:1`), gunakan **`#855D00`** (`5.89:1` di `#FFFFFF`) untuk teks bernuansa emas di tema terang, dan gunakan **`#2DD4BF`** + **`#FF7A45`** + **`#FFB800`** untuk tema gelap (`#0E1717` / `#142121`).
3. **Toolchain Video & Audio Indonesia (HyperFrames vs Remotion):**
   - **Rekomendasi utama: HyperFrames (`v0.9.75` sudah ter-cache lokal)** untuk produksi 2 video marketing (Promo 25-30 dtk 9:16 & Explainer Mini Soccer 45-60 dtk 9:16 + 16:9), sementara **Demo Interaktif di Landing Page `/`** dibangun langsung sebagai komponen **Svelte 5** murni.
   - **Alasan kunci:** Stack Petepete adalah **Svelte 5 + Tailwind v4**, bukan React; HyperFrames merender HTML/CSS/SVG + GSAP langsung via Chrome sistem (`159.0.8154.112`) dan FFmpeg lokal (`9.0.2`), dilengkapi gate otomatis `check --json` (termasuk kontras & `--safe-zone tiktok|reels|shorts`) serta 19 SFX offline siap pakai.
   - **Temuan kritis audio Indonesia & perangkat keras:** Mesin TTS lokal HyperFrames (**Kokoro-82M**) **tidak mendukung Bahasa Indonesia** (`SUPPORTED_LANGS` hanya `en-us, en-gb, es, fr-fr, hi, it, pt-br, ja, zh`). Di mesin ini, `macOS say` punya suara **`Damayanti (id_ID)`** untuk scratch track offline instan, sedangkan untuk narasi rilis yang natural tersedia 3 jalur praktis: (1) **`uvx edge-tts`** (`id-ID-GadisNeural` / `id-ID-ArdiNeural`, gratis, ada timestamp kata), (2) **HeyGen Free Plan** via HyperFrames (`3 menit/bulan` Voice Turbo + word timestamps + katalog 10k+ BGM), atau (3) **rekaman suara manusia / Gemini TTS** (`audio.mjs`). Catatan perangkat keras: mesin adalah **Apple M2 8 GB RAM** (`1.1 GB` tersedia saat tes), sehingga render lokal wajib menutup aplikasi berat dan menghindari model ML berat lokal (`MusicGen`, `LTX`, `mflux`).

---

## 1. Audit Teknis Aset `/Users/zaycho/Downloads/Petepete 2`

### 1.1 Inventaris Gambar Raster & Vektor

Seluruh file gambar diinspeksi menggunakan Python 3.9.6 + Pillow 11.3.0 (kanal RGBA, extrema alpha, bounding box `alpha > 0` vs `alpha > 10` untuk mendeteksi noise tepi, serta persentase piksel opaque di luar lingkaran aman 80% berpusat di tengah kanvas `r = 0.40 * min(w, h)`).

| Berkas | Dimensi & Rasio | Ukuran File | Mode & Alpha | BBox Konten (`a > 10`) | Margin (`a > 10`) Kiri / Atas / Kanan / Bawah | Radius Maks (`safe <= 0.80`) | Piksel di Luar Zona Aman 80% | Catatan Teknis |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `logo.png` | `1254x1254` (1:1) | `842.82 KiB` (`863,052 B`) | RGBA (`0..255`) | `(116, 66, 1142, 1195)` | `9.25%` / `5.26%` / `8.93%` / `4.70%` | `0.9570` | `6.61%` (`44,577 / 674,277`) | Ada piksel noise alpha samar di sudut `(0,0,0,1)` (`bbox a>0` menyentuh tepi kiri & bawah). |
| `logo.webp` | `400x400` (1:1) | `31.21 KiB` (`31,956 B`) | RGBA, 1 frame (`is_animated=False`) | `(37, 21, 365, 381)` | `9.25%` / `5.25%` / `8.75%` / `4.75%` | `0.9575` | `6.73%` (`4,693 / 69,732`) | Hemat **96.3%** vs PNG; cocok untuk UI navbar (`38-45px` @2x/3x). |
| `piko.png` | `1254x1254` (1:1) | `1,632.97 KiB` (`1,672,158 B`) | RGBA (`0..255`) | `(83, 8, 1166, 1249)` | `6.62%` / `0.64%` / `7.02%` / `0.40%` | `1.0772` | `19.59%` (`172,369 / 879,859`) | Pose hero melambai + koin emas `Rp`. Simetris horizontal (`6.62%` vs `7.02%`). |
| `piko.webp` | `400x400` (1:1) | `31.01 KiB` (`31,758 B`) | RGBA, 1 frame | `(26, 2, 372, 399)` | `6.50%` / `0.50%` / `7.00%` / `0.25%` | `1.0775` | `19.78%` (`17,812 / 90,064`) | Hemat **98.1%** vs PNG; optimal untuk web & mobile hero. |
| `hitung.png` | `1254x1254` (1:1) | `1,366.04 KiB` (`1,398,824 B`) | RGBA (`0..255`) | `(79, 4, 982, 1250)` | `6.30%` / `0.32%` / **`21.69%`** / `0.32%` | `1.0808` | `21.88%` (`169,025 / 772,634`) | Pose berpikir + kalkulator teal. **Asimetris ke kiri** (ruang kosong kanan `21.69%`). |
| `hitung.webp` | `400x400` (1:1) | `28.19 KiB` (`28,862 B`) | RGBA, 1 frame | `(25, 1, 313, 399)` | `6.25%` / `0.25%` / **`21.75%`** / `0.25%` | `1.0817` | `22.06%` (`17,443 / 79,073`) | Hemat **97.9%** vs PNG; mewarisi asimetri horizontal `hitung.png`. |
| `sukses.png` | `1254x1254` (1:1) | `1,480.35 KiB` (`1,515,879 B`) | RGBA (`0..255`) | `(81, 6, 1128, 1251)` | `6.46%` / `0.48%` / `10.05%` / `0.24%` | `1.0808` | `19.65%` (`168,206 / 855,909`) | Pose mengedip + jempol + centang hijau. Sedikit geser kiri (`3.6%`). |
| `sukses.webp` | `400x400` (1:1) | `28.99 KiB` (`29,690 B`) | RGBA, 1 frame | `(26, 2, 360, 399)` | `6.50%` / `0.50%` / `10.00%` / `0.25%` | `1.0817` | `19.80%` (`17,339 / 87,582`) | Hemat **98.0%** vs PNG. |
| `wallet.svg` | `viewBox="0 0 360 190"` (`1.895:1`) | `2.18 KiB` (`2,236 B`) | SVG vektor murni | Vektor penuh `360x190` | Bebas skala | N/A | N/A | Ilustrasi dompet tersenyum + uang kertas + koin emas; warna hardcoded (`#ff762e`, `#472718`, `#ffda50`), tidak memakai CSS variable. Di prototipe terbaru (`style.css`), `piko.webp` menggantikannya di hero. |

### 1.2 Kelayakan `logo.png` untuk PWA `icon-maskable` dan Favicon `16px`

1. **PWA `icon-maskable` (`192x192` & `512x512`, spesifikasi W3C Web App Manifest / Android Adaptive Icon):**
   - Spesifikasi maskable icon menuntut seluruh elemen visual penting berada di dalam **lingkaran pusat berdiameter 80%** (`radius <= 40%` kanvas, atau minimal `10%` padding aman di setiap sisi) dan **latar belakang penuh opaque** (tanpa area transparan agar OS tidak mengisi warna hitam/putih tak terduga).
   - Pada `logo.png` saat ini, ujung 3 panah dan 3 kepala figur mencapai `95.70%` radius (`margin atas 5.26%`, `bawah 4.70%`), sehingga **`6.61%` area logo akan terpotong** oleh mask lingkaran/squircle Android & iOS.
   - **Tindakan wajib saat produksi aset:**
     1. Bersihkan noise alpha sisa *background removal* (`alpha <= 10 -> 0`) lalu *trim* ke bounding box bersih.
     2. Tempatkan logo di tengah kanvas `512x512` (dan `192x192`) dengan skala isi **74% sampai 76%** lebar kanvas (sehingga radius terluar `<= 0.76`, menyisakan *breathing room* aman di dalam lingkaran `80%`).
     3. Gunakan latar belakang solid **`#FAF9F7`** (Warm Canvas) atau **`#FFFFFF`** agar ketiga warna panah (Coral, Turquoise, Gold) dan celah putih di antara panah tetap terlihat utuh dan kontras. Hindari latar `#003F40` untuk maskable karena panah pirus dan tepi luar akan kehilangan separasi celah putihnya kecuali ditambah ring pemisah.
2. **Favicon `16x16` & `32x32` (`favicon.ico` / `favicon.svg`):**
   - Secara visual, `logo.png` memuat 3 panah melingkar, 3 lingkaran kepala kecil, celah putih tipis, lingkaran emas tengah, dan huruf `p` Deep Teal. Ketika diperkecil ke `16x16` piksel, 3 panah + celah tipis menjadi kurang terbaca (blur/berisik).
   - **Rekomendasi:** Sediakan **favicon vektor/raster yang disederhanakan khusus ukuran `16x16` dan `32x32`** berupa **lingkaran emas (`#FFB800`) berhuruf `p` tebal Deep Teal (`#003F40`)** (identik dengan inti logo dan lencana topi Piko), sementara logo lengkap dipakai mulai `apple-touch-icon` (`180x180`), `icon-192.png`, `icon-512.png`, dan navbar (`>= 36px`).
3. **Pipeline Aset Piko untuk Web & Video:**
   - Untuk aplikasi web (`apps/web/public/brand/`): ekspor WebP `400x400` atau `512x512` (`~30 KiB`) setelah **re-center `hitung.png` dan `sukses.png`** (trim bounding box horizontal lalu beri kanvas seragam berpusat agar semua pose sejajar secara optik saat transisi antar state).
   - Untuk produksi video HD/Full HD (`1080x1920` / `1920x1080`): gunakan **master `1254x1254` PNG** (setelah trim & re-center), bukan WebP `400x400`, agar tidak pecah saat di-zoom/punch-in di frame 1080p.

### 1.3 Spesifikasi Teknis `Piko.mp4` (`ffprobe` + `ffmpeg volumedetect`)

| Parameter | Nilai Terukur | Analisis & Implikasi |
| --- | --- | --- |
| Ukuran berkas | `901,974 bytes` (`880.83 KiB`) | Sangat ringan, tetapi terkompresi ketat. |
| Container | QuickTime / MP4 (`isom / iso2 / avc1 / mp41`, `Lavf61.7.103`) | Kompatibel universal di browser, iOS, Android, WhatsApp. |
| Resolusi & Rasio | `1080x1920` (9:16 vertikal), `progressive` | Sudah standar Reels / TikTok / Shorts. |
| Video Codec & Profil | `H.264 / AVC` (`avc1.640028`, High Profile Level 4.0, `yuv420p`, 8-bit) | Aman diputar di semua perangkat. |
| Frame Rate | `25 fps` (`r_frame_rate = 25/1`, `avg_frame_rate = 3000/119 ~ 25.21 fps`, `600` frame) | Sedikit VFR/drift durasi (`23.80 s` video vs `24.00 s` audio). Standar produksi baru sebaiknya `30 fps` CFR. |
| Video Bitrate | `225.8 kbps` (`225,788 bps`) | Sangat rendah untuk `1080x1920` (standar media sosial tajam minimal `4,000-8,000 kbps`). |
| Audio Stream | `AAC-LC` (`mp4a.40.2`), `44,100 Hz`, `mono`, `69.5 kbps`, durasi `24.00 s` | Mono bitrate rendah; untuk rilis marketing sebaiknya stereo `48,000 Hz` / `44,100 Hz`, `128-192 kbps`. |
| Kekerasan Audio (`volumedetect`) | `mean_volume: -26.4 dB`, `max_volume: -11.7 dB` | Jauh lebih pelan dari standar video sosial (`-14` sampai `-16 LUFS` integrated, true peak `-1 dBTP`). |

**Kesimpulan `Piko.mp4`:** Dapat dijadikan referensi tempo/gaya animasi Piko yang sudah ada, tetapi video marketing final Petepete v2 sebaiknya dirender ulang pada `30 fps` CFR, `1080x1920` & `1920x1080`, bitrate tinggi (`CRF 18-20` / `>= 5 Mbps`), dan audio ternormalisasi `-14 LUFS`.

---

## 2. Audit Kontras WCAG 2.1 AA Palet Prototipe `Petepete 2`

Pengujian dilakukan menggunakan rumus *relative luminance* resmi WCAG 2.1 (`L = 0.2126*R + 0.7152*G + 0.0722*B` dengan linearisasi sRGB) terhadap ambang:
- **AA Teks Normal (`< 18pt` / `< 14pt bold`):** `>= 4.50:1` (AAA: `>= 7.00:1`).
- **AA Teks Besar & Komponen UI / Ikon (`WCAG 1.4.11`):** `>= 3.00:1`.

### 2.1 Matriks Kontras Warna Mentah Prototipe

| Warna Prototipe | Di `#FFFFFF` | Di `#FAF9F7` (Canvas) | Di `#FFF2DB` (Cream) | Di `#003F40` (Deep Teal) | Di `#0E1717` (Dark Canvas) | Di `#142121` (Dark Surface) | Di `#16201C` (Dark Court) | Status WCAG AA |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| **Coral Primary `#EF5516`** | `3.51:1` (UI/Large) | `3.34:1` (UI/Large) | `3.17:1` (UI/Large) | `3.35:1` (UI/Large) | `5.18:1` (AA) | `4.71:1` (AA) | `4.76:1` (AA) | **GAGAL teks normal di terang** (`#FFF` di atas `#EF5516` = `3.51:1`); lolos di gelap & kontrol UI. |
| **Coral Bright `#FF6525`** | `2.94:1` (**FAIL**) | `2.80:1` (**FAIL**) | `2.66:1` (**FAIL**) | `4.00:1` (UI/Large) | `6.19:1` (AA) | `5.63:1` (AA) | `5.68:1` (AA) | **GAGAL total di terang** (termasuk UI `< 3.0:1`); lolos AA di tema gelap. |
| **Deep Teal `#003F40`** | `11.76:1` (AAA) | `11.18:1` (AAA) | `10.63:1` (AAA) | `1.00:1` | `1.55:1` (**FAIL**) | `1.41:1` (**FAIL**) | `1.42:1` (**FAIL**) | **AAA di terang** (termasuk di `#E6F9F5` = `10.77:1`); **gagal di gelap** (harus diganti teal terang). |
| **Teal Alt `#004646`** | `10.69:1` (AAA) | `10.16:1` (AAA) | `9.66:1` (AAA) | `1.10:1` | `1.70:1` (**FAIL**) | `1.55:1` (**FAIL**) | `1.56:1` (**FAIL**) | **AAA di terang** (di `#E6F9F5` = `9.79:1`); **gagal di gelap**. |
| **Gold Accent `#FFB800`** | `1.73:1` (**FAIL**) | `1.65:1` (**FAIL**) | `1.57:1` (**FAIL**) | `6.78:1` (AA) | `10.50:1` (AAA) | `9.54:1` (AAA) | `9.63:1` (AAA) | **GAGAL teks/ikon di terang**; **lolos AA/AAA** di atas `#003F40` & semua permukaan gelap. |
| **Ink Dark `#242321`** | `15.70:1` (AAA) | `14.92:1` (AAA) | `14.19:1` (AAA) | `1.33:1` (**FAIL**) | `1.16:1` (**FAIL**) | `1.05:1` (**FAIL**) | `1.06:1` (**FAIL**) | **AAA** di semua permukaan terang & di atas Gold (`9.05:1`). |
| **Muted Gray `#706D68`** | `5.15:1` (AA) | `4.90:1` (AA) | `4.66:1` (AA) | `2.28:1` (**FAIL**) | `3.53:1` (UI/Large) | `3.21:1` (UI/Large) | `3.24:1` (UI/Large) | **Lolos AA di terang** (tipis di `#FFF2DB`: `4.66:1`); **gagal teks normal di gelap**. |
| **Warm Canvas `#FAF9F7`** | `1.05:1` | `1.00:1` | `1.05:1` | `11.18:1` (AAA) | `17.30:1` (AAA) | `15.72:1` (AAA) | `15.87:1` (AAA) | Ideal sebagai latar halaman terang & teks di atas latar gelap/teal. |
| **Cream Tint `#FFF2DB`** | `1.11:1` | `1.05:1` | `1.00:1` | `10.63:1` (AAA) | `16.45:1` (AAA) | `14.95:1` (AAA) | `15.09:1` (AAA) | Permukaan hero/badge hangat tema terang; teks di atasnya wajib `#242321`, `#003F40`, atau `#C23F0A`. |
| **Mint Tint `#E6F9F5`** | `1.09:1` | `1.04:1` | `1.01:1` | `10.77:1` (AAA) | `16.67:1` (AAA) | `15.15:1` (AAA) | `15.30:1` (AAA) | Permukaan kartu Piko/panduan tema terang (`#003F40` di atasnya = `10.77:1`). |

### 2.2 Audit Pasangan Tombol & Badge Kritis dari `style.css` Prototipe

| Komponen Prototipe | Pasangan Warna | Rasio | Hasil |
| --- | --- | --- | --- |
| `.primary` CTA utama | `#FFFFFF` di atas `#EF5516` | `3.51:1` | **GAGAL AA teks normal** (`14px-15px` semibold butuh `>= 4.5:1`) |
| `.bell:after` / aksen oranye | `#FF6525` di atas `#FFFFFF` | `2.94:1` | **GAGAL UI `>= 3.0:1`** |
| Teks gelap di atas Coral | `#242321` di atas `#EF5516` | `4.47:1` | **GAGAL tipis** (kurang `0.03` dari `4.50:1`) |
| Teks gelap di atas Coral Bright | `#242321` di atas `#FF6525` | `5.34:1` | **LOLOS AA** (alternatif bila memakai tombol oranye cerah dengan teks gelap) |
| Pill `.piko span` | `#FFFFFF` di atas `#004646` | `10.69:1` | **LOLOS AAA** |
| Kartu `.guide` | `#004646` di atas `#E6F9F5` | `9.79:1` | **LOLOS AAA** |
| Badge Gold berteks gelap | `#242321` di atas `#FFB800` | `9.05:1` | **LOLOS AAA** (`#003F40` di atas `#FFB800` = `6.78:1` AA) |

### 2.3 Rekomendasi Kalibrasi Token Hex WCAG AA (Light & Dark Mode)

Kalibrasi berikut mempertahankan 100% identitas **Deep Teal + Oranye Koral + Emas** sekaligus memastikan seluruh teks normal `>= 4.5:1` (target aman `>= 4.7:1`) dan seluruh batas/kontrol UI `>= 3.0:1`:

#### Tema Terang (`petepete`)

| Peran Semantik | Hex Rekomendasi | Pasangan & Rasio Terverifikasi | Catatan Pemakaian |
| --- | --- | --- | --- |
| `base-100` (Permukaan kartu/sheet) | `#FFFFFF` | Teks `#242321` = `15.70:1` (AAA) | Permukaan inset bersih. |
| `base-200` (Kanvas halaman) | `#FAF9F7` | Teks `#242321` = `14.92:1` (AAA) | Identik prototipe *Warm Paper*. |
| `base-300` (Pemisah hairline) | `#E6E2DA` | Dekoratif hairline `0.5px` | Untuk batas `.input`/`.checkbox` interaktif wajib pakai `#8A867E` (`3.63:1` di `#FFF`, `3.45:1` di `#FAF9F7`). |
| `base-content` (Teks utama) | `#242321` | `15.70:1` (`#FFF`), `14.92:1` (`#FAF9F7`), `14.19:1` (`#FFF2DB`) | Dipertahankan langsung dari prototipe. |
| `muted` (Teks sekunder/placeholder) | `#66635E` | `5.98:1` (`#FFF`), `5.68:1` (`#FAF9F7`), `5.40:1` (`#FFF2DB`) | Sedikit lebih pekat dari `#706D68` agar punya margin aman di atas `#FFF2DB` & layar luar ruangan. |
| `primary` (Deep Teal merek) | `#003F40` | `#FFFFFF` di atasnya = `11.76:1`; di `#FAF9F7` = `11.18:1`; di `#E6F9F5` = `10.77:1` | Hover: `#004646` (`10.69:1`). Cocok untuk brand anchor, tab aktif, dan tombol utama bernuansa profesional. |
| `accent` / CTA Oranye Koral (AA) | `#C23F0A` | `#FFFFFF` di atasnya = `5.24:1`; di `#FAF9F7` = `4.98:1`; di `#FFF2DB` = `4.73:1` | Hover: `#A63407` (`6.74:1`). Pengganti wajib `#EF5516` untuk semua tombol berteks putih dan teks tautan oranye. |
| `coral-decorative` (Ikon/ilustrasi/bar) | `#EF5516` | `3.51:1` (`#FFF`), `3.34:1` (`#FAF9F7`), `3.17:1` (`#FFF2DB`) | Dipertahankan **khusus** grafik non-teks, ikon >= 24px, atau headline besar (`>= 24px` / `19px bold`). |
| `gold-surface` (Badge/koin/highlight) | `#FFB800` | Teks `#242321` = `9.05:1` (AAA); teks `#003F40` = `6.78:1` (AA) | **Wajib** selalu berpasangan dengan teks gelap atau ditempatkan di atas `#003F40` (`6.78:1`). |
| `warning` (Teks/ikon status menunggu) | `#855D00` | `5.89:1` (`#FFF`), `5.60:1` (`#FAF9F7`), `5.33:1` (`#FFF2DB`) | Nuansa emas tua/amber untuk teks status di permukaan terang. |
| `surface-cream` / `surface-mint` | `#FFF2DB` / `#E6F9F5` | Teks `#242321` (`14.19:1`) / `#003F40` (`10.77:1`) | Dipertahankan langsung dari prototipe untuk Hero Saldo & Laci Piko. |
| `success` / `info` / `error` | `#0E6B47` / `#0B5E75` / `#B91C1C` | `6.54:1` / `7.31:1` / `6.47:1` di `#FFFFFF` | Selaras dengan Deep Teal tanpa tabrakan visual. |

#### Tema Gelap (`petepete-dark`)

| Peran Semantik | Hex Rekomendasi | Pasangan & Rasio Terverifikasi (`#0E1717` / `#142121` / `#16201C`) | Catatan Pemakaian |
| --- | --- | --- | --- |
| `base-200` (Kanvas gelap) | `#0E1717` | Dasar Deep Teal sangat gelap, bebas silau | Menggantikan `#0D1411` agar senada dengan identitas Deep Teal. |
| `base-100` (Permukaan kartu/sheet) | `#142121` | Teks `#F2F7F6` = `15.29:1` (AAA) | Juga teruji kompatibel dengan `#16201C` (`15.44:1`). |
| `base-300` (Hairline) / Border UI | `#243838` / `#627A77` | Border kontrol `#627A77`: `3.96:1` / `3.60:1` / `3.63:1` | Memenuhi WCAG 1.4.11 (`>= 3.0:1`) untuk input & checkbox. |
| `base-content` (Teks utama) | `#F2F7F6` | `16.83:1` / `15.29:1` / `15.44:1` | Putih sejuk bernuansa teal halus. |
| `muted` (Teks sekunder) | `#9EB0AE` | `8.04:1` / `7.31:1` / `7.38:1` (AAA) | Menggantikan `#706D68` yang gagal teks normal di latar gelap. |
| `primary` (Teal Malam) | `#2DD4BF` | `9.78:1` / `8.89:1` / `8.97:1`; tombol berteks `#062121` = `9.04:1` | Padanan gelap resmi untuk `#003F40`. |
| `accent` / CTA Oranye Koral Malam | `#FF7A45` | `7.04:1` / `6.40:1` / `6.46:1`; tombol berteks `#1A0B04` = `7.43:1` | Varian `#FF6525` juga lolos (`5.63:1` di `#142121`, teks `#1A0B04` = `6.53:1`), tetapi `#FF7A45` lebih nyaman di layar OLED malam. |
| `gold` / `warning` (Emas Malam) | `#FFB800` | `10.50:1` / `9.54:1` / `9.63:1`; tombol berteks `#1A1300` = `10.65:1` | Warna emas prototipe bersinar penuh dengan kontras AAA di tema gelap. |
| Soft Badge Surfaces (Teal / Coral / Gold) | `#163333` + `#5EEAD4` / `#331B12` + `#FFA07A` / `#2E240B` + `#FFD166` | `9.13:1` / `8.09:1` / `10.60:1` | Padanan gelap untuk `#E6F9F5` dan `#FFF2DB` tanpa silau. |
| `success` / `info` / `error` | `#4ADE9B` / `#5AC8FA` / `#FF736B` | `9.62:1` / `8.73:1` / `6.24:1` di `#142121` | Mempertahankan semantik [DESIGN.md](../../DESIGN.md). |

---

## 3. Kesiapan Toolchain Video Lokal (HyperFrames vs Remotion) & Audio Bahasa Indonesia

### 3.1 Inventaris Lingkungan Lokal Terverifikasi

Hasil inspeksi terminal dan `node ~/.npm/_npx/9d87f32c72696eff/node_modules/hyperframes/dist/cli.js doctor --json`:

| Komponen | Status Lokal | Versi / Jalur Terverifikasi | Implikasi Produksi |
| --- | --- | --- | --- |
| **Mesin & RAM** | **Perhatian (8 GB RAM)** | Apple M2 (8-core @ 2400 MHz), **8.0 GB RAM** (`1.1 GB` free saat tes), `56.2 GB` free disk | `hyperframes doctor` memberi peringatan *Low memory*. Tutup browser/aplikasi berat saat render dan hindari model ML lokal berat (`MusicGen`, `LTX`, `mflux`). |
| **Node.js & npm** | Siap | `v22.12.0` (PATH default) + `v26.13.0` (`npm 11.20.0`, `pnpm 10.33.0`) di `/Users/zaycho/.nvm/versions/node/v26.13.0/bin` | Memenuhi syarat HyperFrames (`Node 22+`) maupun Remotion. |
| **FFmpeg & FFprobe** | Siap | `ffmpeg 9.0.2` & `ffprobe 9.0.2` di `/opt/homebrew/bin/` (`libx264`, `libx265`, `libvpx`, `libsvtav1`, `libopus`, `libmp3lame`, `videotoolbox`, `audiotoolbox`, `neon`) | Siap encoding MP4 H.264/AAC akselerasi Apple Silicon + mixing audio lokal. |
| **Browser Headless** | Siap | `/Applications/Google Chrome.app` (`159.0.8154.112`) | Terdeteksi otomatis oleh HyperFrames (`Chrome: ok`). Tidak perlu unduh Chromium tambahan. |
| **HyperFrames CLI** | Ter-cache di npx | `hyperframes@0.9.75` (`~/.npm/_npx/9d87f32c72696eff`) | Langsung jalan via `npx hyperframes`; lengkap dengan 19 SFX lokal terbundel di paketnya. |
| **Remotion CLI** | Ter-cache di npx | `create-video@4.0.543` (`~/.npm/_npx/f45e76a8b7cfddff`), skill v4.0.538 | Perlu scaffold proyek React baru + `npm i` (menambah bundle React/Remotion). |
| **Python & `uv`** | Siap | `python3` (3.9.6 + Pillow 11.3.0), Homebrew `python3.11/3.12/3.13`, `uv` & `uvx` di `/Users/zaycho/.local/bin/` | Mudah menjalankan alat Python terisolasi (`uvx edge-tts`) tanpa mencemari global Python. |
| **TTS Lokal (`say`)** | Siap (1 suara `id_ID`) | `/usr/bin/say` + `/usr/bin/afconvert`: **`Damayanti (id_ID)`** | Offline 100%, cocok untuk *scratch voiceover* pengukur tempo. |
| **TTS Tambahan & ASR** | Belum terpasang | `edge-tts` tidak ada, `kokoro-onnx` tidak ada, `whisper-cpp` tidak ada, `heygen` CLI tidak ada, `sox` tidak ada | Lihat matriks jalur audio Indonesia di Bagian 3.3. |

### 3.2 Perbandingan Teknis: HyperFrames vs Remotion untuk Petepete v2

| Aspek Evaluasi | HyperFrames (`v0.9.75`) | Remotion (`v4.0.543`) | Kecocokan untuk Petepete v2 |
| --- | --- | --- | --- |
| **Paradigma & Kecocokan Stack Repo** | HTML + CSS + SVG + GSAP Timeline murni. Tanpa framework JS tertentu. | Wajib **React + TypeScript** (`JSX`, `useCurrentFrame`, `spring`). | **HyperFrames unggul:** Petepete adalah **Svelte 5 + Tailwind v4** (`apps/web/package.json`), bukan React. Tampilan kartu kas, tabel sesi, dan laci Piko bisa langsung menyalin CSS/HTML Petepete tanpa menulis ulang ke React JSX. |
| **Aset Piko (PNG/WebP/SVG) & Tipografi** | Memuat langsung `assets/*.png`, `assets/*.svg`, dan `@font-face` lokal (catatan: `Bricolage Grotesque` & `Figtree` tidak termasuk 18 font bundel default, wajib ditaruh di `assets/fonts/`). | Memuat via `staticFile()` + `@remotion/google-fonts` atau `@font-face`. | **Setara**, dengan catatan HyperFrames melarang fetch jaringan saat render sehingga file `.woff2` lokal wajib disiapkan. |
| **Multi-rasio 9:16 (`1080x1920`) & 16:9 (`1920x1080`)** | Mendukung proyek terpisah atau multi-komposisi + **`--safe-zone tiktok\|reels\|shorts`** otomatis (mengecek band aman `y: 288..1248`, `x: 120..888`, menyempit ke `780px` di bawah `y=840`). | Deklarasi multi-`<Composition>` dalam satu `Root.tsx` sangat rapi; tidak ada linter safe-zone TikTok/Reels bawaan. | **HyperFrames unggul** untuk vertikal sosial (safe-zone guard bawaan); keduanya perlu re-layout manual antara 9:16 dan 16:9 (tidak sekadar crop). |
| **QA Visual & Audio Bawaan** | `npx hyperframes check --json` (lint, error JS, overlap layout, **audit kontras WCAG**, deteksi frame statis `sweep_static`), `snapshot`, `beats`, `normalize-audio`, dan **19 SFX offline terbundel**. | Remotion Studio sangat interaktif untuk scrubbing frame, `@remotion/captions`, `@remotion/media-utils`; tidak ada audit kontras/overlap/SFX terbundel bawaan. | **HyperFrames unggul** untuk alur agentic & menjaga konsistensi WCAG + audio SFX tanpa ketergantungan eksternal. |
| **Kinerja di Apple M2 8 GB RAM** | Render frame-by-frame deterministik via Chrome sistem + FFmpeg lokal. Ringan bila concurrency/worker dibatasi; 30 dtk biasanya 1-2 menit. | Chromium headless + FFmpeg juga; cukup boros RAM jika `--concurrency` default terlalu tinggi, perlu `--concurrency=1` atau `2`. | **Keduanya jalan** di M2 8 GB jika aplikasi berat ditutup dan worker dibatasi; HyperFrames lebih ringan secara dependensi proyek. |
| **Integrasi "Interactive Demo" di Landing Page `/`** | Bukan untuk runtime interaktif aplikasi web (output utamanya video MP4/WebM). | Menyediakan `@remotion/player`, tetapi memaksa menyisipkan **React runtime** ke dalam SPA **Svelte 5**. | **Jangan pakai keduanya untuk Demo Interaktif di `/`:** bangun Demo Interaktif Bareng Piko langsung sebagai komponen **Svelte 5** murni agar super ringan (`< 10 KiB`), responsif, dan langsung berbagi logika/token produksi. |

**Keputusan Rekomendasi Toolchain:**
- **Produksi 2 Video Marketing MP4 (Promo 25-30 dtk 9:16 + Explainer Mini Soccer 45-60 dtk 9:16 & 16:9):** Gunakan **HyperFrames** (disimpan di folder terpisah mis. `marketing/video/` agar terisolasi dari bundle produksi `apps/web`).
- **Demo Interaktif Landing Page (`petepete.zaycho.id/`):** Gunakan **Svelte 5 native** dengan aset WebP Piko (`~30 KiB/pose`), bukan embed Remotion `<Player>` ataupun video berat.

### 3.3 Opsi Narasi Bahasa Indonesia (Voiceover), BGM, dan SFX

#### A. Verifikasi Dukungan Bahasa Indonesia pada TTS

Temuan primer dari kode sumber `hyperframes@0.9.75` (`dist/chunk-CQNEEDSQ.js`, baris 36-46):
```js
var SUPPORTED_LANGS = ["en-us", "en-gb", "es", "fr-fr", "hi", "it", "pt-br", "ja", "zh"];
```
**Implikasi kritis:** `npx hyperframes tts` (Kokoro-82M) **TIDAK mendukung Bahasa Indonesia (`id` / `id-ID`)** dan akan menolak `--lang id` dengan error validasi. Pilihan narasi Bahasa Indonesia yang tersedia adalah:

| Jalur Narasi `id-ID` | Status di Mesin Ini | Biaya & Syarat | Kualitas Suara Indonesia | Word Timestamps / Caption | Rekomendasi Peran |
| --- | --- | --- | --- | --- | --- |
| **1. `macOS say -v Damayanti`** (`afconvert`/`ffmpeg` -> WAV 44.1 kHz) | **Siap sekarang (100% offline)** | Gratis, tanpa akun/API | Klasik/robotik (kurang hangat untuk iklan sosial) | Tidak otomatis | **Scratch track & pengukur durasi adegan** selama iterasi storyboard offline. |
| **2. `uvx edge-tts`** (`id-ID-GadisNeural` / `id-ID-ArdiNeural`) | `uvx` siap; paket belum terpasang (1 perintah) | Gratis, tanpa API key (butuh internet; endpoint Microsoft Edge non-resmi, cek kebijakan komersial) | **Natural neural Indonesia**, artikulasi Rupiah & istilah lokal jelas | **Ya** (`--write-subtitles` WebVTT/SRT) | **Jalur cepat gratis terbaik** untuk draf presentasi & prototipe bernarasi natural. |
| **3. HeyGen Free Plan (Voice Turbo)** via `media-use/audio/scripts/heygen-tts.mjs` | Perlu pasang `heygen` CLI (`>= v0.3.0`) + `npx hyperframes auth login` | **Gratis 3 menit/bulan** di Free Plan (cukup untuk 2 video total ~90 dtk) | **Tinggi / komersial** (`--lang id`) | **Ya** (`--words` JSON langsung untuk caption HyperFrames) | **Kandidat kuat final rilis** jika ingin 1 paket legal gratis (TTS + 10k+ BGM catalog). |
| **4. Rekaman Suara Manusia (Host/Kreator)** atau **Gemini TTS** (`gemini-3.8-flash-tts` / `gemini-2.5-flash-preview-tts`) | Didukung langsung oleh `media-use/audio/scripts/audio.mjs` (`{ id, audio: "take.m4a" }` atau `provider: "gemini"`) | Rekaman = Gratis; Gemini = butuh `GEMINI_API_KEY` | **Paling autentik** untuk gaya tongkrongan mini soccer / futsal Indonesia | Via transkripsi (`whisper-cpp` atau manual) | **Kualitas terbaik untuk iklan final**, terutama rekaman suara manusia asli berdurasi 30-60 detik. |

#### B. Musik Latar (BGM) & Efek Suara (SFX) Gratis/Lokal

1. **SFX (100% Siap & Gratis tanpa akun):**
   - Paket `hyperframes@0.9.75` yang sudah ter-cache menyertakan **19 file SFX offline terkurasi** (`dist/skills/media-use/audio/assets/sfx/manifest.json`), antara lain: `click` (`0.37s`), `click-soft` (`0.37s`), `pop` (`0.72s`), `chime` (`2.50s`), `notification` (`2.46s`), `ping` (`1.32s`), `sparkle` (`1.80s`), `whoosh` (`0.57s`), `whoosh-short` (`0.57s`), `whoosh-cinematic` (`5.54s`), `impact-bass-1` (`2.12s`), `impact-bass-2` (`2.59s`), `typing` (`1.50s`), `key-press` (`0.40s`), `riser` (`10.03s`), `error` (`1.62s`), dan `glitch-1..3`.
   - Untuk variasi tambahan (mis. peluit mini soccer atau denting koin), `media-use` otomatis mencari di **Openverse API** gratis (hanya lisensi **CC0** dan **CC BY**, kredit otomatis dicatat di `assets/sfx/CREDITS.md`).
2. **BGM (Musik Latar):**
   - **Jalur tercepat & ringan di M2 8 GB:** Login gratis HyperFrames (`npx hyperframes auth login`) untuk mengambil track dari katalog **10k+ BGM HeyGen**, atau unduh 1 track **CC0 / bebas royalti** lokal ke `assets/bgm/` lalu analisis ketukan dengan `npx hyperframes beats` dan lakukan ducking volume (`~0.12` / `-18 dB` di bawah suara narasi) menggunakan FFmpeg/HyperFrames.
   - **Hindari MusicGen lokal di mesin ini:** `MusicGen` butuh PyTorch + `transformers` (~300 MB model + beban RAM berat pada M2 8 GB yang saat ini hanya menyisakan `1.1 GB` free).

---

## 4. Ringkasan Rekomendasi Aksi untuk Tiket Lanjutan (`WF-18`)

1. **Aset & Brand (`logo` & `Piko`):**
   - Bersihkan noise alpha + beri padding aman `>= 12%` (isi `74-76%`) di atas latar solid `#FAF9F7` untuk `icon-maskable-192/512.png`.
   - Buat favicon `16x16` / `32x32` disederhanakan (lingkaran emas + `p` Deep Teal).
   - Re-center horizontal `hitung.png/webp` (kompensasi margin kanan `21.69%`) dan `sukses.png/webp` sebelum masuk `apps/web/public/brand/`.
2. **Sistem Warna WCAG AA:**
   - Ganti `#EF5516` dengan **`#C23F0A`** untuk tombol CTA putih & teks oranye tema terang; simpan `#EF5516` hanya untuk aksen grafis/ikon (`>= 3.0:1`).
   - Pastikan `#FFB800` di tema terang hanya dipakai sebagai latar badge berteks gelap (`#242321` / `#003F40`) atau di atas `#003F40`; pakai `#855D00` untuk teks peringatan.
   - Terapkan pasangan gelap terkalibrasi (`#0E1717` / `#142121`, `#2DD4BF`, `#FF7A45`, `#FFB800`, `#9EB0AE`, border `#627A77`).
3. **Produksi Video & Demo:**
   - Pilih **HyperFrames (`v0.9.75`)** untuk 2 video marketing MP4 (`30 fps` CFR, `1080x1920` & `1920x1080`, font lokal `Bricolage Grotesque` & `Figtree` di `assets/fonts/`, 19 SFX offline terbundel + Openverse CC0/CC BY, narasi awal `say -v Damayanti` lalu finalisasi dengan rekaman manusia / HeyGen Free Voice Turbo / `uvx edge-tts`).
   - Bangun Demo Interaktif Piko di `/` langsung menggunakan **Svelte 5** agar nol ketergantungan React dan tetap ringan di koneksi seluler Indonesia.
