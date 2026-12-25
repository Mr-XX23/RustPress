# Plan

Build the whole product in phases. Each phase ends with a running binary (or a verified release step) and a visible check.

Do not start a later phase to “prepare” for it.

Live status lives in [progress.md](progress.md). Tick boxes in [checklist.md](checklist.md).

## Phase 0 — Planning

Done when:

- Full-product docs exist: spec, architecture, data, technology, security, plan, deploy, agent, checklist, progress
- User accepts locked defaults in `spec.md` (Markdown, `/{slug}`, SQLite, no PHP runtime)

## Release R1 — Usable CMS

### Phase 1 — Skeleton

Cargo project, config, tracing, SQLite, migrations, `/` placeholder, `cargo test`.

Done when: `cargo run` serves `http://127.0.0.1:8080`.

### Phase 2 — Setup and auth

`/setup`, login, logout, session cookie, `/admin` requires login.

Done when: a fresh data dir can create admin, login, logout, and setup cannot reopen.

### Phase 3 — Posts and pages

Admin CRUD, draft/publish/trash, public home/single/page/404, slug permalinks.

Done when: a published post is visible on `/` and `/{slug}`; a draft is not.

After Phase 3, the default UI is the modern public site and sidebar admin. Later phases reuse that shell.

### Phase 4 — Taxonomy and search

Categories, tags, archives, `/search?q=`.

Done when: a categorized post appears on its archive and in search.

### Phase 5 — Media

Image upload with allowlist and magic bytes, library, insert into a post.

Done when: an uploaded image shows on a public post, and a `.exe` upload is rejected.

### Phase 6 — Comments and users

Public comments pending by default, moderation, user CRUD, role checks.

Done when: a visitor comment stays hidden until approved; an author cannot edit another author’s post.

### Phase 7 — Settings

Site title and tagline. The public and admin UI already ships with the default templates.

Done when: changing the site title shows on the public home page.

### Phase 8 — R1 harden

CSRF, security headers, 404/500 pages, clippy clean, README run notes.

Done when: the R1 success list in `spec.md` passes by hand.

## Release R2 — Publishing complete

### Phase 9 — Revisions

Save revision on update, list, restore.

### Phase 10 — Scheduler

`jobs` table, minute tick, scheduled posts go public.

### Phase 11 — RSS and FTS

`/feed`, term feeds, SQLite FTS5 search.

### Phase 12 — Menus

Admin menu editor, public nav render.

### Phase 13 — Media expand

Image variants, extra MIME types with the same validation path.

### Phase 14 — Nested comments and login delay

Replies, login failure delay.

### Phase 15 — Mail and password reset

SMTP config, reset request, reset form.

### Phase 16 — Themes

`themes/` loader, admin switch, default fallback.

### Phase 17 — REST read

`GET /api/v1/posts` and pages, published only.

### Phase 18 — R2 harden

R2 success list in `spec.md` passes by hand.

## Release R3 — Platform

### Phase 19 — Extra roles

Contributor, subscriber, pending status.

### Phase 20 — Custom types, taxonomies, fields

Register types, meta box or fields UI, public render.

### Phase 21 — REST write and application passwords

Authenticated create/update, hashed app passwords.

### Phase 22 — Hooks

Internal events, core callbacks.

### Phase 23 — WXR import and export

Admin import/export, password-safe user mapping.

### Phase 24 — Postgres

Optional `RUSTPRESS_DATABASE` URL, migrations, tests.

### Phase 25 — i18n and widgets/child themes

UI strings, template parts, child theme fallback.

### Phase 26 — R3 harden

R3 success list in `spec.md` passes by hand.

## Release R4 — Extensions

### Phase 27 — WASM host

Install, enable, disable, sandbox limits.

### Phase 28 — Plugin hook

Sample plugin on `on_publish`.

### Phase 29 — Richer editor

Structured or enhanced editor, sanitizer still on, Markdown still readable.

### Phase 30 — 2FA

Admin-optional TOTP.

### Phase 31 — R4 harden

R4 success list in `spec.md` passes by hand.

## Release R5 — Production

### Phase 32 — Package

Release builds for Windows and Linux, artifact layout documented.

### Phase 33 — Deploy

Proxy + HTTPS + service install verified on one OS; notes for the other.

### Phase 34 — Backup and restore

Documented copy/restore; dry run on sample data.

### Phase 35 — Upgrade

Newer binary starts on old data dir; migrations apply.

### Phase 36 — Operate

Health check, log location, rate limits, production checklist in `deploy.md`.

### Phase 37 — R5 / product finalize

R5 success list in `spec.md` passes. `progress.md` marks the product shipped for this spec.

## Release V2 — WordPress parity

Version 2 keeps the Markdown editor as the default. It adds the WordPress core jobs that 1.0 still lacks. It does not add PHP, Gutenberg-as-default, or an Elementor-style builder. Those stay later work. The visual builder is planned as an official plugin after V2 can host an editor plugin.

Do not start a V2 coding phase until the user accepts this V2 plan.

### Phase 38 — V2 plan

`spec.md`, `plan.md`, `checklist.md`, and `progress.md` describe V2. The user accepts the V2 scope.

### Phase 39 — Featured image and page tree

Featured image on posts and pages. Page parent and menu order. Public single view shows the featured image.

Done when: an admin sets a featured image and a page parent, and both show in admin; the public page shows the image.

### Phase 40 — Post options and permalinks

Sticky posts, password-protected posts, and comments open or closed per post. Permalink styles: `/{slug}`, `/post/{slug}`, `/{year}/{month}/{day}/{slug}`.

Done when: a sticky post stays first on home, a password post asks for the password, and a date permalink opens the post.

### Phase 41 — Admin lists

Posts and pages lists filter by status and support bulk trash.

Done when: an editor filters drafts and trashes two posts in one action.

### Phase 42 — Theme templates

HTML templates for home, single, page, archive, and 404. Still no PHP theme files.

Done when: switching a theme changes those public templates, and a missing template falls back to the default.

### Phase 43 — WordPress REST compatibility

`/wp-json/wp/v2` read for posts, pages, media, categories, and tags. Write for posts with an application password. Keep `/api/v1`.

Done when: a published post is readable at `/wp-json/wp/v2/posts`, and an application password can create a draft there.

### Phase 44 — Sitemap and embeds

`/sitemap.xml` lists published posts and pages. `/oembed` returns JSON for a published URL.

Done when: the sitemap contains a published post URL, and oEmbed returns that post title.

### Phase 45 — Editor plugin slot

A plugin can register a replacement editor. Ship a sample plugin that does this. The default editor stays Markdown when no editor plugin is enabled.

Done when: enabling the sample plugin changes the post editor, and disabling it restores Markdown.

### Phase 46 — V2 harden and ship

V2 success list in `spec.md` passes. Version becomes `2.0.0`. Changelog, tag, and release notes are ready. Do not publish the release until the user asks.

## After V2

Official visual editor plugin: simple builder, Elementor-like, stored as its own document, public HTML sanitized. Not part of V2 core.

## Implementation order inside a coding phase

1. Migration if schema changes
2. Domain functions + tests
3. Routes
4. Templates or JSON
5. Manual check of the phase “done when”
6. Update `checklist.md` and `progress.md`

## First coding command

After plan acceptance:

```text
cargo init --name rustpress
```

Then phase 1 only.
