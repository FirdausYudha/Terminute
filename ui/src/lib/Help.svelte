<script>
  import { api } from "./ipc.js";

  export let onClose;

  const REPO = "https://github.com/FirdausYudha/Terminute";

  const keys = [
    ["New host", "Ctrl+Shift+N"],
    ["Close tab", "Ctrl+Shift+W"],
    ["Next / previous tab", "Ctrl+Tab / Ctrl+Shift+Tab"],
    ["Select tab 1-9", "Ctrl+1 ... Ctrl+9"],
    ["Toggle sidebar", "Ctrl+Shift+B"],
    ["Lock vault", "Ctrl+Shift+L"],
    ["Settings", "Ctrl+,"],
    ["Capture code (with background)", "Ctrl+Shift+S"],
    ["Capture code (no background)", "Ctrl+Alt+S"],
    ["Force stop process", "Ctrl+C"],
    ["Pause process", "Ctrl+Z"],
  ];
</script>

<div class="backdrop" onclick={onClose}>
  <div class="panel" onclick={(e) => e.stopPropagation()}>
    <header>
      <strong>Help &amp; hotkeys</strong>
      <button class="x" onclick={onClose}>✕</button>
    </header>
    <div class="body">
      <table>
        {#each keys as [label, key]}
          <tr><td>{label}</td><td><kbd>{key}</kbd></td></tr>
        {/each}
      </table>
      <button class="repo" onclick={() => api.openUrl(REPO).catch(() => {})}>
        Open the project on GitHub
      </button>
    </div>
  </div>
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 8; display: grid; place-items: center; background: rgba(0, 0, 0, 0.55); }
  .panel {
    background: var(--panel);
    border: 1px solid var(--border);
    border-radius: 12px;
    width: 400px;
    max-height: 86vh;
    overflow-y: auto;
  }
  header {
    display: flex; align-items: center; justify-content: space-between;
    padding: 14px 16px; border-bottom: 1px solid var(--border);
  }
  .x { background: none; border: 0; color: var(--fg); cursor: pointer; font-size: 14px; opacity: 0.6; }
  .x:hover { opacity: 1; }
  .body { padding: 12px 16px 16px; }
  table { width: 100%; border-collapse: collapse; }
  td { padding: 6px 0; font-size: 12px; vertical-align: middle; }
  td:last-child { text-align: right; }
  kbd {
    background: var(--field);
    border: 1px solid var(--border);
    border-radius: 5px;
    padding: 2px 7px;
    font: 11px ui-monospace, monospace;
  }
  .repo {
    margin-top: 14px; width: 100%;
    background: var(--accent); border: 0; color: #fff;
    border-radius: 7px; padding: 9px; cursor: pointer; font: 12px system-ui;
  }
</style>
