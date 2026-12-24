# Progress

Live status of RustPress. Update this file whenever work finishes.

Master boxes: [checklist.md](checklist.md).

## Now

| Field | Value |
|---|---|
| Date | 2026-12-24 |
| Release | R1 — Usable CMS |
| Current phase | Phase 2 — Setup and auth |
| Code | Phase 1 skeleton running |
| Next action | Phase 2: `/setup`, login, logout, protect `/admin` |
| Blocker | None |

## Shipped

### Planning

Full-product docs: spec, architecture, data, technology, security, plan, deploy, agent, checklist, progress.

### Phase 1 — Skeleton

- Cargo binary `rustpress`
- Config from `RUSTPRESS_BIND`, `RUSTPRESS_DATA`, `RUSTPRESS_DATABASE`
- SQLite file at `data/rustpress.db`, migrations applied
- `/` returns the placeholder page
- `cargo test` covers migrate + homepage

## Not started

- R1 phases 2–8
- R2 Publishing complete
- R3 Platform
- R4 Extensions
- R5 Production

## How to update this file

When a phase or task finishes:

1. Tick the matching boxes in `checklist.md`
2. Set **Now** to the next phase
3. Add a line under **Work log**
4. Move finished releases from **Not started** to **Shipped**

## Work log

| Date | What finished |
|---|---|
| 2026-12-24 | First planning docs, R1-focused |
| 2026-12-24 | Docs expanded to full product, plus `progress.md`, `checklist.md`, `deploy.md` |
| 2026-12-24 | Phase 1 skeleton: config, SQLite, migrations, `/` page |
| 2026-12-24 | GitHub repo, description, CI, Dependabot |
