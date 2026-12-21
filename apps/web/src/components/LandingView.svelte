<script lang="ts">
  import { onMount } from 'svelte';
  import { formatRupiah } from '../lib/api';
  import Icon from './Icon.svelte';
  import Modal from './Modal.svelte';

  interface Props {
    onNavigate: (path: string) => void;
  }

  let { onNavigate }: Props = $props();

  // =========================================================================
  // 1. DEMO INTERAKTIF BARENG PIKO (3 Skenario + ?demo=minisoccer|futsal|vila)
  // =========================================================================
  type DemoKey = 'minisoccer' | 'futsal' | 'vila';
  type DemoCalcMode = 'flat' | 'equal';

  let demoKey = $state<DemoKey>('minisoccer');
  let demoCalcMode = $state<DemoCalcMode>('flat');
  let demoPlayers = $state(14);
  let demoShowWa = $state(false);
  let demoInteracted = $state(false);

  // Bukti Nyata switcher (Tabel Kas Google Sheet vs Tampilan Link WA Peserta)
  let proofTab = $state<'sheet' | 'bill'>('sheet');
  let demoCopiedRek = $state(false);

  // Pemutar Video v2 (lazy-load on click)
  let landingPlayExplainer = $state(false);
  let landingPlayPromo = $state(false);
  let activeVideoModal = $state<'promo' | 'explainer' | null>(null);
  let videoModalError = $state(false);

  function selectDemoPreset(next: DemoKey, markInteracted = true) {
    demoKey = next;
    demoShowWa = false;
    if (markInteracted) demoInteracted = true;
    if (next === 'minisoccer') {
      demoCalcMode = 'flat';
      demoPlayers = 14;
    } else if (next === 'futsal') {
      demoCalcMode = 'equal';
      demoPlayers = 10;
    } else {
      demoCalcMode = 'equal';
      demoPlayers = 12;
    }
  }

  const demoScenario = $derived.by(() => {
    const presets: Record<
      DemoKey,
      {
        title: string;
        subtitle: string;
        totalCost: number;
        payer: string;
        flatFee: number;
        rounding: number;
        members: string[];
      }
    > = {
      minisoccer: {
        title: 'Mini Soccer Sabtu Pagi',
        subtitle: 'Lapangan + Air Mineral Rp 650.000 · Penalang: Raka',
        totalCost: 650_000,
        payer: 'Raka',
        flatFee: 50_000,
        rounding: 1_000,
        members: ['Raka (Penalang)', 'Andi', 'Budi', 'Citra'],
      },
      futsal: {
        title: 'Futsal Kamis Malam',
        subtitle: 'Lapangan Rp 400.000 + Wasit Rp 100.000 · Penalang: Dimas',
        totalCost: 500_000,
        payer: 'Dimas',
        flatFee: 55_000,
        rounding: 1_000,
        members: ['Dimas (Penalang)', 'Fajar', 'Hendra', 'Nadia'],
      },
      vila: {
        title: 'Outing Vila Puncak',
        subtitle: 'Vila Rp 3.000.000 + Konsumsi Rp 1.200.000 · Penalang: Budi',
        totalCost: 4_200_000,
        payer: 'Budi',
        flatFee: 360_000,
        rounding: 1_000,
        members: ['Budi (Penalang)', 'Nadia', 'Tania', 'Rizal'],
      },
    };

    const cfg = presets[demoKey];
    const perPerson =
      demoCalcMode === 'flat'
        ? cfg.flatFee
        : Math.ceil(cfg.totalCost / demoPlayers / cfg.rounding) * cfg.rounding;
    const collected = perPerson * demoPlayers;
    const kasDelta = collected - cfg.totalCost;
    const reimbursePayer = Math.max(0, cfg.totalCost - perPerson);
    const partialPaid = Math.max(1_000, Math.floor((perPerson * 0.5) / 1_000) * 1_000);
    const partialDue = Math.max(1_000, perPerson - partialPaid);

    const rows = [
      {
        name: cfg.members[0],
        status: 'credit' as const,
        amount: reimbursePayer,
        note: `Talangi ${formatRupiah(cfg.totalCost)} · Porsi ${formatRupiah(perPerson)}`,
      },
      {
        name: cfg.members[1],
        status: 'paid' as const,
        amount: 0,
        note: 'Lunas via Transfer',
      },
      {
        name: cfg.members[2],
        status: 'partial' as const,
        amount: partialDue,
        note: `Cicilan ${formatRupiah(partialPaid)}`,
      },
      {
        name: cfg.members[3],
        status: 'unpaid' as const,
        amount: perPerson,
        note: 'Menunggu transfer',
      },
    ].slice(0, Math.min(demoPlayers, 4));

    const waPreview = [
      `*Tagihan ${cfg.title}*`,
      `Total biaya: ${formatRupiah(cfg.totalCost)} (${demoPlayers} peserta)`,
      `Patungan per orang: *${formatRupiah(perPerson)}* (${demoCalcMode === 'flat' ? 'Tarif Tetap' : 'Bagi Rata'})`,
      kasDelta >= 0
        ? `Selisih masuk Kas Grup: +${formatRupiah(kasDelta)}`
        : `Tutup selisih dari Kas Grup: ${formatRupiah(kasDelta)}`,
      '',
      'Cek rincian & rekening tujuan tanpa login:',
      'https://petepete.zaycho.id/share/contoh',
    ].join('\n');

    return {
      ...cfg,
      perPerson,
      collected,
      kasDelta,
      reimbursePayer,
      rows,
      extraCount: Math.max(0, demoPlayers - 4),
      waPreview,
    };
  });

  const demoPikoImg = $derived(
    demoShowWa
      ? '/brand/sukses.webp'
      : demoInteracted
        ? '/brand/hitung.webp'
        : '/brand/piko.webp',
  );

  const demoPikoSpeech = $derived.by(() => {
    if (demoShowWa) {
      return 'Beres! Tinggal kirim pesan WhatsApp ini ke grup. Teman langsung lihat tagihannya tanpa bikin akun.';
    }
    if (demoInteracted) {
      return `${demoPlayers} peserta (${demoCalcMode === 'flat' ? 'Tarif Tetap' : 'Bagi Rata'}): tiap orang ${formatRupiah(demoScenario.perPerson)}, ${demoScenario.payer} tinggal terima ganti ${formatRupiah(demoScenario.reimbursePayer)}.`;
    }
    return 'Hai, aku Piko! Ubah jumlah pemain atau pilih acara di bawah buat lihat hitungan otomatisnya.';
  });

  const WORKFLOW_STEPS = [
    {
      num: '1',
      title: 'Kirim link absen ke WA',
      desc: 'Teman cukup pilih nama lalu klik Ikut tanpa login. Ada tamu mendadak batal? Hapus sekali klik sebelum tagihan terbit.',
    },
    {
      num: '2',
      title: 'Catat biaya & penalang',
      desc: 'Mau bagi rata, bobot porsi 2x, pos biaya subset, atau tarif tetap Rp 50.000/orang? Porsi penalang otomatis terpotong dari talangannya.',
    },
    {
      num: '3',
      title: 'Share tagihan & geser lunas',
      desc: 'Peserta buka link tanpa login untuk melihat rincian & menyalin rekening tujuan. Host tinggal geser kanan untuk tandai lunas atau catat cicilan.',
    },
    {
      num: '4',
      title: 'Buku Kas 3-Akun selalu cocok',
      desc: 'Saldo Kas Grup, Dana di Bendahara, dan hak Perlu Diganti tercatat otomatis. Punya catatan lama di Google Sheet? Tinggal tempel ke Tabel Kas.',
    },
  ] as const;

  const SAMPLE_SHEET_ROWS = [
    { no: '1', tgl: '01-01-2026', desc: 'Saldo awal dari Google Sheet', debit: '431.822', credit: '', saldo: '431.822' },
    { no: '2', tgl: '19-12-2026', desc: 'Patungan Mini Soccer (14 x 50rb)', debit: '700.000', credit: '', saldo: '1.131.822' },
    { no: '3', tgl: '19-12-2026', desc: 'Bayar Lapangan + Air Mineral', debit: '', credit: '650.000', saldo: '481.822' },
    { no: '4', tgl: '20-12-2026', desc: 'Beli rompi tim cadangan', debit: '', credit: '80.000', saldo: '401.822' },
  ] as const;

  function triggerDemoCopy() {
    demoCopiedRek = true;
    setTimeout(() => {
      demoCopiedRek = false;
    }, 1800);
  }

  onMount(() => {
    if (typeof window !== 'undefined') {
      const demoParam = new URLSearchParams(window.location.search).get('demo')?.toLowerCase();
      if (demoParam === 'minisoccer' || demoParam === 'futsal' || demoParam === 'vila') {
        selectDemoPreset(demoParam, false);
      }
    }
  });
