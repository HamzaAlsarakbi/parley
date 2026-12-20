use crate::db::ParleyWebhookMeta;
use anyhow::{Result, bail};
use chrono::{DateTime, SecondsFormat, Utc};
use parley_core::HoldReason;
use reqwest::redirect::Policy;
use serde_json::{Map, Value, json};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use tokio::net::lookup_host;
use url::Url;

/// Checks whether a hostname belongs to Discord (including subdomains like ptb/canary).
pub fn is_discord_host(host: &str) -> bool {
    let h = host.trim().to_ascii_lowercase();
    h == "discord.com"
        || h == "discordapp.com"
        || (!h.starts_with('.') && (h.ends_with(".discord.com") || h.ends_with(".discordapp.com")))
}

/// Checks whether a webhook URL targets a Discord host.
pub fn is_discord_webhook_url(raw: &str) -> bool {
    Url::parse(raw.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_discord_host))
        .unwrap_or(false)
}

/// Checks whether a hostname is Telegram's Bot API host.
pub fn is_telegram_host(host: &str) -> bool {
    host.trim().eq_ignore_ascii_case("api.telegram.org")
}

/// Checks whether a webhook URL targets Telegram's Bot API host.
pub fn is_telegram_webhook_url(raw: &str) -> bool {
    Url::parse(raw.trim())
        .ok()
        .and_then(|u| u.host_str().map(is_telegram_host))
        .unwrap_or(false)
}

/// Checks whether a URL is a public HTTPS URL (non-localhost, non-IP literal, no whitespace/controls).
pub fn is_public_https_url(raw: &str) -> bool {
    if raw.is_empty() || raw.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return false;
    }
    let Ok(url) = Url::parse(raw) else {
        return false;
    };
    if url.scheme() != "https" || !url.username().is_empty() || url.password().is_some() {
        return false;
    }
    let Some(host) = url.host_str() else {
        return false;
    };
    let host_low = host.to_ascii_lowercase();
    !(host_low.is_empty()
        || host_low == "localhost"
        || host_low.ends_with(".localhost")
        || host_low.parse::<IpAddr>().is_ok()
        || host_low.starts_with('['))
}

/// Checks whether an IP address is disallowed for outbound webhook requests (SSRF invariant 9).
pub fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => is_blocked_v6(v6),
    }
}

fn is_blocked_v4(ip: Ipv4Addr) -> bool {
    let o = ip.octets();
    o[0] == 0
        || ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_unspecified()
        || ip.is_multicast()
        // Carrier-grade NAT 100.64.0.0/10
        || (o[0] == 100 && (o[1] & 0b1100_0000) == 64)
        // Benchmarking 198.18.0.0/15
        || (o[0] == 198 && (o[1] == 18 || o[1] == 19))
        // Reserved 240.0.0.0/4
        || o[0] >= 240
}

fn is_blocked_v6(ip: Ipv6Addr) -> bool {
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return true;
    }
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_blocked_v4(v4);
    }
    if let Some(v4) = ip.to_ipv4() {
        return is_blocked_v4(v4);
    }
    let seg = ip.segments();
    // Unique Local Address fc00::/7
    (seg[0] & 0xfe00) == 0xfc00
        // Link-local fe80::/10
        || (seg[0] & 0xffc0) == 0xfe80
        // Documentation 2001:db8::/32
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
}

/// Redacts secret path/query credentials from a webhook URL before returning it to the UI.
pub fn mask_webhook_url(raw: &str) -> String {
    let Ok(url) = Url::parse(raw.trim()) else {
        return "https://•••".to_string();
    };
    let host = url.host_str().unwrap_or("webhook").to_ascii_lowercase();
    let segs: Vec<&str> = url
        .path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).collect())
        .unwrap_or_default();

    if is_discord_host(&host) {
        // /api/webhooks/{id}/{token}
        if segs.len() >= 3 && segs[0] == "api" && segs[1] == "webhooks" {
            let id = segs[2];
            let id_short = if id.len() > 6 { &id[..6] } else { id };
            return format!("https://{host}/api/webhooks/{id_short}…/••••");
        }
        return format!("https://{host}/api/webhooks/••••");
    }

    if is_telegram_host(&host) {
        // /bot{token}/{method}
        let method = segs.get(1).copied().unwrap_or("sendMessage");
        return format!("https://api.telegram.org/bot••••/{method}");
    }

    if let Some(first) = segs.first() {
        let prefix: String = first.chars().take(8).collect();
        if first.chars().count() > 8 || segs.len() > 1 || url.query().is_some() {
            return format!("https://{host}/{prefix}…");
        }
        return format!("https://{host}/{first}");
    }

    format!("https://{host}/••••")
}

/// Validates webhook URL syntax, HTTPS scheme, and hostname allowlist before storing or delivering.
pub fn validate_webhook_url(raw: &str, allowlist: &[String]) -> Result<Url> {
    let url = Url::parse(raw.trim()).map_err(|_| anyhow::anyhow!("Invalid webhook URL"))?;
    if url.scheme() != "https" {
        bail!("Webhook URL must use https");
    }
    if !url.username().is_empty() || url.password().is_some() {
        bail!("Webhook URL cannot include embedded credentials");
    }
    let host = url
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("Webhook URL missing host"))?
        .to_ascii_lowercase();

    // Reject raw IP literals even if somehow added
    if host.parse::<IpAddr>().is_ok() || host.starts_with('[') {
        bail!("Webhook URL must use an allowlisted hostname, not a raw IP");
    }

    let allowed = allowlist.iter().any(|entry| {
        let e = entry.trim().to_ascii_lowercase();
        !e.is_empty() && (host == e || host.ends_with(&format!(".{e}")))
    });
    if !allowed {
        bail!("Webhook host '{}' is not on PARLEY_WEBHOOK_ALLOWLIST", host);
    }
    Ok(url)
}

