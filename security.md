# Security

A CMS is a public write target. These rules apply from the first phase that exposes the related feature, through production.

## Trust boundaries

| Input | Trust |
|---|---|
| Public GET | untrusted |
| Comment form | untrusted |
| Login form | untrusted |
| Admin forms | authenticated, still untrusted |
| Markdown / editor body | untrusted even from admin |
| Upload bytes | untrusted |
| REST JSON | untrusted |
| WXR import file | untrusted |
| WASM plugin | untrusted |
| DB contents | trusted only after validation on write |
| Reverse proxy headers | trusted only for configured proxy IPs |

## Authentication

- Argon2id password hashes
- Constant-time verify via the argon2 crate
- Session id in `HttpOnly` cookie
- Logout deletes the session row
- Login errors do not say whether the user exists
- A failed login waits one second before the error returns
- R2 reset tokens: random, hashed at rest, short TTL, single use
- R3 application passwords: hashed, named, revocable, shown once

## Authorization

Every admin, API write, and state-changing handler checks role.

| Action | Roles |
|---|---|
| Manage users/settings/themes/plugins | admin |
| Edit any post, moderate comments, manage menus | admin, editor |
| Publish own posts, upload media | admin, editor, author |
| Submit drafts only | contributor (R3) |
| Read private content if granted | subscriber (R3) |

UI hiding is not authorization. REST uses the same checks as HTML.

## CSRF

Cookie-authenticated POST/PUT/PATCH/DELETE require the session CSRF token.

API clients using application passwords do not use cookie CSRF; they must send the password over HTTPS.

## XSS

- Askama auto-escape on
- Markdown rendered then passed through ammonia
- Comment body rendered as text, not HTML
- REST returns Markdown or sanitized HTML, documented per field
- Never use `|safe` on user content
- R4 editor output goes through the same sanitizer

## SQL

SQLx bound parameters only. No string-built SQL.

## Uploads

R1:

- Allowlist: `image/jpeg`, `image/png`, `image/gif`, `image/webp`
- Check magic bytes, not only `Content-Type`
- Size cap: 8 MiB
- Store under generated names
- Serve with the detected MIME type
- Do not execute uploads
- Path join must stay inside `data/uploads`

R2 expands the allowlist with the same magic-byte checks and a per-type size cap: images 8 MiB, PDF/MP3/WAV 16 MiB, MP4 32 MiB. Allowed types: JPEG, PNG, GIF, WebP, PDF, MP3, WAV, MP4.

## Import (R3)

- Admin only
- Size cap
- Parse as data; never execute PHP or shortcodes as code
- Map users without importing WordPress password hashes as login secrets; force reset or random passwords

## Plugins (R4)

- Admin install only
- WASM sandbox: no raw FS, no raw SQL, no sockets, no process spawn
- Plugin trap cannot take down the request process
- Disabled plugin code does not run

## Sessions and cookies

- `HttpOnly`
- `SameSite=Lax`
- `Secure` when the site is HTTPS
- Expire sessions

## Headers

- `X-Content-Type-Options: nosniff`
- `Referrer-Policy: strict-origin-when-cross-origin`
- `Content-Security-Policy` with default self
- `Strict-Transport-Security` at the proxy when HTTPS is on

## Setup

`/setup` works only with zero users. After that it is closed.

## Secrets

`RUSTPRESS_SESSION_SECRET`, SMTP passwords, and DB URLs stay out of git. `.gitignore` covers `data/` and `.env`.

## Logging

Do not log passwords, session ids, CSRF tokens, reset tokens, or application passwords.

## Production

- Bind to localhost; proxy handles public TLS
- Run as a non-admin OS user
- Data dir writable only by that user
- Rate-limit login and comments at the proxy or in-app by R5

## Abuse controls

| Control | Release |
|---|---|
| Pending comments | R1 |
| Login failure delay | R2 |
| Proxy or app rate limits | R5 |
| Audit log | R3 optional |

## Out of product

- WAF product
- Multisite isolation
- Executing untrusted PHP
