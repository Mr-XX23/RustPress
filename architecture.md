# Architecture

## Shape

One process. One binary. The public site, admin, API, scheduler, and later plugin host run in that process.

```
Browser / API client
  -> reverse proxy (production)
    -> Axum router
      -> auth / CSRF / session / API token middleware
        -> handlers
          -> domain services
            -> SQLite or Postgres via SQLx
            -> disk for uploads
            -> SMTP (R2+)
            -> WASM host (R4)
          -> templates or JSON
        <- HTML / JSON / redirect
```

Admin stays server-rendered. Default CSS and a little progressive JS ship in the binary. A JS editor may appear in R4. The server remains the source of truth. No SPA framework.

## Why this shape

WordPress’s useful architecture is **request lifecycle + content model + hooks**.

RustPress keeps:

- public vs admin vs API
- a content store
- a theme/render step
- capability checks
- a job runner (R2)
- hooks (R3)
- a plugin boundary (R4)

RustPress uses Rust modules and later WASM, not PHP includes.

## Evolution of the process

| Release | Added inside the same binary |
|---|---|
| R1 | HTTP, SQLite, templates, uploads, sessions |
| R2 | Scheduler task, SMTP, RSS, theme loader, REST read |
| R3 | REST write, hooks, WXR, optional Postgres, i18n |
| R4 | WASM plugin host, richer editor assets |
| R5 | Health endpoint, update check, packaged static/theme files |

Still one deployable binary unless compile times force a workspace split. A workspace split does not change the runtime shape.

## Repo layout

```
rust-press/
  Cargo.toml
  src/
    main.rs
    config.rs
    db.rs
    error.rs
    auth.rs
    content.rs
    media.rs
    comments.rs
    users.rs
    settings.rs
    render.rs
    mail.rs          R2
    jobs.rs          R2
    api.rs           R2
    hooks.rs         R3
    import.rs        R3
    plugins.rs       R4
    routes/
      public.rs
      admin.rs
      setup.rs
      api.rs
  migrations/
  templates/
    public/
    admin/
  static/
  themes/
    default/
  plugins/           R4, wasm files
  data/              db + uploads (gitignored)
```

Create a module when its phase starts. Do not add empty R4 files in R1.

Phase 1 keeps routes in `src/lib.rs`. Split `src/routes/` when public, admin, and setup all exist.

## Request lifecycle

1. Load config
2. Open DB pool
3. Run migrations
4. Start scheduler (R2+)
5. If `users` is empty, only `/setup` and static assets work
6. Match route
7. Admin: require session. API write: require token or session
8. Writes: CSRF for cookie auth; capability check always
9. Handler calls domain functions
10. Render template, return JSON, or redirect
11. On error: log, return a safe status page or JSON error

Handlers stay thin. SQL and rules live in domain modules.

## Content model

One `posts` table holds posts, pages, and later custom types:

- `post_type`: `post` | `page` | registered custom types
- `status`: `draft` | `pending` | `published` | `private` | `scheduled` | `trash`

Terms live in `terms` + `post_terms`. Revisions, meta, menus: [data.md](data.md).

## Rendering

Public template hierarchy:

1. custom type single (R3)
2. `single` for a post
3. `page` for a page
4. `archive` for category/tag/search/date
5. `index` for home
6. `not_found`

Templates receive already-loaded data. Templates do not query the database.

Markdown → HTML → sanitize → insert into template.

R1 UI is the compiled Askama templates plus `/static/app.css` and `/static/app.js`. Those files are embedded in the binary.

Theme lookup (R2): `themes/{active}/` then `themes/default/`. R2 themes restyle the same screens; they do not replace the admin shell.

## Auth

- Server-side sessions in the DB
- Cookie: `HttpOnly`, `SameSite=Lax`, `Secure` when HTTPS
- Password verify with Argon2id
- Capability check in the handler
- Application passwords (R3) for API clients, stored hashed

## Media

- Files under `data/uploads/YYYY/MM/`
- DB row holds path, mime, size, alt, owner
- Public URL `/uploads/...`
- R1 allowlist: images
- R2 allowlist expands after the same validation path exists
- Variants written beside the original in R2

## Jobs (R2)

A Tokio task ticks every minute:

- publish due `scheduled` posts
- expire sessions
- later: send queued mail

Jobs are rows in `jobs`, claimed with a status update so two ticks do not double-run.

## REST (R2/R3)

JSON under `/api/v1`. Read is public for published content. Write needs auth. Same domain functions as HTML handlers. `/wp-json/wp/v2` reads published posts, pages, media, categories, and tags. Post create uses an application password. `/api/v1` stays. `/sitemap.xml` and `/oembed` are public reads of published URLs.

## Hooks (R3)

Named events: `on_publish`, `on_comment`, `on_login`, `on_upload`.

Core registers Rust callbacks. R4 plugins register through the WASM host. A hook must not be able to skip capability checks. An enabled plugin may export `editor_html` to replace the Markdown editor. The saved body stays Markdown.

## Plugins (R4)

WASM modules with a narrow host API: read published content, register a hook, add an admin notice. No raw filesystem, no raw SQL, no process spawn.

## Config

| Var | Default | When |
|---|---|---|
| `RUSTPRESS_BIND` | `127.0.0.1:8080` | R1 |
| `RUSTPRESS_DATA` | `./data` | R1 |
| `RUSTPRESS_DATABASE` | `./data/rustpress.db` | R1; Postgres URL in R3 |
| `RUSTPRESS_SESSION_SECRET` | unused in R1; reserved for signed cookies | R1 |
| `RUSTPRESS_PUBLIC_URL` | `http://127.0.0.1:8080` | R1 cookies; R2 feeds/mail |
| `RUSTPRESS_SMTP_*` | unset | R2 |

Env is enough. A config file may be added in R5 if operators need it; env still wins.

## Concurrency

Tokio handles connections. SQLite is one writer and is the R1 default. Postgres is the R3 path for heavier write load. The domain API stays the same.

## Deploy shape

Production:

```
Internet -> HTTPS reverse proxy -> RustPress on localhost -> data dir
```

Details: [deploy.md](deploy.md).

## Failure rules

- DB error → 500, no SQL in the response
- Missing post → 404
- Unauthenticated admin → redirect to login
- Unauthenticated API write → 401
- Forbidden → 403
- Setup already done → `/setup` redirects home
- Plugin trap (R4) → log, skip plugin, keep serving

## Architecture limits

- One site per process (no multisite)
- No PHP runtime
- No separate admin SPA as source of truth
- No microservices for this product
