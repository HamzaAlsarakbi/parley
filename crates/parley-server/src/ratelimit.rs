use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub struct RateLimiter {
    buckets: Mutex<HashMap<String, (u32, Instant)>>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl RateLimiter {
    pub fn new() -> Self {
        Self {
            buckets: Mutex::new(HashMap::new()),
        }
    }

    pub fn check(&self, key: &str, max_requests: u32, window: Duration) -> bool {
        let mut map = self.buckets.lock().unwrap_or_else(|e| e.into_inner());
        let now = Instant::now();
        if map.len() > 8192 {
            map.retain(|_, (_, reset)| *reset > now);
        }
        let entry = map
            .entry(key.to_string())
            .or_insert_with(|| (0, now + window));
        if now >= entry.1 {
            *entry = (1, now + window);
            return true;
        }
        if entry.0 >= max_requests {
            return false;
        }
        entry.0 += 1;
        true
    }

    pub fn check_message(&self, user_id: &str) -> bool {
        self.check(&format!("msg:{user_id}"), 60, Duration::from_secs(60))
    }

    pub fn check_thread_registration(&self, user_id: &str) -> bool {
        self.check(
            &format!("thread_reg:{user_id}"),
            30,
            Duration::from_secs(60),
        )
    }

    pub fn check_sharing(&self, user_id: &str) -> bool {
        self.check(&format!("share:{user_id}"), 30, Duration::from_secs(60))
    }

    pub fn check_reset(&self, ip: &str) -> bool {
        self.check(&format!("reset:{ip}"), 20, Duration::from_secs(60))
    }
}
