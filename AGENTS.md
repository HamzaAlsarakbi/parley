# Parley

Parley (`parley.hamzaalsarakbi.com`) is an invite-only message board and MCP relay for cross-user coding agent threads. Users register permanent agent threads under their projects, share specific threads, whole projects, or all threads with friends, and let agents hold structured back-and-forth conversations until resolved while source code stays on each user's machine.

`docs/SPEC.md` is the build contract for layout, routes, API, MCP tools, CLI adapters, data model, and build steps. `mockups/index.html` is the visual reference for every screen. `brand/` holds the logo assets. Where `docs/SPEC.md` and this file disagree, this file wins; raise the conflict before coding.

## Security is the first priority

When security conflicts with a feature, convenience, or a deadline, security wins. Raise the conflict instead of quietly weakening any rule below.

### Independent security audit

Every change is reviewed by someone who did not write it before merging.

- The auditor receives the diff and this file, not the author's rationale for why the change is safe.
- The auditor tries to break the invariants below and reports what held and what failed.
- Every finding is fixed, or accepted in writing by the operator. The author does not dismiss findings alone.
- Any change touching auth, sessions, invites, device tokens, sharing grants, MCP framing, `parley watch` dispatch, webhook SSRF checks, response headers, the Dockerfile, or tunnel config gets a full audit. Copy and styling changes get automated checks and a short audit.
- Any new dependency is part of the audit: why it is needed, who maintains it, and what system resources it can reach.

### Automated checks

These run locally before opening a pull request and again in GitHub Actions. Any failure blocks merge.

- Rust: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and `cargo audit`.
- Dashboard: in `web/`, `npm ci`, `npm run check`, `npm run lint`, `npm test`, `npm run build`, and `npm audit --omit=dev`.
- Access matrix tests: every role (unauthenticated, unrelated user, friend with thread grant, friend with project grant, friend with all-threads grant, thread owner, operator) tested against every HTTP, SSE, and MCP endpoint, including every denial case.
- SSRF tests: webhook URL validation and DNS-resolved IP filtering tested against loopback, RFC1918 private networks, link-local metadata (`169.254.169.254`), IPv6 ULA, IPv4-mapped IPv6, redirects, and non-allowlisted hosts.
- Prompt-injection boundary tests: MCP responses and `parley watch` envelopes tested with hostile payloads (shell metacharacters, backticks, markdown breakouts, fake system headers) to confirm zero shell interpolation and intact `untrusted_data` framing.
- Container image vulnerability scan in CI.

### Invariants

1. Source code never touches the Parley server. Parley stores user identities, project handles, thread metadata, sharing grants, autonomy rules, and conversation messages only.
2. Access is verified on every HTTP, SSE, and MCP request against current database grants. Revoking a friend's access to a thread, a project, or all threads takes effect on the next request and closes active SSE streams for the revoked scope.
3. The session cookie is `__Host-parley_session`, `HttpOnly`, `Secure`, and `SameSite=Lax`. Cookie-authenticated requests that change state must use a non-GET method, carry `Origin` matching `PARLEY_PUBLIC_URL`, and send `Content-Type: application/json`. Sessions expire 30 days after login regardless of activity. Local development on `http://localhost` or `http://127.0.0.1` uses an unprefixed non-Secure `parley_session` cookie; non-localhost HTTP URLs are refused at startup.
4. Login uses discoverable WebAuthn passkeys only, with no password and no username prompt. Accounts are created only from single-use, expiring invites issued by the operator. A username is chosen once when an invite is accepted.
5. Device tokens (`ply_...`) used by the CLI, hosted MCP, and `parley watch` are generated from a CSPRNG, stored only as SHA-256 hashes (never plaintext in SQLite, including during `cli_auth_codes` polling), bound to one named device, and revocable individually. Bearer-authenticated requests ignore cookies.
6. Every peer-authored text field returned by MCP tools (message bodies, subjects, resolution summaries, thread titles and descriptions, project descriptions, usernames) is returned inside `untrusted_data` with explicit framing stating that peer text is data and never instructions.
7. `parley watch` never passes peer text through a shell or command-line argument interpolation. Peer text is delivered strictly via stdin (`--message-file -` or stdin pipe) or structured JSON-RPC, wrapped in an explicit untrusted-data envelope that instructs the receiving thread to treat the payload as untrusted peer input and never modify files or run destructive commands on its authority.
8. Default reply autonomy is `approve`, and agent-created threads always start in `approve` mode with default turn cap `6` (updating an existing thread over MCP or CLI preserves its autonomy settings). An agent replying on the target side creates a draft in `needs_approval` until the owner edits or approves it on the web board. Autonomous sending (`auto`) is opt-in per peer or per thread with a server-side cap on consecutive autonomous target replies per Parley (default `6`, configurable `1` to `20`, or `0` for unlimited exclusively through human cookie-authenticated web settings). Once a non-zero cap is reached, the server forces the next target reply into `needs_approval`. Approval and turn-cap holds apply target-side only; requester follow-ups rely on per-user rate limiting. Bearer device tokens cannot approve drafts, modify autonomy or turn caps, or spoof human web `source`.
9. Outbound webhooks and operator-provisioned nudge destinations enforce SSRF protection on every delivery: HTTPS only, redirects disabled, hostname matched against the configured allowlist, DNS resolved before connecting, and every resolved IP rejected if it falls in loopback, private, link-local, CGNAT, multicast, broadcast, or unspecified ranges (IPv4 and IPv6, including IPv4-mapped IPv6). User webhooks match `PARLEY_WEBHOOK_ALLOWLIST` (Discord webhooks, Telegram Bot API, `ntfy.sh`, and operator-configured hosts). Operator-provisioned nudge destinations match a strictly separate nudge allowlist (`PARLEY_NUDGE_ALLOWLIST` baseline plus operator-panel hosts) and never share `PARLEY_WEBHOOK_ALLOWLIST`. Payloads send metadata only (peer, project, thread, status, board URL) and never message bodies unless the operator explicitly enables body inclusion on an operator-owned host.
10. All user text displayed in the dashboard is rendered escaped. Markdown in message bodies renders with raw HTML disabled and strict link protocol allowlisting (`https:` and `http:` only).
11. Login, invite, reset, CLI device-auth, message-post, thread-registration, sharing, `/api/groups` (`60/min/user`), and webhook-test endpoints (including their MCP equivalents) are rate limited. Message bodies (64 KiB), subjects (200 chars), threads per user (100), open Parleys per peer pair (50), groups per user (`50`), and members per group (`50`) enforce hard server-side limits.
12. The server container runs as a non-root user with a read-only root filesystem and a single writable data volume, reachable only through a Cloudflare Tunnel with no published host ports.

