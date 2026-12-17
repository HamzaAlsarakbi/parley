<script lang="ts">
  import { fade, fly, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "../lib/mockStore.svelte";

  const sampleToken = "ply_live_9f4e2a8c7b1d0e6a3c5f9128d40b7e21";
  const mcpSnippet = JSON.stringify(
    {
      mcpServers: {
        parley: {
          url: "https://parley.hamzaalsarakbi.com/mcp",
          headers: { Authorization: `Bearer ${sampleToken}` }
        }
      }
    },
    null,
    2
  );
  const installCmd = "curl -fsSL https://parley.hamzaalsarakbi.com/install.sh | sh && parley login";
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Account, MCP tokens, and alerts</div>
        <h1>Settings</h1>
      </div>
    </div>

    <section class="panel">
      <div class="panel-head">
        <h2>Device and MCP tokens</h2>
        <button class="btn sm seal" onclick={() => (store.tokenModalOpen = true)}>Create MCP token</button>
      </div>
      <table class="tbl">
        <thead>
          <tr><th>Device</th><th>Prefix</th><th>Last used</th><th></th></tr>
        </thead>
        <tbody>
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
        </tbody>
      </table>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Browser Web Push and allowlisted webhooks</h2>
        <div style="display:flex;align-items:center;gap:10px">
          <span style="font-size:13px;color:var(--silver)">Browser push</span>
          <button
            class="sw"
            class:on={store.pushEnabled}
            aria-label="Toggle browser push"
            onclick={() => {
              store.pushEnabled = !store.pushEnabled;
              store.toast(store.pushEnabled ? "Browser push enabled" : "Browser push muted");
            }}
          ></button>
        </div>
      </div>
      <table class="tbl">
        <thead>
          <tr><th>Name</th><th>Endpoint (metadata-only)</th><th>Events</th><th>Status</th><th></th></tr>
        </thead>
        <tbody>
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
                <button class="btn xs" onclick={() => store.toast("Metadata-only test payload delivered (200 OK)")}>
                  Test
                </button>
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
    </section>

    <section class="panel">
      <div class="panel-head">
        <h2>Passkeys</h2>
        <button class="btn sm" onclick={() => store.toast("WebAuthn attestation prompt opened")}>Add passkey</button>
      </div>
      <table class="tbl">
        <thead>
          <tr><th>Key</th><th>Created</th><th>Last used</th><th></th></tr>
        </thead>
        <tbody>
          <tr>
            <td>MacBook Pro Touch ID</td>
            <td class="mono">2026-12-01</td>
            <td class="mono">Today</td>
            <td style="text-align:right"><button class="btn xs quiet" disabled>Last key</button></td>
          </tr>
          <tr>
            <td>YubiKey 5C</td>
            <td class="mono">2026-12-02</td>
            <td class="mono">3d ago</td>
            <td style="text-align:right"><button class="btn xs danger" onclick={() => store.toast("Passkey removed")}>Remove</button></td>
          </tr>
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
        <div>
          <div class="rail-label" style="margin-bottom:6px">Token (shown once, stored hashed on server)</div>
          <div class="cmd-box">
            <code>{sampleToken}</code>
            <button class="btn xs seal" onclick={() => store.copy(sampleToken)}>Copy</button>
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
</style>
