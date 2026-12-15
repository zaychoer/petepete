-- Petepete MVP — Migrasi 0002: Tabel Ringan Metrik Tautan Publik Tanpa PII (PP-REL-02)
-- Hanya menyimpan group_id, link_kind ('share' | 'rsvp' | 'bill'), dan timestamp ISO-8601 UTC.
-- NOL PII: tidak menyimpan IP, User-Agent, email, nomor HP, atau token.

CREATE TABLE IF NOT EXISTS public_link_views (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL REFERENCES groups(id),
    link_kind TEXT NOT NULL CHECK (link_kind IN ('share', 'rsvp', 'bill')),
    viewed_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now'))
);
CREATE INDEX IF NOT EXISTS idx_public_link_views_group_kind
    ON public_link_views(group_id, link_kind, viewed_at);
