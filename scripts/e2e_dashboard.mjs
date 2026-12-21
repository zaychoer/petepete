#!/usr/bin/env node
/**
 * Petepete v2 - E2E Test Suite untuk Agregasi Lintas Grup:
 * - GET /api/dashboard (Hero Saldo aktif, eksklusi arsip, isolasi multi-host)
 * - GET /api/activity (Filter direction/kind/group_id + cursor pagination)
 */

import fs from 'node:fs';
import assert from 'node:assert/strict';

const BASE = process.env.API_BASE ?? 'http://127.0.0.1:8787';
const ORIGIN = process.env.APP_ORIGIN ?? 'http://localhost:5173';
const WRANGLER_LOG = process.env.WRANGLER_LOG;

let passed = 0;
let failed = 0;

async function test(name, fn) {
  try {
    await fn();
    passed++;
    console.log(`  ✅ ${name}`);
  } catch (err) {
    failed++;
    console.error(`  ❌ ${name}\n     ↳ ${err?.message ?? err}`);
  }
}

async function req(path, { method = 'GET', body, cookie, origin = ORIGIN, headers = {} } = {}) {
  const h = { ...headers };
  if (body !== undefined) h['Content-Type'] = 'application/json';
  if (cookie) h['Cookie'] = cookie;
  if (origin && method !== 'GET' && method !== 'HEAD') h['Origin'] = origin;
  const res = await fetch(`${BASE}${path}`, {
    method,
    headers: h,
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  const text = await res.text();
  let json = null;
  try {
    json = text ? JSON.parse(text) : null;
  } catch {
    json = null;
  }
  return { status: res.status, headers: res.headers, text, json };
}

function countOtpsInLog() {
  if (!WRANGLER_LOG || !fs.existsSync(WRANGLER_LOG)) return 0;
  return [...fs.readFileSync(WRANGLER_LOG, 'utf8').matchAll(/Kode OTP = (\d{6})/g)].length;
}

function readLatestOtpFromLog(prevCount) {
  const matches = [...fs.readFileSync(WRANGLER_LOG, 'utf8').matchAll(/Kode OTP = (\d{6})/g)];
  if (matches.length <= prevCount) return null;
  return matches[matches.length - 1][1];
}

async function loginViaOtp(email, displayName) {
  const before = countOtpsInLog();
  const r1 = await req('/api/auth/email-otp/request', { method: 'POST', body: { email } });
  assert.equal(r1.status, 200, `OTP request gagal (${r1.status}): ${r1.text}`);
  let code = null;
  for (let i = 0; i < 30; i++) {
    code = readLatestOtpFromLog(before);
    if (code) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  assert.ok(code, 'OTP tidak ditemukan di log Wrangler');
  const r2 = await req('/api/auth/email-otp/verify', {
    method: 'POST',
    body: { email, code, display_name: displayName },
  });
  assert.equal(r2.status, 200, `OTP verify gagal (${r2.status}): ${r2.text}`);
  return r2.headers.get('set-cookie').split(';')[0];
}

async function run() {
  console.log('\n🚀 Menjalankan Dashboard & Activity v2 E2E Suite\n');
  const runId = Date.now().toString(36);
  const hostAEmail = `dash_a_${runId}@example.com`;
  const hostBEmail = `dash_b_${runId}@example.com`;

  let cookieA = '';
  let cookieB = '';
  let groupAId = '';

  await test('Unauthenticated /api/dashboard dan /api/activity ditolak 401', async () => {
    const r1 = await req('/api/dashboard');
    const r2 = await req('/api/activity');
    assert.equal(r1.status, 401);
    assert.equal(r2.status, 401);
  });

  await test('Login Host A dan buat grup + transaksi kas masuk & keluar', async () => {
    cookieA = await loginViaOtp(hostAEmail, 'Raka Host A');
    const created = await req('/api/groups', {
      method: 'POST',
      cookie: cookieA,
      body: {
        name: `Mini Soccer A ${runId}`,
        template: 'mini_soccer',
        mode: 'recurring',
        rounding_unit: 1000,
      },
    });
    assert.equal(created.status, 200, created.text);
    groupAId = created.json.data.group.id;

    const inc = await req(`/api/groups/${groupAId}/kas-incomes`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `inc-${runId}` },
      body: { amount: 250000, reason: 'Saldo awal kas Sheet' },
    });
    assert.equal(inc.status, 200, inc.text);

    const exp = await req(`/api/groups/${groupAId}/kas-expenses`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `exp-${runId}` },
      body: { amount: 50000, reason: 'Beli rompi tim' },
    });
    assert.equal(exp.status, 200, exp.text);
  });

  await test('GET /api/dashboard menghitung saldo aktif 3-akun & recent_activity secara akurat', async () => {
    const res = await req('/api/dashboard', { cookie: cookieA });
    assert.equal(res.status, 200, res.text);
    const d = res.json.data;
    assert.equal(d.totals.active_groups_count, 1);
    assert.equal(d.totals.archived_groups_count, 0);
    assert.equal(d.totals.kas_balance, 200000);
    assert.equal(d.totals.treasury_balance, 200000);
    assert.equal(d.totals.total_to_reimburse, 0);
    assert.equal(d.groups.length, 1);
    assert.equal(d.groups[0].id, groupAId);
    assert.equal(d.groups[0].kas_balance, 200000);
    assert.equal(d.groups[0].member_count, 1);
    assert.ok(d.recent_activity.length >= 2, 'Harus memiliki minimal 2 aktivitas');
    assert.ok(d.recent_activity.some((x) => x.kind === 'kas_income' && x.direction === 'in'));
    assert.ok(d.recent_activity.some((x) => x.kind === 'kas_expense' && x.direction === 'out'));
  });

  await test('Isolasi multi-host: Host B tidak melihat data Host A dan ditolak saat probe group_id', async () => {
    cookieB = await loginViaOtp(hostBEmail, 'Budi Host B');
    const dashB = await req('/api/dashboard', { cookie: cookieB });
    assert.equal(dashB.status, 200, dashB.text);
    assert.equal(dashB.json.data.groups.length, 0);
    assert.equal(dashB.json.data.totals.kas_balance, 0);
    assert.equal(dashB.json.data.recent_activity.length, 0);

    const probe = await req(`/api/activity?group_id=${groupAId}`, { cookie: cookieB });
    assert.ok(probe.status === 403 || probe.status === 404, `Expected 403/404, got ${probe.status}`);
  });

  await test('GET /api/activity mendukung filter direction=in/out, kind, dan cursor pagination', async () => {
    const onlyIn = await req('/api/activity?direction=in', { cookie: cookieA });
    assert.equal(onlyIn.status, 200, onlyIn.text);
    assert.ok(onlyIn.json.data.items.length >= 1);
    assert.ok(onlyIn.json.data.items.every((x) => x.direction === 'in'));

    const onlyOut = await req('/api/activity?direction=out', { cookie: cookieA });
    assert.equal(onlyOut.status, 200, onlyOut.text);
    assert.ok(onlyOut.json.data.items.length >= 1);
    assert.ok(onlyOut.json.data.items.every((x) => x.direction === 'out'));

    const page1 = await req('/api/activity?limit=1', { cookie: cookieA });
    assert.equal(page1.status, 200, page1.text);
    assert.equal(page1.json.data.items.length, 1);
    assert.ok(page1.json.data.next_cursor, 'next_cursor wajib ada saat ada halaman berikutnya');

    const page2 = await req(
      `/api/activity?limit=1&cursor=${encodeURIComponent(page1.json.data.next_cursor)}`,
      { cookie: cookieA },
    );
    assert.equal(page2.status, 200, page2.text);
    assert.equal(page2.json.data.items.length, 1);
    assert.notEqual(page1.json.data.items[0].id, page2.json.data.items[0].id);
  });

  await test('Grup yang diarsipkan dikecualikan dari totals Hero aktif namun tetap ada di groups[]', async () => {
    const arch = await req(`/api/groups/${groupAId}`, {
      method: 'PATCH',
      cookie: cookieA,
      body: { status: 'archived' },
    });
    assert.equal(arch.status, 200, arch.text);

    const dash = await req('/api/dashboard', { cookie: cookieA });
    assert.equal(dash.status, 200, dash.text);
    const d = dash.json.data;
    assert.equal(d.totals.active_groups_count, 0);
    assert.equal(d.totals.archived_groups_count, 1);
    assert.equal(d.totals.kas_balance, 0);
    assert.equal(d.totals.treasury_balance, 0);
    assert.equal(d.groups.length, 1);
    assert.equal(d.groups[0].status, 'archived');
  });

  console.log(`\n══════════════════════════════════════════════════`);
  console.log(`Hasil Dashboard & Activity E2E: ${passed} LULUS, ${failed} GAGAL`);
  console.log(`══════════════════════════════════════════════════\n`);
  if (failed > 0) process.exit(1);
}

run().catch((err) => {
  console.error(err);
  process.exit(1);
});
