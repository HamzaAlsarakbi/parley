<script lang="ts">
  import { scale, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import ParleyLogo from "../lib/ParleyLogo.svelte";
  import { store } from "../lib/mockStore.svelte";

  type LaunchPhase = "idle" | "dots" | "ignite" | "morph";

  let inviteName = $state("sami");
  let phase = $state<LaunchPhase>("idle");
  let timers: ReturnType<typeof setTimeout>[] = [];

  function clearTimers() {
    timers.forEach((t) => clearTimeout(t));
    timers = [];
  }

  $effect(() => {
    void store.screen;
    clearTimers();
    phase = "idle";
    return () => clearTimers();
  });

  function launchIntoDashboard() {
    if (phase !== "idle") return;
    phase = "dots";
    timers.push(
      setTimeout(() => {
        phase = "ignite";
      }, 620)
    );
    timers.push(
      setTimeout(() => {
        phase = "morph";
        store.authMorphActive = true;
      }, 1340)
    );
    timers.push(
      setTimeout(() => {
        store.go("received");
        setTimeout(() => {
          store.authMorphActive = false;
        }, 420);
      }, 1780)
    );
  }
</script>

<div class="auth-wrap" class:morphing={phase === "morph"}>
  <!-- Looped atmospheric Parley dispatch-sky background -->
  <div class="sky-layer" aria-hidden="true">
    <span class="orb orb-gold"></span>
    <span class="orb orb-silver"></span>
    <span class="orb orb-deep"></span>

    <svg class="flight-grid" viewBox="0 0 1600 900" preserveAspectRatio="xMidYMid slice">
      <defs>
        <linearGradient id="arc-gold" x1="0%" y1="0%" x2="100%" y2="0%">
          <stop offset="0%" stop-color="#f59e0b" stop-opacity="0" />
          <stop offset="50%" stop-color="#fbbf24" stop-opacity="0.7" />
          <stop offset="100%" stop-color="#f59e0b" stop-opacity="0" />
        </linearGradient>
        <linearGradient id="arc-silver" x1="0%" y1="0%" x2="100%" y2="0%">
          <stop offset="0%" stop-color="#e2e8f0" stop-opacity="0" />
          <stop offset="50%" stop-color="#cbd5e1" stop-opacity="0.45" />
          <stop offset="100%" stop-color="#e2e8f0" stop-opacity="0" />
        </linearGradient>
      </defs>

      <!-- Subtle dashed flight paths across the sky -->
      <path class="route-base" d="M -80 680 Q 420 260 880 430 T 1680 180" />
      <path class="route-base" d="M -60 220 Q 460 540 960 320 T 1660 660" />
      <path class="route-base" d="M 140 940 Q 640 480 1120 560 T 1680 340" />

      <!-- Looped traveling courier pulses -->
      <path class="route-pulse p1" d="M -80 680 Q 420 260 880 430 T 1680 180" stroke="url(#arc-gold)" />
      <path class="route-pulse p2" d="M -60 220 Q 460 540 960 320 T 1660 660" stroke="url(#arc-silver)" />
      <path class="route-pulse p3" d="M 140 940 Q 640 480 1120 560 T 1680 340" stroke="url(#arc-gold)" />

      <!-- Quiet peer node anchors -->
      <circle class="sky-node n1" cx="280" cy="480" r="3" />
      <circle class="sky-node n2" cx="880" cy="430" r="3.5" />
      <circle class="sky-node n3" cx="1260" cy="310" r="3" />
      <circle class="sky-node n4" cx="510" cy="390" r="2.5" />
      <circle class="sky-node n5" cx="1120" cy="560" r="3" />

      <!-- Drifting origami paper flecks -->
      <polygon class="fleck f1" points="0,0 16,6 6,14" />
      <polygon class="fleck f2" points="0,0 12,5 4,11" />
      <polygon class="fleck f3" points="0,0 14,4 5,12" />
    </svg>
  </div>

  <!-- Auth card that shakes on ignition and morphs into the dashboard -->
  <div
    class="auth-card"
    class:shaking={phase === "ignite"}
    class:morph-out={phase === "morph"}
    in:scale={{ start: 0.96, duration: 220, easing: cubicOut }}
  >
    {#if store.screen === "login"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <h1>Parley</h1>
      </div>

      <button
        class="btn seal auth-btn"
        disabled={phase !== "idle"}
        onclick={launchIntoDashboard}
      >
        {#if phase === "dots"}
          <span class="dots" aria-label="Authenticating"><i></i><i></i><i></i></span>
        {:else if phase === "ignite"}
          <span>Launching workspace</span>
        {:else if phase === "morph"}
          <span>Entering board</span>
        {:else}
          <span>Sign in with passkey</span>
        {/if}
      </button>

      {#if phase === "ignite" || phase === "morph"}
        <div class="rocket-bay" class:blast={phase === "morph"} in:fly={{ y: 12, duration: 180 }}>
          <svg class="rocket-svg" viewBox="0 0 64 64" aria-hidden="true">
            <path class="flame-outer" d="M32 45 C26 51 28 59 32 63 C36 59 38 51 32 45 Z" fill="#f59e0b" />
            <path class="flame-inner" d="M32 46 C29 50 30 55 32 58 C34 55 35 50 32 46 Z" fill="#fef08a" />
            <path d="M23 36 L16 44 L24 43 Z" fill="#cbd5e1" />
            <path d="M41 36 L48 44 L40 43 Z" fill="#cbd5e1" />
            <path d="M32 8 C25 16 23 27 24 42 L40 42 C41 27 39 16 32 8 Z" fill="#f4f6fa" />
            <circle cx="32" cy="25" r="4.5" fill="#090b10" stroke="#f59e0b" stroke-width="2" />
            <rect x="27" y="42" width="10" height="3.5" rx="1.5" fill="#94a3b8" />
          </svg>
        </div>
      {/if}
    {:else if store.screen === "invite"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <div>
          <h1>Accept invite</h1>
          <div class="mono sub-host">Invited by @hamza</div>
        </div>
      </div>

      <div>
        <div class="rail-label" style="margin-bottom:6px">Choose username</div>
        <input
          class="field mono"
          disabled={phase !== "idle"}
          bind:value={inviteName}
          placeholder="lowercase letters, digits, dashes"
        />
      </div>

      <button
        class="btn seal auth-btn"
        disabled={phase !== "idle"}
        onclick={launchIntoDashboard}
      >
        {#if phase === "dots"}
          <span class="dots" aria-label="Creating passkey"><i></i><i></i><i></i></span>
        {:else if phase === "ignite"}
          <span>Launching workspace</span>
        {:else if phase === "morph"}
          <span>Entering board</span>
        {:else}
          <span>Create passkey and join</span>
        {/if}
      </button>

      {#if phase === "ignite" || phase === "morph"}
        <div class="rocket-bay" class:blast={phase === "morph"} in:fly={{ y: 12, duration: 180 }}>
          <svg class="rocket-svg" viewBox="0 0 64 64" aria-hidden="true">
            <path class="flame-outer" d="M32 45 C26 51 28 59 32 63 C36 59 38 51 32 45 Z" fill="#f59e0b" />
            <path class="flame-inner" d="M32 46 C29 50 30 55 32 58 C34 55 35 50 32 46 Z" fill="#fef08a" />
            <path d="M23 36 L16 44 L24 43 Z" fill="#cbd5e1" />
            <path d="M41 36 L48 44 L40 43 Z" fill="#cbd5e1" />
            <path d="M32 8 C25 16 23 27 24 42 L40 42 C41 27 39 16 32 8 Z" fill="#f4f6fa" />
            <circle cx="32" cy="25" r="4.5" fill="#090b10" stroke="#f59e0b" stroke-width="2" />
            <rect x="27" y="42" width="10" height="3.5" rx="1.5" fill="#94a3b8" />
          </svg>
        </div>
      {/if}
    {:else}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <div>
          <h1>Approve CLI device</h1>
          <div class="mono sub-host">parley on hamza-arch</div>
        </div>
      </div>

      <div class="code-pill">K7P4-M9X2</div>

      <div style="display:flex;gap:10px">
        <button class="btn" style="flex:1;height:40px" onclick={() => store.go("received")}>Cancel</button>
        <button
          class="btn seal"
          style="flex:1;height:40px"
          onclick={() => {
            store.toast("Device approved. Return to your terminal.");
            store.go("received");
          }}
        >
          Allow device
        </button>
      </div>
    {/if}
  </div>
</div>

<style>
  .auth-wrap {
    position: relative;
    flex: 1;
    display: grid;
    place-items: center;
    padding: 32px 20px;
    overflow: hidden;
    background: var(--obsidian);
  }

  /* Looped Parley dispatch-sky background */
  .sky-layer {
    position: absolute;
    inset: 0;
    pointer-events: none;
    overflow: hidden;
    transition: opacity 0.35s var(--ease);
  }
  .auth-wrap.morphing .sky-layer {
    opacity: 0;
  }

  .orb {
    position: absolute;
    border-radius: 50%;
    filter: blur(88px);
    will-change: transform, opacity;
  }
  .orb-gold {
    width: min(560px, 80vw);
    height: min(560px, 80vw);
    left: -120px;
    top: -140px;
    background: radial-gradient(circle, rgba(245, 158, 11, 0.24), rgba(245, 158, 11, 0.05) 55%, transparent 72%);
    animation: orb-drift-a 16s ease-in-out infinite alternate;
  }
  .orb-silver {
    width: min(520px, 75vw);
    height: min(520px, 75vw);
    right: -130px;
    bottom: -150px;
    background: radial-gradient(circle, rgba(148, 163, 184, 0.2), rgba(56, 189, 248, 0.08) 52%, transparent 72%);
    animation: orb-drift-b 20s ease-in-out infinite alternate;
  }
  .orb-deep {
    width: 420px;
    height: 420px;
    left: 50%;
    top: 50%;
    margin: -210px 0 0 -210px;
    background: radial-gradient(circle, rgba(245, 158, 11, 0.12), transparent 68%);
    animation: orb-breathe 8s ease-in-out infinite alternate;
  }

  .flight-grid {
    position: absolute;
    inset: 0;
    width: 100%;
    height: 100%;
  }
  .route-base {
    fill: none;
    stroke: rgba(226, 232, 240, 0.07);
    stroke-width: 1.25;
    stroke-dasharray: 4 10;
  }
  .route-pulse {
    fill: none;
    stroke-width: 2;
    stroke-linecap: round;
    stroke-dasharray: 160 1840;
    animation: glide-route 11s linear infinite;
  }
  .route-pulse.p2 {
    stroke-dasharray: 130 1870;
    animation-duration: 14s;
    animation-delay: -5s;
  }
  .route-pulse.p3 {
    stroke-dasharray: 110 1890;
    animation-duration: 12.5s;
    animation-delay: -8s;
  }
  .sky-node {
    fill: rgba(251, 191, 36, 0.45);
    animation: node-twinkle 4.5s ease-in-out infinite alternate;
  }
  .sky-node.n2 {
    animation-delay: -1.4s;
  }
  .sky-node.n3 {
    animation-delay: -2.8s;
  }
  .sky-node.n4 {
    fill: rgba(226, 232, 240, 0.35);
    animation-delay: -0.7s;
  }
  .sky-node.n5 {
    animation-delay: -3.2s;
  }

  .fleck {
    fill: rgba(244, 246, 250, 0.14);
    animation: fleck-drift 18s linear infinite;
  }
  .fleck.f1 {
    transform: translate(180px, 640px);
  }
  .fleck.f2 {
    fill: rgba(251, 191, 36, 0.22);
    animation-duration: 22s;
    animation-delay: -7s;
  }
  .fleck.f3 {
    animation-duration: 15s;
    animation-delay: -11s;
  }

  @keyframes orb-drift-a {
    from {
      transform: translate3d(0, 0, 0) scale(1);
      opacity: 0.72;
    }
    to {
      transform: translate3d(90px, 55px, 0) scale(1.16);
      opacity: 1;
    }
  }
  @keyframes orb-drift-b {
    from {
      transform: translate3d(0, 0, 0) scale(1);
      opacity: 0.65;
    }
    to {
      transform: translate3d(-80px, -60px, 0) scale(1.2);
      opacity: 0.96;
    }
  }
  @keyframes orb-breathe {
    from {
      transform: scale(0.92);
      opacity: 0.6;
    }
    to {
      transform: scale(1.14);
      opacity: 1;
    }
  }
  @keyframes glide-route {
    from {
      stroke-dashoffset: 2000;
    }
    to {
      stroke-dashoffset: 0;
    }
  }
  @keyframes node-twinkle {
    from {
      opacity: 0.25;
      transform: scale(0.85);
    }
    to {
      opacity: 0.9;
      transform: scale(1.2);
    }
  }
  @keyframes fleck-drift {
    0% {
      transform: translate(120px, 760px) rotate(0deg);
      opacity: 0;
    }
    12% {
      opacity: 0.4;
    }
    88% {
      opacity: 0.35;
    }
    100% {
      transform: translate(1460px, 120px) rotate(140deg);
      opacity: 0;
    }
  }

  /* Auth card + top gold highlight + ignition shake + dashboard morph */
  .auth-card {
    position: relative;
    z-index: 2;
    width: min(410px, 100%);
    padding: 30px 28px;
    border-radius: 18px;
    background: rgba(16, 19, 28, 0.86);
    backdrop-filter: blur(18px);
    -webkit-backdrop-filter: blur(18px);
    border: 1px solid rgba(226, 232, 240, 0.14);
    box-shadow: 0 28px 72px -12px rgba(0, 0, 0, 0.7), 0 0 0 1px rgba(245, 158, 11, 0.08);
    display: flex;
    flex-direction: column;
    gap: 18px;
    overflow: hidden;
    will-change: transform, opacity, border-radius;
  }
  .auth-card::before {
    content: "";
    position: absolute;
    inset: 0 18% auto;
    height: 1px;
    background: linear-gradient(90deg, transparent, rgba(251, 191, 36, 0.85), transparent);
    opacity: 0.8;
    pointer-events: none;
  }

  .auth-card.shaking {
    animation: card-rumble 0.14s linear infinite;
    border-color: var(--seal-line);
    box-shadow: 0 28px 72px -12px rgba(0, 0, 0, 0.75), 0 0 36px rgba(245, 158, 11, 0.22);
  }

  .auth-card.morph-out {
    animation: card-morph 0.46s cubic-bezier(0.22, 1, 0.36, 1) forwards;
  }

  @keyframes card-rumble {
    0% {
      transform: translate(0, 0) rotate(0deg);
    }
    25% {
      transform: translate(-3px, 1.5px) rotate(-0.45deg);
    }
    50% {
      transform: translate(3px, -1.5px) rotate(0.45deg);
    }
    75% {
      transform: translate(-2px, -1px) rotate(-0.3deg);
    }
    100% {
      transform: translate(2px, 1px) rotate(0.3deg);
    }
  }

  @keyframes card-morph {
    0% {
      transform: scale(1);
      border-radius: 18px;
      opacity: 1;
    }
    45% {
      transform: scale(1.12);
      border-radius: 12px;
      opacity: 0.92;
    }
    100% {
      transform: scale(2.8);
      border-radius: 0px;
      opacity: 0;
    }
  }

  .auth-brand {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .auth-brand h1 {
    margin: 0;
    font: 600 22px/1.1 var(--sans);
    letter-spacing: -0.025em;
  }
  .sub-host {
    font-size: 12px;
    color: var(--ash);
    margin-top: 3px;
  }
  .auth-btn {
    height: 44px;
    font-size: 14px;
  }

  /* 3-dot authenticating indicator */
  .dots {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }
  .dots i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: var(--seal-ink);
    animation: dot-bounce 0.56s ease-in-out infinite;
  }
  .dots i:nth-child(2) {
    animation-delay: 0.11s;
  }
  .dots i:nth-child(3) {
    animation-delay: 0.22s;
  }
  @keyframes dot-bounce {
    0%,
    100% {
      transform: translateY(0) scale(0.85);
      opacity: 0.55;
    }
    50% {
      transform: translateY(-5px) scale(1.1);
      opacity: 1;
    }
  }

  /* Rocket bay under button */
  .rocket-bay {
    display: grid;
    place-items: center;
    height: 54px;
    margin-top: -4px;
  }
  .rocket-svg {
    width: 48px;
    height: 48px;
    animation: rocket-vibe 0.1s linear infinite;
    filter: drop-shadow(0 6px 16px rgba(245, 158, 11, 0.45));
  }
  .rocket-bay.blast .rocket-svg {
    animation: rocket-launch 0.42s cubic-bezier(0.32, 0, 0.67, 0) forwards;
  }
  .flame-outer {
    transform-origin: 32px 45px;
    animation: flame-flicker 0.09s linear infinite alternate;
  }
  .flame-inner {
    transform-origin: 32px 46px;
    animation: flame-flicker 0.07s linear infinite alternate-reverse;
  }

  @keyframes rocket-vibe {
    0%,
    100% {
      transform: translate(0, 0);
    }
    50% {
      transform: translate(1.2px, -1.2px);
    }
  }
  @keyframes rocket-launch {
    0% {
      transform: translateY(0) scale(1);
      opacity: 1;
    }
    100% {
      transform: translateY(-220px) scale(1.3);
      opacity: 0;
    }
  }
  @keyframes flame-flicker {
    from {
      transform: scaleY(0.82) scaleX(0.92);
    }
    to {
      transform: scaleY(1.25) scaleX(1.08);
    }
  }

  .code-pill {
    padding: 16px;
    border-radius: 10px;
    background: var(--well);
    border: 1px solid var(--seal-line);
    text-align: center;
    font: 600 28px/1 var(--mono);
    letter-spacing: 0.18em;
    color: var(--seal-bright);
  }
</style>
