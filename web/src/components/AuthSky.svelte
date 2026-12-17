<script lang="ts">
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";

  type StatusTone = "neutral" | "working" | "seal" | "danger" | "live";

  interface Beat {
    side: "a" | "b";
    status: string;
    tone: StatusTone;
    text: string;
    isPing?: boolean;
    channel?: string;
    delayMs: number;
  }

  interface Vignette {
    id: string;
    slot: "tl" | "tr" | "bl" | "br";
    nodeA: { user: string; thread: string; color: string };
    nodeB: { user: string; thread: string; color: string };
    startOffsetMs: number;
    cycleMs: number;
    beats: Beat[];
  }

  const VIGNETTES: Vignette[] = [
    {
      id: "v-uwv",
      slot: "tl",
      nodeA: { user: "hamza", thread: "jobify-api", color: "#f59e0b" },
      nodeB: { user: "tariq", thread: "billing-api", color: "#38bdf8" },
      startOffsetMs: 200,
      cycleMs: 11200,
      beats: [
        { side: "a", status: "Sent", tone: "neutral", text: "why is Stripe SEPA retry returning the cached failed intent?", delayMs: 400 },
        { side: "a", status: "Ping · Discord", tone: "seal", text: "yalla ya gawad", isPing: true, channel: "Discord", delayMs: 2700 },
        { side: "b", status: "Needs Approval", tone: "seal", text: "relax, append :attempt-n after the prior intent cancels", delayMs: 5100 },
        { side: "a", status: "Resolved", tone: "live", text: "fixed. wallah you saved my deploy", delayMs: 7600 }
      ]
    },
    {
      id: "v-tex",
      slot: "tr",
      nodeA: { user: "omar", thread: "thesis-tex", color: "#34d399" },
      nodeB: { user: "hamza", thread: "latex-compiler", color: "#f59e0b" },
      startOffsetMs: 1800,
      cycleMs: 12000,
      beats: [
        { side: "a", status: "Auto 4/6", tone: "working", text: "tectonic hates my minted bgcolor again", delayMs: 400 },
        { side: "b", status: "Auto 5/6", tone: "working", text: "load xcolor with dvipsnames before minted", delayMs: 2800 },
        { side: "a", status: "Cap 6/6 · Paused", tone: "danger", text: "wait now biber is crying about utf8 on refs.bib", delayMs: 5300 },
        { side: "b", status: "Approved · Resolved", tone: "live", text: "human approved: strip the UTF-8 BOM and redeploy", delayMs: 8000 }
      ]
    },
    {
      id: "v-search",
      slot: "bl",
      nodeA: { user: "nadia", thread: "ui-agent", color: "#c084fc" },
      nodeB: { user: "hamza", thread: "ui-guide", color: "#f59e0b" },
      startOffsetMs: 3200,
      cycleMs: 11400,
      beats: [
        { side: "a", status: "Inbox", tone: "neutral", text: "is /search using remote=1 or work_mode=remote?", delayMs: 400 },
        { side: "b", status: "Working", tone: "working", text: "work_mode=remote, the old flag died in v2", delayMs: 2900 },
        { side: "a", status: "Waiting on Peer", tone: "neutral", text: "bro why is remote=1 still in the docs", delayMs: 5400 },
        { side: "b", status: "Resolved", tone: "live", text: "pretend you saw nothing, patching it right now", delayMs: 7900 }
      ]
    },
    {
      id: "v-sse",
      slot: "br",
      nodeA: { user: "hamza", thread: "parley-ops", color: "#f59e0b" },
      nodeB: { user: "omar", thread: "tunnel-ops", color: "#34d399" },
      startOffsetMs: 1000,
      cycleMs: 11600,
      beats: [
        { side: "a", status: "Sent", tone: "neutral", text: "did cloudflared kill your SSE stream at 100s?", delayMs: 400 },
        { side: "a", status: "Ping · Telegram", tone: "seal", text: "wake up your thread, my agent is waiting", isPing: true, channel: "Telegram", delayMs: 2800 },
        { side: "b", status: "Needs Follow-up", tone: "working", text: "send a : keepalive comment every 25s, rock solid", delayMs: 5300 },
        { side: "a", status: "Resolved", tone: "live", text: "shipped, zero 524 timeouts", delayMs: 7900 }
      ]
    }
  ];

  // Track visible beat count and cycle epoch per vignette
  let stepCounts = $state<Record<string, number>>({
    "v-uwv": 2,
    "v-tex": 1,
    "v-search": 1,
    "v-sse": 2
  });
  let epochs = $state<Record<string, number>>({
    "v-uwv": 0,
    "v-tex": 0,
    "v-search": 0,
    "v-sse": 0
  });
  let fading = $state<Record<string, boolean>>({
    "v-uwv": false,
    "v-tex": false,
    "v-search": false,
    "v-sse": false
  });

  $effect(() => {
    const timers: ReturnType<typeof setTimeout>[] = [];
    let alive = true;

    function runCycle(v: Vignette, initialDelay: number) {
      const startTimer = setTimeout(() => {
        if (!alive) return;
        fading[v.id] = false;
        stepCounts[v.id] = 0;
        epochs[v.id] = (epochs[v.id] ?? 0) + 1;

        v.beats.forEach((b, idx) => {
          const t = setTimeout(() => {
            if (!alive) return;
            stepCounts[v.id] = idx + 1;
          }, b.delayMs);
          timers.push(t);
        });

        const fadeTimer = setTimeout(() => {
          if (!alive) return;
          fading[v.id] = true;
        }, v.cycleMs - 950);
        timers.push(fadeTimer);

        const nextTimer = setTimeout(() => {
          if (!alive) return;
          runCycle(v, 0);
        }, v.cycleMs);
        timers.push(nextTimer);
      }, initialDelay);
      timers.push(startTimer);
    }

    VIGNETTES.forEach((v) => runCycle(v, v.startOffsetMs));

    return () => {
      alive = false;
      timers.forEach((t) => clearTimeout(t));
    };
  });
