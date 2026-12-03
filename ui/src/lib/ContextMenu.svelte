<script>
  import { onMount } from "svelte";

  export let x = 0;
  export let y = 0;
  export let items = []; // [{label, hint, fn, disabled, danger} | {sep:true}]
  export let onClose;

  let menuEl;
  let px = x, py = y;

  function clamp() {
    if (!menuEl) return;
    const r = menuEl.getBoundingClientRect();
    px = Math.max(6, Math.min(x, window.innerWidth - r.width - 6));
    py = Math.max(6, Math.min(y, window.innerHeight - r.height - 6));
  }
  onMount(clamp);

  function run(it) {
    if (it.disabled) return;
    onClose();
    it.fn?.();
  }
</script>

<div
  class="backdrop"
  onclick={onClose}
  oncontextmenu={(e) => { e.preventDefault(); onClose(); }}
></div>
<div class="menu" bind:this={menuEl} style="left:{px}px; top:{py}px">
  {#each items as it}
    {#if it.sep}
      <div class="sep"></div>
    {:else}
      <button class:danger={it.danger} disabled={it.disabled} onclick={() => run(it)}>
        <span>{it.label}</span>
        {#if it.hint}<span class="hint">{it.hint}</span>{/if}
      </button>
    {/if}
  {/each}
</div>

<style>
  .backdrop { position: fixed; inset: 0; z-index: 30; }
  .menu {
    position: fixed;
    z-index: 31;
    min-width: 210px;
    /* opaque floor so the terminal never shows through */
    background: linear-gradient(var(--panel), var(--panel)), #1c1c26;
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 5px;
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    background: none;
    border: 0;
    color: var(--fg);
    text-align: left;
    padding: 7px 10px;
    border-radius: 6px;
    cursor: pointer;
    font: 12px system-ui;
  }
  .menu button:hover:not(:disabled) { background: rgba(108, 92, 231, 0.2); }
  .menu button:disabled { opacity: 0.38; cursor: default; }
  .menu button.danger:hover:not(:disabled) { background: #3a1e1e; color: #ffd7d7; }
  .hint { opacity: 0.45; font-size: 11px; }
  .sep { height: 1px; background: var(--border); margin: 5px 6px; opacity: 0.6; }
</style>
