CREATE TABLE media (
    id INTEGER PRIMARY KEY NOT NULL,
    owner_id INTEGER NOT NULL REFERENCES users(id),
    filename TEXT NOT NULL,
    original_name TEXT NOT NULL,
    mime TEXT NOT NULL,
    bytes INTEGER NOT NULL,
    rel_path TEXT NOT NULL UNIQUE,
    alt TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX media_created ON media (created_at);

UPDATE app_meta SET value = '5' WHERE key = 'schema_phase';
