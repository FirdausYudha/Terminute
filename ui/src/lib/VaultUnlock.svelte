<script>
  import { api } from "./ipc.js";
  import { refreshVault } from "./state.js";

  export let exists = false;

  let pw = "";
  let confirm = "";
  let error = "";
  let busy = false;

  async function submit() {
    error = "";
    if (!exists) {
      if (pw.length < 1) { error = "Enter a password."; return; }
      if (pw !== confirm) { error = "Passwords do not match."; return; }
    }
    busy = true;
    try {
      if (exists) await api.vaultUnlock(pw);
      else await api.vaultCreate(pw);
      pw = confirm = "";
      await refreshVault();
    } catch (e) {
      error = exists ? "Wrong password." : String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <form class="card" onsubmit={(e) => { e.preventDefault(); submit(); }}>
    <h2>{exists ? "Unlock vault" : "Create your vault"}</h2>
    <p>
      {exists
        ? "Enter your master password."
        : "Pick a master password. It encrypts every saved host — there is no recovery if you lose it."}
    </p>
    <input type="password" placeholder="master password" bind:value={pw} />
    {#if !exists}
      <input type="password" placeholder="confirm password" bind:value={confirm} />
    {/if}
    {#if error}<div class="err">{error}</div>{/if}
    <button type="submit" disabled={busy}>{exists ? "Unlock" : "Create vault"}</button>
  </form>
</div>

<style>
  .wrap { position: fixed; inset: 0; display: grid; place-items: center; z-index: 10; }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 26px 28px;
    width: 320px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .card h2 { margin: 0; }
  .card p { margin: 0 0 6px; opacity: 0.75; font-size: 12px; line-height: 1.45; }
  .card input {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 9px 10px;
    font: 13px system-ui;
  }
  .card button {
    margin-top: 6px;
    background: var(--accent);
    border: 0;
    color: #fff;
    border-radius: 6px;
    padding: 9px;
    cursor: pointer;
    font: 13px system-ui;
  }
  .card button:disabled { opacity: 0.6; cursor: default; }
  .err { color: #ff6b6b; font-size: 12px; }
</style>
