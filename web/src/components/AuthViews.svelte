<script lang="ts">
  import { scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import ParleyLogo from "../lib/ParleyLogo.svelte";
  import { store } from "../lib/mockStore.svelte";

  let inviteName = $state("sami");
</script>

<div class="auth-wrap">
  <div class="auth-card" in:scale={{ start: 0.96, duration: 200, easing: cubicOut }}>
    {#if store.screen === "login"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} />
        <div>
          <h1>Parley</h1>
          <div class="mono sub-host">parley.hamzaalsarakbi.com</div>
        </div>
      </div>
      <button class="btn seal auth-btn" onclick={() => store.go("received")}>Sign in with passkey</button>
      <div class="note">Invite-only. Ask the operator for a passkey reset link if you lost your device.</div>
    {:else if store.screen === "invite"}
      <div class="auth-brand brand">
        <ParleyLogo size={44} />
        <div>
          <h1>Accept invite</h1>
          <div class="mono sub-host">Invited by @hamza</div>
        </div>
      </div>
      <div>
        <div class="rail-label" style="margin-bottom:6px">Choose username</div>
        <input class="field mono" bind:value={inviteName} placeholder="lowercase letters, digits, dashes" />
      </div>
      <button class="btn seal auth-btn" onclick={() => store.go("received")}>Create passkey and join</button>
    {:else}
      <div class="auth-brand brand">
        <ParleyLogo size={44} />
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
    flex: 1;
    display: grid;
    place-items: center;
    padding: 32px 20px;
  }
  .auth-card {
    width: min(410px, 100%);
    padding: 30px 28px;
    border-radius: 16px;
    background: var(--slate);
    border: 1px solid var(--crease-2);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.55);
    display: flex;
    flex-direction: column;
    gap: 18px;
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
  .note {
    font-size: 12.5px;
    color: var(--ash);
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
