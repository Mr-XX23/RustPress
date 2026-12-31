use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sqlx::any::AnyPoolOptions;
use sqlx::{AssertSqlSafe, Row};

use crate::db::{Pool, sqlite_url};
use crate::error::AppError;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct SavedDbConfig {
    pub engine: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub saved_at: String,
}

#[derive(Clone, Debug)]
pub struct MigrationReport {
    pub target_engine: &'static str,
    pub tables_copied: usize,
    pub rows_copied: usize,
    pub config_saved: bool,
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("db.json")
}

pub fn prev_config_path(data_dir: &Path) -> PathBuf {
    data_dir.join("db.prev.json")
}

pub fn load_saved_config(data_dir: &Path) -> Option<SavedDbConfig> {
    let raw = std::fs::read_to_string(config_path(data_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn load_prev_config(data_dir: &Path) -> Option<SavedDbConfig> {
    let raw = std::fs::read_to_string(prev_config_path(data_dir)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn save_config(data_dir: &Path, cfg: &SavedDbConfig) -> Result<(), AppError> {
    std::fs::create_dir_all(data_dir)?;
    let body = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::Config(format!("db config serialize: {e}")))?;
    std::fs::write(config_path(data_dir), body)?;
    Ok(())
}

pub fn save_prev_config(data_dir: &Path, cfg: &SavedDbConfig) -> Result<(), AppError> {
    std::fs::create_dir_all(data_dir)?;
    let body = serde_json::to_string_pretty(cfg)
        .map_err(|e| AppError::Config(format!("prev db config serialize: {e}")))?;
    std::fs::write(prev_config_path(data_dir), body)?;
    Ok(())
}

pub fn current_active_config(data_dir: &Path) -> SavedDbConfig {
    let now = crate::auth::now_rfc3339().unwrap_or_default();
    if crate::db::is_postgres() {
        let url = std::env::var("RUSTPRESS_DATABASE")
            .ok()
            .filter(|v| v.starts_with("postgres://") || v.starts_with("postgresql://"))
            .or_else(|| {
                load_saved_config(data_dir)
                    .filter(|s| s.engine == "postgres" && !s.url.trim().is_empty())
                    .map(|s| s.url)
            })
            .unwrap_or_default();
        SavedDbConfig {
            engine: "postgres".into(),
            url,
            path: String::new(),
            saved_at: now,
        }
    } else {
        let path = load_saved_config(data_dir)
            .filter(|s| s.engine == "sqlite" && !s.path.trim().is_empty())
            .map(|s| s.path)
            .unwrap_or_else(|| data_dir.join("rustpress.db").to_string_lossy().to_string());
        SavedDbConfig {
            engine: "sqlite".into(),
            url: String::new(),
            path,
            saved_at: now,
        }
    }
}

pub fn describe_config(cfg: &SavedDbConfig, data_dir: &Path) -> String {
    if cfg.engine == "postgres" {
        if cfg.url.trim().is_empty() {
            "PostgreSQL".into()
        } else {
            format!("PostgreSQL ({})", mask_postgres_url(&cfg.url))
        }
    } else {
        let p = if cfg.path.trim().is_empty() {
            data_dir.join("rustpress.db").to_string_lossy().to_string()
        } else {
            cfg.path.clone()
        };
        format!("SQLite ({p})")
    }
}

pub fn revert_target(data_dir: &Path) -> Option<SavedDbConfig> {
    if let Some(prev) = load_prev_config(data_dir) {
        return Some(prev);
    }
    let is_pg = crate::db::is_postgres();
    if is_pg {
        let default_sqlite = data_dir.join("rustpress.db");
        if default_sqlite.exists() {
            return Some(SavedDbConfig {
                engine: "sqlite".into(),
                url: String::new(),
                path: default_sqlite.to_string_lossy().to_string(),
                saved_at: String::new(),
            });
        }
    }
    if let Some(saved) = load_saved_config(data_dir) {
        let pending_mismatch =
            (saved.engine == "postgres" && !is_pg) || (saved.engine == "sqlite" && is_pg);
        if pending_mismatch {
            return Some(current_active_config(data_dir));
        }
    }
    None
}

pub async fn revert_to_previous(data_dir: &Path) -> Result<SavedDbConfig, AppError> {
    let target = revert_target(data_dir).ok_or_else(|| {
        AppError::Invalid("No previous database configuration or backup file is available.".into())
    })?;

    if target.engine == "postgres" {
        let pool = connect_postgres(&target.url).await?;
        pool.close().await;
    } else {
        let path = if target.path.trim().is_empty() {
            data_dir.join("rustpress.db")
        } else {
            PathBuf::from(target.path.trim())
        };
        if !path.exists() {
            return Err(AppError::Invalid(format!(
                "Backup SQLite file ({}) no longer exists on disk.",
                path.display()
            )));
        }
        let pool = connect_sqlite_file(&path).await?;
        pool.close().await;
    }

    let current_saved = load_saved_config(data_dir);
    let now = crate::auth::now_rfc3339().unwrap_or_default();
    let is_pg = crate::db::is_postgres();
    let reverting_pending_only =
        (target.engine == "sqlite" && !is_pg) || (target.engine == "postgres" && is_pg);

    if reverting_pending_only {
        if target.engine == "sqlite" {
            let _ = std::fs::remove_file(config_path(data_dir));
        } else {
            save_config(data_dir, &target)?;
        }
        let _ = std::fs::remove_file(prev_config_path(data_dir));
    } else {
        if let Some(mut cur) = current_saved {
            cur.saved_at = now.clone();
            let _ = save_prev_config(data_dir, &cur);
        } else {
            let _ = save_prev_config(data_dir, &current_active_config(data_dir));
        }
        let mut next = target.clone();
        next.saved_at = now;
        save_config(data_dir, &next)?;
    }

    Ok(target)
}

pub fn fallback_on_boot_failure(data_dir: &Path) -> Option<String> {
    if !config_path(data_dir).exists() {
        return None;
    }
    if let Some(prev) = load_prev_config(data_dir) {
        let label = describe_config(&prev, data_dir);
        let _ = save_config(data_dir, &prev);
        let _ = std::fs::remove_file(prev_config_path(data_dir));
        return Some(label);
    }
    let _ = std::fs::remove_file(config_path(data_dir));
    Some(format!(
        "default SQLite ({})",
        data_dir.join("rustpress.db").display()
    ))
}

pub fn mask_postgres_url(url: &str) -> String {
    let Some(scheme_end) = url.find("://") else {
        return url.to_string();
    };
    let rest = &url[scheme_end + 3..];
    let Some(at_pos) = rest.find('@') else {
        return url.to_string();
    };
    let creds = &rest[..at_pos];
    let after = &rest[at_pos..];
    let user = creds.split(':').next().unwrap_or("user");
    format!("{}://{}:****{}", &url[..scheme_end], user, after)
}

pub async fn connect_postgres(url: &str) -> Result<Pool, AppError> {
    let trimmed = url.trim();
    if !trimmed.starts_with("postgres://") && !trimmed.starts_with("postgresql://") {
        return Err(AppError::Invalid(
            "PostgreSQL URL must start with postgres:// or postgresql://".into(),
        ));
    }
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(trimmed)
        .await
        .map_err(|e| AppError::Invalid(format!("Could not connect to PostgreSQL: {e}")))?;
    sqlx::query_scalar::<_, i64>("SELECT 1")
        .fetch_one(&pool)
        .await
        .map_err(|e| AppError::Invalid(format!("PostgreSQL health check failed: {e}")))?;
    Ok(pool)
}

pub async fn connect_sqlite_file(path: &Path) -> Result<Pool, AppError> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }
    sqlx::any::install_default_drivers();
    let pool = AnyPoolOptions::new()
        .max_connections(4)
        .connect(&sqlite_url(path)?)
        .await
        .map_err(|e| AppError::Invalid(format!("Could not open SQLite database: {e}")))?;
    Ok(pool)
}

pub async fn initialize_postgres(url: &str) -> Result<Pool, AppError> {
    let pool = connect_postgres(url).await?;
    sqlx::migrate!("./migrations_pg")
        .run(&pool)
        .await
        .map_err(|e| AppError::Invalid(format!("PostgreSQL migration failed: {e}")))?;
    crate::visual::sync_plugin_meta(&pool).await?;
    Ok(pool)
}

pub async fn initialize_sqlite(path: &Path) -> Result<Pool, AppError> {
    let pool = connect_sqlite_file(path).await?;
    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::Invalid(format!("SQLite migration failed: {e}")))?;
    crate::visual::sync_plugin_meta(&pool).await?;
    Ok(pool)
}

#[derive(Clone, Copy)]
enum ColKind {
    Int,
    OptInt,
    Text,
    OptText,
}

struct TableSpec {
    name: &'static str,
    serial_id: bool,
    self_parent_col: Option<&'static str>,
    cols: &'static [(&'static str, ColKind)],
}

