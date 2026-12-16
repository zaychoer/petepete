<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatRupiah,
    parseRupiahInput,
    type CreateGroupResponse,
    type GroupSummary,
    type MeProfile,
  } from '../lib/api';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';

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
  ] as const;

  const ONEOFF_TEMPLATES = [
    { id: 'liburan', label: 'Liburan / Outing' },
    { id: 'umum', label: 'Acara Umum' },
  ] as const;

  const TEMPLATE_LABELS: Record<string, string> = {
    futsal: 'Futsal',
    badminton: 'Badminton',
    padel: 'Padel',
    mini_soccer: 'Mini Soccer',
    liburan: 'Liburan / Outing',
    umum: 'Acara Umum',
  };

  function formatTemplateLabel(id: string): string {
    if (TEMPLATE_LABELS[id]) return TEMPLATE_LABELS[id];
    return id
      .replaceAll('_', ' ')
      .replace(/\b\w/g, (ch) => ch.toUpperCase());
  }

  function todayLocalIso(): string {
    const now = new Date();
    const y = now.getFullYear();
    const m = String(now.getMonth() + 1).padStart(2, '0');
    const d = String(now.getDate()).padStart(2, '0');
    return `${y}-${m}-${d}`;
  }

  function formatThousandsInput(raw: string): string {
    const digits = raw.replace(/\D/g, '').slice(0, 12);
    if (!digits) return '';
    return Number(digits).toLocaleString('id-ID');
  }

  // --- Simulasi interaktif contoh data (khusus halaman mendarat sebelum login) ---
  type DemoKey = 'futsal' | 'vila';
  type DemoRow = {
    name: string;
    share: number;
    status: 'credit' | 'paid' | 'partial' | 'unpaid';
    due: number;
    note: string;
  };

  let demoKey = $state<DemoKey>('futsal');
  let demoPlayers = $state(8);

  const demoScenario = $derived.by(() => {
    if (demoKey === 'futsal') {
      const totalCost = 450_000; // Lapangan Rp350rb + Wasit Rp100rb
      const rounding = 1_000;
      const perPerson = Math.ceil(totalCost / demoPlayers / rounding) * rounding;
      const billedTotal = perPerson * demoPlayers;
      const kasDelta = billedTotal - totalCost;
      const payerNet = totalCost - perPerson;
      // Cicilan proporsional selalu < perPerson & > 0 di seluruh rentang 3..20 peserta
      const partialPaid = Math.max(
        rounding,
        Math.min(perPerson - rounding, Math.floor((perPerson * 0.5) / rounding) * rounding),
      );
      const partialDue = Math.max(rounding, perPerson - partialPaid);

      const allRows: DemoRow[] = [
        {
          name: 'Raka (Penalang)',
          share: perPerson,
          status: 'credit',
          due: 0,
          note: `Talangi Rp 450.000 · +${formatRupiah(payerNet)} perlu diganti`,
        },
        {
          name: 'Andi',
          share: perPerson,
          status: 'paid',
          due: 0,
          note: 'Lunas via Transfer',
        },
        {
          name: 'Budi',
          share: perPerson,
          status: 'partial',
          due: partialDue,
          note: `Cicilan ${formatRupiah(partialPaid)}`,
        },
        {
          name: 'Citra',
          share: perPerson,
          status: 'unpaid',
          due: perPerson,
          note: 'Menunggu transfer',
        },
      ];

      return {
        title: 'Futsal Kamis Malam',
        subtitle: 'Lapangan Rp 350.000 + Wasit Rp 100.000',
        totalCost,
        rounding,
        perPerson,
        kasDelta,
        rows: allRows.slice(0, Math.min(demoPlayers, 4)),
        extraCount: Math.max(0, demoPlayers - 4),
      };
    } else {
      const vilaCost = 1_800_000;
      const foodCost = 600_000;
      const totalCost = vilaCost + foodCost;
      const rounding = 500;
      const perPerson = Math.ceil(totalCost / demoPlayers / rounding) * rounding;
      const billedTotal = perPerson * demoPlayers;
      const kasDelta = billedTotal - totalCost;
      const nadiaNet = vilaCost - perPerson;
      const dimasDiff = foodCost - perPerson;

      const partialPaid = Math.max(
        rounding,
        Math.min(perPerson - rounding, Math.floor((perPerson * 0.5) / rounding) * rounding),
      );
      const partialDue = Math.max(rounding, perPerson - partialPaid);

      const dimasRow: DemoRow =
        dimasDiff > 0
          ? {
              name: 'Dimas (Penalang Konsumsi)',
              share: perPerson,
              status: 'credit',
              due: 0,
              note: `Talangi Rp 600.000 · +${formatRupiah(dimasDiff)} perlu diganti`,
            }
          : dimasDiff === 0
            ? {
                name: 'Dimas (Penalang Konsumsi)',
                share: perPerson,
                status: 'paid',
                due: 0,
                note: 'Talangi Rp 600.000 · Impas',
              }
            : {
                name: 'Dimas (Penalang Konsumsi)',
                share: perPerson,
                status: 'partial',
                due: Math.abs(dimasDiff),
                note: 'Potong talangan Rp 600.000',
              };

      const allRows: DemoRow[] = [
        {
          name: 'Nadia (Penalang Vila)',
          share: perPerson,
          status: 'credit',
          due: 0,
          note: `Talangi Rp 1.800.000 · +${formatRupiah(nadiaNet)} perlu diganti`,
        },
        dimasRow,
        {
          name: 'Tania',
          share: perPerson,
          status: 'partial',
          due: partialDue,
          note: `DP ${formatRupiah(partialPaid)}`,
        },
        {
          name: 'Fajar',
          share: perPerson,
          status: 'unpaid',
          due: perPerson,
          note: 'Menunggu transfer',
        },
      ];

      return {
        title: 'Outing Vila Puncak',
        subtitle: 'Sewa Vila Rp 1.800.000 + Konsumsi Rp 600.000',
        totalCost,
        rounding,
        perPerson,
        kasDelta,
        rows: allRows.slice(0, Math.min(demoPlayers, 4)),
        extraCount: Math.max(0, demoPlayers - 4),
      };
    }
  });

  function jumpToDemo() {
    if (typeof document === 'undefined') return;
    const el = document.getElementById('demo-specimen');
    el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    const firstBtn = el?.querySelector<HTMLButtonElement>('button');
    firstBtn?.focus({ preventScroll: true });
  }

  // --- Operate Home: Pencarian grup & Fluid Sheet buat grup ---
  let groupSearch = $state('');
  let showCreateSheet = $state(false);

  const filteredGroups = $derived.by(() => {
    const q = groupSearch.trim().toLowerCase();
    if (!q) return groups;
    return groups.filter(
      (g) =>
        g.name.toLowerCase().includes(q) ||
        formatTemplateLabel(g.template).toLowerCase().includes(q),
    );
  });

  // --- Form onboarding Host (PP-GRP-01) ---
  let mode = $state<'recurring' | 'one_off'>('recurring');
  let template = $state('futsal');
  let name = $state('');
  let startDate = $state(todayLocalIso());
  let endDate = $state('');
  let targetBudget = $state('');
  let addSchedule = $state(false);
  let schedDay = $state('TH');
  let schedTime = $state('20:00');
  let creating = $state(false);
  let formError = $state<string | null>(null);
  let nameError = $state<string | null>(null);
  let dateError = $state<string | null>(null);

  function selectMode(next: 'recurring' | 'one_off') {
    mode = next;
    template = next === 'recurring' ? 'futsal' : 'liburan';
    formError = null;
    dateError = null;
  }

  function resetForm() {
    name = '';
    startDate = todayLocalIso();
    endDate = '';
    targetBudget = '';
    addSchedule = false;
    schedDay = 'TH';
    schedTime = '20:00';
    formError = null;
    nameError = null;
    dateError = null;
  }

  function openCreateSheet() {
    formError = null;
    nameError = null;
    dateError = null;
    if (!startDate) startDate = todayLocalIso();
    showCreateSheet = true;
  }

  onMount(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!me || groups.length === 0 || showCreateSheet) return;
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.tagName === 'SELECT' || target.isContentEditable)) {
        return;
      }
      if (e.key === 'n' && !e.metaKey && !e.ctrlKey && !e.altKey) {
        e.preventDefault();
        openCreateSheet();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  });

  async function handleCreateGroup(e: Event) {
    e.preventDefault();
    formError = null;
    nameError = null;
    dateError = null;

    const trimmedName = name.trim();
    if (!trimmedName) {
      nameError = mode === 'recurring' ? 'Nama grup tidak boleh kosong.' : 'Nama acara tidak boleh kosong.';
      return;
    }
    if (mode === 'one_off' && endDate.trim() && endDate < startDate) {
      dateError = 'Tanggal selesai tidak boleh lebih awal dari tanggal mulai.';
      return;
    }

    creating = true;
    try {
      const body: Record<string, unknown> = {
        name: trimmedName,
        template,
        mode,
      };
      if (mode === 'one_off') {
        const parsedBudget = parseRupiahInput(targetBudget);
        body.initial_session = {
          title: trimmedName,
          starts_at: `${startDate}T00:00:00Z`,
          ends_at: endDate.trim() ? `${endDate}T23:59:59Z` : null,
          target_budget: parsedBudget && parsedBudget > 0 ? parsedBudget : null,
        };
      } else if (addSchedule) {
        body.initial_schedule = {
          name: trimmedName,
          rrule: `FREQ=WEEKLY;BYDAY=${schedDay}`,
          default_start_time: schedTime,
          lead_days: 3,
        };
      }

      const res = await apiRequest<CreateGroupResponse>('/api/groups', {
        method: 'POST',
        body: JSON.stringify(body),
      });
      resetForm();
      showCreateSheet = false;
      await onRefresh();
      if (res.initial_session_id) {
        onNavigate(`/g/${res.group.id}/s/${res.initial_session_id}`);
      } else {
        onNavigate(`/g/${res.group.id}`);
      }
    } catch (err) {
      formError = err instanceof ApiClientError ? err.message : 'Gagal membuat grup. Coba periksa isian lalu ulangi.';
    } finally {
      creating = false;
    }
  }
