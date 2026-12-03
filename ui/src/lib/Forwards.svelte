<script>
  import { hosts, forwards, refreshForwards } from "./state.js";
  import { api } from "./ipc.js";

  export let onClose;

  let hostId = "";
  let kind = "local";
  let localPort = 8080;
  let remoteHost = "127.0.0.1";
  let remotePort = 80;
  let localHost = "127.0.0.1";
  let msg = "";

  refreshForwards();
  $: if (!hostId && $hosts.length) hostId = $hosts[0].id;

  function describe(m) {
    const s = m.spec;
    if (s.kind === "local") return `Local  127.0.0.1:${s.local_port} → ${s.remote_host}:${s.remote_port}`;
    if (s.kind === "remote") return `Remote  (server) :${s.remote_port} → ${s.local_host}:${s.local_port}`;
    return `SOCKS5  127.0.0.1:${s.local_port}`;
  }

  async function add() {
    msg = "";
    if (!hostId) { msg = "Pick a host."; return; }
    let spec;
    if (kind === "local") spec = { kind, local_port: +localPort, remote_host: remoteHost, remote_port: +remotePort };
    else if (kind === "remote") spec = { kind, remote_port: +remotePort, local_host: localHost, local_port: +localPort };
    else spec = { kind: "dynamic", local_port: +localPort };
    try {
      await api.forwardAdd(hostId, spec);
      await refreshForwards();
      msg = "Forward started.";
    } catch (e) {
      msg = String(e);
    }
  }

  async function remove(m) {
    try { await api.forwardRemove(m.id); await refreshForwards(); }
    catch (e) { msg = String(e); }
  }
</script>

<div class="backdrop" onclick={onClose}>
  <div class="card" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>Port forwarding</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>

    <div class="body">
      <section>
        <h4>Active</h4>
        {#each $forwards as m (m.id)}
          <div class="fw">
            <div class="meta">
              <div class="d">{describe(m)}</div>
              <div class="h">{m.host_name}</div>
            </div>
            <button class="ghost" onclick={() => remove(m)}>Stop</button>
          </div>
        {/each}
        {#if !$forwards.length}<div class="muted">No active forwards.</div>{/if}
      </section>

      <section>
        <h4>Add forward</h4>
        <label class="f"><span>Host</span>
          <select bind:value={hostId}>
            {#each $hosts as h (h.id)}<option value={h.id}>{h.name}</option>{/each}
          </select>
        </label>
        <label class="f"><span>Type</span>
          <select bind:value={kind}>
            <option value="local">Local (localhost → remote)</option>
            <option value="remote">Remote (server → local)</option>
            <option value="dynamic">Dynamic (SOCKS5 proxy)</option>
          </select>
        </label>

        {#if kind === "local"}
          <div class="two">
            <label class="f"><span>Local port</span><input type="number" min="1" max="65535" bind:value={localPort} /></label>
            <label class="f grow"><span>Remote host</span><input bind:value={remoteHost} /></label>
            <label class="f"><span>Remote port</span><input type="number" min="1" max="65535" bind:value={remotePort} /></label>
          </div>
        {:else if kind === "remote"}
          <div class="two">
            <label class="f"><span>Remote port</span><input type="number" min="1" max="65535" bind:value={remotePort} /></label>
            <label class="f grow"><span>Local host</span><input bind:value={localHost} /></label>
            <label class="f"><span>Local port</span><input type="number" min="1" max="65535" bind:value={localPort} /></label>
          </div>
        {:else}
          <label class="f"><span>SOCKS port (127.0.0.1)</span><input type="number" min="1" max="65535" bind:value={localPort} /></label>
        {/if}

        {#if msg}<p class="muted">{msg}</p>{/if}
        <div class="row"><button class="primary" onclick={add}>Start forward</button></div>
      </section>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 9; display: grid; place-items: center; background: rgba(0, 0, 0, 0.5); }
  .card { width: 560px; max-width: 94vw; max-height: 82vh; background: var(--panel); border: 1px solid var(--border); border-radius: 10px; display: flex; flex-direction: column; box-shadow: 0 12px 40px rgba(0, 0, 0, 0.4); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 14px; border-bottom: 1px solid var(--border); }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.7; }
  .body { padding: 12px 14px; overflow-y: auto; }
  section { margin-bottom: 18px; }
  h4 { margin: 0 0 8px; font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; opacity: 0.8; }
  .fw { display: flex; align-items: center; gap: 8px; padding: 8px; border-radius: 7px; }
  .fw:hover { background: rgba(108, 92, 231, 0.1); }
  .meta { flex: 1; min-width: 0; }
  .d { font-size: 12px; font-family: var(--mono, monospace); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .h { font-size: 11px; opacity: 0.55; }
  .muted { opacity: 0.55; font-size: 12px; padding: 6px 2px; }
  .f { display: flex; flex-direction: column; gap: 4px; font-size: 11px; opacity: 0.9; margin-top: 10px; }
  .f input, .f select { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 7px 8px; font: 12px system-ui; box-sizing: border-box; }
  .two { display: flex; gap: 8px; align-items: flex-end; }
  .grow { flex: 1; }
  .two .f { flex: 0 0 auto; }
  .two .f input[type="number"] { width: 92px; }
  .row { margin-top: 12px; display: flex; justify-content: flex-end; }
  .primary { background: var(--accent); border: 0; color: #fff; border-radius: 6px; padding: 8px 14px; cursor: pointer; font-size: 12px; }
  .ghost { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 6px 11px; cursor: pointer; font-size: 12px; }
</style>