/// Resolves DNS and checks every returned IP against SSRF blocklists, returning pinned SocketAddrs.
pub async fn resolve_and_validate(url: &Url) -> Result<Vec<SocketAddr>> {
    let host = url
        .host_str()
        .ok_or_else(|| anyhow::anyhow!("Missing host"))?;
    let port = url.port_or_known_default().unwrap_or(443);
    let addrs: Vec<SocketAddr> = lookup_host((host, port))
        .await
        .map_err(|e| anyhow::anyhow!("DNS lookup failed: {e}"))?
        .collect();
    if addrs.is_empty() {
        bail!("Webhook host resolved to zero addresses");
    }
    for addr in &addrs {
        if is_blocked_ip(addr.ip()) {
            bail!(
                "Webhook host '{}' resolved to blocked IP {}",
                host,
                addr.ip()
            );
        }
    }
    Ok(addrs)
}

fn normalize_single_line(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .filter_map(|c| match c {
            '\r' | '\n' | '\t' => Some(' '),
            c if c.is_control() => None,
            c => Some(c),
        })
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate_chars(input: &str, max_chars: usize) -> String {
    if input.chars().count() <= max_chars {
        return input.to_string();
    }
    if max_chars <= 3 {
        return input.chars().take(max_chars).collect();
    }
    let mut out: String = input.chars().take(max_chars - 3).collect();
    out.push_str("...");
    out
}

fn sanitize_plain_text(input: &str, max_chars: usize) -> String {
    truncate_chars(&normalize_single_line(input), max_chars)
}

fn neutralize_mentions(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for (idx, ch) in input.char_indices() {
        out.push(ch);
        if ch == '@' {
            let rest = &input[idx + 1..];
            let starts_everyone = rest
                .get(..8)
                .is_some_and(|s| s.eq_ignore_ascii_case("everyone"));
            let starts_here = rest
                .get(..4)
                .is_some_and(|s| s.eq_ignore_ascii_case("here"));
            if starts_everyone || starts_here {
                out.push('\u{200b}');
            }
        }
    }
    out
}

fn strip_dangling_backslash(s: &mut String) {
    let trailing = s.chars().rev().take_while(|&c| c == '\\').count();
    if trailing % 2 == 1 {
        s.pop();
    }
}

fn escape_discord_markdown(input: &str, max_chars: usize) -> String {
    let norm = neutralize_mentions(&normalize_single_line(input));
    let mut escaped = String::with_capacity(norm.len());
    for c in norm.chars() {
        if matches!(
            c,
            '\\' | '*' | '_' | '~' | '`' | '|' | '>' | '<' | '[' | ']' | '(' | ')' | '#'
        ) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    if escaped.chars().count() <= max_chars {
        return escaped;
    }
    if max_chars <= 3 {
        let mut out: String = escaped.chars().take(max_chars).collect();
        strip_dangling_backslash(&mut out);
        return out;
    }
    let mut out: String = escaped.chars().take(max_chars - 3).collect();
    strip_dangling_backslash(&mut out);
    out.push_str("...");
    out
}

fn discord_inline_code(input: &str, max_chars: usize) -> String {
    let cleaned = neutralize_mentions(&normalize_single_line(input)).replace('`', "'");
    let truncated = truncate_chars(&cleaned, max_chars);
    let val = if truncated.is_empty() {
        "-"
    } else {
        &truncated
    };
    format!("`{val}`")
}

fn safe_markdown_url(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for c in url.chars() {
        match c {
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            ' ' => out.push_str("%20"),
            '\t' => out.push_str("%09"),
            '\r' => out.push_str("%0D"),
            '\n' => out.push_str("%0A"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WebhookEventKind {
    Test,
    Inbox,
    NeedsApproval,
    Ping,
    Resolved,
}

impl WebhookEventKind {
    pub fn event_filter_key(self) -> &'static str {
        match self {
            Self::Test => "test",
            Self::Inbox => "inbox",
            Self::NeedsApproval => "needs_approval",
            Self::Ping => "ping",
            Self::Resolved => "resolved",
        }
    }
}

/// Strictly metadata-only webhook notification payload (never carries message bodies, subjects, or resolution summaries).
#[derive(Debug, Clone)]
pub struct WebhookNotification {
    pub event: WebhookEventKind,
    pub author_label: String,
    pub title: String,
    pub summary: String,
    pub link_label: String,
    pub board_url: String,
    pub public_origin: String,
    pub peer: Option<String>,
    pub project: Option<String>,
    pub thread: Option<String>,
    pub thread_address: Option<String>,
    pub parley_id: Option<String>,
    pub status_label: String,
    pub hold_reason: Option<HoldReason>,
    pub webhook_name: Option<String>,
    pub ping_preset: Option<String>,
    pub timestamp: DateTime<Utc>,
}

impl WebhookNotification {
    pub fn test(public_origin: &str, webhook_name: Option<&str>, username: &str) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        Self {
            event: WebhookEventKind::Test,
            author_label: "Webhook verification".into(),
            title: "Parley webhook connected".into(),
            summary: "Metadata-only webhook verification succeeded. Parley never sends message bodies to webhooks.".into(),
            link_label: "Open Parley".into(),
            board_url: origin.clone(),
            public_origin: origin,
            peer: Some(username.to_string()),
            project: None,
            thread: None,
            thread_address: None,
            parley_id: None,
            status_label: "Verified".into(),
            hold_reason: None,
            webhook_name: webhook_name.map(str::to_string),
            ping_preset: None,
            timestamp: Utc::now(),
        }
    }

    pub fn new_parley(
        public_origin: &str,
        parley_id: &str,
        peer: &str,
        owner: &str,
        project: &str,
        thread: &str,
    ) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        let addr = format!("{owner}/{project}/{thread}");
        let peer_clean = peer.trim_start_matches('@');
        Self {
            event: WebhookEventKind::Inbox,
            author_label: "Incoming Parley".into(),
            title: format!("New Parley from @{peer_clean}"),
            summary: format!("New Parley opened on {addr}."),
            link_label: "Open Parley".into(),
            board_url: format!("{origin}/parleys/{parley_id}"),
            public_origin: origin,
            peer: Some(peer_clean.to_string()),
            project: Some(project.to_string()),
            thread: Some(thread.to_string()),
            thread_address: Some(addr),
            parley_id: Some(parley_id.to_string()),
            status_label: "Inbox".into(),
            hold_reason: None,
            webhook_name: None,
            ping_preset: None,
            timestamp: Utc::now(),
        }
    }

    pub fn reply_received(public_origin: &str, meta: &ParleyWebhookMeta) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        let peer_clean = meta.peer.trim_start_matches('@');
        Self {
            event: WebhookEventKind::Inbox,
            author_label: "Parley reply".into(),
            title: format!("New reply from @{peer_clean}"),
            summary: format!("New reply arrived on {}.", meta.thread_address),
            link_label: "Open Parley".into(),
            board_url: format!("{origin}/parleys/{}", meta.parley_id),
            public_origin: origin,
            peer: Some(peer_clean.to_string()),
            project: Some(meta.project.clone()),
            thread: Some(meta.thread.clone()),
            thread_address: Some(meta.thread_address.clone()),
            parley_id: Some(meta.parley_id.clone()),
            status_label: if meta.recipient_is_target {
                "Inbox".into()
            } else {
                "Needs follow-up".into()
            },
            hold_reason: None,
            webhook_name: None,
            ping_preset: None,
            timestamp: Utc::now(),
        }
    }

    pub fn needs_approval(
        public_origin: &str,
        meta: &ParleyWebhookMeta,
        hold_reason: HoldReason,
    ) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        let peer_clean = meta.peer.trim_start_matches('@');
        let (author_label, title, summary, status_label) = match hold_reason {
            HoldReason::TurnCapReached => (
                "Turn cap reached",
                "Autonomous turn cap reached",
                format!(
                    "Autonomous turn cap reached on {}. Reply held for approval.",
                    meta.thread_address
                ),
                "Turn cap reached",
            ),
            HoldReason::ApprovalRequired => (
                "Needs approval",
                "Draft awaiting approval",
                format!("Agent reply held for approval on {}.", meta.thread_address),
                "Needs approval",
            ),
            HoldReason::DraftRequested => (
                "Draft ready",
                "Draft saved for review",
                format!("Draft saved for review on {}.", meta.thread_address),
                "Draft ready",
            ),
        };
        Self {
            event: WebhookEventKind::NeedsApproval,
            author_label: author_label.into(),
            title: title.into(),
            summary,
            link_label: "Review draft".into(),
            board_url: format!("{origin}/parleys/{}", meta.parley_id),
            public_origin: origin,
            peer: Some(peer_clean.to_string()),
            project: Some(meta.project.clone()),
            thread: Some(meta.thread.clone()),
            thread_address: Some(meta.thread_address.clone()),
            parley_id: Some(meta.parley_id.clone()),
            status_label: status_label.into(),
            hold_reason: Some(hold_reason),
            webhook_name: None,
            ping_preset: None,
            timestamp: Utc::now(),
        }
    }

    pub fn ping(
        public_origin: &str,
        parley_id: &str,
        from_peer: &str,
        project: &str,
        thread: &str,
        thread_address: &str,
        preset_text: &str,
    ) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        let peer_clean = from_peer.trim_start_matches('@');
        Self {
            event: WebhookEventKind::Ping,
            author_label: "Peer ping".into(),
            title: format!("Ping from @{peer_clean}"),
            summary: preset_text.to_string(),
            link_label: "Open Parley".into(),
            board_url: format!("{origin}/parleys/{parley_id}"),
            public_origin: origin,
            peer: Some(peer_clean.to_string()),
            project: Some(project.to_string()),
            thread: Some(thread.to_string()),
            thread_address: Some(thread_address.to_string()),
            parley_id: Some(parley_id.to_string()),
            status_label: "Peer ping".into(),
            hold_reason: None,
            webhook_name: None,
            ping_preset: Some(preset_text.to_string()),
            timestamp: Utc::now(),
        }
    }

    pub fn resolved(public_origin: &str, meta: &ParleyWebhookMeta) -> Self {
        let origin = public_origin.trim_end_matches('/').to_string();
        let peer_clean = meta.peer.trim_start_matches('@');
        Self {
            event: WebhookEventKind::Resolved,
            author_label: "Parley resolved".into(),
            title: format!("Parley resolved by @{peer_clean}"),
            summary: format!(
                "Marked resolved on {}. Auto-deletes after 14 days.",
                meta.thread_address
            ),
            link_label: "View resolved Parley".into(),
            board_url: format!("{origin}/parleys/{}", meta.parley_id),
            public_origin: origin,
            peer: Some(peer_clean.to_string()),
            project: Some(meta.project.clone()),
            thread: Some(meta.thread.clone()),
            thread_address: Some(meta.thread_address.clone()),
            parley_id: Some(meta.parley_id.clone()),
            status_label: "Resolved".into(),
            hold_reason: None,
            webhook_name: None,
            ping_preset: None,
            timestamp: Utc::now(),
        }
    }
}