</script>

<!-- =========================================================================
     BAND 1: FIRST VIEWPORT THESIS + INTERACTIVE PIKO SETTLEMENT WORKBENCH
     ========================================================================= -->
<section class="pt-land-hero-band w-full">
  <div class="mx-auto max-w-6xl px-4 py-8 sm:px-6 sm:py-12 lg:py-14">
    <div class="grid grid-cols-1 items-start gap-8 lg:grid-cols-12 lg:gap-10">
      <!-- Thesis Copy & Primary Action -->
      <div class="flex flex-col gap-5 lg:col-span-5 lg:pt-3">
        <h1 class="font-display text-[2.35rem] font-extrabold leading-[1.05] tracking-[-0.03em] text-base-content sm:text-5xl lg:text-[3.35rem]">
          Patungan bareng, urusan uang nggak perlu ribet.
        </h1>

        <p class="max-w-[46ch] text-base leading-relaxed text-base-content/80 sm:text-[1.0625rem]">
          Catat siapa yang nalangin lapangan, vila, atau konsumsi, lalu kirim satu link ke grup WhatsApp. Teman langsung cek rincian dan rekening tujuan tanpa perlu login, sementara saldo kas grup tetap cocok sampai rupiah terakhir.
        </p>

        <div class="flex flex-wrap items-center gap-3 pt-1">
          <button
            type="button"
            class="btn btn-primary min-h-12 rounded-xl px-6 text-sm font-bold gap-2"
            onclick={() => onNavigate('/login')}
          >
            <span>Mulai Kelola Patungan</span>
            <Icon name="arrow-right" size={16} />
          </button>
          <button
            type="button"
            class="btn btn-secondary btn-outline min-h-12 rounded-xl px-5 text-sm font-semibold gap-2"
            onclick={() => {
              videoModalError = false;
              activeVideoModal = 'promo';
            }}
          >
            <Icon name="eye" size={16} />
            <span>Tonton Video Promo</span>
          </button>
        </div>

        <!-- Fakta ringkas sejajar tanpa badge clutter -->
        <dl class="mt-2 grid grid-cols-3 gap-4 border-t border-base-300/80 pt-5">
          <div>
            <dt class="text-[11px] font-semibold text-base-content/65">Untuk peserta</dt>
            <dd class="font-display mt-0.5 text-sm font-bold text-base-content sm:text-base">Tanpa login</dd>
          </div>
          <div>
            <dt class="text-[11px] font-semibold text-base-content/65">Biaya admin</dt>
            <dd class="font-display mt-0.5 text-sm font-bold text-base-content sm:text-base">Rp 0 langsung</dd>
          </div>
          <div>
            <dt class="text-[11px] font-semibold text-base-content/65">Buku kas</dt>
            <dd class="font-display mt-0.5 text-sm font-bold text-base-content sm:text-base">3-Akun otomatis</dd>
          </div>
        </dl>
      </div>

      <!-- Interactive Settlement Workbench Bareng Piko (Single Elevation, Zero Nested Cards) -->
      <div id="demo-specimen" class="lg:col-span-7">
        <div class="pt-land-workbench">
          <!-- Flush Top Piko Band -->
          <div
            class="flex items-center gap-3.5 border-b border-base-300/80 px-4 py-3.5 sm:px-5"
            style="background-color: var(--pt-piko-bg);"
          >
            <img
              src={demoPikoImg}
              alt="Maskot Piko"
              width="60"
              height="60"
              class="h-14 w-14 shrink-0 object-contain sm:h-15 sm:w-15"
              decoding="async"
            />
            <p class="text-xs font-medium leading-relaxed sm:text-[13px]" style="color: var(--pt-piko-ink);">
              {demoPikoSpeech}
            </p>
          </div>

          <!-- Scenario Header + 3 Presets -->
          <div class="flex flex-col gap-2.5 px-4 py-3.5 sm:px-5">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <p class="font-display text-base font-bold text-base-content truncate">{demoScenario.title}</p>
              <div role="group" aria-label="Pilih skenario simulasi" class="pt-segmented w-full sm:w-auto">
                <button
                  type="button"
                  aria-pressed={demoKey === 'minisoccer'}
                  class="pt-seg-btn flex-1 sm:flex-initial text-xs"
                  onclick={() => selectDemoPreset('minisoccer')}
                >
                  Mini Soccer
                </button>
                <button
                  type="button"
                  aria-pressed={demoKey === 'futsal'}
                  class="pt-seg-btn flex-1 sm:flex-initial text-xs"
                  onclick={() => selectDemoPreset('futsal')}
                >
                  Futsal Rutin
                </button>
                <button
                  type="button"
                  aria-pressed={demoKey === 'vila'}
                  class="pt-seg-btn flex-1 sm:flex-initial text-xs"
                  onclick={() => selectDemoPreset('vila')}
                >
                  Acara Vila
                </button>
              </div>
            </div>
            <p class="text-xs text-base-content/70">{demoScenario.subtitle}</p>
          </div>

          <!-- Interactive Controls Strip -->
          <div class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300/70 bg-base-200/50 px-4 py-2.5 sm:px-5">
            <div class="flex items-center gap-2">
              <span class="text-xs font-medium text-base-content/85">
                Peserta: <strong class="num text-sm text-base-content">{demoPlayers} orang</strong>
              </span>
              <button
                type="button"
                class="btn btn-outline h-11 min-h-11 w-11 min-w-11 rounded-xl p-0"
                aria-label="Kurangi peserta"
                disabled={demoPlayers <= 4}
                onclick={() => {
                  demoInteracted = true;
                  demoPlayers = Math.max(4, demoPlayers - 1);
                }}
              >
                <Icon name="minus" size={14} />
              </button>
              <button
                type="button"
                class="btn btn-outline h-11 min-h-11 w-11 min-w-11 rounded-xl p-0"
                aria-label="Tambah peserta"
                disabled={demoPlayers >= 24}
                onclick={() => {
                  demoInteracted = true;
                  demoPlayers = Math.min(24, demoPlayers + 1);
                }}
              >
                <Icon name="plus" size={14} />
              </button>
            </div>

            <div role="group" aria-label="Mode pembagian" class="pt-segmented">
              <button
                type="button"
                aria-pressed={demoCalcMode === 'flat'}
                class="pt-seg-btn text-xs"
                onclick={() => {
                  demoInteracted = true;
                  demoCalcMode = 'flat';
                }}
              >
                Tarif Tetap
              </button>
              <button
                type="button"
                aria-pressed={demoCalcMode === 'equal'}
                class="pt-seg-btn text-xs"
                onclick={() => {
                  demoInteracted = true;
                  demoCalcMode = 'equal';
                }}
              >
                Bagi Rata
              </button>
            </div>
          </div>

          <!-- 3-Column Live Settlement Strip -->
          <div class="pt-specimen-strip" aria-label="Hasil perhitungan simulasi" aria-live="polite">
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Per Orang</span>
              <strong class="num text-sm font-bold text-primary sm:text-base">
                {formatRupiah(demoScenario.perPerson)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Ganti ke {demoScenario.payer}</span>
              <strong class="num text-sm font-bold text-secondary sm:text-base">
                {formatRupiah(demoScenario.reimbursePayer)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Selisih Kas Grup</span>
              <strong class="num text-sm font-bold {demoScenario.kasDelta < 0 ? 'text-error' : 'text-success'} sm:text-base">
                {demoScenario.kasDelta > 0 ? '+' : ''}{formatRupiah(demoScenario.kasDelta)}
              </strong>
            </div>
          </div>

          <!-- Participant Ledger Rows OR Live WhatsApp Preview -->
          {#if demoShowWa}
            <div class="bg-base-200/45 px-4 py-4 sm:px-5">
              <div class="flex items-center justify-between gap-2 pb-2 border-b border-base-300/70">
                <span class="inline-flex items-center gap-1.5 text-xs font-bold text-success">
                  <Icon name="message" size={14} />
                  <span>Pratinjau Pesan WhatsApp (Contoh)</span>
                </span>
                <button
                  type="button"
                  class="btn btn-ghost btn-xs rounded-lg text-xs"
                  onclick={() => (demoShowWa = false)}
                >
                  Lihat Daftar Peserta
                </button>
              </div>
              <pre class="mt-2.5 whitespace-pre-wrap font-sans text-xs leading-relaxed text-base-content/90">{demoScenario.waPreview}</pre>
            </div>
          {:else}
            <div class="divide-y divide-base-300/70">
              {#each demoScenario.rows as row}
                <div class="flex items-center justify-between gap-2 px-4 py-3 text-xs sm:px-5">
                  <div class="min-w-0">
                    <p class="truncate font-semibold text-base-content">{row.name}</p>
                    <p class="truncate text-[11px] text-base-content/70">{row.note}</p>
                  </div>
                  <div class="flex shrink-0 items-center gap-2">
                    {#if row.status === 'credit'}
                      <span class="badge badge-success badge-soft badge-xs whitespace-nowrap gap-1">
                        <Icon name="wallet" size={11} />
                        Perlu Diganti
                      </span>
                      <span class="num text-right font-bold text-success sm:min-w-[6.25rem]">
                        +{formatRupiah(row.amount)}
                      </span>
                    {:else if row.status === 'paid'}
                      <span class="badge badge-success badge-soft badge-xs whitespace-nowrap gap-1">
                        <Icon name="check" size={11} />
                        Lunas
                      </span>
                      <span class="num text-right font-bold text-base-content sm:min-w-[6.25rem]">Rp 0</span>
                    {:else if row.status === 'partial'}
                      <span class="badge badge-info badge-soft badge-xs whitespace-nowrap gap-1">
                        <Icon name="clock" size={11} />
                        Cicilan
                      </span>
                      <span class="num text-right font-bold text-base-content sm:min-w-[6.25rem]">
                        {formatRupiah(row.amount)}
                      </span>
                    {:else}
                      <span class="badge badge-warning badge-soft badge-xs whitespace-nowrap gap-1">
                        <Icon name="circle-dot" size={11} />
                        Menunggu
                      </span>
                      <span class="num text-right font-bold text-base-content sm:min-w-[6.25rem]">
                        {formatRupiah(row.amount)}
                      </span>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
          {/if}

          <!-- Workbench Footer -->
          <div class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300/70 bg-base-200/40 px-4 py-3 sm:px-5">
            <p class="text-xs text-base-content/70">
              Simulasi interaktif{#if demoScenario.extraCount > 0} · +{demoScenario.extraCount} peserta lain tercatat{/if}.
            </p>
            <button
              type="button"
              class="btn btn-secondary btn-sm min-h-11 rounded-full px-4 text-xs font-bold gap-1.5"
              onclick={() => (demoShowWa = !demoShowWa)}
            >
              <Icon name="message" size={14} />
              <span>{demoShowWa ? 'Kembali ke Rincian' : 'Lihat Contoh Pesan WA'}</span>
            </button>
          </div>
        </div>
      </div>
    </div>
  </div>
</section>

<!-- =========================================================================
     BAND 2: DEEP TEAL FULL-BLEED WORKFLOW BAND (4 LANGKAH KRONOLOGIS)
     ========================================================================= -->
<section class="pt-land-teal-band w-full">
  <div class="mx-auto max-w-6xl px-4 py-12 sm:px-6 sm:py-16">
    <div class="grid grid-cols-1 gap-4 lg:grid-cols-12 lg:items-end">
      <h2 class="font-display text-2xl font-extrabold leading-tight tracking-[-0.025em] sm:text-3xl lg:col-span-7 lg:text-4xl">
        Dari selesai main sampai kas grup rapi, cukup empat langkah singkat.
      </h2>
      <p class="pt-land-teal-muted max-w-[44ch] text-sm leading-relaxed lg:col-span-5 lg:justify-self-end">
        Dirancang untuk kapten mini soccer, futsal, badminton, dan bendahara acara yang sering membereskan patungan langsung dari HP seusai acara.
      </p>
    </div>

    <ol class="mt-9 grid grid-cols-1 divide-y pt-land-teal-line border-t border-b sm:grid-cols-2 sm:divide-y-0 lg:grid-cols-4 lg:divide-x">
      {#each WORKFLOW_STEPS as step (step.num)}
        <li class="flex flex-col gap-3 py-6 sm:px-5 sm:first:pl-0 lg:py-7 lg:last:pr-0">
          <div class="flex items-center gap-3">
            <span class="pt-gold-badge num inline-flex h-8 w-8 shrink-0 items-center justify-center rounded-full text-xs font-extrabold">
              {step.num}
            </span>
            <h3 class="font-display text-base font-bold leading-snug text-white">
              {step.title}
            </h3>
          </div>
          <p class="pt-land-teal-muted text-sm leading-relaxed">
            {step.desc}
          </p>
        </li>
      {/each}
    </ol>
  </div>
</section>

<!-- =========================================================================
     BAND 3: REAL PRODUCT PROOF (TABEL KAS GOOGLE SHEET & LINK WA TANPA LOGIN)
     ========================================================================= -->
<section class="w-full bg-base-200">
  <div class="mx-auto max-w-6xl px-4 py-12 sm:px-6 sm:py-16">
    <div class="grid grid-cols-1 items-start gap-8 lg:grid-cols-12 lg:gap-10">
      <div class="flex flex-col gap-4 lg:col-span-5">
        <h2 class="font-display text-2xl font-extrabold leading-tight text-base-content sm:text-3xl">
          Bukan cuma bagi tagihan, tapi buku kas grup ikut terjaga.
        </h2>
        <p class="max-w-[46ch] text-sm leading-relaxed text-base-content/80 sm:text-[15px]">
          Setiap pembayaran, penggantian talangan, hingga revisi tagihan tercatat otomatis di Buku Kas 3-Akun. Ada biaya susulan setelah teman telanjur lunas? Revisi langsung menghitung selisih atau kreditnya tanpa bongkar manual.
        </p>

        <ul class="mt-1 flex flex-col gap-2.5 text-sm text-base-content/85">
          <li class="flex items-start gap-2.5">
            <Icon name="check-circle" size={17} class="mt-0.5 shrink-0 text-success" />
            <span>Impor riwayat kas lama dari Google Sheet langsung dalam format tabel Debit, Kredit, dan Saldo.</span>
          </li>
          <li class="flex items-start gap-2.5">
            <Icon name="check-circle" size={17} class="mt-0.5 shrink-0 text-success" />
            <span>Tautan tagihan publik bebas PII: tidak pernah membocorkan nomor WhatsApp atau email anggota lain.</span>
          </li>
          <li class="flex items-start gap-2.5">
            <Icon name="check-circle" size={17} class="mt-0.5 shrink-0 text-success" />
            <span>Pengingat H+1 otomatis menampilkan siapa saja yang belum lunas beserta tombol kirim WA personal.</span>
          </li>
        </ul>

        <div class="pt-2">
          <div role="tablist" aria-label="Pilih contoh tampilan fitur" class="pt-segmented grid w-full grid-cols-2 sm:inline-flex sm:w-auto">
            <button
              type="button"
              role="tab"
              aria-selected={proofTab === 'sheet'}
              class="pt-seg-btn text-xs"
              onclick={() => (proofTab = 'sheet')}
            >
              Tabel Kas (Sheet)
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={proofTab === 'bill'}
              class="pt-seg-btn text-xs"
              onclick={() => (proofTab = 'bill')}
            >
              Link WA Peserta
            </button>
          </div>
        </div>
      </div>

      <!-- Proof Interactive Specimen -->
      <div class="lg:col-span-7">
        {#if proofTab === 'sheet'}
          <div class="pt-land-workbench">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-base-300/80 px-4 py-3.5 sm:px-5">
              <div>
                <p class="font-display text-sm font-bold text-base-content">Laporan Tabel Kas · Mini Soccer Sabtu</p>
                <p class="text-[11px] text-base-content/65">Contoh data ilustratif · Format seragam Google Sheet</p>
              </div>
              <span class="badge badge-success badge-soft badge-sm num font-bold">Saldo Rp 401.822</span>
            </div>

            <div class="overflow-x-auto">
              <table class="table table-xs sm:table-sm w-full num text-xs">
                <thead>
                  <tr class="bg-base-200/70 text-[11px] uppercase tracking-wide text-base-content/70">
                    <th class="hidden sm:table-cell">No</th>
                    <th class="hidden sm:table-cell">Tgl</th>
                    <th>Keterangan</th>
                    <th class="text-right">Debit</th>
                    <th class="text-right">Kredit</th>
                    <th class="text-right">Saldo</th>
                  </tr>
                </thead>
                <tbody class="divide-y divide-base-300/60">
                  {#each SAMPLE_SHEET_ROWS as r (r.no)}
                    <tr>
                      <td class="hidden sm:table-cell text-base-content/65">{r.no}</td>
                      <td class="hidden sm:table-cell whitespace-nowrap text-base-content/80">{r.tgl}</td>
                      <td class="font-medium text-base-content">
                        <span>{r.desc}</span>
                        <span class="block text-[10px] font-normal text-base-content/65 sm:hidden">{r.tgl}</span>
                      </td>
                      <td class="whitespace-nowrap text-right font-semibold text-success">{r.debit || '-'}</td>
                      <td class="whitespace-nowrap text-right font-semibold text-primary">{r.credit || '-'}</td>
                      <td class="whitespace-nowrap text-right font-bold text-base-content">{r.saldo}</td>
                    </tr>
                  {/each}
                </tbody>
              </table>
            </div>

            <div class="grid grid-cols-3 divide-x divide-base-300/70 border-t border-base-300/80 bg-base-200/45 text-xs">
              <div class="px-3.5 py-3 sm:px-4">
                <span class="block text-[11px] text-base-content/65">Kas Grup</span>
                <strong class="num font-bold text-success">Rp 401.822</strong>
              </div>
              <div class="px-3.5 py-3 sm:px-4">
                <span class="block text-[11px] text-base-content/65">Dana Bendahara</span>
                <strong class="num font-bold text-base-content">Rp 1.001.822</strong>
              </div>
              <div class="px-3.5 py-3 sm:px-4">
                <span class="block text-[11px] text-base-content/65">Perlu Diganti</span>
                <strong class="num font-bold text-primary">Rp 600.000</strong>
              </div>
            </div>
          </div>
        {:else}
          <div class="pt-land-workbench">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-base-300/80 px-4 py-3.5 sm:px-5">
              <div>
                <p class="text-xs font-semibold text-primary">Mini Soccer Sabtu Pagi</p>
                <p class="font-display text-base font-bold text-base-content">Tagihan atas nama Citra</p>
              </div>
              <span class="badge badge-warning badge-soft badge-sm gap-1 font-semibold">
                <Icon name="circle-dot" size={11} />
                Menunggu
              </span>
            </div>

            <div class="grid grid-cols-1 divide-y divide-base-300/70 sm:grid-cols-2 sm:divide-x sm:divide-y-0">
              <div class="flex flex-col justify-center gap-2 p-4 sm:p-5">
                <span class="text-xs text-base-content/70">Sisa yang Perlu Ditransfer</span>
                <strong class="font-display num text-3xl font-extrabold text-primary">Rp 50.000</strong>
                <p class="text-xs text-base-content/70">
                  Tarif tetap 1x porsi · Total biaya sesi Rp 650.000 (14 pemain).
                </p>
              </div>

              <div class="flex flex-col justify-between gap-3 bg-base-200/45 p-4 sm:p-5">
                <div>
                  <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/65">Rekening Tujuan</span>
                  <p class="mt-0.5 text-sm font-bold text-base-content">BCA · Raka Pratama</p>
                  <p class="font-mono text-sm font-semibold text-secondary">8410 2938 11</p>
                </div>
                <button
                  type="button"
                  class="btn btn-outline btn-sm min-h-11 w-full rounded-xl text-xs font-semibold gap-1.5"
                  onclick={triggerDemoCopy}
                >
                  <Icon name={demoCopiedRek ? 'check' : 'copy'} size={14} />
                  <span>{demoCopiedRek ? 'Nomor Rekening Disalin (Contoh)' : 'Salin Nomor Rekening'}</span>
                </button>
              </div>
            </div>

            <div class="flex items-center justify-between gap-2 border-t border-base-300/70 bg-base-200/40 px-4 py-2.5 text-[11px] text-base-content/70 sm:px-5">
              <span>Contoh tampilan link publik /bill · Tanpa login &amp; bebas PII anggota lain.</span>
              <Icon name="eye" size={14} class="shrink-0 text-secondary" />
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
</section>

<!-- =========================================================================
     BAND 4: VIDEO PETEPETE v2 SHOWCASE (WARM SAND BAND)
     ========================================================================= -->
<section class="pt-land-sand-band w-full">
  <div class="mx-auto max-w-6xl px-4 py-12 sm:px-6 sm:py-16">
    <div class="flex flex-wrap items-end justify-between gap-3">
      <div>
        <h2 class="font-display text-2xl font-extrabold text-base-content sm:text-3xl">
          Tonton alur lengkapnya dalam 1 menit
        </h2>
        <p class="mt-1 text-sm text-base-content/75">
          Video dimuat langsung hanya saat kamu klik putar agar halaman tetap ringan di HP.
        </p>
      </div>
    </div>

    <div class="mt-7 grid grid-cols-1 items-start gap-5 lg:grid-cols-12">
      <!-- Video Tutorial Mini Soccer v2 (16:9, 9 cols -> ~464px tall on desktop) -->
      <div class="pt-land-workbench flex flex-col lg:col-span-9">
        <div class="relative aspect-video w-full overflow-hidden bg-base-200">
          {#if landingPlayExplainer}
            <!-- svelte-ignore a11y_media_has_caption -->
            <video
              src="/media/explainer-minisoccer-v2.mp4?v=2"
              poster="/media/explainer-minisoccer-v2-poster.webp"
              controls
              autoplay
              playsinline
              preload="metadata"
              class="h-full w-full bg-black object-contain"
            ></video>
          {:else}
            <button
              type="button"
              class="group relative block h-full w-full text-left"
              aria-label="Putar Video Tutorial Mini Soccer v2"
              onclick={() => (landingPlayExplainer = true)}
            >
              <img
                src="/media/explainer-minisoccer-v2-poster.webp"
                alt="Pratinjau Video Tutorial Mini Soccer petepete v2"
                width="960"
                height="540"
                decoding="async"
                class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
              />
              <span class="absolute inset-0 flex items-center justify-center bg-black/18 transition-colors group-hover:bg-black/28">
                <span class="flex h-16 w-16 items-center justify-center rounded-full bg-primary text-primary-content shadow-lg transition-transform group-hover:scale-105">
                  <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
                  </svg>
                </span>
              </span>
            </button>
          {/if}
        </div>
        <div class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300/70 px-4 py-4 sm:px-5">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <h3 class="font-display text-base font-bold text-base-content">
                Tutorial Mini Soccer: RSVP sampai Buku Kas &amp; Google Sheet
              </h3>
              <span class="badge badge-secondary badge-soft badge-xs font-semibold">1 Menit</span>
            </div>
            <p class="mt-1 text-xs text-base-content/70">
              14 pemain absen tanpa login, hapus 2 tamu batal, tarif tetap Rp 50rb, geser lunas, dan Buku Kas 3-Akun.
            </p>
          </div>
          {#if !landingPlayExplainer}
            <button
              type="button"
              class="btn btn-primary btn-sm min-h-11 rounded-full px-5 text-xs font-bold shrink-0"
              onclick={() => (landingPlayExplainer = true)}
            >
              Putar Video
            </button>
          {/if}
        </div>
      </div>

      <!-- Video Promo Bareng Piko v2 (true 9:16, 3 cols -> ~464px tall on desktop, zero pillarbox!) -->
      <div class="pt-land-workbench flex flex-col lg:col-span-3">
        <div class="w-full bg-base-200">
          <div class="relative mx-auto aspect-[9/16] max-w-[270px] overflow-hidden lg:max-w-none">
            {#if landingPlayPromo}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video
                src="/media/promo-piko-v2.mp4?v=2"
                poster="/media/promo-piko-v2-poster.webp"
                controls
                autoplay
                playsinline
                preload="metadata"
                class="h-full w-full bg-black object-contain"
              ></video>
            {:else}
              <button
                type="button"
                class="group relative block h-full w-full text-left"
                aria-label="Putar Video Promo petepete v2"
                onclick={() => (landingPlayPromo = true)}
              >
                <img
                  src="/media/promo-piko-v2-poster.webp"
                  alt="Pratinjau Video Promo petepete v2 bareng Piko"
                  width="540"
                  height="960"
                  decoding="async"
                  class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                />
                <span class="absolute inset-0 flex items-center justify-center bg-black/14 transition-colors group-hover:bg-black/24">
                  <span class="flex h-14 w-14 items-center justify-center rounded-full bg-secondary text-secondary-content shadow-lg transition-transform group-hover:scale-105">
                    <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                      <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
                    </svg>
                  </span>
                </span>
              </button>
            {/if}
          </div>
        </div>
        <div class="flex items-center justify-between gap-2.5 border-t border-base-300/70 px-4 py-4">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-1.5">
              <h3 class="font-display text-sm font-bold text-base-content">Kenalan bareng Piko</h3>
              <span class="badge badge-primary badge-soft badge-xs font-semibold">33 Detik</span>
            </div>
            <p class="mt-0.5 text-xs text-base-content/70">Format 9:16 siap share.</p>
          </div>
          {#if !landingPlayPromo}
            <button
              type="button"
              class="btn btn-secondary btn-sm min-h-11 rounded-full px-4 text-xs font-bold shrink-0"
              onclick={() => (landingPlayPromo = true)}
            >
              Putar
            </button>
          {/if}
        </div>
      </div>
    </div>
  </div>
</section>

<!-- =========================================================================
     BAND 5: ANCHORED CLOSING CTA BAND (WARM HERO PEACH GRADIENT)
     ========================================================================= -->
<section class="pt-land-close-band w-full">
  <div class="mx-auto flex max-w-6xl flex-col items-start justify-between gap-6 px-4 py-12 sm:px-6 sm:py-14 md:flex-row md:items-center">
    <div class="flex items-center gap-5">
      <img
        src="/brand/sukses.webp"
        alt="Piko siap membantu"
        width="96"
        height="96"
        class="pt-piko-float h-20 w-20 shrink-0 object-contain sm:h-24 sm:w-24"
        decoding="async"
      />
      <div class="max-w-xl">
        <h2 class="font-display text-2xl font-extrabold leading-tight text-base-content sm:text-3xl">
          Malam ini main bareng? Biar urusan patungan beres sebelum pulang.
        </h2>
        <p class="mt-1.5 text-sm leading-relaxed text-base-content/80">
          Gratis untuk 1 grup aktif · Masuk cepat lewat Google atau Kode Email · Peserta tinggal klik tautan WA.
        </p>
      </div>
    </div>

    <button
      type="button"
      class="btn btn-primary min-h-12 w-full shrink-0 rounded-xl px-7 text-sm font-bold gap-2 md:w-auto"
      onclick={() => onNavigate('/login')}
    >
      <span>Mulai Kelola Patungan Gratis</span>
      <Icon name="arrow-right" size={16} />
    </button>
  </div>
</section>

<!-- Modal Lazy-Load Video v2 (Hero CTA) -->
<Modal open={Boolean(activeVideoModal)} label="Video petepete v2" onClose={() => (activeVideoModal = null)}>
  <div class="flex flex-col gap-3">
    <div class="flex items-center justify-between gap-2">
      <h2 class="font-display text-base font-bold text-base-content">
        {activeVideoModal === 'explainer'
          ? 'Tutorial Mini Soccer petepete v2 (1 Menit)'
          : 'Kenalan dengan petepete v2 (33 Detik)'}
      </h2>
    </div>
    {#if activeVideoModal}
      <div class="overflow-hidden rounded-2xl border border-base-300 bg-black">
        <!-- svelte-ignore a11y_media_has_caption -->
        <video
          src={activeVideoModal === 'explainer'
            ? '/media/explainer-minisoccer-v2.mp4?v=2'
            : '/media/promo-piko-v2.mp4?v=2'}
          poster={activeVideoModal === 'explainer'
            ? '/media/explainer-minisoccer-v2-poster.webp'
            : '/media/promo-piko-v2-poster.webp'}
          controls
          autoplay
          playsinline
          preload="metadata"
          class="max-h-[440px] w-full object-contain"
          onerror={() => (videoModalError = true)}
        ></video>
      </div>
    {/if}
    {#if videoModalError}
      <p class="text-xs text-warning">
        Video sedang dimuat atau koneksi sedang lambat. Kamu juga bisa langsung coba Simulasi Bareng Piko di halaman utama.
      </p>
    {/if}
    <div class="modal-action mt-1">
      <button
        type="button"
        class="btn btn-ghost min-h-11 rounded-xl"
        onclick={() => (activeVideoModal = null)}
      >
        Tutup
      </button>
      <button
        type="button"
        class="btn btn-primary min-h-11 rounded-xl px-5 font-semibold"
        onclick={() => {
          activeVideoModal = null;
          onNavigate('/login');
        }}
      >
        Mulai Gratis Sekarang
      </button>
    </div>
  </div>
</Modal>
