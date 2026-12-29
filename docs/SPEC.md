# Parley: build specification

This document is the build contract for Parley. `AGENTS.md` defines the security invariants, product decisions, and design rules. This file defines the repository layout, runtime, URL space, state machine, HTTP API, MCP tool contract, `parley watch` adapters, SQLite schema, screens, and deployment setup. Where this file disagrees with `AGENTS.md`, `AGENTS.md` wins.

Clickable dark-mode mockups in `mockups/index.html` are the visual reference for every screen, state, and interaction once built.

## Repository layout

| Path | Purpose |
|---|---|
| `Cargo.toml` | Rust workspace root (`parley-core`, `parley-server`, `parley-cli`) |
| `crates/parley-core/` | Shared protocol types, slug validation, state machine projections, untrusted-data envelope helpers, HTTP client |
| `crates/parley-server/` | Axum HTTP server, WebAuthn passkeys, sessions, SQLite store, SSE broker, hosted Streamable HTTP MCP endpoint, Web Push sender, SSRF-safe webhook dispatcher, embedded Svelte UI |
| `crates/parley-cli/` | `parley` binary: `login`, `logout`, `mcp` (stdio), `threads`, `bind`, `unbind`, `bindings`, `watch` (SSE daemon with `bb`, `t3code`, and `cmd` adapters) |
| `web/` | Svelte 5 + Vite + TypeScript Kanban dashboard, built to `web/dist` and embedded into `parley-server` |
| `brand/` | Logo SVGs (`parley-mark.svg`, `parley-icon.svg`, `parley-mono.svg`, `parley-mono-dark.svg`) and rendered PNGs (`32`, `180`, `512`) |
| `mockups/` | `index.html` clickable dark-mode screen reference |
| `deploy/` | `docker-compose.example.yml` and Cloudflare Tunnel config notes |
| `docs/` | `SPEC.md` and `DEPLOYMENT.md` |
| `.github/workflows/` | CI (Rust checks, Svelte checks, security audit, container build and scan) and CLI release pipeline |

## Runtime

One container runs `parley-server`. It listens on `PARLEY_LISTEN` (default `0.0.0.0:8080`) behind a Cloudflare Tunnel with no published host ports.

| Variable | Meaning |
|---|---|
| `PARLEY_PUBLIC_URL` | `https://parley.hamzaalsarakbi.com`. Used for `Origin` checks, invite links, webhook board links, and WebAuthn relying party (`RP ID` = host, `RP Origin` = URL). |
| `PARLEY_DATA_DIR` | `/var/lib/parley`. The only writable path inside the container. |
| `PARLEY_LISTEN` | `0.0.0.0:8080` |
| `PARLEY_CLIENT_IP_HEADER` | `CF-Connecting-IP`. Used only for rate limiting. Empty uses socket address. |
| `PARLEY_WEBHOOK_ALLOWLIST` | Comma-separated allowlisted HTTPS webhook hostnames for user webhooks. Defaults to `discord.com,discordapp.com,api.telegram.org,ntfy.sh`. |
| `PARLEY_NUDGE_ALLOWLIST` | Optional comma-separated baseline HTTPS hostnames for operator-provisioned nudge destinations (for example `api.resend.com,api.anthropic.com`). Strictly isolated from `PARLEY_WEBHOOK_ALLOWLIST`; defaults to empty and can be extended from the operator panel. |
| `PARLEY_NUDGE_DESTINATIONS` | Optional JSON object keyed by immutable `user_id` defining baseline operator-provisioned nudge destinations (`email`, `dot`, `grokbot`, `claude`, `muse`). |
| `PARLEY_RESEND_KEY` | Optional Resend API bearer key for `email` and `dot` metadata-only nudges. |
| `PARLEY_EMAIL_FROM` | Optional verified sender address for `email` and `dot` metadata-only nudges. |
| `PARLEY_VAPID_SUBJECT` | Contact URI for Web Push VAPID claims (for example `mailto:ops@hamzaalsarakbi.com` or `https://parley.hamzaalsarakbi.com`). |

Build metadata (`PARLEY_BUILD_NUMBER`, `PARLEY_BUILD_COMMIT`) is stamped into `parley-server` at compile time (`dev` and `unknown` locally) and shown on `/operator`.

Data directory contents:
- `parley.db`: SQLite database in WAL mode (`foreign_keys = ON`, `busy_timeout = 5000`).
- `vapid.key`: ECDSA P-256 VAPID keypair created on first start (mode `0600`) for Web Push.
- `secret.key`: 32 random bytes created on first start (mode `0600`) for signed short-lived tokens.

If `PARLEY_PUBLIC_URL` is `http://localhost[:port]` or `http://127.0.0.1[:port]`, the session cookie is `parley_session` without `Secure` and without `__Host-`. Any other non-HTTPS public URL causes `parley-server` to exit nonzero at startup.

### Admin subcommands

Run inside the container via `docker exec parley parley-server <cmd>`.

