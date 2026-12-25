ALTER TABLE posts ADD COLUMN featured_media_id INTEGER REFERENCES media(id);
ALTER TABLE posts ADD COLUMN parent_id INTEGER REFERENCES posts(id);
ALTER TABLE posts ADD COLUMN menu_order INTEGER NOT NULL DEFAULT 0;

UPDATE app_meta SET value = '39' WHERE key = 'schema_phase';
