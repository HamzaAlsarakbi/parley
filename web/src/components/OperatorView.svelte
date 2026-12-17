<script lang="ts">
  import { fly } from "svelte/transition";
  import { store } from "../lib/mockStore.svelte";

  let inviteFor = $state("");

  function formatBytes(b: number): string {
    if (b < 1024) return `${b} B`;
    if (b < 1024 * 1024) return `${(b / 1024).toFixed(1)} KB`;
    if (b < 1024 * 1024 * 1024) return `${(b / (1024 * 1024)).toFixed(1)} MB`;
    return `${(b / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }

  async function onCreateInvite(e: Event) {
    e.preventDefault();
    await store.createInvite(inviteFor || "friend");
    inviteFor = "";
  }
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Instance operations</div>
        <h1>Operator</h1>
      </div>
      <form class="inv-form" onsubmit={onCreateInvite}>
        <input class="field" style="width:180px;height:36px" bind:value={inviteFor} placeholder="Friend name (e.g. sami)" />
        <button type="submit" class="btn seal">Create invite</button>
      </form>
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
      <table class="tbl">
        <thead>
          <tr><th>Username</th><th>Role</th><th>Joined</th><th></th></tr>
        </thead>
        <tbody>
          {#each store.operatorUsers as user (user.username)}
            <tr>
              <td class="mono">{user.username}</td>
              <td>
                {#if user.operator}
                  <span class="badge seal">Operator</span>
                {:else}
                  User
                {/if}
              </td>
              <td class="mono">{user.created}</td>
              <td style="text-align:right">
                {#if user.username !== store.currentUser}
                  <button class="btn xs" onclick={() => store.createResetLink(user.username)}>
                    Reset passkey
                  </button>
                {/if}
              </td>
            </tr>
          {/each}
        </tbody>
      </table>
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
  .inv-form {
    display: flex;
    align-items: center;
    gap: 8px;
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
  @media (max-width: 860px) {
    .stats-grid {
      grid-template-columns: repeat(2, 1fr);
    }
  }
</style>