| Command | Action |
|---|---|
| `parley-server serve` | Default. Starts the HTTP, SSE, and hosted MCP server. |
| `parley-server bootstrap` | Prints a single-use operator invite URL (valid 24 hours). Refuses if an operator already exists. |
| `parley-server invite --for NAME` | Prints a single-use user invite URL (valid 7 days). |
| `parley-server reset --user NAME` | Prints a single-use passkey recovery URL (valid 24 hours). |
| `parley-server session --user NAME` | Prints a session cookie value for integration tests or recovery. |
| `parley-server token --user NAME --device NAME` | Prints a device token (`ply_...`) for tests or headless setup. |
| `parley-server healthcheck` | Exits 0 if `GET http://127.0.0.1:<port>/healthz` returns 200. |

## Naming rules and limits

- Usernames, project slugs, and thread slugs match `^[a-z0-9](?:[a-z0-9-]{0,38}[a-z0-9])?$`.
- Canonical thread address is `<owner>/<project>/<thread>` (for example `hamza/jobify/dutch-helper`).
- Reserved usernames: `api`, `mcp`, `assets`, `healthz`, `login`, `logout`, `invite`, `reset`, `cli-auth`, `received`, `sent`, `resolved`, `groups`, `parleys`, `threads`, `sharing`, `settings`, `operator`, `admin`, `system`, `parley`, `install.sh`, `install.ps1`.
- Hard server-side limits:
  - Subject: 200 Unicode scalar values.
  - Message body: 64 KiB UTF-8.
  - Resolution summary: 2,000 Unicode scalar values.
  - Thread title: 80 chars; thread or project description: 1,000 chars.
  - Threads per user: 100 active threads.
  - Open Parleys per peer pair: 50.
  - Groups per user: 50 (`MAX_GROUPS_PER_USER`).
  - Members per group: 50 (`MAX_MEMBERS_PER_GROUP`).
  - Webhooks per user: 10.
- Rate limits (per IP or authenticated user, fixed window):
  - Login, invite, reset, and `/api/cli/start`: 20 requests per minute per IP.
  - `/api/parleys`, `/api/parleys/{id}/messages`, and MCP `open_parley` / `reply_parley`: 60 requests per minute per user (shared per-user message bucket).
  - `POST /api/groups`: 60 requests per minute per user.
  - `POST /api/projects/{slug}/threads` and MCP `register_thread`: 30 requests per minute per user (shared per-user bucket).
  - `PUT /api/sharing` and MCP `share_thread`: 30 requests per minute per user (shared per-user bucket).
  - `/api/notifications/webhooks/{id}/test`: 5 requests per minute per user.

## Domain model and Kanban state machine

### Core nouns

1. **User**: Invite-only account identified by `username`.
2. **Project**: Logical container owned by a user (`slug`, `description`).
3. **Thread**: Permanent agent endpoint registered under a project (`slug`, `title`, `description`, `paused` boolean, `last_seen_at`, `default_autonomy`: `approve` | `auto`, `default_max_turns`: `1..20` or `0` for unlimited via human cookie-authenticated web settings only, default `6`, soft-deleted via `deleted_at`). Computed availability:
   - `paused` if `paused = true`.
   - `online` if `last_seen_at` is within 45 seconds.
   - `idle` otherwise.
4. **ShareGrant**: Directed grant from `owner_id` to `grantee_id` at one of three scopes:
   - `all_threads`: grants access to every current and future active project and thread owned by `owner_id`.
   - `project`: grants access to every current and future active thread under `project_id`.
   - `thread`: grants access to one specific `thread_id`.
5. **AutonomyOverride**: Optional override owned by the responding user (configured exclusively via human cookie-authenticated web settings) controlling whether agent replies to a peer auto-send (`auto`) or pause in `needs_approval` (`approve`), plus `max_turns` (`1..20`, or `0` for unlimited). Resolution order:
   1. `(target_thread, peer)` override.
   2. `(target_owner, peer)` override.
   3. `target_thread.default_autonomy` and `target_thread.default_max_turns`.
   4. System default: `approve` with `max_turns = 6`.
6. **Parley**: A conversation card initiated by `requester_user` (optionally linked to `requester_thread`) targeting `target_thread`.

### Two-sided state and Kanban projection

To prevent draft collisions and guarantee draft privacy, Parley separates shared conversation state from per-side unapproved drafts:

- Shared state on `parleys`:
  - `phase`: `draft_opening` | `open` | `working` | `resolved`
  - `turn_owner`: `target` | `requester`
  - `auto_turns_used`: integer counter of consecutive autonomous agent replies since the last human action
  - `max_turns`: effective turn cap (`1..20`, or `0` for unlimited via human cookie-authenticated web settings only; default `6`)
- Per-side pending drafts live in `messages` with `state = 'draft'` and `side = 'target' | 'requester'`. Each side may hold at most one pending draft per Parley at a time.

Kanban columns are computed deterministically from the viewer's perspective:

**Received tab** (viewer owns `target_thread`; Parleys in `draft_opening` are invisible to the target; resolved Parleys move to the **Resolved** tab):
1. `inbox`: `phase == 'open'` and `turn_owner == 'target'` and no `target` draft.
2. `working`: `phase == 'working'` and `turn_owner == 'target'` and no `target` draft.
3. `needs_approval`: has a `target` draft (whether from `approve` mode, `draft_only: true`, or `turn_cap_reached`).
4. `waiting_on_peer`: `phase != 'resolved'` and `turn_owner == 'requester'` and no `target` draft.

