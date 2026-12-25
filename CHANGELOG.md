# Changelog

All notable RustPress releases are listed here. Version numbers follow [Semantic Versioning](https://semver.org/).

## 2.0.0 — 2026-12-25

WordPress core publishing jobs, still a Rust runtime. The default editor stays Markdown.

### Publishing

- Featured image on posts and pages, plus page parent and menu order
- Sticky posts, password-protected posts, and comments open or closed
- Permalink styles: `/{slug}`, `/post/{slug}`, and `/{year}/{month}/{day}/{slug}`
- Post and page lists filter by status and bulk-trash selected items
- Theme HTML templates for home, single, page, archive, and 404, with fallback to the default

### Discovery and API

- `/sitemap.xml` lists published posts and pages
- `/oembed` returns JSON for a published URL
- `/wp-json/wp/v2` reads published posts, pages, media, categories, and tags
- An application password can create a draft at `/wp-json/wp/v2/posts`
- `/api/v1` stays

### Editor plugin

- An enabled WASM plugin that exports `editor_html` can replace the post editor
- Sample plugin source: `plugins/sample-editor.wat`
- Disabling that plugin restores the Markdown editor

Download this version from [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases/tag/v2.0.0).

## 1.0.0 — 2026-12-25

First public release.

### Publishing

- Posts, pages, drafts, private, trash, revisions, and scheduled publish
- Categories, tags, custom types, custom taxonomies, and custom fields
- Search, RSS, menus, permalinks, and a Markdown editor with a toolbar
- Media library for images, PDF, audio, and video

### People and access

- First-run setup, login, logout, and password reset by email
- Roles: admin, editor, author, contributor, subscriber
- Comment moderation, application passwords, and optional admin TOTP

### Platform

- One Rust binary with server-rendered HTML
- SQLite by default, optional Postgres
- REST read and write at `/api/v1`
- WXR import and export of content
- CSS themes, child themes, widgets, and i18n strings
- WASM plugins with a fuel-limited `on_publish` hook

### Production

- Windows and Linux release binaries
- `GET /health`, stdout logs, login and comment rate limits
- Backup and restore scripts
- HTTPS reverse-proxy samples for Caddy and nginx
- Admin update check when `RUSTPRESS_UPDATE_URL` is set

Download this version from [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases/tag/v1.0.0).
