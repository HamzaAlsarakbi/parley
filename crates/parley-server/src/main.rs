use anyhow::{Result, bail};
use chrono::Duration;
use clap::{Parser, Subcommand};
use parley_server::auth::AppState;
use parley_server::build_app;
use parley_server::config::Config;
use std::time::Duration as StdDuration;
use tracing_subscriber::EnvFilter;

#[derive(Parser)]
#[command(name = "parley-server", about = "Parley HTTP, SSE, and MCP server")]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the HTTP, SSE, and hosted MCP server (default)
    Serve,
    /// Print a single-use operator invite URL (valid 24h) if no operator exists
    Bootstrap,
    /// Print a single-use user invite URL (valid 7d)
    Invite {
        #[arg(long = "for")]
        for_name: String,
    },
    /// Print a single-use passkey reset URL (valid 24h)
    Reset {
        #[arg(long)]
        user: String,
    },
    /// Print a session cookie value for tests or recovery
    Session {
        #[arg(long)]
        user: String,
    },
    /// Print a device token (ply_...) for tests or headless setup
    Token {
        #[arg(long)]
        user: String,
        #[arg(long)]
        device: String,
    },
    /// Exit 0 if local /healthz returns 200
    Healthcheck,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let config = Config::from_env()?;

    match cli.command.unwrap_or(Command::Serve) {
        Command::Serve => {
            let state = AppState::new(config.clone())?;
            // Hourly retention sweep (14-day resolved Parley purge + 24h watch_events prune)
            let sweep_state = state.clone();
            tokio::spawn(async move {
                let mut ticker = tokio::time::interval(StdDuration::from_secs(3600));
                loop {
                    ticker.tick().await;
                    if let Ok((p, e)) = sweep_state.db.run_retention_sweep()
                        && (p > 0 || e > 0)
                    {
                        tracing::info!(
                            purged_parleys = p,
                            pruned_watch_events = e,
                            "retention sweep"
                        );
                    }
                }
            });

            let app = build_app(state);
            let listener = tokio::net::TcpListener::bind(&config.listen).await?;
            tracing::info!(listen = %config.listen, public_url = %config.public_url, "parley-server listening");
            axum::serve(listener, app).await?;
        }
        Command::Bootstrap => {
            let state = AppState::new(config.clone())?;
            if state.db.has_operator()? {
                bail!("An operator already exists. Use `parley-server invite --for NAME` instead.");
            }
            let (_id, code, exp) =
                state
                    .db
                    .create_invite("operator", true, None, Duration::hours(24))?;
            println!("{}/invite/{}", config.public_origin, code);
            eprintln!("Valid until {}", exp.to_rfc3339());
        }
        Command::Invite { for_name } => {
            let state = AppState::new(config.clone())?;
            let (_id, code, exp) =
                state
                    .db
                    .create_invite(&for_name, false, None, Duration::days(7))?;
            println!("{}/invite/{}", config.public_origin, code);
            eprintln!("Valid until {}", exp.to_rfc3339());
        }
        Command::Reset { user } => {
            let state = AppState::new(config.clone())?;
            let u = state
                .db
                .get_user_by_username(&user)?
                .ok_or_else(|| anyhow::anyhow!("User '{}' not found", user))?;
            let (_id, code, exp) = state.db.create_reset(&u.id, None)?;
            println!("{}/reset/{}", config.public_origin, code);
            eprintln!("Valid until {}", exp.to_rfc3339());
        }
        Command::Session { user } => {
            let state = AppState::new(config.clone())?;
            let u = state
                .db
                .get_user_by_username(&user)?
                .ok_or_else(|| anyhow::anyhow!("User '{}' not found", user))?;
            let (raw, _) = state.db.create_session(&u.id)?;
            println!("{raw}");
        }
        Command::Token { user, device } => {
            let state = AppState::new(config.clone())?;
            let u = state
                .db
                .get_user_by_username(&user)?
                .ok_or_else(|| anyhow::anyhow!("User '{}' not found", user))?;
            let (_dev, raw) = state.db.create_device_token(&u.id, &device)?;
            println!("{raw}");
        }
        Command::Healthcheck => {
            let port = config.listen.rsplit(':').next().unwrap_or("8080");
            let url = format!("http://127.0.0.1:{port}/healthz");
            let resp = reqwest::get(&url).await?;
            if !resp.status().is_success() {
                bail!("healthcheck failed: HTTP {}", resp.status());
            }
        }
    }
    Ok(())
}
