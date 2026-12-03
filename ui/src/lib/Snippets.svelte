<script>
  import { snippets, refreshSnippets, activeSession } from "./state.js";
  import { api } from "./ipc.js";

  export let onClose;

  let editing = null; // {} = new, {id,...} = edit, null = list view
  let name = "";
  let command = "";
  let msg = "";

  refreshSnippets();

  function startAdd() { editing = {}; name = ""; command = ""; msg = ""; }
  function startEdit(s) { editing = s; name = s.name; command = s.command; msg = ""; }

  async function save() {
    if (!name.trim() || !command.trim()) { msg = "Name and command are required."; return; }
    await api.snippetSave({ id: editing?.id ?? "", name: name.trim(), command });
    await refreshSnippets();
    editing = null;
    msg = "";
  }

  async function del(s) {
    if (!confirm(`Delete snippet "${s.name}"?`)) return;
    await api.snippetDelete(s.id);
    await refreshSnippets();
  }

  function run(s) {
    const id = $activeSession;
    if (!id) { msg = "Open a terminal first — snippets run in the active tab."; return; }
    const cmd = s.command.endsWith("\n") ? s.command : s.command + "\n";
    api.sshSend(id, cmd).catch((e) => (msg = String(e)));
    onClose();
  }
</script>

<div class="backdrop" onclick={onClose}>
  <div class="card" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>Snippets</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>

    {#if editing}
      <div class="form">
        <label><span>Name</span><input bind:value={name} placeholder="e.g. Update packages" /></label>
        <label><span>Command</span><textarea bind:value={command} rows="4" placeholder="sudo apt update && sudo apt upgrade -y"></textarea></label>
        {#if msg}<p class="msg">{msg}</p>{/if}
        <div class="row">
          <button class="ghost" onclick={() => (editing = null)}>Cancel</button>
          <button class="primary" onclick={save}>Save</button>
        </div>
      </div>
    {:else}
      <div class="list">
        {#each $snippets as s (s.id)}
          <div class="snip">
            <div class="meta">
              <div class="name">{s.name}</div>
              <div class="cmd">{s.command}</div>
            </div>
            <button class="primary" title="Run in active terminal" onclick={() => run(s)}>Run</button>
            <button class="ghost" onclick={() => startEdit(s)}>✎</button>
            <button class="ghost" onclick={() => del(s)}>🗑</button>
          </div>
        {/each}
        {#if !$snippets.length}
          <div class="empty">No snippets yet.</div>
        {/if}
      </div>
      {#if msg}<p class="msg">{msg}</p>{/if}
      <div class="row">
        <button class="primary" onclick={startAdd}>+ New snippet</button>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 9; display: grid; place-items: center; background: rgba(0, 0, 0, 0.5); }
  .card { width: 520px; max-width: 92vw; max-height: 80vh; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; display: flex; flex-direction: column; box-shadow: 0 12px 40px rgba(0, 0, 0, 0.4); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 14px; border-bottom: 1px solid var(--border); }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.7; }
  .list { flex: 1; overflow-y: auto; padding: 8px; }
  .snip { display: flex; align-items: center; gap: 8px; padding: 8px 8px; border-radius: 7px; }
  .snip:hover { background: rgba(108, 92, 231, 0.12); }
  .meta { flex: 1; min-width: 0; }
  .name { font-size: 13px; }
  .cmd { font-size: 11px; opacity: 0.6; font-family: var(--mono, monospace); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .empty { opacity: 0.5; font-size: 12px; text-align: center; padding: 24px; }
  .row { display: flex; gap: 8px; justify-content: flex-end; padding: 10px 14px; border-top: 1px solid var(--border); }
  .form { padding: 12px 14px; display: flex; flex-direction: column; gap: 10px; }
  .form label { display: flex; flex-direction: column; gap: 4px; font-size: 11px; opacity: 0.85; }
  .form input, .form textarea { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 8px; font: 12px system-ui; resize: vertical; }
  .form textarea { font-family: var(--mono, monospace); }
  .primary { background: var(--accent); border: 0; color: #fff; border-radius: 6px; padding: 7px 12px; cursor: pointer; font-size: 12px; }
  .ghost { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 7px 10px; cursor: pointer; font-size: 12px; }
  .msg { opacity: 0.7; font-size: 12px; padding: 0 14px; margin: 4px 0 0; }
</style>
