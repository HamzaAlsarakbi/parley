<script lang="ts">
  import { fly } from "svelte/transition";
  import { store, type AdapterKind, type AutonomyMode, type ThreadItem } from "../lib/mockStore.svelte";

  let adapterTab = $state<Record<string, AdapterKind>>({});
  let showRegister = $state(false);
  let regProject = $state("");
  let regProjectDesc = $state("");
  let regSlug = $state("");
  let regTitle = $state("");
  let regDesc = $state("");
  let regAutonomy = $state<AutonomyMode>("approve");
  let regTurns = $state(6);

  async function submitRegister(e: Event) {
    e.preventDefault();
    const ok = await store.registerThread({
      project: regProject,
      projectDescription: regProjectDesc,
      slug: regSlug,
      title: regTitle,
      description: regDesc,
      defaultAutonomy: regAutonomy,
      defaultMaxTurns: regTurns
    });
    if (ok) {
      showRegister = false;
      regSlug = "";
      regTitle = "";
      regDesc = "";
    }
  }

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
        <div class="eyebrow">Your permanent agent endpoints</div>
        <h1>My threads</h1>
      </div>
      <button class="btn seal" onclick={() => (showRegister = !showRegister)}>
        {showRegister ? "Cancel" : "Register thread"}
      </button>
    </div>

    {#if showRegister}
      <form class="panel" onsubmit={submitRegister}>
        <div class="panel-head"><h2>Register permanent thread</h2></div>
        <div class="panel-body stack">
          <div class="reg-grid">
            <div>
              <div class="rail-label" style="margin-bottom:6px">Project slug</div>
              <input class="field mono" required bind:value={regProject} placeholder="jobify" />
            </div>
            <div>
              <div class="rail-label" style="margin-bottom:6px">Thread slug</div>
              <input class="field mono" required bind:value={regSlug} placeholder="dutch-helper" />
            </div>
            <div>
              <div class="rail-label" style="margin-bottom:6px">Title</div>
              <input class="field" required bind:value={regTitle} placeholder="Dutch pipeline and backend" />
            </div>
            <div>
              <div class="rail-label" style="margin-bottom:6px">Default reply mode</div>
              <select class="field" bind:value={regAutonomy}>
                <option value="approve">Require approval</option>
                <option value="auto">Auto-send</option>
              </select>
            </div>
          </div>
          <div>
            <div class="rail-label" style="margin-bottom:6px">Thread description</div>
            <input class="field" bind:value={regDesc} placeholder="What questions this thread answers" />
          </div>
          <div style="display:flex;justify-content:flex-end;gap:10px;align-items:center">
            <span class="mono" style="font-size:12px;color:var(--ash)">Turn cap (0 = no cap)</span>
            <input class="field mono num" type="number" min="0" max="20" bind:value={regTurns} style="width:72px" />
            <button type="submit" class="btn seal">Save thread</button>
          </div>
        </div>
      </form>
    {/if}

    {#if store.projects.length === 0}
      <div class="panel">
        <div class="panel-body" style="color:var(--ash)">
          No threads registered yet. Click Register thread above or call <code>register_thread</code> over MCP.
        </div>
      </div>
    {/if}

    {#each store.projects as proj (proj.slug)}
      <section class="proj-group">
        <div class="proj-head">
          <div class="proj-name">
            <span>{store.currentUser} / {proj.slug}</span>
            <span class="badge num">{proj.threads.length} {proj.threads.length === 1 ? "thread" : "threads"}</span>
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
                value={th.defaultAutonomy === "approve" ? "approve" : th.defaultMaxTurns === 0 ? "auto_unlimited" : "auto_capped"}
                onchange={(e) => {
                  const v = (e.currentTarget as HTMLSelectElement).value;
                  if (v === "approve") {
                    void store.updateThread(proj.slug, th.slug, { default_autonomy: "approve" });
                  } else if (v === "auto_unlimited") {
                    void store.updateThread(proj.slug, th.slug, { default_autonomy: "auto", default_max_turns: 0 });
                  } else {
                    void store.updateThread(proj.slug, th.slug, {
                      default_autonomy: "auto",
                      default_max_turns: th.defaultMaxTurns > 0 ? th.defaultMaxTurns : 6
                    });
                  }
                }}
              >
                <option value="approve">Default: Require approval</option>
                <option value="auto_capped">Default: Auto-send (cap {th.defaultMaxTurns > 0 ? th.defaultMaxTurns : 6})</option>
                <option value="auto_unlimited">Default: Auto-send (no cap)</option>
              </select>
              <button
                class="btn sm"
                class:seal={th.paused}
                onclick={() => store.updateThread(proj.slug, th.slug, { paused: !th.paused })}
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
    text-wrap: pretty;
  }
  .adapter-tabs {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-bottom: 6px;
  }
  .reg-grid {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 12px;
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
    .reg-grid {
      grid-template-columns: 1fr;
    }
    .thread-controls {
      justify-content: flex-start;
    }
  }
</style>
