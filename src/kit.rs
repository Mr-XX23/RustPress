use std::collections::{BTreeMap, HashMap};
use std::io::{Cursor, Read, Write};
use std::path::Path;

use serde::{Deserialize, Serialize};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::content;
use crate::db::Pool;
use crate::error::AppError;
use crate::media;
use crate::redirects;
use crate::seo::{self, SeoMeta};
use crate::settings;
use crate::types;
use crate::visual;

pub const MAX_KIT_BYTES: usize = 50 * 1024 * 1024;
const MAX_ENTRY_BYTES: u64 = 12 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct KitManifest {
    version: u32,
    settings: BTreeMap<String, String>,
    front_page_slug: String,
    posts_page_slug: String,
    custom_types: Vec<KitPostType>,
    taxonomies: Vec<KitTaxonomy>,
    terms: Vec<KitTerm>,
    media: Vec<KitMedia>,
    posts: Vec<KitPost>,
    visual_templates: Vec<KitTemplate>,
    visual_assignments: Vec<KitAssignment>,
    redirects: Vec<KitRedirect>,
}

#[derive(Serialize, Deserialize)]
struct KitPostType {
    slug: String,
    label: String,
    public: bool,
    fields: Vec<(String, String)>,
}

#[derive(Serialize, Deserialize)]
struct KitTaxonomy {
    slug: String,
    label: String,
}

#[derive(Serialize, Deserialize)]
struct KitTerm {
    taxonomy: String,
    name: String,
    slug: String,
}

#[derive(Serialize, Deserialize)]
struct KitMedia {
    stored_path: String,
    original_name: String,
    mime: String,
    size: i64,
    alt: String,
}

