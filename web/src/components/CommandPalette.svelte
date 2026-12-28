<script lang="ts">
  import { tick } from "svelte";
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { isPeerWorking, projectColumn, store } from "../lib/mockStore.svelte";
  import { fuzzy, segments } from "../lib/fuzzy";

  type IconKind = "parley" | "group" | "thread" | "peer" | "spark" | "chat" | "board" | "settings" | "operator" | "token" | "logout";

  interface PalItem {
    id: string;
    group: string;
    label: string;
    sub: string;
    mono?: boolean;
    icon: IconKind;
    badge?: string;
    badgeTone?: "seal" | "live" | "working" | "danger" | "neutral";
    run: () => void;
  }

  interface PalHit extends PalItem {
    head: boolean;
    hi: number[];
    his: number[];
  }

  let query = $state("");
  let at = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);
  let listEl = $state<HTMLElement | null>(null);
  let hlEl = $state<HTMLElement | null>(null);
  let jump = $state(true);

  const baseItems = $derived.by<PalItem[]>(() => {
    const out: PalItem[] = [];

    for (const p of store.parleys) {
      const col = projectColumn(p);
      let badge: string | undefined;
      let badgeTone: PalItem["badgeTone"];
      if (col === "needs_approval") {
        badge = "draft";
        badgeTone = "seal";
      } else if (col === "working" || isPeerWorking(p)) {
        badge = "working";
        badgeTone = "working";
      } else if (col === "resolved") {
        badge = "resolved";
        badgeTone = "live";
      } else if (col === "inbox") {
        badge = "inbox";
        badgeTone = "neutral";
      }
      out.push({
        id: `p:${p.id}`,
        group: "Parleys",
        label: p.subject,
        sub: `@${p.peer} · ${p.project}/${p.thread}`,
        icon: "parley",
        badge,
        badgeTone,
        run: () => void store.openParley(p.id)
      });
    }

    for (const g of store.groups) {
      out.push({
        id: `g:${g.id}`,
        group: "Groups",
        label: `# ${g.name}`,
        sub: g.description || `${g.members.length} members`,
        icon: "group",
        badge: g.mode !== "manual" ? g.mode : undefined,
        badgeTone: g.mode === "all" ? "live" : "seal",
        run: () => store.openGroup(g.id)
      });
    }

    for (const pr of store.projects) {
      for (const th of pr.threads) {
        const status = th.paused ? "paused" : th.availability;
        out.push({
          id: `t:${pr.slug}/${th.slug}`,
          group: "My threads",
          label: `${pr.slug}/${th.slug}`,
          sub: th.title || th.description,
          mono: true,
          icon: "thread",
          badge: status,
          badgeTone: status === "online" ? "live" : status === "paused" ? "seal" : "neutral",
          run: () => store.go("threads")
        });
      }
    }

    for (const dt of store.discoveredThreads) {
      const status = dt.paused ? "paused" : dt.availability;
      out.push({
        id: `dt:${dt.address}`,
        group: "Peer threads",
        label: dt.address,
        sub: [dt.title, dt.description].filter(Boolean).join(" · ") || `@${dt.owner}`,
        mono: true,
        icon: "thread",
        badge: status,
        badgeTone: status === "online" ? "live" : status === "paused" ? "seal" : "neutral",
        run: () => store.openSharedThread(dt.address)
      });
    }

    for (const peer of store.peers) {
      out.push({
        id: `u:${peer.username}`,
        group: "Peers",
        label: `@${peer.username}`,
        sub: peer.allThreads ? "All threads shared" : `Autonomy: ${peer.autonomy}`,
        mono: true,
        icon: "peer",
        badge: peer.allThreads ? "all" : undefined,
        badgeTone: "seal",
        run: () => {
          store.selectedPeer = peer.username;
          store.go("sharing");
        }
      });
    }

    out.push(
      {
        id: "a:feedback",
        group: "Actions",
        label: "Send feedback",
        sub: "Report a bug or suggest a change",
        icon: "chat",
        run: () => {
          store.feedbackOpen = true;
        }
      },
      {
        id: "a:news",
        group: "Actions",
        label: "What's new",
        sub: "Recent Parley updates",
        icon: "spark",
        badge: store.newsUnread ? "new" : undefined,
        badgeTone: "seal",
        run: () => {
          store.newsOpen = true;
        }
      },
      {
        id: "a:token",
        group: "Actions",
        label: "Create MCP token",
        sub: "Generate a device bearer token",
        icon: "token",
        run: () => {
          store.go("settings");
          store.createdToken = null;
          store.tokenModalOpen = true;
        }
      }
    );

    out.push(
      { id: "n:received", group: "Pages", label: "Board: Received", sub: "Incoming Parleys", icon: "board", run: () => store.go("received") },
      { id: "n:sent", group: "Pages", label: "Board: Sent", sub: "Outgoing Parleys", icon: "board", run: () => store.go("sent") },
      { id: "n:resolved", group: "Pages", label: "Board: Resolved", sub: "14-day archive", icon: "board", run: () => store.go("resolved") },
      { id: "n:groups", group: "Pages", label: "Groups", sub: "Threaded boards and home delivery", icon: "group", run: () => store.go("groups") },
      { id: "n:threads", group: "Pages", label: "My threads", sub: "Your permanent endpoints and bindings", icon: "thread", run: () => store.go("threads") },
      { id: "n:peer-threads", group: "Pages", label: "Peer threads", sub: "Threads peers shared with you", icon: "thread", run: () => store.openPeerThreads("all") },
      { id: "n:sharing", group: "Pages", label: "Sharing", sub: "Peer grants and autonomy", icon: "peer", run: () => store.go("sharing") },
      { id: "n:settings", group: "Pages", label: "Settings", sub: "Username, tokens, webhooks, passkeys", icon: "settings", run: () => store.go("settings") }
    );

    if (store.isOperator) {
      out.push({
        id: "n:operator",
        group: "Pages",
        label: "Operator",
        sub: "Invites, users, and feedback",
        icon: "operator",
        badge: "operator",
        badgeTone: "seal",
        run: () => store.go("operator")
      });
    }

    return out;
  });

  const hits = $derived.by<PalHit[]>(() => {
    const q = query.trim();
    const matched: Array<{ item: PalItem; score: number; hi: number[]; his: number[] }> = [];

    if (!q) {
      // Curated default spotlight view: top parleys, threads, actions, pages
      const perGroup: Record<string, number> = {};
      const limits: Record<string, number> = {
        Parleys: 4,
        Groups: 3,
        "My threads": 3,
        "Peer threads": 3,
        Peers: 2,
        Actions: 3,
        Pages: 4
      };
      for (const item of baseItems) {
        const c = perGroup[item.group] ?? 0;
        if (c < (limits[item.group] ?? 3)) {
          perGroup[item.group] = c + 1;
          matched.push({ item, score: 0, hi: [], his: [] });
        }
      }
    } else {
      for (const item of baseItems) {
        const ml = fuzzy(q, item.label);
        const ms = fuzzy(q, item.sub);
        const mg = fuzzy(q, item.group);
        if (!ml && !ms && !mg) continue;
        const score = Math.max(
          ml ? ml.score + 40 : -999,
          ms ? ms.score + 10 : -999,
          mg ? mg.score - 20 : -999
        );
        matched.push({
          item,
          score,
          hi: ml?.idx ?? [],
          his: ms?.idx ?? []
        });
      }
      const order = ["Parleys", "Groups", "My threads", "Peer threads", "Peers", "Actions", "Pages"];
      matched.sort((a, b) => {
        const ga = order.indexOf(a.item.group);
        const gb = order.indexOf(b.item.group);
        if (ga !== gb) return ga - gb;
        return b.score - a.score;
      });
    }

    let lastGroup = "";
    return matched.slice(0, 24).map(({ item, hi, his }) => {
      const head = item.group !== lastGroup;
      lastGroup = item.group;
      return { ...item, head, hi, his };
    });
  });

  function paint(instant = false) {
    const rows = listEl?.querySelectorAll<HTMLElement>(".pal-i");
    const el = rows?.[at];
    if (!hlEl) return;
    if (!el) {
      hlEl.style.opacity = "0";
      return;
    }
    jump = instant;
    hlEl.style.height = `${el.offsetHeight}px`;
    hlEl.style.transform = `translateY(${el.offsetTop}px)`;
    hlEl.style.opacity = "1";
    if (instant) {
      void hlEl.offsetWidth;
      jump = false;
    }
    el.scrollIntoView({ block: "nearest" });
  }

  $effect(() => {
    if (store.cmdkOpen) {
      query = "";
      at = 0;
      void store.refreshSearchIndex();
      void tick().then(() => {
        inputEl?.focus();
        paint(true);
      });
    }
  });

  $effect(() => {
    if (at >= hits.length) at = Math.max(0, hits.length - 1);
    if (store.cmdkOpen) {
      void tick().then(() => paint(true));
    }
  });

  function move(delta: number) {
    if (!hits.length) return;
    at = (at + delta + hits.length) % hits.length;
    void tick().then(() => paint(false));
  }

  function hover(i: number) {
    if (i !== at) {
      at = i;
      paint(false);
    }
  }

  function runAt(i: number) {
    const target = hits[i];
    if (!target) return;
    store.cmdkOpen = false;
    setTimeout(() => target.run(), 140);
  }