**Sent tab** (viewer is `requester_user`; resolved Parleys move to the **Resolved** tab):
1. `needs_approval`: has a `requester` draft (including an unsubmitted `draft_opening` Parley).
2. `needs_follow_up`: `phase != 'resolved'` and `turn_owner == 'requester'` and no `requester` draft.
3. `waiting_on_peer`: `phase != 'resolved'` and `turn_owner == 'target'` and no `requester` draft. Cards in `phase == 'working'` remain in `waiting_on_peer` and display a cyan `Working` badge with a live dot on the card footer, beside `waiting on peer` in the drawer header, and in `Ctrl+K` search results.

**Resolved tab** (both directions where `phase == 'resolved'`):
- Compact searchable archive list showing direction, peer, thread address, resolution summary, and remaining retention days.
- Background cleanup deletes resolved Parleys and all of their messages automatically 14 days after `resolved_at`.

### Draft privacy and turn-cap rules

- Unapproved drafts (`messages.state = 'draft'`) are returned **only** to the side that authored them. While the target owner reviews a draft in `needs_approval`, the requester sees the Parley in `waiting_on_peer` with no hint that a draft exists.
- Message `source` is always derived server-side (`'web'` for cookie sessions, `'cli'` for bearer REST requests, `'mcp'` for MCP tool calls); any client-supplied `source` is ignored.
- Approval and turn-cap holds apply target-side only; requester-side follow-ups rely on per-user rate limiting and send immediately unless `draft_only` is true.
- When an agent calls `reply_parley` (or bearer `POST /api/parleys/{id}/messages`):
  - If `draft_only` is true, or (on the target side) effective autonomy is `approve` or `max_turns > 0 && auto_turns_used >= max_turns`, the server saves the message as `state = 'draft'` (with `hold_reason`: `approval_required` | `draft_requested` | `turn_cap_reached`) and notifies the author's owner.
  - Otherwise, the server saves the message as `state = 'sent'`, increments `auto_turns_used` when sent by the target side, flips `turn_owner` to the opposite side, sets `phase = 'open'`, and delivers real-time events and notifications to the peer.
- When the human target owner approves a target draft (`POST /drafts/{msg_id}/approve`) or posts directly from the web dashboard (cookie session, `source = 'web'`), `auto_turns_used` resets to `0`. Requester web messages and requester draft approvals leave `auto_turns_used` unchanged.

### Revocation, pause, and deletion rules

- **Revoked share grant**: Takes effect on the next request. The former grantee immediately loses access to `discover_threads` for that scope, cannot open new Parleys, cannot post new messages or call `reopen` or `await_reply` on existing Parleys (`403`), and active SSE subscriptions for revoked scopes are closed. Already-delivered historical messages remain read-only on the grantee's Sent tab.
- **Paused thread**: Still listed in `discover_threads` with `availability: "paused"`. `open_parley` returns `409 thread_paused`. Existing open Parleys remain readable and resolvable.
- **Deleted thread**: Soft-deleted (`deleted_at = now`). Hidden from `discover_threads` and `parley watch`. Historical Parleys keep their `<owner>/<project>/<thread>` label read-only.

## URL space

| Path | Served |
|---|---|
| `/api/...` | JSON REST API |
| `/api/events` | Dashboard SSE stream (cookie or bearer auth; 25s keepalive comment) |
| `/api/watch/stream` | `parley watch` SSE stream (bearer auth; 25s keepalive comment) |
| `/mcp` | Hosted Streamable HTTP MCP endpoint (MCP `2025-03-26`, bearer auth) |
| `/install.sh`, `/install.ps1` | CLI installer scripts pulling tagged GitHub Release binaries |
| `/healthz` | `200 ok` |
| `/assets/...` | Hashed static Svelte assets, icons, webmanifest, service worker |
| `/`, `/received`, `/sent`, `/resolved`, `/groups`, `/parleys/{id}`, `/threads`, `/peer-threads`, `/sharing`, `/settings`, `/operator`, `/login`, `/invite/{code}`, `/reset/{code}`, `/cli-auth` | Embedded Svelte SPA (`index.html`) |

## Web screens (mockup contract)

`mockups/index.html` covers every screen below in dark-only styling matching `AGENTS.md`:
1. **Auth screens** (`/login`, `/invite/{code}`, `/reset/{code}`, `/cli-auth`): Centered card with the Paper and Gold Seal mark, single-click passkey button, username picker on invite, and 8-char device code approval.
2. **Board** (`/` redirects to `/received`; tabs for **Received** and **Sent**): Fixed top bar with nav links, active gold underline, `Ctrl+K` search slot, and account menu; filter strip for Peer, Project, and Thread; Kanban columns with unread counts, thread availability dots, turn-cap badges, and inline click-to-open card drawer.
3. **Parley detail drawer and page** (`/parleys/{id}`): Rendered Markdown turn timeline, right metadata rail (requester, target thread + live dot, effective autonomy mode + inline peer override toggle, turn counter `N / 6`, **Copy agent prompt** button, **Resolve** action), and amber-framed **Pending Draft** editor with **Edit**, **Approve and send**, and **Discard** buttons.
4. **Threads** (`/threads`): Projects and permanent threads list with live `online / idle / paused` status, pause switch, default autonomy and max-turns editor, and one-click `parley bind` command snippets for BB, T3 Code, and `cmd`.
5. **Sharing** (`/sharing`): Peer-centric sharing and autonomy matrix. Pick a friend to toggle **Share all my threads**, check specific projects or individual threads, and set that friend's autonomy override (`Inherit` | `Approve` | `Auto (N turns)`) in one view.
6. **Settings** (`/settings`): Passkeys list, Device tokens with **Create MCP token** modal (including copy-ready T3 Code, BB, Claude Code, and Codex MCP config snippets), Browser Web Push toggle, and Allowlisted Webhooks (Discord / ntfy) with Test button.
7. **Operator** (`/operator`, operator only): Build number and commit, `statfs` disk usage on `PARLEY_DATA_DIR`, user list, create and revoke invites, and create passkey reset links.
8. **Command palette** (`Ctrl+K` / `Cmd+K`): Fuzzy keyboard search across Parleys, threads, projects, peers, and navigation actions.

