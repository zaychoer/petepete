<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    applyRupiahInput,
    combineLocalDateTimeToIso,
    formatDateTimeId,
    formatRupiah,
    parseRupiahInput,
    type CreateGroupResponse,
    type DashboardGroupSummary,
    type DashboardPayload,
    type GroupSummary,
    type MeProfile,
  } from '../lib/api';
  import { privacyStore } from '../lib/privacy.svelte';
  import { paginateItems } from '../lib/pagination';
  import GroupCategoryIcon from '../components/GroupCategoryIcon.svelte';
  import HeroSaldoCard from '../components/HeroSaldoCard.svelte';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import TanyaPikoModal from '../components/TanyaPikoModal.svelte';

  interface Props {
    me: MeProfile | null;
    groups: GroupSummary[];
    dashboard?: DashboardPayload | null;
    viewMode?: 'home' | 'groups';
    groupsError?: string | null;
    onRefresh: () => Promise<void>;
    onNavigate: (path: string) => void;
  }

  let {
    me,
    groups,
    dashboard = null,
    viewMode = 'home',
    groupsError = null,
    onRefresh,
    onNavigate,
  }: Props = $props();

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

  // =========================================================================
  // 1. DEMO INTERAKTIF BARENG PIKO (Landing Page !me, 3 skenario + ?demo=)
  // =========================================================================
  type DemoKey = 'minisoccer' | 'futsal' | 'vila';
  type DemoCalcMode = 'flat' | 'equal';

  let demoKey = $state<DemoKey>('minisoccer');
  let demoCalcMode = $state<DemoCalcMode>('flat');
  let demoPlayers = $state(14);
  let demoShowWa = $state(false);
  let demoInteracted = $state(false);
  let activeVideoModal = $state<'promo' | 'explainer' | null>(null);
  let landingPlayExplainer = $state(false);
  let landingPlayPromo = $state(false);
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
        subtitle: 'Sewa Lapangan + Air Mineral Rp 650.000 · Penalang: Raka',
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
    const partialPaid = Math.max(
      1_000,
      Math.floor((perPerson * 0.5) / 1_000) * 1_000,
    );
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
      ``,
      `Cek rincian & rekening tujuan tanpa login:`,
      `https://petepete.zaycho.id/share/contoh`,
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
      return 'Beres! Tinggal salin dan kirim pesan WhatsApp di bawah. Teman-teman langsung lihat tagihannya tanpa login.';
    }
    if (demoInteracted) {
      return `Dengan ${demoPlayers} peserta (${demoCalcMode === 'flat' ? 'Tarif Tetap' : 'Bagi Rata'}), per orang ${formatRupiah(demoScenario.perPerson)} dan ${demoScenario.payer} tinggal terima ganti ${formatRupiah(demoScenario.reimbursePayer)}.`;
    }
    return 'Hai, aku Piko! Coba ubah jumlah pemain atau pilih acara di bawah untuk lihat hitungan patungan otomatis.';
  });

  function jumpToDemo() {
    if (typeof document === 'undefined') return;
    const el = document.getElementById('demo-specimen');
    el?.scrollIntoView({ behavior: 'smooth', block: 'center' });
    const plusBtn = el?.querySelector<HTMLButtonElement>('button[aria-label="Tambah peserta"]');
    plusBtn?.focus({ preventScroll: true });
  }

  // =========================================================================
  // 2. HOST COMMAND CENTER (Beranda `/` & Grup Saya `/groups`)
  // =========================================================================
  let showPikoModal = $state(false);
  let showCreateSheet = $state(false);
  let retryingGroups = $state(false);
  let groupSearch = $state('');
  let groupFilterTab = $state<'active' | 'recurring' | 'one_off' | 'archived'>('active');
  let groupsPage = $state(1);
  let groupsPageSize = $state(10);

  const richGroups = $derived<DashboardGroupSummary[]>(
    dashboard?.groups ??
      groups.map((g) => ({
        ...g,
        member_count: 0,
        active_schedules_count: 0,
        open_bills_count: 0,
        open_bills_remaining: 0,
        kas_balance: 0,
        treasury_balance: 0,
        total_to_reimburse: 0,
      })),
  );

  const activeGroups = $derived(richGroups.filter((g) => g.status === 'active'));
  const archivedGroupsCount = $derived(richGroups.filter((g) => g.status !== 'active').length);

  const filteredGroups = $derived.by(() => {
    const q = groupSearch.trim().toLowerCase();
    return richGroups.filter((g) => {
      if (groupFilterTab === 'active' && g.status !== 'active') return false;
      if (groupFilterTab === 'archived' && g.status === 'active') return false;
      if (groupFilterTab === 'recurring' && (g.status !== 'active' || g.template === 'liburan')) return false;
      if (groupFilterTab === 'one_off' && (g.status !== 'active' || g.template !== 'liburan')) return false;
      if (!q) return true;
      return (
        g.name.toLowerCase().includes(q) ||
        formatTemplateLabel(g.template).toLowerCase().includes(q)
      );
    });
  });

  const pagedGroups = $derived(paginateItems(filteredGroups, groupsPage, groupsPageSize));
  const recentActivity = $derived((dashboard?.recent_activity ?? []).slice(0, 6));

  async function retryLoadGroups() {
    retryingGroups = true;
    try {
      await onRefresh();
    } finally {
      retryingGroups = false;
    }
  }

  // =========================================================================
  // 3. FORM ONBOARDING HOST (PP-GRP-01)
  // =========================================================================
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
    if (typeof window !== 'undefined') {
      const demoParam = new URLSearchParams(window.location.search).get('demo')?.toLowerCase();
      if (demoParam === 'minisoccer' || demoParam === 'futsal' || demoParam === 'vila') {
        selectDemoPreset(demoParam, false);
      }
    }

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

