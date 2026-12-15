---
id: WF-4
title: Menyatukan model domain Group-Event-Session dan menyeleksi fitur acara dari brainstroming.md
status: closed
labels:
  - wayfinder:grilling
parent: WF-1
assignee: zaycho
blocked_by: []
---

## Question

Menyatukan istilah dan batas entitas domain yang bertabrakan antara `Petepete MVP` dan `brainstroming.md` (sekaligus melahirkan `GLOSSARY.md` awal) serta memutuskan fitur acara mana dari `brainstroming.md` yang masuk MVP vs P1:

1. **Hierarki `Group → Event → Session` untuk acara `one_off`:** Bagaimana acara besar sekali jalan (mis. sewa vila/outing) dimodelkan di tulang punggung Petepete? Apakah selalu berada di dalam sebuah `Group` (dengan shortcut onboarding 1-langkah untuk acara sekali jalan), dan bagaimana kosakata bakunya di UI bahasa Indonesia santai agar pengguna tidak bingung antara *Grup*, *Jadwal/Event*, dan *Sesi/Acara*?
2. **Target Budget & Serapan Anggaran:** Apakah `target_budget`, sisa budget, progress bar warna, dan rekap kategori dari `brainstroming.md` masuk ke MVP (sebagai kolom opsional di `Session` atau `Event`)?
3. **Rincian Item Belanja (`qty × harga satuan`) & Status Vendor:** Di `Petepete`, input pos biaya ditargetkan ≤ 3 tap (`kategori → nominal → simpan`) dengan `scope: all | subset`. Di `brainstroming.md`, pengeluaran punya `quantity`, `unit_price`, dan `payment_status` ke vendor (`Lunas`, `DP / Sebagian`, `Belum Bayar`). Mana yang diadopsi ke MVP (misalnya opsional/terlipat agar jalur cepat ≤ 3 tap tidak rusak) dan mana yang diparkir?
4. **Peserta, RSVP, Kehadiran & Biaya Kustom:** Bagaimana menyatukan `GroupMember` (`host/member/guest`) + `SessionParticipant` (`rsvp`, `attended`, `weight`) dengan `is_active` (`ikut_patungan`) dan `custom_amount` dari `brainstroming.md`? Apakah RSVP web tetap masuk MVP, dan apakah `custom_amount` masuk MVP?

## Resolution

Keputusan disahkan melalui diskusi dua ronde, dengan kosakata kanonis dicatat di [GLOSSARY.md](../GLOSSARY.md) dan keputusan struktural di [ADR-0004](../docs/adr/0004-group-session-optional-schedule.md):

1. **Hierarki `Group → Session` + `Schedule` opsional:** Memensiunkan istilah `Event` yang bentrok. Setiap kejadian patungan (rutin maupun sekali jalan, 1 hari atau multi-hari lewat `ends_at` opsional) adalah `Session` di bawah `Group`; `Schedule` (Jadwal Rutin) bersifat opsional (`schedule_id` nullable) untuk generasi sesi otomatis beserta template pos biaya bawaan. Alur *"Buat Acara Sekali Jalan"* otomatis membuat 1 `Group` + 1 `Session` dalam satu langkah.
2. **Preset template & default Penalang:** Onboarding menyediakan 6 preset template (**Futsal, Badminton, Padel, Mini Soccer, Liburan / Outing, Acara Umum**) yang mengisi saran kategori pos biaya bawaan sambil tetap mengizinkan kategori bebas (*custom*). Default **Penalang (*Payer*)** tiap `Cost Item` adalah **Host**, dan dapat diganti ke anggota/tamu mana pun.
3. **Target Budget & rekap kategori (masuk MVP):** `target_budget` menjadi kolom opsional pada `Session` (disembunyikan bila kosong/0 agar sesi rutin tetap ringkas; menampilkan kartu *Sisa Budget* & bilah serapan anggaran bila diisi), disertai rekap pengeluaran per kategori dari `Cost Item`.
4. **Rincian `Cost Item` (`qty × unit_price` masuk opsional; status vendor ke P1):** Jalur cepat input ≤ 3 tap (`kategori → nominal → simpan`) tetap dipertahankan dengan rincian `quantity × unit_price` opsional/terlipat. **`quantity` dikunci bilangan bulat positif (`integer ≥ 1`, default `1`)** agar `total_amount = quantity × unit_price` selalu eksak dalam `i64` tanpa floating-point. Status bayar ke vendor (`Lunas / DP / Belum Bayar`) ditunda ke **P1** (pakai `notes` opsional di MVP) agar tidak merusak semantik kredit penalang di double-entry ledger.
5. **Peserta, RSVP Web & `Custom Share` (masuk MVP):** Konsep `attended` dan `ikut_patungan` disatukan menjadi satu status **Billed Participation (Ikut Patungan)** pada `Participant` (terisi otomatis dari RSVP `"Ikut"`, dapat di-toggle bebas oleh Host tanpa wajib RSVP). Peran `GroupMember` tetap `host | member | guest` (tamu cukup nama, nomor WA opsional). RSVP Web hanya aktif selama `Session` berstatus `draft` (beralih ke mode baca setelah tagihan terbit), dan tamu baru dari RSVP selalu melewati tinjauan Host sebelum tagihan diterbitkan. **`Custom Share` (`custom_amount` opsional)** masuk MVP berdampingan dengan `weight` dan cakupan `Cost Item` (`all` / `subset`).
