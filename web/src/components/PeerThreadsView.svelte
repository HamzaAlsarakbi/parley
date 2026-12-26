<script lang="ts">
  import { tick } from "svelte";
  import { fly } from "svelte/transition";
  import {
    store,
    type AutonomyMode,
    type DiscoveredThreadItem
  } from "../lib/mockStore.svelte";

  let listEl = $state<HTMLElement | null>(null);
  let focusedAddress = $state<string | null>(null);

  interface PeerSummary {
    owner: string;
    ownerColor: string;
    ownerInitial: string;
    count: number;
  }

  interface ProjectGroup {
    key: string;
    owner: string;
    ownerColor: string;
    ownerInitial: string;
    project: string;
    threads: DiscoveredThreadItem[];
  }

  const peerSummaries = $derived.by<PeerSummary[]>(() => {
    const byOwner: Record<string, PeerSummary> = Object.create(null);
    for (const dt of store.discoveredThreads) {
      let entry = byOwner[dt.owner];
      if (!entry) {
        entry = {
          owner: dt.owner,
          ownerColor: dt.ownerColor,
          ownerInitial: dt.ownerInitial,
          count: 0
        };
        byOwner[dt.owner] = entry;
      }
      entry.count += 1;
    }
    return Object.values(byOwner).sort((a, b) => a.owner.localeCompare(b.owner));
  });

  const activePeer = $derived(
    store.selectedDiscoveredPeer === "all" ||
      peerSummaries.some((p) => p.owner === store.selectedDiscoveredPeer)
      ? store.selectedDiscoveredPeer
      : "all"
  );

  const visibleGroups = $derived.by<ProjectGroup[]>(() => {
    const filtered =
      activePeer === "all"
        ? store.discoveredThreads
        : store.discoveredThreads.filter((dt) => dt.owner === activePeer);

    const byKey: Record<string, ProjectGroup> = Object.create(null);
    for (const dt of filtered) {
      const key = `${dt.owner}/${dt.project}`;
      let grp = byKey[key];
      if (!grp) {
        grp = {
          key,
          owner: dt.owner,
          ownerColor: dt.ownerColor,
          ownerInitial: dt.ownerInitial,
          project: dt.project,
          threads: []
        };
        byKey[key] = grp;
      }
      grp.threads.push(dt);
    }

    const groups = Object.values(byKey).sort(
      (a, b) => a.owner.localeCompare(b.owner) || a.project.localeCompare(b.project)
    );
    for (const g of groups) {
      g.threads.sort((a, b) => a.slug.localeCompare(b.slug));
    }
    return groups;
  });

  function autonomyLabel(mode: AutonomyMode, maxTurns: number): string {
    if (mode === "approve") return "Require approval";
    if (maxTurns === 0) return "Auto-send (no cap)";
    return `Auto-send (cap ${maxTurns})`;
  }

  $effect(() => {
    const target = store.highlightedThreadAddress;
    if (!target) return;

    let cancelled = false;
    let timer: ReturnType<typeof setTimeout> | undefined;

    void tick().then(() => {
      if (cancelled) return;
      const cards = listEl?.querySelectorAll<HTMLElement>("[data-thread-address]");
      let match: HTMLElement | null = null;
      if (cards) {
        for (const el of cards) {
          if (el.dataset.threadAddress === target) {
            match = el;
            break;
          }
        }
      }
      if (match) {
        const reducedMotion =
          typeof window !== "undefined" &&
          window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        match.scrollIntoView({
          behavior: reducedMotion ? "auto" : "smooth",
          block: "center"
        });
        focusedAddress = target;
      }
      timer = setTimeout(() => {
        if (store.highlightedThreadAddress === target) {
          store.highlightedThreadAddress = null;
        }
        if (focusedAddress === target) {
          focusedAddress = null;
        }
      }, 1800);
    });

    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  });
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Shared with you</div>
        <h1>Peer threads</h1>
      </div>
      {#if store.discoveredThreads.length > 0}
        <span class="badge num">
          {store.discoveredThreads.length} {store.discoveredThreads.length === 1 ? "thread" : "threads"}
        </span>
      {/if}
    </div>

    {#if store.discoveredThreads.length === 0}
      <div class="panel">
        <div class="panel-body" style="color:var(--ash)">
          No peers have shared threads with you yet.
        </div>
      </div>
    {:else}
      <div class="split">
        <div class="panel">
          <div class="panel-head"><h2>Peers</h2></div>
          <div class="peer-list">
            <button
              type="button"
              class="peer-item"
              class:on={activePeer === "all"}
              onclick={() => (store.selectedDiscoveredPeer = "all")}
            >
              <span class="left">
                <span class="all-mark" aria-hidden="true">
                  <svg class="ic" viewBox="0 0 24 24">
                    <path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" />
                    <circle cx="9" cy="7" r="4" />
                    <path d="M22 21v-2a4 4 0 0 0-3-3.87" />
                    <path d="M16 3.13a4 4 0 0 1 0 7.75" />
                  </svg>
                </span>
                <span class="peer-handle">All peers</span>
              </span>
              <span class="mono num cnt">{store.discoveredThreads.length}</span>
            </button>

            {#each peerSummaries as p (p.owner)}
              <button
                type="button"
                class="peer-item"
                class:on={activePeer === p.owner}
                onclick={() => (store.selectedDiscoveredPeer = p.owner)}
              >
                <span class="left">
                  <span class="av" style={`background:${p.ownerColor}`}>{p.ownerInitial}</span>
                  <span class="peer-handle">@{p.owner}</span>
                </span>
                <span class="mono num cnt">{p.count}</span>
              </button>
            {/each}
          </div>
        </div>

        <div class="stack" bind:this={listEl}>
          {#each visibleGroups as grp (grp.key)}
            <section class="proj-group">
              <div class="proj-head">
                <div class="proj-id">
                  <span class="av" style={`background:${grp.ownerColor}`}>{grp.ownerInitial}</span>
                  <span class="mono proj-name">{grp.owner} / {grp.project}</span>
                </div>
                <span class="badge num">
                  {grp.threads.length} {grp.threads.length === 1 ? "thread" : "threads"}
                </span>
              </div>

              {#each grp.threads as th (th.address)}
                <div
                  class="shared-row"
                  class:focused={focusedAddress === th.address}
                  data-thread-address={th.address}
                >
                  <div class="shared-main">
                    <div class="shared-handle-line">
                      <span class={`dot ${th.paused ? "paused" : th.availability}`}></span>
                      <span class="mono shared-handle">{th.address}</span>
                    </div>

                    {#if th.title}
                      <div class="shared-title">{th.title}</div>
                    {/if}

                    {#if th.description}
                      <p class="shared-desc">{th.description}</p>
                    {/if}

                    <div class="shared-meta">
                      <span
                        class="badge"
                        class:seal={th.paused}
                        class:live={!th.paused && th.availability === "online"}
                      >
                        {th.paused ? "paused" : th.availability}
                      </span>
                      <span class="badge">
                        {autonomyLabel(th.defaultAutonomy, th.defaultMaxTurns)}
                      </span>
                    </div>
                  </div>

                  <div class="shared-actions">
                    <button
                      type="button"
                      class="btn sm"
                      onclick={() => store.copy(th.address, `Copied ${th.address}`)}
                    >
                      Copy handle
                    </button>
                  </div>
                </div>
              {/each}
            </section>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .scroll-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .split {
    display: grid;
    grid-template-columns: 240px minmax(0, 1fr);
    gap: 18px;
    align-items: start;
  }
  .peer-list {
    display: flex;
    flex-direction: column;
    padding: 6px;
    gap: 2px;
  }
  .peer-item {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    padding: 9px 11px;
    border-radius: 8px;
    color: var(--silver);
    font-weight: 500;
    text-align: left;
    transition: background 0.14s var(--ease), color 0.14s var(--ease);
  }
  .peer-item:hover {
    background: var(--slate-2);
    color: var(--paper);
  }
  .peer-item.on {
    background: var(--slate-2);
    color: var(--paper);
    box-shadow: inset 2px 0 0 var(--seal);
  }
  .peer-item .left {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .all-mark {
    width: 24px;
    height: 24px;
    border-radius: 50%;
    display: inline-grid;
    place-items: center;
    background: var(--well);
    border: 1px solid var(--crease-2);
    color: var(--silver);
    flex: none;
  }
  .all-mark .ic {
    width: 13px;
    height: 13px;
  }
  .peer-handle {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .cnt {
    font-size: 11px;
    color: var(--ash);
    flex: none;
  }
  .peer-item.on .cnt {
    color: var(--seal-bright);
  }
  .proj-group {
    border-radius: var(--r-l);
    background: var(--slate);
    border: 1px solid var(--crease);
    overflow: hidden;
  }
  .proj-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 13px 18px;
    border-bottom: 1px solid var(--crease);
    background: rgba(255, 255, 255, 0.015);
    flex-wrap: wrap;
  }
  .proj-id {
    display: flex;
    align-items: center;
    gap: 10px;
    min-width: 0;
  }
  .proj-name {
    font-size: 14px;
    font-weight: 600;
    line-height: 1.25;
    color: var(--paper);
    overflow-wrap: anywhere;
  }
  .shared-row {
    display: grid;
    grid-template-columns: minmax(0, 1fr) auto;
    gap: 16px;
    padding: 15px 18px;
    border-bottom: 1px solid var(--crease);
    align-items: start;
    transition: background 0.22s var(--ease), box-shadow 0.22s var(--ease);
  }
  .shared-row:last-child {
    border-bottom: 0;
  }
  .shared-row.focused {
    background: rgba(245, 158, 11, 0.08);
    box-shadow: inset 0 0 0 1px var(--seal), inset 3px 0 0 var(--seal);
  }
  .shared-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
  }
  .shared-handle-line {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
  }
  .shared-handle {
    font-weight: 600;
    font-size: 13.5px;
    line-height: 1.35;
    color: var(--paper);
    overflow-wrap: anywhere;
  }
  .shared-title {
    font-size: 13.5px;
    font-weight: 500;
    line-height: 1.35;
    color: var(--paper);
    overflow-wrap: anywhere;
  }
  .shared-desc {
    margin: 0;
    color: var(--silver);
    font-size: 13px;
    line-height: 1.5;
    max-width: 68ch;
    text-wrap: pretty;
    overflow-wrap: anywhere;
  }
  .shared-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-wrap: wrap;
    margin-top: 4px;
  }
  .shared-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    flex: none;
  }

  @media (max-width: 860px) {
    .split {
      grid-template-columns: 1fr;
    }
  }
  @media (max-width: 680px) {
    .shared-row {
      grid-template-columns: 1fr;
      gap: 12px;
    }
    .shared-actions {
      justify-content: flex-start;
    }
  }
</style>
