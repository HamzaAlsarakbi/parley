<script lang="ts">
  import { fade, fly, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store, validateUsernameClient } from "../lib/mockStore.svelte";

  let usernameInput = $state(store.currentUser);
  let usernameBusy = $state(false);
  let usernameErr = $state("");

  let editingDeviceId = $state<string | null>(null);
  let editingDeviceName = $state("");

  let newDeviceName = $state("");
  let showAddWebhook = $state(false);
  let whName = $state("");
  let whUrl = $state("");
  let whEvents = $state<string[]>(["inbox", "needs_approval", "ping"]);

  $effect(() => {
    usernameInput = store.currentUser;
    usernameErr = "";
  });

  const normalizedUsername = $derived(usernameInput.trim().toLowerCase());
  const usernameChanged = $derived(normalizedUsername !== store.currentUser);
  const clientUsernameErr = $derived(
    usernameChanged ? validateUsernameClient(normalizedUsername) : null
  );
  const sampleThread = $derived(
    store.projects[0]?.threads[0]
      ? `${store.projects[0].slug}/${store.projects[0].threads[0].slug}`
      : "jobify/dutch-helper"
  );

  const origin = $derived(typeof window !== "undefined" ? window.location.origin : "https://parley.hamzaalsarakbi.com");
  const displayToken = $derived(store.createdToken ?? "ply_live_9f4e2a8c7b1d0e6a3c5f9128d40b7e21");
  const mcpSnippet = $derived(
    JSON.stringify(
      {
        mcpServers: {
          parley: {
            url: `${origin}/mcp`,
            headers: { Authorization: `Bearer ${displayToken}` }
          }
        }
      },
      null,
      2
    )
  );
  const installCmd = $derived(`curl -fsSL ${origin}/install.sh | sh && parley login ${origin}`);

  function webhookProvider(url: string): string {
    const u = url.toLowerCase();
    if (u.includes("discord.com") || u.includes("discordapp.com")) return "Discord";
    if (u.includes("api.telegram.org")) return "Telegram";
    if (u.includes("ntfy.sh")) return "ntfy";
    return "Webhook";
  }

  function webhookStatusTone(status: string): "live" | "danger" | "neutral" {
    if (status.startsWith("2")) return "live";
    if (status.startsWith("ERR")) return "danger";
    return "neutral";
  }

  async function saveUsername(e: Event) {
    e.preventDefault();
    if (!usernameChanged || clientUsernameErr || usernameBusy) return;
    usernameBusy = true;
    usernameErr = "";
    const res = await store.renameMe(normalizedUsername);
    usernameBusy = false;
    if (!res.ok) {
      usernameErr = res.error ?? "Could not change username.";
    }
  }

  function startRenameDevice(id: string, currentName: string) {
    editingDeviceId = id;
    editingDeviceName = currentName;
  }

  async function commitRenameDevice(id: string) {
    const ok = await store.renameDevice(id, editingDeviceName);
    if (ok) editingDeviceId = null;
  }

  async function openCreateToken() {
    store.createdToken = null;
    newDeviceName = "";
    store.tokenModalOpen = true;
  }

  async function generateToken(e: Event) {
    e.preventDefault();
    await store.createDeviceToken(newDeviceName || "MCP client");
  }

  function toggleEvent(ev: string) {
    if (whEvents.includes(ev)) whEvents = whEvents.filter((x) => x !== ev);
    else whEvents = [...whEvents, ev];
  }

  async function submitWebhook(e: Event) {
    e.preventDefault();
    const ok = await store.createWebhook(whName, whUrl, whEvents);
    if (ok) {
      whName = "";
      whUrl = "";
      showAddWebhook = false;
    }
  }
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Account, MCP tokens, and alerts</div>
        <h1>Settings</h1>
      </div>
      <button class="btn danger" onclick={() => store.logout()}>Sign out</button>
    </div>

    <section class="panel">
      <div class="panel-head">
        <div style="display:flex;align-items:center;gap:12px">
          <span class="av acct-av" style="background:#f59e0b">{store.currentUser[0]?.toUpperCase() ?? "P"}</span>
          <div>
            <div style="display:flex;align-items:center;gap:8px">
              <h2>@{store.currentUser}</h2>
              {#if store.isOperator}
                <span class="badge seal">Operator</span>
              {/if}
            </div>
            <div class="acct-sub">Usernames are unique across this instance (lowercase letters, digits, dashes).</div>
          </div>
        </div>
      </div>

      <form class="panel-body stack" onsubmit={saveUsername}>
        <div class="uname-row">
          <div class="at-input" class:err={Boolean(usernameErr || clientUsernameErr)}>
            <span>@</span>
            <input
              bind:value={usernameInput}
              oninput={() => (usernameErr = "")}
              placeholder="your-handle"
              autocomplete="off"
              spellcheck="false"
            />
          </div>
          <button
            type="submit"
            class="btn seal"
            disabled={!usernameChanged || Boolean(clientUsernameErr) || usernameBusy}
          >
            {usernameBusy ? "Saving..." : "Save username"}
          </button>
        </div>

        {#if usernameErr || clientUsernameErr}
          <div class="err-msg" role="alert">{usernameErr || clientUsernameErr}</div>
        {:else if usernameChanged}
          <div class="acct-hint">
            Thread addresses update automatically to <code class="mono">{normalizedUsername}/{sampleThread}</code>. Passkeys and device tokens stay valid.
          </div>
        {:else}
          <div class="acct-hint">
            Current thread prefix: <code class="mono">{store.currentUser}/{sampleThread}</code>
          </div>
        {/if}
      </form>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Device and MCP tokens</h2>
        <button class="btn sm seal" onclick={openCreateToken}>Create MCP token</button>
      </div>
      <div class="tbl-wrap">
        <table class="tbl">
          <thead>
            <tr><th>Device</th><th>Prefix</th><th>Last used</th><th></th></tr>
          </thead>
          <tbody>
            {#if store.devices.length === 0}
              <tr>
                <td colspan="4" style="color:var(--ash)">No device tokens yet. Create one for hosted MCP or run <code>parley login</code>.</td>
              </tr>
            {:else}
              {#each store.devices as d (d.id)}
                <tr class:editing-row={editingDeviceId === d.id}>
                  <td>
                    {#if editingDeviceId === d.id}
                      <form
                        class="inline-edit"
                        onsubmit={(e) => {
                          e.preventDefault();
                          void commitRenameDevice(d.id);
                        }}
                      >
                        <input
                          class="field inline-field"
                          bind:value={editingDeviceName}
                          maxlength="80"
                          onkeydown={(e) => {
                            if (e.key === "Escape") editingDeviceId = null;
                          }}
                        />
                        <button type="submit" class="btn xs seal" disabled={!editingDeviceName.trim()}>Save</button>
                        <button type="button" class="btn xs quiet" onclick={() => (editingDeviceId = null)}>Cancel</button>
                      </form>
                    {:else}
                      {d.name}
                    {/if}
                  </td>
                  <td class="mono" style="color:var(--ash);white-space:nowrap">{d.prefix}</td>
                  <td class="mono" style="color:var(--silver);white-space:nowrap">{d.lastUsed}</td>
                  <td style="text-align:right;white-space:nowrap">
                    <div style="display:inline-flex;gap:6px">
                      {#if editingDeviceId !== d.id}
                        <button class="btn xs" onclick={() => startRenameDevice(d.id, d.name)}>Rename</button>
                      {/if}
                      <button class="btn xs danger" onclick={() => store.revokeDevice(d.id)}>Revoke</button>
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
      <div class="panel-head">
        <div>
          <h2>Allowlisted webhooks</h2>
        </div>
        <button class="btn sm" onclick={() => (showAddWebhook = !showAddWebhook)}>
          {showAddWebhook ? "Cancel" : "Add webhook"}
        </button>
      </div>

      {#if showAddWebhook}
        <form class="panel-body stack" style="border-bottom:1px solid var(--crease)" onsubmit={submitWebhook}>
          <div class="wh-grid">
            <div>
              <div class="rail-label" style="margin-bottom:6px">Label</div>
              <input class="field" required bind:value={whName} placeholder="Discord #agents-ops" />
            </div>
            <div>
              <div class="rail-label" style="margin-bottom:6px">HTTPS URL ({store.webhookAllowlist.join(", ")})</div>
              <input class="field mono" required bind:value={whUrl} placeholder="https://discord.com/api/webhooks/..." />
            </div>
          </div>
          <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;flex-wrap:wrap">
            <div style="display:flex;gap:6px;flex-wrap:wrap">
              {#each ["inbox", "needs_approval", "ping", "resolved"] as ev (ev)}
                <button
                  type="button"
                  class="btn xs"
                  class:seal={whEvents.includes(ev)}
                  onclick={() => toggleEvent(ev)}
                >
                  {ev}
                </button>
              {/each}
            </div>
            <button type="submit" class="btn sm seal">Save webhook</button>
          </div>
        </form>
      {/if}

      {#if store.webhooks.length === 0}
        <div class="panel-body" style="color:var(--ash);font-size:13px">
          No webhooks configured. Add a Discord, Telegram, or ntfy endpoint to receive metadata-only alerts and pings.
        </div>
      {:else}
        <div class="wh-list">
          {#each store.webhooks as w (w.id)}
            {@const tone = webhookStatusTone(w.lastStatus)}
            <div class="wh-row">
              <div class="wh-main">
                <div class="wh-title-row">
                  <span class="wh-name">{w.name}</span>
                  <span class="badge">{webhookProvider(w.url)}</span>
                  <span
                    class="badge"
                    class:live={tone === "live"}
                    class:danger={tone === "danger"}
                  >
                    {w.lastStatus}
                  </span>
                </div>
                <div class="mono wh-url" title={w.url}>{w.url}</div>
                <div class="wh-events">
                  {#each w.events as ev (ev)}
                    <span class="ev-chip mono">{ev}</span>
                  {/each}
                </div>
              </div>
              <div class="wh-actions">
                <button class="btn xs" onclick={() => store.testWebhook(w.id)}>Test</button>
                <button class="btn xs danger" onclick={() => store.deleteWebhook(w.id)}>Delete</button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Passkeys</h2>
        <button class="btn sm" onclick={() => store.addPasskey("Additional passkey")}>Add passkey</button>
      </div>
      <div class="tbl-wrap">
        <table class="tbl">
          <thead>
            <tr><th>Key</th><th>Created</th><th>Last used</th><th></th></tr>
          </thead>
          <tbody>
            {#each store.passkeys as pk (pk.id)}
              <tr>
                <td>{pk.name}</td>
                <td class="mono" style="white-space:nowrap">{pk.created}</td>
                <td class="mono" style="white-space:nowrap">{pk.lastUsed}</td>
                <td style="text-align:right;white-space:nowrap">
                  {#if store.passkeys.length <= 1}
                    <button class="btn xs quiet" disabled>Last key</button>
                  {:else}
                    <button class="btn xs danger" onclick={() => store.deletePasskey(pk.id)}>Remove</button>
                  {/if}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    </section>
  </div>
</div>

{#if store.tokenModalOpen}
  <div
    class="modal-bg"
    role="presentation"
    transition:fade={{ duration: 150 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.tokenModalOpen = false;
    }}
  >
    <div
      class="modal"
      role="dialog"
      aria-label="Create MCP token"
      transition:scale={{ start: 0.96, duration: 180, easing: cubicOut }}
    >
      <div class="panel-head">
        <h2>New device and MCP token</h2>
        <button class="btn xs quiet" onclick={() => (store.tokenModalOpen = false)}>Close</button>
      </div>
      <div class="panel-body stack">
        {#if !store.createdToken}
          <form class="stack" onsubmit={generateToken}>
            <div>
              <div class="rail-label" style="margin-bottom:6px">Device label</div>
              <input class="field" required bind:value={newDeviceName} placeholder="Workstation or parley watch" />
            </div>
            <div style="display:flex;justify-content:flex-end">
              <button type="submit" class="btn seal">Generate token</button>
            </div>
          </form>
        {:else}
          <div>
            <div class="rail-label" style="margin-bottom:6px">Token (shown once, stored hashed on server)</div>
            <div class="cmd-box">
              <code>{displayToken}</code>
              <button class="btn xs seal" onclick={() => store.copy(displayToken)}>Copy</button>
            </div>
          </div>
          <div>
            <div class="rail-label" style="margin-bottom:6px">Hosted MCP config</div>
            <div class="cmd-box" style="align-items:flex-start">
              <pre style="margin:0;flex:1;color:var(--paper)">{mcpSnippet}</pre>
              <button class="btn xs quiet" onclick={() => store.copy(mcpSnippet)}>Copy</button>
            </div>
          </div>
          <div>
            <div class="rail-label" style="margin-bottom:6px">Or local CLI and watcher</div>
            <div class="cmd-box">
              <code>{installCmd}</code>
              <button class="btn xs quiet" onclick={() => store.copy(installCmd)}>Copy</button>
            </div>
          </div>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .scroll-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .tbl-wrap {
    overflow-x: auto;
  }
  .acct-av {
    width: 36px;
    height: 36px;
    font-size: 14px;
  }
  .acct-sub {
    font-size: 12.5px;
    color: var(--ash);
    margin-top: 2px;
  }
  .uname-row {
    display: flex;
    align-items: center;
    gap: 10px;
    max-width: 460px;
  }
  .at-input {
    flex: 1;
    display: flex;
    align-items: center;
    height: 36px;
    padding-left: 11px;
    border-radius: var(--r-s);
    border: 1px solid var(--crease-2);
    background: var(--well);
    transition: border-color 0.15s var(--ease), box-shadow 0.15s var(--ease);
  }
  .at-input:focus-within {
    border-color: var(--seal-line);
    box-shadow: 0 0 0 3px rgba(245, 158, 11, 0.12);
  }
  .at-input.err {
    border-color: rgba(248, 113, 113, 0.65);
    box-shadow: 0 0 0 3px rgba(248, 113, 113, 0.12);
  }
  .at-input span {
    color: var(--ash);
    font: 500 13px/1 var(--mono);
  }
  .at-input input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    padding: 0 10px 0 4px;
    font: 500 13px/1 var(--mono);
    color: var(--paper);
  }
  .acct-hint {
    font-size: 12.5px;
    color: var(--ash);
  }
  .acct-hint code {
    color: var(--seal-bright);
    font-size: 12px;
  }
  .err-msg {
    font-size: 12.5px;
    color: var(--danger);
  }
  .editing-row {
    background: rgba(245, 158, 11, 0.04);
  }
  .inline-edit {
    display: flex;
    align-items: center;
    gap: 7px;
  }
  .inline-field {
    height: 28px;
    width: min(260px, 50vw);
    font-size: 13px;
    padding: 0 9px;
  }
  .wh-grid {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 12px;
  }
  .wh-list {
    display: flex;
    flex-direction: column;
  }
  .wh-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 18px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--crease);
  }
  .wh-row:last-child {
    border-bottom: 0;
  }
  .wh-main {
    min-width: 0;
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .wh-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .wh-name {
    font-size: 14px;
    font-weight: 600;
    color: var(--paper);
  }
  .wh-url {
    font-size: 12px;
    color: var(--ash);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .wh-events {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
  }
  .ev-chip {
    display: inline-flex;
    align-items: center;
    height: 20px;
    padding: 0 7px;
    border-radius: 5px;
    background: var(--well);
    border: 1px solid var(--crease);
    font-size: 11px;
    color: var(--silver);
  }
  .wh-actions {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .modal-bg {
    position: fixed;
    inset: 0;
    z-index: 70;
    background: rgba(4, 6, 10, 0.72);
    backdrop-filter: blur(5px);
    display: grid;
    place-items: center;
    padding: 20px;
  }
  .modal {
    width: min(560px, 100%);
    border-radius: 14px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.65);
    overflow: hidden;
  }
  @media (max-width: 720px) {
    .wh-grid {
      grid-template-columns: 1fr;
    }
    .wh-row {
      flex-direction: column;
      align-items: flex-start;
    }
    .wh-actions {
      width: 100%;
      justify-content: flex-end;
    }
  }
</style>
