<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    applyRupiahInput,
    combineLocalDateTimeToIso,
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
    groupsError?: string | null;
    onRefresh: () => Promise<void>;
    onNavigate: (path: string) => void;
  }
  let { me, groups, groupsError = null, onRefresh, onNavigate }: Props = $props();

  const RECURRING_TEMPLATES = [
    { id: 'futsal', label: 'Futsal' },
    { id: 'badminton', label: 'Badminton' },
    { id: 'padel', label: 'Padel' },
    { id: 'mini_soccer', label: 'Mini Soccer' },
    { id: 'umum', label: 'Rutin Lainnya' },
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
    umum: 'Umum / Komunitas',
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

  // --- Simulasi interaktif contoh data (khusus halaman mendarat sebelum login) ---
  type DemoKey = 'futsal' | 'vila';
  type DemoRow = {
    name: string;
    status: 'credit' | 'paid' | 'partial' | 'unpaid';
    due: number;
    creditAmount: number;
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
      const partialPaid = Math.max(
        rounding,
        Math.min(perPerson - rounding, Math.floor((perPerson * 0.5) / rounding) * rounding),
      );
      const partialDue = Math.max(rounding, perPerson - partialPaid);

      const allRows: DemoRow[] = [
        {
          name: 'Raka (Penalang)',
          status: 'credit',
          due: 0,
          creditAmount: payerNet,
          note: `Talangi Rp 450.000 · Porsi ${formatRupiah(perPerson)}`,
        },
        {
          name: 'Andi',
          status: 'paid',
          due: 0,
          creditAmount: 0,
          note: 'Lunas via Transfer',
        },
        {
          name: 'Budi',
          status: 'partial',
          due: partialDue,
          creditAmount: 0,
          note: `Cicilan ${formatRupiah(partialPaid)}`,
        },
        {
          name: 'Citra',
          status: 'unpaid',
          due: perPerson,
          creditAmount: 0,
          note: 'Menunggu transfer',
        },
      ];

      return {
        title: 'Futsal Kamis Malam',
        subtitle: 'Lapangan Rp 350.000 + Wasit Rp 100.000',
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
              status: 'credit',
              due: 0,
              creditAmount: dimasDiff,
              note: `Talangi Rp 600.000 · Porsi ${formatRupiah(perPerson)}`,
            }
          : dimasDiff === 0
            ? {
                name: 'Dimas (Penalang Konsumsi)',
                status: 'paid',
                due: 0,
                creditAmount: 0,
                note: 'Talangi Rp 600.000 · Impas',
              }
            : {
                name: 'Dimas (Penalang Konsumsi)',
                status: 'partial',
                due: Math.abs(dimasDiff),
                creditAmount: 0,
                note: 'Potong talangan Rp 600.000',
              };

      const allRows: DemoRow[] = [
        {
          name: 'Nadia (Penalang Vila)',
          status: 'credit',
          due: 0,
          creditAmount: nadiaNet,
          note: `Talangi Rp 1.800.000 · Porsi ${formatRupiah(perPerson)}`,
        },
        dimasRow,
        {
          name: 'Tania',
          status: 'partial',
          due: partialDue,
          creditAmount: 0,
          note: `DP ${formatRupiah(partialPaid)}`,
        },
        {
          name: 'Fajar',
          status: 'unpaid',
          due: perPerson,
          creditAmount: 0,
          note: 'Menunggu transfer',
        },
      ];

      return {
        title: 'Outing Vila Puncak',
        subtitle: 'Sewa Vila Rp 1.800.000 + Konsumsi Rp 600.000',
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
    const plusBtn = el?.querySelector<HTMLButtonElement>('button[aria-label="Tambah peserta"]');
    plusBtn?.focus({ preventScroll: true });
  }

  // --- Operate Home: Pencarian grup & Fluid Sheet buat grup ---
  let groupSearch = $state('');
  let showCreateSheet = $state(false);
  let retryingGroups = $state(false);

  const filteredGroups = $derived.by(() => {
    const q = groupSearch.trim().toLowerCase();
    if (!q) return groups;
    return groups.filter(
      (g) =>
        g.name.toLowerCase().includes(q) ||
        formatTemplateLabel(g.template).toLowerCase().includes(q),
    );
  });

  async function retryLoadGroups() {
    retryingGroups = true;
    try {
      await onRefresh();
    } finally {
      retryingGroups = false;
    }
  }

  // --- Form onboarding Host (PP-GRP-01) ---
  let mode = $state<'recurring' | 'one_off'>('recurring');
  let template = $state('futsal');
  let name = $state('');
  let startDate = $state(todayLocalIso());
  let startTime = $state('09:00');
  let endDate = $state('');
  let targetBudget = $state('');
  let addSchedule = $state(false);
  let schedDay = $state('TH');
  let schedTime = $state('20:00');
  let creating = $state(false);
  let formError = $state<string | null>(null);
  let nameError = $state<string | null>(null);
  let dateError = $state<string | null>(null);
  let timeError = $state<string | null>(null);

  const hasDraftInput = $derived(
    Boolean(name.trim() || targetBudget.trim() || endDate.trim() || addSchedule),
  );

  function selectMode(next: 'recurring' | 'one_off') {
    mode = next;
    template = next === 'recurring' ? 'futsal' : 'liburan';
    formError = null;
    dateError = null;
    timeError = null;
  }

  function resetForm() {
    name = '';
    startDate = todayLocalIso();
    startTime = '09:00';
    endDate = '';
    targetBudget = '';
    addSchedule = false;
    schedDay = 'TH';
    schedTime = '20:00';
    formError = null;
    nameError = null;
    dateError = null;
    timeError = null;
  }

  function openCreateSheet() {
    formError = null;
    nameError = null;
    dateError = null;
    timeError = null;
    if (!startDate) startDate = todayLocalIso();
    showCreateSheet = true;
  }

  onMount(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (!me || groups.length === 0 || showCreateSheet) return;
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === 'INPUT' ||
          target.tagName === 'TEXTAREA' ||
          target.tagName === 'SELECT' ||
          target.isContentEditable)
      ) {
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
    timeError = null;

    const trimmedName = name.trim();
    if (!trimmedName) {
      nameError = mode === 'recurring' ? 'Nama grup tidak boleh kosong.' : 'Nama acara tidak boleh kosong.';
      return;
    }
    if (mode === 'one_off') {
      if (!startDate.trim()) {
        dateError = 'Tanggal mulai wajib diisi.';
        return;
      }
      if (endDate.trim() && endDate < startDate) {
        dateError = 'Tanggal selesai tidak boleh lebih awal dari tanggal mulai.';
        return;
      }
    } else if (addSchedule && !schedTime.trim()) {
      timeError = 'Jam mulai rutin wajib diisi saat jadwal otomatis aktif.';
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
        const startsIso = combineLocalDateTimeToIso(startDate, startTime) ?? `${startDate}T02:00:00Z`;
        const endsIso = endDate.trim()
          ? combineLocalDateTimeToIso(endDate, '23:59')
          : null;
        body.initial_session = {
          title: trimmedName,
          starts_at: startsIso,
          ends_at: endsIso,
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
    <div class="flex flex-col gap-2">
      <div class="flex flex-wrap items-center justify-between gap-2.5">
        <h2 class="text-base font-bold text-base-content">Buat Grup atau Acara Baru</h2>
        <div role="group" aria-label="Pilih jenis grup" class="pt-segmented w-full sm:w-auto">
          <button
            type="button"
            aria-pressed={mode === 'recurring'}
            class="pt-seg-btn flex-1 sm:flex-initial text-xs"
            onclick={() => selectMode('recurring')}
          >
            Grup Rutin
          </button>
          <button
            type="button"
            aria-pressed={mode === 'one_off'}
            class="pt-seg-btn flex-1 sm:flex-initial text-xs"
            onclick={() => selectMode('one_off')}
          >
            Acara Sekali Jalan
          </button>
        </div>
      </div>
      <p class="text-xs text-base-content/70">
        {mode === 'recurring'
          ? 'Untuk jadwal berulang (olahraga atau komunitas) dengan saldo kas berkelanjutan.'
          : 'Untuk satu acara khusus (outing, vila, reuni) dengan rentang tanggal dan target budget.'}
      </p>
    </div>

    <div class="flex flex-col gap-2">
      <span class="text-xs font-semibold text-base-content/80">
        {mode === 'recurring' ? 'Pilih Kategori Rutin' : 'Pilih Jenis Acara'}
      </span>
      <div role="group" aria-label="Kategori grup" class="flex flex-wrap gap-2">
        {#each mode === 'recurring' ? RECURRING_TEMPLATES : ONEOFF_TEMPLATES as t}
          <button
            type="button"
            aria-pressed={template === t.id}
            class={template === t.id
              ? 'btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold'
              : 'btn min-h-11 rounded-xl border border-base-300 bg-base-200/75 px-4 text-xs font-medium text-base-content hover:bg-base-200'}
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
        data-autofocus
        class={nameError ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
        placeholder={mode === 'recurring' ? 'Mis. Futsal Kamis Malam' : 'Mis. Liburan Vila Puncak'}
        bind:value={name}
        oninput={() => {
          if (nameError && name.trim()) nameError = null;
        }}
        maxlength="80"
        aria-invalid={Boolean(nameError)}
        aria-describedby={nameError ? 'group-name-error' : undefined}
        required
      />
      {#if nameError}
        <span id="group-name-error" role="alert" class="text-xs font-medium text-error">{nameError}</span>
      {/if}
    </label>

    {#if mode === 'one_off'}
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Tanggal mulai</span>
          <input
            type="date"
            name="start_date"
            class={dateError && !startDate.trim() ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
            bind:value={startDate}
            aria-invalid={Boolean(dateError && !startDate.trim())}
            aria-describedby={dateError ? 'group-date-error' : undefined}
            onchange={() => {
              if (endDate && startDate && endDate < startDate) endDate = startDate;
              dateError = null;
            }}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Jam mulai</span>
          <input
            type="time"
            name="start_time"
            class="input num min-h-11 w-full rounded-xl"
            bind:value={startTime}
            onchange={() => (dateError = null)}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Tanggal selesai (opsional)</span>
          <input
            type="date"
            name="end_date"
            min={startDate}
            class={dateError && Boolean(endDate.trim()) ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
            bind:value={endDate}
            aria-invalid={Boolean(dateError && Boolean(endDate.trim()))}
            aria-describedby={dateError ? 'group-date-error' : undefined}
            onchange={() => (dateError = null)}
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-medium text-base-content/85">Target budget Rp (opsional)</span>
          <input
            type="text"
            name="target_budget"
            inputmode="numeric"
            autocomplete="off"
            class="input num min-h-11 w-full rounded-xl"
            placeholder="Mis. 5.000.000"
            value={targetBudget}
            oninput={(e) => {
              targetBudget = applyRupiahInput(e.currentTarget);
            }}
          />
        </label>
      </div>
      {#if dateError}
        <p id="group-date-error" role="alert" class="text-xs font-medium text-error">{dateError}</p>
      {/if}
    {:else}
      <label class="flex min-h-11 items-center gap-3 rounded-xl px-1 text-sm cursor-pointer">
        <input
          type="checkbox"
          name="add_schedule"
          class="checkbox checkbox-primary h-5 w-5 shrink-0"
          bind:checked={addSchedule}
          onchange={() => {
            if (!addSchedule) timeError = null;
          }}
        />
        <span class="leading-snug text-base-content/90">
          Pasang jadwal mingguan otomatis <span class="text-base-content/70">(sesi baru dibuat otomatis 3 hari sebelum main)</span>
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
              class={timeError ? 'input input-error num min-h-11 w-full rounded-xl' : 'input num min-h-11 w-full rounded-xl'}
              bind:value={schedTime}
              aria-invalid={Boolean(timeError)}
              aria-describedby={timeError ? 'group-time-error' : undefined}
              onchange={() => (timeError = null)}
              required
            />
          </label>
        </div>
        {#if timeError}
          <p id="group-time-error" role="alert" class="text-xs font-medium text-error">{timeError}</p>
        {/if}
      {/if}
    {/if}

    {#if formError}
      <div role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} />
        <span>{formError}</span>
      </div>
    {/if}

    <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:items-center sm:justify-end">
      {#if inSheet}
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={creating}
          onclick={() => (showCreateSheet = false)}
        >
          Batal
        </button>
      {/if}
      {#if hasDraftInput}
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl text-base-content/75 sm:w-auto"
          disabled={creating}
          onclick={resetForm}
        >
          Atur Ulang
        </button>
      {/if}
      <button
        type="submit"
        class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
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
    <div class="grid grid-cols-1 items-start gap-8 lg:grid-cols-12">
      <div class="flex flex-col gap-5 lg:col-span-6 lg:pt-4">
        <h1 class="text-3xl font-extrabold leading-[1.1] text-base-content sm:text-4xl lg:text-[2.75rem]">
          Patungan bareng, urusan uang nggak perlu ribet.
        </h1>
        <p class="max-w-[52ch] text-base leading-relaxed text-base-content/75">
          Ada yang nalangin vila, bayar konsumsi, atau nombok dulu buat acara? Catat semuanya di Petepete. Bagi tagihan per orang, pantau siapa yang sudah bayar atau masih nyicil, lalu bagikan link ke WhatsApp. Teman-teman bisa langsung cek tagihan dan rekening tujuan tanpa perlu login.
        </p>

        <div class="flex flex-wrap items-center gap-3 pt-1">
          <button
            type="button"
            class="btn btn-primary min-h-12 rounded-xl px-6 text-sm font-semibold gap-2"
            onclick={() => onNavigate('/login')}
          >
            <span>Mulai Kelola Patungan</span>
            <Icon name="arrow-right" size={16} />
          </button>
          <button
            type="button"
            class="btn btn-outline min-h-12 rounded-xl px-5 text-sm font-medium lg:hidden"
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
          <div class="flex flex-col gap-2 px-4 py-3.5 sm:px-5">
            <div class="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
              <p class="font-display text-base font-bold text-base-content truncate">{demoScenario.title}</p>
              <div role="group" aria-label="Pilih contoh acara" class="pt-segmented w-full shrink-0 sm:w-auto">
                <button
                  type="button"
                  aria-pressed={demoKey === 'futsal'}
                  class="pt-seg-btn flex-1 sm:flex-initial text-xs"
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
                  class="pt-seg-btn flex-1 sm:flex-initial text-xs"
                  onclick={() => {
                    demoKey = 'vila';
                    demoPlayers = 10;
                  }}
                >
                  Acara Vila
                </button>
              </div>
            </div>
            <p class="text-xs text-base-content/70 truncate">{demoScenario.subtitle}</p>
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
          <div class="pt-specimen-strip" aria-label="Hasil perhitungan simulasi" aria-live="polite">
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Per Orang</span>
              <strong class="num text-sm font-bold text-primary sm:text-base">
                {formatRupiah(demoScenario.perPerson)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Kas Grup</span>
              <strong class="num text-sm font-bold text-success sm:text-base">
                {demoScenario.kasDelta > 0 ? '+' : ''}{formatRupiah(demoScenario.kasDelta)}
              </strong>
            </div>
            <div class="pt-specimen-cell">
              <span class="text-[11px] font-medium text-base-content/70">Pembulatan</span>
              <strong class="num text-sm font-bold text-base-content sm:text-base">
                Rp {demoScenario.rounding.toLocaleString('id-ID')}
              </strong>
            </div>
          </div>

          <!-- Header kolom ringkas -->
          <div class="flex items-center justify-between border-b border-base-300/70 bg-base-200/25 px-4 py-1.5 text-[11px] font-semibold text-base-content/70 sm:px-5">
            <span>Peserta</span>
            <span>Status &amp; Nominal</span>
          </div>

          <!-- Daftar ringkas settlement (flat rows, hairline dividers) -->
          <div class="divide-y divide-base-300/70">
            {#each demoScenario.rows as row}
              <div class="flex items-center justify-between gap-2 px-4 py-3 text-xs sm:px-5">
                <div class="min-w-0">
                  <p class="truncate font-semibold text-base-content">{row.name}</p>
                  <p class="truncate text-[11px] text-base-content/70">{row.note}</p>
                </div>
                <div class="flex shrink-0 flex-col-reverse items-end gap-1 sm:flex-row sm:items-center sm:gap-2">
                  {#if row.status === 'credit'}
                    <span class="badge badge-success badge-soft badge-xs whitespace-nowrap gap-1">
                      <Icon name="wallet" size={11} />
                      Perlu Diganti
                    </span>
                  {:else if row.status === 'paid'}
                    <span class="badge badge-success badge-soft badge-xs whitespace-nowrap gap-1">
                      <Icon name="check" size={11} />
                      Lunas
                    </span>
                  {:else if row.status === 'partial'}
                    <span class="badge badge-info badge-soft badge-xs whitespace-nowrap gap-1">
                      <Icon name="clock" size={11} />
                      Cicilan
                    </span>
                  {:else}
                    <span class="badge badge-warning badge-soft badge-xs whitespace-nowrap gap-1">
                      <Icon name="circle-dot" size={11} />
                      Menunggu
                    </span>
                  {/if}
                  {#if row.status === 'credit' && row.creditAmount > 0}
                    <span class="num text-right font-bold text-success sm:min-w-[6.25rem]">
                      +{formatRupiah(row.creditAmount)}
                    </span>
                  {:else}
                    <span class="num text-right font-bold text-base-content sm:min-w-[6.25rem]">
                      {row.due > 0 ? formatRupiah(row.due) : 'Rp 0'}
                    </span>
                  {/if}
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
          Kirim satu tautan ke grup WhatsApp. Teman melihat nominal tagihan, rincian biaya, dan rekening tujuan tanpa menampilkan nomor WA atau email anggota lain.
        </dd>
      </div>
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="wallet" size={16} class="text-primary shrink-0" />
          <span>Kas &amp; Talangan Tercatat Jelas</span>
        </dt>
        <dd class="text-sm leading-relaxed text-base-content/70">
          Catat siapa yang nombok duluan, berapa uang yang terkumpul di bendahara, dan berapa saldo kas grup. Semuanya tercatat rapi, sampai ke rupiah terakhir.
        </dd>
      </div>
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="check-circle" size={16} class="text-primary shrink-0" />
          <span>Transfer Langsung, Pembayaran Terpantau</span>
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

    {#if groupsError}
      <div role="alert" class="alert alert-warning alert-soft flex flex-wrap items-center justify-between gap-3 text-sm">
        <div class="flex items-center gap-2">
          <Icon name="alert" size={16} />
          <span>{groupsError}</span>
        </div>
        <button
          type="button"
          class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
          disabled={retryingGroups}
          onclick={retryLoadGroups}
        >
          {retryingGroups ? 'Memuat…' : 'Coba Lagi'}
        </button>
      </div>
    {/if}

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

      {#if groups.length === 0 && !groupsError}
        <div class="pt-inset-group border-dashed p-6 text-center">
          <p class="font-semibold text-sm text-base-content">Belum ada grup yang dibuat</p>
          <p class="mt-1 text-xs text-base-content/70">
            Isi formulir di bawah untuk memulai grup rutin atau acara patungan pertama Anda.
          </p>
        </div>
      {:else if groups.length > 0 && filteredGroups.length === 0}
        <div class="pt-inset-group flex flex-col items-center gap-3 p-6 text-center" aria-live="polite">
          <p class="text-sm text-base-content/75">
            Tidak ada grup yang cocok dengan pencarian "{groupSearch}".
          </p>
          <button
            type="button"
            class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
            onclick={() => (groupSearch = '')}
          >
            Hapus Pencarian
          </button>
        </div>
      {:else if filteredGroups.length > 0}
        <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70" aria-live="polite">
          {#each filteredGroups as g (g.id)}
            {@const acctCount = g.payment_instructions?.accounts?.length ?? 0}
            <button
              type="button"
              class="pt-row-interactive flex min-h-16 w-full items-center justify-between gap-3 px-4 py-4 text-left sm:px-5"
              onclick={() => onNavigate(`/g/${g.id}`)}
            >
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <span class="font-display text-base font-bold text-base-content truncate">{g.name}</span>
                  {#if g.status !== 'active'}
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
                  {#if g.status === 'active' && acctCount === 0}
                    <span class="badge badge-warning badge-soft badge-xs gap-1">
                      <Icon name="wallet" size={10} />
                      Rekening belum diatur
                    </span>
                  {/if}
                </div>
                <p class="mt-1 text-xs text-base-content/70">
                  {formatTemplateLabel(g.template)} · Pembulatan
                  <span class="num font-medium text-base-content/85">Rp {g.rounding_unit.toLocaleString('id-ID')}</span>
                  {#if acctCount > 0}
                    · {acctCount} rekening siap
                  {:else if g.status === 'active'}
                    · Tambah rekening agar peserta mudah transfer
                  {/if}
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
    {#if groups.length === 0 && !groupsError}
      <div class="pt-inset-group">
        {@render createGroupForm(false)}
      </div>
    {:else if groups.length > 0}
      <p class="hidden text-xs text-base-content/70 sm:block">
        Pintasan keyboard: tekan <kbd class="kbd kbd-xs">N</kbd> kapan saja untuk membuat grup atau acara baru.
      </p>
    {/if}

    <!-- Fluid Sheet Buat Grup / Acara Baru untuk Returning Host -->
    <Modal open={showCreateSheet} label="Buat grup atau acara baru" onClose={() => (showCreateSheet = false)}>
      {@render createGroupForm(true)}
    </Modal>
  </section>
{/if}
