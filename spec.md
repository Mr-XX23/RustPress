# Product spec

## Product

RustPress is a self-hosted CMS for publishing and operating a website.

A site owner installs one binary, creates an admin account, writes content, manages media and users, and serves a public site. Later releases add API access, import, themes, and plugins.

WordPress is the product reference: same publishing jobs, Rust implementation, own runtime.

## Releases

| Release | Name | Outcome |
|---|---|---|
| R1 | Usable CMS | A person can run a real site: write, publish, media, comments, users |
| R2 | Publishing complete | Revisions, schedule, RSS, menus, themes, REST read, mail reset |
| R3 | Platform | Custom types/fields, REST write, hooks, WXR, Postgres, extra roles |
| R4 | Extensions | WASM plugins, richer editor |
| R5 | Production | Package, deploy, backup, upgrade, operate |
| V2 | WordPress parity | Same publishing jobs as WordPress core, still a Rust runtime |

R1 is the first shippable site. The product is not finished at R1. Later releases are in scope for this repo.

Version 1.0.0 is R1–R5. Version 2 is V2. V2 does not replace the Markdown editor. A visual builder like Elementor is a later official plugin, after V2 gives plugins a way to replace the editor.

## Users and roles

| Role | Release | Can do |
|---|---|---|
| Visitor | R1 | Read published content, search, comment if enabled |
| Subscriber | R3 | Log in, read private content if granted, manage own profile |
| Contributor | R3 | Write own drafts; cannot publish |
| Author | R1 | Write, publish, and edit own posts; upload media |
| Editor | R1 | Edit any post/page, moderate comments, manage terms |
| Admin | R1 | Everything on one site, including users, settings, themes |

Super Admin / multisite stays out of product unless `spec.md` changes.

## Success criteria

### R1

1. Run the binary
2. Complete first-run setup
3. Log into `/admin`
4. Create, edit, publish, and trash a post
5. See that post on the public site at a permalink
6. Upload an image and insert it into a post
7. Assign a category
8. Leave a comment as a visitor and moderate it as admin

### R2

1. Restore a revision
2. Schedule a post and see it publish
3. Subscribe to RSS
4. Render a nav menu
5. Switch the active theme
6. Read published posts from the REST API
7. Reset a password by email

### R3

1. Register a custom post type and custom fields
2. Create a post through authenticated REST
3. Import a WordPress WXR file (posts, pages, users, terms)
4. Run the same app on Postgres
5. Contributor can draft but not publish

### R4

1. Install a WASM plugin that hooks `on_publish`
2. Edit a post in the richer editor and publish it

### R5

1. Install from a release binary on Windows and Linux
2. Put the app behind HTTPS
3. Back up and restore database + uploads
4. Upgrade to a newer binary without losing content

### V2

1. Set a featured image on a post or page and see it on the public view
2. Give a page a parent and see that hierarchy in the admin list
3. Switch permalinks to a date or post-name style and open a published post
4. Filter the posts list and move several posts to trash in one action
5. Read a published post from `/wp-json/wp/v2/posts`
6. Open `/sitemap.xml` and see published posts
7. Install a sample plugin that registers an editor and see that editor on the post screen

## Feature map

Legend:

- **R1–R5** — version 1.0 releases
- **V2** — version 2 WordPress-parity release
- **out** — not this product unless the product definition changes
- **later** — after V2, including the official visual editor plugin

### Content

| Feature | Target | Notes |
|---|---|---|
| Posts | R1 | Title, slug, body, excerpt, status, author, dates |
| Pages | R1 | Same store as posts, different type |
| Draft / published / private / trash | R1 | Soft delete; restore returns the previous status |
| Search | R1 | Title + body; FTS5 in R2 |
| Revisions | R2 | Save on update; restore |
| Scheduled publish | R2 | Job runner |
| RSS / Atom | R2 | Site feed + term feeds |
| Custom post types | R3 | |
| Custom fields | R3 | |
| Export WXR-like | R3 | |
| Import WXR | R3 | Content only, no PHP |
| Featured image | V2 | Media id on the post or page; shown on the public single view |
| Page parent and order | V2 | Pages only |
| Sticky post | V2 | |
| Password-protected post | V2 | Public view asks for the password |
| Close comments on one post | V2 | |

### Taxonomy

| Feature | Target |
|---|---|
| Categories | R1 |
| Tags | R1 |
| Custom taxonomies | R3 |

### Media

| Feature | Target | Notes |
|---|---|---|
| Upload images | R1 | JPEG, PNG, GIF, WebP |
| Media library | R1 | |
| Alt text | R1 | |
| Image size variants | R2 | 300px JPEG thumbnail |
| Video / audio / docs | R2 | MP4, MP3, WAV, PDF |

### Users and access

| Feature | Target |
|---|---|
| First-run admin setup | R1 |
| Login / logout | R1 |
| Password hashing | R1 |
| User CRUD | R1 |
| Author / editor / admin | R1 |
| Password reset email | R2 |
| Contributor / subscriber | R3 |
| Application passwords | R3 |
| 2FA | R4 |

### Public site

