<script lang="ts">
  import { flip } from "svelte/animate";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { isPeerWorking, projectColumn, store, type ParleyItem } from "../lib/mockStore.svelte";

  const tab = $derived<"received" | "sent" | "resolved">(
    store.screen === "sent" ? "sent" : store.screen === "resolved" ? "resolved" : "received"
  );

  const recCount = $derived(
    store.parleys.filter((p) => p.direction === "received" && projectColumn(p) !== "resolved").length
  );
  const sentCount = $derived(
    store.parleys.filter((p) => p.direction === "sent" && projectColumn(p) !== "resolved").length
  );
  const resolvedCount = $derived(store.parleys.filter((p) => projectColumn(p) === "resolved").length);

  const scopeItems = $derived(
    tab === "resolved"
      ? store.parleys.filter((p) => projectColumn(p) === "resolved")
      : store.parleys.filter((p) => p.direction === tab && projectColumn(p) !== "resolved")
  );

  const peers = $derived([...new Set(scopeItems.map((p) => p.peer))]);
  const projects = $derived([...new Set(scopeItems.map((p) => p.project))]);
  const threads = $derived([...new Set(scopeItems.map((p) => `${p.project}/${p.thread}`))]);

  const filtered = $derived(
    scopeItems.filter((p) => {
      if (store.filters.peer !== "all" && p.peer !== store.filters.peer) return false;
      if (store.filters.project !== "all" && p.project !== store.filters.project) return false;
      if (store.filters.thread !== "all" && `${p.project}/${p.thread}` !== store.filters.thread) return false;
      return true;
    })
  );

  const hasFilters = $derived(
    store.filters.peer !== "all" || store.filters.project !== "all" || store.filters.thread !== "all"
  );

  const columns = $derived(
    tab === "received"
      ? [
          { id: "inbox", title: "Inbox", hot: false },
          { id: "working", title: "Working", hot: false },
          { id: "needs_approval", title: "Needs Approval", hot: true },
          { id: "waiting_on_peer", title: "Waiting on Peer", hot: false }
        ]
      : [
          { id: "needs_approval", title: "Needs Approval", hot: true },
          { id: "needs_follow_up", title: "Needs Follow-up", hot: false },
          { id: "waiting_on_peer", title: "Waiting on Peer", hot: false }
        ]
  );

  function hasOwnDraft(p: ParleyItem): boolean {
    if (!p.messagesLoaded && p.hasOwnDraft !== undefined) return p.hasOwnDraft;
    return p.messages.some(
      (m) =>
        m.state === "draft" &&
        ((p.direction === "received" && m.side === "target") || (p.direction === "sent" && m.side === "requester"))
    );
  }

  function draftHoldReason(p: ParleyItem) {
    if (!p.messagesLoaded && p.draftHoldReason) return p.draftHoldReason;
    return p.messages.find((m) => m.state === "draft")?.holdReason;
  }

  function sentTurnLabel(p: ParleyItem) {
    const n = !p.messagesLoaded && p.sentTurns !== undefined
      ? p.sentTurns
      : p.messages.filter((m) => m.state === "sent").length;
    return n === 1 ? "1 turn" : `${n} turns`;
  }

  function cardSnippet(p: ParleyItem): string {
    if (p.resolutionSummary) return p.resolutionSummary;
    const last = p.messages[p.messages.length - 1];
    return last?.body ?? p.snippet ?? "";
  }
</script>

