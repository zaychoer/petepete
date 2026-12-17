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

const {
  formatRupiah,
  formatRupiahInput,
  formatWeight,
  isEmbeddedWebView,
  parseRupiahInput,
} = await import(pathToFileURL(apiBundle).href);
const {
  buildPersonalBillMessage,
  buildRsvpMessage,
  buildShareGroupMessage,
  buildWaUrl,
} = await import(pathToFileURL(waBundle).href);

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

console.log(`\n══════════════════════════════════════════════════`);
console.log(`Hasil Frontend Unit Tests: ${passed} LULUS, ${failed} GAGAL`);
console.log(`══════════════════════════════════════════════════\n`);

rmSync(tmpDir, { recursive: true, force: true });
if (failed > 0) process.exit(1);
