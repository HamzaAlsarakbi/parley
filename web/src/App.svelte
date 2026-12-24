<script lang="ts">
  import { fly, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { store } from "./lib/mockStore.svelte";
  import TopBar from "./components/TopBar.svelte";
  import KanbanBoard from "./components/KanbanBoard.svelte";
  import ParleyDrawer from "./components/ParleyDrawer.svelte";
  import ThreadsView from "./components/ThreadsView.svelte";
  import PeerThreadsView from "./components/PeerThreadsView.svelte";
  import GroupsView from "./components/GroupsView.svelte";
  import SharingView from "./components/SharingView.svelte";
  import SettingsView from "./components/SettingsView.svelte";
  import OperatorView from "./components/OperatorView.svelte";
  import AuthViews from "./components/AuthViews.svelte";
  import CommandPalette from "./components/CommandPalette.svelte";
  import FeedbackDialog from "./components/FeedbackDialog.svelte";
  import NewsDialog from "./components/NewsDialog.svelte";
  import MockSwitcher from "./components/MockSwitcher.svelte";

  function onKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
      e.preventDefault();
      store.cmdkOpen = !store.cmdkOpen;
    } else if (e.key === "Escape") {
      if (store.cmdkOpen) store.cmdkOpen = false;
      else if (store.feedbackOpen) store.feedbackOpen = false;
      else if (store.newsOpen) store.newsOpen = false;
      else if (store.tokenModalOpen) store.tokenModalOpen = false;
      else if (store.activeParleyId) store.closeDrawer();
    }
  }
</script>

<svelte:window onkeydown={onKeydown} />

{#if store.booted}
  {#if !store.isAuthScreen}
    <div class="chrome-enter" in:fly={{ y: -18, duration: 280, easing: cubicOut }}>
      <TopBar />
    </div>
  {/if}

  <main class="main-slot" class:morph-in={store.authMorphActive && !store.isAuthScreen}>
    {#if store.screen === "received" || store.screen === "sent" || store.screen === "resolved"}
      <div class="board-enter" in:scale={{ start: 0.965, duration: 300, easing: cubicOut }}>
        <KanbanBoard />
      </div>
    {:else if store.screen === "threads"}
      <ThreadsView />
    {:else if store.screen === "peer-threads"}
      <PeerThreadsView />
    {:else if store.screen === "groups"}
      <GroupsView />
    {:else if store.screen === "sharing"}
      <SharingView />
    {:else if store.screen === "settings"}
      <SettingsView />
    {:else if store.screen === "operator"}
      <OperatorView />
    {:else}
      <AuthViews />
    {/if}
  </main>

  <ParleyDrawer />
  <CommandPalette />
  <FeedbackDialog />
  <NewsDialog />
  {#if store.mockMode}
    <MockSwitcher />
  {/if}
{/if}

{#if store.toastVisible}
  <div class="toast" transition:fly={{ y: 12, duration: 180 }}>
    {store.toastText}
  </div>
{/if}

<style>
  .chrome-enter {
    flex: none;
  }
  .main-slot {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .board-enter {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    overflow: hidden;
  }
  .main-slot.morph-in {
    animation: dash-materialize 0.38s cubic-bezier(0.22, 1, 0.36, 1) both;
  }
  @keyframes dash-materialize {
    from {
      opacity: 0;
      transform: scale(0.95);
    }
    to {
      opacity: 1;
      transform: scale(1);
    }
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: 22px;
    z-index: 80;
    transform: translateX(-50%);
    padding: 9px 14px;
    border-radius: 8px;
    background: var(--slate-3);
    border: 1px solid var(--seal-line);
    color: var(--paper);
    font-size: 13px;
    font-weight: 500;
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.55);
    pointer-events: none;
  }
  @media (max-width: 680px) {
    .toast {
      bottom: 70px;
    }
  }
</style>
