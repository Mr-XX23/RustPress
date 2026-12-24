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

Artifacts:

- Windows: `target/release/rustpress.exe`
- Linux: `target/release/rustpress`

Ship with any runtime files the build did not embed (`themes/`, `static/`, `templates/` if needed).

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
RUSTPRESS_SESSION_SECRET=<long random>
RUSTPRESS_PUBLIC_URL=https://example.com
```

R2+: SMTP vars when mail is used.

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

R5 adds `GET /health` → `200` and `ok` when the DB answers.

Until then, `GET /` is the liveness check.

## Backup

Stop writes if possible, then copy:

1. Database file or `pg_dump`
2. `uploads/`

Restore: stop app, put files back, start app, open a known post.

Keep backups off the app host.

## Upgrade

1. Backup
2. Replace the binary
3. Start
4. Confirm migrations ran and a public post still renders

Do not delete the data dir on upgrade.

## Logs

stdout/stderr via the process manager.

No passwords or tokens in logs. See `security.md`.

## Operate checklist

- [ ] HTTPS works
- [ ] App is not bound to `0.0.0.0` without a firewall reason
- [ ] Session secret is set
- [ ] Data dir permissions are tight
- [ ] Backup job exists
- [ ] Restore was tried once
- [ ] Admin password is not the setup default left on a sticky note in the repo

## What deploy does not include

- Kubernetes manifests
- Multi-region active-active
- A hosted control plane

Those need a spec change.
