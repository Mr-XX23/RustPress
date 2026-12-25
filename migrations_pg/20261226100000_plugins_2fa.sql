CREATE TABLE plugins (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    version TEXT NOT NULL,
    wasm_path TEXT NOT NULL,
    enabled BIGINT NOT NULL,
    installed_at TEXT NOT NULL
);

CREATE TABLE login_challenges (
    id TEXT PRIMARY KEY NOT NULL,
    user_id BIGINT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    expires_at TEXT NOT NULL
);

ALTER TABLE users ADD COLUMN totp_secret TEXT;
ALTER TABLE users ADD COLUMN totp_enabled BIGINT NOT NULL DEFAULT 0;

UPDATE app_meta SET value = '22' WHERE key = 'schema_phase';