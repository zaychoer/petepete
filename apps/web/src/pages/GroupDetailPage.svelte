<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    formatWeight,
    newIdempotencyKey,
    parseRupiahInput,
    type CostTemplateItem,
    type GroupBalancesPayload,
    type GroupMetricsPayload,
    type GroupSummary,
    type LedgerHistoryPayload,
    type LedgerTxnItem,
    type MemberBalanceSummary,
    type MemberItem,
    type OverdueBillReminder,
    type PaymentAccountInfo,
    type ScheduleItem,
    type SessionListItem,
  } from '../lib/api';
  import {
    buildOverdueGroupReminderMessage,
    buildPersonalBillMessage,
    buildShareGroupMessage,
    buildWaUrl,
  } from '../lib/whatsapp';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';

  interface Props {
    groupId: string;
    onNavigate: (path: string) => void;
    onGroupsChanged: () => Promise<void>;
  }
  let { groupId, onNavigate, onGroupsChanged }: Props = $props();

  let tab = $state<'sessions' | 'ledger' | 'members' | 'schedules' | 'settings'>('sessions');
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let group = $state<GroupSummary | null>(null);
  let sessions = $state<SessionListItem[]>([]);
  let members = $state<MemberItem[]>([]);
  let schedules = $state<ScheduleItem[]>([]);
  let balances = $state<GroupBalancesPayload | null>(null);
  let reminders = $state<OverdueBillReminder[]>([]);
  let metrics = $state<GroupMetricsPayload | null>(null);
  let showRemindersDrawer = $state(false);
  let toastText = $state<string | null>(null);
  let ledgerItems = $state<LedgerTxnItem[]>([]);
  let ledgerNextCursor = $state<string | null>(null);
  let ledgerFilterMember = $state('');
  let ledgerFilterKind = $state('');
  let ledgerLoadingMore = $state(false);
  let ledgerMsg = $state<string | null>(null);
  let ledgerInfo = $state<string | null>(null);
  let ledgerErr = $state<string | null>(null);

  // Modal Pengeluaran Kas (PP-LDG-02)
  let showKasModal = $state(false);
  let kasAmount = $state('');
  let kasReason = $state('');
  let kasSaving = $state(false);

  // Modal Catat Penggantian Penalang (PP-PAY-03)
  let reimbTarget = $state<MemberBalanceSummary | null>(null);
  let reimbAmount = $state('');
  let reimbNotes = $state('');
  let reimbSaving = $state(false);

  // Modal Koreksi / Reversal Transaksi Ledger (PP-LDG-02)
  let reverseTarget = $state<LedgerTxnItem | null>(null);
  let reverseReason = $state('');
  let reversing = $state(false);

  // Form buat sesi baru (PP-SES-02)
  let newSessTitle = $state('');
  let newSessStart = $state(new Date().toISOString().slice(0, 10));
  let newSessEnd = $state('');
  let newSessBudget = $state('');
  let sessNotice = $state<string | null>(null);

  // Form tambah anggota/tamu (PP-GRP-02)
  let newMemberName = $state('');
  let newMemberPhone = $state('');
  let newMemberRole = $state<'member' | 'guest'>('member');
  let newMemberWeight = $state(100);
  let memberNotice = $state<string | null>(null);

  // Form jadwal rutin (PP-GRP-04)
  let scName = $state('');
  let scFreq = $state<'weekly' | 'biweekly' | 'monthly'>('weekly');
  let scDay = $state('TH');
  let scMonthDay = $state(1);
  let scTime = $state('20:00');
  let scLeadDays = $state(3);
  let scCostItems = $state<CostTemplateItem[]>([]);
  let tplCat = $state('Lapangan');
  let tplLabel = $state('');
  let tplPrice = $state('');
  let scheduleNotice = $state<string | null>(null);

  // Form pengaturan grup (PP-GRP-03)
  let editName = $state('');
  let editRounding = $state(1000);
  let editAccounts = $state<PaymentAccountInfo[]>([]);
  let editHostWa = $state('');
  let editNote = $state('');
  let settingsNotice = $state<string | null>(null);
  let settingsError = $state<string | null>(null);
  let copiedShare = $state(false);

  async function loadLedger(append = false) {
    const params = new URLSearchParams();
    if (ledgerFilterMember) params.set('member_id', ledgerFilterMember);
    if (ledgerFilterKind) params.set('kind', ledgerFilterKind);
    if (append && ledgerNextCursor) params.set('cursor', ledgerNextCursor);
    params.set('limit', '25');
    const qs = params.toString();
    const res = await apiRequest<LedgerHistoryPayload>(`/api/groups/${groupId}/ledger?${qs}`);
    if (append) {
      ledgerItems = [...ledgerItems, ...res.items];
    } else {
      ledgerItems = res.items;
    }
    ledgerNextCursor = res.next_cursor;
  }

  async function loadAll() {
    loading = true;
    loadError = null;
    try {
      const [g, ses, m, s, bal, ldg, rem, met] = await Promise.all([
        apiRequest<GroupSummary>(`/api/groups/${groupId}`),
        apiRequest<SessionListItem[]>(`/api/groups/${groupId}/sessions`),
        apiRequest<MemberItem[]>(`/api/groups/${groupId}/members`),
        apiRequest<ScheduleItem[]>(`/api/groups/${groupId}/schedules`),
        apiRequest<GroupBalancesPayload>(`/api/groups/${groupId}/balances`),
        apiRequest<LedgerHistoryPayload>(`/api/groups/${groupId}/ledger?limit=25`),
        apiRequest<OverdueBillReminder[]>(`/api/groups/${groupId}/reminders`),
        apiRequest<GroupMetricsPayload>(`/api/groups/${groupId}/metrics`),
      ]);
      group = g;
      sessions = ses;
      members = m;
      schedules = s;
      balances = bal;
      reminders = rem;
      metrics = met;
      ledgerItems = ldg.items;
      ledgerNextCursor = ldg.next_cursor;
      editName = g.name;
      editRounding = g.rounding_unit;
      editAccounts = g.payment_instructions?.accounts ? [...g.payment_instructions.accounts] : [];
      editHostWa = g.payment_instructions?.host_wa_opt_in ?? '';
      editNote = g.payment_instructions?.note ?? '';
      if (g.suggested_categories.length > 0) {
        tplCat = g.suggested_categories[0];
      }
    } catch (err) {
      loadError = err instanceof ApiClientError ? err.message : 'Gagal memuat data grup.';
    } finally {
      loading = false;
    }
  }

  async function applyLedgerFilters() {
    ledgerErr = null;
    try {
      await loadLedger(false);
    } catch (err) {
      ledgerErr = err instanceof ApiClientError ? err.message : 'Gagal memuat riwayat buku kas.';
    }
  }

  async function loadMoreLedger() {
    if (!ledgerNextCursor || ledgerLoadingMore) return;
    ledgerLoadingMore = true;
    try {
      await loadLedger(true);
    } finally {
      ledgerLoadingMore = false;
    }
  }

  async function submitKasExpense(e: Event) {
    e.preventDefault();
    const amt = parseRupiahInput(kasAmount);
    if (amt === null || amt <= 0) {
      ledgerErr = 'Nominal pengeluaran kas harus lebih dari Rp0.';
      return;
    }
    kasSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
    ledgerErr = null;
    try {
      await apiRequest(`/api/groups/${groupId}/kas-expenses`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({ amount: amt, reason: kasReason }),
      });
      showKasModal = false;
      kasAmount = '';
      kasReason = '';
      ledgerMsg = `Pengeluaran kas sebesar ${formatRupiah(amt)} tercatat di buku kas.`;
      await loadAll();
    } catch (err) {
      ledgerErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat pengeluaran kas.';
    } finally {
      kasSaving = false;
    }
  }

  function openReimburseModal(m: MemberBalanceSummary) {
    reimbTarget = m;
    reimbAmount = String(m.balance);
    reimbNotes = '';
    ledgerErr = null;
  }

  async function submitReimbursement(e: Event) {
    e.preventDefault();
    if (!reimbTarget) return;
    const amt = parseRupiahInput(reimbAmount);
    if (amt === null || amt <= 0) {
      ledgerErr = 'Nominal penggantian harus lebih dari Rp0.';
      return;
    }
    reimbSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
    ledgerErr = null;
    try {
      const res = await apiRequest<{ treasury_notice: string | null }>(
        `/api/groups/${groupId}/reimbursements`,
        {
          method: 'POST',
          headers: { 'Idempotency-Key': newIdempotencyKey() },
          body: JSON.stringify({
            member_id: reimbTarget.member_id,
            amount: amt,
            notes: reimbNotes.trim() || null,
          }),
        },
      );
      const name = reimbTarget.display_name;
      reimbTarget = null;
      ledgerMsg = `Penggantian talangan ke ${name} sebesar ${formatRupiah(amt)} berhasil dicatat.`;
      ledgerInfo = res.treasury_notice;
      await loadAll();
    } catch (err) {
      ledgerErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat penggantian.';
    } finally {
      reimbSaving = false;
    }
  }

  async function submitReverseTxn(e: Event) {
    e.preventDefault();
    if (!reverseTarget) return;
    reversing = true;
    ledgerMsg = null;
    ledgerInfo = null;
    ledgerErr = null;
    try {
      await apiRequest(`/api/groups/${groupId}/ledger/${reverseTarget.id}/reverse`, {
        method: 'POST',
        body: JSON.stringify({ reason: reverseReason }),
      });
      reverseTarget = null;
      reverseReason = '';
      ledgerMsg = 'Transaksi berhasil dikoreksi / dibatalkan (entri reversal ditambahkan ke buku kas).';
      await loadAll();
    } catch (err) {
      ledgerErr = err instanceof ApiClientError ? err.message : 'Gagal melakukan koreksi transaksi.';
    } finally {
      reversing = false;
    }
  }

  const LEDGER_KIND_BADGE: Record<LedgerTxnItem['kind'], { label: string; cls: string }> = {
    session_issue: { label: 'Terbit Tagihan', cls: 'badge-primary badge-soft' },
    bill_payment: { label: 'Pembayaran', cls: 'badge-success badge-soft' },
    reimbursement: { label: 'Penggantian', cls: 'badge-info badge-soft' },
    kas_expense: { label: 'Pakai Kas', cls: 'badge-warning badge-soft' },
    reversal: { label: 'Koreksi', cls: 'badge-error badge-soft' },
  };

  onMount(() => {
    void loadAll();
  });

  async function createSession(e: Event) {
    e.preventDefault();
    sessNotice = null;
    try {
      const parsedBudget = parseRupiahInput(newSessBudget);
      const res = await apiRequest<{ id: string }>(`/api/groups/${groupId}/sessions`, {
        method: 'POST',
        body: JSON.stringify({
          title: newSessTitle,
          starts_at: `${newSessStart}T12:00:00Z`,
          ends_at: newSessEnd.trim() ? `${newSessEnd}T12:00:00Z` : null,
          target_budget: parsedBudget && parsedBudget > 0 ? parsedBudget : null,
        }),
      });
      newSessTitle = '';
      newSessEnd = '';
      newSessBudget = '';
      onNavigate(`/g/${groupId}/s/${res.id}`);
    } catch (err) {
      sessNotice = err instanceof ApiClientError ? err.message : 'Gagal membuat sesi.';
    }
  }

  async function addMember(e: Event) {
    e.preventDefault();
    memberNotice = null;
    try {
      await apiRequest(`/api/groups/${groupId}/members`, {
        method: 'POST',
        body: JSON.stringify({
          display_name: newMemberName,
          phone: newMemberPhone.trim() || null,
          role: newMemberRole,
          default_weight_centi: newMemberWeight,
        }),
      });
      newMemberName = '';
      newMemberPhone = '';
      newMemberWeight = 100;
      memberNotice = 'Anggota/tamu berhasil ditambahkan.';
      await loadAll();
    } catch (err) {
      memberNotice = err instanceof ApiClientError ? err.message : 'Gagal menambah anggota.';
    }
  }

  async function removeMember(mid: string) {
    await apiRequest(`/api/groups/${groupId}/members/${mid}`, { method: 'DELETE' });
    await loadAll();
  }

  function addTemplateCost() {
    const price = parseRupiahInput(tplPrice);
    if (!tplLabel.trim() || price === null || price < 0) return;
    scCostItems = [
      ...scCostItems,
      { category: tplCat, label: tplLabel.trim(), quantity: 1, unit_price: price },
    ];
    tplLabel = '';
    tplPrice = '';
  }

  async function createSchedule(e: Event) {
    e.preventDefault();
    scheduleNotice = null;
    const rrule =
      scFreq === 'weekly'
        ? `FREQ=WEEKLY;BYDAY=${scDay}`
        : scFreq === 'biweekly'
          ? `FREQ=WEEKLY;INTERVAL=2;BYDAY=${scDay}`
          : `FREQ=MONTHLY;BYMONTHDAY=${scMonthDay}`;
    try {
      await apiRequest(`/api/groups/${groupId}/schedules`, {
        method: 'POST',
        body: JSON.stringify({
          name: scName,
          rrule,
          default_start_time: scTime,
          lead_days: scLeadDays,
          cost_template: scCostItems,
        }),
      });
      scName = '';
      scCostItems = [];
      scheduleNotice = 'Jadwal rutin berhasil dibuat (cron otomatis membuat sesi).';
      await loadAll();
    } catch (err) {
      scheduleNotice = err instanceof ApiClientError ? err.message : 'Gagal membuat jadwal.';
    }
  }

  async function toggleSchedule(s: ScheduleItem) {
    await apiRequest(`/api/groups/${groupId}/schedules/${s.id}`, {
      method: 'PATCH',
      body: JSON.stringify({ active: !s.active }),
    });
    await loadAll();
  }

  async function deleteSchedule(sid: string) {
    await apiRequest(`/api/groups/${groupId}/schedules/${sid}`, { method: 'DELETE' });
    await loadAll();
  }

  function addPaymentAccount() {
    if (editAccounts.length >= 5) return;
    editAccounts = [...editAccounts, { label: 'BCA', number: '', holder: '' }];
  }

  function removePaymentAccount(idx: number) {
    editAccounts = editAccounts.filter((_, i) => i !== idx);
  }

  async function saveSettings(e: Event) {
    e.preventDefault();
    settingsNotice = null;
    settingsError = null;
    try {
      await apiRequest(`/api/groups/${groupId}`, {
        method: 'PATCH',
        body: JSON.stringify({
          name: editName,
          rounding_unit: editRounding,
          payment_instructions: {
            accounts: editAccounts.filter((a) => a.label.trim() && a.number.trim()),
            host_wa_opt_in: editHostWa.trim() || null,
            note: editNote.trim() || null,
          },
        }),
      });
      settingsNotice = 'Pengaturan grup tersimpan (berlaku untuk sesi yang belum ditagih).';
      await loadAll();
      await onGroupsChanged();
    } catch (err) {
      settingsError = err instanceof ApiClientError ? err.message : 'Gagal menyimpan pengaturan.';
    }
  }

  async function resetShareToken() {
    await apiRequest(`/api/groups/${groupId}/reset-share-token`, { method: 'POST' });
    settingsNotice = 'Tautan berbagi grup berhasil diperbarui (tautan lama tidak berlaku lagi).';
    await loadAll();
  }

  function showToast(msg: string) {
    toastText = msg;
    setTimeout(() => {
      if (toastText === msg) toastText = null;
    }, 2400);
  }

  async function copyShareLink() {
    if (!group || typeof window === 'undefined') return;
    const url = `${window.location.origin}/share/${group.share_token}`;
    await navigator.clipboard?.writeText(url);
    copiedShare = true;
    showToast('Share Link grup disalin!');
    setTimeout(() => (copiedShare = false), 2000);
  }

  function buildShareGroupWaHref(): string {
    if (!group || typeof window === 'undefined') return '#';
    const url = `${window.location.origin}/share/${group.share_token}`;
    return buildWaUrl(buildShareGroupMessage(group.name, url));
  }

  function buildReminderWaHref(r: OverdueBillReminder): string {
    if (!group || typeof window === 'undefined') return '#';
    const billUrl = `${window.location.origin}/bill/${r.bill_token}`;
    return buildWaUrl(
      buildPersonalBillMessage(group.name, r.session_title, r.display_name, r.remaining_due, billUrl),
      r.phone,
    );
  }

  async function copyBulkReminders() {
    if (!group || typeof window === 'undefined' || reminders.length === 0) return;
    const shareUrl = `${window.location.origin}/share/${group.share_token}`;
    await navigator.clipboard?.writeText(buildOverdueGroupReminderMessage(group.name, reminders, shareUrl));
    showToast('Daftar pengingat massal H+1 disalin!');
  }

  async function toggleArchive() {
    if (!group) return;
    const next = group.status === 'active' ? 'archived' : 'active';
    await apiRequest(`/api/groups/${groupId}`, {
      method: 'PATCH',
      body: JSON.stringify({ status: next }),
    });
    await loadAll();
    await onGroupsChanged();
  }
