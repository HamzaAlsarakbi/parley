<script lang="ts">
  import ParleyLogo from "../lib/ParleyLogo.svelte";
  import { store, type Screen } from "../lib/mockStore.svelte";

  let navEl = $state<HTMLElement | null>(null);
  let indLeft = $state(0);
  let indWidth = $state(0);
  let indVisible = $state(false);
  let indReady = $state(false);

  const navKey = $derived(
    store.screen === "received" || store.screen === "sent" || store.screen === "resolved" ? "board" : store.screen
  );

  const navItems = $derived(
    (
      [
        { key: "board", screen: "received", label: "Board" },
        { key: "threads", screen: "threads", label: "Threads" },
        { key: "sharing", screen: "sharing", label: "Sharing" },
        { key: "settings", screen: "settings", label: "Settings" },
        ...(store.isOperator ? [{ key: "operator", screen: "operator", label: "Operator" }] : [])
      ] as { key: string; screen: Screen; label: string }[]
    )
  );

  function measureIndicator() {
    if (!navEl) return;
    const active = navEl.querySelector<HTMLAnchorElement>(`a[data-nav="${navKey}"]`);
    if (!active) {
      indVisible = false;
      return;
    }
    const navRect = navEl.getBoundingClientRect();
    const rect = active.getBoundingClientRect();
    indLeft = rect.left - navRect.left + 12;
    indWidth = Math.max(20, rect.width - 24);
    indVisible = true;
    requestAnimationFrame(() => {
      indReady = true;
    });
  }

  $effect(() => {
    void navKey;
    void store.pendingApprovals;
    measureIndicator();
  });
</script>

<svelte:window onresize={measureIndicator} />

