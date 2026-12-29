# Checklist

Master list for the whole product. Tick a box only when it is true in the repo.

Live summary: [progress.md](progress.md).

## Phase 0 — Planning

- [x] `README.md` describes the full product
- [x] `agent.md` tells agents how to work and how to track
- [x] `spec.md` covers R1–R5
- [x] `architecture.md` covers R1–R5
- [x] `data.md` covers tables by release
- [x] `technology.md` covers stack by release
- [x] `security.md` covers the full product
- [x] `plan.md` covers phases through deploy
- [x] `deploy.md` covers install, backup, upgrade, operate
- [x] `checklist.md` exists
- [x] `progress.md` exists
- [x] User accepts locked defaults in `spec.md`

## R1 — Usable CMS

### Phase 1 — Skeleton

- [x] Cargo project builds
- [x] Config loads
- [x] SQLite opens and migrations run
- [x] `/` returns a page
- [x] `cargo test` runs

### Phase 2 — Setup and auth

- [x] `/setup` creates the first admin
- [x] Login works
- [x] Logout works
- [x] `/admin` rejects anonymous users
- [x] `/setup` closes after the first user

### Phase 3 — Posts and pages

- [x] Admin can create, edit, publish, trash a post
- [x] Pages work
- [x] Public home lists published posts
- [x] `/{slug}` shows a published post or page
- [x] Drafts stay off the public site
- [x] Unknown slug returns 404

### UI — Public and admin

- [x] Public home, single, and 404 use the default visual design
- [x] Setup and login use the same design
- [x] Admin dashboard, lists, and editor use the sidebar shell
- [x] CSS and small progressive JS are served from the binary

### Phase 4 — Taxonomy and search

- [x] Categories can be assigned
- [x] Tags can be assigned
- [x] Category and tag archives work
- [x] Search finds a published post

### Phase 5 — Media

- [x] JPEG/PNG/GIF/WebP upload works
- [x] Magic-byte check rejects a fake image
- [x] `.exe` upload is rejected
- [x] Media library lists uploads
- [x] Image can appear in a public post

### Phase 6 — Comments and users

- [x] Visitor can submit a comment
- [x] Comment stays hidden while pending
- [x] Admin can approve, spam, or trash
- [x] Admin can create author and editor users
- [x] Author cannot edit another author’s post

### Phase 7 — Settings

- [x] Site title and tagline save
- [x] Public home shows the site title

### Phase 8 — R1 harden

- [x] CSRF on admin writes
- [x] Security headers present
- [x] 404 and 500 pages exist
- [x] Clippy is clean
- [x] R1 success list in `spec.md` passes

## R2 — Publishing complete

- [x] Phase 9 revisions save and restore
- [x] Phase 10 scheduled posts publish
- [x] Phase 11 RSS and FTS search work
- [x] Phase 12 menus render
- [x] Phase 13 media variants and extra types work
- [x] Phase 14 nested comments and login delay work
- [x] Phase 15 password reset email works
- [x] Phase 16 theme switch works
- [x] Phase 17 REST read works
- [x] Phase 18 R2 success list passes

## R3 — Platform

- [x] Phase 19 contributor and subscriber roles work
- [x] Phase 20 custom types, taxonomies, and fields work
- [x] Phase 21 REST write and application passwords work
- [x] Phase 22 internal hooks fire
- [x] Phase 23 WXR import and export work
- [x] Phase 24 Postgres mode works
- [x] Phase 25 i18n, widgets/parts, child themes work
- [x] Phase 26 R3 success list passes

## R4 — Extensions

- [x] Phase 27 WASM host installs and sandboxes plugins
- [x] Phase 28 sample plugin runs on publish
- [x] Phase 29 richer editor publishes sanitized content
- [x] Phase 30 2FA can be enabled
- [x] Phase 31 R4 success list passes

## R5 — Production

- [x] Phase 32 release artifacts exist for Windows and Linux
- [ ] Phase 33 proxy, HTTPS, and service install verified
- [x] Phase 34 backup and restore dry run passed
- [x] Phase 35 upgrade on existing data passed
- [x] Phase 36 health, logs, and rate limits in place
- [x] Phase 37 R5 success list passes and product is marked shipped

## V2 — WordPress parity

- [x] Phase 38 V2 plan accepted
- [x] Phase 39 featured image and page tree work
- [x] Phase 40 sticky, password posts, comment toggle, and permalink styles work
- [x] Phase 41 post and page lists filter and bulk-trash
- [x] Phase 42 theme templates render home, single, page, archive, and 404
- [x] Phase 43 `/wp-json/wp/v2` reads published content and accepts an application-password write
- [x] Phase 44 `/sitemap.xml` and `/oembed` work
- [x] Phase 45 a plugin can replace the editor; Markdown remains the default
- [x] Phase 46 V2 success list passes and `2.0.0` is ready to release
- [x] Visual editor plugin builds pages separately from Markdown core
- [x] Trash restore and draft preview work for posts and pages
