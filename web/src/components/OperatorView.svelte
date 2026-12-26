<script lang="ts">
  import { fly } from "svelte/transition";
  import {
    OPERATOR_NUDGE_CHANNELS,
    store,
    type OperatorNudgeChannel
  } from "../lib/mockStore.svelte";

  let inviteFor = $state("");
  let inviteErr = $state("");

  let renamingUser = $state<string | null>(null);
  let renameValue = $state("");
  let renameErr = $state("");
  let renameBusy = $state(false);

  let newAllowHost = $state("");
  let allowHostErr = $state("");

  let editingNudgeUser = $state<string | null>(null);
  let editingChannel = $state<OperatorNudgeChannel>("email");
  let destTarget = $state("");
  let destToken = $state("");
  let destErr = $state("");

  const openFeedbackCount = $derived(store.feedbackItems.filter((f) => !f.done).length);
  const configuredNudgeUsers = $derived(
    store.operatorUserNudges.filter((u) => Object.keys(u.destinations).length > 0).length
  );

  async function submitAllowHost(e: Event) {
    e.preventDefault();
    allowHostErr = "";
    const res = await store.addNudgeAllowlistHost(newAllowHost);
    if (res.ok) {
      newAllowHost = "";
    } else {
      allowHostErr = res.error ?? "Invalid host.";
    }
  }

  function openNudgeEditor(username: string, channel: OperatorNudgeChannel = "email") {
    if (editingNudgeUser === username && editingChannel === channel) {
      editingNudgeUser = null;
      return;
    }
    editingNudgeUser = username;
    selectEditChannel(username, channel);
  }

  function selectEditChannel(username: string, channel: OperatorNudgeChannel) {
    editingChannel = channel;
    const row = store.operatorUserNudges.find((r) => r.username === username);
    destTarget = row?.destinations[channel]?.target ?? "";
    destToken = "";
    destErr = "";
  }

  async function submitNudgeDest(e: Event, username: string) {
    e.preventDefault();
    destErr = "";
    const res = await store.saveUserNudgeDestination(username, editingChannel, destTarget, destToken);
    if (res.ok) {
      destToken = "";
    } else {
      destErr = res.error ?? "Could not save destination.";
    }
  }

  function formatBytes(b: number): string {
    if (b < 1024) return `${b} B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} MB`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  async function onCreateInvite(e: Event) {
    e.preventDefault();
    const clean = inviteFor.trim();
    if (!clean) {
      inviteErr = "Choose a recipient name before creating an invite.";
      return;
    }
    inviteErr = "";
    const ok = await store.createInvite(clean);
    if (ok) inviteFor = "";
  }

  function startRename(username: string) {
    renamingUser = username;
    renameValue = username;
    renameErr = "";
  }

  async function submitRename(currentUsername: string) {
    if (renameBusy) return;
    renameBusy = true;
    renameErr = "";
    const res = await store.renameUser(currentUsername, renameValue);
    renameBusy = false;
    if (res.ok) {
      renamingUser = null;
    } else {
      renameErr = res.error ?? "Could not rename user.";
    }
  }
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Instance operations</div>
        <h1>Operator</h1>
      </div>
      <div class="inv-wrap">
        <form class="inv-form" onsubmit={onCreateInvite}>
          <input
            class="field"
            class:err={Boolean(inviteErr)}
            style="width:220px;height:36px"
            required
            bind:value={inviteFor}
            oninput={() => (inviteErr = "")}
            placeholder="Recipient name (required)"
          />
          <button type="submit" class="btn seal" disabled={!inviteFor.trim()}>Create invite</button>
        </form>
        {#if inviteErr}
          <div class="inv-err" role="alert">{inviteErr}</div>
        {/if}
      </div>
    </div>

    <div class="stats-grid">
      <div class="stat">
        <div class="rail-label">Users</div>
        <div class="v num">{store.operatorStats.users}</div>
      </div>
      <div class="stat">
        <div class="rail-label">Registered threads</div>
        <div class="v num">{store.operatorStats.activeThreads}</div>
      </div>
      <div class="stat">
        <div class="rail-label">Build</div>
        <div class="v mono" style="font-size:18px">{store.operatorStats.buildLabel}</div>
      </div>
      <div class="stat">
        <div class="rail-label">SQLite database</div>
        <div class="v num" style="font-size:18px;margin-bottom:8px">{formatBytes(store.operatorStats.dbBytes)}</div>
        <div class="meter"><i style="width:4%"></i></div>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head"><h2>Active invites</h2></div>
      <div class="tbl-wrap">
        <table class="tbl">
          <thead>
            <tr><th>For</th><th>Invite link</th><th>Expires</th><th></th></tr>
          </thead>
          <tbody>
            {#if store.invites.length === 0}
              <tr><td colspan="4" style="color:var(--ash)">No pending invites.</td></tr>
            {:else}
              {#each store.invites as inv (inv.id)}
                {@const url = inv.url || (inv.code ? `${window.location.origin}/invite/${inv.code}` : "Shown once at creation")}
                <tr>
                  <td style="white-space:nowrap">{inv.forName}</td>
                  <td class="mono url-cell" title={url}>{url}</td>
                  <td class="mono" style="color:var(--ash);white-space:nowrap">{inv.expires}</td>
                  <td style="text-align:right;white-space:nowrap">
                    <div style="display:flex;gap:6px;justify-content:flex-end">
                      {#if inv.url || inv.code}
                        <button class="btn xs" onclick={() => store.copy(url)}>Copy</button>
                      {/if}
                      <button class="btn xs danger" onclick={() => store.revokeInvite(inv.id)}>Revoke</button>
                    </div>
                  </td>
                </tr>
              {/each}
            {/if}
          </tbody>
        </table>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head"><h2>Users</h2></div>
      <div class="tbl-wrap">
        <table class="tbl">
          <thead>
            <tr><th>Username</th><th>Role</th><th>Joined</th><th></th></tr>
          </thead>
          <tbody>
            {#each store.operatorUsers as user (user.username)}
              <tr class:editing-row={renamingUser === user.username}>
                <td class="mono">
                  {#if renamingUser === user.username}
                    <form
                      class="rename-box"
                      onsubmit={(e) => {
                        e.preventDefault();
                        void submitRename(user.username);
                      }}
                    >
                      <div class="rename-row">
                        <div class="at-mini" class:err={Boolean(renameErr)}>
                          <span>@</span>
                          <input
                            bind:value={renameValue}
                            oninput={() => (renameErr = "")}
                            autocomplete="off"
                            spellcheck="false"
                            onkeydown={(e) => {
                              if (e.key === "Escape") renamingUser = null;
                            }}
                          />
                        </div>
                        <button type="submit" class="btn xs seal" disabled={!renameValue.trim() || renameBusy}>
                          Save
                        </button>
                        <button type="button" class="btn xs quiet" onclick={() => (renamingUser = null)}>
                          Cancel
                        </button>
                      </div>
                      {#if renameErr}
                        <div class="rename-err" role="alert">{renameErr}</div>
                      {/if}
                    </form>
                  {:else}
                    @{user.username}
                  {/if}
                </td>
                <td>
                  {#if user.operator}
                    <span class="badge seal">Operator</span>
                  {:else}
                    User
                  {/if}
                </td>
                <td class="mono" style="white-space:nowrap">{user.created}</td>
                <td style="text-align:right;white-space:nowrap">
                  <div style="display:inline-flex;gap:6px">
                    {#if renamingUser !== user.username}
                      <button class="btn xs" onclick={() => startRename(user.username)}>Rename</button>
                    {/if}
                    {#if user.username !== store.currentUser}
                      <button class="btn xs" onclick={() => store.createResetLink(user.username)}>
                        Reset passkey
                      </button>
                    {/if}
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Nudge allowlist</h2>
        <div class="head-badges">
          <span class="badge">Isolated from user webhooks</span>
          <span class="badge num">{store.nudgeAllowlist.length} hosts</span>
        </div>
      </div>
      <div class="panel-body nudge-allow-body">
        <form class="allow-form" onsubmit={submitAllowHost}>
          <input
            class="field mono"
            class:err={Boolean(allowHostErr)}
            placeholder="bridge.example.com"
            bind:value={newAllowHost}
            oninput={() => (allowHostErr = "")}
          />
          <button type="submit" class="btn sm seal" disabled={!newAllowHost.trim()}>Add host</button>
        </form>
        {#if allowHostErr}
          <div class="inv-err" role="alert">{allowHostErr}</div>
        {/if}

        <div class="host-list">
          {#each store.nudgeAllowlist as item (item.host)}
            <div class="host-row">
              <div class="host-id">
                <span class="mono host-name">{item.host}</span>
                <span class="badge" class:seal={item.source === "operator"}>{item.source}</span>
              </div>
              {#if item.source === "operator"}
                <button
                  type="button"
                  class="btn xs danger"
                  onclick={() => store.removeNudgeAllowlistHost(item.host)}
                >
                  Remove
                </button>
              {:else}
                <span class="mono env-lock">baseline</span>
              {/if}
            </div>
          {/each}
        </div>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>User nudge privileges</h2>
        <span class="badge num">{configuredNudgeUsers}/{store.operatorUserNudges.length} configured</span>
      </div>
      <div class="tbl-wrap">
        <table class="tbl">
          <thead>
            <tr>
              <th>User</th>
              <th>Allowed channels</th>
              <th></th>
            </tr>
          </thead>
          <tbody>
            {#each store.operatorUserNudges as row (row.username)}
              <tr class:editing-row={editingNudgeUser === row.username}>
                <td class="mono" style="white-space:nowrap">@{row.username}</td>
                <td>
                  <div class="priv-chips">
                    {#each OPERATOR_NUDGE_CHANNELS as ch (ch.id)}
                      {@const allowed = row.allowedChannels.includes(ch.id)}
                      {@const configured = Boolean(row.destinations[ch.id]?.target)}
                      <button
                        type="button"
                        class="priv-chip"
                        class:allowed
                        class:ready={allowed && configured}
                        title={allowed
                          ? configured
                            ? `${ch.label}: granted and configured (click to revoke)`
                            : `${ch.label}: granted, destination not set (click to revoke)`
                          : `${ch.label}: disabled (click to grant)`}
                        onclick={() => store.toggleUserNudgePrivilege(row.username, ch.id)}
                      >
                        <i class="priv-dot" class:on={configured}></i>
                        <span>{ch.label}</span>
                      </button>
                    {/each}
                  </div>
                </td>
                <td style="text-align:right;white-space:nowrap">
                  <button
                    type="button"
                    class="btn xs"
                    class:seal={editingNudgeUser === row.username}
                    onclick={() => openNudgeEditor(row.username)}
                  >
                    {editingNudgeUser === row.username ? "Done" : "Destinations"}
                  </button>
                </td>
              </tr>

              {#if editingNudgeUser === row.username}
                {@const chMeta = OPERATOR_NUDGE_CHANNELS.find((c) => c.id === editingChannel)!}
                {@const existing = row.destinations[editingChannel]}
                <tr class="dest-row">
                  <td colspan="3">
                    <div class="dest-editor" in:fly={{ y: -4, duration: 140 }}>
                      <div class="dest-tabs">
                        {#each OPERATOR_NUDGE_CHANNELS as ch (ch.id)}
                          <button
                            type="button"
                            class="dest-tab"
                            class:on={editingChannel === ch.id}
                            onclick={() => selectEditChannel(row.username, ch.id)}
                          >
                            <i class="priv-dot" class:on={Boolean(row.destinations[ch.id]?.target)}></i>
                            <span>{ch.label}</span>
                          </button>
                        {/each}
                      </div>

                      <form class="dest-form" onsubmit={(e) => submitNudgeDest(e, row.username)}>
                        <div class="dest-fields">
                          <label class="dest-field">
                            <span class="rail-label">
                              {chMeta.needsToken ? "HTTPS Endpoint URL" : "Destination Email"}
                            </span>
                            <input
                              class="field mono"
                              placeholder={chMeta.placeholder}
                              bind:value={destTarget}
                              oninput={() => (destErr = "")}
                            />
                          </label>

                          {#if chMeta.needsToken}
                            <label class="dest-field">
                              <span class="rail-label">Bearer Token</span>
                              <input
                                class="field mono"
                                type="password"
                                autocomplete="new-password"
                                placeholder={existing?.hasToken ? "•••••••• (saved; enter to rotate)" : "Required bearer token"}
                                bind:value={destToken}
                                oninput={() => (destErr = "")}
                              />
                            </label>
                          {/if}
                        </div>

                        {#if destErr}
                          <div class="inv-err" role="alert">{destErr}</div>
                        {/if}

                        <div class="dest-actions">
                          <button type="submit" class="btn xs seal">Save {chMeta.label}</button>
                          {#if existing?.target}
                            <button
                              type="button"
                              class="btn xs danger"
                              onclick={() => {
                                destTarget = "";
                                destToken = "";
                                void store.saveUserNudgeDestination(row.username, editingChannel, "", "");
                              }}
                            >
                              Clear
                            </button>
                          {/if}
                        </div>
                      </form>
                    </div>
                  </td>
                </tr>
              {/if}
            {/each}
          </tbody>
        </table>
      </div>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Feedback</h2>
        <span class="badge" class:seal={openFeedbackCount > 0}>{openFeedbackCount} open</span>
      </div>
      {#if store.feedbackItems.length === 0}
        <div class="panel-body" style="color:var(--ash);font-size:13px">No feedback submitted yet.</div>
      {:else}
        <div class="fb-list">
          {#each store.feedbackItems as fb (fb.id)}
            <div class="fb-row" class:done={fb.done}>
              <div class="fb-main">
                <div class="fb-top">
                  <span
                    class="badge"
                    class:working={fb.kind === "idea"}
                    class:danger={fb.kind === "bug"}
                  >
                    {fb.kind}
                  </span>
                  <span class="mono fb-user">{fb.user ? `@${fb.user}` : "unknown"}</span>
                  <span class="fb-age">{fb.at}</span>
                  {#if fb.done}
                    <span class="badge live">done</span>
                  {/if}
                </div>
                <div class="fb-text">{fb.text}</div>
              </div>
              <div class="fb-actions">
                <button class="btn xs" onclick={() => store.toggleFeedbackDone(fb.id, !fb.done)}>
                  {fb.done ? "Reopen" : "Mark done"}
                </button>
                <button class="btn xs danger" onclick={() => store.deleteFeedback(fb.id)}>Delete</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>
  </div>
</div>

<style>
  .scroll-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .tbl-wrap {
    overflow-x: auto;
  }
  .url-cell {
    color: var(--silver);
    max-width: 380px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .inv-wrap {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 4px;
  }
  .inv-form {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .inv-err {
    font-size: 12px;
    color: var(--danger);
  }
  .editing-row {
    background: rgba(245, 158, 11, 0.04);
  }
  .rename-box {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .rename-row {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .at-mini {
    display: flex;
    align-items: center;
    height: 28px;
    width: 170px;
    padding-left: 8px;
    border-radius: var(--r-s);
    border: 1px solid var(--seal-line);
    background: var(--well);
  }
  .at-mini.err {
    border-color: rgba(248, 113, 113, 0.65);
  }
  .at-mini span {
    color: var(--ash);
    font-size: 12px;
  }
  .at-mini input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    padding: 0 8px 0 3px;
    font: 500 12.5px/1 var(--mono);
    color: var(--paper);
  }
  .rename-err {
    font: 400 12px/1.3 var(--sans);
    color: var(--danger);
  }
  .stats-grid {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 14px;
  }
  .stat {
    padding: 16px 18px;
    border-radius: var(--r-l);
    background: var(--slate);
    border: 1px solid var(--crease);
  }
  .stat .v {
    font: 600 24px/1.1 var(--sans);
    letter-spacing: -0.02em;
    margin-top: 8px;
  }
  .meter {
    height: 8px;
    border-radius: 99px;
    background: var(--well);
    overflow: hidden;
    border: 1px solid var(--crease);
  }
  .meter > i {
    display: block;
    height: 100%;
    background: linear-gradient(90deg, var(--live), var(--seal));
    border-radius: 99px;
  }
  .fb-list {
    display: flex;
    flex-direction: column;
  }
  .fb-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--crease);
  }
  .fb-row:last-child {
    border-bottom: 0;
  }
  .fb-row.done {
    opacity: 0.58;
  }
  .fb-main {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .fb-top {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .fb-user {
    font-size: 12.5px;
    color: var(--paper);
  }
  .fb-age {
    font-size: 12px;
    color: var(--ash);
  }
  .fb-text {
    font-size: 13.5px;
    color: var(--silver);
    white-space: pre-wrap;
  }
  .fb-actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .head-badges {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .nudge-allow-body {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .allow-form {
    display: flex;
    align-items: center;
    gap: 8px;
    max-width: 440px;
  }
  .allow-form .field {
    height: 32px;
    font-size: 12.5px;
  }
  .host-list {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--crease);
    border-radius: var(--r-m);
    background: var(--well);
    overflow: hidden;
  }
  .host-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 12px;
    border-bottom: 1px solid var(--crease);
  }
  .host-row:last-child {
    border-bottom: 0;
  }
  .host-id {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .host-name {
    font-size: 12.5px;
    color: var(--paper);
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .env-lock {
    font-size: 11px;
    color: var(--smoke);
  }
  .priv-chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .priv-chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 26px;
    padding: 0 9px;
    border-radius: 6px;
    border: 1px solid var(--crease);
    background: var(--well);
    color: var(--ash);
    font: 500 11.5px/1 var(--mono);
    transition: border-color 0.14s var(--ease), color 0.14s var(--ease), background 0.14s var(--ease);
  }
  .priv-chip:hover {
    border-color: var(--crease-3);
    color: var(--paper);
  }
  .priv-chip.allowed {
    border-color: var(--crease-3);
    background: var(--slate-2);
    color: var(--paper);
  }
  .priv-chip.ready {
    border-color: var(--seal-line);
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  .priv-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    border: 1px solid var(--smoke);
    background: transparent;
    flex: none;
  }
  .priv-dot.on {
    border-color: var(--live);
    background: var(--live);
  }
  .dest-row td {
    background: var(--well);
    padding: 14px 16px;
  }
  .dest-editor {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .dest-tabs {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .dest-tab {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 28px;
    padding: 0 10px;
    border-radius: 6px;
    border: 1px solid var(--crease);
    background: var(--slate);
    color: var(--silver);
    font: 500 12px/1 var(--mono);
    transition: border-color 0.14s var(--ease), color 0.14s var(--ease), background 0.14s var(--ease);
  }
  .dest-tab:hover {
    color: var(--paper);
    border-color: var(--crease-3);
  }
  .dest-tab.on {
    border-color: var(--seal-line);
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  .dest-form {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .dest-fields {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(240px, 1fr));
    gap: 10px;
  }
  .dest-field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .dest-field .field {
    height: 32px;
    font-size: 12.5px;
  }
  .dest-actions {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  @media (max-width: 860px) {
    .stats-grid {
      grid-template-columns: repeat(2, 1fr);
    }
    .fb-row {
      flex-direction: column;
    }
  }
</style>
