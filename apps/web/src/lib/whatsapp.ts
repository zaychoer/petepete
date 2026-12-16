//! Generator pesan WhatsApp & tautan `wa.me` berbahasa Indonesia santai (`PP-SHR-01`, `PP-SHR-02`).

import {
  formatDateId,
  formatRupiah,
  type OverdueBillReminder,
  type SessionWorkspacePayload,
} from './api';

export function normalizeWaPhone(phone?: string | null): string {
  const digits = phone?.replace(/\D/g, '') ?? '';
  if (!digits) return '';
  if (digits.startsWith('0062')) return `62${digits.slice(4)}`;
  if (digits.startsWith('0')) return `62${digits.slice(1)}`;
  return digits;
}

export function buildWaUrl(text: string, phone?: string | null): string {
  const encoded = encodeURIComponent(text);
  const cleanPhone = normalizeWaPhone(phone);
  return cleanPhone ? `https://wa.me/${cleanPhone}?text=${encoded}` : `https://wa.me/?text=${encoded}`;
}

export function buildShareGroupMessage(groupName: string, shareUrl: string): string {
  return [
    `Halo teman-teman *${groupName}* 👋`,
    '',
    'Cek ringkasan patungan, status tagihan, dan buku kas grup kita secara transparan di sini (tanpa perlu login):',
    shareUrl,
  ].join('\n');
}

export function buildRsvpMessage(
  groupName: string,
  sessionTitle: string,
  startsAt: string,
  endsAt: string | null,
  rsvpUrl: string,
): string {
  const dateLabel = endsAt ? `${formatDateId(startsAt)} – ${formatDateId(endsAt)}` : formatDateId(startsAt);
  return [
    `Halo *${groupName}*! 🙌`,
    `Yuk konfirmasi kehadiran untuk *${sessionTitle}* (${dateLabel}).`,
    '',
    'Isi RSVP lewat tautan ini ya (cukup pilih nama, tanpa login):',
    rsvpUrl,
  ].join('\n');
}

export function buildPersonalBillMessage(
  groupName: string,
  sessionTitle: string,
  displayName: string,
  remainingDue: number,
  billUrl: string,
): string {
  return [
    `Halo ${displayName} 👋`,
    `Ini rincian patungan *${sessionTitle}* (${groupName}).`,
    `Sisa tagihan: *${formatRupiah(remainingDue)}*`,
    '',
    'Cek rincian pos biaya & nomor rekening transfer di sini ya:',
    billUrl,
  ].join('\n');
}

export function buildBulkSessionBillsMessage(
  data: SessionWorkspacePayload,
  origin: string,
): string {
  const dateLabel = data.session.ends_at
    ? `${formatDateId(data.session.starts_at)} – ${formatDateId(data.session.ends_at)}`
    : formatDateId(data.session.starts_at);
  const paidCount = data.bills.filter((b) => b.status === 'paid').length;
  const shareUrl = `${origin}/share/${data.session.group_share_token}`;

  const lines: string[] = [
    `*Rekap Patungan: ${data.session.title}*`,
    `${data.session.group_name} · ${dateLabel}`,
    `Total biaya: *${formatRupiah(data.total_cost)}* · Lunas ${paidCount}/${data.bills.length}`,
  ];

  if (data.session.target_budget && data.session.target_budget > 0) {
    lines.push(
      `Target budget: ${formatRupiah(data.session.target_budget)} (Sisa: ${formatRupiah(data.session.target_budget - data.total_cost)})`,
    );
  }

  lines.push('');
  lines.push('*Status Tagihan:*');
  for (const b of data.bills) {
    if (b.status === 'paid') {
      lines.push(`• ${b.display_name}: ✅ Lunas`);
    } else if (b.status === 'partial') {
      lines.push(`• ${b.display_name}: ⏳ Cicilan (sisa *${formatRupiah(b.remaining_due)}*)`);
    } else {
      lines.push(`• ${b.display_name}: ⏳ *${formatRupiah(b.remaining_due)}*`);
    }
  }

  lines.push('');
  lines.push(`Saldo Kas Grup: *${formatRupiah(data.kas_balance)}*`);
  lines.push(`Cek rincian lengkap & rekening transfer (tanpa login):`);
  lines.push(shareUrl);

  return lines.join('\n');
}

export function buildOverdueGroupReminderMessage(
  groupName: string,
  reminders: OverdueBillReminder[],
  shareUrl: string,
): string {
  const lines: string[] = [
    `Halo teman-teman *${groupName}* 👋`,
    'Pengingat santai untuk tagihan patungan yang masih terbuka ya:',
    '',
  ];
  for (const r of reminders) {
    lines.push(`• ${r.display_name} (${r.session_title}): *${formatRupiah(r.remaining_due)}*`);
  }
  lines.push('');
  lines.push('Cek rincian & nomor rekening di tautan grup:');
  lines.push(shareUrl);
  return lines.join('\n');
}
