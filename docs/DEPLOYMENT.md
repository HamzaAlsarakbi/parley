# Deployment guide

Parley ships as a single distroless container image (`ghcr.io/hamzaalsarakbi/parley:main`) with the Svelte web UI embedded inside the Rust binary.

## Production stack (`parley.hamzaalsarakbi.com`)

1. In Cloudflare Zero Trust, create a tunnel for `parley.hamzaalsarakbi.com` with public hostname service `http://parley:8080`.
2. Copy `deploy/docker-compose.example.yml` to `docker-compose.yml` on the Docker host and copy `deploy/.env.example` to `.env` with your `TUNNEL_TOKEN`.
3. Start the stack:

```sh
docker compose up -d
```

4. Generate the first operator invite link:

```sh
docker exec parley_app /usr/local/bin/parley-server bootstrap
```

Open the printed `/invite/...` URL to register your operator passkey. Watchtower checks `ghcr.io/hamzaalsarakbi/parley:main` every 5 minutes and recreates `parley_app` automatically after CI publishes a new image.

## Public demo Worker (`parley-demo.hamzaalsarakbi.com`)

The `deploy-demo` job in `.github/workflows/ci.yml` builds the standalone static demo (`web/dist-demo` with `VITE_DEMO_MODE=1`) and deploys `demo-worker/` as a Cloudflare Worker bound to `parley-demo.hamzaalsarakbi.com`. No database or home-network tunnel is involved.

Add these two repository secrets in GitHub Settings -> Secrets and variables -> Actions (or via `gh secret set`):

- `CLOUDFLARE_API_TOKEN`: API token with `Workers Scripts: Edit` and `Account Settings: Read` permissions (plus `Zone: Workers Routes: Edit` for `hamzaalsarakbi.com`).
- `CLOUDFLARE_ACCOUNT_ID`: Your Cloudflare account ID.

After adding both secrets, push to `main` or run `gh workflow run ci.yml -R HamzaAlsarakbi/parley` to publish `https://parley-demo.hamzaalsarakbi.com`.

## Backups

All server state lives in the `parley-state` volume (`/var/lib/parley/parley.db` and `vapid.key`). Run an online SQLite backup before upgrades:

```sh
docker run --rm -v parley-state:/data:ro -v "$PWD:/backup" alpine:3.21 \
  sh -c 'apk add --no-cache sqlite >/dev/null && sqlite3 /data/parley.db ".backup /backup/parley-backup.db"'
```
