---
id: WF-19
title: Riset teknis toolchain video marketing (HyperFrames vs Remotion), narasi audio Indonesia, dan audit aset Petepete 2
status: closed
labels:
  - wayfinder:research
parent: WF-18
assignee: research-subagent
blocked_by: []
---

## Question

Kumpulkan fakta teknis terverifikasi dari lingkungan lokal, dokumentasi skill terkait, dan berkas aset di `/Users/zaycho/Downloads/Petepete 2` untuk memandu keputusan rebrand visual dan produksi *interactive video marketing*:

1. **Audit teknis aset `/Users/zaycho/Downloads/Petepete 2`:**
   - Dimensi piksel, rasio aspek, ukuran file (PNG vs WebP), transparansi alpha, serta margin/safe-zone pada `logo.png/webp`, `piko.png/webp`, `hitung.png/webp`, `sukses.png/webp`, dan `wallet.svg`. Apakah `logo.png` cukup aman untuk `icon-maskable` PWA (zona aman 80%) dan favicon 16px, atau butuh padding tambahan?
   - Spesifikasi teknis `Piko.mp4` (resolusi, FPS, durasi, codec video/audio, bitrate, ukuran file) melalui `ffprobe` / inspeksi lokal.
2. **Audit kontras WCAG AA atas palet prototipe `Petepete 2`:**
   - Hitung rasio kontras eksak untuk warna utama prototipe (`#EF5516`, `#FF6525`, `#003F40`, `#004646`, `#FFB800`, `#242321`, `#706D68`, `#FAF9F7`, `#FFF2DB`, `#E6F9F5`) dan identifikasi pasangan mana yang lolos atau gagal WCAG AA (`>= 4.5:1` teks normal, `>= 3.0:1` teks besar/kontrol UI), serta rekomendasi nilai hex terdekat yang lolos untuk tema terang & tema gelap.
3. **Kesiapan toolchain produksi video lokal (HyperFrames vs Remotion):**
   - Periksa dokumentasi skill lokal (`hyperframes`, `hyperframes-cli`, `media-use`, `remotion-best-practices`) dan cek biner/perkakas yang tersedia di mesin lokal (`ffmpeg`, `ffprobe`, Chrome/Chromium, `npx hyperframes`, `remotion`, `say` / TTS lokal).
   - Bandingkan kelayakan teknis HyperFrames vs Remotion untuk merender UI HTML/CSS Petepete + aset Piko (WebP/PNG) ke MP4 9:16 & 16:9 beserta pilihan narasi Bahasa Indonesia & SFX gratis/lokal.

## Resolution

Riset primer dan inspeksi empiris selesai serta didokumentasikan lengkap di [docs/research/toolchain-video-audio-dan-audit-aset-petepete-2.md](../docs/research/toolchain-video-audio-dan-audit-aset-petepete-2.md). Ringkasan hasil terverifikasi:

1. **Audit aset `/Users/zaycho/Downloads/Petepete 2`:**
   - Master PNG (`logo.png`, `piko.png`, `hitung.png`, `sukses.png`) berdimensi `1254x1254` RGBA (`842.8 KiB` sampai `1,633.0 KiB`), sedangkan versi WebP (`400x400` RGBA, 1 frame non-animasi) hanya `28.2-31.2 KiB` (hemat `96.3%-98.1%`). `wallet.svg` berukuran `2.18 KiB` (`viewBox="0 0 360 190"`, warna hardcoded).
   - **`logo.png` tidak aman langsung untuk PWA `icon-maskable` maupun favicon `16px`:** radius konten mencapai `0.9570` (`6.61%` piksel opaque keluar dari zona aman `80%`) dan ada noise alpha tipis di tepi. Wajib dibersihkan, diskala ke `74-76%` di atas latar solid `#FAF9F7`/`#FFFFFF` untuk maskable icon, serta dibuat varian favicon `16px/32px` yang disederhanakan (lingkaran emas + huruf `p` Deep Teal).
   - **`hitung.png/webp` asimetris ke kiri** (margin kiri `6.30%` vs kanan `21.69%`), sehingga wajib di-trim dan di-recenter sebelum masuk aset produksi.
   - **`Piko.mp4`:** `1080x1920` (9:16), H.264 High `yuv420p`, `25 fps` nominal (`600` frame, `23.80 s` video / `24.00 s` audio AAC mono `44.1 kHz`), bitrate total `300.7 kbps`, ukuran `880.8 KiB`, kekerasan audio sangat pelan (`mean_volume -26.4 dB`, `max_volume -11.7 dB`). Layak sebagai referensi, tetapi materi final harus dirender ulang `30 fps` CFR bitrate tinggi dengan audio `-14 LUFS`.
2. **Audit kontras WCAG 2.1 AA:**
   - **Lolos di tema terang:** `#003F40` (`11.76:1` di `#FFF`, `10.77:1` di `#E6F9F5`), `#004646` (`10.69:1`), `#242321` (`15.70:1`), dan `#706D68` (`5.15:1` di `#FFF`, `4.66:1` di `#FFF2DB`).
   - **Gagal teks normal di tema terang:** `#EF5516` (`3.51:1` dengan `#FFF`, hanya lolos UI/teks besar), `#FF6525` (`2.94:1`, gagal total di terang), dan `#FFB800` (`1.73:1` di `#FFF`, tetapi AAA sebagai latar badge berteks `#242321` = `9.05:1` dan AA di atas `#003F40` = `6.78:1`).
   - **Kalibrasi AA direkomendasikan:** Tema terang memakai `#C23F0A` (`5.24:1` dengan `#FFF`, `4.73:1` di `#FFF2DB`) untuk tombol/teks Coral, `#EF5516` khusus elemen dekoratif/ikon (`>= 3.0:1`), `#855D00` (`5.89:1`) untuk teks emas/peringatan, `#66635E` (`5.98:1`) untuk muted, dan `#8A867E` (`3.63:1`) untuk batas kontrol. Tema gelap (`#0E1717` / `#142121`) memakai `#2DD4BF` (`8.89:1`+), `#FF7A45` (`6.40:1`+), `#FFB800` (`9.54:1`+), `#9EB0AE` (`7.31:1`+), dan batas `#627A77` (`3.60:1`+).
3. **Toolchain video & audio Indonesia:**
   - **HyperFrames (`v0.9.75` sudah ter-cache lokal)** dipilih sebagai toolchain utama video MP4 9:16 & 16:9 karena Petepete memakai Svelte 5 + Tailwind v4 (bukan React seperti syarat Remotion), berjalan langsung dengan Chrome sistem (`159.0.8154.112`), Node `v22.12.0`/`v26.13.0`, dan `ffmpeg 9.0.2`, memiliki `check --json` (kontras + `--safe-zone tiktok|reels|shorts`), serta membawa 19 SFX offline terbundel. Demo Interaktif di Landing Page `/` dibangun langsung dengan **Svelte 5** murni.
   - **Audio Indonesia & batasan RAM:** Kokoro-82M bawaan HyperFrames **tidak mendukung `id-ID`**. Gunakan `macOS say -v Damayanti` untuk scratch track offline instan, lalu finalisasi narasi via rekaman suara manusia / HeyGen Free Plan (3 mnt/bln Voice Turbo + word timestamps + 10k+ BGM) / `uvx edge-tts` (`id-ID-GadisNeural`/`ArdiNeural`). Karena mesin lokal adalah Apple M2 **8 GB RAM** (`1.1 GB` free saat tes), tutup aplikasi berat saat render dan hindari generator ML lokal (`MusicGen`/`LTX`).
