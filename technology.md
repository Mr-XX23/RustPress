# Technology

## Language

Rust, stable, edition 2024.

Installed here: `rustc 1.100.0`, `cargo 1.100.0`.

Rust is the product choice because:

- memory safety on a public CMS
- one compiled binary
- strong types around auth, status, and roles
- concurrency for HTTP, jobs, and later plugins

## Runtime and web

| Piece | Choice | Why | Release |
|---|---|---|---|
| Async runtime | Tokio | Axum, jobs, mail | R1 |
| HTTP | Axum | typed extractors, middleware | R1 |
| Middleware | tower / tower-http | tracing, static files, limits | R1 |
| Templates | Askama | compiled templates, auto-escape | R1 |
| Markdown | pulldown-cmark | common parser | R1 |
| HTML sanitize | ammonia | untrusted markdown/HTML | R1 |
| RSS | hand-written XML or a small crate | feeds | R2 |
| Image variants | image crate, JPEG/PNG/GIF/WebP only | thumbnails | R2 |
| JSON | serde + serde_json | REST | R2 |
| SMTP | lettre | password reset | R2 |
| i18n | fluent or a simple map | UI strings | R3 |
| WASM | wasmtime | plugins | R4 |

Askama stays the HTML engine. Default CSS is hand-written and compiled into the binary. A richer R4 editor may add browser JS; it still posts to the server. No React, Vue, or other frontend framework.

## Storage

| Piece | Choice | Why | Release |
|---|---|---|---|
| DB | SQLite | zero ops, one file | R1 default |
| Access | SQLx | async, migrations | R1 |
| Files | local disk | media | R1 |
| DB | Postgres | heavier writes | R3 optional |

SQL stays portable where it is cheap. SQLite-only SQL is allowed in R1–R2 and must be isolated before R3 Postgres.

## Auth and crypto

| Piece | Choice |
|---|---|
| Password hash | argon2 (Argon2id) |
| Session id | OS RNG, 32 bytes |
| CSRF | per-session token |
| Reset / app passwords | random token, stored hashed |

## Logging

`tracing` + `tracing-subscriber`. R5 may add JSON logs for production.

## Testing

- `cargo test` for domain rules
- HTTP smoke tests per phase
- R3: same tests against SQLite; Postgres tests when that phase lands
- R5: backup/restore dry run on a sample data dir

## Dev commands

```text
cargo run
cargo test
cargo fmt
cargo clippy --all-targets -- -D warnings
cargo build --release
```

## Crate policy

Add a crate only when std + the tables above cannot do the job.

Allowed by release:

**R1:** tokio, axum, tower-http, sqlx, askama, pulldown-cmark, ammonia, argon2, serde, tracing, tracing-subscriber, thiserror *or* anyhow, time *or* chrono, uuid, rand/getrandom

**R2:** serde_json, lettre, rss crate if hand XML is worse

**R3:** sqlx postgres feature, fluent (or keep a map)

**R4:** wasmtime, plus a small JS editor only if the spec still wants a richer editor

Error crate: `thiserror`. Time crate: `time`.

No second ORM. No frontend framework for admin CRUD.

## Frontend

R1–R3: HTML + CSS. Progressive enhancement only. Editor is a `<textarea>`. The default look is a modern public site and a sidebar admin.

R4: optional richer editor assets under `static/`.

## Build artifacts

- Debug: `cargo run`
- Release: `target/release/rustpress` (`.exe` on Windows)
- Ship: binary + `templates/` + `static/` + `themes/` if they are not compiled in

Askama compiles templates into the binary. CSS and the small UI script are also embedded. The release artifact is the binary plus runtime `data/` and optional `themes/`.

## Production neighbors

- Reverse proxy: Caddy, nginx, or IIS
- TLS at the proxy
- Process manager: systemd, Windows Service, or NSSM

The app itself speaks HTTP on localhost.

## Versions

Pin crate versions in `Cargo.toml` at the start of phase 1, using current crates.io releases at that time. This doc names the crates, not frozen versions.