{#snippet groupRow(g: DashboardGroupSummary)}
  {@const acctCount = g.payment_instructions?.accounts?.length ?? 0}
  <button
    type="button"
    class="pt-row-interactive flex min-h-16 w-full items-center justify-between gap-3 px-4 py-3.5 text-left sm:px-5"
    onclick={() => onNavigate(`/g/${g.id}`)}
  >
    <div class="flex min-w-0 items-center gap-3">
      <GroupCategoryIcon template={g.template} />
      <div class="min-w-0">
        <div class="flex flex-wrap items-center gap-1.5">
          <span class="font-display text-sm font-bold text-base-content truncate sm:text-base">{g.name}</span>
          {#if g.status !== 'active'}
            <span class="badge badge-neutral badge-soft badge-xs gap-1">
              <Icon name="archive" size={10} />
              Diarsipkan
            </span>
          {/if}
          {#if g.plan === 'pro'}
            <span class="pt-gold-badge inline-flex items-center gap-1 rounded-full px-2 py-0.5 text-[10px]">
              <Icon name="star" size={10} />
              Pro
            </span>
          {/if}
          {#if g.open_bills_count > 0}
            <span class="badge badge-warning badge-soft badge-xs">
              {g.open_bills_count} tagihan terbuka
            </span>
          {:else if g.status === 'active' && acctCount === 0}
            <span class="badge badge-warning badge-soft badge-xs">
              Atur rekening
            </span>
          {/if}
        </div>
        <p class="mt-0.5 truncate text-xs text-base-content/70">
          {formatTemplateLabel(g.template)}
          {#if g.member_count > 0}
            · {g.member_count} anggota
          {/if}
          · Kas <span class="num font-semibold {g.kas_balance < 0 ? 'text-error' : 'text-success'}">{privacyStore.format(g.kas_balance)}</span>
        </p>
      </div>
    </div>
    <Icon name="arrow-right" size={16} class="shrink-0 text-primary" />
  </button>
{/snippet}

{#if !me}
  <!-- LANDING PAGE v2: Demo Interaktif Bareng Piko -->
  <section class="flex flex-col gap-8 py-4 lg:gap-10 lg:py-8">
    <div class="grid grid-cols-1 items-start gap-8 lg:grid-cols-12">
      <div class="flex flex-col gap-5 lg:col-span-5 lg:pt-4">
        <span class="inline-flex w-fit items-center gap-2 rounded-full border border-base-300 bg-base-100 px-3 py-1 text-xs font-semibold text-secondary">
          <img src="/brand/logo.webp" alt="" width="18" height="18" class="h-4.5 w-4.5 object-contain" />
          <span>Gratis untuk grup rutin &amp; acara bareng</span>
        </span>

        <h1 class="text-3xl font-extrabold leading-[1.1] text-base-content sm:text-4xl lg:text-[2.65rem]">
          Patungan bareng, urusan uang nggak perlu ribet.
        </h1>
        <p class="max-w-[52ch] text-base leading-relaxed text-base-content/75">
          Ada yang nalangin lapangan, sewa vila, atau konsumsi acara? Catat semuanya di petepete. Bagi tagihan per orang, pantau siapa yang sudah lunas atau masih nyicil, lalu kirim link ke WhatsApp. Teman langsung cek tagihan dan rekening tanpa login.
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
            class="btn btn-secondary btn-outline min-h-12 rounded-xl px-5 text-sm font-semibold gap-2"
            onclick={() => {
              videoModalError = false;
              activeVideoModal = 'promo';
            }}
          >
            <Icon name="eye" size={16} />
            <span>Tonton Video Promo</span>
          </button>
          <button
            type="button"
            class="btn btn-ghost min-h-11 rounded-xl px-4 text-xs font-semibold lg:hidden"
            onclick={jumpToDemo}
          >
            Coba Simulasi Piko
          </button>
        </div>

        <p class="text-xs leading-relaxed text-base-content/70">
          Masuk cepat lewat Google atau Kode Email · Buku Kas 3-Akun transparan · Peserta bebas tanpa akun.
        </p>
      </div>

      <!-- Demo Interaktif Bareng Piko (3 Skenario + WA Preview) -->
      <div id="demo-specimen" class="lg:col-span-7">
        <div class="pt-inset-group overflow-hidden">
          <!-- Banner Piko Dinamis -->
          <div class="pt-piko-banner m-3.5 mb-0 flex items-center gap-3.5 p-3.5 sm:m-4 sm:mb-0">
            <img
              src={demoPikoImg}
              alt="Maskot Piko"
              width="64"
              height="64"
              class="h-16 w-16 shrink-0 object-contain transition-transform duration-200"
              decoding="async"
            />
            <div class="min-w-0">
              <p class="font-display text-xs font-bold uppercase tracking-wide text-secondary">
                Simulasi Bareng Piko
              </p>
              <p class="mt-0.5 text-xs leading-relaxed text-base-content/90">
                {demoPikoSpeech}
              </p>
            </div>
          </div>

          <!-- Header Skenario + 3 Preset -->
          <div class="flex flex-col gap-2.5 px-4 py-3.5 sm:px-5">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <p class="font-display text-base font-bold text-base-content truncate">{demoScenario.title}</p>
              <div role="group" aria-label="Pilih skenario contoh" class="pt-segmented w-full sm:w-auto">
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

          <!-- Kontrol Jumlah Peserta + Mode Tarif Tetap / Bagi Rata -->
          <div class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300/70 bg-base-200/45 px-4 py-2.5 sm:px-5">
            <div class="flex items-center gap-2">
              <span class="text-xs font-medium text-base-content/85">
                Peserta: <strong class="num text-sm text-base-content">{demoPlayers} orang</strong>
              </span>
              <button
                type="button"
                class="btn btn-outline h-10 min-h-10 w-10 min-w-10 rounded-xl p-0"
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
                class="btn btn-outline h-10 min-h-10 w-10 min-w-10 rounded-xl p-0"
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

          <!-- Strip 3 Metrik Utama -->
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

          <!-- Daftar Ringkas atau Preview Pesan WA -->
          {#if demoShowWa}
            <div class="bg-base-200/40 p-4 sm:p-5">
              <div class="rounded-2xl border border-success/30 bg-base-100 p-4 shadow-xs">
                <div class="flex items-center justify-between gap-2 pb-2 border-b border-base-300/60">
                  <span class="inline-flex items-center gap-1.5 text-xs font-bold text-success">
                    <Icon name="message" size={14} />
                    <span>Pratinjau Pesan WhatsApp</span>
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

          <div class="flex flex-wrap items-center justify-between gap-3 border-t border-base-300/70 bg-base-200/35 px-4 py-3 sm:px-5">
            <p class="text-xs text-base-content/70">
              {#if demoScenario.extraCount > 0}
                +{demoScenario.extraCount} peserta lainnya tercatat rapi.
              {:else}
                Total patungan &amp; saldo kas selalu cocok sampai Rp 0.
              {/if}
            </p>
            <button
              type="button"
              class="btn btn-secondary btn-sm min-h-10 rounded-full px-4 text-xs font-bold gap-1.5"
              onclick={() => (demoShowWa = !demoShowWa)}
            >
              <Icon name="message" size={14} />
              <span>{demoShowWa ? 'Kembali ke Rincian' : 'Lihat Contoh Pesan WA'}</span>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- 3 Pilar Keunggulan -->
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
          Catat siapa yang nombok duluan, berapa uang yang terkumpul di bendahara, dan berapa saldo kas grup. Semuanya tercatat rapi sampai ke rupiah terakhir.
        </dd>
      </div>
      <div class="flex flex-col gap-1.5">
        <dt class="flex items-center gap-2 font-display text-sm font-bold text-base-content">
          <Icon name="check-circle" size={16} class="text-primary shrink-0" />
          <span>Transfer Langsung, Impor Sheet Mudah</span>
        </dt>
        <dd class="text-sm leading-relaxed text-base-content/70">
          Peserta transfer langsung ke rekening atau QRIS Anda tanpa potongan admin. Punya riwayat kas di Google Sheet? Tinggal tempel ke Tabel Kas.
        </dd>
      </div>
    </dl>
    <!-- Showcase Video v2: Tutorial Mini Soccer & Promo Bareng Piko -->
    <div class="flex flex-col gap-4 border-t border-base-300/80 pt-7">
      <div class="flex flex-wrap items-end justify-between gap-2">
        <div>
          <span class="text-xs font-bold uppercase tracking-wide text-primary">Video petepete v2</span>
          <h2 class="font-display mt-0.5 text-xl font-extrabold text-base-content sm:text-2xl">
            Lihat alur patungan dalam 1 menit
          </h2>
        </div>
        <p class="text-xs text-base-content/70">
          Klik untuk memutar langsung · Video dimuat hanya saat diputar
        </p>
      </div>

      <div class="grid grid-cols-1 gap-5 lg:grid-cols-12">
        <!-- Video Tutorial Mini Soccer v2 (16:9) -->
        <div class="pt-inset-group overflow-hidden flex flex-col lg:col-span-8">
          <div class="relative aspect-video w-full bg-black overflow-hidden">
            {#if landingPlayExplainer}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video
                src="/media/explainer-minisoccer-v2.mp4?v=2"
                poster="/media/explainer-minisoccer-v2-poster.webp"
                controls
                autoplay
                playsinline
                preload="metadata"
                class="h-full w-full object-contain"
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
                  loading="lazy"
                  decoding="async"
                  class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.02]"
                />
                <span class="absolute inset-0 flex items-center justify-center bg-black/25 transition-colors group-hover:bg-black/35">
                  <span class="flex h-16 w-16 items-center justify-center rounded-full bg-primary text-primary-content shadow-lg transition-transform group-hover:scale-105">
                    <svg width="24" height="24" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                      <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
                    </svg>
                  </span>
                </span>
                <span class="absolute left-3 top-3 rounded-full bg-base-100/95 px-3 py-1 text-[11px] font-bold text-secondary shadow-xs">
                  Tutorial Mini Soccer · 1 Menit
                </span>
              </button>
            {/if}
          </div>
          <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-3.5 sm:px-5">
            <div class="min-w-0">
              <p class="font-display text-sm font-bold text-base-content">
                Tutorial Mini Soccer: RSVP sampai Buku Kas &amp; Google Sheet
              </p>
              <p class="mt-0.5 text-xs text-base-content/70">
                Absen 14 pemain, hapus tamu batal, tarif tetap Rp 50rb, geser lunas, dan Buku Kas 3-Akun.
              </p>
            </div>
            {#if !landingPlayExplainer}
              <button
                type="button"
                class="btn btn-primary btn-sm min-h-10 rounded-full px-4 text-xs font-bold shrink-0"
                onclick={() => (landingPlayExplainer = true)}
              >
                Putar Video
              </button>
            {/if}
          </div>
        </div>

        <!-- Video Promo Bareng Piko v2 (9:16) -->
        <div class="pt-inset-group overflow-hidden flex flex-col lg:col-span-4">
          <div class="relative aspect-video lg:aspect-[9/12] w-full bg-black overflow-hidden flex-1">
            {#if landingPlayPromo}
              <!-- svelte-ignore a11y_media_has_caption -->
              <video
                src="/media/promo-piko-v2.mp4?v=2"
                poster="/media/promo-piko-v2-poster.webp"
                controls
                autoplay
                playsinline
                preload="metadata"
                class="h-full w-full object-contain"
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
                  loading="lazy"
                  decoding="async"
                  class="h-full w-full object-cover object-center transition-transform duration-300 group-hover:scale-[1.02]"
                />
                <span class="absolute inset-0 flex items-center justify-center bg-black/25 transition-colors group-hover:bg-black/35">
                  <span class="flex h-14 w-14 items-center justify-center rounded-full bg-secondary text-secondary-content shadow-lg transition-transform group-hover:scale-105">
                    <svg width="22" height="22" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                      <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
                    </svg>
                  </span>
                </span>
                <span class="absolute left-3 top-3 rounded-full bg-base-100/95 px-3 py-1 text-[11px] font-bold text-primary shadow-xs">
                  Promo · 33 Detik
                </span>
              </button>
            {/if}
          </div>
          <div class="flex items-center justify-between gap-2 px-4 py-3.5">
            <div class="min-w-0">
              <p class="font-display text-sm font-bold text-base-content">Kenalan bareng Piko</p>
              <p class="mt-0.5 text-xs text-base-content/70">Versi singkat 9:16 siap bagikan.</p>
            </div>
            {#if !landingPlayPromo}
              <button
                type="button"
                class="btn btn-secondary btn-sm min-h-10 rounded-full px-4 text-xs font-bold shrink-0"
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

  <!-- Modal Lazy-Load Video v2 (Landing Page) -->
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
          Video sedang dimuat atau koneksi sedang lambat. Kamu juga bisa langsung coba Simulasi Bareng Piko di halaman utama!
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
{:else if viewMode === 'groups'}
  <!-- TAB GRUP SAYA (/groups) -->
  <section class="mx-auto flex w-full max-w-4xl flex-col gap-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div>
        <h1 class="text-2xl font-bold text-base-content">Grup Saya</h1>
        <p class="mt-0.5 text-sm text-base-content/70">
          Kelola semua grup rutin, acara sekali jalan, hingga arsip grup yang sudah selesai.
        </p>
      </div>
      <button
        type="button"
        class="btn btn-primary min-h-11 rounded-xl px-4 text-sm font-semibold gap-1.5"
        onclick={openCreateSheet}
      >
        <Icon name="plus" size={16} />
        <span>Buat Grup / Acara</span>
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-3">
      <div role="group" aria-label="Filter status grup" class="pt-segmented">
        <button
          type="button"
          aria-pressed={groupFilterTab === 'active'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            groupFilterTab = 'active';
            groupsPage = 1;
          }}
        >
          Aktif ({activeGroups.length})
        </button>
        <button
          type="button"
          aria-pressed={groupFilterTab === 'recurring'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            groupFilterTab = 'recurring';
            groupsPage = 1;
          }}
        >
          Rutin
        </button>
        <button
          type="button"
          aria-pressed={groupFilterTab === 'one_off'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            groupFilterTab = 'one_off';
            groupsPage = 1;
          }}
        >
          Sekali Jalan
        </button>
        <button
          type="button"
          aria-pressed={groupFilterTab === 'archived'}
          class="pt-seg-btn text-xs"
          onclick={() => {
            groupFilterTab = 'archived';
            groupsPage = 1;
          }}
        >
          Diarsipkan ({archivedGroupsCount})
        </button>
      </div>

      <label class="input min-h-11 flex items-center gap-2 rounded-xl bg-base-100 px-3 w-full sm:w-64">
        <Icon name="search" size={15} class="text-base-content/60 shrink-0" />
        <input
          type="search"
          class="grow bg-transparent text-sm outline-none"
          placeholder="Cari nama grup…"
          aria-label="Cari nama grup"
          bind:value={groupSearch}
          oninput={() => (groupsPage = 1)}
        />
      </label>
    </div>

    {#if filteredGroups.length === 0}
      <div class="pt-inset-group flex flex-col items-center gap-3 p-8 text-center">
        <img src="/brand/piko.webp" alt="Piko" width="68" height="68" class="h-17 w-17 object-contain" />
        <p class="text-sm font-semibold text-base-content">Belum ada grup di kategori ini</p>
        <p class="text-xs text-base-content/70">
          {groupSearch.trim()
            ? `Tidak ditemukan grup yang cocok dengan "${groupSearch}".`
            : 'Buat grup baru atau pindah filter di atas untuk melihat daftar grup lain.'}
        </p>
      </div>
    {:else}
      <div class="pt-inset-group overflow-hidden">
        <div class="pt-scroll-list divide-y divide-base-300/70">
          {#each pagedGroups.items as g (g.id)}
            {@render groupRow(g)}
          {/each}
        </div>
        <PaginationBar
          totalItems={filteredGroups.length}
          bind:page={groupsPage}
          bind:pageSize={groupsPageSize}
          itemLabel="grup"
        />
      </div>
    {/if}

    <Modal open={showCreateSheet} label="Buat grup atau acara baru" onClose={() => (showCreateSheet = false)}>
      {@render createGroupForm(true)}
    </Modal>
  </section>
{:else}
  <!-- TAB BERANDA HOST (/) -->
  <section class="mx-auto flex w-full max-w-5xl flex-col gap-6">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0">
        <h1 class="text-2xl font-bold text-base-content">Halo, {me.display_name}!</h1>
        <p class="mt-0.5 text-sm text-base-content/70">
          {richGroups.length > 0
            ? 'Ringkasan saldo kas, grup aktif, dan catatan pembayaran terbarumu.'
            : 'Buat grup rutin atau acara pertamamu untuk mulai mencatat patungan bareng Piko.'}
        </p>
      </div>
      {#if richGroups.length > 0}
        <button
          type="button"
          class="btn btn-primary min-h-11 rounded-xl px-4 text-sm font-semibold gap-1.5"
          onclick={openCreateSheet}
        >
          <Icon name="plus" size={16} />
          <span>Buat Grup</span>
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

    <!-- Hero Saldo Lintas Grup Aktif + Piko -->
    <HeroSaldoCard
      title="Total Saldo Kas Grup"
      subtitle={`${dashboard?.totals.active_groups_count ?? activeGroups.length} grup aktif${
        (dashboard?.totals.open_bills_count ?? 0) > 0
          ? ` · ${dashboard?.totals.open_bills_count} tagihan terbuka`
          : ''
      }`}
      kasBalance={dashboard?.totals.kas_balance ?? 0}
      treasuryBalance={dashboard?.totals.treasury_balance ?? 0}
      totalToReimburse={dashboard?.totals.total_to_reimburse ?? 0}
      onAskPiko={() => (showPikoModal = true)}
      onClickKas={() => onNavigate('/kas')}
      onClickTreasury={() => onNavigate('/kas')}
      onClickReimburse={() => onNavigate('/kas')}
    />

    {#if richGroups.length === 0 && !groupsError}
      <div class="pt-inset-group flex flex-col items-center gap-2 p-6 text-center">
        <img src="/brand/piko.webp" alt="Piko" width="72" height="72" class="h-18 w-18 object-contain" />
        <p class="font-display text-base font-bold text-base-content">Belum ada grup yang dibuat</p>
        <p class="max-w-md text-xs text-base-content/70">
          Isi formulir singkat di bawah untuk membuat grup olahraga rutin atau acara patungan pertamamu.
        </p>
      </div>
      <div class="pt-inset-group">
        {@render createGroupForm(false)}
      </div>
    {:else}
      <!-- Grid 2 Kolom: Grup Saya + Aktivitas Terbaru -->
      <div class="grid grid-cols-1 gap-6 lg:grid-cols-12">
        <!-- Kolom Kiri: Grup Saya -->
        <div class="flex flex-col gap-3 lg:col-span-7">
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-base font-bold text-base-content">
              Grup Saya ({activeGroups.length})
            </h2>
            <button
              type="button"
              class="btn btn-ghost btn-sm min-h-9 rounded-lg px-2.5 text-xs font-semibold text-primary gap-1"
              onclick={() => onNavigate('/groups')}
            >
              <span>Lihat semua</span>
              <Icon name="arrow-right" size={14} />
            </button>
          </div>

          {#if activeGroups.length === 0}
            <div class="pt-inset-group p-6 text-center text-xs text-base-content/70">
              Semua grupmu saat ini diarsipkan. Buka <button type="button" class="link text-primary font-semibold" onclick={() => onNavigate('/groups')}>Grup Saya</button> untuk melihat arsip atau buat grup baru.
            </div>
          {:else}
            <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
              {#each activeGroups.slice(0, 5) as g (g.id)}
                {@render groupRow(g)}
              {/each}
            </div>
          {/if}
        </div>

        <!-- Kolom Kanan: Aktivitas Terbaru -->
        <div class="flex flex-col gap-3 lg:col-span-5">
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-base font-bold text-base-content">Aktivitas Terbaru</h2>
            <button
              type="button"
              class="btn btn-ghost btn-sm min-h-9 rounded-lg px-2.5 text-xs font-semibold text-primary gap-1"
              onclick={() => onNavigate('/activity')}
            >
              <span>Lihat semua</span>
              <Icon name="arrow-right" size={14} />
            </button>
          </div>

          {#if recentActivity.length === 0}
            <div class="pt-inset-group p-6 text-center text-xs text-base-content/70">
              Belum ada transaksi terbaru. Pembayaran dan catatan kas akan otomatis muncul di sini.
            </div>
          {:else}
            <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
              {#each recentActivity as item (item.id)}
                <button
                  type="button"
                  class="pt-row-interactive flex w-full items-center justify-between gap-3 px-4 py-3 text-left"
                  onclick={() => onNavigate(`/g/${item.group_id}?tab=ledger`)}
                >
                  <div class="flex min-w-0 items-center gap-2.5">
                    <span
                      class="flex h-9 w-9 shrink-0 items-center justify-center rounded-full {item.direction === 'in'
                        ? 'bg-success/15 text-success'
                        : item.direction === 'out'
                          ? 'bg-primary/15 text-primary'
                          : 'bg-base-300/60 text-base-content/75'}"
                    >
                      <Icon
                        name={item.direction === 'in'
                          ? 'arrow-down-left'
                          : item.direction === 'out'
                            ? 'arrow-up-right'
                            : 'receipt'}
                        size={15}
                      />
                    </span>
                    <div class="min-w-0">
                      <p class="truncate text-xs font-semibold text-base-content {item.is_reversed ? 'line-through opacity-60' : ''}">
                        {item.summary_text}
                      </p>
                      <p class="mt-0.5 truncate text-[11px] text-base-content/65">
                        {item.group_name} · {formatDateTimeId(item.created_at)}
                      </p>
                    </div>
                  </div>
                  <span
                    class="num shrink-0 text-xs font-bold {item.direction === 'in'
                      ? 'text-success'
                      : item.direction === 'out'
                        ? 'text-primary'
                        : 'text-base-content'}"
                  >
                    {#if item.direction === 'in'}+{:else if item.direction === 'out'}-{/if}{privacyStore.format(item.amount_display)}
                  </span>
                </button>
              {/each}
            </div>
          {/if}
        </div>
      </div>

      <p class="hidden text-xs text-base-content/70 sm:block">
        Pintasan keyboard: tekan <kbd class="kbd kbd-xs">N</kbd> kapan saja untuk membuat grup atau acara baru.
      </p>
    {/if}

    <!-- Kartu Panduan Video v2 di Dashboard Beranda -->
    <div class="pt-inset-group overflow-hidden p-4 sm:p-5">
      <div class="flex flex-col gap-4 sm:flex-row sm:items-center">
        <button
          type="button"
          class="group relative aspect-video w-full shrink-0 overflow-hidden rounded-2xl border border-base-300 bg-black sm:w-60"
          aria-label="Putar Video Tutorial Mini Soccer v2"
          onclick={() => {
            videoModalError = false;
            activeVideoModal = 'explainer';
          }}
        >
          <img
            src="/media/explainer-minisoccer-v2-poster.webp"
            alt="Video Tutorial Mini Soccer petepete v2"
            width="480"
            height="270"
            loading="lazy"
            decoding="async"
            class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
          />
          <span class="absolute inset-0 flex items-center justify-center bg-black/25 transition-colors group-hover:bg-black/35">
            <span class="flex h-12 w-12 items-center justify-center rounded-full bg-primary text-primary-content shadow-md transition-transform group-hover:scale-105">
              <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
              </svg>
            </span>
          </span>
        </button>

        <div class="flex min-w-0 flex-1 flex-col gap-2">
          <div class="flex flex-wrap items-center gap-2">
            <span class="pt-gold-badge inline-flex items-center rounded-full px-2.5 py-0.5 text-[10px]">
              Video v2
            </span>
            <span class="text-xs font-medium text-base-content/65">Tutorial &amp; Promo</span>
          </div>
          <h2 class="font-display text-base font-bold text-base-content">
            Panduan Cepat Patungan Mini Soccer &amp; Buku Kas
          </h2>
          <p class="text-xs leading-relaxed text-base-content/75">
            Tonton alur lengkap RSVP, hapus tamu batal, tarif tetap, geser lunas, sampai impor Google Sheet dalam 1 menit.
          </p>
          <div class="flex flex-wrap items-center gap-2 pt-1">
            <button
              type="button"
              class="btn btn-primary btn-sm min-h-10 rounded-full px-4 text-xs font-bold gap-1.5"
              onclick={() => {
                videoModalError = false;
                activeVideoModal = 'explainer';
              }}
            >
              <Icon name="eye" size={14} />
              <span>Tutorial Mini Soccer (1 Menit)</span>
            </button>
            <button
              type="button"
              class="btn btn-secondary btn-outline btn-sm min-h-10 rounded-full px-4 text-xs font-semibold gap-1.5"
              onclick={() => {
                videoModalError = false;
                activeVideoModal = 'promo';
              }}
            >
              <span>Video Promo (33 Detik)</span>
            </button>
          </div>
        </div>
      </div>
    </div>

    <!-- Modal Pemutar Video v2 di Dashboard -->
    <Modal open={Boolean(activeVideoModal)} label="Video panduan petepete v2" onClose={() => (activeVideoModal = null)}>
      <div class="flex flex-col gap-3">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="font-display text-base font-bold text-base-content">
            {activeVideoModal === 'explainer'
              ? 'Tutorial Mini Soccer v2 (1 Menit)'
              : 'Video Promo petepete v2 (33 Detik)'}
          </h2>
          <div role="group" aria-label="Pilih video v2" class="pt-segmented">
            <button
              type="button"
              aria-pressed={activeVideoModal === 'explainer'}
              class="pt-seg-btn text-xs"
              onclick={() => {
                videoModalError = false;
                activeVideoModal = 'explainer';
              }}
            >
              Tutorial
            </button>
            <button
              type="button"
              aria-pressed={activeVideoModal === 'promo'}
              class="pt-seg-btn text-xs"
              onclick={() => {
                videoModalError = false;
                activeVideoModal = 'promo';
              }}
            >
              Promo
            </button>
          </div>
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
            Video sedang dimuat atau koneksi terganggu. Silakan coba lagi beberapa saat.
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
        </div>
      </div>
    </Modal>

    <Modal open={showCreateSheet} label="Buat grup atau acara baru" onClose={() => (showCreateSheet = false)}>
      {@render createGroupForm(true)}
    </Modal>

    <TanyaPikoModal
      open={showPikoModal}
      onClose={() => (showPikoModal = false)}
      contextLabel="Semua Grup Aktif"
      kasBalance={dashboard?.totals.kas_balance ?? 0}
      treasuryBalance={dashboard?.totals.treasury_balance ?? 0}
      totalToReimburse={dashboard?.totals.total_to_reimburse ?? 0}
      totalOpenBills={dashboard?.totals.total_open_bills ?? 0}
      shortcuts={[
        { label: 'Buat Grup Baru', icon: 'plus', onClick: openCreateSheet },
        { label: 'Buka Buku Kas', icon: 'wallet', onClick: () => onNavigate('/kas') },
      ]}
    />
  </section>
{/if}
