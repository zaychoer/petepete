export interface ApiErrorBody {
  code: string;
  message: string;
  details?: Record<string, unknown>;
}

export interface ApiEnvelope<T> {
  data: T | null;
  error: ApiErrorBody | null;
}

export interface MeProfile {
  id: string;
  email: string | null;
  display_name: string;
  active_group_count: number;
  billed_session_count: number;
  is_admin?: boolean;
}

export interface AdminQuotaSettings {
  free_max_active_groups: number;
  free_max_active_schedules: number;
  free_max_participants_per_session: number;
  pro_max_participants_per_session: number;
}

export interface AdminSettingsPayload {
  settings: AdminQuotaSettings;
  defaults: AdminQuotaSettings;
  updated_at: string | null;
  summary: {
    total_users: number;
    total_groups: number;
    active_groups: number;
    pro_groups: number;
    free_groups: number;
  };
}

export interface AdminHostItem {
  id: string;
  email: string | null;
  display_name: string;
  created_at: string;
  active_group_count: number;
  pro_group_count: number;
  total_group_count: number;
}

export interface AdminGroupItem {
  id: string;
  name: string;
  template: string;
  status: 'active' | 'archived';
  plan: 'free' | 'pro';
  created_at: string;
  host_user_id: string | null;
  host_name: string | null;
  host_email: string | null;
  session_count: number;
  active_schedules_count: number;
}

export interface AdminOverviewPayload {
  hosts: AdminHostItem[];
  groups: AdminGroupItem[];
}

export interface GroupTemplatePreset {
  id: string;
  label: string;
  default_mode: 'recurring' | 'one_off';
  default_rounding_unit: number;
  categories: string[];
}

export interface PaymentAccountInfo {
  label: string;
  number: string;
  holder: string;
}

export interface PaymentInstructions {
  accounts: PaymentAccountInfo[];
  host_wa_opt_in: string | null;
  note: string | null;
}

export interface GroupSummary {
  id: string;
  name: string;
  template: string;
  status: 'active' | 'archived';
  rounding_unit: number;
  payment_instructions: PaymentInstructions | null;
  share_token: string;
  plan: 'free' | 'pro';
  suggested_categories: string[];
  created_at: string;
}

export interface DashboardTotals {
  kas_balance: number;
  treasury_balance: number;
  total_to_reimburse: number;
  total_open_bills: number;
  open_bills_count: number;
  active_groups_count: number;
  archived_groups_count: number;
  overdue_reminders_count: number;
}

export interface DashboardGroupSummary extends GroupSummary {
  member_count: number;
  active_schedules_count: number;
  open_bills_count: number;
  open_bills_remaining: number;
  kas_balance: number;
  treasury_balance: number;
  total_to_reimburse: number;
}

export interface CrossGroupOverdueReminder {
  bill_id: string;
  group_id: string;
  group_name: string;
  session_id: string;
  session_title: string;
  member_id: string;
  display_name: string;
  phone: string | null;
  remaining_due: number;
  status: string;
  bill_token: string;
  issued_at: string;
  hours_overdue: number;
}

export interface CrossGroupActivityItem {
  id: string;
  group_id: string;
  group_name: string;
  kind:
    | 'session_issue'
    | 'session_revision'
    | 'bill_payment'
    | 'reimbursement'
    | 'kas_income'
    | 'kas_expense'
    | 'reversal';
  ref_type: string | null;
  ref_id: string | null;
  is_reversed: boolean;
  reason: string | null;
  summary_text: string;
  kas_delta: number;
  amount_display: number;
  direction: 'in' | 'out' | 'neutral';
  created_at: string;
}

export interface DashboardPayload {
  totals: DashboardTotals;
  groups: DashboardGroupSummary[];
  recent_activity: CrossGroupActivityItem[];
  overdue_reminders: CrossGroupOverdueReminder[];
}

export interface ActivityPagePayload {
  items: CrossGroupActivityItem[];
  next_cursor: string | null;
}

