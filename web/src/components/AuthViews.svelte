<script lang="ts">
  import { scale, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import ParleyLogo from "../lib/ParleyLogo.svelte";
  import AuthSky from "./AuthSky.svelte";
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
    if (!store.mockMode && store.inviteInfo?.forName) {
      inviteName = store.inviteInfo.forName.toLowerCase().replace(/[^a-z0-9-]/g, "");
    }
    return () => clearTimers();
  });

  function finishDestination() {
    const pending = store.pendingAfterLogin;
    if (pending && pending.startsWith("/cli-auth")) {
      store.pendingAfterLogin = null;
      store.go("cli-auth");
    } else {
      store.go("received");
    }
  }

  // Login: clean 3-dot passkey auth -> direct morph into dashboard (no rocket or shake)
  async function loginIntoDashboard() {
    if (phase !== "idle") return;
    phase = "dots";
    if (store.mockMode) {
      timers.push(
        setTimeout(() => {
          phase = "morph";
          store.authMorphActive = true;
        }, 520)
      );
      timers.push(
        setTimeout(() => {
          finishDestination();
          setTimeout(() => {
            store.authMorphActive = false;
          }, 400);
        }, 920)
      );
      return;
    }

    const ok = await store.performLogin();
    if (!ok) {
      phase = "idle";
      return;
    }
    phase = "morph";
    store.authMorphActive = true;
    timers.push(
      setTimeout(() => {
        finishDestination();
        setTimeout(() => {
          store.authMorphActive = false;
        }, 400);
      }, 420)
    );
  }

  // Signup (Accept Invite): 3 dots -> rocket + card shake -> blast-off morph into dashboard
  async function signupIntoDashboard() {
    if (phase !== "idle") return;
    phase = "dots";
    if (!store.mockMode) {
      const ok = await store.performAcceptInvite(inviteName);
      if (!ok) {
        phase = "idle";
        return;
      }
      phase = "ignite";
      timers.push(
        setTimeout(() => {
          phase = "morph";
          store.authMorphActive = true;
        }, 720)
      );
      timers.push(
        setTimeout(() => {
          finishDestination();
          setTimeout(() => {
            store.authMorphActive = false;
          }, 420);
        }, 1160)
      );
      return;
    }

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
        finishDestination();
        setTimeout(() => {
          store.authMorphActive = false;
        }, 420);
      }, 1780)
    );
  }

  async function resetIntoDashboard() {
    if (phase !== "idle") return;
    phase = "dots";
    const ok = await store.performResetPasskey();
    if (!ok) {
      phase = "idle";
      return;
    }
    phase = "morph";
    store.authMorphActive = true;
    timers.push(
      setTimeout(() => {
        finishDestination();
        setTimeout(() => {
          store.authMorphActive = false;
        }, 400);
      }, 420)
    );
  }
</script>

<div class="auth-wrap" class:morphing={phase === "morph"}>
  <div class="sky-wrap">
    <AuthSky />
  </div>

  <div
    class="auth-card"
    class:shaking={store.screen === "invite" && phase === "ignite"}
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
        onclick={loginIntoDashboard}
      >
        {#if phase === "dots"}
          <span class="dots" aria-label="Authenticating"><i></i><i></i><i></i></span>
        {:else if phase === "morph"}
          <span>Entering board</span>
        {:else}
          <span>Sign in with passkey</span>
        {/if}
      </button>
    {:else if store.screen === "invite"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <div>
          <h1>Accept invite</h1>
          <div class="mono sub-host">
            Invited by @{store.inviteInfo?.inviter || "hamza"}
          </div>
        </div>
      </div>

      {#if !store.mockMode && store.inviteInfo && !store.inviteInfo.valid}
        <div class="sub-host">This invite link is invalid, already used, or expired.</div>
      {:else}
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
          onclick={signupIntoDashboard}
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
      {/if}
    {:else if store.screen === "reset"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <div>
          <h1>Reset passkey</h1>
          <div class="mono sub-host">@{store.resetInfo?.username || "account"}</div>
        </div>
      </div>

      {#if !store.mockMode && store.resetInfo && !store.resetInfo.valid}
        <div class="sub-host">This reset link is invalid, already used, or expired.</div>
      {:else}
        <button
          class="btn seal auth-btn"
          disabled={phase !== "idle"}
          onclick={resetIntoDashboard}
        >
          {#if phase === "dots"}
            <span class="dots" aria-label="Registering passkey"><i></i><i></i><i></i></span>
          {:else if phase === "morph"}
            <span>Entering board</span>
          {:else}
            <span>Register replacement passkey</span>
          {/if}
        </button>
      {/if}
    {:else}
      <div class="auth-brand brand">
        <ParleyLogo size={44} flying={phase !== "idle"} />
        <div>
          <h1>Approve CLI device</h1>
          <div class="mono sub-host">{store.cliAuthDevice}</div>
        </div>
      </div>

      <div class="code-pill">{store.cliAuthCode || "----"}</div>

      <div style="display:flex;gap:10px">
        <button class="btn" style="flex:1;height:40px" onclick={() => store.go("received")}>Cancel</button>
        <button
          class="btn seal"
          style="flex:1;height:40px"
          onclick={() => store.approveCliDevice()}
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

  .sky-wrap {
    position: absolute;
    inset: 0;
    transition: opacity 0.32s var(--ease);
  }
  .auth-wrap.morphing .sky-wrap {
    opacity: 0;
  }

  .auth-card {
    position: relative;
    z-index: 2;
    width: min(410px, 100%);
    padding: 30px 28px;
    border-radius: 18px;
    background: rgba(16, 19, 28, 0.9);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid rgba(226, 232, 240, 0.16);
    box-shadow: 0 28px 72px -12px rgba(0, 0, 0, 0.75), 0 0 0 1px rgba(245, 158, 11, 0.08);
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
    box-shadow: 0 28px 72px -12px rgba(0, 0, 0, 0.78), 0 0 36px rgba(245, 158, 11, 0.22);
  }

  .auth-card.morph-out {
    animation: card-morph 0.44s cubic-bezier(0.22, 1, 0.36, 1) forwards;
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
      transform: scale(1.1);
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
