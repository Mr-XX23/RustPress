# Changelog

All notable RustPress releases are listed here. Version numbers follow [Semantic Versioning](https://semver.org/).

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
