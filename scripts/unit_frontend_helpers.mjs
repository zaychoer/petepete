#!/usr/bin/env node
/**
 * Unit tests untuk helper frontend (parseRupiahInput, formatRupiah, isEmbeddedWebView,
 * dan generator pesan WhatsApp) — kasus positif & negatif.
 */

import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const rootDir = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const tmpDir = mkdtempSync(join(tmpdir(), 'petepete-unit-'));
const esbuildBin = join(rootDir, 'node_modules', '.bin', 'esbuild');

const apiBundle = join(tmpDir, 'api.mjs');
const waBundle = join(tmpDir, 'whatsapp.mjs');
const kasSheetBundle = join(tmpDir, 'kasSheet.mjs');
const paginationBundle = join(tmpDir, 'pagination.mjs');

execFileSync(esbuildBin, [
  join(rootDir, 'apps/web/src/lib/api.ts'),
  '--bundle',
  '--format=esm',
  `--outfile=${apiBundle}`,
]);
execFileSync(esbuildBin, [
  join(rootDir, 'apps/web/src/lib/whatsapp.ts'),
  '--bundle',
  '--format=esm',
  `--outfile=${waBundle}`,
]);
execFileSync(esbuildBin, [
  join(rootDir, 'apps/web/src/lib/kasSheet.ts'),
  '--bundle',
  '--format=esm',
  `--outfile=${kasSheetBundle}`,
]);
execFileSync(esbuildBin, [
  join(rootDir, 'apps/web/src/lib/pagination.ts'),
  '--bundle',
  '--format=esm',
  `--outfile=${paginationBundle}`,
]);

const {
  combineLocalDateTimeToIso,
  formatRupiah,
  formatRupiahInput,
  formatWeight,
  isEmbeddedWebView,
  parseRupiahInput,
  toLocalDateInput,
  toLocalTimeInput,
} = await import(pathToFileURL(apiBundle).href);
const {
  buildBulkSessionBillsMessage,
  buildPersonalBillMessage,
  buildRevisionUpdateGroupMessage,
  buildRsvpMessage,
  buildShareGroupMessage,
  buildWaUrl,
} = await import(pathToFileURL(waBundle).href);
const {
  formatIsoToDmy,
  parseKasSheetPaste,
  parseSheetDate,
  parseSheetMoney,
} = await import(pathToFileURL(kasSheetBundle).href);
const { buildPageTokens, clampPage, paginateItems } = await import(
  pathToFileURL(paginationBundle).href,
);

let passed = 0;
let failed = 0;

function runTest(name, fn) {
  try {
    fn();
    passed++;
    console.log(`  ✅ ${name}`);
  } catch (err) {
    failed++;
    console.error(`  ❌ ${name}\n     ↳ ${err?.message ?? err}`);
  }
}

console.log('\n🧪 Menjalankan Frontend Helper Unit Tests\n');

runTest('[POS] parseRupiahInput menangani number (hasil bind:value input[type=number]) & string terformat', () => {
  assert.equal(parseRupiahInput(3700000), 3700000);
  assert.equal(parseRupiahInput(0), 0);
  assert.equal(parseRupiahInput('3.700.000'), 3700000);
  assert.equal(parseRupiahInput('Rp 50.000'), 50000);
  assert.equal(parseRupiahInput(12500.9), 12500);
});

runTest('[NEG] parseRupiahInput mengembalikan null untuk kosong, null, undefined, NaN, non-digit', () => {
  assert.equal(parseRupiahInput(''), null);
  assert.equal(parseRupiahInput('   '), null);
  assert.equal(parseRupiahInput('abc'), null);
  assert.equal(parseRupiahInput(null), null);
  assert.equal(parseRupiahInput(undefined), null);
  assert.equal(parseRupiahInput(Number.NaN), null);
  assert.equal(parseRupiahInput(Number.POSITIVE_INFINITY), null);
});

runTest('[POS] formatRupiah memformat positif, nol, negatif dengan pemisah titik Indonesia', () => {
  assert.equal(formatRupiah(0), 'Rp 0');
  assert.equal(formatRupiah(50000), 'Rp 50.000');
  assert.equal(formatRupiah(-125000), '-Rp 125.000');
});

