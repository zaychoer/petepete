-- Petepete MVP — Skema Awal Cloudflare D1 (16 Tabel Inti + Trigger Append-Only & Transaction Seal)
-- Semua nominal uang disimpan dalam INTEGER Rupiah (tanpa float).
-- Semua timestamp disimpan dalam ISO-8601 UTC TEXT (mis. 2026-12-15T04:00:00Z).

PRAGMA foreign_keys = ON;

-- ============================================================================
-- 1. AUTH & USERS (3 tabel)
-- ============================================================================

CREATE TABLE users (
    id TEXT PRIMARY KEY,
    email TEXT UNIQUE,
    google_sub TEXT UNIQUE,
    display_name TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    anonymized_at TEXT
);

CREATE TABLE auth_sessions (
    id TEXT PRIMARY KEY, -- SHA-256 hex dari cookie token __Host-session
    user_id TEXT NOT NULL REFERENCES users(id),
    expires_at TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    revoked_at TEXT
);
CREATE INDEX idx_auth_sessions_user ON auth_sessions(user_id);

CREATE TABLE email_otps (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL,
    code_hash TEXT NOT NULL, -- SHA-256 hex(salt || ':' || code)
    salt TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0 CHECK (attempts >= 0 AND attempts <= 5),
    expires_at TEXT NOT NULL,
    consumed_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_email_otps_email_created ON email_otps(email, created_at);

-- ============================================================================
-- 2. DOMAIN INTI: GROUP, MEMBERS, SCHEDULES (3 tabel)
-- ============================================================================

CREATE TABLE groups (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    template TEXT NOT NULL CHECK (template IN ('futsal', 'badminton', 'padel', 'mini_soccer', 'liburan', 'umum')),
    status TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active', 'archived')),
    rounding_unit INTEGER NOT NULL DEFAULT 1000 CHECK (rounding_unit IN (1, 100, 500, 1000)),
    payment_instructions_json TEXT,
    share_token TEXT NOT NULL UNIQUE,
    plan TEXT NOT NULL DEFAULT 'free' CHECK (plan IN ('free', 'pro')),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);

CREATE TABLE group_members (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    user_id TEXT REFERENCES users(id),
    display_name TEXT NOT NULL,
    phone TEXT, -- privat; dilarang dikembalikan pada endpoint publik
    role TEXT NOT NULL CHECK (role IN ('host', 'member', 'guest')),
    default_weight_centi INTEGER NOT NULL DEFAULT 100 CHECK (default_weight_centi >= 1),
    is_active INTEGER NOT NULL DEFAULT 1 CHECK (is_active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_group_members_group ON group_members(group_id);
CREATE INDEX idx_group_members_user ON group_members(user_id) WHERE user_id IS NOT NULL;

CREATE TABLE schedules (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    name TEXT NOT NULL,
    rrule TEXT NOT NULL,
    default_start_time TEXT NOT NULL, -- HH:MM dalam WIB (Asia/Jakarta)
    cost_template_json TEXT NOT NULL DEFAULT '[]',
    lead_days INTEGER NOT NULL DEFAULT 3 CHECK (lead_days >= 1 AND lead_days <= 7),
    active INTEGER NOT NULL DEFAULT 1 CHECK (active IN (0, 1)),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_schedules_group_active ON schedules(group_id, active);

-- ============================================================================
-- 3. DOUBLE-ENTRY LEDGER 3-AKUN & TRANSACTION SEAL GUARD (3 tabel)
-- ============================================================================

CREATE TABLE ledger_seal_guard (
    ok INTEGER PRIMARY KEY CHECK (ok = 1)
);
INSERT INTO ledger_seal_guard(ok) VALUES (1);

CREATE TRIGGER trg_ledger_seal_guard_no_insert
BEFORE INSERT ON ledger_seal_guard
BEGIN
    SELECT RAISE(ABORT, 'ledger_seal_guard is immutable');
END;

CREATE TRIGGER trg_ledger_seal_guard_no_update
BEFORE UPDATE ON ledger_seal_guard
BEGIN
    SELECT RAISE(ABORT, 'ledger_seal_guard is immutable');
END;

CREATE TRIGGER trg_ledger_seal_guard_no_delete
BEFORE DELETE ON ledger_seal_guard
BEGIN
    SELECT RAISE(ABORT, 'ledger_seal_guard is immutable');
END;

CREATE TABLE ledger_txns (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    kind TEXT NOT NULL CHECK (kind IN ('session_issue', 'bill_payment', 'reimbursement', 'kas_expense', 'reversal')),
    ref_type TEXT,
    ref_id TEXT,
    idempotency_key TEXT,
    reverses_txn_id TEXT UNIQUE REFERENCES ledger_txns(id),
    reason TEXT,
    created_by_user_id TEXT NOT NULL REFERENCES users(id),
    sealed INTEGER NOT NULL DEFAULT 0
        CHECK (sealed IN (0, 1))
        REFERENCES ledger_seal_guard(ok) DEFERRABLE INITIALLY DEFERRED,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    CHECK (
        kind NOT IN ('reversal', 'kas_expense')
        OR (reason IS NOT NULL AND length(trim(reason)) > 0)
    ),
    CHECK (
        (kind = 'reversal' AND reverses_txn_id IS NOT NULL)
        OR (kind != 'reversal' AND reverses_txn_id IS NULL)
    )
);
CREATE UNIQUE INDEX uq_ledger_txns_group_idempotency
    ON ledger_txns(group_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
CREATE INDEX idx_ledger_txns_group_created ON ledger_txns(group_id, created_at);

CREATE TABLE ledger_entries (
    id TEXT PRIMARY KEY,
    txn_id TEXT NOT NULL REFERENCES ledger_txns(id),
    group_id TEXT NOT NULL REFERENCES groups(id),
    account TEXT NOT NULL CHECK (
        account = 'kas'
        OR account = 'holding'
        OR account LIKE 'member:%'
    ),
    amount INTEGER NOT NULL CHECK (amount != 0),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_ledger_entries_group_account ON ledger_entries(group_id, account);
CREATE INDEX idx_ledger_entries_txn ON ledger_entries(txn_id);

-- Trigger append-only & integritas pada ledger_entries
CREATE TRIGGER trg_ledger_entries_no_update
BEFORE UPDATE ON ledger_entries
BEGIN
    SELECT RAISE(ABORT, 'ledger_entries is append-only');
END;

CREATE TRIGGER trg_ledger_entries_no_delete
BEFORE DELETE ON ledger_entries
BEGIN
    SELECT RAISE(ABORT, 'ledger_entries is append-only');
END;

CREATE TRIGGER trg_ledger_entries_only_unsealed
BEFORE INSERT ON ledger_entries
WHEN (SELECT sealed FROM ledger_txns WHERE id = NEW.txn_id) != 0
BEGIN
    SELECT RAISE(ABORT, 'cannot append entries to a sealed ledger transaction');
END;

CREATE TRIGGER trg_ledger_entries_same_group
BEFORE INSERT ON ledger_entries
WHEN (SELECT group_id FROM ledger_txns WHERE id = NEW.txn_id) != NEW.group_id
BEGIN
    SELECT RAISE(ABORT, 'ledger entry group_id mismatch');
END;

-- Trigger Transaction Seal & immutability pada ledger_txns
CREATE TRIGGER trg_ledger_txns_no_delete
BEFORE DELETE ON ledger_txns
BEGIN
    SELECT RAISE(ABORT, 'ledger_txns is append-only');
END;

CREATE TRIGGER trg_ledger_txns_seal_only
BEFORE UPDATE ON ledger_txns
WHEN NOT (
    OLD.sealed = 0
    AND NEW.sealed = 1
    AND NEW.id = OLD.id
    AND NEW.group_id = OLD.group_id
    AND NEW.kind = OLD.kind
    AND NEW.ref_type IS OLD.ref_type
    AND NEW.ref_id IS OLD.ref_id
    AND NEW.idempotency_key IS OLD.idempotency_key
    AND NEW.reverses_txn_id IS OLD.reverses_txn_id
    AND NEW.reason IS OLD.reason
    AND NEW.created_by_user_id = OLD.created_by_user_id
    AND NEW.created_at = OLD.created_at
)
BEGIN
    SELECT RAISE(ABORT, 'ledger_txns is append-only except one-time sealing');
END;

CREATE TRIGGER trg_ledger_txns_verify_balance_on_seal
BEFORE UPDATE ON ledger_txns
WHEN OLD.sealed = 0 AND NEW.sealed = 1
BEGIN
    SELECT CASE
        WHEN (SELECT COUNT(*) FROM ledger_entries WHERE txn_id = NEW.id) < 2
        THEN RAISE(ABORT, 'ledger transaction requires at least 2 entries')
    END;
    SELECT CASE
        WHEN (SELECT COALESCE(SUM(amount), 0) FROM ledger_entries WHERE txn_id = NEW.id) != 0
        THEN RAISE(ABORT, 'ledger transaction entries must sum to zero')
    END;
END;

-- ============================================================================
-- 4. SESSION, COST ITEMS, PARTICIPANTS (4 tabel)
-- ============================================================================

CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    schedule_id TEXT REFERENCES schedules(id),
    title TEXT NOT NULL,
    starts_at TEXT NOT NULL,
    ends_at TEXT,
    target_budget INTEGER CHECK (target_budget IS NULL OR target_budget >= 0),
    status TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft', 'billed', 'settled')),
    rsvp_token TEXT NOT NULL UNIQUE,
    rsvp_version INTEGER NOT NULL DEFAULT 1,
    issued_txn_id TEXT REFERENCES ledger_txns(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX uq_sessions_schedule_start
    ON sessions(schedule_id, starts_at)
    WHERE schedule_id IS NOT NULL;
CREATE INDEX idx_sessions_group_starts ON sessions(group_id, starts_at);

CREATE TABLE cost_items (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id),
    category TEXT NOT NULL,
    label TEXT NOT NULL,
    quantity INTEGER NOT NULL DEFAULT 1 CHECK (quantity >= 1),
    unit_price INTEGER NOT NULL CHECK (unit_price >= 0),
    total_amount INTEGER NOT NULL CHECK (total_amount = quantity * unit_price),
    paid_by_member_id TEXT NOT NULL REFERENCES group_members(id),
    scope TEXT NOT NULL DEFAULT 'all' CHECK (scope IN ('all', 'subset')),
    notes TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_cost_items_session ON cost_items(session_id);

CREATE TABLE cost_item_members (
    cost_item_id TEXT NOT NULL REFERENCES cost_items(id) ON DELETE CASCADE,
    member_id TEXT NOT NULL REFERENCES group_members(id),
    PRIMARY KEY (cost_item_id, member_id)
);

CREATE TABLE session_participants (
    session_id TEXT NOT NULL REFERENCES sessions(id),
    member_id TEXT NOT NULL REFERENCES group_members(id),
    rsvp TEXT NOT NULL DEFAULT 'none' CHECK (rsvp IN ('none', 'yes', 'no', 'maybe')),
    is_billed INTEGER NOT NULL DEFAULT 1 CHECK (is_billed IN (0, 1)),
    weight_centi INTEGER NOT NULL DEFAULT 100 CHECK (weight_centi >= 1),
    custom_amount INTEGER CHECK (custom_amount IS NULL OR custom_amount >= 0),
    PRIMARY KEY (session_id, member_id)
);
CREATE INDEX idx_session_participants_session ON session_participants(session_id);

-- ============================================================================
-- 5. BILLS, PAYMENTS & FIFO CREDIT ALLOCATIONS (3 tabel)
-- ============================================================================

CREATE TABLE bills (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id),
    member_id TEXT NOT NULL REFERENCES group_members(id),
    share INTEGER NOT NULL CHECK (share >= 0),
    credit_applied INTEGER NOT NULL DEFAULT 0 CHECK (credit_applied >= 0),
    amount_due INTEGER NOT NULL CHECK (amount_due >= 0 AND amount_due = share - credit_applied),
    paid_amount INTEGER NOT NULL DEFAULT 0 CHECK (paid_amount >= 0),
    fifo_credit_applied INTEGER NOT NULL DEFAULT 0 CHECK (fifo_credit_applied >= 0),
    status TEXT NOT NULL CHECK (status IN ('unpaid', 'partial', 'paid', 'void')),
    bill_token TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE UNIQUE INDEX uq_bills_active_session_member
    ON bills(session_id, member_id)
    WHERE status != 'void';
CREATE INDEX idx_bills_member_status ON bills(member_id, status);

CREATE TABLE payments (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    bill_id TEXT NOT NULL REFERENCES bills(id),
    member_id TEXT NOT NULL REFERENCES group_members(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    method TEXT NOT NULL CHECK (method IN ('bank_transfer', 'cash', 'ewallet_qris', 'other')),
    source TEXT NOT NULL DEFAULT 'manual' CHECK (source IN ('manual', 'gateway')),
    gateway_ref TEXT,
    paid_at TEXT NOT NULL,
    notes TEXT,
    ledger_txn_id TEXT NOT NULL REFERENCES ledger_txns(id),
    reversed_by_txn_id TEXT REFERENCES ledger_txns(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_payments_bill ON payments(bill_id);
CREATE INDEX idx_payments_group_paid ON payments(group_id, paid_at);

CREATE TABLE bill_credit_allocations (
    id TEXT PRIMARY KEY,
    source_session_id TEXT NOT NULL REFERENCES sessions(id),
    target_bill_id TEXT NOT NULL REFERENCES bills(id),
    amount INTEGER NOT NULL CHECK (amount > 0),
    reverted_at TEXT,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX idx_bca_source_session ON bill_credit_allocations(source_session_id);
CREATE INDEX idx_bca_target_bill ON bill_credit_allocations(target_bill_id);
