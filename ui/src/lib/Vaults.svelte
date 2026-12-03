<script>
  import { api } from "./ipc.js";
  import { vaultState, refreshVault } from "./state.js";

  export let onClose;

  let switchTo = ""; // vault name being switched into
  let switchPw = "";
  let newName = "";
  let newPw = "";
  let newConfirm = "";
  let curPw = "";
  let nextPw = "";
  let nextConfirm = "";
  let error = "";
  let ok = "";
  let busy = false;

  $: others = $vaultState.vaults.filter((v) => v !== $vaultState.current);

  async function run(fn, success) {
    error = ok = "";
    busy = true;
    try {
      await fn();
      ok = success;
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  async function doSwitch() {
    if (!switchTo) { error = "Pick a vault to switch to."; return; }
    await run(async () => {
      await api.vaultUnlock(switchTo, switchPw);
      switchPw = "";
      await refreshVault();
    }, `Switched to ${switchTo}.`);
    if (!error) onClose();
  }

  async function doCreate() {
    if (!newName.trim()) { error = "Name the vault."; return; }
    if (newPw !== newConfirm) { error = "Passwords do not match."; return; }
    await run(async () => {
      await api.vaultCreate(newName.trim(), newPw);
      await refreshVault();
    }, `Created and opened ${newName.trim()}.`);
    if (!error) onClose();
  }

  async function doChangePw() {
    if (nextPw !== nextConfirm) { error = "New passwords do not match."; return; }
    await run(
      () => api.vaultChangePassword(curPw, nextPw),
      "Password changed.",
    );
    curPw = nextPw = nextConfirm = "";
  }
</script>

<div class="backdrop" onclick={onClose}>
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>Vaults</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>

    <div class="body">
      <p class="cur">Current vault: <strong>{$vaultState.current}</strong></p>

      <section>
        <h4>Switch vault</h4>
        {#if others.length}
          <div class="row">
            <select bind:value={switchTo}>
              <option value="" disabled>Choose a vault…</option>
              {#each others as v (v)}<option value={v}>{v}</option>{/each}
            </select>
            <input type="password" placeholder="its password" bind:value={switchPw} />
            <button disabled={busy} onclick={doSwitch}>Switch</button>
          </div>
        {:else}
          <p class="hint">No other vaults yet.</p>
        {/if}
      </section>

      <section>
        <h4>Change password (current vault)</h4>
        <div class="col">
          <input type="password" placeholder="current password" bind:value={curPw} />
          <input type="password" placeholder="new password" bind:value={nextPw} />
          <input type="password" placeholder="confirm new password" bind:value={nextConfirm} />
          <button disabled={busy} onclick={doChangePw}>Change password</button>
        </div>
      </section>

      <section>
        <h4>New vault</h4>
        <div class="col">
          <input type="text" placeholder="vault name" bind:value={newName} />
          <input type="password" placeholder="password" bind:value={newPw} />
          <input type="password" placeholder="confirm password" bind:value={newConfirm} />
          <button disabled={busy} onclick={doCreate}>Create and open</button>
        </div>
      </section>

      {#if error}<div class="err">{error}</div>{/if}
      {#if ok}<div class="ok">{ok}</div>{/if}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 8; display: grid; place-items: center; background: rgba(0, 0, 0, 0.55); }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 12px;
    width: 420px;
    max-height: 86vh;
    overflow-y: auto;
  }
  header {
    display: flex; align-items: center; justify-content: space-between;
    padding: 14px 16px; border-bottom: 1px solid var(--border);
  }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.7; }
  .x:hover { opacity: 1; }
  .body { padding: 14px 16px; display: flex; flex-direction: column; gap: 16px; }
  .cur { margin: 0; font-size: 12px; opacity: 0.8; }
  section { display: flex; flex-direction: column; gap: 8px; }
  h4 { margin: 0; font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; opacity: 0.7; }
  .row { display: flex; gap: 6px; }
  .row select, .row input { flex: 1; min-width: 0; }
  .col { display: flex; flex-direction: column; gap: 8px; }
  input, select {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 8px 9px;
    font: 12px system-ui;
    box-sizing: border-box;
  }
  button {
    background: var(--accent);
    border: 0;
    color: #fff;
    border-radius: 6px;
    padding: 8px 12px;
    cursor: pointer;
    font: 12px system-ui;
    white-space: nowrap;
  }
  button:disabled { opacity: 0.6; cursor: default; }
  .hint { margin: 0; font-size: 12px; opacity: 0.6; }
  .err { color: #ff6b6b; font-size: 12px; }
  .ok { color: #4caf87; font-size: 12px; }
</style>