fn format_discord_summary(summary: &str, thread_address: Option<&str>) -> String {
    if let Some(addr) = thread_address.filter(|s| !s.is_empty())
        && let Some((before, after)) = summary.split_once(addr)
    {
        let b_esc = escape_discord_markdown(before, 1000);
        let a_esc = escape_discord_markdown(after, 1000);
        let code = discord_inline_code(addr, 160);
        let sep_before = if !b_esc.is_empty() && before.ends_with(char::is_whitespace) {
            " "
        } else {
            ""
        };
        let sep_after = if !a_esc.is_empty() && after.starts_with(char::is_whitespace) {
            " "
        } else {
            ""
        };
        return format!("{b_esc}{sep_before}{code}{sep_after}{a_esc}");
    }
    escape_discord_markdown(summary, 2000)
}

fn embed_field(name: &str, value: String) -> Value {
    let safe_val = if value.trim().is_empty() {
        "-".to_string()
    } else {
        value
    };
    json!({
        "name": name,
        "value": safe_val,
        "inline": true,
    })
}

pub fn build_discord_payload(n: &WebhookNotification) -> Value {
    let color: u32 = match (n.event, n.hold_reason) {
        (WebhookEventKind::Test, _) => 0xF59E0B,
        (WebhookEventKind::Inbox, _) => 0x38BDF8,
        (WebhookEventKind::NeedsApproval, Some(HoldReason::TurnCapReached)) => 0xF87171,
        (WebhookEventKind::NeedsApproval, _) => 0xF59E0B,
        (WebhookEventKind::Ping, _) => 0xFBBF24,
        (WebhookEventKind::Resolved, _) => 0x34D399,
    };

    let public_origin = is_public_https_url(&n.public_origin);
    let public_board_url = is_public_https_url(&n.board_url);
    let icon_url = public_origin.then(|| {
        format!(
            "{}/brand/parley-icon.png",
            n.public_origin.trim_end_matches('/')
        )
    });

    let author_name = {
        let s = sanitize_plain_text(&neutralize_mentions(&n.author_label), 128);
        if s.is_empty() {
            "Parley".to_string()
        } else {
            s
        }
    };
    let title = {
        let s = escape_discord_markdown(&n.title, 200);
        if s.is_empty() {
            "Parley notification".to_string()
        } else {
            s
        }
    };

    let mut description = if n.event == WebhookEventKind::Ping {
        let quote = escape_discord_markdown(n.ping_preset.as_deref().unwrap_or(&n.summary), 1000);
        if quote.is_empty() {
            "> -".to_string()
        } else {
            format!("> {quote}")
        }
    } else {
        format_discord_summary(&n.summary, n.thread_address.as_deref())
    };
    if public_board_url {
        let label = {
            let s = escape_discord_markdown(&n.link_label, 80);
            if s.is_empty() {
                "Open Parley".to_string()
            } else {
                s
            }
        };
        if !description.is_empty() {
            description.push_str("\n\n");
        }
        description.push_str(&format!("[{label}]({})", safe_markdown_url(&n.board_url)));
    }

    let mut fields = Vec::new();
    if n.event == WebhookEventKind::Test {
        if let Some(name) = n.webhook_name.as_deref() {
            let escaped = escape_discord_markdown(name, 128);
            if !escaped.is_empty() {
                fields.push(embed_field("Webhook", escaped));
            }
        }
        if let Some(user) = n.peer.as_deref() {
            let clean = user.trim_start_matches('@');
            let escaped = escape_discord_markdown(&format!("@{clean}"), 128);
            if !clean.is_empty() && !escaped.is_empty() {
                fields.push(embed_field("Account", escaped));
            }
        }
        fields.push(embed_field(
            "Status",
            escape_discord_markdown(&n.status_label, 128),
        ));
        fields.push(embed_field(
            "Event",
            discord_inline_code(n.event.event_filter_key(), 64),
        ));
        fields.push(embed_field("Mode", "Metadata only".into()));
    } else {
        let peer_val = n
            .peer
            .as_deref()
            .map(|p| p.trim_start_matches('@'))
            .filter(|p| !p.is_empty())
            .map(|p| escape_discord_markdown(&format!("@{p}"), 128))
            .unwrap_or_else(|| "-".into());
        fields.push(embed_field("Peer", peer_val));
        fields.push(embed_field(
            "Project",
            discord_inline_code(n.project.as_deref().unwrap_or(""), 128),
        ));
        fields.push(embed_field(
            "Thread",
            discord_inline_code(n.thread.as_deref().unwrap_or(""), 128),
        ));
        fields.push(embed_field(
            "Status",
            escape_discord_markdown(&n.status_label, 128),
        ));
        fields.push(embed_field(
            "Event",
            discord_inline_code(n.event.event_filter_key(), 64),
        ));
        fields.push(embed_field(
            "Parley",
            discord_inline_code(n.parley_id.as_deref().unwrap_or(""), 128),
        ));
    }

    let mut footer = Map::new();
    footer.insert("text".into(), json!("Parley · Metadata only"));
    if let Some(ref icon) = icon_url {
        footer.insert("icon_url".into(), json!(icon));
    }

    let mut embed = Map::new();
    embed.insert("color".into(), json!(color));
    embed.insert("author".into(), json!({ "name": author_name }));
    embed.insert("title".into(), json!(title));
    if public_board_url {
        embed.insert("url".into(), json!(n.board_url));
    }
    embed.insert("description".into(), json!(description));
    embed.insert("fields".into(), Value::Array(fields));
    embed.insert(
        "timestamp".into(),
        json!(n.timestamp.to_rfc3339_opts(SecondsFormat::Secs, true)),
    );
    embed.insert("footer".into(), Value::Object(footer));

    let mut payload = Map::new();
    payload.insert("username".into(), json!("Parley"));
    if let Some(icon) = icon_url {
        payload.insert("avatar_url".into(), json!(icon));
    }
    payload.insert("allowed_mentions".into(), json!({ "parse": [] }));
    payload.insert("embeds".into(), Value::Array(vec![Value::Object(embed)]));
    Value::Object(payload)
}

