<script lang="ts">
  import Icon from '../components/Icon.svelte';

  interface Props {
    onNavigate: (path: string) => void;
  }
  let { onNavigate }: Props = $props();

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
      Syarat &amp; Ketentuan petepete
    </h1>
    <p class="text-sm leading-relaxed text-base-content/75">
      Berlaku mulai 15 Desember 2026 · Layanan pencatatan patungan dan kas grup petepete.zaycho.id.
    </p>

    <nav aria-label="Daftar isi syarat dan ketentuan" class="flex flex-wrap gap-1.5 pt-1">
      <a href="#terms-scope" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">1. Ruang Lingkup</a>
      <a href="#terms-non-financial" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">2. Bukan Lembaga Keuangan</a>
      <a href="#terms-responsibility" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">3. Tanggung Jawab</a>
      <a href="#terms-contact" class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300/80 px-3 text-xs font-medium text-base-content/85">4. Perubahan &amp; Kontak</a>
    </nav>
  </header>

  <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
    <section id="terms-scope" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        1. Ruang Lingkup Layanan
      </h2>
      <p class="text-base-content/90">
        petepete menyediakan perangkat lunak pencatatan patungan biaya, pembagian porsi, pelacakan cicilan manual, serta buku kas transparan untuk grup rutin maupun acara sekali jalan.
      </p>
    </section>

    <section id="terms-non-financial" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        2. Bukan Lembaga Keuangan
      </h2>
      <p class="text-base-content/90">
        petepete bukan bank, penyelenggara uang elektronik, maupun dompet digital. Angka saldo, kredit, atau keterangan <em>Perlu Diganti</em> merupakan catatan pembukuan antar anggota grup yang dikelola langsung oleh Host masing-masing.
      </p>
    </section>

    <section id="terms-responsibility" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        3. Tanggung Jawab Host &amp; Pengguna
      </h2>
      <ul class="list-disc space-y-2 pl-5 text-base-content/90">
        <li>
          Host bertanggung jawab atas ketepatan pos biaya, verifikasi pembayaran manual, serta penjagaan tautan grup yang dibagikan.
        </li>
        <li>
          Dilarang menggunakan layanan untuk aktivitas ilegal, pesan sampah, atau memasukkan data pribadi pihak lain tanpa persetujuan yang sah.
        </li>
      </ul>
    </section>

    <section id="terms-contact" class="scroll-mt-24 flex flex-col gap-3 p-5 sm:p-7">
      <h2 class="font-display text-lg font-bold leading-snug text-base-content">
        4. Perubahan &amp; Kontak
      </h2>
      <p class="text-base-content/90">
        Ketentuan ini dapat diperbarui seiring perkembangan fitur, termasuk integrasi metode pembayaran pada tahap berikutnya. Pertanyaan mengenai ketentuan layanan dapat dikirimkan ke alamat email resmi kami:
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
          onclick={() => onNavigate('/privacy')}
        >
          <span>Baca Kebijakan Privasi</span>
          <Icon name="arrow-right" size={15} />
        </button>
      </div>
    </section>
  </div>
</article>
