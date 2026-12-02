<script>
  import { api } from "./ipc.js";
  import { groups, refreshHosts } from "./state.js";

  export let host = null; // HostMeta to edit, or null to add
  export let onClose;     // () => void

  const editing = !!host?.id;
  let name = host?.name ?? "";
  let groupId = host?.group_id ?? "";
  let newGroup = "";
  let hostname = host?.host ?? "";
  let port = host?.port ?? 22;
  let user = host?.user ?? "";
  let authKind = host?.auth_kind ?? "password";
  let keyPath = host?.key_path ?? "";
  let secret = ""; // blank = keep existing on edit
  let error = "";
  let busy = false;

  async function save() {
    error = "";
    if (!name.trim() || !hostname.trim() || !user.trim()) {
      error = "Name, host and user are required.";
      return;
    }
    busy = true;
    try {
      let gid = groupId || null;
      if (newGroup.trim()) gid = await api.groupSave({ name: newGroup.trim() });
      const payload = {
        id: host?.id,
        name: name.trim(),
        group_id: gid,
        host: hostname.trim(),
        port: Number(port) || 22,
        user: user.trim(),
        auth: authKind === "key" ? { kind: "key", path: keyPath.trim() } : { kind: "password" },
      };
      if (secret !== "") payload.secret = secret; // omit = keep existing
      await api.hostSave(payload);
      await refreshHosts();
      onClose();
    } catch (e) {
      error = String(e);
    } finally {
      busy = false;
    }
  }
</script>

<div class="backdrop" onclick={onClose}>
  <form class="card" onclick={(e) => e.stopPropagation()} onsubmit={(e) => { e.preventDefault(); save(); }}>
    <h3>{editing ? "Edit host" : "Add host"}</h3>

    <label>Name<input bind:value={name} placeholder="my server" /></label>

    <div class="two">
      <label class="grow">Host / IP<input bind:value={hostname} placeholder="10.0.0.1" /></label>
      <label class="port">Port<input bind:value={port} /></label>
    </div>

    <label>User<input bind:value={user} placeholder="root" /></label>

    <label>Group
      <select bind:value={groupId}>
        <option value="">— none —</option>
        {#each $groups as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
      </select>
    </label>
    <label>…or new group<input bind:value={newGroup} placeholder="(leave blank to skip)" /></label>

    <label>Auth
      <select bind:value={authKind}>
        <option value="password">Password</option>
        <option value="key">Private key</option>
      </select>
    </label>

    {#if authKind === "key"}
      <label>Key path<input bind:value={keyPath} placeholder="C:\\Users\\me\\.ssh\\id_ed25519" /></label>
    {/if}

    <label>
      {authKind === "key" ? "Key passphrase" : "Password"}
      <input type="password" bind:value={secret}
        placeholder={editing ? "•••• (unchanged)" : "optional — stored encrypted"} />
    </label>

    {#if error}<div class="err">{error}</div>{/if}

    <div class="row">
      <button type="button" class="no" onclick={onClose}>Cancel</button>
      <button type="submit" class="ok" disabled={busy}>{editing ? "Save" : "Add"}</button>
    </div>
  </form>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 8; display: grid; place-items: center; background: rgba(0, 0, 0, 0.55); }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 12px;
    padding: 20px 22px;
    width: 360px;
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 90vh;
    overflow-y: auto;
  }
  .card h3 { margin: 0 0 4px; }
  label { display: flex; flex-direction: column; gap: 4px; font-size: 11px; opacity: 0.85; }
  input, select {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 8px 9px;
    font: 13px system-ui;
  }
  .two { display: flex; gap: 10px; }
  .grow { flex: 1; }
  .port { width: 72px; }
  .row { display: flex; gap: 8px; justify-content: flex-end; margin-top: 6px; }
  .row button { border: 0; border-radius: 6px; padding: 8px 16px; cursor: pointer; font: 13px system-ui; }
  .ok { background: var(--accent); color: #fff; }
  .ok:disabled { opacity: 0.6; cursor: default; }
  .no { background: #2a2a36; color: var(--fg); }
  .err { color: #ff6b6b; font-size: 12px; }
</style>
