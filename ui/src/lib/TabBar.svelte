<script>
  import { sessions, activeSession, removeSession } from "./state.js";
  import { api } from "./ipc.js";

  export let onDuplicate; // (session) => void

  async function close(s) {
    await api.sshClose(s.id).catch(() => {});
    removeSession(s.id);
  }
</script>

<div class="tabs">
  {#each $sessions as s (s.id)}
    <div class="tab" class:active={s.id === $activeSession} onclick={() => activeSession.set(s.id)}>
      <span class="t">{s.title}</span>
      {#if s.hostId}
        <button class="ic" title="Duplicate" onclick={(e) => { e.stopPropagation(); onDuplicate(s); }}>⎘</button>
      {/if}
      <button class="ic x" title="Close" onclick={(e) => { e.stopPropagation(); close(s); }}>✕</button>
    </div>
  {/each}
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
    max-width: 200px;
    cursor: pointer;
    border-right: 1px solid var(--border);
    font-size: 12px;
    opacity: 0.7;
    white-space: nowrap;
  }
  .tab.active { opacity: 1; background: rgba(108, 92, 231, 0.2); }
  .t { overflow: hidden; text-overflow: ellipsis; }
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
</style>
