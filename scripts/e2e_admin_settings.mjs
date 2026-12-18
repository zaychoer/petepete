#!/usr/bin/env node
/**
 * Petepete - E2E Test Suite untuk Pengaturan Admin (/api/admin/*)
 * Menguji:
 * 1. Otorisasi ADMIN_EMAILS (non-admin -> 403, admin -> 200, is_admin di /api/me)
 * 2. Pengaturan kuota dinamis (ubah free_max_active_groups 1 -> 2, Host Gratis bisa buat grup ke-2, lalu grup ke-3 ditolak dengan pesan dinamis)
 * 3. Reset kuota kembali ke 1 agar tidak mempengaruhi suite regresi
 * 4. Upgrade Host Pro & Downgrade ke Gratis (per user dan per grup)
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
  console.log('\n🚀 Menjalankan Admin Settings E2E Suite\n');
  const runId = Date.now().toString(36);
  const normalEmail = `user_${runId}@example.com`;
  const adminEmail = 'admin@petepete.local';

  let normalCookie = '';
  let adminCookie = '';
  let normalUserId = '';
  let group1Id = '';

  await test('[NEG+POS] Non-admin ditolak (403 FORBIDDEN_ADMIN) dan is_admin=false; Admin mendapat is_admin=true & akses 200', async () => {
    normalCookie = await loginViaOtp(normalEmail, 'Host Biasa');
    const meNormal = await req('/api/me', { cookie: normalCookie });
    assert.equal(meNormal.status, 200);
    assert.equal(meNormal.json.data.is_admin, false);
    normalUserId = meNormal.json.data.id;

    const denied = await req('/api/admin/settings', { cookie: normalCookie });
    assert.equal(denied.status, 403, denied.text);
    assert.equal(denied.json.error.code, 'FORBIDDEN_ADMIN');

    adminCookie = await loginViaOtp(adminEmail, 'Super Admin');
    const meAdmin = await req('/api/me', { cookie: adminCookie });
    assert.equal(meAdmin.status, 200);
    assert.equal(meAdmin.json.data.is_admin, true);

    const okSettings = await req('/api/admin/settings', { cookie: adminCookie });
    assert.equal(okSettings.status, 200, okSettings.text);
    assert.equal(okSettings.json.data.settings.free_max_active_groups, 1);
  });

  await test('[POS+NEG] Ubah free_max_active_groups menjadi 2 -> Host Gratis bisa buat 2 grup, grup ke-3 ditolak dengan pesan dinamis', async () => {
    // Validasi negatif: pro < free ditolak
    const badPatch = await req('/api/admin/settings', {
      method: 'PATCH',
      cookie: adminCookie,
      body: {
        free_max_active_groups: 2,
        free_max_active_schedules: 1,
        free_max_participants_per_session: 30,
        pro_max_participants_per_session: 20,
      },
    });
    assert.equal(badPatch.status, 400, badPatch.text);

    // Naikkan batas grup aktif Paket Gratis ke 2
    const patch2 = await req('/api/admin/settings', {
      method: 'PATCH',
      cookie: adminCookie,
      body: {
        free_max_active_groups: 2,
        free_max_active_schedules: 2,
        free_max_participants_per_session: 25,
        pro_max_participants_per_session: 80,
      },
    });
    assert.equal(patch2.status, 200, patch2.text);
    assert.equal(patch2.json.data.settings.free_max_active_groups, 2);

    const g1 = await req('/api/groups', {
      method: 'POST',
      cookie: normalCookie,
      body: { name: `Grup 1 ${runId}`, template: 'futsal', rounding_unit: 1000 },
    });
    assert.equal(g1.status, 200, g1.text);
    group1Id = g1.json.data.group.id;

    const g2 = await req('/api/groups', {
      method: 'POST',
      cookie: normalCookie,
      body: { name: `Grup 2 ${runId}`, template: 'liburan', rounding_unit: 1000 },
    });
    assert.equal(g2.status, 200, g2.text);

    const g3Blocked = await req('/api/groups', {
      method: 'POST',
      cookie: normalCookie,
      body: { name: `Grup 3 ${runId}`, template: 'futsal', rounding_unit: 1000 },
    });
    assert.equal(g3Blocked.status, 403, g3Blocked.text);
    assert.equal(g3Blocked.json.error.code, 'PLAN_LIMIT_ACTIVE_GROUPS');
    assert.ok(g3Blocked.json.error.message.includes('maksimal 2 grup aktif'));
  });

  await test('[POS] Admin mengaktifkan Host Pro untuk Host Biasa -> grup ke-3 langsung diizinkan & mewarisi plan pro', async () => {
    const ov = await req(`/api/admin/overview?q=${encodeURIComponent(normalEmail)}`, {
      cookie: adminCookie,
    });
    assert.equal(ov.status, 200, ov.text);
    assert.ok(ov.json.data.hosts.some((h) => h.id === normalUserId));

    const up = await req(`/api/admin/users/${normalUserId}/plan`, {
      method: 'PATCH',
      cookie: adminCookie,
      body: { plan: 'pro' },
    });
    assert.equal(up.status, 200, up.text);
    assert.equal(up.json.data.plan, 'pro');
    assert.equal(up.json.data.updated_groups_count, 2);

    const g3Ok = await req('/api/groups', {
      method: 'POST',
      cookie: normalCookie,
      body: { name: `Grup 3 Pro ${runId}`, template: 'futsal', rounding_unit: 1000 },
    });
    assert.equal(g3Ok.status, 200, g3Ok.text);
    assert.equal(g3Ok.json.data.group.plan, 'pro');

    // Toggle per-grup (Grup 1 -> free)
    const downG1 = await req(`/api/admin/groups/${group1Id}/plan`, {
      method: 'PATCH',
      cookie: adminCookie,
      body: { plan: 'free' },
    });
    assert.equal(downG1.status, 200, downG1.text);
    assert.equal(downG1.json.data.plan, 'free');

    // Kembalikan pengaturan kuota ke bawaan (1, 1, 20, 60)
    const reset = await req('/api/admin/settings', {
      method: 'PATCH',
      cookie: adminCookie,
      body: {
        free_max_active_groups: 1,
        free_max_active_schedules: 1,
        free_max_participants_per_session: 20,
        pro_max_participants_per_session: 60,
      },
    });
    assert.equal(reset.status, 200, reset.text);
  });

  console.log(`\n══════════════════════════════════════════════════`);
  console.log(`Hasil Admin Settings E2E: ${passed} LULUS, ${failed} GAGAL`);
  console.log(`══════════════════════════════════════════════════\n`);
  if (failed > 0) process.exit(1);
}

run().catch((err) => {
  console.error('Fatal Admin E2E error:', err);
  process.exit(1);
});