#[derive(Serialize, Deserialize)]
struct KitPost {
    post_type: String,
    status: String,
    title: String,
    slug: String,
    body_markdown: String,
    excerpt: String,
    featured_stored_path: String,
    menu_order: i64,
    sticky: bool,
    comments_open: bool,
    published_at: Option<String>,
    fields: BTreeMap<String, String>,
    terms: Vec<(String, String)>,
    seo: SeoMeta,
    visual_document: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct KitTemplate {
    name: String,
    kind: String,
    document: String,
}

#[derive(Serialize, Deserialize)]
struct KitAssignment {
    location: String,
    template_name: String,
}

#[derive(Serialize, Deserialize)]
struct KitRedirect {
    source_path: String,
    target_url: String,
    status_code: i64,
}

pub struct KitSummary {
    pub post_types: usize,
    pub posts: usize,
    pub templates: usize,
    pub media: usize,
    pub redirects: usize,
}

pub async fn export_kit(pool: &Pool, data_dir: &Path) -> Result<Vec<u8>, AppError> {
    let mut cfg = BTreeMap::new();
    for key in [
        "site_title",
        "site_tagline",
        "permalink_style",
        "posts_per_page",
        "visual_form_notify_email",
        "visual_form_webhook_url",
    ] {
        if let Ok(val) = settings::get_raw(pool, key).await
            && !val.is_empty()
        {
            cfg.insert(key.to_string(), val);
        }
    }
    let reading = settings::reading(pool).await?;
    let front_page_slug = match reading.front_page_id {
        Some(id) => content::find_by_id(pool, id)
            .await?
            .map(|p| p.slug)
            .unwrap_or_default(),
        None => String::new(),
    };
    let posts_page_slug = match reading.posts_page_id {
        Some(id) => content::find_by_id(pool, id)
            .await?
            .map(|p| p.slug)
            .unwrap_or_default(),
        None => String::new(),
    };

    let mut custom_types = Vec::new();
    for pt in types::list_types(pool).await? {
        let fields = types::fields_for(pool, &pt.slug, None)
            .await?
            .into_iter()
            .map(|f| (f.key, f.label))
            .collect();
        custom_types.push(KitPostType {
            slug: pt.slug,
            label: pt.label,
            public: pt.public,
            fields,
        });
    }
    let taxonomies = types::list_taxonomies(pool)
        .await?
        .into_iter()
        .map(|t| KitTaxonomy {
            slug: t.slug,
            label: t.label,
        })
        .collect();

    let term_rows = sqlx::query_as::<_, (String, String, String)>(
        "SELECT taxonomy, name, slug FROM terms ORDER BY id",
    )
    .fetch_all(pool)
    .await?;
    let terms: Vec<KitTerm> = term_rows
        .into_iter()
        .map(|(taxonomy, name, slug)| KitTerm {
            taxonomy,
            name,
            slug,
        })
        .collect();

    let all_media = media::list(pool).await?;
    let mut media_by_id = HashMap::new();
    let mut kit_media = Vec::new();
    for item in &all_media {
        media_by_id.insert(item.id, item.rel_path.clone());
        kit_media.push(KitMedia {
            stored_path: item.rel_path.clone(),
            original_name: item.original_name.clone(),
            mime: item.mime.clone(),
            size: item.bytes,
            alt: item.alt.clone(),
        });
    }

    let post_ids: Vec<i64> =
        sqlx::query_scalar("SELECT id FROM posts WHERE status != 'trash' ORDER BY id")
            .fetch_all(pool)
            .await?;
    let mut posts = Vec::new();
    for pid in post_ids {
        let Some(p) = content::find_by_id(pool, pid).await? else {
            continue;
        };
        let featured_stored_path = p
            .featured_media_id
            .and_then(|mid| media_by_id.get(&mid).cloned())
            .unwrap_or_default();
        let mut fields = BTreeMap::new();
        if !matches!(p.post_type.as_str(), "post" | "page") {
            for f in types::fields_for(pool, &p.post_type, Some(p.id)).await? {
                if !f.value.is_empty() {
                    fields.insert(f.key, f.value);
                }
            }
        }
        let post_terms = sqlx::query_as::<_, (String, String)>(
            "SELECT t.taxonomy, t.slug FROM post_terms pt JOIN terms t ON t.id = pt.term_id WHERE pt.post_id = $1",
        )
        .bind(p.id)
        .fetch_all(pool)
        .await?;
        let seo_meta = seo::load(pool, p.id).await?;
        let visual_document: Option<String> =
            sqlx::query_scalar("SELECT document FROM visual_documents WHERE post_id = $1")
                .bind(p.id)
                .fetch_optional(pool)
                .await?;
        posts.push(KitPost {
            post_type: p.post_type,
            status: p.status,
            title: p.title,
            slug: p.slug,
            body_markdown: p.body_markdown,
            excerpt: p.excerpt,
            featured_stored_path,
            menu_order: p.menu_order,
            sticky: p.sticky,
            comments_open: p.comments_open,
            published_at: p.published_at,
            fields,
            terms: post_terms,
            seo: seo_meta,
            visual_document,
        });
    }

    let tpl_rows = visual::list_templates_full(pool).await?;
    let mut tpl_name_by_id = HashMap::new();
    let mut visual_templates = Vec::new();
    for (tid, name, kind, document) in tpl_rows {
        tpl_name_by_id.insert(tid, name.clone());
        visual_templates.push(KitTemplate {
            name,
            kind,
            document,
        });
    }
    let visual_assignments = visual::list_assignments(pool)
        .await?
        .into_iter()
        .filter_map(|(loc, tid, fallback)| {
            let name = tpl_name_by_id
                .get(&tid)
                .cloned()
                .filter(|s| !s.is_empty())
                .unwrap_or(fallback);
            if name.is_empty() {
                None
            } else {
                Some(KitAssignment {
                    location: loc,
                    template_name: name,
                })
            }
        })
        .collect();

    let kit_redirects = redirects::list(pool)
        .await?
        .into_iter()
        .map(|r| KitRedirect {
            source_path: r.source_path,
            target_url: r.target_url,
            status_code: r.status_code,
        })
        .collect();

    let manifest = KitManifest {
        version: 1,
        settings: cfg,
        front_page_slug,
        posts_page_slug,
        custom_types,
        taxonomies,
        terms,
        media: kit_media,
        posts,
        visual_templates,
        visual_assignments,
        redirects: kit_redirects,
    };

    let manifest_bytes = serde_json::to_vec_pretty(&manifest)
        .map_err(|e| AppError::Template(format!("kit manifest: {e}")))?;
    let mut buf = Cursor::new(Vec::new());
    {
        let mut zip = ZipWriter::new(&mut buf);
        let opts = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file("manifest.json", opts)
            .map_err(|e| AppError::Template(format!("zip write: {e}")))?;
        zip.write_all(&manifest_bytes)
            .map_err(|e| AppError::Template(format!("zip write: {e}")))?;

        let uploads_root = data_dir.join("uploads");
        for item in &all_media {
            if !safe_rel_path(&item.rel_path) {
                continue;
            }
            let full = uploads_root.join(&item.rel_path);
            if let Ok(bytes) = tokio::fs::read(&full).await {
                let entry_name = format!("uploads/{}", item.rel_path.replace('\\', "/"));
                zip.start_file(&entry_name, opts)
                    .map_err(|e| AppError::Template(format!("zip write: {e}")))?;
                zip.write_all(&bytes)
                    .map_err(|e| AppError::Template(format!("zip write: {e}")))?;
            }
        }
        zip.finish()
            .map_err(|e| AppError::Template(format!("zip finish: {e}")))?;
    }
    Ok(buf.into_inner())
}

fn safe_rel_path(rel: &str) -> bool {
    if rel.is_empty() || rel.starts_with('/') || rel.starts_with('\\') || rel.contains(':') {
        return false;
    }
    !rel.split(['/', '\\'])
        .any(|seg| seg.is_empty() || seg == "." || seg == "..")
}

pub async fn import_kit(
    pool: &Pool,
    data_dir: &Path,
    author_id: i64,
    bytes: &[u8],
) -> Result<KitSummary, AppError> {
    if bytes.len() > MAX_KIT_BYTES {
        return Err(AppError::Invalid("Site kit exceeds 50 MB limit.".into()));
    }
    let mut archive = ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| AppError::Invalid("Upload a valid .rpkit (.zip) archive.".into()))?;