</script>

{#snippet createGroupForm(inSheet: boolean)}
  <form class={inSheet ? 'flex flex-col gap-4 pt-2' : 'flex flex-col gap-4 p-5'} onsubmit={handleCreateGroup} novalidate>
    <div class="flex flex-wrap items-center justify-between gap-2.5">
      <h2 class="text-base font-bold text-base-content">Buat Grup atau Acara Baru</h2>
      <div role="group" aria-label="Pilih jenis grup" class="pt-segmented">
        <button
          type="button"
          aria-pressed={mode === 'recurring'}
          class="pt-seg-btn min-h-11 text-xs"
          onclick={() => selectMode('recurring')}
        >
          Grup Rutin
        </button>
        <button
          type="button"
          aria-pressed={mode === 'one_off'}
          class="pt-seg-btn min-h-11 text-xs"
          onclick={() => selectMode('one_off')}
        >
          Acara Sekali Jalan
        </button>
      </div>
    </div>

    <div class="flex flex-col gap-2">
      <span class="text-xs font-semibold text-base-content/80">
        {mode === 'recurring' ? 'Pilih Kategori Olahraga / Rutin' : 'Pilih Jenis Acara'}
      </span>
      <div role="group" aria-label="Kategori grup" class="flex flex-wrap gap-2">
        {#each mode === 'recurring' ? RECURRING_TEMPLATES : ONEOFF_TEMPLATES as t}
          <button
            type="button"
            aria-pressed={template === t.id}
            class={template === t.id
              ? 'btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold'
              : 'btn btn-outline min-h-11 rounded-xl px-4 text-xs font-medium'}
            onclick={() => (template = t.id)}
          >
            {t.label}
          </button>
        {/each}
      </div>
    </div>

    <label class="flex flex-col gap-1.5 text-sm">
      <span class="font-medium text-base-content">
        {mode === 'recurring' ? 'Nama Grup' : 'Nama Acara'}
      </span>
      <input
        type="text"
        name="group_name"
        class={nameError ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
        placeholder={mode === 'recurring' ? 'Mis. Futsal Kamis Malam' : 'Mis. Liburan Vila Puncak'}
        bind:value={name}
        oninput={() => {
          if (nameError && name.trim()) nameError = null;
        }}
        maxlength="80"
        aria-invalid={Boolean(nameError)}
        required
      />
      {#if nameError}
        <span role="alert" class="text-xs font-medium text-error">{nameError}</span>
      {/if}
    </label>

    {#if mode === 'one_off'}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Tanggal mulai</span>
          <input
            type="date"
            name="start_date"
            class="input min-h-11 w-full rounded-xl"
            bind:value={startDate}
            onchange={() => {
              if (endDate && endDate < startDate) endDate = startDate;
              dateError = null;
            }}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Tanggal selesai (opsional)</span>
          <input
            type="date"
            name="end_date"
            min={startDate}
            class={dateError ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
            bind:value={endDate}
            onchange={() => (dateError = null)}
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Target budget Rp (opsional)</span>
          <input
            type="text"
            name="target_budget"
            inputmode="numeric"
            class="input num min-h-11 w-full rounded-xl"
            placeholder="Mis. 5.000.000"
            value={targetBudget}
            oninput={(e) => {
              targetBudget = formatThousandsInput((e.currentTarget as HTMLInputElement).value);
            }}
          />
        </label>
      </div>
      {#if dateError}
        <p role="alert" class="text-xs font-medium text-error">{dateError}</p>
      {/if}
    {:else}
      <label class="flex min-h-11 items-center gap-3 rounded-xl px-1 text-sm cursor-pointer">
        <input
          type="checkbox"
          name="add_schedule"
          class="checkbox checkbox-primary h-5 w-5 shrink-0"
          bind:checked={addSchedule}
        />
        <span class="leading-snug text-base-content/90">
          Pasang jadwal mingguan otomatis <span class="text-base-content/65">(draf sesi dibuat 3 hari sebelum main)</span>
        </span>
      </label>
      {#if addSchedule}
        <div class="grid grid-cols-1 gap-3 rounded-xl border border-base-300/80 bg-base-200/60 p-3.5 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-medium text-base-content/85">Hari rutin</span>
            <select name="sched_day" class="select min-h-11 w-full rounded-xl" bind:value={schedDay}>
              <option value="MO">Senin</option>
              <option value="TU">Selasa</option>
              <option value="WE">Rabu</option>
              <option value="TH">Kamis</option>
              <option value="FR">Jumat</option>
              <option value="SA">Sabtu</option>
              <option value="SU">Minggu</option>
            </select>
          </label>
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-medium text-base-content/85">Jam mulai</span>
            <input
              type="time"
              name="sched_time"
              class="input num min-h-11 w-full rounded-xl"
              bind:value={schedTime}
              required
            />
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

    <div class="flex flex-wrap items-center justify-end gap-2 pt-1">
      {#if inSheet}
        <button
          type="button"
          class="btn btn-ghost min-h-11 rounded-xl"
          disabled={creating}
          onclick={() => (showCreateSheet = false)}
        >
          Batal
        </button>
      {:else if name || targetBudget || endDate || addSchedule}
        <button
          type="button"
          class="btn btn-ghost min-h-11 rounded-xl"
          disabled={creating}
          onclick={resetForm}
        >
          Atur Ulang
        </button>
      {/if}
      <button
        type="submit"
        class="btn btn-primary min-h-11 rounded-xl px-5 font-semibold gap-1.5 w-full sm:w-auto"
        disabled={creating}
      >
        <Icon name="plus" size={16} />
        <span>{creating ? 'Membuat…' : mode === 'recurring' ? 'Buat Grup' : 'Buat Acara'}</span>
      </button>
    </div>
  </form>
{/snippet}

{#if !me}
  <!-- Persuade Surface: Thesis + Flat Interactive Specimen + Full-Width Trust Strip -->
  <section class="flex flex-col gap-8 py-4 lg:gap-10 lg:py-8">
    <div class="grid grid-cols-1 items-center gap-8 lg:grid-cols-12">
      <div class="flex flex-col gap-5 lg:col-span-6">
        <h1 class="text-3xl font-extrabold leading-[1.1] text-base-content sm:text-4xl lg:text-[2.75rem]">
          Patungan grup rapi, buku kas jelas tanpa spreadsheet.
        </h1>
        <p class="max-w-[54ch] text-base leading-relaxed text-base-content/75">
          Catat siapa yang menalangi lapangan atau vila, bagi per porsi maupun nominal khusus, pantau cicilan, lalu kirim satu tautan ke grup WhatsApp. Teman langsung cek tagihan dan rekening tanpa login atau install aplikasi.
        </p>

        <div class="flex flex-wrap items-center gap-3 pt-1">
          <button
            type="button"
            class="btn btn-primary min-h-12 rounded-xl px-6 text-sm font-semibold gap-2"
            onclick={() => onNavigate('/login')}
          >
            <span>Mulai sebagai Host</span>
            <Icon name="arrow-right" size={16} />
          </button>
          <button
            type="button"
            class="btn btn-outline min-h-12 rounded-xl px-5 text-sm font-medium"
            onclick={jumpToDemo}
          >
            Coba Simulasi
          </button>
        </div>

        <p class="text-xs leading-relaxed text-base-content/70">
          Gratis untuk grup rutin · Masuk cepat lewat Google atau Kode Email · Peserta tidak perlu buat akun.
        </p>
      </div>

      <!-- Specimen Interaktif Flattened (Zero Nested Cards) -->
      <div id="demo-specimen" class="lg:col-span-6">
        <div class="pt-inset-group overflow-hidden">
          <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 sm:px-5">
            <div class="min-w-0">
              <p class="font-display text-base font-bold text-base-content">{demoScenario.title}</p>
              <p class="text-xs text-base-content/70">{demoScenario.subtitle}</p>
            </div>
            <div role="group" aria-label="Pilih contoh acara" class="pt-segmented shrink-0">
              <button
                type="button"
                aria-pressed={demoKey === 'futsal'}
                class="pt-seg-btn min-h-11 text-xs"
                onclick={() => {
                  demoKey = 'futsal';
                  demoPlayers = 8;
                }}
              >
                Futsal Rutin
              </button>
              <button
                type="button"
                aria-pressed={demoKey === 'vila'}
                class="pt-seg-btn min-h-11 text-xs"
                onclick={() => {
                  demoKey = 'vila';
                  demoPlayers = 10;
                }}
              >
                Acara Vila
              </button>
            </div>
          </div>

          <!-- Kontrol jumlah peserta live (hairline strip, 44x44px steppers) -->
          <div class="flex items-center justify-between gap-3 border-t border-base-300/70 bg-base-200/45 px-4 py-2.5 sm:px-5">
            <span class="text-xs font-medium text-base-content/85">
              Peserta ikut patungan: <strong class="num text-sm text-base-content">{demoPlayers} orang</strong>
            </span>
            <div class="flex items-center gap-2">
              <button
                type="button"
                class="btn btn-outline min-h-11 min-w-11 h-11 w-11 rounded-xl p-0"
                aria-label="Kurangi peserta"
                disabled={demoPlayers <= 3}
                onclick={() => (demoPlayers = Math.max(3, demoPlayers - 1))}
              >
                <Icon name="minus" size={15} />
              </button>
              <button
                type="button"
                class="btn btn-outline min-h-11 min-w-11 h-11 w-11 rounded-xl p-0"
                aria-label="Tambah peserta"
                disabled={demoPlayers >= 20}
                onclick={() => (demoPlayers = Math.min(20, demoPlayers + 1))}
              >
                <Icon name="plus" size={15} />
              </button>
            </div>
          </div>

          <!-- Strip 3 Angka Datar (Hairline-Divided, Zero Nested Cards) -->
          <div class="pt-specimen-strip" aria-label="Hasil perhitungan simulasi">
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Per Orang</span>
              <strong class="num text-sm font-bold text-primary sm:text-base">
                {formatRupiah(demoScenario.perPerson)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Kas Grup</span>
              <strong class="num text-sm font-bold text-success sm:text-base">
                +{formatRupiah(demoScenario.kasDelta)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Pembulatan</span>
              <strong class="num text-sm font-bold text-base-content sm:text-base">
                Rp {demoScenario.rounding.toLocaleString('id-ID')}
              </strong>
            </div>
          </div>

          <!-- Daftar ringkas settlement (flat rows, hairline dividers) -->
          <div class="divide-y divide-base-300/70">
            {#each demoScenario.rows as row}
              <div class="flex items-center justify-between gap-2 px-4 py-3 text-xs sm:px-5">
                <div class="min-w-0">
                  <p class="truncate font-semibold text-base-content">{row.name}</p>
                  <p class="text-[11px] text-base-content/70">{row.note}</p>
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
                  <span class="num min-w-[5.75rem] text-right font-bold text-base-content">
                    {row.due > 0 ? formatRupiah(row.due) : 'Rp 0'}
                  </span>
                </div>
              </div>
            {/each}
          </div>

          <div class="border-t border-base-300/70 bg-base-200/35 px-4 py-3 sm:px-5">
            <p class="text-xs leading-relaxed text-base-content/70">
              {#if demoScenario.extraCount > 0}
                +{demoScenario.extraCount} peserta lain ikut patungan.
              {/if}
              Simulasi interaktif: selisih pembulatan otomatis masuk saldo Kas Grup sehingga total patungan dan catatan kas selalu cocok sampai Rp 0.
            </p>
          </div>
        </div>
      </div>
    </div>

    <!-- Pita 3 Pilar Lebar Penuh (Seimbang di 1440px, Bahasa Sehari-hari) -->
    <dl class="grid grid-cols-1 gap-6 border-t border-base-300/80 pt-7 sm:grid-cols-3">
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="eye" size={16} class="text-primary shrink-0" />
          <span>Teman Cek Tanpa Login</span>
        </dt>
        <dd class="text-sm leading-relaxed text-base-content/70">
          Kirim satu tautan ke grup WhatsApp. Teman langsung melihat nominal tagihan, rincian pos biaya, dan nomor rekening Anda.
        </dd>
      </div>
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="wallet" size={16} class="text-primary shrink-0" />
          <span>Kas &amp; Talangan Terpisah Jelas</span>
        </dt>
        <dd class="text-sm leading-relaxed text-base-content/70">
          Catat siapa yang menalangi di awal, berapa setoran yang sedang dipegang bendahara, dan berapa saldo Kas Grup dalam Rupiah pas.
        </dd>
      </div>
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="check-circle" size={16} class="text-primary shrink-0" />
          <span>Transfer Langsung, Lunas Cepat</span>
        </dt>
        <dd class="text-sm leading-relaxed text-base-content/70">
          Peserta transfer langsung ke rekening atau QRIS Anda tanpa potongan admin. Catat cicilan bertahap atau tandai lunas dalam sekali geser.
        </dd>
      </div>
    </dl>
  </section>
{:else}
  <!-- Operate Surface: Calm Host Command Center -->
  <section class="mx-auto flex max-w-3xl flex-col gap-6">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0">
        <h1 class="text-2xl font-bold text-base-content">Halo, {me.display_name}</h1>
        <p class="mt-0.5 text-sm text-base-content/70">
          {groups.length > 0
            ? 'Pilih grup untuk mencatat biaya atau pantau tagihan terbaru.'
            : 'Buat grup rutin atau acara pertama Anda untuk mulai mencatat patungan.'}
        </p>
      </div>
      {#if groups.length > 0}
        <button
          type="button"
          class="btn btn-primary min-h-11 rounded-xl px-4 text-sm font-semibold gap-1.5"
          onclick={openCreateSheet}
        >
          <Icon name="plus" size={16} />
          <span>Buat Grup / Acara</span>
        </button>
      {/if}
    </div>

    <!-- Daftar Grup Aktif (Prioritas Utama untuk Host yang Kembali) -->
    <div class="flex flex-col gap-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <h2 class="text-base font-bold text-base-content">Grup Anda ({groups.length})</h2>
        {#if groups.length >= 4}
          <label class="input min-h-11 flex items-center gap-2 rounded-xl bg-base-100 px-3 w-full sm:w-64">
            <Icon name="search" size={15} class="text-base-content/60 shrink-0" />
            <input
              type="search"
              class="grow bg-transparent text-sm outline-none"
              placeholder="Cari nama grup…"
              aria-label="Cari nama grup"
              bind:value={groupSearch}
            />
          </label>
        {/if}
      </div>

      {#if groups.length === 0}
        <div class="pt-inset-group border-dashed p-6 text-center">
          <p class="font-semibold text-sm text-base-content">Belum ada grup yang dibuat</p>
          <p class="mt-1 text-xs text-base-content/70">
            Isi formulir di bawah untuk memulai grup olahraga rutin atau acara patungan pertama Anda.
          </p>
        </div>
      {:else if filteredGroups.length === 0}
        <div class="pt-inset-group p-6 text-center text-sm text-base-content/70">
          Tidak ada grup yang cocok dengan pencarian "{groupSearch}".
        </div>
      {:else}
        <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
          {#each filteredGroups as g (g.id)}
            <button
              type="button"
              class="pt-row-interactive flex min-h-16 w-full items-center justify-between gap-3 px-4 py-4 text-left sm:px-5"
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
                <p class="mt-1 text-xs text-base-content/70">
                  {formatTemplateLabel(g.template)} · Pembulatan
                  <span class="num font-medium text-base-content/85">Rp {g.rounding_unit.toLocaleString('id-ID')}</span>
                  · Kelola sesi &amp; buku kas
                </p>
              </div>
              <span class="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-primary">
                <span>Buka</span>
                <Icon name="arrow-right" size={15} />
              </span>
            </button>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Form Onboarding Inline hanya muncul otomatis saat Host belum punya grup -->
    {#if groups.length === 0}
      <div class="pt-inset-group">
        {@render createGroupForm(false)}
      </div>
    {:else}
      <p class="text-xs text-base-content/65">
        Pintasan keyboard: tekan <kbd class="kbd kbd-xs">N</kbd> kapan saja untuk membuat grup atau acara baru.
      </p>
    {/if}

    <!-- Fluid Sheet Buat Grup / Acara Baru untuk Returning Host -->
    <Modal open={showCreateSheet} label="Buat grup atau acara baru" onClose={() => (showCreateSheet = false)}>
      {@render createGroupForm(true)}
    </Modal>
  </section>
{/if}
