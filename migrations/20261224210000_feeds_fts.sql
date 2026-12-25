CREATE VIRTUAL TABLE posts_fts USING fts5(title, body_markdown);

INSERT INTO posts_fts(rowid, title, body_markdown)
SELECT id, title, body_markdown FROM posts;

CREATE TRIGGER posts_fts_ai AFTER INSERT ON posts BEGIN
    INSERT INTO posts_fts(rowid, title, body_markdown)
    VALUES (new.id, new.title, new.body_markdown);
END;

CREATE TRIGGER posts_fts_ad AFTER DELETE ON posts BEGIN
    DELETE FROM posts_fts WHERE rowid = old.id;
END;

CREATE TRIGGER posts_fts_au AFTER UPDATE OF title, body_markdown ON posts BEGIN
    DELETE FROM posts_fts WHERE rowid = old.id;
    INSERT INTO posts_fts(rowid, title, body_markdown)
    VALUES (new.id, new.title, new.body_markdown);
END;

UPDATE app_meta SET value = '11' WHERE key = 'schema_phase';
