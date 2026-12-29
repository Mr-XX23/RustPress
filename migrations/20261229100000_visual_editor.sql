CREATE TABLE visual_documents (
    post_id INTEGER PRIMARY KEY NOT NULL REFERENCES posts(id) ON DELETE CASCADE,
    document TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE visual_templates (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    kind TEXT NOT NULL,
    document TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE TABLE visual_assignments (
    location TEXT PRIMARY KEY NOT NULL,
    template_id INTEGER NOT NULL REFERENCES visual_templates(id) ON DELETE CASCADE
);

CREATE TABLE visual_form_entries (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    post_id INTEGER,
    payload TEXT NOT NULL,
    created_at TEXT NOT NULL
);

INSERT INTO plugins (id, name, version, wasm_path, enabled, installed_at)
VALUES ('visual-editor', 'Visual Editor', '1.0.0', '', 0, '2026-12-29T00:00:00Z');

UPDATE app_meta SET value = '41' WHERE key = 'schema_phase';
