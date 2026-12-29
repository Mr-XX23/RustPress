ALTER TABLE posts ADD COLUMN status_before_trash TEXT;

UPDATE app_meta SET value = '42' WHERE key = 'schema_phase';
