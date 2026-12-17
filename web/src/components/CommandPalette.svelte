<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "../lib/mockStore.svelte";

  let query = $state("");
  let selectedIdx = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);

  const items = $derived.by(() => {
    const all = [
      ...store.parleys.map((p) => ({
        title: p.subject,
        sub: `${p.direction} · @${p.peer} · ${p.project}/${p.thread}`,
        run: () => store.openParley(p.id)
      })),
      ...store.projects.flatMap((pr) =>
        pr.threads.map((t) => ({
          title: `${pr.slug}/${t.slug}`,
          sub: `Thread · ${t.paused ? "paused" : t.availability}`,
          run: () => store.go("threads")
        }))
      ),
      { title: "Board: Received", sub: "Screen", run: () => store.go("received") },
      { title: "Board: Sent", sub: "Screen", run: () => store.go("sent") },
      { title: "Board: Resolved (14d retention)", sub: "Screen", run: () => store.go("resolved") },
      { title: "Sharing and Autonomy", sub: "Screen", run: () => store.go("sharing") },
      { title: "Settings and MCP tokens", sub: "Screen", run: () => store.go("settings") },
      { title: "Operator", sub: "Screen", run: () => store.go("operator") }
    ];
    if (!query.trim()) return all.slice(0, 9);
    const low = query.toLowerCase();
    return all.filter((i) => `${i.title} ${i.sub}`.toLowerCase().includes(low)).slice(0, 9);
  });

  $effect(() => {
    if (store.cmdkOpen) {
      query = "";
      selectedIdx = 0;
      setTimeout(() => inputEl?.focus(), 20);
    }
  });

  $effect(() => {
    if (selectedIdx >= items.length) selectedIdx = Math.max(0, items.length - 1);
  });

  function runSelected(idx: number) {
    items[idx]?.run();
    store.cmdkOpen = false;
  }
</script>

{#if store.cmdkOpen}
  <div
    class="modal-bg"
    role="presentation"
    transition:fade={{ duration: 140 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.cmdkOpen = false;
    }}
  >
    <div
      class="modal"
      role="dialog"
      aria-label="Command palette"
      transition:scale={{ start: 0.96, duration: 170, easing: cubicOut }}
    >
      <div class="cmdk-in">
        <svg class="ic" style="color:var(--ash)" viewBox="0 0 24 24">
          <circle cx="11" cy="11" r="7" /><path d="m21 21-4.3-4.3" />
        </svg>
        <input
          bind:this={inputEl}
          bind:value={query}
          placeholder="Jump to a Parley, thread, peer, or screen..."
          autocomplete="off"
          onkeydown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              selectedIdx = (selectedIdx + 1) % Math.max(1, items.length);
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              selectedIdx = (selectedIdx - 1 + Math.max(1, items.length)) % Math.max(1, items.length);
            } else if (e.key === "Enter" && items[selectedIdx]) {
              e.preventDefault();
              runSelected(selectedIdx);
            }
          }}
        />
        <kbd>Esc</kbd>
      </div>

      <div class="cmdk-list">
        {#if items.length === 0}
          <div class="empty">No matches</div>
        {:else}
          {#each items as item, idx}
            <button
              class="cmdk-item"
              class:sel={idx === selectedIdx}
              onmouseenter={() => (selectedIdx = idx)}
              onclick={() => runSelected(idx)}
            >
              <span>{item.title}</span>
              <span class="sub">{item.sub}</span>
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-bg {
    position: fixed;
    inset: 0;
    z-index: 75;
    background: rgba(4, 6, 10, 0.72);
    backdrop-filter: blur(5px);
    display: grid;
    place-items: center;
    padding: 20px;
  }
  .modal {
    width: min(540px, 100%);
    border-radius: 14px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 24px 70px rgba(0, 0, 0, 0.65);
    overflow: hidden;
  }
  .cmdk-in {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--crease);
  }
  .cmdk-in input {
    flex: 1;
    border: 0;
    outline: 0;
    background: transparent;
    font-size: 15px;
    color: var(--paper);
  }
  .cmdk-list {
    max-height: 360px;
    overflow-y: auto;
    padding: 6px;
  }
  .cmdk-item {
    width: 100%;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    padding: 9px 12px;
    border-radius: 8px;
    text-align: left;
    color: var(--silver);
    font-size: 13.5px;
    transition: background 0.12s var(--ease), color 0.12s var(--ease);
  }
  .cmdk-item.sel {
    background: var(--slate-2);
    color: var(--paper);
  }
  .cmdk-item .sub {
    font: 500 11.5px/1 var(--mono);
    color: var(--ash);
    white-space: nowrap;
  }
  .empty {
    padding: 18px;
    text-align: center;
    color: var(--ash);
    font-size: 13px;
  }
</style>
