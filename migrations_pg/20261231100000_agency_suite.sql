CREATE TABLE visual_pledges (
    id BIGSERIAL PRIMARY KEY,
    post_id BIGINT NOT NULL DEFAULT 0,
    donor_name TEXT NOT NULL,
    donor_email TEXT NOT NULL,
    amount_cents BIGINT NOT NULL,
    currency TEXT NOT NULL DEFAULT 'USD',
    status TEXT NOT NULL DEFAULT 'completed',
    note TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL
);

CREATE TABLE post_seo (
    post_id BIGINT PRIMARY KEY NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    seo_title TEXT NOT NULL DEFAULT '',
    seo_description TEXT NOT NULL DEFAULT '',
    seo_og_image TEXT NOT NULL DEFAULT '',
    seo_noindex BIGINT NOT NULL DEFAULT 0
);

CREATE TABLE redirects (
    id BIGSERIAL PRIMARY KEY,
    source_path TEXT NOT NULL UNIQUE,
    target_url TEXT NOT NULL,
    status_code BIGINT NOT NULL DEFAULT 301,
    hits BIGINT NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

UPDATE app_meta SET value = '42' WHERE key = 'schema_phase';
