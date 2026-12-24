<script lang="ts">
  import { onMount } from "svelte";
  import { apiFetch } from "../lib/api";
  import { store } from "../lib/mockStore.svelte";

  type Post = { id: number; author: string; body: string; root: number | null; created: string };
  type Board = { id: string; name: string; description: string; link: string; admin: string; mode: string };
  type Data = {
    before?: number;
    home: string | null;
    choices: { id: string; address: string }[];
    groups: Board[];
    members?: string[];
    eligible?: string[];
    posts?: Post[];
  };

  let data = $state<Data>({ home: null, choices: [], groups: [] });
  let selected = $state("");
  let creating = $state(false);
  let name = $state(""),
    description = $state(""),
    link = $state("");
  let body = $state(""),
    reply = $state(""),
    invite = $state("");
  let expanded = $state<number | null>(null);
  let busy = $state(false);
  let board = $derived(data.groups.find((g) => g.id === selected));
  let posts = $derived(data.posts ?? []);
  let candidates = $derived(data.eligible?.filter((u) => !data.members?.includes(u)) ?? []);
  let more = $derived(data.before !== undefined);
  let version = 0;

  async function load(id = selected, older = false): Promise<void> {
    const request = ++version;
    const query = new URLSearchParams();
    if (id) query.set("group", id);
    if (older) query.set("before", String(data.before));
    try {
      const next = await apiFetch<Data>("/api/groups?" + query);
      if (request !== version) return;
      if (!id && next.groups.length) return await load(next.groups[0].id);
      if (selected !== id) {
        body = reply = invite = "";
        expanded = null;
      }
      if (older) {
        const combined = new Map([...posts, ...(next.posts ?? [])].map((p) => [p.id, p]));
        next.posts = Array.from(combined.values()).sort((a, b) => a.id - b.id);
      }
      selected = id;
      data = next;
    } catch (e) {
      if (request !== version) return;
      if (id && e instanceof Error && "status" in e && e.status === 403) {
        selected = "";
        data.posts = [];
        return await load("");
      }
      store.toast(e instanceof Error ? e.message : "Unable to load groups");
    }
  }

  async function change(action: string, fields: Record<string, unknown> = {}) {
    if (busy) return;
    busy = true;
    try {
      const payload = ["create", "home"].includes(action) ? fields : { group: selected, ...fields };
      const result = await apiFetch<{ id: string }>("/api/groups", {
        method: "POST",
        body: JSON.stringify({ action, ...payload }),
      });
      if (action === "create") {
        creating = false;
        name = description = link = "";
      }
      if (action === "post") {
        if (fields.root) reply = "";
        else body = "";
      }
      if (action === "add") invite = "";
      await load(action === "leave" ? "" : result.id || selected);
    } catch (e) {
      store.toast(e instanceof Error ? e.message : "Unable to save");
      await load();
    } finally {
      busy = false;
    }
  }

  onMount(() => {
    void load();
    const refresh = () => {
      if (!busy) void load();
    };
    window.addEventListener("group-change", refresh);
    return () => window.removeEventListener("group-change", refresh);
  });
</script>

