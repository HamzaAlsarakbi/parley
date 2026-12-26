<script lang="ts">
  import { fly } from "svelte/transition";
  import ParleyLogo from "../lib/ParleyLogo.svelte";
  import { store, type Screen } from "../lib/mockStore.svelte";

  let navEl = $state<HTMLElement | null>(null);
  let menuWrapEl = $state<HTMLElement | null>(null);
  let menuOpen = $state(false);
  let indLeft = $state(0);
  let indWidth = $state(0);
  let indVisible = $state(false);
  let indReady = $state(false);

  const navKey = $derived(
    store.screen === "received" || store.screen === "sent" || store.screen === "resolved" ? "board" : store.screen
  );

  const navItems = $derived(
    [
      { key: "board", screen: "received", label: "Board", mobileLabel: "Board" },
      { key: "groups", screen: "groups", label: "Groups", mobileLabel: "Groups" },
      { key: "threads", screen: "threads", label: "My threads", mobileLabel: "Mine" },
      { key: "peer-threads", screen: "peer-threads", label: "Peer threads", mobileLabel: "Peers" },
      { key: "sharing", screen: "sharing", label: "Sharing", mobileLabel: "Sharing" },
      { key: "settings", screen: "settings", label: "Settings", mobileLabel: "Settings" },
      ...(store.isOperator
        ? [{ key: "operator", screen: "operator", label: "Operator", mobileLabel: "Operator" }]
        : [])
    ] as { key: string; screen: Screen; label: string; mobileLabel: string }[]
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

  function onWindowClick(e: MouseEvent) {
    if (menuOpen && menuWrapEl && !menuWrapEl.contains(e.target as Node)) {
      menuOpen = false;
    }
  }

  function onWindowKey(e: KeyboardEvent) {
    if (e.key === "Escape" && menuOpen) {
      menuOpen = false;
    }
  }

  $effect(() => {
    void navKey;
    void store.pendingApprovals;
    measureIndicator();
  });
</script>

<svelte:window onresize={measureIndicator} onclick={onWindowClick} onkeydown={onWindowKey} />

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
      {#each navItems as item (item.key)}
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
          {:else if item.key === "groups"}
            <svg class="ic" viewBox="0 0 24 24"><path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18" /></svg>
          {:else if item.key === "threads"}
            <svg class="ic" viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /><circle cx="19" cy="14" r="2.5" /></svg>
          {:else if item.key === "peer-threads"}
            <svg class="ic" viewBox="0 0 24 24"><circle cx="18" cy="5" r="2.75" /><circle cx="6" cy="12" r="2.75" /><circle cx="18" cy="19" r="2.75" /><path d="m8.5 13.4 7 4.2M15.5 6.4l-7 4.2" /></svg>
          {:else if item.key === "sharing"}
            <svg class="ic" viewBox="0 0 24 24"><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /><circle cx="9" cy="7" r="4" /><path d="M22 21v-2a4 4 0 0 0-3-3.87" /><path d="M16 3.13a4 4 0 0 1 0 7.75" /></svg>
          {:else if item.key === "settings"}
            <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l-.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.85 1 1.51 1H21a2 2 0 0 1 0 4h-.09c-.66 0-1.25.4-1.51 1z" /></svg>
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
      <span>Search</span>
      <kbd>Ctrl K</kbd>
    </button>

    <div class="memenu" bind:this={menuWrapEl}>
      <button
        class="me-btn"
        class:on={menuOpen || navKey === "settings"}
        aria-haspopup="menu"
        aria-expanded={menuOpen}
        onclick={() => (menuOpen = !menuOpen)}
      >
        <span class="av" style="background:#f59e0b">{store.currentUser[0]?.toUpperCase() ?? "P"}</span>
        <span>{store.currentUser}</span>
        {#if store.newsUnread}
          <i class="ndot" aria-label="New in What's new"></i>
        {/if}
      </button>

      {#if menuOpen}
        <div class="pop" role="menu" transition:fly={{ y: -6, duration: 150 }}>
          <button
            type="button"
            role="menuitem"
            onclick={() => {
              menuOpen = false;
              store.go("settings");
            }}
          >
            <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3" /></svg>
            <span>Settings</span>
          </button>

          {#if store.isOperator}
            <button
              type="button"
              role="menuitem"
              onclick={() => {
                menuOpen = false;
                store.go("operator");
              }}
            >
              <svg class="ic" viewBox="0 0 24 24"><path d="M12 2L4 5v6c0 5.5 3.4 10.6 8 12 4.6-1.4 8-6.5 8-12V5l-8-3z" /></svg>
              <span>Operator</span>
            </button>
          {/if}

          <button
            type="button"
            role="menuitem"
            onclick={() => {
              menuOpen = false;
              store.newsOpen = true;
            }}
          >
            <svg class="ic" viewBox="0 0 24 24"><path d="m12 3 1.9 5.8L20 10l-5.2 3.2L16.5 19 12 15.6 7.5 19l1.7-5.8L4 10l6.1-1.2z" /></svg>
            <span>What's new</span>
            {#if store.newsUnread}
              <i class="ndot"></i>
            {/if}
          </button>

          <button
            type="button"
            role="menuitem"
            onclick={() => {
              menuOpen = false;
              store.feedbackOpen = true;
            }}
          >
            <svg class="ic" viewBox="0 0 24 24"><path d="M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z" /></svg>
            <span>Send feedback</span>
          </button>

          <hr />

          <button
            type="button"
            role="menuitem"
            class="signout"
            onclick={() => {
              menuOpen = false;
              void store.logout();
            }}
          >
            <svg class="ic" viewBox="0 0 24 24"><path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9" /></svg>
            <span>Sign out</span>
          </button>
        </div>
      {/if}
    </div>
  </div>
</header>

<nav class="tabbar">
  {#each navItems.slice(0, 6) as item (item.key)}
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
      {:else if item.key === "groups"}
        <svg class="ic" viewBox="0 0 24 24"><path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18" /></svg>
      {:else if item.key === "threads"}
        <svg class="ic" viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /></svg>
      {:else if item.key === "peer-threads"}
        <svg class="ic" viewBox="0 0 24 24"><circle cx="18" cy="5" r="2.75" /><circle cx="6" cy="12" r="2.75" /><circle cx="18" cy="19" r="2.75" /><path d="m8.5 13.4 7 4.2M15.5 6.4l-7 4.2" /></svg>
      {:else if item.key === "sharing"}
        <svg class="ic" viewBox="0 0 24 24"><circle cx="9" cy="7" r="4" /><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /></svg>
      {:else}
        <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3" /></svg>
      {/if}
      <span>{item.mobileLabel}</span>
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
    gap: 9px;
    height: 34px;
    padding: 0 10px 0 12px;
    border-radius: var(--r-s);
    border: 1px solid var(--crease-2);
    background: var(--well);
    color: var(--ash);
    font-size: 13px;
    transition: border-color 0.16s var(--ease), color 0.16s var(--ease), background 0.16s var(--ease);
  }
  .search-slot:hover {
    border-color: var(--crease-3);
    background: var(--slate);
    color: var(--paper);
  }

  .memenu {
    position: relative;
    align-self: center;
  }
  .me-btn {
    position: relative;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 4px 11px 4px 4px;
    border-radius: 99px;
    border: 1px solid transparent;
    color: var(--silver);
    font-weight: 500;
    font-size: 13px;
    transition: background 0.15s var(--ease), color 0.15s var(--ease), border-color 0.15s var(--ease);
  }
  .me-btn:hover,
  .me-btn.on {
    background: var(--slate-2);
    border-color: var(--crease-2);
    color: var(--paper);
  }
  .me-btn .av {
    width: 26px;
    height: 26px;
  }
  .ndot {
    flex: none;
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--seal-bright);
    box-shadow: 0 0 0 3px var(--obsidian), 0 0 12px rgba(251, 191, 36, 0.75);
  }
  .me-btn > .ndot {
    position: absolute;
    left: 22px;
    top: 2px;
  }

  .pop {
    position: absolute;
    right: 0;
    top: 44px;
    min-width: 210px;
    padding: 6px;
    border-radius: 12px;
    background: var(--slate-2);
    border: 1px solid var(--crease-2);
    box-shadow: 0 18px 48px rgba(0, 0, 0, 0.65);
    display: flex;
    flex-direction: column;
    gap: 2px;
    z-index: 40;
  }
  .pop button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border-radius: 8px;
    color: var(--silver);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition: background 0.13s var(--ease), color 0.13s var(--ease);
  }
  .pop button:hover {
    background: var(--slate-3);
    color: var(--paper);
  }
  .pop button:hover .ic {
    color: var(--seal-bright);
  }
  .pop button.signout {
    color: var(--danger);
  }
  .pop button.signout:hover {
    background: var(--danger-dim);
    color: var(--danger);
  }
  .pop button.signout:hover .ic {
    color: var(--danger);
  }
  .pop .ndot {
    margin-left: auto;
    box-shadow: 0 0 10px rgba(251, 191, 36, 0.75);
  }
  .pop hr {
    width: 100%;
    border: 0;
    border-top: 1px solid var(--crease);
    margin: 4px 0;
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
      padding: 0 2px;
    }
    .tabbar a {
      flex: 1;
      min-width: 0;
      display: flex;
      flex-direction: column;
      align-items: center;
      justify-content: center;
      gap: 3px;
      font-size: 10.5px;
      font-weight: 500;
      color: var(--ash);
      white-space: nowrap;
    }
    .tabbar a.on {
      color: var(--seal-bright);
    }
  }
</style>
