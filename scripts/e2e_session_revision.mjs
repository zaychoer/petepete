#!/usr/bin/env node
/**
 * Petepete - End-to-End Positive & Negative Test Suite untuk Revisi Tagihan (Session Revision)
 * Menjalankan seluruh skenario terhadap Cloudflare Worker lokal (http://127.0.0.1:8787) + D1 lokal.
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
  if (matches.length <= prevCount) return null;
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

  let found = null;
  for (let i = 0; i < 30; i++) {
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
  return { cookie: setCookie.split(';')[0] };
}

let idemSeq = 1;
function idem(prefix = 'rev') {
  return `${prefix}_${Date.now()}_${idemSeq++}`;
}

async function run() {
  console.log('\n🚀 Menjalankan Session Revision E2E Suite (Positive & Negative)\n');

  const runId = Date.now().toString(36);
  const { cookie } = await loginViaConsoleOtp(`e2e_rev_${runId}@example.com`, 'Andi Host');

  // Setup Grup A untuk skenario 1, 2, 4, 5
  let gid = '';
  let shareToken = '';
  let hostMid = '';
  let budiMid = '';
  let citraMid = '';
  let doniMid = '';
  let s1Id = '';
  let cost1Id = '';
  let budiBillId = '';
  let budiBillToken = '';
  let citraBillId = '';
  let citraBillToken = '';
  let rev1TxnId = '';

  await test('[SETUP] Buat grup, anggota (Host, Budi, Citra, Doni), sesi S1 & terbitkan lalu lunasi penuh', async () => {
    const g = await req('/api/groups', {
      method: 'POST',
      cookie,
      body: { name: `Outing Vila ${runId}`, template: 'liburan', rounding_unit: 1000 },
    });
    assert.equal(g.status, 200, g.text);
    gid = g.json.data.group.id;
    shareToken = g.json.data.group.share_token;

    const addMem = async (name) => {
      const r = await req(`/api/groups/${gid}/members`, {
        method: 'POST',
        cookie,
        body: { display_name: name, role: 'member' },
      });
      assert.equal(r.status, 200, r.text);
      return r.json.data.id;
    };
    budiMid = await addMem('Budi');
    citraMid = await addMem('Citra');
    doniMid = await addMem('Doni');

    const s = await req(`/api/groups/${gid}/sessions`, {
      method: 'POST',
      cookie,
      body: { title: 'Outing Vila Puncak', starts_at: '2026-12-20T10:00:00Z' },
    });
    assert.equal(s.status, 200, s.text);
    s1Id = s.json.data.id;

    const ws0 = await req(`/api/sessions/${s1Id}`, { cookie });
    assert.equal(ws0.status, 200, ws0.text);
    hostMid = ws0.json.data.host_member_id;

    // Doni tidak ikut dulu di S1 awal
    const setDoni = await req(`/api/sessions/${s1Id}/participants/${doniMid}`, {
      method: 'PUT',
      cookie,
      body: { is_billed: false, weight_centi: 100, custom_amount: null },
    });
    assert.equal(setDoni.status, 200, setDoni.text);

    // Tambah biaya vila Rp 300.000 ditalangi Host
    const c1 = await req(`/api/sessions/${s1Id}/costs`, {
      method: 'POST',
      cookie,
      body: {
        category: 'Akomodasi',
        label: 'DP Vila Puncak',
        quantity: 1,
        unit_price: 300000,
        paid_by_member_id: hostMid,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    assert.equal(c1.status, 200, c1.text);
    cost1Id = c1.json.data.id;

    // Terbitkan tagihan
    const iss = await req(`/api/sessions/${s1Id}/issue`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('iss') },
    });
    assert.equal(iss.status, 200, iss.text);

    const ws1 = await req(`/api/sessions/${s1Id}`, { cookie });
    const budiBill = ws1.json.data.bills.find((b) => b.member_id === budiMid);
    const citraBill = ws1.json.data.bills.find((b) => b.member_id === citraMid);
    assert.equal(budiBill.remaining_due, 100000);
    assert.equal(citraBill.remaining_due, 100000);
    budiBillId = budiBill.id;
    budiBillToken = budiBill.bill_token;
    citraBillId = citraBill.id;
    citraBillToken = citraBill.bill_token;

    // Lunasi Budi & Citra -> sesi jadi settled
    for (const bid of [budiBillId, citraBillId]) {
      const p = await req(`/api/bills/${bid}/payments`, {
        method: 'POST',
        cookie,
        headers: { 'Idempotency-Key': idem('pay') },
        body: { amount: 100000, method: 'bank_transfer', notes: 'Lunas awal' },
      });
      assert.equal(p.status, 200, p.text);
    }

    const ws2 = await req(`/api/sessions/${s1Id}`, { cookie });
    assert.equal(ws2.json.data.session.status, 'settled');
  });

  await test('[POS-1] Revisi tambah biaya pada sesi settled membuka ulang paid -> partial dan settled -> billed', async () => {
    const ws = await req(`/api/sessions/${s1Id}`, { cookie });
    const ver = ws.json.data.session.rsvp_version;
    const payload = {
      cost_items: [
        {
          id: cost1Id,
          category: 'Akomodasi',
          label: 'DP Vila Puncak',
          quantity: 1,
          unit_price: 300000,
          paid_by_member_id: hostMid,
          scope: 'all',
          subset_member_ids: [],
        },
        {
          id: null,
          category: 'Konsumsi',
          label: 'Belanja BBQ Malam',
          quantity: 1,
          unit_price: 150000,
          paid_by_member_id: hostMid,
          scope: 'all',
          subset_member_ids: [],
        },
      ],
      participants: [
        { member_id: hostMid, is_billed: true, weight_centi: 100, custom_amount: null },
        { member_id: budiMid, is_billed: true, weight_centi: 100, custom_amount: null },
        { member_id: citraMid, is_billed: true, weight_centi: 100, custom_amount: null },
        { member_id: doniMid, is_billed: false, weight_centi: 100, custom_amount: null },
      ],
    };

    const prev = await req(`/api/sessions/${s1Id}/revise/preview`, {
      method: 'POST',
      cookie,
      body: payload,
    });
    assert.equal(prev.status, 200, prev.text);
    assert.equal(prev.json.data.valid, true);
    assert.equal(prev.json.data.summary.prev_total_cost, 300000);
    assert.equal(prev.json.data.summary.new_total_cost, 450000);
    assert.equal(prev.json.data.summary.next_session_status, 'billed');

    const budiDiff = prev.json.data.member_diffs.find((d) => d.member_id === budiMid);
    assert.equal(budiDiff.prev_status, 'paid');
    assert.equal(budiDiff.new_status, 'partial');
    assert.equal(budiDiff.paid_amount, 100000);
    assert.equal(budiDiff.new_remaining_due, 50000);

    const app = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('apply1') },
      body: { ...payload, reason: 'Tambah belanja BBQ malam', expected_rsvp_version: ver },
    });
    assert.equal(app.status, 200, app.text);
    assert.equal(app.json.data.revision_no, 1);
    assert.equal(app.json.data.status, 'billed');
    rev1TxnId = app.json.data.ledger_txn_id;
    assert.ok(rev1TxnId, 'ledger_txn_id harus terisi');

    const wsAfter = await req(`/api/sessions/${s1Id}`, { cookie });
    assert.equal(wsAfter.json.data.session.status, 'billed');
    assert.equal(wsAfter.json.data.session.revision_count, 1);
    assert.equal(wsAfter.json.data.revisions.length, 1);
    const budiBill = wsAfter.json.data.bills.find((b) => b.member_id === budiMid);
    assert.equal(budiBill.id, budiBillId, 'Bill ID harus tetap sama');
    assert.equal(budiBill.bill_token, budiBillToken, 'bill_token harus tetap sama');
    assert.equal(budiBill.paid_amount, 100000);
    assert.equal(budiBill.remaining_due, 50000);
    assert.equal(budiBill.status, 'partial');

    // Verifikasi ledger menampilkan kind='session_revision' dan filter ?kind=session_revision bekerja
    const ldg = await req(`/api/groups/${gid}/ledger?kind=session_revision`, { cookie });
    assert.equal(ldg.status, 200, ldg.text);
    assert.equal(ldg.json.data.items.length, 1);
    assert.equal(ldg.json.data.items[0].kind, 'session_revision');
    assert.equal(ldg.json.data.items[0].can_reverse, false);
    assert.ok(ldg.json.data.items[0].summary_text.includes('Tambah belanja BBQ malam'));
  });

  await test('[NEG-1] Direct reversal pada ledger session_revision ditolak dengan 400 USE_SESSION_REVISION_OR_CANCEL', async () => {
    const r = await req(`/api/groups/${gid}/ledger/${rev1TxnId}/reverse`, {
      method: 'POST',
      cookie,
      body: { reason: 'Coba balik langsung' },
    });
    assert.equal(r.status, 400, r.text);
    assert.equal(r.json.error.code, 'USE_SESSION_REVISION_OR_CANCEL');
  });

  await test('[NEG-2] STALE_SESSION_VERSION menolak expected_rsvp_version lama dengan 409', async () => {
    const ws = await req(`/api/sessions/${s1Id}`, { cookie });
    const staleVer = ws.json.data.session.rsvp_version - 1;
    const r = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('stale') },
      body: {
        cost_items: ws.json.data.cost_items.map((c) => ({
          id: c.id,
          category: c.category,
          label: c.label,
          quantity: c.quantity,
          unit_price: c.unit_price,
          paid_by_member_id: c.paid_by_member_id,
          scope: c.scope,
          subset_member_ids: c.subset_member_ids,
        })),
        participants: ws.json.data.participants.map((p) => ({
          member_id: p.member_id,
          is_billed: p.is_billed,
          weight_centi: p.weight_centi,
          custom_amount: p.custom_amount,
        })),
        reason: 'Uji stale version',
        expected_rsvp_version: staleVer,
      },
    });
    assert.equal(r.status, 409, r.text);
    assert.equal(r.json.error.code, 'STALE_SESSION_VERSION');
  });

  await test('[POS-2] Anggota yang sudah lunas menalangi biaya susulan -> tetap Lunas dan dapat kredit Perlu Diganti', async () => {
    // Budi bayar sisa Rp 50.000 sehingga Budi lunas (total paid 150.000)
    const payBudi = await req(`/api/bills/${budiBillId}/payments`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('paybudi2') },
      body: { amount: 50000, method: 'ewallet_qris', notes: 'Pelunasan revisi 1' },
    });
    assert.equal(payBudi.status, 200, payBudi.text);

    const ws = await req(`/api/sessions/${s1Id}`, { cookie });
    const budiBefore = ws.json.data.bills.find((b) => b.member_id === budiMid);
    assert.equal(budiBefore.status, 'paid');

    // Budi nalangin bensin/tol Rp 150.000 -> total jadi Rp 600.000 (bagian 200.000 per orang)
    // Budi sudah bayar 150.000 + nalangin 150.000 = 300.000 vs bagian 200.000 -> tetap Lunas, kredit +100.000!
    const nextCosts = [
      ...ws.json.data.cost_items.map((c) => ({
        id: c.id,
        category: c.category,
        label: c.label,
        quantity: c.quantity,
        unit_price: c.unit_price,
        paid_by_member_id: c.paid_by_member_id,
        scope: c.scope,
        subset_member_ids: c.subset_member_ids,
      })),
      {
        id: null,
        category: 'Transport',
        label: 'Tol & Bensin di Jalan',
        quantity: 1,
        unit_price: 150000,
        paid_by_member_id: budiMid,
        scope: 'all',
        subset_member_ids: [],
      },
    ];
    const parts = ws.json.data.participants.map((p) => ({
      member_id: p.member_id,
      is_billed: p.is_billed,
      weight_centi: p.weight_centi,
      custom_amount: p.custom_amount,
    }));

    const app = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('apply2') },
      body: {
        cost_items: nextCosts,
        participants: parts,
        reason: 'Budi nalangin tol dan bensin di jalan',
        expected_rsvp_version: ws.json.data.session.rsvp_version,
      },
    });
    assert.equal(app.status, 200, app.text);
    assert.equal(app.json.data.revision_no, 2);

    const wsAfter = await req(`/api/sessions/${s1Id}`, { cookie });
    const budiAfter = wsAfter.json.data.bills.find((b) => b.member_id === budiMid);
    assert.equal(budiAfter.status, 'paid');
    assert.equal(budiAfter.remaining_due, 0);
    const budiCredit = wsAfter.json.data.credit_members.find((cm) => cm.member_id === budiMid);
    assert.ok(budiCredit, 'Budi harus muncul di Perlu Diganti');
    assert.equal(budiCredit.balance, 100000);
  });

  await test('[POS-3] Keluarkan anggota yang sudah bayar (Citra -> void + kredit Rp 100.000) & tambah Doni + PublicBill 200 OK', async () => {
    const ws = await req(`/api/sessions/${s1Id}`, { cookie });
    const costs = ws.json.data.cost_items.map((c) => ({
      id: c.id,
      category: c.category,
      label: c.label,
      quantity: c.quantity,
      unit_price: c.unit_price,
      paid_by_member_id: c.paid_by_member_id,
      scope: c.scope,
      subset_member_ids: c.subset_member_ids,
    }));
    const parts = [
      { member_id: hostMid, is_billed: true, weight_centi: 100, custom_amount: null },
      { member_id: budiMid, is_billed: true, weight_centi: 100, custom_amount: null },
      { member_id: citraMid, is_billed: false, weight_centi: 100, custom_amount: null },
      { member_id: doniMid, is_billed: true, weight_centi: 100, custom_amount: null },
    ];

    const app = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': idem('apply3') },
      body: {
        cost_items: costs,
        participants: parts,
        reason: 'Citra batal ikut, digantikan Doni',
        expected_rsvp_version: ws.json.data.session.rsvp_version,
      },
    });
    assert.equal(app.status, 200, app.text);
    assert.equal(app.json.data.revision_no, 3);

    const wsAfter = await req(`/api/sessions/${s1Id}`, { cookie });
    const citraBill = wsAfter.json.data.bills.find((b) => b.member_id === citraMid);
    const doniBill = wsAfter.json.data.bills.find((b) => b.member_id === doniMid);
    assert.equal(citraBill.status, 'void');
    assert.equal(citraBill.remaining_due, 0);
    assert.equal(doniBill.status, 'unpaid');
    assert.equal(doniBill.remaining_due, 200000);

    // Citra sudah bayar 100k, sekarang void -> Citra punya saldo kredit +100.000
    const citraCredit = wsAfter.json.data.credit_members.find((cm) => cm.member_id === citraMid);
    assert.ok(citraCredit, 'Citra harus punya kredit 100.000 dari pembayaran lamanya');
    assert.equal(citraCredit.balance, 100000);

    // PublicBillPage untuk Citra (void) harus 200 OK dengan revision_history & member_credit_balance
    const pubCitra = await req(`/api/public/bills/${citraBillToken}`);
    assert.equal(pubCitra.status, 200, pubCitra.text);
    assert.equal(pubCitra.json.data.bill.status, 'void');
    assert.equal(pubCitra.json.data.bill.remaining_due, 0);
    assert.equal(pubCitra.json.data.revision_count, 3);
    assert.equal(pubCitra.json.data.member_credit_balance, 100000);
    assert.equal(pubCitra.json.data.latest_revision.new_status, 'void');
    assert.equal(pubCitra.json.data.revision_history.length, 3);

    // PublicSharePage menampilkan revision_count & revisions PII-free
    const pubShare = await req(`/api/public/share/${shareToken}`);
    assert.equal(pubShare.status, 200, pubShare.text);
    const s1Share = pubShare.json.data.sessions.find((s) => s.id === s1Id);
    assert.equal(s1Share.revision_count, 3);
    assert.equal(s1Share.revisions.length, 3);
    assert.ok(pubShare.json.data.ledger.some((l) => l.kind === 'session_revision'));
  });

  await test('[POS-4] Revisi non-nominal (Rp 0) tetap idempotent saat replay dengan Idempotency-Key yang sama', async () => {
    const ws = await req(`/api/sessions/${s1Id}`, { cookie });
    const costs = ws.json.data.cost_items.map((c, idx) => ({
      id: c.id,
      category: c.category,
      label: idx === 0 ? 'DP Vila Puncak (Lunas)' : c.label,
      quantity: c.quantity,
      unit_price: c.unit_price,
      paid_by_member_id: c.paid_by_member_id,
      scope: c.scope,
      subset_member_ids: c.subset_member_ids,
    }));
    const parts = ws.json.data.participants.map((p) => ({
      member_id: p.member_id,
      is_billed: p.is_billed,
      weight_centi: p.weight_centi,
      custom_amount: p.custom_amount,
    }));
    const key = idem('rp0_replay');
    const body = {
      cost_items: costs,
      participants: parts,
      reason: 'Perjelas label DP Vila Puncak',
      expected_rsvp_version: ws.json.data.session.rsvp_version,
    };

    const r1 = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': key },
      body,
    });
    assert.equal(r1.status, 200, r1.text);
    assert.equal(r1.json.data.revision_no, 4);
    assert.equal(r1.json.data.has_ledger_changes, false);
    assert.equal(r1.json.data.ledger_txn_id, null);

    // Replay dengan key yang sama!
    const r2 = await req(`/api/sessions/${s1Id}/revise`, {
      method: 'POST',
      cookie,
      headers: { 'Idempotency-Key': key },
      body,
    });
    assert.equal(r2.status, 200, r2.text);
    assert.equal(r2.json.data.idempotent_replay, true);
    assert.equal(r2.json.data.revision_no, 4);

    const wsAfter = await req(`/api/sessions/${s1Id}`, { cookie });
    assert.equal(wsAfter.json.data.session.revision_count, 4);
  });

  await test('[POS-5] Koreksi salah Penalang melakukan rollback FIFO sesi lama atomik & reopen sesi lama settled -> billed', async () => {
    const { cookie: cookie2 } = await loginViaConsoleOtp(`e2e_rev_fifo_${runId}@example.com`, 'Host FIFO');
    const g2 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie2,
      body: { name: `FIFO Group ${runId}`, template: 'liburan', rounding_unit: 1000 },
    });
    assert.equal(g2.status, 200, g2.text);
    const gid2 = g2.json.data.group.id;

    const mBudi = (
      await req(`/api/groups/${gid2}/members`, {
        method: 'POST',
        cookie: cookie2,
        body: { display_name: 'Budi', role: 'member' },
      })
    ).json.data.id;
    const mCitra = (
      await req(`/api/groups/${gid2}/members`, {
        method: 'POST',
        cookie: cookie2,
        body: { display_name: 'Citra', role: 'member' },
      })
    ).json.data.id;

    // Sesi 1 (Lama): Host nalangin 300k -> Budi bayar 100k, Citra belum bayar (utang 100k)
    const sOldId = (
      await req(`/api/groups/${gid2}/sessions`, {
        method: 'POST',
        cookie: cookie2,
        body: { title: 'Sesi Lama', starts_at: '2026-12-10T10:00:00Z' },
      })
    ).json.data.id;
    const wsOld0 = await req(`/api/sessions/${sOldId}`, { cookie: cookie2 });
    const mHost = wsOld0.json.data.host_member_id;

    await req(`/api/sessions/${sOldId}/costs`, {
      method: 'POST',
      cookie: cookie2,
      body: {
        category: 'Lapangan',
        label: 'Sewa Lama',
        quantity: 1,
        unit_price: 300000,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    await req(`/api/sessions/${sOldId}/issue`, {
      method: 'POST',
      cookie: cookie2,
      headers: { 'Idempotency-Key': idem('fifo_iss1') },
    });
    const wsOld1 = await req(`/api/sessions/${sOldId}`, { cookie: cookie2 });
    const budiOldBill = wsOld1.json.data.bills.find((b) => b.member_id === mBudi);
    await req(`/api/bills/${budiOldBill.id}/payments`, {
      method: 'POST',
      cookie: cookie2,
      headers: { 'Idempotency-Key': idem('fifo_pay1') },
      body: { amount: 100000, method: 'cash' },
    });

    // Sesi 2 (Baru): Host SALAH pilih Citra sebagai penalang Rp 300.000 (seharusnya Budi!)
    const sNewId = (
      await req(`/api/groups/${gid2}/sessions`, {
        method: 'POST',
        cookie: cookie2,
        body: { title: 'Sesi Baru', starts_at: '2026-12-15T10:00:00Z' },
      })
    ).json.data.id;
    const cNew = await req(`/api/sessions/${sNewId}/costs`, {
      method: 'POST',
      cookie: cookie2,
      body: {
        category: 'Lapangan',
        label: 'Sewa Baru',
        quantity: 1,
        unit_price: 300000,
        paid_by_member_id: mCitra,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    const cNewId = cNew.json.data.id;
    await req(`/api/sessions/${sNewId}/issue`, {
      method: 'POST',
      cookie: cookie2,
      headers: { 'Idempotency-Key': idem('fifo_iss2') },
    });

    // Pastikan Sesi Lama otomatis SETTLED karena excess talangan Citra di Sesi Baru menutup utang Citra di Sesi Lama via FIFO!
    const wsOldAfterFifo = await req(`/api/sessions/${sOldId}`, { cookie: cookie2 });
    assert.equal(wsOldAfterFifo.json.data.session.status, 'settled', 'Sesi Lama harus otomatis settled oleh FIFO');
    const citraOldPaid = wsOldAfterFifo.json.data.bills.find((b) => b.member_id === mCitra);
    assert.equal(citraOldPaid.fifo_credit_applied, 100000);
    assert.equal(citraOldPaid.status, 'paid');

    // Sekarang REVISI Sesi Baru: ganti penalang Citra -> Budi!
    const wsNew = await req(`/api/sessions/${sNewId}`, { cookie: cookie2 });
    const revBody = {
      cost_items: [
        {
          id: cNewId,
          category: 'Lapangan',
          label: 'Sewa Baru',
          quantity: 1,
          unit_price: 300000,
          paid_by_member_id: mBudi,
          scope: 'all',
          subset_member_ids: [],
        },
      ],
      participants: wsNew.json.data.participants.map((p) => ({
        member_id: p.member_id,
        is_billed: p.is_billed,
        weight_centi: p.weight_centi,
        custom_amount: p.custom_amount,
      })),
    };

    const prev = await req(`/api/sessions/${sNewId}/revise/preview`, {
      method: 'POST',
      cookie: cookie2,
      body: revBody,
    });
    assert.equal(prev.status, 200, prev.text);
    assert.ok(
      prev.json.data.warnings.fifo_impacted_sessions.includes('Sesi Lama'),
      'Preview harus memberi peringatan sesi FIFO terdampak',
    );

    const app = await req(`/api/sessions/${sNewId}/revise`, {
      method: 'POST',
      cookie: cookie2,
      headers: { 'Idempotency-Key': idem('fifo_rev') },
      body: {
        ...revBody,
        reason: 'Koreksi salah pilih penalang dari Citra ke Budi',
        expected_rsvp_version: wsNew.json.data.session.rsvp_version,
      },
    });
    assert.equal(app.status, 200, app.text);

    // Sesi Lama harus kembali ke billed & utang Citra Rp 100.000 terbuka lagi!
    const wsOldReverted = await req(`/api/sessions/${sOldId}`, { cookie: cookie2 });
    assert.equal(wsOldReverted.json.data.session.status, 'billed', 'Sesi Lama harus kembali billed pasca rollback FIFO');
    const citraOldReverted = wsOldReverted.json.data.bills.find((b) => b.member_id === mCitra);
    assert.equal(citraOldReverted.fifo_credit_applied, 0);
    assert.equal(citraOldReverted.status, 'unpaid');
    assert.equal(citraOldReverted.remaining_due, 100000);

    // Dan Budi sekarang punya kredit +200.000 dari talangan Sesi Baru!
    const wsNewAfter = await req(`/api/sessions/${sNewId}`, { cookie: cookie2 });
    const budiCredit = wsNewAfter.json.data.credit_members.find((cm) => cm.member_id === mBudi);
    assert.equal(budiCredit?.balance, 200000);
  });

  await test('[NEG-3 + POS-6] Guard KAS_WOULD_BE_NEGATIVE & cancel-issue pada sesi 0-payment yang sudah direvisi', async () => {
    const { cookie: cookie3 } = await loginViaConsoleOtp(`e2e_rev_kas_${runId}@example.com`, 'Host Kas');
    const g3 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie3,
      body: { name: `Kas Guard ${runId}`, template: 'liburan', rounding_unit: 1000 },
    });
    assert.equal(g3.status, 200, g3.text);
    const gid3 = g3.json.data.group.id;
    await req(`/api/groups/${gid3}/members`, {
      method: 'POST',
      cookie: cookie3,
      body: { display_name: 'Budi', role: 'member' },
    });
    await req(`/api/groups/${gid3}/members`, {
      method: 'POST',
      cookie: cookie3,
      body: { display_name: 'Citra', role: 'member' },
    });

    // Sesi dengan rounding_unit 1000, biaya 10.000 dibagi 3 -> 3.333 -> bulat ke 4.000 x 3 = 12.000 -> kas_delta = +2.000
    const s3Id = (
      await req(`/api/groups/${gid3}/sessions`, {
        method: 'POST',
        cookie: cookie3,
        body: { title: 'Sesi Kas', starts_at: '2026-12-18T10:00:00Z' },
      })
    ).json.data.id;
    const ws30 = await req(`/api/sessions/${s3Id}`, { cookie: cookie3 });
    const mHost = ws30.json.data.host_member_id;

    const c3 = await req(`/api/sessions/${s3Id}/costs`, {
      method: 'POST',
      cookie: cookie3,
      body: {
        category: 'Minuman',
        label: 'Air Mineral',
        quantity: 1,
        unit_price: 10000,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    const c3Id = c3.json.data.id;

    await req(`/api/sessions/${s3Id}/issue`, {
      method: 'POST',
      cookie: cookie3,
      headers: { 'Idempotency-Key': idem('kas_iss') },
    });

    // Habiskan kas +2.000 lewat kas-expenses sehingga kas_balance = 0
    const ke = await req(`/api/groups/${gid3}/kas-expenses`, {
      method: 'POST',
      cookie: cookie3,
      headers: { 'Idempotency-Key': idem('kas_exp') },
      body: { amount: 2000, reason: 'Beli bola pakai kas' },
    });
    assert.equal(ke.status, 200, ke.text);

    // Coba revisi biaya menjadi 12.000 (habis dibagi 3 = 4.000 -> kas_delta = 0, delta_kas = -2.000 -> kas jadi -2.000!)
    const ws31 = await req(`/api/sessions/${s3Id}`, { cookie: cookie3 });
    const negRevBody = {
      cost_items: [
        {
          id: c3Id,
          category: 'Minuman',
          label: 'Air Mineral',
          quantity: 1,
          unit_price: 12000,
          paid_by_member_id: mHost,
          scope: 'all',
          subset_member_ids: [],
        },
      ],
      participants: ws31.json.data.participants.map((p) => ({
        member_id: p.member_id,
        is_billed: p.is_billed,
        weight_centi: p.weight_centi,
        custom_amount: p.custom_amount,
      })),
    };

    const prevNeg = await req(`/api/sessions/${s3Id}/revise/preview`, {
      method: 'POST',
      cookie: cookie3,
      body: negRevBody,
    });
    assert.equal(prevNeg.status, 200, prevNeg.text);
    assert.equal(prevNeg.json.data.valid, false);
    assert.equal(prevNeg.json.data.kas_negative_blocked, true);

    const appNeg = await req(`/api/sessions/${s3Id}/revise`, {
      method: 'POST',
      cookie: cookie3,
      headers: { 'Idempotency-Key': idem('kas_neg') },
      body: {
        ...negRevBody,
        reason: 'Coba bikin kas minus',
        expected_rsvp_version: ws31.json.data.session.rsvp_version,
      },
    });
    assert.equal(appNeg.status, 400, appNeg.text);
    assert.equal(appNeg.json.error.code, 'KAS_WOULD_BE_NEGATIVE');

    // Sekarang uji revisi valid (biaya 13.000 -> 4.333 -> 5.000 x 3 = 15.000 -> kas_delta = +2.000, delta_kas = 0)
    // atau 16.000 -> 5.333 -> 6.000 x 3 = 18.000 -> kas_delta = +2.000, lalu cancel-issue!
    const posRevBody = {
      cost_items: [
        {
          id: c3Id,
          category: 'Minuman',
          label: 'Air Mineral',
          quantity: 1,
          unit_price: 16000,
          paid_by_member_id: mHost,
          scope: 'all',
          subset_member_ids: [],
        },
      ],
      participants: negRevBody.participants,
    };
    const appPos = await req(`/api/sessions/${s3Id}/revise`, {
      method: 'POST',
      cookie: cookie3,
      headers: { 'Idempotency-Key': idem('kas_pos') },
      body: {
        ...posRevBody,
        reason: 'Tambah galon',
        expected_rsvp_version: ws31.json.data.session.rsvp_version,
      },
    });
    assert.equal(appPos.status, 200, appPos.text);

    const cancelRes = await req(`/api/sessions/${s3Id}/cancel-issue`, {
      method: 'POST',
      cookie: cookie3,
      body: { reason: 'Batal total sesi uji' },
    });
    assert.equal(cancelRes.status, 200, cancelRes.text);
    assert.equal(cancelRes.json.data.status, 'draft');
    assert.equal(cancelRes.json.data.reversed_txn_count, 2, 'Harus membalik session_issue DAN session_revision');

    const ws3Final = await req(`/api/sessions/${s3Id}`, { cookie: cookie3 });
    assert.equal(ws3Final.json.data.session.status, 'draft');
    assert.equal(ws3Final.json.data.session.revision_count, 0);
    assert.equal(ws3Final.json.data.revisions.length, 0);
  });

  await test('[NEG-4 + POS-7] Kelebihan bayar opt-in (case Bedul Fams 500k vs tagihan 449.5k -> Perlu Diganti +50.5k -> Ganti)', async () => {
    const { cookie: cookie4 } = await loginViaConsoleOtp(`e2e_overpay_${runId}@example.com`, 'Host Overpay');
    const g4 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie4,
      body: { name: `Overpay Group ${runId}`, template: 'liburan', rounding_unit: 1 },
    });
    assert.equal(g4.status, 200, g4.text);
    const gid4 = g4.json.data.group.id;

    const mBedul = (
      await req(`/api/groups/${gid4}/members`, {
        method: 'POST',
        cookie: cookie4,
        body: { display_name: 'Bedul Fams', role: 'member' },
      })
    ).json.data.id;

    const s4Id = (
      await req(`/api/groups/${gid4}/sessions`, {
        method: 'POST',
        cookie: cookie4,
        body: { title: 'Outing Overpay', starts_at: '2026-12-20T10:00:00Z' },
      })
    ).json.data.id;
    const ws40 = await req(`/api/sessions/${s4Id}`, { cookie: cookie4 });
    const mHost = ws40.json.data.host_member_id;

    // Total 1.000.000 dibagi 2 (Host & Bedul masing-masing 500.000): Host nalangin 949.500, Bedul nalangin 50.500
    await req(`/api/sessions/${s4Id}/costs`, {
      method: 'POST',
      cookie: cookie4,
      body: {
        category: 'Penginapan / Vila',
        label: 'Sewa Vila',
        quantity: 1,
        unit_price: 949500,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    await req(`/api/sessions/${s4Id}/costs`, {
      method: 'POST',
      cookie: cookie4,
      body: {
        category: 'Logistik & Makan',
        label: 'Es & Galon',
        quantity: 1,
        unit_price: 50500,
        paid_by_member_id: mBedul,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    await req(`/api/sessions/${s4Id}/issue`, {
      method: 'POST',
      cookie: cookie4,
      headers: { 'Idempotency-Key': idem('ovp_iss') },
    });

    const ws41 = await req(`/api/sessions/${s4Id}`, { cookie: cookie4 });
    const bedulBill = ws41.json.data.bills.find((b) => b.member_id === mBedul);
    assert.equal(bedulBill.share, 500000);
    assert.equal(bedulBill.credit_applied, 50500);
    assert.equal(bedulBill.remaining_due, 449500);

    // [NEG] Tanpa allow_overpayment -> wajib ditolak 400
    const negPay = await req(`/api/bills/${bedulBill.id}/payments`, {
      method: 'POST',
      cookie: cookie4,
      headers: { 'Idempotency-Key': idem('ovp_neg') },
      body: { amount: 500000, method: 'bank_transfer' },
    });
    assert.equal(negPay.status, 400, negPay.text);
    assert.equal(negPay.json.error.code, 'INVALID_PAYMENT_AMOUNT');

    // [POS] Dengan allow_overpayment: true -> Lunas, treasury +500.000, Bedul masuk Perlu Diganti +50.500
    const posPay = await req(`/api/bills/${bedulBill.id}/payments`, {
      method: 'POST',
      cookie: cookie4,
      headers: { 'Idempotency-Key': idem('ovp_pos') },
      body: { amount: 500000, method: 'bank_transfer', allow_overpayment: true },
    });
    assert.equal(posPay.status, 200, posPay.text);
    assert.equal(posPay.json.data.bill_status, 'paid');
    assert.equal(posPay.json.data.remaining_due, 0);
    assert.equal(posPay.json.data.overpayment_credit, 50500);

    const ws42 = await req(`/api/sessions/${s4Id}`, { cookie: cookie4 });
    assert.equal(ws42.json.data.session.status, 'settled');
    assert.equal(ws42.json.data.treasury_balance, 500000);
    const bedulCredit = ws42.json.data.credit_members.find((cm) => cm.member_id === mBedul);
    assert.equal(bedulCredit?.balance, 50500);

    // PublicBill menampilkan member_credit_balance = 50.500
    const pubBedul = await req(`/api/public/bills/${bedulBill.bill_token}`);
    assert.equal(pubBedul.status, 200, pubBedul.text);
    assert.equal(pubBedul.json.data.bill.status, 'paid');
    assert.equal(pubBedul.json.data.member_credit_balance, 50500);

    // Bendahara ganti balik 50.500 ke Bedul -> saldo Bedul 0, Dana di Bendahara 449.500, total 3-akun = 0
    const reimb = await req(`/api/groups/${gid4}/reimbursements`, {
      method: 'POST',
      cookie: cookie4,
      headers: { 'Idempotency-Key': idem('ovp_reimb') },
      body: { member_id: mBedul, amount: 50500, notes: 'Ganti talangan Bedul' },
    });
    assert.equal(reimb.status, 200, reimb.text);

    const bal4 = await req(`/api/groups/${gid4}/balances`, { cookie: cookie4 });
    assert.equal(bal4.status, 200, bal4.text);
    assert.equal(bal4.json.data.treasury_balance, 449500);
    const sumMembers = bal4.json.data.members.reduce((acc, m) => acc + m.balance, 0);
    assert.equal(sumMembers + bal4.json.data.kas_balance + bal4.json.data.raw_holding_balance, 0);
  });

  await test('[POS-8] Input Kas Awal (Google Sheet), terbitkan sesi kekurangan (defisit kas), & tambah peserta susulan menambah Kas Grup', async () => {
    const { cookie: cookie5 } = await loginViaConsoleOtp(`e2e_kas_awal_${runId}@example.com`, 'Host Fortuned');
    const g5 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie5,
      body: { name: `Fortuned FC ${runId}`, template: 'mini_soccer', rounding_unit: 1000 },
    });
    assert.equal(g5.status, 200, g5.text);
    const gid5 = g5.json.data.group.id;

    // 1. Input Kas Awal dari Google Sheet (+300.000)
    const ki = await req(`/api/groups/${gid5}/kas-incomes`, {
      method: 'POST',
      cookie: cookie5,
      headers: { 'Idempotency-Key': idem('kas_in') },
      body: { amount: 300000, reason: 'Saldo kas awal (Google Sheet)' },
    });
    assert.equal(ki.status, 200, ki.text);
    assert.equal(ki.json.data.kas_balance, 300000);
    assert.equal(ki.json.data.treasury_balance, 300000);

    const ldgIn = await req(`/api/groups/${gid5}/ledger?kind=kas_income`, { cookie: cookie5 });
    assert.equal(ldgIn.status, 200, ldgIn.text);
    assert.equal(ldgIn.json.data.items.length, 1);
    assert.equal(ldgIn.json.data.items[0].kind, 'kas_income');
    assert.equal(ldgIn.json.data.items[0].can_reverse, true);

    // 2. Tambah 1 anggota (total 2 orang: Host + Raka) & sesi biaya 150.000, tarif tetap 50.000/orang -> total ditagih 100.000 (kekurangan -50.000)
    const mRaka = (
      await req(`/api/groups/${gid5}/members`, {
        method: 'POST',
        cookie: cookie5,
        body: { display_name: 'Raka', role: 'member' },
      })
    ).json.data.id;

    const s5Id = (
      await req(`/api/groups/${gid5}/sessions`, {
        method: 'POST',
        cookie: cookie5,
        body: { title: 'Mini Soccer Malam', starts_at: '2026-12-21T12:00:00Z' },
      })
    ).json.data.id;
    const ws50 = await req(`/api/sessions/${s5Id}`, { cookie: cookie5 });
    const mHost = ws50.json.data.host_member_id;

    await req(`/api/sessions/${s5Id}/costs`, {
      method: 'POST',
      cookie: cookie5,
      body: {
        category: 'Lapangan',
        label: 'Sewa Lapangan',
        quantity: 1,
        unit_price: 150000,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });

    // Terapkan tarif tetap 50.000 ke semua peserta aktif (bulk endpoint)
    const flat = await req(`/api/sessions/${s5Id}/participants/apply-custom`, {
      method: 'POST',
      cookie: cookie5,
      body: { custom_amount: 50000 },
    });
    assert.equal(flat.status, 200, flat.text);

    const prev5 = await req(`/api/sessions/${s5Id}/preview`, { cookie: cookie5 });
    assert.equal(prev5.status, 200, prev5.text);
    assert.equal(prev5.json.data.valid, true);
    assert.equal(prev5.json.data.preview.kas_delta, -50000);

    // Terbitkan sesi meskipun ada kekurangan -50.000
    const iss5 = await req(`/api/sessions/${s5Id}/issue`, {
      method: 'POST',
      cookie: cookie5,
      headers: { 'Idempotency-Key': idem('def_iss') },
    });
    assert.equal(iss5.status, 200, iss5.text);
    assert.equal(iss5.json.data.kas_delta, -50000);

    const ws51 = await req(`/api/sessions/${s5Id}`, { cookie: cookie5 });
    assert.equal(ws51.json.data.kas_balance, 250000, 'Kas awal 300k - kekurangan 50k = 250k');

    // 3. Tambah 2 peserta susulan (walk-in) masing-masing tarif tetap 50.000 -> Kas Grup naik +100.000 menjadi 350.000!
    const mWalk1 = (
      await req(`/api/groups/${gid5}/members`, {
        method: 'POST',
        cookie: cookie5,
        body: { display_name: 'Tamu Walkin 1', role: 'guest' },
      })
    ).json.data.id;
    const mWalk2 = (
      await req(`/api/groups/${gid5}/members`, {
        method: 'POST',
        cookie: cookie5,
        body: { display_name: 'Tamu Walkin 2', role: 'guest' },
      })
    ).json.data.id;

    const revWalk = await req(`/api/sessions/${s5Id}/revise`, {
      method: 'POST',
      cookie: cookie5,
      headers: { 'Idempotency-Key': idem('walk_rev') },
      body: {
        cost_items: ws51.json.data.cost_items.map((c) => ({
          id: c.id,
          category: c.category,
          label: c.label,
          quantity: c.quantity,
          unit_price: c.unit_price,
          paid_by_member_id: c.paid_by_member_id,
          scope: c.scope,
          subset_member_ids: c.subset_member_ids,
        })),
        participants: [
          { member_id: mHost, is_billed: true, weight_centi: 100, custom_amount: 50000 },
          { member_id: mRaka, is_billed: true, weight_centi: 100, custom_amount: 50000 },
          { member_id: mWalk1, is_billed: true, weight_centi: 100, custom_amount: 50000 },
          { member_id: mWalk2, is_billed: true, weight_centi: 100, custom_amount: 50000 },
        ],
        reason: 'Tambah 2 peserta susulan di lapangan',
        expected_rsvp_version: ws51.json.data.session.rsvp_version,
      },
    });
    assert.equal(revWalk.status, 200, revWalk.text);
    assert.equal(revWalk.json.data.delta_kas, 100000);

    const bal5 = await req(`/api/groups/${gid5}/balances`, { cookie: cookie5 });
    assert.equal(bal5.status, 200, bal5.text);
    assert.equal(bal5.json.data.kas_balance, 350000);
    const sum5 = bal5.json.data.members.reduce((acc, m) => acc + m.balance, 0);
    assert.equal(sum5 + bal5.json.data.kas_balance + bal5.json.data.raw_holding_balance, 0);
  });

  await test('[POS-9] Hapus anggota tamu tidak hadir dari RSVP (satuan, massal, guard & pasca terbit)', async () => {
    const { cookie: cookie6 } = await loginViaConsoleOtp(
      `e2e_guest_del_${runId}@example.com`,
      'Host Tamu',
    );
    const g6 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie6,
      body: { name: `Guest Cleanup ${runId}`, template: 'mini_soccer', rounding_unit: 1000 },
    });
    assert.equal(g6.status, 200, g6.text);
    const gid6 = g6.json.data.group.id;

    const mTetap = (
      await req(`/api/groups/${gid6}/members`, {
        method: 'POST',
        cookie: cookie6,
        body: { display_name: 'Anggota Tetap', role: 'member' },
      })
    ).json.data.id;

    const s6Id = (
      await req(`/api/groups/${gid6}/sessions`, {
        method: 'POST',
        cookie: cookie6,
        body: { title: 'Sparring RSVP Tamu', starts_at: '2026-12-20T19:00:00Z' },
      })
    ).json.data.id;

    const ws60 = await req(`/api/sessions/${s6Id}`, { cookie: cookie6 });
    const mHost = ws60.json.data.host_member_id;
    const rsvpToken = ws60.json.data.session.rsvp_token;

    // 1. Publik RSVP: 3 tamu mendaftar (Ikut, Tidak, Ragu)
    const rHadir = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { guest_name: 'Tamu Hadir', rsvp: 'yes' },
    });
    assert.equal(rHadir.status, 200, rHadir.text);
    const mTamuHadir = rHadir.json.data.member_id;

    const rBatal = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { guest_name: 'Tamu Batal', rsvp: 'no' },
    });
    assert.equal(rBatal.status, 200, rBatal.text);
    const mTamuBatal = rBatal.json.data.member_id;

    const rRagu = await req(`/api/public/rsvp/${rsvpToken}`, {
      method: 'POST',
      body: { guest_name: 'Tamu Ragu', rsvp: 'maybe' },
    });
    assert.equal(rRagu.status, 200, rRagu.text);
    const mTamuRagu = rRagu.json.data.member_id;

    // 2. [NEG] Tidak boleh menghapus Host atau anggota tetap
    const delMemberErr = await req(`/api/sessions/${s6Id}/participants/${mTetap}`, {
      method: 'DELETE',
      cookie: cookie6,
    });
    assert.equal(delMemberErr.status, 400, delMemberErr.text);
    assert.equal(delMemberErr.json.error.code, 'ONLY_GUEST_CAN_BE_REMOVED');

    // 3. [NEG] Tidak boleh menghapus tamu yang tercatat sebagai penalang pos biaya
    const costByGuest = await req(`/api/sessions/${s6Id}/costs`, {
      method: 'POST',
      cookie: cookie6,
      body: {
        category: 'Minuman',
        label: 'Es Teh',
        quantity: 1,
        unit_price: 20000,
        paid_by_member_id: mTamuBatal,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    assert.equal(costByGuest.status, 200, costByGuest.text);
    const delPayerErr = await req(`/api/sessions/${s6Id}/participants/${mTamuBatal}`, {
      method: 'DELETE',
      cookie: cookie6,
    });
    assert.equal(delPayerErr.status, 409, delPayerErr.text);
    assert.equal(delPayerErr.json.error.code, 'GUEST_IS_COST_PAYER');

    // Hapus pos biaya sementara agar Tamu Batal bisa dihapus
    await req(`/api/sessions/${s6Id}/costs/${costByGuest.json.data.id}`, {
      method: 'DELETE',
      cookie: cookie6,
    });

    // 4. [POS] Hapus satuan Tamu Batal -> terhapus dari sesi & group_members
    const delBatal = await req(`/api/sessions/${s6Id}/participants/${mTamuBatal}`, {
      method: 'DELETE',
      cookie: cookie6,
    });
    assert.equal(delBatal.status, 200, delBatal.text);
    assert.equal(delBatal.json.data.removed_from_session, true);
    assert.equal(delBatal.json.data.deleted_member, true);

    const rsvpAfterDel = await req(`/api/public/rsvp/${rsvpToken}`);
    assert.equal(rsvpAfterDel.status, 200, rsvpAfterDel.text);
    assert.ok(
      !rsvpAfterDel.json.data.members.some((m) => m.member_id === mTamuBatal),
      'Tamu Batal harus hilang dari halaman publik RSVP',
    );

    // 5. [POS] Hapus massal tamu tidak hadir -> menghapus Tamu Ragu (is_billed = false), mempertahankan Tamu Hadir
    const bulkClean = await req(`/api/sessions/${s6Id}/participants/cleanup-absent-guests`, {
      method: 'POST',
      cookie: cookie6,
    });
    assert.equal(bulkClean.status, 200, bulkClean.text);
    assert.equal(bulkClean.json.data.removed_count, 1);
    assert.equal(bulkClean.json.data.deleted_members_count, 1);
    assert.deepEqual(bulkClean.json.data.removed_names, ['Tamu Ragu']);

    const ws61 = await req(`/api/sessions/${s6Id}`, { cookie: cookie6 });
    assert.ok(
      ws61.json.data.participants.some((p) => p.member_id === mTamuHadir),
      'Tamu Hadir tetap ada',
    );
    assert.ok(
      !ws61.json.data.participants.some((p) => p.member_id === mTamuRagu),
      'Tamu Ragu sudah terhapus',
    );

    // 6. Terbitkan sesi 1 (Tamu Hadir ikut ditagih)
    await req(`/api/sessions/${s6Id}/costs`, {
      method: 'POST',
      cookie: cookie6,
      body: {
        category: 'Lapangan',
        label: 'Sewa Lapangan',
        quantity: 1,
        unit_price: 90000,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    const iss6 = await req(`/api/sessions/${s6Id}/issue`, {
      method: 'POST',
      cookie: cookie6,
      headers: { 'Idempotency-Key': idem('gdel_iss1') },
    });
    assert.equal(iss6.status, 200, iss6.text);

    // [NEG] Tamu Hadir yg sudah punya tagihan di sesi 1 tidak bisa dihapus langsung
    const delBilledErr = await req(`/api/sessions/${s6Id}/participants/${mTamuHadir}`, {
      method: 'DELETE',
      cookie: cookie6,
    });
    assert.equal(delBilledErr.status, 409, delBilledErr.text);
    assert.equal(delBilledErr.json.error.code, 'GUEST_HAS_FINANCIAL_RECORD');

    // 7. Sesi 2: Tamu Hadir (punya riwayat sesi 1) & Tamu Baru Batal keduanya RSVP Tidak, lalu sesi 2 terbit
    const s6bId = (
      await req(`/api/groups/${gid6}/sessions`, {
        method: 'POST',
        cookie: cookie6,
        body: { title: 'Sparring Sesi 2', starts_at: '2026-12-27T19:00:00Z' },
      })
    ).json.data.id;
    const ws6b0 = await req(`/api/sessions/${s6bId}`, { cookie: cookie6 });
    const rsvpToken2 = ws6b0.json.data.session.rsvp_token;

    await req(`/api/public/rsvp/${rsvpToken2}`, {
      method: 'POST',
      body: { member_id: mTamuHadir, rsvp: 'no' },
    });
    const rBaruBatal = await req(`/api/public/rsvp/${rsvpToken2}`, {
      method: 'POST',
      body: { guest_name: 'Tamu Baru Batal', rsvp: 'no' },
    });
    assert.equal(rBaruBatal.status, 200, rBaruBatal.text);

    await req(`/api/sessions/${s6bId}/costs`, {
      method: 'POST',
      cookie: cookie6,
      body: {
        category: 'Lapangan',
        label: 'Sewa Lapangan 2',
        quantity: 1,
        unit_price: 60000,
        paid_by_member_id: mHost,
        scope: 'all',
        subset_member_ids: [],
      },
    });
    const iss6b = await req(`/api/sessions/${s6bId}/issue`, {
      method: 'POST',
      cookie: cookie6,
      headers: { 'Idempotency-Key': idem('gdel_iss2') },
    });
    assert.equal(iss6b.status, 200, iss6b.text);

    // [POS] Cleanup tamu tidak hadir pada sesi 2 (sudah terbit):
    // kedua tamu dihapus dari sesi 2, hanya Tamu Baru Batal yg dihapus dari group_members (Tamu Hadir dipertahankan karena ada riwayat di sesi 1)!
    const bulkClean2 = await req(`/api/sessions/${s6bId}/participants/cleanup-absent-guests`, {
      method: 'POST',
      cookie: cookie6,
    });
    assert.equal(bulkClean2.status, 200, bulkClean2.text);
    assert.equal(bulkClean2.json.data.removed_count, 2);
    assert.equal(bulkClean2.json.data.deleted_members_count, 1);

    const g6Members = await req(`/api/groups/${gid6}/members`, { cookie: cookie6 });
    assert.equal(g6Members.status, 200, g6Members.text);
    const memberList6 = Array.isArray(g6Members.json.data)
      ? g6Members.json.data
      : g6Members.json.data.members;
    assert.ok(
      memberList6.some((m) => m.id === mTamuHadir),
      'Tamu Hadir tetap tersimpan di group_members karena punya tagihan di Sesi 1',
    );
    assert.ok(
      !memberList6.some((m) => m.id === rBaruBatal.json.data.member_id),
      'Tamu Baru Batal bersih total dari group_members',
    );
  });

  await test('[POS-10] Input tabel kas massal ala Google Sheet (Fortuned FC 2026: saldo awal neto, tanggal historis, idempoten & guard minus)', async () => {
    const { cookie: cookie7 } = await loginViaConsoleOtp(
      `e2e_kas_sheet_${runId}@example.com`,
      'Bendahara FC',
    );
    const g7 = await req('/api/groups', {
      method: 'POST',
      cookie: cookie7,
      body: { name: `Fortuned FC ${runId}`, template: 'mini_soccer', rounding_unit: 1000 },
    });
    assert.equal(g7.status, 200, g7.text);
    const gid7 = g7.json.data.group.id;

    // [NEG] Pengeluaran sebelum saldo awal membuat kas minus -> 400 KAS_WOULD_BE_NEGATIVE
    const negBatch = await req(`/api/groups/${gid7}/kas-batch`, {
      method: 'POST',
      cookie: cookie7,
      headers: { 'Idempotency-Key': idem('kas_batch_neg') },
      body: {
        rows: [
          {
            entry_date: '2026-09-26',
            description: 'Bayar Mini Soccer',
            debit: 0,
            credit: 1340000,
          },
        ],
      },
    });
    assert.equal(negBatch.status, 400, negBatch.text);
    assert.equal(negBatch.json.error.code, 'KAS_WOULD_BE_NEGATIVE');

    // [POS] Impor baris ala Google Sheet Fortuned FC 2026 (termasuk baris 1 Debit+Kredit sekaligus)
    const batchKey = idem('kas_batch_fortuned');
    const fortRows = [
      {
        entry_date: null,
        description: 'Perpindahan dari tahun sebelumnya',
        debit: 41428027,
        credit: 41007510,
      },
      { entry_date: '2026-01-31', description: 'Bunga bluAccount', debit: 266, credit: 0 },
      { entry_date: '2026-02-28', description: 'Bunga bluAccount', debit: 61, credit: 0 },
      { entry_date: '2026-07-16', description: 'buDay Reward', debit: 500, credit: 0 },
      { entry_date: '2026-09-26', description: 'Patungan Mini Soccer', debit: 1350000, credit: 0 },
      { entry_date: '2026-09-26', description: 'Bayar Mini Soccer', debit: 0, credit: 1340000 },
      { entry_date: '2026-09-30', description: 'Bunga bluAccount', debit: 18, credit: 0 },
    ];

    const okBatch = await req(`/api/groups/${gid7}/kas-batch`, {
      method: 'POST',
      cookie: cookie7,
      headers: { 'Idempotency-Key': batchKey },
      body: { rows: fortRows },
    });
    assert.equal(okBatch.status, 200, okBatch.text);
    assert.equal(okBatch.json.data.imported_count, 7);
    assert.equal(okBatch.json.data.idempotent_replay, false);
    // 420517 + 266 + 61 + 500 + 1350000 - 1340000 + 18 = 431362
    assert.equal(okBatch.json.data.kas_balance, 431362);

    // Replay idempoten tidak boleh menggandakan saldo
    const replayBatch = await req(`/api/groups/${gid7}/kas-batch`, {
      method: 'POST',
      cookie: cookie7,
      headers: { 'Idempotency-Key': batchKey },
      body: { rows: fortRows },
    });
    assert.equal(replayBatch.status, 200, replayBatch.text);
    assert.equal(replayBatch.json.data.idempotent_replay, true);
    assert.equal(replayBatch.json.data.kas_balance, 431362);

    // Cek urutan kronologis & keseimbangan 3-akun
    const bal7 = await req(`/api/groups/${gid7}/balances`, { cookie: cookie7 });
    assert.equal(bal7.status, 200, bal7.text);
    assert.equal(bal7.json.data.kas_balance, 431362);
    assert.equal(bal7.json.data.treasury_balance, 431362);
    const sum7 = bal7.json.data.members.reduce((acc, m) => acc + m.balance, 0);
    assert.equal(sum7 + bal7.json.data.kas_balance + bal7.json.data.raw_holding_balance, 0);

    const ldg7 = await req(`/api/groups/${gid7}/ledger?limit=20`, { cookie: cookie7 });
    assert.equal(ldg7.status, 200, ldg7.text);
    assert.equal(ldg7.json.data.items.length, 7);
    // Item paling lama (terakhir karena DESC) harus baris pembuka Perpindahan dari tahun sebelumnya
    const oldest = ldg7.json.data.items[ldg7.json.data.items.length - 1];
    assert.ok(oldest.reason.includes('Perpindahan dari tahun sebelumnya'));
    assert.ok(oldest.reason.includes('41.428.027'));
  });

  console.log(`\n══════════════════════════════════════════════════`);
  console.log(`Hasil Session Revision E2E: ${passed} LULUS, ${failed} GAGAL`);
  console.log(`══════════════════════════════════════════════════\n`);
  if (failed > 0) {
    for (const f of failures) {
      console.error(`- ${f.name}: ${f.error}`);
    }
    process.exit(1);
  }
}

run().catch((err) => {
  console.error('Fatal E2E error:', err);
  process.exit(1);
});
