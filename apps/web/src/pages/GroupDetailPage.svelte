<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import {
    apiRequest,
    ApiClientError,
    applyRupiahInput,
    combineLocalDateTimeToIso,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    formatSessionScheduleId,
    formatRupiahInput,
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
  import {
    createBlankKasSheetRow,
    formatIsoToDmy,
    parseKasSheetPaste,
    type KasSheetDraftRow,
  } from '../lib/kasSheet';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    groupId: string;
    onNavigate: (path: string) => void;
    onGroupsChanged: () => Promise<void>;
  }
  let { groupId, onNavigate, onGroupsChanged }: Props = $props();

  type TabId = 'sessions' | 'ledger' | 'members' | 'schedules' | 'settings';
  const TAB_ORDER: TabId[] = ['sessions', 'ledger', 'members', 'schedules', 'settings'];

  function readInitialTab(): TabId {
    if (typeof window === 'undefined') return 'sessions';
    const q = new URLSearchParams(window.location.search).get('tab');
    return TAB_ORDER.includes(q as TabId) ? (q as TabId) : 'sessions';
  }

  function todayLocalIso(): string {
    const now = new Date();
    const y = now.getFullYear();
    const m = String(now.getMonth() + 1).padStart(2, '0');
    const d = String(now.getDate()).padStart(2, '0');
    return `${y}-${m}-${d}`;
  }

  const DAY_LABELS: Record<string, string> = {
    MO: 'Senin',
    TU: 'Selasa',
    WE: 'Rabu',
    TH: 'Kamis',
    FR: 'Jumat',
    SA: 'Sabtu',
    SU: 'Minggu',
  };

  function formatRruleId(rrule: string): string {
    const parts = Object.fromEntries(
      rrule.split(';').map((seg) => {
        const [k, v] = seg.split('=');
        return [k?.toUpperCase(), v];
      }),
    );
    if (parts.FREQ === 'MONTHLY' && parts.BYMONTHDAY) {
      return `Setiap tanggal ${parts.BYMONTHDAY}`;
    }
    if (parts.FREQ === 'WEEKLY') {
      const day = DAY_LABELS[parts.BYDAY ?? ''] ?? parts.BYDAY ?? '';
      if (parts.INTERVAL === '2') {
        return day ? `Setiap 2 minggu (${day})` : 'Setiap 2 minggu';
      }
      return day ? `Setiap ${day}` : 'Setiap minggu';
    }
    return 'Jadwal rutin';
  }

  function formatEntryLabel(amount: number, accountLabel: string): string {
    const sign = amount > 0 ? '+' : '';
    return `${accountLabel} ${sign}${formatRupiah(amount)}`;
  }

  let tab = $state<TabId>(readInitialTab());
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
  let showGroupStats = $state(false);
  let toastText = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let copiedShareTimer: ReturnType<typeof setTimeout> | null = null;

  let ledgerItems = $state<LedgerTxnItem[]>([]);
  let ledgerNextCursor = $state<string | null>(null);
  let ledgerFilterMember = $state('');
  let ledgerFilterKind = $state('');
  let ledgerLoadingMore = $state(false);
  let ledgerMsg = $state<string | null>(null);
  let ledgerInfo = $state<string | null>(null);
  let ledgerErr = $state<string | null>(null);

  // Fluid Sheets untuk form pembuatan (dilipat bila data sudah ada)
  let showCreateSessionSheet = $state(false);
  let showAddMemberSheet = $state(false);
  let showCreateScheduleSheet = $state(false);

  // Fluid Sheet Konfirmasi Bersama untuk 4 Aksi Destruktif
  type ConfirmActionState = {
    title: string;
    description: string;
    confirmLabel: string;
    tone: 'error' | 'warning';
    run: () => Promise<void>;
  };
  let confirmAction = $state<ConfirmActionState | null>(null);
  let confirmBusy = $state(false);
  let confirmErr = $state<string | null>(null);

  // Modal Pengeluaran Kas (PP-LDG-02)
  let showKasModal = $state(false);
  let kasAmount = $state('');
  let kasReason = $state('');
  let kasDate = $state('');
  let kasSaving = $state(false);
  let kasModalErr = $state<string | null>(null);

  // Modal Input Kas Awal / Pemasukan Kas (migrasi Google Sheet / iuran kas)
  let showKasIncomeModal = $state(false);
  let kasIncomeAmount = $state('');
  let kasIncomeReason = $state('');
  let kasIncomeDate = $state('');
  let kasIncomeSaving = $state(false);
  let kasIncomeModalErr = $state<string | null>(null);

  // Mode tampilan Buku Kas: 'table' (Laporan Kas ala Google Sheet) vs 'cards' (Riwayat 3-akun)
  let ledgerViewMode = $state<'table' | 'cards'>('table');

  // Pagination state untuk list panjang di tab Sesi, Buku Kas, dan Anggota
  let sessionsPage = $state(1);
  let sessionsPageSize = $state(10);
  let balancesPage = $state(1);
  let balancesPageSize = $state(10);
  let kasTablePage = $state(1);
  let kasTablePageSize = $state(15);
  let ledgerCardsPage = $state(1);
  let ledgerCardsPageSize = $state(10);
  let membersPage = $state(1);
  let membersPageSize = $state(10);

  // Modal Input Tabel Kas massal ala Google Sheet (POST /api/groups/:gid/kas-batch)
  let showKasSheetModal = $state(false);
  let kasSheetPaste = $state('');
  let kasSheetRows = $state<KasSheetDraftRow[]>([]);
  let kasSheetNotice = $state<string | null>(null);
  let kasSheetErr = $state<string | null>(null);
  let kasSheetSaving = $state(false);

  // Modal Catat Penggantian Penalang (PP-PAY-03)
  let reimbTarget = $state<MemberBalanceSummary | null>(null);
  let reimbAmount = $state('');
  let reimbNotes = $state('');
  let reimbSaving = $state(false);
  let reimbModalErr = $state<string | null>(null);

  // Modal Koreksi / Reversal Transaksi Ledger (PP-LDG-02)
  let reverseTarget = $state<LedgerTxnItem | null>(null);
  let reverseReason = $state('');
  let reversing = $state(false);
  let reverseModalErr = $state<string | null>(null);

  // Form buat sesi baru (PP-SES-02)
  let newSessTitle = $state('');
  let newSessStart = $state(todayLocalIso());
  let newSessStartTime = $state('19:00');
  let newSessEnd = $state('');
  let newSessBudget = $state('');
  let creatingSession = $state(false);
  let sessError = $state<string | null>(null);

  // Form tambah anggota/tamu (PP-GRP-02)
  let newMemberName = $state('');
  let newMemberPhone = $state('');
  let newMemberRole = $state<'member' | 'guest'>('member');
  let newMemberWeight = $state(100);
  let addingMember = $state(false);
  let reactivatingMemberId = $state<string | null>(null);
  let memberNotice = $state<string | null>(null);
  let memberError = $state<string | null>(null);

  // Modal edit anggota/tamu (PATCH /api/groups/:gid/members/:mid)
  let editMemberTarget = $state<MemberItem | null>(null);
  let editMemberName = $state('');
  let editMemberPhone = $state('');
  let editMemberRole = $state<'member' | 'guest'>('member');
  let editMemberWeight = $state(100);
  let editMemberActive = $state(true);
  let savingEditMember = $state(false);
  let editMemberErr = $state<string | null>(null);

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
  let tplError = $state<string | null>(null);
  let creatingSchedule = $state(false);
  let togglingScheduleId = $state<string | null>(null);
  let scheduleNotice = $state<string | null>(null);
  let scheduleError = $state<string | null>(null);

  // Form pengaturan grup (PP-GRP-03)
  let editName = $state('');
  let editRounding = $state(1000);
  let editAccounts = $state<PaymentAccountInfo[]>([]);
  let editHostWa = $state('');
  let editNote = $state('');
  let savingSettings = $state(false);
  let settingsNotice = $state<string | null>(null);
  let settingsError = $state<string | null>(null);
  let copiedShare = $state(false);

  const sortedSessions = $derived.by(() => {
    const rank: Record<SessionListItem['status'], number> = {
      draft: 0,
      billed: 1,
      settled: 2,
    };
    return [...sessions].sort((a, b) => rank[a.status] - rank[b.status]);
  });

  const pagedSessions = $derived(paginateItems(sortedSessions, sessionsPage, sessionsPageSize));
  const pagedBalanceMembers = $derived(
    paginateItems(balances?.members ?? [], balancesPage, balancesPageSize),
  );
  const pagedMembers = $derived(paginateItems(members, membersPage, membersPageSize));
  const pagedLedgerItems = $derived(
    paginateItems(ledgerItems, ledgerCardsPage, ledgerCardsPageSize),
  );

  function clearTabFeedback() {
    sessError = null;
    memberNotice = null;
    memberError = null;
    scheduleNotice = null;
    scheduleError = null;
    settingsNotice = null;
    settingsError = null;
    ledgerMsg = null;
    ledgerInfo = null;
    ledgerErr = null;
  }

  function switchTab(next: TabId) {
    if (tab !== next) {
      clearTabFeedback();
      tab = next;
    }
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('tab', next);
      window.history.replaceState(window.history.state, '', `${url.pathname}${url.search}`);
    }
  }

  function handleTabKeydown(e: KeyboardEvent, idx: number) {
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % TAB_ORDER.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + TAB_ORDER.length) % TAB_ORDER.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = TAB_ORDER.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextTab = TAB_ORDER[nextIdx];
    switchTab(nextTab);
    document.getElementById(`gd-tab-${nextTab}`)?.focus();
  }

  function showToast(msg: string) {
    if (toastTimer) clearTimeout(toastTimer);
    toastText = msg;
    toastTimer = setTimeout(() => {
      if (toastText === msg) toastText = null;
    }, 2600);
  }

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer);
    if (copiedShareTimer) clearTimeout(copiedShareTimer);
  });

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

  async function loadAll(preserveSettingsForm = false) {
    const reqGroupId = groupId;
    loading = !group;
    loadError = null;
    try {
      const [g, ses, m, s, bal, ldg, rem, met] = await Promise.all([
        apiRequest<GroupSummary>(`/api/groups/${reqGroupId}`),
        apiRequest<SessionListItem[]>(`/api/groups/${reqGroupId}/sessions`),
        apiRequest<MemberItem[]>(`/api/groups/${reqGroupId}/members`),
        apiRequest<ScheduleItem[]>(`/api/groups/${reqGroupId}/schedules`),
        apiRequest<GroupBalancesPayload>(`/api/groups/${reqGroupId}/balances`),
        apiRequest<LedgerHistoryPayload>(`/api/groups/${reqGroupId}/ledger?limit=25`),
        apiRequest<OverdueBillReminder[]>(`/api/groups/${reqGroupId}/reminders`),
        apiRequest<GroupMetricsPayload>(`/api/groups/${reqGroupId}/metrics`),
      ]);
      if (reqGroupId !== groupId) return;
      group = g;
      sessions = ses;
      members = m;
      schedules = s;
      balances = bal;
      reminders = rem;
      metrics = met;
      ledgerItems = ldg.items;
      ledgerNextCursor = ldg.next_cursor;
      if (!preserveSettingsForm) {
        editName = g.name;
        editRounding = g.rounding_unit;
        editAccounts = g.payment_instructions?.accounts ? [...g.payment_instructions.accounts] : [];
        editHostWa = g.payment_instructions?.host_wa_opt_in ?? '';
        editNote = g.payment_instructions?.note ?? '';
      }
      if (g.suggested_categories.length > 0 && !g.suggested_categories.includes(tplCat)) {
        tplCat = g.suggested_categories[0];
      }
    } catch (err) {
      if (reqGroupId !== groupId) return;
      loadError = err instanceof ApiClientError ? err.message : 'Gagal memuat data grup. Periksa koneksi Anda.';
    } finally {
      if (reqGroupId === groupId) {
        loading = false;
      }
    }
  }

  $effect(() => {
    // Reaktif bila prop groupId berubah tanpa unmount; untrack agar baca `group` tidak memicu loop
    const currentId = groupId;
    if (currentId) {
      untrack(() => {
        group = null;
        void loadAll(false);
      });
    }
  });

  async function runConfirmedAction() {
    if (!confirmAction || confirmBusy) return;
    confirmBusy = true;
    confirmErr = null;
    try {
      await confirmAction.run();
      confirmAction = null;
    } catch (err) {
      confirmErr = err instanceof ApiClientError ? err.message : 'Aksi gagal diproses. Silakan coba lagi.';
    } finally {
      confirmBusy = false;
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
    ledgerErr = null;
    try {
      await loadLedger(true);
    } catch (err) {
      ledgerErr = err instanceof ApiClientError ? err.message : 'Gagal memuat transaksi berikutnya.';
    } finally {
      ledgerLoadingMore = false;
    }
  }

  function openKasExpenseModal() {
    kasAmount = '';
    kasReason = '';
    kasDate = todayLocalIso();
    kasModalErr = null;
    showKasModal = true;
  }

  async function submitKasExpense(e: Event) {
    e.preventDefault();
    kasModalErr = null;
    const amt = parseRupiahInput(kasAmount);
    if (amt === null || amt <= 0) {
      kasModalErr = `Nominal pengeluaran kas harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    if (balances && amt > balances.kas_balance) {
      kasModalErr = `Nominal melebihi saldo Kas Grup tersedia (${formatRupiah(balances.kas_balance)}).`;
      return;
    }
    if (!kasReason.trim()) {
      kasModalErr = 'Keterangan pengeluaran wajib diisi.';
      return;
    }
    kasSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
    try {
      await apiRequest(`/api/groups/${groupId}/kas-expenses`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          amount: amt,
          reason: kasReason.trim(),
          entry_date: kasDate.trim() || null,
        }),
      });
      showKasModal = false;
      kasAmount = '';
      kasReason = '';
      kasDate = '';
      ledgerMsg = `Pengeluaran kas sebesar ${formatRupiah(amt)} tercatat di buku kas.`;
      showToast(`Pengeluaran kas ${formatRupiah(amt)} tercatat.`);
      await loadAll(true);
    } catch (err) {
      kasModalErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat pengeluaran kas.';
    } finally {
      kasSaving = false;
    }
  }

  function openKasIncomeModal() {
    kasIncomeAmount = '';
    kasIncomeReason =
      balances && balances.kas_balance === 0 && ledgerItems.length === 0
        ? 'Saldo kas awal (pindahan dari Google Sheet)'
        : '';
    kasIncomeDate = todayLocalIso();
    kasIncomeModalErr = null;
    showKasIncomeModal = true;
  }

  async function submitKasIncome(e: Event) {
    e.preventDefault();
    if (kasIncomeSaving) return;
    kasIncomeModalErr = null;
    const amt = parseRupiahInput(kasIncomeAmount);
    if (amt === null || amt <= 0) {
      kasIncomeModalErr = `Nominal pemasukan kas harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    if (!kasIncomeReason.trim()) {
      kasIncomeModalErr = 'Keterangan saldo awal / pemasukan kas wajib diisi.';
      return;
    }
    kasIncomeSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
    try {
      await apiRequest(`/api/groups/${groupId}/kas-incomes`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          amount: amt,
          reason: kasIncomeReason.trim(),
          entry_date: kasIncomeDate.trim() || null,
        }),
      });
      showKasIncomeModal = false;
      kasIncomeAmount = '';
      kasIncomeReason = '';
      kasIncomeDate = '';
      ledgerMsg = `Pemasukan kas sebesar ${formatRupiah(amt)} tercatat di Buku Kas Grup.`;
      showToast(`Saldo kas bertambah +${formatRupiah(amt)}.`);
      await loadAll(true);
    } catch (err) {
      kasIncomeModalErr =
        err instanceof ApiClientError ? err.message : 'Gagal mencatat pemasukan kas.';
    } finally {
      kasIncomeSaving = false;
    }
  }

  function openKasSheetModal() {
    kasSheetPaste = '';
    kasSheetNotice = null;
    kasSheetErr = null;
    kasSheetRows = [
      createBlankKasSheetRow(0),
      createBlankKasSheetRow(1),
      createBlankKasSheetRow(2),
    ];
    showKasSheetModal = true;
  }

  function addKasSheetRows(count = 1) {
    const start = kasSheetRows.length;
    const added = Array.from({ length: count }, (_, i) => createBlankKasSheetRow(start + i));
    kasSheetRows = [...kasSheetRows, ...added];
  }

  function removeKasSheetRow(id: string) {
    const next = kasSheetRows.filter((r) => r.id !== id);
    kasSheetRows = next.length > 0 ? next : [createBlankKasSheetRow(0)];
  }

  function clearKasSheetRows() {
    kasSheetPaste = '';
    kasSheetNotice = null;
    kasSheetErr = null;
    kasSheetRows = [
      createBlankKasSheetRow(0),
      createBlankKasSheetRow(1),
      createBlankKasSheetRow(2),
    ];
  }

  function applyKasSheetPaste(rawOverride?: string) {
    const text = (rawOverride ?? kasSheetPaste).trim();
    kasSheetErr = null;
    kasSheetNotice = null;
    if (!text) {
      kasSheetErr = 'Tempel dulu baris data dari Google Sheet atau Excel di kotak di atas.';
      return;
    }
    const parsed = parseKasSheetPaste(text);
    if (parsed.rows.length === 0) {
      kasSheetErr =
        'Tidak ada baris mutasi kas yang terbaca. Pastikan ada kolom Keterangan dan Debit atau Kredit.';
      return;
    }
    kasSheetRows = parsed.rows.slice(0, 100);
    const notes: string[] = [`${kasSheetRows.length} baris berhasil dimuat ke tabel.`];
    if (parsed.rows.length > 100) {
      notes.push('Dibatasi 100 baris pertama per simpan.');
    }
    if (parsed.roundedCount > 0) {
      notes.push(
        `${parsed.roundedCount} nominal desimal (sen) dibulatkan otomatis ke Rupiah terdekat.`,
      );
    }
    if (parsed.clampedDates.length > 0) {
      const sample = parsed.clampedDates
        .slice(0, 2)
        .map((d) => `${d.raw} -> ${formatIsoToDmy(d.normalized)}`)
        .join(', ');
      notes.push(`Tanggal kalender disesuaikan otomatis (${sample}).`);
    }
    kasSheetNotice = notes.join(' ');
    kasSheetPaste = '';
  }

  const kasSheetComputed = $derived.by(() => {
    const startBalance = balances?.kas_balance ?? 0;
    let running = startBalance;
    let totalDebit = 0;
    let totalCredit = 0;
    let validCount = 0;
    let hasNegative = false;

    const rows = kasSheetRows.map((row) => {
      const debit = parseRupiahInput(row.debit_input) ?? 0;
      const credit = parseRupiahInput(row.credit_input) ?? 0;
      const hasContent = row.description.trim().length > 0 || debit > 0 || credit > 0;
      if (hasContent && row.description.trim().length > 0 && (debit > 0 || credit > 0)) {
        validCount += 1;
      }
      totalDebit += debit;
      totalCredit += credit;
      running += debit - credit;
      if (running < 0) hasNegative = true;
      return {
        row,
        debit,
        credit,
        runningBalance: running,
        hasContent,
      };
    });

    return {
      rows,
      startBalance,
      totalDebit,
      totalCredit,
      endBalance: running,
      validCount,
      hasNegative,
    };
  });

  async function submitKasSheetBatch(e: SubmitEvent) {
    e.preventDefault();
    if (kasSheetSaving) return;
    kasSheetErr = null;

    const filled = kasSheetComputed.rows.filter((r) => r.hasContent);
    if (filled.length === 0) {
      kasSheetErr = 'Isi minimal 1 baris mutasi kas (Keterangan dan Debit atau Kredit).';
      return;
    }
    if (filled.length > 100) {
      kasSheetErr = 'Maksimal 100 baris per sekali simpan.';
      return;
    }

    const payloadRows: Array<{
      entry_date: string | null;
      description: string;
      debit: number;
      credit: number;
    }> = [];

    let simBalance = balances?.kas_balance ?? 0;
    for (let i = 0; i < filled.length; i += 1) {
      const item = filled[i];
      const no = i + 1;
      const desc = item.row.description.trim();
      if (!desc) {
        kasSheetErr = `Keterangan pada baris ke-${no} belum diisi.`;
        return;
      }
      if (item.debit === 0 && item.credit === 0) {
        kasSheetErr = `Baris ke-${no} ("${desc}") harus memiliki nominal Debit atau Kredit lebih dari Rp0.`;
        return;
      }
      if (item.debit === item.credit) {
        kasSheetErr = `Baris ke-${no} ("${desc}") memiliki Debit dan Kredit yang sama (selisih Rp0).`;
        return;
      }
      simBalance += item.debit - item.credit;
      if (simBalance < 0) {
        kasSheetErr = `Baris ke-${no} ("${desc}") membuat saldo kas minus (${formatRupiah(simBalance)}). Catat saldo awal atau Debit terlebih dahulu.`;
        return;
      }
      payloadRows.push({
        entry_date: item.row.entry_date.trim() || null,
        description: desc,
        debit: item.debit,
        credit: item.credit,
      });
    }

    kasSheetSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
    try {
      const res = await apiRequest<{
        imported_count: number;
        kas_balance: number;
      }>(`/api/groups/${groupId}/kas-batch`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({ rows: payloadRows }),
      });
      showKasSheetModal = false;
      ledgerViewMode = 'table';
      ledgerMsg = `${res.imported_count} baris mutasi kas berhasil disimpan. Saldo Kas Grup kini ${formatRupiah(res.kas_balance)}.`;
      showToast(`${res.imported_count} baris mutasi kas tersimpan.`);
      await loadAll(true);
    } catch (err) {
      kasSheetErr =
        err instanceof ApiClientError ? err.message : 'Gagal menyimpan tabel mutasi kas.';
    } finally {
      kasSheetSaving = false;
    }
  }

  // Baris tampilan Laporan Kas kronologis ala Google Sheet (hanya transaksi yang memengaruhi akun kas)
  const kasReportTable = $derived.by(() => {
    const kasTxns = [...ledgerItems]
      .filter((txn) => txn.entries.some((e) => e.account === 'kas' && e.amount !== 0))
      .reverse();

    let running = 0;
    let totalDebit = 0;
    let totalCredit = 0;
    const rows = kasTxns.map((txn, idx) => {
      const kasDelta = txn.entries
        .filter((e) => e.account === 'kas')
        .reduce((sum, e) => sum + e.amount, 0);
      const debit = kasDelta > 0 ? kasDelta : 0;
      const credit = kasDelta < 0 ? Math.abs(kasDelta) : 0;
      totalDebit += debit;
      totalCredit += credit;
      running += kasDelta;
      const label =
        txn.reason && txn.reason.trim().length > 0 ? txn.reason.trim() : txn.summary_text;
      return {
        no: idx + 1,
        txn,
        dateLabel: formatIsoToDmy(txn.created_at),
        description: label,
        debit,
        credit,
        balance: running,
      };
    });

    return {
      rows,
      totalDebit,
      totalCredit,
      endBalance: running,
    };
  });

  const pagedKasReportRows = $derived(
    paginateItems(kasReportTable.rows, kasTablePage, kasTablePageSize),
  );

  function openReimburseModal(m: MemberBalanceSummary) {
    reimbTarget = m;
    reimbAmount = formatRupiahInput(m.balance);
    reimbNotes = '';
    reimbModalErr = null;
  }

  async function submitReimbursement(e: Event) {
    e.preventDefault();
    if (!reimbTarget) return;
    reimbModalErr = null;
    const amt = parseRupiahInput(reimbAmount);
    if (amt === null || amt <= 0) {
      reimbModalErr = `Nominal penggantian harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    if (amt > reimbTarget.balance) {
      reimbModalErr = `Nominal melebihi hak ganti ${reimbTarget.display_name} (${formatRupiah(reimbTarget.balance)}).`;
      return;
    }
    reimbSaving = true;
    ledgerMsg = null;
    ledgerInfo = null;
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
      showToast(`Penggantian ke ${name} tercatat.`);
      await loadAll(true);
    } catch (err) {
      reimbModalErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat penggantian.';
    } finally {
      reimbSaving = false;
    }
  }

  function openReverseModal(txn: LedgerTxnItem) {
    reverseTarget = txn;
    reverseReason = '';
    reverseModalErr = null;
  }

  async function submitReverseTxn(e: Event) {
    e.preventDefault();
    if (!reverseTarget) return;
    reverseModalErr = null;
    if (!reverseReason.trim()) {
      reverseModalErr = 'Alasan koreksi wajib diisi.';
      return;
    }
    reversing = true;
    ledgerMsg = null;
    ledgerInfo = null;
    try {
      await apiRequest(`/api/groups/${groupId}/ledger/${reverseTarget.id}/reverse`, {
        method: 'POST',
        body: JSON.stringify({ reason: reverseReason.trim() }),
      });
      reverseTarget = null;
      reverseReason = '';
      ledgerMsg = 'Transaksi berhasil dikoreksi melalui jurnal pembalik di buku kas.';
      showToast('Transaksi berhasil dikoreksi.');
      await loadAll(true);
    } catch (err) {
      reverseModalErr = err instanceof ApiClientError ? err.message : 'Gagal melakukan koreksi transaksi.';
    } finally {
      reversing = false;
    }
  }

  const LEDGER_KIND_BADGE: Record<LedgerTxnItem['kind'], { label: string; cls: string }> = {
    session_issue: { label: 'Terbit Tagihan', cls: 'badge-primary badge-soft' },
    session_revision: { label: 'Revisi Tagihan', cls: 'badge-info badge-soft' },
    bill_payment: { label: 'Pembayaran', cls: 'badge-success badge-soft' },
    reimbursement: { label: 'Penggantian', cls: 'badge-info badge-soft' },
    kas_income: { label: 'Pemasukan Kas', cls: 'badge-success badge-soft' },
    kas_expense: { label: 'Pakai Kas', cls: 'badge-warning badge-soft' },
    reversal: { label: 'Koreksi', cls: 'badge-error badge-soft' },
  };

  async function createSession(e: Event) {
    e.preventDefault();
    if (creatingSession) return;
    sessError = null;

    const trimmedTitle = newSessTitle.trim();
    if (!trimmedTitle) {
      sessError = 'Judul sesi atau acara wajib diisi.';
      return;
    }
    if (!newSessStart.trim()) {
      sessError = 'Tanggal mulai sesi wajib diisi.';
      return;
    }
    if (newSessEnd.trim() && newSessEnd < newSessStart) {
      sessError = 'Tanggal selesai tidak boleh lebih awal dari tanggal mulai.';
      return;
    }

    const startsIso = combineLocalDateTimeToIso(newSessStart, newSessStartTime);
    if (!startsIso) {
      sessError = 'Tanggal dan jam mulai sesi tidak valid.';
      return;
    }
    const endsIso = newSessEnd.trim()
      ? combineLocalDateTimeToIso(newSessEnd, newSessStartTime)
      : null;

    creatingSession = true;
    try {
      const parsedBudget = parseRupiahInput(newSessBudget);
      const res = await apiRequest<{ id: string }>(`/api/groups/${groupId}/sessions`, {
        method: 'POST',
        body: JSON.stringify({
          title: trimmedTitle,
          starts_at: startsIso,
          ends_at: endsIso,
          target_budget: parsedBudget && parsedBudget > 0 ? parsedBudget : null,
        }),
      });
      newSessTitle = '';
      newSessStartTime = '19:00';
      newSessEnd = '';
      newSessBudget = '';
      showCreateSessionSheet = false;
      onNavigate(`/g/${groupId}/s/${res.id}`);
    } catch (err) {
      sessError = err instanceof ApiClientError ? err.message : 'Gagal membuat sesi baru.';
    } finally {
      creatingSession = false;
    }
  }

  async function addMember(e: Event) {
    e.preventDefault();
    if (addingMember) return;
    memberNotice = null;
    memberError = null;

    const trimmedName = newMemberName.trim();
    if (!trimmedName) {
      memberError = 'Nama tampilan anggota atau tamu wajib diisi.';
      return;
    }

    addingMember = true;
    try {
      await apiRequest(`/api/groups/${groupId}/members`, {
        method: 'POST',
        body: JSON.stringify({
          display_name: trimmedName,
          phone: newMemberPhone.trim() || null,
          role: newMemberRole,
          default_weight_centi: newMemberWeight,
        }),
      });
      newMemberName = '';
      newMemberPhone = '';
      newMemberWeight = 100;
      showAddMemberSheet = false;
      memberNotice = `${trimmedName} berhasil ditambahkan ke grup.`;
      showToast(`${trimmedName} ditambahkan.`);
      await loadAll(true);
    } catch (err) {
      memberError = err instanceof ApiClientError ? err.message : 'Gagal menambah anggota.';
    } finally {
      addingMember = false;
    }
  }

  function requestRemoveMember(m: MemberItem) {
    confirmErr = null;
    confirmAction = {
      title: `Hapus ${m.display_name}?`,
      description:
        'Anggota akan dinonaktifkan dari sesi baru. Riwayat buku kas dan saldo yang sudah tercatat tetap aman dan tidak hilang.',
      confirmLabel: 'Ya, Nonaktifkan',
      tone: 'error',
      run: async () => {
        await apiRequest(`/api/groups/${groupId}/members/${m.id}`, { method: 'DELETE' });
        memberNotice = `${m.display_name} dinonaktifkan dari daftar anggota aktif.`;
        showToast(`${m.display_name} dinonaktifkan.`);
        await loadAll(true);
      },
    };
  }

  async function reactivateMember(m: MemberItem) {
    if (reactivatingMemberId) return;
    reactivatingMemberId = m.id;
    memberNotice = null;
    memberError = null;
    try {
      await apiRequest(`/api/groups/${groupId}/members/${m.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ is_active: true }),
      });
      memberNotice = `${m.display_name} berhasil diaktifkan kembali dan akan muncul di sesi baru serta tautan RSVP.`;
      showToast(`${m.display_name} diaktifkan kembali.`);
      await loadAll(true);
    } catch (err) {
      memberError = err instanceof ApiClientError ? err.message : 'Gagal mengaktifkan anggota.';
    } finally {
      reactivatingMemberId = null;
    }
  }

  function openEditMemberModal(m: MemberItem) {
    editMemberTarget = m;
    editMemberName = m.display_name;
    editMemberPhone = m.phone ?? '';
    editMemberRole = m.role === 'guest' ? 'guest' : 'member';
    editMemberWeight = m.default_weight_centi;
    editMemberActive = m.is_active === 1;
    editMemberErr = null;
  }

  async function submitEditMember(e: SubmitEvent) {
    e.preventDefault();
    if (!editMemberTarget || savingEditMember) return;
    editMemberErr = null;
    const trimmedName = editMemberName.trim();
    if (!trimmedName || trimmedName.length > 60) {
      editMemberErr = 'Nama tampilan wajib diisi (maksimal 60 karakter).';
      return;
    }

    savingEditMember = true;
    try {
      const payload: Record<string, unknown> = {
        display_name: trimmedName,
        phone: editMemberPhone.trim(),
        default_weight_centi: editMemberWeight,
      };
      if (editMemberTarget.role !== 'host') {
        payload.role = editMemberRole;
        payload.is_active = editMemberActive;
      }
      await apiRequest(`/api/groups/${groupId}/members/${editMemberTarget.id}`, {
        method: 'PATCH',
        body: JSON.stringify(payload),
      });
      const reactivated = editMemberTarget.is_active === 0 && editMemberActive;
      editMemberTarget = null;
      memberError = null;
      memberNotice = reactivated
        ? `${trimmedName} berhasil diperbarui dan diaktifkan kembali.`
        : `Data anggota ${trimmedName} berhasil diperbarui.`;
      showToast(reactivated ? `${trimmedName} diaktifkan kembali.` : `Data ${trimmedName} disimpan.`);
      await loadAll(true);
    } catch (err) {
      editMemberErr =
        err instanceof ApiClientError ? err.message : 'Gagal memperbarui data anggota.';
    } finally {
      savingEditMember = false;
    }
  }

  function addTemplateCost() {
    tplError = null;
    const price = parseRupiahInput(tplPrice);
    if (!tplLabel.trim()) {
      tplError = 'Isi nama pos biaya bawaan terlebih dahulu.';
      return;
    }
    if (price === null || price < 0) {
      tplError = 'Masukkan nominal Rupiah yang valid untuk pos biaya.';
      return;
    }
    scCostItems = [
      ...scCostItems,
      { category: tplCat, label: tplLabel.trim(), quantity: 1, unit_price: price },
    ];
    tplLabel = '';
    tplPrice = '';
  }

  async function createSchedule(e: Event) {
    e.preventDefault();
    if (creatingSchedule) return;
    scheduleNotice = null;
    scheduleError = null;
    tplError = null;

    const trimmedName = scName.trim();
    if (!trimmedName) {
      scheduleError = 'Nama jadwal rutin wajib diisi.';
      return;
    }
    if (!scTime.trim()) {
      scheduleError = 'Jam mulai wajib diisi.';
      return;
    }

    const rrule =
      scFreq === 'weekly'
        ? `FREQ=WEEKLY;BYDAY=${scDay}`
        : scFreq === 'biweekly'
          ? `FREQ=WEEKLY;INTERVAL=2;BYDAY=${scDay}`
          : `FREQ=MONTHLY;BYMONTHDAY=${scMonthDay}`;

    creatingSchedule = true;
    try {
      await apiRequest(`/api/groups/${groupId}/schedules`, {
        method: 'POST',
        body: JSON.stringify({
          name: trimmedName,
          rrule,
          default_start_time: scTime,
          lead_days: scLeadDays,
          cost_template: scCostItems,
        }),
      });
      scName = '';
      scCostItems = [];
      showCreateScheduleSheet = false;
      scheduleNotice = `Jadwal "${trimmedName}" tersimpan. Sesi baru dibuat otomatis sesuai jadwal.`;
      showToast('Jadwal rutin dibuat.');
      await loadAll(true);
    } catch (err) {
      scheduleError = err instanceof ApiClientError ? err.message : 'Gagal membuat jadwal rutin.';
    } finally {
      creatingSchedule = false;
    }
  }

  async function toggleSchedule(s: ScheduleItem) {
    if (togglingScheduleId === s.id) return;
    togglingScheduleId = s.id;
    scheduleError = null;
    try {
      await apiRequest(`/api/groups/${groupId}/schedules/${s.id}`, {
        method: 'PATCH',
        body: JSON.stringify({ active: !s.active }),
      });
      showToast(!s.active ? `Jadwal "${s.name}" diaktifkan.` : `Jadwal "${s.name}" dijeda.`);
      await loadAll(true);
    } catch (err) {
      scheduleError = err instanceof ApiClientError ? err.message : 'Gagal mengubah status jadwal.';
    } finally {
      togglingScheduleId = null;
    }
  }

  function requestDeleteSchedule(s: ScheduleItem) {
    confirmErr = null;
    confirmAction = {
      title: `Hapus jadwal "${s.name}"?`,
      description:
        'Jadwal rutin ini akan berhenti membuat sesi otomatis di masa depan. Sesi yang sudah terbentuk tidak ikut terhapus.',
      confirmLabel: 'Ya, Hapus Jadwal',
      tone: 'error',
      run: async () => {
        await apiRequest(`/api/groups/${groupId}/schedules/${s.id}`, { method: 'DELETE' });
        scheduleNotice = `Jadwal "${s.name}" berhasil dihapus.`;
        showToast('Jadwal rutin dihapus.');
        await loadAll(true);
      },
    };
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
    if (savingSettings) return;
    settingsNotice = null;
    settingsError = null;

    const trimmedName = editName.trim();
    if (!trimmedName) {
      settingsError = 'Nama grup tidak boleh kosong.';
      return;
    }
    const incompleteAccounts = editAccounts.filter(
      (a) => (a.label.trim() && !a.number.trim()) || (!a.label.trim() && a.number.trim()),
    );
    if (incompleteAccounts.length > 0) {
      settingsError = 'Lengkapi nama bank/e-wallet dan nomor rekening pada setiap baris, atau hapus baris kosong.';
      return;
    }

    savingSettings = true;
    try {
      await apiRequest(`/api/groups/${groupId}`, {
        method: 'PATCH',
        body: JSON.stringify({
          name: trimmedName,
          rounding_unit: editRounding,
          payment_instructions: {
            accounts: editAccounts
              .filter((a) => a.label.trim() && a.number.trim())
              .map((a) => ({
                label: a.label.trim(),
                number: a.number.trim(),
                holder: a.holder.trim(),
              })),
            host_wa_opt_in: editHostWa.trim() || null,
            note: editNote.trim() || null,
          },
        }),
      });
      settingsNotice = 'Pengaturan grup tersimpan (pembulatan baru berlaku untuk sesi yang belum ditagih).';
      showToast('Pengaturan grup disimpan.');
      await loadAll(false);
      await onGroupsChanged();
    } catch (err) {
      settingsError = err instanceof ApiClientError ? err.message : 'Gagal menyimpan pengaturan grup.';
    } finally {
      savingSettings = false;
    }
  }

  function requestResetShareToken() {
    confirmErr = null;
    confirmAction = {
      title: 'Perbarui tautan berbagi grup?',
      description:
        'Tautan lama yang pernah dibagikan di WhatsApp akan langsung tidak berlaku lagi. Perubahan form pengaturan yang belum disimpan tetap aman.',
      confirmLabel: 'Ya, Perbarui Tautan',
      tone: 'warning',
      run: async () => {
        await apiRequest(`/api/groups/${groupId}/reset-share-token`, { method: 'POST' });
        settingsNotice = 'Tautan berbagi grup berhasil diperbarui. Bagikan tautan baru ke grup WhatsApp.';
        showToast('Share Link grup diperbarui.');
        await loadAll(true);
      },
    };
  }

  function requestToggleArchive() {
    if (!group) return;
    const willArchive = group.status === 'active';
    confirmErr = null;
    confirmAction = {
      title: willArchive ? `Arsipkan grup "${group.name}"?` : `Aktifkan kembali "${group.name}"?`,
      description: willArchive
        ? 'Jadwal rutin akan dijeda dan tautan berbagi publik dinonaktifkan. Seluruh riwayat buku kas tetap tersimpan.'
        : 'Grup akan kembali aktif sehingga sesi baru dan tautan berbagi dapat digunakan lagi.',
      confirmLabel: willArchive ? 'Ya, Arsipkan' : 'Ya, Aktifkan',
      tone: willArchive ? 'error' : 'warning',
      run: async () => {
        const next = willArchive ? 'archived' : 'active';
        await apiRequest(`/api/groups/${groupId}`, {
          method: 'PATCH',
          body: JSON.stringify({ status: next }),
        });
        settingsNotice = willArchive ? 'Grup telah diarsipkan.' : 'Grup kembali aktif.';
        showToast(willArchive ? 'Grup diarsipkan.' : 'Grup diaktifkan.');
        await loadAll(true);
        await onGroupsChanged();
      },
    };
  }

  async function copyShareLink() {
    if (!group || typeof window === 'undefined') return;
    const url = `${window.location.origin}/share/${group.share_token}`;
    try {
      if (!navigator.clipboard) throw new Error('Clipboard API unavailable');
      await navigator.clipboard.writeText(url);
      copiedShare = true;
      showToast('Share Link grup disalin!');
      if (copiedShareTimer) clearTimeout(copiedShareTimer);
      copiedShareTimer = setTimeout(() => (copiedShare = false), 2000);
    } catch {
      showToast('Gagal menyalin otomatis. Salin tautan dari tombol Bagikan WA.');
    }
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
    try {
      if (!navigator.clipboard) throw new Error('Clipboard API unavailable');
      await navigator.clipboard.writeText(buildOverdueGroupReminderMessage(group.name, reminders, shareUrl));
      showToast('Daftar pengingat massal H+1 disalin!');
    } catch {
      showToast('Gagal menyalin otomatis. Gunakan tombol Ingatkan WA per peserta.');
    }
  }
