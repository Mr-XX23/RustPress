# Agent instructions

Rules for any human or coding agent working in this repo.

## Goal

Build, ship, and document **RustPress**: a WordPress-class CMS in Rust, from first binary through production deploy.

Follow the docs. Do not invent a second product.

## Source of truth

| File | Owns |
|---|---|
| `spec.md` | Full product scope and release targets |
| `architecture.md` | System shape and boundaries |
| `data.md` | Tables, fields, invariants |
| `technology.md` | Stack and crate choices |
| `security.md` | Auth, escaping, uploads, sessions, API |
| `plan.md` | Phase order and done criteria |
| `deploy.md` | Package, install, upgrade, backup, operate |
| `checklist.md` | Master checklist of every deliverable |
| `progress.md` | What is built, what is next, work log |

If code and docs disagree, stop and fix the docs or the code in the same change. Do not leave them split.

## How to work

1. Read `progress.md` first. Know the current phase.
2. Read `plan.md` and implement **one phase** at a time.
3. Finish that phase’s done criteria before starting the next.
4. Prefer the smallest change that completes the phase.
5. Reuse existing modules. Do not add crates, layers, or config for a later phase.
6. Keep one binary and one crate until the code actually hurts.
7. New non-trivial logic gets a small test or assert-based check.
8. Security items in `security.md` are required in the phase that exposes the feature.
9. When a task or phase finishes, update **both** `checklist.md` and `progress.md` in the same change.

## Tracking rules

- `checklist.md` is the full list. Tick a box only when the done criteria are true.
- `progress.md` is the live snapshot: current phase, last finished work, next action, blockers.
- Do not mark a phase done in `progress.md` while its `checklist.md` boxes are open.
- Do not start coding a later release while an earlier release still has open required boxes, unless the user says so.

## Hard limits

- Do not add PHP execution, WordPress plugin loading, or WordPress theme compatibility unless `spec.md` is changed first.
- Do not add Redis, Kubernetes, or a microservices split unless `architecture.md` is changed first.
- Do not store secrets in git.
- Do not skip escaping, auth checks, CSRF, or upload validation to “move faster”.
- Do not tick checklist items for work that was not verified.

## Coding defaults

- Rust 2024 edition, stable toolchain.
- `async` with Tokio + Axum.
- SQLx. SQLite first; Postgres when `plan.md` reaches that phase.
- Server-rendered HTML for public and admin, with the default modern CSS. Add JS only for progressive enhancement or when a screen cannot work without it. Do not add a frontend framework.
- Errors: return them. Do not `unwrap` on request or IO paths.
- Passwords: Argon2id. Never store plaintext or reversible hashes.

## Change checklist

Before calling a phase done:

- [ ] Matches `spec.md` for that phase
- [ ] Schema matches `data.md` or `data.md` was updated
- [ ] Authz checks on every admin/write route
- [ ] HTML output escaped by the template engine
- [ ] Tests or a self-check for the new logic
- [ ] App runs and the phase’s pages or commands work
- [ ] `checklist.md` ticked
- [ ] `progress.md` updated

## Out of this file

This file does not override product scope. If a requested feature is marked out in `spec.md`, update the spec with the user before coding it.