runTest('[POS+NEG] formatRupiahInput memformat nominal dengan pemisah titik ribuan dan menormalisasi input kotor', () => {
  assert.equal(formatRupiahInput(''), '');
  assert.equal(formatRupiahInput(null), '');
  assert.equal(formatRupiahInput(undefined), '');
  assert.equal(formatRupiahInput('abc'), '');
  assert.equal(formatRupiahInput('0'), '0');
  assert.equal(formatRupiahInput('000'), '0');
  assert.equal(formatRupiahInput('050000'), '50.000');
  assert.equal(formatRupiahInput('139500'), '139.500');
  assert.equal(formatRupiahInput('5000000'), '5.000.000');
  assert.equal(formatRupiahInput('Rp 1.250.000'), '1.250.000');
  assert.equal(formatRupiahInput(3700000), '3.700.000');
  assert.equal(formatRupiahInput(0), '0');
  assert.equal(formatRupiahInput(Number.NaN), '');
  assert.equal(formatRupiahInput('999999999999999'), '999.999.999.999');
  assert.equal(parseRupiahInput(formatRupiahInput(1092000)), 1092000);
});

runTest('[POS] formatWeight memformat bobot centi ke tampilan desimal Indonesia', () => {
  assert.equal(formatWeight(100), '1×');
  assert.equal(formatWeight(50), '0,5×');
  assert.equal(formatWeight(120), '1,2×');
  assert.equal(formatWeight(200), '2×');
});

runTest('[POS+NEG] isEmbeddedWebView mendeteksi WA/IG/TikTok WebView dan tidak salah deteksi Chrome/Safari normal', () => {
  assert.equal(isEmbeddedWebView('Mozilla/5.0 (Linux; Android 13; wv) AppleWebKit/537.36'), true);
  assert.equal(isEmbeddedWebView('Mozilla/5.0 Instagram 312.0'), true);
  assert.equal(isEmbeddedWebView('Mozilla/5.0 WhatsApp/2.24'), true);
  assert.equal(isEmbeddedWebView('Mozilla/5.0 (Linux; Android 14) Chrome/126.0.0.0 Mobile Safari/537.36'), false);
  assert.equal(isEmbeddedWebView('Mozilla/5.0 (iPhone; CPU iPhone OS 18_0) Safari/604.1'), false);
});

runTest('[POS+NEG] Generator WhatsApp merakit wa.me personal & massal tanpa bocor format rusak', () => {
  const personalUrl = buildWaUrl('Halo Andi', '6281234567890');
  assert.ok(personalUrl.startsWith('https://wa.me/6281234567890?text='));

  const localPhoneUrl = buildWaUrl('Halo Host', '0812-3456-7890');
  assert.ok(localPhoneUrl.startsWith('https://wa.me/6281234567890?text='));

  const plusPhoneUrl = buildWaUrl('Halo Host', '+62 812 3456 7890');
  assert.ok(plusPhoneUrl.startsWith('https://wa.me/6281234567890?text='));

  const groupUrl = buildWaUrl('Halo semua', null);
  assert.ok(groupUrl.startsWith('https://wa.me/?text='));

  const billMsg = buildPersonalBillMessage('Futsal Kamis', 'Sesi 15 Des', 'Andi', 45000, 'https://app.petepete.id/bill/abc');
  assert.ok(billMsg.includes('Rp 45.000'));
  assert.ok(billMsg.includes('https://app.petepete.id/bill/abc'));

  const shareMsg = buildShareGroupMessage('Futsal Kamis', 'https://app.petepete.id/share/xyz');
  assert.ok(shareMsg.includes('*Futsal Kamis*'));

  const rsvpMsg = buildRsvpMessage('Futsal Kamis', 'Sesi 15 Des', '2026-12-15T13:00:00Z', null, 'https://app.petepete.id/rsvp/tok');
  assert.ok(rsvpMsg.includes('https://app.petepete.id/rsvp/tok'));
});

