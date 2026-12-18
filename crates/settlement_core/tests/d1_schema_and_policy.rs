//! Tes integrasi skema D1 (`migrations/0001_init.sql`):
//! - Migrasi bersih 16 tabel dari nol
//! - Trigger append-only & Transaction Seal (`SUM(amount) = 0`, `COUNT >= 2`)
//! - Deferred FK `ledger_seal_guard` menolak transaksi yang lupa disegel
//! - Batas `bind_rupiah` > i32::MAX (Rp50 miliar) tersimpan sebagai INTEGER eksak
//! - Isolasi otorisasi 2 grup (Host A tidak dapat mengakses/mengubah Grup B)
//! - Hapus akun & anonimisasi permanen `"Mantan anggota"` (UU PDP)

use rusqlite::{params, Connection, Result};
use settlement_core::money::{encode_rupiah_for_d1, D1BoundRupiah};

const INIT_SQL: &str = include_str!("../../../migrations/0001_init.sql");
const METRICS_SQL: &str = include_str!("../../../migrations/0002_metrics.sql");
const REVISIONS_SQL: &str = include_str!("../../../migrations/0003_session_revisions.sql");

fn setup_db() -> Connection {
    let conn = Connection::open_in_memory().expect("open in-memory sqlite");
    conn.execute_batch(INIT_SQL)
        .expect("apply migrations/0001_init.sql cleanly");
    conn
}

fn seed_user_and_group(conn: &Connection, user_id: &str, email: &str, group_id: &str) {
    conn.execute(
        "INSERT INTO users (id, email, google_sub, display_name) VALUES (?1, ?2, ?3, ?4)",
        params![user_id, email, format!("sub_{user_id}"), format!("Host {user_id}")],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO groups (id, name, template, share_token) VALUES (?1, ?2, 'futsal', ?3)",
        params![group_id, format!("Grup {group_id}"), format!("share_{group_id}")],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO group_members (id, group_id, user_id, display_name, phone, role)
         VALUES (?1, ?2, ?3, ?4, '6281234567890', 'host')",
        params![
            format!("mem_{user_id}"),
            group_id,
            user_id,
            format!("Host {user_id}")
        ],
    )
    .unwrap();
}

#[test]
fn migration_creates_all_16_tables_and_immutable_seal_guard() {
    let conn = setup_db();
    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(table_count, 16, "harus ada tepat 16 tabel inti MVP");

    // ledger_seal_guard tidak bisa diubah/dihapus
    assert!(conn.execute("DELETE FROM ledger_seal_guard", []).is_err());
    assert!(conn
        .execute("UPDATE ledger_seal_guard SET ok = 2 WHERE ok = 1", [])
        .is_err());
}

