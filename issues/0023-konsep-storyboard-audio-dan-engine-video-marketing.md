---
id: WF-23
title: Menentukan konsep, skrip storyboard, voiceover, dan engine produksi Interactive Video Marketing
status: closed
labels:
  - wayfinder:grilling
parent: WF-18
assignee: zaycho
blocked_by:
  - WF-19
  - WF-20
---

## Question

Dengan berbekal temuan teknis dari [Riset teknis toolchain video marketing (HyperFrames vs Remotion), narasi audio Indonesia, dan audit aset Petepete 2](./0019-riset-toolchain-video-audio-dan-audit-aset-petepete-2.md) dan identitas visual dari [Menetapkan sistem identitas visual Petepete v2, kalibrasi warna WCAG AA, logo PWA, dan peran domain Piko](./0020-sistem-identitas-visual-v2-wcag-logo-dan-peran-piko.md), kunci arah produksi 2 paket video marketing:

1. **Pilihan Engine Video & Workflow Render:** Memilih engine utama (**HyperFrames** vs **Remotion**) agar tim bisa merender UI Petepete v2 + animasi maskot Piko secara deterministik dari kode menjadi MP4 berkualitas tinggi (1080x1920 9:16 dan 1920x1080 16:9).
2. **Konsep & Storyboard Video 1 (Promo Singkat 25-30 detik, 9:16):** Meng-upgrade `Piko.mp4` dari slide statis menjadi motion-graphics hidup (hook *"Patungan bareng, urusan uang nggak perlu ribet"*, transisi Piko 3 pose, animasi kalkulasi & kartu tagihan UI Petepete v2 asli, serta CTA ke Demo Interaktif Bareng Piko di `petepete.zaycho.id`).
3. **Konsep & Storyboard Video 2 (Explainer Mini Soccer 45-60 detik, 9:16 & 16:9):** Menentukan alur adegan lengkap kasus nyata Mini Soccer (buka RSVP -> hapus tamu tidak hadir -> input biaya lapangan & penalang -> tarif tetap/bagi rata -> terbit tagihan & share WA -> pantau cicilan + Buku Kas 3-Akun) yang juga bisa disematkan ke dalam *Tanya Piko* dan Landing Page.
4. **Desain Audio, Voiceover Bahasa Indonesia, & Subtitle/Caption:** Menentukan gaya narasi (suara ramah/santai ala anak muda Indonesia vs teks kinetik + musik + SFX tanpa voiceover), strategi pembuatan audio (TTS lokal/cloud atau rekaman human), dan subtitle baked-in untuk penonton muted di Reels/TikTok/WA Status.

## Resolution

Konsep, storyboard, audio, dan engine produksi untuk 2 paket Video Marketing Petepete v2 disahkan:

1. **Engine Video, Standar Output, & Thumbnail:**
   - Menggunakan **HyperFrames (`v0.9.75`)** di direktori terpisah `marketing/video/` (terisolasi dari bundle produksi `apps/web`).
   - Standar ekspor: **`30 fps` CFR**, H.264 High (`CRF 18-20`), audio stereo AAC ternormalisasi **`-14 LUFS`**, resolusi **`1080x1920` (9:16)** dan **`1920x1080` (16:9)**.
   - Memakai font lokal `.woff2` (`Bricolage Grotesque` & `Figtree`), aset Piko master `1254x1254` PNG (re-centered), validasi otomatis `npx hyperframes check --safe-zone tiktok`, serta ekspor thumbnail statis (`1080x1920` & `1280x720`) dari frame kunci.
2. **Storyboard Video 1: Promo Singkat (28 Detik, 9:16):**
   - Meng-upgrade `Piko.mp4` menjadi motion-graphics hidup dengan 6 beat:
     1. `0-4 dtk` (Hook): *"Habis main, masih pusing nagih patungan di grup WA?"* + Piko melambai (`piko`) + sapu bersih chat berantakan.
     2. `4-9 dtk` (RSVP Cepat): Layar UI Petepete v2; 10 pemain isi RSVP tanpa login.
     3. `9-15 dtk` (Biaya & Penalang): Piko (`hitung`) + kartu biaya lapangan Rp 500.000 ditalangi Dimas.
     4. `15-20 dtk` (Hitung Otomatis): `Rp 50.000/orang`; Dimas tampil `Perlu Diganti +Rp 450.000`.
     5. `20-24 dtk` (Share WA & Lunas): Klik `Bagikan ke WA` -> status berubah ke `Lunas` + Piko (`sukses`).
     6. `24-28 dtk` (CTA): *"Patungan bareng, urusan uang nggak perlu ribet."* + logo `petepete` + `petepete.zaycho.id/?demo=minisoccer`.
3. **Storyboard Video 2: Explainer Mini Soccer (50-55 Detik, 9:16 & 16:9):**
   - Dipakai di YouTube/Landing Page & disematkan lazy-load di laci *Tanya Piko*, mencakup 7 beat:
     1. `0-6 dtk`: Intro Piko + skenario *"Mini Soccer Jumat malam, 14 pemain, tarif tetap Rp 50.000/orang"*.
     2. `6-13 dtk`: Tautan `/rsvp/...` tanpa login -> 2 tamu batal -> Host klik `Hapus 2 Tamu Tidak Hadir`.
     3. `13-21 dtk`: Biaya lapangan Rp 650.000 (penalang Raka) + air Rp 50.000 -> 1 klik `Terapkan Tarif Tetap Rp 50.000`.
     4. `21-29 dtk`: Pratinjau & Terbitkan + Raka terpotong porsinya dan mendapat hak `Perlu Diganti`.
     5. `29-38 dtk`: Bagikan WA -> peserta cek `/bill/...` tanpa login, salin rekening -> Host geser kanan (*Swipe-to-Pay*) untuk Lunas/cicilan.
     6. `38-46 dtk`: Piko menjelaskan Hero Saldo 3-Akun (*Total Saldo Kas*, *Dana di Bendahara*, *Perlu Diganti*) + **Tabel Kas ala Google Sheet**.
     7. `46-52 dtk`: CTA `petepete.zaycho.id/?demo=minisoccer` (*Gratis untuk grup rutinmu!*).
4. **Audio, Voiceover Bahasa Indonesia, & Subtitle Baked-In:**
   - Narasi `id-ID` memakai gaya santai-ramah karakter Piko via pipeline 2 tahap: `uvx edge-tts` (`id-ID-GadisNeural` dengan *word timestamps*) untuk produksi cepat, dengan slot audio modular agar mudah ditukar 1 file ke **rekaman suara manusia** atau **HeyGen Free Voice Turbo**.
   - Menggunakan 19 SFX offline terbundel HyperFrames (`pop`, `click`, `whoosh-short`, `chime`, `sparkle`) + 1 track BGM upbeat bebas royalti (CC0 / HeyGen Free) yang di-duck `-18 dB` saat narasi bicara.
   - Subtitle baked-in wajib tampil besar dan kontras tinggi di dalam *safe-zone* TikTok/Reels/Shorts dengan sorotan kata kunci (`Rp 50.000`, `Tanpa Login`, `Kas Grup`).
