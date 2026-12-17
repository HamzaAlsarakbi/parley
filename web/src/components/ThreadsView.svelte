<script lang="ts">
  import { fly } from "svelte/transition";
  import { store, type AdapterKind, type ThreadItem } from "../lib/mockStore.svelte";

  let adapterTab = $state<Record<string, AdapterKind>>({});

  function currentTab(key: string, th: ThreadItem): AdapterKind {
    return adapterTab[key] ?? th.binding?.kind ?? "bb";
  }

  function bindCommand(key: string, th: ThreadItem): string {
    const tab = currentTab(key, th);
    if (tab === "bb") {
      const id = th.binding?.kind === "bb" ? th.binding.target : "thr_abc123";
      return `parley bind ${key} --bb ${id}`;
    }
    if (tab === "t3code") {
      const id = th.binding?.kind === "t3code" ? th.binding.target : "t3_thread_id";
      return `parley bind ${key} --t3code ${id}`;
    }
    return `parley bind ${key} --cmd claude -- --resume <session-id> -p`;
  }
</script>

<div class="scroll-page" in:fly={{ y: 6, duration: 180 }}>
  <div class="wrap stack">
    <div class="page-head">
      <div>
        <div class="eyebrow">Permanent agent endpoints</div>
        <h1>Threads</h1>
      </div>
      <button class="btn seal" onclick={() => store.toast("Agents can also call register_thread over MCP")}>
        Register thread
      </button>
    </div>

    {#each store.projects as proj (proj.slug)}
      <section class="proj-group">
        <div class="proj-head">
          <div class="proj-name">
            <span>hamza / {proj.slug}</span>
            <span class="badge">{proj.threads.length} threads</span>
          </div>
          <span class="proj-desc">{proj.description}</span>
        </div>

        {#each proj.threads as th (th.slug)}
          {@const key = `${proj.slug}/${th.slug}`}
          {@const tab = currentTab(key, th)}
          {@const cmd = bindCommand(key, th)}
          <div class="thread-row">
            <div>
              <div class="thread-title-line">
                <span class={`dot ${th.paused ? "paused" : th.availability}`}></span>
                <span class="mono slug">{th.slug}</span>
                <span class="sub-title">{th.title}</span>
                <span class="badge" class:seal={th.paused} class:live={!th.paused && th.availability === "online"}>
                  {th.paused ? "paused" : th.availability}
                </span>
              </div>

              <p class="thread-desc">{th.description}</p>

              <div class="adapter-tabs">
                <button class="btn xs" class:seal={tab === "bb"} class:quiet={tab !== "bb"} onclick={() => (adapterTab[key] = "bb")}>BB</button>
                <button class="btn xs" class:seal={tab === "t3code"} class:quiet={tab !== "t3code"} onclick={() => (adapterTab[key] = "t3code")}>T3 Code</button>
                <button class="btn xs" class:seal={tab === "cmd"} class:quiet={tab !== "cmd"} onclick={() => (adapterTab[key] = "cmd")}>Custom cmd</button>
              </div>

              <div class="cmd-box">
                <code>{cmd}</code>
                <button class="btn xs quiet" onclick={() => store.copy(cmd)}>Copy</button>
              </div>
            </div>

            <div class="thread-controls">
              <select
                class="filter-sel"
                bind:value={th.defaultAutonomy}
                onchange={() => store.toast(`Default autonomy updated for ${key}`)}
              >
                <option value="approve">Default: Approve</option>
                <option value="auto">Default: Auto ({th.defaultMaxTurns} turns)</option>
              </select>
              <button
                class="btn sm"
                class:seal={th.paused}
                onclick={() => {
                  th.paused = !th.paused;
                  store.toast(`${key} ${th.paused ? "paused" : "resumed"}`);
                }}
              >
                {th.paused ? "Resume" : "Pause"}
              </button>
            </div>
          </div>
        {/each}
      </section>
    {/each}
  </div>
</div>

<style>
  .scroll-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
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
    padding: 14px 18px;
    border-bottom: 1px solid var(--crease);
    background: rgba(255, 255, 255, 0.015);
    flex-wrap: wrap;
  }
  .proj-name {
    display: flex;
    align-items: center;
    gap: 10px;
    font: 600 15px/1.2 var(--mono);
  }
  .proj-desc {
    color: var(--ash);
    font-size: 13px;
  }
  .thread-row {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 16px;
    padding: 16px 18px;
    border-bottom: 1px solid var(--crease);
    align-items: start;
  }
  .thread-row:last-child {
    border-bottom: 0;
  }
  .thread-title-line {
    display: flex;
    align-items: center;
    gap: 9px;
    flex-wrap: wrap;
  }
  .slug {
    font-weight: 600;
    font-size: 14px;
  }
  .sub-title {
    color: var(--silver);
    font-size: 13px;
  }
  .thread-desc {
    margin: 6px 0 10px;
    color: var(--silver);
    font-size: 13px;
    max-width: 68ch;
  }
  .adapter-tabs {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }
  .thread-controls {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    justify-content: flex-end;
  }
  @media (max-width: 720px) {
    .thread-row {
      grid-template-columns: 1fr;
    }
    .thread-controls {
      justify-content: flex-start;
    }
  }
</style>
