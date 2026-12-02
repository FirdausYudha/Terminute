<script>
  import { onMount } from "svelte";
  import { api, listen, hasTauri } from "./lib/ipc.js";
  import { vaultState, sessions, activeSession, addSession, refreshVault } from "./lib/state.js";
  import VaultUnlock from "./lib/VaultUnlock.svelte";
  import Sidebar from "./lib/Sidebar.svelte";
  import HostForm from "./lib/HostForm.svelte";
  import TabBar from "./lib/TabBar.svelte";
  import Terminal from "./lib/Terminal.svelte";

  let formOpen = false;
  let formHost = null;
  let connectError = "";

  let hkOpen = false;
  let hkFp = "";
  let hkSession = null;

  async function loadConfig() {
    try {
      const r = await fetch("./config.json");
      if (r.ok) return await r.json();
    } catch (_) {}
    return {};
  }

  function applyBackground(cfg) {
    const bg = document.getElementById("bg");
    if (!bg) return;
    const b = cfg.background || {};
    if (b.image) bg.style.backgroundImage = `url("${b.image}")`;
    bg.style.opacity = b.opacity ?? 0.35;
    bg.style.filter = `blur(${b.blur ?? 0}px)`;
  }

  function openForm(host) {
    formHost = host;
    formOpen = true;
  }

  async function openHost(h) {
    connectError = "";
    try {
      const id = await api.sshConnect({ host_id: h.id });
      addSession({ id, title: h.name, hostId: h.id });
    } catch (e) {
      connectError = `Connect failed: ${e}`;
    }
  }

  async function duplicate(s) {
    if (!s.hostId) return;
    connectError = "";
    try {
      const id = await api.sshConnect({ host_id: s.hostId });
      addSession({ id, title: s.title, hostId: s.hostId });
    } catch (e) {
      connectError = `Connect failed: ${e}`;
    }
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
    applyBackground(await loadConfig());
    if (!hasTauri) return;
    await refreshVault();
    await listen("ssh-hostkey-prompt", (e) => {
      hkFp = e.payload.fingerprint;
      hkSession = e.payload.session_id;
      hkOpen = true;
    });
    await listen("ssh-hostkey-changed", (e) => {
      connectError = `WARNING: host key changed — ${e.payload.fingerprint}`;
    });
  });
</script>

<div id="bg"></div>

{#if !hasTauri}
  <div class="hint">Not running inside Tauri — open the desktop app.</div>
{:else if !$vaultState.unlocked}
  <VaultUnlock exists={$vaultState.exists} />
{:else}
  <div class="app">
    <Sidebar
      onConnect={openHost}
      onEdit={openForm}
      onLock={lock}
      onNewWindow={() => api.newWindow().catch((e) => (connectError = String(e)))}
    />
    <main>
      {#if $sessions.length}
        <TabBar onDuplicate={duplicate} />
      {/if}
      <div class="panes">
        {#if $sessions.length === 0}
          <div class="hint">Pick a host from the left to connect.</div>
        {/if}
        {#each $sessions as s (s.id)}
          <div class="pane" class:active={s.id === $activeSession}>
            <Terminal sessionId={s.id} active={s.id === $activeSession} />
          </div>
        {/each}
      </div>
    </main>
  </div>

  {#if connectError}
    <div class="banner" onclick={() => (connectError = "")}>{connectError} ✕</div>
  {/if}

  {#if formOpen}
    <HostForm host={formHost} onClose={() => (formOpen = false)} />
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
  main { flex: 1; min-width: 0; display: flex; flex-direction: column; }
  .panes { flex: 1; position: relative; }
  .pane { position: absolute; inset: 0; padding: 8px; box-sizing: border-box; display: none; }
  .pane.active { display: block; }
  .hint {
    position: absolute;
    inset: 0;
    display: grid;
    place-items: center;
    opacity: 0.5;
    font-size: 13px;
    z-index: 1;
  }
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