const TABLES: &[TableSpec] = &[
    TableSpec {
        name: "settings",
        serial_id: false,
        self_parent_col: None,
        cols: &[("key", ColKind::Text), ("value", ColKind::Text)],
    },
    TableSpec {
        name: "users",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("login", ColKind::Text),
            ("email", ColKind::Text),
            ("password_hash", ColKind::Text),
            ("display_name", ColKind::Text),
            ("role", ColKind::Text),
            ("created_at", ColKind::Text),
            ("totp_secret", ColKind::OptText),
            ("totp_enabled", ColKind::Int),
        ],
    },
    TableSpec {
        name: "sessions",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Text),
            ("user_id", ColKind::Int),
            ("csrf_token", ColKind::Text),
            ("expires_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "login_challenges",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Text),
            ("user_id", ColKind::Int),
            ("expires_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "password_resets",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("user_id", ColKind::Int),
            ("token_hash", ColKind::Text),
            ("expires_at", ColKind::Text),
            ("used_at", ColKind::OptText),
        ],
    },
    TableSpec {
        name: "application_passwords",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("user_id", ColKind::Int),
            ("name", ColKind::Text),
            ("password_hash", ColKind::Text),
            ("created_at", ColKind::Text),
            ("last_used_at", ColKind::OptText),
        ],
    },
    TableSpec {
        name: "taxonomies",
        serial_id: false,
        self_parent_col: None,
        cols: &[("slug", ColKind::Text), ("label", ColKind::Text)],
    },
    TableSpec {
        name: "terms",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("taxonomy", ColKind::Text),
            ("name", ColKind::Text),
            ("slug", ColKind::Text),
        ],
    },
    TableSpec {
        name: "post_types",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("slug", ColKind::Text),
            ("label", ColKind::Text),
            ("public", ColKind::Int),
        ],
    },
    TableSpec {
        name: "post_type_fields",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("type_slug", ColKind::Text),
            ("key", ColKind::Text),
            ("label", ColKind::Text),
        ],
    },
    TableSpec {
        name: "media",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("owner_id", ColKind::Int),
            ("filename", ColKind::Text),
            ("original_name", ColKind::Text),
            ("mime", ColKind::Text),
            ("bytes", ColKind::Int),
            ("rel_path", ColKind::Text),
            ("alt", ColKind::Text),
            ("created_at", ColKind::Text),
            ("width", ColKind::OptInt),
            ("height", ColKind::OptInt),
        ],
    },
    TableSpec {
        name: "posts",
        serial_id: true,
        self_parent_col: Some("parent_id"),
        cols: &[
            ("id", ColKind::Int),
            ("author_id", ColKind::Int),
            ("post_type", ColKind::Text),
            ("status", ColKind::Text),
            ("title", ColKind::Text),
            ("slug", ColKind::Text),
            ("body_markdown", ColKind::Text),
            ("excerpt", ColKind::Text),
            ("published_at", ColKind::OptText),
            ("created_at", ColKind::Text),
            ("updated_at", ColKind::Text),
            ("scheduled_at", ColKind::OptText),
            ("featured_media_id", ColKind::OptInt),
            ("parent_id", ColKind::OptInt),
            ("menu_order", ColKind::Int),
            ("sticky", ColKind::Int),
            ("comments_open", ColKind::Int),
            ("password_hash", ColKind::OptText),
            ("status_before_trash", ColKind::OptText),
        ],
    },
    TableSpec {
        name: "post_terms",
        serial_id: false,
        self_parent_col: None,
        cols: &[("post_id", ColKind::Int), ("term_id", ColKind::Int)],
    },
    TableSpec {
        name: "post_meta",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("post_id", ColKind::Int),
            ("key", ColKind::Text),
            ("value", ColKind::Text),
        ],
    },
    TableSpec {
        name: "post_seo",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("post_id", ColKind::Int),
            ("seo_title", ColKind::Text),
            ("seo_description", ColKind::Text),
            ("seo_og_image", ColKind::Text),
            ("seo_noindex", ColKind::Int),
        ],
    },
    TableSpec {
        name: "revisions",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("post_id", ColKind::Int),
            ("author_id", ColKind::Int),
            ("title", ColKind::Text),
            ("body_markdown", ColKind::Text),
            ("created_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "comments",
        serial_id: true,
        self_parent_col: Some("parent_id"),
        cols: &[
            ("id", ColKind::Int),
            ("post_id", ColKind::Int),
            ("author_name", ColKind::Text),
            ("author_email", ColKind::Text),
            ("body", ColKind::Text),
            ("status", ColKind::Text),
            ("created_at", ColKind::Text),
            ("parent_id", ColKind::OptInt),
        ],
    },
    TableSpec {
        name: "menus",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("name", ColKind::Text),
            ("slug", ColKind::Text),
        ],
    },
    TableSpec {
        name: "menu_items",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("menu_id", ColKind::Int),
            ("parent_id", ColKind::OptInt),
            ("label", ColKind::Text),
            ("url", ColKind::OptText),
            ("post_id", ColKind::OptInt),
            ("position", ColKind::Int),
        ],
    },
    TableSpec {
        name: "jobs",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("kind", ColKind::Text),
            ("payload", ColKind::Text),
            ("run_at", ColKind::Text),
            ("status", ColKind::Text),
            ("attempts", ColKind::Int),
        ],
    },
    TableSpec {
        name: "plugins",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Text),
            ("name", ColKind::Text),
            ("version", ColKind::Text),
            ("wasm_path", ColKind::Text),
            ("enabled", ColKind::Int),
            ("installed_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "visual_documents",
        serial_id: false,
        self_parent_col: None,
        cols: &[
            ("post_id", ColKind::Int),
            ("document", ColKind::Text),
            ("updated_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "visual_templates",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("name", ColKind::Text),
            ("kind", ColKind::Text),
            ("document", ColKind::Text),
            ("created_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "visual_assignments",
        serial_id: false,
        self_parent_col: None,
        cols: &[("location", ColKind::Text), ("template_id", ColKind::Int)],
    },
    TableSpec {
        name: "visual_form_entries",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("post_id", ColKind::OptInt),
            ("payload", ColKind::Text),
            ("created_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "visual_pledges",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("post_id", ColKind::Int),
            ("donor_name", ColKind::Text),
            ("donor_email", ColKind::Text),
            ("amount_cents", ColKind::Int),
            ("currency", ColKind::Text),
            ("status", ColKind::Text),
            ("note", ColKind::Text),
            ("created_at", ColKind::Text),
        ],
    },
    TableSpec {
        name: "redirects",
        serial_id: true,
        self_parent_col: None,
        cols: &[
            ("id", ColKind::Int),
            ("source_path", ColKind::Text),
            ("target_url", ColKind::Text),
            ("status_code", ColKind::Int),
            ("hits", ColKind::Int),
            ("created_at", ColKind::Text),
        ],
    },
];

pub async fn total_rows(pool: &Pool) -> Result<usize, AppError> {
    let mut sum = 0usize;
    for spec in TABLES {
        let sql = AssertSqlSafe(format!("SELECT COUNT(*) FROM {}", spec.name));
        let count: i64 = sqlx::query_scalar(sql).fetch_one(pool).await.unwrap_or(0);
        sum += count.max(0) as usize;
    }
    Ok(sum)
}

pub async fn copy_all_tables(
    src: &Pool,
    dst: &Pool,
    dst_is_postgres: bool,
) -> Result<(usize, usize), AppError> {
    // Clear destination tables in reverse FK order before copying
    for spec in TABLES.iter().rev() {
        let del_sql = AssertSqlSafe(format!("DELETE FROM {}", spec.name));
        sqlx::query(del_sql)
            .execute(dst)
            .await
            .map_err(|e| AppError::Invalid(format!("Could not clear {}: {e}", spec.name)))?;
    }

    let mut total_copied = 0usize;
    for spec in TABLES {
        let col_list = spec
            .cols
            .iter()
            .map(|(c, _)| *c)
            .collect::<Vec<_>>()
            .join(", ");
        let placeholders = (1..=spec.cols.len())
            .map(|i| format!("${i}"))
            .collect::<Vec<_>>()
            .join(", ");
        let select_sql = AssertSqlSafe(format!("SELECT {col_list} FROM {}", spec.name));
        let insert_sql = format!(
            "INSERT INTO {} ({col_list}) VALUES ({placeholders})",
            spec.name
        );

        let rows = sqlx::query(select_sql).fetch_all(src).await?;
        let mut deferred_parents: Vec<(i64, i64)> = Vec::new();

        for row in &rows {
            let mut q = sqlx::query(AssertSqlSafe(insert_sql.clone()));
            let mut row_id: Option<i64> = None;
            for (idx, (col_name, kind)) in spec.cols.iter().enumerate() {
                if *col_name == "id" {
                    row_id = row.try_get::<i64, _>(idx).ok();
                }
                if spec.self_parent_col == Some(*col_name) {
                    let parent_val: Option<i64> = row.try_get(idx).ok().flatten();
                    if let (Some(id), Some(pid)) = (row_id, parent_val) {
                        deferred_parents.push((id, pid));
                    }
                    q = q.bind(Option::<i64>::None);
                    continue;
                }
                q = match kind {
                    ColKind::Int => {
                        let v: i64 = row.try_get(idx).unwrap_or(0);
                        q.bind(v)
                    }
                    ColKind::OptInt => {
                        let v: Option<i64> = row.try_get(idx).ok().flatten();
                        q.bind(v)
                    }
                    ColKind::Text => {
                        let v: String = row.try_get(idx).unwrap_or_default();
                        q.bind(v)
                    }
                    ColKind::OptText => {
                        let v: Option<String> = row.try_get(idx).ok().flatten();
                        q.bind(v)
                    }
                };
            }
            q.execute(dst).await.map_err(|e| {
                AppError::Invalid(format!("Failed copying row into {}: {e}", spec.name))
            })?;
            total_copied += 1;
        }

        if let Some(parent_col) = spec.self_parent_col {
            let upd = format!("UPDATE {} SET {parent_col} = $1 WHERE id = $2", spec.name);
            for (id, pid) in deferred_parents {
                sqlx::query(AssertSqlSafe(upd.clone()))
                    .bind(pid)
                    .bind(id)
                    .execute(dst)
                    .await?;
            }
        }

        if dst_is_postgres && spec.serial_id {
            let seq_sql = AssertSqlSafe(format!(
                "SELECT setval(pg_get_serial_sequence('{}', 'id'), COALESCE((SELECT MAX(id) FROM {}), 1), true)",
                spec.name, spec.name
            ));
            let _ = sqlx::query(seq_sql).execute(dst).await;
        }
    }

    crate::visual::sync_plugin_meta(dst).await?;
    Ok((TABLES.len(), total_copied))
}

pub async fn migrate_to_postgres(
    src: &Pool,
    data_dir: &Path,
    pg_url: &str,
) -> Result<MigrationReport, AppError> {
    let dst = initialize_postgres(pg_url).await?;
    let (tables_copied, rows_copied) = copy_all_tables(src, &dst, true).await?;
    dst.close().await;
    let prev = current_active_config(data_dir);
    save_prev_config(data_dir, &prev)?;
    let saved_at = crate::auth::now_rfc3339().unwrap_or_default();
    save_config(
        data_dir,
        &SavedDbConfig {
            engine: "postgres".into(),
            url: pg_url.trim().to_string(),
            path: String::new(),
            saved_at,
        },
    )?;
    Ok(MigrationReport {
        target_engine: "PostgreSQL",
        tables_copied,
        rows_copied,
        config_saved: true,
    })
}

pub async fn migrate_to_sqlite(
    src: &Pool,
    data_dir: &Path,
    sqlite_path: &Path,
) -> Result<MigrationReport, AppError> {
    let dst = initialize_sqlite(sqlite_path).await?;
    let (tables_copied, rows_copied) = copy_all_tables(src, &dst, false).await?;
    dst.close().await;
    let prev = current_active_config(data_dir);
    save_prev_config(data_dir, &prev)?;
    let saved_at = crate::auth::now_rfc3339().unwrap_or_default();
    save_config(
        data_dir,
        &SavedDbConfig {
            engine: "sqlite".into(),
            url: String::new(),
            path: sqlite_path.to_string_lossy().to_string(),
            saved_at,
        },
    )?;
    Ok(MigrationReport {
        target_engine: "SQLite",
        tables_copied,
        rows_copied,
        config_saved: true,
    })
}
