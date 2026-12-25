CREATE TABLE menus (
    id INTEGER PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    slug TEXT NOT NULL UNIQUE
);

CREATE TABLE menu_items (
    id INTEGER PRIMARY KEY NOT NULL,
    menu_id INTEGER NOT NULL REFERENCES menus(id),
    parent_id INTEGER NULL,
    label TEXT NOT NULL,
    url TEXT NULL,
    post_id INTEGER NULL REFERENCES posts(id),
    position INTEGER NOT NULL
);

INSERT INTO menus (name, slug) VALUES ('Primary', 'primary');

INSERT INTO menu_items (menu_id, parent_id, label, url, post_id, position)
SELECT id, NULL, 'Home', '/', NULL, 0 FROM menus WHERE slug = 'primary';

UPDATE app_meta SET value = '12' WHERE key = 'schema_phase';