    let manifest_raw = {
        let mut entry = archive
            .by_name("manifest.json")
            .map_err(|_| AppError::Invalid("Kit archive is missing manifest.json.".into()))?;
        if entry.size() > MAX_ENTRY_BYTES {
            return Err(AppError::Invalid("manifest.json is too large.".into()));
        }
        let mut raw = String::new();
        entry
            .read_to_string(&mut raw)
            .map_err(|_| AppError::Invalid("Could not read manifest.json.".into()))?;
        raw
    };
    let manifest: KitManifest = serde_json::from_str(&manifest_raw)
        .map_err(|_| AppError::Invalid("manifest.json is not valid RustPress kit JSON.".into()))?;
    if manifest.version != 1 {
        return Err(AppError::Invalid("Unsupported site kit version.".into()));
    }

    // Extract bundled upload files safely before inserting DB rows
    let mut extracted_files: HashMap<String, Vec<u8>> = HashMap::new();
    for i in 0..archive.len() {
        let mut file = archive
            .by_index(i)
            .map_err(|_| AppError::Invalid("Corrupt zip entry.".into()))?;
        let name = file
            .name()
            .map_err(|_| AppError::Invalid("Invalid zip entry path.".into()))?
            .replace('\\', "/");
        let Some(rel) = name.strip_prefix("uploads/") else {
            continue;
        };
        if !safe_rel_path(rel) || file.is_dir() || file.size() > MAX_ENTRY_BYTES {
            continue;
        }
        let mut data = Vec::with_capacity(file.size() as usize);
        file.read_to_end(&mut data)
            .map_err(|_| AppError::Invalid("Could not extract upload from kit.".into()))?;
        extracted_files.insert(rel.to_string(), data);
    }

