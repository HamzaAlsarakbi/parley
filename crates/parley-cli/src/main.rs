mod config;
mod mcp_stdio;
mod watch;

use crate::config::{BindingAdapter, CliConfig};
use anyhow::{Result, bail};
use clap::{Parser, Subcommand};
use parley_core::MeResponse;
use parley_core::client::ParleyClient;
use serde_json::{Value, json};
use std::process::ExitCode;
use std::time::Duration;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(
    name = "parley",
    version,
    about = "Parley CLI, MCP bridge, and thread watcher"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Sign in to a Parley server via browser passkey approval
    Login {
        #[arg(long)]
        url: Option<String>,
        #[arg(long)]
        device: Option<String>,
    },
    /// Revoke this machine's device token and forget it locally
    Logout,
    /// Show inbox, approval and follow-up counts without message text
    Status,
    /// Run stdio MCP server backed by the saved device token
    Mcp,
    /// Manage registered permanent threads
    Threads {
        #[command(subcommand)]
        action: ThreadsCmd,
    },
    /// Bind a Parley <project>/<thread> to a local BB, T3 Code, or custom executable adapter
    Bind {
        target: String,
        #[arg(long)]
        bb: Option<String>,
        #[arg(long)]
        t3code: Option<String>,
        #[arg(long)]
        rpc_url: Option<String>,
        #[arg(long)]
        cmd: Option<String>,
        #[arg(last = true)]
        cmd_args: Vec<String>,
    },
    /// Remove a local thread watch binding
    Unbind { target: String },
    /// List local thread watch bindings
    Bindings,
    /// Subscribe to incoming Parleys over outbound SSE and wake bound local threads
    Watch,
    /// Print CLI version
    Version,
}

#[derive(Subcommand)]
enum ThreadsCmd {
    /// List your projects, permanent threads, and local bindings
    Ls,
    /// Register or update a permanent thread
    Register {
        project: String,
        thread: String,
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        description: String,
    },
    /// Grant or revoke access for an invited friend
    Share {
        grantee: String,
        #[arg(long, default_value = "thread")]
        scope: String,
        #[arg(long)]
        project: Option<String>,
        #[arg(long)]
        thread: Option<String>,
        #[arg(long)]
        revoke: bool,
    },
}

#[tokio::main]
async fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("warn")),
        )
        .with_writer(std::io::stderr)
        .init();

    match run().await {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let msg = e.to_string();
            eprintln!("error: {msg}");
            if msg.contains("Not signed in") || msg.contains("HTTP 401") {
                ExitCode::from(3)
            } else {
                ExitCode::from(1)
            }
        }
    }
}

