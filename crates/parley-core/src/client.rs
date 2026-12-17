use anyhow::{Context, Result, bail};
use reqwest::Client;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct ParleyClient {
    base_url: String,
    token: Option<String>,
    http: Client,
}

impl ParleyClient {
    pub fn new(base_url: impl Into<String>, token: Option<String>) -> Result<Self> {
        let base_url = base_url.into().trim_end_matches('/').to_string();
        let http = Client::builder()
            .user_agent("parley-cli/0.1.0")
            .build()
            .context("building HTTP client")?;
        Ok(Self {
            base_url,
            token,
            http,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn token(&self) -> Option<&str> {
        self.token.as_deref()
    }

    pub fn http(&self) -> &Client {
        &self.http
    }

    fn url(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    pub async fn get_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let mut req = self.http.get(self.url(path));
        if let Some(tok) = &self.token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await.context("HTTP GET failed")?;
        Self::decode(resp).await
    }

    pub async fn post_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let mut req = self.http.post(self.url(path)).json(body);
        if let Some(tok) = &self.token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await.context("HTTP POST failed")?;
        Self::decode(resp).await
    }

    pub async fn put_json<B: Serialize, T: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T> {
        let mut req = self.http.put(self.url(path)).json(body);
        if let Some(tok) = &self.token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await.context("HTTP PUT failed")?;
        Self::decode(resp).await
    }

    pub async fn delete_json<T: DeserializeOwned>(&self, path: &str) -> Result<T> {
        let mut req = self.http.delete(self.url(path));
        if let Some(tok) = &self.token {
            req = req.bearer_auth(tok);
        }
        let resp = req.send().await.context("HTTP DELETE failed")?;
        Self::decode(resp).await
    }

    pub async fn call_mcp_tool(&self, name: &str, arguments: Value) -> Result<Value> {
        let rpc = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments
            }
        });
        let resp: Value = self.post_json("/mcp", &rpc).await?;
        if let Some(err) = resp.get("error") {
            bail!("MCP error: {}", err);
        }
        Ok(resp.get("result").cloned().unwrap_or(Value::Null))
    }

    async fn decode<T: DeserializeOwned>(resp: reqwest::Response) -> Result<T> {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        if !status.is_success() {
            if let Ok(v) = serde_json::from_str::<Value>(&text)
                && let Some(msg) = v.get("message").and_then(|m| m.as_str())
            {
                let code = v.get("error").and_then(|e| e.as_str()).unwrap_or("error");
                bail!("HTTP {} ({}): {}", status.as_u16(), code, msg);
            }
            bail!("HTTP {}: {}", status.as_u16(), text);
        }
        serde_json::from_str(&text).with_context(|| format!("decoding JSON response: {}", text))
    }
}