    let now = crate::auth::now_rfc3339()?;
    let mut media_id_by_path: HashMap<String, i64> = HashMap::new();
    for existing in media::list(pool).await? {
        media_id_by_path.insert(existing.rel_path, existing.id);
    }
    let mut imported_media = 0usize;
    let uploads_root = data_dir.join("uploads");
    for m in &manifest.media {
        if !safe_rel_path(&m.stored_path) {
            continue;
        }
        if let Some(data) = extracted_files.get(&m.stored_path) {
            let dest = uploads_root.join(&m.stored_path);
            if let Some(parent) = dest.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&dest, data).await?;
        }
        if !media_id_by_path.contains_key(&m.stored_path) {
            let filename = Path::new(&m.stored_path)
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or(&m.original_name);
            sqlx::query(
                "INSERT INTO media (owner_id, filename, original_name, mime, bytes, rel_path, alt, created_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)",
            )
            .bind(author_id)
            .bind(filename)
            .bind(&m.original_name)
            .bind(&m.mime)
            .bind(m.size)
            .bind(&m.stored_path)
            .bind(&m.alt)
            .bind(&now)
            .execute(pool)
            .await?;
            let id: i64 = sqlx::query_scalar("SELECT MAX(id) FROM media")
                .fetch_one(pool)
                .await?;
            media_id_by_path.insert(m.stored_path.clone(), id);
            imported_media += 1;
        }
    }

    // Settings
    for (k, v) in &manifest.settings {
        if matches!(
            k.as_str(),
            "site_title"
                | "site_tagline"
                | "permalink_style"
                | "posts_per_page"
                | "visual_form_notify_email"
                | "visual_form_webhook_url"
        ) {
            settings::put_raw(pool, k, v).await?;
        }
    }

    // Custom Post Types & Fields
    let mut imported_types = 0usize;
    for pt in &manifest.custom_types {
        if types::register_type(pool, &pt.slug, &pt.label, pt.public)
            .await
            .is_ok()
        {
            imported_types += 1;
        }
        for (fkey, flabel) in &pt.fields {
            let _ = types::add_field(pool, &pt.slug, fkey, flabel).await;
        }
    }
    for tax in &manifest.taxonomies {
        let _ = types::register_taxonomy(pool, &tax.slug, &tax.label).await;
    }

    // Terms
    for t in &manifest.terms {
        let _ = sqlx::query(
            "INSERT INTO terms (taxonomy, name, slug) VALUES ($1, $2, $3) ON CONFLICT DO NOTHING",
        )
        .bind(&t.taxonomy)
        .bind(&t.name)
        .bind(&t.slug)
        .execute(pool)
        .await;
    }

    // Posts, Pages, CPT entries
    let mut imported_posts = 0usize;
    let mut post_id_by_slug: HashMap<(String, String), i64> = HashMap::new();
    for p in &manifest.posts {
        let featured_id = if p.featured_stored_path.is_empty() {
            None
        } else {
            media_id_by_path.get(&p.featured_stored_path).copied()
        };
        let existing_id: Option<i64> =
            sqlx::query_scalar("SELECT id FROM posts WHERE post_type = $1 AND slug = $2 LIMIT 1")
                .bind(&p.post_type)
                .bind(&p.slug)
                .fetch_optional(pool)
                .await?;
        let pid = if let Some(id) = existing_id {
            sqlx::query(
                "UPDATE posts SET status = $1, title = $2, body_markdown = $3, excerpt = $4,
                 featured_media_id = $5, menu_order = $6, sticky = $7, comments_open = $8, updated_at = $9
                 WHERE id = $10",
            )
            .bind(&p.status)
            .bind(&p.title)
            .bind(&p.body_markdown)
            .bind(&p.excerpt)
            .bind(featured_id)
            .bind(p.menu_order)
            .bind(if p.sticky { 1i64 } else { 0i64 })
            .bind(if p.comments_open { 1i64 } else { 0i64 })
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
            id
        } else {
            let pub_at = p.published_at.as_deref().unwrap_or(&now);
            sqlx::query(
                "INSERT INTO posts (author_id, post_type, status, title, slug, body_markdown, excerpt,
                 featured_media_id, menu_order, sticky, comments_open, published_at, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
            )
            .bind(author_id)
            .bind(&p.post_type)
            .bind(&p.status)
            .bind(&p.title)
            .bind(&p.slug)
            .bind(&p.body_markdown)
            .bind(&p.excerpt)
            .bind(featured_id)
            .bind(p.menu_order)
            .bind(if p.sticky { 1i64 } else { 0i64 })
            .bind(if p.comments_open { 1i64 } else { 0i64 })
            .bind(pub_at)
            .bind(&now)
            .bind(&now)
            .execute(pool)
            .await?;
            sqlx::query_scalar("SELECT MAX(id) FROM posts")
                .fetch_one(pool)
                .await?
        };
        post_id_by_slug.insert((p.post_type.clone(), p.slug.clone()), pid);
        imported_posts += 1;

        for (k, v) in &p.fields {
            types::save_meta(pool, pid, k, v).await?;
        }
        for (tax, tslug) in &p.terms {
            if let Some(tid) = sqlx::query_scalar::<_, i64>(
                "SELECT id FROM terms WHERE taxonomy = $1 AND slug = $2 LIMIT 1",
            )
            .bind(tax)
            .bind(tslug)
            .fetch_optional(pool)
            .await?
            {
                let _ = sqlx::query(
                    "INSERT INTO post_terms (post_id, term_id) VALUES ($1, $2) ON CONFLICT DO NOTHING",
                )
                .bind(pid)
                .bind(tid)
                .execute(pool)
                .await;
            }
        }
        if !p.seo.title.is_empty()
            || !p.seo.description.is_empty()
            || !p.seo.og_image.is_empty()
            || p.seo.noindex
        {
            seo::save(pool, pid, &p.seo).await?;
        }
        if let Some(raw_doc) = &p.visual_document {
            visual::save_document(pool, pid, raw_doc).await?;
        }
    }

    // Restore reading front/posts page pointers
    if !manifest.front_page_slug.is_empty()
        && let Some(fid) = post_id_by_slug.get(&("page".into(), manifest.front_page_slug.clone()))
    {
        settings::put_raw(pool, "front_page_id", &fid.to_string()).await?;
    }
    if !manifest.posts_page_slug.is_empty()
        && let Some(pid) = post_id_by_slug.get(&("page".into(), manifest.posts_page_slug.clone()))
    {
        settings::put_raw(pool, "posts_page_id", &pid.to_string()).await?;
    }

    // Visual templates & assignments
    let mut tpl_ids: HashMap<String, i64> = HashMap::new();
    let mut imported_templates = 0usize;
    for tpl in &manifest.visual_templates {
        let tid = visual::save_template(pool, &tpl.name, &tpl.kind, &tpl.document).await?;
        tpl_ids.insert(tpl.name.clone(), tid);
        imported_templates += 1;
    }
    for assign in &manifest.visual_assignments {
        if let Some(&tid) = tpl_ids.get(&assign.template_name) {
            let _ = visual::assign(pool, &assign.location, tid).await;
        }
    }
    if imported_templates > 0 || manifest.posts.iter().any(|p| p.visual_document.is_some()) {
        let _ = sqlx::query("UPDATE plugins SET enabled = 1 WHERE id = $1")
            .bind(visual::PLUGIN_ID)
            .execute(pool)
            .await;
    }

    // Redirects
    let mut imported_redirects = 0usize;
    for r in &manifest.redirects {
        if redirects::create(pool, &r.source_path, &r.target_url, r.status_code)
            .await
            .is_ok()
        {
            imported_redirects += 1;
        }
    }

    Ok(KitSummary {
        post_types: imported_types,
        posts: imported_posts,
        templates: imported_templates,
        media: imported_media,
        redirects: imported_redirects,
    })
}
