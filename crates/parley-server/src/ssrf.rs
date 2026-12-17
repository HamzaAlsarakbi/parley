use anyhow::{Result, bail};
use reqwest::redirect::Policy;
use serde_json::json;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;
use tokio::net::lookup_host;
use url::Url;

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

    if host == "discord.com" || host == "discordapp.com" || host.ends_with(".discord.com") {
        // /api/webhooks/{id}/{token}
        if segs.len() >= 3 && segs[0] == "api" && segs[1] == "webhooks" {
            let id = segs[2];
            let id_short = if id.len() > 6 { &id[..6] } else { id };
            return format!("https://{host}/api/webhooks/{id_short}…/••••");
        }
        return format!("https://{host}/api/webhooks/••••");
    }

    if host == "api.telegram.org" {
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

/// Dispatches a metadata-only webhook notification with pinned DNS IPs and redirects disabled.
pub async fn send_metadata_webhook(
    raw_url: &str,
    allowlist: &[String],
    title: &str,
    summary: &str,
    board_url: &str,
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

    let resp =
        if host == "discord.com" || host == "discordapp.com" || host.ends_with(".discord.com") {
            let content = format!("**{title}**\n{summary}\n<{board_url}>");
            client
                .post(url.as_str())
                .json(&json!({ "content": content }))
                .send()
                .await?
        } else if host == "api.telegram.org" {
            let text = format!("{title}\n{summary}\n{board_url}");
            client
                .post(url.as_str())
                .json(&json!({ "text": text, "disable_web_page_preview": true }))
                .send()
                .await?
        } else {
            // ntfy and generic allowlisted webhook hosts
            client
                .post(url.as_str())
                .header("Title", title)
                .header("Click", board_url)
                .body(summary.to_string())
                .send()
                .await?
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
}
