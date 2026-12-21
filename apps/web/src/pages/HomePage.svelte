<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    applyRupiahInput,
    combineLocalDateTimeToIso,
    formatDateTimeId,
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
  import LandingView from '../components/LandingView.svelte';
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
    onOpenReminders?: () => void;
  }

  let {
    me,
    groups,
    dashboard = null,
    viewMode = 'home',
    groupsError = null,
    onRefresh,
    onNavigate,
    onOpenReminders,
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
  // 1. HOST COMMAND CENTER (Beranda `/` & Grup Saya `/groups`)
  // =========================================================================
  let activeVideoModal = $state<'promo' | 'explainer' | null>(null);
  let videoModalError = $state(false);
  let hideVideoGuide = $state(
    typeof window !== 'undefined' && window.localStorage.getItem('petepete_hide_dash_video') === '1',
  );
  let showPikoModal = $state(false);

  function setVideoGuideHidden(next: boolean) {
    hideVideoGuide = next;
    try {
      window.localStorage.setItem('petepete_hide_dash_video', next ? '1' : '0');
    } catch {
      // Abaikan jika storage dibatasi
    }
  }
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
    class="pt-row-interactive flex min-h-18 w-full items-center justify-between gap-3 px-4 py-3.5 text-left sm:px-5"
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
        </div>
        <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-base-content/70">
          <span class="whitespace-nowrap">
            {formatTemplateLabel(g.template)}{#if g.member_count > 0}{' · '}<span class="num">{g.member_count} anggota</span>{/if}
          </span>
          {#if g.open_bills_count > 0}
            <span class="badge badge-warning badge-soft badge-xs font-semibold">
              {g.open_bills_count} tagihan terbuka
            </span>
          {:else if g.status === 'active' && acctCount === 0}
            <span class="badge badge-warning badge-soft badge-xs font-semibold">
              Atur rekening
            </span>
          {/if}
        </div>
      </div>
    </div>

    <div class="flex shrink-0 items-center gap-2.5">
      <div class="text-right">
        <span class="block text-[11px] font-medium text-base-content/65">Kas</span>
        <strong class="num block whitespace-nowrap text-xs font-bold sm:text-sm {g.kas_balance < 0 ? 'text-error' : 'text-success'}">
          {privacyStore.format(g.kas_balance)}
        </strong>
      </div>
      <Icon name="arrow-right" size={15} class="shrink-0 text-base-content/45" />
    </div>
  </button>
{/snippet}

{#if !me}
  <LandingView {onNavigate} />
{:else if viewMode === 'groups'}
  <!-- TAB GRUP SAYA (/groups) -->
  <section class="flex w-full min-w-0 flex-col gap-5 sm:gap-6">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="min-w-0">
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

    <div class="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
      <div class="w-full min-w-0 overflow-x-auto pb-0.5 sm:w-auto">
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
      </div>

      <label class="input min-h-11 flex items-center gap-2 rounded-xl bg-base-100 px-3 w-full sm:w-72">
        <Icon name="search" size={15} class="text-base-content/60 shrink-0" />
        <input
          type="search"
          class="grow min-w-0 bg-transparent text-sm outline-none"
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
  <section class="flex w-full flex-col gap-5 sm:gap-6">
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
          class="btn btn-primary min-h-11 rounded-xl px-4 text-sm font-semibold gap-2"
          title="Buat grup atau acara baru (pintasan keyboard: N)"
          onclick={openCreateSheet}
        >
          <Icon name="plus" size={16} />
          <span>Buat Grup</span>
          <kbd class="hidden sm:inline-flex items-center rounded bg-primary-content/20 px-1.5 py-0.5 font-mono text-[10px] font-bold text-primary-content">N</kbd>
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

    <!-- Hero Saldo Lintas Grup Aktif + Piko (Flush 3-Metric Ledger Bar) -->
    <HeroSaldoCard
      title="Total Saldo Kas Grup"
      subtitle={`${dashboard?.totals.active_groups_count ?? activeGroups.length} grup aktif${
        (dashboard?.totals.archived_groups_count ?? 0) > 0
          ? ` · ${dashboard?.totals.archived_groups_count} diarsipkan`
          : ''
      }`}
      kasBalance={dashboard?.totals.kas_balance ?? 0}
      treasuryBalance={dashboard?.totals.treasury_balance ?? 0}
      totalToReimburse={dashboard?.totals.total_to_reimburse ?? 0}
      totalOpenBills={dashboard?.totals.total_open_bills ?? 0}
      openBillsCount={dashboard?.totals.open_bills_count ?? 0}
      onAskPiko={() => (showPikoModal = true)}
      onClickKas={() => onNavigate('/kas')}
      onClickTreasury={() => onNavigate('/kas')}
      onClickReimburse={() => onNavigate('/kas')}
      onClickOpenBills={() => {
        if ((dashboard?.totals.overdue_reminders_count ?? 0) > 0 && onOpenReminders) {
          onOpenReminders();
        } else {
          onNavigate('/groups');
        }
      }}
    />

    <!-- Actionable H+1 Overdue Reminder Strip (muncul otomatis saat ada tagihan > 24 jam) -->
    {#if (dashboard?.totals.overdue_reminders_count ?? 0) > 0 && onOpenReminders}
      <div class="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-warning/35 bg-warning/10 px-4 py-3 sm:px-5">
        <div class="flex min-w-0 items-center gap-3">
          <span class="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-warning/20 text-warning">
            <Icon name="bell" size={18} />
          </span>
          <div class="min-w-0">
            <p class="text-sm font-bold text-base-content">
              {dashboard?.totals.overdue_reminders_count} tagihan menunggu lebih dari 24 jam
            </p>
            <p class="text-xs text-base-content/75">
              Kirim pengingat WhatsApp personal beserta tautan tagihan tanpa login.
            </p>
          </div>
        </div>
        <button
          type="button"
          class="btn btn-outline btn-sm min-h-11 rounded-xl border-warning/50 bg-base-100 px-4 text-xs font-bold text-base-content hover:bg-base-200 gap-1.5"
          onclick={onOpenReminders}
        >
          <Icon name="message" size={14} class="text-success" />
          <span>Ingatkan via WA</span>
        </button>
      </div>
    {/if}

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
        <div class="flex flex-col gap-2.5 lg:col-span-7">
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-base font-bold text-base-content">
              Grup Saya ({activeGroups.length})
            </h2>
            <button
              type="button"
              class="btn btn-ghost btn-sm min-h-11 rounded-xl px-3 text-xs font-semibold text-primary gap-1"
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
        <div class="flex flex-col gap-2.5 lg:col-span-5">
          <div class="flex items-center justify-between gap-2">
            <h2 class="text-base font-bold text-base-content">Aktivitas Terbaru</h2>
            <button
              type="button"
              class="btn btn-ghost btn-sm min-h-11 rounded-xl px-3 text-xs font-semibold text-primary gap-1"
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
                  class="pt-row-interactive flex min-h-15 w-full items-center justify-between gap-3 px-4 py-3 text-left"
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
                    class="num shrink-0 whitespace-nowrap text-xs font-bold {item.direction === 'in'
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
    {/if}

    <!-- Panduan Video v2 Ringkas & Dapat Dilipat (Operate Mode: Restrained, Zero Eyebrow, Zero Nested Cards) -->
    {#if hideVideoGuide}
      <div class="flex items-center justify-end">
        <button
          type="button"
          class="btn btn-ghost btn-sm min-h-11 rounded-xl px-3 text-xs font-medium text-base-content/70 hover:text-base-content gap-1.5"
          onclick={() => setVideoGuideHidden(false)}
        >
          <Icon name="eye" size={14} />
          <span>Tampilkan panduan video v2</span>
        </button>
      </div>
    {:else}
      <div class="pt-inset-group overflow-hidden">
        <div class="flex flex-col sm:flex-row sm:items-stretch">
          <button
            type="button"
            class="group relative aspect-video w-full shrink-0 overflow-hidden bg-base-200 sm:aspect-video sm:w-64 sm:border-r sm:border-base-300/70"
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
              decoding="async"
              class="h-full w-full object-cover transition-transform duration-300 group-hover:scale-[1.03]"
            />
            <span class="absolute inset-0 flex items-center justify-center bg-black/20 transition-colors group-hover:bg-black/30">
              <span class="flex h-12 w-12 items-center justify-center rounded-full bg-secondary text-secondary-content shadow-md transition-transform group-hover:scale-105">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                  <path d="M8 5.14v13.72a1 1 0 0 0 1.53.85l11-6.86a1 1 0 0 0 0-1.7l-11-6.86A1 1 0 0 0 8 5.14z" />
                </svg>
              </span>
            </span>
          </button>

          <div class="flex min-w-0 flex-1 flex-col justify-between gap-3 p-4 sm:px-5">
            <div class="flex items-start justify-between gap-2">
              <div class="min-w-0">
                <div class="flex flex-wrap items-center gap-2">
                  <h2 class="font-display text-sm font-bold text-base-content sm:text-base">
                    Panduan Video: Patungan Mini Soccer &amp; Buku Kas
                  </h2>
                  <span class="badge badge-secondary badge-soft badge-xs font-semibold">1 Menit</span>
                </div>
                <p class="mt-1 text-xs leading-relaxed text-base-content/70">
                  Alur lengkap RSVP, hapus tamu batal, tarif tetap, geser lunas, sampai impor Google Sheet.
                </p>
              </div>
              <button
                type="button"
                class="btn btn-ghost btn-sm h-11 min-h-11 w-11 min-w-11 shrink-0 rounded-xl p-0 text-base-content/60 hover:text-base-content"
                aria-label="Sembunyikan panduan video"
                title="Sembunyikan panduan video"
                onclick={() => setVideoGuideHidden(true)}
              >
                <Icon name="x" size={16} />
              </button>
            </div>

            <div class="flex flex-wrap items-center gap-2">
              <button
                type="button"
                class="btn btn-secondary btn-outline btn-sm min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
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
                class="btn btn-ghost btn-sm min-h-11 rounded-xl border border-base-300 px-4 text-xs font-semibold text-base-content/85 hover:bg-base-200"
                onclick={() => {
                  videoModalError = false;
                  activeVideoModal = 'promo';
                }}
              >
                Video Promo (33 Detik)
              </button>
            </div>
          </div>
        </div>
      </div>
    {/if}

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
