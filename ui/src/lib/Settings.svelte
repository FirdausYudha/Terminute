<script>
  import { api } from "./ipc.js";
  import { currentTheme, updateTheme } from "./appearance.js";
  import { refreshHosts } from "./state.js";

  export let onClose;

  let tab = "appearance";
  let draft = structuredClone(currentTheme() || {});
  let presets = [];

  let backupPw = "";
  let importPw = "";
  let msg = "";

  // Auto-reconnect delay (seconds). Stored in localStorage; read by state.js.
  let reconnectSecs = Number(localStorage.getItem("reconnectSecs"));
  if (!Number.isFinite(reconnectSecs) || reconnectSecs < 0) reconnectSecs = 5;
  function saveReconnect() {
    let n = Math.floor(Number(reconnectSecs));
    if (!Number.isFinite(n) || n < 0) n = 0;
    reconnectSecs = n;
    try { localStorage.setItem("reconnectSecs", String(n)); } catch (_) {}
  }

  async function doExport(withSecrets) {
    msg = "";
    try {
      const saved = await api.exportHosts(withSecrets, withSecrets ? backupPw : null);
      msg = saved ? "Exported." : "Cancelled.";
    } catch (e) {
      msg = String(e);
    }
  }
  async function doImport() {
    msg = "";
    try {
      const imported = await api.importHosts(importPw || null);
      if (imported) {
        await refreshHosts();
        msg = "Imported.";
      } else {
        msg = "Cancelled.";
      }
    } catch (e) {
      msg = String(e);
    }
  }

  api.themePresets().then((p) => (presets = p)).catch(() => {});

  function commit() {
    draft = draft;
    updateTheme(structuredClone(draft));
  }

  function usePreset(p) {
    draft = structuredClone(p);
    updateTheme(structuredClone(draft));
  }

  async function pickBg() {
    msg = "";
    try {
      const path = await api.chooseBackground();
      if (path) {
        draft.background.image = path;
        commit();
      }
    } catch (e) {
      msg = String(e);
    }
  }
  function clearBg() {
    draft.background.image = null;
    commit();
  }
  const positions = [
    "center", "top", "bottom", "left", "right",
    "top-left", "top-right", "bottom-left", "bottom-right",
  ];

  const chromeHex = [
    ["accent", "Accent"],
    ["panel", "Panel"],
    ["field", "Field"],
    ["border", "Border"],
    ["fg", "Text"],
  ];
  // Curated dropdowns (no free typing). Values match the bundled presets so the
  // select stays in sync when a preset is applied; an unlisted value shows as
  // "Custom".
  const bgOptions = [
    ["Midnight (dark blue)", "radial-gradient(1100px 760px at 72% 16%, rgba(27, 60, 120, 0.55), rgba(0, 0, 0, 0)), linear-gradient(160deg, #0c1a3a 0%, #0a1026 58%, #070b1a 100%)"],
    ["Daylight (light)", "linear-gradient(160deg, #eef1f8 0%, #e3e8f5 100%)"],
    ["Black", "#000000"],
    ["Charcoal", "#0e0e14"],
    ["Deep purple", "linear-gradient(160deg, #1a1030 0%, #0a0618 100%)"],
    ["Ocean", "linear-gradient(160deg, #0b2a3a 0%, #071a26 100%)"],
  ];
  const barOptions = [
    ["Dark translucent", "rgba(28, 28, 38, 0.82)"],
    ["Black translucent", "rgba(0, 0, 0, 0.95)"],
    ["White translucent", "rgba(255, 255, 255, 0.85)"],
    ["Solid dark", "#14141c"],
    ["Transparent", "rgba(0, 0, 0, 0)"],
  ];
  const uiFonts = [
    ["System UI", "system-ui, sans-serif"],
    ["Inter", "Inter, system-ui, sans-serif"],
    ["Segoe UI", "Segoe UI, system-ui, sans-serif"],
    ["Arial", "Arial, sans-serif"],
    ["Georgia (serif)", "Georgia, serif"],
    ["Monospace", "ui-monospace, monospace"],
  ];
  const termFonts = [
    ["JetBrains Mono", "JetBrains Mono, Consolas, monospace"],
    ["Consolas", "Consolas, monospace"],
    ["Cascadia Code", "Cascadia Code, Consolas, monospace"],
    ["Fira Code", "Fira Code, Consolas, monospace"],
    ["Source Code Pro", "Source Code Pro, Consolas, monospace"],
    ["Courier New", "Courier New, monospace"],
  ];
  const has = (opts, v) => opts.some(([, val]) => val === v);
  const ansiNames = [
    "black", "red", "green", "yellow", "blue", "magenta", "cyan", "white",
    "br black", "br red", "br green", "br yellow", "br blue", "br magenta", "br cyan", "br white",
  ];
</script>

