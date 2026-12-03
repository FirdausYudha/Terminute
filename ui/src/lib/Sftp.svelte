<script>
  import { onMount, onDestroy } from "svelte";
  import { api } from "./ipc.js";

  export let host;      // HostMeta
  export let onClose;   // () => void

  let sftpId = null;
  let cwd = "/";
  let entries = [];
  let loading = true;
  let error = "";

  const join = (dir, name) => (dir === "/" ? "/" + name : dir.replace(/\/$/, "") + "/" + name);
  function parent(dir) {
    const p = dir.replace(/\/$/, "");
    const i = p.lastIndexOf("/");
    return i <= 0 ? "/" : p.slice(0, i);
  }

  async function go(path) {
    loading = true;
    error = "";
    try {
      entries = await api.sftpList(sftpId, path);
      cwd = path;
    } catch (e) {
      error = String(e);
    } finally {
      loading = false;
    }
  }

  const refresh = () => go(cwd);

  async function open(e) {
    if (e.is_dir) go(join(cwd, e.name));
  }

  async function download(e) {
    try { await api.sftpDownload(sftpId, join(cwd, e.name)); }
    catch (err) { error = String(err); }
  }

  async function upload() {
    try {
      const name = await api.sftpUpload(sftpId, cwd);
      if (name) await refresh();
    } catch (e) { error = String(e); }
  }

  async function mkdir() {
    const name = prompt("New folder name:");
    if (!name) return;
    try { await api.sftpMkdir(sftpId, join(cwd, name)); await refresh(); }
    catch (e) { error = String(e); }
  }

  async function rename(e) {
    const name = prompt(`Rename "${e.name}" to:`, e.name);
    if (!name || name === e.name) return;
    try { await api.sftpRename(sftpId, join(cwd, e.name), join(cwd, name)); await refresh(); }
    catch (err) { error = String(err); }
  }

  async function del(e) {
    if (!confirm(`Delete ${e.is_dir ? "folder" : "file"} "${e.name}"?`)) return;
    try { await api.sftpDelete(sftpId, join(cwd, e.name), e.is_dir); await refresh(); }
    catch (err) { error = String(err); }
  }

  const fmtSize = (n) => {
    if (n < 1024) return `${n} B`;
    const u = ["KB", "MB", "GB", "TB"];
    let v = n / 1024, i = 0;
    while (v >= 1024 && i < u.length - 1) { v /= 1024; i++; }
    return `${v.toFixed(1)} ${u[i]}`;
  };

  onMount(async () => {
    try {
      sftpId = await api.sftpOpen(host.id);
      const home = await api.sftpRealpath(sftpId, ".").catch(() => "/");
      await go(home || "/");
    } catch (e) {
      error = String(e);
      loading = false;
    }
  });

  onDestroy(() => { if (sftpId) api.sftpClose(sftpId).catch(() => {}); });
</script>

<div class="backdrop" onclick={onClose}>
  <div class="card" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>SFTP - {host.name}</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>

    <div class="bar">
      <button class="ghost" title="Up" disabled={cwd === "/"} onclick={() => go(parent(cwd))}>↑</button>
      <span class="path" title={cwd}>{cwd}</span>
      <button class="ghost" onclick={refresh} title="Refresh">⟳</button>
      <button class="ghost" onclick={mkdir}>New folder</button>
      <button class="primary" onclick={upload}>Upload…</button>
    </div>

    {#if error}<p class="err" onclick={() => (error = "")}>{error} ✕</p>{/if}

    <div class="list">
      {#if loading}
        <div class="muted">Loading…</div>
      {:else}
        {#each entries as e (e.name)}
          <div class="row" class:dir={e.is_dir} ondblclick={() => open(e)}>
            <button class="nm" onclick={() => open(e)} title={e.is_dir ? "Open" : e.name}>
              <span class="ic">{e.is_dir ? "📁" : "📄"}</span>
              <span class="label">{e.name}</span>
            </button>
            <span class="sz">{e.is_dir ? "" : fmtSize(e.size)}</span>
            {#if !e.is_dir}
              <button class="act" title="Download" onclick={() => download(e)}>⬇</button>
            {/if}
            <button class="act" title="Rename" onclick={() => rename(e)}>✎</button>
            <button class="act" title="Delete" onclick={() => del(e)}>🗑</button>
          </div>
        {/each}
        {#if !entries.length}
          <div class="muted">Empty folder.</div>
        {/if}
      {/if}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 9; display: grid; place-items: center; background: rgba(0, 0, 0, 0.5); }
  .card { width: 640px; max-width: 94vw; height: 76vh; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; display: flex; flex-direction: column; box-shadow: 0 12px 40px rgba(0, 0, 0, 0.4); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 14px; border-bottom: 1px solid var(--border); }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.7; }
  .bar { display: flex; align-items: center; gap: 6px; padding: 8px 12px; border-bottom: 1px solid var(--border); }
  .path { flex: 1; min-width: 0; font-size: 12px; font-family: var(--mono, monospace); opacity: 0.8; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ghost { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 5px 9px; cursor: pointer; font-size: 12px; }
  .ghost:disabled { opacity: 0.4; cursor: default; }
  .primary { background: var(--accent); border: 0; color: #fff; border-radius: 6px; padding: 6px 11px; cursor: pointer; font-size: 12px; }
  .list { flex: 1; overflow-y: auto; padding: 6px; }
  .row { display: flex; align-items: center; gap: 8px; padding: 4px 8px; border-radius: 6px; }
  .row:hover { background: rgba(108, 92, 231, 0.12); }
  .nm { flex: 1; min-width: 0; display: flex; align-items: center; gap: 8px; background: none; border: 0; color: var(--fg); cursor: pointer; text-align: left; font-size: 13px; padding: 2px 0; }
  .ic { flex: 0 0 auto; }
  .label { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .sz { font-size: 11px; opacity: 0.55; width: 72px; text-align: right; }
  .act { background: none; border: 0; color: var(--fg); opacity: 0; cursor: pointer; font-size: 12px; padding: 2px 3px; }
  .row:hover .act { opacity: 0.6; }
  .row:hover .act:hover { opacity: 1; }
  .muted { opacity: 0.5; font-size: 12px; text-align: center; padding: 24px; }
  .err { color: #ffd7d7; background: #3a1e1e; border: 1px solid #a33; margin: 8px 12px 0; padding: 6px 10px; border-radius: 6px; font-size: 12px; cursor: pointer; }
</style>
