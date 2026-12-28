<script lang="ts">
  import { fly } from "svelte/transition";
  import { store, type Screen } from "../lib/mockStore.svelte";

  let open = $state(false);

  function jump(screen: Screen) {
    open = false;
    store.go(screen);
  }

  function jumpParley(id: string) {
    open = false;
    store.openParley(id);
  }

  function toggleDemoClaim() {
    open = false;
    if (store.screen !== "sent" && store.activeParleyId !== "par_202") {
      store.go("sent");
    }
    store.toggleDemoPeerClaim("par_202");
  }

  const demoClaimed = $derived(
    store.parleys.find((p) => p.id === "par_202")?.phase === "working"
  );
</script>

<div class="mockbar">
  {#if open}
    <div class="list" transition:fly={{ y: 8, duration: 160 }}>
      <div class="grp">App</div>
      <button class:on={store.screen === "received" && !store.activeParleyId} onclick={() => jump("received")}>Board: Received</button>
      <button class:on={store.screen === "sent" && !store.activeParleyId} onclick={() => jump("sent")}>Board: Sent</button>
      <button class:on={store.screen === "resolved" && !store.activeParleyId} onclick={() => jump("resolved")}>Board: Resolved (14d)</button>
      <button class:on={store.screen === "groups"} onclick={() => jump("groups")}>Groups</button>
      <button onclick={() => jumpParley("par_101")}>Drawer: Needs Approval</button>
      <button onclick={() => jumpParley("par_102")}>Drawer: Turn Cap 6/6</button>
      <button onclick={() => jumpParley("par_204")}>Drawer: Sent (Working)</button>
      <button class:on={demoClaimed} onclick={toggleDemoClaim}>
        {demoClaimed ? "Demo: Unclaim par_202" : "Demo: Peer claims par_202"}
      </button>
      <button class:on={store.screen === "threads"} onclick={() => jump("threads")}>My threads</button>
      <button class:on={store.screen === "peer-threads"} onclick={() => jump("peer-threads")}>Peer threads</button>
      <button class:on={store.screen === "sharing"} onclick={() => jump("sharing")}>Sharing and Autonomy</button>
      <button class:on={store.screen === "settings"} onclick={() => jump("settings")}>Settings and MCP</button>
      <button class:on={store.screen === "operator"} onclick={() => jump("operator")}>Operator</button>
      <div class="grp">Auth flows</div>
      <button class:on={store.screen === "login"} onclick={() => jump("login")}>Login (Passkey)</button>
      <button class:on={store.screen === "invite"} onclick={() => jump("invite")}>Accept Invite</button>
      <button class:on={store.screen === "cli-auth"} onclick={() => jump("cli-auth")}>CLI Device Auth</button>
    </div>
  {/if}

  <button class="pill" onclick={() => (open = !open)}>
    <svg class="ic" style="width:14px;height:14px" viewBox="0 0 24 24">
      <rect x="3" y="3" width="7" height="7" rx="1" />
      <rect x="14" y="3" width="7" height="7" rx="1" />
      <rect x="3" y="14" width="7" height="7" rx="1" />
      <rect x="14" y="14" width="7" height="7" rx="1" />
    </svg>
    <span>Demo screens</span>
  </button>
</div>

<style>
  .mockbar {
    position: fixed;
    right: 16px;
    bottom: 16px;
    z-index: 60;
    font-size: 12.5px;
  }
  .pill {
    display: flex;
    align-items: center;
    gap: 7px;
    height: 34px;
    padding: 0 13px;
    border-radius: 99px;
    background: var(--seal);
    color: var(--seal-ink);
    font-weight: 600;
    box-shadow: 0 8px 26px rgba(0, 0, 0, 0.55);
    transition: background 0.15s var(--ease), transform 0.12s var(--ease);
  }
  .pill:hover {
    background: var(--seal-bright);
  }
  .pill:active {
    transform: scale(0.97);
  }
  .list {
    position: absolute;
    right: 0;
    bottom: 42px;
    display: grid;
    gap: 2px;
    min-width: 214px;
    padding: 6px;
    border-radius: 12px;
    background: var(--slate-2);
    border: 1px solid var(--crease-2);
    box-shadow: 0 16px 44px rgba(0, 0, 0, 0.65);
  }
  .grp {
    padding: 6px 10px 3px;
    font: 600 10px/1 var(--mono);
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--ash);
  }
  .list button {
    padding: 7px 10px;
    border-radius: 7px;
    text-align: left;
    color: var(--silver);
    transition: background 0.12s var(--ease), color 0.12s var(--ease);
  }
  .list button:hover {
    background: var(--slate-3);
    color: var(--paper);
  }
  .list button.on {
    background: var(--well);
    color: var(--seal-bright);
  }
  @media (max-width: 680px) {
    .mockbar {
      bottom: 68px;
      right: 12px;
    }
  }
</style>