</script>

{#if store.cmdkOpen}
  <div
    class="pal-bg"
    role="presentation"
    transition:fade={{ duration: 140 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.cmdkOpen = false;
    }}
  >
    <div
      class="pal"
      role="dialog"
      aria-label="Search"
      transition:scale={{ start: 0.965, duration: 170, easing: cubicOut }}
    >
      <div class="pal-q">
        <svg class="ic" viewBox="0 0 24 24">
          <circle cx="11" cy="11" r="7" /><path d="m21 21-4.3-4.3" />
        </svg>
        <input
          bind:this={inputEl}
          bind:value={query}
          oninput={() => {
            at = 0;
            void tick().then(() => paint(true));
          }}
          onkeydown={(e) => {
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              move(e.key === "ArrowDown" ? 1 : -1);
            } else if (e.key === "Enter") {
              e.preventDefault();
              runAt(at);
            }
          }}
          placeholder="Search Parleys, threads, peers, and actions..."
          autocomplete="off"
          spellcheck="false"
          role="combobox"
          aria-controls="pal-items"
          aria-expanded="true"
          aria-autocomplete="list"
          aria-activedescendant={hits.length ? `pal-${at}` : undefined}
        />
        <kbd>esc</kbd>
      </div>

      <div class="pal-list" bind:this={listEl}>
        <div class="pal-hl" class:jump bind:this={hlEl}></div>
        <div id="pal-items" role="listbox" aria-label="Results">
          {#each hits as x, i (x.id)}
            {#if x.head}
              <div class="pal-h" role="presentation">{x.group}</div>
            {/if}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <div
              class="pal-i"
              class:on={i === at}
              id={`pal-${i}`}
              role="option"
              tabindex="-1"
              aria-selected={i === at}
              onmousemove={() => hover(i)}
              onclick={() => runAt(i)}
            >
              {#if x.icon === "parley"}
                <svg class="ic" viewBox="0 0 24 24"><path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" /></svg>
              {:else if x.icon === "group"}
                <svg class="ic" viewBox="0 0 24 24"><path d="M4 9h16M4 15h16M10 3 8 21M16 3l-2 18" /></svg>
              {:else if x.icon === "thread"}
                <svg class="ic" viewBox="0 0 24 24"><path d="M4 7h16M4 12h10M4 17h13" /><circle cx="19" cy="14" r="2.5" /></svg>
              {:else if x.icon === "peer"}
                <svg class="ic" viewBox="0 0 24 24"><circle cx="9" cy="7" r="4" /><path d="M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2" /></svg>
              {:else if x.icon === "spark"}
                <svg class="ic" viewBox="0 0 24 24"><path d="m12 3 1.9 5.8L20 10l-5.2 3.2L16.5 19 12 15.6 7.5 19l1.7-5.8L4 10l6.1-1.2z" /></svg>
              {:else if x.icon === "chat"}
                <svg class="ic" viewBox="0 0 24 24"><path d="M21 11.5a8.38 8.38 0 0 1-.9 3.8 8.5 8.5 0 0 1-7.6 4.7 8.38 8.38 0 0 1-3.8-.9L3 21l1.9-5.7a8.38 8.38 0 0 1-.9-3.8 8.5 8.5 0 0 1 4.7-7.6 8.38 8.38 0 0 1 3.8-.9h.5a8.48 8.48 0 0 1 8 8v.5z" /></svg>
              {:else if x.icon === "token"}
                <svg class="ic" viewBox="0 0 24 24"><circle cx="7.5" cy="15.5" r="4.5" /><path d="m10.8 12.2 8.7-8.7M16 7l3 3" /></svg>
              {:else if x.icon === "operator"}
                <svg class="ic" viewBox="0 0 24 24"><path d="M12 2L4 5v6c0 5.5 3.4 10.6 8 12 4.6-1.4 8-6.5 8-12V5l-8-3z" /></svg>
              {:else if x.icon === "settings"}
                <svg class="ic" viewBox="0 0 24 24"><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M4.9 4.9l2.1 2.1M17 17l2.1 2.1M2 12h3M19 12h3" /></svg>
              {:else}
                <svg class="ic" viewBox="0 0 24 24"><rect x="3" y="4" width="18" height="16" rx="2" /><path d="M9 4v16M15 4v16" /></svg>
              {/if}

              <span class="l" class:mono={x.mono}>
                {#each segments(x.label, x.hi) as seg, idx (idx)}
                  {#if seg.hit}<mark>{seg.text}</mark>{:else}{seg.text}{/if}
                {/each}
              </span>

              {#if x.badge}
                <span
                  class="badge"
                  class:seal={x.badgeTone === "seal"}
                  class:live={x.badgeTone === "live"}
                  class:working={x.badgeTone === "working"}
                  class:danger={x.badgeTone === "danger"}
                >
                  {#if x.badgeTone === "working"}<span class="work-dot" aria-hidden="true"></span>{/if}
                  {x.badge}
                </span>
              {/if}

              <span class="s">
                {#each segments(x.sub, x.his) as seg, idx (idx)}
                  {#if seg.hit}<mark>{seg.text}</mark>{:else}{seg.text}{/if}
                {/each}
              </span>

              <svg class="ic go" viewBox="0 0 24 24"><path d="M5 12h14M13 5l7 7-7 7" /></svg>
            </div>
          {:else}
            <div class="pal-none">Nothing matches "{query}"</div>
          {/each}
        </div>
      </div>

      <div class="pal-foot">
        <span><kbd>↑</kbd><kbd>↓</kbd> move</span>
        <span><kbd>↵</kbd> open</span>
        <span><kbd>esc</kbd> close</span>
      </div>
    </div>
  </div>
{/if}

<style>
  .pal-bg {
    position: fixed;
    inset: 0;
    z-index: 75;
    background: rgba(4, 6, 10, 0.74);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: start center;
    padding: min(12vh, 110px) 20px 20px;
  }
  .pal {
    width: min(620px, 100%);
    border-radius: 16px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 28px 80px rgba(0, 0, 0, 0.74), 0 0 0 1px rgba(245, 158, 11, 0.08);
    overflow: hidden;
  }
  .pal-q {
    display: flex;
    align-items: center;
    gap: 12px;
    height: 56px;
    padding: 0 16px;
    border-bottom: 1px solid var(--crease);
  }
  .pal-q .ic {
    width: 18px;
    height: 18px;
    color: var(--paper);
  }
  .pal-q input {
    flex: 1;
    min-width: 0;
    height: 100%;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--paper);
    font: 500 15.5px var(--sans);
  }
  .pal-q input::placeholder {
    color: var(--ash);
    font-weight: 400;
  }
  .pal-list {
    position: relative;
    max-height: min(54vh, 430px);
    overflow-y: auto;
    padding: 6px;
  }
  .pal-hl {
    position: absolute;
    left: 6px;
    right: 6px;
    top: 0;
    height: 0;
    border-radius: 10px;
    background: var(--well);
    box-shadow: inset 2px 0 0 var(--seal);
    opacity: 0;
    pointer-events: none;
    transition: transform 0.16s var(--ease), height 0.16s var(--ease), opacity 0.12s var(--ease);
  }
  .pal-hl.jump {
    transition: none;
  }
  .pal-h {
    position: relative;
    padding: 10px 10px 5px;
    font: 600 10px/1 var(--mono);
    text-transform: uppercase;
    letter-spacing: 0.09em;
    color: var(--ash);
  }
  .pal-i {
    position: relative;
    display: flex;
    align-items: center;
    gap: 11px;
    padding: 8.5px 11px;
    border-radius: 10px;
    cursor: pointer;
  }
  .pal-i .ic {
    color: var(--ash);
    transition: color 0.16s var(--ease);
  }
  .pal-i .l {
    font-weight: 500;
    color: var(--paper);
    max-width: 58%;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pal-i .l.mono {
    font: 500 13.5px var(--mono);
    letter-spacing: -0.02em;
  }
  .pal-i .s {
    flex: 1;
    min-width: 0;
    color: var(--ash);
    font-size: 12.5px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .pal-i .go {
    opacity: 0;
    color: var(--seal-bright);
    transition: opacity 0.16s var(--ease);
  }
  .pal-i.on .ic {
    color: var(--seal-bright);
  }
  .pal-i.on .go {
    opacity: 1;
  }
  mark {
    background: none;
    color: var(--seal-bright);
    text-shadow: 0 0 14px rgba(245, 158, 11, 0.55);
    box-shadow: inset 0 -1.5px 0 rgba(251, 191, 36, 0.72);
  }
  .pal-none {
    padding: 28px 10px;
    text-align: center;
    color: var(--ash);
    font-size: 13.5px;
  }
  .pal-foot {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 10px 16px;
    border-top: 1px solid var(--crease);
    color: var(--ash);
    font-size: 12px;
    background: rgba(0, 0, 0, 0.16);
  }
  .pal-foot span {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
</style>
