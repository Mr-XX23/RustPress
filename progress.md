# Progress

Live status of RustPress. Update this file whenever work finishes.

Master boxes: [checklist.md](checklist.md).

## Now

| Field | Value |
|---|---|
| Date | 2026-12-25 |
| Release | R5 — Production |
| Current phase | Phase 33 — service install still unverified |
| Code | R5 packaging, health, backup/restore, rate limits, HTTPS proxy check |
| Next action | Install the Windows or systemd service as admin and confirm it starts |
| Blocker | None |

## Shipped

### Planning

Full-product docs: spec, architecture, data, technology, security, plan, deploy, agent, checklist, progress.

### Phase 1 — Skeleton

- Cargo binary `rustpress`
- Config from `RUSTPRESS_BIND`, `RUSTPRESS_DATA`, `RUSTPRESS_DATABASE`
- SQLite file at `data/rustpress.db`, migrations applied
- `/` returns the placeholder page
- `cargo test` covers migrate + homepage

### Phase 2 — Setup and auth

- `/setup` creates the first admin
- Argon2id password hashes
- Login / logout with HttpOnly session cookie
- `/admin` requires a session
- `/setup` closes after the first user

### Phase 3 — Posts and pages

- Admin create, edit, publish, and trash for posts and pages
- Markdown body rendered and sanitized on single views
- `/` lists published posts
- `/{slug}` shows a published post or page
- Drafts and trash stay off the public site
- Unknown slug returns 404

### UI — Public and admin

- Modern default design for public pages, setup, login, and admin
- Sidebar dashboard with post, page, published, and draft counts
- Askama templates plus compiled-in CSS and password-toggle JS
- Server-rendered HTML remains the UI stack; no frontend framework

### Phase 4 — Taxonomy and search

- Categories and tags assigned on the post editor
- `/category/{slug}` and `/tag/{slug}` list published posts
- `/search?q=` finds published posts by title or body
- Drafts stay out of archives and search

### Phase 5 — Media

- JPEG, PNG, GIF, and WebP uploads with magic-byte checks and an 8 MiB cap
- `.exe` and fake image uploads are rejected
- Media library lists uploads with alt text
- Images can be inserted into a post and shown on the public site
- Files are stored under `data/uploads/YYYY/MM/` and served at `/uploads/...`

### Phase 6 — Comments and users

- Visitors can comment on a published post or page
- New comments stay pending and hidden until approved
- Admin and editor can approve, spam, or trash comments
- Admin can create, edit, and delete author and editor users
- Authors can edit only their own posts

### Phase 7 — Settings

- Admin can save the site title and tagline
- Public home, header, and page titles show the saved site title
- Blank titles are rejected
- Authors and editors cannot open settings

### Phase 8 — R1 harden

- Cookie-authenticated admin writes require the session CSRF token
- Responses send `X-Content-Type-Options`, `Referrer-Policy`, and `Content-Security-Policy`
- Unknown paths use the HTML 404 page; failed requests use the HTML 500 page
- Clippy is clean with `-D warnings`
- The R1 success list in `spec.md` passed by hand

### Phase 9 — Revisions

- Updating a post or page saves the previous title and body
- The editor lists revisions with a restore action
- Restore puts that title and body back and keeps a copy of the current version
- Authors can restore only items they can edit

### Phase 10 — Scheduler

- Posts and pages can be saved as scheduled with a UTC time
- Scheduled items stay off the public site
- A minute tick publishes due scheduled posts
- Jobs are queued and claimed so a tick does not double-run
- Expired sessions are removed on the same tick

### Phase 11 — RSS and FTS

- `/feed` returns RSS for published posts
- Category and tag archives have their own feeds
- `/search?q=` uses SQLite FTS5 on title and body
- Drafts stay out of feeds and search

### Phase 12 — Menus

- Admin and editor can add, reorder, and remove primary menu links
- Links can be a URL or a published post or page
- The public header renders the saved menu
- Authors cannot open the menu editor

### Phase 13 — Media expand

- Image uploads get a 300px JPEG thumbnail
- PDF, MP3, WAV, and MP4 uploads use the same magic-byte checks
- Each type has its own size cap
- Fake extra-type files and executables are still rejected

### Phase 14 — Nested comments and login delay

- Visitors can reply to an approved comment
- Replies stay pending until approved
- Approved replies render under the parent comment
- A failed login waits one second before the error returns

### Phase 15 — Mail and password reset

- Admin can save SMTP host, port, username, password, and from address
- `RUSTPRESS_SMTP_*` overrides those settings when the host env var is set
- Login links to a reset request that always shows the same message
- Reset tokens are hashed, expire in one hour, and work once
- The emailed link opens a form that sets a new password

### Phase 16 — Themes

