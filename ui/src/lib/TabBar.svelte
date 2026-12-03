<script>
  import { sessions, workspaces, activeWs, dragWs, broadcast, closeWorkspace } from "./state.js";
  import { sessionsIn } from "./layout.js";

  export let onDuplicate; // (session) => void

  const focusedSession = (w) =>
    $sessions.find((x) => x.id === w.focused) ||
    $sessions.find((x) => x.id === sessionsIn(w.layout)[0]) ||
    null;

  function title(w) {
    const n = sessionsIn(w.layout).length;
    const s = focusedSession(w);
    const base = s ? s.title : "Session";
    return n > 1 ? `${base} +${n - 1}` : base;
  }
  const count = (w) => sessionsIn(w.layout).length;

  $: activeWorkspace = $workspaces.find((w) => w.id === $activeWs) || null;
  $: splitCount = activeWorkspace ? sessionsIn(activeWorkspace.layout).length : 0;
</script>

<div class="tabs">
  {#each $workspaces as w (w.id)}
    <div
      class="tab"
      class:active={w.id === $activeWs}
      draggable="true"
      ondragstart={() => dragWs.set(w.id)}
      ondragend={() => dragWs.set(null)}
      onclick={() => activeWs.set(w.id)}
      title="Drag onto a pane to split"
    >
      <span class="t">{title(w)}</span>
      {#if count(w) > 1}
        <span class="badge">{count(w)}</span>
      {:else if focusedSession(w)?.hostId}
        <button
          class="ic"
          title="Duplicate"
          onclick={(e) => { e.stopPropagation(); onDuplicate(focusedSession(w)); }}
        >⎘</button>
      {/if}
      <button
        class="ic x"
        title="Close tab"
        onclick={(e) => { e.stopPropagation(); closeWorkspace(w.id); }}
      >✕</button>
    </div>
  {/each}

  {#if splitCount > 1}
    <button
      class="bcast"
      class:on={$broadcast}
      title="Broadcast keystrokes to every pane"
      onclick={() => broadcast.update((b) => !b)}
    >
      ◉ Broadcast
    </button>
  {/if}
</div>

<style>
  .tabs {
    display: flex;
    gap: 2px;
    height: 34px;
    align-items: stretch;
    background: rgba(20, 20, 28, 0.72);
    border-bottom: 1px solid var(--border);
    overflow-x: auto;
  }
  .tab {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 0 8px 0 12px;
    max-width: 220px;
    cursor: pointer;
    border-right: 1px solid var(--border);
    font-size: 12px;
    opacity: 0.7;
    white-space: nowrap;
  }
  .tab.active { opacity: 1; background: rgba(108, 92, 231, 0.2); }
  .t { overflow: hidden; text-overflow: ellipsis; }
  .badge {
    background: rgba(108, 92, 231, 0.4);
    border-radius: 9px;
    padding: 1px 7px;
    font-size: 10px;
  }
  .ic {
    background: none;
    border: 0;
    color: var(--fg);
    opacity: 0.55;
    cursor: pointer;
    font-size: 12px;
    padding: 2px;
    line-height: 1;
  }
  .ic:hover { opacity: 1; }
  .bcast {
    margin-left: auto;
    align-self: center;
    background: none;
    border: 1px solid var(--border);
    color: var(--fg);
    opacity: 0.7;
    border-radius: 6px;
    padding: 3px 9px;
    margin-right: 6px;
    cursor: pointer;
    font-size: 11px;
    white-space: nowrap;
  }
  .bcast.on {
    opacity: 1;
    background: rgba(108, 92, 231, 0.25);
    border-color: var(--accent);
  }
</style>
