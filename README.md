# RustPress

WordPress-class CMS written in Rust.

[![CI](https://github.com/Mr-XX23/RustPress/actions/workflows/ci.yml/badge.svg)](https://github.com/Mr-XX23/RustPress/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/Mr-XX23/RustPress)](https://github.com/Mr-XX23/RustPress/releases/latest)

Self-hosted publishing CMS: posts, pages, users, media, and a public site, built as one Rust binary.

Current version: **2.0.0**. See [CHANGELOG.md](CHANGELOG.md) and [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases).

Version 2 keeps WordPress core jobs in Rust. The default editor stays Markdown. A visual builder like Elementor is a later official plugin.

These docs describe the **whole product**: planning, build, harden, package, deploy, and operate.

## Product

A self-hosted publishing CMS with WordPress’s jobs, implemented as a Rust service:

- posts, pages, revisions, scheduling
- users, roles, login
- public site, admin, REST API
- media, taxonomies, menus, permalinks
- comments
- themes
- import/export
- later: hooks and WASM plugins

Rust is here for memory safety, a single binary, and fast request handling.

## Product boundary

RustPress copies WordPress **concepts** (posts, pages, terms, roles, permalinks, admin vs public).

RustPress ships its own runtime. PHP WordPress themes and plugins do not load. A WXR importer can bring content across later.

## Read these in order

1. [agent.md](agent.md) — how work on this repo is done
2. [spec.md](spec.md) — full product scope by release
3. [architecture.md](architecture.md) — system shape from R1 through production
4. [data.md](data.md) — full database model
5. [technology.md](technology.md) — language, crates, tools
6. [security.md](security.md) — trust boundaries for the whole product
7. [plan.md](plan.md) — every phase from skeleton to deploy
8. [deploy.md](deploy.md) — package, install, upgrade, backup
9. [checklist.md](checklist.md) — master done/not-done list
10. [progress.md](progress.md) — what is shipped right now

## Release 2.0.0

Install from a release binary, or build from source.

1. Download `rustpress.exe` (Windows) or `rustpress` (Linux) from the [v2.0.0 release](https://github.com/Mr-XX23/RustPress/releases/tag/v2.0.0).
2. Put themes from this repo next to the binary, or set `RUSTPRESS_THEMES`.
3. Start the binary and open `/setup`.

To check for later versions, set `RUSTPRESS_UPDATE_URL` to:

```text
https://raw.githubusercontent.com/Mr-XX23/RustPress/main/release/latest.txt
```

That file lists `version=`, `windows=`, and `linux=`. The admin update page is `/admin/update`.

## Requirements

- Rust stable (`rustc` / `cargo`) to build from source

## Run

```text
cargo run
```

Then open `http://127.0.0.1:8080`. The first visit goes to `/setup` to create the admin account.

SQLite and uploads live in `./data` by default. Override with `RUSTPRESS_DATA`, `RUSTPRESS_DATABASE`, and `RUSTPRESS_BIND`. Set `RUSTPRESS_PUBLIC_URL` to an `https://` URL when the site is served over HTTPS so the session cookie is marked `Secure`. `GET /health` returns `ok`. Package a release with `scripts/package.ps1` or `scripts/package.sh`. Deploy notes live in [deploy.md](deploy.md). Password reset mail uses the SMTP fields in admin settings, or `RUSTPRESS_SMTP_HOST`, `RUSTPRESS_SMTP_PORT`, `RUSTPRESS_SMTP_USERNAME`, `RUSTPRESS_SMTP_PASSWORD`, and `RUSTPRESS_SMTP_FROM` when the host env var is set.

```text
cargo test
```

Admin writes need a signed-in session and the form CSRF token. Responses include `X-Content-Type-Options`, `Referrer-Policy`, and `Content-Security-Policy`.

Public themes live in `./themes/{slug}/style.css`. A theme may also ship `home.html`, `single.html`, `page.html`, `archive.html`, and `404.html`. A missing file falls back to the default public template. `GET /api/v1/posts` and `GET /api/v1/pages` return published items. Each item includes `body_markdown` and sanitized `body_html`. `GET /wp-json/wp/v2/posts`, `/pages`, `/media`, `/categories`, and `/tags` return published content in the WordPress REST shape. `POST /wp-json/wp/v2/posts` creates a post when the request sends an application password with HTTP Basic auth. `GET /sitemap.xml` lists published posts and pages. `GET /oembed?url=` returns the title of a published URL. An enabled plugin that exports `editor_html` replaces the Markdown editor until it is disabled.

Project tracking lives in [progress.md](progress.md) and [checklist.md](checklist.md).
