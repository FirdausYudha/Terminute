<script>
  import { hosts, groups, refreshHosts, connecting } from "./state.js";
  import { api } from "./ipc.js";

  export let onConnect;    // (hostMeta) => void
  export let onEdit;       // (hostMeta | null) => void  (null = add)
  export let onLock;       // () => void
  export let onNewWindow;  // () => void
  export let onSettings;   // () => void
  export let onSnippets;   // () => void
  export let onCollapse;   // () => void

  let query = "";
  let collapsed = new Set();

  $: q = query.trim().toLowerCase();
  const match = (h) =>
    !q ||
    h.name.toLowerCase().includes(q) ||
    h.host.toLowerCase().includes(q) ||
    h.user.toLowerCase().includes(q);

  $: filtered = $hosts.filter(match);
  $: grouped = $groups.map((g) => ({ group: g, items: filtered.filter((h) => h.group_id === g.id) }));
  $: ungrouped = filtered.filter(
    (h) => !h.group_id || !$groups.some((g) => g.id === h.group_id),
  );

  function toggle(id) {
    collapsed.has(id) ? collapsed.delete(id) : collapsed.add(id);
    collapsed = collapsed; // trigger reactivity
  }

  async function del(h) {
    if (!confirm(`Delete host "${h.name}"?`)) return;
    await api.hostDelete(h.id);
    await refreshHosts();
  }

  // Custom right-click menu (replaces the webview's native one).
  let menu = null; // { x, y, host }
  const openMenu = (e, h) => { e.preventDefault(); menu = { x: e.clientX, y: e.clientY, host: h }; };
  async function duplicate(h) {
    menu = null;
    await api.hostDuplicate(h.id);
    await refreshHosts();
  }

  $: isConnecting = (h) => $connecting.some((c) => c.id === h.id);
</script>

