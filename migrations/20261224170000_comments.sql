CREATE TABLE comments (
    id INTEGER PRIMARY KEY NOT NULL,
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    author_name TEXT NOT NULL,
    author_email TEXT NOT NULL,
    body TEXT NOT NULL,
    status TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX comments_post_status ON comments (post_id, status);
CREATE INDEX comments_status_created ON comments (status, created_at);

UPDATE app_meta SET value = '6' WHERE key = 'schema_phase';
