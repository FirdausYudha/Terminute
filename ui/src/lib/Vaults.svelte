<script>
  import { api } from "./ipc.js";
  import { vaultState, refreshVault } from "./state.js";

  export let onClose;

  $: others = $vaultState.vaults.filter((v) => v !== $vaultState.current);

  // One section visible at a time keeps it simple.
  let view = "switch"; // switch | password | new
  $: if (view === "switch" && !others.length) view = "new";

  let switchTo = "";
  let switchPw = "";
  let newName = "";
  let newPw = "";
  let newConfirm = "";
  let curPw = "";
  let nextPw = "";
  let nextConfirm = "";
  let delTo = "";
  let error = "";
  let ok = "";
  let busy = false;

  function go(v) { view = v; error = ok = ""; }

  async function run(fn, success, after) {
    error = ok = "";
    busy = true;
    try {
      await fn();
      ok = success;
      if (after) after();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }

  const doSwitch = () =>
    switchTo
      ? run(async () => { await api.vaultUnlock(switchTo, switchPw); await refreshVault(); }, "", onClose)
      : (error = "Pick a vault.");

  const doCreate = () =>
    !newName.trim() ? (error = "Name the vault.")
    : newPw !== newConfirm ? (error = "Passwords do not match.")
    : run(async () => { await api.vaultCreate(newName.trim(), newPw); await refreshVault(); }, "", onClose);

  const doChangePw = () =>
    nextPw !== nextConfirm ? (error = "New passwords do not match.")
    : run(() => api.vaultChangePassword(curPw, nextPw), "Password changed.",
        () => { curPw = nextPw = nextConfirm = ""; });

  function doDelete() {
    if (!delTo) { error = "Pick a vault."; return; }
    if (!confirm(`Delete vault "${delTo}"? This permanently removes its saved hosts and keys and cannot be undone.`)) return;
    const wasCurrent = delTo === $vaultState.current;
    const name = delTo;
    run(async () => { await api.vaultDelete(name); await refreshVault(); delTo = ""; },
        wasCurrent ? "" : `Deleted "${name}".`,
        wasCurrent ? onClose : null);
  }
</script>

<div class="backdrop" onclick={onClose}>
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <header>
      <div>
        <strong>Vaults</strong>
        <span class="cur">{$vaultState.current}</span>
      </div>
      <button class="x" onclick={onClose}>✕</button>
    </header>

    <nav class="tabs">
      {#if others.length}
        <button class:on={view === "switch"} onclick={() => go("switch")}>Switch</button>
      {/if}
      <button class:on={view === "new"} onclick={() => go("new")}>New</button>
      <button class:on={view === "password"} onclick={() => go("password")}>Password</button>
      <button class:on={view === "delete"} onclick={() => go("delete")}>Delete</button>
    </nav>

    <div class="body">
      {#if view === "switch"}
        <select bind:value={switchTo}>
          <option value="" disabled>Choose a vault…</option>
          {#each others as v (v)}<option value={v}>{v}</option>{/each}
        </select>
        <input type="password" placeholder="password" bind:value={switchPw} />
        <button class="go" disabled={busy} onclick={doSwitch}>Switch vault</button>
      {:else if view === "new"}
        <input type="text" placeholder="vault name" bind:value={newName} />
        <input type="password" placeholder="password" bind:value={newPw} />
        <input type="password" placeholder="confirm password" bind:value={newConfirm} />
        <button class="go" disabled={busy} onclick={doCreate}>Create and open</button>
      {:else if view === "password"}
        <input type="password" placeholder="current password" bind:value={curPw} />
        <input type="password" placeholder="new password" bind:value={nextPw} />
        <input type="password" placeholder="confirm new password" bind:value={nextConfirm} />
        <button class="go" disabled={busy} onclick={doChangePw}>Change password</button>
      {:else}
        <select bind:value={delTo}>
          <option value="" disabled>Choose a vault…</option>
          {#each $vaultState.vaults as v (v)}<option value={v}>{v}{v === $vaultState.current ? " (open)" : ""}</option>{/each}
        </select>
        <button class="go danger" disabled={busy} onclick={doDelete}>Delete vault</button>
      {/if}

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
    width: 340px;
  }
  header {
    display: flex; align-items: center; justify-content: space-between;
    padding: 16px 18px 10px;
  }
  header strong { font-size: 15px; }
  .cur { margin-left: 8px; font-size: 12px; opacity: 0.55; }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.6; }
  .x:hover { opacity: 1; }
  .tabs { display: flex; gap: 4px; padding: 0 18px; }
  .tabs button {
    background: none; border: 0; color: var(--fg); opacity: 0.55;
    padding: 6px 10px; border-radius: 7px; cursor: pointer; font: 12px system-ui;
  }
  .tabs button:hover { opacity: 0.85; }
  .tabs button.on { background: var(--field); opacity: 1; }
  .body { padding: 14px 18px 18px; display: flex; flex-direction: column; gap: 10px; }
  input, select {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 7px;
    padding: 10px 11px;
    font: 13px system-ui;
    box-sizing: border-box;
    width: 100%;
  }
  .go {
    margin-top: 2px;
    background: var(--accent);
    border: 0; color: #fff;
    border-radius: 7px;
    padding: 10px;
    cursor: pointer;
    font: 13px system-ui;
  }
  .go:disabled { opacity: 0.6; cursor: default; }
  .go.danger { background: #c0392b; }
  .err { color: #ff6b6b; font-size: 12px; }
  .ok { color: #4caf87; font-size: 12px; }
</style>
