-- Petepete - Pengaturan Kuota Paket Dinamis (Admin Settings)
-- Non-destruktif: membuat tabel `app_settings` + nilai awal kuota Paket Gratis & Host Pro.

CREATE TABLE IF NOT EXISTS app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%SZ', 'now')),
    updated_by_user_id TEXT REFERENCES users(id)
);

INSERT OR IGNORE INTO app_settings (key, value) VALUES
    ('free_max_active_groups', '1'),
    ('free_max_active_schedules', '1'),
    ('free_max_participants_per_session', '20'),
    ('pro_max_participants_per_session', '60');
