CREATE TABLE application_passwords (
    id INTEGER PRIMARY KEY NOT NULL,
    user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    password_hash TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_used_at TEXT NULL
);

UPDATE app_meta SET value = '21' WHERE key = 'schema_phase';
