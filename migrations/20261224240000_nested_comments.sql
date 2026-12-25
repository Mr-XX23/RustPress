ALTER TABLE comments ADD COLUMN parent_id INTEGER NULL REFERENCES comments(id);

CREATE INDEX comments_parent ON comments (parent_id);

UPDATE app_meta SET value = '14' WHERE key = 'schema_phase';