</script>

{#snippet createSessionForm(inSheet: boolean)}
  <form class={inSheet ? 'flex flex-col gap-3.5 pt-1' : 'flex flex-col gap-3.5 p-5'} onsubmit={createSession} novalidate>
    <h2 class="font-display text-base font-bold text-base-content">Buat Sesi atau Acara Baru</h2>
    <label class="flex flex-col gap-1.5 text-xs">
      <span class="font-semibold text-base-content/85">Judul Sesi / Acara</span>
      <input
        type="text"
        name="session_title"
        data-autofocus
        class={sessError && !newSessTitle.trim() ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
        placeholder="Mis. Futsal Kamis 18 Des atau Outing Vila"
        bind:value={newSessTitle}
        oninput={() => {
          if (sessError) sessError = null;
        }}
        maxlength="80"
        aria-invalid={Boolean(sessError && !newSessTitle.trim())}
        aria-describedby={sessError ? 'gd-sess-error' : undefined}
        required
      />
    </label>
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Tanggal Mulai</span>
        <input
          type="date"
          name="session_start"
          class="input min-h-11 w-full rounded-xl"
          bind:value={newSessStart}
          onchange={() => {
            if (newSessEnd && newSessStart && newSessEnd < newSessStart) newSessEnd = newSessStart;
            if (sessError) sessError = null;
          }}
          required
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Jam Mulai</span>
        <input
          type="time"
          name="session_start_time"
          class="input num min-h-11 w-full rounded-xl"
          bind:value={newSessStartTime}
          onchange={() => {
            if (sessError) sessError = null;
          }}
          required
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Tanggal Selesai (opsional)</span>
        <input
          type="date"
          name="session_end"
          min={newSessStart}
          class="input min-h-11 w-full rounded-xl"
          bind:value={newSessEnd}
          onchange={() => {
            if (sessError) sessError = null;
          }}
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Target Budget Rp (opsional)</span>
        <input
          type="text"
          name="session_budget"
          inputmode="numeric"
          autocomplete="off"
          class="input num min-h-11 w-full rounded-xl"
          placeholder="Mis. 500.000"
          value={newSessBudget}
          oninput={(e) => {
            newSessBudget = applyRupiahInput(e.currentTarget);
            if (sessError) sessError = null;
          }}
        />
      </label>
    </div>

    {#if sessError}
      <div id="gd-sess-error" role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} class="shrink-0" />
        <span>{sessError}</span>
      </div>
    {/if}

    <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
      {#if inSheet}
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={creatingSession}
          onclick={() => (showCreateSessionSheet = false)}
        >
          Batal
        </button>
      {/if}
      <button
        type="submit"
        class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
        disabled={creatingSession}
      >
        <Icon name="plus" size={15} />
        <span>{creatingSession ? 'Membuat…' : 'Buat Sesi'}</span>
      </button>
    </div>
  </form>
{/snippet}

{#snippet addMemberForm(inSheet: boolean)}
  <form class={inSheet ? 'flex flex-col gap-3.5 pt-1' : 'flex flex-col gap-3.5 p-5'} onsubmit={addMember} novalidate>
    <h2 class="font-display text-base font-bold text-base-content">Tambah Anggota atau Tamu</h2>
    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Nama Tampilan (wajib)</span>
        <input
          type="text"
          name="member_name"
          data-autofocus
          autocomplete="name"
          class={memberError && !newMemberName.trim() ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
          placeholder="Mis. Budi Santoso"
          bind:value={newMemberName}
          oninput={() => {
            if (memberError) memberError = null;
          }}
          maxlength="60"
          aria-invalid={Boolean(memberError && !newMemberName.trim())}
          aria-describedby={memberError ? 'gd-member-error' : undefined}
          required
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Nomor WhatsApp (opsional, privat)</span>
        <input
          type="tel"
          name="member_phone"
          inputmode="tel"
          autocomplete="tel"
          spellcheck="false"
          class="input min-h-11 w-full rounded-xl"
          placeholder="Mis. 08123456789"
          bind:value={newMemberPhone}
        />
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Peran</span>
        <select name="member_role" class="select min-h-11 w-full rounded-xl" bind:value={newMemberRole}>
          <option value="member">Anggota tetap</option>
          <option value="guest">Tamu (cukup nama)</option>
        </select>
      </label>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Bobot Porsi Bawaan</span>
        <select name="member_weight" class="select min-h-11 w-full rounded-xl" bind:value={newMemberWeight}>
          <option value={50}>0,5× (anak / separuh porsi)</option>
          <option value={100}>1× (porsi standar)</option>
          <option value={120}>1,2× (tarif tamu)</option>
          <option value={200}>2× (keluarga / 2 orang)</option>
        </select>
      </label>
    </div>

    {#if memberError}
      <div id="gd-member-error" role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} class="shrink-0" />
        <span>{memberError}</span>
      </div>
    {/if}

    <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
      {#if inSheet}
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={addingMember}
          onclick={() => (showAddMemberSheet = false)}
        >
          Batal
        </button>
      {/if}
      <button
        type="submit"
        class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
        disabled={addingMember}
      >
        <Icon name="plus" size={15} />
        <span>{addingMember ? 'Menyimpan…' : 'Tambah ke Grup'}</span>
      </button>
    </div>
  </form>
{/snippet}

{#snippet createScheduleForm(inSheet: boolean)}
  <form class={inSheet ? 'flex flex-col gap-3.5 pt-1' : 'flex flex-col gap-3.5 p-5'} onsubmit={createSchedule} novalidate>
    <h2 class="font-display text-base font-bold text-base-content">Buat Jadwal Rutin Otomatis</h2>
    <label class="flex flex-col gap-1.5 text-xs">
      <span class="font-semibold text-base-content/85">Nama Jadwal</span>
      <input
        type="text"
        name="schedule_name"
        data-autofocus
        class={scheduleError && !scName.trim() ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
        placeholder="Mis. Futsal Kamis Rutin"
        bind:value={scName}
        oninput={() => {
          if (scheduleError) scheduleError = null;
        }}
        maxlength="80"
        aria-invalid={Boolean(scheduleError && !scName.trim())}
        aria-describedby={scheduleError ? 'gd-schedule-error' : undefined}
        required
      />
    </label>

    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Frekuensi</span>
        <select name="schedule_freq" class="select min-h-11 w-full rounded-xl" bind:value={scFreq}>
          <option value="weekly">Mingguan</option>
          <option value="biweekly">Dua mingguan</option>
          <option value="monthly">Bulanan</option>
        </select>
      </label>

      {#if scFreq === 'monthly'}
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Tanggal tiap bulan (1-28)</span>
          <input
            type="number"
            name="schedule_month_day"
            min="1"
            max="28"
            class="input num min-h-11 w-full rounded-xl"
            bind:value={scMonthDay}
          />
        </label>
      {:else}
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Hari main</span>
          <select name="schedule_day" class="select min-h-11 w-full rounded-xl" bind:value={scDay}>
            <option value="MO">Senin</option>
            <option value="TU">Selasa</option>
            <option value="WE">Rabu</option>
            <option value="TH">Kamis</option>
            <option value="FR">Jumat</option>
            <option value="SA">Sabtu</option>
            <option value="SU">Minggu</option>
          </select>
        </label>
      {/if}

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Jam Mulai</span>
        <input
          type="time"
          name="schedule_time"
          class="input num min-h-11 w-full rounded-xl"
          bind:value={scTime}
          required
        />
      </label>

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Buat sesi otomatis sebelum main</span>
        <select name="schedule_lead" class="select min-h-11 w-full rounded-xl" bind:value={scLeadDays}>
          <option value={1}>1 hari sebelum main</option>
          <option value={2}>2 hari sebelum main</option>
          <option value={3}>3 hari sebelum main</option>
          <option value={5}>5 hari sebelum main</option>
          <option value={7}>7 hari sebelum main</option>
        </select>
      </label>
    </div>

    <div class="rounded-xl border border-base-300/80 bg-base-200/50 p-3.5 flex flex-col gap-2.5">
      <span class="text-xs font-semibold text-base-content">Pos Biaya Bawaan (opsional)</span>
      <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
        <label class="flex flex-col gap-1 text-xs">
          <span class="text-base-content/75">Kategori</span>
          <select name="tpl_cat" class="select min-h-11 w-full rounded-xl bg-base-100" bind:value={tplCat}>
            {#each group?.suggested_categories ?? ['Lapangan', 'Wasit', 'Minuman', 'Lainnya'] as c}
              <option value={c}>{c}</option>
            {/each}
          </select>
        </label>
        <label class="flex flex-col gap-1 text-xs">
          <span class="text-base-content/75">Nama Pos</span>
          <input
            type="text"
            name="tpl_label"
            class="input min-h-11 w-full rounded-xl bg-base-100"
            placeholder="Mis. Sewa Lapangan"
            bind:value={tplLabel}
            oninput={() => (tplError = null)}
          />
        </label>
        <label class="flex flex-col gap-1 text-xs">
          <span class="text-base-content/75">Nominal (Rp)</span>
          <input
            type="text"
            name="tpl_price"
            inputmode="numeric"
            autocomplete="off"
            class="input num min-h-11 w-full rounded-xl bg-base-100"
            placeholder="Mis. 350.000"
            value={tplPrice}
            oninput={(e) => {
              tplPrice = applyRupiahInput(e.currentTarget);
              tplError = null;
            }}
          />
        </label>
        <div class="flex items-end">
          <button type="button" class="btn btn-outline min-h-11 w-full rounded-xl text-xs font-semibold" onclick={addTemplateCost}>
            + Tambah Pos Bawaan
          </button>
        </div>
      </div>

      {#if tplError}
        <p role="alert" class="text-xs font-medium text-error">{tplError}</p>
      {/if}

      {#if scCostItems.length > 0}
        <ul class="divide-y divide-base-300/70 rounded-xl bg-base-100 px-3 text-xs">
          {#each scCostItems as item, idx}
            <li class="flex items-center justify-between gap-2 py-2">
              <span class="min-w-0 truncate">
                <strong>{item.category}</strong>: {item.label} ({formatRupiah(item.unit_price)})
              </span>
              <button
                type="button"
                class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs text-error"
                aria-label={`Hapus pos bawaan ${item.label}`}
                onclick={() => (scCostItems = scCostItems.filter((_, i) => i !== idx))}
              >
                Hapus
              </button>
            </li>
          {/each}
        </ul>
      {/if}
    </div>

    {#if scheduleError}
      <div id="gd-schedule-error" role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} class="shrink-0" />
        <span>{scheduleError}</span>
      </div>
    {/if}

    <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
      {#if inSheet}
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={creatingSchedule}
          onclick={() => (showCreateScheduleSheet = false)}
        >
          Batal
        </button>
      {/if}
      <button
        type="submit"
        class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
        disabled={creatingSchedule}
      >
        {creatingSchedule ? 'Menyimpan…' : 'Simpan Jadwal'}
      </button>
    </div>
  </form>
{/snippet}

<section class="mx-auto flex w-full min-w-0 max-w-3xl flex-col gap-5">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button
      type="button"
      class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5"
      onclick={() => onNavigate('/')}
    >
      <Icon name="arrow-left" size={14} />
      <span>Semua Grup</span>
    </button>
    {#if group}
      <div class="flex flex-wrap items-center gap-2">
        <a
          href={buildShareGroupWaHref()}
          target="_blank"
          rel="noopener noreferrer"
          class="btn btn-success btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
        >
          <Icon name="message" size={14} />
          <span>Bagikan WA</span>
        </a>
        <button
          type="button"
          class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
          onclick={copyShareLink}
        >
          <SwapIcon active={copiedShare} idleIcon="link" size={14} />
          <span>{copiedShare ? 'Tautan Disalin' : 'Salin Share Link'}</span>
        </button>
      </div>
    {/if}
  </div>

  {#if loading}
    <div class="flex flex-col gap-4" role="status" aria-busy="true" aria-label="Memuat data grup">
      <div class="skeleton h-20 w-full rounded-box"></div>
      <div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
        <div class="skeleton h-20 w-full rounded-box"></div>
      </div>
      <div class="skeleton h-12 w-full rounded-box"></div>
      <div class="skeleton h-44 w-full rounded-box"></div>
    </div>
  {:else if loadError || !group}
    <div role="alert" class="alert alert-error alert-soft flex flex-wrap items-center justify-between gap-3 text-sm">
      <div class="flex items-center gap-2">
        <Icon name="alert" size={16} class="shrink-0" />
        <span>{loadError ?? 'Grup tidak ditemukan.'}</span>
      </div>
      <button
        type="button"
        class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold"
        onclick={() => loadAll(false)}
      >
        Coba Lagi
      </button>
    </div>
  {:else}
    <!-- Header Grup + 4-Angka Buku Kas Interaktif (Apple Inset Surface) -->
    <div class="pt-inset-group overflow-hidden">
      <div class="px-5 py-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <h1 class="text-2xl font-bold text-base-content">{group.name}</h1>
              {#if group.status !== 'active'}
                <span class="badge badge-neutral badge-soft badge-sm gap-1">
                  <Icon name="archive" size={11} />
                  Diarsipkan
                </span>
              {/if}
              {#if group.plan === 'pro'}
                <span class="badge badge-primary badge-soft badge-sm gap-1">
                  <Icon name="star" size={11} />
                  Host Pro
                </span>
              {/if}
            </div>
            <p class="mt-1 text-xs text-base-content/70">
              Pembulatan <span class="num font-medium text-base-content">{formatRupiah(group.rounding_unit)}</span>
              · <span class="num">{members.filter((m) => m.is_active === 1).length}</span> anggota aktif
              · <span class="num">{schedules.filter((s) => s.active).length}</span> jadwal rutin
            </p>
          </div>
        </div>
      </div>

      <!-- Strip 4-Angka Buku Kas Interaktif (High-contrast >= 5.8:1 & Distinct Liability Polarity) -->
      {#if balances}
        <div class="pt-cash-strip !border-b-0" aria-label="Ringkasan posisi kas grup">
          <button
            type="button"
            class="pt-cash-cell pt-row-interactive text-left"
            onclick={() => {
              if (balances && balances.kas_balance > 0) openKasExpenseModal();
              else openKasIncomeModal();
            }}
          >
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/70">Kas Grup</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.kas_balance < 0 ? 'text-error' : 'text-success'}">
              {formatRupiah(balances.kas_balance)}
            </strong>
            <span class="text-[11px] text-base-content/70">
              {balances.kas_balance < 0
                ? 'Defisit kas · Ketuk input kas'
                : balances.kas_balance > 0
                  ? 'Ketuk untuk pakai kas'
                  : 'Ketuk untuk input saldo awal'}
            </span>
          </button>
          <button
            type="button"
            class="pt-cash-cell pt-row-interactive text-left"
            onclick={() => switchTab('ledger')}
          >
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/70">Dana di Bendahara</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(balances.treasury_balance)}
            </strong>
            <span class="text-[11px] text-base-content/70">
              {balances.treasury_balance < 0 ? 'Penggantian didahulukan' : 'Uang setoran yang dipegang'}
            </span>
          </button>
          <button
            type="button"
            class="pt-cash-cell pt-row-interactive text-left"
            onclick={() => {
              if (reminders.length > 0) showRemindersDrawer = true;
              switchTab('sessions');
            }}
          >
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/70">Tagihan Terbuka</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.total_open_bills > 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(balances.total_open_bills)}
            </strong>
            <span class="text-[11px] text-base-content/70">Belum dilunasi anggota</span>
          </button>
          <button
            type="button"
            class="pt-cash-cell pt-row-interactive text-left"
            onclick={() => switchTab('ledger')}
          >
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/70">Perlu Diganti</span>
            <strong class="num text-lg sm:text-xl font-bold {balances.total_to_reimburse > 0 ? 'text-info' : 'text-base-content/75'}">
              {formatRupiah(balances.total_to_reimburse)}
            </strong>
            <span class="text-[11px] text-base-content/70">Hak kredit penalang</span>
          </button>
        </div>
      {/if}
    </div>

    <!-- Kartu "Ingatkan X orang" H+1 lintas sesi grup (PP-SHR-02) -->
    {#if reminders.length > 0}
      <div class="rounded-box border border-warning/40 bg-warning/10 p-4 flex flex-col gap-3">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-start gap-2.5 min-w-0">
            <Icon name="bell" size={18} class="text-warning mt-0.5 shrink-0" />
            <div class="min-w-0">
              <p class="font-semibold text-sm text-base-content">
                Ingatkan {reminders.length} orang (lewat 24 jam belum lunas)
              </p>
              <p class="text-xs text-base-content/75">
                Tagihan terbuka bisa langsung diingatkan ke WhatsApp secara massal atau per orang.
              </p>
            </div>
          </div>
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
              onclick={copyBulkReminders}
            >
              <Icon name="copy" size={13} />
              <span>Salin Massal</span>
            </button>
            <button
              type="button"
              class="btn btn-warning min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
              aria-expanded={showRemindersDrawer}
              aria-controls="gd-reminders-drawer"
              onclick={() => (showRemindersDrawer = !showRemindersDrawer)}
            >
              <span>{showRemindersDrawer ? 'Tutup Daftar' : 'Buka Daftar'}</span>
              <Icon
                name="chevron-down"
                size={13}
                class={showRemindersDrawer ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
              />
            </button>
          </div>
        </div>
        {#if showRemindersDrawer}
          <div id="gd-reminders-drawer" class="pt-inset-group overflow-hidden divide-y divide-base-300/70" transition:drawerReveal>
            {#each reminders as r (r.bill_id)}
              <div class="flex flex-wrap items-center justify-between gap-2 px-3.5 py-2.5 text-xs">
                <div class="min-w-0">
                  <span class="font-semibold text-base-content">{r.display_name}</span>
                  <span class="text-base-content/70"> · {r.session_title}</span>
                  <span class="block sm:inline text-base-content/75">
                    · Sisa <strong class="num text-base-content">{formatRupiah(r.remaining_due)}</strong>
                  </span>
                </div>
                <a
                  href={buildReminderWaHref(r)}
                  target="_blank"
                  rel="noopener noreferrer"
                  aria-label={`Ingatkan ${r.display_name} lewat WhatsApp`}
                  class="btn btn-success btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                >
                  <Icon name="message" size={13} />
                  <span>Ingatkan WA</span>
                </a>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    {/if}

    <!-- Bilah Tab Segmented (Scrollable di dalam 390px, WAI-ARIA + Navigasi Panah) -->
    <div class="w-full min-w-0 overflow-x-auto pb-0.5">
      <div role="tablist" aria-label="Bagian beranda grup" class="pt-segmented">
        <button
          id="gd-tab-sessions"
          type="button"
          role="tab"
          aria-selected={tab === 'sessions'}
          aria-controls="gd-panel-sessions"
          tabindex={tab === 'sessions' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('sessions')}
          onkeydown={(e) => handleTabKeydown(e, 0)}
        >
          Sesi ({sessions.length})
        </button>
        <button
          id="gd-tab-ledger"
          type="button"
          role="tab"
          aria-selected={tab === 'ledger'}
          aria-controls="gd-panel-ledger"
          tabindex={tab === 'ledger' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('ledger')}
          onkeydown={(e) => handleTabKeydown(e, 1)}
        >
          Kas &amp; Saldo
        </button>
        <button
          id="gd-tab-members"
          type="button"
          role="tab"
          aria-selected={tab === 'members'}
          aria-controls="gd-panel-members"
          tabindex={tab === 'members' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('members')}
          onkeydown={(e) => handleTabKeydown(e, 2)}
        >
          Anggota ({members.length})
        </button>
        <button
          id="gd-tab-schedules"
          type="button"
          role="tab"
          aria-selected={tab === 'schedules'}
          aria-controls="gd-panel-schedules"
          tabindex={tab === 'schedules' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('schedules')}
          onkeydown={(e) => handleTabKeydown(e, 3)}
        >
          Jadwal ({schedules.length})
        </button>
        <button
          id="gd-tab-settings"
          type="button"
          role="tab"
          aria-selected={tab === 'settings'}
          aria-controls="gd-panel-settings"
          tabindex={tab === 'settings' ? 0 : -1}
          class="pt-seg-btn"
          onclick={() => switchTab('settings')}
          onkeydown={(e) => handleTabKeydown(e, 4)}
        >
          Pengaturan
        </button>
      </div>
    </div>

    <!-- PANEL 1: SESI -->
    {#if tab === 'sessions'}
      <div id="gd-panel-sessions" role="tabpanel" aria-labelledby="gd-tab-sessions" class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="font-display text-base font-bold text-base-content">Daftar Sesi ({sessions.length})</h2>
          {#if sessions.length > 0}
            <button
              type="button"
              class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
              onclick={() => {
                sessError = null;
                showCreateSessionSheet = true;
              }}
            >
              <Icon name="plus" size={15} />
              <span>Sesi Baru</span>
            </button>
          {/if}
        </div>

        {#if sessions.length === 0}
          <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
            Belum ada sesi di grup ini. Buat sesi pertama Anda di bawah ini.
          </div>
          <div class="pt-inset-group">
            {@render createSessionForm(false)}
          </div>
        {:else}
          <div class="pt-inset-group overflow-hidden">
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedSessions.items as s (s.id)}
                <button
                  type="button"
                  class="pt-row-interactive flex min-h-16 w-full flex-wrap items-center justify-between gap-2 px-4 py-3.5 text-left sm:px-5"
                  onclick={() => onNavigate(`/g/${groupId}/s/${s.id}`)}
                >
                  <div class="min-w-0">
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
                      {#if (s.revision_count ?? 0) > 0}
                        <span class="badge badge-secondary badge-soft badge-xs num">
                          Direvisi ×{s.revision_count}
                        </span>
                      {/if}
                    </div>
                    <p class="mt-0.5 text-xs text-base-content/70">
                      {formatSessionScheduleId(s.starts_at, s.ends_at)}
                      · Total <span class="num font-medium text-base-content/85">{formatRupiah(s.total_cost)}</span>
                      {#if s.status !== 'draft'}
                        · Lunas <span class="num font-medium text-base-content/85">{s.paid_count}/{s.billed_count}</span>
                      {/if}
                    </p>
                  </div>
                  <span class="inline-flex shrink-0 items-center gap-1 text-xs font-semibold text-primary">
                    <span>Buka</span>
                    <Icon name="arrow-right" size={14} />
                  </span>
                </button>
              {/each}
            </div>
            <PaginationBar
              totalItems={sortedSessions.length}
              bind:page={sessionsPage}
              bind:pageSize={sessionsPageSize}
              itemLabel="sesi"
            />
          </div>
        {/if}
      </div>

    <!-- PANEL 2: KAS & SALDO -->
    {:else if tab === 'ledger'}
      <div id="gd-panel-ledger" role="tabpanel" aria-labelledby="gd-tab-ledger" class="flex flex-col gap-4">
        {#if ledgerMsg}
          <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
            <Icon name="check-circle" size={16} class="shrink-0" />
            <span>{ledgerMsg}</span>
          </div>
        {/if}
        {#if ledgerInfo}
          <div role="status" aria-live="polite" class="alert alert-info alert-soft text-sm">
            <Icon name="info" size={16} class="shrink-0" />
            <span>{ledgerInfo}</span>
          </div>
        {/if}
        {#if ledgerErr}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{ledgerErr}</span>
          </div>
        {/if}

        {#if balances}
          <div class="pt-inset-group overflow-hidden">
            <div class="flex flex-wrap items-center justify-between gap-2 border-b border-base-300/70 px-4 py-3.5 sm:px-5">
              <div>
                <h2 class="font-display text-base font-bold text-base-content">Saldo Anggota</h2>
                <p class="text-xs text-base-content/70">Dihitung langsung dari catatan buku kas grup.</p>
              </div>
              <div class="flex flex-wrap items-center gap-2">
                <button
                  type="button"
                  class="btn btn-primary min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                  onclick={openKasSheetModal}
                >
                  <Icon name="receipt" size={14} />
                  <span>Input Tabel Kas (Sheet)</span>
                </button>
                <button
                  type="button"
                  class="btn btn-outline btn-success min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                  onclick={openKasIncomeModal}
                >
                  <Icon name="plus" size={14} />
                  <span>Kas Masuk</span>
                </button>
                <button
                  type="button"
                  class="btn btn-outline btn-warning min-h-11 rounded-xl px-3.5 text-xs font-semibold"
                  disabled={balances.kas_balance <= 0}
                  onclick={openKasExpenseModal}
                >
                  - Kas Keluar
                </button>
              </div>
            </div>

            {#if balances.kas_balance === 0 && ledgerItems.length === 0}
              <div class="border-b border-base-300/70 bg-primary/5 px-4 py-3 sm:px-5 flex flex-wrap items-center justify-between gap-2 text-xs">
                <span class="text-base-content/85">
                  Pindahan dari Google Sheet? Tempel langsung tabel <strong>NO · TGL · KETERANGAN · DEBIT · KREDIT · SALDO</strong> atau ketik per baris agar laporan kas langsung rapi.
                </span>
                <button
                  type="button"
                  class="btn btn-primary btn-xs min-h-9 rounded-lg px-3 font-semibold"
                  onclick={openKasSheetModal}
                >
                  + Impor / Input Tabel Kas
                </button>
              </div>
            {/if}

            {#if balances.members.length === 0}
              <p class="p-5 text-sm text-base-content/70">Belum ada saldo anggota.</p>
            {:else}
              <div class="pt-scroll-list divide-y divide-base-300/70">
                {#each pagedBalanceMembers.items as m (m.member_id)}
                  <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 sm:px-5">
                    <div class="min-w-0">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <span class="font-semibold text-sm text-base-content">{m.display_name}</span>
                        {#if m.balance > 0}
                          <span class="badge badge-info badge-soft badge-xs gap-1">
                            <Icon name="check" size={10} />
                            Perlu Diganti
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
                      <p class="mt-0.5 text-xs text-base-content/70">
                        {#if m.open_bills_count > 0}
                          {m.open_bills_count} tagihan terbuka ({formatRupiah(m.open_bills_remaining)})
                        {:else if m.balance > 0}
                          Hak ganti dari talangan atau kelebihan bayar
                        {:else}
                          Tidak ada tunggakan
                        {/if}
                      </p>
                    </div>
                    <div class="flex items-center gap-2.5">
                      <span
                        class={m.balance > 0
                          ? 'num font-bold text-sm text-info'
                          : m.balance < 0
                            ? 'num font-bold text-sm text-warning'
                            : 'num font-semibold text-sm text-base-content/70'}
                      >
                        {m.balance > 0 ? `+${formatRupiah(m.balance)}` : formatRupiah(m.balance)}
                      </span>
                      {#if m.balance > 0}
                        <button
                          type="button"
                          aria-label={`Catat penggantian untuk ${m.display_name}`}
                          class="btn btn-outline btn-success min-h-11 rounded-xl px-4 text-xs font-semibold"
                          onclick={() => openReimburseModal(m)}
                        >
                          Ganti
                        </button>
                      {/if}
                    </div>
                  </div>
                {/each}
              </div>
              <PaginationBar
                totalItems={balances.members.length}
                bind:page={balancesPage}
                bind:pageSize={balancesPageSize}
                itemLabel="anggota"
              />
            {/if}
          </div>
        {/if}

        <div class="pt-inset-group overflow-hidden">
          <div class="flex flex-col gap-3 border-b border-base-300/70 px-4 py-4 sm:flex-row sm:items-center sm:justify-between sm:px-5">
            <div class="flex flex-wrap items-center gap-2.5">
              <h2 class="font-display text-base font-bold text-base-content">Laporan &amp; Riwayat Buku Kas</h2>
              <div class="inline-flex rounded-xl bg-base-200/80 p-1 text-xs" role="group" aria-label="Mode tampilan buku kas">
                <button
                  type="button"
                  class={ledgerViewMode === 'table'
                    ? 'rounded-lg bg-base-100 px-3 py-1.5 font-semibold text-base-content shadow-xs'
                    : 'rounded-lg px-3 py-1.5 font-medium text-base-content/70 hover:text-base-content'}
                  onclick={() => (ledgerViewMode = 'table')}
                >
                  Tabel Kas
                </button>
                <button
                  type="button"
                  class={ledgerViewMode === 'cards'
                    ? 'rounded-lg bg-base-100 px-3 py-1.5 font-semibold text-base-content shadow-xs'
                    : 'rounded-lg px-3 py-1.5 font-medium text-base-content/70 hover:text-base-content'}
                  onclick={() => (ledgerViewMode = 'cards')}
                >
                  Riwayat Detail
                </button>
              </div>
            </div>
            {#if ledgerViewMode === 'cards'}
              <div class="flex flex-col gap-2 sm:flex-row sm:items-center">
                <select
                  aria-label="Filter riwayat berdasarkan anggota"
                  class="select min-h-11 w-full rounded-xl text-xs sm:w-40"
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
                  class="select min-h-11 w-full rounded-xl text-xs sm:w-40"
                  bind:value={ledgerFilterKind}
                  onchange={applyLedgerFilters}
                >
                  <option value="">Semua jenis</option>
                  <option value="session_issue">Terbit Tagihan</option>
                  <option value="session_revision">Revisi Tagihan</option>
                  <option value="bill_payment">Pembayaran</option>
                  <option value="reimbursement">Penggantian</option>
                  <option value="kas_income">Pemasukan Kas</option>
                  <option value="kas_expense">Pengeluaran Kas</option>
                  <option value="reversal">Koreksi</option>
                </select>
              </div>
            {/if}
          </div>

          {#if ledgerViewMode === 'table'}
            {#if kasReportTable.rows.length === 0}
              <div class="p-6 text-center text-sm text-base-content/70">
                <p>Belum ada mutasi Kas Grup. Gunakan tombol <strong>Input Tabel Kas (Sheet)</strong> di atas untuk menempel data dari Google Sheet atau menambah baris baru.</p>
              </div>
            {:else}
              {#if ledgerNextCursor}
                <div class="border-b border-base-300/70 bg-warning/10 px-4 py-2.5 text-xs text-base-content/80 flex flex-wrap items-center justify-between gap-2">
                  <span>Menampilkan {kasReportTable.rows.length} mutasi kas termuat. Muat halaman berikutnya agar total saldo kumulatif lengkap.</span>
                  <button
                    type="button"
                    class="btn btn-outline btn-xs min-h-8 rounded-lg px-3 font-semibold"
                    disabled={ledgerLoadingMore}
                    onclick={loadMoreLedger}
                  >
                    {ledgerLoadingMore ? 'Memuat…' : 'Muat Lebih Banyak'}
                  </button>
                </div>
              {/if}
              <div class="pt-scroll-table">
                <table class="table table-sm w-full text-xs">
                  <thead class="sticky top-0 z-10 bg-base-200/95 backdrop-blur">
                    <tr class="border-b border-base-300 text-base-content/85">
                      <th class="w-10 text-center font-bold">NO</th>
                      <th class="w-28 whitespace-nowrap font-bold">TGL</th>
                      <th class="min-w-48 font-bold">KETERANGAN</th>
                      <th class="w-32 text-right font-bold">DEBIT (Rp)</th>
                      <th class="w-32 text-right font-bold">KREDIT (Rp)</th>
                      <th class="w-36 text-right font-bold">SALDO (Rp)</th>
                      <th class="w-20 text-right font-bold">AKSI</th>
                    </tr>
                  </thead>
                  <tbody class="divide-y divide-base-300/60">
                    {#each pagedKasReportRows.items as r (r.txn.id)}
                      <tr class={r.txn.is_reversed ? 'opacity-55 line-through' : 'hover:bg-base-200/35'}>
                        <td class="num text-center text-base-content/70">{r.no}</td>
                        <td class="num whitespace-nowrap text-base-content/80">{r.dateLabel}</td>
                        <td class="font-medium text-base-content">{r.description}</td>
                        <td class="num text-right font-medium text-success">
                          {r.debit > 0 ? formatRupiahInput(r.debit) : ''}
                        </td>
                        <td class="num text-right font-medium text-warning">
                          {r.credit > 0 ? formatRupiahInput(r.credit) : ''}
                        </td>
                        <td class="num text-right font-bold text-base-content">
                          {formatRupiahInput(r.balance)}
                        </td>
                        <td class="text-right">
                          {#if r.txn.can_reverse}
                            <button
                              type="button"
                              aria-label={`Koreksi baris ${r.description}`}
                              class="btn btn-ghost btn-xs rounded-lg text-error font-semibold"
                              onclick={() => openReverseModal(r.txn)}
                            >
                              Koreksi
                            </button>
                          {:else}
                            <span class="text-base-content/40">-</span>
                          {/if}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                  <tfoot class="sticky bottom-0 z-10 bg-base-200/95 backdrop-blur">
                    <tr class="border-t-2 border-base-300 font-bold text-base-content">
                      <td colspan="3" class="text-right uppercase tracking-wide text-[11px] text-base-content/75">
                        Total Keseluruhan
                      </td>
                      <td class="num text-right text-success">
                        {formatRupiahInput(kasReportTable.totalDebit)}
                      </td>
                      <td class="num text-right text-warning">
                        {formatRupiahInput(kasReportTable.totalCredit)}
                      </td>
                      <td class="num text-right text-base-content">
                        {formatRupiah(kasReportTable.endBalance)}
                      </td>
                      <td></td>
                    </tr>
                  </tfoot>
                </table>
              </div>
              <PaginationBar
                totalItems={kasReportTable.rows.length}
                bind:page={kasTablePage}
                bind:pageSize={kasTablePageSize}
                pageSizeOptions={[10, 15, 25, 50]}
                itemLabel="baris kas"
              />
            {/if}
          {:else if ledgerItems.length === 0}
            <p class="p-5 text-sm text-base-content/70">
              Belum ada transaksi buku kas yang cocok dengan filter ini.
            </p>
          {:else}
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedLedgerItems.items as txn (txn.id)}
                {@const meta = LEDGER_KIND_BADGE[txn.kind]}
                <div class="flex flex-col gap-2 px-4 py-3.5 sm:px-5">
                  <div class="flex flex-wrap items-start justify-between gap-2">
                    <div class="min-w-0">
                      <div class="flex flex-wrap items-center gap-1.5">
                        <span class={`badge badge-xs ${meta.cls}`}>{meta.label}</span>
                        {#if txn.is_reversed}
                          <span class="badge badge-error badge-outline badge-xs gap-1">
                            <Icon name="x" size={10} />
                            Sudah Dikoreksi
                          </span>
                        {/if}
                        <span class="text-xs text-base-content/70">{formatDateTimeId(txn.created_at)}</span>
                      </div>
                      <p class={txn.is_reversed ? 'mt-1 text-sm font-medium line-through opacity-65' : 'mt-1 text-sm font-medium text-base-content'}>
                        {txn.summary_text}
                      </p>
                    </div>
                    {#if txn.can_reverse}
                      <button
                        type="button"
                        aria-label={`Koreksi transaksi: ${txn.summary_text}`}
                        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-error"
                        onclick={() => openReverseModal(txn)}
                      >
                        Koreksi
                      </button>
                    {/if}
                  </div>
                  <div class="flex flex-wrap gap-1.5 text-xs text-base-content/75">
                    {#each txn.entries as ent (ent.id)}
                      <span class="rounded-lg bg-base-200/80 px-2 py-1 num">
                        {formatEntryLabel(ent.amount, ent.account_label)}
                      </span>
                    {/each}
                  </div>
                </div>
              {/each}
            </div>

            <PaginationBar
              totalItems={ledgerItems.length}
              bind:page={ledgerCardsPage}
              bind:pageSize={ledgerCardsPageSize}
              itemLabel="transaksi"
            />

            {#if ledgerNextCursor}
              <div class="border-t border-base-300/70 p-3.5 flex justify-center">
                <button
                  type="button"
                  class="btn btn-outline min-h-11 rounded-xl px-5 text-xs font-semibold"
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

    <!-- PANEL 3: ANGGOTA -->
    {:else if tab === 'members'}
      <div id="gd-panel-members" role="tabpanel" aria-labelledby="gd-tab-members" class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="font-display text-base font-bold text-base-content">Daftar Anggota ({members.length})</h2>
          {#if members.length > 0}
            <button
              type="button"
              class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
              onclick={() => {
                memberError = null;
                showAddMemberSheet = true;
              }}
            >
              <Icon name="plus" size={15} />
              <span>Tambah Anggota</span>
            </button>
          {/if}
        </div>

        {#if memberNotice}
          <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
            <Icon name="check-circle" size={16} class="shrink-0" />
            <span>{memberNotice}</span>
          </div>
        {/if}

        {#if memberError && !showAddMemberSheet && members.length > 0}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{memberError}</span>
          </div>
        {/if}

        {#if members.length === 0}
          <div class="pt-inset-group">
            {@render addMemberForm(false)}
          </div>
        {:else}
          <div class="pt-inset-group overflow-hidden">
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedMembers.items as m (m.id)}
                <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 sm:px-5">
                  <div class={`min-w-0 flex-1 ${m.is_active === 0 ? 'opacity-70' : ''}`}>
                    <div class="flex flex-wrap items-center gap-2">
                      <span class="font-semibold text-sm text-base-content">{m.display_name}</span>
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
                    <p class="mt-0.5 text-xs text-base-content/70">
                      Bobot porsi: {formatWeight(m.default_weight_centi)}
                      {m.phone ? ` · WA: ${m.phone} (privat)` : ' · Tanpa nomor WA'}
                    </p>
                  </div>
                  <div class="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      aria-label={`Edit anggota ${m.display_name}`}
                      class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary"
                      disabled={reactivatingMemberId === m.id}
                      onclick={() => openEditMemberModal(m)}
                    >
                      Edit
                    </button>
                    {#if m.role !== 'host' && m.is_active === 0}
                      <button
                        type="button"
                        aria-label={`Aktifkan kembali anggota ${m.display_name}`}
                        class="btn btn-outline btn-success min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                        disabled={reactivatingMemberId !== null}
                        onclick={() => reactivateMember(m)}
                      >
                        <Icon name="check" size={14} />
                        <span>{reactivatingMemberId === m.id ? 'Mengaktifkan…' : 'Aktifkan'}</span>
                      </button>
                    {:else if m.role !== 'host' && m.is_active === 1}
                      <button
                        type="button"
                        aria-label={`Nonaktifkan anggota ${m.display_name}`}
                        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-error"
                        onclick={() => requestRemoveMember(m)}
                      >
                        Hapus
                      </button>
                    {/if}
                  </div>
                </div>
              {/each}
            </div>
            <PaginationBar
              totalItems={members.length}
              bind:page={membersPage}
              bind:pageSize={membersPageSize}
              itemLabel="anggota"
            />
          </div>
        {/if}
      </div>

    <!-- PANEL 4: JADWAL -->
    {:else if tab === 'schedules'}
      <div id="gd-panel-schedules" role="tabpanel" aria-labelledby="gd-tab-schedules" class="flex flex-col gap-4">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <h2 class="font-display text-base font-bold text-base-content">Jadwal Rutin ({schedules.length})</h2>
          {#if schedules.length > 0}
            <button
              type="button"
              class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
              onclick={() => {
                scheduleError = null;
                tplError = null;
                showCreateScheduleSheet = true;
              }}
            >
              <Icon name="plus" size={15} />
              <span>Buat Jadwal</span>
            </button>
          {/if}
        </div>

        {#if scheduleNotice}
          <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
            <Icon name="check-circle" size={16} class="shrink-0" />
            <span>{scheduleNotice}</span>
          </div>
        {/if}
        {#if scheduleError && schedules.length > 0 && !showCreateScheduleSheet}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{scheduleError}</span>
          </div>
        {/if}

        {#if schedules.length === 0}
          <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
            Belum ada jadwal rutin. Buat jadwal agar sesi dan daftar biaya bawaan dibuat otomatis sebelum hari main.
          </div>
          <div class="pt-inset-group">
            {@render createScheduleForm(false)}
          </div>
        {:else}
          <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
            {#each schedules as s (s.id)}
              <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 sm:px-5">
                <div class="min-w-0">
                  <div class="flex flex-wrap items-center gap-2">
                    <span class="font-semibold text-sm text-base-content">{s.name}</span>
                    {#if s.active}
                      <span class="badge badge-success badge-soft badge-xs gap-1">
                        <Icon name="circle-dot" size={10} />
                        Aktif
                      </span>
                    {:else}
                      <span class="badge badge-neutral badge-soft badge-xs gap-1">
                        <Icon name="clock" size={10} />
                        Dijeda
                      </span>
                    {/if}
                  </div>
                  <p class="mt-0.5 text-xs text-base-content/70">
                    {formatRruleId(s.rrule)} · Jam {s.default_start_time} · Buat otomatis {s.lead_days} hari sebelumnya · {s.cost_template.length} pos biaya
                  </p>
                </div>
                <div class="flex items-center gap-2">
                  <label class="inline-flex min-h-11 items-center gap-2 rounded-xl px-2 text-xs text-base-content/80 cursor-pointer">
                    <input
                      type="checkbox"
                      class="toggle toggle-primary"
                      checked={s.active}
                      disabled={togglingScheduleId === s.id}
                      onchange={() => toggleSchedule(s)}
                      aria-label={`Aktifkan jadwal ${s.name}`}
                    />
                    <span class="hidden sm:inline">{s.active ? 'Aktif' : 'Jeda'}</span>
                  </label>
                  <button
                    type="button"
                    aria-label={`Hapus jadwal ${s.name}`}
                    class="btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs font-semibold text-error"
                    onclick={() => requestDeleteSchedule(s)}
                  >
                    Hapus
                  </button>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>

    <!-- PANEL 5: PENGATURAN -->
    {:else}
      <div id="gd-panel-settings" role="tabpanel" aria-labelledby="gd-tab-settings" class="flex flex-col gap-4">
        <div class="pt-inset-group p-5">
          <form class="flex flex-col gap-4" onsubmit={saveSettings} novalidate>
            <h2 class="font-display text-base font-bold text-base-content">Pengaturan Grup &amp; Rekening Pembayaran</h2>
            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Nama Grup</span>
                <input
                  type="text"
                  name="settings_name"
                  aria-invalid={Boolean(settingsError && !editName.trim())}
                  aria-describedby={settingsError ? 'gd-settings-error' : undefined}
                  class={settingsError && !editName.trim() ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
                  bind:value={editName}
                  required
                />
              </label>
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Satuan Pembulatan ke Kas Grup</span>
                <select name="settings_rounding" class="select min-h-11 w-full rounded-xl" bind:value={editRounding}>
                  <option value={1}>{formatRupiah(1)} (tanpa pembulatan)</option>
                  <option value={100}>{formatRupiah(100)}</option>
                  <option value={500}>{formatRupiah(500)}</option>
                  <option value={1000}>{formatRupiah(1000)} (standar)</option>
                </select>
              </label>
            </div>

            <div class="flex flex-col gap-2.5">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <span class="text-xs font-semibold text-base-content/85">
                  Rekening / E-Wallet (tampil di halaman tagihan peserta, maks. 5)
                </span>
                <button
                  type="button"
                  class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold"
                  disabled={editAccounts.length >= 5}
                  onclick={addPaymentAccount}
                >
                  + Rekening / E-Wallet
                </button>
              </div>
              {#if editAccounts.length === 0}
                <p class="rounded-xl bg-base-200/60 p-3 text-xs text-base-content/70">
                  Belum ada rekening yang ditambahkan. Tambahkan rekening bank atau e-wallet agar peserta mudah menyalin nomor tujuan transfer.
                </p>
              {:else}
                <div class="flex flex-col gap-2.5">
                  {#each editAccounts as acc, idx}
                    <div class="grid grid-cols-1 gap-2 rounded-xl border border-base-300/80 bg-base-200/45 p-3 sm:grid-cols-12">
                      <label class="flex flex-col gap-1 text-xs sm:col-span-3">
                        <span class="text-base-content/75">Bank / E-Wallet</span>
                        <input
                          type="text"
                          class="input min-h-11 w-full rounded-xl bg-base-100"
                          placeholder="BCA / GoPay"
                          bind:value={acc.label}
                        />
                      </label>
                      <label class="flex flex-col gap-1 text-xs sm:col-span-4">
                        <span class="text-base-content/75">No. Rekening / HP</span>
                        <input
                          type="text"
                          inputmode="numeric"
                          spellcheck="false"
                          class="input min-h-11 w-full rounded-xl bg-base-100 font-mono num"
                          placeholder="1234567890"
                          bind:value={acc.number}
                        />
                      </label>
                      <label class="flex flex-col gap-1 text-xs sm:col-span-3">
                        <span class="text-base-content/75">Atas Nama</span>
                        <input
                          type="text"
                          class="input min-h-11 w-full rounded-xl bg-base-100"
                          placeholder="Nama pemilik"
                          bind:value={acc.holder}
                        />
                      </label>
                      <div class="flex items-end sm:col-span-2">
                        <button
                          type="button"
                          aria-label={`Hapus rekening ${acc.label || idx + 1}`}
                          class="btn btn-ghost min-h-11 w-full rounded-xl text-xs font-semibold text-error"
                          onclick={() => removePaymentAccount(idx)}
                        >
                          Hapus
                        </button>
                      </div>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>

            <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Nomor WA Host untuk konfirmasi transfer (opsional)</span>
                <input
                  type="tel"
                  name="host_wa"
                  inputmode="tel"
                  autocomplete="tel"
                  spellcheck="false"
                  class="input min-h-11 w-full rounded-xl"
                  placeholder="Kosongkan bila tidak ingin ditampilkan"
                  bind:value={editHostWa}
                />
              </label>
              <label class="flex flex-col gap-1.5 text-xs">
                <span class="font-semibold text-base-content/85">Catatan Pembayaran (opsional)</span>
                <input
                  type="text"
                  name="payment_note"
                  class="input min-h-11 w-full rounded-xl"
                  placeholder="Mis. Tulis nama di berita transfer"
                  bind:value={editNote}
                />
              </label>
            </div>

            {#if settingsNotice}
              <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
                <Icon name="check-circle" size={16} class="shrink-0" />
                <span>{settingsNotice}</span>
              </div>
            {/if}
            {#if settingsError}
              <div id="gd-settings-error" role="alert" class="alert alert-error alert-soft text-sm">
                <Icon name="alert" size={16} class="shrink-0" />
                <span>{settingsError}</span>
              </div>
            {/if}

            <div class="flex justify-end pt-1">
              <button
                type="submit"
                class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
                disabled={savingSettings}
              >
                {savingSettings ? 'Menyimpan…' : 'Simpan Pengaturan'}
              </button>
            </div>
          </form>
        </div>

        <!-- Aksi Lanjutan Grup (Terpisah dari Simpan Pengaturan + Konfirmasi Fluid Sheet) -->
        <div class="pt-inset-group p-5 flex flex-col gap-3">
          <h2 class="font-display text-base font-bold text-base-content">Keamanan Tautan &amp; Status Grup</h2>
          <p class="text-xs text-base-content/70">
            Perbarui tautan berbagi jika ingin membatalkan akses tautan lama, atau arsipkan grup bila sudah tidak dipakai.
          </p>
          <div class="flex flex-col gap-2 sm:flex-row sm:flex-wrap">
            <button
              type="button"
              class="btn btn-outline min-h-11 w-full rounded-xl px-4 text-xs font-semibold gap-1.5 sm:w-auto"
              onclick={requestResetShareToken}
            >
              <Icon name="refresh" size={14} />
              <span>Perbarui Share Link</span>
            </button>
            <button
              type="button"
              class="btn btn-outline btn-error min-h-11 w-full rounded-xl px-4 text-xs font-semibold gap-1.5 sm:w-auto"
              onclick={requestToggleArchive}
            >
              <Icon name="archive" size={14} />
              <span>{group.status === 'active' ? 'Arsipkan Grup' : 'Aktifkan Kembali Grup'}</span>
            </button>
          </div>
        </div>

        <!-- Disclosure Statistik Grup & Kuota (Bahasa Sehari-hari, Tanpa Jargon MVP/PII) -->
        {#if metrics}
          <div class="pt-inset-group overflow-hidden">
            <button
              type="button"
              class="flex min-h-14 w-full items-center justify-between gap-2 px-5 py-3.5 text-left"
              aria-expanded={showGroupStats}
              aria-controls="gd-group-stats-panel"
              onclick={() => (showGroupStats = !showGroupStats)}
            >
              <div class="flex flex-wrap items-center gap-2">
                <span class="font-display text-sm font-bold text-base-content">Statistik Grup &amp; Kuota Paket</span>
                <span class={metrics.plan === 'pro' ? 'badge badge-primary badge-soft badge-xs' : 'badge badge-neutral badge-soft badge-xs'}>
                  {metrics.plan === 'pro' ? 'Host Pro' : 'Paket Gratis'}
                </span>
              </div>
              <Icon
                name="chevron-down"
                size={15}
                class={showGroupStats ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
              />
            </button>

            {#if showGroupStats}
              <div id="gd-group-stats-panel" class="border-t border-base-300/70 p-5 flex flex-col gap-4" transition:drawerReveal>
                <div class="pt-specimen-strip rounded-xl border border-base-300/70 overflow-hidden">
                  <div class="pt-specimen-cell">
                    <span class="text-[11px] text-base-content/70">Grup Aktif</span>
                    <strong class="num text-sm font-bold text-base-content">
                      {metrics.quota.active_groups}{metrics.quota.max_active_groups ? ` / ${metrics.quota.max_active_groups}` : ' (Tanpa batas)'}
                    </strong>
                  </div>
                  <div class="pt-specimen-cell">
                    <span class="text-[11px] text-base-content/70">Jadwal Aktif</span>
                    <strong class="num text-sm font-bold text-base-content">
                      {metrics.quota.active_schedules}{metrics.quota.max_active_schedules ? ` / ${metrics.quota.max_active_schedules}` : ' (Tanpa batas)'}
                    </strong>
                  </div>
                  <div class="pt-specimen-cell">
                    <span class="text-[11px] text-base-content/70">Maks. Peserta / Sesi</span>
                    <strong class="num text-sm font-bold text-base-content">{metrics.quota.max_participants_per_session} orang</strong>
                  </div>
                </div>

                <div class="pt-cash-strip rounded-xl border border-base-300/70 overflow-hidden">
                  <div class="pt-cash-cell">
                    <span class="text-[11px] text-base-content/70">Waktu Buat ke Tagih</span>
                    <strong class="num text-sm font-bold text-base-content">
                      {metrics.metrics.median_create_to_issue_minutes !== null
                        ? `${metrics.metrics.median_create_to_issue_minutes} mnt`
                        : '-'}
                    </strong>
                  </div>
                  <div class="pt-cash-cell">
                    <span class="text-[11px] text-base-content/70">Total Tagihan Terbit</span>
                    <strong class="num text-sm font-bold text-base-content">{metrics.metrics.total_issued_bills}</strong>
                  </div>
                  <div class="pt-cash-cell">
                    <span class="text-[11px] text-base-content/70">Rata-rata Waktu Lunas</span>
                    <strong class="num text-sm font-bold text-base-content">
                      {metrics.metrics.median_hours_to_paid !== null
                        ? `${metrics.metrics.median_hours_to_paid} jam`
                        : '-'}
                    </strong>
                  </div>
                  <div class="pt-cash-cell">
                    <span class="text-[11px] text-base-content/70">Kunjungan Tautan</span>
                    <strong class="num text-sm font-bold text-base-content">{metrics.metrics.public_views_total}×</strong>
                  </div>
                </div>
              </div>
            {/if}
          </div>
        {/if}
      </div>
    {/if}
  {/if}

  <!-- Fluid Sheet: Buat Sesi Baru -->
  <Modal open={showCreateSessionSheet} label="Buat sesi baru" onClose={() => (showCreateSessionSheet = false)}>
    {@render createSessionForm(true)}
  </Modal>

  <!-- Fluid Sheet: Tambah Anggota / Tamu -->
  <Modal open={showAddMemberSheet} label="Tambah anggota atau tamu" onClose={() => (showAddMemberSheet = false)}>
    {@render addMemberForm(true)}
  </Modal>

  <!-- Fluid Sheet: Buat Jadwal Rutin -->
  <Modal open={showCreateScheduleSheet} label="Buat jadwal rutin" onClose={() => (showCreateScheduleSheet = false)}>
    {@render createScheduleForm(true)}
  </Modal>

  <!-- Fluid Sheet: Input Tabel Kas Massal ala Google Sheet -->
  <Modal
    open={showKasSheetModal}
    label="Input tabel kas ala Google Sheet"
    boxClass="sm:max-w-4xl"
    onClose={() => (showKasSheetModal = false)}
  >
    <div class="flex flex-wrap items-start justify-between gap-2">
      <div>
        <h2 class="font-display text-lg font-bold text-base-content">Input Tabel Kas (Ala Google Sheet)</h2>
        <p class="mt-0.5 text-xs text-base-content/75">
          Tempel langsung dari Google Sheet / Excel atau ketik baris per baris. Saldo kas saat ini:
          <strong class="num text-base-content">{formatRupiah(balances?.kas_balance ?? 0)}</strong>.
        </p>
      </div>
    </div>

    <!-- Area Tempel dari Google Sheet -->
    <div class="mt-3 rounded-2xl border border-base-300/80 bg-base-200/40 p-3">
      <div class="flex flex-wrap items-center justify-between gap-2">
        <label for="gd-kas-sheet-paste" class="text-xs font-semibold text-base-content/85">
          Tempel Langsung dari Google Sheet / Excel (opsional)
        </label>
        <button
          type="button"
          class="btn btn-outline btn-primary btn-xs min-h-9 rounded-lg px-3 font-semibold"
          disabled={!kasSheetPaste.trim()}
          onclick={() => applyKasSheetPaste()}
        >
          Muat ke Tabel
        </button>
      </div>
      <textarea
        id="gd-kas-sheet-paste"
        rows={2}
        class="textarea mt-2 w-full rounded-xl text-xs leading-relaxed"
        placeholder="Blok baris di Google Sheet (NO, TGL, KETERANGAN, JML, DEBIT, KREDIT, SALDO) lalu Ctrl+V / Cmd+V di sini..."
        bind:value={kasSheetPaste}
        onpaste={(e) => {
          const text = e.clipboardData?.getData('text');
          if (text && (text.includes('\t') || text.includes('\n'))) {
            e.preventDefault();
            applyKasSheetPaste(text);
          }
        }}
      ></textarea>
      <p class="mt-1.5 text-[11px] text-base-content/65">
        Otomatis mengenali format angka Google Sheet (koma/titik), mengabaikan baris kosong &amp; total, serta menghitung saldo otomatis. Baris dengan Debit &amp; Kredit sekaligus (mis. perpindahan tahun sebelumnya) dicatat dari selisih bersihnya.
      </p>
    </div>

    {#if kasSheetNotice}
      <div role="status" class="mt-3 alert alert-info alert-soft py-2.5 text-xs">
        <Icon name="info" size={15} class="shrink-0" />
        <span>{kasSheetNotice}</span>
      </div>
    {/if}

    <form class="mt-3 flex flex-col gap-3" onsubmit={submitKasSheetBatch} novalidate>
      <div class="max-h-[45vh] overflow-auto rounded-2xl border border-base-300/80 bg-base-100">
        <table class="table table-xs w-full text-xs">
          <thead class="sticky top-0 z-10 bg-base-200/95 backdrop-blur">
            <tr class="border-b border-base-300 text-base-content/85">
              <th class="w-9 text-center font-bold">NO</th>
              <th class="w-36 font-bold">TGL</th>
              <th class="min-w-44 font-bold">KETERANGAN</th>
              <th class="w-36 text-right font-bold">DEBIT (Rp)</th>
              <th class="w-36 text-right font-bold">KREDIT (Rp)</th>
              <th class="w-32 text-right font-bold">SALDO (Rp)</th>
              <th class="w-10"></th>
            </tr>
          </thead>
          <tbody class="divide-y divide-base-300/60">
            {#each kasSheetComputed.rows as item, idx (item.row.id)}
              <tr>
                <td class="num text-center text-base-content/65">{idx + 1}</td>
                <td>
                  <input
                    type="date"
                    aria-label={`Tanggal baris ${idx + 1}`}
                    class="input input-sm min-h-10 w-full rounded-lg px-2 text-xs"
                    bind:value={item.row.entry_date}
                    oninput={() => (kasSheetErr = null)}
                  />
                </td>
                <td>
                  <input
                    type="text"
                    aria-label={`Keterangan baris ${idx + 1}`}
                    class="input input-sm min-h-10 w-full rounded-lg px-2.5 text-xs"
                    placeholder={idx === 0 ? 'Mis. Perpindahan dari tahun sebelumnya' : 'Mis. Patungan Mini Soccer'}
                    bind:value={item.row.description}
                    oninput={() => (kasSheetErr = null)}
                    maxlength="200"
                  />
                </td>
                <td>
                  <input
                    type="text"
                    inputmode="numeric"
                    autocomplete="off"
                    aria-label={`Debit Rupiah baris ${idx + 1}`}
                    class="input input-sm num min-h-10 w-full rounded-lg px-2.5 text-right text-xs text-success"
                    placeholder="0"
                    value={item.row.debit_input}
                    oninput={(e) => {
                      item.row.debit_input = applyRupiahInput(e.currentTarget);
                      kasSheetErr = null;
                    }}
                  />
                </td>
                <td>
                  <input
                    type="text"
                    inputmode="numeric"
                    autocomplete="off"
                    aria-label={`Kredit Rupiah baris ${idx + 1}`}
                    class="input input-sm num min-h-10 w-full rounded-lg px-2.5 text-right text-xs text-warning"
                    placeholder="0"
                    value={item.row.credit_input}
                    oninput={(e) => {
                      item.row.credit_input = applyRupiahInput(e.currentTarget);
                      kasSheetErr = null;
                    }}
                  />
                </td>
                <td
                  class={item.runningBalance < 0
                    ? 'num whitespace-nowrap text-right font-bold text-error'
                    : 'num whitespace-nowrap text-right font-semibold text-base-content'}
                >
                  {formatRupiahInput(item.runningBalance)}
                </td>
                <td class="text-center">
                  <button
                    type="button"
                    aria-label={`Hapus baris ${idx + 1}`}
                    class="btn btn-ghost btn-xs min-h-9 rounded-lg text-base-content/55 hover:text-error"
                    onclick={() => removeKasSheetRow(item.row.id)}
                  >
                    <Icon name="trash" size={13} />
                  </button>
                </td>
              </tr>
            {/each}
          </tbody>
          <tfoot class="sticky bottom-0 bg-base-200/95 backdrop-blur">
            <tr class="border-t-2 border-base-300 font-bold text-base-content">
              <td colspan="3" class="text-right uppercase tracking-wide text-[11px] text-base-content/75">
                Total ({kasSheetComputed.validCount} baris siap)
              </td>
              <td class="num text-right text-success">
                {formatRupiahInput(kasSheetComputed.totalDebit)}
              </td>
              <td class="num text-right text-warning">
                {formatRupiahInput(kasSheetComputed.totalCredit)}
              </td>
              <td
                class={kasSheetComputed.endBalance < 0
                  ? 'num text-right text-error'
                  : 'num text-right text-base-content'}
              >
                {formatRupiah(kasSheetComputed.endBalance)}
              </td>
              <td></td>
            </tr>
          </tfoot>
        </table>
      </div>

      <div class="flex flex-wrap items-center justify-between gap-2">
        <div class="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            class="btn btn-outline btn-xs min-h-9 rounded-lg px-3 font-semibold gap-1"
            disabled={kasSheetRows.length >= 100}
            onclick={() => addKasSheetRows(1)}
          >
            <Icon name="plus" size={12} />
            <span>Tambah Baris</span>
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-xs min-h-9 rounded-lg px-2.5 text-base-content/75"
            disabled={kasSheetRows.length >= 100}
            onclick={() => addKasSheetRows(Math.min(5, 100 - kasSheetRows.length))}
          >
            +5 Baris
          </button>
          <button
            type="button"
            class="btn btn-ghost btn-xs min-h-9 rounded-lg px-2.5 text-error/80"
            onclick={clearKasSheetRows}
          >
            Kosongkan
          </button>
        </div>
        <span class="text-[11px] text-base-content/65">
          Kolom TGL boleh dikosongkan untuk baris saldo awal (-).
        </span>
      </div>

      {#if kasSheetErr}
        <div role="alert" class="alert alert-error alert-soft py-2.5 text-xs">
          <Icon name="alert" size={15} class="shrink-0" />
          <span>{kasSheetErr}</span>
        </div>
      {/if}

      <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={kasSheetSaving}
          onclick={() => (showKasSheetModal = false)}
        >
          Batal
        </button>
        <button
          type="submit"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
          disabled={kasSheetSaving || kasSheetComputed.validCount === 0 || kasSheetComputed.hasNegative}
        >
          {kasSheetSaving
            ? 'Menyimpan…'
            : `Simpan ${kasSheetComputed.validCount} Baris ke Buku Kas`}
        </button>
      </div>
    </form>
  </Modal>

  <!-- Fluid Sheet: Input Saldo Kas Awal / Pemasukan Kas Grup -->
  <Modal
    open={showKasIncomeModal}
    label="Input saldo kas awal atau pemasukan kas"
    onClose={() => {
      if (!kasIncomeSaving) showKasIncomeModal = false;
    }}
  >
    <h2 class="font-display text-lg font-bold text-base-content">Input Kas Sebelumnya / Pemasukan Kas</h2>
    <p class="mt-1 text-xs text-base-content/75">
      Cocok untuk mencatat saldo kas pindahan dari Google Sheet, iuran kas bulanan, atau pemasukan lain. Saldo <strong>Kas Grup</strong> dan <strong>Dana di Bendahara</strong> otomatis bertambah seimbang.
    </p>
    {#if balances}
      <p class="mt-2 text-xs text-base-content/75">
        Saldo Kas Grup saat ini:
        <strong class="num {balances.kas_balance < 0 ? 'text-error' : 'text-success'}">
          {formatRupiah(balances.kas_balance)}
        </strong>
      </p>
    {/if}
    <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitKasIncome} novalidate>
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Nominal Masuk Kas (Rp)</span>
          <input
            type="text"
            name="kas_income_amount"
            data-autofocus
            inputmode="numeric"
            autocomplete="off"
            aria-invalid={Boolean(kasIncomeModalErr)}
            aria-describedby={kasIncomeModalErr ? 'gd-kas-income-error' : undefined}
            class={kasIncomeModalErr ? 'input input-error num min-h-11 w-full rounded-xl' : 'input num min-h-11 w-full rounded-xl'}
            placeholder="Mis. 1.500.000"
            value={kasIncomeAmount}
            oninput={(e) => {
              kasIncomeAmount = applyRupiahInput(e.currentTarget);
              kasIncomeModalErr = null;
            }}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Tanggal (opsional)</span>
          <input
            type="date"
            name="kas_income_date"
            class="input min-h-11 w-full rounded-xl"
            bind:value={kasIncomeDate}
          />
        </label>
      </div>
      <div class="flex flex-col gap-1.5 text-sm">
        <label for="gd-kas-income-reason" class="font-medium">Keterangan (wajib)</label>
        <input
          id="gd-kas-income-reason"
          type="text"
          name="kas_income_reason"
          class="input min-h-11 w-full rounded-xl"
          placeholder="Mis. Saldo kas awal pindahan dari Google Sheet"
          bind:value={kasIncomeReason}
          oninput={() => (kasIncomeModalErr = null)}
          maxlength="200"
          required
        />
        <div class="flex flex-wrap gap-1.5 pt-0.5">
          {#each ['Saldo kas awal (Google Sheet)', 'Iuran kas grup', 'Donasi / sponsor'] as preset}
            <button
              type="button"
              class="btn btn-ghost btn-xs rounded-lg border border-base-300/80 text-xs font-normal"
              onclick={() => {
                kasIncomeReason = preset;
                kasIncomeModalErr = null;
              }}
            >
              {preset}
            </button>
          {/each}
        </div>
      </div>
      {#if kasIncomeModalErr}
        <div id="gd-kas-income-error" role="alert" class="alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} class="shrink-0" />
          <span>{kasIncomeModalErr}</span>
        </div>
      {/if}
      <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={kasIncomeSaving}
          onclick={() => (showKasIncomeModal = false)}
        >
          Batal
        </button>
        <button
          type="submit"
          class="btn btn-success min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
          disabled={kasIncomeSaving}
        >
          {kasIncomeSaving ? 'Menyimpan…' : 'Simpan Pemasukan Kas'}
        </button>
      </div>
    </form>
  </Modal>

  <!-- Fluid Sheet: Pengeluaran Kas Grup (PP-LDG-02) -->
  <Modal open={Boolean(showKasModal && balances)} label="Catat pengeluaran kas" onClose={() => (showKasModal = false)}>
    {#if balances}
      <h2 class="font-display text-lg font-bold text-base-content">Catat Pengeluaran Kas Grup</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Saldo Kas Grup tersedia: <strong class="num text-success">{formatRupiah(balances.kas_balance)}</strong>
      </p>
      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitKasExpense} novalidate>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5 text-sm">
            <span class="font-medium">Nominal (Rp)</span>
            <input
              type="text"
              name="kas_amount"
              data-autofocus
              inputmode="numeric"
              autocomplete="off"
              aria-invalid={Boolean(kasModalErr)}
              aria-describedby={kasModalErr ? 'gd-kas-error' : undefined}
              class={kasModalErr ? 'input input-error num min-h-11 w-full rounded-xl' : 'input num min-h-11 w-full rounded-xl'}
              placeholder="Mis. 50.000"
              value={kasAmount}
              oninput={(e) => {
                kasAmount = applyRupiahInput(e.currentTarget);
                kasModalErr = null;
              }}
              required
            />
          </label>
          <label class="flex flex-col gap-1.5 text-sm">
            <span class="font-medium">Tanggal (opsional)</span>
            <input
              type="date"
              name="kas_expense_date"
              class="input min-h-11 w-full rounded-xl"
              bind:value={kasDate}
            />
          </label>
        </div>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Keterangan Pengeluaran (wajib)</span>
          <input
            type="text"
            name="kas_reason"
            aria-invalid={Boolean(kasModalErr && !kasReason.trim())}
            aria-describedby={kasModalErr ? 'gd-kas-error' : undefined}
            class="input min-h-11 w-full rounded-xl"
            placeholder="Mis. Beli bola baru atau air mineral"
            bind:value={kasReason}
            oninput={() => (kasModalErr = null)}
            maxlength="200"
            required
          />
        </label>
        {#if kasModalErr}
          <div id="gd-kas-error" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{kasModalErr}</span>
          </div>
        {/if}
        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={kasSaving}
            onclick={() => (showKasModal = false)}
          >
            Batal
          </button>
          <button
            type="submit"
            class="btn btn-warning min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={kasSaving}
          >
            {kasSaving ? 'Menyimpan…' : 'Simpan Pengeluaran'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Catat Penggantian Penalang (PP-PAY-03) -->
  <Modal open={Boolean(reimbTarget)} label="Catat penggantian" onClose={() => (reimbTarget = null)}>
    {#if reimbTarget}
      <h2 class="font-display text-lg font-bold text-base-content">Catat Penggantian: {reimbTarget.display_name}</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Saldo hak ganti tersedia: <strong class="num text-info">{formatRupiah(reimbTarget.balance)}</strong>.
      </p>
      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitReimbursement} novalidate>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Nominal Penggantian (Rp)</span>
          <input
            type="text"
            name="reimb_amount"
            data-autofocus
            inputmode="numeric"
            autocomplete="off"
            aria-invalid={Boolean(reimbModalErr)}
            aria-describedby={reimbModalErr ? 'gd-reimb-error' : undefined}
            class={reimbModalErr ? 'input input-error num min-h-11 w-full rounded-xl' : 'input num min-h-11 w-full rounded-xl'}
            placeholder="Mis. 150.000"
            value={reimbAmount}
            oninput={(e) => {
              reimbAmount = applyRupiahInput(e.currentTarget);
              reimbModalErr = null;
            }}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Catatan (opsional)</span>
          <input
            type="text"
            name="reimb_notes"
            class="input min-h-11 w-full rounded-xl"
            placeholder="Mis. Transfer ganti DP lapangan"
            bind:value={reimbNotes}
            maxlength="200"
          />
        </label>
        {#if reimbModalErr}
          <div id="gd-reimb-error" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{reimbModalErr}</span>
          </div>
        {/if}
        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={reimbSaving}
            onclick={() => (reimbTarget = null)}
          >
            Batal
          </button>
          <button
            type="submit"
            class="btn btn-success min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={reimbSaving}
          >
            {reimbSaving ? 'Menyimpan…' : 'Simpan Penggantian'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Koreksi / Batalkan Transaksi Ledger (PP-LDG-02) -->
  <Modal open={Boolean(reverseTarget)} label="Koreksi transaksi buku kas" onClose={() => (reverseTarget = null)}>
    {#if reverseTarget}
      <h2 class="font-display text-lg font-bold text-base-content">Koreksi / Batalkan Transaksi</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Transaksi: <strong>{reverseTarget.summary_text}</strong>. Koreksi akan menambahkan entri pembalik baru sehingga riwayat audit tetap utuh.
      </p>
      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitReverseTxn} novalidate>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Alasan Koreksi (wajib)</span>
          <input
            type="text"
            name="reverse_reason"
            data-autofocus
            aria-invalid={Boolean(reverseModalErr)}
            aria-describedby={reverseModalErr ? 'gd-reverse-error' : undefined}
            class={reverseModalErr ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
            placeholder="Mis. Salah nominal atau salah pilih anggota"
            bind:value={reverseReason}
            oninput={() => (reverseModalErr = null)}
            maxlength="200"
            required
          />
        </label>
        {#if reverseModalErr}
          <div id="gd-reverse-error" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{reverseModalErr}</span>
          </div>
        {/if}
        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={reversing}
            onclick={() => (reverseTarget = null)}
          >
            Tutup
          </button>
          <button
            type="submit"
            class="btn btn-error min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={reversing}
          >
            {reversing ? 'Memproses…' : 'Buat Koreksi'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Edit Anggota / Tamu -->
  <Modal
    open={Boolean(editMemberTarget)}
    label={editMemberTarget ? `Edit anggota ${editMemberTarget.display_name}` : 'Edit anggota'}
    onClose={() => (editMemberTarget = null)}
  >
    {#if editMemberTarget}
      <h2 class="font-display text-lg font-bold text-base-content">Edit Anggota</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Perbarui nama tampilan, nomor WhatsApp privat, bobot porsi bawaan, atau status keaktifan anggota di grup ini.
      </p>
      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitEditMember} novalidate>
        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-semibold text-base-content/85">Nama Tampilan (wajib)</span>
            <input
              type="text"
              name="edit_member_name"
              data-autofocus
              autocomplete="name"
              class={editMemberErr && !editMemberName.trim()
                ? 'input input-error min-h-11 w-full rounded-xl'
                : 'input min-h-11 w-full rounded-xl'}
              placeholder="Mis. Budi Santoso"
              bind:value={editMemberName}
              oninput={() => (editMemberErr = null)}
              maxlength="60"
              required
            />
          </label>
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-semibold text-base-content/85">Nomor WhatsApp (opsional, privat)</span>
            <input
              type="tel"
              name="edit_member_phone"
              inputmode="tel"
              autocomplete="tel"
              spellcheck="false"
              class="input min-h-11 w-full rounded-xl"
              placeholder="Kosongkan untuk menghapus nomor"
              bind:value={editMemberPhone}
              oninput={() => (editMemberErr = null)}
            />
          </label>
          {#if editMemberTarget.role !== 'host'}
            <label class="flex flex-col gap-1.5 text-xs">
              <span class="font-semibold text-base-content/85">Peran</span>
              <select
                name="edit_member_role"
                class="select min-h-11 w-full rounded-xl"
                bind:value={editMemberRole}
              >
                <option value="member">Anggota tetap</option>
                <option value="guest">Tamu (cukup nama)</option>
              </select>
            </label>
          {/if}
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-semibold text-base-content/85">Bobot Porsi Bawaan</span>
            <select
              name="edit_member_weight"
              class="select min-h-11 w-full rounded-xl"
              bind:value={editMemberWeight}
            >
              {#if ![50, 100, 120, 200].includes(editMemberWeight)}
                <option value={editMemberWeight}>{formatWeight(editMemberWeight)} (saat ini)</option>
              {/if}
              <option value={50}>0,5× (anak / separuh porsi)</option>
              <option value={100}>1× (porsi standar)</option>
              <option value={120}>1,2× (tarif tamu)</option>
              <option value={200}>2× (keluarga / 2 orang)</option>
            </select>
          </label>
        </div>

        {#if editMemberTarget.role !== 'host'}
          <label class="flex items-start gap-3 rounded-xl border border-base-300/80 bg-base-200/40 p-3 cursor-pointer">
            <input
              type="checkbox"
              class="checkbox checkbox-primary mt-0.5"
              bind:checked={editMemberActive}
            />
            <span class="flex flex-col gap-0.5 text-xs">
              <span class="font-semibold text-base-content">Anggota aktif di grup</span>
              <span class="text-base-content/70">
                Aktifkan agar nama ini otomatis muncul di sesi baru dan tautan RSVP publik.
              </span>
            </span>
          </label>
        {/if}

        {#if editMemberErr}
          <div role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{editMemberErr}</span>
          </div>
        {/if}

        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={savingEditMember}
            onclick={() => (editMemberTarget = null)}
          >
            Batal
          </button>
          <button
            type="submit"
            class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={savingEditMember}
          >
            {savingEditMember ? 'Menyimpan…' : 'Simpan Perubahan'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Konfirmasi Bersama untuk Aksi Destruktif -->
  <Modal open={Boolean(confirmAction)} label={confirmAction?.title ?? 'Konfirmasi aksi'} onClose={() => (confirmAction = null)}>
    {#if confirmAction}
      <h2 class="font-display text-lg font-bold text-base-content">{confirmAction.title}</h2>
      <p class="mt-1.5 text-sm leading-relaxed text-base-content/75">
        {confirmAction.description}
      </p>
      {#if confirmErr}
        <div role="alert" class="mt-3 alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} class="shrink-0" />
          <span>{confirmErr}</span>
        </div>
      {/if}
      <div class="flex flex-col-reverse gap-2 pt-4 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={confirmBusy}
          onclick={() => (confirmAction = null)}
        >
          Batal
        </button>
        <button
          type="button"
          class={confirmAction.tone === 'error'
            ? 'btn btn-error min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'
            : 'btn btn-warning min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'}
          disabled={confirmBusy}
          onclick={runConfirmedAction}
        >
          {confirmBusy ? 'Memproses…' : confirmAction.confirmLabel}
        </button>
      </div>
    {/if}
  </Modal>

  <Toast message={toastText} />
</section>