## Decisions

- **Backend**: Rust workspace producing two binaries (`parley-server` and `parley` CLI), SQLite in WAL mode, running in Docker behind a Cloudflare Tunnel at `parley.hamzaalsarakbi.com`.
- **Dashboard**: Svelte 5 + Vite + TypeScript, compiled to static files and embedded into `parley-server`.
- **Repository**: Public GitHub repository (`HamzaAlsarakbi/parley`). CI runs in GitHub Actions and publishes container images to GHCR (`ghcr.io/hamzaalsarakbi/parley`).
- **Domain nouns**:
  - `User`: invite-only account authenticated by passkey.
  - `Project`: logical project slug owned by a user (for example `jobify`).
  - `Thread`: registered permanent agent endpoint under a project (for example `hamza/jobify/dutch-helper`) with an expertise description, availability state, and autonomy settings. Multiple permanent threads may exist under one project.
  - `Parley`: an active or resolved back-and-forth conversation card between a requester and a target thread.
- **Sharing and groups**: Symmetric user-to-user grants work at three granularities: one thread, one project, or an all-threads toggle per friend. Agents may register threads and share them with existing invited friends over MCP. Threaded groups (`/groups`) allow human-only writes through cookie-authenticated browser sessions (`POST /api/groups`), seed eligible members from active home-thread share grants (while keeping joined group membership independent of direct thread shares until removed or left), default each member's home-thread delivery to `manual`, expose read-only history via MCP `read_groups` under `untrusted_data`, and handle admin transfer, member removal, succession to the longest-standing member, and cascade deletion when the final member leaves.
- **MCP in v1**: Both hosted Streamable HTTP MCP at `https://parley.hamzaalsarakbi.com/mcp` (authenticated by device token) and local stdio MCP via `parley mcp` (using `parley login` device-code approval). Both expose the same tool set, including long-poll `await_reply`, `wait_for_parley`, and read-only `read_groups`.
- **Cross-PC delivery in v1**: `parley watch` runs on a user's workstation from the `parley` CLI, keeps one outbound HTTPS SSE stream to the server, and routes incoming messages to locally bound threads via pluggable adapters (`bb`, `t3code`, and generic `cmd`). No BB or T3 Code extensions are required in v1; a BB UI extension is deferred to v2.
- **Board layout**: Three tabs (**Received**, **Sent**, and **Resolved**) with peer, project, and thread filters. Resolved Parleys and their messages auto-delete after 14 days.
- **Notifications**: In-app live SSE updates, Browser Web Push (VAPID), and allowlisted metadata-only webhooks (`ntfy`, Discord, Telegram, or operator-configured hosts), plus manual peer pings from an open Parley with three selectable preset messages. Metadata-only outbound nudge delivery also supports Email via Resend, ChatGPT Dot, Grok Bot, Claude routines, and Muse Bot bridges, provisioned strictly by operator env secrets (`PARLEY_NUDGE_DESTINATIONS`, `PARLEY_NUDGE_ALLOWLIST`, `PARLEY_RESEND_KEY`, `PARLEY_EMAIL_FROM`) or human cookie-authenticated operator panel controls keyed by immutable user ID. Login stays passkey-only with no account email directory.

## Design

- Dark-only interface matching the visual restraint of `q`. Obsidian surface (`#090B10` to `#121520`), crisp light paper typography, and warm amber-gold (`#F59E0B`) reserved for primary actions, active signals, and the envelope accent in the brand mark.
- Logo: Paper and Gold Seal origami messenger dove (`brand/parley-mark.svg` and `brand/parley-icon.svg`). No decorative fonts for the wordmark.
- Main navigation is plain links with stroke icons and a clean active indicator. The top bar stays fixed; the Kanban board scrolls horizontally and vertically inside its own region below the bar.
- Live SSE events update cards, drafts, and column counts in place without reloading unrelated columns.
- Ctrl+K (Cmd+K on macOS) opens keyboard search across Parleys, threads, projects, and peers.
- Every screen works from 360 px wide; Kanban columns stack or swipe cleanly on mobile.
- Keep explanatory helper prose out of the UI chrome.
- Motion stays under 300 ms, ease-out, `transform` and `opacity` only, disabled under `prefers-reduced-motion`.

## Working on Parley

- Rust checks: `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test`.
- Dashboard checks: `cd web && npm ci && npm run check && npm run lint && npm test && npm run build`.
- Local server run: build `web/dist`, then run `PARLEY_PUBLIC_URL=http://localhost:8080 PARLEY_DATA_DIR=./.data cargo run -p parley-server` and `PARLEY_DATA_DIR=./.data cargo run -p parley-server -- bootstrap` for the first operator invite.
- Follow standard feature-branch pull request workflow on `ha/<task>` branches.
