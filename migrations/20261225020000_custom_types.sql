CREATE TABLE post_types (
    slug TEXT PRIMARY KEY NOT NULL,
    label TEXT NOT NULL,
    public INTEGER NOT NULL
);

CREATE TABLE post_type_fields (
    type_slug TEXT NOT NULL REFERENCES post_types(slug) ON DELETE CASCADE,
    key TEXT NOT NULL,
    label TEXT NOT NULL,
    PRIMARY KEY (type_slug, key)
);

CREATE TABLE post_meta (
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    key TEXT NOT NULL,
    value TEXT NOT NULL,
    PRIMARY KEY (post_id, key)
);

CREATE TABLE taxonomies (
    slug TEXT PRIMARY KEY NOT NULL,
    label TEXT NOT NULL
);

INSERT INTO taxonomies (slug, label) VALUES ('category', 'Categories'), ('tag', 'Tags');

UPDATE app_meta SET value = '20' WHERE key = 'schema_phase';
