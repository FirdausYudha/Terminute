<script>
  import { hosts, groups, refreshHosts, connecting, dragHost } from "./state.js";
  import { api } from "./ipc.js";
  import Icon from "./Icon.svelte";

  export let onConnect;    // (hostMeta) => void
  export let onCancel;     // (hostId) => void  (cancel an in-flight connect)
  export let onEdit;       // (hostMeta | null) => void  (null = add)
  export let onLock;       // () => void
  export let onNewWindow;  // () => void
  export let onNew;        // (MouseEvent) => void  (open the + menu: host / local shell)
  export let onSettings;   // () => void
  export let onSnippets;   // () => void
  export let onForwards;   // () => void
  export let onVaults;     // () => void
  export let onSftp;       // (hostMeta) => void
  export let onCollapse;   // () => void
  export let onResizeStart; // (MouseEvent) => void
  export let width = 240;  // px, controlled by App (resizable)

  let query = "";
  let collapsed = new Set();

  // Responsive action toolbar: square icon buttons that overflow into a "…" menu
  // when the sidebar is narrow.
  const BTN = 32, GAP = 4, PAD = 20; // button px, gap px, .actions left+right padding
  let barW = 0;
  let ofOpen = false;
  $: actions = [
    { key: "new", label: "New", title: "New: host or local shell (CMD / PowerShell)", icon: "plus", fn: onNew, primary: true },
    { key: "window", label: "New window", title: "New window", icon: "monitor", fn: onNewWindow },
    { key: "vaults", label: "Vaults", title: "Vaults: switch or change password", icon: "layers", fn: onVaults },
    { key: "lock", label: "Lock", title: "Lock vault  (Ctrl+Shift+L)", icon: "lock", fn: onLock },
    { key: "snippets", label: "Snippets", title: "Snippets", icon: "zap", fn: onSnippets },
    { key: "forwards", label: "Port forwarding", title: "Port forwarding", icon: "swap", fn: onForwards },
    { key: "settings", label: "Settings", title: "Settings  (Ctrl+,)", icon: "settings", fn: onSettings },
  ];
  // clientWidth includes the row's own padding; subtract it for the usable width.
  $: nFit = Math.max(1, Math.floor((barW - PAD + GAP) / (BTN + GAP)));
  $: showAll = actions.length <= nFit;
  $: inline = showAll ? actions : actions.slice(0, Math.max(1, nFit - 1));
  $: overflow = showAll ? [] : actions.slice(Math.max(1, nFit - 1));
  const runAction = (a) => { ofOpen = false; a.fn(); };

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

  async function delGroup(g) {
    if (!confirm(`Delete group "${g.name}"? Its hosts move to Ungrouped.`)) return;
    await api.groupDelete(g.id);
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

<aside style="width:{width}px; flex-basis:{width}px">
  <div class="brand">
    <img class="brand-logo" src="/logo-mark.png" alt="" />
    <span>Terminute</span>
  </div>
  <div class="top">
    <input class="search" placeholder="Search hosts…" bind:value={query} />
    <button class="iconbtn" title="Hide sidebar  (Ctrl+Shift+B)" onclick={onCollapse}>
      <Icon name="chevron-left" />
    </button>
  </div>
  <div class="actions" bind:clientWidth={barW}>
    {#each inline as a (a.key)}
      <button class="iconbtn" class:primary={a.primary} title={a.title} onclick={a.fn}>
        <Icon name={a.icon} />
      </button>
    {/each}
    {#if overflow.length}
      <div class="of">
        <button class="iconbtn" title="More" onclick={() => (ofOpen = !ofOpen)}>
          <Icon name="more" />
        </button>
        {#if ofOpen}
          <div class="of-backdrop" onclick={() => (ofOpen = false)}></div>
          <div class="of-menu">
            {#each overflow as a (a.key)}
              <button onclick={() => runAction(a)}><Icon name={a.icon} size={15} /><span>{a.label}</span></button>
            {/each}
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <div class="list">
    {#each grouped as { group, items } (group.id)}
      <div class="group">
        <div class="ghead-row">
          <button class="ghead" onclick={() => toggle(group.id)}>
            <span class="chev">{collapsed.has(group.id) ? "▸" : "▾"}</span>{group.name}
            <span class="count">{items.length}</span>
          </button>
          <button class="grp-del" title="Delete group" onclick={() => delGroup(group)}>🗑</button>
        </div>
        {#if !collapsed.has(group.id)}
          {#each items as h (h.id)}
            <div class="host" class:busy={isConnecting(h)} draggable="true" ondragstart={() => dragHost.set({ id: h.id, name: h.name })} ondragend={() => dragHost.set(null)} onclick={() => onConnect(h)} oncontextmenu={(e) => openMenu(e, h)}>
              <div class="meta">
                <div class="name">{h.name}{#if isConnecting(h)}<span class="spin"></span>{/if}</div>
                <div class="sub">{h.user}@{h.host}:{h.port}</div>
              </div>
              {#if isConnecting(h)}<button class="row-btn cancel" title="Cancel connect" onclick={(e) => { e.stopPropagation(); onCancel(h.id); }}>✕</button>{/if}<button class="row-btn" onclick={(e) => { e.stopPropagation(); onEdit(h); }}>✎</button>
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
          <div class="host" class:busy={isConnecting(h)} draggable="true" ondragstart={() => dragHost.set({ id: h.id, name: h.name })} ondragend={() => dragHost.set(null)} onclick={() => onConnect(h)} oncontextmenu={(e) => openMenu(e, h)}>
            <div class="meta">
              <div class="name">{h.name}{#if isConnecting(h)}<span class="spin"></span>{/if}</div>
              <div class="sub">{h.user}@{h.host}:{h.port}</div>
            </div>
            {#if isConnecting(h)}<button class="row-btn cancel" title="Cancel connect" onclick={(e) => { e.stopPropagation(); onCancel(h.id); }}>✕</button>{/if}<button class="row-btn" onclick={(e) => { e.stopPropagation(); onEdit(h); }}>✎</button>
            <button class="row-btn" onclick={(e) => { e.stopPropagation(); del(h); }}>🗑</button>
          </div>
        {/each}
      </div>
    {/if}

    {#if !$hosts.length}
      <div class="empty">No saved hosts yet.<br />Add one with the + button.</div>
    {/if}
  </div>
  <div class="resizer" title="Drag to resize - drag fully left to collapse" onmousedown={onResizeStart}></div>
</aside>

{#if menu}
  <div class="ctx-backdrop" onclick={() => (menu = null)} oncontextmenu={(e) => { e.preventDefault(); menu = null; }}></div>
  <div class="ctx" style="left:{menu.x}px; top:{menu.y}px">
    <button onclick={() => { const h = menu.host; menu = null; onConnect(h); }}>Connect</button>
    <button onclick={() => { const h = menu.host; menu = null; onSftp(h); }}>SFTP</button>
    <button onclick={() => { const h = menu.host; menu = null; onEdit(h); }}>Edit</button>
    <button onclick={() => duplicate(menu.host)}>Duplicate</button>
    <button class="danger" onclick={() => { const h = menu.host; menu = null; del(h); }}>Delete</button>
  </div>
{/if}

<style>
  aside {
    flex: 0 0 auto;
    height: 100%;
    min-width: 0;
    box-sizing: border-box;
    background: var(--sidebar-bg, rgba(20, 20, 28, 0.82));
    backdrop-filter: blur(var(--sidebar-blur, 6px));
    border-right: 1px solid var(--border);
    display: flex;
    flex-direction: column;
    position: relative;
  }
  .brand { display: flex; align-items: center; gap: 8px; padding: 12px 12px 2px; font-weight: 600; font-size: 14px; letter-spacing: 0.2px; opacity: 0.9; }
  .brand-logo { height: 16px; width: auto; object-fit: contain; }
  .top { padding: 10px 10px 6px; display: flex; gap: 6px; align-items: center; }
  .iconbtn {
    flex: 0 0 auto;
    width: 32px;
    height: 32px;
    display: grid;
    place-items: center;
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 7px;
    opacity: 0.85;
    cursor: pointer;
  }
  .iconbtn:hover { opacity: 1; background: rgba(108, 92, 231, 0.18); }
  .iconbtn.primary { background: var(--accent); border-color: transparent; color: #fff; opacity: 1; }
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
  .actions { position: relative; display: flex; gap: 4px; padding: 0 10px 8px; flex-wrap: nowrap; overflow: visible; }
  .of { position: static; }
  .of-backdrop { position: fixed; inset: 0; z-index: 20; }
  /* Anchor the menu to the sidebar (not the tiny button) so it drops straight
     down within the sidebar width and can never spill past the window edge. */
  .of-menu {
    position: absolute; z-index: 21; top: 38px; left: 10px; right: 10px;
    /* opaque floor under the theme panel so the terminal never shows through */
    background: linear-gradient(var(--panel), var(--panel)), #1c1c26;
    border: 1px solid var(--border); border-radius: 8px;
    padding: 4px; box-shadow: 0 8px 24px rgba(0, 0, 0, 0.4); display: flex; flex-direction: column;
  }
  .of-menu button {
    display: flex; align-items: center; gap: 9px; background: none; border: 0;
    color: var(--fg); text-align: left; padding: 7px 9px; border-radius: 5px;
    cursor: pointer; font: 12px system-ui;
  }
  .of-menu button:hover { background: rgba(108, 92, 231, 0.18); }
  .resizer {
    position: absolute; top: 0; right: -3px; width: 6px; height: 100%;
    cursor: col-resize; z-index: 5;
  }
  .resizer:hover { background: rgba(108, 92, 231, 0.35); }
  .list { flex: 1; overflow-y: auto; padding-bottom: 10px; }
  .ghead-row { display: flex; align-items: center; }
  .ghead {
    flex: 1;
    min-width: 0;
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
  .grp-del {
    flex: 0 0 auto;
    background: none;
    border: 0;
    color: var(--fg);
    opacity: 0;
    cursor: pointer;
    font-size: 12px;
    padding: 4px 10px 2px 4px;
  }
  .ghead-row:hover .grp-del { opacity: 0.6; }
  .ghead-row:hover .grp-del:hover { opacity: 1; }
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
  /* Hide user@ip:port by default (shoulder-surf safety); reveal on hover. */
  .sub { font-size: 11px; opacity: 0.6; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; display: none; }
  .host:hover .sub { display: block; }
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
  /* Cancel-connect button stays visible while a connect is in flight. */
  .row-btn.cancel { opacity: 0.9; }
  .row-btn.cancel:hover { opacity: 1; color: #ffd7d7; }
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
    background: linear-gradient(var(--panel), var(--panel)), #1c1c26;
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