<div class="board-shell">
  <div class="board-head">
    <div class="board-head-in">
      <div class="seg" role="tablist">
        <button class:on={tab === "received"} onclick={() => store.go("received")}>
          Received <span class="cnt num">{recCount}</span>
        </button>
        <button class:on={tab === "sent"} onclick={() => store.go("sent")}>
          Sent <span class="cnt num">{sentCount}</span>
        </button>
        <button class:on={tab === "resolved"} onclick={() => store.go("resolved")}>
          Resolved <span class="cnt num">{resolvedCount}</span>
        </button>
      </div>

      <div class="filters">
        <select class="filter-sel" class:active={store.filters.peer !== "all"} bind:value={store.filters.peer}>
          <option value="all">All peers</option>
          {#each peers as x (x)}
            <option value={x}>@{x}</option>
          {/each}
        </select>

        <select class="filter-sel" class:active={store.filters.project !== "all"} bind:value={store.filters.project}>
          <option value="all">All projects</option>
          {#each projects as x (x)}
            <option value={x}>{x}</option>
          {/each}
        </select>

        <select class="filter-sel" class:active={store.filters.thread !== "all"} bind:value={store.filters.thread}>
          <option value="all">All threads</option>
          {#each threads as x (x)}
            <option value={x}>{x}</option>
          {/each}
        </select>

        {#if hasFilters}
          <button
            class="btn xs quiet"
            onclick={() => (store.filters = { peer: "all", project: "all", thread: "all" })}
          >
            Reset
          </button>
        {/if}
      </div>

      <div class="sse-pill">
        <span class={`dot ${store.sseConnected ? "online" : "idle"}`}></span>
        <span>
          {store.sseConnected ? "SSE live" : "Connecting"} · {store.onlineThreadCount}
          {store.onlineThreadCount === 1 ? " thread online" : " threads online"}
        </span>
      </div>
    </div>
  </div>

  {#if tab === "resolved"}
    <div class="resolved-scroll" in:fade={{ duration: 150 }}>
      <div class="resolved-wrap">
        <div class="retention-bar">
          <svg class="ic" style="color:var(--seal-bright)" viewBox="0 0 24 24">
            <circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" />
          </svg>
          <span>Resolved Parleys and their messages are automatically deleted after 14 days.</span>
        </div>

        {#if filtered.length === 0}
          <div class="col-empty">No resolved Parleys match these filters.</div>
        {:else}
          <div class="panel">
            {#each filtered as p (p.id)}
              <div
                class="res-row"
                role="button"
                tabindex="0"
                onclick={() => store.openParley(p.id)}
                onkeydown={(e) => {
                  if (e.key === "Enter" || e.key === " ") {
                    e.preventDefault();
                    store.openParley(p.id);
                  }
                }}
              >
                <div class="res-main">
                  <div class="res-top">
                    <span class="badge">{p.direction}</span>
                    <span class="av" style={`background:${p.peerColor};width:20px;height:20px;font-size:10px`}>
                      {p.peer[0].toUpperCase()}
                    </span>
                    <span class="res-peer">@{p.peer}</span>
                    <span class="addr">
                      <span>{p.project}</span><span class="sep">/</span><span class="th">{p.thread}</span>
                    </span>
                  </div>
                  <div class="res-subj">{p.subject}</div>
                  {#if p.resolutionSummary}
                    <div class="res-sum">{p.resolutionSummary}</div>
                  {/if}
                </div>
                <div class="res-meta">
                  <span class="badge live">Resolved</span>
                  <span class="mono num expiry">Deletes in {p.resolvedDaysLeft ?? 14}d</span>
                </div>
              </div>
            {/each}
          </div>
        {/if}
      </div>
    </div>
  {:else}
    <div class="kanban-scroll">
      <div class="kanban">
        {#each columns as col (col.id)}
          {@const cards = filtered.filter((p) => projectColumn(p) === col.id)}
          <section class="col" class:hot={col.hot && cards.length > 0}>
            <div class="col-head">
              <span class="col-title">{col.title}</span>
              <span class="col-count num">{cards.length}</span>
            </div>
            <div class="col-body">
              {#if cards.length === 0}
                <div class="col-empty" in:fade={{ duration: 160 }}>Nothing here</div>
              {:else}
                {#each cards as p (p.id)}
                  {@const ownDraft = hasOwnDraft(p)}
                  {@const capReached = draftHoldReason(p) === "turn_cap_reached"}
                  <div
                    class="card"
                    class:draft-hot={ownDraft}
                    role="button"
                    tabindex="0"
                    animate:flip={{ duration: 240, easing: cubicOut }}
                    in:fly={{ y: 8, duration: 200, easing: cubicOut }}
                    out:fade={{ duration: 130 }}
                    onclick={() => store.openParley(p.id)}
                    onkeydown={(e) => {
                      if (e.key === "Enter" || e.key === " ") {
                        e.preventDefault();
                        store.openParley(p.id);
                      }
                    }}
                  >
                    <div class="card-top">
                      <div class="card-peer">
                        <span class="av" style={`background:${p.peerColor}`}>{p.peer[0].toUpperCase()}</span>
                        <span>{p.direction === "received" ? "from" : "to"} @{p.peer}</span>
                      </div>
                      <span class="card-age num">{p.updated}</span>
                    </div>

                    <div class="card-subj">{p.subject}</div>
                    <div class="card-snip">{cardSnippet(p)}</div>

                    <div class="card-foot">
                      <span class="addr">
                        <span class={`dot ${p.threadAvailability}`}></span>
                        <span>{p.project}</span><span class="sep">/</span><span class="th">{p.thread}</span>
                      </span>

                      {#if capReached}
                        <span class="badge danger">Cap {p.autoTurnsUsed}/{p.maxTurns}</span>
                      {:else if col.id === "working" || isPeerWorking(p)}
                        <span class="badge working"><span class="work-dot" aria-hidden="true"></span>Working</span>
                      {:else if col.id === "needs_approval"}
                        <span class="badge seal">Draft</span>
                      {:else if p.autonomyMode === "auto" && p.maxTurns === 0}
                        <span class="badge live">Auto · No cap</span>
                      {:else if p.autonomyMode === "auto"}
                        <span class="pips" title={`Autonomous turns used: ${p.autoTurnsUsed} of ${p.maxTurns}`}>
                          {#each Array(p.maxTurns) as _, idx (idx)}
                            <i
                              class="pip"
                              class:on={idx < p.autoTurnsUsed && p.autoTurnsUsed < p.maxTurns - 1}
                              class:warn={idx < p.autoTurnsUsed && p.autoTurnsUsed === p.maxTurns - 1}
                              class:cap={idx < p.autoTurnsUsed && p.autoTurnsUsed >= p.maxTurns}
                            ></i>
                          {/each}
                        </span>
                      {:else}
                        <span class="badge">{sentTurnLabel(p)}</span>
                      {/if}
                    </div>

                    {#if ownDraft}
                      <div class="card-actions">
                        <button
                          class="btn xs seal"
                          onclick={(e) => {
                            e.stopPropagation();
                            store.approveDraft(p.id);
                          }}
                        >
                          Approve and send
                        </button>
                        <button
                          class="btn xs"
                          onclick={(e) => {
                            e.stopPropagation();
                            store.openParley(p.id);
                          }}
                        >
                          Review draft
                        </button>
                      </div>
                    {/if}
                  </div>
                {/each}
              {/if}
            </div>
          </section>
        {/each}
      </div>
    </div>
  {/if}
</div>

<style>
  .board-shell {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .board-head {
    flex: none;
    border-bottom: 1px solid var(--crease);
    background: var(--obsidian);
  }
  .board-head-in {
    max-width: 1440px;
    margin: 0 auto;
    padding: 12px 20px;
    display: flex;
    align-items: center;
    gap: 14px;
    flex-wrap: wrap;
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border-radius: 8px;
    background: var(--well);
    border: 1px solid var(--crease);
  }
  .seg button {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 12px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 500;
    color: var(--silver);
    transition: background 0.16s var(--ease), color 0.16s var(--ease);
  }
  .seg button:hover {
    color: var(--paper);
  }
  .seg button.on {
    background: var(--slate-2);
    color: var(--paper);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .seg .cnt {
    font: 600 11px/1 var(--mono);
    color: var(--ash);
  }
  .seg button.on .cnt {
    color: var(--seal-bright);
  }
  .filters {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .sse-pill {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 7px;
    font: 500 11.5px/1 var(--mono);
    color: var(--ash);
  }
  .kanban-scroll {
    flex: 1;
    min-height: 0;
    overflow-x: auto;
    overflow-y: hidden;
  }
  .kanban {
    display: flex;
    gap: 14px;
    height: 100%;
    max-width: 1440px;
    margin: 0 auto;
    padding: 18px 20px 24px;
    min-width: max-content;
  }
  .col {
    width: 318px;
    flex: 1 0 288px;
    max-width: 380px;
    display: flex;
    flex-direction: column;
    min-height: 0;
    border-radius: var(--r-l);
    background: var(--slate);
    border: 1px solid var(--crease);
    overflow: hidden;
    transition: border-color 0.22s var(--ease), box-shadow 0.22s var(--ease);
  }
  .col.hot {
    border-color: var(--seal-line);
    box-shadow: inset 0 2px 0 var(--seal);
  }
  .col-head {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 14px 10px;
    border-bottom: 1px solid var(--crease);
  }
  .col-title {
    font-size: 12.5px;
    font-weight: 600;
    letter-spacing: 0.01em;
    color: var(--paper);
  }
  .col-count {
    font: 600 11.5px/1 var(--mono);
    color: var(--ash);
    padding: 2px 6px;
    border-radius: 99px;
    background: var(--well);
    transition: background 0.2s var(--ease), color 0.2s var(--ease);
  }
  .col.hot .col-count {
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  .col-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 10px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .col-empty {
    padding: 28px 14px;
    text-align: center;
    color: var(--smoke);
    font-size: 12.5px;
    border: 1px dashed var(--crease);
    border-radius: var(--r-m);
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 9px;
    padding: 12px 13px;
    border-radius: var(--r-m);
    background: var(--slate-2);
    border: 1px solid var(--crease);
    text-align: left;
    cursor: pointer;
    transition: border-color 0.16s var(--ease), background 0.16s var(--ease), transform 0.16s var(--ease), box-shadow 0.18s var(--ease);
  }
  .card:hover {
    background: var(--slate-3);
    border-color: var(--crease-3);
    transform: translateY(-2px);
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.32);
  }
  .card.draft-hot {
    border-color: var(--seal-line);
    background: linear-gradient(180deg, rgba(245, 158, 11, 0.08), var(--slate-2) 60%);
  }
  .card-top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .card-peer {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--silver);
    min-width: 0;
  }
  .card-peer span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .card-age {
    font: 500 11px/1 var(--mono);
    color: var(--ash);
    flex: none;
  }
  .card-subj {
    font: 600 13.5px/1.35 var(--sans);
    color: var(--paper);
    letter-spacing: -0.01em;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .card-snip {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--ash);
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .card-foot {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid var(--crease);
  }
  .card-actions {
    display: flex;
    gap: 6px;
    margin-top: 2px;
  }

  /* Resolved tab view */
  .resolved-scroll {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .resolved-wrap {
    max-width: 1080px;
    margin: 0 auto;
    padding: 20px 20px 84px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .retention-bar {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 14px;
    border-radius: var(--r-m);
    background: var(--slate);
    border: 1px solid var(--crease);
    font-size: 12.5px;
    color: var(--silver);
  }
  .res-row {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 18px;
    border-bottom: 1px solid var(--crease);
    cursor: pointer;
    transition: background 0.14s var(--ease);
  }
  .res-row:last-child {
    border-bottom: 0;
  }
  .res-row:hover {
    background: var(--slate-2);
  }
  .res-main {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .res-top {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .res-peer {
    font-size: 12.5px;
    font-weight: 500;
    color: var(--silver);
  }
  .res-subj {
    font: 600 14px/1.3 var(--sans);
    color: var(--paper);
  }
  .res-sum {
    font-size: 12.5px;
    color: var(--ash);
  }
  .res-meta {
    display: flex;
    flex-direction: column;
    align-items: flex-end;
    gap: 6px;
    flex: none;
  }
  .expiry {
    font-size: 11.5px;
    color: var(--ash);
  }

  @media (max-width: 680px) {
    .board-head-in {
      padding: 10px 14px;
    }
    .sse-pill {
      display: none;
    }
    .kanban {
      padding: 12px 14px 74px;
    }
    .col {
      width: 84vw;
      flex: 0 0 84vw;
    }
    .res-row {
      flex-direction: column;
    }
    .res-meta {
      flex-direction: row;
      align-items: center;
    }
  }
</style>