export interface CreateGroupResponse {
  group: GroupSummary;
  initial_session_id: string | null;
  initial_schedule_id: string | null;
}

export interface MemberItem {
  id: string;
  group_id: string;
  user_id: string | null;
  display_name: string;
  phone: string | null;
  role: 'host' | 'member' | 'guest';
  default_weight_centi: number;
  is_active: number;
  created_at: string;
}

export interface CostTemplateItem {
  category: string;
  label: string;
  quantity: number;
  unit_price: number;
}

export interface ScheduleItem {
  id: string;
  group_id: string;
  name: string;
  rrule: string;
  default_start_time: string;
  cost_template: CostTemplateItem[];
  lead_days: number;
  active: boolean;
  created_at: string;
}

export interface SessionListItem {
  id: string;
  group_id: string;
  schedule_id: string | null;
  title: string;
  starts_at: string;
  ends_at: string | null;
  target_budget: number | null;
  status: 'draft' | 'billed' | 'settled';
  rsvp_token: string;
  total_cost: number;
  billed_count: number;
  paid_count: number;
  revision_count?: number;
  last_revised_at?: string | null;
  created_at: string;
}

export interface CostItemDetail {
  id: string;
  category: string;
  label: string;
  quantity: number;
  unit_price: number;
  total_amount: number;
  paid_by_member_id: string;
  paid_by_name: string;
  scope: 'all' | 'subset';
  subset_member_ids: string[];
  notes: string | null;
}

export interface SessionParticipantDetail {
  member_id: string;
  display_name: string;
  role: 'host' | 'member' | 'guest';
  rsvp: 'none' | 'yes' | 'no' | 'maybe';
  is_billed: boolean;
  weight_centi: number;
  custom_amount: number | null;
  prior_balance: number;
}

export interface BillItem {
  id: string;
  session_id: string;
  member_id: string;
  display_name: string;
  phone: string | null;
  share: number;
  credit_applied: number;
  amount_due: number;
  paid_amount: number;
  fifo_credit_applied: number;
  remaining_due: number;
  status: 'unpaid' | 'partial' | 'paid' | 'void';
  bill_token: string;
  created_at: string;
}

export type PaymentMethod = 'bank_transfer' | 'cash' | 'ewallet_qris' | 'other';

export const PAYMENT_METHOD_LABELS: Record<PaymentMethod, string> = {
  bank_transfer: 'Transfer Bank',
  cash: 'Tunai',
  ewallet_qris: 'E-Wallet / QRIS',
  other: 'Lainnya',
};

export interface SessionPaymentItem {
  id: string;
  bill_id: string;
  member_id: string;
  display_name: string;
  amount: number;
  method: PaymentMethod;
  source: 'manual' | 'gateway';
  paid_at: string;
  notes: string | null;
  ledger_txn_id: string;
  reversed_by_txn_id: string | null;
  created_at: string;
}

export interface CreditMemberSummary {
  member_id: string;
  display_name: string;
  role: string;
  balance: number;
}

export interface PreviewParticipantResult {
  member_id: string;
  is_billed: boolean;
  is_custom: boolean;
  share: number;
  talangan_in_session: number;
  prior_balance: number;
  credit_applied: number;
  amount_due: number;
  projected_balance: number;
  session_excess_talangan: number;
}

export interface SessionPreviewResult {
  total_cost: number;
  total_billed_shares: number;
  kas_delta: number;
  category_totals: Record<string, number>;
  participants: PreviewParticipantResult[];
}

export interface SessionRevisionSummary {
  id: string;
  revision_no: number;
  reason: string;
  ledger_txn_id: string | null;
  prev_total_cost: number;
  new_total_cost: number;
  kas_delta_change: number;
  created_at: string;
}

export interface RevisionMemberDiff {
  member_id: string;
  display_name: string;
  prev_is_billed: boolean;
  new_is_billed: boolean;
  prev_share: number;
  new_share: number;
  prev_talangan: number;
  new_talangan: number;
  paid_amount: number;
  prev_remaining_due: number;
  new_remaining_due: number;
  prev_status: 'unpaid' | 'partial' | 'paid' | 'void' | null;
  new_status: 'unpaid' | 'partial' | 'paid' | 'void' | null;
  ledger_delta: number;
  projected_balance: number;
}

