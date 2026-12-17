//! Render Kartu Ringkasan Sesi ke gambar PNG *client-side* menggunakan HTML5 Canvas 2D murni (`PP-SHR-03`).
//! Ukuran `1080 × auto`, 0 dependensi berat, 0 CPU Workers, dan 100% bebas PII.

import { formatDateId, formatRupiah, type SessionWorkspacePayload } from './api';

export interface RenderedSummaryPng {
  blob: Blob;
  dataUrl: string;
  filename: string;
}

function drawRoundedRect(
  ctx: CanvasRenderingContext2D,
  x: number,
  y: number,
  w: number,
  h: number,
  r: number,
) {
  const radius = Math.min(r, w / 2, h / 2);
  ctx.beginPath();
  ctx.moveTo(x + radius, y);
  ctx.arcTo(x + w, y, x + w, y + h, radius);
  ctx.arcTo(x + w, y + h, x, y + h, radius);
  ctx.arcTo(x, y + h, x, y, radius);
  ctx.arcTo(x, y, x + w, y, radius);
  ctx.closePath();
}

function truncateText(ctx: CanvasRenderingContext2D, text: string, maxWidth: number): string {
  if (ctx.measureText(text).width <= maxWidth) return text;
  let cut = text;
  while (cut.length > 1 && ctx.measureText(`${cut}…`).width > maxWidth) {
    cut = cut.slice(0, -1);
  }
  return `${cut}…`;
}

