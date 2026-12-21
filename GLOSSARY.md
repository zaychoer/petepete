# Petepete

Manajemen patungan biaya kelompok dan buku kas transparan untuk grup rutin (olahraga/komunitas) maupun acara sekali jalan.

## Language

### Struktur Grup & Sesi

**Group (Grup)**:
Wadah permanen yang memiliki satu buku kas bersama, satu daftar anggota, dan pengaturan patungan sendiri.
_Avoid_: Team, Club, Workspace

**Schedule (Jadwal Rutin)**:
Aturan pengulangan berkala opsional di dalam sebuah Grup yang secara otomatis melahirkan Sesi baru beserta daftar pos biaya bawaannya.
_Avoid_: Event, Recurring Event, Template

**Session (Sesi)**:
Satu kejadian patungan di dalam sebuah Grup—baik hasil dari Jadwal Rutin maupun acara sekali jalan, berdurasi satu hari atau multi-hari—yang memuat peserta, pos biaya, target anggaran opsional, dan tagihan.
_Avoid_: Event, Activity, Match, Trip

### Orang & Partisipasi

**Host**:
Anggota yang bertindak sebagai pengelola dan bendahara Grup dengan hak mengatur sesi, mencatat biaya, menerbitkan tagihan, dan mencatat pembayaran.
_Avoid_: Admin, Owner, Treasurer

**Member (Anggota)**:
Orang yang terdaftar tetap di dalam sebuah Grup dan ikut tercatat lintas Sesi pada buku kas Grup tersebut.
_Avoid_: User, Participant (gunakan Participant khusus untuk konteks satu Sesi)

**Guest (Tamu)**:
Anggota ringan di dalam sebuah Grup yang cukup dicatat dengan nama tampilan (nomor WhatsApp opsional) tanpa perlu memiliki akun.
_Avoid_: Visitor, Anonymous

**Participant (Peserta Sesi)**:
Keterlibatan seorang Anggota atau Tamu pada satu Sesi tertentu, termasuk jawaban RSVP, status ikut patungan, bobot porsi, dan biaya kustom opsional.
_Avoid_: Attendee, Member (dalam konteks hitungan satu Sesi)

**Billed Participation (Ikut Patungan)**:
Status tunggal pada Peserta Sesi yang menentukan apakah orang tersebut masuk dalam pembagian biaya Sesi.
_Avoid_: Attended (sebagai konsep terpisah), Active Flag

### Biaya & Anggaran

**Cost Item (Pos Biaya)**:
Satu baris pengeluaran pada sebuah Sesi yang memiliki kategori, nominal, cakupan penanggung (semua peserta atau sebagian), dan seorang Penalang.
_Avoid_: Expense, Transaction, Line Item

**Payer (Penalang)**:
Anggota atau Tamu yang menalangi pembayaran sebuah Pos Biaya terlebih dahulu sehingga tercatat memiliki hak kredit atas nominal tersebut.
_Avoid_: Spender, Creditor, Reimbursee

**Target Budget (Target Anggaran)**:
Plafon rencana total pengeluaran opsional pada sebuah Sesi yang dipakai sebagai acuan pemantauan serapan anggaran.
_Avoid_: Limit, Cap, Quota

**Custom Share (Biaya Kustom)**:
Nominal patungan tetap opsional yang ditetapkan untuk seorang Peserta Sesi sebagai total akhir kewajibannya pada Sesi tersebut, menggantikan pembagian proporsional berbasis bobot dan tidak dibulatkan lagi.
_Avoid_: Fixed Price, Override, Special Rate

### Kalkulasi & Kas

**Weight (Bobot Porsi)**:
Pengali proporsional seorang Peserta Sesi non-kustom terhadap beban biaya bersama (misalnya `1,00×` individu, `2,00×` keluarga, `0,50×` anak).
_Avoid_: Ratio, Portion, Multiplier

**Rounding Unit (Satuan Pembulatan)**:
Kelipatan pembulatan ke atas milik sebuah Grup yang diterapkan satu kali pada total bagian mentah setiap Peserta Sesi non-kustom.
_Avoid_: Step, Precision, Ceiling

**Cash Reserve (Kas Grup)**:
Akun kas bersama milik sebuah Grup di dalam buku kas yang menampung selisih pembulatan serta surplus biaya kustom dan dapat digunakan untuk pengeluaran bersama Grup.
_Avoid_: Surplus, Pool, Balance

