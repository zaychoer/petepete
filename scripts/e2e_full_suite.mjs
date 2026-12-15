#!/usr/bin/env node
/**
 * Petepete MVP — Full End-to-End Positive & Negative Test Suite
 * Menjalankan ~45 skenario positif & negatif langsung terhadap Cloudflare Worker lokal
 * (http://127.0.0.1:8787) + Cloudflare D1 lokal (`workerd`).
 */

import fs from 'node:fs';
import assert from 'node:assert/strict';

const BASE = process.env.API_BASE ?? 'http://127.0.0.1:8787';
const ORIGIN = process.env.APP_ORIGIN ?? 'http://localhost:5173';
const WRANGLER_LOG = process.env.WRANGLER_LOG;

let passed = 0;
let failed = 0;
const failures = [];

async function test(name, fn) {
  try {
    await fn();
    passed++;
    console.log(`  ✅ ${name}`);
  } catch (err) {
    failed++;
    failures.push({ name, error: err?.message ?? String(err) });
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

function readLatestOtpFromLog(prevCount) {
  if (!WRANGLER_LOG || !fs.existsSync(WRANGLER_LOG)) {
    throw new Error(`WRANGLER_LOG tidak ditemukan: ${WRANGLER_LOG}`);
  }
  const content = fs.readFileSync(WRANGLER_LOG, 'utf8');
  const matches = [...content.matchAll(/Kode OTP = (\d{6})/g)];
  if (matches.length <= prevCount) {
    return null;
  }
  return { code: matches[matches.length - 1][1], count: matches.length };
}

function countOtpsInLog() {
  if (!WRANGLER_LOG || !fs.existsSync(WRANGLER_LOG)) return 0;
  const content = fs.readFileSync(WRANGLER_LOG, 'utf8');
  return [...content.matchAll(/Kode OTP = (\d{6})/g)].length;
}

async function loginViaConsoleOtp(email, displayName) {
  const before = countOtpsInLog();
  const r1 = await req('/api/auth/email-otp/request', {
    method: 'POST',
    body: { email },
  });
  assert.equal(r1.status, 200, `OTP request gagal (${r1.status}): ${r1.text}`);

  // Tunggu log Wrangler ter-flush
  let found = null;
  for (let i = 0; i < 20; i++) {
    found = readLatestOtpFromLog(before);
    if (found) break;
    await new Promise((r) => setTimeout(r, 100));
  }
  assert.ok(found, 'Kode OTP 6 digit tidak muncul di log Wrangler');

  const r2 = await req('/api/auth/email-otp/verify', {
    method: 'POST',
    body: { email, code: found.code, display_name: displayName },
  });
  assert.equal(r2.status, 200, `OTP verify gagal (${r2.status}): ${r2.text}`);
  const setCookie = r2.headers.get('set-cookie');
  assert.ok(setCookie && setCookie.includes('petepete_session='), 'Cookie sesi tidak dikembalikan');
  const cookiePair = setCookie.split(';')[0];
  return { cookie: cookiePair, otp: found.code };
}

async function run() {
  const runId = Date.now().toString(36);
  const hostAEmail = `e2e_a_${runId}@example.com`;
  const hostBEmail = `e2e_b_${runId}@example.com`;

  console.log(`\n🚀 Menjalankan Petepete Full E2E Test Suite terhadap ${BASE}\n`);

  // --- 1. Health & Templates ---
  await test('[POS] GET /api/health terkoneksi ke D1', async () => {
    const r = await req('/api/health');
    assert.equal(r.status, 200);
    assert.equal(r.json?.data?.status, 'ok');
    assert.equal(r.json?.data?.database, 'connected');
  });

  await test('[POS] GET /api/templates mengembalikan 6 preset', async () => {
    const r = await req('/api/templates');
    assert.equal(r.status, 200);
    assert.equal(r.json?.data?.length, 6);
  });

  // --- 2. Auth & Anti-CSRF (Negative + Positive) ---
  await test('[NEG] GET /api/me tanpa login -> 401', async () => {
    const r = await req('/api/me');
    assert.equal(r.status, 401);
  });

  await test('[NEG] POST /api/auth/email-otp/request format email invalid -> 400', async () => {
    const r = await req('/api/auth/email-otp/request', {
      method: 'POST',
      body: { email: 'bukan-email' },
    });
    assert.equal(r.status, 400);
  });

  await test('[NEG] POST /api/auth/email-otp/request Origin lintas domain (CSRF) -> 403', async () => {
    const r = await req('/api/auth/email-otp/request', {
      method: 'POST',
      origin: 'https://evil-attacker.example',
      body: { email: hostAEmail },
    });
    assert.equal(r.status, 403);
  });

  let cookieA = '';
  let otpA = '';
  await test('[POS] Login Host A via Email OTP 6 digit & dapat cookie sesi', async () => {
    const res = await loginViaConsoleOtp(hostAEmail, 'Host Alpha');
    cookieA = res.cookie;
    otpA = res.otp;
    const me = await req('/api/me', { cookie: cookieA });
    assert.equal(me.status, 200);
    assert.equal(me.json?.data?.display_name, 'Host Alpha');
  });

  await test('[NEG] Cooldown 60 detik saat minta OTP ulang terlalu cepat -> 429', async () => {
    const r = await req('/api/auth/email-otp/request', {
      method: 'POST',
      body: { email: hostAEmail },
    });
    assert.equal(r.status, 429);
  });

  await test('[NEG] Reuse kode OTP yang sudah dipakai -> 401', async () => {
    const r = await req('/api/auth/email-otp/verify', {
      method: 'POST',
      body: { email: hostAEmail, code: otpA },
    });
    assert.equal(r.status, 401);
  });

  await test('[NEG] PATCH /api/me nama kosong -> 400', async () => {
    const r = await req('/api/me', { method: 'PATCH', cookie: cookieA, body: { display_name: '   ' } });
    assert.equal(r.status, 400);
  });

  let cookieB = '';
  await test('[POS] Login Host B via Email OTP untuk uji isolasi multi-grup', async () => {
    const res = await loginViaConsoleOtp(hostBEmail, 'Host Beta');
    cookieB = res.cookie;
  });

  // --- 3. Groups, Onboarding One-Off, Free Plan Limits & Cross-Tenant Isolation ---
  let gidA = '';
  let sidA = '';
  let shareTokenA = '';

  await test('[NEG] POST /api/groups template tidak valid -> 400', async () => {
    const r = await req('/api/groups', {
      method: 'POST',
      cookie: cookieA,
      body: { name: 'Bad', template: 'kriptokoin', mode: 'recurring' },
    });
    assert.equal(r.status, 400);
  });

  await test('[POS] POST /api/groups mode one_off membuat Grup + Sesi awal atomik', async () => {
    const r = await req('/api/groups', {
      method: 'POST',
      cookie: cookieA,
      body: {
        name: `Vila E2E ${runId}`,
        template: 'liburan',
        mode: 'one_off',
        rounding_unit: 500,
        initial_session: {
          title: 'Outing Vila E2E',
          starts_at: '2026-12-12T00:00:00Z',
          ends_at: '2026-12-13T23:59:59Z',
          target_budget: 3700000,
        },
      },
    });
    assert.equal(r.status, 200, r.text);
    gidA = r.json.data.group.id;
    sidA = r.json.data.initial_session_id;
    shareTokenA = r.json.data.group.share_token;
    assert.ok(gidA && sidA && shareTokenA);
  });

  await test('[NEG] Guardrail Paket Gratis: Host A tidak bisa buat grup aktif ke-2 -> 403', async () => {
    const r = await req('/api/groups', {
      method: 'POST',
      cookie: cookieA,
      body: { name: 'Grup Kedua Terlarang', template: 'futsal', mode: 'recurring' },
    });
    assert.equal(r.status, 403);
    assert.equal(r.json?.error?.code, 'PLAN_LIMIT_ACTIVE_GROUPS');
  });

  await test('[NEG] Isolasi 2 Grup: Host B ditolak baca/ubah Grup & Sesi Host A -> 403', async () => {
    const r1 = await req(`/api/groups/${gidA}`, { cookie: cookieB });
    assert.equal(r1.status, 403);
    const r2 = await req(`/api/sessions/${sidA}`, { cookie: cookieB });
    assert.equal(r2.status, 403);
    const r3 = await req(`/api/groups/${gidA}/members`, {
      method: 'POST',
      cookie: cookieB,
      body: { display_name: 'Penyusup', role: 'member' },
    });
    assert.equal(r3.status, 403);
  });

  // --- 4. Members, Group Settings & Schedules ---
  let hostMemberId = '';
  let andiId = '';
  let budiId = '';
  let citraId = '';
  let dediId = '';

  await test('[POS] Tambah Anggota (Andi, Budi 2x, Citra) & Tamu (Dedi) + normalisasi WA', async () => {
    const list0 = await req(`/api/groups/${gidA}/members`, { cookie: cookieA });
    hostMemberId = list0.json.data[0].id;

    const rAndi = await req(`/api/groups/${gidA}/members`, {
      method: 'POST',
      cookie: cookieA,
      body: { display_name: 'Andi', phone: '0812-3456-7890', role: 'member', default_weight_centi: 100 },
    });
    assert.equal(rAndi.status, 200);
    assert.equal(rAndi.json.data.phone, '6281234567890');
    andiId = rAndi.json.data.id;

    const rBudi = await req(`/api/groups/${gidA}/members`, {
      method: 'POST',
      cookie: cookieA,
      body: { display_name: 'Budi', role: 'member', default_weight_centi: 200 },
    });
    budiId = rBudi.json.data.id;

    const rCitra = await req(`/api/groups/${gidA}/members`, {
      method: 'POST',
      cookie: cookieA,
      body: { display_name: 'Citra', role: 'member', default_weight_centi: 100 },
    });
    citraId = rCitra.json.data.id;

    const rDedi = await req(`/api/groups/${gidA}/members`, {
      method: 'POST',
      cookie: cookieA,
      body: { display_name: 'Dedi', role: 'guest', default_weight_centi: 100 },
    });
    dediId = rDedi.json.data.id;
  });

  await test('[NEG] Tidak boleh menghapus Host grup -> 400', async () => {
    const r = await req(`/api/groups/${gidA}/members/${hostMemberId}`, {
      method: 'DELETE',
      cookie: cookieA,
    });
    assert.equal(r.status, 400);
  });

  await test('[NEG] PATCH /api/groups/:gid rounding_unit ilegal (333) -> 400', async () => {
    const r = await req(`/api/groups/${gidA}`, {
      method: 'PATCH',
      cookie: cookieA,
      body: { rounding_unit: 333 },
    });
    assert.equal(r.status, 400);
  });

  await test('[POS] PATCH /api/groups/:gid simpan Instruksi Pembayaran & opt-in WA Host', async () => {
    const r = await req(`/api/groups/${gidA}`, {
      method: 'PATCH',
      cookie: cookieA,
      body: {
        rounding_unit: 1000,
        payment_instructions: {
          accounts: [{ label: 'BCA', number: '1234567890', holder: 'Host Alpha' }],
          host_wa_opt_in: '081111222233',
          note: 'Tulis nama di berita transfer',
        },
      },
    });
    assert.equal(r.status, 200);
    assert.equal(r.json.data.payment_instructions.host_wa_opt_in, '6281111222233');
  });

  await test('[POS+NEG] Jadwal Rutin: RRULE invalid -> 400; 1 jadwal sukses; jadwal ke-2 di paket Gratis -> 403', async () => {
    const bad = await req(`/api/groups/${gidA}/schedules`, {
      method: 'POST',
      cookie: cookieA,
      body: { name: 'Bad', rrule: 'FREQ=HOURLY', default_start_time: '20:00' },
    });
    assert.equal(bad.status, 400);

    const ok1 = await req(`/api/groups/${gidA}/schedules`, {
      method: 'POST',
      cookie: cookieA,
      body: { name: 'Rutin Kamis', rrule: 'FREQ=WEEKLY;BYDAY=TH', default_start_time: '20:00', lead_days: 3 },
    });
    assert.equal(ok1.status, 200);

    const limit2 = await req(`/api/groups/${gidA}/schedules`, {
      method: 'POST',
      cookie: cookieA,
      body: { name: 'Rutin Sabtu', rrule: 'FREQ=WEEKLY;BYDAY=SA', default_start_time: '09:00', lead_days: 3 },
    });
    assert.equal(limit2.status, 403);
    assert.equal(limit2.json?.error?.code, 'PLAN_LIMIT_SCHEDULES');
  });

  // --- 5. Sessions, ETag 304, Costs, Participants, Public RSVP & Preview ---
  let rsvpToken = '';
  let sessionEtag = '';

  await test('[POS] GET /api/sessions/:sid mengembalikan ETag dan 304 Not Modified saat If-None-Match cocok', async () => {
    const r1 = await req(`/api/sessions/${sidA}`, { cookie: cookieA });
    assert.equal(r1.status, 200);
    rsvpToken = r1.json.data.session.rsvp_token;
    sessionEtag = r1.headers.get('etag');
    assert.ok(sessionEtag && sessionEtag.startsWith('W/"v'));

    const r304 = await req(`/api/sessions/${sidA}`, {
      cookie: cookieA,
      headers: { 'If-None-Match': sessionEtag },
    });
    assert.equal(r304.status, 304);
  });

  await test('[POS] Atur peserta sesi (Host non-billed, Andi 1x, Budi 2x, Citra 1x, Dedi Custom Share Rp150k)', async () => {
    const ops = [
      [hostMemberId, { is_billed: false, weight_centi: 100, custom_amount: null }],
      [andiId, { is_billed: true, weight_centi: 100, custom_amount: null }],
      [budiId, { is_billed: true, weight_centi: 200, custom_amount: null }],
      [citraId, { is_billed: true, weight_centi: 100, custom_amount: null }],
      [dediId, { is_billed: true, weight_centi: 100, custom_amount: 150000 }],
    ];
    for (const [mid, body] of ops) {
      const r = await req(`/api/sessions/${sidA}/participants/${mid}`, {
        method: 'PUT',
        cookie: cookieA,
        body,
      });
      assert.equal(r.status, 200, r.text);
    }
  });

  await test('[NEG] Custom Share negatif -> 400; qty 0 -> 400; subset memasukkan peserta Custom Share -> 400', async () => {
    const badCustom = await req(`/api/sessions/${sidA}/participants/${dediId}`, {
      method: 'PUT',
      cookie: cookieA,
      body: { is_billed: true, weight_centi: 100, custom_amount: -5000 },
    });
    assert.equal(badCustom.status, 400);

    const badQty = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: { category: 'Vila', label: 'Bad Qty', quantity: 0, unit_price: 100000, scope: 'all' },
    });
    assert.equal(badQty.status, 400);

    const badSubset = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: {
        category: 'Minum',
        label: 'Kopi',
        quantity: 1,
        unit_price: 90000,
        paid_by_member_id: citraId,
        scope: 'subset',
        subset_member_ids: [andiId, dediId],
      },
    });
    assert.equal(badSubset.status, 400);
  });

  await test('[POS] Catat 3 Cost Items (all + qty×harga + subset) & Preview lolos kalkulasi eksak + surplus Kas', async () => {
    const c1 = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: { category: 'Penginapan / Vila', label: 'Sewa Vila', quantity: 1, unit_price: 1000000, paid_by_member_id: budiId, scope: 'all' },
    });
    assert.equal(c1.status, 200);

    const c2 = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: { category: 'Logistik & Makan', label: 'Galon Air', quantity: 4, unit_price: 25000, paid_by_member_id: andiId, scope: 'all' },
    });
    assert.equal(c2.status, 200);
    assert.equal(c2.json.data.total_amount, 100000);

    const c3 = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: {
        category: 'Logistik & Makan',
        label: 'Kopi Spesial',
        quantity: 1,
        unit_price: 90000,
        paid_by_member_id: citraId,
        scope: 'subset',
        subset_member_ids: [andiId, citraId],
      },
    });
    assert.equal(c3.status, 200);

    const prev = await req(`/api/sessions/${sidA}/preview`, { cookie: cookieA });
    assert.equal(prev.status, 200);
    assert.equal(prev.json.data.valid, true);
    assert.equal(prev.json.data.preview.total_cost, 1190000);
    // Rounding 1000 -> Andi 283.000, Citra 283.000, Budi 475.000, Dedi 150.000 -> total 1.191.000 -> kas_delta = +1.000!
    assert.equal(prev.json.data.preview.kas_delta, 1000);
  });

  await test('[POS+NEG] Public RSVP bebas PII, privacy headers aktif, tolak status ilegal, terima RSVP valid', async () => {
    const g = await req(`/api/public/rsvp/${rsvpToken}`);
    assert.equal(g.status, 200);
    assert.equal(g.headers.get('referrer-policy'), 'no-referrer');
    assert.equal(g.headers.get('x-robots-tag'), 'noindex, nofollow');
    assert.ok(!g.text.includes('6281234567890'), 'Nomor WA anggota bocor di public RSVP!');
    assert.ok(!g.text.includes(hostAEmail), 'Email Host bocor di public RSVP!');

    const bad = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { member_id: andiId, rsvp: 'mungkin_dong' },
    });
    assert.equal(bad.status, 400);

    const ok = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { member_id: andiId, rsvp: 'yes' },
    });
    assert.equal(ok.status, 200);
  });

  // --- 6. Issue, Idempotency, Lock, Cancel-Issue & Re-Issue ---
  await test('[NEG] POST /api/sessions/:sid/issue tanpa Idempotency-Key -> 400', async () => {
    const r = await req(`/api/sessions/${sidA}/issue`, { method: 'POST', cookie: cookieA });
    assert.equal(r.status, 400);
  });

  let issuedTxnId = '';
  await test('[POS] Issue sesi atomik + replay idempoten tidak menduplikasi tagihan', async () => {
    const idem = `idem_issue_${runId}_1`;
    const r1 = await req(`/api/sessions/${sidA}/issue`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': idem },
    });
    assert.equal(r1.status, 200, r1.text);
    assert.equal(r1.json.data.idempotent_replay ?? false, false);
    issuedTxnId = r1.json.data.txn_id;
    assert.ok(issuedTxnId, 'txn_id wajib ada pada respons issue');

    const r2 = await req(`/api/sessions/${sidA}/issue`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': idem },
    });
    assert.equal(r2.status, 200);
    assert.equal(r2.json.data.idempotent_replay, true);
    assert.equal(r2.json.data.txn_id, issuedTxnId);
  });

  await test('[NEG] Sesi sudah billed: mutasi biaya -> 409; Public RSVP -> 409', async () => {
    const rCost = await req(`/api/sessions/${sidA}/costs`, {
      method: 'POST',
      cookie: cookieA,
      body: { category: 'Lainnya', label: 'Telat', quantity: 1, unit_price: 10000, scope: 'all' },
    });
    assert.equal(rCost.status, 409);

    const rRsvp = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { member_id: citraId, rsvp: 'yes' },
    });
    assert.equal(rRsvp.status, 409);
  });

  await test('[NEG+POS] Cancel-issue wajib alasan -> 400; dengan alasan -> draft; lalu re-issue sukses (partial unique index)', async () => {
    const noReason = await req(`/api/sessions/${sidA}/cancel-issue`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: '   ' },
    });
    assert.equal(noReason.status, 400);

    const cancelled = await req(`/api/sessions/${sidA}/cancel-issue`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: 'Uji batal & terbit ulang' },
    });
    assert.equal(cancelled.status, 200, cancelled.text);

    const reissued = await req(`/api/sessions/${sidA}/issue`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `idem_issue_${runId}_2` },
    });
    assert.equal(reissued.status, 200, reissued.text);
    issuedTxnId = reissued.json.data.txn_id;
    assert.ok(issuedTxnId, 'txn_id wajib ada pada respons re-issue');
  });

  // --- 7. Payments, Overpay Rejection, Auto-Settle & Cancel-Issue Guard ---
  let bills = [];
  let firstPaymentTxnId = '';
  let sampleBillToken = '';

  await test('[POS+NEG] Cicilan bertahap, tolak overpay/metode ilegal, tolak cancel-issue saat ada bayar aktif, auto-settle saat semua lunas', async () => {
    const s = await req(`/api/sessions/${sidA}`, { cookie: cookieA });
    bills = s.json.data.bills;
    const openBills = bills.filter((b) => b.remaining_due > 0);
    assert.ok(openBills.length >= 2);
    const firstBill = openBills[0];
    sampleBillToken = firstBill.bill_token;

    // Negatif: tanpa Idempotency-Key -> 400
    const noIdem = await req(`/api/bills/${firstBill.id}/payments`, {
      method: 'POST',
      cookie: cookieA,
      body: { amount: 10000, method: 'cash' },
    });
    assert.equal(noIdem.status, 400);

    // Negatif: overpay -> 400
    const overpay = await req(`/api/bills/${firstBill.id}/payments`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `pay_over_${runId}` },
      body: { amount: firstBill.remaining_due + 1, method: 'bank_transfer' },
    });
    assert.equal(overpay.status, 400);

    // Negatif: metode invalid -> 400
    const badMethod = await req(`/api/bills/${firstBill.id}/payments`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `pay_badm_${runId}` },
      body: { amount: 10000, method: 'bitcoin' },
    });
    assert.equal(badMethod.status, 400);

    // Positif: cicilan pertama 50.000 -> partial
    const p1 = await req(`/api/bills/${firstBill.id}/payments`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `pay_p1_${runId}` },
      body: { amount: 50000, method: 'bank_transfer', notes: 'DP 1' },
    });
    assert.equal(p1.status, 200, p1.text);
    assert.equal(p1.json.data.bill_status, 'partial');
    firstPaymentTxnId = p1.json.data.ledger_txn_id;

    // Negatif: cancel-issue wajib ditolak (409) karena sudah ada payment aktif
    const blockedCancel = await req(`/api/sessions/${sidA}/cancel-issue`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: 'Coba batal setelah ada pembayaran' },
    });
    assert.equal(blockedCancel.status, 409);

    // Lunasi sisa semua tagihan terbuka -> sesi otomatis settled
    const p1Rest = await req(`/api/bills/${firstBill.id}/payments`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `pay_p1_rest_${runId}` },
      body: { amount: firstBill.remaining_due - 50000, method: 'ewallet_qris' },
    });
    assert.equal(p1Rest.status, 200);
    assert.equal(p1Rest.json.data.bill_status, 'paid');

    let settledFlag = p1Rest.json.data.session_settled;
    for (let i = 1; i < openBills.length; i++) {
      const b = openBills[i];
      const pr = await req(`/api/bills/${b.id}/payments`, {
        method: 'POST',
        cookie: cookieA,
        headers: { 'Idempotency-Key': `pay_other_${i}_${runId}` },
        body: { amount: b.remaining_due, method: 'cash' },
      });
      assert.equal(pr.status, 200, pr.text);
      settledFlag = pr.json.data.session_settled;
    }
    assert.equal(settledFlag, true, 'Sesi harus otomatis settled setelah seluruh tagihan lunas');
  });

  // --- 8. Reimbursements, Kas Expenses, Reversal & Double-Entry Zero-Sum Check ---
  await test('[POS+NEG] Penggantian penalang: tolak tanpa kredit & over-credit; terima penggantian Budi', async () => {
    const noCredit = await req(`/api/groups/${gidA}/reimbursements`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `reimb_no_${runId}` },
      body: { member_id: dediId, amount: 10000 },
    });
    assert.equal(noCredit.status, 400);

    const overCredit = await req(`/api/groups/${gidA}/reimbursements`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `reimb_over_${runId}` },
      body: { member_id: budiId, amount: 9999999 },
    });
    assert.equal(overCredit.status, 400);

    const ok = await req(`/api/groups/${gidA}/reimbursements`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `reimb_ok_${runId}` },
      body: { member_id: budiId, amount: 200000, notes: 'Ganti sebagian DP vila' },
    });
    assert.equal(ok.status, 200, ok.text);
  });

  await test('[POS+NEG] Pengeluaran Kas: wajib alasan & <= saldo kas (Rp1.000)', async () => {
    const noReason = await req(`/api/groups/${gidA}/kas-expenses`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `kas_nr_${runId}` },
      body: { amount: 500, reason: '' },
    });
    assert.equal(noReason.status, 400);

    const overKas = await req(`/api/groups/${gidA}/kas-expenses`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `kas_over_${runId}` },
      body: { amount: 50000, reason: 'Melebihi kas' },
    });
    assert.equal(overKas.status, 400);

    const okKas = await req(`/api/groups/${gidA}/kas-expenses`, {
      method: 'POST',
      cookie: cookieA,
      headers: { 'Idempotency-Key': `kas_ok_${runId}` },
      body: { amount: 500, reason: 'Biaya admin transfer' },
    });
    assert.equal(okKas.status, 200, okKas.text);
    assert.equal(okKas.json.data.remaining_kas, 500);
  });

  await test('[POS+NEG] Reversal pembayaran membuka kembali tagihan & sesi settled->billed, tolak double-reversal & session_issue', async () => {
    const revIssue = await req(`/api/groups/${gidA}/ledger/${issuedTxnId}/reverse`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: 'Harusnya ditolak pakai USE_CANCEL_ISSUE' },
    });
    assert.equal(revIssue.status, 400);
    assert.equal(revIssue.json?.error?.code, 'USE_CANCEL_ISSUE');

    const revPay = await req(`/api/groups/${gidA}/ledger/${firstPaymentTxnId}/reverse`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: 'Mutasi bank belum masuk' },
    });
    assert.equal(revPay.status, 200, revPay.text);
    assert.equal(revPay.json.data.reopened_session_id, sidA);

    const dupRev = await req(`/api/groups/${gidA}/ledger/${firstPaymentTxnId}/reverse`, {
      method: 'POST',
      cookie: cookieA,
      body: { reason: 'Coba double reverse' },
    });
    assert.equal(dupRev.status, 409);
    assert.equal(dupRev.json?.error?.code, 'ALREADY_REVERSED');
  });

  await test('[POS] Keseimbangan Double-Entry 3-Akun (SUM semua akun === 0) & Cursor Pagination Ledger', async () => {
    const bal = await req(`/api/groups/${gidA}/balances`, { cookie: cookieA });
    assert.equal(bal.status, 200);
    const d = bal.json.data;
    const sumMembers = d.members.reduce((acc, m) => acc + m.balance, 0);
    assert.equal(
      sumMembers + d.kas_balance + d.raw_holding_balance,
      0,
      'Total saldo 3 akun buku kas grup WAJIB selalu tepat 0',
    );

    const page1 = await req(`/api/groups/${gidA}/ledger?limit=2`, { cookie: cookieA });
    assert.equal(page1.status, 200);
    assert.equal(page1.json.data.items.length, 2);
    assert.ok(page1.json.data.next_cursor);

    const page2 = await req(
      `/api/groups/${gidA}/ledger?limit=2&cursor=${encodeURIComponent(page1.json.data.next_cursor)}`,
      { cookie: cookieA },
    );
    assert.equal(page2.status, 200);
    assert.ok(page2.json.data.items.length >= 1);
    assert.notEqual(page2.json.data.items[0].id, page1.json.data.items[0].id);
  });

  // --- 9. Public Bill, Public Share (Zero-PII), Metrics, Reminders, Archive & UU PDP ---
  await test('[POS] Public Bill & Public Share: bebas PII anggota lain, privacy headers aktif, tercatat di metrik', async () => {
    const pb = await req(`/api/public/bills/${sampleBillToken}`);
    assert.equal(pb.status, 200);
    assert.equal(pb.headers.get('referrer-policy'), 'no-referrer');
    assert.equal(pb.headers.get('x-robots-tag'), 'noindex, nofollow');
    assert.ok(!pb.text.includes('6281234567890'), 'Nomor WA anggota bocor di Public Bill!');
    assert.ok(!pb.text.includes(hostAEmail), 'Email Host bocor di Public Bill!');

    const ps = await req(`/api/public/share/${shareTokenA}`);
    assert.equal(ps.status, 200);
    assert.equal(ps.headers.get('referrer-policy'), 'no-referrer');
    assert.ok(!ps.text.includes('6281234567890'), 'Nomor WA anggota bocor di Public Share!');
    assert.ok(!ps.text.includes(hostAEmail), 'Email Host bocor di Public Share!');

    const met = await req(`/api/groups/${gidA}/metrics`, { cookie: cookieA });
    assert.equal(met.status, 200);
    assert.ok(met.json.data.metrics.public_views_total >= 3);
    assert.ok(met.json.data.metrics.total_issued_bills >= 4);

    const rem = await req(`/api/groups/${gidA}/reminders`, { cookie: cookieA });
    assert.equal(rem.status, 200);
    assert.ok(Array.isArray(rem.json.data));
  });

  await test('[NEG+POS] UU PDP Delete Account ditolak saat ada sesi billed (409); Archive menonaktifkan tautan publik (404); Host B hapus akun permanen', async () => {
    // Host A masih punya sesi 'billed' (dibuka lagi oleh reversal) -> DELETE /api/me wajib ditolak!
    const blockedDel = await req('/api/me', {
      method: 'DELETE',
      cookie: cookieA,
      body: { archive_active_groups: true },
    });
    assert.equal(blockedDel.status, 409);

    // Arsipkan Grup A -> tautan publik wajib 404
    const arch = await req(`/api/groups/${gidA}`, {
      method: 'PATCH',
      cookie: cookieA,
      body: { status: 'archived' },
    });
    assert.equal(arch.status, 200);

    const share404 = await req(`/api/public/share/${shareTokenA}`);
    assert.equal(share404.status, 404);
    const bill404 = await req(`/api/public/bills/${sampleBillToken}`);
    assert.equal(bill404.status, 404);
    const rsvp404 = await req(`/api/public/rsvp/${rsvpToken}`);
    assert.equal(rsvp404.status, 404);

    // Host B tidak punya sesi billed -> hapus akun permanen sukses & sesi langsung dicabut (401)
    const delB = await req('/api/me', {
      method: 'DELETE',
      cookie: cookieB,
      body: { archive_active_groups: true },
    });
    assert.equal(delB.status, 200, delB.text);

    const meBAfter = await req('/api/me', { cookie: cookieB });
    assert.equal(meBAfter.status, 401);
  });

  console.log(`\n══════════════════════════════════════════════════`);
  console.log(`Hasil Full E2E Suite: ${passed} LULUS, ${failed} GAGAL`);
  console.log(`══════════════════════════════════════════════════\n`);

  if (failed > 0) {
    process.exit(1);
  }
}

run().catch((err) => {
  console.error('Fatal E2E runner error:', err);
  process.exit(1);
});