<aside>
  <div class="top">
    <input class="search" placeholder="Search hosts…" bind:value={query} />
    <button class="collapse" title="Hide sidebar" onclick={onCollapse}>‹</button>
  </div>
  <div class="actions">
    <button onclick={() => onEdit(null)}>+ Host</button>
    <button class="ghost" title="New window" onclick={onNewWindow}>Window</button>
    <button class="ghost" onclick={onLock}>Lock</button>
    <button class="ghost" title="Snippets" onclick={onSnippets}>⚡</button>
    <button class="ghost" title="Settings" onclick={onSettings}>⚙</button>
  </div>

  <div class="list">
    {#each grouped as { group, items } (group.id)}
      <div class="group">
        <button class="ghead" onclick={() => toggle(group.id)}>
          <span class="chev">{collapsed.has(group.id) ? "▸" : "▾"}</span>{group.name}
          <span class="count">{items.length}</span>
        </button>
        {#if !collapsed.has(group.id)}
          {#each items as h (h.id)}
            <div class="host" class:busy={isConnecting(h)} onclick={() => onConnect(h)} oncontextmenu={(e) => openMenu(e, h)}>
              <div class="meta">
                <div class="name">{h.name}{#if isConnecting(h)}<span class="spin"></span>{/if}</div>
                <div class="sub">{h.user}@{h.host}:{h.port}</div>
              </div>
              <button class="row-btn" onclick={(e) => { e.stopPropagation(); onEdit(h); }}>✎</button>
              <button class="row-btn" onclick={(e) => { e.stopPropagation(); del(h); }}>🗑</button>
            </div>
          {/each}
        {/if}
      </div>
    {/each}

    {#if ungrouped.length}
      <div class="group">
        {#if $groups.length}<div class="ghead plain">Ungrouped</div>{/if}
        {#each ungrouped as h (h.id)}
          <div class="host" class:busy={isConnecting(h)} onclick={() => onConnect(h)} oncontextmenu={(e) => openMenu(e, h)}>
            <div class="meta">
              <div class="name">{h.name}{#if isConnecting(h)}<span class="spin"></span>{/if}</div>
              <div class="sub">{h.user}@{h.host}:{h.port}</div>
            </div>
            <button class="row-btn" onclick={(e) => { e.stopPropagation(); onEdit(h); }}>✎</button>
            <button class="row-btn" onclick={(e) => { e.stopPropagation(); del(h); }}>🗑</button>
          </div>
        {/each}
      </div>
    {/if}

    {#if !$hosts.length}
      <div class="empty">No saved hosts yet.<br />Add one with “+ Host”.</div>
    {/if}
  </div>
</aside>

{#if menu}
  <div class="ctx-backdrop" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="ctx" style="left:{menu.x}px; top:{menu.y}px">
    <button onclick={() => { const h = menu.host; menu = null; onConnect(h); }}>Connect</button>
    <button onclick={() => { const h = menu.host; menu = null; onEdit(h); }}>Edit</button>
    <button onclick={() => duplicate(menu.host)}>Duplicate</button>
    <button class="danger" onclick={() => { const h = menu.host; menu = null; del(h); }}>Delete</button>
  </div>
{/if}

<style>
  aside {
    width: 240px;
    flex: 0 0 240px;
    height: 100%;
    box-sizing: border-box;
    background: rgba(20, 20, 28, 0.82);
    backdrop-filter: blur(6px);
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
  }
  .top { padding: 10px 10px 6px; display: flex; gap: 6px; align-items: center; }
  .collapse {
    flex: 0 0 auto;
    width: 26px;
    align-self: stretch;
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    opacity: 0.75;
    cursor: pointer;
    font-size: 15px;
  }
  .collapse:hover { opacity: 1; }
  .search {
    flex: 1;
    min-width: 0;
    box-sizing: border-box;
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 6px;
    padding: 7px 9px;
    font: 12px system-ui;
  }
  .actions { display: flex; gap: 6px; padding: 0 10px 8px; }
  .actions button {
    flex: 1;
    background: var(--accent);
    border: 0;
    color: #fff;
    border-radius: 6px;
    padding: 6px;
    cursor: pointer;
    font: 12px system-ui;
  }
  .actions .ghost { background: #2a2a36; color: var(--fg); }
  .list { flex: 1; overflow-y: auto; padding-bottom: 10px; }
  .ghead {
    width: 100%;
    text-align: left;
    background: none;
    border: 0;
    color: var(--fg);
    opacity: 0.8;
    font: 11px system-ui;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 8px 12px 4px;
    cursor: pointer;
    display: flex;
    align-items: center;
    gap: 4px;
  }
  .ghead.plain { cursor: default; }
  .chev { width: 12px; display: inline-block; }
  .count { margin-left: auto; opacity: 0.6; }
  .host {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 6px 10px 6px 16px;
    cursor: pointer;
  }
  .host:hover { background: rgba(108, 92, 231, 0.18); }
  .meta { flex: 1; min-width: 0; }
  .name { font-size: 13px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .sub { font-size: 11px; opacity: 0.6; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .row-btn {
    background: none;
    border: 0;
    color: var(--fg);
    opacity: 0;
    cursor: pointer;
    font-size: 12px;
    padding: 2px 3px;
  }
  .host:hover .row-btn { opacity: 0.6; }
  .host:hover .row-btn:hover { opacity: 1; }
  .empty { opacity: 0.5; font-size: 12px; text-align: center; padding: 24px 12px; line-height: 1.6; }
  .host.busy { opacity: 0.7; }
  .spin {
    width: 11px;
    height: 11px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    display: inline-block;
    vertical-align: middle;
    margin-left: 6px;
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .ctx-backdrop { position: fixed; inset: 0; z-index: 20; }
  .ctx {
    position: fixed;
    z-index: 21;
    min-width: 140px;
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 8px;
    padding: 4px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4);
    display: flex;
    flex-direction: column;
  }
  .ctx button {
    background: none;
    border: 0;
    color: var(--fg);
    text-align: left;
    padding: 7px 10px;
    border-radius: 5px;
    cursor: pointer;
    font: 12px system-ui;
  }
  .ctx button:hover { background: rgba(108, 92, 231, 0.18); }
  .ctx .danger:hover { background: #3a1e1e; color: #ffd7d7; }
</style>
