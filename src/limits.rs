use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Default)]
pub struct RateLimits {
    inner: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl RateLimits {
    pub fn allow(&self, bucket: &str, key: &str, max: usize, window: Duration) -> bool {
        let now = Instant::now();
        let mut map = self.inner.lock().expect("rate limit lock");
        let slot = format!("{bucket}:{key}");
        let entries = map.entry(slot).or_default();
        entries.retain(|when| now.duration_since(*when) < window);
        if entries.len() >= max {
            return false;
        }
        entries.push(now);
        true
    }
}

pub const LOGIN_MAX: usize = 8;
pub const COMMENT_MAX: usize = 6;
pub const WINDOW: Duration = Duration::from_secs(5 * 60);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_after_max_hits() {
        let limits = RateLimits::default();
        for _ in 0..3 {
            assert!(limits.allow("login", "1.1.1.1", 3, Duration::from_secs(60)));
        }
        assert!(!limits.allow("login", "1.1.1.1", 3, Duration::from_secs(60)));
        assert!(limits.allow("login", "8.8.8.8", 3, Duration::from_secs(60)));
    }
}