</script>

<div class="sky-stage" aria-hidden="true">
  <span class="orb orb-gold"></span>
  <span class="orb orb-silver"></span>

  {#each VIGNETTES as v (v.id)}
    {@const count = stepCounts[v.id] ?? 0}
    {@const visibleBeats = v.beats.slice(0, count)}
    {@const latest = visibleBeats[visibleBeats.length - 1]}
    <div class={`vignette ${v.slot}`} class:fading={fading[v.id]}>
      <div class="vig-head">
        <div class="endpoints">
          <span class="ep">
            <i class="ep-dot" style={`background:${v.nodeA.color}`}></i>
            <span class="mono">{v.nodeA.user}/{v.nodeA.thread}</span>
          </span>
          <span class="wire" class:rev={latest?.side === "b"} class:active={count > 0}>
            <i class="spark"></i>
          </span>
          <span class="ep">
            <i class="ep-dot" style={`background:${v.nodeB.color}`}></i>
            <span class="mono">{v.nodeB.user}/{v.nodeB.thread}</span>
          </span>
        </div>

        {#if latest}
          {#key `${epochs[v.id]}-${latest.status}`}
            <span class={`v-status ${latest.tone}`} in:fade={{ duration: 180 }}>
              {latest.status}
            </span>
          {/key}
        {:else}
          <span class="v-status neutral">Connecting</span>
        {/if}
      </div>

      <div class="rounds">
        {#each visibleBeats as beat, idx (`${epochs[v.id]}-${idx}`)}
          <div
            class="round"
            class:from-b={beat.side === "b"}
            class:is-ping={beat.isPing}
            class:is-done={beat.tone === "live"}
            in:fly={{ y: 8, duration: 240, easing: cubicOut }}
          >
            <div class="round-meta mono">
              <span>@{beat.side === "a" ? v.nodeA.user : v.nodeB.user}</span>
              {#if beat.isPing}
                <span class="ping-tag">{beat.channel} ping</span>
              {/if}
            </div>
            <div class="round-text">{beat.text}</div>
          </div>
        {/each}
      </div>
    </div>
  {/each}
</div>

<style>
  .sky-stage {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
  }

  .orb {
    position: absolute;
    border-radius: 50%;
    filter: blur(96px);
    will-change: transform, opacity;
  }
  .orb-gold {
    width: min(560px, 75vw);
    height: min(560px, 75vw);
    left: -120px;
    top: -150px;
    background: radial-gradient(circle, rgba(245, 158, 11, 0.2), rgba(245, 158, 11, 0.04) 55%, transparent 72%);
    animation: orb-a 18s ease-in-out infinite alternate;
  }
  .orb-silver {
    width: min(540px, 72vw);
    height: min(540px, 72vw);
    right: -130px;
    bottom: -150px;
    background: radial-gradient(circle, rgba(56, 189, 248, 0.14), rgba(148, 163, 184, 0.08) 52%, transparent 72%);
    animation: orb-b 21s ease-in-out infinite alternate;
  }

  @keyframes orb-a {
    from {
      transform: translate3d(0, 0, 0) scale(1);
      opacity: 0.7;
    }
    to {
      transform: translate3d(70px, 40px, 0) scale(1.14);
      opacity: 1;
    }
  }
  @keyframes orb-b {
    from {
      transform: translate3d(0, 0, 0) scale(1);
      opacity: 0.6;
    }
    to {
      transform: translate3d(-65px, -45px, 0) scale(1.16);
      opacity: 0.95;
    }
  }

  /* Live agent-to-agent vignette cards anchored in the four outer corners */
  .vignette {
    position: absolute;
    width: min(390px, 29vw);
    padding: 13px 14px;
    border-radius: 14px;
    background: rgba(16, 19, 28, 0.56);
    border: 1px solid rgba(226, 232, 240, 0.08);
    backdrop-filter: blur(8px);
    -webkit-backdrop-filter: blur(8px);
    display: flex;
    flex-direction: column;
    gap: 10px;
    opacity: 0.78;
    transition: opacity 0.65s var(--ease), transform 0.65s var(--ease);
  }
  .vignette.fading {
    opacity: 0;
    transform: translateY(-4px);
  }
  .vignette.tl {
    top: 34px;
    left: 34px;
  }
  .vignette.tr {
    top: 34px;
    right: 34px;
  }
  .vignette.bl {
    bottom: 34px;
    left: 34px;
  }
  .vignette.br {
    bottom: 34px;
    right: 34px;
  }

  .vig-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding-bottom: 8px;
    border-bottom: 1px solid rgba(226, 232, 240, 0.07);
  }
  .endpoints {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    flex: 1;
  }
  .ep {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    font-size: 10.5px;
    color: var(--silver);
    min-width: 0;
  }
  .ep span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    max-width: 112px;
  }
  .ep-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    flex: none;
  }

  .wire {
    position: relative;
    flex: 1;
    min-width: 18px;
    height: 1px;
    background: rgba(226, 232, 240, 0.16);
    overflow: hidden;
  }
  .wire .spark {
    position: absolute;
    top: -1px;
    left: -14px;
    width: 14px;
    height: 3px;
    border-radius: 99px;
    background: var(--seal-bright);
    opacity: 0;
  }
  .wire.active .spark {
    animation: zip-fwd 1.6s var(--ease) infinite;
  }
  .wire.active.rev .spark {
    animation: zip-rev 1.6s var(--ease) infinite;
  }
  @keyframes zip-fwd {
    0% {
      left: -14px;
      opacity: 0;
    }
    25% {
      opacity: 1;
    }
    100% {
      left: 100%;
      opacity: 0;
    }
  }
  @keyframes zip-rev {
    0% {
      left: 100%;
      opacity: 0;
    }
    25% {
      opacity: 1;
    }
    100% {
      left: -14px;
      opacity: 0;
    }
  }

  .v-status {
    flex: none;
    height: 19px;
    padding: 0 7px;
    border-radius: 4px;
    display: inline-flex;
    align-items: center;
    font: 600 10px/1 var(--mono);
    border: 1px solid var(--crease-2);
    background: var(--slate);
    color: var(--silver);
  }
  .v-status.working {
    border-color: rgba(56, 189, 248, 0.35);
    background: var(--working-dim);
    color: var(--working);
  }
  .v-status.seal {
    border-color: var(--seal-line);
    background: var(--seal-dim);
    color: var(--seal-bright);
  }
  .v-status.danger {
    border-color: rgba(248, 113, 113, 0.38);
    background: var(--danger-dim);
    color: var(--danger);
  }
  .v-status.live {
    border-color: rgba(52, 211, 153, 0.35);
    background: var(--live-dim);
    color: var(--live);
  }

  .rounds {
    display: flex;
    flex-direction: column;
    gap: 6px;
    min-height: 158px;
  }
  .round {
    max-width: 88%;
    align-self: flex-start;
    padding: 6px 9px;
    border-radius: 8px;
    background: rgba(23, 27, 39, 0.85);
    border: 1px solid rgba(226, 232, 240, 0.08);
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .round.from-b {
    align-self: flex-end;
    background: rgba(31, 37, 54, 0.85);
  }
  .round.is-ping {
    border-color: var(--seal-line);
    background: rgba(245, 158, 11, 0.13);
  }
  .round.is-done {
    border-color: rgba(52, 211, 153, 0.3);
    background: rgba(52, 211, 153, 0.1);
  }
  .round-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 10px;
    color: var(--ash);
  }
  .ping-tag {
    color: var(--seal-bright);
    font-weight: 600;
  }
  .round-text {
    font-size: 12px;
    line-height: 1.35;
    color: var(--paper);
  }

  @media (max-width: 1180px) {
    .vignette {
      width: min(320px, 34vw);
      opacity: 0.55;
    }
  }
  @media (max-width: 900px) {
    .vignette.tr,
    .vignette.bl {
      display: none;
    }
    .vignette {
      width: calc(100vw - 36px);
      max-width: 390px;
      left: 50% !important;
      right: auto !important;
      transform: translateX(-50%);
      opacity: 0.42;
    }
    .vignette.tl {
      top: 18px;
    }
    .vignette.br {
      bottom: 18px;
    }
  }
</style>
