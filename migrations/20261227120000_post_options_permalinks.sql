ALTER TABLE posts ADD COLUMN sticky INTEGER NOT NULL DEFAULT 0;
ALTER TABLE posts ADD COLUMN comments_open INTEGER NOT NULL DEFAULT 1;
ALTER TABLE posts ADD COLUMN password_hash TEXT;

INSERT INTO settings (key, value) VALUES ('permalink_style', 'slug');

UPDATE app_meta SET value = '40' WHERE key = 'schema_phase';