runTest('[POS+NEG] Generator WA Revisi memfilter tagihan void dan menyertakan konteks revisi', () => {
  const revisedPersonal = buildPersonalBillMessage(
    'Outing Vila',
    'Vila Puncak',
    'Andi',
    35000,
    'https://petepete.zaycho.id/bill/tok1',
    { revisionNo: 2, reason: 'Tambah belanja konsumsi', paidAmount: 50000 },
  );
  assert.ok(revisedPersonal.includes('Revisi #2'));
  assert.ok(revisedPersonal.includes('Tambah belanja konsumsi'));
  assert.ok(revisedPersonal.includes('Rp 50.000'));
  assert.ok(revisedPersonal.includes('Rp 35.000'));

  const mockSession = {
    session: {
      id: 'ses_1',
      group_id: 'grp_1',
      group_name: 'Outing Vila',
      group_plan: 'free',
      group_status: 'active',
      group_share_token: 'shr_1',
      rounding_unit: 1000,
      schedule_id: null,
      title: 'Vila Puncak',
      starts_at: '2026-12-20T10:00:00Z',
      ends_at: null,
      target_budget: null,
      status: 'billed',
      rsvp_token: 'rsvp_1',
      rsvp_version: 2,
      issued_txn_id: 'txn_1',
      revision_count: 1,
      last_revised_at: '2026-12-20T12:00:00Z',
      created_at: '2026-12-19T10:00:00Z',
    },
    host_member_id: 'mem_1',
    suggested_categories: [],
    total_cost: 300000,
    category_totals: {},
    kas_balance: 2000,
    treasury_balance: 100000,
    cost_items: [],
    participants: [],
    bills: [
      { id: 'b1', member_id: 'm1', display_name: 'Andi', phone: null, share: 150000, credit_applied: 0, amount_due: 150000, paid_amount: 100000, fifo_credit_applied: 0, remaining_due: 50000, status: 'partial', bill_token: 't1', created_at: '2026-12-19T10:00:00Z' },
      { id: 'b2', member_id: 'm2', display_name: 'Budi', phone: null, share: 150000, credit_applied: 150000, amount_due: 0, paid_amount: 0, fifo_credit_applied: 0, remaining_due: 0, status: 'paid', bill_token: 't2', created_at: '2026-12-19T10:00:00Z' },
      { id: 'b3', member_id: 'm3', display_name: 'Doni Batal', phone: null, share: 0, credit_applied: 0, amount_due: 0, paid_amount: 0, fifo_credit_applied: 0, remaining_due: 0, status: 'void', bill_token: 't3', created_at: '2026-12-19T10:00:00Z' },
    ],
    payments: [],
    credit_members: [{ member_id: 'm2', display_name: 'Budi', role: 'member', balance: 150000 }],
    revisions: [
      { id: 'rev_1', revision_no: 1, reason: 'Tambah konsumsi malam', ledger_txn_id: 'txn_2', prev_total_cost: 200000, new_total_cost: 300000, kas_delta_change: 0, created_at: '2026-12-20T12:00:00Z' },
    ],
    preview: null,
  };

  const bulkMsg = buildBulkSessionBillsMessage(mockSession, 'https://petepete.zaycho.id');
  assert.ok(bulkMsg.includes('Revisi #1'));
  assert.ok(bulkMsg.includes('Lunas 1/2'));
  assert.ok(!bulkMsg.includes('Doni Batal'));

  const revGroupMsg = buildRevisionUpdateGroupMessage(mockSession, 'https://petepete.zaycho.id');
  assert.ok(revGroupMsg.includes('Revisi #1'));
  assert.ok(revGroupMsg.includes('Tambah konsumsi malam'));
  assert.ok(revGroupMsg.includes('Perlu Diganti'));
  assert.ok(revGroupMsg.includes('Budi: +Rp 150.000'));
  assert.ok(!revGroupMsg.includes('Doni Batal'));
});

runTest('[POS+NEG] Helper tanggal & jam lokal (combineLocalDateTimeToIso / toLocalDateInput / toLocalTimeInput) roundtrip akurat', () => {
  const iso = combineLocalDateTimeToIso('2026-12-19', '20:30');
  assert.ok(iso);
  assert.equal(toLocalDateInput(iso), '2026-12-19');
  assert.equal(toLocalTimeInput(iso), '20:30');

  const defaultTimeIso = combineLocalDateTimeToIso('2026-12-19', '');
  assert.ok(defaultTimeIso);
  assert.equal(toLocalTimeInput(defaultTimeIso), '19:00');

  assert.equal(combineLocalDateTimeToIso('invalid', '19:00'), null);
  assert.equal(combineLocalDateTimeToIso('2026-12-19', '25:00'), null);
  assert.equal(combineLocalDateTimeToIso('2026-02-31', '10:00'), null);
});