#[test]
fn transaction_seal_accepts_balanced_and_rejects_unbalanced_or_unsealed() {
    let mut conn = setup_db();
    seed_user_and_group(&conn, "u1", "u1@example.com", "g1");

    // 1. Transaksi seimbang (3 akun: member + kas + member) + seal => SUKSES
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
             VALUES ('txn_ok', 'g1', 'session_issue', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e1', 'txn_ok', 'g1', 'member:mem_u1', 66000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e2', 'txn_ok', 'g1', 'member:andi', -34000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e3', 'txn_ok', 'g1', 'member:budi', -34000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e4', 'txn_ok', 'g1', 'kas', 2000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_ok'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 2. Append-only: UPDATE & DELETE pada ledger_entries ditolak
    assert!(conn
        .execute("UPDATE ledger_entries SET amount = 0 WHERE id = 'e1'", [])
        .is_err());
    assert!(conn
        .execute("DELETE FROM ledger_entries WHERE id = 'e1'", [])
        .is_err());
    // Tidak boleh menambah entri ke txn yang sudah disegel
    assert!(conn
        .execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e5', 'txn_ok', 'g1', 'kas', 1000)",
            []
        )
        .is_err());
    // Tidak boleh unseal atau delete ledger_txns
    assert!(conn
        .execute("UPDATE ledger_txns SET sealed = 0 WHERE id = 'txn_ok'", [])
        .is_err());
    assert!(conn
        .execute("DELETE FROM ledger_txns WHERE id = 'txn_ok'", [])
        .is_err());

    // 3. Transaksi tidak seimbang ditolak saat seal
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
             VALUES ('txn_bad', 'g1', 'bill_payment', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('eb1', 'txn_bad', 'g1', 'member:andi', 34000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('eb2', 'txn_bad', 'g1', 'holding', -30000)",
            [],
        )
        .unwrap();
        let seal_err = tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_bad'", []);
        assert!(seal_err.is_err(), "transaksi tidak seimbang wajib ditolak");
        tx.rollback().unwrap();
    }

    // 4. Transaksi yang lupa disegel ditolak saat COMMIT oleh deferred FK ledger_seal_guard
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
             VALUES ('txn_unsealed', 'g1', 'bill_payment', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('eu1', 'txn_unsealed', 'g1', 'member:andi', 10000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('eu2', 'txn_unsealed', 'g1', 'holding', -10000)",
            [],
        )
        .unwrap();
        // Lupa UPDATE sealed = 1 -> commit wajib gagal!
        assert!(
            tx.commit().is_err(),
            "transaksi tanpa seal wajib ditolak saat COMMIT"
        );
    }

    // 5. Reversal wajib alasan & tidak boleh double-reverse (UNIQUE reverses_txn_id)
    assert!(conn
        .execute(
            "INSERT INTO ledger_txns (id, group_id, kind, reverses_txn_id, reason, created_by_user_id, sealed)
             VALUES ('rev_no_reason', 'g1', 'reversal', 'txn_ok', '', 'u1', 0)",
            []
        )
        .is_err());

    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, reverses_txn_id, reason, created_by_user_id, sealed)
             VALUES ('rev_1', 'g1', 'reversal', 'txn_ok', 'Salah input pos biaya', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('re1', 'rev_1', 'g1', 'member:mem_u1', -66000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('re2', 'rev_1', 'g1', 'member:andi', 34000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('re3', 'rev_1', 'g1', 'member:budi', 34000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('re4', 'rev_1', 'g1', 'kas', -2000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'rev_1'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // Double reversal terhadap txn_ok wajib ditolak oleh UNIQUE(reverses_txn_id)
    assert!(conn
        .execute(
            "INSERT INTO ledger_txns (id, group_id, kind, reverses_txn_id, reason, created_by_user_id, sealed)
             VALUES ('rev_2', 'g1', 'reversal', 'txn_ok', 'Coba reverse lagi', 'u1', 0)",
            []
        )
        .is_err());
}

#[test]
fn large_rupiah_over_i32_max_roundtrips_as_exact_sqlite_integer() {
    let mut conn = setup_db();
    seed_user_and_group(&conn, "u1", "u1@example.com", "g1");

    let amount: i64 = 50_000_000_000; // Rp 50 miliar (> i32::MAX)
    let encoded = encode_rupiah_for_d1(amount).unwrap();
    let as_f64 = match encoded {
        D1BoundRupiah::SafeFloat64(v) => v,
        _ => panic!("expected SafeFloat64 for 50 billion"),
    };

    let tx = conn.transaction().unwrap();
    tx.execute(
        "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
         VALUES ('txn_big', 'g1', 'bill_payment', 'u1', 0)",
        [],
    )
    .unwrap();
    tx.execute(
        "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
         VALUES ('ebig1', 'txn_big', 'g1', 'member:mem_u1', ?1)",
        params![as_f64],
    )
    .unwrap();
    tx.execute(
        "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
         VALUES ('ebig2', 'txn_big', 'g1', 'holding', ?1)",
        params![-as_f64],
    )
    .unwrap();
    tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_big'", [])
        .unwrap();
    tx.commit().unwrap();

    let (stored_amount, typeof_col): (i64, String) = conn
        .query_row(
            "SELECT amount, typeof(amount) FROM ledger_entries WHERE id = 'ebig1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(stored_amount, amount);
    assert_eq!(
        typeof_col, "integer",
        "SQLite INTEGER affinity harus menyimpan f64 bilangan bulat sebagai integer eksak"
    );
}

#[test]
fn two_group_isolation_prevents_cross_group_access() {
    let conn = setup_db();
    seed_user_and_group(&conn, "host_a", "a@example.com", "group_a");
    seed_user_and_group(&conn, "host_b", "b@example.com", "group_b");

    // Query otorisasi scoped per grup (pola yang dipakai middleware Host di apps/api)
    let check_host = |user_id: &str, group_id: &str| -> Result<bool> {
        let count: i64 = conn.query_row(
            "SELECT COUNT(*) FROM group_members
             WHERE group_id = ?1 AND user_id = ?2 AND role = 'host' AND is_active = 1",
            params![group_id, user_id],
            |r| r.get(0),
        )?;
        Ok(count > 0)
    };

    assert!(check_host("host_a", "group_a").unwrap());
    assert!(check_host("host_b", "group_b").unwrap());
    assert!(
        !check_host("host_a", "group_b").unwrap(),
        "Host Grup A tidak boleh mengakses Grup B"
    );
    assert!(
        !check_host("host_b", "group_a").unwrap(),
        "Host Grup B tidak boleh mengakses Grup A"
    );
}

#[test]
fn uu_pdp_permanent_anonymization_preserves_balanced_ledger() {
    let mut conn = setup_db();
    seed_user_and_group(&conn, "u_del", "del@example.com", "g_del");

    // Buat 1 sesi sudah settled + 1 transaksi ledger seimbang
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
             VALUES ('txn_del', 'g_del', 'bill_payment', 'u_del', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('ed1', 'txn_del', 'g_del', 'member:mem_u_del', 50000)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('ed2', 'txn_del', 'g_del', 'holding', -50000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_del'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // Buat auth_session aktif
    conn.execute(
        "INSERT INTO auth_sessions (id, user_id, expires_at)
         VALUES ('sess_hash_1', 'u_del', '2027-01-01T00:00:00Z')",
        [],
    )
    .unwrap();

    // Jalankan anonimisasi permanen + arsip grup + cabut sesi dalam 1 transaksi
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "UPDATE groups SET status = 'archived'
             WHERE id IN (SELECT group_id FROM group_members WHERE user_id = 'u_del' AND role = 'host')",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE schedules SET active = 0
             WHERE group_id IN (SELECT group_id FROM group_members WHERE user_id = 'u_del' AND role = 'host')",
            [],
        )
        .unwrap();
        tx.execute("DELETE FROM auth_sessions WHERE user_id = 'u_del'", [])
            .unwrap();
        tx.execute(
            "UPDATE group_members
             SET display_name = 'Mantan anggota', phone = NULL, user_id = NULL, is_active = 0
             WHERE user_id = 'u_del'",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE users
             SET email = NULL, google_sub = NULL, display_name = 'Mantan anggota',
                 anonymized_at = strftime('%Y-%m-%dT%H:%M:%SZ', 'now')
             WHERE id = 'u_del'",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Verifikasi PII hilang permanen & ledger tetap utuh seimbang
    let (email, sub, name): (Option<String>, Option<String>, String) = conn
        .query_row(
            "SELECT email, google_sub, display_name FROM users WHERE id = 'u_del'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(email, None);
    assert_eq!(sub, None);
    assert_eq!(name, "Mantan anggota");

    let ledger_sum: i64 = conn
        .query_row(
            "SELECT SUM(amount) FROM ledger_entries WHERE txn_id = 'txn_del'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(ledger_sum, 0);

    let group_status: String = conn
        .query_row("SELECT status FROM groups WHERE id = 'g_del'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(group_status, "archived");
}

#[test]
fn issue_fifo_cancel_issue_and_reissue_cycle_remains_consistent() {
    let mut conn = setup_db();
    seed_user_and_group(&conn, "u1", "u1@example.com", "g1");

    // Tambah Gilang sebagai member
    conn.execute(
        "INSERT INTO group_members (id, group_id, display_name, role)
         VALUES ('mem_gilang', 'g1', 'Gilang', 'member')",
        [],
    )
    .unwrap();

    // Sesi 1 sudah ditagih: Gilang masih punya bill_1 unpaid Rp50.000
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, created_by_user_id, sealed)
             VALUES ('txn_s1', 'g1', 'session_issue', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('s1_e1', 'txn_s1', 'g1', 'member:mem_gilang', -50000),
                    ('s1_e2', 'txn_s1', 'g1', 'member:mem_u1', 50000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_s1'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO sessions (id, group_id, title, starts_at, status, rsvp_token, issued_txn_id)
             VALUES ('ses_1', 'g1', 'Sesi 1', '2026-12-10T13:00:00Z', 'billed', 'rsvp_1', 'txn_s1')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, status, bill_token)
             VALUES ('bill_1', 'ses_1', 'mem_gilang', 50000, 0, 50000, 'unpaid', 'btok_1')",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Sesi 2 diterbitkan: Gilang menalangi Rp100k, share Rp45k -> excess Rp55k menutup bill_1 (Rp50k) secara FIFO!
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO sessions (id, group_id, title, starts_at, status, rsvp_token)
             VALUES ('ses_2', 'g1', 'Sesi 2', '2026-12-17T13:00:00Z', 'draft', 'rsvp_2')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_s2', 'g1', 'session_issue', 'idem_s2_v1', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('s2_e1', 'txn_s2', 'g1', 'member:mem_gilang', -45000),
                    ('s2_e2', 'txn_s2', 'g1', 'member:mem_gilang', 100000),
                    ('s2_e3', 'txn_s2', 'g1', 'member:mem_u1', -55000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_s2'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, status, bill_token)
             VALUES ('bill_2_g', 'ses_2', 'mem_gilang', 45000, 45000, 0, 'paid', 'btok_2g'),
                    ('bill_2_u', 'ses_2', 'mem_u1', 55000, 50000, 5000, 'unpaid', 'btok_2u')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO bill_credit_allocations (id, source_session_id, target_bill_id, amount)
             VALUES ('bca_1', 'ses_2', 'bill_1', 50000)",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE bills SET fifo_credit_applied = 50000, status = 'paid' WHERE id = 'bill_1'",
            [],
        )
        .unwrap();
        tx.execute("UPDATE sessions SET status = 'settled' WHERE id = 'ses_1'", [])
            .unwrap();
        tx.execute(
            "UPDATE sessions SET status = 'billed', issued_txn_id = 'txn_s2' WHERE id = 'ses_2'",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Batalkan tagihan Sesi 2 -> reverse txn_s2, rollback FIFO bill_1, void bills Sesi 2, Sesi 2 kembali ke draft
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, reverses_txn_id, reason, created_by_user_id, sealed)
             VALUES ('txn_s2_rev', 'g1', 'reversal', 'txn_s2', 'Revisi biaya', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('s2r_e1', 'txn_s2_rev', 'g1', 'member:mem_gilang', 45000),
                    ('s2r_e2', 'txn_s2_rev', 'g1', 'member:mem_gilang', -100000),
                    ('s2r_e3', 'txn_s2_rev', 'g1', 'member:mem_u1', 55000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_s2_rev'", [])
            .unwrap();
        tx.execute(
            "UPDATE bill_credit_allocations SET reverted_at = '2026-12-17T14:00:00Z' WHERE id = 'bca_1'",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE bills SET fifo_credit_applied = 0, status = 'unpaid' WHERE id = 'bill_1'",
            [],
        )
        .unwrap();
        tx.execute("UPDATE sessions SET status = 'billed' WHERE id = 'ses_1'", [])
            .unwrap();
        tx.execute("UPDATE bills SET status = 'void' WHERE session_id = 'ses_2'", [])
            .unwrap();
        tx.execute(
            "UPDATE sessions SET status = 'draft', issued_txn_id = NULL WHERE id = 'ses_2'",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Terbitkan ulang Sesi 2 (partial unique index uq_bills_active_session_member mengizinkan baris bill baru!)
    conn.execute(
        "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, status, bill_token)
         VALUES ('bill_2_g_v2', 'ses_2', 'mem_gilang', 40000, 0, 40000, 'unpaid', 'btok_2g_v2')",
        [],
    )
    .expect("re-issue setelah void harus diizinkan oleh partial unique index");

    let gilang_bal: i64 = conn
        .query_row(
            "SELECT SUM(amount) FROM ledger_entries WHERE group_id = 'g1' AND account = 'member:mem_gilang'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(gilang_bal, -50_000, "saldo Gilang kembali tepat -Rp50.000 setelah cancel-issue");
}

#[test]
fn payment_installments_reimbursement_kas_expense_and_reversal_flow() {
    let mut conn = setup_db();
    seed_user_and_group(&conn, "u1", "host@example.com", "g1");

    // Tambah Andi (peserta) dan Raka (penalang)
    conn.execute(
        "INSERT INTO group_members (id, group_id, display_name, phone, role)
         VALUES ('mem_andi', 'g1', 'Andi', '628123456789', 'member'),
                ('mem_raka', 'g1', 'Raka', '628199999999', 'member')",
        [],
    )
    .unwrap();

    // Terbitkan sesi 1: Biaya Rp100.000 ditalangi Raka; Andi & Host masing-masing share Rp51.000 (surplus kas +Rp2.000)
    // -> member:mem_raka +100.000, member:mem_andi -51.000, member:mem_u1 -51.000, kas +2.000 (SUM = 0)
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_issue', 'g1', 'session_issue', 'idem_issue_1', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('ie1', 'txn_issue', 'g1', 'member:mem_raka', 100000),
                    ('ie2', 'txn_issue', 'g1', 'member:mem_andi', -51000),
                    ('ie3', 'txn_issue', 'g1', 'member:mem_u1', -51000),
                    ('ie4', 'txn_issue', 'g1', 'kas', 2000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_issue'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO sessions (id, group_id, title, starts_at, status, rsvp_token, issued_txn_id)
             VALUES ('ses_1', 'g1', 'Futsal Kamis', '2026-12-15T13:00:00Z', 'billed', 'rsvp_1', 'txn_issue')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO bills (id, session_id, member_id, share, credit_applied, amount_due, status, bill_token)
             VALUES ('bill_andi', 'ses_1', 'mem_andi', 51000, 0, 51000, 'unpaid', 'btok_andi'),
                    ('bill_host', 'ses_1', 'mem_u1', 51000, 0, 51000, 'paid', 'btok_host')",
            [],
        )
        .unwrap();
        // Anggap bill_host sudah dibayar penuh via paid_amount
        tx.execute("UPDATE bills SET paid_amount = 51000 WHERE id = 'bill_host'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 1. Cicilan 1 Andi: Rp20.000 -> status bill_andi jadi 'partial', sesi tetap 'billed'
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_p1', 'g1', 'bill_payment', 'bill', 'bill_andi', 'idem_p1', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('p1_e1', 'txn_p1', 'g1', 'member:mem_andi', 20000),
                    ('p1_e2', 'txn_p1', 'g1', 'holding', -20000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_p1'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO payments (id, group_id, bill_id, member_id, amount, method, source, paid_at, notes, ledger_txn_id)
             VALUES ('pay_1', 'g1', 'bill_andi', 'mem_andi', 20000, 'bank_transfer', 'manual', '2026-12-15T14:00:00Z', 'DP 1', 'txn_p1')",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE bills SET paid_amount = 20000, status = 'partial' WHERE id = 'bill_andi'",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // 2. Pelunasan Andi: Rp31.000 -> bill_andi 'paid', seluruh bill lunas -> ses_1 otomatis 'settled'
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_p2', 'g1', 'bill_payment', 'bill', 'bill_andi', 'idem_p2', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('p2_e1', 'txn_p2', 'g1', 'member:mem_andi', 31000),
                    ('p2_e2', 'txn_p2', 'g1', 'holding', -31000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_p2'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO payments (id, group_id, bill_id, member_id, amount, method, source, paid_at, ledger_txn_id)
             VALUES ('pay_2', 'g1', 'bill_andi', 'mem_andi', 31000, 'ewallet_qris', 'manual', '2026-12-15T15:00:00Z', 'txn_p2')",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE bills SET paid_amount = 51000, status = 'paid' WHERE id = 'bill_andi'",
            [],
        )
        .unwrap();
        tx.execute("UPDATE sessions SET status = 'settled' WHERE id = 'ses_1'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 3. Penggantian penalang Raka: Rp70.000 (melebihi Dana di Bendahara Rp51.000 -> holding jadi +Rp19.000, sah!)
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_reimb', 'g1', 'reimbursement', 'member', 'mem_raka', 'idem_reimb', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('r_e1', 'txn_reimb', 'g1', 'member:mem_raka', -70000),
                    ('r_e2', 'txn_reimb', 'g1', 'holding', 70000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_reimb'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 4. Pengeluaran Kas Rp1.500 (reason wajib)
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, reason, idempotency_key, created_by_user_id, sealed)
             VALUES ('txn_kas', 'g1', 'kas_expense', 'Beli air mineral', 'idem_kas', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('k_e1', 'txn_kas', 'g1', 'kas', -1500),
                    ('k_e2', 'txn_kas', 'g1', 'holding', 1500)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_kas'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 5. Reversal pembayaran pelunasan Andi (pay_2 / txn_p2) -> bill_andi balik ke 'partial', ses_1 balik ke 'billed'
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reverses_txn_id, reason, created_by_user_id, sealed)
             VALUES ('txn_rev_p2', 'g1', 'reversal', 'bill', 'bill_andi', 'txn_p2', 'Transfer belum masuk rekening', 'u1', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('rv_e1', 'txn_rev_p2', 'g1', 'member:mem_andi', -31000),
                    ('rv_e2', 'txn_rev_p2', 'g1', 'holding', 31000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_rev_p2'", [])
            .unwrap();
        tx.execute(
            "UPDATE payments SET reversed_by_txn_id = 'txn_rev_p2' WHERE id = 'pay_2'",
            [],
        )
        .unwrap();
        tx.execute(
            "UPDATE bills SET paid_amount = 20000, status = 'partial' WHERE id = 'bill_andi'",
            [],
        )
        .unwrap();
        tx.execute("UPDATE sessions SET status = 'billed' WHERE id = 'ses_1'", [])
            .unwrap();
        tx.commit().unwrap();
    }

    // 6. Reverse ganda atas txn_p2 wajib ditolak oleh UNIQUE(reverses_txn_id)
    let dup_rev = conn.execute(
        "INSERT INTO ledger_txns (id, group_id, kind, reverses_txn_id, reason, created_by_user_id, sealed)
         VALUES ('txn_rev_p2_dup', 'g1', 'reversal', 'txn_p2', 'Coba reverse lagi', 'u1', 0)",
        [],
    );
    assert!(dup_rev.is_err(), "double reversal harus ditolak oleh UNIQUE(reverses_txn_id)");

    // Verifikasi saldo 3 akun via SUM(amount)
    let bal = |acct: &str| -> i64 {
        conn.query_row(
            "SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE group_id = 'g1' AND account = ?1",
            params![acct],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(bal("member:mem_andi"), -31_000);
    assert_eq!(bal("member:mem_raka"), 30_000);
    assert_eq!(bal("member:mem_u1"), -51_000);
    assert_eq!(bal("kas"), 500);
    // holding = -20k (p1) - 31k (p2) + 70k (reimb) + 1.5k (kas) + 31k (rev p2) = +51.500 (treasury = -51.500)
    assert_eq!(bal("holding"), 51_500);
    assert_eq!(
        bal("member:mem_andi")
            + bal("member:mem_raka")
            + bal("member:mem_u1")
            + bal("kas")
            + bal("holding"),
        0,
        "jumlah seluruh saldo akun buku kas grup harus selalu tepat 0"
    );

    let ses_status: String = conn
        .query_row("SELECT status FROM sessions WHERE id = 'ses_1'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(ses_status, "billed");
}

#[test]
fn metrics_migration_tracks_zero_pii_public_views_and_rejects_invalid_kind() {
    let conn = setup_db();
    conn.execute_batch(METRICS_SQL)
        .expect("apply migrations/0002_metrics.sql cleanly");
    seed_user_and_group(&conn, "u_met", "met@example.com", "g_met");

    let table_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(table_count, 17, "16 tabel inti + 1 tabel public_link_views");

    conn.execute(
        "INSERT INTO public_link_views (id, group_id, link_kind) VALUES ('v1', 'g_met', 'share')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO public_link_views (id, group_id, link_kind) VALUES ('v2', 'g_met', 'rsvp')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO public_link_views (id, group_id, link_kind) VALUES ('v3', 'g_met', 'bill')",
        [],
    )
    .unwrap();

    let bad = conn.execute(
        "INSERT INTO public_link_views (id, group_id, link_kind) VALUES ('v4', 'g_met', 'invalid')",
        [],
    );
    assert!(bad.is_err(), "link_kind tidak valid harus ditolak CHECK constraint");

    let count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM public_link_views WHERE group_id = 'g_met'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(count, 3);
}

#[test]
fn session_revisions_migration_preserves_existing_ledger_and_enforces_triggers() {
    let mut conn = setup_db();
    conn.execute_batch(METRICS_SQL)
        .expect("apply migrations/0002_metrics.sql cleanly");
    seed_user_and_group(&conn, "u_rev", "rev@example.com", "g_rev");

    // Seed existing issued session + sealed ledger_txns + ledger_entries BEFORE migration 0003
    conn.execute(
        "INSERT INTO group_members (id, group_id, display_name, role)
         VALUES ('mem_budi', 'g_rev', 'Budi', 'member')",
        [],
    )
    .unwrap();
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, created_by_user_id, sealed)
             VALUES ('txn_old', 'g_rev', 'session_issue', 'session', 'ses_rev', 'u_rev', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e1', 'txn_old', 'g_rev', 'member:mem_u_rev', 100000),
                    ('e2', 'txn_old', 'g_rev', 'member:mem_budi', -100000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_old'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO sessions (id, group_id, title, starts_at, status, rsvp_token, issued_txn_id)
             VALUES ('ses_rev', 'g_rev', 'Mini Soccer', '2026-12-17T13:00:00Z', 'billed', 'tok_rev', 'txn_old')",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Apply migration 0003 on live-like data (inside transaction, matching Cloudflare D1 runner)
    {
        let tx = conn.transaction().unwrap();
        tx.execute_batch(REVISIONS_SQL)
            .expect("apply migrations/0003_session_revisions.sql cleanly");
        tx.commit().unwrap();
    }

    // Verify existing rows preserved & FK integrity intact
    let fk_violations: i64 = conn
        .query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |r| r.get(0))
        .unwrap();
    assert_eq!(fk_violations, 0, "migrasi 0003 tidak boleh meninggalkan pelanggaran FK");

    let old_cnt: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM ledger_txns WHERE id = 'txn_old' AND sealed = 1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(old_cnt, 1);

    // Append-only trigger still rejects DELETE on ledger_txns
    assert!(conn
        .execute("DELETE FROM ledger_txns WHERE id = 'txn_old'", [])
        .is_err());

    // `session_revision` (`kind='session_issue', ref_type='session_revision'`) without reason must fail trigger
    assert!(conn
        .execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, created_by_user_id, sealed)
             VALUES ('txn_noreason', 'g_rev', 'session_issue', 'session_revision', 'ses_rev', 'u_rev', 0)",
            [],
        )
        .is_err());

    // Balanced `session_revision` with reason succeeds + seals cleanly + records history tables
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reason, created_by_user_id, sealed)
             VALUES ('txn_rev1', 'g_rev', 'session_issue', 'session_revision', 'ses_rev', 'Tambah konsumsi', 'u_rev', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e3', 'txn_rev1', 'g_rev', 'member:mem_u_rev', 20000),
                    ('e4', 'txn_rev1', 'g_rev', 'member:mem_budi', -20000)",
            [],
        )
        .unwrap();
        tx.execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_rev1'", [])
            .unwrap();
        tx.execute(
            "INSERT INTO session_revisions (id, session_id, revision_no, reason, ledger_txn_id, prev_total_cost, new_total_cost, kas_delta_change, idempotency_key, created_by_user_id)
             VALUES ('rev_1', 'ses_rev', 1, 'Tambah konsumsi', 'txn_rev1', 200000, 240000, 0, 'idem_rev_1', 'u_rev')",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO session_revision_member_deltas (id, revision_id, member_id, prev_is_billed, new_is_billed, prev_share, new_share, prev_talangan, new_talangan, prev_status, new_status)
             VALUES ('d_1', 'rev_1', 'mem_budi', 1, 1, 100000, 120000, 0, 0, 'unpaid', 'unpaid')",
            [],
        )
        .unwrap();
        tx.commit().unwrap();
    }

    // Unbalanced `session_revision` seal must still be rejected by trigger
    {
        let tx = conn.transaction().unwrap();
        tx.execute(
            "INSERT INTO ledger_txns (id, group_id, kind, ref_type, ref_id, reason, created_by_user_id, sealed)
             VALUES ('txn_bad', 'g_rev', 'session_issue', 'session_revision', 'ses_rev', 'Tidak seimbang', 'u_rev', 0)",
            [],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO ledger_entries (id, txn_id, group_id, account, amount)
             VALUES ('e5', 'txn_bad', 'g_rev', 'member:mem_u_rev', 10000),
                    ('e6', 'txn_bad', 'g_rev', 'member:mem_budi', -5000)",
            [],
        )
        .unwrap();
        assert!(tx
            .execute("UPDATE ledger_txns SET sealed = 1 WHERE id = 'txn_bad'", [])
            .is_err());
    }
}

#[test]
fn app_settings_migration_seeds_defaults_and_allows_updates() {
    let conn = setup_db();
    let migration_0004 = include_str!("../../../migrations/0004_app_settings.sql");
    conn.execute_batch(migration_0004).unwrap();
    // Idempotent re-apply check
    conn.execute_batch(migration_0004).unwrap();

    let free_groups: String = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'free_max_active_groups'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(free_groups, "1");

    let pro_parts: String = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'pro_max_participants_per_session'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(pro_parts, "60");

    conn.execute(
        "INSERT INTO app_settings (key, value) VALUES ('free_max_active_groups', '3')
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [],
    )
    .unwrap();
    let updated: String = conn
        .query_row(
            "SELECT value FROM app_settings WHERE key = 'free_max_active_groups'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(updated, "3");
}