fn plain_metadata_line(n: &WebhookNotification) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(peer) = n.peer.as_deref() {
        let p = sanitize_plain_text(peer.trim_start_matches('@'), 64);
        if !p.is_empty() {
            parts.push(format!("Peer: @{p}"));
        }
    }
    if let Some(addr) = n.thread_address.as_deref() {
        let a = sanitize_plain_text(addr, 128);
        if !a.is_empty() {
            parts.push(format!("Thread: {a}"));
        }
    }
    let st = sanitize_plain_text(&n.status_label, 64);
    if !st.is_empty() {
        parts.push(format!("Status: {st}"));
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" | "))
    }
}

pub fn build_telegram_payload(n: &WebhookNotification) -> Value {
    let mut lines = Vec::new();
    let title = sanitize_plain_text(&n.title, 200);
    if !title.is_empty() {
        lines.push(title);
    }
    let summary = sanitize_plain_text(&n.summary, 1000);
    if !summary.is_empty() {
        lines.push(summary);
    }
    if let Some(meta) = plain_metadata_line(n) {
        lines.push(meta);
    }
    let url = sanitize_plain_text(&n.board_url, 512);
    if !url.is_empty() {
        lines.push(url);
    }
    json!({
        "text": lines.join("\n"),
        "disable_web_page_preview": true,
    })
}