runTest('[POS+NEG] Parser Google Sheet Buku Kas (Fortuned FC 2026, format desimal, tanggal clamp, baris kosong & total)', () => {
  assert.deepEqual(parseSheetMoney('41,428,027.08'), { value: 41428027, hadDecimals: true });
  assert.deepEqual(parseSheetMoney('41.428.027,55'), { value: 41428028, hadDecimals: true });
  assert.deepEqual(parseSheetMoney('265.62'), { value: 266, hadDecimals: true });
  assert.deepEqual(parseSheetMoney('1,350,000.00'), { value: 1350000, hadDecimals: false });
  assert.deepEqual(parseSheetMoney('1.340.000'), { value: 1340000, hadDecimals: false });
  assert.equal(parseSheetMoney('-'), null);
  assert.equal(parseSheetMoney(''), null);

  assert.deepEqual(parseSheetDate('31-01-2026'), { iso: '2026-01-31' });
  assert.deepEqual(parseSheetDate('31-09-2026'), {
    iso: '2026-09-30',
    clampedFrom: '31-09-2026',
  });
  assert.equal(parseSheetDate('-'), null);
  assert.equal(formatIsoToDmy('2026-09-26T05:00:11Z'), '26-09-2026');

  const sampleTsv = [
    'LAPORAN KAS FORTUNED FC.',
    'TAHUN 2026',
    'NO\tTGL\tKETERANGAN\tJML\tDEBIT (Rp)\tKREDIT (Rp)\tSALDO (Rp)',
    '1\t-\tPerpindahan dari tahun sebelumnya\t\t41,428,027.08\t41,007,510.00\t420,517.08',
    '2\t31-01-2026\tBunga bluAccount\t\t265.62\t\t420,782.70',
    '11\t26-09-2026\tPatungan Mini Soccer\t\t1,350,000.00\t\t1,771,804.46',
    '12\t26-09-2026\tBayar Mini Soccer\t\t\t1,340,000.00\t431,804.46',
    '13\t31-09-2026\tBunga bluAccount\t\t18.00\t\t431,822.46',
    '14\t\t\t\t\t\t431,822.46',
    '\t\t\t\t42,779,332.46\t42,347,510.00\t431,822.46',
  ].join('\n');

  const parsed = parseKasSheetPaste(sampleTsv);
  assert.equal(parsed.rows.length, 5);
  assert.equal(parsed.rows[0].entry_date, '');
  assert.equal(parsed.rows[0].description, 'Perpindahan dari tahun sebelumnya');
  assert.equal(parsed.rows[0].debit_input, '41.428.027');
  assert.equal(parsed.rows[0].credit_input, '41.007.510');
  assert.equal(parsed.rows[2].debit_input, '1.350.000');
  assert.equal(parsed.rows[3].credit_input, '1.340.000');
  assert.equal(parsed.rows[4].entry_date, '2026-09-30');
  assert.equal(parsed.clampedDates.length, 1);
  assert.ok(parsed.roundedCount >= 2);
});

runTest('[POS+NEG] Helper pagination (paginateItems, clampPage, buildPageTokens)', () => {
  const arr = Array.from({ length: 25 }, (_, i) => i + 1);
  const p1 = paginateItems(arr, 1, 10);
  assert.equal(p1.totalPages, 3);
  assert.deepEqual(p1.items, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);

  const p3 = paginateItems(arr, 99, 10);
  assert.equal(p3.page, 3);
  assert.deepEqual(p3.items, [21, 22, 23, 24, 25]);

  assert.equal(clampPage(0, 25, 10), 1);
  assert.equal(clampPage(5, 0, 10), 1);
  assert.deepEqual(buildPageTokens(1, 3), [1, 2, 3]);
  assert.deepEqual(buildPageTokens(4, 8), [1, 'ellipsis', 3, 4, 5, 'ellipsis', 8]);
});

console.log(`\n══════════════════════════════════════════════════`);
console.log(`Hasil Frontend Unit Tests: ${passed} LULUS, ${failed} GAGAL`);
console.log(`══════════════════════════════════════════════════\n`);

rmSync(tmpDir, { recursive: true, force: true });
if (failed > 0) process.exit(1);
