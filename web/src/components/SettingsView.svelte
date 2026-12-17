<script lang="ts">
  import { fade, fly, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "../lib/mockStore.svelte";

  let newDeviceName = $state("");
  let showAddWebhook = $state(false);
  let whName = $state("");
  let whUrl = $state("");
  let whEvents = $state<string[]>(["inbox", "needs_approval", "ping"]);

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
        <h2>Device and MCP tokens</h2>
        <button class="btn sm seal" onclick={openCreateToken}>Create MCP token</button>
      </div>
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
              <tr>
                <td>{d.name}</td>
                <td class="mono" style="color:var(--ash)">{d.prefix}</td>
                <td class="mono" style="color:var(--silver)">{d.lastUsed}</td>
                <td style="text-align:right">
                  <button class="btn xs danger" onclick={() => store.revokeDevice(d.id)}>Revoke</button>
                </td>
              </tr>
            {/each}
          {/if}
        </tbody>
      </table>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Allowlisted webhooks</h2>
        <div style="display:flex;align-items:center;gap:10px">
          <button class="btn sm" onclick={() => (showAddWebhook = !showAddWebhook)}>
            {showAddWebhook ? "Cancel" : "Add webhook"}
          </button>
        </div>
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
              {#each ["inbox", "needs_approval", "ping", "resolved"] as ev}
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

      <table class="tbl">
        <thead>
          <tr><th>Name</th><th>Endpoint (metadata-only)</th><th>Events</th><th>Status</th><th></th></tr>
        </thead>
        <tbody>
          {#if store.webhooks.length === 0}
            <tr>
              <td colspan="5" style="color:var(--ash)">No webhooks configured. Add a Discord, Telegram, or ntfy endpoint to receive metadata-only alerts and pings.</td>
            </tr>
          {:else}
            {#each store.webhooks as w (w.id)}
              <tr>
                <td>{w.name}</td>
                <td class="mono" style="font-size:12px;color:var(--ash)">{w.url}</td>
                <td>
                  <div style="display:flex;gap:5px;flex-wrap:wrap">
                    {#each w.events as ev}
                      <span class="badge">{ev}</span>
                    {/each}
                  </div>
                </td>
                <td class="mono" style="color:var(--live)">{w.lastStatus}</td>
                <td style="text-align:right">
                  <div style="display:flex;gap:6px;justify-content:flex-end">
                    <button class="btn xs" onclick={() => store.testWebhook(w.id)}>Test</button>
                    <button class="btn xs danger" onclick={() => store.deleteWebhook(w.id)}>Delete</button>
                  </div>
                </td>
              </tr>
            {/each}
          {/if}
        </tbody>
      </table>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Passkeys</h2>
        <button class="btn sm" onclick={() => store.addPasskey("Additional passkey")}>Add passkey</button>
      </div>
      <table class="tbl">
        <thead>
          <tr><th>Key</th><th>Created</th><th>Last used</th><th></th></tr>
        </thead>
        <tbody>
          {#each store.passkeys as pk (pk.id)}
            <tr>
              <td>{pk.name}</td>
              <td class="mono">{pk.created}</td>
              <td class="mono">{pk.lastUsed}</td>
              <td style="text-align:right">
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
              <input class="field" required bind:value={newDeviceName} placeholder="T3 Code workstation or parley watch" />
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
            <div class="rail-label" style="margin-bottom:6px">Hosted MCP config (T3 Code, BB, Claude Code, Codex)</div>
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
  .wh-grid {
    display: grid;
    grid-template-columns: 1fr 2fr;
    gap: 12px;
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
  }
</style>
