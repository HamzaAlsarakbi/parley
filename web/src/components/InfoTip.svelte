<script lang="ts">
  import { fly } from "svelte/transition";

  interface Props {
    text: string;
    label?: string;
    align?: "center" | "left" | "right";
  }
  let { text, label = "More info", align = "center" }: Props = $props();

  let hovered = $state(false);
  let pinned = $state(false);
  const open = $derived(hovered || pinned);
</script>

<span
  class="tip-wrap"
  role="group"
  onmouseenter={() => (hovered = true)}
  onmouseleave={() => (hovered = false)}
>
  <button
    type="button"
    class="tip-btn"
    class:active={open}
    aria-label={label}
    aria-expanded={open}
    onclick={(e) => {
      e.stopPropagation();
      pinned = !pinned;
    }}
    onblur={() => (pinned = false)}
  >
    <svg class="tip-ic" viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="9" />
      <path d="M12 11v5M12 8h.01" />
    </svg>
  </button>

  {#if open}
    <span
      class="tip-pop"
      class:left={align === "left"}
      class:right={align === "right"}
      role="tooltip"
      transition:fly={{ y: 4, duration: 140 }}
    >
      {text}
    </span>
  {/if}
</span>

<style>
  .tip-wrap {
    position: relative;
    display: inline-flex;
    align-items: center;
    vertical-align: middle;
  }
  .tip-btn {
    display: inline-grid;
    place-items: center;
    width: 18px;
    height: 18px;
    border-radius: 50%;
    color: var(--ash);
    transition: color 0.15s var(--ease), background 0.15s var(--ease);
  }
  .tip-btn:hover,
  .tip-btn.active {
    color: var(--seal-bright);
    background: var(--seal-dim);
  }
  .tip-ic {
    width: 14px;
    height: 14px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  .tip-pop {
    position: absolute;
    bottom: calc(100% + 8px);
    left: 50%;
    transform: translateX(-50%);
    z-index: 90;
    width: max-content;
    max-width: 248px;
    padding: 9px 11px;
    border-radius: 8px;
    background: var(--slate-3);
    border: 1px solid var(--crease-3);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.55);
    color: var(--paper);
    font: 400 12px/1.45 var(--sans);
    letter-spacing: 0;
    text-align: left;
    white-space: normal;
    pointer-events: none;
  }
  .tip-pop.left {
    left: 0;
    transform: none;
  }
  .tip-pop.right {
    left: auto;
    right: 0;
    transform: none;
  }
</style>
