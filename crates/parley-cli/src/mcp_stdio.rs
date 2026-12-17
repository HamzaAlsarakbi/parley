use anyhow::Result;
use parley_core::client::ParleyClient;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// Stdio JSON-RPC 2.0 MCP server proxying directly to the hosted `/mcp` endpoint
/// so stdio clients and remote Streamable HTTP clients share identical tools and schemas.
pub async fn run_stdio_mcp(client: ParleyClient) -> Result<()> {
    let stdin = BufReader::new(tokio::io::stdin());
    let mut stdout = tokio::io::stdout();
    let mut lines = stdin.lines();

    while let Some(line) = lines.next_line().await? {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let req: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                let err = json!({
                    "jsonrpc": "2.0",
                    "id": null,
                    "error": { "code": -32700, "message": format!("Parse error: {e}") }
                });
                stdout.write_all(err.to_string().as_bytes()).await?;
                stdout.write_all(b"\n").await?;
                stdout.flush().await?;
                continue;
            }
        };

        // Notifications (no id) do not emit a JSON-RPC reply
        if req.get("id").is_none()
            && req
                .get("method")
                .and_then(|m| m.as_str())
                .is_some_and(|m| m.starts_with("notifications/"))
        {
            continue;
        }

        let resp: Value = match client.post_json("/mcp", &req).await {
            Ok(v) => v,
            Err(e) => json!({
                "jsonrpc": "2.0",
                "id": req.get("id").cloned().unwrap_or(Value::Null),
                "error": { "code": -32000, "message": e.to_string() }
            }),
        };

        stdout.write_all(resp.to_string().as_bytes()).await?;
        stdout.write_all(b"\n").await?;
        stdout.flush().await?;
    }
    Ok(())
}
