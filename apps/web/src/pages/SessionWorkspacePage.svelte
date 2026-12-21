<script lang="ts">
  import { onDestroy, untrack } from 'svelte';
  import {
    apiRequest,
    apiRequestWithEtag,
    ApiClientError,
    applyRupiahInput,
    combineLocalDateTimeToIso,
    formatDateTimeId,
    formatRupiah,
    formatRupiahInput,
    formatSessionScheduleId,
    formatWeight,
    newIdempotencyKey,
    parseRupiahInput,
    PAYMENT_METHOD_LABELS,
    toLocalDateInput,
    toLocalTimeInput,
    type BillItem,
    type CostItemDetail,
    type CreditMemberSummary,
    type PaymentMethod,
    type RevisionMemberDiff,
    type RevisionPreviewPayload,
    type SessionParticipantDetail,
    type SessionPaymentItem,
    type SessionWorkspacePayload,
  } from '../lib/api';
  import {
    buildBulkSessionBillsMessage,
    buildPersonalBillMessage,
    buildRevisionUpdateGroupMessage,
    buildRsvpMessage,
    buildWaUrl,
  } from '../lib/whatsapp';
  import {
    downloadPngBlob,
    renderSessionSummaryPng,
    sharePngBlob,
    type RenderedSummaryPng,
  } from '../lib/summaryCardCanvas';
  import Icon from '../components/Icon.svelte';
  import Modal from '../components/Modal.svelte';
  import PaginationBar from '../components/PaginationBar.svelte';
  import SwapIcon from '../components/SwapIcon.svelte';
  import SwipeBillRow from '../components/SwipeBillRow.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';
  import { paginateItems } from '../lib/pagination';

  interface Props {
    groupId: string;
    sessionId: string;
    onNavigate: (path: string) => void;
  }
  let { groupId, sessionId, onNavigate }: Props = $props();

  type WorkspaceTab = 'summary' | 'costs' | 'participants' | 'payments';
  const ALL_TABS: WorkspaceTab[] = ['summary', 'costs', 'participants', 'payments'];
  const LAST_METHOD_KEY = 'petepete_last_pay_method';

  function readInitialTab(): { tab: WorkspaceTab; explicit: boolean } {
    if (typeof window === 'undefined') return { tab: 'summary', explicit: false };
    const q = new URLSearchParams(window.location.search).get('tab');
    if (q && ALL_TABS.includes(q as WorkspaceTab)) {
      return { tab: q as WorkspaceTab, explicit: true };
    }
    return { tab: 'summary', explicit: false };
  }

  function readLastPayMethod(): PaymentMethod {
    if (typeof sessionStorage === 'undefined') return 'bank_transfer';
    const saved = sessionStorage.getItem(LAST_METHOD_KEY);
    if (saved === 'bank_transfer' || saved === 'ewallet_qris' || saved === 'cash' || saved === 'other') {
      return saved;
    }
    return 'bank_transfer';
  }

  function persistLastPayMethod(method: PaymentMethod) {
    lastPayMethod = method;
    try {
      sessionStorage.setItem(LAST_METHOD_KEY, method);
    } catch {
      // Abaikan bila sessionStorage dibatasi
    }
  }

  const initialTabInfo = readInitialTab();
  let tab = $state<WorkspaceTab>(initialTabInfo.tab);
  let hasExplicitTabParam = $state(initialTabInfo.explicit);
  let initialTabResolved = $state(false);
  let loading = $state(true);
  let loadError = $state<string | null>(null);
  let data = $state<SessionWorkspacePayload | null>(null);
  let currentEtag = $state<string | null>(null);
  let actionMsg = $state<string | null>(null);
  let actionErr = $state<string | null>(null);
  let treasuryInfo = $state<string | null>(null);
  let copiedRsvp = $state(false);
  let copiedBillId = $state<string | null>(null);
  let toastText = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | null = null;
  let copiedRsvpTimer: ReturnType<typeof setTimeout> | null = null;
  let copiedBillTimer: ReturnType<typeof setTimeout> | null = null;
  let undoPayment = $state<{ txnId: string; memberName: string } | null>(null);
  let undoingPayment = $state(false);
  let showOverdueList = $state(false);
  let showAdvancedCost = $state(false);
  let showCancelDanger = $state(false);
  let showVoidBills = $state(false);
  let showRevisionHistory = $state(false);
  let showTalanganGuide = $state(false);

  // Mode Revisi Tagihan (IMP-REV-06)
  let revisionMode = $state(false);
  let revCosts = $state<CostItemDetail[]>([]);
  let revParticipants = $state<SessionParticipantDetail[]>([]);
  let revDirty = $state(false);
  let revPreviewLoading = $state(false);
  let revPreview = $state<RevisionPreviewPayload | null>(null);
  let revPreviewErr = $state<string | null>(null);
  let showRevPreviewModal = $state(false);
  let revReason = $state('');
  let revApplying = $state(false);
  let revApplyErr = $state<string | null>(null);
  let revStaleConflict = $state(false);
  let recentRevisionBanner = $state<{ revisionNo: number; reason: string } | null>(null);
  let showUnchangedRevDiffs = $state(false);

  // Modal Konfirmasi Terbitkan Tagihan dengan Ringkasan Penalang & Peringatan (IMP-REV-05)
  let showIssueConfirmModal = $state(false);
  let issueModalErr = $state<string | null>(null);

  // Filter & pencarian Tagihan Patungan
  let billFilter = $state<'all' | 'unpaid' | 'paid'>('all');
  let billSearch = $state('');
  let showPaidBills = $state(false);

  // Modal Kartu Ringkasan PNG (PP-SHR-03)
  let pngModal = $state<RenderedSummaryPng | null>(null);
  let renderingPng = $state(false);

  // Metode bayar terakhir yang diingat untuk swipe cepat & modal bayar
  let lastPayMethod = $state<PaymentMethod>(readLastPayMethod());
  let quickPayingBillId = $state<string | null>(null);

  // Fluid Sheet Konfirmasi Bersama untuk Aksi Destruktif / Mengunci
  type ConfirmActionState = {
    title: string;
    description: string;
    confirmLabel: string;
    tone: 'primary' | 'warning' | 'error';
    run: () => Promise<void>;
  };
  let confirmAction = $state<ConfirmActionState | null>(null);
  let confirmBusy = $state(false);
  let confirmErr = $state<string | null>(null);

  function showToast(msg: string, undo?: { txnId: string; memberName: string } | null) {
    if (toastTimer) clearTimeout(toastTimer);
    toastText = msg;
    undoPayment = undo ?? null;
    const duration = undo ? 6000 : 2800;
    toastTimer = setTimeout(() => {
      if (toastText === msg) {
        toastText = null;
        undoPayment = null;
      }
    }, duration);
  }

  async function copyToClipboard(rawValue: string, successToast: string): Promise<boolean> {
    actionErr = null;
    let copied = false;
    if (typeof navigator !== 'undefined' && navigator.clipboard?.writeText) {
      try {
        await navigator.clipboard.writeText(rawValue);
        copied = true;
      } catch {
        copied = false;
      }
    }
    if (!copied && typeof document !== 'undefined') {
      try {
        const ta = document.createElement('textarea');
        ta.value = rawValue;
        ta.setAttribute('readonly', '');
        ta.style.position = 'fixed';
        ta.style.top = '-9999px';
        ta.style.opacity = '0';
        document.body.appendChild(ta);
        ta.focus();
        ta.select();
        ta.setSelectionRange(0, rawValue.length);
        copied = document.execCommand('copy');
        document.body.removeChild(ta);
      } catch {
        copied = false;
      }
    }
    if (copied) {
      showToast(successToast);
      return true;
    }
    actionErr = 'Gagal menyalin otomatis di browser ini. Silakan salin manual.';
    return false;
  }

  // Modal Catat Pembayaran / Lunas / Cicilan / Kelebihan Bayar (PP-PAY-01)
  let payModalBill = $state<BillItem | null>(null);
  let payModalMode = $state<'full' | 'partial'>('full');
  let payAmount = $state('');
  let payMethod = $state<PaymentMethod>(readLastPayMethod());
  let payNotes = $state('');
  let payAllowOverpayment = $state(false);
  let paySaving = $state(false);
  let payModalErr = $state<string | null>(null);

  const parsedPayAmount = $derived(parseRupiahInput(payAmount));
  const payOverpaymentExcess = $derived(
    payModalBill &&
      payModalMode === 'partial' &&
      parsedPayAmount !== null &&
      parsedPayAmount > payModalBill.remaining_due
      ? parsedPayAmount - payModalBill.remaining_due
      : 0,
  );

  // Modal Catat Penggantian Penalang (PP-PAY-03)
  let reimbMember = $state<CreditMemberSummary | null>(null);
  let reimbAmount = $state('');
  let reimbNotes = $state('');
  let reimbSaving = $state(false);
  let reimbModalErr = $state<string | null>(null);

  // Modal Koreksi / Batalkan Pembayaran (PP-PAY-02 / PP-LDG-02)
  let reversePaymentTarget = $state<SessionPaymentItem | null>(null);
  let reverseReason = $state('');
  let reversing = $state(false);
  let reverseModalErr = $state<string | null>(null);

  // Input pos biaya cepat (PP-SES-03)
  let costCat = $state('Lapangan');
  let costLabel = $state('');
  let costAmount = $state('');
  let costQty = $state(1);
  let costPayer = $state('');
  let costScope = $state<'all' | 'subset'>('all');
  let costSubsetIds = $state<string[]>([]);
  let costNotes = $state('');
  let filterCat = $state('ALL');
  let savingCost = $state(false);
  let costFormErr = $state<string | null>(null);

  // Fluid Sheet Edit Pos Biaya (PATCH /api/sessions/:sid/costs/:cid)
  let editCostItem = $state<CostItemDetail | null>(null);
  let editCostCat = $state('Lapangan');
  let editCostLabel = $state('');
  let editCostAmount = $state('');
  let editCostQty = $state(1);
  let editCostPayer = $state('');
  let editCostScope = $state<'all' | 'subset'>('all');
  let editCostSubsetIds = $state<string[]>([]);
  let editCostNotes = $state('');
  let editCostSaving = $state(false);
  let editCostErr = $state<string | null>(null);

  // Pagination state untuk list panjang di workspace sesi
  let previewPage = $state(1);
  let previewPageSize = $state(10);
  let openBillsPage = $state(1);
  let openBillsPageSize = $state(10);
  let paidBillsPage = $state(1);
  let paidBillsPageSize = $state(10);
  let costsPage = $state(1);
  let costsPageSize = $state(10);
  let participantsPage = $state(1);
  let participantsPageSize = $state(10);
  let participantSearch = $state('');
  let paymentsPage = $state(1);
  let paymentsPageSize = $state(10);

  // Tambah tamu cepat & tarif tetap seragam di Tab Peserta (PP-SES-05)
  let quickGuestName = $state('');
  let addingGuest = $state(false);
  let updatingMemberId = $state<string | null>(null);
  let bulkFlatFeeInput = $state('');
  let applyingFlatFee = $state(false);

  // Fluid Sheet: Tambah Peserta Susulan (1-klik pada sesi billed/settled -> menambah tagihan & Kas Grup)
  let showLateParticipantModal = $state(false);
  let latePartMode = $state<'guest' | 'existing'>('guest');
  let lateGuestName = $state('');
  let lateExistingMemberId = $state('');
  let lateCustomAmount = $state('');
  let lateReason = $state('');
  let lateSaving = $state(false);
  let lateErr = $state<string | null>(null);

  // Terbit / Batalkan tagihan (PP-CALC-03)
  let issuing = $state(false);
  let cancelReason = $state('');
  let cancelling = $state(false);
  let cancelFormErr = $state<string | null>(null);

  // Edit Target Budget Sesi
  let editingBudget = $state(false);
  let budgetInput = $state('');
  let savingBudget = $state(false);
  let budgetErr = $state<string | null>(null);

  // Fluid Sheet Edit Info & Jadwal Sesi (PATCH /api/sessions/:sid)
  let showEditSessionModal = $state(false);
  let editSessTitle = $state('');
  let editSessStartDate = $state('');
  let editSessStartTime = $state('19:00');
  let editSessEndDate = $state('');
  let editSessEndTime = $state('');
  let editSessSaving = $state(false);
  let editSessErr = $state<string | null>(null);

  function openEditSessionModal() {
    if (!data) return;
    editSessTitle = data.session.title;
    editSessStartDate = toLocalDateInput(data.session.starts_at);
    editSessStartTime = toLocalTimeInput(data.session.starts_at) || '19:00';
    editSessEndDate = toLocalDateInput(data.session.ends_at);
    editSessEndTime = toLocalTimeInput(data.session.ends_at);
    editSessErr = null;
    showEditSessionModal = true;
  }

  async function saveSessionInfo(e: SubmitEvent) {
    e.preventDefault();
    if (!data || editSessSaving) return;
    editSessErr = null;

    const title = editSessTitle.trim();
    if (!title || title.length > 80) {
      editSessErr = 'Judul sesi wajib diisi (maksimal 80 karakter).';
      return;
    }
    const startsIso = combineLocalDateTimeToIso(editSessStartDate, editSessStartTime);
    if (!startsIso) {
      editSessErr = 'Tanggal dan jam mulai sesi tidak valid.';
      return;
    }

    let endsIso = '';
    const hasEndDate = editSessEndDate.trim().length > 0;
    const hasEndTime = editSessEndTime.trim().length > 0;
    if (hasEndDate || hasEndTime) {
      const effectiveEndDate = hasEndDate ? editSessEndDate.trim() : editSessStartDate.trim();
      const effectiveEndTime = hasEndTime ? editSessEndTime.trim() : editSessStartTime.trim() || '19:00';
      const parsedEnd = combineLocalDateTimeToIso(effectiveEndDate, effectiveEndTime);
      if (!parsedEnd) {
        editSessErr = 'Tanggal atau jam selesai sesi tidak valid.';
        return;
      }
      if (Date.parse(parsedEnd) < Date.parse(startsIso)) {
        editSessErr = 'Waktu selesai tidak boleh lebih awal dari waktu mulai.';
        return;
      }
      endsIso = parsedEnd;
    }

    editSessSaving = true;
    try {
      await apiRequest(`/api/sessions/${sessionId}`, {
        method: 'PATCH',
        body: JSON.stringify({
          title,
          starts_at: startsIso,
          ends_at: endsIso,
        }),
      });
      showEditSessionModal = false;
      showToast('Info & jadwal sesi diperbarui.');
      await loadSession(false);
    } catch (err) {
      editSessErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui jadwal sesi.';
    } finally {
      editSessSaving = false;
    }
  }

  const visibleTabs = $derived<WorkspaceTab[]>(
    data && data.session.status === 'draft'
      ? ['costs', 'participants', 'summary']
      : ['summary', 'costs', 'participants', 'payments'],
  );

  const canRevise = $derived(
    Boolean(data && data.session.status !== 'draft' && data.session.group_status !== 'archived'),
  );
  const isEditable = $derived(Boolean(data && (data.session.status === 'draft' || revisionMode)));
  const displayedCosts = $derived(revisionMode ? revCosts : (data?.cost_items ?? []));
  const displayedParticipants = $derived(
    revisionMode ? revParticipants : (data?.participants ?? []),
  );
  const filteredParticipants = $derived.by(() => {
    const q = participantSearch.trim().toLowerCase();
    if (!q) return displayedParticipants;
    return displayedParticipants.filter((p) => p.display_name.toLowerCase().includes(q));
  });
  const pagedParticipants = $derived(
    paginateItems(filteredParticipants, participantsPage, participantsPageSize),
  );
  const pagedPreviewParticipants = $derived(
    paginateItems(data?.preview?.result?.participants ?? [], previewPage, previewPageSize),
  );
  const pagedPayments = $derived(paginateItems(data?.payments ?? [], paymentsPage, paymentsPageSize));
  const displayedTotalCost = $derived(
    revisionMode
      ? revCosts.reduce((sum, item) => sum + item.total_amount, 0)
      : (data?.total_cost ?? 0),
  );
  const displayedCategoryTotals = $derived.by(() => {
    if (!revisionMode) return data?.category_totals ?? {};
    const map: Record<string, number> = {};
    for (const item of revCosts) {
      map[item.category] = (map[item.category] ?? 0) + item.total_amount;
    }
    return map;
  });

  function tabLabel(t: WorkspaceTab): string {
    if (t === 'summary') {
      return data?.session.status === 'draft' ? 'Pratinjau & Terbitkan' : 'Ringkasan';
    }
    if (t === 'costs') return `Biaya (${displayedCosts.length})`;
    if (t === 'participants') {
      return `Peserta (${displayedParticipants.filter((p) => p.is_billed).length})`;
    }
    return `Pemasukan (${activePaymentsCount})`;
  }

  function switchTab(next: WorkspaceTab) {
    if (!visibleTabs.includes(next)) {
      next = data?.session.status === 'draft' ? 'costs' : 'summary';
    }
    if (tab !== next) {
      actionMsg = null;
      actionErr = null;
      treasuryInfo = null;
      costFormErr = null;
      cancelFormErr = null;
      tab = next;
    }
    if (typeof window !== 'undefined') {
      const url = new URL(window.location.href);
      url.searchParams.set('tab', next);
      window.history.replaceState(window.history.state, '', `${url.pathname}${url.search}`);
    }
  }

  function handleTabKeydown(e: KeyboardEvent, idx: number) {
    const list = visibleTabs;
    let nextIdx: number | null = null;
    if (e.key === 'ArrowRight') nextIdx = (idx + 1) % list.length;
    else if (e.key === 'ArrowLeft') nextIdx = (idx - 1 + list.length) % list.length;
    else if (e.key === 'Home') nextIdx = 0;
    else if (e.key === 'End') nextIdx = list.length - 1;
    if (nextIdx === null) return;
    e.preventDefault();
    const nextTab = list[nextIdx];
    switchTab(nextTab);
    document.getElementById(`sw-tab-${nextTab}`)?.focus();
  }

  function openBudgetEditor() {
    budgetInput =
      data?.session.target_budget && data.session.target_budget > 0
        ? formatRupiahInput(data.session.target_budget)
        : '';
    editingBudget = true;
    budgetErr = null;
    actionErr = null;
  }

  async function saveTargetBudget(e: SubmitEvent) {
    e.preventDefault();
    if (!data || savingBudget) return;
    const raw = String(budgetInput ?? '').trim();
    const parsed = raw === '' ? 0 : parseRupiahInput(raw);
    if (parsed === null || parsed < 0) {
      budgetErr = 'Nominal target budget harus berupa angka Rupiah yang valid.';
      return;
    }
    savingBudget = true;
    budgetErr = null;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}`, {
        method: 'PATCH',
        body: JSON.stringify(
          parsed > 0 ? { target_budget: parsed } : { clear_target_budget: true },
        ),
      });
      editingBudget = false;
      showToast(
        parsed > 0
          ? `Target budget diperbarui ke ${formatRupiah(parsed)}.`
          : 'Target budget dihapus.',
      );
      await loadSession(false);
    } catch (err) {
      budgetErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui target budget.';
    } finally {
      savingBudget = false;
    }
  }

  async function clearTargetBudget() {
    if (!data || savingBudget) return;
    savingBudget = true;
    budgetErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}`, {
        method: 'PATCH',
        body: JSON.stringify({ clear_target_budget: true }),
      });
      editingBudget = false;
      showToast('Target budget dihapus.');
      await loadSession(false);
    } catch (err) {
      budgetErr = err instanceof ApiClientError ? err.message : 'Gagal menghapus target budget.';
    } finally {
      savingBudget = false;
    }
  }

  async function loadSession(isPoll = false) {
    const reqSessionId = sessionId;
    if (!isPoll) {
      loading = !data;
      loadError = null;
    }
    try {
      const res = await apiRequestWithEtag<SessionWorkspacePayload>(
        `/api/sessions/${reqSessionId}`,
        isPoll ? currentEtag : null,
      );
      if (reqSessionId !== sessionId) return;
      if (res.status === 304) return;
      data = res.data;
      currentEtag = res.etag;
      loadError = null;
      if (!costPayer || !res.data.participants.some((p) => p.member_id === costPayer)) {
        costPayer = res.data.host_member_id;
      }
      if (
        res.data.suggested_categories.length > 0 &&
        !res.data.suggested_categories.includes(costCat)
      ) {
        costCat = res.data.suggested_categories[0];
      }
      if (!initialTabResolved) {
        initialTabResolved = true;
        if (!hasExplicitTabParam && res.data.session.status === 'draft' && res.data.cost_items.length === 0) {
          tab = 'costs';
        }
      }
      if (res.data.session.status === 'draft' && tab === 'payments') {
        tab = 'costs';
      }
    } catch (err) {
      if (reqSessionId !== sessionId) return;
      if (!isPoll) {
        loadError = err instanceof ApiClientError ? err.message : 'Gagal memuat data sesi. Periksa koneksi Anda.';
      }
    } finally {
      if (reqSessionId === sessionId) {
        loading = false;
      }
    }
  }

  // Reaktif terhadap perubahan sessionId / groupId (mis. setelah membuat Sesi Biaya Tambahan)
  $effect(() => {
    const currentSid = sessionId;
    const currentGid = groupId;
    if (currentSid && currentGid) {
      untrack(() => {
        data = null;
        currentEtag = null;
        loadError = null;
        actionMsg = null;
        actionErr = null;
        treasuryInfo = null;
        costPayer = '';
        editCostItem = null;
        filterCat = 'ALL';
        billSearch = '';
        billFilter = 'all';
        showCancelDanger = false;
        showRevisionHistory = false;
        revisionMode = false;
        revCosts = [];
        revParticipants = [];
        revDirty = false;
        revPreview = null;
        revPreviewErr = null;
        showRevPreviewModal = false;
        revReason = '';
        revApplyErr = null;
        revStaleConflict = false;
        recentRevisionBanner = null;
        showIssueConfirmModal = false;
        issueModalErr = null;
        const freshTab = readInitialTab();
        tab = freshTab.tab;
        hasExplicitTabParam = freshTab.explicit;
        initialTabResolved = false;
        loading = true;
        void loadSession(false);
      });
    }
  });

  // Polling ringan 15 detik khusus saat status `draft` & tab terlihat (PP-SES-04)
  $effect(() => {
    if (typeof window === 'undefined' || typeof document === 'undefined') return;
    const pollTimer = setInterval(() => {
      if (document.visibilityState === 'visible' && data?.session.status === 'draft') {
        void loadSession(true);
      }
    }, 15_000);

    const onVisibilityOrFocus = () => {
      if (document.visibilityState === 'visible' && data?.session.status === 'draft') {
        void loadSession(true);
      }
    };
    window.addEventListener('focus', onVisibilityOrFocus);
    document.addEventListener('visibilitychange', onVisibilityOrFocus);

    return () => {
      clearInterval(pollTimer);
      window.removeEventListener('focus', onVisibilityOrFocus);
      document.removeEventListener('visibilitychange', onVisibilityOrFocus);
    };
  });

  onDestroy(() => {
    if (toastTimer) clearTimeout(toastTimer);
    if (copiedRsvpTimer) clearTimeout(copiedRsvpTimer);
    if (copiedBillTimer) clearTimeout(copiedBillTimer);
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

  function toggleSubsetMember(mid: string) {
    if (costSubsetIds.includes(mid)) {
      costSubsetIds = costSubsetIds.filter((id) => id !== mid);
    } else {
      costSubsetIds = [...costSubsetIds, mid];
    }
    costFormErr = null;
  }

  const parsedCostUnitPrice = $derived(parseRupiahInput(costAmount));
  const costPreviewTotal = $derived(
    parsedCostUnitPrice !== null && parsedCostUnitPrice > 0
      ? parsedCostUnitPrice * Math.max(1, Math.floor(Number(costQty) || 1))
      : 0,
  );

  async function addCostItem(e: Event) {
    e.preventDefault();
    if (savingCost) return;
    actionMsg = null;
    actionErr = null;
    costFormErr = null;
    const unitPrice = parseRupiahInput(costAmount);
    if (unitPrice === null || unitPrice <= 0) {
      costFormErr = `Nominal pos biaya harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    if (costScope === 'subset' && costSubsetIds.length === 0) {
      costFormErr = 'Pilih minimal 1 peserta yang menanggung biaya sebagian.';
      return;
    }
    const qty = Math.max(1, Math.floor(Number(costQty) || 1));
    const nextLabel = costLabel.trim() || costCat;
    const payerId = costPayer || data?.host_member_id || displayedParticipants[0]?.member_id || '';
    const payerName =
      displayedParticipants.find((p) => p.member_id === payerId)?.display_name ?? 'Penalang';

    if (revisionMode) {
      const localItem: CostItemDetail = {
        id: `draft_${newIdempotencyKey()}`,
        category: costCat,
        label: nextLabel,
        quantity: qty,
        unit_price: unitPrice,
        total_amount: qty * unitPrice,
        paid_by_member_id: payerId,
        paid_by_name: payerName,
        scope: costScope,
        subset_member_ids: costScope === 'subset' ? [...costSubsetIds] : [],
        notes: costNotes.trim() || null,
      };
      revCosts = [...revCosts, localItem];
      revDirty = true;
      costLabel = '';
      costAmount = '';
      costQty = 1;
      costScope = 'all';
      costSubsetIds = [];
      costNotes = '';
      showToast('Pos biaya ditambahkan ke draf revisi.');
      return;
    }

    savingCost = true;
    try {
      await apiRequest(`/api/sessions/${sessionId}/costs`, {
        method: 'POST',
        body: JSON.stringify({
          category: costCat,
          label: nextLabel,
          quantity: qty,
          unit_price: unitPrice,
          paid_by_member_id: costPayer || undefined,
          scope: costScope,
          subset_member_ids: costScope === 'subset' ? costSubsetIds : [],
          notes: costNotes.trim() || null,
        }),
      });
      costLabel = '';
      costAmount = '';
      costQty = 1;
      costScope = 'all';
      costSubsetIds = [];
      costNotes = '';
      showToast('Pos biaya berhasil ditambahkan.');
      await loadSession(false);
    } catch (err) {
      costFormErr = err instanceof ApiClientError ? err.message : 'Gagal menambah pos biaya.';
    } finally {
      savingCost = false;
    }
  }

  const parsedEditCostUnitPrice = $derived(parseRupiahInput(editCostAmount));
  const editCostPreviewTotal = $derived(
    parsedEditCostUnitPrice !== null && parsedEditCostUnitPrice > 0
      ? parsedEditCostUnitPrice * Math.max(1, Math.floor(Number(editCostQty) || 1))
      : 0,
  );
  const editCostCategories = $derived.by(() => {
    const base = data?.suggested_categories ?? [];
    if (editCostItem && !base.includes(editCostItem.category)) {
      return [...base, editCostItem.category];
    }
    return base;
  });

  function openEditCostModal(item: CostItemDetail) {
    editCostItem = item;
    editCostCat = item.category;
    editCostLabel = item.label;
    editCostAmount = formatRupiahInput(item.unit_price);
    editCostQty = Math.max(1, item.quantity);
    editCostPayer = item.paid_by_member_id;
    editCostScope = item.scope;
    editCostSubsetIds =
      item.scope === 'subset'
        ? item.subset_member_ids.filter((id) =>
            displayedParticipants.some(
              (p) => p.member_id === id && p.is_billed && p.custom_amount === null,
            ),
          )
        : [];
    editCostNotes = item.notes ?? '';
    editCostErr = null;
  }

  function toggleEditSubsetMember(mid: string) {
    if (editCostSubsetIds.includes(mid)) {
      editCostSubsetIds = editCostSubsetIds.filter((id) => id !== mid);
    } else {
      editCostSubsetIds = [...editCostSubsetIds, mid];
    }
    editCostErr = null;
  }

  async function saveEditedCostItem(e: Event) {
    e.preventDefault();
    if (!editCostItem || editCostSaving) return;
    editCostErr = null;
    const unitPrice = parseRupiahInput(editCostAmount);
    if (unitPrice === null || unitPrice <= 0) {
      editCostErr = `Nominal pos biaya harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    const qty = Math.max(1, Math.floor(Number(editCostQty) || 1));
    if (editCostScope === 'subset' && editCostSubsetIds.length === 0) {
      editCostErr = 'Pilih minimal 1 peserta yang menanggung biaya sebagian.';
      return;
    }
    const nextLabel = editCostLabel.trim() || editCostCat;

    if (revisionMode) {
      const targetId = editCostItem.id;
      const payerId = editCostPayer || editCostItem.paid_by_member_id;
      const payerName =
        displayedParticipants.find((p) => p.member_id === payerId)?.display_name ??
        editCostItem.paid_by_name;
      revCosts = revCosts.map((c) =>
        c.id === targetId
          ? {
              ...c,
              category: editCostCat,
              label: nextLabel,
              quantity: qty,
              unit_price: unitPrice,
              total_amount: qty * unitPrice,
              paid_by_member_id: payerId,
              paid_by_name: payerName,
              scope: editCostScope,
              subset_member_ids: editCostScope === 'subset' ? [...editCostSubsetIds] : [],
              notes: editCostNotes.trim() || null,
            }
          : c,
      );
      revDirty = true;
      editCostItem = null;
      showToast(`Pos biaya "${nextLabel}" diperbarui di draf revisi.`);
      if (filterCat !== 'ALL' && !(filterCat in displayedCategoryTotals)) {
        filterCat = 'ALL';
      }
      return;
    }

    editCostSaving = true;
    try {
      await apiRequest(`/api/sessions/${sessionId}/costs/${editCostItem.id}`, {
        method: 'PATCH',
        body: JSON.stringify({
          category: editCostCat,
          label: nextLabel,
          quantity: qty,
          unit_price: unitPrice,
          paid_by_member_id: editCostPayer || undefined,
          scope: editCostScope,
          subset_member_ids: editCostScope === 'subset' ? editCostSubsetIds : [],
          notes: editCostNotes.trim() || null,
        }),
      });
      editCostItem = null;
      showToast(`Pos biaya "${nextLabel}" diperbarui.`);
      await loadSession(false);
      if (filterCat !== 'ALL' && data && !(filterCat in data.category_totals)) {
        filterCat = 'ALL';
      }
    } catch (err) {
      editCostErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui pos biaya.';
    } finally {
      editCostSaving = false;
    }
  }

  function requestRemoveCostItem(item: CostItemDetail) {
    if (revisionMode) {
      revCosts = revCosts.filter((c) => c.id !== item.id);
      revDirty = true;
      if (filterCat !== 'ALL' && !revCosts.some((c) => c.category === filterCat)) {
        filterCat = 'ALL';
      }
      showToast(`Pos biaya "${item.label}" dihapus dari draf revisi.`);
      return;
    }
    confirmErr = null;
    confirmAction = {
      title: `Hapus "${item.label}"?`,
      description: `Pos biaya ${formatRupiah(item.total_amount)} (ditalangi ${item.paid_by_name}) akan dihapus dari sesi ini dan pembagian patungan langsung dihitung ulang.`,
      confirmLabel: 'Ya, Hapus Pos Biaya',
      tone: 'error',
      run: async () => {
        await apiRequest(`/api/sessions/${sessionId}/costs/${item.id}`, { method: 'DELETE' });
        showToast(`Pos biaya "${item.label}" dihapus.`);
        await loadSession(false);
      },
    };
  }

  async function updateParticipant(
    p: SessionParticipantDetail,
    patch: Partial<{ is_billed: boolean; weight_centi: number; custom_amount: number | null }>,
  ) {
    if (revisionMode) {
      revParticipants = revParticipants.map((row) =>
        row.member_id === p.member_id
          ? {
              ...row,
              is_billed: patch.is_billed ?? row.is_billed,
              weight_centi: patch.weight_centi ?? row.weight_centi,
              custom_amount:
                patch.custom_amount !== undefined ? patch.custom_amount : row.custom_amount,
            }
          : row,
      );
      revDirty = true;
      return;
    }
    if (updatingMemberId === p.member_id) return;
    updatingMemberId = p.member_id;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}/participants/${p.member_id}`, {
        method: 'PUT',
        body: JSON.stringify({
          is_billed: patch.is_billed ?? p.is_billed,
          weight_centi: patch.weight_centi ?? p.weight_centi,
          custom_amount:
            patch.custom_amount !== undefined ? patch.custom_amount : p.custom_amount,
        }),
      });
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui data peserta.';
    } finally {
      updatingMemberId = null;
    }
  }

  async function addQuickGuest(e: Event) {
    e.preventDefault();
    if (addingGuest || !quickGuestName.trim()) return;
    addingGuest = true;
    actionErr = null;
    try {
      const name = quickGuestName.trim();
      const m = await apiRequest<{ id: string }>(`/api/groups/${groupId}/members`, {
        method: 'POST',
        body: JSON.stringify({ display_name: name, role: 'guest' }),
      });
      if (revisionMode) {
        revParticipants = [
          ...revParticipants,
          {
            member_id: m.id,
            display_name: name,
            role: 'guest',
            rsvp: 'none',
            is_billed: true,
            weight_centi: 100,
            custom_amount: null,
            prior_balance: 0,
          },
        ];
        revDirty = true;
        quickGuestName = '';
        showToast(`Tamu "${name}" ditambahkan ke draf revisi.`);
      } else {
        await apiRequest(`/api/sessions/${sessionId}/participants/${m.id}`, {
          method: 'PUT',
          body: JSON.stringify({ is_billed: true, weight_centi: 100, custom_amount: null }),
        });
        quickGuestName = '';
        showToast(`Tamu "${name}" ditambahkan ke sesi.`);
        await loadSession(false);
      }
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menambah tamu.';
    } finally {
      addingGuest = false;
    }
  }

  async function applyFlatFeeToAll(clear = false) {
    if (!data || applyingFlatFee) return;
    actionErr = null;
    const billedList = displayedParticipants.filter((p) => p.is_billed);
    if (billedList.length === 0) {
      actionErr = 'Centang minimal 1 peserta yang ikut patungan terlebih dahulu.';
      return;
    }
    let nextCustom: number | null = null;
    if (!clear) {
      const parsed = parseRupiahInput(bulkFlatFeeInput);
      if (parsed === null || parsed < 0) {
        actionErr = 'Masukkan nominal tarif tetap per orang yang valid.';
        return;
      }
      nextCustom = parsed;
    }

    if (revisionMode) {
      revParticipants = revParticipants.map((p) =>
        p.is_billed ? { ...p, custom_amount: nextCustom } : p,
      );
      if (nextCustom !== null) {
        revCosts = revCosts.map((c) =>
          c.scope === 'subset' ? { ...c, scope: 'all', subset_member_ids: [] } : c,
        );
      }
      revDirty = true;
      showToast(
        nextCustom !== null
          ? `Tarif tetap ${formatRupiah(nextCustom)} diterapkan ke ${billedList.length} peserta (draf revisi).`
          : 'Tarif peserta dikembalikan ke bagi rata (draf revisi).',
      );
      return;
    }

    applyingFlatFee = true;
    try {
      await apiRequest(`/api/sessions/${sessionId}/participants/apply-custom`, {
        method: 'POST',
        body: JSON.stringify({ custom_amount: nextCustom }),
      });
      showToast(
        nextCustom !== null
          ? `Tarif tetap ${formatRupiah(nextCustom)} diterapkan ke ${billedList.length} peserta.`
          : 'Tarif peserta dikembalikan ke bagi rata.',
      );
      await loadSession(false);
    } catch (err) {
      actionErr =
        err instanceof ApiClientError ? err.message : 'Gagal menerapkan tarif tetap peserta.';
    } finally {
      applyingFlatFee = false;
    }
  }

  const uncheckedParticipants = $derived(
    (data?.participants ?? []).filter((p) => !p.is_billed),
  );

  const sessionBillMemberIds = $derived(new Set((data?.bills ?? []).map((b) => b.member_id)));
  const sessionCostPayerIds = $derived(new Set(displayedCosts.map((c) => c.paid_by_member_id)));

  function canDeleteGuestParticipant(p: SessionParticipantDetail): boolean {
    if (!data || p.role !== 'guest' || revisionMode || data.session.group_status === 'archived') {
      return false;
    }
    if (sessionCostPayerIds.has(p.member_id)) return false;
    if (data.session.status === 'draft') return true;
    return !p.is_billed && !sessionBillMemberIds.has(p.member_id);
  }

  const removableAbsentGuests = $derived(
    displayedParticipants.filter(
      (p) => canDeleteGuestParticipant(p) && (p.rsvp === 'no' || !p.is_billed),
    ),
  );

  function requestDeleteGuestParticipant(p: SessionParticipantDetail) {
    if (!canDeleteGuestParticipant(p)) return;
    confirmErr = null;
    confirmAction = {
      title: `Hapus tamu "${p.display_name}"?`,
      description:
        'Tamu ini akan dihapus dari daftar peserta sesi ini. Jika belum memiliki riwayat di sesi lain, data tamu juga dibersihkan otomatis dari daftar RSVP grup.',
      confirmLabel: 'Ya, Hapus Tamu',
      tone: 'error',
      run: async () => {
        const res = await apiRequest<{
          removed_from_session: boolean;
          deleted_member: boolean;
          display_name: string;
        }>(`/api/sessions/${sessionId}/participants/${p.member_id}`, {
          method: 'DELETE',
        });
        showToast(
          res.deleted_member
            ? `Tamu "${p.display_name}" dihapus dari sesi dan dibersihkan dari grup.`
            : `Tamu "${p.display_name}" dihapus dari sesi ini.`,
        );
        await loadSession(false);
      },
    };
  }

  function requestCleanupAbsentGuests() {
    const targets = removableAbsentGuests;
    if (targets.length === 0) return;
    const previewNames =
      targets.length <= 4
        ? targets.map((t) => t.display_name).join(', ')
        : `${targets
            .slice(0, 4)
            .map((t) => t.display_name)
            .join(', ')}, dan ${targets.length - 4} lainnya`;
    confirmErr = null;
    confirmAction = {
      title: `Hapus ${targets.length} tamu tidak hadir?`,
      description: `Anggota tamu yang tidak hadir / tidak ikut patungan (${previewNames}) akan dihapus dari sesi ini. Tamu yang belum punya riwayat di sesi lain juga dibersihkan otomatis dari daftar RSVP grup.`,
      confirmLabel: `Ya, Hapus ${targets.length} Tamu`,
      tone: 'error',
      run: async () => {
        const res = await apiRequest<{
          removed_count: number;
          deleted_members_count: number;
          removed_names: string[];
        }>(`/api/sessions/${sessionId}/participants/cleanup-absent-guests`, {
          method: 'POST',
        });
        showToast(
          res.removed_count > 0
            ? `${res.removed_count} anggota tamu tidak hadir berhasil dihapus.`
            : 'Tidak ada anggota tamu tidak hadir yang perlu dihapus.',
        );
        await loadSession(false);
      },
    };
  }

  function detectUniformCustomFee(): number | null {
    if (!data) return null;
    const billedCustom = data.participants.filter((p) => p.is_billed && p.custom_amount !== null);
    const totalBilled = data.participants.filter((p) => p.is_billed).length;
    if (totalBilled > 0 && billedCustom.length === totalBilled) {
      const first = billedCustom[0].custom_amount;
      if (first !== null && billedCustom.every((p) => p.custom_amount === first)) {
        return first;
      }
    }
    return null;
  }

  function openLateParticipantModal() {
    if (!data || !canRevise) return;
    const uniformFee = detectUniformCustomFee();
    latePartMode = uncheckedParticipants.length > 0 ? 'existing' : 'guest';
    lateExistingMemberId = uncheckedParticipants[0]?.member_id ?? '';
    lateGuestName = '';
    lateCustomAmount = uniformFee !== null ? formatRupiahInput(uniformFee) : '';
    lateReason = '';
    lateErr = null;
    showLateParticipantModal = true;
  }

  async function submitLateParticipant(e: SubmitEvent) {
    e.preventDefault();
    if (!data || lateSaving) return;
    lateErr = null;

    let targetMemberId = '';
    let targetName = '';
    let isNewGuest = false;

    if (latePartMode === 'existing') {
      const found = uncheckedParticipants.find((p) => p.member_id === lateExistingMemberId);
      if (!found) {
        lateErr = 'Pilih anggota yang ingin ditambahkan ke sesi ini.';
        return;
      }
      targetMemberId = found.member_id;
      targetName = found.display_name;
    } else {
      const trimmed = lateGuestName.trim();
      if (!trimmed) {
        lateErr = 'Nama peserta susulan wajib diisi.';
        return;
      }
      targetName = trimmed;
      isNewGuest = true;
    }

    const rawCustom = lateCustomAmount.trim();
    let customVal: number | null = null;
    if (rawCustom !== '') {
      const parsed = parseRupiahInput(rawCustom);
      if (parsed === null || parsed < 0) {
        lateErr = 'Nominal biaya kustom harus berupa angka Rupiah yang valid.';
        return;
      }
      customVal = parsed;
    }

    lateSaving = true;
    try {
      if (isNewGuest) {
        const created = await apiRequest<{ id: string }>(`/api/groups/${groupId}/members`, {
          method: 'POST',
          body: JSON.stringify({ display_name: targetName, role: 'guest' }),
        });
        targetMemberId = created.id;
      }

      const nextParticipants = data.participants.map((p) =>
        p.member_id === targetMemberId
          ? {
              member_id: p.member_id,
              is_billed: true,
              weight_centi: p.weight_centi || 100,
              custom_amount: customVal,
            }
          : {
              member_id: p.member_id,
              is_billed: p.is_billed,
              weight_centi: p.weight_centi,
              custom_amount: p.custom_amount,
            },
      );
      if (!nextParticipants.some((p) => p.member_id === targetMemberId)) {
        nextParticipants.push({
          member_id: targetMemberId,
          is_billed: true,
          weight_centi: 100,
          custom_amount: customVal,
        });
      }

      const reason = lateReason.trim() || `Tambah peserta susulan: ${targetName}`;
      await apiRequest(`/api/sessions/${sessionId}/revise`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          cost_items: data.cost_items.map((c) => ({
            id: c.id,
            category: c.category,
            label: c.label,
            quantity: c.quantity,
            unit_price: c.unit_price,
            paid_by_member_id: c.paid_by_member_id,
            scope: c.scope,
            subset_member_ids: c.scope === 'subset' ? c.subset_member_ids : [],
            notes: c.notes,
          })),
          participants: nextParticipants,
          reason,
          expected_rsvp_version: data.session.rsvp_version,
        }),
      });
      showLateParticipantModal = false;
      showToast(
        customVal !== null
          ? `${targetName} ditambahkan (${formatRupiah(customVal)}). Tagihan & Kas Grup diperbarui!`
          : `${targetName} ditambahkan ke daftar tagihan sesi!`,
      );
      await loadSession(false);
    } catch (err) {
      lateErr = err instanceof ApiClientError ? err.message : 'Gagal menambahkan peserta susulan.';
    } finally {
      lateSaving = false;
    }
  }

  const issuePayerSummaries = $derived.by(() => {
    if (!data?.preview?.result) return [];
    return data.preview.result.participants
      .filter((p) => p.talangan_in_session > 0)
      .map((p) => ({
        member_id: p.member_id,
        display_name: participantNameMap.get(p.member_id) ?? p.member_id,
        is_billed: p.is_billed,
        share: p.share,
        talangan: p.talangan_in_session,
        amount_due: p.amount_due,
        projected_balance: p.projected_balance,
      }));
  });

  const issueContextWarnings = $derived.by(() => {
    if (!data?.preview?.result) return [];
    const warnings: string[] = [];
    const refTime = Date.parse(data.session.ends_at ?? data.session.starts_at);
    if (!Number.isNaN(refTime) && refTime > Date.now()) {
      warnings.push(
        'Acara masih akan berlangsung. Tenang, jika ada biaya tambahan nanti kamu tetap bisa memperbaruinya lewat Revisi Tagihan.',
      );
    }
    const unrespondedCount = data.participants.filter((p) => p.rsvp === 'none').length;
    if (unrespondedCount > 0) {
      warnings.push(
        `Masih ada ${unrespondedCount} anggota yang belum mengisi RSVP. Pastikan peserta yang dicentang ikut patungan sudah sesuai.`,
      );
    }
    const nonBilledPayers = issuePayerSummaries.filter((p) => !p.is_billed);
    if (nonBilledPayers.length > 0) {
      const names = nonBilledPayers.map((p) => p.display_name).join(', ');
      warnings.push(
        `Penalang ${names} tidak dicentang ikut patungan. Seluruh dana talangannya otomatis dicatat sebagai saldo Perlu Diganti.`,
      );
    }
    if (
      data.session.target_budget &&
      data.session.target_budget > 0 &&
      data.preview.result.total_cost < data.session.target_budget * 0.5
    ) {
      warnings.push(
        `Total biaya saat ini (${formatRupiah(data.preview.result.total_cost)}) masih di bawah 50% Target Budget (${formatRupiah(data.session.target_budget)}). Pastikan tidak ada pos biaya yang terlewat.`,
      );
    }
    return warnings;
  });

  function requestIssueSession() {
    if (!data?.preview?.result || issuing) return;
    issueModalErr = null;
    showIssueConfirmModal = true;
  }

  async function executeIssueSession() {
    if (!data?.preview?.result || issuing) return;
    issuing = true;
    issueModalErr = null;
    actionMsg = null;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}/issue`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
      });
      showIssueConfirmModal = false;
      showToast('Tagihan berhasil diterbitkan ke Buku Kas!');
      await loadSession(false);
      switchTab('summary');
    } catch (err) {
      issueModalErr = err instanceof ApiClientError ? err.message : 'Gagal menerbitkan tagihan.';
    } finally {
      issuing = false;
    }
  }

  function enterRevisionMode(targetTab?: 'costs' | 'participants') {
    if (!data || !canRevise) return;
    revCosts = data.cost_items.map((c) => ({
      ...c,
      subset_member_ids: [...c.subset_member_ids],
    }));
    revParticipants = data.participants.map((p) => ({ ...p }));
    revDirty = false;
    revPreview = null;
    revPreviewErr = null;
    revApplyErr = null;
    revStaleConflict = false;
    recentRevisionBanner = null;
    actionErr = null;
    actionMsg = null;
    revisionMode = true;
    if (!costPayer || !revParticipants.some((p) => p.member_id === costPayer)) {
      costPayer = data.host_member_id;
    }
    if (targetTab) {
      switchTab(targetTab);
    } else if (tab === 'summary' || tab === 'payments') {
      switchTab('costs');
    }
  }

  function requestExitRevisionMode() {
    if (!revDirty) {
      revisionMode = false;
      revPreview = null;
      revPreviewErr = null;
      return;
    }
    confirmErr = null;
    confirmAction = {
      title: 'Batalkan perubahan revisi?',
      description:
        'Semua perubahan pos biaya dan peserta yang belum diterapkan akan dibuang. Data tagihan di Buku Kas tetap seperti semula.',
      confirmLabel: 'Ya, Buang Perubahan',
      tone: 'warning',
      run: async () => {
        revisionMode = false;
        revDirty = false;
        revPreview = null;
        revPreviewErr = null;
      },
    };
  }

  function buildRevisionSnapshotPayload() {
    return {
      cost_items: revCosts.map((c) => ({
        id: c.id.startsWith('draft_') ? null : c.id,
        category: c.category,
        label: c.label,
        quantity: c.quantity,
        unit_price: c.unit_price,
        paid_by_member_id: c.paid_by_member_id,
        scope: c.scope,
        subset_member_ids: c.scope === 'subset' ? c.subset_member_ids : [],
        notes: c.notes,
      })),
      participants: revParticipants.map((p) => ({
        member_id: p.member_id,
        is_billed: p.is_billed,
        weight_centi: p.weight_centi,
        custom_amount: p.custom_amount,
      })),
    };
  }

  async function openRevisionPreview() {
    if (!data || !revisionMode || revPreviewLoading) return;
    revPreviewLoading = true;
    revPreviewErr = null;
    revApplyErr = null;
    revStaleConflict = false;
    showUnchangedRevDiffs = false;
    try {
      const preview = await apiRequest<RevisionPreviewPayload>(
        `/api/sessions/${sessionId}/revise/preview`,
        {
          method: 'POST',
          body: JSON.stringify(buildRevisionSnapshotPayload()),
        },
      );
      revPreview = preview;
      revReason = '';
      showRevPreviewModal = true;
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal memuat pratinjau revisi.';
    } finally {
      revPreviewLoading = false;
    }
  }

  async function applySessionRevision(e: Event) {
    e.preventDefault();
    if (!data || !revPreview?.valid || revApplying) return;
    revApplyErr = null;
    revStaleConflict = false;
    const reason = revReason.trim();
    if (!reason) {
      revApplyErr = 'Alasan revisi wajib diisi agar riwayat buku kas transparan.';
      return;
    }
    revApplying = true;
    try {
      const res = await apiRequest<{
        revision_no: number;
        status: 'billed' | 'settled';
        has_ledger_changes: boolean;
      }>(`/api/sessions/${sessionId}/revise`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          ...buildRevisionSnapshotPayload(),
          reason,
          expected_rsvp_version: data.session.rsvp_version,
        }),
      });
      showRevPreviewModal = false;
      revisionMode = false;
      revDirty = false;
      revPreview = null;
      revReason = '';
      await loadSession(false);
      recentRevisionBanner = { revisionNo: res.revision_no, reason };
      showToast(`Revisi #${res.revision_no} berhasil diterapkan ke Buku Kas!`);
      switchTab('summary');
    } catch (err) {
      if (err instanceof ApiClientError && err.code === 'STALE_SESSION_VERSION') {
        revStaleConflict = true;
        revApplyErr =
          'Data sesi baru saja berubah di tempat lain. Muat ulang sesi terlebih dahulu sebelum menerapkan revisi.';
      } else {
        revApplyErr = err instanceof ApiClientError ? err.message : 'Gagal menerapkan revisi tagihan.';
      }
    } finally {
      revApplying = false;
    }
  }

  function isDiffChanged(d: RevisionMemberDiff): boolean {
    return (
      d.prev_is_billed !== d.new_is_billed ||
      d.prev_share !== d.new_share ||
      d.prev_talangan !== d.new_talangan ||
      d.prev_remaining_due !== d.new_remaining_due ||
      d.prev_status !== d.new_status ||
      d.ledger_delta !== 0
    );
  }

  function billStatusLabel(st: RevisionMemberDiff['new_status']): string {
    if (st === 'paid') return 'Lunas';
    if (st === 'partial') return 'Cicilan';
    if (st === 'unpaid') return 'Menunggu';
    if (st === 'void') return 'Dibatalkan';
    return 'Tidak ikut';
  }

  const changedRevMemberDiffs = $derived(
    (revPreview?.member_diffs ?? []).filter(isDiffChanged),
  );
  const unchangedRevMemberDiffs = $derived(
    (revPreview?.member_diffs ?? []).filter((d) => !isDiffChanged(d)),
  );

  async function copyRevisionUpdateWa() {
    if (!data || typeof window === 'undefined') return;
    const msg = buildRevisionUpdateGroupMessage(data, window.location.origin, recentRevisionBanner);
    await copyToClipboard(msg, 'Teks pembaruan revisi WhatsApp disalin!');
  }

  function buildRevisionUpdateWaHref(): string {
    if (!data || typeof window === 'undefined') return '#';
    return buildWaUrl(
      buildRevisionUpdateGroupMessage(data, window.location.origin, recentRevisionBanner),
    );
  }

  function requestCancelIssue(e: Event) {
    e.preventDefault();
    cancelFormErr = null;
    if (activePaymentsCount > 0) {
      cancelFormErr = 'Batalkan atau koreksi pembayaran yang sudah masuk dulu sebelum mengembalikan sesi ke Draf.';
      return;
    }
    const reason = cancelReason.trim();
    if (!reason) {
      cancelFormErr = 'Alasan pembatalan wajib diisi.';
      return;
    }
    confirmErr = null;
    confirmAction = {
      title: 'Batalkan tagihan & kembali ke Draf?',
      description: `Seluruh tagihan sesi ini akan dibatalkan, entri buku kas dibalik otomatis, dan sesi kembali terbuka untuk diedit. Alasan: "${reason}".`,
      confirmLabel: 'Ya, Batalkan Tagihan',
      tone: 'warning',
      run: async () => {
        cancelling = true;
        actionMsg = null;
        actionErr = null;
        try {
          await apiRequest(`/api/sessions/${sessionId}/cancel-issue`, {
            method: 'POST',
            body: JSON.stringify({ reason }),
          });
          cancelReason = '';
          showCancelDanger = false;
          showToast('Tagihan dibatalkan dan sesi kembali ke Draf.');
          await loadSession(false);
        } finally {
          cancelling = false;
        }
      },
    };
  }

  async function copyRsvpLink() {
    if (!data || typeof window === 'undefined') return;
    const url = `${window.location.origin}/rsvp/${data.session.rsvp_token}`;
    const msg = buildRsvpMessage(
      data.session.group_name,
      data.session.title,
      data.session.starts_at,
      data.session.ends_at,
      url,
    );
    const ok = await copyToClipboard(msg, 'Teks ajakan & tautan RSVP disalin!');
    if (ok) {
      copiedRsvp = true;
      if (copiedRsvpTimer) clearTimeout(copiedRsvpTimer);
      copiedRsvpTimer = setTimeout(() => (copiedRsvp = false), 2000);
    }
  }

  function buildRsvpWaHref(): string {
    if (!data || typeof window === 'undefined') return '#';
    const url = `${window.location.origin}/rsvp/${data.session.rsvp_token}`;
    return buildWaUrl(
      buildRsvpMessage(
        data.session.group_name,
        data.session.title,
        data.session.starts_at,
        data.session.ends_at,
        url,
      ),
    );
  }

  async function copyBulkSummaryWa() {
    if (!data || typeof window === 'undefined') return;
    const msg = buildBulkSessionBillsMessage(data, window.location.origin);
    await copyToClipboard(msg, 'Teks rekap patungan WhatsApp disalin!');
  }

  function buildBulkSummaryWaHref(): string {
    if (!data || typeof window === 'undefined') return '#';
    return buildWaUrl(buildBulkSessionBillsMessage(data, window.location.origin));
  }

  async function openSummaryPngModal() {
    if (!data || renderingPng) return;
    renderingPng = true;
    actionErr = null;
    try {
      pngModal = await renderSessionSummaryPng(data);
    } catch (err) {
      actionErr = err instanceof Error ? err.message : 'Gagal membuat kartu ringkasan.';
    } finally {
      renderingPng = false;
    }
  }

  async function handleSharePng() {
    if (!pngModal || !data) return;
    const res = await sharePngBlob(pngModal.blob, pngModal.filename, `Ringkasan ${data.session.title}`);
    showToast(res === 'shared' ? 'Siap dibagikan!' : 'Gambar PNG diunduh!');
  }

  async function copyBillLink(bill: BillItem) {
    if (typeof window === 'undefined') return;
    const url = `${window.location.origin}/bill/${bill.bill_token}`;
    const ok = await copyToClipboard(url, `Tautan tagihan ${bill.display_name} disalin!`);
    if (ok) {
      copiedBillId = bill.id;
      if (copiedBillTimer) clearTimeout(copiedBillTimer);
      copiedBillTimer = setTimeout(() => {
        if (copiedBillId === bill.id) copiedBillId = null;
      }, 2000);
    }
  }

  function buildBillWaHref(bill: BillItem): string {
    if (!data || typeof window === 'undefined') return '#';
    const url = `${window.location.origin}/bill/${bill.bill_token}`;
    const revCount = data.session.revision_count ?? 0;
    const latestRev = data.revisions && data.revisions.length > 0 ? data.revisions[0] : null;
    const text = buildPersonalBillMessage(
      data.session.group_name,
      data.session.title,
      bill.display_name,
      bill.remaining_due,
      url,
      revCount > 0
        ? {
            revisionNo: latestRev?.revision_no ?? revCount,
            reason: latestRev?.reason ?? null,
            paidAmount: bill.paid_amount,
          }
        : null,
    );
    return buildWaUrl(text, bill.phone);
  }

  const overdueSessionBills = $derived.by(() => {
    if (!data || data.session.status === 'draft') return [];
    const cutoffMs = Date.now() - 24 * 60 * 60 * 1000;
    return data.bills.filter((b) => {
      if (b.status !== 'unpaid' && b.status !== 'partial') return false;
      if (b.remaining_due <= 0) return false;
      const ts = Date.parse(b.created_at);
      return !Number.isNaN(ts) && ts <= cutoffMs;
    });
  });

  async function copyOverdueSessionReminder() {
    if (!data || typeof window === 'undefined' || overdueSessionBills.length === 0) return;
    const lines = [
      `Halo teman-teman *${data.session.group_name}* 👋`,
      `Pengingat santai untuk patungan *${data.session.title}* yang masih terbuka ya:`,
      '',
      ...overdueSessionBills.map((b) => `• ${b.display_name}: *${formatRupiah(b.remaining_due)}*`),
      '',
      `Cek rincian & nomor rekening di sini: ${window.location.origin}/share/${data.session.group_share_token}`,
    ];
    await copyToClipboard(lines.join('\n'), 'Daftar pengingat H+1 disalin!');
  }

  function openPaymentModal(bill: BillItem, mode: 'full' | 'partial' = 'partial') {
    payModalBill = bill;
    payModalMode = mode;
    payAmount = formatRupiahInput(bill.remaining_due);
    payMethod = lastPayMethod;
    payNotes = '';
    payAllowOverpayment = false;
    payModalErr = null;
  }

  async function quickPayFull(bill: BillItem) {
    if (quickPayingBillId || bill.status === 'paid' || bill.status === 'void' || bill.remaining_due <= 0) return;
    quickPayingBillId = bill.id;
    actionErr = null;
    treasuryInfo = null;
    const method = lastPayMethod;
    try {
      const res = await apiRequest<{
        ledger_txn_id?: string;
        bill_status: string;
        session_settled: boolean;
      }>(`/api/bills/${bill.id}/payments`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          amount: bill.remaining_due,
          method,
          notes: 'Pelunasan cepat',
        }),
      });
      const methodLabel = PAYMENT_METHOD_LABELS[method] ?? method;
      showToast(
        res.session_settled
          ? `${bill.display_name} Lunas (${methodLabel}). Semua tagihan selesai!`
          : `${bill.display_name} Lunas ${formatRupiah(bill.remaining_due)} (${methodLabel})`,
        res.ledger_txn_id ? { txnId: res.ledger_txn_id, memberName: bill.display_name } : null,
      );
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat pelunasan cepat.';
      if (err instanceof ApiClientError && err.code === 'BILL_ALREADY_PAID') {
        await loadSession(false);
      }
    } finally {
      quickPayingBillId = null;
    }
  }

  function memberFrontedInSession(memberId: string): number {
    if (!data) return 0;
    return data.cost_items
      .filter((c) => c.paid_by_member_id === memberId)
      .reduce((sum, c) => sum + c.total_amount, 0);
  }

  function memberShareInSession(memberId: string): number | null {
    if (!data) return null;
    const bill = data.bills.find((b) => b.member_id === memberId && b.status !== 'void');
    return bill ? bill.share : null;
  }

  async function submitInstallment(e: Event) {
    e.preventDefault();
    if (!payModalBill || paySaving) return;
    payModalErr = null;
    const amt =
      payModalMode === 'full' ? payModalBill.remaining_due : parseRupiahInput(payAmount);
    if (amt === null || amt <= 0) {
      payModalErr = `Nominal pembayaran harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    const isOverpayment = amt > payModalBill.remaining_due;
    if (isOverpayment && !payAllowOverpayment) {
      payModalErr = `Nominal melebihi sisa tagihan (${formatRupiah(payModalBill.remaining_due)}). Centang opsi kelebihan bayar di atas jika peserta memang sudah membayar lebih.`;
      return;
    }
    paySaving = true;
    treasuryInfo = null;
    try {
      persistLastPayMethod(payMethod);
      const res = await apiRequest<{
        ledger_txn_id?: string;
        bill_status: string;
        session_settled: boolean;
        overpayment_credit?: number;
      }>(`/api/bills/${payModalBill.id}/payments`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
        body: JSON.stringify({
          amount: amt,
          method: payMethod,
          allow_overpayment: isOverpayment,
          notes:
            payNotes.trim() ||
            (isOverpayment
              ? `Bayar lebih ${formatRupiah(amt - payModalBill.remaining_due)} (masuk Perlu Diganti)`
              : payModalMode === 'full'
                ? 'Pelunasan penuh'
                : null),
        }),
      });
      const memberName = payModalBill.display_name;
      const methodLabel = PAYMENT_METHOD_LABELS[payMethod] ?? payMethod;
      const overCredit = res.overpayment_credit ?? 0;
      payModalBill = null;
      payAllowOverpayment = false;
      showToast(
        overCredit > 0
          ? `${memberName} Lunas (${formatRupiah(amt)}). Kelebihan ${formatRupiah(overCredit)} masuk ke Perlu Diganti!`
          : res.session_settled
            ? `${memberName} Lunas (${methodLabel}). Semua tagihan sesi ini selesai!`
            : `${memberName} ${res.bill_status === 'paid' ? 'Lunas' : 'Cicilan'} ${formatRupiah(amt)} (${methodLabel})`,
        res.ledger_txn_id ? { txnId: res.ledger_txn_id, memberName } : null,
      );
      await loadSession(false);
    } catch (err) {
      payModalErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat pembayaran.';
      if (err instanceof ApiClientError && err.code === 'BILL_ALREADY_PAID') {
        payModalBill = null;
        actionErr = payModalErr;
        await loadSession(false);
      }
    } finally {
      paySaving = false;
    }
  }

  async function handleUndoLastPayment() {
    if (!undoPayment || undoingPayment) return;
    const target = undoPayment;
    undoingPayment = true;
    actionErr = null;
    try {
      await apiRequest(`/api/groups/${groupId}/ledger/${target.txnId}/reverse`, {
        method: 'POST',
        body: JSON.stringify({ reason: 'Urungkan cepat oleh Host' }),
      });
      undoPayment = null;
      showToast(`Pembayaran ${target.memberName} diurungkan.`);
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal mengurungkan pembayaran.';
    } finally {
      undoingPayment = false;
    }
  }

  function openReimburseModal(member: CreditMemberSummary) {
    reimbMember = member;
    reimbAmount = formatRupiahInput(member.balance);
    reimbNotes = '';
    reimbModalErr = null;
  }

  async function submitReimbursement(e: Event) {
    e.preventDefault();
    if (!reimbMember || reimbSaving) return;
    reimbModalErr = null;
    const amt = parseRupiahInput(reimbAmount);
    if (amt === null || amt <= 0) {
      reimbModalErr = `Nominal penggantian harus lebih dari ${formatRupiah(0)}.`;
      return;
    }
    if (amt > reimbMember.balance) {
      reimbModalErr = `Nominal melebihi hak ganti tersedia (${formatRupiah(reimbMember.balance)}).`;
      return;
    }
    reimbSaving = true;
    treasuryInfo = null;
    try {
      const res = await apiRequest<{ treasury_notice: string | null }>(
        `/api/groups/${groupId}/reimbursements`,
        {
          method: 'POST',
          headers: { 'Idempotency-Key': newIdempotencyKey() },
          body: JSON.stringify({
            member_id: reimbMember.member_id,
            amount: amt,
            notes: reimbNotes.trim() || null,
          }),
        },
      );
      const name = reimbMember.display_name;
      reimbMember = null;
      showToast(`Penggantian ke ${name} (${formatRupiah(amt)}) tercatat.`);
      treasuryInfo = res.treasury_notice;
      await loadSession(false);
    } catch (err) {
      reimbModalErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat penggantian.';
    } finally {
      reimbSaving = false;
    }
  }

  async function submitReversePayment(e: Event) {
    e.preventDefault();
    if (!reversePaymentTarget || reversing) return;
    reverseModalErr = null;
    const reason = reverseReason.trim();
    if (!reason) {
      reverseModalErr = 'Alasan koreksi pembayaran wajib diisi.';
      return;
    }
    reversing = true;
    try {
      await apiRequest(`/api/groups/${groupId}/ledger/${reversePaymentTarget.ledger_txn_id}/reverse`, {
        method: 'POST',
        body: JSON.stringify({ reason }),
      });
      reversePaymentTarget = null;
      reverseReason = '';
      showToast('Pembayaran dibatalkan melalui jurnal koreksi.');
      await loadSession(false);
    } catch (err) {
      reverseModalErr = err instanceof ApiClientError ? err.message : 'Gagal membatalkan pembayaran.';
    } finally {
      reversing = false;
    }
  }

  const dateRangeLabel = $derived.by(() => {
    if (!data) return '';
    return formatSessionScheduleId(data.session.starts_at, data.session.ends_at);
  });

  const activePaymentsCount = $derived(
    (data?.payments ?? []).filter((p) => !p.reversed_by_txn_id).length,
  );
  const activePaymentsTotal = $derived(
    (data?.payments ?? []).filter((p) => !p.reversed_by_txn_id).reduce((acc, p) => acc + p.amount, 0),
  );

  const budgetPercent = $derived(
    data?.session.target_budget && data.session.target_budget > 0
      ? Math.min(100, Math.round((data.total_cost / data.session.target_budget) * 100))
      : 0,
  );
  const budgetProgressClass = $derived(
    data?.session.target_budget && data.total_cost > data.session.target_budget
      ? 'progress progress-error w-full'
      : budgetPercent >= 85 && data?.session.target_budget && data.total_cost < data.session.target_budget
        ? 'progress progress-warning w-full'
        : 'progress progress-success w-full',
  );
  const filteredCosts = $derived(
    !data
      ? []
      : filterCat === 'ALL'
        ? displayedCosts
        : displayedCosts.filter((c) => c.category === filterCat),
  );
  const participantNameMap = $derived(
    new Map(displayedParticipants.map((p) => [p.member_id, p.display_name])),
  );

  // Pisahkan tagihan aktif vs tagihan dibatalkan (void) agar tidak pernah salah hitung / tampil Menunggu
  const activeBills = $derived((data?.bills ?? []).filter((b) => b.status !== 'void'));
  const voidBills = $derived((data?.bills ?? []).filter((b) => b.status === 'void'));
  const sessionBilledTotal = $derived(activeBills.reduce((sum, b) => sum + b.share, 0));
  const sessionKasDiff = $derived(
    data && data.session.status !== 'draft' ? sessionBilledTotal - data.total_cost : 0,
  );
  const hasAnyCustomParticipant = $derived(
    displayedParticipants.some((p) => p.is_billed && p.custom_amount !== null),
  );

  const settlementBreakdown = $derived.by(() => {
    const total = activeBills.length;
    if (total === 0) return { total: 0, paid: 0, partial: 0, unpaid: 0, paidPct: 0, partialPct: 0 };
    const paid = activeBills.filter((b) => b.status === 'paid').length;
    const partial = activeBills.filter((b) => b.status === 'partial').length;
    const unpaid = activeBills.filter((b) => b.status === 'unpaid').length;
    return {
      total,
      paid,
      partial,
      unpaid,
      paidPct: Math.round((paid / total) * 100),
      partialPct: Math.round((partial / total) * 100),
    };
  });

  const openBillsTotal = $derived(
    activeBills.reduce((sum, b) => sum + (b.status !== 'paid' ? b.remaining_due : 0), 0),
  );
  const reimburseTotal = $derived(
    (data?.credit_members ?? []).reduce((sum, cm) => sum + cm.balance, 0),
  );
  const openBillsCount = $derived(
    activeBills.filter((b) => b.status === 'unpaid' || b.status === 'partial').length,
  );
  const paidBillsCount = $derived(
    activeBills.filter((b) => b.status === 'paid').length,
  );

  const filteredActiveBillsByQuery = $derived.by(() => {
    const q = billSearch.trim().toLowerCase();
    if (!q) return activeBills;
    return activeBills.filter((b) => b.display_name.toLowerCase().includes(q));
  });
  const filteredOpenBills = $derived(
    billFilter === 'paid'
      ? []
      : filteredActiveBillsByQuery.filter((b) => b.status === 'unpaid' || b.status === 'partial'),
  );
  const filteredPaidBills = $derived(
    billFilter === 'unpaid'
      ? []
      : filteredActiveBillsByQuery.filter((b) => b.status === 'paid'),
  );
  const shouldExpandPaidBills = $derived(
    showPaidBills || billFilter === 'paid' || billSearch.trim().length > 0 || openBillsCount === 0,
  );
</script>

<section class="flex w-full min-w-0 flex-col gap-5">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button
      type="button"
      class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5"
      onclick={() => onNavigate(`/g/${groupId}`)}
    >
      <Icon name="arrow-left" size={14} />
      <span>{data?.session.group_name ?? 'Grup'}</span>
    </button>
    {#if data && data.session.status === 'draft'}
      <div class="flex flex-wrap gap-2">
        <a
          href={buildRsvpWaHref()}
          target="_blank"
          rel="noopener noreferrer"
          class="btn btn-success btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
        >
          <Icon name="message" size={14} />
          <span>Kirim RSVP WA</span>
        </a>
        <button
          type="button"
          class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
          onclick={copyRsvpLink}
        >
          <SwapIcon active={copiedRsvp} idleIcon="copy" size={14} />
          <span>{copiedRsvp ? 'Teks RSVP Disalin' : 'Salin Teks RSVP'}</span>
        </button>
      </div>
    {:else if data}
      <div class="flex flex-wrap gap-2">
        <a
          href={buildBulkSummaryWaHref()}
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
          onclick={copyBulkSummaryWa}
        >
          <Icon name="copy" size={14} />
          <span>Salin Rekap</span>
        </button>
        <button
          type="button"
          class="btn btn-outline btn-primary min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
          disabled={renderingPng}
          onclick={openSummaryPngModal}
        >
          <Icon name="image" size={14} />
          <span>{renderingPng ? 'Membuat…' : 'Kartu PNG'}</span>
        </button>
      </div>
    {/if}
  </div>

  {#if loading}
    <div class="flex w-full flex-col gap-4" role="status" aria-busy="true" aria-label="Memuat data sesi">
      <div class="skeleton h-32 w-full rounded-box"></div>
      <div class="skeleton h-12 w-full rounded-box"></div>
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div class="skeleton h-52 w-full rounded-box"></div>
        <div class="skeleton h-52 w-full rounded-box"></div>
      </div>
    </div>
  {:else if loadError || !data}
    <div role="alert" class="pt-inset-group p-5 flex flex-wrap items-center justify-between gap-3 text-sm">
      <div class="flex items-start gap-2.5 min-w-0">
        <Icon name="alert" size={18} class="text-error mt-0.5 shrink-0" />
        <span class="text-base-content">{loadError ?? 'Sesi tidak ditemukan.'}</span>
      </div>
      <button
        type="button"
        class="btn btn-primary min-h-11 rounded-xl px-5 text-xs font-semibold gap-1.5"
        onclick={() => loadSession(false)}
      >
        <Icon name="refresh" size={14} />
        <span>Coba Lagi</span>
      </button>
    </div>
  {:else}
    <!-- Header Sesi, Strip 4-Angka & Split Ledger Proportion Bar -->
    <div class="pt-inset-group overflow-hidden">
      <div class="p-5 flex flex-col gap-3">
        <div class="flex flex-col gap-3 sm:flex-row sm:items-start sm:justify-between">
          <div class="min-w-0 flex-1">
            <div class="flex flex-wrap items-center gap-2">
              <h1 class="text-2xl font-bold text-base-content">{data.session.title}</h1>
              {#if data.session.status === 'draft'}
                <span class="badge badge-info badge-soft badge-sm gap-1">
                  <Icon name="clock" size={12} />
                  Draf
                </span>
              {:else if data.session.status === 'billed'}
                <span class="badge badge-warning badge-soft badge-sm gap-1">
                  <Icon name="circle-dot" size={12} />
                  Ditagih
                </span>
              {:else}
                <span class="badge badge-success badge-soft badge-sm gap-1">
                  <Icon name="check" size={12} />
                  Selesai
                </span>
              {/if}
              {#if (data.session.revision_count ?? 0) > 0}
                <span class="badge badge-secondary badge-soft badge-sm num">
                  Direvisi ×{data.session.revision_count}
                </span>
              {/if}
            </div>
            <div class="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs text-base-content/70">
              <span>
                <time datetime={data.session.starts_at}>{dateRangeLabel}</time>
                · Total biaya <strong class="num text-base-content">{formatRupiah(displayedTotalCost)}</strong>
                · Pembulatan <span class="num text-base-content/85">{formatRupiah(data.session.rounding_unit)}</span>
              </span>
              {#if data.session.group_status !== 'archived'}
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
                  onclick={openEditSessionModal}
                >
                  <Icon name="calendar" size={13} />
                  <span>Edit Jadwal</span>
                </button>
              {/if}
            </div>
          </div>
          <div class="flex flex-wrap items-center gap-2 shrink-0">
            {#if data.session.status === 'draft'}
              <button
                type="button"
                class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={() => switchTab('costs')}
              >
                <Icon name="plus" size={15} />
                <span>Tambah Pos Biaya</span>
              </button>
            {:else if canRevise && !revisionMode}
              <button
                type="button"
                class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={openLateParticipantModal}
              >
                <Icon name="plus" size={15} />
                <span>Peserta Susulan</span>
              </button>
              <button
                type="button"
                class="btn btn-outline btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={() => enterRevisionMode('costs')}
              >
                <Icon name="sliders" size={15} />
                <span>Revisi Tagihan</span>
              </button>
            {/if}
          </div>
        </div>
      </div>

      <!-- Strip 4 Angka Utama Buku Kas (High-contrast /70, Distinct Liability Color text-info) -->
      {#if data.session.status !== 'draft'}
        <div class="pt-cash-strip" aria-label="Ringkasan posisi kas sesi">
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold text-base-content/70">
              Sisa Tagihan
            </span>
            <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {openBillsTotal > 0 ? 'text-warning' : 'text-success'}">
              {formatRupiah(openBillsTotal)}
            </strong>
            <span class="text-xs text-base-content/70">
              {openBillsCount > 0 ? `${openBillsCount} orang belum lunas` : 'Semua peserta lunas'}
            </span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold text-base-content/70">
              Dana di Bendahara
            </span>
            <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(data.treasury_balance)}
            </strong>
            <span class="text-xs text-base-content/70">Siap dipakai ganti talangan</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold text-base-content/70">
              Perlu Diganti
            </span>
            <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {reimburseTotal > 0 ? 'text-info' : 'text-base-content/75'}">
              {formatRupiah(reimburseTotal)}
            </strong>
            <span class="text-xs text-base-content/70">
              {data.credit_members.length} penalang menunggu
            </span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-xs font-semibold text-base-content/70">
              Kas Grup
            </span>
            <strong class="num whitespace-nowrap text-lg sm:text-xl font-bold {data.kas_balance < 0 ? 'text-error' : 'text-success'}">
              {formatRupiah(data.kas_balance)}
            </strong>
            <span class="text-xs text-base-content/70">
              {data.kas_balance < 0 ? 'Kekurangan / defisit kas' : 'Surplus pembulatan & kas'}
            </span>
          </div>
        </div>
      {/if}

      <div class="p-5 flex flex-col gap-3.5">
        <!-- Split Ledger Proportion Bar -->
        {#if data.session.status !== 'draft' && settlementBreakdown.total > 0}
          <div class="flex flex-col gap-1.5">
            <div class="flex h-2 w-full overflow-hidden rounded-full bg-base-200" role="img" aria-label={`Pelunasan: ${settlementBreakdown.paid} lunas, ${settlementBreakdown.partial} cicilan, ${settlementBreakdown.unpaid} menunggu`}>
              {#if settlementBreakdown.paidPct > 0}
                <div class="bg-success transition-[width] duration-200" style={`width: ${settlementBreakdown.paidPct}%`}></div>
              {/if}
              {#if settlementBreakdown.partialPct > 0}
                <div class="bg-info transition-[width] duration-200" style={`width: ${settlementBreakdown.partialPct}%`}></div>
              {/if}
              {#if settlementBreakdown.unpaid > 0}
                <div class="bg-warning/75 flex-1"></div>
              {/if}
            </div>
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-base-content/75">
              <div class="flex flex-wrap items-center gap-3">
                <span class="inline-flex items-center gap-1.5">
                  <span class="h-2 w-2 rounded-full bg-success"></span>
                  Lunas <strong class="num text-base-content">{settlementBreakdown.paid}</strong>
                </span>
                {#if settlementBreakdown.partial > 0}
                  <span class="inline-flex items-center gap-1.5">
                    <span class="h-2 w-2 rounded-full bg-info"></span>
                    Cicilan <strong class="num text-base-content">{settlementBreakdown.partial}</strong>
                  </span>
                {/if}
                {#if settlementBreakdown.unpaid > 0}
                  <span class="inline-flex items-center gap-1.5">
                    <span class="h-2 w-2 rounded-full bg-warning"></span>
                    Menunggu <strong class="num text-base-content">{settlementBreakdown.unpaid}</strong>
                  </span>
                {/if}
              </div>
              <span class="num text-xs text-base-content/70">
                {settlementBreakdown.paid} dari {settlementBreakdown.total} peserta lunas
              </span>
            </div>
          </div>
        {/if}

        <!-- Target Budget Adaptif -->
        {#if editingBudget}
          <form
            class="rounded-xl bg-base-200/70 p-3.5 flex flex-col gap-3"
            onsubmit={saveTargetBudget}
            novalidate
          >
            <div class="flex flex-col gap-2 sm:flex-row sm:items-end">
              <label class="flex flex-1 min-w-0 flex-col gap-1 text-xs">
                <span class="font-semibold text-base-content/85">Target Budget Sesi (Rp)</span>
                <input
                  type="text"
                  name="target_budget"
                  inputmode="numeric"
                  autocomplete="off"
                  aria-invalid={Boolean(budgetErr)}
                  aria-describedby={budgetErr ? 'sw-budget-err' : undefined}
                  class={budgetErr ? 'input input-error num min-h-11 w-full rounded-xl bg-base-100' : 'input num min-h-11 w-full rounded-xl bg-base-100'}
                  placeholder="Mis. 3.700.000 (kosongkan untuk hapus)"
                  value={budgetInput}
                  oninput={(e) => {
                    budgetInput = applyRupiahInput(e.currentTarget);
                    budgetErr = null;
                  }}
                />
              </label>
              <div class="flex flex-wrap items-center gap-2">
                <button type="submit" class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold" disabled={savingBudget}>
                  {savingBudget ? 'Menyimpan…' : 'Simpan'}
                </button>
                {#if data.session.target_budget && data.session.target_budget > 0}
                  <button
                    type="button"
                    class="btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs font-semibold text-error"
                    disabled={savingBudget}
                    onclick={clearTargetBudget}
                  >
                    Hapus
                  </button>
                {/if}
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs"
                  disabled={savingBudget}
                  onclick={() => (editingBudget = false)}
                >
                  Batal
                </button>
              </div>
            </div>
            {#if budgetErr}
              <div id="sw-budget-err" role="alert" class="alert alert-error alert-soft text-xs">
                <Icon name="alert" size={14} class="shrink-0" />
                <span>{budgetErr}</span>
              </div>
            {/if}
          </form>
        {:else if data.session.target_budget && data.session.target_budget > 0}
          <div class="rounded-xl bg-base-200/60 p-3.5 flex flex-col gap-2">
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div class="flex flex-wrap items-center gap-2">
                <span>Target Budget: <strong class="num text-base-content">{formatRupiah(data.session.target_budget)}</strong></span>
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
                  onclick={openBudgetEditor}
                >
                  <Icon name="sliders" size={13} />
                  <span>Ubah Target</span>
                </button>
              </div>
              <span>
                Sisa:
                <strong class={data.session.target_budget - data.total_cost < 0 ? 'num text-error' : 'num text-success'}>
                  {formatRupiah(data.session.target_budget - data.total_cost)}
                </strong>
                (<span class="num">{budgetPercent}%</span>)
              </span>
            </div>
            <progress
              class={budgetProgressClass}
              value={budgetPercent}
              max="100"
              aria-label={`Pemakaian target budget ${budgetPercent} persen`}
            ></progress>
          </div>
        {:else}
          <div>
            <button
              type="button"
              class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-base-content/75 hover:text-primary gap-1.5"
              onclick={openBudgetEditor}
            >
              <Icon name="plus" size={14} />
              <span>Atur Target Budget</span>
            </button>
          </div>
        {/if}

        <!-- Rekap per Kategori -->
        {#if Object.keys(displayedCategoryTotals).length > 0}
          <div class="flex flex-wrap gap-1.5 text-xs">
            {#each Object.entries(displayedCategoryTotals) as [cat, amt]}
              <span class="badge badge-ghost badge-sm num">
                {cat}: {formatRupiah(amt)}
              </span>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    {#if actionMsg}
      <div role="status" aria-live="polite" class="alert alert-success alert-soft text-sm">
        <Icon name="check-circle" size={16} class="shrink-0" />
        <span>{actionMsg}</span>
      </div>
    {/if}
    {#if treasuryInfo}
      <div role="status" aria-live="polite" class="alert alert-info alert-soft text-sm">
        <Icon name="info" size={16} class="shrink-0" />
        <span>{treasuryInfo}</span>
      </div>
    {/if}
    {#if actionErr}
      <div role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} class="shrink-0" />
        <span>{actionErr}</span>
      </div>
    {/if}

    <!-- Banner Sukses Revisi Tagihan + 1-Klik Bagikan ke WhatsApp -->
    {#if recentRevisionBanner}
      <div
        role="status"
        aria-live="polite"
        class="rounded-box border border-success/40 bg-success/10 p-4 flex flex-col gap-3"
      >
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="flex items-start gap-2.5 min-w-0">
            <Icon name="check-circle" size={18} class="text-success mt-0.5 shrink-0" />
            <div class="min-w-0">
              <p class="font-semibold text-sm text-base-content">
                Revisi #{recentRevisionBanner.revisionNo} berhasil diterapkan ke Buku Kas
              </p>
              <p class="mt-0.5 text-xs text-base-content/75">
                Alasan: {recentRevisionBanner.reason}. Bagikan pembaruan ini ke grup WhatsApp agar teman-teman tahu perubahan tagihannya.
              </p>
            </div>
          </div>
          <button
            type="button"
            aria-label="Tutup banner revisi"
            class="btn btn-ghost btn-sm rounded-xl px-2 text-xs text-base-content/70"
            onclick={() => (recentRevisionBanner = null)}
          >
            <Icon name="x" size={14} />
          </button>
        </div>
        <div class="flex flex-wrap gap-2">
          <a
            href={buildRevisionUpdateWaHref()}
            target="_blank"
            rel="noopener noreferrer"
            class="btn btn-success min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
          >
            <Icon name="message" size={14} />
            <span>Bagikan Pembaruan Revisi ke WA</span>
          </a>
          <button
            type="button"
            class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
            onclick={copyRevisionUpdateWa}
          >
            <Icon name="copy" size={14} />
            <span>Salin Teks Revisi</span>
          </button>
        </div>
      </div>
    {/if}

    <!-- Banner Aktif Mode Revisi Tagihan (Staging Lokal Sebelum Terapkan) -->
    {#if revisionMode}
      <div
        role="region"
        aria-label="Mode Revisi Tagihan"
        class="rounded-box border border-primary/40 bg-primary/10 p-4 flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between"
      >
        <div class="flex items-start gap-2.5 min-w-0">
          <Icon name="sliders" size={18} class="text-primary mt-0.5 shrink-0" />
          <div class="min-w-0">
            <p class="font-semibold text-sm text-base-content">
              Mode Revisi Tagihan · Perubahan belum disimpan ke Buku Kas
            </p>
            <p class="mt-0.5 text-xs text-base-content/75">
              Ubah pos biaya, penalang, atau peserta di tab <strong>Biaya</strong> dan <strong>Peserta</strong>, lalu tinjau selisihnya sebelum diterapkan.
            </p>
          </div>
        </div>
        <div class="flex flex-wrap items-center gap-2 shrink-0">
          <button
            type="button"
            class="btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs font-semibold"
            disabled={revPreviewLoading}
            onclick={requestExitRevisionMode}
          >
            Batal Revisi
          </button>
          <button
            type="button"
            class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
            disabled={revPreviewLoading}
            onclick={openRevisionPreview}
          >
            <Icon name="eye" size={14} />
            <span>{revPreviewLoading ? 'Menghitung…' : 'Tinjau & Terapkan Revisi'}</span>
          </button>
        </div>
      </div>
    {/if}

    <!-- Kartu "Ingatkan X orang" H+1 (PP-SHR-02) -->
    {#if overdueSessionBills.length > 0}
      <div class="rounded-box border border-warning/40 bg-warning/10 p-4 flex flex-col gap-3">
        <div class="flex flex-wrap items-center justify-between gap-3">
          <div class="flex items-start gap-2.5 min-w-0">
            <Icon name="bell" size={18} class="text-warning mt-0.5 shrink-0" />
            <div class="min-w-0">
              <p class="font-semibold text-sm text-base-content">
                Ingatkan {overdueSessionBills.length} orang (H+1 belum lunas)
              </p>
              <p class="text-xs text-base-content/75">
                Tagihan ini sudah terbit lebih dari 24 jam dan masih menunggu pelunasan.
              </p>
            </div>
          </div>
          <div class="flex flex-wrap gap-2">
            <button
              type="button"
              class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
              onclick={copyOverdueSessionReminder}
            >
              <Icon name="copy" size={13} />
              <span>Salin Daftar</span>
            </button>
            <button
              type="button"
              class="btn btn-warning min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
              aria-expanded={showOverdueList}
              aria-controls="sw-overdue-list"
              onclick={() => (showOverdueList = !showOverdueList)}
            >
              <span>{showOverdueList ? 'Sembunyikan' : 'Lihat Daftar'}</span>
              <Icon
                name="chevron-down"
                size={13}
                class={showOverdueList ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
              />
            </button>
          </div>
        </div>
        {#if showOverdueList}
          <div id="sw-overdue-list" class="pt-inset-group overflow-hidden divide-y divide-base-300/70" transition:drawerReveal>
            {#each overdueSessionBills as ob (ob.id)}
              <div class="flex flex-wrap items-center justify-between gap-2 px-4 py-2.5 text-xs">
                <div class="min-w-0">
                  <span class="font-semibold text-base-content">{ob.display_name}</span>
                  <span class="text-base-content/70"> · Sisa <strong class="num text-base-content">{formatRupiah(ob.remaining_due)}</strong></span>
                </div>
                <a
                  href={buildBillWaHref(ob)}
                  target="_blank"
                  rel="noopener noreferrer"
                  aria-label={`Ingatkan ${ob.display_name} lewat WhatsApp`}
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

    <!-- Bilah Tab Segmented (Scrollable di 390px, WAI-ARIA + Navigasi Panah + Sync ?tab=) -->
    <div class="w-full min-w-0 overflow-x-auto pb-0.5">
      <div role="tablist" aria-label="Bagian workspace sesi" class="pt-segmented">
        {#each visibleTabs as t, idx (t)}
          <button
            id={`sw-tab-${t}`}
            type="button"
            role="tab"
            aria-selected={tab === t}
            aria-controls={`sw-panel-${t}`}
            tabindex={tab === t ? 0 : -1}
            class="pt-seg-btn"
            onclick={() => switchTab(t)}
            onkeydown={(e) => handleTabKeydown(e, idx)}
          >
            {tabLabel(t)}
          </button>
        {/each}
      </div>
    </div>

    <!-- PANEL 1: PRATINJAU (DRAF) / RINGKASAN (TERBIT) -->
    {#if tab === 'summary'}
      <div id="sw-panel-summary" role="tabpanel" aria-labelledby="sw-tab-summary" class="flex w-full min-w-0 flex-col gap-4">
        {#if data.session.status === 'draft'}
          <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
            <div class="px-5 py-4 flex flex-col gap-3">
              <h2 class="font-display text-base font-bold text-base-content">Pratinjau Pembagian Tagihan</h2>
              {#if data.preview && !data.preview.valid}
                <div role="alert" class="alert alert-warning alert-soft text-sm">
                  <Icon name="alert" size={16} class="shrink-0" />
                  <span>Belum bisa diterbitkan: {data.preview.error}</span>
                </div>
              {:else if data.preview?.result}
                {@const kd = data.preview.result.kas_delta}
                <div class="flex flex-wrap gap-2 text-xs">
                  <span class="badge badge-neutral badge-soft badge-sm num">Total biaya: {formatRupiah(data.preview.result.total_cost)}</span>
                  <span class="badge badge-primary badge-soft badge-sm num">Total ditagih: {formatRupiah(data.preview.result.total_billed_shares)}</span>
                  {#if kd > 0}
                    <span class="badge badge-success badge-soft badge-sm num">Kelebihan masuk kas: +{formatRupiah(kd)}</span>
                  {:else if kd < 0}
                    <span class="badge badge-warning badge-soft badge-sm num">Kekurangan (ditutup kas): -{formatRupiah(Math.abs(kd))}</span>
                  {:else}
                    <span class="badge badge-ghost badge-sm num">Pas (Rp 0 ke kas)</span>
                  {/if}
                </div>
                {#if kd < 0}
                  <div role="status" class="rounded-xl border border-warning/35 bg-warning/10 px-3.5 py-2.5 text-xs text-base-content/85 flex items-start gap-2">
                    <Icon name="info" size={15} class="text-warning mt-0.5 shrink-0" />
                    <span>
                      Tagihan tetap bisa diterbitkan agar peserta tahu ada kekurangan <strong>{formatRupiah(Math.abs(kd))}</strong> (ditutup dari Kas Grup). Jika nanti ada peserta susulan yang ikut main, tambahkan lewat <strong>+ Peserta Susulan</strong> untuk menambah saldo Kas Grup.
                    </span>
                  </div>
                {/if}
              {/if}
            </div>

            {#if data.preview?.valid && data.preview.result}
              <div class="pt-scroll-table w-full min-w-0">
                <table class="table table-sm w-full">
                  <thead class="sticky top-0 z-10 bg-base-100/95 backdrop-blur">
                    <tr class="text-xs text-base-content/75">
                      <th>Peserta</th>
                      <th class="text-right">Bagian</th>
                      <th class="text-right">Talangan / Kredit</th>
                      <th class="text-right">Sisa Tagihan</th>
                      <th class="text-right">Proyeksi Saldo</th>
                    </tr>
                  </thead>
                  <tbody class="text-xs">
                    {#each pagedPreviewParticipants.items as row}
                      <tr>
                        <td class="whitespace-nowrap">
                          <span class="font-medium text-base-content">
                            {participantNameMap.get(row.member_id) ?? row.member_id}
                          </span>
                          {#if row.is_custom}
                            <span class="badge badge-sm badge-info badge-soft ml-1.5">Kustom</span>
                          {/if}
                          {#if !row.is_billed}
                            <span class="badge badge-sm badge-ghost ml-1.5">Penalang saja</span>
                          {/if}
                        </td>
                        <td class="text-right num whitespace-nowrap">{formatRupiah(row.share)}</td>
                        <td class="text-right num whitespace-nowrap">{formatRupiah(row.credit_applied)}</td>
                        <td class="text-right num font-semibold whitespace-nowrap">{formatRupiah(row.amount_due)}</td>
                        <td class="text-right num whitespace-nowrap">
                          {#if row.projected_balance > 0}
                            <span class="text-info font-semibold">+{formatRupiah(row.projected_balance)}</span>
                          {:else}
                            <span>{formatRupiah(row.projected_balance)}</span>
                          {/if}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>
              <PaginationBar
                totalItems={data.preview.result.participants.length}
                bind:page={previewPage}
                bind:pageSize={previewPageSize}
                itemLabel="peserta"
              />

              <div class="px-5 py-4 flex justify-end">
                <button
                  type="button"
                  class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold gap-1.5 sm:w-auto"
                  disabled={issuing}
                  onclick={requestIssueSession}
                >
                  <Icon name="send" size={15} />
                  <span>{issuing ? 'Menerbitkan…' : 'Terbitkan Tagihan'}</span>
                </button>
              </div>
            {/if}
          </div>
        {:else}
          <!-- Decision Grid: Tagihan Patungan (Kiri) vs Perlu Diganti (Kanan) -->
          <div class="grid w-full min-w-0 grid-cols-1 gap-4 lg:grid-cols-[1.42fr_0.95fr] items-start">
            <!-- Kolom Kiri: Tagihan Patungan -->
            <div class="pt-inset-group min-w-0 overflow-hidden">
              <div class="p-4 sm:p-5 flex flex-col gap-3 border-b border-base-300/70">
                <div class="flex flex-col gap-2 sm:flex-row sm:items-start sm:justify-between">
                  <div class="min-w-0">
                    <h2 class="font-display text-base font-bold text-base-content">Tagihan Patungan</h2>
                    <p class="text-xs text-base-content/70">
                      Geser baris ke kanan untuk langsung Lunas ({PAYMENT_METHOD_LABELS[lastPayMethod]}), atau klik tombol untuk pilih metode.
                    </p>
                  </div>
                  <div class="flex flex-wrap items-center justify-start gap-1.5 shrink-0 sm:justify-end">
                    {#if sessionKasDiff > 0}
                      <span class="badge badge-success badge-soft badge-sm num">
                        Kelebihan +{formatRupiah(sessionKasDiff)}
                      </span>
                    {:else if sessionKasDiff < 0}
                      <span class="badge badge-warning badge-soft badge-sm num">
                        Kekurangan -{formatRupiah(Math.abs(sessionKasDiff))}
                      </span>
                    {/if}
                    <span class="badge badge-neutral badge-soft badge-sm num">
                      Lunas {paidBillsCount}/{activeBills.length}
                    </span>
                  </div>
                </div>

                <!-- Toolbar Filter & Search -->
                <div class="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                  <div class="w-full min-w-0 overflow-x-auto pb-0.5 sm:w-auto">
                    <div class="pt-segmented" role="group" aria-label="Filter status tagihan">
                      <button
                        type="button"
                        class="pt-seg-btn text-xs"
                        aria-pressed={billFilter === 'all'}
                        onclick={() => (billFilter = 'all')}
                      >
                        Semua ({activeBills.length})
                      </button>
                      <button
                        type="button"
                        class="pt-seg-btn text-xs"
                        aria-pressed={billFilter === 'unpaid'}
                        onclick={() => (billFilter = 'unpaid')}
                      >
                        Belum ({openBillsCount})
                      </button>
                      <button
                        type="button"
                        class="pt-seg-btn text-xs"
                        aria-pressed={billFilter === 'paid'}
                        onclick={() => (billFilter = 'paid')}
                      >
                        Lunas ({paidBillsCount})
                      </button>
                    </div>
                  </div>
                  <label class="input flex items-center gap-1.5 min-h-11 w-full sm:w-48 rounded-xl bg-base-200/60">
                    <Icon name="search" size={14} class="text-base-content/65 shrink-0" />
                    <input
                      type="search"
                      class="grow min-w-0 bg-transparent text-xs outline-none"
                      placeholder="Cari nama peserta…"
                      aria-label="Cari nama peserta"
                      bind:value={billSearch}
                    />
                  </label>
                </div>
              </div>

              <!-- Daftar Tagihan Belum Lunas (Swipe-to-Pay Langsung Lunas + 6s Undo) -->
              {#if filteredOpenBills.length > 0}
                {@const pagedOpenBills = paginateItems(filteredOpenBills, openBillsPage, openBillsPageSize)}
                <div class="pt-scroll-list divide-y divide-base-300/70">
                  {#each pagedOpenBills.items as b (b.id)}
                    {@const covered = b.paid_amount + b.fifo_credit_applied}
                    {@const pct = b.amount_due > 0 ? Math.min(100, Math.round((covered / b.amount_due) * 100)) : 100}
                    <SwipeBillRow
                      enabled={b.status !== 'paid' && b.status !== 'void' && b.remaining_due > 0 && quickPayingBillId !== b.id}
                      revealText={`Lepas untuk Lunas (${PAYMENT_METHOD_LABELS[lastPayMethod]})`}
                      onSwipeCommit={() => quickPayFull(b)}
                    >
                      <div class="p-4 flex flex-col gap-2.5 bg-base-100">
                        <div class="flex flex-nowrap items-start justify-between gap-3">
                          <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <span class="font-semibold text-sm text-base-content">{b.display_name}</span>
                              {#if b.status === 'partial'}
                                <span class="badge badge-info badge-soft badge-sm gap-1">
                                  <Icon name="clock" size={11} />
                                  Cicilan
                                </span>
                              {:else}
                                <span class="badge badge-warning badge-soft badge-sm gap-1">
                                  <Icon name="circle-dot" size={11} />
                                  Menunggu
                                </span>
                              {/if}
                            </div>
                            <p class="mt-0.5 text-xs text-base-content/70 num">
                              Bagian {formatRupiah(b.share)}
                              {b.credit_applied > 0 ? ` · Talangan ${formatRupiah(b.credit_applied)}` : ''}
                              {b.fifo_credit_applied > 0 ? ` · Potongan sesi lain ${formatRupiah(b.fifo_credit_applied)}` : ''}
                            </p>
                          </div>
                          <div class="text-right shrink-0">
                            <p class="text-xs text-base-content/70">Sisa Tagihan</p>
                            <p class="font-bold text-base num text-warning">{formatRupiah(b.remaining_due)}</p>
                          </div>
                        </div>

                        {#if b.amount_due > 0 && covered > 0}
                          <div class="flex flex-col gap-1">
                            <div class="flex justify-between text-xs text-base-content/70 num">
                              <span>Tertutup {formatRupiah(covered)} dari {formatRupiah(b.amount_due)}</span>
                              <span>{pct}%</span>
                            </div>
                            <progress
                              class="progress progress-primary w-full h-1.5"
                              value={pct}
                              max="100"
                              aria-label={`Progres pelunasan ${b.display_name} ${pct} persen`}
                            ></progress>
                          </div>
                        {/if}

                        <div class="flex flex-wrap items-center gap-2 pt-0.5">
                          <button
                            type="button"
                            aria-label={`Tandai lunas tagihan ${b.display_name}`}
                            class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                            disabled={quickPayingBillId === b.id}
                            onclick={() => openPaymentModal(b, 'full')}
                          >
                            <Icon name="check" size={14} />
                            <span>{quickPayingBillId === b.id ? 'Memproses…' : 'Lunas'}</span>
                          </button>
                          <button
                            type="button"
                            aria-label={`Catat cicilan tagihan ${b.display_name}`}
                            class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold gap-1.5"
                            onclick={() => openPaymentModal(b, 'partial')}
                          >
                            <Icon name="plus" size={14} />
                            <span>Cicilan</span>
                          </button>
                          <a
                            href={buildBillWaHref(b)}
                            target="_blank"
                            rel="noopener noreferrer"
                            aria-label={`Ingatkan ${b.display_name} lewat WhatsApp`}
                            class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5"
                          >
                            <Icon name="message" size={14} />
                            <span>Ingatkan WA</span>
                          </a>
                          <button
                            type="button"
                            aria-label={`Salin tautan tagihan ${b.display_name}`}
                            class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5 ml-auto"
                            onclick={() => copyBillLink(b)}
                          >
                            <SwapIcon active={copiedBillId === b.id} idleIcon="link" size={13} />
                            <span>{copiedBillId === b.id ? 'Disalin' : 'Tautan'}</span>
                          </button>
                        </div>
                      </div>
                    </SwipeBillRow>
                  {/each}
                </div>
                <PaginationBar
                  totalItems={filteredOpenBills.length}
                  bind:page={openBillsPage}
                  bind:pageSize={openBillsPageSize}
                  itemLabel="tagihan"
                  compact
                />
              {:else if billSearch.trim().length > 0 && filteredPaidBills.length === 0}
                <div class="p-6 text-center text-xs text-base-content/70">
                  Tidak ada peserta yang cocok dengan pencarian "{billSearch.trim()}".
                </div>
              {:else if billFilter === 'unpaid' || (billFilter === 'all' && openBillsCount === 0 && paidBillsCount > 0)}
                <div class="p-6 flex items-center justify-center gap-2 text-xs text-success font-semibold">
                  <Icon name="check-circle" size={16} />
                  <span>Semua tagihan peserta sudah lunas.</span>
                </div>
              {:else if activeBills.length === 0}
                <div class="p-6 text-center text-xs text-base-content/70">
                  Belum ada tagihan aktif pada sesi ini.
                </div>
              {/if}

              <!-- Kelompok Sudah Lunas -->
              {#if filteredPaidBills.length > 0}
                <div class="border-t border-base-300/70 bg-base-200/35">
                  {#if billFilter === 'all' && billSearch.trim().length === 0 && openBillsCount > 0}
                    <button
                      type="button"
                      class="w-full px-4 py-3 min-h-11 flex items-center justify-between text-xs font-semibold text-base-content/80 hover:text-base-content"
                      aria-expanded={shouldExpandPaidBills}
                      aria-controls="sw-paid-bills-list"
                      onclick={() => (showPaidBills = !showPaidBills)}
                    >
                      <span class="inline-flex items-center gap-2">
                        <Icon name="check-circle" size={14} class="text-success" />
                        <span>Sudah Lunas ({filteredPaidBills.length} peserta)</span>
                      </span>
                      <Icon
                        name="chevron-down"
                        size={14}
                        class={shouldExpandPaidBills ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                      />
                    </button>
                  {/if}

                  {#if shouldExpandPaidBills}
                    {@const pagedPaidBills = paginateItems(filteredPaidBills, paidBillsPage, paidBillsPageSize)}
                    <div id="sw-paid-bills-list" transition:drawerReveal>
                      <div class="pt-scroll-list divide-y divide-base-300/60">
                        {#each pagedPaidBills.items as b (b.id)}
                          <div class="px-4 py-3 flex flex-nowrap items-center justify-between gap-3 bg-base-100/70">
                            <div class="min-w-0 flex-1">
                              <div class="flex flex-wrap items-center gap-1.5">
                                <span class="font-semibold text-sm text-base-content">{b.display_name}</span>
                                <span class="badge badge-success badge-soft badge-sm gap-1">
                                  <Icon name="check" size={11} />
                                  Lunas
                                </span>
                              </div>
                              <p class="mt-0.5 text-xs text-base-content/70 num">
                                Bagian {formatRupiah(b.share)}
                                {b.credit_applied > 0 ? ` · Talangan ${formatRupiah(b.credit_applied)}` : ''}
                                {b.fifo_credit_applied > 0 ? ` · Potongan sesi lain ${formatRupiah(b.fifo_credit_applied)}` : ''}
                              </p>
                            </div>
                            <div class="flex items-center gap-2 shrink-0">
                              <span class="text-xs font-semibold text-success num">{formatRupiah(0)}</span>
                              <button
                                type="button"
                                aria-label={`Salin tautan tagihan ${b.display_name}`}
                                class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold gap-1.5"
                                onclick={() => copyBillLink(b)}
                              >
                                <SwapIcon active={copiedBillId === b.id} idleIcon="link" size={13} />
                                <span>{copiedBillId === b.id ? 'Disalin' : 'Tautan'}</span>
                              </button>
                            </div>
                          </div>
                        {/each}
                      </div>
                      <PaginationBar
                        totalItems={filteredPaidBills.length}
                        bind:page={paidBillsPage}
                        bind:pageSize={paidBillsPageSize}
                        itemLabel="lunas"
                        compact
                      />
                    </div>
                  {/if}
                </div>
              {/if}

              <!-- Kelompok Tagihan Dibatalkan (void) - Terpisah & Tanpa Tombol Bayar -->
              {#if voidBills.length > 0}
                <div class="border-t border-base-300/70 bg-base-200/35">
                  <button
                    type="button"
                    class="w-full px-4 py-3 min-h-11 flex items-center justify-between text-xs font-semibold text-base-content/75 hover:text-base-content"
                    aria-expanded={showVoidBills}
                    aria-controls="sw-void-bills-list"
                    onclick={() => (showVoidBills = !showVoidBills)}
                  >
                    <span class="inline-flex items-center gap-2">
                      <Icon name="x" size={14} class="text-error" />
                      <span>Dibatalkan ({voidBills.length} tagihan)</span>
                    </span>
                    <Icon
                      name="chevron-down"
                      size={14}
                      class={showVoidBills ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                    />
                  </button>
                  {#if showVoidBills}
                    <div id="sw-void-bills-list" class="divide-y divide-base-300/60" transition:drawerReveal>
                      {#each voidBills as vb (vb.id)}
                        <div class="px-4 py-3 flex flex-nowrap items-center justify-between gap-3 bg-base-100/60">
                          <div class="min-w-0 flex-1">
                            <div class="flex flex-wrap items-center gap-1.5">
                              <span class="font-medium text-sm text-base-content/70 line-through">{vb.display_name}</span>
                              <span class="badge badge-error badge-soft badge-sm">Dibatalkan</span>
                            </div>
                            <p class="mt-0.5 text-xs text-base-content/70 num">
                              Bagian awal {formatRupiah(vb.share)} · Tidak ditagihkan
                            </p>
                          </div>
                          <span class="text-xs text-base-content/65 shrink-0 num">{formatRupiah(0)}</span>
                        </div>
                      {/each}
                    </div>
                  {/if}
                </div>
              {/if}
            </div>

            <!-- Kolom Kanan: Perlu Diganti / Kredit Penalang (Tanpa Kartu Duplikat Biaya di Jalan) -->
            <div class="pt-inset-group min-w-0 overflow-hidden">
              <div class="p-4 sm:p-5 flex flex-col gap-3">
                <div class="flex flex-nowrap items-center justify-between gap-2">
                  <h2 class="font-display text-base font-bold text-base-content">Perlu Diganti</h2>
                  <div class="flex items-center gap-1.5 shrink-0">
                    <button
                      type="button"
                      class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary gap-1.5"
                      aria-expanded={showTalanganGuide}
                      aria-controls="sw-talangan-guide"
                      onclick={() => (showTalanganGuide = !showTalanganGuide)}
                    >
                      <Icon name="info" size={13} />
                      <span>Cara kerja</span>
                    </button>
                    <span class="badge badge-info badge-soft badge-sm num">
                      {data.credit_members.length} orang
                    </span>
                  </div>
                </div>
                <p class="text-xs text-base-content/70">
                  Anggota yang menalangi biaya atau punya kelebihan saldo. Ganti balik dari <strong>Dana di Bendahara</strong>, lalu catat di sini.
                </p>

                {#if showTalanganGuide}
                  <div
                    id="sw-talangan-guide"
                    class="rounded-xl border border-primary/25 bg-primary/5 p-3.5 text-xs text-base-content/85 flex flex-col gap-2"
                    transition:drawerReveal
                  >
                    <p class="font-semibold text-primary">Cara kerja dana talangan:</p>
                    <p>
                      1. <strong>Talangan sebelum tagihan terbit:</strong> otomatis memotong bagian patungan penalang. Kelebihannya muncul di sini sebagai saldo <strong>Perlu Diganti</strong>.
                    </p>
                    <p>
                      2. <strong>Sudah terbit atau sudah lunas, lalu ada biaya susulan / salah input:</strong> klik <strong>Revisi Tagihan</strong>. Perubahan nominal, penalang, atau peserta dihitung otomatis sebagai selisih di Buku Kas tanpa menghapus pembayaran yang sudah masuk.
                    </p>
                    <p>
                      3. <strong>Saat mengembalikan uang:</strong> transfer atau serahkan tunai dari setoran peserta, lalu klik <strong>Ganti</strong>.
                    </p>
                  </div>
                {/if}
              </div>

              {#if data.credit_members.length === 0}
                <div class="px-4 pb-4 sm:px-5">
                  <p class="flex items-center gap-2 rounded-xl bg-base-200/70 p-3 text-xs text-base-content/75">
                    <Icon name="check-circle" size={15} class="text-success shrink-0" />
                    <span>Tidak ada talangan yang perlu diganti saat ini.</span>
                  </p>
                </div>
              {:else}
                <div class="divide-y divide-base-300/70 border-t border-base-300/70">
                  {#each data.credit_members as cm (cm.member_id)}
                    {@const fronted = memberFrontedInSession(cm.member_id)}
                    {@const share = memberShareInSession(cm.member_id)}
                    {@const memberBill = data.bills.find((b) => b.member_id === cm.member_id && b.status !== 'void')}
                    {@const overpaidAmt = memberBill && memberBill.paid_amount > memberBill.amount_due ? memberBill.paid_amount - memberBill.amount_due : 0}
                    <div class="px-4 py-3.5 flex flex-nowrap items-center justify-between gap-3 sm:px-5">
                      <div class="min-w-0 flex-1">
                        <p class="font-semibold text-sm text-base-content">{cm.display_name}</p>
                        {#if overpaidAmt > 0}
                          <p class="mt-0.5 text-xs text-base-content/70 num">
                            Kelebihan bayar {formatRupiah(overpaidAmt)}{fronted > 0 ? ` · Talangan ${formatRupiah(fronted)}` : ''}
                          </p>
                        {:else if fronted > 0}
                          <p class="mt-0.5 text-xs text-base-content/70 num">
                            Talangan sesi ini {formatRupiah(fronted)}{share !== null ? ` minus Porsi ${formatRupiah(share)}` : ''}
                          </p>
                        {/if}
                        <p class="mt-0.5 text-sm text-info font-bold num">
                          +{formatRupiah(cm.balance)}
                        </p>
                      </div>
                      <button
                        type="button"
                        aria-label={`Catat penggantian untuk ${cm.display_name}`}
                        class="btn btn-outline btn-success min-h-11 shrink-0 rounded-xl px-4 text-xs font-semibold"
                        onclick={() => openReimburseModal(cm)}
                      >
                        Ganti
                      </button>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          </div>

          <!-- Riwayat Revisi Tagihan (bila pernah direvisi) -->
          {#if data.revisions && data.revisions.length > 0}
            <div class="pt-inset-group overflow-hidden">
              <button
                type="button"
                class="flex min-h-14 w-full items-center justify-between gap-2 px-5 py-3.5 text-left"
                aria-expanded={showRevisionHistory}
                aria-controls="sw-revision-history"
                onclick={() => (showRevisionHistory = !showRevisionHistory)}
              >
                <div class="flex flex-wrap items-center gap-2">
                  <Icon name="sliders" size={15} class="text-primary shrink-0" />
                  <span class="font-display text-sm font-bold text-base-content">
                    Riwayat Revisi Tagihan ({data.revisions.length})
                  </span>
                </div>
                <Icon
                  name="chevron-down"
                  size={15}
                  class={showRevisionHistory ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                />
              </button>
              {#if showRevisionHistory}
                <div
                  id="sw-revision-history"
                  class="border-t border-base-300/70 divide-y divide-base-300/70"
                  transition:drawerReveal
                >
                  {#each data.revisions as rev (rev.id)}
                    <div class="px-5 py-3.5 flex flex-col gap-1 text-xs">
                      <div class="flex flex-wrap items-center justify-between gap-2">
                        <span class="font-semibold text-base-content">
                          Revisi #{rev.revision_no} · {rev.reason}
                        </span>
                        <time datetime={rev.created_at} class="text-base-content/70">
                          {formatDateTimeId(rev.created_at)}
                        </time>
                      </div>
                      <p class="text-base-content/75 num">
                        Total biaya: {formatRupiah(rev.prev_total_cost)} → <strong class="text-base-content">{formatRupiah(rev.new_total_cost)}</strong>
                        {#if rev.kas_delta_change !== 0}
                          · Perubahan kas: {rev.kas_delta_change > 0 ? '+' : ''}{formatRupiah(rev.kas_delta_change)}
                        {/if}
                      </p>
                    </div>
                  {/each}
                </div>
              {/if}
            </div>
          {/if}

          <!-- Disclosure Bahaya: Batalkan Tagihan (Lipat & Dinonaktifkan bila ada pembayaran / sesi Selesai) -->
          {#if data.session.status === 'billed'}
            <div class="pt-inset-group overflow-hidden">
              <button
                type="button"
                class="flex min-h-14 w-full items-center justify-between gap-2 px-5 py-3.5 text-left"
                aria-expanded={showCancelDanger}
                aria-controls="sw-cancel-issue-panel"
                onclick={() => (showCancelDanger = !showCancelDanger)}
              >
                <div class="flex flex-wrap items-center gap-2">
                  <Icon name="alert" size={15} class="text-warning shrink-0" />
                  <span class="font-display text-sm font-bold text-base-content">Batalkan Tagihan &amp; Kembali ke Draf</span>
                </div>
                <Icon
                  name="chevron-down"
                  size={15}
                  class={showCancelDanger ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                />
              </button>

              {#if showCancelDanger}
                <form
                  id="sw-cancel-issue-panel"
                  class="border-t border-base-300/70 px-5 py-4 flex flex-col gap-3"
                  onsubmit={requestCancelIssue}
                  novalidate
                  transition:drawerReveal
                >
                  {#if activePaymentsCount > 0}
                    <p class="rounded-xl bg-warning/10 px-3.5 py-2.5 text-xs text-base-content/85">
                      Sesi ini sudah memiliki <strong>{activePaymentsCount} pembayaran aktif</strong>. Untuk mengubah biaya, penalang, atau peserta tanpa menghapus pembayaran, gunakan tombol <strong>Revisi Tagihan</strong>. Pembatalan ke Draf hanya untuk sesi dengan 0 pembayaran aktif.
                    </p>
                  {:else}
                    <p class="text-xs text-base-content/75">
                      Gunakan ini hanya jika ingin membatalkan seluruh tagihan (0 pembayaran masuk) dan mengembalikan sesi ke Draf. Jika hanya perlu mengedit biaya atau peserta, kamu juga bisa memakai <strong>Revisi Tagihan</strong>.
                    </p>
                  {/if}
                  <div class="flex flex-col gap-2 sm:flex-row">
                    <input
                      type="text"
                      name="cancel_reason"
                      aria-label="Alasan pembatalan tagihan"
                      aria-invalid={Boolean(cancelFormErr)}
                      aria-describedby={cancelFormErr ? 'sw-cancel-err' : undefined}
                      class={cancelFormErr ? 'input input-error min-h-11 w-full rounded-xl sm:flex-1' : 'input min-h-11 w-full rounded-xl sm:flex-1'}
                      placeholder="Alasan pembatalan (wajib, mis. revisi harga lapangan)"
                      disabled={activePaymentsCount > 0 || cancelling}
                      bind:value={cancelReason}
                      oninput={() => (cancelFormErr = null)}
                      required
                    />
                    <button
                      type="submit"
                      class="btn btn-warning min-h-11 w-full rounded-xl px-5 text-xs font-semibold sm:w-auto"
                      disabled={activePaymentsCount > 0 || cancelling}
                    >
                      {cancelling ? 'Membatalkan…' : 'Batalkan Tagihan'}
                    </button>
                  </div>
                  {#if cancelFormErr}
                    <div id="sw-cancel-err" role="alert" class="alert alert-error alert-soft text-xs">
                      <Icon name="alert" size={14} class="shrink-0" />
                      <span>{cancelFormErr}</span>
                    </div>
                  {/if}
                </form>
              {/if}
            </div>
          {/if}
        {/if}
      </div>

    <!-- PANEL 2: BIAYA -->
    {:else if tab === 'costs'}
      <div id="sw-panel-costs" role="tabpanel" aria-labelledby="sw-tab-costs" class="flex w-full min-w-0 flex-col gap-4">
        {#if isEditable}
          <div class="pt-inset-group p-5">
            <form class="flex flex-col gap-3.5" onsubmit={addCostItem} novalidate>
              <div class="flex flex-wrap items-center justify-between gap-2">
                <h2 class="font-display text-base font-bold text-base-content">Catat Pos Biaya</h2>
                {#if revisionMode}
                  <span class="badge badge-primary badge-soft badge-sm">Draf Revisi</span>
                {/if}
              </div>
              <div class="flex flex-wrap gap-2" role="group" aria-label="Pilih kategori biaya">
                {#each data.suggested_categories as cat}
                  <button
                    type="button"
                    aria-pressed={costCat === cat}
                    class={costCat === cat ? 'btn btn-primary min-h-11 rounded-xl px-3.5 text-xs font-semibold' : 'btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold'}
                    onclick={() => (costCat = cat)}
                  >
                    {cat}
                  </button>
                {/each}
              </div>

              <!-- Baris Utama: Nama, Nominal, dan Penalang (Selalu Terlihat) -->
              <div class="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <label class="flex flex-col gap-1.5 text-xs">
                  <span class="font-semibold text-base-content/85">Nama Pos Biaya</span>
                  <input
                    type="text"
                    name="cost_label"
                    class="input min-h-11 w-full rounded-xl"
                    placeholder={`Default: ${costCat}`}
                    bind:value={costLabel}
                  />
                </label>
                <label class="flex flex-col gap-1.5 text-xs">
                  <span class="font-semibold text-base-content/85">Nominal (Rp)</span>
                  <input
                    type="text"
                    name="cost_amount"
                    inputmode="numeric"
                    autocomplete="off"
                    aria-invalid={Boolean(costFormErr && (parsedCostUnitPrice === null || parsedCostUnitPrice <= 0))}
                    aria-describedby={costFormErr ? 'sw-cost-err' : undefined}
                    class={costFormErr && (parsedCostUnitPrice === null || parsedCostUnitPrice <= 0)
                      ? 'input input-error num min-h-11 w-full rounded-xl'
                      : 'input num min-h-11 w-full rounded-xl'}
                    placeholder="Mis. 139.500"
                    value={costAmount}
                    oninput={(e) => {
                      costAmount = applyRupiahInput(e.currentTarget);
                      costFormErr = null;
                    }}
                    required
                  />
                </label>
                <label class="flex flex-col gap-1.5 text-xs">
                  <span class="font-semibold text-base-content/85">Ditalangi oleh (Penalang)</span>
                  <select name="cost_payer" class="select min-h-11 w-full rounded-xl" bind:value={costPayer}>
                    {#each displayedParticipants as p}
                      <option value={p.member_id}>{p.display_name}</option>
                    {/each}
                  </select>
                </label>
              </div>

              <!-- Opsi Lanjutan: Jumlah Satuan, Sebagian Peserta, Catatan -->
              <div class="rounded-xl bg-base-200/60 overflow-hidden">
                <button
                  type="button"
                  class="flex min-h-11 w-full items-center justify-between gap-2 px-3.5 py-2.5 text-left text-xs font-semibold text-base-content"
                  aria-expanded={showAdvancedCost}
                  aria-controls="sw-advanced-cost"
                  onclick={() => (showAdvancedCost = !showAdvancedCost)}
                >
                  <span>Opsi lanjutan: jumlah satuan, biaya sebagian peserta, catatan</span>
                  <Icon
                    name="chevron-down"
                    size={14}
                    class={showAdvancedCost ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                  />
                </button>
                {#if showAdvancedCost}
                  <div id="sw-advanced-cost" class="border-t border-base-300/70 p-3.5 flex flex-col gap-3" transition:drawerReveal>
                    <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
                      <label class="flex flex-col gap-1.5 text-xs">
                        <span class="font-semibold text-base-content/85">Jumlah Satuan</span>
                        <input
                          type="number"
                          name="cost_qty"
                          min="1"
                          step="1"
                          class="input num min-h-11 w-full rounded-xl bg-base-100"
                          bind:value={costQty}
                        />
                        {#if costQty > 1 && costPreviewTotal > 0}
                          <span class="text-xs text-primary font-medium num">
                            Total: {costQty} × {formatRupiah(parsedCostUnitPrice ?? 0)} = {formatRupiah(costPreviewTotal)}
                          </span>
                        {/if}
                      </label>
                      <label class="flex flex-col gap-1.5 text-xs">
                        <span class="font-semibold text-base-content/85">Catatan (opsional)</span>
                        <input
                          type="text"
                          name="cost_notes"
                          class="input min-h-11 w-full rounded-xl bg-base-100"
                          placeholder="Mis. DP 50% ke pengelola vila"
                          bind:value={costNotes}
                        />
                      </label>
                    </div>

                    <label class="inline-flex min-h-11 items-center gap-2.5 text-xs font-medium text-base-content cursor-pointer">
                      <input
                        type="checkbox"
                        class="toggle toggle-primary"
                        checked={costScope === 'subset'}
                        onchange={(e) => {
                          costScope = (e.currentTarget as HTMLInputElement).checked ? 'subset' : 'all';
                          costFormErr = null;
                        }}
                      />
                      <span>Hanya dibebankan ke sebagian peserta</span>
                    </label>

                    {#if costScope === 'subset'}
                      <div class="flex flex-wrap gap-2">
                        {#each displayedParticipants.filter((p) => p.is_billed) as p}
                          <label class="inline-flex min-h-11 items-center gap-2 rounded-xl border border-base-300 bg-base-100 px-3 text-xs cursor-pointer">
                            <input
                              type="checkbox"
                              class="checkbox checkbox-primary"
                              disabled={p.custom_amount !== null}
                              checked={costSubsetIds.includes(p.member_id)}
                              onchange={() => toggleSubsetMember(p.member_id)}
                            />
                            <span class={p.custom_amount !== null ? 'line-through opacity-55' : ''}>
                              {p.display_name}{p.custom_amount !== null ? ' (Biaya Kustom)' : ''}
                            </span>
                          </label>
                        {/each}
                      </div>
                    {/if}
                  </div>
                {/if}
              </div>

              {#if costFormErr}
                <div id="sw-cost-err" role="alert" class="alert alert-error alert-soft text-sm">
                  <Icon name="alert" size={16} class="shrink-0" />
                  <span>{costFormErr}</span>
                </div>
              {/if}

              <div class="flex justify-end">
                <button
                  type="submit"
                  class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold sm:w-auto"
                  disabled={savingCost}
                >
                  {savingCost ? 'Menyimpan…' : revisionMode ? 'Tambah ke Draf Revisi' : 'Simpan Pos Biaya'}
                </button>
              </div>
            </form>
          </div>
        {:else if canRevise}
          <div class="pt-inset-group p-4 flex flex-wrap items-center justify-between gap-3 text-xs">
            <div class="flex items-start gap-2.5 max-w-xl">
              <Icon name="info" size={16} class="text-primary mt-0.5 shrink-0" />
              <p class="text-base-content/80">
                Pos biaya sesi ini dikunci karena tagihan sudah diterbitkan. Jika ada biaya susulan, salah nominal, atau salah penalang, gunakan <strong>Revisi Tagihan</strong> agar selisihnya tercatat rapi di Buku Kas tanpa menghapus pembayaran yang sudah masuk.
              </p>
            </div>
            <button
              type="button"
              class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
              onclick={() => enterRevisionMode('costs')}
            >
              <Icon name="sliders" size={14} />
              <span>Revisi Tagihan</span>
            </button>
          </div>
        {:else}
          <div class="pt-inset-group p-4 flex items-start gap-2.5 text-xs text-base-content/75">
            <Icon name="info" size={16} class="text-base-content/60 mt-0.5 shrink-0" />
            <p>Grup ini sudah diarsipkan sehingga pos biaya hanya dapat dilihat.</p>
          </div>
        {/if}

        <!-- Filter Kategori Pos Biaya -->
        {#if displayedCosts.length > 0}
          <div class="flex flex-wrap items-center gap-2" role="group" aria-label="Filter pos biaya menurut kategori">
            <button
              type="button"
              aria-pressed={filterCat === 'ALL'}
              class={filterCat === 'ALL' ? 'btn btn-neutral min-h-11 rounded-xl px-3.5 text-xs font-semibold' : 'btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs font-semibold'}
              onclick={() => (filterCat = 'ALL')}
            >
              Semua ({displayedCosts.length})
            </button>
            {#each Object.keys(displayedCategoryTotals) as cat}
              <button
                type="button"
                aria-pressed={filterCat === cat}
                class={filterCat === cat ? 'btn btn-neutral min-h-11 rounded-xl px-3.5 text-xs font-semibold' : 'btn btn-ghost min-h-11 rounded-xl px-3.5 text-xs font-semibold'}
                onclick={() => (filterCat = cat)}
              >
                {cat}
              </button>
            {/each}
          </div>
        {/if}

        <!-- Daftar Pos Biaya (Apple Inset Group) -->
        {#if filteredCosts.length === 0}
          <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
            Belum ada pos biaya yang dicatat untuk sesi ini.
          </div>
        {:else}
          {@const pagedCosts = paginateItems(filteredCosts, costsPage, costsPageSize)}
          <div class="pt-inset-group overflow-hidden">
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedCosts.items as item (item.id)}
                <div class="flex flex-wrap items-center justify-between gap-x-3 gap-y-1.5 px-4 py-3.5 sm:flex-nowrap sm:items-start sm:px-5">
                  <div class="min-w-0 flex-1">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class="font-semibold text-sm text-base-content">{item.label}</span>
                      <span class="badge badge-ghost badge-sm">{item.category}</span>
                      {#if item.scope === 'subset'}
                        <span class="badge badge-info badge-soft badge-sm">Sebagian ({item.subset_member_ids.length})</span>
                      {/if}
                    </div>
                    <p class="mt-0.5 text-xs text-base-content/70 num">
                      {#if item.quantity > 1}
                        {item.quantity} × {formatRupiah(item.unit_price)} =
                      {/if}
                      <strong class="text-base-content">{formatRupiah(item.total_amount)}</strong>
                      · Penalang: {item.paid_by_name}
                      {item.notes ? ` · ${item.notes}` : ''}
                    </p>
                  </div>
                  {#if isEditable}
                    <div class="flex shrink-0 items-center gap-1">
                      <button
                        type="button"
                        aria-label={`Edit pos biaya ${item.label}`}
                        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary"
                        onclick={() => openEditCostModal(item)}
                      >
                        Edit
                      </button>
                      <button
                        type="button"
                        aria-label={`Hapus pos biaya ${item.label}`}
                        class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-error"
                        onclick={() => requestRemoveCostItem(item)}
                      >
                        Hapus
                      </button>
                    </div>
                  {/if}
                </div>
              {/each}
            </div>
            <PaginationBar
              totalItems={filteredCosts.length}
              bind:page={costsPage}
              bind:pageSize={costsPageSize}
              itemLabel="pos biaya"
            />
          </div>
        {/if}
      </div>

    <!-- PANEL 3: PESERTA -->
    {:else if tab === 'participants'}
      <div id="sw-panel-participants" role="tabpanel" aria-labelledby="sw-tab-participants" class="flex w-full min-w-0 flex-col gap-4">
        {#if isEditable}
          <div class="pt-inset-group p-4 sm:p-5">
            <form class="flex flex-col gap-2 sm:flex-row" onsubmit={addQuickGuest}>
              <input
                type="text"
                name="quick_guest_name"
                autocomplete="name"
                aria-label="Nama tamu baru"
                class="input min-h-11 w-full rounded-xl sm:flex-1"
                placeholder="+ Tambah tamu cepat (cukup nama)"
                bind:value={quickGuestName}
                maxlength="60"
              />
              <button
                type="submit"
                class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold sm:w-auto"
                disabled={addingGuest || !quickGuestName.trim()}
              >
                {addingGuest ? 'Menambahkan…' : 'Tambah Tamu'}
              </button>
            </form>
            <p class="mt-2 text-xs text-base-content/70">
              Porsi mengatur perbandingan patungan (mis. 0,5× setengah porsi), atau isi Biaya Kustom bila nominalnya tetap.
            </p>

            <!-- Atur Tarif Patungan Tetap Seragam (memudahkan iuran flat per pemain) -->
            <div class="mt-3 pt-3 border-t border-base-300/70 flex flex-col gap-2 sm:flex-row sm:items-center">
              <div class="flex flex-1 items-center gap-2">
                <input
                  type="text"
                  name="bulk_flat_fee"
                  inputmode="numeric"
                  autocomplete="off"
                  aria-label="Tarif patungan tetap per orang dalam Rupiah"
                  class="input num min-h-11 w-full rounded-xl text-xs sm:max-w-52"
                  placeholder="Tarif tetap Rp (mis. 50.000)"
                  value={bulkFlatFeeInput}
                  oninput={(e) => {
                    bulkFlatFeeInput = applyRupiahInput(e.currentTarget);
                  }}
                />
                <button
                  type="button"
                  class="btn btn-outline btn-primary min-h-11 rounded-xl px-3.5 text-xs font-semibold shrink-0"
                  disabled={applyingFlatFee || !bulkFlatFeeInput.trim()}
                  onclick={() => applyFlatFeeToAll(false)}
                >
                  {applyingFlatFee ? 'Menerapkan…' : 'Terapkan ke Semua'}
                </button>
              </div>
              {#if hasAnyCustomParticipant}
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-base-content/75 shrink-0"
                  disabled={applyingFlatFee}
                  onclick={() => applyFlatFeeToAll(true)}
                >
                  Reset ke Bagi Rata
                </button>
              {/if}
            </div>
          </div>
        {:else if canRevise}
          <div class="pt-inset-group p-4 flex flex-wrap items-center justify-between gap-3 text-xs">
            <div class="flex items-start gap-2.5 max-w-xl">
              <Icon name="info" size={16} class="text-primary mt-0.5 shrink-0" />
              <p class="text-base-content/80">
                Ada peserta yang belum terdata sebelumnya? Klik <strong>+ Peserta Susulan</strong> untuk langsung menambahkan tagihannya dan menambah saldo Kas Grup, atau gunakan <strong>Revisi Tagihan</strong> untuk ubah daftar lengkap.
              </p>
            </div>
            <div class="flex flex-wrap gap-2">
              <button
                type="button"
                class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={openLateParticipantModal}
              >
                <Icon name="plus" size={14} />
                <span>Peserta Susulan</span>
              </button>
              <button
                type="button"
                class="btn btn-outline min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                onclick={() => enterRevisionMode('participants')}
              >
                <Icon name="sliders" size={14} />
                <span>Revisi Tagihan</span>
              </button>
            </div>
          </div>
        {/if}

        {#if removableAbsentGuests.length > 0}
          <div class="pt-inset-group p-4 flex flex-wrap items-center justify-between gap-3 text-xs">
            <div class="flex items-start gap-2.5 max-w-xl">
              <Icon name="users" size={16} class="text-error mt-0.5 shrink-0" />
              <p class="text-base-content/80">
                Ada <strong>{removableAbsentGuests.length} anggota tamu</strong> yang tidak hadir / tidak ikut patungan dari pengisian RSVP. Bersihkan agar daftar peserta tetap rapi.
              </p>
            </div>
            <button
              type="button"
              class="btn btn-outline btn-error min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5 shrink-0"
              onclick={requestCleanupAbsentGuests}
            >
              <Icon name="trash" size={14} />
              <span>Hapus {removableAbsentGuests.length} Tamu Tidak Hadir</span>
            </button>
          </div>
        {/if}

        {#if displayedParticipants.length === 0}
          <div class="pt-inset-group border-dashed p-6 text-center text-sm text-base-content/75">
            Belum ada peserta di sesi ini. Tambahkan tamu cepat di atas atau tambah anggota di beranda grup.
          </div>
        {:else}
          <div class="pt-inset-group overflow-hidden">
            {#if displayedParticipants.length > 10}
              <div class="border-b border-base-300/70 px-4 py-3 sm:px-5 flex flex-wrap items-center justify-between gap-2">
                <span class="text-xs font-semibold text-base-content/75 num">
                  Total {displayedParticipants.length} peserta ({displayedParticipants.filter((p) => p.is_billed).length} ikut patungan)
                </span>
                <label class="input flex items-center gap-1.5 min-h-11 w-full sm:w-64 rounded-xl bg-base-200/60">
                  <Icon name="search" size={14} class="text-base-content/65 shrink-0" />
                  <input
                    type="search"
                    class="grow min-w-0 bg-transparent text-xs outline-none"
                    placeholder="Cari nama peserta…"
                    aria-label="Cari nama peserta di tab peserta"
                    bind:value={participantSearch}
                    oninput={() => (participantsPage = 1)}
                  />
                </label>
              </div>
            {/if}
            {#if filteredParticipants.length === 0}
              <p class="p-6 text-center text-xs text-base-content/70">
                Tidak ada peserta yang cocok dengan pencarian "{participantSearch.trim()}".
              </p>
            {:else}
              <div class="pt-scroll-list divide-y divide-base-300/70">
                {#each pagedParticipants.items as p (p.member_id)}
                  <div class="flex flex-col gap-3 px-4 py-3.5 sm:flex-row sm:items-center sm:justify-between sm:px-5">
                    <label class="flex min-h-11 min-w-0 flex-1 items-center gap-3 cursor-pointer">
                      <input
                        type="checkbox"
                        class="checkbox checkbox-primary"
                        disabled={!isEditable || updatingMemberId === p.member_id}
                        checked={p.is_billed}
                        onchange={(e) =>
                          updateParticipant(p, { is_billed: (e.currentTarget as HTMLInputElement).checked })}
                        aria-label={`Ikut patungan untuk ${p.display_name}`}
                      />
                      <div class="min-w-0">
                        <div class="flex flex-wrap items-center gap-1.5">
                          <span class="font-semibold text-sm text-base-content">{p.display_name}</span>
                          {#if p.role === 'guest'}
                            <span class="badge badge-neutral badge-soft badge-xs">Tamu</span>
                          {/if}
                          {#if p.rsvp === 'yes'}
                            <span class="badge badge-success badge-soft badge-sm gap-1">
                              <Icon name="check" size={11} />
                              RSVP Ikut
                            </span>
                          {:else if p.rsvp === 'maybe'}
                            <span class="badge badge-warning badge-soft badge-sm gap-1">
                              <Icon name="clock" size={11} />
                              Ragu
                            </span>
                          {:else if p.rsvp === 'no'}
                            <span class="badge badge-error badge-soft badge-sm gap-1">
                              <Icon name="x" size={11} />
                              Tidak
                            </span>
                          {/if}
                        </div>
                        <p class="mt-0.5 text-xs text-base-content/70">
                          Porsi: {formatWeight(p.weight_centi)}
                          {p.custom_amount !== null ? ` · Biaya Kustom: ${formatRupiah(p.custom_amount)}` : ''}
                        </p>
                      </div>
                    </label>

                    {#if (isEditable && p.is_billed) || canDeleteGuestParticipant(p)}
                      <div class="flex flex-wrap items-center gap-2 shrink-0">
                        {#if isEditable && p.is_billed}
                          <select
                            aria-label={`Porsi patungan untuk ${p.display_name}`}
                            class="select min-h-11 rounded-xl text-xs"
                            value={p.weight_centi}
                            disabled={p.custom_amount !== null || updatingMemberId === p.member_id}
                            onchange={(e) =>
                              updateParticipant(p, {
                                weight_centi: Number((e.currentTarget as HTMLSelectElement).value),
                              })}
                          >
                            <option value={50}>0,5×</option>
                            <option value={100}>1×</option>
                            <option value={120}>1,2×</option>
                            <option value={200}>2×</option>
                          </select>
                          <input
                            type="text"
                            inputmode="numeric"
                            autocomplete="off"
                            aria-label={`Biaya kustom dalam Rupiah untuk ${p.display_name}`}
                            class="input num min-h-11 w-32 rounded-xl text-xs"
                            placeholder="Kustom Rp"
                            disabled={updatingMemberId === p.member_id}
                            value={p.custom_amount !== null ? formatRupiahInput(p.custom_amount) : ''}
                            oninput={(e) => {
                              applyRupiahInput(e.currentTarget);
                            }}
                            onchange={(e) => {
                              const raw = (e.currentTarget as HTMLInputElement).value.trim();
                              if (raw === '') {
                                void updateParticipant(p, { custom_amount: null });
                              } else {
                                const parsed = parseRupiahInput(raw);
                                if (parsed !== null && parsed >= 0) {
                                  void updateParticipant(p, { custom_amount: parsed });
                                }
                              }
                            }}
                          />
                        {/if}
                        {#if canDeleteGuestParticipant(p)}
                          <button
                            type="button"
                            aria-label={`Hapus tamu ${p.display_name}`}
                            class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-error gap-1.5"
                            onclick={() => requestDeleteGuestParticipant(p)}
                          >
                            <Icon name="trash" size={14} />
                            <span>Hapus</span>
                          </button>
                        {/if}
                      </div>
                    {/if}
                  </div>
                {/each}
              </div>
              <PaginationBar
                totalItems={filteredParticipants.length}
                bind:page={participantsPage}
                bind:pageSize={participantsPageSize}
                itemLabel="peserta"
              />
            {/if}
          </div>
        {/if}
      </div>

    <!-- PANEL 4: PEMASUKAN -->
    {:else if tab === 'payments'}
      <div id="sw-panel-payments" role="tabpanel" aria-labelledby="sw-tab-payments" class="flex w-full min-w-0 flex-col gap-4">
        <div class="pt-inset-group overflow-hidden divide-y divide-base-300/70">
          <div class="flex flex-wrap items-center justify-between gap-2 px-5 py-4">
            <h2 class="font-display text-base font-bold text-base-content">Riwayat Pemasukan &amp; Cicilan</h2>
            <span class="badge badge-neutral badge-soft badge-sm num">
              Total aktif: {formatRupiah(activePaymentsTotal)}
            </span>
          </div>

          {#if data.payments.length === 0}
            <p class="p-5 text-sm text-base-content/70">
              Belum ada pembayaran yang dicatat untuk sesi ini.
            </p>
          {:else}
            <div class="pt-scroll-list divide-y divide-base-300/70">
              {#each pagedPayments.items as p (p.id)}
                <div class="flex flex-wrap items-center justify-between gap-3 px-4 py-3.5 sm:px-5">
                  <div class="min-w-0">
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class={p.reversed_by_txn_id ? 'font-semibold text-sm line-through opacity-60 num' : 'font-semibold text-sm text-base-content num'}>
                        {p.display_name} · {formatRupiah(p.amount)}
                      </span>
                      <span class="badge badge-ghost badge-sm">
                        {PAYMENT_METHOD_LABELS[p.method] ?? p.method}
                      </span>
                      {#if p.reversed_by_txn_id}
                        <span class="badge badge-error badge-soft badge-sm gap-1">
                          <Icon name="x" size={11} />
                          Dibatalkan
                        </span>
                      {:else}
                        <span class="badge badge-success badge-soft badge-sm gap-1">
                          <Icon name="check" size={11} />
                          Tercatat
                        </span>
                      {/if}
                    </div>
                    <p class="mt-0.5 text-xs text-base-content/70">
                      <time datetime={p.paid_at}>{formatDateTimeId(p.paid_at)}</time>{p.notes ? ` · ${p.notes}` : ''}
                    </p>
                  </div>
                  {#if !p.reversed_by_txn_id}
                    <button
                      type="button"
                      aria-label={`Koreksi pembayaran ${p.display_name}`}
                      class="btn btn-ghost min-h-11 shrink-0 rounded-xl px-3.5 text-xs font-semibold text-error"
                      onclick={() => {
                        reversePaymentTarget = p;
                        reverseReason = '';
                        reverseModalErr = null;
                      }}
                    >
                      Koreksi
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
            <PaginationBar
              totalItems={data.payments.length}
              bind:page={paymentsPage}
              bind:pageSize={paymentsPageSize}
              itemLabel="pembayaran"
            />
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <!-- Fluid Sheet: Tambah Peserta Susulan (1-Klik pada sesi billed/settled) -->
  <Modal
    open={showLateParticipantModal}
    label="Tambah peserta susulan"
    boxClass="max-w-lg"
    onClose={() => {
      if (!lateSaving) showLateParticipantModal = false;
    }}
  >
    <h2 class="font-display text-lg font-bold text-base-content">Tambah Peserta Susulan</h2>
    <p class="mt-1 text-xs text-base-content/75">
      Tambahkan peserta yang belum terdata saat tagihan diterbitkan. Tagihannya langsung masuk daftar dan nominal tarif tetapnya otomatis menambah <strong>Kas Grup</strong>.
    </p>
    <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitLateParticipant} novalidate>
      {#if uncheckedParticipants.length > 0}
        <div class="pt-segmented" role="group" aria-label="Pilih sumber peserta susulan">
          <button
            type="button"
            class="pt-seg-btn text-xs"
            aria-pressed={latePartMode === 'existing'}
            onclick={() => {
              latePartMode = 'existing';
              lateErr = null;
            }}
          >
            Anggota Grup ({uncheckedParticipants.length})
          </button>
          <button
            type="button"
            class="pt-seg-btn text-xs"
            aria-pressed={latePartMode === 'guest'}
            onclick={() => {
              latePartMode = 'guest';
              lateErr = null;
            }}
          >
            Tamu Baru
          </button>
        </div>
      {/if}

      {#if latePartMode === 'existing' && uncheckedParticipants.length > 0}
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Pilih Anggota yang Belum Ikut</span>
          <select
            name="late_member_id"
            class="select min-h-11 w-full rounded-xl"
            bind:value={lateExistingMemberId}
            onchange={() => (lateErr = null)}
          >
            {#each uncheckedParticipants as p (p.member_id)}
              <option value={p.member_id}>{p.display_name}</option>
            {/each}
          </select>
        </label>
      {:else}
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Nama Peserta / Tamu Susulan</span>
          <input
            type="text"
            name="late_guest_name"
            data-autofocus
            autocomplete="name"
            class="input min-h-11 w-full rounded-xl"
            placeholder="Mis. Riko (pemain tambahan)"
            bind:value={lateGuestName}
            oninput={() => (lateErr = null)}
            maxlength="60"
            required
          />
        </label>
      {/if}

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Tarif / Biaya Kustom Rp (opsional)</span>
        <input
          type="text"
          name="late_custom_amount"
          inputmode="numeric"
          autocomplete="off"
          class="input num min-h-11 w-full rounded-xl"
          placeholder="Mis. 50.000 (kosongkan jika ikut bagi rata)"
          value={lateCustomAmount}
          oninput={(e) => {
            lateCustomAmount = applyRupiahInput(e.currentTarget);
            lateErr = null;
          }}
        />
        <span class="text-base-content/70">
          Jika diisi nominal tetap (mis. Rp 50.000), tagihan peserta lain tidak berubah dan nominal ini langsung menambah saldo <strong>Kas Grup</strong>.
        </span>
      </label>

      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Catatan Revisi (opsional)</span>
        <input
          type="text"
          name="late_reason"
          class="input min-h-11 w-full rounded-xl"
          placeholder="Default: Tambah peserta susulan"
          bind:value={lateReason}
          maxlength="200"
        />
      </label>

      {#if lateErr}
        <div role="alert" class="alert alert-error alert-soft text-xs">
          <Icon name="alert" size={15} class="shrink-0" />
          <span>{lateErr}</span>
        </div>
      {/if}

      <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={lateSaving}
          onclick={() => (showLateParticipantModal = false)}
        >
          Batal
        </button>
        <button
          type="submit"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
          disabled={lateSaving}
        >
          <Icon name="plus" size={14} />
          <span>{lateSaving ? 'Menambahkan…' : 'Tambahkan Peserta'}</span>
        </button>
      </div>
    </form>
  </Modal>

  <!-- Fluid Sheet: Edit Info & Jadwal Sesi (PATCH /api/sessions/:sid) -->
  <Modal
    open={showEditSessionModal}
    label="Edit info dan jadwal sesi"
    boxClass="max-w-lg"
    onClose={() => {
      if (!editSessSaving) showEditSessionModal = false;
    }}
  >
    <h2 class="font-display text-lg font-bold text-base-content">Edit Info &amp; Jadwal Sesi</h2>
    <p class="mt-1 text-xs text-base-content/75">
      Perubahan judul, tanggal, dan jam otomatis diperbarui pada halaman RSVP dan tagihan publik.
    </p>
    <form class="mt-4 flex flex-col gap-3.5" onsubmit={saveSessionInfo} novalidate>
      <label class="flex flex-col gap-1.5 text-xs">
        <span class="font-semibold text-base-content/85">Judul Sesi / Acara</span>
        <input
          type="text"
          name="edit_sess_title"
          data-autofocus
          class="input min-h-11 w-full rounded-xl"
          bind:value={editSessTitle}
          oninput={() => (editSessErr = null)}
          maxlength="80"
          required
        />
      </label>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Tanggal Mulai</span>
          <input
            type="date"
            name="edit_sess_start_date"
            class="input min-h-11 w-full rounded-xl"
            bind:value={editSessStartDate}
            onchange={() => {
              if (editSessEndDate && editSessStartDate && editSessEndDate < editSessStartDate) {
                editSessEndDate = editSessStartDate;
              }
              editSessErr = null;
            }}
            required
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Jam Mulai</span>
          <input
            type="time"
            name="edit_sess_start_time"
            class="input num min-h-11 w-full rounded-xl"
            bind:value={editSessStartTime}
            onchange={() => (editSessErr = null)}
            required
          />
        </label>
      </div>

      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Tanggal Selesai (opsional)</span>
          <input
            type="date"
            name="edit_sess_end_date"
            min={editSessStartDate}
            class="input min-h-11 w-full rounded-xl"
            bind:value={editSessEndDate}
            onchange={() => (editSessErr = null)}
          />
        </label>
        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Jam Selesai (opsional)</span>
          <input
            type="time"
            name="edit_sess_end_time"
            class="input num min-h-11 w-full rounded-xl"
            bind:value={editSessEndTime}
            onchange={() => (editSessErr = null)}
          />
        </label>
      </div>
      {#if editSessEndDate || editSessEndTime}
        <div class="-mt-1 flex justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-medium text-base-content/75"
            onclick={() => {
              editSessEndDate = '';
              editSessEndTime = '';
              editSessErr = null;
            }}
          >
            Hapus waktu selesai
          </button>
        </div>
      {/if}

      {#if editSessErr}
        <div role="alert" class="alert alert-error alert-soft text-xs">
          <Icon name="alert" size={15} class="shrink-0" />
          <span>{editSessErr}</span>
        </div>
      {/if}

      <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={editSessSaving}
          onclick={() => (showEditSessionModal = false)}
        >
          Batal
        </button>
        <button
          type="submit"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
          disabled={editSessSaving}
        >
          {editSessSaving ? 'Menyimpan…' : 'Simpan Jadwal'}
        </button>
      </div>
    </form>
  </Modal>

  <!-- Fluid Sheet: Edit Pos Biaya (draft only) -->
  <Modal
    open={Boolean(editCostItem)}
    label="Edit pos biaya"
    boxClass="max-w-lg"
    onClose={() => {
      if (!editCostSaving) editCostItem = null;
    }}
  >
    {#if editCostItem && data}
      <h2 class="font-display text-lg font-bold text-base-content">Edit Pos Biaya</h2>
      <p class="mt-1 text-xs text-base-content/75">
        {revisionMode
          ? 'Perubahan disimpan ke draf revisi dan baru dicatat ke Buku Kas setelah kamu klik Tinjau & Terapkan Revisi.'
          : 'Perubahan langsung memperbarui pratinjau pembagian patungan sesi ini.'}
      </p>

      <form class="mt-4 flex flex-col gap-3.5" onsubmit={saveEditedCostItem} novalidate>
        <div class="flex flex-col gap-1.5">
          <span class="text-xs font-semibold text-base-content/85">Kategori</span>
          <div class="flex flex-wrap gap-2" role="group" aria-label="Ubah kategori biaya">
            {#each editCostCategories as cat}
              <button
                type="button"
                aria-pressed={editCostCat === cat}
                class={editCostCat === cat
                  ? 'btn btn-primary min-h-11 rounded-xl px-3.5 text-xs font-semibold'
                  : 'btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold'}
                onclick={() => (editCostCat = cat)}
              >
                {cat}
              </button>
            {/each}
          </div>
        </div>

        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Nama Pos Biaya</span>
          <input
            type="text"
            name="edit_cost_label"
            data-autofocus
            class="input min-h-11 w-full rounded-xl"
            placeholder={`Default: ${editCostCat}`}
            bind:value={editCostLabel}
            maxlength="80"
          />
        </label>

        <div class="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-semibold text-base-content/85">Nominal (Rp)</span>
            <input
              type="text"
              name="edit_cost_amount"
              inputmode="numeric"
              autocomplete="off"
              aria-invalid={Boolean(editCostErr && (parsedEditCostUnitPrice === null || parsedEditCostUnitPrice <= 0))}
              aria-describedby={editCostErr ? 'sw-edit-cost-err' : undefined}
              class={editCostErr && (parsedEditCostUnitPrice === null || parsedEditCostUnitPrice <= 0)
                ? 'input input-error num min-h-11 w-full rounded-xl'
                : 'input num min-h-11 w-full rounded-xl'}
              placeholder="Mis. 139.500"
              value={editCostAmount}
              oninput={(e) => {
                editCostAmount = applyRupiahInput(e.currentTarget);
                editCostErr = null;
              }}
              required
            />
          </label>

          <label class="flex flex-col gap-1.5 text-xs">
            <span class="font-semibold text-base-content/85">Jumlah Satuan</span>
            <input
              type="number"
              name="edit_cost_qty"
              min="1"
              step="1"
              class="input num min-h-11 w-full rounded-xl"
              bind:value={editCostQty}
            />
          </label>
        </div>

        {#if editCostQty > 1 && editCostPreviewTotal > 0}
          <p class="-mt-1 text-xs font-medium text-primary num">
            Total: {editCostQty} × {formatRupiah(parsedEditCostUnitPrice ?? 0)} = {formatRupiah(editCostPreviewTotal)}
          </p>
        {/if}

        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Ditalangi oleh (Penalang)</span>
          <select name="edit_cost_payer" class="select min-h-11 w-full rounded-xl" bind:value={editCostPayer}>
            {#if !displayedParticipants.some((p) => p.member_id === editCostItem?.paid_by_member_id)}
              <option value={editCostItem.paid_by_member_id}>{editCostItem.paid_by_name}</option>
            {/if}
            {#each displayedParticipants as p}
              <option value={p.member_id}>{p.display_name}</option>
            {/each}
          </select>
        </label>

        <label class="flex flex-col gap-1.5 text-xs">
          <span class="font-semibold text-base-content/85">Catatan (opsional)</span>
          <input
            type="text"
            name="edit_cost_notes"
            class="input min-h-11 w-full rounded-xl"
            placeholder="Mis. DP 50% ke pengelola vila"
            bind:value={editCostNotes}
            maxlength="200"
          />
        </label>

        <div class="rounded-xl bg-base-200/60 p-3 flex flex-col gap-2.5">
          <label class="inline-flex min-h-11 items-center gap-2.5 text-xs font-medium text-base-content cursor-pointer">
            <input
              type="checkbox"
              class="toggle toggle-primary"
              checked={editCostScope === 'subset'}
              onchange={(e) => {
                editCostScope = (e.currentTarget as HTMLInputElement).checked ? 'subset' : 'all';
                editCostErr = null;
              }}
            />
            <span>Hanya dibebankan ke sebagian peserta</span>
          </label>

          {#if editCostScope === 'subset'}
            <div class="flex flex-wrap gap-2">
              {#each displayedParticipants.filter((p) => p.is_billed) as p}
                <label class="inline-flex min-h-11 items-center gap-2 rounded-xl border border-base-300 bg-base-100 px-3 text-xs cursor-pointer">
                  <input
                    type="checkbox"
                    class="checkbox checkbox-primary"
                    disabled={p.custom_amount !== null}
                    checked={editCostSubsetIds.includes(p.member_id)}
                    onchange={() => toggleEditSubsetMember(p.member_id)}
                  />
                  <span class={p.custom_amount !== null ? 'line-through opacity-55' : ''}>
                    {p.display_name}{p.custom_amount !== null ? ' (Biaya Kustom)' : ''}
                  </span>
                </label>
              {/each}
            </div>
          {/if}
        </div>

        {#if editCostErr}
          <div id="sw-edit-cost-err" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{editCostErr}</span>
          </div>
        {/if}

        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={editCostSaving}
            onclick={() => (editCostItem = null)}
          >
            Batal
          </button>
          <button
            type="submit"
            class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={editCostSaving}
          >
            {editCostSaving ? 'Menyimpan…' : 'Simpan Perubahan'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Catat Pembayaran / Lunas / Cicilan (PP-PAY-01) -->
  <Modal open={Boolean(payModalBill)} label="Catat pembayaran" onClose={() => (payModalBill = null)}>
    {#if payModalBill}
      <h2 class="font-display text-lg font-bold text-base-content">
        {payModalMode === 'full'
          ? 'Tandai Lunas'
          : payOverpaymentExcess > 0
            ? 'Catat Bayar Lebih'
            : 'Catat Pembayaran'}: {payModalBill.display_name}
      </h2>
      <p class="mt-1 text-xs text-base-content/75">
        Sisa tagihan saat ini: <strong class="num text-base-content">{formatRupiah(payModalBill.remaining_due)}</strong>
        {#if payModalBill.credit_applied > 0}
          <span class="num"> (Bagian {formatRupiah(payModalBill.share)} dipotong talangan {formatRupiah(payModalBill.credit_applied)})</span>
        {/if}
      </p>

      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitInstallment} novalidate>
        {#if payModalMode === 'full'}
          <div class="rounded-xl border border-success/30 bg-success/10 px-4 py-3 flex flex-wrap items-center justify-between gap-2">
            <div>
              <p class="text-xs text-base-content/75">Nominal Pelunasan Penuh</p>
              <p class="text-lg font-bold text-success num">
                {formatRupiah(payModalBill.remaining_due)}
              </p>
            </div>
            <button
              type="button"
              class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary"
              onclick={() => {
                payModalMode = 'partial';
                payAmount = formatRupiahInput(payModalBill?.remaining_due);
                payAllowOverpayment = false;
                payModalErr = null;
              }}
            >
              Ubah nominal
            </button>
          </div>
          {#if payModalBill.credit_applied > 0 && payModalBill.paid_amount === 0 && payModalBill.share > payModalBill.remaining_due}
            {@const preOffsetExcess = payModalBill.share - payModalBill.remaining_due}
            <button
              type="button"
              class="rounded-xl border border-info/35 bg-info/10 px-3.5 py-2.5 text-left text-xs text-base-content hover:bg-info/15 transition-colors flex items-start gap-2"
              onclick={() => {
                if (!payModalBill) return;
                payModalMode = 'partial';
                payAmount = formatRupiahInput(payModalBill.share);
                payAllowOverpayment = true;
                payModalErr = null;
              }}
            >
              <Icon name="wallet" size={15} class="text-info mt-0.5 shrink-0" />
              <span class="leading-relaxed">
                <strong>Sudah terlanjur bayar penuh {formatRupiah(payModalBill.share)}</strong> sebelum dipotong talangan? Ketuk untuk catat {formatRupiah(payModalBill.share)} dan masukkan <strong class="text-info">+{formatRupiah(preOffsetExcess)}</strong> ke <strong>Perlu Diganti</strong>.
              </span>
            </button>
          {/if}
        {:else}
          <div class="flex flex-col gap-1.5 text-sm">
            <div class="flex items-center justify-between gap-2">
              <label for="sw-pay-amount" class="font-medium">Nominal Dibayar (Rp)</label>
              <button
                type="button"
                class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-success"
                onclick={() => {
                  payModalMode = 'full';
                  payAmount = formatRupiahInput(payModalBill?.remaining_due);
                  payAllowOverpayment = false;
                  payModalErr = null;
                }}
              >
                Lunasi pas ({formatRupiah(payModalBill.remaining_due)})
              </button>
            </div>
            <input
              id="sw-pay-amount"
              type="text"
              name="pay_amount"
              data-autofocus
              inputmode="numeric"
              autocomplete="off"
              aria-invalid={Boolean(payModalErr)}
              aria-describedby={payModalErr ? 'sw-pay-err' : undefined}
              class={payModalErr ? 'input input-error num min-h-11 w-full rounded-xl' : 'input num min-h-11 w-full rounded-xl'}
              placeholder="Mis. 500.000"
              value={payAmount}
              oninput={(e) => {
                payAmount = applyRupiahInput(e.currentTarget);
                payModalErr = null;
                const nextParsed = parseRupiahInput(payAmount);
                if (!payModalBill || nextParsed === null || nextParsed <= payModalBill.remaining_due) {
                  payAllowOverpayment = false;
                }
              }}
              required
            />
          </div>

          {#if payOverpaymentExcess > 0}
            <div class="rounded-xl border border-info/35 bg-info/10 p-3.5 text-xs text-base-content flex flex-col gap-2">
              <label class="flex items-start gap-2.5 cursor-pointer">
                <input
                  type="checkbox"
                  class="checkbox checkbox-primary mt-0.5"
                  bind:checked={payAllowOverpayment}
                  onchange={() => (payModalErr = null)}
                />
                <span class="leading-relaxed">
                  <strong>Terima kelebihan bayar {formatRupiah(payOverpaymentExcess)} masuk ke Perlu Diganti</strong>
                  <span class="block mt-0.5 text-base-content/75">
                    Tagihan langsung Lunas, Dana di Bendahara bertambah <strong class="num">{formatRupiah(parsedPayAmount ?? 0)}</strong>, dan kelebihan <strong class="num text-info">+{formatRupiah(payOverpaymentExcess)}</strong> otomatis masuk daftar <strong>Perlu Diganti</strong> untuk {payModalBill.display_name}.
                  </span>
                </span>
              </label>
            </div>
          {/if}
        {/if}

        <div class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Metode Pembayaran</span>
          <div class="grid grid-cols-2 gap-2" role="group" aria-label="Pilih metode pembayaran">
            {#each (['bank_transfer', 'ewallet_qris', 'cash', 'other'] as PaymentMethod[]) as m}
              <button
                type="button"
                aria-pressed={payMethod === m}
                class={payMethod === m
                  ? 'btn btn-primary min-h-11 rounded-xl justify-start gap-2 text-xs font-semibold'
                  : 'btn btn-outline border-base-300 min-h-11 rounded-xl justify-start gap-2 text-xs font-normal'}
                onclick={() => (payMethod = m)}
              >
                <Icon name={payMethod === m ? 'check-circle' : 'wallet'} size={15} />
                <span>{PAYMENT_METHOD_LABELS[m]}</span>
              </button>
            {/each}
          </div>
        </div>

        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Catatan (opsional)</span>
          <input
            type="text"
            name="pay_notes"
            class="input min-h-11 w-full rounded-xl"
            placeholder={payModalMode === 'full'
              ? 'Mis. Transfer BCA / Bayar tunai di lokasi'
              : 'Mis. DP tahap 1 via BCA'}
            bind:value={payNotes}
            maxlength="200"
          />
        </label>

        {#if payModalErr}
          <div id="sw-pay-err" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{payModalErr}</span>
          </div>
        {/if}

        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={paySaving}
            onclick={() => (payModalBill = null)}
          >
            Batal
          </button>
          <button
            type="submit"
            class={payModalMode === 'full'
              ? 'btn btn-success min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'
              : 'btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'}
            disabled={paySaving}
          >
            {#if paySaving}
              Menyimpan…
            {:else if payModalMode === 'full'}
              Konfirmasi Lunas ({formatRupiah(payModalBill.remaining_due)})
            {:else if payOverpaymentExcess > 0}
              Simpan &amp; Catat Kelebihan (+{formatRupiah(payOverpaymentExcess)})
            {:else}
              Simpan Cicilan
            {/if}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Konfirmasi Terbitkan Tagihan dengan Ringkasan Penalang & Peringatan (IMP-REV-05) -->
  <Modal
    open={showIssueConfirmModal}
    label="Konfirmasi terbitkan tagihan"
    boxClass="max-w-lg"
    onClose={() => {
      if (!issuing) showIssueConfirmModal = false;
    }}
  >
    {#if data?.preview?.result}
      {@const res = data.preview.result}
      {@const billedCount = res.participants.filter((p) => p.is_billed).length}
      <h2 class="font-display text-lg font-bold text-base-content">Terbitkan tagihan sekarang?</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Total biaya <strong class="num text-base-content">{formatRupiah(res.total_cost)}</strong> akan ditagihkan ke <strong>{billedCount} peserta</strong> dan dicatat ke Buku Kas grup.
      </p>

      <div class="mt-3 flex flex-wrap gap-2 text-xs">
        <span class="badge badge-neutral badge-soft badge-sm num">Total ditagih: {formatRupiah(res.total_billed_shares)}</span>
        {#if res.kas_delta > 0}
          <span class="badge badge-success badge-soft badge-sm num">Kelebihan masuk kas: +{formatRupiah(res.kas_delta)}</span>
        {:else if res.kas_delta < 0}
          <span class="badge badge-warning badge-soft badge-sm num">Kekurangan (ditutup kas): -{formatRupiah(Math.abs(res.kas_delta))}</span>
        {:else}
          <span class="badge badge-ghost badge-sm num">Pas (Rp 0 ke kas)</span>
        {/if}
      </div>

      {#if res.kas_delta < 0}
        <div class="mt-3 rounded-xl border border-warning/35 bg-warning/10 p-3 text-xs text-base-content/85">
          Sesi ini memiliki kekurangan sebesar <strong class="num">{formatRupiah(Math.abs(res.kas_delta))}</strong> yang akan diambil dari <strong>Kas Grup</strong> agar tetap transparan ke seluruh peserta.
        </div>
      {/if}

      {#if issuePayerSummaries.length > 0}
        <div class="mt-4 rounded-xl border border-info/30 bg-info/10 p-3.5 flex flex-col gap-2">
          <p class="text-xs font-semibold text-base-content">Ringkasan Penalang (Otomatis Potong Bagian)</p>
          <div class="divide-y divide-base-300/60 text-xs">
            {#each issuePayerSummaries as ps (ps.member_id)}
              <div class="py-1.5 flex flex-wrap items-center justify-between gap-2">
                <div class="min-w-0">
                  <span class="font-semibold text-base-content">{ps.display_name}</span>
                  <span class="text-base-content/70 num"> · Nombok {formatRupiah(ps.talangan)}</span>
                </div>
                <div class="flex flex-wrap items-center gap-1.5 num">
                  {#if ps.is_billed}
                    {#if ps.amount_due === 0}
                      <span class="badge badge-success badge-soft badge-xs">Otomatis Lunas</span>
                    {:else}
                      <span class="badge badge-warning badge-soft badge-xs">Sisa {formatRupiah(ps.amount_due)}</span>
                    {/if}
                  {:else}
                    <span class="badge badge-ghost badge-xs">Tidak ikut ditagih</span>
                  {/if}
                  {#if ps.projected_balance > 0}
                    <span class="font-semibold text-info">Perlu Diganti +{formatRupiah(ps.projected_balance)}</span>
                  {/if}
                </div>
              </div>
            {/each}
          </div>
        </div>
      {/if}

      {#if issueContextWarnings.length > 0}
        <div class="mt-3 rounded-xl border border-warning/35 bg-warning/10 p-3.5 flex flex-col gap-1.5 text-xs text-base-content/85">
          <p class="font-semibold text-base-content flex items-center gap-1.5">
            <Icon name="info" size={14} class="text-warning shrink-0" />
            <span>Catatan sebelum terbit (tetap bisa dilanjutkan)</span>
          </p>
          <ul class="list-disc pl-4 space-y-1">
            {#each issueContextWarnings as warn}
              <li>{warn}</li>
            {/each}
          </ul>
        </div>
      {/if}

      {#if issueModalErr}
        <div role="alert" class="mt-3 alert alert-error alert-soft text-xs">
          <Icon name="alert" size={15} class="shrink-0" />
          <span>{issueModalErr}</span>
        </div>
      {/if}

      <div class="mt-4 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          disabled={issuing}
          onclick={() => (showIssueConfirmModal = false)}
        >
          Kembali Cek
        </button>
        <button
          type="button"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold gap-1.5 sm:w-auto"
          disabled={issuing}
          onclick={executeIssueSession}
        >
          <Icon name="send" size={14} />
          <span>{issuing ? 'Menerbitkan…' : 'Ya, Terbitkan Tagihan'}</span>
        </button>
      </div>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Pratinjau & Terapkan Revisi Tagihan (IMP-REV-06) -->
  <Modal
    open={showRevPreviewModal}
    label="Pratinjau revisi tagihan"
    boxClass="max-w-2xl"
    onClose={() => {
      if (!revApplying) showRevPreviewModal = false;
    }}
  >
    {#if revPreview}
      <h2 class="font-display text-lg font-bold text-base-content">Pratinjau Revisi Tagihan</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Periksa perbandingan sebelum dan sesudah. Selisih nominal dicatat sebagai jurnal tambahan di Buku Kas tanpa menghapus pembayaran yang sudah masuk.
      </p>

      {#if !revPreview.valid || !revPreview.summary}
        <div role="alert" class="mt-4 alert alert-error alert-soft text-sm">
          <Icon name="alert" size={16} class="shrink-0" />
          <div>
            <p class="font-semibold">Revisi belum bisa diterapkan</p>
            <p class="mt-0.5 text-xs">{revPreview.validation_error ?? 'Data revisi tidak valid.'}</p>
          </div>
        </div>
        <div class="mt-4 flex justify-end">
          <button
            type="button"
            class="btn btn-primary min-h-11 rounded-xl px-5 text-xs font-semibold"
            onclick={() => (showRevPreviewModal = false)}
          >
            Kembali Edit
          </button>
        </div>
      {:else}
        {@const sum = revPreview.summary}
        <form class="mt-4 flex flex-col gap-4" onsubmit={applySessionRevision} novalidate>
          <!-- Ringkasan Sebelum vs Sesudah -->
          <div class="grid grid-cols-1 gap-2.5 sm:grid-cols-3 text-xs">
            <div class="rounded-xl bg-base-200/70 p-3">
              <p class="text-base-content/70">Total Biaya</p>
              <p class="mt-0.5 num font-bold text-base-content">
                {formatRupiah(sum.prev_total_cost)} → {formatRupiah(sum.new_total_cost)}
              </p>
            </div>
            <div class="rounded-xl bg-base-200/70 p-3">
              <p class="text-base-content/70">Perubahan Kas Grup</p>
              <p class="mt-0.5 num font-bold {sum.delta_kas < 0 ? 'text-warning' : 'text-success'}">
                {sum.delta_kas > 0 ? '+' : ''}{formatRupiah(sum.delta_kas)}
              </p>
            </div>
            <div class="rounded-xl bg-base-200/70 p-3">
              <p class="text-base-content/70">Status Sesi Setelah Revisi</p>
              <p class="mt-0.5 font-bold text-base-content">
                {sum.next_session_status === 'settled' ? 'Selesai (Semua Lunas)' : 'Ditagih (Ada Sisa Tagihan)'}
              </p>
            </div>
          </div>

          {#if !sum.has_ledger_changes}
            <div class="rounded-xl border border-info/30 bg-info/10 px-3.5 py-2.5 text-xs text-base-content/85 flex items-start gap-2">
              <Icon name="info" size={15} class="text-info mt-0.5 shrink-0" />
              <span>Revisi ini tidak mengubah nominal saldo Buku Kas (Rp 0), tetapi rincian biaya dan riwayat revisi tetap dicatat transparan.</span>
            </div>
          {/if}

          <!-- Peringatan Non-Blocking: Over-reimbursed, Kredit Terpakai, & Dampak FIFO -->
          {#if revPreview.warnings.over_reimbursed.length > 0}
            <div class="rounded-xl border border-warning/40 bg-warning/10 p-3 text-xs text-base-content flex flex-col gap-1">
              <p class="font-semibold text-warning flex items-center gap-1.5">
                <Icon name="alert" size={14} class="shrink-0" />
                <span>Perhatian: Penalang sudah telanjur diganti melebihi talangan baru</span>
              </p>
              {#each revPreview.warnings.over_reimbursed as ow (ow.member_id)}
                <p class="text-base-content/80 num">
                  • <strong>{ow.display_name}</strong> sudah menerima penggantian {formatRupiah(ow.total_reimbursed)}. Saldo akhirnya menjadi {formatRupiah(ow.projected_balance)}.
                </p>
              {/each}
            </div>
          {/if}

          {#if revPreview.warnings.prior_credit_consumed.length > 0}
            <div class="rounded-xl border border-warning/40 bg-warning/10 p-3 text-xs text-base-content flex flex-col gap-1">
              <p class="font-semibold flex items-center gap-1.5">
                <Icon name="info" size={14} class="text-warning shrink-0" />
                <span>Catatan: Kelebihan talangan lama sempat terpakai di sesi lain</span>
              </p>
              {#each revPreview.warnings.prior_credit_consumed as pc}
                <p class="text-base-content/80 num">
                  • <strong>{pc.display_name}</strong>: kredit {formatRupiah(pc.credit_applied)} pada sesi "{pc.session_title}".
                </p>
              {/each}
            </div>
          {/if}

          {#if revPreview.warnings.fifo_impacted_sessions.length > 0}
            <div class="rounded-xl border border-info/35 bg-info/10 p-3 text-xs text-base-content flex flex-col gap-1">
              <p class="font-semibold flex items-center gap-1.5">
                <Icon name="info" size={14} class="text-info shrink-0" />
                <span>Potongan otomatis sesi lain ikut diperbarui</span>
              </p>
              <p class="text-base-content/80">
                Sesi terdampak: <strong>{revPreview.warnings.fifo_impacted_sessions.join(', ')}</strong>. Status tagihannya akan disesuaikan otomatis secara atomik.
              </p>
            </div>
          {/if}

          <!-- Perbandingan Per Peserta -->
          <div class="flex flex-col gap-2">
            <div class="flex items-center justify-between gap-2">
              <h3 class="text-xs font-bold text-base-content/80">
                Dampak ke Peserta ({changedRevMemberDiffs.length} berubah)
              </h3>
              {#if unchangedRevMemberDiffs.length > 0}
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs font-semibold text-primary"
                  onclick={() => (showUnchangedRevDiffs = !showUnchangedRevDiffs)}
                >
                  {showUnchangedRevDiffs
                    ? 'Sembunyikan yang tetap'
                    : `Lihat ${unchangedRevMemberDiffs.length} peserta tetap`}
                </button>
              {/if}
            </div>

            {#if changedRevMemberDiffs.length === 0}
              <p class="rounded-xl bg-base-200/60 px-3.5 py-2.5 text-xs text-base-content/75">
                Tidak ada perubahan nominal bagian atau tagihan pada masing-masing peserta.
              </p>
            {:else}
              <div class="max-h-60 overflow-y-auto rounded-xl border border-base-300/80 divide-y divide-base-300/70">
                {#each changedRevMemberDiffs as d (d.member_id)}
                  <div class="px-3.5 py-2.5 text-xs flex flex-col gap-1">
                    <div class="flex flex-wrap items-center justify-between gap-2">
                      <span class="font-semibold text-base-content">{d.display_name}</span>
                      <div class="flex flex-wrap items-center gap-1.5">
                        {#if d.prev_status !== d.new_status}
                          <span class="badge badge-ghost badge-xs">{billStatusLabel(d.prev_status)}</span>
                          <span class="text-base-content/60">→</span>
                        {/if}
                        <span
                          class={d.new_status === 'paid'
                            ? 'badge badge-success badge-soft badge-xs'
                            : d.new_status === 'partial'
                              ? 'badge badge-info badge-soft badge-xs'
                              : d.new_status === 'void'
                                ? 'badge badge-error badge-soft badge-xs'
                                : d.new_status === 'unpaid'
                                  ? 'badge badge-warning badge-soft badge-xs'
                                  : 'badge badge-ghost badge-xs'}
                        >
                          {billStatusLabel(d.new_status)}
                        </span>
                      </div>
                    </div>
                    <div class="flex flex-wrap items-center justify-between gap-2 text-base-content/75 num">
                      <span>
                        Bagian: {formatRupiah(d.prev_share)} → <strong class="text-base-content">{formatRupiah(d.new_share)}</strong>
                        {#if d.prev_talangan !== d.new_talangan}
                          · Talangan: {formatRupiah(d.prev_talangan)} → <strong class="text-base-content">{formatRupiah(d.new_talangan)}</strong>
                        {/if}
                        {#if d.paid_amount > 0}
                          · Sudah bayar {formatRupiah(d.paid_amount)}
                        {/if}
                      </span>
                      <span class="font-semibold {d.new_remaining_due > 0 ? 'text-warning' : 'text-success'}">
                        Sisa: {formatRupiah(d.new_remaining_due)}
                      </span>
                    </div>
                    {#if d.projected_balance > 0}
                      <p class="text-info font-semibold num">
                        Saldo Perlu Diganti: +{formatRupiah(d.projected_balance)}
                      </p>
                    {/if}
                  </div>
                {/each}
              </div>
            {/if}

            {#if showUnchangedRevDiffs && unchangedRevMemberDiffs.length > 0}
              <div class="rounded-xl border border-base-300/70 bg-base-200/35 divide-y divide-base-300/60">
                {#each unchangedRevMemberDiffs as d (d.member_id)}
                  <div class="px-3.5 py-2 text-xs flex items-center justify-between gap-2 text-base-content/70 num">
                    <span>{d.display_name} ({billStatusLabel(d.new_status)})</span>
                    <span>Bagian {formatRupiah(d.new_share)} · Sisa {formatRupiah(d.new_remaining_due)}</span>
                  </div>
                {/each}
              </div>
            {/if}
          </div>

          <!-- Input Alasan Revisi (Wajib) -->
          <label class="flex flex-col gap-1.5 text-sm">
            <span class="font-medium">Alasan Revisi (wajib, tampil di riwayat tagihan)</span>
            <input
              type="text"
              name="rev_reason"
              data-autofocus
              aria-invalid={Boolean(revApplyErr)}
              aria-describedby={revApplyErr ? 'sw-rev-apply-err' : undefined}
              class={revApplyErr ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
              placeholder="Mis. Tambah konsumsi vila & koreksi penalang lapangan"
              bind:value={revReason}
              oninput={() => (revApplyErr = null)}
              maxlength="200"
              required
            />
          </label>

          {#if revApplyErr}
            <div id="sw-rev-apply-err" role="alert" class="alert alert-error alert-soft text-xs flex flex-wrap items-center justify-between gap-2">
              <div class="flex items-start gap-2 min-w-0 flex-1">
                <Icon name="alert" size={15} class="shrink-0 mt-0.5" />
                <span>{revApplyErr}</span>
              </div>
              {#if revStaleConflict}
                <button
                  type="button"
                  class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs font-semibold shrink-0"
                  onclick={async () => {
                    showRevPreviewModal = false;
                    revisionMode = false;
                    revDirty = false;
                    await loadSession(false);
                  }}
                >
                  Muat Ulang Sesi
                </button>
              {/if}
            </div>
          {/if}

          <div class="flex flex-col-reverse gap-2 pt-1 sm:flex-row sm:justify-end">
            <button
              type="button"
              class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
              disabled={revApplying}
              onclick={() => (showRevPreviewModal = false)}
            >
              Kembali Edit
            </button>
            <button
              type="submit"
              class="btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
              disabled={revApplying || revStaleConflict}
            >
              {revApplying ? 'Menerapkan…' : 'Terapkan Revisi'}
            </button>
          </div>
        </form>
      {/if}
    {/if}
  </Modal>

  <!-- Fluid Sheet: Catat Penggantian Penalang (PP-PAY-03) -->
  <Modal open={Boolean(reimbMember)} label="Catat penggantian" onClose={() => (reimbMember = null)}>
    {#if reimbMember}
      <h2 class="font-display text-lg font-bold text-base-content">Catat Penggantian: {reimbMember.display_name}</h2>
      <div class="mt-2 rounded-xl bg-base-200/70 px-3.5 py-2.5 text-xs flex flex-col gap-1">
        <div class="flex justify-between gap-2">
          <span class="text-base-content/75">Hak ganti tersedia</span>
          <strong class="num text-info">{formatRupiah(reimbMember.balance)}</strong>
        </div>
        {#if data}
          <div class="flex justify-between gap-2">
            <span class="text-base-content/75">Dana di Bendahara saat ini</span>
            <strong class="num {data.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(data.treasury_balance)}
            </strong>
          </div>
        {/if}
      </div>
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
            aria-describedby={reimbModalErr ? 'sw-reimb-err' : undefined}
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
          <div id="sw-reimb-err" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{reimbModalErr}</span>
          </div>
        {/if}
        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={reimbSaving}
            onclick={() => (reimbMember = null)}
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

  <!-- Fluid Sheet: Koreksi / Batalkan Pembayaran (PP-PAY-02 / PP-LDG-02) -->
  <Modal open={Boolean(reversePaymentTarget)} label="Koreksi pembayaran" onClose={() => (reversePaymentTarget = null)}>
    {#if reversePaymentTarget}
      <h2 class="font-display text-lg font-bold text-base-content">Koreksi / Batalkan Pembayaran</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Membatalkan pembayaran <strong>{reversePaymentTarget.display_name}</strong> sebesar
        <strong class="num text-base-content">{formatRupiah(reversePaymentTarget.amount)}</strong> akan membuat entri jurnal koreksi di buku kas dan memulihkan sisa tagihan.
      </p>
      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitReversePayment} novalidate>
        <label class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Alasan Koreksi (wajib)</span>
          <input
            type="text"
            name="reverse_reason"
            data-autofocus
            aria-invalid={Boolean(reverseModalErr)}
            aria-describedby={reverseModalErr ? 'sw-reverse-err' : undefined}
            class={reverseModalErr ? 'input input-error min-h-11 w-full rounded-xl' : 'input min-h-11 w-full rounded-xl'}
            placeholder="Mis. Salah nominal atau transfer gagal masuk"
            bind:value={reverseReason}
            oninput={() => (reverseModalErr = null)}
            maxlength="200"
            required
          />
        </label>
        {#if reverseModalErr}
          <div id="sw-reverse-err" role="alert" class="alert alert-error alert-soft text-sm">
            <Icon name="alert" size={16} class="shrink-0" />
            <span>{reverseModalErr}</span>
          </div>
        {/if}
        <div class="flex flex-col-reverse gap-2 pt-2 sm:flex-row sm:justify-end">
          <button
            type="button"
            class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
            disabled={reversing}
            onclick={() => (reversePaymentTarget = null)}
          >
            Tutup
          </button>
          <button
            type="submit"
            class="btn btn-error min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto"
            disabled={reversing}
          >
            {reversing ? 'Memproses…' : 'Batalkan Pembayaran'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Konfirmasi Bersama untuk Aksi Destruktif / Mengunci -->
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
            : confirmAction.tone === 'warning'
              ? 'btn btn-warning min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'
              : 'btn btn-primary min-h-11 w-full rounded-xl px-5 font-semibold sm:w-auto'}
          disabled={confirmBusy}
          onclick={runConfirmedAction}
        >
          {confirmBusy ? 'Memproses…' : confirmAction.confirmLabel}
        </button>
      </div>
    {/if}
  </Modal>

  <!-- Fluid Sheet: Pratinjau & Unduh/Bagikan Kartu Ringkasan PNG -->
  <Modal open={Boolean(pngModal)} label="Kartu Ringkasan Siap Kirim" boxClass="max-w-xl" onClose={() => (pngModal = null)}>
    {#if pngModal}
      <h2 class="font-display text-lg font-bold text-base-content">Kartu Ringkasan Siap Kirim</h2>
      <p class="mt-1 text-xs text-base-content/75">
        Dibuat langsung di browser tanpa menampilkan nomor HP, siap dibagikan ke grup WhatsApp.
      </p>
      <div class="mt-3 max-h-96 overflow-y-auto rounded-xl border border-base-300 bg-base-200/40 p-2">
        <img src={pngModal.dataUrl} alt="Pratinjau kartu ringkasan patungan" class="w-full rounded-lg" />
      </div>
      <div class="mt-4 flex flex-col-reverse gap-2 sm:flex-row sm:justify-end">
        <button
          type="button"
          class="btn btn-ghost min-h-11 w-full rounded-xl sm:w-auto"
          onclick={() => (pngModal = null)}
        >
          Tutup
        </button>
        <button
          type="button"
          class="btn btn-outline min-h-11 w-full rounded-xl px-4 text-xs font-semibold gap-1.5 sm:w-auto"
          onclick={() => {
            if (pngModal) {
              downloadPngBlob(pngModal.blob, pngModal.filename);
              showToast('Gambar PNG diunduh!');
            }
          }}
        >
          <Icon name="download" size={14} />
          <span>Unduh PNG</span>
        </button>
        <button
          type="button"
          class="btn btn-primary min-h-11 w-full rounded-xl px-5 text-xs font-semibold gap-1.5 sm:w-auto"
          onclick={handleSharePng}
        >
          <Icon name="share" size={14} />
          <span>Bagikan PNG</span>
        </button>
      </div>
    {/if}
  </Modal>

  <Toast
    message={toastText}
    undoLabel={undoingPayment ? 'Mengurungkan…' : 'Urungkan'}
    onUndo={undoPayment && !undoingPayment ? handleUndoLastPayment : null}
  />
</section>