async fn run() -> Result<()> {
    let cli = Cli::parse();
    let mut cfg = CliConfig::load()?;

    match cli.command {
        Command::Version => {
            println!("parley {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Command::Login { url, device } => {
            if let Some(u) = url {
                cfg.server_url = u.trim_end_matches('/').to_string();
            }
            let host = std::env::var("HOSTNAME")
                .or_else(|_| std::env::var("COMPUTERNAME"))
                .unwrap_or_else(|_| "workstation".to_string());
            let device_name = device.unwrap_or_else(|| format!("parley on {host}"));
            let client = ParleyClient::new(&cfg.server_url, None)?;
            let started: Value = client
                .post_json("/api/cli/start", &json!({ "device": device_name }))
                .await?;
            let code = started["code"].as_str().unwrap_or("");
            let verify_url = started["verify_url"].as_str().unwrap_or("");
            let poll_token = started["poll_token"].as_str().unwrap_or("");

            println!("Open: {verify_url}");
            println!("Code: {code}");
            println!("Waiting up to 10 minutes for browser passkey approval...");

            let deadline = tokio::time::Instant::now() + Duration::from_secs(600);
            loop {
                if tokio::time::Instant::now() >= deadline {
                    bail!("Login timed out after 10 minutes");
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
                let poll: Value = client
                    .post_json("/api/cli/poll", &json!({ "poll_token": poll_token }))
                    .await?;
                if poll["status"].as_str() == Some("ok")
                    && let Some(tok) = poll["token"].as_str()
                {
                    cfg.token = Some(tok.to_string());
                    cfg.save()?;
                    println!("Signed in to {}. Token saved.", cfg.server_url);
                    return Ok(());
                }
            }
        }
        Command::Logout => {
            cfg.token = None;
            cfg.save()?;
            println!("Local token removed.");
            Ok(())
        }
        Command::Status => {
            let client = authed_client(&cfg)?;
            let me = tokio::time::timeout(
                Duration::from_secs(10),
                client.get_json::<MeResponse>("/api/me"),
            )
            .await
            .map_err(|_| anyhow::anyhow!("Parley status timed out."))?
            .map_err(|err| {
                // The shared client includes response text in errors. Keep it off the display.
                if err.to_string().starts_with("HTTP 401") {
                    anyhow::anyhow!("Not signed in. Run `parley login` first.")
                } else {
                    anyhow::anyhow!("Parley status unavailable.")
                }
            })?;
            println!(
                "Inbox: {}\nNeeds approval: {}\nNeeds follow-up: {}",
                me.counts.inbox, me.counts.needs_approval, me.counts.needs_follow_up
            );
            Ok(())
        }
        Command::Mcp => {
            let client = authed_client(&cfg)?;
            mcp_stdio::run_stdio_mcp(client).await
        }
        Command::Threads { action } => {
            let client = authed_client(&cfg)?;
            match action {
                ThreadsCmd::Ls => {
                    let resp: Value = client.get_json("/api/projects").await?;
                    if let Some(projs) = resp["projects"].as_array() {
                        if projs.is_empty() {
                            println!("No threads registered yet.");
                        }
                        for p in projs {
                            let pslug = p["slug"].as_str().unwrap_or("");
                            println!("{pslug}");
                            if let Some(threads) = p["threads"].as_array() {
                                for t in threads {
                                    let tslug = t["slug"].as_str().unwrap_or("");
                                    let avail = t["availability"].as_str().unwrap_or("idle");
                                    let key = format!("{pslug}/{tslug}");
                                    let bound = if cfg.bindings.contains_key(&key) {
                                        " [bound]"
                                    } else {
                                        ""
                                    };
                                    println!("  {tslug} ({avail}){bound}");
                                }
                            }
                        }
                    }
                    Ok(())
                }
                ThreadsCmd::Register {
                    project,
                    thread,
                    title,
                    description,
                } => {
                    let resp: Value = client
                        .post_json(
                            &format!("/api/projects/{project}/threads"),
                            &json!({
                                "slug": thread,
                                "title": title,
                                "description": description
                            }),
                        )
                        .await?;
                    println!(
                        "Registered {}",
                        resp["thread"]["address"].as_str().unwrap_or("thread")
                    );
                    Ok(())
                }
                ThreadsCmd::Share {
                    grantee,
                    scope,
                    project,
                    thread,
                    revoke,
                } => {
                    let _: Value = client
                        .put_json(
                            "/api/sharing",
                            &json!({
                                "grantee": grantee,
                                "scope": scope,
                                "project": project,
                                "thread": thread,
                                "grant": if revoke { "revoke" } else { "allow" }
                            }),
                        )
                        .await?;
                    println!(
                        "{} {} access for @{grantee}",
                        if revoke { "Revoked" } else { "Granted" },
                        scope
                    );
                    Ok(())
                }
            }
        }
        Command::Bind {
            target,
            bb,
            t3code,
            rpc_url,
            cmd,
            cmd_args,
        } => {
            if target.matches('/').count() != 1 {
                bail!("Target must be <project>/<thread> (for example jobify/dutch-helper)");
            }
            let adapter = if let Some(thread_id) = bb {
                BindingAdapter::Bb { thread_id }
            } else if let Some(thread_id) = t3code {
                BindingAdapter::T3code { thread_id, rpc_url }
            } else if let Some(executable) = cmd {
                BindingAdapter::Cmd {
                    executable,
                    args: cmd_args,
                }
            } else {
                bail!("Provide one of --bb <thr_id>, --t3code <thread_id>, or --cmd <executable>");
            };
            cfg.bindings.insert(target.clone(), adapter);
            cfg.save()?;
            println!("Bound {target}");
            Ok(())
        }
        Command::Unbind { target } => {
            if cfg.bindings.remove(&target).is_some() {
                cfg.save()?;
                println!("Unbound {target}");
            } else {
                println!("No binding for {target}");
            }
            Ok(())
        }
        Command::Bindings => {
            if cfg.bindings.is_empty() {
                println!("No local watch bindings.");
            } else {
                for (k, v) in &cfg.bindings {
                    println!("{k} -> {:?}", v);
                }
            }
            Ok(())
        }
        Command::Watch => {
            let client = authed_client(&cfg)?;
            watch::run_watch(cfg, client).await
        }
    }
}

fn authed_client(cfg: &CliConfig) -> Result<ParleyClient> {
    let token = cfg
        .token
        .clone()
        .ok_or_else(|| anyhow::anyhow!("Not signed in. Run `parley login` first."))?;
    ParleyClient::new(&cfg.server_url, Some(token))
}
