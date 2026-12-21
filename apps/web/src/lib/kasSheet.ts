export interface KasSheetDraftRow {
  id: string;
  entry_date: string;
  description: string;
  debit_input: string;
  credit_input: string;
}

export interface ParsedKasMoney {
  value: number;
  hadDecimals: boolean;
}

export interface ParsedKasDate {
  iso: string;
  clampedFrom?: string;
}

export interface ParsedKasSheetResult {
  rows: KasSheetDraftRow[];
  roundedCount: number;
  clampedDates: Array<{ raw: string; normalized: string }>;
  skippedRows: number;
}

function daysInMonth(year: number, month: number): number {
  if (month === 2) {
    const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
    return leap ? 29 : 28;
  }
  if ([4, 6, 9, 11].includes(month)) return 30;
  return 31;
}

function pad2(n: number): string {
  return String(n).padStart(2, '0');
}

function formatRupiahPlain(amount: number): string {
  if (!Number.isFinite(amount) || amount <= 0) return '';
  return Math.round(amount)
    .toString()
    .replace(/\B(?=(\d{3})+(?!\d))/g, '.');
}

export function parseSheetMoney(raw: string | null | undefined): ParsedKasMoney | null {
  if (raw == null) return null;
  let cleaned = String(raw)
    .replace(/\u00a0/g, ' ')
    .replace(/rp\.?/gi, '')
    .replace(/idr/gi, '')
    .trim();

  if (!cleaned || cleaned === '-' || cleaned === '—' || cleaned === '–') {
    return null;
  }

  // Hapus spasi di tengah angka
  cleaned = cleaned.replace(/\s+/g, '');
  if (!/^[\d.,]+$/.test(cleaned)) {
    return null;
  }

  const hasDot = cleaned.includes('.');
  const hasComma = cleaned.includes(',');
  let numVal = Number.NaN;
  let hadDecimals = false;

  if (hasDot && hasComma) {
    const lastDot = cleaned.lastIndexOf('.');
    const lastComma = cleaned.lastIndexOf(',');
    if (lastDot > lastComma) {
      // Format English/Google Sheet: 41,428,027.08
      const normalized = cleaned.replace(/,/g, '');
      numVal = Number.parseFloat(normalized);
      const frac = normalized.split('.')[1] ?? '';
      hadDecimals = frac.length > 0 && Number.parseInt(frac, 10) !== 0;
    } else {
      // Format Indonesia: 41.428.027,08
      const normalized = cleaned.replace(/\./g, '').replace(',', '.');
      numVal = Number.parseFloat(normalized);
      const frac = normalized.split('.')[1] ?? '';
      hadDecimals = frac.length > 0 && Number.parseInt(frac, 10) !== 0;
    }
  } else if (hasDot) {
    const dotCount = (cleaned.match(/\./g) ?? []).length;
    const afterLastDot = cleaned.slice(cleaned.lastIndexOf('.') + 1);
    if (dotCount === 1 && afterLastDot.length >= 1 && afterLastDot.length <= 2) {
      // Format desimal titik: 265.62, 18.00, 500.00
      numVal = Number.parseFloat(cleaned);
      hadDecimals = Number.parseInt(afterLastDot, 10) !== 0;
    } else {
      // Format ribuan titik Indonesia: 1.350.000 atau 50.000
      numVal = Number.parseInt(cleaned.replace(/\./g, ''), 10);
    }
  } else if (hasComma) {
    const commaCount = (cleaned.match(/,/g) ?? []).length;
    const afterLastComma = cleaned.slice(cleaned.lastIndexOf(',') + 1);
    if (commaCount === 1 && afterLastComma.length >= 1 && afterLastComma.length <= 2) {
      // Format desimal koma Indonesia: 265,62
      numVal = Number.parseFloat(cleaned.replace(',', '.'));
      hadDecimals = Number.parseInt(afterLastComma, 10) !== 0;
    } else {
      // Format ribuan koma English: 1,350,000
      numVal = Number.parseInt(cleaned.replace(/,/g, ''), 10);
    }
  } else {
    numVal = Number.parseInt(cleaned, 10);
  }

  if (!Number.isFinite(numVal) || numVal < 0) {
    return null;
  }

  const rounded = Math.round(numVal);
  return { value: rounded, hadDecimals };
}

