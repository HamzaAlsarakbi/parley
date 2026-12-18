<script lang="ts">
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "../lib/mockStore.svelte";

  type FeedbackKind = "idea" | "bug" | "other";

  let kind = $state<FeedbackKind>("idea");
  let text = $state("");
  let busy = $state(false);
  let err = $state("");

  const KINDS: [FeedbackKind, string][] = [
    ["idea", "Idea"],
    ["bug", "Bug"],
    ["other", "Other"]
  ];

  $effect(() => {
    if (store.feedbackOpen) {
      kind = "idea";
      text = "";
      err = "";
      busy = false;
    }
  });

  async function submit(e: Event) {
    e.preventDefault();
    if (!text.trim() || busy) return;
    busy = true;
    err = "";
    const res = await store.sendFeedback(kind, text);
    busy = false;
    if (res.ok) {
      store.feedbackOpen = false;
    } else {
      err = res.error ?? "Could not send feedback.";
    }
  }
</script>

{#if store.feedbackOpen}
  <div
    class="modal-bg"
    role="presentation"
    transition:fade={{ duration: 150 }}
    onclick={(e) => {
      if (e.target === e.currentTarget) store.feedbackOpen = false;
    }}
  >
    <div
      class="dlg"
      role="dialog"
      aria-labelledby="fb-title"
      transition:scale={{ start: 0.96, duration: 180, easing: cubicOut }}
    >
      <form class="dlg-form" onsubmit={submit}>
        <h2 id="fb-title">Send feedback</h2>

        <div class="seg" role="radiogroup" aria-label="Feedback kind">
          {#each KINDS as [k, label] (k)}
            <button
              type="button"
              role="radio"
              aria-checked={kind === k}
              class:on={kind === k}
              onclick={() => (kind = k)}
            >
              {label}
            </button>
          {/each}
        </div>

        <textarea
          class="field fb-area"
          bind:value={text}
          placeholder="What should change?"
          maxlength="1000"
          aria-label="Feedback"
        ></textarea>

        <div class="fb-meta">
          <span class="num">{text.length} of 1,000</span>
          {#if err}
            <span class="err" role="alert">{err}</span>
          {/if}
        </div>

        <div class="dlg-actions">
          <button type="button" class="btn quiet" onclick={() => (store.feedbackOpen = false)}>Cancel</button>
          <button type="submit" class="btn seal" disabled={!text.trim() || busy}>
            {busy ? "Sending..." : "Send"}
          </button>
        </div>
      </form>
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
    width: min(460px, 100%);
    padding: 22px 24px;
    border-radius: 16px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 28px 80px rgba(0, 0, 0, 0.72);
  }
  .dlg-form {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  h2 {
    margin: 0;
    font: 600 18px/1.2 var(--sans);
    letter-spacing: -0.02em;
  }
  .seg {
    display: inline-flex;
    width: max-content;
    padding: 3px;
    border-radius: 8px;
    background: var(--well);
    border: 1px solid var(--crease);
    gap: 2px;
  }
  .seg button {
    height: 28px;
    padding: 0 12px;
    border-radius: 6px;
    font-size: 13px;
    font-weight: 500;
    color: var(--silver);
    transition: background 0.15s var(--ease), color 0.15s var(--ease);
  }
  .seg button:hover {
    color: var(--paper);
  }
  .seg button.on {
    background: var(--slate-2);
    color: var(--paper);
    box-shadow: inset 0 1px 0 rgba(255, 255, 255, 0.06);
  }
  .fb-area {
    min-height: 118px;
    resize: vertical;
  }
  .fb-meta {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 12px;
    color: var(--ash);
    margin-top: -4px;
  }
  .err {
    color: var(--danger);
  }
  .dlg-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 2px;
  }
</style>
