<script>
  import { api } from "./ipc.js";
  import { refreshVault } from "./state.js";

  export let vaults = []; // existing vault names

  // Follow the vault list (which loads async): show "pick" whenever vaults
  // exist, "create" only when there are genuinely none. `chosen` lets the user
  // override (e.g. open the create form while vaults exist).
  let chosen = null;
  $: mode = chosen ?? (vaults.length ? "pick" : "create");
  let selected = "";
  $: if (!selected && vaults.length) selected = vaults[0];
  let name = "";
  let pw = "";
  let confirm = "";
  let error = "";
  let busy = false;

  async function unlock() {
    error = "";
    if (!selected) { error = "Pick a vault."; return; }
    busy = true;
    try {
      await api.vaultUnlock(selected, pw);
      pw = "";
      await refreshVault();
    } catch (e) {
      error = "Wrong password.";
    } finally {
      busy = false;
    }
  }

  async function create() {
    error = "";
    if (!name.trim()) { error = "Name the vault."; return; }
    if (pw.length < 1) { error = "Enter a password."; return; }
    if (pw !== confirm) { error = "Passwords do not match."; return; }
    busy = true;
    try {
      await api.vaultCreate(name.trim(), pw);
      name = pw = confirm = "";
      await refreshVault();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="wrap">
  <div class="card">
    {#if mode === "pick"}
      <h2>Unlock vault</h2>
      {#if vaults.length > 1}
        <div class="vaults">
          {#each vaults as v (v)}
            <button
              class="vault"
              class:active={v === selected}
              onclick={() => { selected = v; error = ""; }}
            >{v}</button>
          {/each}
        </div>
      {/if}
      <p>Enter the master password for <strong>{selected}</strong>.</p>
      <form onsubmit={(e) => { e.preventDefault(); unlock(); }}>
        <input type="password" placeholder="master password" bind:value={pw} />
        {#if error}<div class="err">{error}</div>{/if}
        <button type="submit" class="go" disabled={busy}>Unlock</button>
      </form>
      <button class="link" onclick={() => { chosen = "create"; error = ""; }}>+ New vault</button>
    {:else}
      <h2>Create a vault</h2>
      <p>Pick a name and a master password. It encrypts every saved host, and there is no recovery if you lose it.</p>
      <form onsubmit={(e) => { e.preventDefault(); create(); }}>
        <input type="text" placeholder="vault name (e.g. work)" bind:value={name} />
        <input type="password" placeholder="master password" bind:value={pw} />
        <input type="password" placeholder="confirm password" bind:value={confirm} />
        {#if error}<div class="err">{error}</div>{/if}
        <button type="submit" class="go" disabled={busy}>Create vault</button>
      </form>
      {#if vaults.length}
        <button class="link" onclick={() => { chosen = "pick"; error = ""; }}>Back to unlock</button>
      {/if}
    {/if}
  </div>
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
  form { display: flex; flex-direction: column; gap: 10px; }
  .vaults { display: flex; flex-wrap: wrap; gap: 6px; }
  .vault {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 6px 11px;
    cursor: pointer;
    font: 12px system-ui;
  }
  .vault.active { background: var(--accent); border-color: transparent; color: #fff; }
  .card input {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 9px 10px;
    font: 13px system-ui;
  }
  .go {
    margin-top: 2px;
    background: var(--accent);
    border: 0;
    color: #fff;
    border-radius: 6px;
    padding: 9px;
    cursor: pointer;
    font: 13px system-ui;
  }
  .go:disabled { opacity: 0.6; cursor: default; }
  .link {
    background: none;
    border: 0;
    color: var(--accent);
    cursor: pointer;
    font: 12px system-ui;
    padding: 2px;
    align-self: flex-start;
  }
  .err { color: #ff6b6b; font-size: 12px; }
</style>
