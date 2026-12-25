CREATE TABLE settings (
    key TEXT PRIMARY KEY NOT NULL,
    value TEXT NOT NULL
);

INSERT INTO settings (key, value) VALUES
    ('site_title', 'RustPress'),
    ('site_tagline', 'A publishing site with a focused admin and a readable public front.');

UPDATE app_meta SET value = '7' WHERE key = 'schema_phase';