</script>

<section class="mx-auto flex max-w-3xl flex-col gap-5">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button type="button" class="btn btn-sm btn-ghost gap-1.5" onclick={() => onNavigate('/')}>
      <Icon name="arrow-left" size={14} />
      <span>Semua Grup</span>
    </button>
    {#if group}
      <div class="flex flex-wrap gap-1.5">
        <a
          href={buildShareGroupWaHref()}
          target="_blank"
          rel="noopener noreferrer"
          class="btn btn-sm btn-success btn-outline gap-1.5"
        >
          <Icon name="message" size={14} />
          <span>Bagikan WA</span>
        </a>
        <button type="button" class="btn btn-sm btn-outline gap-1.5" onclick={copyShareLink}>
          <SwapIcon active={copiedShare} idleIcon="link" size={14} />
          <span>{copiedShare ? 'Tautan Disalin' : 'Salin Share Link'}</span>
        </button>
      </div>
    {/if}
  </div>

  {#if loading}
    <div class="flex flex-col gap-4" aria-label="Memuat data grup">
      <div class="skeleton h-20 w-full rounded-box"></div>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
        <div class="skeleton h-24 w-full rounded-box"></div>
        <div class="skeleton h-24 w-full rounded-box"></div>
        <div class="skeleton h-24 w-full rounded-box"></div>
      </div>
      <div class="skeleton h-12 w-full rounded-box"></div>
      <div class="skeleton h-44 w-full rounded-box"></div>
    </div>
  {:else if loadError || !group}
    <div role="alert" class="alert alert-error alert-soft">
      <Icon name="alert" size={16} />
      <span>{loadError ?? 'Grup tidak ditemukan.'}</span>
    </div>
  {:else}
    <!-- Header Grup + 4-Angka Buku Kas (Apple Inset Surface) -->
    <div class="pt-inset-group overflow-hidden">
      <div class="px-5 py-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <div class="flex flex-wrap items-center gap-2">
              <h1 class="text-2xl font-bold text-base-content">{group.name}</h1>
              {#if group.status === 'active'}
                <span class="badge badge-success badge-soft badge-sm gap-1">
                  <Icon name="circle-dot" size={11} />
                  Aktif
                </span>
              {:else}
                <span class="badge badge-neutral badge-soft badge-sm gap-1">
                  <Icon name="archive" size={11} />
                  Diarsipkan
                </span>
              {/if}
            </div>
            <p class="mt-1 text-xs text-base-content/65">
              Pembulatan <span class="num font-medium">Rp {group.rounding_unit.toLocaleString('id-ID')}</span>
              · <span class="num">{members.filter((m) => m.is_active === 1).length}</span> anggota aktif
              · <span class="num">{schedules.filter((s) => s.active).length}</span> jadwal rutin
            </p>
          </div>
        </div>
      </div>

      <!-- Strip 4-Angka Buku Kas 3-Akun (PP-LDG-02) -->
      {#if balances}
        <div class="pt-cash-strip !border-b-0" aria-label="Ringkasan buku kas grup">
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">Kas Grup</span>
            <strong class="num text-lg sm:text-xl font-bold text-success">{formatRupiah(balances.kas_balance)}</strong>
            <span class="text-[11px] text-base-content/60">Surplus pembulatan &amp; kas</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">Dana di Bendahara</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(balances.treasury_balance)}
            </strong>
            <span class="text-[11px] text-base-content/60">
              {balances.treasury_balance < 0 ? 'Penggantian didahulukan' : 'Uang setoran yang dipegang'}
            </span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">Tagihan Terbuka</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.total_open_bills > 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(balances.total_open_bills)}
            </strong>
            <span class="text-[11px] text-base-content/60">Belum dilunasi anggota</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">Perlu Diganti</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.total_to_reimburse > 0 ? 'text-primary' : 'text-base-content/70'}">
              {formatRupiah(balances.total_to_reimburse)}
            </strong>
            <span class="text-[11px] text-base-content/60">Hak kredit penalang</span>
          </div>
        </div>
      {/if}
    </div>

    <!-- Kartu "Ingatkan X orang" H+1 lintas sesi grup (PP-SHR-02) -->
    {#if reminders.length > 0}
      <div class="rounded-box border border-warning/40 bg-warning/8 px-4 py-3.5 flex flex-col gap-2.5">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-start gap-2.5">
            <Icon name="bell" size={18} class="text-warning mt-0.5" />
            <div>
              <p class="font-semibold text-sm text-base-content">
                Ingatkan {reminders.length} orang (H+1 belum lunas)
              </p>
              <p class="text-xs text-base-content/70">
                Ada tagihan terbuka lebih dari 24 jam yang bisa langsung diingatkan via WhatsApp.
              </p>
            </div>
          </div>
          <div class="flex flex-wrap gap-1.5">
            <button type="button" class="btn btn-xs btn-outline gap-1" onclick={copyBulkReminders}>
              <Icon name="copy" size={12} />
              <span>Salin Massal</span>
            </button>
            <button
              type="button"
              class="btn btn-xs btn-warning gap-1"
              aria-expanded={showRemindersDrawer}
              onclick={() => (showRemindersDrawer = !showRemindersDrawer)}
            >
              <span>{showRemindersDrawer ? 'Tutup' : 'Buka Daftar'}</span>
              <Icon
                name="chevron-down"
                size={12}
                class={showRemindersDrawer ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
              />
            </button>
          </div>
        </div>
        {#if showRemindersDrawer}
          <div class="flex flex-col gap-1.5" transition:drawerReveal>
            {#each reminders as r (r.bill_id)}
              <div class="flex flex-wrap items-center justify-between gap-2 rounded-field border border-base-300 bg-base-100 px-3 py-2 text-xs">
                <div>
                  <span class="font-semibold">{r.display_name}</span>
                  · {r.session_title} · <strong class="num">{formatRupiah(r.remaining_due)}</strong>
                  <span class="text-base-content/60"> ({r.hours_overdue} jam)</span>
                </div>
                <a
                  href={buildReminderWaHref(r)}
                  target="_blank"
                  rel="noopener noreferrer"
                  class="btn btn-xs btn-success btn-outline gap-1"
                >
                  <Icon name="message" size={12} />
                  <span>Ingatkan WA</span>
                </a>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    <div role="tablist" class="pt-segmented overflow-x-auto max-w-full self-start">
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'sessions'}
        class="pt-seg-btn"
        onclick={() => (tab = 'sessions')}
      >
        Sesi ({sessions.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'ledger'}
        class="pt-seg-btn"
        onclick={() => (tab = 'ledger')}
      >
        Kas &amp; Saldo
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'members'}
        class="pt-seg-btn"
        onclick={() => (tab = 'members')}
      >
        Anggota ({members.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'schedules'}
        class="pt-seg-btn"
        onclick={() => (tab = 'schedules')}
      >
        Jadwal ({schedules.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'settings'}
        class="pt-seg-btn"
        onclick={() => (tab = 'settings')}
      >
        Pengaturan
      </button>
    </div>

    {#if tab === 'sessions'}
      <div class="card card-border bg-base-100">
        <form class="card-body gap-3" onsubmit={createSession}>
          <h2 class="card-title text-base">Buat Sesi / Acara Baru</h2>
          <input
            type="text"
            name="session_title"
            aria-label="Judul sesi atau acara"
            class="input input-sm w-full"
            placeholder="Mis. Futsal Kamis 17 Des atau Outing Vila"
            bind:value={newSessTitle}
            maxlength="80"
            required
          />
          <div class="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <label class="flex flex-col gap-1 text-xs">
              <span>Tanggal mulai</span>
              <input type="date" class="input input-sm w-full" bind:value={newSessStart} required />
            </label>
            <label class="flex flex-col gap-1 text-xs">
              <span>Tanggal selesai (opsional)</span>
              <input type="date" class="input input-sm w-full" bind:value={newSessEnd} />
            </label>
            <label class="flex flex-col gap-1 text-xs">
              <span>Target budget Rp (opsional)</span>
              <input type="number" inputmode="numeric" min="0" step="1" class="input input-sm num w-full" placeholder="Opsional" bind:value={newSessBudget} />
            </label>
          </div>
          {#if sessNotice}
            <p class="text-xs text-error">{sessNotice}</p>
          {/if}
          <div class="card-actions justify-end">
            <button type="submit" class="btn btn-primary btn-sm">+ Buat Sesi</button>
          </div>
        </form>
      </div>

      <div class="flex flex-col gap-2">
        {#if sessions.length === 0}
          <div class="card card-border bg-base-200/40">
            <div class="card-body text-center text-sm text-base-content/70">
              Belum ada sesi. Buat sesi baru di atas atau aktifkan jadwal rutin.
            </div>
          </div>
        {:else}
          {#each sessions as s (s.id)}
            <button
              type="button"
              class="pt-surface pt-row-interactive flex w-full flex-wrap items-center justify-between gap-2 px-4 py-3 text-left"
              onclick={() => onNavigate(`/g/${groupId}/s/${s.id}`)}
            >
              <div>
                <div class="flex flex-wrap items-center gap-2">
                  <span class="font-semibold text-base-content">{s.title}</span>
                  {#if s.status === 'draft'}
                    <span class="badge badge-info badge-soft badge-xs gap-1">
                      <Icon name="clock" size={10} />
                      Draf
                    </span>
                  {:else if s.status === 'billed'}
                    <span class="badge badge-warning badge-soft badge-xs gap-1">
                      <Icon name="circle-dot" size={10} />
                      Ditagih
                    </span>
                  {:else}
                    <span class="badge badge-success badge-soft badge-xs gap-1">
                      <Icon name="check" size={10} />
                      Selesai
                    </span>
                  {/if}
                </div>
                <p class="mt-0.5 text-xs text-base-content/65">
                  {formatDateId(s.starts_at)}{s.ends_at ? ` – ${formatDateId(s.ends_at)}` : ''}
                  · Total <span class="num font-medium">{formatRupiah(s.total_cost)}</span>
                  {#if s.status !== 'draft'}
                    · Lunas <span class="num font-medium">{s.paid_count}/{s.billed_count}</span>
                  {/if}
                </p>
              </div>
              <span class="inline-flex items-center gap-1 text-xs font-semibold text-primary">
                Buka
                <Icon name="arrow-right" size={13} />
              </span>
            </button>
          {/each}
        {/if}
      </div>
    {:else if tab === 'ledger'}
      {#if ledgerMsg}
        <div role="alert" class="alert alert-success alert-soft text-sm">
          <Icon name="check-circle" size={16} />
          <span>{ledgerMsg}</span>
        </div>
      {/if}
      {#if ledgerInfo}
        <div role="alert" class="alert alert-info alert-soft text-sm">
          <Icon name="info" size={16} />
          <span>{ledgerInfo}</span>
        </div>
      {/if}
      {#if ledgerErr}
        <div role="alert" class="alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} />
          <span>{ledgerErr}</span>
        </div>
      {/if}

      {#if balances}
        <div class="card card-border bg-base-100">
          <div class="card-body gap-3">
            <div class="flex flex-wrap items-center justify-between gap-2">
              <h2 class="card-title text-base">Saldo Anggota (Hitung Langsung Buku Kas)</h2>
              <button
                type="button"
                class="btn btn-xs btn-outline btn-warning"
                disabled={balances.kas_balance <= 0}
                onclick={() => {
                  showKasModal = true;
                  kasAmount = '';
                  kasReason = '';
                  ledgerErr = null;
                }}
              >
                - Catat Pengeluaran Kas
              </button>
            </div>

            {#if balances.members.length === 0}
              <p class="text-sm text-base-content/65">Belum ada saldo anggota.</p>
            {:else}
              <div class="flex flex-col gap-2">
                {#each balances.members as m (m.member_id)}
                  <div class="flex flex-wrap items-center justify-between gap-2 rounded-box border border-base-300 px-3 py-2.5">
                    <div>
                      <div class="flex flex-wrap items-center gap-1.5">
                        <span class="font-medium text-sm">{m.display_name}</span>
                        {#if m.balance > 0}
                          <span class="badge badge-success badge-soft badge-xs gap-1">
                            <Icon name="check" size={10} />
                            Perlu Diganti / Kredit
                          </span>
                        {:else if m.balance < 0}
                          <span class="badge badge-warning badge-soft badge-xs gap-1">
                            <Icon name="circle-dot" size={10} />
                            Belum Lunas
                          </span>
                        {:else}
                          <span class="badge badge-ghost badge-xs gap-1">
                            <Icon name="check" size={10} />
                            Impas
                          </span>
                        {/if}
                      </div>
                      <p class="text-xs text-base-content/65">
                        {#if m.open_bills_count > 0}
                          {m.open_bills_count} tagihan terbuka ({formatRupiah(m.open_bills_remaining)})
                        {:else if m.balance > 0}
                          Kredit tersedia dari talangan / kelebihan bayar
                        {:else}
                          Tidak ada tunggakan
                        {/if}
                      </p>
                    </div>
                    <div class="flex items-center gap-2">
                      <span
                        class={m.balance > 0
                          ? 'num font-bold text-sm text-success'
                          : m.balance < 0
                            ? 'num font-bold text-sm text-warning'
                            : 'num font-semibold text-sm text-base-content/70'}
                      >
                        {m.balance > 0 ? `+${formatRupiah(m.balance)}` : formatRupiah(m.balance)}
                      </span>
                      {#if m.balance > 0}
                        <button
                          type="button"
                          class="btn btn-xs btn-outline btn-success"
                          onclick={() => openReimburseModal(m)}
                        >
                          Ganti
                        </button>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        </div>
      {/if}

      <div class="card card-border bg-base-100">
        <div class="card-body gap-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h2 class="card-title text-base">Riwayat Buku Kas Kronologis</h2>
            <div class="flex flex-wrap gap-2">
              <select
                aria-label="Filter riwayat berdasarkan anggota"
                class="select select-xs"
                bind:value={ledgerFilterMember}
                onchange={applyLedgerFilters}
              >
                <option value="">Semua anggota</option>
                {#each members as m}
                  <option value={m.id}>{m.display_name}</option>
                {/each}
              </select>
              <select
                aria-label="Filter riwayat berdasarkan jenis transaksi"
                class="select select-xs"
                bind:value={ledgerFilterKind}
                onchange={applyLedgerFilters}
              >
                <option value="">Semua jenis</option>
                <option value="session_issue">Terbit Tagihan</option>
                <option value="bill_payment">Pembayaran</option>
                <option value="reimbursement">Penggantian</option>
                <option value="kas_expense">Pengeluaran Kas</option>
                <option value="reversal">Koreksi / Reversal</option>
              </select>
            </div>
          </div>

          {#if ledgerItems.length === 0}
            <p class="text-sm text-base-content/65">
              Belum ada transaksi buku kas yang tercatat untuk filter ini.
            </p>
          {:else}
            <div class="flex flex-col gap-2">
              {#each ledgerItems as txn (txn.id)}
                {@const meta = LEDGER_KIND_BADGE[txn.kind]}
                <div class="rounded-box border border-base-300 p-3 flex flex-col gap-1.5">
                  <div class="flex flex-wrap items-start justify-between gap-2">
                    <div>
                      <div class="flex flex-wrap items-center gap-1.5">
                        <span class={`badge badge-xs ${meta.cls}`}>{meta.label}</span>
                        {#if txn.is_reversed}
                          <span class="badge badge-error badge-outline badge-xs gap-1">
                            <Icon name="x" size={10} />
                            Sudah Dikoreksi
                          </span>
                        {/if}
                        <span class="text-[11px] text-base-content/60">{formatDateTimeId(txn.created_at)}</span>
                      </div>
                      <p class={txn.is_reversed ? 'mt-1 text-sm font-medium line-through opacity-60' : 'mt-1 text-sm font-medium'}>
                        {txn.summary_text}
                      </p>
                    </div>
                    {#if txn.can_reverse}
                      <button
                        type="button"
                        class="btn btn-xs btn-ghost text-error"
                        onclick={() => {
                          reverseTarget = txn;
                          reverseReason = '';
                        }}
                      >
                        Koreksi
                      </button>
                    {/if}
                  </div>
                  <div class="flex flex-wrap gap-1.5 text-[11px] text-base-content/70">
                    {#each txn.entries as ent (ent.id)}
                      <span class="rounded bg-base-200/70 px-1.5 py-0.5">
                        {ent.account_label}: {ent.amount > 0 ? `+${formatRupiah(ent.amount)}` : formatRupiah(ent.amount)}
                      </span>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>

            {#if ledgerNextCursor}
              <div class="mt-2 flex justify-center">
                <button
                  type="button"
                  class="btn btn-xs btn-outline"
                  disabled={ledgerLoadingMore}
                  onclick={loadMoreLedger}
                >
                  {ledgerLoadingMore ? 'Memuat…' : 'Muat Lebih Banyak'}
                </button>
              </div>
            {/if}
          {/if}
        </div>
      </div>
    {:else if tab === 'members'}
      <div class="card card-border bg-base-100">
        <form class="card-body gap-3" onsubmit={addMember}>
          <h2 class="card-title text-base">Tambah Anggota / Tamu</h2>
          <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
            <input
              type="text"
              name="member_name"
              autocomplete="name"
              aria-label="Nama tampilan anggota atau tamu"
              class="input input-sm w-full"
              placeholder="Nama tampilan (wajib)"
              bind:value={newMemberName}
              maxlength="60"
              required
            />
            <input
              type="tel"
              name="member_phone"
              inputmode="tel"
              autocomplete="tel"
              spellcheck="false"
              aria-label="Nomor WhatsApp anggota (opsional, privat)"
              class="input input-sm w-full"
              placeholder="No. WA opsional (0812…, privat)"
              bind:value={newMemberPhone}
            />
            <select aria-label="Peran anggota" class="select select-sm w-full" bind:value={newMemberRole}>
              <option value="member">Anggota tetap</option>
              <option value="guest">Tamu (cukup nama)</option>
            </select>
            <select aria-label="Bobot porsi bawaan" class="select select-sm w-full" bind:value={newMemberWeight}>
              <option value={50}>Bobot 0,5× (anak/parsial)</option>
              <option value={100}>Bobot 1× (standar)</option>
              <option value={120}>Bobot 1,2× (tamu)</option>
              <option value={200}>Bobot 2× (keluarga)</option>
            </select>
          </div>
          {#if memberNotice}
            <p class="text-xs text-base-content/80">{memberNotice}</p>
          {/if}
          <div class="card-actions justify-end">
            <button type="submit" class="btn btn-primary btn-sm">+ Tambah</button>
          </div>
        </form>
      </div>

      <div class="flex flex-col gap-2">
        {#each members as m (m.id)}
          <div class="card card-border bg-base-100">
            <div class="card-body flex-row flex-wrap items-center justify-between gap-2 py-3">
              <div>
                <div class="flex items-center gap-2">
                  <span class="font-medium">{m.display_name}</span>
                  {#if m.role === 'host'}
                    <span class="badge badge-primary badge-soft badge-xs gap-1">
                      <Icon name="star" size={10} />
                      Host
                    </span>
                  {:else if m.role === 'guest'}
                    <span class="badge badge-warning badge-soft badge-xs gap-1">
                      <Icon name="user" size={10} />
                      Tamu
                    </span>
                  {:else}
                    <span class="badge badge-neutral badge-soft badge-xs gap-1">
                      <Icon name="users" size={10} />
                      Anggota
                    </span>
                  {/if}
                  {#if m.is_active === 0}
                    <span class="badge badge-ghost badge-xs">Nonaktif</span>
                  {/if}
                </div>
                <p class="text-xs text-base-content/65">
                  Bobot default: {formatWeight(m.default_weight_centi)}
                  {m.phone ? ` · WA: ${m.phone} (privat)` : ' · Tanpa no. WA'}
                </p>
              </div>
              {#if m.role !== 'host' && m.is_active === 1}
                <button type="button" class="btn btn-xs btn-ghost text-error" onclick={() => removeMember(m.id)}>
                  Hapus
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {:else if tab === 'schedules'}
      <div class="card card-border bg-base-100">
        <form class="card-body gap-3" onsubmit={createSchedule}>
          <h2 class="card-title text-base">Buat Jadwal Rutin</h2>
          <input
            type="text"
            name="schedule_name"
            aria-label="Nama jadwal rutin"
            class="input input-sm w-full"
            placeholder="Mis. Futsal Kamis Malam"
            bind:value={scName}
            maxlength="80"
            required
          />
          <div class="grid grid-cols-2 gap-2 sm:grid-cols-4">
            <select aria-label="Frekuensi jadwal" class="select select-sm w-full" bind:value={scFreq}>
              <option value="weekly">Mingguan</option>
              <option value="biweekly">2 Mingguan</option>
              <option value="monthly">Bulanan</option>
            </select>
            {#if scFreq === 'monthly'}
              <input type="number" inputmode="numeric" aria-label="Tanggal setiap bulan" min="1" max="31" class="input input-sm num w-full" bind:value={scMonthDay} />
            {:else}
              <select aria-label="Hari rutin" class="select select-sm w-full" bind:value={scDay}>
                <option value="MO">Senin</option>
                <option value="TU">Selasa</option>
                <option value="WE">Rabu</option>
                <option value="TH">Kamis</option>
                <option value="FR">Jumat</option>
                <option value="SA">Sabtu</option>
                <option value="SU">Minggu</option>
              </select>
            {/if}
            <input type="time" aria-label="Jam mulai WIB" class="input input-sm num w-full" bind:value={scTime} required />
            <select aria-label="Jendela pembuatan sesi otomatis" class="select select-sm w-full" bind:value={scLeadDays}>
              <option value={1}>Buat H-1</option>
              <option value={2}>Buat H-2</option>
              <option value={3}>Buat H-3 (default)</option>
              <option value={5}>Buat H-5</option>
              <option value={7}>Buat H-7</option>
            </select>
          </div>

          <div class="rounded-box bg-base-200/60 p-3 flex flex-col gap-2">
            <span class="text-xs font-semibold">Pos biaya bawaan (disalin otomatis ke sesi baru)</span>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-4">
              <select aria-label="Kategori pos biaya bawaan" class="select select-xs w-full" bind:value={tplCat}>
                {#each group.suggested_categories as c}
                  <option value={c}>{c}</option>
                {/each}
              </select>
              <input type="text" aria-label="Nama pos biaya bawaan" class="input input-xs w-full" placeholder="Nama pos (mis. Lapangan)" bind:value={tplLabel} />
              <input type="number" inputmode="numeric" aria-label="Nominal pos biaya bawaan" min="0" step="1" class="input input-xs num w-full" placeholder="Nominal Rp" bind:value={tplPrice} />
              <button type="button" class="btn btn-xs btn-outline" onclick={addTemplateCost}>+ Tambah Pos</button>
            </div>
            {#if scCostItems.length > 0}
              <ul class="space-y-1 text-xs">
                {#each scCostItems as item, idx}
                  <li class="flex justify-between">
                    <span>{item.category}: {item.label} (Rp{item.unit_price.toLocaleString('id-ID')})</span>
                    <button
                      type="button"
                      class="link text-error"
                      onclick={() => (scCostItems = scCostItems.filter((_, i) => i !== idx))}
                    >
                      hapus
                    </button>
                  </li>
                {/each}
              </ul>
            {/if}
          </div>

          {#if scheduleNotice}
            <p class="text-xs">{scheduleNotice}</p>
          {/if}
          <div class="card-actions justify-end">
            <button type="submit" class="btn btn-primary btn-sm">Simpan Jadwal</button>
          </div>
        </form>
      </div>

      <div class="flex flex-col gap-2">
        {#each schedules as s (s.id)}
          <div class="card card-border bg-base-100">
            <div class="card-body flex-row flex-wrap items-center justify-between gap-2 py-3">
              <div>
                <div class="flex items-center gap-2">
                  <span class="font-medium">{s.name}</span>
                  {#if s.active}
                    <span class="badge badge-success badge-soft badge-xs gap-1">
                      <Icon name="circle-dot" size={10} />
                      Aktif
                    </span>
                  {:else}
                    <span class="badge badge-neutral badge-soft badge-xs gap-1">
                      <Icon name="clock" size={10} />
                      Jeda
                    </span>
                  {/if}
                </div>
                <p class="text-xs text-base-content/65">
                  {s.rrule} · {s.default_start_time} WIB · Buat H-{s.lead_days} · {s.cost_template.length} pos bawaan
                </p>
              </div>
              <div class="flex items-center gap-2">
                <input
                  type="checkbox"
                  class="toggle toggle-sm toggle-primary"
                  checked={s.active}
                  onchange={() => toggleSchedule(s)}
                  aria-label="Aktifkan jadwal"
                />
                <button type="button" class="btn btn-xs btn-ghost text-error" onclick={() => deleteSchedule(s.id)}>
                  Hapus
                </button>
              </div>
            </div>
          </div>
        {/each}
      </div>
    {:else}
      <div class="card card-border bg-base-100">
        <form class="card-body gap-4" onsubmit={saveSettings}>
          <h2 class="card-title text-base">Pengaturan Grup &amp; Instruksi Pembayaran</h2>
          <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <label class="flex flex-col gap-1 text-sm">
              <span>Nama Grup</span>
              <input type="text" class="input input-sm w-full" bind:value={editName} required />
            </label>
            <label class="flex flex-col gap-1 text-sm">
              <span>Satuan Pembulatan ke Kas</span>
              <select class="select select-sm w-full" bind:value={editRounding}>
                <option value={1}>Rp1 (tanpa pembulatan ratusan)</option>
                <option value={100}>Rp100</option>
                <option value={500}>Rp500</option>
                <option value={1000}>Rp1.000 (default)</option>
              </select>
            </label>
          </div>

          <div class="flex flex-col gap-2">
            <div class="flex items-center justify-between">
              <span class="text-sm font-medium">Instruksi Pembayaran Manual (tampil di halaman tagihan peserta)</span>
              <button type="button" class="btn btn-xs btn-outline" onclick={addPaymentAccount}>
                + Rekening / E-Wallet
              </button>
            </div>
            {#each editAccounts as acc, idx}
              <div class="grid grid-cols-1 gap-2 rounded-box bg-base-200/50 p-2 sm:grid-cols-4">
                <input type="text" aria-label={`Nama bank atau e-wallet #${idx + 1}`} class="input input-xs" placeholder="BCA / GoPay / DANA" bind:value={acc.label} />
                <input type="text" inputmode="numeric" spellcheck="false" aria-label={`Nomor rekening atau HP #${idx + 1}`} class="input input-xs font-mono num" placeholder="No. Rekening / HP" bind:value={acc.number} />
                <input type="text" aria-label={`Nama pemilik rekening #${idx + 1}`} class="input input-xs" placeholder="Atas nama" bind:value={acc.holder} />
                <button type="button" class="btn btn-xs btn-ghost text-error" onclick={() => removePaymentAccount(idx)}>
                  Hapus
                </button>
              </div>
            {/each}
          </div>

          <label class="flex flex-col gap-1 text-sm">
            <span>Nomor WA Host untuk tombol "Konfirmasi Bayar via WA" (opsional, opt-in)</span>
            <input type="tel" name="host_wa" inputmode="tel" autocomplete="tel" spellcheck="false" class="input input-sm w-full" placeholder="Kosongkan jika tidak ingin menampilkan nomor WA Host" bind:value={editHostWa} />
          </label>

          <label class="flex flex-col gap-1 text-sm">
            <span>Catatan pembayaran (opsional)</span>
            <input type="text" class="input input-sm w-full" placeholder="Mis. Tulis nama di berita transfer" bind:value={editNote} />
          </label>

          {#if settingsNotice}
            <div role="alert" class="alert alert-success alert-soft text-sm">
              <Icon name="check-circle" size={16} />
              <span>{settingsNotice}</span>
            </div>
          {/if}
          {#if settingsError}
            <div role="alert" class="alert alert-error alert-soft text-sm">
              <Icon name="alert" size={16} />
              <span>{settingsError}</span>
            </div>
          {/if}

          <div class="card-actions justify-between">
            <div class="flex flex-wrap gap-2">
              <button type="button" class="btn btn-xs btn-outline gap-1" onclick={resetShareToken}>
                <Icon name="refresh" size={12} />
                <span>Putar Ulang Share Link</span>
              </button>
              <button type="button" class="btn btn-xs btn-ghost text-error gap-1" onclick={toggleArchive}>
                <Icon name="archive" size={12} />
                <span>{group.status === 'active' ? 'Arsipkan Grup' : 'Aktifkan Grup'}</span>
              </button>
            </div>
            <button type="submit" class="btn btn-primary btn-sm">Simpan Pengaturan</button>
          </div>
        </form>
      </div>

      <!-- Paket & 4 Metrik Validasi MVP (PP-REL-02) -->
      {#if metrics}
        <div class="pt-surface p-5 flex flex-col gap-3">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <h2 class="text-base font-bold">Paket &amp; Ringkasan Aktivitas Grup</h2>
            {#if metrics.plan === 'pro'}
              <span class="badge badge-primary badge-soft badge-sm gap-1">
                <Icon name="star" size={11} />
                Host Pro
              </span>
            {:else}
              <span class="badge badge-neutral badge-soft badge-sm gap-1">
                <Icon name="circle-dot" size={11} />
                Paket Gratis
              </span>
            {/if}
          </div>

          <div class="grid grid-cols-1 gap-2 sm:grid-cols-3 text-xs">
            <div class="rounded-field bg-base-200/70 p-3">
              <p class="text-base-content/65">Grup Aktif</p>
              <p class="num font-bold text-sm mt-0.5">
                {metrics.quota.active_groups}{metrics.quota.max_active_groups ? ` / ${metrics.quota.max_active_groups}` : ' (Tanpa batas)'}
              </p>
            </div>
            <div class="rounded-field bg-base-200/70 p-3">
              <p class="text-base-content/65">Jadwal Rutin Aktif</p>
              <p class="num font-bold text-sm mt-0.5">
                {metrics.quota.active_schedules}{metrics.quota.max_active_schedules ? ` / ${metrics.quota.max_active_schedules}` : ' (Tanpa batas)'}
              </p>
            </div>
            <div class="rounded-field bg-base-200/70 p-3">
              <p class="text-base-content/65">Batas Peserta / Sesi</p>
              <p class="num font-bold text-sm mt-0.5">{metrics.quota.max_participants_per_session} orang</p>
            </div>
          </div>

          <div class="divider my-0"></div>
          <p class="text-xs font-semibold text-base-content/70">4 Metrik Validasi MVP (Tanpa PII)</p>
          <div class="grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
            <div class="rounded-field border border-base-300 p-3">
              <p class="text-base-content/65">Median Buat → Terbit</p>
              <p class="num font-bold text-sm mt-0.5">
                {metrics.metrics.median_create_to_issue_minutes !== null
                  ? `${metrics.metrics.median_create_to_issue_minutes} mnt`
                  : '-'}
              </p>
            </div>
            <div class="rounded-field border border-base-300 p-3">
              <p class="text-base-content/65">Tagihan Terbit</p>
              <p class="num font-bold text-sm mt-0.5">{metrics.metrics.total_issued_bills}</p>
            </div>
            <div class="rounded-field border border-base-300 p-3">
              <p class="text-base-content/65">Median Menuju Lunas</p>
              <p class="num font-bold text-sm mt-0.5">
                {metrics.metrics.median_hours_to_paid !== null
                  ? `${metrics.metrics.median_hours_to_paid} jam`
                  : '-'}
              </p>
            </div>
            <div class="rounded-field border border-base-300 p-3">
              <p class="text-base-content/65">Akses Tautan Publik</p>
              <p class="num font-bold text-sm mt-0.5">
                {metrics.metrics.public_views_total}× ({metrics.metrics.public_access_ratio}×/tagihan)
              </p>
            </div>
          </div>
        </div>
      {/if}
    {/if}
  {/if}

  <!-- Modal Pengeluaran Kas Grup (PP-LDG-02) -->
  <Modal open={Boolean(showKasModal && balances)} label="Catat pengeluaran kas" onClose={() => (showKasModal = false)}>
    {#if balances}
      <h3 class="text-lg font-bold">Catat Pengeluaran Kas Grup</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Saldo Kas Grup tersedia: <strong class="num text-success">{formatRupiah(balances.kas_balance)}</strong>
      </p>
      <form class="mt-4 flex flex-col gap-3" onsubmit={submitKasExpense}>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Nominal (Rp)</span>
          <input
            type="number"
            inputmode="numeric"
            min="1"
            max={balances.kas_balance}
            step="1"
            class="input num w-full"
            bind:value={kasAmount}
            required
          />
        </label>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Keterangan Pengeluaran (wajib)</span>
          <input
            type="text"
            class="input w-full"
            placeholder="Mis. Beli bola baru atau air mineral"
            bind:value={kasReason}
            maxlength="200"
            required
          />
        </label>
        <div class="modal-action">
          <button type="button" class="btn btn-ghost" onclick={() => (showKasModal = false)}>
            Batal
          </button>
          <button type="submit" class="btn btn-warning" disabled={kasSaving}>
            {kasSaving ? 'Menyimpan…' : 'Simpan Pengeluaran'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Modal Catat Penggantian Penalang (PP-PAY-03) -->
  <Modal open={Boolean(reimbTarget)} label="Catat penggantian" onClose={() => (reimbTarget = null)}>
    {#if reimbTarget}
      <h3 class="text-lg font-bold">Catat Penggantian: {reimbTarget.display_name}</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Saldo kredit / talangan: <strong class="num text-success">{formatRupiah(reimbTarget.balance)}</strong>.
      </p>
      <form class="mt-4 flex flex-col gap-3" onsubmit={submitReimbursement}>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Nominal Penggantian (Rp)</span>
          <input
            type="number"
            inputmode="numeric"
            min="1"
            max={reimbTarget.balance}
            step="1"
            class="input num w-full"
            bind:value={reimbAmount}
            required
          />
        </label>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Catatan (opsional)</span>
          <input
            type="text"
            class="input w-full"
            placeholder="Mis. Transfer ganti DP lapangan"
            bind:value={reimbNotes}
            maxlength="200"
          />
        </label>
        <div class="modal-action">
          <button type="button" class="btn btn-ghost" onclick={() => (reimbTarget = null)}>
            Batal
          </button>
          <button type="submit" class="btn btn-success" disabled={reimbSaving}>
            {reimbSaving ? 'Menyimpan…' : 'Simpan Penggantian'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Modal Koreksi / Reversal Transaksi (PP-LDG-02) -->
  <Modal open={Boolean(reverseTarget)} label="Koreksi transaksi" onClose={() => (reverseTarget = null)}>
    {#if reverseTarget}
      <h3 class="text-lg font-bold">Koreksi / Batalkan Transaksi</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Akan membuat entri pembalik (reversal) permanen untuk: <strong>{reverseTarget.summary_text}</strong>.
      </p>
      <form class="mt-4 flex flex-col gap-3" onsubmit={submitReverseTxn}>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Alasan Koreksi (wajib)</span>
          <input
            type="text"
            class="input w-full"
            placeholder="Mis. Salah nominal atau salah pilih anggota"
            bind:value={reverseReason}
            maxlength="200"
            required
          />
        </label>
        <div class="modal-action">
          <button type="button" class="btn btn-ghost" onclick={() => (reverseTarget = null)}>
            Tutup
          </button>
          <button type="submit" class="btn btn-error" disabled={reversing}>
            {reversing ? 'Memproses…' : 'Koreksi Transaksi'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <Toast message={toastText} />
</section>
