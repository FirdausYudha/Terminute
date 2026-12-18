<script>
  import { onMount } from "svelte";
  import { get } from "svelte/store";
  import { api, listen, hasTauri } from "./lib/ipc.js";
  import { vaultState, sessions, activeSession, hosts, addSession, addSessionSplit, removeSession, markClosing, handleClosed, refreshVault, connecting, cycleWorkspace, selectWorkspaceByIndex } from "./lib/state.js";
  import Icon from "./lib/Icon.svelte";
  import VaultUnlock from "./lib/VaultUnlock.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import HostForm from "./lib/HostForm.svelte";
  import TabBar from "./lib/TabBar.svelte";
  import Panes from "./lib/Panes.svelte";
  import Settings from "./lib/Settings.svelte";
  import Snippets from "./lib/Snippets.svelte";
  import Sftp from "./lib/Sftp.svelte";
  import Forwards from "./lib/Forwards.svelte";
  import Vaults from "./lib/Vaults.svelte";
  import ContextMenu from "./lib/ContextMenu.svelte";
  import Help from "./lib/Help.svelte";
  import { getTerm, initTermStream, setClosedHandler } from "./lib/terminals.js";
  import { captureCode } from "./lib/capture.js";
  import { loadTheme } from "./lib/appearance.js";

  let formOpen = false;
  let formHost = null;
  let settingsOpen = false;
  let snippetsOpen = false;
  let forwardsOpen = false;
  let vaultsOpen = false;
  let helpOpen = false;
  let ctxMenu = null; // { x, y, items }
  let sftpHost = null;
  let sidebarOpen = true;
  let connectError = "";

  // Resizable sidebar: width persisted; drag fully left to collapse.
  let sidebarWidth = 240;
  let dragging = false;
  try {
    const w = Number(localStorage.getItem("sidebarWidth"));
    if (w >= 180 && w <= 460) sidebarWidth = w;
  } catch (_) {}

  function startResize(e) { dragging = true; e.preventDefault(); }
  function onMouseMove(e) {
    if (!dragging) return;
    const w = e.clientX;
    if (w < 150) {
      sidebarOpen = false;
      dragging = false;
    } else {
      sidebarWidth = Math.min(460, Math.max(180, w));
    }
  }
  function onMouseUp() {
    if (!dragging) return;
    dragging = false;
    try { localStorage.setItem("sidebarWidth", String(sidebarWidth)); } catch (_) {}
  }

  // Hotkeys (Ctrl/Cmd based; chosen to avoid clashing with shell readline keys).
  function cycleTab(dir) {
    cycleWorkspace(dir);
  }
  async function closeActive() {
    const id = $activeSession;
    if (!id) return;
    markClosing(id);
    await api.sshClose(id).catch(() => {});
    removeSession(id);
  }
  function onKey(e) {
    if (!(e.ctrlKey || e.metaKey)) return;
    if (e.key === ",") { e.preventDefault(); settingsOpen = true; return; }
    if (e.altKey && !e.shiftKey && e.key.toLowerCase() === "s") { e.preventDefault(); capture(false); return; }
    if (e.key === "Tab") { e.preventDefault(); cycleTab(e.shiftKey ? -1 : 1); return; }
    if (/^[1-9]$/.test(e.key)) {
      e.preventDefault();
      selectWorkspaceByIndex(Number(e.key) - 1);
      return;
    }
    if (e.shiftKey) {
      switch (e.key.toLowerCase()) {
        case "n": e.preventDefault(); openForm(null); break;
        case "w": e.preventDefault(); closeActive(); break;
        case "b": e.preventDefault(); sidebarOpen = !sidebarOpen; break;
        case "l": e.preventDefault(); lock(); break;
        case "s": e.preventDefault(); capture(true); break;
      }
    }
  }

  let hkOpen = false;
  let hkFp = "";
  let hkSession = null;

  function openForm(host) {
    formHost = host;
    formOpen = true;
  }

  // Hosts the user cancelled mid-connect: when the pending sshConnect finally
  // resolves, we close it instead of opening a tab.
  const cancelledConnects = new Set();

  async function connectTo(hostId, title) {
    connectError = "";
    if (get(connecting).some((c) => c.id === hostId)) return; // already connecting
    cancelledConnects.delete(hostId);
    connecting.update((l) => [...l, { id: hostId, name: title }]);
    try {
      const id = await api.sshConnect({ host_id: hostId });
      if (cancelledConnects.delete(hostId)) { await api.sshClose(id).catch(() => {}); return; }
      addSession({ id, title, hostId });
    } catch (e) {
      if (!cancelledConnects.delete(hostId)) connectError = `Connect failed: ${e}`;
    } finally {
      connecting.update((l) => l.filter((c) => c.id !== hostId));
    }
  }

  // Cancel a connect in flight: drop the spinner now; close the session if it
  // still manages to connect.
  function cancelConnect(hostId) {
    cancelledConnects.add(hostId);
    connecting.update((l) => l.filter((c) => c.id !== hostId));
  }

  // Connect a host and open it as a split beside an existing pane (drag-drop).
  async function connectHostSplit(targetSid, side, host) {
    connectError = "";
    if (get(connecting).some((c) => c.id === host.id)) return;
    cancelledConnects.delete(host.id);
    connecting.update((l) => [...l, { id: host.id, name: host.name }]);
    try {
      const id = await api.sshConnect({ host_id: host.id });
      if (cancelledConnects.delete(host.id)) { await api.sshClose(id).catch(() => {}); return; }
      addSessionSplit({ id, title: host.name, hostId: host.id }, targetSid, side);
    } catch (e) {
      if (!cancelledConnects.delete(host.id)) connectError = `Connect failed: ${e}`;
    } finally {
      connecting.update((l) => l.filter((c) => c.id !== host.id));
    }
  }

  const openHost = (h) => connectTo(h.id, h.name);
  const duplicate = (s) => s.hostId && connectTo(s.hostId, s.title);

  // --- Local shells ---------------------------------------------------------
  const isWin = navigator.platform.startsWith("Win");
  const localShells = isWin
    ? [
        { label: "PowerShell", shell: "powershell", elevated: false },
        { label: "PowerShell (Admin)", shell: "powershell", elevated: true },
        { label: "CMD", shell: "cmd", elevated: false },
        { label: "CMD (Admin)", shell: "cmd", elevated: true },
      ]
    : [{ label: "Shell", shell: "default", elevated: false }];

  async function openLocal(entry) {
    try {
      const id = await api.localConnect(entry.shell, entry.elevated);
      // An elevated request relaunches the app as admin; no tab to open here.
      if (id && id !== "__relaunch__") addSession({ id, title: entry.label, hostId: null });
    } catch (e) {
      connectError = `Local shell failed: ${e}`;
    }
  }

  // The sidebar "+" opens this: add a saved host, or open a local shell.
  function openNewMenu(e) {
    ctxMenu = {
      x: e?.clientX ?? 60,
      y: e?.clientY ?? 120,
      items: [
        { label: "New host", fn: () => openForm(null) },
        ...localShells.map((s) => ({ label: s.label, fn: () => openLocal(s) })),
      ],
    };
  }

  // --- Right-click menu actions ---------------------------------------------
  const activeObj = () => $sessions.find((s) => s.id === $activeSession) || null;
  const sendActive = (data) => { const id = $activeSession; if (id) api.sshSend(id, data).catch(() => {}); };
  function duplicateActive() { const s = activeObj(); if (s?.hostId) connectTo(s.hostId, s.title); }
  function duplicateInNewWindow() {
    const s = activeObj();
    if (s?.hostId) api.newWindowConnect(s.hostId).catch((e) => (connectError = String(e)));
    else api.newWindow().catch(() => {});
  }
  async function copySel() {
    const sel = getTerm($activeSession)?.getSelection?.();
    if (sel) { try { await navigator.clipboard.writeText(sel); } catch (_) {} }
  }
  async function pasteClip() {
    const id = $activeSession;
    if (!id) return;
    try { const txt = await navigator.clipboard.readText(); if (txt) api.sshSend(id, txt).catch(() => {}); } catch (_) {}
  }
  async function capture(withBg) {
    const r = await captureCode(withBg, $activeSession).catch((e) => ({ ok: false, reason: String(e) }));
    if (!r.ok && r.reason) connectError = r.reason;
  }

  function openContextMenu(e) {
    if (e.defaultPrevented) return; // a more specific menu (host row) handled it
    e.preventDefault();
    const has = !!$activeSession;
    ctxMenu = {
      x: e.clientX,
      y: e.clientY,
      items: [
        { label: "New window", fn: () => api.newWindow().catch(() => {}) },
        { label: "New tab", fn: () => openForm(null) },
        { label: "Duplicate", fn: duplicateActive, disabled: !has },
        { label: "Duplicate in new window", fn: duplicateInNewWindow, disabled: !has },
        { label: "Switch vault", fn: () => (vaultsOpen = true) },
        { sep: true },
        { label: "Copy", fn: copySel, disabled: !has },
        { label: "Paste", fn: pasteClip, disabled: !has },
        { sep: true },
        { label: "Capture code (with background)", hint: "Ctrl+Shift+S", fn: () => capture(true), disabled: !has },
        { label: "Capture code (no background)", hint: "Ctrl+Alt+S", fn: () => capture(false), disabled: !has },
        { sep: true },
        { label: "Force stop process", hint: "Ctrl+C", fn: () => sendActive("\x03"), disabled: !has },
        { label: "Pause process", hint: "Ctrl+Z", fn: () => sendActive("\x1a"), disabled: !has },
        { sep: true },
        { label: "Help", fn: () => (helpOpen = true) },
        { label: "Exit", danger: true, fn: () => api.appExit().catch(() => {}) },
      ],
    };
  }

  async function lock() {
    await api.vaultLock();
    await refreshVault();
  }

  function decide(accept) {
    hkOpen = false;
    if (hkSession) api.hostkeyDecision(hkSession, accept).catch(() => {});
  }

  onMount(async () => {
    if (!hasTauri) return;
    // Attach the shared terminal output listener before any shell can be opened,
    // so no early PTY output (notably the ConPTY cursor query shells block on) is
    // dropped in the gap before a terminal mounts.
    await initTermStream();
    setClosedHandler(handleClosed); // drive auto-reconnect on dropped shells
    await loadTheme();
    await refreshVault();
    // Auto-connect when this window was opened via "Duplicate in new window".
    if (get(vaultState).unlocked) {
      const pending = await api.takePendingConnect().catch(() => null);
      if (pending) { const h = get(hosts).find((x) => x.id === pending); if (h) connectTo(h.id, h.name); }
    }
    await listen("ssh-hostkey-prompt", (e) => {
      hkFp = e.payload.fingerprint;
      hkSession = e.payload.session_id;
      hkOpen = true;
    });
    await listen("ssh-hostkey-changed", (e) => {
      connectError = `WARNING: host key changed - ${e.payload.fingerprint}`;
    });
  });