export interface RevisionPreviewPayload {
  valid: boolean;
  validation_error: string | null;
  kas_negative_blocked: boolean;
  summary: {
    prev_total_cost: number;
    new_total_cost: number;
    prev_kas_delta: number;
    new_kas_delta: number;
    delta_kas: number;
    has_ledger_changes: boolean;
    next_session_status: 'billed' | 'settled';
  } | null;
  member_diffs: RevisionMemberDiff[];
  warnings: {
    over_reimbursed: Array<{
      member_id: string;
      display_name: string;
      total_reimbursed: number;
      projected_balance: number;
    }>;
    prior_credit_consumed: Array<{
      member_id: string;
      display_name: string;
      session_title: string;
      credit_applied: number;
    }>;
    fifo_impacted_sessions: string[];
  };
}

export interface SessionWorkspacePayload {
  session: {
    id: string;
    group_id: string;
    group_name: string;
    group_plan: 'free' | 'pro';
    group_status?: 'active' | 'archived';
    group_share_token: string;
    rounding_unit: number;
    schedule_id: string | null;
    title: string;
    starts_at: string;
    ends_at: string | null;
    target_budget: number | null;
    status: 'draft' | 'billed' | 'settled';
    rsvp_token: string;
    rsvp_version: number;
    issued_txn_id: string | null;
    revision_count?: number;
    last_revised_at?: string | null;
    created_at: string;
  };
  host_member_id: string;
  suggested_categories: string[];
  total_cost: number;
  category_totals: Record<string, number>;
  kas_balance: number;
  treasury_balance: number;
  cost_items: CostItemDetail[];
  participants: SessionParticipantDetail[];
  bills: BillItem[];
  payments: SessionPaymentItem[];
  credit_members: CreditMemberSummary[];
  revisions?: SessionRevisionSummary[];
  preview: {
    valid: boolean;
    result: SessionPreviewResult | null;
    error: string | null;
  } | null;
}

export interface MemberBalanceSummary {
  member_id: string;
  display_name: string;
  role: string;
  is_active: boolean;
  balance: number;
  open_bills_count: number;
  open_bills_remaining: number;
}

export interface GroupBalancesPayload {
  kas_balance: number;
  treasury_balance: number;
  raw_holding_balance: number;
  total_to_reimburse: number;
  total_open_bills: number;
  members: MemberBalanceSummary[];
}

export interface LedgerEntryItem {
  id: string;
  account: string;
  account_label: string;
  amount: number;
}

export interface LedgerTxnItem {
  id: string;
  kind:
    | 'session_issue'
    | 'session_revision'
    | 'bill_payment'
    | 'reimbursement'
    | 'kas_income'
    | 'kas_expense'
    | 'reversal';
  ref_type: string | null;
  ref_id: string | null;
  reverses_txn_id: string | null;
  reversed_by_txn_id: string | null;
  is_reversed: boolean;
  can_reverse: boolean;
  reason: string | null;
  summary_text: string;
  created_at: string;
  entries: LedgerEntryItem[];
}

export interface LedgerHistoryPayload {
  items: LedgerTxnItem[];
  next_cursor: string | null;
}

export interface PublicBillRevisionItem {
  revision_no: number;
  reason: string;
  created_at: string;
  prev_is_billed: boolean;
  new_is_billed: boolean;
  prev_share: number;
  new_share: number;
  share_delta: number;
  prev_talangan: number;
  new_talangan: number;
  prev_status: 'unpaid' | 'partial' | 'paid' | 'void' | null;
  new_status: 'unpaid' | 'partial' | 'paid' | 'void' | null;
}

