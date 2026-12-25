CREATE TABLE revisions (
    id INTEGER PRIMARY KEY NOT NULL,
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    author_id INTEGER NOT NULL REFERENCES users(id),
    title TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX revisions_post_created ON revisions (post_id, created_at);

UPDATE app_meta SET value = '9' WHERE key = 'schema_phase';
