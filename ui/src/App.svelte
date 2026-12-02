<script>
  import { onMount } from "svelte";
  import { Terminal } from "@xterm/xterm";
  import { FitAddon } from "@xterm/addon-fit";

  const invoke = window.__TAURI__?.core?.invoke;
  const listen = window.__TAURI__?.event?.listen;

  let host = "";
  let port = "22";
  let user = "";
  let password = "";
  let status = "idle";

  let sessionId = null;
  let hostkeyFp = "";
  let hostkeySession = null;
  let showModal = false;

  let termEl;
  let term;
  let fit;

  async function loadConfig() {
    try {
      const r = await fetch("./config.json");
      if (r.ok) return await r.json();
    } catch (_) {}
    return {};
  }

  function applyBackground(cfg) {
    const bg = document.getElementById("bg");
    const b = cfg.background || {};
    if (b.image) bg.style.backgroundImage = `url("${b.image}")`;
    bg.style.opacity = b.opacity ?? 0.35;
    bg.style.filter = `blur(${b.blur ?? 0}px)`;
  }

  async function connect() {
    if (!invoke) {
      term.writeln("Not running inside Tauri — SSH bridge unavailable.");
      return;
    }
    status = "connecting…";
    try {
      sessionId = await invoke("ssh_connect", {
        req: {
          host,
          port: parseInt(port, 10),
          user,
          password: password || null,
        },
      });
      status = "connected";
      term.focus();
      sendResize();
    } catch (err) {
      status = "error";
      term.writeln(`\r\n[connect error] ${err}`);
    }
  }

  function sendResize() {
    if (!fit || !term) return;
    fit.fit();
    if (invoke && sessionId) {
      invoke("ssh_resize", { sessionId, cols: term.cols, rows: term.rows }).catch(() => {});
    }
  }

  function decide(accept) {
    showModal = false;
    if (invoke && hostkeySession) {
      invoke("ssh_hostkey_decision", { sessionId: hostkeySession, accept }).catch(() => {});
    }
  }

  onMount(async () => {
    applyBackground(await loadConfig());

    const t = {};
    term = new Terminal({
      fontFamily: t.fontFamily || "JetBrains Mono, Consolas, monospace",
      fontSize: t.fontSize || 14,
      cursorBlink: true,
      allowTransparency: true,
      theme: { background: "rgba(0,0,0,0)" },
    });
    fit = new FitAddon();
    term.loadAddon(fit);
    term.open(termEl);
    fit.fit();

    new ResizeObserver(sendResize).observe(termEl);
    term.onData((d) => {
      if (invoke && sessionId) invoke("ssh_send", { sessionId, data: d }).catch(() => {});
    });

    if (!listen) return;

    await listen("ssh-data", (e) => {
      if (e.payload.session_id === sessionId) term.write(new Uint8Array(e.payload.bytes));
    });
    await listen("ssh-closed", (e) => {
      if (e.payload === sessionId) {
        term.writeln("\r\n[disconnected]");
        status = "disconnected";
      }
    });
    await listen("ssh-hostkey-changed", (e) => {
      term.writeln(`\r\n[WARNING] server host key changed: ${e.payload.fingerprint}`);
      status = "host key changed!";
    });
    await listen("ssh-hostkey-prompt", (e) => {
      hostkeyFp = e.payload.fingerprint;
      hostkeySession = e.payload.session_id;
      showModal = true;
    });
  });
</script>

<div id="bg"></div>

<div id="bar">
  <input class="host" placeholder="host / IP" bind:value={host} />
  <input class="port" bind:value={port} />
  <input class="user" placeholder="user" bind:value={user} />
  <input class="pass" type="password" placeholder="password" bind:value={password} />
  <button onclick={connect}>Connect</button>
  <span id="status">{status}</span>
</div>

<div id="terminal" bind:this={termEl}></div>

{#if showModal}
  <div id="modal" class="show">
    <div class="card">
      <h3>Unknown host key</h3>
      <p>Trust this server's fingerprint on first use (TOFU)?</p>
      <code>{hostkeyFp}</code>
      <div class="row">
        <button class="no" onclick={() => decide(false)}>Reject</button>
        <button class="ok" onclick={() => decide(true)}>Trust</button>
      </div>
    </div>
  </div>
{/if}

<style>
  #bar {
    position: fixed;
    top: 0; left: 0; right: 0;
    height: 42px;
    z-index: 2;
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 10px;
    box-sizing: border-box;
    background: var(--bar);
    backdrop-filter: blur(6px);
  }
  #bar input {
    background: var(--field);
    border: 1px solid var(--border);
    color: var(--fg);
    border-radius: 5px;
    padding: 5px 7px;
    font: 12px system-ui;
  }
  .host { width: 120px; } .port { width: 56px; } .user { width: 90px; } .pass { width: 130px; }
  #bar button {
    background: var(--accent);
    border: 0;
    color: #fff;
    border-radius: 5px;
    padding: 6px 12px;
    cursor: pointer;
    font: 12px system-ui;
  }
  #status { margin-left: auto; opacity: 0.8; }
  #terminal {
    position: fixed;
    top: 42px; left: 0; right: 0; bottom: 0;
    z-index: 1;
    padding: 8px;
    box-sizing: border-box;
  }
  #terminal :global(.xterm) { height: 100%; }
  #modal {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: grid;
    place-items: center;
    background: rgba(0, 0, 0, 0.55);
  }
  .card {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 10px;
    padding: 18px 20px;
    max-width: 460px;
  }
  .card h3 { margin: 0 0 8px; }
  .card code { word-break: break-all; background: var(--field); padding: 2px 5px; border-radius: 4px; }
  .card .row { margin-top: 14px; display: flex; gap: 8px; justify-content: flex-end; }
  .card button { border: 0; border-radius: 5px; padding: 7px 14px; cursor: pointer; }
  .card .ok { background: var(--accent); color: #fff; }
  .card .no { background: var(--border); color: var(--fg); }
</style>