export interface PublicBillPayload {
  group_name: string;
  rounding_unit: number;
  session_title: string;
  starts_at: string;
  ends_at: string | null;
  session_status: 'draft' | 'billed' | 'settled';
  revision_count?: number;
  last_revised_at?: string | null;
  latest_revision?: PublicBillRevisionItem | null;
  revision_history?: PublicBillRevisionItem[];
  member_credit_balance?: number;
  total_session_cost: number;
  bill: {
    id: string;
    display_name: string;
    share: number;
    credit_applied: number;
    amount_due: number;
    paid_amount: number;
    fifo_credit_applied: number;
    remaining_due: number;
    status: 'unpaid' | 'partial' | 'paid' | 'void';
    is_custom: boolean;
    weight_centi: number;
  };
  cost_items: Array<{
    id: string;
    category: string;
    label: string;
    quantity: number;
    unit_price: number;
    total_amount: number;
    paid_by_name: string;
    scope: 'all' | 'subset';
    notes: string | null;
  }>;
  payments: Array<{
    id: string;
    amount: number;
    method: PaymentMethod;
    paid_at: string;
    notes: string | null;
  }>;
  payment_instructions: PaymentInstructions | null;
}

export interface PublicShareSession {
  id: string;
  title: string;
  starts_at: string;
  ends_at: string | null;
  target_budget: number | null;
  status: 'draft' | 'billed' | 'settled';
  revision_count?: number;
  last_revised_at?: string | null;
  revisions?: Array<{
    revision_no: number;
    reason: string;
    prev_total_cost: number;
    new_total_cost: number;
    created_at: string;
  }>;
  total_cost: number;
  category_totals: Record<string, number>;
  billed_count: number;
  paid_count: number;
  cost_items: Array<{
    id: string;
    category: string;
    label: string;
    quantity: number;
    unit_price: number;
    total_amount: number;
    paid_by_name: string;
    scope: 'all' | 'subset';
  }>;
  bills: Array<{
    id: string;
    member_id: string;
    display_name: string;
    share: number;
    credit_applied: number;
    amount_due: number;
    paid_amount: number;
    fifo_credit_applied: number;
    remaining_due: number;
    status: 'unpaid' | 'partial' | 'paid' | 'void';
    bill_token: string;
  }>;
}

export interface PublicSharePayload {
  group: {
    name: string;
    template: string;
    rounding_unit: number;
    payment_instructions: PaymentInstructions | null;
  };
  balances: {
    kas_balance: number;
    treasury_balance: number;
    total_to_reimburse: number;
    total_open_bills: number;
    members: MemberBalanceSummary[];
  };
  sessions: PublicShareSession[];
  ledger: LedgerTxnItem[];
}

export interface OverdueBillReminder {
  bill_id: string;
  session_id: string;
  session_title: string;
  member_id: string;
  display_name: string;
  phone: string | null;
  remaining_due: number;
  status: 'unpaid' | 'partial';
  bill_token: string;
  issued_at: string;
  hours_overdue: number;
}

export interface GroupMetricsPayload {
  plan: 'free' | 'pro';
  metrics: {
    median_create_to_issue_minutes: number | null;
    issued_sessions_count: number;
    total_issued_bills: number;
    median_hours_to_paid: number | null;
    paid_bills_measured: number;
    public_views_total: number;
    public_views_by_kind: {
      share: number;
      rsvp: number;
      bill: number;
    };
    public_access_ratio: number;
  };
  quota: {
    active_groups: number;
    max_active_groups: number | null;
    active_schedules: number;
    max_active_schedules: number | null;
    max_participants_per_session: number;
  };
}

export interface PublicRsvpPayload {
  group_name: string;
  session_title: string;
  starts_at: string;
  ends_at: string | null;
  status: 'draft' | 'billed' | 'settled';
  read_only: boolean;
  members: Array<{
    member_id: string;
    display_name: string;
    role: string;
    rsvp: 'none' | 'yes' | 'no' | 'maybe';
  }>;
}

export class ApiClientError extends Error {
  code: string;
  status: number;
  details?: Record<string, unknown>;

  constructor(status: number, body: ApiErrorBody) {
    super(body.message);
    this.code = body.code;
    this.status = status;
    this.details = body.details;
  }
}