export async function renderSessionSummaryPng(
  data: SessionWorkspacePayload,
): Promise<RenderedSummaryPng> {
  const W = 1080;
  const PAD = 56;
  const CONTENT_W = W - PAD * 2;
  const hasBudget = Boolean(data.session.target_budget && data.session.target_budget > 0);
  const categories = Object.entries(data.category_totals);
  const bills = data.bills.filter((b) => b.status !== 'void');
  const paidCount = bills.filter((b) => b.status === 'paid').length;
  const revisionCount = data.session.revision_count ?? 0;

  // Hitung tinggi dinamis kartu (1080 × auto)
  const headerH = 220;
  const statsH = 152;
  const budgetH = hasBudget ? 124 : 0;
  const catRows = categories.length > 0 ? Math.ceil(categories.length / 2) : 0;
  const catH = catRows > 0 ? 58 + catRows * 48 + 20 : 0;
  const billRowH = 68;
  const billsH = 84 + Math.max(1, bills.length) * billRowH + 24;
  const footerH = 104;
  const H = PAD + headerH + 24 + statsH + (budgetH ? budgetH + 24 : 0) + (catH ? catH + 24 : 0) + billsH + 24 + footerH;

  const canvas = document.createElement('canvas');
  canvas.width = W;
  canvas.height = H;
  const ctx = canvas.getContext('2d');
  if (!ctx) {
    throw new Error('Browser tidak mendukung Canvas 2D.');
  }

  // Latar belakang Warm Paper Chalk (selaras tema Kas Lapangan)
  ctx.fillStyle = '#F5F3EE';
  ctx.fillRect(0, 0, W, H);

  let y = PAD;

  // 1. Kartu Header Court Emerald
  drawRoundedRect(ctx, PAD, y, CONTENT_W, headerH, 28);
  ctx.fillStyle = '#0B6B53';
  ctx.fill();

  // Badge merek Petepete
  drawRoundedRect(ctx, PAD + 36, y + 32, 168, 40, 20);
  ctx.fillStyle = 'rgba(255, 255, 255, 0.16)';
  ctx.fill();
  ctx.fillStyle = '#F6FBF9';
  ctx.font = '700 22px "Bricolage Grotesque", system-ui, -apple-system, sans-serif';
  ctx.fillText('PETEPETE', PAD + 58, y + 60);

  // Badge Revisi #N (bila sesi pernah direvisi)
  if (revisionCount > 0) {
    const revLabel = `REVISI #${revisionCount}`;
    ctx.font = '700 19px "Figtree", system-ui, -apple-system, sans-serif';
    const revW = Math.max(132, Math.ceil(ctx.measureText(revLabel).width) + 36);
    drawRoundedRect(ctx, PAD + 216, y + 32, revW, 40, 20);
    ctx.fillStyle = 'rgba(255, 255, 255, 0.24)';
    ctx.fill();
    ctx.fillStyle = '#FFFFFF';
    ctx.textAlign = 'center';
    ctx.fillText(revLabel, PAD + 216 + revW / 2, y + 59);
    ctx.textAlign = 'left';
  }

  // Pill Status Sesi (teks + ikon)
  const statusLabel =
    data.session.status === 'settled'
      ? '✓ SELESAI'
      : data.session.status === 'billed'
        ? '● DITAGIH'
        : '○ DRAF';
  const statusBg =
    data.session.status === 'settled'
      ? '#15803D'
      : data.session.status === 'billed'
        ? '#C86A1B'
        : '#0E7490';
  drawRoundedRect(ctx, PAD + CONTENT_W - 216, y + 32, 180, 40, 20);
  ctx.fillStyle = statusBg;
  ctx.fill();
  ctx.fillStyle = '#FFFFFF';
  ctx.font = '700 20px "Figtree", system-ui, -apple-system, sans-serif';
  ctx.textAlign = 'center';
  ctx.fillText(statusLabel, PAD + CONTENT_W - 126, y + 59);
  ctx.textAlign = 'left';

  // Nama Grup & Judul Sesi
  ctx.fillStyle = 'rgba(246, 251, 249, 0.8)';
  ctx.font = '600 24px "Figtree", system-ui, -apple-system, sans-serif';
  ctx.fillText(truncateText(ctx, data.session.group_name, CONTENT_W - 72), PAD + 36, y + 114);

  ctx.fillStyle = '#FFFFFF';
  ctx.font = '800 40px "Bricolage Grotesque", system-ui, -apple-system, sans-serif';
  ctx.fillText(truncateText(ctx, data.session.title, CONTENT_W - 72), PAD + 36, y + 162);

  const dateText = data.session.ends_at
    ? `${formatDateId(data.session.starts_at)} – ${formatDateId(data.session.ends_at)}`
    : formatDateId(data.session.starts_at);
  ctx.fillStyle = 'rgba(246, 251, 249, 0.88)';
  ctx.font = '500 22px "Figtree", system-ui, -apple-system, sans-serif';
  ctx.fillText(dateText, PAD + 36, y + 198);

  y += headerH + 24;

  // 2. 3 Kartu Statistik Utama
  const gap = 20;
  const colW = (CONTENT_W - gap * 2) / 3;
  const statCards = [
    { label: 'TOTAL BIAYA', value: formatRupiah(data.total_cost), accent: '#151C19' },
    { label: 'STATUS LUNAS', value: `${paidCount} dari ${bills.length}`, accent: '#0B6B53' },
    { label: 'SALDO KAS GRUP', value: formatRupiah(data.kas_balance), accent: '#15803D' },
  ];

  statCards.forEach((card, idx) => {
    const cx = PAD + idx * (colW + gap);
    drawRoundedRect(ctx, cx, y, colW, statsH, 22);
    ctx.fillStyle = '#FFFFFF';
    ctx.fill();
    ctx.strokeStyle = '#E2E8F0';
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.fillStyle = '#64748B';
    ctx.font = '700 19px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.fillText(card.label, cx + 24, y + 48);

    ctx.fillStyle = card.accent;
    ctx.font = '800 32px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.fillText(truncateText(ctx, card.value, colW - 48), cx + 24, y + 108);
  });

  y += statsH + 24;

  // 3. Kartu Target Budget (hanya tampil jika target_budget > 0)
  if (hasBudget && data.session.target_budget) {
    const tb = data.session.target_budget;
    const sisa = tb - data.total_cost;
    const pct = Math.min(100, Math.round((data.total_cost / tb) * 100));

    drawRoundedRect(ctx, PAD, y, CONTENT_W, budgetH, 22);
    ctx.fillStyle = '#FFFFFF';
    ctx.fill();
    ctx.strokeStyle = '#E2E8F0';
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.fillStyle = '#334155';
    ctx.font = '700 22px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.fillText(`Target Budget: ${formatRupiah(tb)}`, PAD + 28, y + 44);

    ctx.textAlign = 'right';
    ctx.fillStyle = sisa < 0 ? '#DC2626' : '#16A34A';
    ctx.fillText(`Sisa: ${formatRupiah(sisa)} (${pct}%)`, PAD + CONTENT_W - 28, y + 44);
    ctx.textAlign = 'left';

    // Track & Fill progress bar
    const barX = PAD + 28;
    const barY = y + 68;
    const barW = CONTENT_W - 56;
    drawRoundedRect(ctx, barX, barY, barW, 24, 12);
    ctx.fillStyle = '#E2E8F0';
    ctx.fill();

    if (pct > 0) {
      drawRoundedRect(ctx, barX, barY, Math.max(24, (barW * pct) / 100), 24, 12);
      ctx.fillStyle = pct >= 100 ? '#DC2626' : pct >= 80 ? '#D97706' : '#16A34A';
      ctx.fill();
    }

    y += budgetH + 24;
  }

  // 4. Rekap Kategori (bila ada)
  if (catRows > 0) {
    drawRoundedRect(ctx, PAD, y, CONTENT_W, catH, 22);
    ctx.fillStyle = '#FFFFFF';
    ctx.fill();
    ctx.strokeStyle = '#E2E8F0';
    ctx.lineWidth = 2;
    ctx.stroke();

    ctx.fillStyle = '#475569';
    ctx.font = '700 21px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.fillText('REKAP KATEGORI BIAYA', PAD + 28, y + 44);

    const halfW = (CONTENT_W - 56 - 20) / 2;
    categories.forEach(([cat, amt], idx) => {
      const col = idx % 2;
      const row = Math.floor(idx / 2);
      const bx = PAD + 28 + col * (halfW + 20);
      const by = y + 62 + row * 48;

      ctx.fillStyle = '#0F172A';
      ctx.font = '600 22px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
      ctx.fillText(truncateText(ctx, cat, halfW - 180), bx, by + 28);

      ctx.textAlign = 'right';
      ctx.fillStyle = '#334155';
      ctx.font = '700 22px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
      ctx.fillText(formatRupiah(amt), bx + halfW, by + 28);
      ctx.textAlign = 'left';
    });

    y += catH + 24;
  }

  // 5. Status Ringkas Peserta (Bebas PII)
  drawRoundedRect(ctx, PAD, y, CONTENT_W, billsH, 22);
  ctx.fillStyle = '#FFFFFF';
  ctx.fill();
  ctx.strokeStyle = '#E2E8F0';
  ctx.lineWidth = 2;
  ctx.stroke();

  ctx.fillStyle = '#475569';
  ctx.font = '700 21px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
  ctx.fillText(`STATUS TAGIHAN PESERTA (${bills.length})`, PAD + 28, y + 48);

  if (bills.length === 0) {
    ctx.fillStyle = '#64748B';
    ctx.font = '500 22px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
    ctx.fillText('Tagihan belum diterbitkan.', PAD + 28, y + 108);
  } else {
    bills.forEach((b, idx) => {
      const ry = y + 72 + idx * billRowH;
      if (idx > 0) {
        ctx.strokeStyle = '#F1F5F9';
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.moveTo(PAD + 28, ry);
        ctx.lineTo(PAD + CONTENT_W - 28, ry);
        ctx.stroke();
      }

      ctx.fillStyle = '#0F172A';
      ctx.font = '600 24px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
      ctx.fillText(truncateText(ctx, b.display_name, CONTENT_W - 430), PAD + 28, ry + 44);

      const badgeText =
        b.status === 'paid' ? '✓ Lunas' : b.status === 'partial' ? '◐ Cicilan' : '● Menunggu';
      const badgeBg =
        b.status === 'paid' ? '#DCFCE7' : b.status === 'partial' ? '#E0F2FE' : '#FEF3C7';
      const badgeFg =
        b.status === 'paid' ? '#15803D' : b.status === 'partial' ? '#0369A1' : '#B45309';

      drawRoundedRect(ctx, PAD + CONTENT_W - 380, ry + 16, 152, 38, 19);
      ctx.fillStyle = badgeBg;
      ctx.fill();
      ctx.fillStyle = badgeFg;
      ctx.font = '700 20px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
      ctx.textAlign = 'center';
      ctx.fillText(badgeText, PAD + CONTENT_W - 304, ry + 42);

      ctx.textAlign = 'right';
      ctx.fillStyle = b.remaining_due > 0 ? '#0F172A' : '#16A34A';
      ctx.font = '700 24px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
      ctx.fillText(
        b.remaining_due > 0 ? formatRupiah(b.remaining_due) : 'Rp 0',
        PAD + CONTENT_W - 28,
        ry + 44,
      );
      ctx.textAlign = 'left';
    });
  }

  y += billsH + 24;

  // 6. Footer bersih (nol PII)
  ctx.fillStyle = '#64748B';
  ctx.font = '500 20px system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif';
  ctx.textAlign = 'center';
  ctx.fillText('Dibuat dengan Petepete · Transparan, Tanpa Login & Bebas PII', W / 2, y + 44);
  ctx.textAlign = 'left';

  const safeSlug = data.session.title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, '-')
    .replace(/^-|-$/g, '')
    .slice(0, 40) || 'ringkasan-sesi';
  const filename = `petepete-${safeSlug}.png`;

  const blob = await new Promise<Blob>((resolve, reject) => {
    canvas.toBlob((b) => {
      if (b) resolve(b);
      else reject(new Error('Gagal merender gambar PNG.'));
    }, 'image/png');
  });

  const dataUrl = canvas.toDataURL('image/png');
  return { blob, dataUrl, filename };
}

export function downloadPngBlob(blob: Blob, filename: string) {
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

export async function sharePngBlob(
  blob: Blob,
  filename: string,
  title: string,
): Promise<'shared' | 'downloaded'> {
  if (typeof navigator !== 'undefined' && typeof File !== 'undefined' && navigator.share) {
    const file = new File([blob], filename, { type: 'image/png' });
    const shareData: ShareData = { files: [file], title };
    if (!navigator.canShare || navigator.canShare(shareData)) {
      try {
        await navigator.share(shareData);
        return 'shared';
      } catch (err) {
        if (err instanceof DOMException && err.name === 'AbortError') {
          return 'shared';
        }
      }
    }
  }
  downloadPngBlob(blob, filename);
  return 'downloaded';
}
