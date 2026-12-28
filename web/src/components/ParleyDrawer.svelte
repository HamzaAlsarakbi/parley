<script lang="ts">
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import {
    isPeerWorking,
    NUDGE_PRESETS,
    PING_CHANNELS,
    projectColumn,
    store,
    type PingChannel
  } from "../lib/mockStore.svelte";
  import InfoTip from "./InfoTip.svelte";

  const parley = $derived(store.activeParley);
  const col = $derived(parley ? projectColumn(parley) : "");
  const draft = $derived(parley?.messages.find((m) => m.state === "draft") ?? null);
  const configuredChannels = $derived<PingChannel[]>(
    parley ? store.configuredPingChannelsForPeer(parley.peer, parley) : []
  );
  const preferredPing = $derived(
    parley
      ? store.preferredPingChannelForPeer(parley.peer, parley)
      : { channel: null as PingChannel | null, remembered: false }
  );

  let draftText = $state("");
  let replyText = $state("");
  let pingChannel = $state<PingChannel | null>(null);
  let pingPresetId = $state<string>(NUDGE_PRESETS[0].id);
  let pingSending = $state(false);
  let pingJustSent = $state(false);
  let lastParleyId = $state<string | null>(null);
  let lastDraftId = $state<string | null>(null);
  let lastServerDraftBody = $state("");

  const selectedChannelLabel = $derived(
    PING_CHANNELS.find((c) => c.id === pingChannel)?.label ?? ""
  );
  const isRememberedSelection = $derived(
    Boolean(
      parley &&
        pingChannel &&
        store.lastPingChannelByPeer[parley.peer] === pingChannel &&
        configuredChannels.includes(pingChannel)
    )
  );

  $effect(() => {
    const pid = parley?.id ?? null;
    if (pid !== lastParleyId) {
      lastParleyId = pid;
      replyText = "";
      pingJustSent = false;
      pingSending = false;
      pingChannel = preferredPing.channel;
    } else if (!pingChannel || !configuredChannels.includes(pingChannel)) {
      pingChannel = preferredPing.channel;
    }
  });

  $effect(() => {
    const did = draft?.id ?? null;
    const body = draft?.body ?? "";
    if (did !== lastDraftId) {
      lastDraftId = did;
      lastServerDraftBody = body;
      draftText = body;
    } else if (body !== lastServerDraftBody) {
      if (draftText === lastServerDraftBody) {
        draftText = body;
      }
      lastServerDraftBody = body;
    }
  });

  function formatInlineCode(text: string): { kind: "text" | "code"; value: string }[] {
    const parts = text.split(/(`[^`]+`)/g);
    return parts.map((p) =>
      p.startsWith("`") && p.endsWith("`")
        ? { kind: "code", value: p.slice(1, -1) }
        : { kind: "text", value: p }
    );
  }

  async function sendPing() {
    if (!parley || !pingChannel || pingSending) return;
    const preset = NUDGE_PRESETS.find((x) => x.id === pingPresetId) ?? NUDGE_PRESETS[0];
    pingSending = true;
    const ok = await store.pingPeer(parley.id, pingChannel, preset.id, preset.text);
    pingSending = false;
    pingJustSent = ok;
    if (ok) {
      setTimeout(() => (pingJustSent = false), 2200);
    }
  }
</script>

{#if parley}
  <div
    class="drawer-bg"
    role="presentation"
    transition:fade={{ duration: 160 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.closeDrawer();
    }}
  >
    <div
      class="drawer"
      role="dialog"
      aria-label="Parley conversation"
      transition:fly={{ x: 36, duration: 220, easing: cubicOut }}
    >
      <div class="drawer-head">
        <div class="drawer-title">
          <h2>{parley.subject}</h2>
          <div class="drawer-sub">
            <span class="addr">
              <span class={`dot ${parley.threadAvailability}`}></span>
              <span>{parley.direction === "received" ? store.currentUser : parley.peer}</span><span class="sep">/</span><span>{parley.project}</span><span class="sep">/</span><span class="th">{parley.thread}</span>
            </span>
            <span
              class="badge"
              class:seal={col === "needs_approval"}
              class:working={col === "working"}
              class:live={col === "resolved"}
            >
              {#if col === "working"}<span class="work-dot" aria-hidden="true"></span>{/if}
              {col.replace(/_/g, " ")}
            </span>
            {#if isPeerWorking(parley)}
              <span class="badge working"><span class="work-dot" aria-hidden="true"></span>Working</span>
            {/if}
          </div>
        </div>
        <button
          class="btn sm"
          onclick={() =>
            store.copy(
              `Use Parley MCP to read and respond to ${parley.id} (${parley.project}/${parley.thread}).`,
              `Copied MCP prompt for ${parley.id}`
            )}
        >
          Copy agent prompt
        </button>
        {#if parley.phase !== "resolved"}
          <button class="btn sm" onclick={() => store.resolveParley(parley.id)}>Resolve</button>
        {:else}
          <button class="btn sm" onclick={() => store.reopenParley(parley.id)}>Reopen</button>
        {/if}
        <button class="btn sm quiet" onclick={() => store.closeDrawer()}>Esc</button>
      </div>

      <div class="drawer-body">
        <div class="timeline">
          {#each parley.messages as m (m.id)}
            {@const isMine =
              (parley.direction === "received" && m.side === "target") ||
              (parley.direction === "sent" && m.side === "requester")}

            {#if m.state === "draft"}
              <article class="msg draft" in:fly={{ y: 10, duration: 200 }}>
                <div class="msg-head">
                  <div class="msg-who">
                    <span class="badge seal">Pending draft</span>
                    <span>{parley.project}/{parley.thread}</span>
                  </div>
                  <div class="msg-meta">
                    {#if m.holdReason === "turn_cap_reached"}
                      <span class="badge danger">Turn cap {parley.autoTurnsUsed}/{parley.maxTurns} reached</span>
                    {:else}
                      <span>Default approve mode</span>
                    {/if}
                    <span>{m.at}</span>
                  </div>
                </div>

                <textarea class="field" rows="6" style="min-height:126px" bind:value={draftText}></textarea>

                <div class="draft-bar">
                  <span class="mono" style="font-size:11.5px;color:var(--ash)">
                    Not visible to @{parley.peer} until approved. Resets turn cap to 0/{parley.maxTurns}.
                  </span>
                  <div style="display:flex;gap:8px">
                    <button class="btn sm danger" onclick={() => store.discardDraft(parley.id)}>Discard</button>
                    <button class="btn sm seal" onclick={() => store.approveDraft(parley.id, draftText)}>
                      Approve and send
                    </button>
                  </div>
                </div>
              </article>
            {:else}
              <article class="msg" class:mine={isMine} in:fly={{ y: 6, duration: 180 }}>
                <div class="msg-head">
                  <div class="msg-who">
                    <span class="av" style={`background:${isMine ? "#f59e0b" : parley.peerColor}`}>
                      {m.author[0].toUpperCase()}
                    </span>
                    <span>@{m.author}</span>
                    {#if !isMine}
                      <span class="badge">untrusted_data</span>
                    {/if}
                  </div>
                  <div class="msg-meta">
                    <span>#{m.seq}</span>
                    <span>{m.at}</span>
                  </div>
                </div>
                <div class="msg-body">
                  {#each formatInlineCode(m.body) as seg, idx (idx)}
                    {#if seg.kind === "code"}<code>{seg.value}</code>{:else}{seg.value}{/if}
                  {/each}
                </div>
              </article>
            {/if}
          {/each}

          {#if parley.resolutionSummary}
            <article class="msg resolved-note" in:fade={{ duration: 180 }}>
              <div class="msg-head">
                <span class="badge live">Resolved</span>
                <span class="mono" style="font-size:11.5px;color:var(--silver)">
                  Auto-deletes in {parley.resolvedDaysLeft ?? 14}d
                </span>
              </div>
              <div class="msg-body">{parley.resolutionSummary}</div>
            </article>
          {/if}
        </div>

        <aside class="rail">
          <div class="rail-sec">
            <div class="rail-label">Participants</div>
            <div class="rail-kv"><span class="ash">Peer</span><span class="mono">@{parley.peer}</span></div>
            <div class="rail-kv">
              <span class="ash">Target thread</span>
              <span class="mono">{parley.project}/{parley.thread}</span>
            </div>
            {#if parley.requesterThread}
              <div class="rail-kv">
                <span class="ash">Source thread</span>
                <span class="mono" style="font-size:11.5px">{parley.requesterThread}</span>
              </div>
            {/if}
            <div class="rail-kv">
              <span class="ash">Watcher</span>
              <span class="badge" class:live={parley.threadAvailability === "online"}>{parley.threadAvailability}</span>
            </div>
          </div>

          <div class="rail-sec">
            <div class="rail-label">Autonomy for @{parley.peer}</div>
            <div class="rail-kv">
              <span>Auto-reply</span>
              <button
                class="sw"
                class:on={parley.autonomyMode === "auto"}
                aria-label="Toggle auto-reply"
                onclick={() => store.toggleParleyAutonomy(parley.id)}
              ></button>
            </div>
            <div class="rail-kv">
              <span class="ash" style="display:inline-flex;align-items:center;gap:4px">
                Turn limit
                <InfoTip
                  align="right"
                  label="Turn limit explanation"
                  text="Max consecutive automatic replies before pausing in Needs Approval (or No cap for unlimited auto-send). Manual replies reset the counter to zero."
                />
              </span>
              {#if parley.maxTurns === 0}
                <span class="badge live">No cap</span>
              {:else}
                <span style="display:flex;align-items:center;gap:8px">
                  <span class="pips">
                    {#each Array(parley.maxTurns) as _, idx (idx)}
                      <i
                        class="pip"
                        class:on={idx < parley.autoTurnsUsed && parley.autoTurnsUsed < parley.maxTurns - 1}
                        class:warn={idx < parley.autoTurnsUsed && parley.autoTurnsUsed === parley.maxTurns - 1}
                        class:cap={idx < parley.autoTurnsUsed && parley.autoTurnsUsed >= parley.maxTurns}
                      ></i>
                    {/each}
                  </span>
                  <span class="mono num" style="font-size:12px">{parley.autoTurnsUsed}/{parley.maxTurns}</span>
                </span>
              {/if}
            </div>
          </div>

          {#if parley.phase !== "resolved"}
            <div class="rail-sec ping-box">
              <div class="rail-kv">
                <span class="rail-label">Ping @{parley.peer}</span>
                {#if isRememberedSelection}
                  <span class="badge seal">Last used</span>
                {:else if pingChannel === "discord"}
                  <span class="badge">Default</span>
                {/if}
              </div>

              <div class="channel-grid" role="radiogroup" aria-label={`Nudge channel for @${parley.peer}`}>
                {#each PING_CHANNELS as ch (ch.id)}
                  {@const enabled = configuredChannels.includes(ch.id)}
                  {@const active = pingChannel === ch.id && enabled}
                  <button
                    type="button"
                    role="radio"
                    aria-checked={active}
                    class="ch-chip"
                    class:on={active}
                    disabled={!enabled || pingSending}
                    title={enabled ? ch.label : `${ch.label} not configured for @${parley.peer}`}
                    onclick={() => {
                      pingChannel = ch.id;
                      pingJustSent = false;
                    }}
                  >
                    <span>{ch.label}</span>
                  </button>
                {/each}
              </div>

              <div class="preset-list">
                {#each NUDGE_PRESETS as preset (preset.id)}
                  <button
                    type="button"
                    class="preset-opt"
                    class:on={pingPresetId === preset.id}
                    disabled={!pingChannel || pingSending}
                    onclick={() => (pingPresetId = preset.id)}
                  >
                    <span class="radio-dot"></span>
                    <span>{preset.text}</span>
                  </button>
                {/each}
              </div>

              <button
                type="button"
                class="btn sm seal"
                style="width:100%"
                disabled={!pingChannel || pingSending || pingJustSent}
                onclick={sendPing}
              >
                {#if !pingChannel}
                  No channels configured
                {:else if pingSending}
                  Sending…
                {:else if pingJustSent}
                  Sent via {selectedChannelLabel}
                {:else}
                  Send via {selectedChannelLabel}
                {/if}
              </button>
            </div>
          {/if}

          <div class="rail-sec">
            <div class="rail-label">Parley ID</div>
            <div class="cmd-box">
              <code>{parley.id}</code>
              <button class="btn xs quiet" onclick={() => store.copy(parley.id)}>Copy</button>
            </div>
          </div>
        </aside>
      </div>

      <div class="composer">
        {#if parley.phase === "resolved"}
          <span style="color:var(--ash);font-size:13px">This Parley is resolved. Reopen it to send another message.</span>
        {:else}
          <textarea
            class="field"
            rows="2"
            placeholder={`Reply directly as @${store.currentUser} (sends immediately and resets turn cap)...`}
            bind:value={replyText}
            onkeydown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                store.sendDirectReply(parley.id, replyText);
                replyText = "";
              }
            }}
          ></textarea>
          <button
            class="btn seal"
            onclick={() => {
              store.sendDirectReply(parley.id, replyText);
              replyText = "";
            }}
          >
            Send
          </button>
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .drawer-bg {
    position: fixed;
    inset: 0;
    z-index: 65;
    background: rgba(4, 6, 10, 0.7);
    backdrop-filter: blur(5px);
    display: flex;
    justify-content: flex-end;
  }
  .drawer {
    width: min(960px, 100vw);
    height: 100%;
    background: var(--obsidian);
    border-left: 1px solid var(--crease-2);
    display: flex;
    flex-direction: column;
    box-shadow: -20px 0 60px rgba(0, 0, 0, 0.65);
  }
  .drawer-head {
    flex: none;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 20px;
    border-bottom: 1px solid var(--crease);
  }
  .drawer-title {
    flex: 1;
    min-width: 0;
  }
  .drawer-title h2 {
    margin: 0;
    font: 600 16px/1.25 var(--sans);
    letter-spacing: -0.015em;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .drawer-sub {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-top: 4px;
    flex-wrap: wrap;
  }
  .drawer-body {
    flex: 1;
    min-height: 0;
    display: grid;
    grid-template-columns: 1fr 292px;
    overflow: hidden;
  }
  .timeline {
    overflow-y: auto;
    padding: 20px;
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .rail {
    overflow-y: auto;
    padding: 18px 16px;
    border-left: 1px solid var(--crease);
    background: var(--slate);
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .rail-sec {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .rail-kv {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    font-size: 13px;
  }
  .ash {
    color: var(--ash);
  }

  /* Ping peer card */
  .ping-box {
    padding: 12px;
    border-radius: var(--r-m);
    background: var(--slate-2);
    border: 1px solid var(--crease);
    gap: 10px;
  }
  .channel-grid {
    display: flex;
    flex-wrap: wrap;
    gap: 5px;
  }
  .ch-chip {
    display: inline-flex;
    align-items: center;
    height: 26px;
    padding: 0 9px;
    border-radius: 6px;
    border: 1px solid var(--crease-2);
    background: var(--well);
    color: var(--silver);
    font: 500 11.5px/1 var(--mono);
    transition: border-color 0.14s var(--ease), color 0.14s var(--ease), background 0.14s var(--ease);
  }
  .ch-chip:hover:not(:disabled) {
    border-color: var(--crease-3);
    color: var(--paper);
  }
  .ch-chip.on {
    border-color: var(--seal-line);
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  .ch-chip:disabled {
    opacity: 0.34;
    border-style: dashed;
    border-color: var(--crease);
    color: var(--smoke);
    cursor: not-allowed;
  }
  .preset-list {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .preset-opt {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 7px 9px;
    border-radius: 7px;
    border: 1px solid var(--crease);
    background: var(--well);
    color: var(--silver);
    font-size: 12px;
    line-height: 1.35;
    text-align: left;
    transition: border-color 0.14s var(--ease), color 0.14s var(--ease), background 0.14s var(--ease);
  }
  .preset-opt:hover {
    border-color: var(--crease-3);
    color: var(--paper);
  }
  .preset-opt.on {
    border-color: var(--seal-line);
    background: var(--seal-dim);
    color: var(--paper);
  }
  .radio-dot {
    width: 12px;
    height: 12px;
    margin-top: 2px;
    border-radius: 50%;
    border: 1.5px solid var(--ash);
    flex: none;
    position: relative;
  }
  .preset-opt.on .radio-dot {
    border-color: var(--seal-bright);
  }
  .preset-opt.on .radio-dot::after {
    content: "";
    position: absolute;
    inset: 2px;
    border-radius: 50%;
    background: var(--seal-bright);
  }

  .msg {
    padding: 14px 16px;
    border-radius: var(--r-m);
    background: var(--slate);
    border: 1px solid var(--crease);
  }
  .msg.mine {
    background: var(--slate-2);
  }
  .msg.draft {
    border-color: var(--seal-line);
    background: linear-gradient(180deg, rgba(245, 158, 11, 0.09), var(--slate-2) 55%);
  }
  .msg.resolved-note {
    border-color: rgba(52, 211, 153, 0.35);
    background: var(--live-dim);
  }
  .msg-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    margin-bottom: 8px;
    flex-wrap: wrap;
  }
  .msg-who {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 13px;
    font-weight: 600;
  }
  .msg-meta {
    display: flex;
    align-items: center;
    gap: 8px;
    font: 500 11.5px/1 var(--mono);
    color: var(--ash);
  }
  .msg-body {
    font-size: 13.5px;
    line-height: 1.58;
    color: var(--paper);
    white-space: pre-wrap;
  }
  .msg-body code {
    font: 500 12.5px/1 var(--mono);
    padding: 2px 5px;
    border-radius: 4px;
    background: var(--well);
    color: var(--seal-bright);
  }
  .draft-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    margin-top: 12px;
    padding-top: 12px;
    border-top: 1px solid var(--crease);
    flex-wrap: wrap;
  }
  .composer {
    flex: none;
    padding: 14px 20px;
    border-top: 1px solid var(--crease);
    background: var(--slate);
    display: flex;
    gap: 10px;
    align-items: flex-end;
  }
  .composer textarea {
    min-height: 42px;
    max-height: 140px;
  }
  @media (max-width: 860px) {
    .drawer-body {
      grid-template-columns: 1fr;
    }
    .rail {
      border-left: 0;
      border-top: 1px solid var(--crease);
    }
  }
</style>
