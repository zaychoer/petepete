<script lang="ts">
  import Icon from '../components/Icon.svelte';

  interface Props {
    isLoggedIn?: boolean;
    onNavigate: (path: string) => void;
  }
  let { isLoggedIn = false, onNavigate }: Props = $props();

  function goBack() {
    if (typeof window !== 'undefined' && window.history.length > 1) {
      window.history.back();
    } else {
      onNavigate('/');
    }
  }
</script>

<article class="mx-auto flex w-full min-w-0 max-w-[65ch] flex-col gap-5 py-1 text-[15px] leading-[1.7] text-pretty sm:py-4">
  <header class="flex flex-col items-start gap-2.5">
    <button
      type="button"
      class="btn btn-ghost min-h-11 -ml-2.5 gap-1.5 rounded-xl px-2.5 text-sm font-medium text-base-content/80"
      onclick={goBack}
    >
      <Icon name="arrow-left" size={16} />
      <span>Kembali</span>
    </button>
    <h1 class="font-display text-2xl font-bold tracking-tight text-base-content sm:text-3xl">
      Kebijakan Privasi petepete
    </h1>
    <p class="text-sm leading-relaxed text-base-content/75">
      Berlaku mulai 15 Desember 2026 · Mengacu pada UU No. 27 Tahun 2022 tentang Pelindungan Data Pribadi.
    </p>

    <nav aria-label="Daftar isi kebijakan privasi" class="flex flex-wrap gap-1.5 pt-1">
      <a href="#priv-data" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">1. Data Disimpan</a>
      <a href="#priv-non-custodial" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">2. Non-Kustodian</a>
      <a href="#priv-public-links" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">3. Tautan Publik</a>
      <a href="#priv-deletion" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">4. Hak Hapus</a>
      <a href="#priv-security" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">5. Keamanan &amp; Kontak</a>
    </nav>
  </header>

  <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
    <section id="priv-data" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        1. Data Pribadi yang Kami Simpan
      </h2>
      <ul class="list-disc space-y-2 pl-5 text-base-content/90">
        <li>
          <strong>Akun Host:</strong> alamat email, pengenal unik akun Google (jika masuk lewat Google), serta nama tampilan Anda.
        </li>
        <li>
          <strong>Anggota dan Tamu Grup:</strong> nama tampilan serta nomor WhatsApp yang bersifat opsional dan hanya dapat dilihat oleh Host grup.
        </li>
        <li>
          <strong>Catatan Patungan dan Buku Kas:</strong> daftar sesi, rincian biaya, porsi tagihan, catatan pelunasan manual, dan saldo kas grup.
        </li>
      </ul>
    </section>

    <section id="priv-non-custodial" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        2. petepete Tidak Menampung Dana
      </h2>
      <p class="text-base-content/90">
        petepete adalah alat pencatatan patungan dan buku kas transparan. <strong>Saldo pada petepete bukan dana tersimpan, bukan uang elektronik, dan bukan rekening penampungan.</strong> Seluruh transfer atau pembayaran tunai dilakukan langsung antar peserta dan Host di luar sistem petepete.
      </p>
    </section>

    <section id="priv-public-links" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        3. Privasi Tautan Publik (Share Link, RSVP Link, dan Bill Link)
      </h2>
      <p class="text-base-content/90">
        Tautan publik yang dibagikan Host ke grup WhatsApp hanya menampilkan nama tampilan dan angka patungan. Kami <strong>tidak pernah menampilkan alamat email maupun nomor WhatsApp anggota lain</strong> pada tautan publik, dan setiap tautan dapat diatur ulang oleh Host kapan saja.
      </p>
    </section>

    <section id="priv-deletion" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        4. Hak Hapus Akun &amp; Anonimisasi Permanen
      </h2>
      <p class="text-base-content/90">
        Sesuai Pasal 8, 43, dan 44 UU PDP, Anda berhak mengunduh ringkasan data akun atau menghapus akun kapan saja melalui pengaturan akun. Saat akun dihapus, email, pengenal Google, dan nomor WhatsApp dihapus permanen tanpa pemetaan balik, seluruh sesi login dicabut, dan nama Anda pada riwayat buku kas grup diubah menjadi <strong>"Mantan anggota"</strong> agar angka buku kas tetap seimbang.
      </p>
      <p class="text-base-content/90">
        Salinan cadangan sistem otomatis harian akan terhapus secara bergulir mengikuti masa retensi maksimal 14 hingga 30 hari.
      </p>
      <div class="pt-1">
        <button
          type="button"
          class="btn btn-outline min-h-11 gap-2 rounded-xl px-4 text-sm font-semibold"
          onclick={() => onNavigate(isLoggedIn ? '/account' : '/login')}
        >
          <Icon name="user" size={15} />
          <span>{isLoggedIn ? 'Buka Pengaturan Akun & Privasi' : 'Masuk untuk Kelola Akun'}</span>
        </button>
      </div>
    </section>

    <section id="priv-security" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        5. Keamanan, Kontak &amp; Pemberitahuan Insiden
      </h2>
      <p class="text-base-content/90">
        Kami menerapkan isolasi izin akses per grup, cookie sesi terenkripsi yang aman dari akses skrip peramban, serta penyaringan data pribadi sensitif dari catatan kesalahan sistem. Jika terjadi kegagalan pelindungan data pribadi, kami berkomitmen menyampaikan pemberitahuan tertulis maksimal <strong>3 × 24 jam</strong> sesuai Pasal 46 UU PDP.
      </p>
      <p class="text-base-content/90">
        Untuk pertanyaan terkait privasi atau permintaan hak subjek data, hubungi kami melalui email resmi:
      </p>
      <div class="flex flex-wrap items-center gap-2 pt-1">
        <a
          href="mailto:petepete@zaycho.id"
          class="inline-flex min-h-11 items-center gap-2 rounded-xl border border-base-300 bg-base-200/70 px-4 text-sm font-semibold text-primary hover:bg-base-300/60"
        >
          <Icon name="mail" size={16} />
          <span>petepete@zaycho.id</span>
        </a>
        <button
          type="button"
          class="btn btn-ghost min-h-11 gap-1.5 rounded-xl px-4 text-sm font-semibold text-base-content"
          onclick={() => onNavigate('/terms')}
        >
          <span>Baca Syarat &amp; Ketentuan</span>
          <Icon name="arrow-right" size={15} />
        </button>
      </div>
    </section>
  </div>
</article>
