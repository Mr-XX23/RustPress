# Deploy and operate

How RustPress goes from a repo to a running site, and how it stays running.

This file is the production contract. R5 phases implement and verify it.

## Environments

| Env | Bind | DB | TLS |
|---|---|---|---|
| Dev | `127.0.0.1:8080` | SQLite in `./data` | none |
| Production | localhost behind proxy | SQLite or Postgres | proxy |

## Build

```text
cargo build --release
```

Or package a layout with the binary, themes, and deploy files:

```text
powershell -File scripts/package.ps1
sh scripts/package.sh
```

Artifacts:

- Windows: `dist/windows/rustpress.exe` (or `target/release/rustpress.exe`)
- Linux: `dist/linux/rustpress` (or `target/release/rustpress`)

R1 embeds templates, CSS, and the small UI script in the binary. Later themes may ship beside it.

## Version and GitHub release

The crate version in `Cargo.toml` is the running version shown at `/admin/update`.

Public builds are tagged `vMAJOR.MINOR.PATCH` and published on [GitHub Releases](https://github.com/Mr-XX23/RustPress/releases). Each release attaches:

- `rustpress.exe` for Windows
- `rustpress` for Linux
- notes from [CHANGELOG.md](CHANGELOG.md)

`release/latest.txt` is the update feed. Point `RUSTPRESS_UPDATE_URL` at the raw file on `main`:

```text
https://raw.githubusercontent.com/Mr-XX23/RustPress/main/release/latest.txt
```

When a new version ships, update `Cargo.toml`, `CHANGELOG.md`, `release/latest.txt`, tag the commit, and attach the new binaries.

## Install layout

```
/opt/rustpress/rustpress          binary
/var/lib/rustpress/              RUSTPRESS_DATA
  rustpress.db
  uploads/
/etc/rustpress.env               secrets and bind
```

Windows equivalent: `C:\RustPress\` and `C:\RustPress\data\`.

The process user can write only the data dir.

## Required production env

```text
RUSTPRESS_BIND=127.0.0.1:8080
RUSTPRESS_DATA=/var/lib/rustpress
RUSTPRESS_DATABASE=/var/lib/rustpress/rustpress.db
RUSTPRESS_PUBLIC_URL=https://example.com
RUSTPRESS_THEMES=/opt/rustpress/themes
```

Session ids are random tokens stored in the database.

R2+: `RUSTPRESS_SMTP_HOST`, `RUSTPRESS_SMTP_PORT`, `RUSTPRESS_SMTP_USERNAME`, `RUSTPRESS_SMTP_PASSWORD`, and `RUSTPRESS_SMTP_FROM` override the admin mail settings when the host is set.

R3+: `RUSTPRESS_DATABASE=postgres://...` if using Postgres.

## First boot

1. Start the binary
2. Open `/setup`
3. Create the admin
4. Confirm `/setup` now redirects
5. Log in and set site title

## Reverse proxy

Terminate HTTPS at Caddy, nginx, or IIS. Proxy to `127.0.0.1:8080`.

Forward:

- `Host`
- `X-Forwarded-For`
- `X-Forwarded-Proto`

Trust forwarded headers only from the local proxy.

Serve `/uploads` through the app or as static files from the data dir, never as executable content.

## Process manager

Linux systemd unit (shape):

- `User=rustpress`
- `EnvironmentFile=/etc/rustpress.env`
- `WorkingDirectory=/opt/rustpress`
- `Restart=on-failure`
- `ExecStart=/opt/rustpress/rustpress`

Windows: a Service that runs the `.exe` with the same env.

## Health

`GET /health` returns `200` and `ok` when the DB answers. `/health` works before `/setup` is completed.

## Backup

Stop writes if possible, then copy:

1. Database file or `pg_dump`
2. `uploads/`

Scripts: `scripts/backup.ps1` / `scripts/backup.sh` and `scripts/restore.ps1` / `scripts/restore.sh`.

Restore: stop app, put files back, start app, open a known post.

Keep backups off the app host.

## Upgrade

1. Backup
2. Replace the binary
3. Start
4. Confirm migrations ran and a public post still renders

Do not delete the data dir on upgrade.

## Logs

stdout/stderr via the process manager. Set `RUST_LOG` (for example `info` or `warn`) to change verbosity.

No passwords or tokens in logs. See `security.md`.

Login and comment POSTs are rate-limited in-app (8 logins / 6 comments per 5 minutes per client). The client key is the first `X-Forwarded-For` value when the proxy sets it; otherwise limits share one local bucket. Bind the app to localhost so visitors cannot spoof that header.

## Operate checklist

- [ ] HTTPS works (`RUSTPRESS_PUBLIC_URL` is `https://…` so cookies are `Secure`)
- [ ] App is bound to `127.0.0.1` behind the proxy
- [ ] `/health` returns `ok`
- [ ] Data dir permissions are tight
- [ ] Backup job exists
- [ ] Restore was tried once
- [ ] Admin password is not the setup default left on a sticky note in the repo
- [ ] Service unit or Windows service starts the binary

## What deploy does not include

- Kubernetes manifests
- Multi-region active-active
- A hosted control plane

Those need a spec change.