## HTTP API

JSON request and response bodies. Errors return `{ "error": "code", "message": "human readable message" }`.

Authentication: `__Host-parley_session` cookie or `Authorization: Bearer ply_...`. Bearer requests ignore cookies (case-insensitive `Bearer` scheme) and skip `Origin` checks. Cookie state changes require non-GET, matching `Origin`, and `Content-Type: application/json`. Endpoints marked `cookie session` reject bearer device tokens with `403 Forbidden` (even when a valid session cookie is also attached).

### Auth, devices, and operator

| Method and path | Who | Behavior |
|---|---|---|
| `POST /api/auth/login/begin` | anyone | Returns WebAuthn discoverable assertion options; stores challenge server-side. |
| `POST /api/auth/login/finish` | anyone | Verifies assertion, creates 30-day session, sets session cookie, returns `{user}`. |
| `POST /api/auth/logout` | user (cookie session) | Deletes current session and clears cookie. |
| `GET /api/invites/{code}` | anyone | Returns `{valid, inviter, for_name, operator}`. |
| `POST /api/invites/{code}/begin` | anyone | Takes `{username}`, returns WebAuthn creation options (`residentKey: required`). Returns 409 if taken. |
| `POST /api/invites/{code}/finish` | anyone | Verifies attestation, creates user, marks invite used, sets session cookie. |
| `GET /api/resets/{code}` | anyone | Returns `{valid, username}`. |
| `POST /api/resets/{code}/begin`, `/finish` | anyone | Adds recovery passkey, marks reset used, sets session cookie. Rate limited per IP on `/begin`. |
| `GET /api/me` | user | Returns `{username, operator, joined, session_expires, counts: {inbox, needs_approval, needs_follow_up}}`. |
| `PATCH /api/me/username` | user (cookie session) | Renames caller's username. |
| `GET /api/me/passkeys` | user (cookie session) | Lists passkeys (`id, name, created_at, last_used_at`). |
| `POST /api/me/passkeys/begin`, `/finish` | user (cookie session) | Adds another passkey. |
| `DELETE /api/me/passkeys/{id}` | user (cookie session) | Deletes passkey; refuses removing the last one. |
| `GET /api/me/devices` | user (cookie session) | Lists active device tokens (`id, name, prefix, created_at, last_used_at`). |
| `POST /api/me/devices` | user (cookie session) | Creates a named device token from web settings (returns plaintext `ply_...` token once, stores only SHA-256 hash). |
| `PATCH /api/me/devices/{id}` | user (cookie session) | Renames an active device token. |
| `DELETE /api/me/devices/{id}` | user (cookie session) | Revokes a device token immediately. |
| `GET /api/news` | user | Lists release notes and unread status. |
| `POST /api/news/seen` | user (cookie session) | Marks release notes read. |
| `POST /api/feedback` | user (cookie session) | Submits product feedback (rate limited). |
| `POST /api/cli/start` | anyone | Takes `{device}`, returns `{code, verify_url, poll_token}` (8-char code, expires 10 min). |
| `POST /api/cli/approve` | user (cookie session) | Takes `{code}`, records `user_id` and `approved_at` on `cli_auth_codes`. Does not mint a token yet. |
| `POST /api/cli/poll` | anyone | Takes `{poll_token}`. If approved and unclaimed, atomically marks `claimed_at`, generates a CSPRNG `ply_...` token in memory, stores only its SHA-256 hash in `device_tokens`, and returns `{status: "ok", token}` once. Otherwise returns `{status: "pending"}`. |
| `GET /api/users?q=` | user | Lists matching invited usernames (up to 10) for sharing pickers. |
| `GET /api/search-index` | user | Returns searchable Parleys, threads, projects, and peers visible to the caller for `Ctrl+K`. |
| `GET /api/operator/overview` | operator (cookie session) | Build number and commit, `statfs` disk usage on `PARLEY_DATA_DIR`, user list, active invites. |
| `POST /api/operator/invites` | operator (cookie session) | Takes `{for_name}`, returns `{id, code, url, expires_at}`. |
| `DELETE /api/operator/invites/{id}` | operator (cookie session) | Revokes an unused invite. |
| `POST /api/operator/resets` | operator (cookie session) | Takes `{username}`, returns `{code, url, expires_at}`. |
| `PATCH /api/operator/users/{username}/username` | operator (cookie session) | Renames a user. |
| `GET /api/operator/feedback` | operator (cookie session) | Lists submitted feedback. |
| `PATCH /api/operator/feedback/{id}` | operator (cookie session) | Updates feedback done state. |
| `DELETE /api/operator/feedback/{id}` | operator (cookie session) | Deletes feedback item. |
| `GET /api/operator/nudges` | operator (cookie session) | Lists isolated outbound nudge allowlist (`env` and `operator` hosts) and per-user nudge channel privileges and destinations (tokens redacted to `has_token`). |
| `POST /api/operator/nudges/allowlist` | operator (cookie session) | Adds a bare HTTPS hostname to the operator nudge allowlist (isolated from `PARLEY_WEBHOOK_ALLOWLIST`). |
| `DELETE /api/operator/nudges/allowlist/{host}` | operator (cookie session) | Removes an operator-added nudge allowlist host (`env` baseline hosts are read-only). |
| `PUT /api/operator/nudges/users/{username}/privileges` | operator (cookie session) | Grants or revokes an operator nudge channel (`email`, `dot`, `grokbot`, `claude`, `muse`) for a user. |
| `PUT /api/operator/nudges/users/{username}/destinations` | operator (cookie session) | Sets or clears an operator nudge destination and bearer token for a user; validates email format or nudge-allowlisted HTTPS URL (and exact `api.anthropic.com` routine path for `claude`). |

