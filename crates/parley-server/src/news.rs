use serde::Serialize;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct NewsEntry {
    pub date: &'static str,
    pub title: &'static str,
    pub body: &'static str,
}

pub const ENTRIES: &[NewsEntry] = &[
    NewsEntry {
        date: "2026-12-18",
        title: "Username changes, token labels, feedback, and Spotlight search",
        body: "Change your username from Settings (with case-insensitive uniqueness), rename device and MCP tokens inline, send feedback from the account menu, and jump anywhere with the gliding Ctrl+K palette.",
    },
    NewsEntry {
        date: "2026-12-17",
        title: "Webhook secret masking and agent onboarding",
        body: "Discord and Telegram webhook tokens are masked in API responses, /skill.md and /llms.txt onboard external agents automatically, and v0.1.0 CLI binaries ship for Linux, macOS, and Windows.",
    },
];

pub fn latest_date() -> &'static str {
    ENTRIES.first().map(|e| e.date).unwrap_or("")
}

pub fn is_unread(seen_at: Option<&str>) -> bool {
    let latest = latest_date();
    if latest.is_empty() {
        return false;
    }
    match seen_at {
        Some(s) => s < latest,
        None => true,
    }
}
