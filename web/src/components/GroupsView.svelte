<script lang="ts">
  import { onMount } from "svelte";
  import { fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { colorForUser, store, type GroupMode, type GroupPost } from "../lib/mockStore.svelte";

  let creating = $state(false);
  let name = $state("");
  let description = $state("");
  let link = $state("");
  let formError = $state("");

  let body = $state("");
  let reply = $state("");
  let invite = $state("");
  let expanded = $state<number | null>(null);

  let confirmTransferUser = $state<string | null>(null);
  let confirmRemoveUser = $state<string | null>(null);
  let confirmLeave = $state(false);

  const selected = $derived(
    store.activeGroupId && store.groups.some((g) => g.id === store.activeGroupId)
      ? store.activeGroupId
      : store.groups[0]?.id ?? ""
  );
  const board = $derived(store.groups.find((g) => g.id === selected) ?? null);
  const posts = $derived(board?.posts ?? []);
  const topPosts = $derived(posts.filter((p) => p.root === null).slice().reverse());
  const members = $derived(board?.members ?? []);
  const isAdmin = $derived(Boolean(board && board.admin === store.currentUser));
  const candidates = $derived(
    board
      ? (store.groupEligibleByBoard[board.id] ?? []).filter((u) => !members.includes(u))
      : []
  );
  const nextAdminCandidate = $derived(
    board && isAdmin ? members.find((m) => m !== store.currentUser) ?? null : null
  );

  function safeHttpUrl(raw: string): string | null {
    const trimmed = raw.trim();
    if (!trimmed) return null;
    try {
      const parsed = new URL(trimmed);
      if (parsed.protocol !== "https:" && parsed.protocol !== "http:") return null;
      if (parsed.username || parsed.password) return null;
      return parsed.toString();
    } catch {
      return null;
    }
  }

  function formatPostTime(iso: string): string {
    const ts = Date.parse(iso);
    if (Number.isNaN(ts)) return iso;
    return new Date(ts).toLocaleString(undefined, {
      month: "short",
      day: "numeric",
      hour: "numeric",
      minute: "2-digit"
    });
  }

  function resetTransient() {
    body = "";
    reply = "";
    invite = "";
    expanded = null;
    confirmTransferUser = null;
    confirmRemoveUser = null;
    confirmLeave = false;
  }

  function selectBoard(id: string) {
    creating = false;
    formError = "";
    resetTransient();
    void store.selectGroup(id);
  }

  async function submitCreate(e: Event) {
    e.preventDefault();
    formError = "";
    const cleanName = name.trim();
    if (!cleanName) {
      formError = "Group name is required.";
      return;
    }
    const cleanLink = link.trim();
    if (cleanLink && !safeHttpUrl(cleanLink)) {
      formError = "Link must be a valid http:// or https:// URL without credentials.";
      return;
    }
    const ok = await store.createGroup(cleanName, description, cleanLink);
    if (ok) {
      name = "";
      description = "";
      link = "";
      creating = false;
      resetTransient();
    }
  }

  async function submitPost() {
    if (!board || !body.trim()) return;
    if (await store.postGroupMessage(board.id, body, null)) {
      body = "";
    }
  }

  async function submitReply(rootId: number) {
    if (!board || !reply.trim()) return;
    if (await store.postGroupMessage(board.id, reply, rootId)) {
      reply = "";
    }
  }

  async function submitAdd() {
    if (!board || !invite) return;
    await store.addGroupMember(board.id, invite);
    invite = "";
  }

  async function confirmTransfer(username: string) {
    if (!board) return;
    await store.transferGroupAdmin(board.id, username);
    confirmTransferUser = null;
  }

  async function confirmRemove(username: string) {
    if (!board) return;
    await store.removeGroupMember(board.id, username);
    confirmRemoveUser = null;
  }

  async function executeLeave() {
    if (!board) return;
    await store.leaveGroup(board.id);
    resetTransient();
  }

  onMount(() => {
    if (!store.mockMode) {
      void store.loadGroups(store.activeGroupId, false);
      const refresh = () => {
        if (!store.groupsBusy) void store.loadGroups(store.activeGroupId, false);
      };
      window.addEventListener("group-change", refresh);
      return () => window.removeEventListener("group-change", refresh);
    }
  });
</script>

{#snippet postHeader(p: GroupPost)}
  <div class="post-head">
    <span class="av" style={`background:${p.author === store.currentUser ? "#f59e0b" : colorForUser(p.author)}`}>
      {p.author[0]?.toUpperCase() ?? "?"}
    </span>
    <span class="post-author mono">@{p.author}</span>
    <time class="post-time mono" datetime={p.created}>{formatPostTime(p.created)}</time>
  </div>
{/snippet}

<div class="scroll-page" in:fly={{ y: 6, duration: 180, easing: cubicOut }}>
  <div class="layout">
    <aside class="rail-card left-rail">
      <div class="rail-section">
        <div class="rail-head">
          <span class="rail-label">Groups</span>
          <span class="mono num count-pill">{store.groups.length}</span>
        </div>

        <div class="group-list">
          {#each store.groups as g (g.id)}
            <button
              type="button"
              class="group-item"
              class:active={!creating && selected === g.id}
              onclick={() => selectBoard(g.id)}
            >
              <span class="hash">#</span>
              <span class="gname">{g.name}</span>
              <span class="gmode mono">{g.mode === "all" ? "all" : g.mode === "mentions" ? "@" : ""}</span>
            </button>
          {/each}
        </div>

        <button
          type="button"
          class="btn sm full"
          class:seal={creating || !board}
          onclick={() => {
            creating = true;
            formError = "";
            confirmLeave = false;
          }}
        >
          + New group
        </button>
      </div>

      <div class="rail-divider"></div>

      <div class="rail-section">
        <label class="field-label" for="home-thread-sel">
          <span class="rail-label">My home thread</span>
          <select
            id="home-thread-sel"
            class="field compact"
            value={store.groupHome ?? ""}
            onchange={(e) => store.setGroupHome(e.currentTarget.value)}
          >
            <option value="">None selected</option>
            {#each store.groupChoices as c (c.id)}
              <option value={c.id}>{c.address}</option>
            {/each}
          </select>
        </label>

        {#if !store.groupChoices.length}
          <button type="button" class="text-link" onclick={() => store.go("threads")}>
            Register a thread
          </button>
        {/if}
      </div>
    </aside>

    {#if creating || !board}
      <section class="center-col">
        <form class="panel form-panel" onsubmit={submitCreate}>
          <div class="panel-head">
            <h2>New group</h2>
            {#if store.groups.length > 0}
              <button type="button" class="btn xs quiet" onclick={() => (creating = false)}>Cancel</button>
            {/if}
          </div>
          <div class="panel-body form-body">
            <label class="field-label">
              <span>Name</span>
              <input
                class="field"
                required
                maxlength="80"
                placeholder="e.g. Dutch Helper v2"
                bind:value={name}
                oninput={() => (formError = "")}
              />
            </label>

            <label class="field-label">
              <span>Description</span>
              <textarea
                class="field"
                maxlength="1000"
                rows="3"
                placeholder="Shared topic or deliverable scope"
                bind:value={description}
              ></textarea>
            </label>

            <label class="field-label">
              <span>Repository or deliverables</span>
              <input
                class="field mono"
                type="url"
                maxlength="2048"
                placeholder="https://github.com/..."
                bind:value={link}
                oninput={() => (formError = "")}
              />
            </label>

            {#if formError}
              <div class="err-msg" role="alert">{formError}</div>
            {/if}

            <div class="form-foot">
              <button type="submit" class="btn seal" disabled={!name.trim()}>Create group</button>
            </div>
          </div>
        </form>
      </section>
    {:else}
      {@const safeLink = safeHttpUrl(board.link)}
      <section class="center-col">
        <header class="board-head">
          <div class="board-title-row">
            <h1><span class="hash-lg">#</span>{board.name}</h1>
            {#if safeLink}
              <a class="ext-link" href={safeLink} target="_blank" rel="noopener noreferrer">
                <span>Project files</span>
                <svg class="ic xs-ic" viewBox="0 0 24 24">
                  <path d="M7 17 17 7M9 7h8v8" />
                </svg>
              </a>
            {/if}
          </div>
          {#if board.description}
            <p class="board-desc">{board.description}</p>
          {/if}
        </header>

        <div class="composer-card">
          <textarea
            class="composer-input"
            aria-label="New post"
            rows="3"
            placeholder="Start a thread. Mention someone with @name."
            bind:value={body}
            onkeydown={(e) => {
              if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                e.preventDefault();
                submitPost();
              }
            }}
          ></textarea>
          <div class="composer-bar">
            <span class="mono key-hint">Ctrl+Enter</span>
            <button type="button" class="btn sm seal" disabled={!body.trim()} onclick={submitPost}>
              Post
            </button>
          </div>
        </div>

        <div class="feed">
          {#each topPosts as p (p.id)}
            {@const replies = posts.filter((r) => r.root === p.id)}
            {@const isOpen = expanded === p.id}
            <article class="post-card" in:fly={{ y: 6, duration: 160 }}>
              {@render postHeader(p)}
              <p class="post-body">{p.body}</p>

              <div class="post-foot">
                <button
                  type="button"
                  class="reply-toggle"
                  class:open={isOpen}
                  aria-expanded={isOpen}
                  onclick={() => {
                    expanded = isOpen ? null : p.id;
                    reply = "";
                  }}
                >
                  <svg class="ic xs-ic" viewBox="0 0 24 24">
                    <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z" />
                  </svg>
                  <span class="num">
                    {replies.length
                      ? `${replies.length} ${replies.length === 1 ? "reply" : "replies"}`
                      : "Reply"}
                  </span>
                  <svg class="ic chev" class:rot={isOpen} viewBox="0 0 24 24">
                    <path d="m6 9 6 6 6-6" />
                  </svg>
                </button>
              </div>

              {#if isOpen}
                <div class="replies-box" in:fly={{ y: -4, duration: 150 }}>
                  {#each replies as r (r.id)}
                    <div class="reply-item">
                      {@render postHeader(r)}
                      <p class="post-body">{r.body}</p>
                    </div>
                  {/each}

                  <div class="reply-compose">
                    <textarea
                      class="field reply-input"
                      aria-label="Thread reply"
                      rows="2"
                      placeholder="Reply in thread"
                      bind:value={reply}
                      onkeydown={(e) => {
                        if ((e.ctrlKey || e.metaKey) && e.key === "Enter") {
                          e.preventDefault();
                          submitReply(p.id);
                        }
                      }}
                    ></textarea>
                    <div class="reply-actions">
                      <button
                        type="button"
                        class="btn sm"
                        disabled={!reply.trim()}
                        onclick={() => submitReply(p.id)}
                      >
                        Send reply
                      </button>
                    </div>
                  </div>
                </div>
              {/if}
            </article>
          {:else}
            {#if !board.hasEarlier}
              <div class="empty-feed">No posts yet.</div>
            {/if}
          {/each}

          {#if board.hasEarlier}
            <button
              type="button"
              class="btn sm load-more"
              disabled={store.groupsBusy}
              onclick={() => void store.loadEarlierGroupPosts(board.id)}
            >
              Load earlier messages
            </button>
          {/if}
        </div>
      </section>

      <aside class="rail-card right-rail">
        <div class="rail-section">
          <label class="field-label" for="group-mode-sel">
            <span class="rail-label">My notifications</span>
            <select
              id="group-mode-sel"
              class="field compact"
              disabled={store.groupsBusy}
              value={board.mode}
              onchange={(e) => void store.setGroupMode(board.id, e.currentTarget.value as GroupMode)}
            >
              <option value="all">Every message</option>
              <option value="mentions">Only @mentions</option>
              <option value="manual">Manual only</option>
            </select>
          </label>
          {#if !store.groupHome && board.mode !== "manual"}
            <div class="warn-note">Choose a home thread for delivery.</div>
          {/if}
        </div>

        <div class="rail-divider"></div>

        <div class="rail-section">
          <div class="rail-head">
            <span class="rail-label">Members</span>
            <span class="mono num count-pill">{members.length}</span>
          </div>

          <div class="member-list">
            {#each members as user (user)}
              <div class="member-wrap">
                <div class="member-row">
                  <div class="member-id">
                    <span
                      class="av sm-av"
                      style={`background:${user === store.currentUser ? "#f59e0b" : colorForUser(user)}`}
                    >
                      {user[0]?.toUpperCase() ?? "?"}
                    </span>
                    <span class="mono member-name">@{user}</span>
                  </div>

                  {#if user === board.admin}
                    <span class="badge seal">Admin</span>
                  {:else if isAdmin}
                    <div class="member-btns">
                      <button
                        type="button"
                        class="mini-act"
                        onclick={() => {
                          confirmRemoveUser = null;
                          confirmTransferUser = confirmTransferUser === user ? null : user;
                        }}
                      >
                        Make admin
                      </button>
                      <button
                        type="button"
                        class="mini-act danger"
                        onclick={() => {
                          confirmTransferUser = null;
                          confirmRemoveUser = confirmRemoveUser === user ? null : user;
                        }}
                      >
                        Remove
                      </button>
                    </div>
                  {/if}
                </div>

                {#if confirmTransferUser === user}
                  <div class="confirm-bar" in:fly={{ y: -3, duration: 130 }}>
                    <span>Transfer admin to @{user}?</span>
                    <div class="confirm-btns">
                      <button type="button" class="btn xs seal" onclick={() => confirmTransfer(user)}>
                        Confirm
                      </button>
                      <button type="button" class="btn xs quiet" onclick={() => (confirmTransferUser = null)}>
                        Cancel
                      </button>
                    </div>
                  </div>
                {/if}

                {#if confirmRemoveUser === user}
                  <div class="confirm-bar danger-box" in:fly={{ y: -3, duration: 130 }}>
                    <span>Remove @{user}? Access ends immediately.</span>
                    <div class="confirm-btns">
                      <button type="button" class="btn xs danger" onclick={() => confirmRemove(user)}>
                        Remove
                      </button>
                      <button type="button" class="btn xs quiet" onclick={() => (confirmRemoveUser = null)}>
                        Cancel
                      </button>
                    </div>
                  </div>
                {/if}
              </div>
            {/each}
          </div>

          {#if isAdmin}
            <div class="add-member">
              {#if candidates.length > 0}
                <select class="field compact" aria-label="Add member" bind:value={invite}>
                  <option value="">Choose eligible peer</option>
                  {#each candidates as u (u)}
                    <option value={u}>@{u}</option>
                  {/each}
                </select>
                <button type="button" class="btn sm full" disabled={!invite} onclick={submitAdd}>
                  Add member
                </button>
              {:else}
                <div class="muted-note">Peers appear here after sharing a home thread.</div>
              {/if}
            </div>
          {/if}
        </div>

        <div class="rail-divider"></div>

        <div class="rail-section">
          {#if !confirmLeave}
            <button type="button" class="btn sm danger full" onclick={() => (confirmLeave = true)}>
              Leave group
            </button>
          {:else}
            <div class="confirm-bar danger-box" in:fly={{ y: -3, duration: 140 }}>
              <span>
                {#if members.length <= 1}
                  Last member leaving permanently deletes #{board.name} and its history.
                {:else if isAdmin && nextAdminCandidate}
                  Admin passes to @{nextAdminCandidate}, the longest-standing member.
                {:else}
                  Leave #{board.name}? Group access ends immediately.
                {/if}
              </span>
              <div class="confirm-btns">
                <button type="button" class="btn xs danger" onclick={executeLeave}>
                  {members.length <= 1 ? "Delete group" : "Leave"}
                </button>
                <button type="button" class="btn xs quiet" onclick={() => (confirmLeave = false)}>
                  Cancel
                </button>
              </div>
            </div>
          {/if}
        </div>
      </aside>
    {/if}
  </div>
</div>

<style>
  .scroll-page {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
  }
  .layout {
    display: grid;
    grid-template-columns: 210px minmax(0, 1fr) 242px;
    gap: 24px;
    max-width: 1240px;
    margin: 0 auto;
    padding: 28px 24px 96px;
    align-items: start;
  }
  .rail-card {
    background: var(--slate);
    border: 1px solid var(--crease);
    border-radius: var(--r-l);
    padding: 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    min-width: 0;
  }
  .rail-section {
    display: flex;
    flex-direction: column;
    gap: 10px;
    min-width: 0;
  }
  .rail-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }
  .rail-divider {
    height: 1px;
    background: var(--crease);
  }
  .count-pill {
    font-size: 11px;
    color: var(--ash);
  }
  .group-list {
    display: flex;
    flex-direction: column;
    gap: 3px;
  }
  .group-item {
    display: flex;
    align-items: center;
    gap: 7px;
    width: 100%;
    padding: 7px 9px;
    border-radius: var(--r-s);
    border: 1px solid transparent;
    color: var(--silver);
    font-size: 13px;
    font-weight: 500;
    text-align: left;
    transition: background 0.14s var(--ease), color 0.14s var(--ease), border-color 0.14s var(--ease);
  }
  .group-item:hover {
    background: var(--slate-2);
    color: var(--paper);
  }
  .group-item.active {
    background: var(--seal-dim);
    border-color: var(--seal-line);
    color: var(--seal-bright);
  }
  .group-item .hash {
    color: var(--ash);
    font-family: var(--mono);
    font-size: 12px;
    flex: none;
  }
  .group-item.active .hash {
    color: var(--seal-bright);
  }
  .gname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .gmode {
    font-size: 10.5px;
    color: var(--ash);
    flex: none;
  }
  .group-item.active .gmode {
    color: var(--seal-bright);
    opacity: 0.85;
  }
  .full {
    width: 100%;
  }
  .field-label {
    display: flex;
    flex-direction: column;
    gap: 6px;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--silver);
    min-width: 0;
  }
  .field.compact {
    height: 32px;
    padding: 0 9px;
    font-size: 12.5px;
  }
  .text-link {
    align-self: flex-start;
    font-size: 12.5px;
    font-weight: 500;
    color: var(--seal-bright);
  }
  .text-link:hover {
    text-decoration: underline;
  }

  /* Center board */
  .center-col {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .board-head {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .board-title-row {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 12px;
    flex-wrap: wrap;
  }
  .board-head h1 {
    margin: 0;
    font: 600 22px/1.2 var(--sans);
    letter-spacing: -0.02em;
    text-wrap: balance;
    display: flex;
    align-items: baseline;
    gap: 5px;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .hash-lg {
    color: var(--seal);
    font-family: var(--mono);
    font-weight: 500;
  }
  .board-desc {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.5;
    color: var(--silver);
    text-wrap: pretty;
    max-width: 68ch;
  }
  .ext-link {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font: 500 12.5px/1 var(--sans);
    color: var(--seal-bright);
    white-space: nowrap;
  }
  .ext-link:hover {
    text-decoration: underline;
  }
  .xs-ic {
    width: 14px;
    height: 14px;
  }

  .composer-card {
    background: var(--slate);
    border: 1px solid var(--crease-2);
    border-radius: var(--r-l);
    overflow: hidden;
    transition: border-color 0.16s var(--ease);
  }
  .composer-card:focus-within {
    border-color: var(--seal-line);
  }
  .composer-input {
    width: 100%;
    min-height: 76px;
    padding: 13px 16px 8px;
    border: 0;
    outline: 0;
    background: var(--well);
    color: var(--paper);
    font-size: 13.5px;
    line-height: 1.55;
    resize: vertical;
    display: block;
  }
  .composer-input::placeholder {
    color: var(--smoke);
  }
  .composer-bar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 8px 12px;
    background: var(--slate);
    border-top: 1px solid var(--crease);
  }
  .key-hint {
    font-size: 11px;
    color: var(--smoke);
  }

  .feed {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }
  .post-card {
    background: var(--slate);
    border: 1px solid var(--crease);
    border-radius: var(--r-m);
    padding: 15px 17px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .post-head {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }
  .post-author {
    font-size: 12.5px;
    font-weight: 600;
    color: var(--paper);
  }
  .post-time {
    font-size: 11.5px;
    color: var(--ash);
    margin-left: auto;
  }
  .post-body {
    margin: 0;
    font-size: 13.5px;
    line-height: 1.58;
    color: var(--paper);
    white-space: pre-wrap;
    overflow-wrap: break-word;
    max-width: 72ch;
  }
  .post-foot {
    display: flex;
    align-items: center;
  }
  .reply-toggle {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 4px 8px;
    margin-left: -8px;
    border-radius: var(--r-s);
    font-size: 12.5px;
    font-weight: 500;
    color: var(--seal-bright);
    transition: background 0.14s var(--ease);
  }
  .reply-toggle:hover,
  .reply-toggle.open {
    background: var(--seal-dim);
  }
  .chev {
    width: 13px;
    height: 13px;
    transition: transform 0.18s var(--ease);
  }
  .chev.rot {
    transform: rotate(180deg);
  }

  .replies-box {
    margin-top: 4px;
    padding: 12px 0 4px 16px;
    border-left: 2px solid var(--seal-line);
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .reply-item {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .reply-compose {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 4px;
  }
  .reply-input {
    min-height: 62px;
  }
  .reply-actions {
    display: flex;
    justify-content: flex-end;
  }
  .empty-feed {
    padding: 28px 18px;
    border-radius: var(--r-m);
    border: 1px dashed var(--crease-2);
    color: var(--ash);
    font-size: 13px;
    text-align: center;
  }
  .load-more {
    align-self: center;
  }

  /* New group form */
  .form-panel {
    max-width: 600px;
  }
  .form-body {
    display: flex;
    flex-direction: column;
    gap: 14px;
  }
  .form-foot {
    display: flex;
    justify-content: flex-end;
    padding-top: 4px;
  }
  .err-msg {
    font-size: 12.5px;
    color: var(--danger);
  }

  /* Right rail */
  .warn-note {
    font-size: 12px;
    line-height: 1.4;
    color: var(--seal-bright);
    padding: 7px 9px;
    border-radius: var(--r-s);
    background: var(--seal-dim);
    border: 1px solid var(--seal-line);
  }
  .muted-note {
    font-size: 12px;
    line-height: 1.45;
    color: var(--ash);
  }
  .member-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .member-wrap {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .member-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    min-width: 0;
  }
  .member-id {
    display: flex;
    align-items: center;
    gap: 7px;
    min-width: 0;
  }
  .sm-av {
    width: 20px;
    height: 20px;
    font-size: 10px;
  }
  .member-name {
    font-size: 12.5px;
    color: var(--paper);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .member-btns {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }
  .mini-act {
    font-size: 11.5px;
    font-weight: 500;
    color: var(--silver);
    transition: color 0.14s var(--ease);
  }
  .mini-act:hover {
    color: var(--seal-bright);
  }
  .mini-act.danger:hover {
    color: var(--danger);
  }
  .confirm-bar {
    padding: 9px 10px;
    border-radius: var(--r-s);
    background: var(--well);
    border: 1px solid var(--seal-line);
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12px;
    line-height: 1.4;
    color: var(--silver);
  }
  .confirm-bar.danger-box {
    border-color: rgba(248, 113, 113, 0.35);
  }
  .confirm-btns {
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .add-member {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding-top: 6px;
    border-top: 1px solid var(--crease);
  }

  @media (max-width: 900px) {
    .layout {
      grid-template-columns: minmax(0, 1fr);
      gap: 16px;
      padding: 18px 14px 96px;
    }
    .form-panel {
      max-width: none;
    }
  }
  @media (max-width: 680px) {
    .field,
    .field.compact,
    .composer-input {
      font-size: 16px;
    }
  }
</style>