export async function apiRequest<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(path, {
    ...init,
    credentials: 'same-origin',
    cache: 'no-store',
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  });

  const payload = (await res.json()) as ApiEnvelope<T>;
  if (!res.ok || payload.error) {
    throw new ApiClientError(
      res.status,
      payload.error ?? {
        code: 'HTTP_ERROR',
        message: 'Terjadi kesalahan saat menghubungi server.',
      },
    );
  }
  return payload.data as T;
}

/**
 * Mendeteksi embedded in-app browser (WhatsApp Android, Instagram, Facebook, TikTok, Line)
 * di mana Google OAuth diblokir dengan Error 403 disallowed_useragent (ADR-0006).
 */
export function isEmbeddedWebView(userAgent?: string): boolean {
  const ua = userAgent ?? (typeof navigator !== 'undefined' ? navigator.userAgent : '');
  return /\bwv\b|FBAN|FBAV|Instagram|Line\/|MicroMessenger|BytedanceWebview|Musical_ly|TikTok|WhatsApp/i.test(
    ua,
  );
}

export function formatWeight(weightCenti: number): string {
  const val = weightCenti / 100;
  return `${val.toLocaleString('id-ID', { maximumFractionDigits: 2 })}×`;
}

export function formatRupiah(amount: number): string {
  const sign = amount < 0 ? '-' : '';
  return `${sign}Rp ${Math.abs(amount).toLocaleString('id-ID')}`;
}

/**
 * Memformat input nominal Rupiah dengan pemisah ribuan titik (`.`), mis. `"1500000"` -> `"1.500.000"`.
 * Mengabaikan karakter non-digit, membatasi maksimal 12 digit, dan menghilangkan nol di depan
 * (tetap mempertahankan `"0"` tunggal bila pengguna mengetik nol).
 */
export function formatRupiahInput(val: string | number | null | undefined): string {
  if (val === null || val === undefined) return '';
  const raw =
    typeof val === 'number'
      ? Number.isFinite(val)
        ? String(Math.max(0, Math.trunc(val)))
        : ''
      : val;
  const digits = raw.replace(/\D/g, '').slice(0, 12);
  if (!digits) return '';
  const normalized = digits.replace(/^0+(?=\d)/, '');
  return normalized.replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

/**
 * Menerapkan pemformatan ribuan bertitik pada `<input>` sambil menjaga posisi kursor (caret)
 * agar nyaman dipakai saat menyisipkan atau menghapus digit di tengah nominal.
 */
export function applyRupiahInput(el: HTMLInputElement): string {
  const raw = el.value;
  const selStart = el.selectionStart ?? raw.length;
  const digitsBeforeCaret = raw.slice(0, selStart).replace(/\D/g, '').length;
  const formatted = formatRupiahInput(raw);

  if (el.value !== formatted) {
    el.value = formatted;
  }

  let nextCaret = formatted.length;
  if (digitsBeforeCaret === 0) {
    nextCaret = 0;
  } else {
    let seenDigits = 0;
    for (let i = 0; i < formatted.length; i++) {
      if (formatted[i] >= '0' && formatted[i] <= '9') {
        seenDigits++;
        if (seenDigits === digitsBeforeCaret) {
          nextCaret = i + 1;
          break;
        }
      }
    }
  }

  if (typeof document !== 'undefined' && document.activeElement === el) {
    try {
      el.setSelectionRange(nextCaret, nextCaret);
    } catch {
      // Abaikan bila browser tidak mendukung selectionRange pada input ini
    }
  }

  return formatted;
}

/**
 * Mengurai nilai input nominal Rupiah dengan aman, baik berupa `string` bertitik maupun `number | null`.
 */
export function parseRupiahInput(val: string | number | null | undefined): number | null {
  if (val === null || val === undefined) return null;
  if (typeof val === 'number') {
    return Number.isFinite(val) ? Math.trunc(val) : null;
  }
  const digits = val.replace(/\D/g, '');
  if (!digits) return null;
  const num = Number(digits);
  return Number.isFinite(num) ? Math.trunc(num) : null;
}

export function formatDateId(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleDateString('id-ID', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  });
}

