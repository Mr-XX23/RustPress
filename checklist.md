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

- [ ] `/setup` creates the first admin
- [ ] Login works
- [ ] Logout works
- [ ] `/admin` rejects anonymous users
- [ ] `/setup` closes after the first user

### Phase 3 — Posts and pages

- [ ] Admin can create, edit, publish, trash a post
- [ ] Pages work
- [ ] Public home lists published posts
- [ ] `/{slug}` shows a published post or page
- [ ] Drafts stay off the public site
- [ ] Unknown slug returns 404

### Phase 4 — Taxonomy and search

- [ ] Categories can be assigned
- [ ] Tags can be assigned
- [ ] Category and tag archives work
- [ ] Search finds a published post

### Phase 5 — Media

- [ ] JPEG/PNG/GIF/WebP upload works
- [ ] Magic-byte check rejects a fake image
- [ ] `.exe` upload is rejected
- [ ] Media library lists uploads
- [ ] Image can appear in a public post

### Phase 6 — Comments and users

- [ ] Visitor can submit a comment
- [ ] Comment stays hidden while pending
- [ ] Admin can approve, spam, or trash
- [ ] Admin can create author and editor users
- [ ] Author cannot edit another author’s post

### Phase 7 — Settings and theme

- [ ] Site title and tagline save
- [ ] Public home shows the site title
- [ ] Default templates and CSS are in place

### Phase 8 — R1 harden

- [ ] CSRF on admin writes
- [ ] Security headers present
- [ ] 404 and 500 pages exist
- [ ] Clippy is clean
- [ ] R1 success list in `spec.md` passes

## R2 — Publishing complete

- [ ] Phase 9 revisions save and restore
- [ ] Phase 10 scheduled posts publish
- [ ] Phase 11 RSS and FTS search work
- [ ] Phase 12 menus render
- [ ] Phase 13 media variants and extra types work
- [ ] Phase 14 nested comments and login delay work
- [ ] Phase 15 password reset email works
- [ ] Phase 16 theme switch works
- [ ] Phase 17 REST read works
- [ ] Phase 18 R2 success list passes

## R3 — Platform

- [ ] Phase 19 contributor and subscriber roles work
- [ ] Phase 20 custom types, taxonomies, and fields work
- [ ] Phase 21 REST write and application passwords work
- [ ] Phase 22 internal hooks fire
- [ ] Phase 23 WXR import and export work
- [ ] Phase 24 Postgres mode works
- [ ] Phase 25 i18n, widgets/parts, child themes work
- [ ] Phase 26 R3 success list passes

## R4 — Extensions

- [ ] Phase 27 WASM host installs and sandboxes plugins
- [ ] Phase 28 sample plugin runs on publish
- [ ] Phase 29 richer editor publishes sanitized content
- [ ] Phase 30 2FA can be enabled
- [ ] Phase 31 R4 success list passes

## R5 — Production

- [ ] Phase 32 release artifacts exist for Windows and Linux
- [ ] Phase 33 proxy, HTTPS, and service install verified
- [ ] Phase 34 backup and restore dry run passed
- [ ] Phase 35 upgrade on existing data passed
- [ ] Phase 36 health, logs, and rate limits in place
- [ ] Phase 37 R5 success list passes and product is marked shipped
