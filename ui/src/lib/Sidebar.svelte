<script>
  import { hosts, groups, refreshHosts } from "./state.js";
  import { api } from "./ipc.js";

  export let onConnect;    // (hostMeta) => void
  export let onEdit;       // (hostMeta | null) => void  (null = add)
  export let onLock;       // () => void
  export let onNewWindow;  // () => void
  export let onSettings;   // () => void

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
</script>

<aside>
  <div class="top">
    <input class="search" placeholder="Search hosts…" bind:value={query} />
  </div>
  <div class="actions">
    <button onclick={() => onEdit(null)}>+ Host</button>
    <button class="ghost" title="New window" onclick={onNewWindow}>Window</button>
    <button class="ghost" title="Settings" onclick={onSettings}>⚙</button>
    <button class="ghost" onclick={onLock}>Lock</button>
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
            <div class="host" onclick={() => onConnect(h)}>
              <div class="meta">
                <div class="name">{h.name}</div>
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
          <div class="host" onclick={() => onConnect(h)}>
            <div class="meta">
              <div class="name">{h.name}</div>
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
  .top { padding: 10px 10px 6px; }
  .search {
    width: 100%;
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
</style>
