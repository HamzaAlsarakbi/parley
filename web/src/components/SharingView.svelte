<script lang="ts">
  import { fly } from "svelte/transition";
  import { store, type PeerAutonomy } from "../lib/mockStore.svelte";
  import InfoTip from "./InfoTip.svelte";

  const peer = $derived(store.peers.find((p) => p.username === store.selectedPeer) ?? store.peers[0] ?? null);
  const grant = $derived(peer ? (store.grants[peer.username] ?? { projects: [], threads: [] }) : { projects: [], threads: [] });
  const peerInboundCount = $derived(
    peer ? store.discoveredThreads.filter((dt) => dt.owner === peer.username).length : 0
  );

  const autoModes: { value: PeerAutonomy; label: string; tip: string; align: "left" | "center" | "right" }[] = [
    {
      value: "inherit",
      label: "Use thread default",
      tip: "Follows the reply mode and turn limit configured on each thread.",
      align: "left"
    },
    {
      value: "approve",
      label: "Require approval",
      tip: "Hold every agent reply to this peer as a draft in Needs Approval until you manually review and send it.",
      align: "center"
    },
    {
      value: "auto",
      label: "Auto-send",
      tip: "Send agent replies to this peer automatically without waiting for manual approval.",
      align: "center"
    }
  ];
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Outbound access and autonomy</div>
        <h1>Sharing</h1>
      </div>
    </div>

    {#if !peer}
      <div class="panel">
        <div class="panel-body" style="color:var(--ash)">
          {#if store.isOperator}
            No peers have joined this Parley instance yet. Create an invite from Operator to add friends.
          {:else}
            No peers have joined this Parley instance yet.
          {/if}
        </div>
      </div>
    {:else}
    <div class="split">
      <div class="panel">
        <div class="panel-head"><h2>Peers</h2></div>
        <div class="peer-list">
          {#each store.peers as p (p.username)}
            {@const count = (store.grants[p.username]?.projects.length ?? 0) + (store.grants[p.username]?.threads.length ?? 0)}
            <button class="peer-item" class:on={p.username === peer.username} onclick={() => (store.selectedPeer = p.username)}>
              <span class="left">
                <span class="av" style={`background:${p.color}`}>{p.initial}</span>
                <span class="peer-handle">@{p.username}</span>
              </span>
              {#if p.allThreads}
                <span class="badge seal">All</span>
              {:else}
                <span class="mono num" style="font-size:11px;color:var(--ash)">{count}</span>
              {/if}
            </button>
          {/each}
        </div>
      </div>

      <div class="stack">
        <div class="panel">
          <div class="panel-head peer-panel-head">
            <div style="display:flex;align-items:center;gap:10px;min-width:0">
              <span class="av" style={`background:${peer.color}`}>{peer.initial}</span>
              <h2 class="peer-title">@{peer.username}</h2>
            </div>
            <div style="display:flex;align-items:center;gap:10px;flex:none">
              <span style="font-size:13px;color:var(--silver)">Share all my threads</span>
              <button
                class="sw"
                class:on={peer.allThreads}
                aria-label="Share all my threads"
                onclick={() => store.setShareAll(peer.username, !peer.allThreads)}
              ></button>
            </div>
          </div>

          {#if store.projects.length === 0}
            <div class="panel-body" style="color:var(--ash)">No threads registered yet.</div>
          {:else}
            <div>
              {#each store.projects as proj (proj.slug)}
                {@const projShared = grant.projects.includes(proj.slug)}
                <div class="grant-row" class:inherited={peer.allThreads}>
                  <div>
                    <div class="mono" style="font-weight:600">{proj.slug}</div>
                    <div style="font-size:12.5px;color:var(--ash)">Whole project (includes future threads)</div>
                  </div>
                  <button
                    class="sw"
                    class:on={peer.allThreads || projShared}
                    disabled={peer.allThreads}
                    aria-label={`Share project ${proj.slug}`}
                    onclick={() => store.toggleProjectGrant(peer.username, proj.slug)}
                  ></button>
                </div>

                {#each proj.threads as th (th.slug)}
                  {@const key = `${proj.slug}/${th.slug}`}
                  {@const inherited = peer.allThreads || projShared}
                  {@const thShared = grant.threads.includes(key)}
                  <div class="grant-row sub" class:inherited>
                    <div style="display:flex;align-items:center;gap:8px;flex-wrap:wrap;min-width:0">
                      <span class={`dot ${th.paused ? "paused" : th.availability}`}></span>
                      <span class="mono">{th.slug}</span>
                      <span style="font-size:12.5px;color:var(--ash)">{th.title}</span>
                    </div>
                    <button
                      class="sw"
                      class:on={inherited || thShared}
                      disabled={inherited}
                      aria-label={`Share thread ${key}`}
                      onclick={() => store.toggleThreadGrant(peer.username, key)}
                    ></button>
                  </div>
                {/each}
              {/each}
            </div>
          {/if}
        </div>

        <div class="panel auto-panel">
          <div class="panel-head"><h2>Reply handling for @{peer.username}</h2></div>
          <div class="panel-body auto-row">
            <div class="seg">
              {#each autoModes as m (m.value)}
                <div class="seg-opt" class:on={peer.autonomy === m.value}>
                  <button
                    type="button"
                    class="seg-label"
                    onclick={() => store.setPeerAutonomy(peer.username, m.value, peer.maxTurns)}
                  >
                    {m.label}
                  </button>
                  <InfoTip text={m.tip} label={`Explain ${m.label}`} align={m.align} />
                </div>
              {/each}
            </div>

            {#if peer.autonomy === "auto"}
              <div class="cap-ctl">
                <span class="cap-label">
                  <span>Turn limit</span>
                  <InfoTip
                    align="right"
                    label="Explain turn limit"
                    text="Choose No cap for unlimited auto-send, or set a cap (1 to 20) to pause in Needs Approval after that many consecutive automatic replies."
                  />
                </span>

                <div class="seg cap-seg">
                  <button
                    type="button"
                    class="cap-btn"
                    class:on={peer.maxTurns === 0}
                    onclick={() => store.setPeerAutonomy(peer.username, "auto", 0)}
                  >
                    No cap
                  </button>
                  <button
                    type="button"
                    class="cap-btn"
                    class:on={peer.maxTurns > 0}
                    onclick={() => store.setPeerAutonomy(peer.username, "auto", peer.maxTurns > 0 ? peer.maxTurns : 6)}
                  >
                    Cap turns
                  </button>
                </div>

                {#if peer.maxTurns > 0}
                  <input
                    class="field mono num"
                    type="number"
                    min="1"
                    max="20"
                    value={peer.maxTurns}
                    onchange={(e) =>
                      store.setPeerAutonomy(
                        peer.username,
                        "auto",
                        Math.max(1, Number((e.currentTarget as HTMLInputElement).value) || 6)
                      )}
                    style="width:64px;height:30px"
                  />
                {/if}
              </div>
            {/if}
          </div>
        </div>

        {#if peerInboundCount > 0}
          <div class="panel inbound-link-panel">
            <span class="inbound-link-text">
              @{peer.username} shares <span class="mono num">{peerInboundCount}</span>
              {peerInboundCount === 1 ? "thread" : "threads"} with you
            </span>
            <button
              type="button"
              class="btn sm"
              onclick={() => store.openPeerThreads(peer.username)}
            >
              View in Peer threads
              <svg class="ic" style="width:14px;height:14px" viewBox="0 0 24 24">
                <path d="M5 12h14M13 5l7 7-7 7" />
              </svg>
            </button>
          </div>
        {/if}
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
  .peer-handle {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .peer-panel-head {
    flex-wrap: wrap;
  }
  .peer-title {
    overflow-wrap: anywhere;
  }
  .grant-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 14px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--crease);
    transition: opacity 0.18s var(--ease);
  }
  .grant-row:last-child {
    border-bottom: 0;
  }
  .grant-row.sub {
    padding-left: 38px;
    background: rgba(0, 0, 0, 0.14);
  }
  .grant-row.inherited {
    opacity: 0.56;
  }
  .auto-panel {
    overflow: visible;
  }
  .auto-row {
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
    gap: 2px;
    flex-wrap: wrap;
  }
  .seg-opt {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    height: 28px;
    padding: 0 6px 0 11px;
    border-radius: 6px;
    color: var(--silver);
    transition: background 0.16s var(--ease), color 0.16s var(--ease);
  }
  .seg-opt.on {
    background: var(--slate-2);
    color: var(--paper);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .seg-label {
    font-size: 13px;
    font-weight: 500;
    white-space: nowrap;
  }
  .cap-ctl {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    flex-wrap: wrap;
  }
  .cap-seg {
    padding: 2px;
  }
  .cap-btn {
    height: 26px;
    padding: 0 10px;
    border-radius: 5px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--silver);
    white-space: nowrap;
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
  }
  .cap-btn:hover {
    color: var(--paper);
  }
  .cap-btn.on {
    background: var(--slate-2);
    color: var(--seal-bright);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .cap-label {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 12.5px;
    color: var(--ash);
  }
  .inbound-link-panel {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 13px 18px;
    flex-wrap: wrap;
  }
  .inbound-link-text {
    font-size: 13px;
    color: var(--silver);
  }
  @media (max-width: 860px) {
    .split {
      grid-template-columns: 1fr;
    }
  }
  @media (max-width: 680px) {
    .grant-row.sub {
      padding-left: 24px;
    }
  }
</style>
