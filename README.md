# RustPress

WordPress-class CMS written in Rust.

[![CI](https://github.com/Mr-XX23/RustPress/actions/workflows/ci.yml/badge.svg)](https://github.com/Mr-XX23/RustPress/actions/workflows/ci.yml)

Self-hosted publishing CMS: posts, pages, users, media, and a public site, built as one Rust binary.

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

## Current status

See [progress.md](progress.md). Phase 1 skeleton is in place.

## Requirements

- Rust stable (`rustc` / `cargo`)

## Run

```text
cargo run
```

Then open `http://127.0.0.1:8080`.

```text
cargo test
```

## Toolchain on this machine

- `rustc 1.100.0`
- `cargo 1.100.0`
- OS: Windows
