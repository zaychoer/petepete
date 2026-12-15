<script lang="ts">
  import { onMount } from 'svelte';
  import {
    apiRequest,
    apiRequestWithEtag,
    ApiClientError,
    formatDateId,
    formatDateTimeId,
    formatRupiah,
    formatWeight,
    newIdempotencyKey,
    parseRupiahInput,
    PAYMENT_METHOD_LABELS,
    type BillItem,
    type CreditMemberSummary,
    type PaymentMethod,
    type SessionParticipantDetail,
    type SessionPaymentItem,
    type SessionWorkspacePayload,
  } from '../lib/api';
  import {
    buildBulkSessionBillsMessage,
    buildPersonalBillMessage,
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
  import SwapIcon from '../components/SwapIcon.svelte';
  import SwipeBillRow from '../components/SwipeBillRow.svelte';
  import Toast from '../components/Toast.svelte';
  import { drawerReveal } from '../lib/motion';

  interface Props {
    groupId: string;
    sessionId: string;
    onNavigate: (path: string) => void;
  }
  let { groupId, sessionId, onNavigate }: Props = $props();

  let tab = $state<'summary' | 'costs' | 'participants' | 'payments'>('summary');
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
  let undoPayment = $state<{ txnId: string; memberName: string } | null>(null);
  let undoingPayment = $state(false);
  let showOverdueList = $state(false);
  let showAdvancedCost = $state(false);

  // Filter & pencarian Tagihan Patungan (Apple Decision Grid)
  let billFilter = $state<'all' | 'unpaid' | 'paid'>('all');
  let billSearch = $state('');
  let showPaidBills = $state(false);

  // Modal Kartu Ringkasan PNG (PP-SHR-03)
  let pngModal = $state<RenderedSummaryPng | null>(null);
  let renderingPng = $state(false);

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

  // Modal Catat Pembayaran / Lunas / Cicilan (PP-PAY-01)
  let payModalBill = $state<BillItem | null>(null);
  let payModalMode = $state<'full' | 'partial'>('full');
  let payAmount = $state('');
  let payMethod = $state<PaymentMethod>('bank_transfer');
  let payNotes = $state('');
  let paySaving = $state(false);

  // Modal Buat Sesi Biaya Tambahan / Talangan di Jalan
  let showFollowupModal = $state(false);
  let followupTitle = $state('');
  let creatingFollowup = $state(false);
  let showTalanganGuide = $state(false);

  // Modal Catat Penggantian Penalang (PP-PAY-03)
  let reimbMember = $state<CreditMemberSummary | null>(null);
  let reimbAmount = $state('');
  let reimbNotes = $state('');
  let reimbSaving = $state(false);

  // Modal Koreksi / Batalkan Pembayaran (PP-PAY-02 / PP-LDG-02)
  let reversePaymentTarget = $state<SessionPaymentItem | null>(null);
  let reverseReason = $state('');
  let reversing = $state(false);

  // Input pos biaya cepat <= 3 tap (PP-SES-03)
  let costCat = $state('Lapangan');
  let costLabel = $state('');
  let costAmount = $state('');
  let costQty = $state(1);
  let costPayer = $state('');
  let costScope = $state<'all' | 'subset'>('all');
  let costSubsetIds = $state<string[]>([]);
  let costNotes = $state('');
  let filterCat = $state('ALL');

  // Tambah tamu cepat di Tab Peserta (PP-SES-05)
  let quickGuestName = $state('');

  // Terbit / Batalkan tagihan (PP-CALC-03)
  let issuing = $state(false);
  let cancelReason = $state('');
  let cancelling = $state(false);

  // Edit Target Budget Sesi
  let editingBudget = $state(false);
  let budgetInput = $state('');
  let savingBudget = $state(false);

  function openBudgetEditor() {
    budgetInput =
      data?.session.target_budget && data.session.target_budget > 0
        ? String(data.session.target_budget)
        : '';
    editingBudget = true;
    actionErr = null;
  }

  async function saveTargetBudget(e: SubmitEvent) {
    e.preventDefault();
    if (!data) return;
    const raw = String(budgetInput ?? '').trim();
    const parsed = raw === '' ? 0 : parseRupiahInput(raw);
    if (parsed === null || parsed < 0) {
      actionErr = 'Nominal target budget harus berupa angka Rupiah yang valid.';
      return;
    }
    savingBudget = true;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}`, {
        method: 'PATCH',
        body: JSON.stringify(
          parsed > 0 ? { target_budget: parsed } : { clear_target_budget: true },
        ),
      });
      editingBudget = false;
      actionMsg =
        parsed > 0
          ? `Target budget diperbarui menjadi ${formatRupiah(parsed)}.`
          : 'Target budget dihapus.';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui target budget.';
    } finally {
      savingBudget = false;
    }
  }

  async function clearTargetBudget() {
    if (!data) return;
    savingBudget = true;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}`, {
        method: 'PATCH',
        body: JSON.stringify({ clear_target_budget: true }),
      });
      editingBudget = false;
      actionMsg = 'Target budget dihapus.';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menghapus target budget.';
    } finally {
      savingBudget = false;
    }
  }

  async function loadSession(isPoll = false) {
    try {
      const res = await apiRequestWithEtag<SessionWorkspacePayload>(
        `/api/sessions/${sessionId}`,
        isPoll ? currentEtag : null,
      );
      if (res.status === 304) return;
      data = res.data;
      currentEtag = res.etag;
      loadError = null;
      if (!costPayer) {
        costPayer = res.data.host_member_id;
      }
      if (
        res.data.suggested_categories.length > 0 &&
        !res.data.suggested_categories.includes(costCat)
      ) {
        costCat = res.data.suggested_categories[0];
      }
    } catch (err) {
      if (!isPoll) {
        loadError = err instanceof ApiClientError ? err.message : 'Gagal memuat sesi.';
      }
    } finally {
      loading = false;
    }
  }

  // Polling ringan 15 detik khusus saat status `draft` & tab terlihat (PP-SES-04)
  onMount(() => {
    void loadSession(false);

    const pollTimer = setInterval(() => {
      if (
        typeof document !== 'undefined' &&
        document.visibilityState === 'visible' &&
        data?.session.status === 'draft'
      ) {
        void loadSession(true);
      }
    }, 15_000);

    const onVisibilityOrFocus = () => {
      if (
        typeof document !== 'undefined' &&
        document.visibilityState === 'visible' &&
        data?.session.status === 'draft'
      ) {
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

  function toggleSubsetMember(mid: string) {
    if (costSubsetIds.includes(mid)) {
      costSubsetIds = costSubsetIds.filter((id) => id !== mid);
    } else {
      costSubsetIds = [...costSubsetIds, mid];
    }
  }

  async function addCostItem(e: Event) {
    e.preventDefault();
    actionMsg = null;
    actionErr = null;
    const unitPrice = parseRupiahInput(costAmount);
    if (unitPrice === null || unitPrice < 0) {
      actionErr = 'Nominal tidak valid.';
      return;
    }
    try {
      await apiRequest(`/api/sessions/${sessionId}/costs`, {
        method: 'POST',
        body: JSON.stringify({
          category: costCat,
          label: costLabel.trim() || costCat,
          quantity: Math.max(1, Math.floor(costQty)),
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
      actionMsg = 'Pos biaya ditambahkan.';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menambah pos biaya.';
    }
  }

  async function removeCostItem(cid: string) {
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}/costs/${cid}`, { method: 'DELETE' });
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menghapus pos biaya.';
    }
  }

  async function updateParticipant(
    p: SessionParticipantDetail,
    patch: Partial<{ is_billed: boolean; weight_centi: number; custom_amount: number | null }>,
  ) {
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
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal memperbarui peserta.';
    }
  }

  async function addQuickGuest(e: Event) {
    e.preventDefault();
    if (!quickGuestName.trim()) return;
    actionErr = null;
    try {
      const m = await apiRequest<{ id: string }>(`/api/groups/${groupId}/members`, {
        method: 'POST',
        body: JSON.stringify({ display_name: quickGuestName.trim(), role: 'guest' }),
      });
      await apiRequest(`/api/sessions/${sessionId}/participants/${m.id}`, {
        method: 'PUT',
        body: JSON.stringify({ is_billed: true, weight_centi: 100, custom_amount: null }),
      });
      quickGuestName = '';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menambah tamu.';
    }
  }

  async function issueSession() {
    issuing = true;
    actionMsg = null;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}/issue`, {
        method: 'POST',
        headers: { 'Idempotency-Key': newIdempotencyKey() },
      });
      actionMsg = 'Tagihan sesi berhasil diterbitkan dan dicatat ke buku kas!';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal menerbitkan tagihan.';
    } finally {
      issuing = false;
    }
  }

  async function cancelIssue(e: Event) {
    e.preventDefault();
    cancelling = true;
    actionMsg = null;
    actionErr = null;
    try {
      await apiRequest(`/api/sessions/${sessionId}/cancel-issue`, {
        method: 'POST',
        body: JSON.stringify({ reason: cancelReason }),
      });
      cancelReason = '';
      actionMsg = 'Tagihan sesi dibatalkan (transaksi ledger dibalik & sesi kembali ke Draf).';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal membatalkan tagihan.';
    } finally {
      cancelling = false;
    }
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
    await navigator.clipboard?.writeText(msg);
    copiedRsvp = true;
    showToast('Teks ajakan & tautan RSVP disalin!');
    setTimeout(() => (copiedRsvp = false), 2000);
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
    await navigator.clipboard?.writeText(msg);
    showToast('Teks rekap patungan WhatsApp disalin!');
  }

  function buildBulkSummaryWaHref(): string {
    if (!data || typeof window === 'undefined') return '#';
    return buildWaUrl(buildBulkSessionBillsMessage(data, window.location.origin));
  }

  async function openSummaryPngModal() {
    if (!data) return;
    renderingPng = true;
    actionErr = null;
    try {
      pngModal = await renderSessionSummaryPng(data);
    } catch (err) {
      actionErr = err instanceof Error ? err.message : 'Gagal membuat kartu PNG.';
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
    await navigator.clipboard?.writeText(url);
    copiedBillId = bill.id;
    showToast(`Bill Link ${bill.display_name} disalin!`);
    setTimeout(() => {
      if (copiedBillId === bill.id) copiedBillId = null;
    }, 2000);
  }

  function buildBillWaHref(bill: BillItem): string {
    if (!data || typeof window === 'undefined') return '#';
    const url = `${window.location.origin}/bill/${bill.bill_token}`;
    const text = buildPersonalBillMessage(
      data.session.group_name,
      data.session.title,
      bill.display_name,
      bill.remaining_due,
      url,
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
    await navigator.clipboard?.writeText(lines.join('\n'));
    showToast('Daftar pengingat H+1 disalin!');
  }

  function openPaymentModal(bill: BillItem, mode: 'full' | 'partial' = 'partial') {
    payModalBill = bill;
    payModalMode = mode;
    payAmount = String(bill.remaining_due);
    payMethod = 'bank_transfer';
    payNotes = '';
    actionErr = null;
  }

  function openFollowupSessionModal() {
    if (!data) return;
    followupTitle = `Biaya Tambahan: ${data.session.title}`.slice(0, 80);
    showFollowupModal = true;
    actionErr = null;
  }

  async function createFollowupSession(e: SubmitEvent) {
    e.preventDefault();
    if (!data) return;
    const title = followupTitle.trim();
    if (!title) {
      actionErr = 'Judul sesi biaya tambahan wajib diisi.';
      return;
    }
    creatingFollowup = true;
    actionErr = null;
    try {
      const created = await apiRequest<{ id: string }>(`/api/groups/${groupId}/sessions`, {
        method: 'POST',
        body: JSON.stringify({
          title,
          starts_at: new Date().toISOString(),
        }),
      });
      showFollowupModal = false;
      onNavigate(`/g/${groupId}/s/${created.id}`);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal membuat sesi biaya tambahan.';
    } finally {
      creatingFollowup = false;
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
    const bill = data.bills.find((b) => b.member_id === memberId);
    return bill ? bill.share : null;
  }

  async function submitInstallment(e: Event) {
    e.preventDefault();
    if (!payModalBill) return;
    const amt =
      payModalMode === 'full' ? payModalBill.remaining_due : parseRupiahInput(payAmount);
    if (amt === null || amt <= 0) {
      actionErr = 'Nominal pembayaran harus lebih dari Rp0.';
      return;
    }
    paySaving = true;
    actionMsg = null;
    actionErr = null;
    treasuryInfo = null;
    try {
      const res = await apiRequest<{
        ledger_txn_id?: string;
        bill_status: string;
        session_settled: boolean;
      }>(
        `/api/bills/${payModalBill.id}/payments`,
        {
          method: 'POST',
          headers: { 'Idempotency-Key': newIdempotencyKey() },
          body: JSON.stringify({
            amount: amt,
            method: payMethod,
            notes:
              payNotes.trim() ||
              (payModalMode === 'full' ? 'Pelunasan penuh' : null),
          }),
        },
      );
      const memberName = payModalBill.display_name;
      const methodLabel = PAYMENT_METHOD_LABELS[payMethod] ?? payMethod;
      payModalBill = null;
      actionMsg = res.session_settled
        ? `${memberName} ditandai Lunas (${formatRupiah(amt)} via ${methodLabel}). Seluruh tagihan sesi ini sudah Selesai!`
        : `Pembayaran ${memberName} sebesar ${formatRupiah(amt)} via ${methodLabel} tercatat (${res.bill_status === 'paid' ? 'Lunas' : 'Cicilan'}).`;
      showToast(
        `${memberName} ${res.bill_status === 'paid' ? 'Lunas' : 'Cicilan'} (${formatRupiah(amt)})`,
        res.ledger_txn_id ? { txnId: res.ledger_txn_id, memberName } : null,
      );
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat pembayaran.';
      if (err instanceof ApiClientError && err.code === 'BILL_ALREADY_PAID') {
        payModalBill = null;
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
      actionMsg = `Pembayaran ${target.memberName} berhasil diurungkan melalui jurnal koreksi.`;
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
    reimbAmount = String(member.balance);
    reimbNotes = '';
    actionErr = null;
  }

  async function submitReimbursement(e: Event) {
    e.preventDefault();
    if (!reimbMember) return;
    const amt = parseRupiahInput(reimbAmount);
    if (amt === null || amt <= 0) {
      actionErr = 'Nominal penggantian harus lebih dari Rp0.';
      return;
    }
    reimbSaving = true;
    actionMsg = null;
    actionErr = null;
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
      actionMsg = `Penggantian talangan ke ${name} sebesar ${formatRupiah(amt)} berhasil dicatat.`;
      treasuryInfo = res.treasury_notice;
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal mencatat penggantian.';
    } finally {
      reimbSaving = false;
    }
  }

  async function submitReversePayment(e: Event) {
    e.preventDefault();
    if (!reversePaymentTarget) return;
    reversing = true;
    actionMsg = null;
    actionErr = null;
    try {
      await apiRequest(`/api/groups/${groupId}/ledger/${reversePaymentTarget.ledger_txn_id}/reverse`, {
        method: 'POST',
        body: JSON.stringify({ reason: reverseReason }),
      });
      reversePaymentTarget = null;
      reverseReason = '';
      actionMsg = 'Pembayaran dibatalkan melalui transaksi koreksi (reversal). Status tagihan & sesi telah disesuaikan.';
      await loadSession(false);
    } catch (err) {
      actionErr = err instanceof ApiClientError ? err.message : 'Gagal membatalkan pembayaran.';
    } finally {
      reversing = false;
    }
  }

  const firstOpenBill = $derived(
    (data?.bills ?? []).find((b) => b.status === 'unpaid' || b.status === 'partial') ?? null,
  );
  const activePaymentsCount = $derived(
    (data?.payments ?? []).filter((p) => !p.reversed_by_txn_id).length,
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
        ? data.cost_items
        : data.cost_items.filter((c) => c.category === filterCat),
  );
  const participantNameMap = $derived(
    new Map((data?.participants ?? []).map((p) => [p.member_id, p.display_name])),
  );

  // Proporsi Split Ledger Bar & ringkasan 4-angka untuk sesi yang sudah terbit
  const settlementBreakdown = $derived.by(() => {
    const bills = data?.bills ?? [];
    const total = bills.length;
    if (total === 0) return { total: 0, paid: 0, partial: 0, unpaid: 0, paidPct: 0, partialPct: 0 };
    const paid = bills.filter((b) => b.status === 'paid').length;
    const partial = bills.filter((b) => b.status === 'partial').length;
    const unpaid = total - paid - partial;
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
    (data?.bills ?? []).reduce((sum, b) => sum + (b.status !== 'paid' ? b.remaining_due : 0), 0),
  );
  const reimburseTotal = $derived(
    (data?.credit_members ?? []).reduce((sum, cm) => sum + cm.balance, 0),
  );
  const openBillsCount = $derived(
    (data?.bills ?? []).filter((b) => b.status !== 'paid').length,
  );
  const paidBillsCount = $derived(
    (data?.bills ?? []).filter((b) => b.status === 'paid').length,
  );

  const filteredBillsByQuery = $derived.by(() => {
    const q = billSearch.trim().toLowerCase();
    const list = data?.bills ?? [];
    if (!q) return list;
    return list.filter((b) => b.display_name.toLowerCase().includes(q));
  });
  const filteredOpenBills = $derived(
    billFilter === 'paid'
      ? []
      : filteredBillsByQuery.filter((b) => b.status !== 'paid'),
  );
  const filteredPaidBills = $derived(
    billFilter === 'unpaid'
      ? []
      : filteredBillsByQuery.filter((b) => b.status === 'paid'),
  );
  const shouldExpandPaidBills = $derived(
    showPaidBills || billFilter === 'paid' || billSearch.trim().length > 0 || openBillsCount === 0,
  );
</script>

<section class="mx-auto flex max-w-4xl flex-col gap-5">
  <div class="flex flex-wrap items-center justify-between gap-2">
    <button type="button" class="btn btn-sm btn-ghost gap-1.5" onclick={() => onNavigate(`/g/${groupId}`)}>
      <Icon name="arrow-left" size={14} />
      <span>{data?.session.group_name ?? 'Grup'}</span>
    </button>
    {#if data && data.session.status === 'draft'}
      <div class="flex flex-wrap gap-1.5">
        <a
          href={buildRsvpWaHref()}
          target="_blank"
          rel="noopener noreferrer"
          class="btn btn-sm min-h-11 rounded-xl btn-success btn-outline gap-1.5"
        >
          <Icon name="message" size={14} />
          <span>Kirim RSVP WA</span>
        </a>
        <button type="button" class="btn btn-sm min-h-11 rounded-xl btn-outline gap-1.5" onclick={copyRsvpLink}>
          <SwapIcon active={copiedRsvp} idleIcon="copy" size={14} />
          <span>{copiedRsvp ? 'Teks RSVP Disalin' : 'Salin Teks RSVP'}</span>
        </button>
      </div>
    {:else if data}
      <div class="flex flex-wrap gap-1.5">
        <a
          href={buildBulkSummaryWaHref()}
          target="_blank"
          rel="noopener noreferrer"
          class="btn btn-sm min-h-11 rounded-xl btn-success btn-outline gap-1.5"
        >
          <Icon name="message" size={14} />
          <span>Bagikan WA</span>
        </a>
        <button type="button" class="btn btn-sm min-h-11 rounded-xl btn-outline gap-1.5" onclick={copyBulkSummaryWa}>
          <Icon name="copy" size={14} />
          <span>Salin Rekap</span>
        </button>
        <button
          type="button"
          class="btn btn-sm min-h-11 rounded-xl btn-outline btn-primary gap-1.5"
          disabled={renderingPng}
          onclick={openSummaryPngModal}
        >
          <Icon name="image" size={14} />
          <span>{renderingPng ? 'Merender…' : 'Kartu PNG'}</span>
        </button>
      </div>
    {/if}
  </div>

  {#if loading}
    <div class="flex flex-col gap-4" aria-label="Memuat sesi">
      <div class="skeleton h-28 w-full rounded-box"></div>
      <div class="skeleton h-11 w-full rounded-box"></div>
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div class="skeleton h-52 w-full rounded-box"></div>
        <div class="skeleton h-52 w-full rounded-box"></div>
      </div>
    </div>
  {:else if loadError || !data}
    <div role="alert" class="alert alert-error alert-soft">
      <Icon name="alert" size={16} />
      <span>{loadError ?? 'Sesi tidak ditemukan.'}</span>
    </div>
  {:else}
    <!-- Header Sesi, Cash Strip 4-Angka & Split Ledger Proportion Bar (Apple Inset Surface) -->
    <div class="pt-inset-group overflow-hidden">
      <div class="p-5 flex flex-col gap-3.5">
        <div class="flex flex-wrap items-start justify-between gap-3">
          <div class="min-w-0">
            <div class="flex flex-wrap items-center gap-2">
              <h1 class="text-2xl font-bold text-base-content">{data.session.title}</h1>
              {#if data.session.status === 'draft'}
                <span class="badge badge-info badge-soft badge-sm gap-1">
                  <Icon name="clock" size={11} />
                  Draf
                </span>
              {:else if data.session.status === 'billed'}
                <span class="badge badge-warning badge-soft badge-sm gap-1">
                  <Icon name="circle-dot" size={11} />
                  Ditagih
                </span>
              {:else}
                <span class="badge badge-success badge-soft badge-sm gap-1">
                  <Icon name="check" size={11} />
                  Selesai
                </span>
              {/if}
            </div>
            <p class="mt-1 text-xs text-base-content/65">
              {formatDateId(data.session.starts_at)}{data.session.ends_at ? ` – ${formatDateId(data.session.ends_at)}` : ''}
              · Total biaya <strong class="num text-base-content">{formatRupiah(data.total_cost)}</strong>
              · Pembulatan <span class="num">Rp {data.session.rounding_unit.toLocaleString('id-ID')}</span>
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            {#if data.session.status === 'draft'}
              <button
                type="button"
                class="btn btn-primary min-h-11 rounded-xl gap-1.5"
                onclick={() => (tab = 'costs')}
              >
                <Icon name="plus" size={15} />
                <span>Tambah Pos Biaya</span>
              </button>
            {:else}
              <button
                type="button"
                class="btn btn-outline min-h-11 rounded-xl gap-1.5"
                onclick={openFollowupSessionModal}
              >
                <Icon name="plus" size={15} />
                <span>Biaya di Jalan</span>
              </button>
              {#if firstOpenBill}
                <button
                  type="button"
                  class="btn btn-primary min-h-11 rounded-xl gap-1.5"
                  onclick={() => openPaymentModal(firstOpenBill, 'full')}
                >
                  <Icon name="check" size={15} />
                  <span>Catat Bayar</span>
                </button>
              {/if}
            {/if}
          </div>
        </div>
      </div>

      <!-- Strip 4 Angka Utama Buku Kas (Flattened, Zero Nested Cards) -->
      {#if data.session.status !== 'draft'}
        <div class="pt-cash-strip" aria-label="Ringkasan posisi kas sesi">
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">
              Sisa Tagihan
            </span>
            <strong class="num text-lg sm:text-xl font-bold {openBillsTotal > 0 ? 'text-warning' : 'text-success'}">
              {formatRupiah(openBillsTotal)}
            </strong>
            <span class="text-[11px] text-base-content/60">
              {openBillsCount > 0 ? `${openBillsCount} orang belum lunas` : 'Semua peserta lunas'}
            </span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">
              Dana di Bendahara
            </span>
            <strong class="num text-lg sm:text-xl font-bold {data.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
              {formatRupiah(data.treasury_balance)}
            </strong>
            <span class="text-[11px] text-base-content/60">Siap dipakai ganti talangan</span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">
              Perlu Diganti
            </span>
            <strong class="num text-lg sm:text-xl font-bold {reimburseTotal > 0 ? 'text-primary' : 'text-base-content/70'}">
              {formatRupiah(reimburseTotal)}
            </strong>
            <span class="text-[11px] text-base-content/60">
              {data.credit_members.length} penalang menunggu
            </span>
          </div>
          <div class="pt-cash-cell">
            <span class="text-[11px] font-semibold uppercase tracking-wide text-base-content/60">
              Kas Grup
            </span>
            <strong class="num text-lg sm:text-xl font-bold text-success">
              {formatRupiah(data.kas_balance)}
            </strong>
            <span class="text-[11px] text-base-content/60">Surplus pembulatan &amp; kas</span>
          </div>
        </div>
      {/if}

      <div class="p-5 flex flex-col gap-3.5">
        <!-- Signature Move: Split Ledger Proportion Bar saat sesi sudah diterbitkan -->
        {#if data.session.status !== 'draft' && settlementBreakdown.total > 0}
          <div class="flex flex-col gap-1.5">
            <div class="flex h-2 w-full overflow-hidden rounded-full bg-base-200">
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
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs text-base-content/70">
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
              <span class="num text-xs text-base-content/65">
                {settlementBreakdown.paid} dari {settlementBreakdown.total} peserta lunas
              </span>
            </div>
          </div>
        {/if}

        <!-- Target Budget Adaptif (bisa diatur, diubah, atau dihapus) -->
        {#if editingBudget}
          <form
            class="rounded-xl bg-base-200/70 p-3 flex flex-wrap items-end gap-2"
            onsubmit={saveTargetBudget}
          >
            <label class="flex flex-1 min-w-[180px] flex-col gap-1 text-xs">
              <span class="font-medium text-base-content/80">Target Budget Sesi (Rp)</span>
              <input
                type="number"
                inputmode="numeric"
                min="0"
                step="1"
                class="input num min-h-11 w-full bg-base-100"
                placeholder="Mis. 3700000 (kosongkan untuk hapus)"
                bind:value={budgetInput}
              />
            </label>
            <div class="flex items-center gap-1.5">
              <button type="submit" class="btn btn-primary min-h-11 rounded-xl" disabled={savingBudget}>
                {savingBudget ? 'Menyimpan…' : 'Simpan'}
              </button>
              {#if data.session.target_budget && data.session.target_budget > 0}
                <button
                  type="button"
                  class="btn btn-ghost min-h-11 text-error"
                  disabled={savingBudget}
                  onclick={clearTargetBudget}
                >
                  Hapus
                </button>
              {/if}
              <button
                type="button"
                class="btn btn-ghost min-h-11"
                disabled={savingBudget}
                onclick={() => (editingBudget = false)}
              >
                Batal
              </button>
            </div>
          </form>
        {:else if data.session.target_budget && data.session.target_budget > 0}
          <div class="rounded-xl bg-base-200/60 p-3 flex flex-col gap-1.5">
            <div class="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div class="flex items-center gap-2">
                <span>Target Budget: <strong class="num">{formatRupiah(data.session.target_budget)}</strong></span>
                <button
                  type="button"
                  class="btn btn-ghost btn-xs h-7 min-h-0 px-2 gap-1 text-primary"
                  onclick={openBudgetEditor}
                >
                  <Icon name="sliders" size={11} />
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
            <progress class={budgetProgressClass} value={budgetPercent} max="100"></progress>
          </div>
        {:else}
          <div>
            <button
              type="button"
              class="btn btn-ghost btn-xs gap-1 text-base-content/70 hover:text-primary px-2"
              onclick={openBudgetEditor}
            >
              <Icon name="plus" size={12} />
              <span>Atur Target Budget</span>
            </button>
          </div>
        {/if}

        <!-- Rekap per Kategori -->
        {#if Object.keys(data.category_totals).length > 0}
          <div class="flex flex-wrap gap-1.5 text-xs">
            {#each Object.entries(data.category_totals) as [cat, amt]}
              <span class="badge badge-ghost badge-sm num">
                {cat}: {formatRupiah(amt)}
              </span>
            {/each}
          </div>
        {/if}
      </div>
    </div>

    {#if actionMsg}
      <div role="alert" class="alert alert-success alert-soft text-sm">
        <Icon name="check-circle" size={16} />
        <span>{actionMsg}</span>
      </div>
    {/if}
    {#if treasuryInfo}
      <div role="alert" class="alert alert-info alert-soft text-sm">
        <Icon name="info" size={16} />
        <span>{treasuryInfo}</span>
      </div>
    {/if}
    {#if actionErr}
      <div role="alert" class="alert alert-error alert-soft text-sm">
        <Icon name="alert" size={16} />
        <span>{actionErr}</span>
      </div>
    {/if}

    <!-- Kartu "Ingatkan X orang" H+1 (PP-SHR-02) -->
    {#if overdueSessionBills.length > 0}
      <div class="rounded-box border border-warning/40 bg-warning/8 px-4 py-3.5 flex flex-col gap-2.5">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div class="flex items-start gap-2.5">
            <Icon name="bell" size={18} class="text-warning mt-0.5" />
            <div>
              <p class="font-semibold text-sm text-base-content">
                Ingatkan {overdueSessionBills.length} orang (H+1 belum lunas)
              </p>
              <p class="text-xs text-base-content/70">
                Tagihan ini sudah terbit lebih dari 24 jam dan masih menunggu pelunasan.
              </p>
            </div>
          </div>
          <div class="flex flex-wrap gap-1.5">
            <button type="button" class="btn btn-xs btn-outline gap-1" onclick={copyOverdueSessionReminder}>
              <Icon name="copy" size={12} />
              <span>Salin Daftar</span>
            </button>
            <button
              type="button"
              class="btn btn-xs btn-warning gap-1"
              aria-expanded={showOverdueList}
              onclick={() => (showOverdueList = !showOverdueList)}
            >
              <span>{showOverdueList ? 'Sembunyikan' : 'Lihat Daftar'}</span>
              <Icon
                name="chevron-down"
                size={12}
                class={showOverdueList ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
              />
            </button>
          </div>
        </div>
        {#if showOverdueList}
          <div class="flex flex-col gap-1.5" transition:drawerReveal>
            {#each overdueSessionBills as ob (ob.id)}
              <div class="flex flex-wrap items-center justify-between gap-2 rounded-field border border-base-300 bg-base-100 px-3 py-2 text-xs">
                <div>
                  <span class="font-semibold">{ob.display_name}</span>
                  · Sisa <strong class="num">{formatRupiah(ob.remaining_due)}</strong>
                </div>
                <a
                  href={buildBillWaHref(ob)}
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
        aria-selected={tab === 'summary'}
        class="pt-seg-btn"
        onclick={() => (tab = 'summary')}
      >
        {data.session.status === 'draft' ? 'Pratinjau & Tagih' : 'Ringkasan'}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'costs'}
        class="pt-seg-btn"
        onclick={() => (tab = 'costs')}
      >
        Biaya ({data.cost_items.length})
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={tab === 'participants'}
        class="pt-seg-btn"
        onclick={() => (tab = 'participants')}
      >
        Peserta ({data.participants.filter((p) => p.is_billed).length})
      </button>
      {#if data.session.status !== 'draft'}
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'payments'}
          class="pt-seg-btn"
          onclick={() => (tab = 'payments')}
        >
          Pemasukan ({activePaymentsCount})
        </button>
      {/if}
    </div>

    {#if tab === 'summary'}
      {#if data.session.status === 'draft'}
        <div class="card card-border bg-base-100">
          <div class="card-body gap-3">
            <h2 class="card-title text-base">Pratinjau Tagihan (settlement_core)</h2>
            {#if data.preview && !data.preview.valid}
              <div role="alert" class="alert alert-warning alert-soft text-sm">
                <Icon name="alert" size={16} />
                <span>Belum bisa diterbitkan: {data.preview.error}</span>
              </div>
            {:else if data.preview?.result}
              <div class="flex flex-wrap gap-3 text-xs">
                <span class="badge badge-neutral badge-soft">Total biaya: {formatRupiah(data.preview.result.total_cost)}</span>
                <span class="badge badge-primary badge-soft">Total ditagih: {formatRupiah(data.preview.result.total_billed_shares)}</span>
                <span class="badge badge-success badge-soft">Masuk kas: {formatRupiah(data.preview.result.kas_delta)}</span>
              </div>

              <div class="overflow-x-auto">
                <table class="table table-xs">
                  <thead>
                    <tr>
                      <th>Peserta</th>
                      <th class="text-right">Bagian</th>
                      <th class="text-right">Talangan / Kredit</th>
                      <th class="text-right">Sisa Tagihan</th>
                      <th class="text-right">Proyeksi Saldo</th>
                    </tr>
                  </thead>
                  <tbody>
                    {#each data.preview.result.participants as row}
                      <tr>
                        <td>
                          {participantNameMap.get(row.member_id) ?? row.member_id}
                          {#if row.is_custom}
                            <span class="badge badge-xs badge-info badge-soft ml-1">Kustom</span>
                          {/if}
                          {#if !row.is_billed}
                            <span class="badge badge-xs badge-ghost ml-1">Penalang saja</span>
                          {/if}
                        </td>
                        <td class="text-right">{formatRupiah(row.share)}</td>
                        <td class="text-right">{formatRupiah(row.credit_applied)}</td>
                        <td class="text-right font-semibold">{formatRupiah(row.amount_due)}</td>
                        <td class="text-right">
                          {#if row.projected_balance > 0}
                            <span class="text-success font-medium">+{formatRupiah(row.projected_balance)}</span>
                          {:else}
                            <span>{formatRupiah(row.projected_balance)}</span>
                          {/if}
                        </td>
                      </tr>
                    {/each}
                  </tbody>
                </table>
              </div>

              <div class="card-actions justify-end">
                <button
                  type="button"
                  class="btn btn-primary gap-1.5"
                  disabled={issuing}
                  onclick={issueSession}
                >
                  <Icon name="send" size={15} />
                  <span>{issuing ? 'Menerbitkan…' : 'Terbitkan Tagihan'}</span>
                </button>
              </div>
            {/if}
          </div>
        </div>
      {:else}
        <!-- Asymmetric Decision Grid (Apple Inset Surfaces + Swipe-to-Pay): Tagihan Patungan vs Perlu Diganti -->
        <div class="grid grid-cols-1 gap-4 lg:grid-cols-[1.42fr_0.95fr] items-start">
          <!-- Kolom Utama (Kiri): Tagihan Patungan dengan Filter, Search, Swipe-to-Pay & Disclosure Lunas -->
          <div class="pt-inset-group overflow-hidden">
            <div class="p-4 sm:p-5 flex flex-col gap-3 border-b border-base-300/70">
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div>
                  <h2 class="text-base font-bold text-base-content">Tagihan Patungan</h2>
                  <p class="text-xs text-base-content/65">
                    Geser baris ke kanan untuk Tandai Lunas cepat, atau pilih metode pembayaran.
                  </p>
                </div>
                <span class="badge badge-neutral badge-soft badge-sm num">
                  Lunas {paidBillsCount}/{data.bills.length}
                </span>
              </div>

              <!-- Toolbar Filter & Search -->
              <div class="flex flex-wrap items-center justify-between gap-2">
                <div class="pt-segmented" role="group" aria-label="Filter status tagihan">
                  <button
                    type="button"
                    class="pt-seg-btn !min-h-9 !text-xs"
                    aria-pressed={billFilter === 'all'}
                    onclick={() => (billFilter = 'all')}
                  >
                    Semua ({data.bills.length})
                  </button>
                  <button
                    type="button"
                    class="pt-seg-btn !min-h-9 !text-xs"
                    aria-pressed={billFilter === 'unpaid'}
                    onclick={() => (billFilter = 'unpaid')}
                  >
                    Belum ({openBillsCount})
                  </button>
                  <button
                    type="button"
                    class="pt-seg-btn !min-h-9 !text-xs"
                    aria-pressed={billFilter === 'paid'}
                    onclick={() => (billFilter = 'paid')}
                  >
                    Lunas ({paidBillsCount})
                  </button>
                </div>
                <label class="input input-sm flex items-center gap-1.5 min-h-10 w-full sm:w-48 rounded-xl bg-base-200/60">
                  <Icon name="search" size={14} class="text-base-content/55 shrink-0" />
                  <input
                    type="search"
                    class="grow bg-transparent text-xs outline-none"
                    placeholder="Cari nama peserta…"
                    aria-label="Cari nama peserta"
                    bind:value={billSearch}
                  />
                </label>
              </div>
            </div>

            <!-- Daftar Tagihan Belum Lunas (Swipe-to-Pay aktif) -->
            {#if filteredOpenBills.length > 0}
              <div class="divide-y divide-base-300/70">
                {#each filteredOpenBills as b (b.id)}
                  {@const covered = b.paid_amount + b.fifo_credit_applied}
                  {@const pct = b.amount_due > 0 ? Math.min(100, Math.round((covered / b.amount_due) * 100)) : 100}
                  <SwipeBillRow
                    enabled={b.status !== 'paid' && b.remaining_due > 0}
                    revealText={`Lepas untuk Lunas (${formatRupiah(b.remaining_due)})`}
                    onSwipeCommit={() => openPaymentModal(b, 'full')}
                  >
                    <div class="p-4 flex flex-col gap-2.5 bg-base-100">
                      <div class="flex flex-wrap items-start justify-between gap-2">
                        <div class="min-w-0">
                          <div class="flex flex-wrap items-center gap-1.5">
                            <span class="font-semibold text-sm text-base-content">{b.display_name}</span>
                            {#if b.status === 'partial'}
                              <span class="badge badge-info badge-soft badge-xs gap-1">
                                <Icon name="clock" size={10} />
                                Cicilan
                              </span>
                            {:else}
                              <span class="badge badge-warning badge-soft badge-xs gap-1">
                                <Icon name="circle-dot" size={10} />
                                Menunggu
                              </span>
                            {/if}
                          </div>
                          <p class="text-xs text-base-content/65 num">
                            Bagian {formatRupiah(b.share)}
                            {b.credit_applied > 0 ? ` · Kredit ${formatRupiah(b.credit_applied)}` : ''}
                            {b.fifo_credit_applied > 0 ? ` · FIFO ${formatRupiah(b.fifo_credit_applied)}` : ''}
                          </p>
                        </div>
                        <div class="text-right">
                          <p class="text-[11px] text-base-content/60">Sisa Tagihan</p>
                          <p class="font-bold text-base num text-base-content">{formatRupiah(b.remaining_due)}</p>
                        </div>
                      </div>

                      {#if b.amount_due > 0 && covered > 0}
                        <div class="flex flex-col gap-1">
                          <div class="flex justify-between text-[11px] text-base-content/65 num">
                            <span>Terbayar {formatRupiah(covered)} dari {formatRupiah(b.amount_due)}</span>
                            <span>{pct}%</span>
                          </div>
                          <progress class="progress progress-primary w-full h-1.5" value={pct} max="100"></progress>
                        </div>
                      {/if}

                      <div class="flex flex-wrap items-center gap-2 pt-0.5">
                        <button
                          type="button"
                          class="btn btn-primary min-h-11 rounded-xl px-4 text-xs font-semibold gap-1.5"
                          onclick={() => openPaymentModal(b, 'full')}
                        >
                          <Icon name="check" size={14} />
                          <span>Lunas</span>
                        </button>
                        <button
                          type="button"
                          class="btn btn-outline min-h-11 rounded-xl px-3.5 text-xs gap-1.5"
                          onclick={() => openPaymentModal(b, 'partial')}
                        >
                          <Icon name="plus" size={14} />
                          <span>Cicilan</span>
                        </button>
                        <a
                          href={buildBillWaHref(b)}
                          target="_blank"
                          rel="noopener noreferrer"
                          class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs gap-1.5"
                        >
                          <Icon name="message" size={14} />
                          <span>Ingatkan WA</span>
                        </a>
                        <button
                          type="button"
                          class="btn btn-ghost min-h-11 rounded-xl px-3 text-xs gap-1.5 ml-auto"
                          onclick={() => copyBillLink(b)}
                        >
                          <SwapIcon active={copiedBillId === b.id} idleIcon="link" size={13} />
                          <span>{copiedBillId === b.id ? 'Disalin' : 'Link'}</span>
                        </button>
                      </div>
                    </div>
                  </SwipeBillRow>
                {/each}
              </div>
            {:else if billFilter !== 'paid' && filteredPaidBills.length === 0}
              <div class="p-6 text-center text-xs text-base-content/65">
                Tidak ada peserta yang cocok dengan pencarian "{billSearch}".
              </div>
            {:else if billFilter === 'unpaid'}
              <div class="p-6 flex items-center justify-center gap-2 text-xs text-success font-medium">
                <Icon name="check-circle" size={16} />
                <span>Semua tagihan peserta sudah lunas.</span>
              </div>
            {/if}

            <!-- Kelompok Sudah Lunas (Collapsible Disclosure untuk hemat ruang) -->
            {#if filteredPaidBills.length > 0}
              <div class="border-t border-base-300/70 bg-base-200/35">
                {#if billFilter === 'all' && billSearch.trim().length === 0 && openBillsCount > 0}
                  <button
                    type="button"
                    class="w-full px-4 py-3 min-h-11 flex items-center justify-between text-xs font-semibold text-base-content/75 hover:text-base-content"
                    aria-expanded={shouldExpandPaidBills}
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
                  <div class="divide-y divide-base-300/60" transition:drawerReveal>
                    {#each filteredPaidBills as b (b.id)}
                      <div class="px-4 py-3 flex flex-wrap items-center justify-between gap-2 bg-base-100/70">
                        <div class="min-w-0">
                          <div class="flex flex-wrap items-center gap-1.5">
                            <span class="font-medium text-sm text-base-content/90">{b.display_name}</span>
                            <span class="badge badge-success badge-soft badge-xs gap-1">
                              <Icon name="check" size={10} />
                              Lunas
                            </span>
                          </div>
                          <p class="text-[11px] text-base-content/60 num">
                            Bagian {formatRupiah(b.share)}
                            {b.credit_applied > 0 ? ` · Kredit ${formatRupiah(b.credit_applied)}` : ''}
                            {b.fifo_credit_applied > 0 ? ` · FIFO ${formatRupiah(b.fifo_credit_applied)}` : ''}
                          </p>
                        </div>
                        <div class="flex items-center gap-2">
                          <span class="text-xs font-semibold text-success num">Rp 0</span>
                          <button
                            type="button"
                            class="btn btn-ghost btn-xs min-h-9 gap-1"
                            onclick={() => copyBillLink(b)}
                          >
                            <SwapIcon active={copiedBillId === b.id} idleIcon="link" size={12} />
                            <span>{copiedBillId === b.id ? 'Disalin' : 'Link'}</span>
                          </button>
                        </div>
                      </div>
                    {/each}
                  </div>
                {/if}
              </div>
            {/if}
          </div>

          <!-- Kolom Sekunder (Kanan): Perlu Diganti / Kredit Penalang + Pintasan Biaya di Jalan -->
          <div class="flex flex-col gap-4">
            <div class="pt-inset-group overflow-hidden">
              <div class="p-4 sm:p-5 flex flex-col gap-3">
                <div class="flex items-center justify-between gap-2">
                  <h2 class="text-base font-bold text-base-content">Perlu Diganti</h2>
                  <div class="flex items-center gap-1.5">
                    <button
                      type="button"
                      class="btn btn-ghost btn-xs text-primary gap-1"
                      aria-expanded={showTalanganGuide}
                      onclick={() => (showTalanganGuide = !showTalanganGuide)}
                    >
                      <Icon name="info" size={12} />
                      <span>Cara kerja</span>
                    </button>
                    <span class="badge badge-success badge-soft badge-sm num">
                      {data.credit_members.length} orang
                    </span>
                  </div>
                </div>
                <p class="text-xs text-base-content/65">
                  Anggota yang menalangi biaya atau punya saldo lebih. Ganti balik dari <strong>Dana di Bendahara</strong>, lalu catat di sini.
                </p>

                {#if showTalanganGuide}
                  <div
                    class="rounded-xl border border-primary/25 bg-primary/5 p-3 text-xs text-base-content/85 flex flex-col gap-1.5"
                    transition:drawerReveal
                  >
                    <p class="font-semibold text-primary">Cara memecah &amp; mengganti dana talangan:</p>
                    <p>
                      1. <strong>Talangan sebelum tagihan terbit:</strong> otomatis memotong bagian patungan penalang. Kelebihannya muncul di sini sebagai saldo <strong>Perlu Diganti</strong>.
                    </p>
                    <p>
                      2. <strong>Sudah lunas di awal, lalu menalangi di jalan:</strong> klik <strong>+ Buat Sesi Biaya Tambahan</strong> di bawah. Masukkan pos belanja + penalangnya, maka kelebihannya otomatis masuk <strong>Perlu Diganti</strong> (atau memotong sisa tunggakan via FIFO).
                    </p>
                    <p>
                      3. <strong>Saat mengembalikan uang:</strong> transfer/berikan tunai dari setoran peserta lain, lalu klik <strong>Ganti</strong> (bisa dicicil atau sekaligus).
                    </p>
                  </div>
                {/if}
              </div>

              {#if data.credit_members.length === 0}
                <div class="px-4 pb-4">
                  <p class="flex items-center gap-1.5 rounded-xl bg-base-200/70 p-3 text-xs text-base-content/65">
                    <Icon name="check-circle" size={14} class="text-success shrink-0" />
                    <span>Tidak ada talangan yang perlu diganti saat ini.</span>
                  </p>
                </div>
              {:else}
                <div class="divide-y divide-base-300/70 border-t border-base-300/70">
                  {#each data.credit_members as cm (cm.member_id)}
                    {@const fronted = memberFrontedInSession(cm.member_id)}
                    {@const share = memberShareInSession(cm.member_id)}
                    <div class="px-4 py-3.5 flex flex-wrap items-center justify-between gap-2">
                      <div class="min-w-0">
                        <p class="font-semibold text-sm text-base-content">{cm.display_name}</p>
                        {#if fronted > 0}
                          <p class="text-[11px] text-base-content/65 num">
                            Talangan sesi ini {formatRupiah(fronted)}{share !== null ? ` minus Porsi ${formatRupiah(share)}` : ''}
                          </p>
                        {/if}
                        <p class="text-xs text-success font-bold num mt-0.5">
                          +{formatRupiah(cm.balance)}
                        </p>
                      </div>
                      <button
                        type="button"
                        class="btn btn-outline btn-success min-h-11 rounded-xl px-4 text-xs font-semibold"
                        onclick={() => openReimburseModal(cm)}
                      >
                        Ganti
                      </button>
                    </div>
                  {/each}
                </div>
              {/if}

              <div class="border-t border-base-300/70 bg-base-200/45 px-4 py-3 text-xs flex justify-between items-center">
                <span class="text-base-content/70">Dana di Bendahara saat ini</span>
                <strong class="num {data.treasury_balance < 0 ? 'text-warning' : 'text-base-content'}">
                  {formatRupiah(data.treasury_balance)}
                </strong>
              </div>
            </div>

            <!-- Pintasan Biaya Tambahan / Talangan di Jalan saat sesi sudah terbit -->
            <div class="pt-inset-group border-primary/30 bg-primary/5 p-4 flex flex-col gap-3">
              <div class="flex flex-col gap-1">
                <h3 class="text-sm font-bold text-base-content">
                  Ada belanjaan baru di jalan?
                </h3>
                <p class="text-xs text-base-content/75">
                  Sesi ini sudah terkunci karena tagihan telah terbit. Buat <strong>Sesi Biaya Tambahan</strong> di grup ini: peserta yang sudah lunas lalu menalangi di jalan otomatis mendapat kredit <strong>Perlu Diganti</strong>, dan yang masih punya tunggakan otomatis terpotong lewat FIFO.
                </p>
              </div>
              <button
                type="button"
                class="btn btn-primary min-h-11 rounded-xl w-full gap-1.5"
                onclick={openFollowupSessionModal}
              >
                <Icon name="plus" size={15} />
                <span>Buat Sesi Biaya Tambahan</span>
              </button>
            </div>
          </div>
        </div>

        <div class="card card-border border-warning/40 bg-base-100">
          <form class="card-body gap-2 py-4" onsubmit={cancelIssue}>
            <h3 class="text-sm font-semibold">Batalkan Tagihan (kembali ke Draf)</h3>
            <p class="text-xs text-base-content/70">
              Hanya dapat dilakukan jika belum ada pembayaran aktif pada sesi ini. Transaksi ledger &amp; alokasi FIFO otomatis dibalik.
            </p>
            <div class="flex flex-col gap-2 sm:flex-row">
              <input
                type="text"
                name="cancel_reason"
                aria-label="Alasan pembatalan tagihan"
                class="input input-sm flex-1"
                placeholder="Alasan pembatalan (wajib, mis. revisi harga lapangan)"
                bind:value={cancelReason}
                required
              />
              <button type="submit" class="btn btn-warning btn-sm" disabled={cancelling}>
                {cancelling ? 'Membatalkan…' : 'Batalkan Tagihan'}
              </button>
            </div>
          </form>
        </div>
      {/if}
    {:else if tab === 'costs'}
      {#if data.session.status === 'draft'}
        <div class="card card-border bg-base-100">
          <form class="card-body gap-3" onsubmit={addCostItem}>
            <h2 class="card-title text-base">Catat Pos Biaya Cepat</h2>
            <div class="flex flex-wrap gap-1.5">
              {#each data.suggested_categories as cat}
                <button
                  type="button"
                  class={costCat === cat ? 'btn btn-xs btn-primary' : 'btn btn-xs btn-outline'}
                  onclick={() => (costCat = cat)}
                >
                  {cat}
                </button>
              {/each}
            </div>
            <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
              <input
                type="text"
                name="cost_label"
                aria-label="Nama pos biaya"
                class="input input-sm w-full"
                placeholder={`Nama item (default: ${costCat})`}
                bind:value={costLabel}
              />
              <input
                type="number"
                name="cost_amount"
                inputmode="numeric"
                aria-label="Nominal pos biaya dalam Rupiah"
                min="0"
                step="1"
                class="input input-sm num w-full"
                placeholder="Nominal Rp (mis. 139500)"
                bind:value={costAmount}
                required
              />
            </div>

            <div class="rounded-field bg-base-200/70 p-3 text-xs">
              <button
                type="button"
                class="flex w-full items-center justify-between gap-2 text-left font-medium text-base-content"
                aria-expanded={showAdvancedCost}
                onclick={() => (showAdvancedCost = !showAdvancedCost)}
              >
                <span>Opsi lanjutan: jumlah × harga, Penalang, sebagian peserta (subset), catatan</span>
                <Icon
                  name="chevron-down"
                  size={14}
                  class={showAdvancedCost ? 'pt-chevron pt-chevron-open' : 'pt-chevron'}
                />
              </button>
              {#if showAdvancedCost}
                <div class="mt-3 flex flex-col gap-3" transition:drawerReveal>
                  <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
                    <label class="flex flex-col gap-1">
                      <span>Jumlah (qty integer ≥ 1)</span>
                      <input type="number" min="1" step="1" class="input input-xs w-full" bind:value={costQty} />
                    </label>
                    <label class="flex flex-col gap-1">
                      <span>Ditalangi oleh (Penalang)</span>
                      <select class="select select-xs w-full" bind:value={costPayer}>
                        {#each data.participants as p}
                          <option value={p.member_id}>{p.display_name}</option>
                        {/each}
                      </select>
                    </label>
                  </div>

                  <label class="flex items-center gap-2">
                    <input
                      type="checkbox"
                      class="toggle toggle-xs toggle-primary"
                      checked={costScope === 'subset'}
                      onchange={(e) => {
                        costScope = (e.currentTarget as HTMLInputElement).checked ? 'subset' : 'all';
                      }}
                    />
                    <span>Hanya untuk sebagian peserta (subset)</span>
                  </label>

                  {#if costScope === 'subset'}
                    <div class="flex flex-wrap gap-2">
                      {#each data.participants.filter((p) => p.is_billed) as p}
                        <label class="flex items-center gap-1 rounded-field border border-base-300 px-2 py-1">
                          <input
                            type="checkbox"
                            class="checkbox checkbox-xs"
                            disabled={p.custom_amount !== null}
                            checked={costSubsetIds.includes(p.member_id)}
                            onchange={() => toggleSubsetMember(p.member_id)}
                          />
                          <span class={p.custom_amount !== null ? 'line-through opacity-50' : ''}>
                            {p.display_name}{p.custom_amount !== null ? ' (Biaya Kustom)' : ''}
                          </span>
                        </label>
                      {/each}
                    </div>
                  {/if}

                  <input
                    type="text"
                    aria-label="Catatan opsional pos biaya"
                    class="input input-xs w-full"
                    placeholder="Catatan opsional (mis. DP 50% ke pengelola vila)"
                    bind:value={costNotes}
                  />
                </div>
              {/if}
            </div>

            <div class="card-actions justify-end">
              <button type="submit" class="btn btn-primary btn-sm">Simpan Pos Biaya</button>
            </div>
          </form>
        </div>
      {:else}
        <div class="rounded-box border border-primary/30 bg-primary/5 px-4 py-3 flex flex-wrap items-center justify-between gap-3 text-xs">
          <div class="flex items-start gap-2 max-w-xl">
            <Icon name="info" size={16} class="text-primary mt-0.5 shrink-0" />
            <p class="text-base-content/80">
              Pos biaya sesi ini sudah dikunci karena tagihan sudah diterbitkan. Jika ada belanjaan atau <strong>talangan baru di jalan</strong> (meski sebagian peserta sudah lunas), catat di <strong>Sesi Biaya Tambahan</strong> agar buku kas tetap rapi &amp; terhubung otomatis.
            </p>
          </div>
          <button
            type="button"
            class="btn btn-primary btn-xs gap-1"
            onclick={openFollowupSessionModal}
          >
            <Icon name="plus" size={12} />
            <span>Buat Sesi Biaya Tambahan</span>
          </button>
        </div>
      {/if}

      <div class="flex flex-wrap items-center gap-1.5">
        <button
          type="button"
          class={filterCat === 'ALL' ? 'btn btn-xs btn-neutral' : 'btn btn-xs btn-ghost'}
          onclick={() => (filterCat = 'ALL')}
        >
          Semua ({data.cost_items.length})
        </button>
        {#each Object.keys(data.category_totals) as cat}
          <button
            type="button"
            class={filterCat === cat ? 'btn btn-xs btn-neutral' : 'btn btn-xs btn-ghost'}
            onclick={() => (filterCat = cat)}
          >
            {cat}
          </button>
        {/each}
      </div>

      <div class="flex flex-col gap-2">
        {#each filteredCosts as item (item.id)}
          <div class="card card-border bg-base-100">
            <div class="card-body flex-row flex-wrap items-center justify-between gap-2 py-3">
              <div>
                <div class="flex flex-wrap items-center gap-1.5">
                  <span class="font-medium">{item.label}</span>
                  <span class="badge badge-ghost badge-xs">{item.category}</span>
                  {#if item.scope === 'subset'}
                    <span class="badge badge-info badge-soft badge-xs">Sebagian ({item.subset_member_ids.length})</span>
                  {:else}
                    <span class="badge badge-neutral badge-soft badge-xs">Semua</span>
                  {/if}
                </div>
                <p class="text-xs text-base-content/65">
                  {#if item.quantity > 1}
                    {item.quantity} × {formatRupiah(item.unit_price)} =
                  {/if}
                  <strong>{formatRupiah(item.total_amount)}</strong>
                  · Penalang: {item.paid_by_name}
                  {item.notes ? ` · ${item.notes}` : ''}
                </p>
              </div>
              {#if data.session.status === 'draft'}
                <button
                  type="button"
                  class="btn btn-xs btn-ghost text-error"
                  onclick={() => removeCostItem(item.id)}
                >
                  Hapus
                </button>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {:else if tab === 'participants'}
      {#if data.session.status === 'draft'}
        <div class="card card-border bg-base-100">
          <form class="card-body flex-row gap-2 py-3" onsubmit={addQuickGuest}>
            <input
              type="text"
              name="quick_guest_name"
              autocomplete="name"
              aria-label="Nama tamu baru"
              class="input input-sm flex-1"
              placeholder="+ Tambah tamu cepat (cukup nama)"
              bind:value={quickGuestName}
              maxlength="60"
            />
            <button type="submit" class="btn btn-primary btn-sm">Tambah Tamu</button>
          </form>
        </div>
      {/if}

      <div class="flex flex-col gap-2">
        {#each data.participants as p (p.member_id)}
          <div class="card card-border bg-base-100">
            <div class="card-body flex-row flex-wrap items-center justify-between gap-3 py-3">
              <div class="flex items-center gap-3">
                <input
                  type="checkbox"
                  class="checkbox checkbox-primary checkbox-sm"
                  disabled={data.session.status !== 'draft'}
                  checked={p.is_billed}
                  onchange={(e) =>
                    updateParticipant(p, { is_billed: (e.currentTarget as HTMLInputElement).checked })}
                  aria-label="Ikut patungan"
                />
                <div>
                  <div class="flex flex-wrap items-center gap-1.5">
                    <span class="font-medium">{p.display_name}</span>
                    {#if p.rsvp === 'yes'}
                      <span class="badge badge-success badge-soft badge-xs gap-1">
                        <Icon name="check" size={10} />
                        RSVP Ikut
                      </span>
                    {:else if p.rsvp === 'maybe'}
                      <span class="badge badge-warning badge-soft badge-xs gap-1">
                        <Icon name="clock" size={10} />
                        Ragu
                      </span>
                    {:else if p.rsvp === 'no'}
                      <span class="badge badge-error badge-soft badge-xs gap-1">
                        <Icon name="x" size={10} />
                        Tidak
                      </span>
                    {/if}
                  </div>
                  <p class="text-xs text-base-content/65">
                    Bobot: {formatWeight(p.weight_centi)}
                    {p.custom_amount !== null ? ` · Biaya Kustom: ${formatRupiah(p.custom_amount)}` : ''}
                  </p>
                </div>
              </div>

              {#if data.session.status === 'draft' && p.is_billed}
                <div class="flex flex-wrap items-center gap-2">
                  <select
                    aria-label={`Bobot porsi untuk ${p.display_name}`}
                    class="select select-xs"
                    value={p.weight_centi}
                    disabled={p.custom_amount !== null}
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
                    type="number"
                    inputmode="numeric"
                    aria-label={`Biaya kustom dalam Rupiah untuk ${p.display_name}`}
                    min="0"
                    step="1"
                    class="input input-xs num w-28"
                    placeholder="Kustom Rp"
                    value={p.custom_amount ?? ''}
                    onchange={(e) => {
                      const raw = (e.currentTarget as HTMLInputElement).value.trim();
                      updateParticipant(p, {
                        custom_amount: raw === '' ? null : Math.max(0, Number(raw)),
                      });
                    }}
                  />
                </div>
              {/if}
            </div>
          </div>
        {/each}
      </div>
    {:else if tab === 'payments'}
      <div class="card card-border bg-base-100">
        <div class="card-body gap-3">
          <div class="flex items-center justify-between gap-2">
            <h2 class="card-title text-base">Log Pemasukan &amp; Cicilan Sesi</h2>
            <span class="badge badge-neutral badge-soft badge-sm">
              Total aktif: {formatRupiah(data.payments.filter((p) => !p.reversed_by_txn_id).reduce((acc, p) => acc + p.amount, 0))}
            </span>
          </div>

          {#if data.payments.length === 0}
            <p class="text-sm text-base-content/65">
              Belum ada pembayaran yang dicatat untuk sesi ini.
            </p>
          {:else}
            <div class="flex flex-col gap-2">
              {#each data.payments as p (p.id)}
                <div class="flex flex-wrap items-center justify-between gap-2 rounded-box border border-base-300 p-3">
                  <div>
                    <div class="flex flex-wrap items-center gap-1.5">
                      <span class={p.reversed_by_txn_id ? 'font-medium line-through opacity-60' : 'font-medium'}>
                        {p.display_name} · {formatRupiah(p.amount)}
                      </span>
                      <span class="badge badge-ghost badge-xs">
                        {PAYMENT_METHOD_LABELS[p.method] ?? p.method}
                      </span>
                      {#if p.reversed_by_txn_id}
                        <span class="badge badge-error badge-soft badge-xs gap-1">
                          <Icon name="x" size={10} />
                          Dibatalkan
                        </span>
                      {:else}
                        <span class="badge badge-success badge-soft badge-xs gap-1">
                          <Icon name="check" size={10} />
                          Tercatat
                        </span>
                      {/if}
                    </div>
                    <p class="text-xs text-base-content/65">
                      {formatDateTimeId(p.paid_at)}{p.notes ? ` · ${p.notes}` : ''}
                    </p>
                  </div>
                  {#if !p.reversed_by_txn_id}
                    <button
                      type="button"
                      class="btn btn-xs btn-ghost text-error"
                      onclick={() => {
                        reversePaymentTarget = p;
                        reverseReason = '';
                      }}
                    >
                      Koreksi / Batalkan
                    </button>
                  {/if}
                </div>
              {/each}
            </div>
          {/if}
        </div>
      </div>
    {/if}
  {/if}

  <!-- Modal Catat Pembayaran / Lunas / Cicilan (PP-PAY-01) -->
  <Modal open={Boolean(payModalBill)} label="Catat pembayaran" onClose={() => (payModalBill = null)}>
    {#if payModalBill}
      <div class="flex items-start justify-between gap-2">
        <div>
          <h3 class="text-lg font-bold">
            {payModalMode === 'full' ? 'Tandai Lunas' : 'Catat Cicilan'}: {payModalBill.display_name}
          </h3>
          <p class="mt-1 text-xs text-base-content/70">
            Sisa tagihan saat ini: <strong class="num">{formatRupiah(payModalBill.remaining_due)}</strong>
          </p>
        </div>
      </div>

      <form class="mt-4 flex flex-col gap-3.5" onsubmit={submitInstallment}>
        {#if payModalMode === 'full'}
          <div class="rounded-field border border-success/30 bg-success/8 px-3.5 py-2.5 flex items-center justify-between gap-2">
            <div>
              <p class="text-xs text-base-content/70">Nominal Pelunasan Penuh</p>
              <p class="text-lg font-bold text-success num">
                {formatRupiah(payModalBill.remaining_due)}
              </p>
            </div>
            <button
              type="button"
              class="btn btn-xs btn-ghost text-primary"
              onclick={() => {
                payModalMode = 'partial';
                payAmount = String(payModalBill?.remaining_due ?? '');
              }}
            >
              Ubah jadi cicilan
            </button>
          </div>
        {:else}
          <label class="flex flex-col gap-1 text-sm">
            <div class="flex items-center justify-between">
              <span class="font-medium">Nominal Cicilan (Rp)</span>
              <button
                type="button"
                class="btn btn-xs btn-ghost text-success h-5 min-h-0 px-1.5"
                onclick={() => {
                  payModalMode = 'full';
                  payAmount = String(payModalBill?.remaining_due ?? '');
                }}
              >
                Lunasi penuh
              </button>
            </div>
            <input
              type="number"
              inputmode="numeric"
              min="1"
              max={payModalBill.remaining_due}
              step="1"
              class="input num w-full"
              bind:value={payAmount}
              required
            />
          </label>
        {/if}

        <div class="flex flex-col gap-1.5 text-sm">
          <span class="font-medium">Metode Pembayaran</span>
          <div class="grid grid-cols-2 gap-2">
            {#each (['bank_transfer', 'ewallet_qris', 'cash', 'other'] as PaymentMethod[]) as m}
              <button
                type="button"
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

        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Catatan (opsional)</span>
          <input
            type="text"
            class="input w-full"
            placeholder={payModalMode === 'full'
              ? 'Mis. Transfer BCA / Bayar tunai di lokasi'
              : 'Mis. DP tahap 1 via BCA'}
            bind:value={payNotes}
            maxlength="200"
          />
        </label>
        <div class="modal-action">
          <button type="button" class="btn btn-ghost min-h-11 rounded-xl" onclick={() => (payModalBill = null)}>
            Batal
          </button>
          <button
            type="submit"
            class={payModalMode === 'full' ? 'btn btn-success min-h-11 rounded-xl' : 'btn btn-primary min-h-11 rounded-xl'}
            disabled={paySaving}
          >
            {#if paySaving}
              Menyimpan…
            {:else if payModalMode === 'full'}
              Konfirmasi Lunas ({formatRupiah(payModalBill.remaining_due)})
            {:else}
              Simpan Cicilan
            {/if}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Modal Buat Sesi Biaya Tambahan / Talangan di Jalan -->
  <Modal open={showFollowupModal} label="Buat sesi biaya tambahan" onClose={() => (showFollowupModal = false)}>
    <h3 class="text-lg font-bold">Buat Sesi Biaya Tambahan</h3>
    <p class="mt-1 text-xs text-base-content/70">
      Cocok untuk mencatat belanjaan atau <strong>talangan di jalan</strong> setelah tagihan utama sudah terbit &amp; sebagian peserta sudah lunas. Seluruh anggota aktif grup otomatis dimasukkan ke sesi baru ini dan terhubung ke Buku Kas 3-Akun grup yang sama.
    </p>
    <form class="mt-4 flex flex-col gap-3" onsubmit={createFollowupSession}>
      <label class="flex flex-col gap-1 text-sm">
        <span class="font-medium">Judul Sesi Tambahan</span>
        <input
          type="text"
          class="input w-full"
          placeholder="Mis. Biaya di Jalan & Konsumsi Vila"
          bind:value={followupTitle}
          maxlength="80"
          required
        />
      </label>
      <div class="modal-action">
        <button type="button" class="btn btn-ghost" onclick={() => (showFollowupModal = false)}>
          Batal
        </button>
        <button type="submit" class="btn btn-primary" disabled={creatingFollowup}>
          {creatingFollowup ? 'Membuat…' : 'Buat & Input Biaya'}
        </button>
      </div>
    </form>
  </Modal>

  <!-- Modal Catat Penggantian Penalang (PP-PAY-03) -->
  <Modal open={Boolean(reimbMember)} label="Catat penggantian" onClose={() => (reimbMember = null)}>
    {#if reimbMember}
      <h3 class="text-lg font-bold">Catat Penggantian: {reimbMember.display_name}</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Saldo kredit / talangan tersedia: <strong class="num text-success">{formatRupiah(reimbMember.balance)}</strong>.
        Penggantian tetap dapat dicatat meskipun belum semua anggota melunasi tagihan.
      </p>
      <form class="mt-4 flex flex-col gap-3" onsubmit={submitReimbursement}>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Nominal Penggantian (Rp)</span>
          <input
            type="number"
            inputmode="numeric"
            min="1"
            max={reimbMember.balance}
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
          <button type="button" class="btn btn-ghost" onclick={() => (reimbMember = null)}>
            Batal
          </button>
          <button type="submit" class="btn btn-success" disabled={reimbSaving}>
            {reimbSaving ? 'Menyimpan…' : 'Simpan Penggantian'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Modal Koreksi / Batalkan Pembayaran (PP-PAY-02 / PP-LDG-02) -->
  <Modal open={Boolean(reversePaymentTarget)} label="Batalkan pembayaran" onClose={() => (reversePaymentTarget = null)}>
    {#if reversePaymentTarget}
      <h3 class="text-lg font-bold">Koreksi / Batalkan Pembayaran</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Membatalkan pembayaran <strong>{reversePaymentTarget.display_name}</strong> sebesar
        <strong class="num">{formatRupiah(reversePaymentTarget.amount)}</strong> akan membuat entri koreksi (reversal) di buku kas dan memulihkan sisa tagihan.
      </p>
      <form class="mt-4 flex flex-col gap-3" onsubmit={submitReversePayment}>
        <label class="flex flex-col gap-1 text-sm">
          <span class="font-medium">Alasan Koreksi (wajib)</span>
          <input
            type="text"
            class="input w-full"
            placeholder="Mis. Salah nominal atau transfer gagal masuk"
            bind:value={reverseReason}
            maxlength="200"
            required
          />
        </label>
        <div class="modal-action">
          <button type="button" class="btn btn-ghost" onclick={() => (reversePaymentTarget = null)}>
            Tutup
          </button>
          <button type="submit" class="btn btn-error" disabled={reversing}>
            {reversing ? 'Memproses…' : 'Batalkan Pembayaran'}
          </button>
        </div>
      </form>
    {/if}
  </Modal>

  <!-- Modal Pratinjau & Unduh/Bagikan Kartu Ringkasan PNG (PP-SHR-03) -->
  <Modal open={Boolean(pngModal)} label="Kartu Ringkasan PNG" boxClass="max-w-xl" onClose={() => (pngModal = null)}>
    {#if pngModal}
      <h3 class="text-lg font-bold">Kartu Ringkasan Sesi (PNG 1080px, Bebas PII)</h3>
      <p class="mt-1 text-xs text-base-content/70">
        Dirender langsung di browser (0 CPU server). Siap dibagikan ke grup WhatsApp.
      </p>
      <div class="mt-3 max-h-96 overflow-y-auto rounded-box border border-base-300 bg-base-200/40 p-2">
        <img src={pngModal.dataUrl} alt="Pratinjau kartu ringkasan patungan" class="w-full rounded-box" />
      </div>
      <div class="modal-action flex-wrap">
        <button
          type="button"
          class="btn btn-outline btn-sm gap-1.5"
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
        <button type="button" class="btn btn-primary btn-sm gap-1.5" onclick={handleSharePng}>
          <Icon name="share" size={14} />
          <span>Bagikan PNG</span>
        </button>
        <button type="button" class="btn btn-ghost btn-sm" onclick={() => (pngModal = null)}>
          Tutup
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
