ALTER TABLE posts ADD COLUMN scheduled_at TEXT;

CREATE TABLE jobs (
    id INTEGER PRIMARY KEY NOT NULL,
    kind TEXT NOT NULL,
    payload TEXT NOT NULL,
    run_at TEXT NOT NULL,
    status TEXT NOT NULL,
    attempts INTEGER NOT NULL
);

CREATE INDEX jobs_status_run ON jobs (status, run_at);

UPDATE app_meta SET value = '10' WHERE key = 'schema_phase';