</script>

<svelte:window onmousemove={onMouseMove} onmouseup={onMouseUp} onkeydown={onKey} oncontextmenu={openContextMenu} />

<div id="bg"></div>
<div id="tint"></div>
<div id="vignette"></div>

{#if !hasTauri}
  <div class="hint">Not running inside Tauri - open the desktop app.</div>
{:else if !$vaultState.unlocked}
  <VaultUnlock vaults={$vaultState.vaults} />
{:else}
  <div class="app" class:dragging>
    {#if sidebarOpen}
      <Sidebar
        width={sidebarWidth}
        onResizeStart={startResize}
        onConnect={openHost}
        onCancel={cancelConnect}
        onEdit={openForm}
        onLock={lock}
        onNewWindow={() => api.newWindow().catch((e) => (connectError = String(e)))}
        onNew={openNewMenu}
        onSettings={() => (settingsOpen = true)}
        onSnippets={() => (snippetsOpen = true)}
        onForwards={() => (forwardsOpen = true)}
        onVaults={() => (vaultsOpen = true)}
        onSftp={(h) => (sftpHost = h)}
        onCollapse={() => (sidebarOpen = false)}
      />
    {:else}
      <button class="expand" title="Show sidebar  (Ctrl+Shift+B)" onclick={() => (sidebarOpen = true)}>
        <Icon name="chevron-right" />
      </button>
    {/if}
    <main>
      {#if $sessions.length}
        <TabBar onDuplicate={duplicate} />
      {/if}
      <div class="panes">
        {#if $sessions.length === 0 && !$connecting.length}
          <div class="hint">
            <div class="empty">
              <p>Pick a host from the left to connect,</p>
              <p class="or">or open a local shell:</p>
              <div class="local-row">
                {#each localShells as s (s.label)}
                  <button class="local-btn" onclick={() => openLocal(s)}>{s.label}</button>
                {/each}
              </div>
            </div>
          </div>
        {/if}
        {#if $connecting.length}
          <div class="hint connecting">
            <div class="pill">
              <span class="spin"></span>
              <span>Connecting to {$connecting[$connecting.length - 1].name}…</span>
            </div>
          </div>
        {/if}
        {#if $sessions.length}
          <Panes onConnectHostSplit={connectHostSplit} />
        {/if}
      </div>
    </main>
  </div>

  {#if connectError}
    <div class="banner" onclick={() => (connectError = "")}>{connectError} ✕</div>
  {/if}

  {#if formOpen}
    <HostForm host={formHost} onClose={() => (formOpen = false)} />
  {/if}

  {#if settingsOpen}
    <Settings onClose={() => (settingsOpen = false)} />
  {/if}

  {#if snippetsOpen}
    <Snippets onClose={() => (snippetsOpen = false)} />
  {/if}

  {#if forwardsOpen}
    <Forwards onClose={() => (forwardsOpen = false)} />
  {/if}

  {#if vaultsOpen}
    <Vaults onClose={() => (vaultsOpen = false)} />
  {/if}

  {#if helpOpen}
    <Help onClose={() => (helpOpen = false)} />
  {/if}

  {#if ctxMenu}
    <ContextMenu x={ctxMenu.x} y={ctxMenu.y} items={ctxMenu.items} onClose={() => (ctxMenu = null)} />
  {/if}

  {#if sftpHost}
    <Sftp host={sftpHost} onClose={() => (sftpHost = null)} />
  {/if}

  {#if hkOpen}
    <div class="modal">
      <div class="card">
        <h3>Unknown host key</h3>
        <p>Trust this server's fingerprint on first use (TOFU)?</p>
        <code>{hkFp}</code>
        <div class="row">
          <button class="no" onclick={() => decide(false)}>Reject</button>
          <button class="ok" onclick={() => decide(true)}>Trust</button>
        </div>
      </div>
    </div>
  {/if}
{/if}

<style>
  .app { display: flex; height: 100%; position: relative; z-index: 1; }
  .app.dragging { user-select: none; cursor: col-resize; }
  .expand {
    flex: 0 0 auto;
    width: 24px;
    height: 100%;
    display: grid;
    place-items: center;
    background: var(--sidebar-bg, rgba(20, 20, 28, 0.82));
    backdrop-filter: blur(var(--sidebar-blur, 6px));
    border: 0;
    border-right: 1px solid var(--border);
    color: var(--fg);
    opacity: 0.8;
    cursor: pointer;
  }
  .expand:hover { opacity: 1; background: rgba(108, 92, 231, 0.18); }
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .panes { flex: 1; position: relative; }
  .hint {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    opacity: 0.5;
    font-size: 13px;
    z-index: 1;
  }
  .hint.connecting { z-index: 2; opacity: 1; }
  .empty { text-align: center; line-height: 1.7; }
  .empty .or { opacity: 0.8; margin-top: 10px; }
  .local-row { display: flex; gap: 8px; justify-content: center; flex-wrap: wrap; margin-top: 10px; }
  .local-btn {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 7px;
    padding: 7px 12px;
    font: 12px system-ui;
    cursor: pointer;
    opacity: 0.95;
  }
  .local-btn:hover { background: rgba(108, 92, 231, 0.22); border-color: var(--accent); }
  .pill {
    display: flex;
    align-items: center;
    gap: 10px;
    background: rgba(10, 12, 20, 0.74);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 11px 18px;
    font-size: 14px;
    color: var(--fg);
    box-shadow: 0 4px 18px rgba(0, 0, 0, 0.35);
    backdrop-filter: blur(3px);
  }
  .spin {
    width: 16px;
    height: 16px;
    border: 2px solid var(--border);
    border-top-color: var(--accent);
    border-radius: 50%;
    display: inline-block;
    animation: spin 0.7s linear infinite;
  }
  @keyframes spin { to { transform: rotate(360deg); } }
  .banner {
    position: fixed;
    top: 10px;
    left: 50%;
    transform: translateX(-50%);
    z-index: 9;
    background: #3a1e1e;
    border: 1px solid #a33;
    color: #ffd7d7;
    padding: 8px 14px;
    border-radius: 7px;
    font-size: 12px;
    cursor: pointer;
    max-width: 80%;
  }
  .modal { position: fixed; inset: 0; z-index: 8; display: grid; place-items: center; background: rgba(0, 0, 0, 0.55); }
  .card { background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 18px 20px; max-width: 460px; }
  .card h3 { margin: 0 0 8px; }
  .card code { word-break: break-all; background: var(--field); padding: 2px 5px; border-radius: 4px; display: inline-block; }
  .card .row { margin-top: 14px; display: flex; gap: 8px; justify-content: flex-end; }
  .card button { border: 0; border-radius: 5px; padding: 7px 14px; cursor: pointer; }
  .card .ok { background: var(--accent); color: #fff; }
  .card .no { background: var(--border); color: var(--fg); }
</style>
