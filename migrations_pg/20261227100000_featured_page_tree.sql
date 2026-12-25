ALTER TABLE posts ADD COLUMN featured_media_id BIGINT REFERENCES media(id);
ALTER TABLE posts ADD COLUMN parent_id BIGINT REFERENCES posts(id);
ALTER TABLE posts ADD COLUMN menu_order BIGINT NOT NULL DEFAULT 0;

UPDATE app_meta SET value = '39' WHERE key = 'schema_phase';