export function formatTimeId(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  return new Intl.DateTimeFormat('id-ID', {
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  }).format(d);
}

export function formatSessionScheduleId(startsAt: string, endsAt: string | null): string {
  const start = new Date(startsAt);
  if (Number.isNaN(start.getTime())) return startsAt;
  const dayFmt = new Intl.DateTimeFormat('id-ID', {
    weekday: 'short',
    day: 'numeric',
    month: 'short',
    year: 'numeric',
  });
  const startDate = dayFmt.format(start);
  const startTime = formatTimeId(startsAt);
  if (!endsAt) return `${startDate} · ${startTime}`;
  const end = new Date(endsAt);
  if (Number.isNaN(end.getTime())) return `${startDate} · ${startTime}`;
  const endDate = dayFmt.format(end);
  const endTime = formatTimeId(endsAt);
  if (startDate === endDate) {
    return startTime === endTime
      ? `${startDate} · ${startTime}`
      : `${startDate} · ${startTime} - ${endTime}`;
  }
  return `${startDate}, ${startTime} - ${endDate}, ${endTime}`;
}

export function toLocalDateInput(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const y = d.getFullYear();
  const m = String(d.getMonth() + 1).padStart(2, '0');
  const day = String(d.getDate()).padStart(2, '0');
  return `${y}-${m}-${day}`;
}

export function toLocalTimeInput(iso: string | null | undefined): string {
  if (!iso) return '';
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return '';
  const h = String(d.getHours()).padStart(2, '0');
  const min = String(d.getMinutes()).padStart(2, '0');
  return `${h}:${min}`;
}

export function combineLocalDateTimeToIso(
  dateStr: string,
  timeStr?: string | null,
): string | null {
  const dateMatch = /^(\d{4})-(\d{2})-(\d{2})$/.exec(dateStr.trim());
  if (!dateMatch) return null;
  const year = Number(dateMatch[1]);
  const month = Number(dateMatch[2]);
  const day = Number(dateMatch[3]);

  let hour = 19;
  let minute = 0;
  const cleanTime = (timeStr ?? '').trim();
  if (cleanTime) {
    const timeMatch = /^(\d{1,2}):(\d{2})$/.exec(cleanTime);
    if (!timeMatch) return null;
    hour = Number(timeMatch[1]);
    minute = Number(timeMatch[2]);
    if (hour < 0 || hour > 23 || minute < 0 || minute > 59) return null;
  }

  const dt = new Date(year, month - 1, day, hour, minute, 0, 0);
  if (
    Number.isNaN(dt.getTime()) ||
    dt.getFullYear() !== year ||
    dt.getMonth() !== month - 1 ||
    dt.getDate() !== day
  ) {
    return null;
  }
  return dt.toISOString();
}

export function formatDateTimeId(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString('id-ID', {
    day: 'numeric',
    month: 'short',
    year: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
  });
}

export async function apiRequestWithEtag<T>(
  path: string,
  etag: string | null,
): Promise<{ status: 200; data: T; etag: string | null } | { status: 304 }> {
  const headers: Record<string, string> = {};
  if (etag) headers['If-None-Match'] = etag;
  const res = await fetch(path, {
    credentials: 'same-origin',
    cache: 'no-store',
    headers,
  });
  if (res.status === 304) {
    return { status: 304 };
  }
  const payload = (await res.json()) as ApiEnvelope<T>;
  if (!res.ok || payload.error) {
    throw new ApiClientError(
      res.status,
      payload.error ?? {
        code: 'HTTP_ERROR',
        message: 'Terjadi kesalahan saat menghubungi server.',
      },
    );
  }
  return {
    status: 200,
    data: payload.data as T,
    etag: res.headers.get('ETag'),
  };
}

export function newIdempotencyKey(): string {
  if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
    return crypto.randomUUID();
  }
  return `idem_${Date.now()}_${Math.random().toString(36).slice(2, 12)}`;
}