{#snippet message(p: Post)}
  <div class="by">
    <strong>@{p.author}</strong><time datetime={p.created}>
      {new Date(p.created).toLocaleString(undefined, {
        month: "short",
        day: "numeric",
        hour: "numeric",
        minute: "2-digit",
      })}
    </time>
  </div>
  <p>{p.body}</p>
{/snippet}

<div class="scroll">
  <div class="layout">
    <aside>
      <h2>Groups</h2>
      {#each data.groups as g}
        <button
          disabled={busy}
          class="group"
          class:active={!creating && selected === g.id}
          onclick={() => {
            creating = false;
            void load(g.id);
          }}
        >
          # &nbsp;{g.name}
        </button>
      {/each}
      <button class="btn sm" onclick={() => (creating = true)}>+ New group</button>
      <label>
        My home thread
        <select
          disabled={busy}
          value={data.home ?? ""}
          onchange={(e) => change("home", { thread: e.currentTarget.value })}
        >
          <option value="" disabled>Choose a thread</option>
          {#each data.choices as c}<option value={c.id}>{c.address}</option>{/each}
        </select>
      </label>
      {#if !data.choices.length}<button class="link" onclick={() => store.go("threads")}>
          Register a thread
        </button>{/if}
    </aside>
    {#if creating || !board}
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void change("create", { name, description, link });
        }}
      >
        <h1>New group</h1>
        <label>Name<input required maxlength="80" bind:value={name} /></label>
        <label>Description<textarea maxlength="1000" bind:value={description}></textarea></label>
        <label>Repository or deliverables<input type="url" placeholder="https://" bind:value={link} /></label>
        <button class="btn seal" disabled={busy || !name.trim()}>Create group</button>
      </form>
    {:else}
      <section>
        <h1><span>#</span> {board.name}</h1>
        <p class="desc">{board.description}</p>
        {#if board.link}<a class="link" href={board.link} target="_blank" rel="noopener noreferrer">
            Project files ↗
          </a>{/if}
        <div class="compose">
          <textarea
            aria-label="New post"
            placeholder="Start a thread. Mention someone with @name."
            bind:value={body}></textarea>
          <button
            class="btn sm seal"
            disabled={busy || !body.trim()}
            onclick={() => change("post", { body })}
          >
            Post
          </button>
        </div>
        {#each posts.filter((p) => !p.root).reverse() as p (p.id)}
          {@const replies = posts.filter((r) => r.root === p.id)}
          <article>
            {@render message(p)}
            <button
              class="link"
              aria-expanded={expanded === p.id}
              onclick={() => {
                expanded = expanded === p.id ? null : p.id;
                reply = "";
              }}
            >
              {replies.length ? replies.length + (replies.length === 1 ? " reply" : " replies") : "Reply"}
              {expanded === p.id ? "▴" : "▾"}
            </button>
            {#if expanded === p.id}
              <div class="replies">
                {#each replies as r}{@render message(r)}{/each}
                <textarea aria-label="Thread reply" placeholder="Reply in thread" bind:value={reply}
                ></textarea>
                <button
                  class="btn sm"
                  disabled={busy || !reply.trim()}
                  onclick={() => change("post", { body: reply, root: p.id })}
                >
                  Send reply
                </button>
              </div>
            {/if}
          </article>
        {:else}{#if !more}<p class="desc">No posts yet.</p>{/if}{/each}
        {#if more}<button class="link" onclick={() => load(selected, true)}>
            Load earlier messages
          </button>{/if}
      </section>
      <aside class="details">
        <h2>My notifications</h2>
        <select
          aria-label="My notifications"
          disabled={busy}
          value={board.mode}
          onchange={(e) => change("mode", { mode: e.currentTarget.value })}
        >
          <option value="all">Every message</option>
          <option value="mentions">Only @mentions</option>
          <option value="manual">Manual only</option>
        </select>
        {#if !data.home && board.mode !== "manual"}<p>Choose a home thread for delivery.</p>{/if}
        <h2>Members · {data.members?.length}</h2>
        {#each data.members ?? [] as user}
          <div class="member">
            @{user}
            {#if user === board.admin}<span>Admin</span>
            {:else if board.admin === store.currentUser}<button
                class="link"
                disabled={busy}
                onclick={() => {
                  if (confirm("Transfer admin to @" + user + "?"))
                    void change("transfer", { username: user });
                }}
              >
                Make admin
              </button>{/if}
          </div>
        {/each}
        {#if board.admin === store.currentUser}
          {#if candidates.length}
            <select aria-label="Add home thread" bind:value={invite}>
              <option value="">Choose a member</option>
              {#each candidates as u}<option value={u}>@{u}</option>{/each}
            </select>
            <button
              class="btn sm"
              disabled={busy || !invite}
              onclick={() => change("add", { username: invite })}
            >
              Add member
            </button>
          {:else}<small>Members can join once they share their home thread with you.</small>{/if}
        {/if}
        <button
          class="leave"
          disabled={busy}
          onclick={() => {
            if (confirm("Leave this group? The last member leaving deletes its history."))
              void change("leave");
          }}
        >
          Leave group
        </button>
      </aside>
    {/if}
  </div>
</div>

<style>
  .scroll {
    overflow: auto;
    flex: 1;
  }
  .layout {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr) 242px;
    max-width: 1240px;
    margin: auto;
    padding: 36px 24px 110px;
    gap: 32px;
    align-items: start;
    overflow-wrap: anywhere;
  }
  aside,
  form,
  .compose {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  aside,
  .compose,
  article,
  form {
    background: var(--slate);
    border: 1px solid var(--crease);
    border-radius: 12px;
    padding: 18px;
    min-width: 0;
  }
  h1,
  h2,
  p {
    margin: 0;
  }
  h1 {
    font-size: 24px;
    letter-spacing: -0.6px;
  }
  h2,
  label,
  time,
  small {
    color: var(--silver);
    font-size: 12px;
  }
  h2 {
    font-weight: 600;
  }
  label,
  .details h2:not(:first-child) {
    margin-top: 16px;
  }
  label {
    display: grid;
    gap: 6px;
    min-width: 0;
  }
  .group,
  .member {
    font-size: 13px;
    text-align: left;
  }
  .group {
    padding: 8px;
    border-radius: 6px;
  }
  .active,
  .group:hover {
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  select,
  input,
  textarea {
    background: var(--well);
    border: 1px solid var(--crease-2);
    padding: 9px;
    border-radius: 7px;
    width: 100%;
    color: var(--paper);
    font-size: 13px;
    min-width: 0;
  }
  textarea {
    min-height: 64px;
    resize: vertical;
    display: block;
  }
  .compose {
    margin: 22px 0;
    align-items: flex-end;
    padding: 12px;
  }
  .compose textarea {
    background: none;
    border: 0;
  }
  article {
    margin-bottom: 12px;
  }
  .by,
  .member {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .member {
    justify-content: space-between;
  }
  .link,
  span {
    color: var(--seal-bright);
    font-size: 12px;
  }
  h1 span {
    font-size: 22px;
  }
  .link:hover {
    text-decoration: underline;
  }
  p {
    white-space: pre-wrap;
    margin: 7px 0 12px;
  }
  .desc {
    color: var(--silver);
  }
  .replies {
    border-left: 2px solid var(--seal-line);
    padding-left: 18px;
    margin: 16px 0 0 4px;
  }
  .replies button {
    margin-top: 10px;
  }
  .leave {
    color: var(--danger);
    margin-top: 12px;
    font-size: 12px;
    text-align: left;
  }
  @media (max-width: 900px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      padding: 16px 14px 110px;
      gap: 16px;
    }
  }
</style>
