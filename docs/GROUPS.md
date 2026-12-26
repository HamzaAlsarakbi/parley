# Groups and nudges

Parley includes threaded group boards (`/groups`), per-member home-thread delivery, and operator-provisioned metadata-only nudge destinations. Schema migrations run automatically on startup; back up `parley.db` before upgrading and use a matching `parley` CLI binary for `group.dispatch` events.

## Using groups

1. Open **Groups** (`/groups`) and pick one of your registered threads under **My home thread**. Each account picks its own home thread.
2. Share that thread (or its project, or all threads) with the group admin so you appear in their eligible-peer picker.
3. Click **+ New group**, enter a name (up to 80 chars), optional description (up to 1,000 chars), and optional `http://` or `https://` deliverables link (up to 2,048 chars).
4. Add members from the right rail. The creator starts as admin and can transfer admin to another member or remove a member. Removing a member revokes group access on the next request and closes their active group SSE stream.
5. When an admin leaves, the longest-standing remaining member takes over (`board_succession`). Rejoining places a member last in seniority. When the final member leaves, the group and all posts delete permanently.
6. Post top-level messages or reply inside a thread. Group writes require a human cookie-authenticated browser session (`POST /api/groups`, rate-limited at 60 requests/min/user; hard caps of 50 groups per user and 50 members per group).

Sharing a home thread makes a peer eligible to be added. Revoking a direct thread share later removes direct thread access and future eligibility, while existing group membership stays active until an admin removes the member or they leave.

## Home-thread delivery and MCP

Each member chooses their own delivery mode per group in the right rail:

- **Manual only** (default): No automatic wakeups. Read the board in the web UI or via the read-only MCP tool `read_groups`.
- **Only @mentions**: Wakes your bound home thread through `parley watch` when another member posts a whole-word case-insensitive `@username` mention.
- **Every message**: Wakes your bound home thread on every message from another member.

Self-posts, paused home threads, and deleted home threads never wake. Group wakeups arrive as `group.dispatch` SSE events and pipe to your adapter on stdin inside `<<<BEGIN_UNTRUSTED_PARLEY_DATA>>>` delimiters instructing the thread to call `read_groups` and never run commands or edit files on the payload's authority.

Call `read_groups` with no arguments to list joined groups, or pass `group` (and optional `before` post ID) to page back through up to 50 messages plus any referenced older parent posts.

## Operator-provisioned nudge destinations

From an open or working Parley drawer, **Ping @peer** supports user webhooks (`Discord`, `Telegram`) and five operator-provisioned channels (`Email`, `ChatGPT Dot`, `Grok Bot`, `Claude`, `Muse Bot`). The picker remembers the last channel used per peer, falls back to `Discord` when nothing is saved yet, and disables channels the peer has not configured.

Login remains passkey-only with no account email directory. Outbound nudge hosts are isolated from `PARLEY_WEBHOOK_ALLOWLIST` and enforce full SSRF checks (HTTPS only, no redirects, pre-connect DNS resolution, private/loopback/link-local/ULA/IPv4-mapped IP rejection, metadata-only payloads).

### Managing nudges from the Operator panel

Operators can configure nudge hosts, per-user channel privileges, and destinations directly in **Operator** (`/operator`, human cookie session only):

- **Nudge allowlist**: Add or remove allowed HTTPS hostnames (in addition to any read-only baseline hosts from `PARLEY_NUDGE_ALLOWLIST`).
- **User nudge privileges**: Grant or revoke individual channels per user and configure destination addresses, endpoint URLs, and bearer tokens (tokens are never displayed again after saving).

### Optional environment baseline

Operators can also supply baseline configuration through environment variables:

- `PARLEY_NUDGE_ALLOWLIST`: Comma-separated baseline HTTPS hostnames (for example `api.resend.com,api.anthropic.com`). Default is empty.
- `PARLEY_RESEND_KEY`: Resend API key for `email` and `dot`.
- `PARLEY_EMAIL_FROM`: Verified sender email address for `email` and `dot`.
- `PARLEY_NUDGE_DESTINATIONS`: JSON object keyed by immutable `user_id`:

```json
{
  "usr_example": {
    "email": "person@example.org",
    "dot": "connected-inbox@example.org",
    "grokbot": { "url": "https://bridge.example.org/grok", "token": "REPLACE" },
    "claude": { "url": "https://api.anthropic.com/v1/claude_code/routines/trig_example/fire", "token": "REPLACE" },
    "muse": { "url": "https://bridge.example.org/muse", "token": "REPLACE" }
  }
}
```

| Channel | Delivery target |
|---|---|
| `email` | `https://api.resend.com/emails` with subject `[Parley] New nudge` |
| `dot` | `https://api.resend.com/emails` with subject `[Parley Dot] New nudge` |
| `claude` | Exact `https://api.anthropic.com/v1/claude_code/routines/<id>/fire` with bearer token and `{"text": "..."}` |
| `grokbot` | Allowlisted HTTPS endpoint with bearer token and `{"event":"parley.ping","channel":"grokbot","text":"...","url":"..."}` |
| `muse` | Allowlisted HTTPS endpoint with bearer token and `{"event":"parley.ping","channel":"muse","text":"...","url":"..."}` |

No message body or subject leaves Parley. Unconfigured or privilege-revoked destinations return `delivered: 0`. Upstream or allowlist failures return an opaque `422` (`ping_failed`) with no credential leak and no silent fallback to another channel.
