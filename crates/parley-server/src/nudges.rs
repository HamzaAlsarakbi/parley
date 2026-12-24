//! Operator-provisioned destinations keyed by immutable recipient ID.
//! No address, trigger credential or provider response reaches the sender.
use crate::ssrf::{WebhookNotification, resolve_and_validate, validate_webhook_url};
use anyhow::{Result, ensure};
use parley_core::PingChannel;
use serde::Deserialize;
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};

#[derive(Default, Deserialize)]
struct Destination {
    email: Option<String>,
    dot: Option<String>,
    grokbot: Option<Hook>,
    claude: Option<Hook>,
    muse: Option<Hook>,
}
#[derive(Deserialize)]
struct Hook {
    url: String,
    token: String,
}

fn payload(channel: PingChannel, n: &WebhookNotification) -> Value {
    let text = format!("{}\n{}\n{}", n.title, n.summary, n.board_url);
    match channel {
        PingChannel::Claude => json!({"text":text}),
        _ => {
            json!({"event":"parley.ping","channel":channel.as_str(),"text":text,"url":n.board_url})
        }
    }
}

pub async fn send(
    uid: &str,
    channel: PingChannel,
    n: &WebhookNotification,
    allowed: &[String],
) -> Result<bool> {
    let Ok(raw) = std::env::var("PARLEY_NUDGE_DESTINATIONS") else {
        return Ok(false);
    };
    let Some(d) = serde_json::from_str::<HashMap<String, Destination>>(&raw)?.remove(uid) else {
        return Ok(false);
    };
    let Some((url, token, body)) = prepare(d, channel, n, allowed, |key| Ok(std::env::var(key)?))?
    else {
        return Ok(false);
    };
    let addrs = resolve_and_validate(&url).await?;
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(8))
        .resolve_to_addrs(url.host_str().unwrap_or_default(), &addrs)
        .build()?;
    let mut req = client.post(url).bearer_auth(token).json(&body);
    if channel == PingChannel::Claude {
        req = req
            .header("anthropic-beta", "experimental-cc-routine-2026-04-01")
            .header("anthropic-version", "2023-06-01");
    }
    ensure!(req.send().await?.status().is_success(), "Delivery rejected");
    Ok(true)
}

fn prepare(
    d: Destination,
    channel: PingChannel,
    n: &WebhookNotification,
    allowed: &[String],
    setting: impl Fn(&str) -> Result<String>,
) -> Result<Option<(url::Url, String, Value)>> {
    let mut body = payload(channel, n);

    let hook = match channel {
        PingChannel::Email | PingChannel::Dot => {
            let dot = channel == PingChannel::Dot;
            let Some(address) = (if dot { d.dot } else { d.email }) else {
                return Ok(None);
            };
            let subject = if dot {
                "[Parley Dot] New nudge"
            } else {
                "[Parley] New nudge"
            };
            body = json!({"from":setting("PARLEY_EMAIL_FROM")?,"to":[address],"subject":subject,"text":body["text"]});

            Some(Hook {
                url: "https://api.resend.com/emails".into(),
                token: setting("PARLEY_RESEND_KEY")?,
            })
        }
        PingChannel::Grokbot => d.grokbot,
        PingChannel::Claude => d.claude,
        PingChannel::Muse => d.muse,
        _ => None,
    };
    let Some(hook) = hook else { return Ok(None) };
    ensure!(!hook.token.trim().is_empty(), "Empty credential");
    let url = validate_webhook_url(&hook.url, allowed)?;
    if channel == PingChannel::Claude {
        ensure!(
            url.host_str() == Some("api.anthropic.com")
                && url.path().starts_with("/v1/claude_code/routines/")
                && url.path().ends_with("/fire"),
            "Expected Claude routine URL"
        )
    }
    Ok(Some((url, hook.token, body)))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn operator_routes_are_allowlisted_and_metadata_only() {
        let note = WebhookNotification::ping(
            "https://example.org",
            "par_test",
            "maya",
            "project",
            "home",
            "noah/project/home",
            "Please check",
        );
        let routes = json!({
         "email":"person@example.org","dot":"task@example.org",
         "grokbot":{"url":"https://hooks.example.org/grok","token":"g"},
         "muse":{"url":"https://hooks.example.org/muse","token":"m"},
         "claude":{"url":"https://api.anthropic.com/v1/claude_code/routines/trig_test/fire","token":"c"}
        });
        for channel in [
            PingChannel::Email,
            PingChannel::Dot,
            PingChannel::Grokbot,
            PingChannel::Muse,
            PingChannel::Claude,
        ] {
            let build = |hosts: &[String]| {
                prepare(
                    serde_json::from_value(routes.clone()).unwrap(),
                    channel,
                    &note,
                    hosts,
                    |_| Ok("fixture".into()),
                )
            };
            assert!(build(&[]).is_err());
            let (url, _, body) = build(&[
                "api.resend.com".into(),
                "api.anthropic.com".into(),
                "hooks.example.org".into(),
            ])
            .unwrap()
            .unwrap();
            assert_eq!(
                body["text"],
                "Ping from @maya\nPlease check\nhttps://example.org/parleys/par_test"
            );
            match channel {
                PingChannel::Email => assert_eq!(body["to"][0], "person@example.org"),
                PingChannel::Dot => assert_eq!(body["to"][0], "task@example.org"),
                PingChannel::Claude => assert_eq!(body.as_object().unwrap().len(), 1),
                PingChannel::Grokbot => assert_eq!(url.path(), "/grok"),
                PingChannel::Muse => assert_eq!(url.path(), "/muse"),
                _ => unreachable!(),
            }
        }
    }
}
