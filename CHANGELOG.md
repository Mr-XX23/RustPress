# Changelog

All notable RustPress releases are listed here. Version numbers follow [Semantic Versioning](https://semver.org/).

## 2.2.0 — 2026-12-30

Production ops polish release — HTTP caching headers, Site Health diagnostics with SMTP test email, inline Quick Edit, live Editor Autosave, Activity Log, and sidebar scrollbar styling.

### Caching & Performance

- `ETag` and `Cache-Control: public, max-age=0, must-revalidate` with `304 Not Modified` on public pages, posts, and archives (`no-store` for previews, password-protected posts, and comment submission notices)
- `ETag` and `Cache-Control: public, max-age=31536000, immutable` with `304 Not Modified` on `/uploads/*`; `Cache-Control: public, max-age=3600` on static CSS/JS bundles

### Operations & Diagnostics

- `/admin/health` Site Health screen reporting RustPress version, database engine, schema phase, database size, uploads file count & size, content/user/pending-comment/job counts, active theme, enabled plugins, and SMTP status
- Working **Send test email** tool (`POST /admin/health/test-mail`) to verify SMTP configuration directly from Site Health
- `/admin/activity` Activity Log recording logins, content saves/quick-edits/trash/deletes, settings, themes, plugins, users, and test emails (last 200 events) with `?q=` search filtering

### Editorial UX & Admin Polish

- Inline **Quick edit** on `/admin/posts` and `/admin/pages` to update title, slug, and status while preserving body, terms, and metadata
- Live **Editor Autosave** (`POST /admin/{posts,pages}/{id}/autosave`) with debounced background saves and a one-click **Restore autosave** banner cleared on manual save
- Thin, high-contrast-aware sidebar scrollbar styling across light and dark modes

Download this version from [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases/tag/v2.2.0).

## 2.1.0 — 2026-12-29

Full WordPress-parity CMS release in Rust — modern admin UI, visual editor plugin, complete publishing workflows, SEO, nested menus, self-registration with email verification, full `/wp-json/wp/v2` CRUD, WASM action/filter hooks, and live Theme Customizer.

### Admin UI & Visual Editor

- Redesigned Dashboard and Admin Manager UI with unified Royal Blue + Cool Slate light/dark design tokens, sticky sidebar, glass header, bento dashboard, and responsive data tables
- Official `plugins/visual-editor` plugin with separate document storage, widgets, starter templates, theme builder locations, popups, and forms

### Publishing, Taxonomies & Media

- Reading settings: configurable `posts_per_page`, static Front Page, and separate Posts Page
- Public & admin pagination (`/page/{n}`, `/{slug}/page/{n}`, `/category/{slug}/page/{n}`, `/tag/{slug}/page/{n}`, plus admin list search & pagination)
- Manual excerpt field on posts/pages, logged-in draft preview, trash restore, permanent delete, and trash bulk actions
- Dedicated `/admin/categories` and `/admin/tags` management screens
- Media library inline edit (name & alt text), search filter, and permanent delete with disk cleanup

### SEO, Navigation & People

- `/robots.txt` + search engine visibility toggle (`noindex, nofollow`), canonical URLs, meta descriptions, Open Graph, and Twitter Card tags across default and `themes/ink` templates
- Paginated `/author/{login}`, `/{year}`, and `/{year}/{month}` archives with author bylines
- Multi-location menus (`primary` header with multi-level dropdown submenus up to 4 deep + `footer` nav)
- Self-service `/admin/profile`, content reassignment on user delete with validation banners, public `/register` with `default_role` and optional SMTP email verification (`/register/verify`)
- Global Discussion settings (`comments_enabled`, `comments_auto_approve`) and inline moderator replies in `/admin/comments`

### REST API, Plugins & Themes

- Full `/wp-json/wp/v2` discovery (`/wp-json`, `/wp-json/wp/v2`), CRUD (`posts`, `pages`, `media`, `categories`, `tags`, `comments`, `settings`), `users/me`, `types`, `taxonomies`, `search`, `X-WP-Total` / `X-WP-TotalPages` headers, `?categories=` / `?tags=` filters, and `?_embed=1` inlining
- WASM action hooks (`on_publish`, `on_comment`, `on_login`, `on_upload`) with JSON payloads, sanitized WASM filter hooks (`filter_title`, `filter_content`), and plugin uninstall
- Theme metadata (`theme.json` + CSS headers) and live Theme Customizer (colors, typography, content width, custom CSS served on `/theme.css`)

Download this version from [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases/tag/v2.1.0).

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
