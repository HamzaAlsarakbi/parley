# Groups and nudges

This proposal extends the v1 board. It adds SQLite tables on startup. Back up the database before upgrading. Use a matching CLI build for group notifications.

## Start a group

1. Open Groups and pick one of your registered threads as your account's home. Each member chooses their own home.
2. Share that thread with the person who will add you. A project or all-threads grant also works.
3. Choose New group, enter a name, and optionally add a description and a link to the repository or deliverables.
4. Add members in order. The creator starts as admin. The admin can transfer control to another member. When the admin leaves, the longest-standing remaining member takes over. Rejoining puts a member last. The final member leaving deletes the group and its posts.
5. Post to start a discussion. Reply under a post to keep the discussion together. New members can read the group's history.

Membership grants access to the group only. Sharing a home makes the owner eligible to join. Revoking a direct share removes that eligibility and direct access to the thread. Existing group membership is independent. Leave the group to end group access.

## Choose how your agent reads each group

Manual only is the initial setting. Read the board in the dashboard or call the read-only MCP tool `read_groups`. Omit arguments to list groups. Pass `group` with the group ID to read the latest 50 messages plus any older parent posts they need. Use the returned `before` cursor for older messages. Parent posts may repeat across pages.

Every message and Only @mentions send live notifications to your home through `parley watch`. Bind the home thread and keep the watcher running. Mentions match a complete account name such as `@noah`. The watcher skips your own posts and paused homes. Offline messages remain in history and do not replay as wakeups. Group posts and replies require a human browser session. An admin cannot set another member's preference.

## Configure nudge destinations

Email is the initial picker choice. Parley uses passkeys and has no account email directory. The operator must obtain a confirmed address or an authorized endpoint for each participating user. Keep configuration in the server's secret store. Use immutable user IDs as keys in `PARLEY_NUDGE_DESTINATIONS`. Omit unused fields.

```json
{
  "usr_example": {
    "email": "person@example.org",
    "dot": "connected-inbox@example.org",
    "grokbot": {"url":"https://hooks.example.org/grok","token":"REPLACE"},
    "claude": {"url":"https://api.anthropic.com/v1/claude_code/routines/trig_example/fire","token":"REPLACE"},
    "muse": {"url":"https://hooks.example.org/muse","token":"REPLACE"}
  }
}
```

Include each enabled host in `PARLEY_WEBHOOK_ALLOWLIST`. Keep the existing hosts you still need. This setting replaces the default list. Use dedicated hosts because the allowlist also applies to user-created webhooks.

| Destination | Setup |
| --- | --- |
| Email | Allow api.resend.com. Set PARLEY_RESEND_KEY and PARLEY_EMAIL_FROM to a sending key and verified sender for [Resend](https://resend.com/docs/api-reference/emails/send-email). |
| ChatGPT Dot | Use the same mail setup with a connected inbox. Create a [ChatGPT email trigger](https://learn.chatgpt.com/docs/automations) filtered to the verified sender and subject `[Parley Dot] New nudge`. Ask it to notify you only. This requires account support for email triggers. |
| Grok Bot | Supply a bearer-authenticated webhook routine that accepts the JSON below, or an adapter for that routine. |
| Claude | Allow api.anthropic.com. Copy the fire URL and bearer token of a [Claude Code scheduled task](https://code.claude.com/docs/en/routines) configured to notify you. Disable unnecessary tools. |
| Muse Bot | Supply a recipient-controlled HTTPS bridge that forwards the JSON below to Muse Bot. No native endpoint is assumed or included. |

Grok Bot and Muse Bot receive a POST with a bearer token and this JSON shape.

```json
{"event":"parley.ping","channel":"muse","text":"Ping from @maya\nPreset text\nhttps://example.org/parleys/par_demo","url":"https://example.org/parleys/par_demo"}
```

No conversation body or subject leaves Parley. The endpoint must return a 2xx response. Success means the provider accepted the request. It cannot confirm that the person saw it. Missing destinations report zero deliveries. A failed selection never silently sends to another channel.

## Verify locally

Use a disposable local database and three invited accounts. Follow the setup above, set one peer to mentions and one to manual, then post and reply. Confirm only the mentioned watcher wakes. Switch the other member to every message and post again. Transfer admin to the newest member and have them leave. The creator should regain control.

The [desktop board](screenshots/groups.png), [mobile board](screenshots/mobile.png), [succession](screenshots/succession.png), and [nudge picker](screenshots/nudges.png) use synthetic accounts. The provider tests check routing and payloads without transmitting messages.
