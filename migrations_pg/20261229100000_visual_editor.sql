CREATE TABLE visual_documents (
    post_id BIGINT PRIMARY KEY NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    document TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE visual_templates (
    id BIGSERIAL PRIMARY KEY,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    document TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE visual_assignments (
    location TEXT PRIMARY KEY NOT NULL,
    template_id BIGINT NOT NULL REFERENCES visual_templates(id) ON DELETE CASCADE
);

CREATE TABLE visual_form_entries (
    id BIGSERIAL PRIMARY KEY,
    post_id BIGINT,
    payload TEXT NOT NULL,
    created_at TEXT NOT NULL
);

INSERT INTO plugins (id, name, version, wasm_path, enabled, installed_at)
VALUES ('visual-editor', 'Visual Editor', '1.0.0', '', 0, '2026-12-29T00:00:00Z');

UPDATE app_meta SET value = '41' WHERE key = 'schema_phase';