pub fn build_ntfy_request(n: &WebhookNotification) -> (String, String, String) {
    let title = {
        let s = sanitize_plain_text(&n.title, 200);
        if s.is_empty() {
            "Parley notification".to_string()
        } else {
            s
        }
    };
    let click = sanitize_plain_text(&n.board_url, 512);
    let mut body_lines = Vec::new();
    let summary = sanitize_plain_text(&n.summary, 1000);
    if !summary.is_empty() {
        body_lines.push(summary);
    }
    if let Some(meta) = plain_metadata_line(n) {
        body_lines.push(meta);
    }
    let body = if body_lines.is_empty() {
        title.clone()
    } else {
        body_lines.join("\n")
    };
    (title, click, body)
}

/// Dispatches a metadata-only webhook notification with pinned DNS IPs and redirects disabled.
pub async fn send_metadata_webhook(
    raw_url: &str,
    allowlist: &[String],
    notification: &WebhookNotification,
) -> Result<u16> {
    let url = validate_webhook_url(raw_url, allowlist)?;
    let addrs = resolve_and_validate(&url).await?;
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();

    let client = reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(Duration::from_secs(8))
        .resolve_to_addrs(&host, &addrs)
        .user_agent("parley-server/0.1.0")
        .build()?;

    let resp = if is_discord_host(&host) {
        let payload = build_discord_payload(notification);
        client.post(url.as_str()).json(&payload).send().await?
    } else if is_telegram_host(&host) {
        let payload = build_telegram_payload(notification);
        client.post(url.as_str()).json(&payload).send().await?
    } else {
        // ntfy and generic allowlisted webhook hosts
        let (title_hdr, click_hdr, body) = build_ntfy_request(notification);
        let mut req = client.post(url.as_str()).header("Title", title_hdr);
        if !click_hdr.is_empty() {
            req = req.header("Click", click_hdr);
        }
        req.body(body).send().await?
    };

    let code = resp.status().as_u16();
    if !resp.status().is_success() {
        bail!("Webhook returned HTTP {code}");
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_ssrf_ip_ranges() {
        assert!(is_blocked_ip("127.0.0.1".parse().unwrap()));
        assert!(is_blocked_ip("10.0.0.5".parse().unwrap()));
        assert!(is_blocked_ip("172.16.1.2".parse().unwrap()));
        assert!(is_blocked_ip("192.168.1.1".parse().unwrap()));
        assert!(is_blocked_ip("169.254.169.254".parse().unwrap()));
        assert!(is_blocked_ip("100.64.0.1".parse().unwrap()));
        assert!(is_blocked_ip("::1".parse().unwrap()));
        assert!(is_blocked_ip("fe80::1".parse().unwrap()));
        assert!(is_blocked_ip("fc00::1".parse().unwrap()));
        assert!(is_blocked_ip("::ffff:127.0.0.1".parse().unwrap()));
        assert!(is_blocked_ip("::ffff:169.254.169.254".parse().unwrap()));
        assert!(!is_blocked_ip("1.1.1.1".parse().unwrap()));
        assert!(!is_blocked_ip("162.159.135.232".parse().unwrap()));
    }

    #[test]
    fn enforces_https_and_allowlist() {
        let allow = vec![
            "discord.com".into(),
            "api.telegram.org".into(),
            "ntfy.sh".into(),
        ];
        assert!(validate_webhook_url("https://discord.com/api/webhooks/1/abc", &allow).is_ok());
        assert!(
            validate_webhook_url(
                "https://api.telegram.org/bot123/sendMessage?chat_id=1",
                &allow
            )
            .is_ok()
        );
        assert!(validate_webhook_url("https://ntfy.sh/my-topic", &allow).is_ok());
        assert!(validate_webhook_url("http://ntfy.sh/my-topic", &allow).is_err());
        assert!(validate_webhook_url("https://evil.example/hook", &allow).is_err());
        assert!(validate_webhook_url("https://169.254.169.254/latest/meta-data", &allow).is_err());
        assert!(validate_webhook_url("https://user:pass@ntfy.sh/topic", &allow).is_err());
    }

    #[test]
    fn masks_webhook_secrets_for_display() {
        let discord = mask_webhook_url(
            "https://discord.com/api/webhooks/1583157487295795240/superSecretTokenXYZ",
        );
        assert!(!discord.contains("superSecretTokenXYZ"));
        assert!(discord.starts_with("https://discord.com/api/webhooks/158315"));

        let tg = mask_webhook_url(
            "https://api.telegram.org/bot123456:ABC-SECRET/sendMessage?chat_id=999",
        );
        assert!(!tg.contains("ABC-SECRET"));
        assert_eq!(tg, "https://api.telegram.org/bot••••/sendMessage");
    }

    #[test]
    fn discord_test_embed_matches_spec() {
        let origin = "https://parley.hamzaalsarakbi.com";
        let notif = WebhookNotification::test(origin, Some("Discord alerts"), "hamza");
        let payload = build_discord_payload(&notif);

        assert_eq!(payload["username"], "Parley");
        assert_eq!(
            payload["avatar_url"],
            "https://parley.hamzaalsarakbi.com/brand/parley-icon.png"
        );
        assert_eq!(payload["allowed_mentions"], json!({ "parse": [] }));
        assert!(payload.get("content").is_none());

        let embed = &payload["embeds"][0];
        assert_eq!(embed["color"], 0xF59E0B);
        assert_eq!(embed["url"], origin);
        assert_eq!(embed["author"]["name"], "Webhook verification");
        assert_eq!(embed["title"], "Parley webhook connected");

        let desc = embed["description"].as_str().unwrap();
        assert!(desc.contains("[Open Parley](https://parley.hamzaalsarakbi.com)"));
        assert!(!desc.contains("<https://"));
        assert!(!desc.lines().any(|l| l.trim() == origin));

        let fields = embed["fields"].as_array().unwrap();
        let find_field = |name: &str| fields.iter().find(|f| f["name"] == name);
        for name in ["Webhook", "Account", "Status", "Event", "Mode"] {
            let f = find_field(name).unwrap_or_else(|| panic!("missing field {name}"));
            assert_eq!(f["inline"], true);
        }
        assert_eq!(find_field("Webhook").unwrap()["value"], "Discord alerts");
        assert_eq!(find_field("Account").unwrap()["value"], "@hamza");
        assert_eq!(find_field("Status").unwrap()["value"], "Verified");
        assert_eq!(find_field("Event").unwrap()["value"], "`test`");
        assert_eq!(find_field("Mode").unwrap()["value"], "Metadata only");

        let ts = embed["timestamp"].as_str().unwrap();
        assert!(ts.ends_with('Z'));
        assert!(chrono::DateTime::parse_from_rfc3339(ts).is_ok());

        assert_eq!(embed["footer"]["text"], "Parley · Metadata only");
        assert_eq!(
            embed["footer"]["icon_url"],
            "https://parley.hamzaalsarakbi.com/brand/parley-icon.png"
        );

        let no_name = WebhookNotification::test(origin, None, "hamza");
        let p2 = build_discord_payload(&no_name);
        let f2 = p2["embeds"][0]["fields"].as_array().unwrap();
        assert!(!f2.iter().any(|f| f["name"] == "Webhook"));
    }

    #[test]
    fn discord_real_event_embeds_and_status_colors() {
        let origin = "https://parley.hamzaalsarakbi.com";
        let meta_target = crate::db::ParleyWebhookMeta {
            parley_id: "par_123".into(),
            peer: "nina".into(),
            owner: "hamza".into(),
            project: "jobify".into(),
            thread: "dutch-helper".into(),
            thread_address: "hamza/jobify/dutch-helper".into(),
            recipient_is_target: true,
        };
        let mut meta_req = meta_target.clone();
        meta_req.recipient_is_target = false;

        let cases = [
            (
                WebhookNotification::new_parley(
                    origin,
                    "par_123",
                    "nina",
                    "hamza",
                    "jobify",
                    "dutch-helper",
                ),
                0x38BDF8u64,
                "New Parley from @nina",
                "Inbox",
                "`inbox`",
                "[Open Parley](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::reply_received(origin, &meta_target),
                0x38BDF8,
                "New reply from @nina",
                "Inbox",
                "`inbox`",
                "[Open Parley](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::reply_received(origin, &meta_req),
                0x38BDF8,
                "New reply from @nina",
                "Needs follow-up",
                "`inbox`",
                "[Open Parley](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::needs_approval(
                    origin,
                    &meta_target,
                    parley_core::HoldReason::ApprovalRequired,
                ),
                0xF59E0B,
                "Draft awaiting approval",
                "Needs approval",
                "`needs_approval`",
                "[Review draft](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::needs_approval(
                    origin,
                    &meta_target,
                    parley_core::HoldReason::DraftRequested,
                ),
                0xF59E0B,
                "Draft saved for review",
                "Draft ready",
                "`needs_approval`",
                "[Review draft](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::needs_approval(
                    origin,
                    &meta_target,
                    parley_core::HoldReason::TurnCapReached,
                ),
                0xF87171,
                "Autonomous turn cap reached",
                "Turn cap reached",
                "`needs_approval`",
                "[Review draft](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::ping(
                    origin,
                    "par_123",
                    "nina",
                    "jobify",
                    "dutch-helper",
                    "hamza/jobify/dutch-helper",
                    "wake up your thread, my agent is waiting",
                ),
                0xFBBF24,
                "Ping from @nina",
                "Peer ping",
                "`ping`",
                "[Open Parley](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
            (
                WebhookNotification::resolved(origin, &meta_target),
                0x34D399,
                "Parley resolved by @nina",
                "Resolved",
                "`resolved`",
                "[View resolved Parley](https://parley.hamzaalsarakbi.com/parleys/par_123)",
            ),
        ];

        for (notif, color, title, status, event_code, link) in cases {
            let payload = build_discord_payload(&notif);
            let embed = &payload["embeds"][0];
            assert_eq!(embed["color"].as_u64().unwrap(), color);
            assert_eq!(embed["title"], title);
            assert_eq!(
                embed["url"],
                "https://parley.hamzaalsarakbi.com/parleys/par_123"
            );
            let desc = embed["description"].as_str().unwrap();
            assert!(desc.contains(link), "missing link in {desc}");
            if notif.event == WebhookEventKind::Ping {
                assert!(desc.starts_with("> wake up your thread, my agent is waiting"));
            }
            let ts = embed["timestamp"].as_str().unwrap();
            assert!(ts.ends_with('Z'));
            assert!(chrono::DateTime::parse_from_rfc3339(ts).is_ok());

            let fields = embed["fields"].as_array().unwrap();
            let val = |k: &str| {
                let f = fields.iter().find(|f| f["name"] == k).unwrap();
                assert_eq!(f["inline"], true);
                f["value"].as_str().unwrap().to_string()
            };
            assert_eq!(val("Peer"), "@nina");
            assert_eq!(val("Project"), "`jobify`");
            assert_eq!(val("Thread"), "`dutch-helper`");
            assert_eq!(val("Status"), status);
            assert_eq!(val("Event"), event_code);
            assert_eq!(val("Parley"), "`par_123`");
        }
    }

    #[test]
    fn localhost_and_non_https_guard_omits_urls_and_icons() {
        for origin in [
            "http://localhost:8080",
            "http://127.0.0.1:8080",
            "https://localhost",
            "https://127.0.0.1",
            "https://dev.localhost",
        ] {
            let notif = WebhookNotification::new_parley(
                origin,
                "par_1",
                "nina",
                "hamza",
                "jobify",
                "dutch-helper",
            );
            let payload = build_discord_payload(&notif);
            assert!(
                payload.get("avatar_url").is_none(),
                "avatar_url leaked for {origin}"
            );
            let embed = &payload["embeds"][0];
            assert!(embed.get("url").is_none(), "embed.url leaked for {origin}");
            assert!(
                embed["footer"].get("icon_url").is_none(),
                "footer.icon_url leaked for {origin}"
            );
            let desc = embed["description"].as_str().unwrap();
            assert!(
                !desc.contains("](http"),
                "markdown url leaked in {desc} for {origin}"
            );
        }
    }

    #[test]
    fn prompt_injection_escaping_mentions_and_utf8_truncation() {
        let hostile = "@everyone @HERE <@123> **bold** [click](https://evil.example) `code`\r\n> spoofed\n# Heading";
        let utf8_long = format!("{}🚀{}", "é".repeat(120), "界".repeat(120));

        let mut notif = WebhookNotification::test(
            "https://parley.hamzaalsarakbi.com",
            Some(hostile),
            &utf8_long,
        );
        notif.title = hostile.into();
        notif.summary = hostile.into();
        notif.author_label = hostile.into();
        notif.status_label = String::new();

        let dc = build_discord_payload(&notif);
        assert_eq!(dc["allowed_mentions"], json!({ "parse": [] }));
        let dc_str = dc.to_string();
        assert!(!dc_str.to_ascii_lowercase().contains("@everyone"));
        assert!(!dc_str.to_ascii_lowercase().contains("@here"));

        let embed = &dc["embeds"][0];
        let author = embed["author"]["name"].as_str().unwrap();
        assert!(!author.contains('\r') && !author.contains('\n'));
        let title = embed["title"].as_str().unwrap();
        assert!(title.contains("\\*\\*bold\\*\\*"));
        assert!(title.contains("\\[click\\]\\(https://evil.example\\)"));
        assert!(title.contains("\\`code\\`"));
        assert!(!title.contains('\r') && !title.contains('\n'));

        for f in embed["fields"].as_array().unwrap() {
            let v = f["value"].as_str().unwrap();
            assert!(!v.trim().is_empty(), "empty field value for {}", f["name"]);
            assert!(!v.contains('\r') && !v.contains('\n'));
        }

        // Inline code breakout prevention
        let meta_hostile = crate::db::ParleyWebhookMeta {
            parley_id: "par`break`\r\n1".into(),
            peer: hostile.into(),
            owner: "hamza".into(),
            project: "proj`evil`".into(),
            thread: String::new(),
            thread_address: "hamza/proj`evil`/t".into(),
            recipient_is_target: true,
        };
        let n2 =
            WebhookNotification::reply_received("https://parley.hamzaalsarakbi.com", &meta_hostile);
        let dc2 = build_discord_payload(&n2);
        for f in dc2["embeds"][0]["fields"].as_array().unwrap() {
            let v = f["value"].as_str().unwrap();
            assert!(!v.trim().is_empty());
            if v.starts_with('`') && v.ends_with('`') {
                let inner = &v[1..v.len() - 1];
                assert!(!inner.contains('`'), "backtick breakout in {v}");
            }
        }

        // Telegram & ntfy header/body safety
        let tg = build_telegram_payload(&notif);
        assert_eq!(tg["disable_web_page_preview"], true);
        assert!(tg.get("parse_mode").is_none());

        let (ntfy_title, ntfy_click, ntfy_body) = build_ntfy_request(&notif);
        assert!(!ntfy_title.contains('\r') && !ntfy_title.contains('\n'));
        assert!(!ntfy_click.contains('\r') && !ntfy_click.contains('\n'));
        assert!(!ntfy_body.is_empty());
    }

    #[test]
    fn host_matching_discord_and_telegram() {
        assert!(is_discord_host("discord.com"));
        assert!(is_discord_host("discordapp.com"));
        assert!(is_discord_host("ptb.discord.com"));
        assert!(is_discord_host("canary.discordapp.com"));
        assert!(is_discord_host("DISCORD.COM"));
        assert!(!is_discord_host("ntfy.sh"));
        assert!(!is_discord_host("evil-discord.com"));
        assert!(!is_discord_host("discord.com.evil.example"));

        assert!(is_discord_webhook_url(
            "https://ptb.discord.com/api/webhooks/123/abc"
        ));
        assert!(!is_discord_webhook_url("https://ntfy.sh/discord-alerts"));

        assert!(is_telegram_host("api.telegram.org"));
        assert!(is_telegram_host("API.TELEGRAM.ORG"));
        assert!(!is_telegram_host("telegram.org"));
        assert!(!is_telegram_host("sub.api.telegram.org"));
        assert!(is_telegram_webhook_url(
            "https://api.telegram.org/bot123/sendMessage?chat_id=1"
        ));
        assert!(!is_telegram_webhook_url("https://ntfy.sh/api.telegram.org"));
    }

    #[test]
    fn telegram_and_ntfy_regression_checks() {
        let origin = "https://parley.hamzaalsarakbi.com";
        let notif = WebhookNotification::new_parley(
            origin,
            "par_42",
            "nina",
            "hamza",
            "jobify",
            "dutch-helper",
        );

        let tg = build_telegram_payload(&notif);
        assert_eq!(tg["disable_web_page_preview"], true);
        assert!(tg.get("parse_mode").is_none());
        let text = tg["text"].as_str().unwrap();
        assert!(text.contains("New Parley from @nina"));
        assert!(text.contains("hamza/jobify/dutch-helper"));
        assert!(text.contains("@nina"));
        assert!(text.contains("https://parley.hamzaalsarakbi.com/parleys/par_42"));

        let (title, click, body) = build_ntfy_request(&notif);
        assert_eq!(title, "New Parley from @nina");
        assert_eq!(click, "https://parley.hamzaalsarakbi.com/parleys/par_42");
        assert!(body.contains("hamza/jobify/dutch-helper"));
        assert!(body.contains("@nina"));
    }
}