**Share (Bagian Patungan)**:
Kewajiban bruto seorang Peserta Sesi hasil kalkulasi seluruh pos biaya Sesi sebelum dipotong talangan dan kredit saldo.
_Avoid_: Subtotal, Cost, Obligation

**Amount Due (Sisa Tagihan Sesi)**:
Nominal bersih yang masih perlu dibayar oleh seorang Peserta Sesi setelah Bagian Patungan dikurangi kredit saldo lama dan talangan pada Sesi tersebut.
_Avoid_: Net Bill, Debt, Balance

### Pembayaran & Buku Kas

**Bill (Tagihan)**:
Catatan kewajiban pembayaran milik seorang Peserta Sesi pada satu Sesi yang telah diterbitkan, dengan status pelunasan (`Menunggu`, `Cicilan`, `Lunas`, atau `Dibatalkan`).
_Avoid_: Invoice, Debt, Charge

**Session Revision (Revisi Tagihan)**:
Pembaruan resmi atas Pos Biaya atau Peserta Sesi pada sebuah Sesi yang sudah diterbitkan, dengan menghitung ulang selisih kewajiban peserta secara append-only tanpa menghapus riwayat pembayaran sebelumnya.
_Avoid_: Re-bill, Edit Bill, Override

**Payment (Pembayaran)**:
Catatan setoran manual dari seorang Anggota atas sebuah Tagihan—baik cicilan sebagian maupun pelunasan penuh—beserta metode pembayaran dan catatannya.
_Avoid_: Installment (sebagai entitas terpisah), Transfer, Deposit

**Reimbursement (Penggantian Talangan)**:
Catatan pengembalian dana dari Bendahara kepada seorang Penalang yang memiliki saldo positif (*Perlu Diganti*).
_Avoid_: Refund, Payout, Settlement

**Treasury (Dana di Bendahara)**:
Akun penampungan pada buku kas Grup yang merekam total uang peserta yang sedang dipegang oleh Host/Bendahara, terpisah dari saldo pribadi Host.
_Avoid_: Host Balance, Cashbox, Wallet

**Reversal (Koreksi / Pembatalan)**:
Transaksi buku kas baru dengan arah debit-kredit kebalikan penuh dari transaksi asal disertai alasan wajib, untuk mengoreksi pencatatan tanpa mengubah atau menghapus riwayat.
_Avoid_: Delete, Edit, Undo

**Payment Instructions (Instruksi Pembayaran)**:
Informasi rekening bank atau e-wallet milik Grup yang ditampilkan pada halaman tagihan peserta untuk memandu pembayaran manual.
_Avoid_: Payout Account, Gateway Config

### Akses & Berbagi

**Share Link (Tautan Berbagi Grup)**:
Tautan publik baca-saja milik sebuah Grup yang memungkinkan peserta melihat ringkasan anggaran, status tagihan, dan buku kas tanpa perlu login.
_Avoid_: Invite Link, Public URL

**RSVP Link (Tautan RSVP)**:
Tautan publik milik sebuah Sesi berstatus draf yang memungkinkan anggota atau tamu mengirim jawaban kehadiran tanpa login.
_Avoid_: Attendance Link, Join Link

**Bill Link (Tautan Tagihan Pribadi)**:
Tautan publik baca-saja khusus untuk satu Tagihan peserta yang menampilkan rincian pos biaya, progres cicilan, sisa tagihan, dan instruksi pembayaran manual.
_Avoid_: Pay Link, Payment Page

**Archived Group (Grup Diarsipkan)**:
Status Grup yang telah ditutup aktivitasnya sehingga jadwal rutin berhenti dan seluruh tautan publik dinonaktifkan, sementara riwayat buku kas tetap terjaga.
_Avoid_: Deleted Group, Inactive Group

### Panduan & Identitas

**Piko**:
Maskot resmi Petepete sekaligus pemandu interaktif deterministik yang menjelaskan hubungan antara Dana di Bendahara, Penggantian Talangan, dan Kas Grup, menyediakan simulasi hitung patungan cepat tanpa mengubah buku kas, menyambut pengguna baru, dan merayakan pelunasan.
_Avoid_: Bot, AI Assistant, Chatbot
