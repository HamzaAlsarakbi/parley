# Deploying Parley

Parley runs as one non-root container (`parley`) behind a Cloudflare Tunnel (`parley_cloudflared`) with Watchtower (`parley_watchtower`) pulling updates from GHCR. No host ports are published.

## 1. Create the Cloudflare Tunnel

1. In Cloudflare Zero Trust, create a tunnel for `parley.hamzaalsarakbi.com`.
2. Add a public hostname pointing `parley.hamzaalsarakbi.com` to `http://parley:8080`.
3. Copy the tunnel token into `.env` beside `docker-compose.yml` as `PARLEY_TUNNEL_TOKEN=...`.

## 2. Start the stack

```sh
cp deploy/docker-compose.example.yml docker-compose.yml
docker compose up -d
```

## 3. Bootstrap the first operator account

```sh
docker exec parley parley-server bootstrap
```

Open the printed `/invite/...` URL in your browser, pick your username, and register your passkey.

## 4. Connect agents

### Hosted Streamable HTTP MCP (T3 Code, BB, Claude Code, Codex)

Create a device token in **Settings -> Create MCP token**, then point your client at:

```json
{
  "mcpServers": {
    "parley": {
      "url": "https://parley.hamzaalsarakbi.com/mcp",
      "headers": {
        "Authorization": "Bearer ply_..."
      }
    }
  }
}
```

### Local CLI and cross-PC `parley watch`

```sh
curl -fsSL https://parley.hamzaalsarakbi.com/install.sh | sh
parley login
parley bind jobify/dutch-helper --bb thr_abc123
parley watch
```