export function parseSheetDate(raw: string | null | undefined): ParsedKasDate | null {
  if (raw == null) return null;
  const trimmed = String(raw).trim();
  if (!trimmed || trimmed === '-' || trimmed === '—' || trimmed === '–') {
    return null;
  }

  let y = 0;
  let m = 0;
  let d = 0;

  const ymd = /^(\d{4})[-/](\d{1,2})[-/](\d{1,2})$/.exec(trimmed);
  const dmy = /^(\d{1,2})[-/](\d{1,2})[-/](\d{4})$/.exec(trimmed);
  if (ymd) {
    y = Number.parseInt(ymd[1], 10);
    m = Number.parseInt(ymd[2], 10);
    d = Number.parseInt(ymd[3], 10);
  } else if (dmy) {
    d = Number.parseInt(dmy[1], 10);
    m = Number.parseInt(dmy[2], 10);
    y = Number.parseInt(dmy[3], 10);
  } else {
    return null;
  }

  if (y < 1970 || y > 2100 || m < 1 || m > 12 || d < 1 || d > 31) {
    return null;
  }

  const maxD = daysInMonth(y, m);
  if (d > maxD) {
    return {
      iso: `${y}-${pad2(m)}-${pad2(maxD)}`,
      clampedFrom: trimmed,
    };
  }
  return { iso: `${y}-${pad2(m)}-${pad2(d)}` };
}

function splitRowColumns(line: string, delimiter: '\t' | ',' | ';'): string[] {
  if (delimiter === '\t') {
    return line.split('\t').map((c) => c.trim());
  }
  const out: string[] = [];
  let cur = '';
  let inQuote = false;
  for (let i = 0; i < line.length; i += 1) {
    const ch = line[i];
    if (ch === '"') {
      if (inQuote && line[i + 1] === '"') {
        cur += '"';
        i += 1;
      } else {
        inQuote = !inQuote;
      }
    } else if (ch === delimiter && !inQuote) {
      out.push(cur.trim());
      cur = '';
    } else {
      cur += ch;
    }
  }
  out.push(cur.trim());
  return out;
}

function looksLikeDateCell(cell: string): boolean {
  const t = cell.trim();
  if (!t || t === '-') return true;
  return parseSheetDate(t) !== null;
}

function looksLikeSeqNo(cell: string): boolean {
  return /^\d{1,4}$/.test(cell.trim());
}

export function createBlankKasSheetRow(index = 0): KasSheetDraftRow {
  const rand = Math.random().toString(36).slice(2, 8);
  return {
    id: `krow_${Date.now()}_${index}_${rand}`,
    entry_date: '',
    description: '',
    debit_input: '',
    credit_input: '',
  };
}

