//! Generator pesan WhatsApp & tautan `wa.me` berbahasa Indonesia santai (`PP-SHR-01`, `PP-SHR-02`).

import {
  formatDateId,
  formatRupiah,
  formatSessionScheduleId,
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
  const dateLabel = formatSessionScheduleId(startsAt, endsAt);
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
  revision?: {
    revisionNo: number;
    reason?: string | null;
    paidAmount?: number;
  } | null,
): string {
  const lines = [`Halo ${displayName} 👋`];
  if (revision && revision.revisionNo > 0) {
    lines.push(
      `Ada pembaruan tagihan *${sessionTitle}* (${groupName}) pada *Revisi #${revision.revisionNo}*.`,
    );
    if (revision.reason) {
      lines.push(`Alasan: ${revision.reason}`);
    }
    if (revision.paidAmount && revision.paidAmount > 0) {
      lines.push(`Sudah kamu bayar sebelumnya: ${formatRupiah(revision.paidAmount)}`);
    }
    lines.push(`Sisa tagihan terbaru: *${formatRupiah(remainingDue)}*`);
  } else {
    lines.push(`Ini rincian patungan *${sessionTitle}* (${groupName}).`);
    lines.push(`Sisa tagihan: *${formatRupiah(remainingDue)}*`);
  }
  lines.push('');
  lines.push('Cek rincian pos biaya & nomor rekening transfer di sini ya:');
  lines.push(billUrl);
  return lines.join('\n');
}

export function buildBulkSessionBillsMessage(
  data: SessionWorkspacePayload,
  origin: string,
): string {
  const dateLabel = data.session.ends_at
    ? `${formatDateId(data.session.starts_at)} - ${formatDateId(data.session.ends_at)}`
    : formatDateId(data.session.starts_at);
  const activeBills = data.bills.filter((b) => b.status !== 'void');
  const paidCount = activeBills.filter((b) => b.status === 'paid').length;
  const totalBilledShares = activeBills.reduce((sum, b) => sum + b.share, 0);
  const sessionKasDelta = totalBilledShares - data.total_cost;
  const revCount = data.session.revision_count ?? 0;
  const shareUrl = `${origin}/share/${data.session.group_share_token}`;

  const lines: string[] = [
    revCount > 0
      ? `*Rekap Patungan: ${data.session.title} (Revisi #${revCount})*`
      : `*Rekap Patungan: ${data.session.title}*`,
    `${data.session.group_name} · ${dateLabel}`,
    `Total biaya: *${formatRupiah(data.total_cost)}* · Lunas ${paidCount}/${activeBills.length}`,
  ];
  if (sessionKasDelta > 0) {
    lines.push(`Kelebihan masuk Kas Grup: *+${formatRupiah(sessionKasDelta)}*`);
  } else if (sessionKasDelta < 0) {
    lines.push(`Kekurangan sesi (ditutup Kas Grup): *-${formatRupiah(Math.abs(sessionKasDelta))}*`);
  }

  if (data.session.target_budget && data.session.target_budget > 0) {
    lines.push(
      `Target budget: ${formatRupiah(data.session.target_budget)} (Sisa: ${formatRupiah(data.session.target_budget - data.total_cost)})`,
    );
  }

  lines.push('');
  lines.push('*Status Tagihan:*');
  for (const b of activeBills) {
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

export function buildRevisionUpdateGroupMessage(
  data: SessionWorkspacePayload,
  origin: string,
  overrideRevision?: { revisionNo: number; reason: string } | null,
): string {
  const latestRev = data.revisions && data.revisions.length > 0 ? data.revisions[0] : null;
  const revisionNo = overrideRevision?.revisionNo ?? latestRev?.revision_no ?? data.session.revision_count ?? 1;
  const reason = overrideRevision?.reason ?? latestRev?.reason ?? 'Pembaruan data tagihan';
  const activeBills = data.bills.filter((b) => b.status !== 'void');
  const paidCount = activeBills.filter((b) => b.status === 'paid').length;
  const shareUrl = `${origin}/share/${data.session.group_share_token}`;

  const lines: string[] = [
    `Halo teman-teman *${data.session.group_name}* 👋`,
    `Tagihan *${data.session.title}* baru diperbarui (*Revisi #${revisionNo}*).`,
    `Alasan: ${reason}`,
    `Total biaya terbaru: *${formatRupiah(data.total_cost)}* · Lunas ${paidCount}/${activeBills.length}`,
    '',
    '*Status Tagihan Terbaru:*',
  ];

  for (const b of activeBills) {
    if (b.status === 'paid') {
      lines.push(`• ${b.display_name}: ✅ Lunas`);
    } else if (b.status === 'partial') {
      lines.push(`• ${b.display_name}: ⏳ Sisa *${formatRupiah(b.remaining_due)}* (sudah bayar ${formatRupiah(b.paid_amount)})`);
    } else {
      lines.push(`• ${b.display_name}: ⏳ *${formatRupiah(b.remaining_due)}*`);
    }
  }

  if (data.credit_members.length > 0) {
    lines.push('');
    lines.push('*Saldo Perlu Diganti (Talangan / Kredit):*');
    for (const cm of data.credit_members) {
      lines.push(`• ${cm.display_name}: +${formatRupiah(cm.balance)}`);
    }
  }

  lines.push('');
  lines.push('Cek rincian biaya, riwayat revisi, & nomor rekening di sini (tanpa login):');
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
