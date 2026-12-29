# Data model

Default engine: SQLite. R3 may use Postgres with the same tables and invariants.

Foreign keys on. UTC timestamps as ISO-8601 text on SQLite; `timestamptz` is allowed on Postgres if the app still treats times as UTC.

Table names are RustPress names. The R3 importer maps WordPress tables onto these.

Each table is tagged with the release that introduces it. Do not create later tables before that phase.

## Phase 1 tables

### `app_meta`

| Column | Type | Notes |
|---|---|---|
| key | TEXT PK | |
| value | TEXT | |

Phase 1 writes `schema_phase = 1`. Phase 2 sets it to `2`. Phase 3 sets it to `3`. Phase 4 sets it to `4`. Phase 5 sets it to `5`. Phase 6 sets it to `6`. Phase 7 sets it to `7`. Phase 9 sets it to `9`. Phase 10 sets it to `10`. Phase 11 sets it to `11`. Phase 12 sets it to `12`. Phase 13 sets it to `13`. Phase 14 sets it to `14`. Phase 15 sets it to `15`. Phase 19 sets it to `19`. Phase 20 sets it to `20`. Phase 39 sets it to `39`. Phase 40 sets it to `40`. Phase 47 sets it to `41`. Trash restore sets it to `42`. Later phases may update this or drop the table once real content tables exist.

SQLx also creates its own `_sqlx_migrations` table.

## R1 tables

### `users`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| login | TEXT UNIQUE | |
| email | TEXT UNIQUE | |
| password_hash | TEXT | Argon2id |
| display_name | TEXT | |
| role | TEXT | R1: `admin` `editor` `author` |
| created_at | TEXT | |

### `sessions`

| Column | Type | Notes |
|---|---|---|
| id | TEXT PK | random |
| user_id | INTEGER FK users | |
| csrf_token | TEXT | |
| expires_at | TEXT | |

### `posts`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| author_id | INTEGER FK users | |
| post_type | TEXT | R1: `post` `page` |
| status | TEXT | R1: `draft` `published` `private` `trash` |
| title | TEXT | |
| slug | TEXT | unique per `post_type` among non-trash |
| body_markdown | TEXT | |
| excerpt | TEXT | |
| published_at | TEXT NULL | |
| created_at | TEXT | |
| updated_at | TEXT | |
| status_before_trash | TEXT NULL | Status to restore after trash. Empty rows restore as draft. |

Indexes: `(post_type, status, published_at)`, `(slug, post_type)`.

### `terms`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| taxonomy | TEXT | R1: `category` `tag` |
| name | TEXT | |
| slug | TEXT | unique per taxonomy |

### `post_terms`

| Column | Type |
|---|---|
| post_id | INTEGER FK posts |
| term_id | INTEGER FK terms |

Primary key `(post_id, term_id)`.

### `media`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| owner_id | INTEGER FK users | |
| filename | TEXT | stored name |
| original_name | TEXT | |
| mime | TEXT | |
| bytes | INTEGER | |
| rel_path | TEXT | under uploads |
| alt | TEXT | |
| created_at | TEXT | |

### `comments`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| post_id | INTEGER FK posts | |
| author_name | TEXT | |
| author_email | TEXT | |
| body | TEXT | plain text |
| status | TEXT | `pending` `approved` `spam` `trash` |
| created_at | TEXT | |

### `settings`

| Column | Type |
|---|---|
| key | TEXT PK |
| value | TEXT |

## R2 tables and columns

### `posts` changes

- status adds `scheduled`
- `scheduled_at` TEXT NULL

### `posts_fts`

SQLite FTS5 index of `posts.title` and `posts.body_markdown`. Triggers keep it in sync. Search joins it and returns published posts only.

### `comments` changes

- `parent_id` INTEGER NULL FK comments
- `user_id` stays unused until logged-in comments exist

### `media` changes

- `width` INTEGER NULL
- `height` INTEGER NULL
- variant files live on disk; optional `media_variants` table if query needs them