- Themes load from `themes/{slug}/style.css`
- Admin can switch the active theme
- A missing active theme falls back to `themes/default`

### Phase 17 — REST read

- `GET /api/v1/posts` and `GET /api/v1/pages` return published items
- Drafts stay out of the API
- Each item includes Markdown and sanitized HTML

### Phase 18 — R2 harden

- The R2 success list in `spec.md` passed by hand
- Clippy is clean with `-D warnings`

### Phase 19 — Extra roles

- Admin can create contributor and subscriber accounts
- A contributor can save a draft or submit pending review, and cannot publish
- A subscriber cannot open the post editor

### Phase 20 — Custom types, taxonomies, fields

- Admin can register a custom type, field, and taxonomy
- Custom items save field values and taxonomy terms
- A published public custom item renders on `/{slug}`

### R3 — Platform (phases 21–26)

- REST write and application passwords
- Internal hooks (`on_publish`, `on_comment`, `on_login`, `on_upload`)
- WXR import and export
- Optional Postgres via `RUSTPRESS_DATABASE=postgres://...`
- Locale, footer widget, child themes
- Integration tests through phase 25; schema phase **22**

### R4 — Extensions (phases 27–31)

- WASM plugin host (fuel-limited wasmtime) with admin install/enable
- Sample `on_publish` plugin at `plugins/sample-on-publish.wat`
- Markdown toolbar on post editor (storage still Markdown)
- Optional admin TOTP 2FA at `/admin/security`
- `tests/phase27.rs` covers plugins and TOTP login

### R5 — Production (phases 32–37)

- Windows artifact `dist/windows/rustpress.exe` and Linux artifact `dist/linux/rustpress`
- Proxy/HTTPS notes and Caddy/nginx samples; local Caddy TLS proxy served `/health` and a published post
- Backup/restore scripts; dry run kept a published post
- Restarting the binary on existing data kept content and left `/setup` closed
- `GET /health`, stdout logs, login/comment rate limits
- Admin update check at `/admin/update` when `RUSTPRESS_UPDATE_URL` is set

## Not started

- Phase 33 service install on a real Windows or Linux host (scripts are in `deploy/`)

## How to update this file

When a phase or task finishes:

1. Tick the matching boxes in `checklist.md`
2. Set **Now** to the next phase
3. Add a line under **Work log**
4. Move finished releases from **Not started** to **Shipped**

## Work log

| Date | What finished |
|---|---|
| 2026-12-24 | First planning docs, R1-focused |
| 2026-12-24 | Docs expanded to full product, plus `progress.md`, `checklist.md`, `deploy.md` |
| 2026-12-24 | Phase 1 skeleton: config, SQLite, migrations, `/` page |
| 2026-12-24 | GitHub repo, description, CI, Dependabot |
| 2026-12-24 | Phase 2: setup, login, logout, protected `/admin` |
| 2026-12-24 | Phase 3: posts, pages, public home, permalinks, 404 |
| 2026-12-24 | Default modern UI for public site, setup, login, and admin |
| 2026-12-24 | Phase 4: categories, tags, archives, and search |
| 2026-12-24 | Phase 5: media upload, library, and images in posts |
| 2026-12-24 | Phase 6: comments, moderation, users, and role checks |
| 2026-12-24 | Phase 7: site title and tagline |
| 2026-12-24 | Phase 8: CSRF review, security headers, 404/500 pages, R1 success list |
| 2026-12-24 | Phase 9: revisions save, list, and restore |
| 2026-12-24 | Phase 10: scheduler publishes due posts |
| 2026-12-24 | Phase 11: RSS feeds and FTS5 search |
| 2026-12-24 | Phase 12: admin menu editor and public nav |
| 2026-12-24 | Phase 13: image thumbnails and extra media types |
| 2026-12-24 | Phase 14: nested comments and login failure delay |
| 2026-12-25 | Phase 15: SMTP settings and password reset email |
| 2026-12-25 | Phase 16: theme loader, admin switch, and default fallback |
| 2026-12-25 | Phase 17: REST read for published posts and pages |
| 2026-12-25 | Phase 18: R2 success list |
| 2026-12-25 | Phase 19: contributor, subscriber, and pending status |
| 2026-12-25 | Phase 20: custom types, taxonomies, and fields |
| 2026-12-25 | R3 phases 21–26: REST write, hooks, WXR, Postgres, i18n/widgets/child themes |
| 2026-12-25 | R4 phases 27–31: WASM plugins, sample on_publish, editor toolbar, TOTP 2FA |
| 2026-12-25 | R5 phases 32–37: release artifacts, HTTPS proxy check, backup/restore, health, rate limits |
| 2026-12-25 | Version 1.0.0: changelog, GitHub release feed, public tag `v1.0.0` |
