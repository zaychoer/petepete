<script lang="ts">
  import {
    apiRequest,
    ApiClientError,
    formatRupiah,
    type CreateGroupResponse,
    type GroupSummary,
    type MeProfile,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';

  interface Props {
    me: MeProfile | null;
    groups: GroupSummary[];
    onRefresh: () => Promise<void>;
    onNavigate: (path: string) => void;
  }
  let { me, groups, onRefresh, onNavigate }: Props = $props();

  const RECURRING_TEMPLATES = [
    { id: 'futsal', label: 'Futsal' },
    { id: 'badminton', label: 'Badminton' },
    { id: 'padel', label: 'Padel' },
    { id: 'mini_soccer', label: 'Mini Soccer' },
  ];
  const ONEOFF_TEMPLATES = [
    { id: 'liburan', label: 'Liburan / Outing' },
    { id: 'umum', label: 'Acara Umum' },
  ];

  // --- Simulasi interaktif contoh data (khusus halaman mendarat sebelum login) ---
  type DemoKey = 'futsal' | 'vila';
  let demoKey = $state<DemoKey>('futsal');
  let demoPlayers = $state(8);
  let demoPaidCount = $state(5);

  const demoScenario = $derived.by(() => {
    if (demoKey === 'futsal') {
      const totalCost = 450_000; // Lapangan Rp350rb + Wasit Rp100rb
      const rounding = 1_000;
      const perPerson = Math.ceil(totalCost / demoPlayers / rounding) * rounding;
      const billedTotal = perPerson * demoPlayers;
      const kasDelta = billedTotal - totalCost;
      const paidSafe = Math.min(demoPaidCount, demoPlayers);
      const payerName = 'Raka';
      const payerNet = totalCost - perPerson;
      return {
        title: 'Futsal Kamis Malam',
        subtitle: 'Lapangan Rp 350.000 + Wasit Rp 100.000',
        totalCost,
        rounding,
        perPerson,
        kasDelta,
        paidCount: paidSafe,
        payerName,
        payerNet,
        rows: [
          { name: 'Raka (Penalang)', share: perPerson, status: 'credit' as const, due: 0, note: `+${formatRupiah(payerNet)} perlu diganti` },
          { name: 'Andi', share: perPerson, status: 'paid' as const, due: 0, note: 'Lunas via Transfer' },
          { name: 'Budi', share: perPerson, status: 'partial' as const, due: Math.max(0, perPerson - 30_000), note: 'Cicilan Rp 30.000' },
          { name: 'Citra', share: perPerson, status: 'unpaid' as const, due: perPerson, note: 'Menunggu transfer' },
        ],
      };
    } else {
      const totalCost = 2_400_000; // Vila Rp1,8jt + Konsumsi Rp600rb
      const rounding = 500;
      const perPerson = Math.ceil(totalCost / demoPlayers / rounding) * rounding;
      const billedTotal = perPerson * demoPlayers;
      const kasDelta = billedTotal - totalCost;
      const paidSafe = Math.min(demoPaidCount, demoPlayers);
      const payerName = 'Nadia';
      const payerNet = 1_800_000 - perPerson;
      return {
        title: 'Outing Vila Puncak',
        subtitle: 'Sewa Vila Rp 1.800.000 + Konsumsi Rp 600.000',
        totalCost,
        rounding,
        perPerson,
        kasDelta,
        paidCount: paidSafe,
        payerName,
        payerNet,
        rows: [
          { name: 'Nadia (Penalang Vila)', share: perPerson, status: 'credit' as const, due: 0, note: `+${formatRupiah(payerNet)} perlu diganti` },
          { name: 'Dimas', share: perPerson, status: 'paid' as const, due: 0, note: 'Lunas via QRIS' },
          { name: 'Tania', share: perPerson, status: 'partial' as const, due: Math.max(0, perPerson - 150_000), note: 'DP Rp 150.000' },
          { name: 'Fajar', share: perPerson, status: 'unpaid' as const, due: perPerson, note: 'Menunggu transfer' },
        ],
      };
    }
  });

  // --- Form onboarding Host (PP-GRP-01) ---
  let mode = $state<'recurring' | 'one_off'>('recurring');
  let template = $state('futsal');
  let name = $state('');
  let startDate = $state(new Date().toISOString().slice(0, 10));
  let endDate = $state('');
  let targetBudget = $state('');
  let addSchedule = $state(false);
  let schedDay = $state('TH');
  let schedTime = $state('20:00');
  let creating = $state(false);
  let formError = $state<string | null>(null);

  function selectMode(next: 'recurring' | 'one_off') {
    mode = next;
    template = next === 'recurring' ? 'futsal' : 'liburan';
  }

  async function handleCreateGroup(e: Event) {
    e.preventDefault();
    creating = true;
    formError = null;
    try {
      const body: Record<string, unknown> = {
        name,
        template,
        mode,
      };
      if (mode === 'one_off') {
        const parsedBudget = targetBudget.trim() ? Number(targetBudget.replace(/\D/g, '')) : null;
        body.initial_session = {
          title: name.trim(),
          starts_at: `${startDate}T00:00:00Z`,
          ends_at: endDate.trim() ? `${endDate}T23:59:59Z` : null,
          target_budget: parsedBudget && parsedBudget > 0 ? parsedBudget : null,
        };
      } else if (addSchedule) {
        body.initial_schedule = {
          name: name.trim(),
          rrule: `FREQ=WEEKLY;BYDAY=${schedDay}`,
          default_start_time: schedTime,
          lead_days: 3,
        };
      }

      const res = await apiRequest<CreateGroupResponse>('/api/groups', {
        method: 'POST',
        body: JSON.stringify(body),
      });
      name = '';
      targetBudget = '';
      endDate = '';
      await onRefresh();
      if (res.initial_session_id) {
        onNavigate(`/g/${res.group.id}/s/${res.initial_session_id}`);
      } else {
        onNavigate(`/g/${res.group.id}`);
      }
    } catch (err) {
      formError = err instanceof ApiClientError ? err.message : 'Gagal membuat grup.';
    } finally {
      creating = false;
    }
  }
</script>

{#if !me}
  <!-- First Viewport Persuade Surface: Thesis + Live Interactive Split Specimen -->
  <section class="grid grid-cols-1 items-start gap-8 py-4 lg:grid-cols-12 lg:py-8">
    <div class="flex flex-col gap-5 lg:col-span-6 lg:pt-2">
      <h1 class="text-3xl font-extrabold leading-[1.12] text-base-content sm:text-4xl lg:text-[2.65rem]">
        Patungan grup rapi, buku kas transparan tanpa spreadsheet.
      </h1>
      <p class="max-w-[56ch] text-base leading-relaxed text-base-content/75">
        Catat talangan lapangan atau vila, bagi per porsi maupun biaya kustom, pantau cicilan bertahap, lalu kirim satu tautan ke grup WhatsApp. Teman-teman langsung cek tagihan dan rekening tanpa login atau install aplikasi.
      </p>

      <div class="flex flex-wrap items-center gap-3 pt-1">
        <button
          type="button"
          class="btn btn-primary btn-md gap-2 font-semibold"
          onclick={() => onNavigate('/login')}
        >
          <span>Mulai sebagai Host</span>
          <Icon name="arrow-right" size={16} />
        </button>
        <button
          type="button"
          class="btn btn-ghost btn-md text-base-content/80"
          onclick={() => onNavigate('/privacy')}
        >
          Kebijakan Privasi
        </button>
      </div>

      <dl class="mt-3 grid grid-cols-1 gap-3 border-t border-base-300 pt-5 sm:grid-cols-3">
        <div>
          <dt class="flex items-center gap-1.5 text-xs font-semibold text-base-content">
            <Icon name="eye" size={14} class="text-primary" />
            Peserta 0 Login
          </dt>
          <dd class="mt-1 text-xs leading-relaxed text-base-content/65">
            Cukup buka Share Link, RSVP Link, atau Bill Link langsung dari WhatsApp.
          </dd>
        </div>
        <div>
          <dt class="flex items-center gap-1.5 text-xs font-semibold text-base-content">
            <Icon name="wallet" size={14} class="text-primary" />
            Buku Kas 3-Akun
          </dt>
          <dd class="mt-1 text-xs leading-relaxed text-base-content/65">
            Saldo anggota, Kas Grup, dan Dana di Bendahara terpisah eksak dalam Rupiah.
          </dd>
        </div>
        <div>
          <dt class="flex items-center gap-1.5 text-xs font-semibold text-base-content">
            <Icon name="check-circle" size={14} class="text-primary" />
            Bayar Manual Dulu
          </dt>
          <dd class="mt-1 text-xs leading-relaxed text-base-content/65">
            Transfer langsung ke rekening Host, dukung cicilan &amp; 1-klik Tandai Lunas.
          </dd>
        </div>
      </dl>
    </div>

    <!-- Specimen Interaktif: Mekanisme Inti Petepete Bekerja Langsung -->
    <div class="lg:col-span-6">
      <div class="pt-surface overflow-hidden">
        <div class="flex flex-wrap items-center justify-between gap-2 border-b border-base-300 bg-base-200/70 px-4 py-3">
          <div>
            <p class="font-display text-sm font-bold text-base-content">{demoScenario.title}</p>
            <p class="text-xs text-base-content/65">{demoScenario.subtitle}</p>
          </div>
          <div class="join">
            <button
              type="button"
              class={demoKey === 'futsal' ? 'btn btn-xs join-item btn-primary' : 'btn btn-xs join-item btn-ghost'}
              onclick={() => {
                demoKey = 'futsal';
                demoPlayers = 8;
              }}
            >
              Futsal Rutin
            </button>
            <button
              type="button"
              class={demoKey === 'vila' ? 'btn btn-xs join-item btn-primary' : 'btn btn-xs join-item btn-ghost'}
              onclick={() => {
                demoKey = 'vila';
                demoPlayers = 10;
              }}
            >
              Acara Vila
            </button>
          </div>
        </div>

        <div class="flex flex-col gap-4 p-4">
          <!-- Kontrol jumlah peserta live -->
          <div class="flex flex-wrap items-center justify-between gap-2 rounded-field bg-base-200/60 px-3 py-2.5 text-xs">
            <span class="font-medium text-base-content/80">
              Jumlah peserta ikut patungan: <strong class="num text-base-content">{demoPlayers} orang</strong>
            </span>
            <div class="flex items-center gap-1.5">
              <button
                type="button"
                class="btn btn-xs btn-outline btn-square"
                aria-label="Kurangi peserta"
                disabled={demoPlayers <= 3}
                onclick={() => (demoPlayers = Math.max(3, demoPlayers - 1))}
              >
                <Icon name="minus" size={13} />
              </button>
              <button
                type="button"
                class="btn btn-xs btn-outline btn-square"
                aria-label="Tambah peserta"
                disabled={demoPlayers >= 20}
                onclick={() => (demoPlayers = Math.min(20, demoPlayers + 1))}
              >
                <Icon name="plus" size={13} />
              </button>
            </div>
          </div>

          <!-- Ringkasan hasil kalkulasi integer -->
          <div class="grid grid-cols-3 gap-2">
            <div class="rounded-field border border-base-300 bg-base-100 p-2.5">
              <p class="text-[11px] text-base-content/60">Per Orang</p>
              <p class="num mt-0.5 text-sm font-bold text-primary sm:text-base">
                {formatRupiah(demoScenario.perPerson)}
              </p>
            </div>
            <div class="rounded-field border border-base-300 bg-base-100 p-2.5">
              <p class="text-[11px] text-base-content/60">Masuk Kas Grup</p>
              <p class="num mt-0.5 text-sm font-bold text-success sm:text-base">
                +{formatRupiah(demoScenario.kasDelta)}
              </p>
            </div>
            <div class="rounded-field border border-base-300 bg-base-100 p-2.5">
              <p class="text-[11px] text-base-content/60">Pembulatan</p>
              <p class="num mt-0.5 text-sm font-bold text-base-content sm:text-base">
                Rp {demoScenario.rounding.toLocaleString('id-ID')}
              </p>
            </div>
          </div>

          <!-- Daftar ringkas settlement -->
          <div class="flex flex-col divide-y divide-base-200 rounded-field border border-base-300">
            {#each demoScenario.rows as row}
              <div class="flex items-center justify-between gap-2 px-3 py-2 text-xs">
                <div class="min-w-0">
                  <p class="truncate font-semibold text-base-content">{row.name}</p>
                  <p class="text-[11px] text-base-content/60">{row.note}</p>
                </div>
                <div class="flex shrink-0 items-center gap-2">
                  {#if row.status === 'credit'}
                    <span class="badge badge-success badge-soft badge-xs gap-1">
                      <Icon name="check" size={11} />
                      Kredit
                    </span>
                  {:else if row.status === 'paid'}
                    <span class="badge badge-success badge-soft badge-xs gap-1">
                      <Icon name="check" size={11} />
                      Lunas
                    </span>
                  {:else if row.status === 'partial'}
                    <span class="badge badge-info badge-soft badge-xs gap-1">
                      <Icon name="clock" size={11} />
                      Cicilan
                    </span>
                  {:else}
                    <span class="badge badge-warning badge-soft badge-xs gap-1">
                      <Icon name="circle-dot" size={11} />
                      Menunggu
                    </span>
                  {/if}
                  <span class="num w-20 text-right font-bold text-base-content">
                    {row.due > 0 ? formatRupiah(row.due) : 'Rp 0'}
                  </span>
                </div>
              </div>
            {/each}
          </div>

          <p class="text-[11px] text-base-content/55">
            Contoh simulasi interaktif — surplus pembulatan otomatis masuk akun Kas Grup sehingga saldo double-entry selalu seimbang (Rp 0).
          </p>
        </div>
      </div>
    </div>
  </section>
{:else}
  <!-- Operate Surface: Host Workspace Home -->
  <section class="mx-auto flex max-w-3xl flex-col gap-6">
    <div class="flex flex-wrap items-end justify-between gap-3">
      <div>
        <h1 class="text-2xl font-bold text-base-content">Halo, {me.display_name}</h1>
        <p class="mt-0.5 text-sm text-base-content/65">
          Pilih grup untuk lanjut mencatat biaya, atau buat grup rutin maupun acara baru.
        </p>
      </div>
      <button
        type="button"
        class="btn btn-sm btn-outline gap-1.5"
        onclick={() => onNavigate('/account')}
      >
        <Icon name="sliders" size={14} />
        Akun &amp; Privasi
      </button>
    </div>

    <!-- Daftar Grup Aktif (prioritas baca utama untuk Host yang kembali) -->
    <div class="flex flex-col gap-2.5">
      <div class="flex items-center justify-between">
        <h2 class="text-sm font-bold text-base-content/80">Grup Anda ({groups.length})</h2>
      </div>

      {#if groups.length === 0}
        <div class="pt-surface border-dashed p-6 text-center">
          <p class="font-medium text-sm text-base-content">Belum ada grup yang dibuat</p>
          <p class="mt-1 text-xs text-base-content/65">
            Gunakan formulir di bawah untuk memulai grup olahraga rutin atau acara patungan pertama Anda.
          </p>
        </div>
      {:else}
        <div class="flex flex-col gap-2">
          {#each groups as g (g.id)}
            <button
              type="button"
              class="pt-surface pt-row-interactive flex w-full items-center justify-between gap-3 px-4 py-3.5 text-left"
              onclick={() => onNavigate(`/g/${g.id}`)}
            >
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="font-display text-base font-bold text-base-content truncate">{g.name}</span>
                  {#if g.status === 'active'}
                    <span class="badge badge-success badge-soft badge-xs gap-1">
                      <Icon name="circle-dot" size={10} />
                      Aktif
                    </span>
                  {:else}
                    <span class="badge badge-neutral badge-soft badge-xs gap-1">
                      <Icon name="archive" size={10} />
                      Diarsipkan
                    </span>
                  {/if}
                  {#if g.plan === 'pro'}
                    <span class="badge badge-primary badge-soft badge-xs gap-1">
                      <Icon name="star" size={10} />
                      Host Pro
                    </span>
                  {/if}
                </div>
                <p class="mt-1 text-xs text-base-content/65">
                  Template {g.template.replace('_', ' ')} · Pembulatan
                  <span class="num font-medium">Rp {g.rounding_unit.toLocaleString('id-ID')}</span>
                </p>
              </div>
              <span class="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-primary">
                Buka
                <Icon name="arrow-right" size={14} />
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Onboarding adaptif <= 3 langkah (PP-GRP-01) -->
    <div class="pt-surface">
      <form class="flex flex-col gap-4 p-5" onsubmit={handleCreateGroup}>
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="text-base font-bold text-base-content">Buat Grup atau Acara Baru</h2>
          <div role="tablist" class="tabs tabs-box tabs-sm">
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'recurring'}
              class={mode === 'recurring' ? 'tab tab-active' : 'tab'}
              onclick={() => selectMode('recurring')}
            >
              Grup Rutin
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={mode === 'one_off'}
              class={mode === 'one_off' ? 'tab tab-active' : 'tab'}
              onclick={() => selectMode('one_off')}
            >
              Acara Sekali Jalan
            </button>
          </div>
        </div>

        <div class="flex flex-wrap gap-1.5">
          {#each mode === 'recurring' ? RECURRING_TEMPLATES : ONEOFF_TEMPLATES as t}
            <button
              type="button"
              class={template === t.id ? 'btn btn-sm btn-primary' : 'btn btn-sm btn-outline'}
              onclick={() => (template = t.id)}
            >
              {t.label}
            </button>
          {/each}
        </div>

        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">{mode === 'recurring' ? 'Nama Grup' : 'Nama Acara'}</span>
          <input
            type="text"
            name="group_name"
            class="input w-full"
            placeholder={mode === 'recurring' ? 'Mis. Futsal Kamis Malam' : 'Mis. Liburan Vila Puncak'}
            bind:value={name}
            maxlength="80"
            required
          />
        </label>

        {#if mode === 'one_off'}
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <label class="flex flex-col gap-1 text-xs">
              <span class="font-medium text-base-content/80">Tanggal mulai</span>
              <input type="date" class="input input-sm w-full" bind:value={startDate} required />
            </label>
            <label class="flex flex-col gap-1 text-xs">
              <span class="font-medium text-base-content/80">Tanggal selesai (opsional)</span>
              <input type="date" class="input input-sm w-full" bind:value={endDate} />
            </label>
            <label class="flex flex-col gap-1 text-xs">
              <span class="font-medium text-base-content/80">Target budget Rp (opsional)</span>
              <input
                type="number"
                inputmode="numeric"
                min="0"
                step="50000"
                class="input input-sm num w-full"
                placeholder="Mis. 5000000"
                bind:value={targetBudget}
              />
            </label>
          </div>
        {:else}
          <label class="flex items-center gap-2.5 text-sm cursor-pointer">
            <input type="checkbox" class="checkbox checkbox-sm checkbox-primary" bind:checked={addSchedule} />
            <span>Sekalian pasang jadwal mingguan otomatis (sesi dibuat H-3)</span>
          </label>
          {#if addSchedule}
            <div class="grid grid-cols-2 gap-3 rounded-field bg-base-200/60 p-3">
              <label class="flex flex-col gap-1 text-xs">
                <span class="font-medium text-base-content/80">Hari rutin</span>
                <select class="select select-sm w-full" bind:value={schedDay}>
                  <option value="MO">Senin</option>
                  <option value="TU">Selasa</option>
                  <option value="WE">Rabu</option>
                  <option value="TH">Kamis</option>
                  <option value="FR">Jumat</option>
                  <option value="SA">Sabtu</option>
                  <option value="SU">Minggu</option>
                </select>
              </label>
              <label class="flex flex-col gap-1 text-xs">
                <span class="font-medium text-base-content/80">Jam mulai (WIB)</span>
                <input type="time" class="input input-sm num w-full" bind:value={schedTime} required />
              </label>
            </div>
          {/if}
        {/if}

        {#if formError}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} />
            <span>{formError}</span>
          </div>
        {/if}

        <div class="flex justify-end pt-1">
          <button type="submit" class="btn btn-primary btn-sm gap-1.5" disabled={creating}>
            <Icon name="plus" size={15} />
            <span>{creating ? 'Membuat…' : mode === 'recurring' ? 'Buat Grup' : 'Buat Acara'}</span>
          </button>
        </div>
      </form>
    </div>
  </section>
{/if}
