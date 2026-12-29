use serde::{Deserialize, Serialize};

use crate::auth;
use crate::db::Pool;
use crate::error::AppError;
use crate::settings;

const KEY: &str = "activity_log";
const MAX_ENTRIES: usize = 200;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub at: String,
    pub actor: String,
    pub action: String,
    pub details: String,
}

pub async fn record(pool: &Pool, actor: &str, action: &str, details: &str) {
    let Ok(raw_at) = auth::now_rfc3339() else {
        return;
    };
    let at = match raw_at.find('.') {
        Some(dot) => format!("{}Z", &raw_at[..dot]),
        None => raw_at,
    };
    let mut entries = list(pool).await.unwrap_or_default();
    entries.insert(
        0,
        Entry {
            at,
            actor: actor.chars().take(60).collect(),
            action: action.chars().take(60).collect(),
            details: details.chars().take(240).collect(),
        },
    );
    entries.truncate(MAX_ENTRIES);
    if let Ok(json) = serde_json::to_string(&entries) {
        let _ = settings::put_raw(pool, KEY, &json).await;
    }
}

pub async fn list(pool: &Pool) -> Result<Vec<Entry>, AppError> {
    let raw = settings::get_raw(pool, KEY).await?;
    if raw.is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_str::<Vec<Entry>>(&raw).unwrap_or_default())
}
