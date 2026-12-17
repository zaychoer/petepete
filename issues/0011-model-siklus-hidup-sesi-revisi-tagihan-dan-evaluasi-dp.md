---
id: WF-11
title: Menentukan model siklus hidup Sesi, Revisi Tagihan, dan evaluasi fase DP awal
status: closed
labels:
  - wayfinder:grilling
parent: WF-10
assignee: zaycho
blocked_by: []
---

## Question

Menetapkan model domain siklus hidup `Session` dan batasan jalur perubahan data ketika input dilakukan bertahap atau terjadi kesalahan input di awal (salah nominal, salah pilih Penalang, lupa pos biaya, atau perubahan peserta) setelah tagihan terbit:

1. **Siklus hidup Sesi & istilah kanonis:** Apakah status `Session` tetap `draft -> billed -> settled` dengan aksi baru **Revisi Tagihan (Amend)** yang bisa dilakukan pada Sesi `billed` maupun `settled` (kembali membuka status ke `billed` jika muncul sisa tagihan baru), atau perlu status tambahan seperti `open / collecting` (fase kumpul DP sebelum biaya final)?
2. **Evaluasi kebutuhan fase DP awal vs Revisi Tagihan:** Pada acara multi-hari (mis. Outing Vila) di mana Host ingin menarik patungan/DP di awal sebelum semua pos biaya akhir terkumpul, apakah alur *"input biaya awal -> terbitkan -> terima pembayaran -> Revisi Tagihan di akhir saat biaya final masuk"* sudah cukup natural dan tidak membingungkan, atau memang dibutuhkan konsep setoran DP/uang muka terpisah sebelum tagihan final?
3. **Batas tegas 3 jalur aksi pasca-terbit:** Kapan Host seharusnya memakai (a) **Batalkan Tagihan** (kembali ke `draft`, hanya bila belum ada pembayaran aktif), (b) **Revisi Tagihan** (koreksi/tambah/hapus pos biaya atau peserta pada Sesi yang sama meski sudah ada pembayaran/`Lunas`), dan (c) **Biaya di Jalan** (membuat Sesi baru terpisah)? Apakah fitur *Biaya di Jalan* tetap dipertahankan berdampingan dengan *Revisi Tagihan*, atau digabungkan/disederhanakan?
4. **Batasan apa saja yang boleh diubah saat Revisi:** Selama Revisi pada Sesi yang sudah memiliki pembayaran, apakah semua atribut Sesi boleh diubah (tambah/edit/hapus `Cost Item`, ganti `Payer`, ubah `Participant` ikut/tidak ikut, ubah `Weight` / `Custom Share`, ubah `Rounding Unit` / `Target Budget`), atau ada atribut tertentu yang tetap dikunci?
5. **Kosakata `GLOSSARY.md` & pertimbangan ADR:** Istilah kanonis apa yang dicatat ke `GLOSSARY.md` untuk mekanisme revisi ini (dan apakah keputusan model siklus hidup ini memerlukan ADR baru)?

## Resolution

Keputusan disahkan melalui diskusi dua ronde, dengan istilah kanonis dicatat di [GLOSSARY.md](../GLOSSARY.md) dan keputusan arsitektur di [ADR-0008](../docs/adr/0008-session-revision-over-collecting-phase.md):

1. **Siklus hidup tetap 3 status (`draft -> billed -> settled`) + `Session Revision (Revisi Tagihan)`:** Tidak menambah status ke-4 (`open / collecting`). Untuk acara multi-hari (input biaya awal lalu tambah biaya akhir) maupun olahraga rutin (koreksi salah input), Host menerbitkan tagihan berdasarkan pos biaya yang sudah ada, lalu menjalankan **Revisi Tagihan** pada Sesi `billed` maupun `settled`. Bila revisi memunculkan sisa tagihan baru pada Sesi `settled`, status Sesi otomatis terbuka kembali ke `billed`; bila seluruh sisa menjadi Rp 0, status menjadi `settled`.
2. **`Revisi Tagihan` menggantikan tombol `Biaya di Jalan` di Tab Biaya:** Di dalam Tab Biaya Sesi yang sudah terbit, `Revisi Tagihan` menjadi satu-satunya aksi utama agar total biaya, Target Anggaran, dan 1 Tautan Tagihan peserta tetap menyatu di Sesi yang sama. Host yang memang ingin memisahkan Sesi baru tetap membuatnya dari halaman Grup.
3. **Peran `Batalkan Tagihan` tetap dipertahankan:** Khusus untuk kembali bersih ke status `draft` ketika belum ada 1 pun pembayaran aktif (mis. salah klik terbit atau ingin membuka lagi RSVP publik). `Revisi Tagihan` dipakai untuk perubahan pada Sesi yang sudah terbit, baik sebelum maupun sesudah ada pembayaran masuk.
4. **Ruang lingkup atribut yang dapat direvisi:** Dalam 1 kali Revisi, Host boleh mengubah penuh **Pos Biaya** (tambah, edit, hapus, ganti Penalang, nominal, jumlah satuan, kategori, catatan, cakupan `all`/`subset`) dan **Peserta Sesi** (tambah/keluarkan dari `Ikut Patungan`, ubah Bobot Porsi, ubah Biaya Kustom). `rounding_unit` tetap terkunci mengikuti nilai saat Sesi diterbitkan, sedangkan `target_budget` tetap bebas diedit terpisah.
5. **Alasan wajib, frekuensi, dan batas arsip:** Setiap penerapan Revisi mewajibkan alasan singkat (1 sampai 200 karakter). Sesi dapat direvisi lebih dari satu kali tanpa batas selama Grup berstatus `active`, dan terkunci penuh jika Grup berstatus `Archived Group`.
6. **Domain Model & ADR:** Istilah **Session Revision (Revisi Tagihan)** ditambahkan ke [GLOSSARY.md](../GLOSSARY.md), dan trade-off siklus hidup dicatat pada [ADR-0008](../docs/adr/0008-session-revision-over-collecting-phase.md).