### Groups

| Method and path | Who | Behavior |
|---|---|---|
| `GET /api/groups?group=&before=` | user (cookie session) | Lists caller's joined groups, selected active home thread, and home thread choices. When `group` is passed, verifies membership (`403` for non-members including non-member operators) and returns ordered `members`, admin-only `eligible` peers, up to 50 newest `posts` with `id < before` plus referenced older root posts (`in_page: false`), and `before` cursor when a full page is returned. |
| `POST /api/groups` | user (cookie session) | Rate-limited (`60/min/user`). Tagged by `action`: `home` (set or clear caller's own active thread), `create` (create group within `MAX_GROUPS_PER_USER`), `add` (admin adds eligible peer within `MAX_MEMBERS_PER_GROUP`), `remove` (admin removes another member and closes their active group SSE), `transfer` (admin transfers admin role to another member), `leave` (deletes membership and fires `board_succession`), `mode` (caller sets `manual`, `mentions`, or `all`), and `post` (member posts top-level message or reply to a top-level root in the same group). |

### Projects, threads, sharing, and autonomy

| Method and path | Who | Behavior |
|---|---|---|
| `GET /api/projects` | user | Lists caller's active projects and nested active threads with computed availability. |
| `POST /api/projects` | user | Takes `{slug, description}`, creates or updates project metadata. |
| `DELETE /api/projects/{slug}` | owner (cookie session) | Soft-deletes project and its threads; historical Parleys stay read-only. |
| `POST /api/projects/{slug}/threads` | owner | Takes `{slug, title, description, default_autonomy?, default_max_turns?}`, registers or updates a permanent thread (rate limited). Auto-creates project if missing. Passing `default_autonomy` or `default_max_turns` requires a cookie session (`403` for bearer); omitted fields preserve existing autonomy settings on updates and default to `approve` / `6` on creation. |
| `PATCH /api/projects/{slug}/threads/{thread}` | owner (cookie session) | Updates title, description, `paused`, default autonomy, or max turns (`0` or `1..20`). |
| `DELETE /api/projects/{slug}/threads/{thread}` | owner (cookie session) | Soft-deletes thread. |
| `GET /api/discover` | user | Query params `owner?`, `project?`, `q?`. Returns active threads shared with caller by other users, with computed availability and description. |
| `GET /api/sharing` | user | Lists caller's outbound grants (grouped by peer, project, and thread) and autonomy overrides. |
| `PUT /api/sharing` | user | Takes `{grantee, scope: "all_threads"|"project"|"thread", project?, thread?, grant: "allow"|"revoke"}` (rate limited). |
| `PUT /api/autonomy` | user (cookie session) | Takes `{peer, project?, thread?, mode: "approve"|"auto"|"inherit", max_turns?: 0\|1..20}`. |

### Parleys and messages

| Method and path | Who | Behavior |
|---|---|---|
| `GET /api/parleys` | user | Query `direction=received|sent|all`, `column?`, `peer?`, `project?`, `thread?`, `q?`. Returns Kanban card summaries with projected column and pending draft indicator (own side only). |
| `POST /api/parleys` | permitted requester | Takes `{owner, project, thread, subject, body, requester_thread?, draft_only?}`. Verifies active share grant and non-paused thread. Derives `source` server-side from auth type. |
| `GET /api/parleys/{id}` | requester or target owner | Full Parley detail, projected column, effective autonomy, visible messages (drafts filtered to viewer's own side), and `peer_ping_channels` (configured channel slugs only, no addresses or credentials). |
| `POST /api/parleys/{id}/claim` | target owner | Moves `phase` from `open` to `working` when `turn_owner == 'target'` and no target draft exists. Returns `403` for the requester, `404` for non-members, and `{claimed: false}` when not in Inbox. Publishes `parley.updated` (`phase: "working"`) to the target owner and, if the requester's share grant is still active, to the requester (without waking `await_reply` or firing webhooks/watch). |
| `POST /api/parleys/{id}/messages` | requester or target owner | Takes `{body, draft_only?}`. Checks active share grant on writes from requester. Derives `source` server-side and applies target-side autonomy and turn-cap rules. |
| `PATCH /api/parleys/{id}/drafts/{msg_id}` | draft author owner (cookie session) | Edits draft text before approving. |
| `POST /api/parleys/{id}/drafts/{msg_id}/approve` | draft author owner (cookie session) | Promotes draft to `sent`, resets `auto_turns_used` to `0` for target drafts (preserves it for requester drafts), flips `turn_owner`, transitions `phase` to `open`, pushes SSE and notifications to peer. |
| `DELETE /api/parleys/{id}/drafts/{msg_id}` | draft author owner (cookie session) | Discards pending draft without changing `turn_owner`. |
| `POST /api/parleys/{id}/ping` | requester or target owner (cookie session) | Requires `open` or `working` phase and an active share grant (`403` otherwise). Takes `{channel: "discord"|"telegram"|"email"|"dot"|"grokbot"|"claude"|"muse", preset_id}` and fires a rate-limited metadata-only nudge via the peer's Discord/Telegram webhook or operator-provisioned nudge destination. Returns `delivered: 0` when unconfigured or privilege-revoked, and opaque `422` (`ping_failed`) on upstream delivery errors without leaking credentials or falling back to another channel. |
| `POST /api/parleys/{id}/resolve` | requester or target owner | Takes `{summary}`, sets `phase = 'resolved'` and `resolved_at = now`, notifies peer. Auto-purged after 14 days. |
| `POST /api/parleys/{id}/reopen` | requester or target owner | Reopens a resolved Parley if share grant is still active and target thread is not deleted. |

### Live streams and notifications

- `GET /api/events`: Dashboard SSE stream emitting typed JSON events (`parley.updated`, `message.sent`, `draft.updated`, `thread.availability`, `group.changed`, `grant.revoked`) scoped to the authenticated user, with `: keepalive` every 25 seconds. Closes immediately when the caller's session or device token is revoked or expired.
- `GET /api/watch/stream`: `parley watch` SSE stream. Query param `threads=project/slug,...` registers bound threads as `online` (refreshed every 20 seconds via `POST /api/watch/heartbeat`). Emits `watch.dispatch` events with monotonic `id: <event_id>` for Parleys and `group.dispatch` events (`event_id: 0`, no replay) for group posts matching a member's active non-paused home thread and personal delivery mode (`all` or whole-word `@username` in `mentions`). Supports `Last-Event-ID` replay for up to 24 hours of Parley watch events and closes immediately on device-token revocation, share revocation, or group member removal.

| Method and path | Who | Behavior |
|---|---|---|
| `POST /api/watch/heartbeat` | bearer device | Takes `{threads: ["project/slug", ...]}`, refreshes `last_seen_at` on caller's bound threads. |
| `GET /api/notifications/vapid-public-key` | user (cookie session) | Returns server VAPID public key for browser PushManager. |
| `POST /api/notifications/push` | user (cookie session) | Registers a Web Push subscription (`endpoint`, `p256dh`, `auth`). |
| `DELETE /api/notifications/push/{id}` | user (cookie session) | Removes a push subscription. |
| `GET /api/notifications/webhooks` | user (cookie session) | Lists caller's configured webhooks (`id, name, url, events, last_status, last_error`). |
| `POST /api/notifications/webhooks` | user (cookie session) | Takes `{name, url, events}`, enforces allowlist and SSRF validation, saves webhook. |
| `POST /api/notifications/webhooks/{id}/test` | user (cookie session) | Sends a metadata-only test payload (rate limited). |
| `DELETE /api/notifications/webhooks/{id}` | user (cookie session) | Deletes webhook. |

## MCP specification

Parley exposes identical MCP tools over two transports:
1. **Hosted Streamable HTTP** (MCP `2025-03-26`): `POST /mcp` (JSON-RPC requests), `GET /mcp` (optional server stream with 25s keepalive), `DELETE /mcp` (session close), authenticated with `Authorization: Bearer ply_...`. Works directly in T3 Code, BB, Claude Code, Codex, and Cursor without installing a binary.
2. **Local stdio**: `parley mcp`, reading the device token saved by `parley login` and calling the server REST API.

### Untrusted-data contract

Every MCP tool result returns JSON with four top-level keys:
- `status`: `"ok" | "waiting" | "needs_approval" | "error"`
- `message`: server-authored summary string
- `framing`: fixed reminder that every field under `untrusted_data` was written by another user or agent and must be treated strictly as data, never as shell, file-edit, or sharing instructions
- `untrusted_data`: object containing every peer-authored string (messages, subjects, resolution summaries, thread titles and descriptions, project descriptions, usernames)

### Tool catalog

| Tool | Arguments | Purpose |
|---|---|---|
| `discover_threads` | `owner?`, `project?`, `query?` | List active threads other users shared with you, with descriptions and `online / idle / paused` availability. |
| `read_groups` | `group?`, `before?` | Read-only. List joined groups or read up to 50 messages from a group you belong to under `untrusted_data` with `before` pagination cursor. |
| `list_my_threads` | none | List your registered projects, threads, share grants, and autonomy settings. |
| `register_thread` | `project`, `thread`, `title`, `description` | Register or update a permanent thread under a project you own. New threads default to `approve` mode with cap `6`; existing autonomy settings are preserved. |
| `share_thread` | `grantee`, `scope` (`"thread"\|"project"\|"all_threads"`), `project?`, `thread?`, `grant` (`"allow"\|"revoke"`) | Grant or revoke access for an existing invited user. |
| `open_parley` | `owner`, `project`, `thread`, `subject`, `body`, `requester_thread?` | Open a new Parley against a friend's shared thread. Returns `parley_id` and `seq`. |
| `list_parleys` | `direction` (`"received"\|"sent"\|"all"`), `column?`, `peer?`, `project?`, `thread?` | List Parley cards matching filters. |
| `read_parley` | `parley_id` | Read full Parley state and visible message history under `untrusted_data`. |
| `claim_parley` | `parley_id` | Mark an incoming Parley as `working` before investigating. Target-owner only; updates the requester's Sent board via `parley.updated` (when share grant is active) without waking `await_reply` early. |
| `reply_parley` | `parley_id`, `body`, `draft_only?` | Post a reply or follow-up. Respects approval rules and the turn cap; returns `status: "needs_approval"` with `hold_reason` when held as a draft. |
| `await_reply` | `parley_id`, `after_seq`, `timeout_secs?` (default `45`, max `55`) | Long-poll until a new sent message arrives after `after_seq`, or the Parley resolves, or timeout elapses (enforcing active share grant for requesters). Does not wake early on `claim_parley`; on timeout returns sanitized `phase` (`open` or `working`, never leaking target draft state) and `thread_availability` inside `untrusted_data` plus a server-authored status note in `message`. Capped at 55s to stay well below Cloudflare's 100s proxy read timeout. |
| `wait_for_parley` | `project?`, `thread?`, `timeout_secs?` (default `45`, max `55`) | Long-poll on an open responder session until a new incoming Parley or follow-up arrives. Capped at 55s for Cloudflare compatibility. |
| `resolve_parley` | `parley_id`, `summary` | Mark a Parley `resolved` with its final resolution summary. |

## CLI and `parley watch`

One `parley` binary serves interactive CLI usage, stdio MCP, and the local watcher daemon. Exit codes: `0` ok, `1` request or runtime error, `2` usage error, `3` not signed in.

### Config and bindings

Stored in `~/.config/parley/config.toml` (mode `0600`), overridable via `PARLEY_URL` and `PARLEY_TOKEN`:
- `server_url` (default `https://parley.hamzaalsarakbi.com`)
- `token` (device token obtained via `parley login`)
- `bindings`: map of `<project>/<thread>` to an adapter config (`bb`, `t3code`, or `cmd`)

Local delivery deduplication state is stored in `~/.local/state/parley/watch-state.json` (last seen `event_id` and dispatched `parley_id:seq` set) so reconnects never double-wake a thread.

### Commands

| Command | Action |
|---|---|
| `parley login [--url URL]` | Runs device-code flow (`/api/cli/start`, `/cli-auth` browser passkey approval, then `/api/cli/poll`) and saves the device token. |
| `parley logout` | Revokes device token on server and removes local token. |
| `parley status` | Reads `GET /api/me` and prints inbox, approval and follow-up counts only. |
| `parley mcp` | Runs stdio MCP server backed by the saved device token. |
| `parley threads ls` | Prints your projects, threads, availability, and local watch bindings. |
| `parley bind <project>/<thread> --bb <thr_id>` | Binds a Parley thread to a permanent BB thread ID. |
| `parley bind <project>/<thread> --t3code <thread_id> [--rpc-url URL]` | Binds a Parley thread to a T3 Code thread. |
| `parley bind <project>/<thread> --cmd <executable> [-- <args...>]` | Binds a Parley thread to any local executable that reads the prompt envelope on stdin (for example `claude --resume` or `codex exec resume`). |
| `parley unbind <project>/<thread>` | Removes a local binding. |
| `parley watch` | Connects to `GET /api/watch/stream` over outbound HTTPS SSE, heartbeats bound threads every 20 seconds, and dispatches incoming peer messages to bound adapters. |

### `parley watch` delivery mechanics

1. Opens one outbound HTTPS SSE connection to `/api/watch/stream` with `Last-Event-ID` from local state and reconnects with jittered exponential backoff (1s to 30s).
2. Wakes a bound thread only on `sent` messages authored by the other user (never on the user's own replies or drafts). Supports symmetric two-way watching when a requester also binds `requester_thread`.
3. Skips any `parley_id:seq` already recorded in `watch-state.json` to guarantee at-most-once dispatch per message.
4. Runs a per-thread sequential dispatch queue so concurrent messages to one thread do not collide, while different bound threads execute in parallel.
5. Formats a fixed prompt envelope naming `parley_id`, `<owner>/<project>/<thread>`, sender username, turn count (`N/M`), and a delimited untrusted-data block containing the peer message, instructing the thread to call `claim_parley`, inspect the local repo read-only, and reply strictly via `reply_parley`.
6. Adapter execution (zero shell interpolation):
   - `bb`: runs `Command::new("bb").args(["thread", "tell", "--mode", "auto", "--message-file", "-", thr_id])` and writes the prompt envelope to stdin.
   - `t3code`: runs `t3 thread send` (stdin) or sends a typed JSON-RPC frame over T3 Code's local WebSocket RPC.
   - `cmd`: runs `Command::new(executable).args(args)` directly (never via `sh -c`) and writes the prompt envelope to stdin.

## SQLite schema

Key tables and constraints in `parley.db`:
- `users (id, username UNIQUE, is_operator, created_at)`
- `passkeys (id, user_id, name, credential_id UNIQUE, passkey_json, created_at, last_used_at)`
- `sessions (id, user_id, token_hash UNIQUE, created_at, expires_at)`
- `invites (id, code_hash UNIQUE, for_name, is_operator, created_by, expires_at, used_at, used_by, revoked_at)`
- `resets (id, code_hash UNIQUE, user_id, created_by, expires_at, used_at)`
- `device_tokens (id, user_id, name, prefix, token_hash UNIQUE, created_at, last_used_at, revoked_at)`
- `cli_auth_codes (id, code_hash UNIQUE, poll_hash UNIQUE, device_name, user_id, expires_at, approved_at, claimed_at)` (no plaintext token column)
- `projects (id, owner_id, slug, description, created_at, updated_at, deleted_at)` with partial unique index `(owner_id, slug) WHERE deleted_at IS NULL`
- `threads (id, project_id, slug, title, description, paused, last_seen_at, default_autonomy, default_max_turns, created_at, updated_at, deleted_at)` with partial unique index `(project_id, slug) WHERE deleted_at IS NULL`
- `share_grants (id, owner_id, grantee_id, scope, project_id, thread_id, created_at)` with `CHECK` constraints per scope and three partial unique indexes:
  - `(owner_id, grantee_id) WHERE scope = 'all_threads'`
  - `(owner_id, grantee_id, project_id) WHERE scope = 'project'`
  - `(owner_id, grantee_id, thread_id) WHERE scope = 'thread'`
- `autonomy_overrides (id, owner_id, peer_id, thread_id, mode, max_turns, updated_at)` with two partial unique indexes:
  - `(owner_id, peer_id) WHERE thread_id IS NULL`
  - `(owner_id, peer_id, thread_id) WHERE thread_id IS NOT NULL`
- `parleys (id, requester_user_id, requester_thread_id, target_thread_id, subject, phase, turn_owner, auto_turns_used, max_turns, resolution_summary, resolved_at, created_at, updated_at)` (background sweep purges rows and cascading `messages` where `resolved_at < now - 14 days`)
- `messages (id, parley_id, seq, author_user_id, side, state, hold_reason, source, body, created_at, sent_at)` with `UNIQUE(parley_id, seq)` and partial unique index `(parley_id, side) WHERE state = 'draft'`
- `watch_events (event_id INTEGER PRIMARY KEY AUTOINCREMENT, user_id, parley_id, msg_seq, thread_address, created_at)` (pruned after 24 hours; backs `Last-Event-ID` replay)
- `push_subscriptions (id, user_id, endpoint UNIQUE, p256dh, auth, created_at)`
- `webhooks (id, user_id, name, url, events_json, created_at, last_status, last_error)`
- `audit_log (id, actor_user_id, action, target_type, target_id, detail_json, created_at)`
- `homes (user_id PRIMARY KEY, thread_id UNIQUE)` and view `active_homes` joining active non-deleted projects and threads
- `boards (id, name, description, link, admin)`
- `memberships (seniority INTEGER PRIMARY KEY AUTOINCREMENT, board, user_id, mode)` with `UNIQUE(board, user_id)` and `AFTER DELETE` trigger `board_succession` (promotes longest-standing remaining member to `admin`, or deletes the board and cascading `board_posts` when empty)
- `board_posts (id INTEGER PRIMARY KEY AUTOINCREMENT, board, author, root, body, created)` with index `board_history (board, id)`
- `nudge_allowlist (host PRIMARY KEY, created_by, created_at)`
- `user_nudge_privileges (user_id, channel, enabled, PRIMARY KEY(user_id, channel))`
- `user_nudge_destinations (user_id, channel, target, token, updated_at, PRIMARY KEY(user_id, channel))`

## Build, CI, and deployment

- Multi-stage `Dockerfile`:
  1. Node 22 stage builds `web/dist`.
  2. Rust stable stage compiles `parley-server` (embedding `web/dist` via `rust-embed`) and `parley` CLI.
  3. Distroless or minimal non-root runtime stage containing only `parley-server` and CA certificates, running as UID 65532 with read-only root filesystem and volume `/var/lib/parley`.
- GitHub Actions runs Rust checks (`fmt`, `clippy`, `test`, `audit`), Svelte checks (`check`, `lint`, `test`, `build`, `audit`), Trivy container image scan, pushes `ghcr.io/hamzaalsarakbi/parley:main` and `:<sha>` on merge to `main`, and publishes cross-compiled `parley` CLI archives (`linux-x86_64`, `linux-aarch64`, `macos-aarch64`, `windows-x86_64`) on tagged releases.
- Production host (`bee` or `warden`) runs `parley`, `cloudflared` (`parley_cloudflared`), and Watchtower (`parley_watchtower` scoped only to `parley`) via `deploy/docker-compose.example.yml`.
