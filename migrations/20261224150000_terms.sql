CREATE TABLE terms (
    id INTEGER PRIMARY KEY NOT NULL,
    taxonomy TEXT NOT NULL,
    name TEXT NOT NULL,
    slug TEXT NOT NULL
);

CREATE UNIQUE INDEX terms_taxonomy_slug ON terms (taxonomy, slug);

CREATE TABLE post_terms (
    post_id INTEGER NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    term_id INTEGER NOT NULL REFERENCES terms(id) ON DELETE CASCADE,
    PRIMARY KEY (post_id, term_id)
);

CREATE INDEX post_terms_term ON post_terms (term_id);

UPDATE app_meta SET value = '4' WHERE key = 'schema_phase';