| Feature | Target | Notes |
|---|---|---|
| Home, single, page, archive, 404 | R1 | |
| Pretty permalinks | R1 | Default `/{slug}` |
| Permalink styles | V2 | `/{slug}`, `/post/{slug}`, and `/{year}/{month}/{day}/{slug}` |
| XML sitemap | V2 | `/sitemap.xml` of published posts and pages |
| oEmbed | V2 | `/oembed` for a published URL |
| Default theme | R1 | Modern server-rendered HTML + CSS for public and admin |
| Menus | R2 | |
| Multiple themes | R2 | Directory per theme |
| Feeds | R2 | |
| Widgets / template parts | R3 | |
| Child themes | R3 | |

### Admin

| Feature | Target |
|---|---|
| Dashboard counts | R1 | Sidebar admin shell |
| Post/page form editor | R1 | Markdown textarea |
| Media picker | R1 |
| Comments moderation | R1 |
| Settings: title, tagline, permalinks | R1 |
| Revision UI | R2 |
| Menu UI | R2 |
| Theme UI | R2 |
| Richer editor | R4 | Markdown toolbar; this stays the V2 default editor |
| List filters and bulk actions | V2 | Status filter and bulk trash on posts and pages |
| Featured image picker | V2 | |
| Visual builder plugin | plugin | Elementor-like editor in `plugins/visual-editor`; Markdown stays the core default |

### Comments

| Feature | Target |
|---|---|
| Visitor comments | R1 |
| Pending / approved / spam | R1 |
| Nested replies | R2 |
| Pingbacks / trackbacks | out |

### Platform

| Feature | Target | Notes |
|---|---|---|
| SQLite | R1 | Default |
| Internal scheduler | R2 | Replaces WP-Cron’s job |
| Email (SMTP) | R2 | Password reset, later notices |
| REST JSON API read | R2 | |
| REST JSON API write | R3 | Application passwords or session |
| Internal hooks | R3 | Rust callbacks |
| Postgres | R3 | Optional, same schema idea |
| i18n | R3 | UI strings |
| WASM plugins | R4 | Narrow API, not PHP |
| Auto-update | R5 | Check + replace binary, admin confirms |
| WordPress REST compatibility | V2 | `/wp-json/wp/v2` read for posts, pages, media, categories, and tags; write with application passwords |
| Theme templates | V2 | HTML templates for home, single, page, archive, and 404; not PHP |
| Editor plugin slot | V2 | A plugin may replace the post editor; default remains Markdown |
| WordPress plugin compatibility | out | Needs PHP + WP API |
| WordPress theme compatibility | out | PHP themes |
| Multisite | out | |
| XML-RPC | out | |

## Compatibility policy

RustPress copies WordPress concepts:

- post vs page
- statuses
- terms
- roles
- permalinks
- admin vs public
- WXR as an interchange format in R3

RustPress does not execute WordPress code:

- `wp-content/plugins`
- `functions.php`
- `the_loop()`
- Gutenberg block JSON as the default document model

V2 keeps Markdown as the stored body. The later visual editor plugin may store its own document and still publish sanitized HTML.

## Content format

| Release | Body format |
|---|---|
| R1–R5 | Markdown stored as text, rendered to HTML, sanitized |
| V2 | Markdown remains the default stored body |
| later | Official visual editor plugin may store a structured document; Markdown stays importable |

## URLs

### Public

| Path | Screen | Release |
|---|---|---|
| `/` | Latest posts | R1 |
| `/{slug}` | Post or page | R1 |
| `/category/{slug}` | Category archive | R1 |
| `/tag/{slug}` | Tag archive | R1 |
| `/search?q=` | Search | R1 |
| `/feed` | RSS | R2 |
| `/category/{slug}/feed` | Category RSS | R2 |
| `/tag/{slug}/feed` | Tag RSS | R2 |
| `/uploads/...` | Media | R1 |
| `/sitemap.xml` | XML sitemap | V2 |
| `/oembed` | oEmbed JSON | V2 |
| `/wp-json/wp/v2/...` | WordPress-compatible REST | V2 |

### Admin

| Path | Screen | Release |
|---|---|---|
| `/setup` | First run | R1 |
| `/admin/login` | Login | R1 |
| `/admin` | Dashboard | R1 |
| `/admin/posts` | Posts | R1 |
| `/admin/pages` | Pages | R1 |
| `/admin/media` | Media | R1 |
| `/admin/comments` | Comments | R1 |
| `/admin/users` | Users | R1 |
| `/admin/settings` | Settings | R1 |
| `/admin/menus` | Menus | R2 |
| `/admin/themes` | Themes | R2 |

### API

| Path | Target |
|---|---|
| `/api/v1/posts` | R2 read, R3 write |
| `/api/v1/pages` | R2 read, R3 write |
| `/api/v1/media` | R3 |

Exact path names may be adjusted if they stay stable and are updated here.

## Settings keys (full product)

R1: `site_title`, `site_tagline`, `posts_per_page`, `comments_enabled`

R2: `permalink_style`, `active_theme`, `smtp_*`, `timezone`

R3: `default_role`, `api_enabled`

## Non-goals

- Pixel-perfect wp-admin
- Running the WordPress.org plugin directory
- Hosted marketplace
- CDN product
- Multisite network
- Gutenberg as the default V2 editor
- Elementor or another visual builder inside the V2 core

## Locked defaults

Until the user changes them:

1. Editor: Markdown remains the default through V2
2. Visual builder: later official plugin, Elementor-like, not V2 core
3. Default permalink: `/{slug}`
4. Default DB: SQLite
5. PHP compatibility: out
6. Version 2 means WordPress core jobs in Rust, not a PHP runtime