<div class="backdrop" onclick={onClose}>
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>Settings</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>
    <nav>
      <button class:on={tab === "appearance"} onclick={() => (tab = "appearance")}>Appearance</button>
      <button class:on={tab === "background"} onclick={() => (tab = "background")}>Background</button>
      <button class:on={tab === "connection"} onclick={() => (tab = "connection")}>Connection</button>
      <button class:on={tab === "backup"} onclick={() => (tab = "backup")}>Backup</button>
    </nav>

    <div class="body">
      {#if tab === "appearance" && draft.ui}
        <section>
          <h4>Presets</h4>
          <div class="presets">
            {#each presets as p (p.name)}
              <button class="preset" onclick={() => usePreset(p)}>{p.name}</button>
            {/each}
          </div>
        </section>

        <section>
          <h4>App colors</h4>
          <div class="grid">
            {#each chromeHex as [key, label]}
              <label class="sw"><input type="color" bind:value={draft.ui[key]} oninput={commit} /><span>{label}</span></label>
            {/each}
          </div>
          <label class="free"><span>Workspace background</span>
            <select bind:value={draft.ui.bg} onchange={commit}>
              {#if !has(bgOptions, draft.ui.bg)}<option value={draft.ui.bg}>Custom</option>{/if}
              {#each bgOptions as [label, val]}<option value={val}>{label}</option>{/each}
            </select>
          </label>
          <label class="free"><span>Top bar</span>
            <select bind:value={draft.ui.bar} onchange={commit}>
              {#if !has(barOptions, draft.ui.bar)}<option value={draft.ui.bar}>Custom</option>{/if}
              {#each barOptions as [label, val]}<option value={val}>{label}</option>{/each}
            </select>
          </label>
          <label class="free"><span>UI font</span>
            <select bind:value={draft.ui_font} onchange={commit}>
              {#if !has(uiFonts, draft.ui_font)}<option value={draft.ui_font}>Custom</option>{/if}
              {#each uiFonts as [label, val]}<option value={val}>{label}</option>{/each}
            </select>
          </label>
        </section>

        <section>
          <h4>Terminal</h4>
          <div class="grid">
            <label class="sw"><input type="color" bind:value={draft.terminal.fg} oninput={commit} /><span>Text</span></label>
            <label class="sw"><input type="color" bind:value={draft.terminal.cursor} oninput={commit} /><span>Cursor</span></label>
          </div>
          <div class="two">
            <label class="free grow"><span>Font family</span>
              <select bind:value={draft.terminal.font_family} onchange={commit}>
                {#if !has(termFonts, draft.terminal.font_family)}<option value={draft.terminal.font_family}>Custom</option>{/if}
                {#each termFonts as [label, val]}<option value={val}>{label}</option>{/each}
              </select>
            </label>
            <label class="free size"><span>Size</span><input type="number" min="6" max="48" bind:value={draft.terminal.font_size} oninput={commit} /></label>
          </div>
          <h5>ANSI palette</h5>
          <div class="ansi">
            {#each ansiNames as name, i}
              <label class="sw"><input type="color" bind:value={draft.terminal.ansi[i]} oninput={commit} /><span>{name}</span></label>
            {/each}
          </div>
        </section>

        {#if draft.sidebar}
          <section>
            <h4>Sidebar glass</h4>
            <label class="slider"><span>Opacity (higher = solid) - {draft.sidebar.opacity.toFixed(2)}</span>
              <input type="range" min="0" max="1" step="0.02" bind:value={draft.sidebar.opacity} oninput={commit} /></label>
            <label class="slider"><span>Dim - {draft.sidebar.dim.toFixed(2)}</span>
              <input type="range" min="0" max="1" step="0.02" bind:value={draft.sidebar.dim} oninput={commit} /></label>
            <label class="slider"><span>Blur - {draft.sidebar.blur}px</span>
              <input type="range" min="0" max="40" step="1" bind:value={draft.sidebar.blur} oninput={commit} /></label>
          </section>
        {/if}
      {/if}

      {#if tab === "background" && draft.background}
        <section>
          <h4>Image</h4>
          <div class="row">
            <button class="preset" onclick={pickBg}>Choose image…</button>
            {#if draft.background.image}
              <button class="preset" onclick={clearBg}>Clear</button>
            {/if}
          </div>
          {#if draft.background.image}
            <div class="two" style="margin-top:10px">
              <label class="free grow"><span>Fit</span>
                <select bind:value={draft.background.fit} onchange={commit}>
                  <option value="cover">Cover</option>
                  <option value="contain">Contain</option>
                  <option value="tile">Tile</option>
                </select>
              </label>
              <label class="free grow"><span>Position</span>
                <select bind:value={draft.background.position} onchange={commit}>
                  {#each positions as p}<option value={p}>{p}</option>{/each}
                </select>
              </label>
            </div>
          {/if}
        </section>

        <section>
          <h4>Effects</h4>
          <label class="slider"><span>Dim (image opacity) - {draft.background.opacity.toFixed(2)}</span>
            <input type="range" min="0" max="1" step="0.05" bind:value={draft.background.opacity} oninput={commit} /></label>
          <label class="slider"><span>Blur - {draft.background.blur}px</span>
            <input type="range" min="0" max="20" step="1" bind:value={draft.background.blur} oninput={commit} /></label>
          <label class="slider"><span>Vignette - {draft.background.vignette.toFixed(2)}</span>
            <input type="range" min="0" max="1" step="0.05" bind:value={draft.background.vignette} oninput={commit} /></label>
          <div class="two">
            <label class="sw"><input type="color" bind:value={draft.background.tint.color} oninput={commit} /><span>Tint</span></label>
            <label class="slider grow"><span>Tint strength - {draft.background.tint.strength.toFixed(2)}</span>
              <input type="range" min="0" max="1" step="0.05" bind:value={draft.background.tint.strength} oninput={commit} /></label>
          </div>
        </section>
      {/if}
      {#if tab === "connection"}
        <section>
          <h4>Auto-reconnect</h4>
          <label class="free"><span>Reconnect delay (seconds, 0 = off)</span>
            <input type="number" min="0" max="600" bind:value={reconnectSecs} onchange={saveReconnect} /></label>
          <p class="muted">When a connection drops unexpectedly, Terminute waits this long, then reconnects. Set 0 to reconnect only with the button on the pane.</p>
        </section>
      {/if}
      {#if tab === "backup"}
        <section>
          <h4>Export</h4>
          <button class="preset" onclick={() => doExport(false)}>Export hosts (no secrets)</button>
          <div class="two" style="margin-top:10px; align-items:flex-end">
            <label class="free grow"><span>Backup password</span>
              <input type="password" bind:value={backupPw} placeholder="required for encrypted" /></label>
            <button class="preset" onclick={() => doExport(true)}>Encrypted backup</button>
          </div>
        </section>
        <section>
          <h4>Import</h4>
          <label class="free"><span>Password (if encrypted backup)</span>
            <input type="password" bind:value={importPw} /></label>
          <button class="preset" style="margin-top:10px" onclick={doImport}>Import from file…</button>
        </section>
      {/if}
      {#if msg}<p class="muted">{msg}</p>{/if}
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 9; display: flex; justify-content: flex-end; background: rgba(0, 0, 0, 0.45); }
  .panel { width: 380px; max-width: 92vw; height: 100%; background: var(--panel); border-left: 1px solid var(--border); display: flex; flex-direction: column; box-shadow: -8px 0 24px rgba(0, 0, 0, 0.35); }
  header { display: flex; align-items: center; justify-content: space-between; padding: 12px 14px; border-bottom: 1px solid var(--border); }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.7; }
  nav { display: flex; gap: 4px; padding: 8px 10px; border-bottom: 1px solid var(--border); }
  nav button { flex: 1; background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 6px; cursor: pointer; font-size: 12px; opacity: 0.8; }
  nav button.on { background: var(--accent); color: #fff; opacity: 1; border-color: transparent; }
  .body { flex: 1; overflow-y: auto; padding: 12px 14px; }
  section { margin-bottom: 18px; }
  h4 { margin: 0 0 8px; font-size: 12px; text-transform: uppercase; letter-spacing: 0.04em; opacity: 0.8; }
  h5 { margin: 12px 0 6px; font-size: 11px; opacity: 0.7; }
  .presets { display: flex; gap: 6px; flex-wrap: wrap; }
  .preset { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 6px 10px; cursor: pointer; font-size: 12px; }
  .grid { display: flex; flex-wrap: wrap; gap: 10px; }
  .sw { display: flex; flex-direction: column; align-items: center; gap: 3px; font-size: 10px; opacity: 0.8; width: 54px; }
  .sw input { width: 44px; height: 28px; border: 1px solid var(--border); border-radius: 5px; background: none; padding: 0; cursor: pointer; }
  .sw span { white-space: nowrap; }
  .free { display: flex; flex-direction: column; gap: 4px; font-size: 11px; opacity: 0.85; margin-top: 10px; }
  .free input { background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 7px 8px; font: 12px system-ui; }
  .two { display: flex; gap: 10px; }
  .grow { flex: 1; }
  .size { width: 72px; }
  .ansi { display: flex; flex-wrap: wrap; gap: 8px; }
  .muted { opacity: 0.55; font-size: 12px; }
  .row { display: flex; gap: 6px; flex-wrap: wrap; }
  select { width: 100%; box-sizing: border-box; background: var(--field); border: 1px solid var(--border); color: var(--fg); border-radius: 6px; padding: 7px 8px; font: 12px system-ui; }
  .slider { display: flex; flex-direction: column; gap: 5px; font-size: 11px; opacity: 0.85; margin-top: 10px; }
  .slider input[type="range"] { width: 100%; accent-color: var(--accent); }
  .two { align-items: flex-end; }
</style>