### `revisions`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| post_id | INTEGER FK posts | |
| author_id | INTEGER FK users | |
| title | TEXT | |
| body_markdown | TEXT | |
| created_at | TEXT | |

### `menus`

| Column | Type |
|---|---|
| id | INTEGER PK |
| name | TEXT |
| slug | TEXT UNIQUE |

### `menu_items`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| menu_id | INTEGER FK menus | |
| parent_id | INTEGER NULL | |
| label | TEXT | |
| url | TEXT NULL | |
| post_id | INTEGER NULL FK posts | |
| position | INTEGER | |

### `jobs`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| kind | TEXT | `publish_scheduled` `expire_sessions` `send_mail` |
| payload | TEXT | JSON |
| run_at | TEXT | |
| status | TEXT | `queued` `running` `done` `failed` |
| attempts | INTEGER | |

### `password_resets`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| user_id | INTEGER FK users | |
| token_hash | TEXT | |
| expires_at | TEXT | |
| used_at | TEXT NULL | |

## R3 tables and columns

### `users` changes

- role adds `contributor` `subscriber`

### `posts` changes

- `post_type` may be a registered custom type
- status adds `pending` for contributor submissions

### `post_types`

| Column | Type |
|---|---|
| slug | TEXT PK |
| label | TEXT |
| public | INTEGER |

### `post_type_fields`

| Column | Type |
|---|---|
| type_slug | TEXT FK post_types |
| key | TEXT |
| label | TEXT |

Primary key `(type_slug, key)`.

### `post_meta`

| Column | Type |
|---|---|
| post_id | INTEGER FK posts |
| key | TEXT |
| value | TEXT |

Primary key `(post_id, key)`.

### `taxonomies`

| Column | Type |
|---|---|
| slug | TEXT PK |
| label | TEXT |

### `application_passwords`

| Column | Type | Notes |
|---|---|---|
| id | INTEGER PK | |
| user_id | INTEGER FK users | |
| name | TEXT | |
| password_hash | TEXT | |
| created_at | TEXT | |
| last_used_at | TEXT NULL | |

### `audit_log` (optional R3)

| Column | Type |
|---|---|
| id | INTEGER PK |
| user_id | INTEGER NULL |
| action | TEXT |
| detail | TEXT |
| created_at | TEXT |

## R4 tables

### `plugins`

| Column | Type | Notes |
|---|---|---|
| id | TEXT PK | |
| name | TEXT | |
| version | TEXT | |
| wasm_path | TEXT | |
| enabled | INTEGER | |
| installed_at | TEXT | |

## V2 tables and columns

### `posts` changes

- `featured_media_id` INTEGER NULL FK media
- `parent_id` INTEGER NULL FK posts
- `menu_order` INTEGER NOT NULL DEFAULT 0
- `sticky` INTEGER NOT NULL DEFAULT 0 (posts only)
- `comments_open` INTEGER NOT NULL DEFAULT 1
- `password_hash` TEXT NULL (Argon2id)

### `settings` changes

- `permalink_style` is `slug`, `post`, or `date`. Default `slug` keeps `/{slug}`.

## Invariants

- A published post has `published_at`
- A scheduled post has `scheduled_at` and is not public
- Slugs are lowercase `[a-z0-9-]+`
- Trash keeps the row; hard delete is admin-only and explicit
- Comment email is stored and never rendered on the public site
- Session rows past `expires_at` are invalid
- Setup is allowed only when `users` has zero rows
- Reset tokens are stored hashed and single-use
- Application passwords are stored hashed
- Plugin rows point only at files under `plugins/`

## Migrations

SQL files in `migrations/`, applied at startup with SQLx.

Do not edit an applied migration. Add a new one.

SQLite and Postgres each get the SQL they need when R3 adds Postgres. Until then, SQLite only.

## Backup

Copy the database and `data/uploads/`.

- SQLite: `data/rustpress.db`
- Postgres: `pg_dump` plus uploads

See [deploy.md](deploy.md).