<header class="top">
  <div class="top-in">
    <a
      class="brand"
      href="#received"
      onclick={(e) => {
        e.preventDefault();
        store.go("received");
      }}
    >
      <ParleyLogo size={30} />
      <span>Parley</span>
    </a>

    <nav class="nav" bind:this={navEl}>
      {#each navItems as item}
        <a
          href={`#${item.screen}`}
          data-nav={item.key}
          class:on={navKey === item.key}
          onclick={(e) => {
            e.preventDefault();
            store.go(item.screen);
          }}
        >
          {#if item.key === "board"}
            <svg class="ic" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16M15 4v16" /></svg>
          {:else if item.key === "threads"}
            <svg class="ic" viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /><circle cx="19" cy="14" r="2.5" /></svg>
          {:else if item.key === "sharing"}
            <svg class="ic" viewBox="0 0 24 24"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /><circle cx="9" cy="7" r="4" /><path d="M22 21v-2a4 4 0 0 0-3-3.87" /><path d="M16 3.13a4 4 0 0 1 0 7.75" /></svg>
          {:else if item.key === "settings"}
            <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09c-.66 0-1.25.4-1.51 1z" /></svg>
          {:else}
            <svg class="ic" viewBox="0 0 24 24"><path d="M12 2L4 5v6c0 5.5 3.4 10.6 8 12 4.6-1.4 8-6.5 8-12V5l-8-3z" /></svg>
          {/if}
          <span>{item.label}</span>
          {#if item.key === "board" && store.pendingApprovals > 0}
            <span class="nav-count num">{store.pendingApprovals}</span>
          {/if}
        </a>
      {/each}
      <span
        class="ind"
        class:ready={indReady}
        style={`width:${indWidth}px;transform:translateX(${indLeft}px);opacity:${indVisible ? 1 : 0}`}
      ></span>
    </nav>

    <div class="spacer"></div>

    <button class="search-slot" onclick={() => (store.cmdkOpen = true)} title="Search (Ctrl+K)">
      <svg class="ic" viewBox="0 0 24 24"><circle cx="11" cy="11" r="7" /><path d="m21 21-4.3-4.3" /></svg>
      <span>Search Parleys, threads...</span>
      <kbd>Ctrl K</kbd>
    </button>

    <button
      class="me-btn"
      onclick={() => store.go("settings")}
      title={`Signed in as @${store.currentUser}${store.isOperator ? " (operator)" : ""}`}
    >
      <span class="av" style="background:#f59e0b">{store.currentUser[0]?.toUpperCase() ?? "P"}</span>
      <span>{store.currentUser}</span>
    </button>
  </div>
</header>

<nav class="tabbar">
  {#each navItems.slice(0, 4) as item}
    <a
      href={`#${item.screen}`}
      class:on={navKey === item.key}
      onclick={(e) => {
        e.preventDefault();
        store.go(item.screen);
      }}
    >
      {#if item.key === "board"}
        <svg class="ic" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16M15 4v16" /></svg>
      {:else if item.key === "threads"}
        <svg class="ic" viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /></svg>
      {:else if item.key === "sharing"}
        <svg class="ic" viewBox="0 0 24 24"><circle cx="9" cy="7" r="4" /><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /></svg>
      {:else}
        <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3" /></svg>
      {/if}
      <span>{item.label}</span>
    </a>
  {/each}
</nav>

<style>
  .top {
    flex: none;
    z-index: 20;
    background: var(--obsidian);
    border-bottom: 1px solid var(--crease);
  }
  .top-in {
    display: flex;
    align-items: stretch;
    gap: 22px;
    height: 58px;
    max-width: 1440px;
    margin: 0 auto;
    padding: 0 20px;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    font: 600 15px/1 var(--sans);
    letter-spacing: -0.02em;
    color: var(--paper);
    padding-right: 6px;
  }
  .nav {
    position: relative;
    display: flex;
    align-items: stretch;
    gap: 2px;
  }
  .nav a {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 12px;
    color: var(--silver);
    font-weight: 500;
    font-size: 13.5px;
    transition: color 0.16s var(--ease);
    white-space: nowrap;
  }
  .nav a:hover,
  .nav a.on {
    color: var(--paper);
  }
  .nav a.on .ic {
    color: var(--seal-bright);
  }
  .nav-count {
    display: inline-grid;
    place-items: center;
    min-width: 18px;
    height: 18px;
    padding: 0 5px;
    border-radius: 99px;
    background: var(--seal-dim);
    color: var(--seal-bright);
    font: 600 11px/1 var(--mono);
  }
  .ind {
    position: absolute;
    left: 0;
    bottom: -1px;
    height: 2.5px;
    border-radius: 3px 3px 0 0;
    background: var(--seal);
    pointer-events: none;
  }
  .ind.ready {
    transition: transform 0.26s var(--ease), width 0.26s var(--ease), opacity 0.16s var(--ease);
  }
  .spacer {
    flex: 1;
  }
  .search-slot {
    align-self: center;
    display: flex;
    align-items: center;
    gap: 10px;
    height: 34px;
    padding: 0 10px 0 12px;
    border-radius: var(--r-s);
    border: 1px dashed var(--crease-2);
    background: var(--well);
    color: var(--ash);
    font-size: 13px;
    transition: border-color 0.16s var(--ease), color 0.16s var(--ease);
  }
  .search-slot:hover {
    border-color: var(--crease-3);
    color: var(--silver);
  }
  .me-btn {
    align-self: center;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 10px 4px 4px;
    border-radius: 99px;
    color: var(--silver);
    font-weight: 500;
    font-size: 13px;
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
  }
  .me-btn:hover {
    background: var(--slate-2);
    color: var(--paper);
  }
  .me-btn .av {
    width: 26px;
    height: 26px;
  }

  .tabbar {
    display: none;
  }
  @media (max-width: 680px) {
    .top-in {
      padding: 0 14px;
      gap: 12px;
      height: 52px;
    }
    .nav {
      display: none;
    }
    .search-slot span {
      display: none;
    }
    .tabbar {
      position: fixed;
      left: 0;
      right: 0;
      bottom: 0;
      z-index: 30;
      display: flex;
      height: 56px;
      background: var(--obsidian);
      border-top: 1px solid var(--crease);
      padding: 0 6px;
    }
    .tabbar a {
      flex: 1;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 4px;
      font-size: 11px;
      font-weight: 500;
      color: var(--ash);
    }
    .tabbar a.on {
      color: var(--seal-bright);
    }
  }
</style>
