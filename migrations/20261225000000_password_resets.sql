CREATE TABLE password_resets (
    id INTEGER PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    token_hash TEXT NOT NULL,
    expires_at TEXT NOT NULL,
    used_at TEXT NULL
);

CREATE INDEX password_resets_token ON password_resets (token_hash);

UPDATE app_meta SET value = '15' WHERE key = 'schema_phase';
