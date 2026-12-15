# 0004 — Sederhanakan Hierarki ke Group → Session dengan Schedule Opsional

Status: accepted

Kedua dokumen sumber memakai kata `Event` dengan makna berlawanan: `brainstroming.md` memakainya untuk acara aktual (tanggal, budget, peserta, pengeluaran), sedangkan `Petepete MVP` memakainya untuk definisi jadwal/template yang membungkus `Session`. Kita menyederhanakan hierarki domain menjadi **`Group → Session`** (dengan `ends_at` opsional untuk acara multi-hari) dan mengganti entitas jadwal berulang menjadi **`Schedule` (Jadwal Rutin)** yang opsional (`sessions.schedule_id` nullable), sambil memensiunkan istilah `Event` dari model domain dan kode.

## Considered Options

- **3 lapis wajib `Group → Event (recurring | one_off) → Session` (`Petepete MVP`)** — memaksa setiap acara sekali jalan membuat record `Event(one_off)` kosong yang tidak memiliki nilai tambah dan mempertahankan benturan kosakata `Event`.
- **`Event` datar tanpa grup (`brainstroming.md`)** — ringkas untuk satu acara, tetapi tidak bisa menampung grup rutin maupun carry-over saldo lintas sesi.
- **`Group → Session` dengan `Schedule` opsional** *(dipilih)* — menghilangkan benturan kosakata, membiarkan acara sekali jalan (baik grup baru lewat onboarding 1-langkah maupun acara khusus di dalam grup rutin) hidup langsung sebagai `Session`, sambil tetap mendukung jadwal rutin dan template biaya di `Schedule`.

## Consequences

- Di `GLOSSARY.md`, skema D1, dan kontrak API, istilah kanonis adalah `Group`, `Schedule`, dan `Session` (tanpa tabel `events`).
- Deduplikasi cron sesi rutin memakai `(schedule_id, starts_at)` pada `sessions` yang memiliki `schedule_id IS NOT NULL`.
- UI tetap dapat memakai label santai *"Sesi"* untuk grup rutin dan *"Acara"* pada alur cepat pembuatan acara sekali jalan di atas entitas `Session` yang sama.
