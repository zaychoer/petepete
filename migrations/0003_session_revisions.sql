-- Petepete D1 Migration 0003: Session Revision (Revisi Tagihan)
-- Strategi non-destruktif (tanpa rebuild tabel `ledger_txns` agar 100% aman untuk FK & D1 produksi):
-- Transaksi ledger revisi disimpan sebagai `kind = 'session_issue'` dengan `ref_type = 'session_revision'`
-- dan `reason` wajib tidak kosong (dijaga trigger DB), serta terhubung dari tabel `session_revisions`.

-- 1. Index referensi & trigger kewajiban `reason` untuk `session_revision` pada `ledger_txns`
CREATE INDEX IF NOT EXISTS idx_ledger_txns_ref ON ledger_txns(ref_type, ref_id, kind);

CREATE TRIGGER trg_ledger_txns_revision_reason
BEFORE INSERT ON ledger_txns
WHEN NEW.ref_type = 'session_revision'
 AND (NEW.reason IS NULL OR length(trim(NEW.reason)) = 0)
BEGIN
    SELECT RAISE(ABORT, 'session_revision requires non-empty reason');
END;

-- 2. Tambah kolom ringkas revisi pada `sessions`
ALTER TABLE sessions ADD COLUMN revision_count INTEGER NOT NULL DEFAULT 0;
ALTER TABLE sessions ADD COLUMN last_revised_at TEXT;

-- 3. Tabel riwayat Revisi Tagihan (`session_revisions`) & delta per anggota (`session_revision_member_deltas`)
CREATE TABLE session_revisions (
    id TEXT PRIMARY KEY,
    session_id TEXT NOT NULL REFERENCES sessions(id),
    revision_no INTEGER NOT NULL CHECK (revision_no >= 1),
    reason TEXT NOT NULL CHECK (length(trim(reason)) > 0),
    ledger_txn_id TEXT REFERENCES ledger_txns(id),
    prev_total_cost INTEGER NOT NULL CHECK (prev_total_cost >= 0),
    new_total_cost INTEGER NOT NULL CHECK (new_total_cost >= 0),
    kas_delta_change INTEGER NOT NULL DEFAULT 0,
    idempotency_key TEXT,
    created_by_user_id TEXT NOT NULL REFERENCES users(id),
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    UNIQUE (session_id, revision_no)
);
CREATE UNIQUE INDEX uq_session_revisions_session_idem
    ON session_revisions(session_id, idempotency_key)
    WHERE idempotency_key IS NOT NULL;
CREATE INDEX idx_session_revisions_session_no
    ON session_revisions(session_id, revision_no);

CREATE TABLE session_revision_member_deltas (
    id TEXT PRIMARY KEY,
    revision_id TEXT NOT NULL REFERENCES session_revisions(id) ON DELETE CASCADE,
    member_id TEXT NOT NULL REFERENCES group_members(id),
    prev_is_billed INTEGER NOT NULL CHECK (prev_is_billed IN (0, 1)),
    new_is_billed INTEGER NOT NULL CHECK (new_is_billed IN (0, 1)),
    prev_share INTEGER NOT NULL CHECK (prev_share >= 0),
    new_share INTEGER NOT NULL CHECK (new_share >= 0),
    prev_talangan INTEGER NOT NULL CHECK (prev_talangan >= 0),
    new_talangan INTEGER NOT NULL CHECK (new_talangan >= 0),
    prev_status TEXT CHECK (prev_status IS NULL OR prev_status IN ('unpaid', 'partial', 'paid', 'void')),
    new_status TEXT CHECK (new_status IS NULL OR new_status IN ('unpaid', 'partial', 'paid', 'void')),
    UNIQUE (revision_id, member_id)
);
CREATE INDEX idx_srmd_revision ON session_revision_member_deltas(revision_id);
CREATE INDEX idx_srmd_member ON session_revision_member_deltas(member_id);
