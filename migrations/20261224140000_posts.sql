CREATE TABLE posts (
    id INTEGER PRIMARY KEY NOT NULL,
    author_id INTEGER NOT NULL REFERENCES users(id),
    post_type TEXT NOT NULL,
    status TEXT NOT NULL,
    title TEXT NOT NULL,
    slug TEXT NOT NULL,
    body_markdown TEXT NOT NULL,
    excerpt TEXT NOT NULL,
    published_at TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX posts_type_status_published ON posts (post_type, status, published_at);
CREATE UNIQUE INDEX posts_slug_type_live ON posts (post_type, slug) WHERE status != 'trash';

UPDATE app_meta SET value = '3' WHERE key = 'schema_phase';