export function parseKasSheetPaste(rawText: string): ParsedKasSheetResult {
  const lines = String(rawText ?? '')
    .replace(/\r\n/g, '\n')
    .replace(/\r/g, '\n')
    .split('\n')
    .filter((l) => l.trim().length > 0);

  if (lines.length === 0) {
    return { rows: [], roundedCount: 0, clampedDates: [], skippedRows: 0 };
  }

  const hasTab = lines.some((l) => l.includes('\t'));
  const delimiter: '\t' | ';' | ',' = hasTab
    ? '\t'
    : lines.some((l) => l.includes(';'))
      ? ';'
      : ',';

  const grid = lines.map((line) => splitRowColumns(line, delimiter));

  // Cari baris header jika ikut tersalin dari Google Sheet
  let headerIdx = -1;
  let dateCol = -1;
  let descCol = -1;
  let debitCol = -1;
  let creditCol = -1;

  for (let i = 0; i < Math.min(grid.length, 6); i += 1) {
    const lower = grid[i].map((c) => c.toLowerCase());
    const foundDesc = lower.findIndex((c) =>
      ['keterangan', 'deskripsi', 'uraian', 'description', 'catatan'].some((k) => c.includes(k)),
    );
    const foundDebit = lower.findIndex((c) =>
      ['debit', 'masuk', 'pemasukan', 'in'].some((k) => c === k || c.startsWith(`${k} ` ) || c.startsWith(`${k}(`)),
    );
    const foundCredit = lower.findIndex((c) =>
      ['kredit', 'keluar', 'pengeluaran', 'credit', 'out'].some(
        (k) => c === k || c.startsWith(`${k} `) || c.startsWith(`${k}(`),
      ),
    );
    if (foundDesc !== -1 && (foundDebit !== -1 || foundCredit !== -1)) {
      headerIdx = i;
      descCol = foundDesc;
      debitCol = foundDebit;
      creditCol = foundCredit;
      dateCol = lower.findIndex((c) =>
        ['tgl', 'tanggal', 'date'].some((k) => c === k || c.startsWith(`${k} `) || c.startsWith(`${k}(`)),
      );
      break;
    }
  }

  const dataRows = headerIdx >= 0 ? grid.slice(headerIdx + 1) : grid;

  // Jika tanpa header, deteksi otomatis layout kolom (termasuk format 7 kolom Google Sheet Laporan Kas)
  if (headerIdx === -1 && dataRows.length > 0) {
    const sample = dataRows.find((r) => r.length >= 3 && r.some((c) => c.length > 0)) ?? dataRows[0];
    const colCount = sample.length;
    const firstIsSeq = looksLikeSeqNo(sample[0] ?? '') && looksLikeDateCell(sample[1] ?? '');

    if (colCount >= 7 && firstIsSeq) {
      // NO | TGL | KETERANGAN | JML | DEBIT | KREDIT | SALDO
      dateCol = 1;
      descCol = 2;
      debitCol = 4;
      creditCol = 5;
    } else if (colCount === 6 && firstIsSeq) {
      // NO | TGL | KETERANGAN | DEBIT | KREDIT | SALDO
      dateCol = 1;
      descCol = 2;
      debitCol = 3;
      creditCol = 4;
    } else if (colCount === 6) {
      // TGL | KETERANGAN | JML | DEBIT | KREDIT | SALDO
      dateCol = 0;
      descCol = 1;
      debitCol = 3;
      creditCol = 4;
    } else if (colCount === 5 && firstIsSeq) {
      // NO | TGL | KETERANGAN | DEBIT | KREDIT
      dateCol = 1;
      descCol = 2;
      debitCol = 3;
      creditCol = 4;
    } else if (colCount === 5) {
      // TGL | KETERANGAN | DEBIT | KREDIT | SALDO
      dateCol = 0;
      descCol = 1;
      debitCol = 2;
      creditCol = 3;
    } else if (colCount === 4) {
      // TGL | KETERANGAN | DEBIT | KREDIT
      dateCol = 0;
      descCol = 1;
      debitCol = 2;
      creditCol = 3;
    } else if (colCount === 3) {
      if (looksLikeDateCell(sample[0] ?? '') && parseSheetMoney(sample[1] ?? '') === null) {
        // TGL | KETERANGAN | DEBIT
        dateCol = 0;
        descCol = 1;
        debitCol = 2;
        creditCol = -1;
      } else {
        // KETERANGAN | DEBIT | KREDIT
        dateCol = -1;
        descCol = 0;
        debitCol = 1;
        creditCol = 2;
      }
    } else if (colCount === 2) {
      // KETERANGAN | DEBIT
      dateCol = -1;
      descCol = 0;
      debitCol = 1;
      creditCol = -1;
    }
  }

  const rows: KasSheetDraftRow[] = [];
  let roundedCount = 0;
  let skippedRows = headerIdx >= 0 ? headerIdx + 1 : 0;
  const clampedDates: Array<{ raw: string; normalized: string }> = [];

  for (let i = 0; i < dataRows.length; i += 1) {
    const cols = dataRows[i];
    const desc = (descCol >= 0 ? cols[descCol] : '')?.trim() ?? '';
    const descLower = desc.toLowerCase();

    // Lewati baris kosong, baris nomor kosong dengan rumus saldo saja, atau baris TOTAL/JUMLAH
    if (
      !desc ||
      descLower === 'total' ||
      descLower === 'jumlah' ||
      descLower.startsWith('laporan kas') ||
      descLower.startsWith('tahun ')
    ) {
      skippedRows += 1;
      continue;
    }

    const debitParsed = debitCol >= 0 ? parseSheetMoney(cols[debitCol]) : null;
    const creditParsed = creditCol >= 0 ? parseSheetMoney(cols[creditCol]) : null;

    if ((!debitParsed || debitParsed.value === 0) && (!creditParsed || creditParsed.value === 0)) {
      skippedRows += 1;
      continue;
    }

    if (debitParsed?.hadDecimals) roundedCount += 1;
    if (creditParsed?.hadDecimals) roundedCount += 1;

    const rawDate = dateCol >= 0 ? (cols[dateCol] ?? '') : '';
    const parsedDate = parseSheetDate(rawDate);
    if (parsedDate?.clampedFrom) {
      clampedDates.push({ raw: parsedDate.clampedFrom, normalized: parsedDate.iso });
    }

    rows.push({
      id: `krow_${Date.now()}_${i}_${Math.random().toString(36).slice(2, 7)}`,
      entry_date: parsedDate?.iso ?? '',
      description: desc.slice(0, 200),
      debit_input: debitParsed && debitParsed.value > 0 ? formatRupiahPlain(debitParsed.value) : '',
      credit_input:
        creditParsed && creditParsed.value > 0 ? formatRupiahPlain(creditParsed.value) : '',
    });
  }

  return { rows, roundedCount, clampedDates, skippedRows };
}

export function formatIsoToDmy(iso: string | null | undefined): string {
  if (!iso) return '-';
  const m = /^(\d{4})-(\d{2})-(\d{2})/.exec(iso.trim());
  if (!m) return '-';
  return `${m[3]}-${m[2]}-${m[1]}`;
}
