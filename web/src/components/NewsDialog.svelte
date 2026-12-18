<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "../lib/mockStore.svelte";

  $effect(() => {
    if (store.newsOpen) {
      void store.loadNews();
    }
  });

  function formatDate(iso: string): string {
    const parts = iso.split("-");
    if (parts.length !== 3) return iso;
    const d = new Date(Number(parts[0]), Number(parts[1]) - 1, Number(parts[2]));
    return d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
  }
</script>

{#if store.newsOpen}
  <div
    class="modal-bg"
    role="presentation"
    transition:fade={{ duration: 150 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.newsOpen = false;
    }}
  >
    <div
      class="dlg"
      role="dialog"
      aria-labelledby="news-title"
      transition:scale={{ start: 0.96, duration: 180, easing: cubicOut }}
    >
      <h2 id="news-title">What's new</h2>

      {#if store.newsEntries.length === 0}
        <p class="empty">Nothing yet.</p>
      {:else}
        <div class="news-list">
          {#each store.newsEntries as entry, i (entry.date + entry.title)}
            <article class="news-item">
              <span class="badge" class:seal={i === 0}>{formatDate(entry.date)}</span>
              <b>{entry.title}</b>
              <p>{entry.body}</p>
            </article>
          {/each}
        </div>
      {/if}

      <div class="dlg-actions">
        <button type="button" class="btn seal" onclick={() => (store.newsOpen = false)}>Done</button>
      </div>
    </div>
  </div>
{/if}

<style>
  .modal-bg {
    position: fixed;
    inset: 0;
    z-index: 76;
    background: rgba(4, 6, 10, 0.72);
    backdrop-filter: blur(6px);
    display: grid;
    place-items: center;
    padding: 20px;
  }
  .dlg {
    width: min(490px, 100%);
    padding: 22px 24px;
    border-radius: 16px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 28px 80px rgba(0, 0, 0, 0.72);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font: 600 18px/1.2 var(--sans);
    letter-spacing: -0.02em;
  }
  .empty {
    margin: 0;
    color: var(--ash);
    font-size: 13.5px;
  }
  .news-list {
    max-height: min(60vh, 420px);
    overflow-y: auto;
    display: flex;
    flex-direction: column;
  }
  .news-item {
    padding: 15px 0;
    border-bottom: 1px solid var(--crease);
  }
  .news-item:first-child {
    padding-top: 2px;
  }
  .news-item:last-child {
    border-bottom: 0;
    padding-bottom: 2px;
  }
  .news-item b {
    display: block;
    margin: 8px 0 4px;
    font-size: 14.5px;
    color: var(--paper);
  }
  .news-item p {
    margin: 0;
    font-size: 13px;
    line-height: 1.55;
    color: var(--silver);
  }
  .dlg-actions {
    display: flex;
    justify-content: flex-end;
    margin-top: 2px;
  }
</style>
