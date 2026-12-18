<script>
  import Terminal from "./Terminal.svelte";
  import { api } from "./ipc.js";
  import {
    sessions,
    workspaces,
    activeWs,
    dragWs,
    dragPane,
    dragHost,
    linkState,
    focusPane,
    splitWith,
    movePane,
    movePaneToEdge,
    setRatio,
    removeSession,
    markClosing,
    reconnectNow,
    cancelReconnect,
  } from "./state.js";
  import { computeRects } from "./layout.js";

  export let onConnectHostSplit; // (targetSid, side, host) => void

  let boxEl;
  // Active workspace's tree drives which terminals show and where. Every
  // session stays mounted (scrollback survives); off-workspace ones are hidden.
  $: ws = $workspaces.find((w) => w.id === $activeWs) || null;
  $: root = ws ? ws.layout : null;
  $: geo = root ? computeRects(root) : { rects: {}, dividers: [] };
  $: rects = geo.rects;
  $: dividers = geo.dividers;
  $: focusedSid = ws ? ws.focused : null;
  $: isSplit = !!root && root.t === "split";

  $: if (!$dragWs && !$dragPane && !$dragHost) hoverPane = null;

  async function closePane(sid) {
    markClosing(sid);
    await api.sshClose(sid).catch(() => {});
    removeSession(sid);
  }

  // --- divider resize ---
  let drag = null;
  function startResize(e, d) {
    const r = boxEl.getBoundingClientRect();
    drag = { d, cl: r.left, ct: r.top, cw: r.width, ch: r.height };
    e.preventDefault();
  }
  function onMove(e) {
    if (!drag) return;
    const { d, cl, ct, cw, ch } = drag;
    const ratio =
      d.dir === "row"
        ? (e.clientX - cl - (d.box.x / 100) * cw) / ((d.box.w / 100) * cw)
        : (e.clientY - ct - (d.box.y / 100) * ch) / ((d.box.h / 100) * ch);
    setRatio(d.id, ratio);
  }
  function onUp() {
    drag = null;
  }

  function divStyle(d) {
    const b = d.box;
    if (d.dir === "row") {
      const x = b.x + b.w * d.r;
      return `left:calc(${x}% - 3px); top:${b.y}%; width:6px; height:${b.h}%; cursor:col-resize`;
    }
    const y = b.y + b.h * d.r;
    return `top:calc(${y}% - 3px); left:${b.x}%; height:6px; width:${b.w}%; cursor:row-resize`;
  }

  // --- drag a tab onto a pane to split; the preview shows where it lands ---
  let hoverPane = null;
  let hoverSide = "right";

  function sideFromEvent(e, el) {
    const r = el.getBoundingClientRect();
    const px = (e.clientX - r.left) / r.width;
    const py = (e.clientY - r.top) / r.height;
    const d = [
      ["left", px],
      ["right", 1 - px],
      ["top", py],
      ["bottom", 1 - py],
    ].sort((a, b) => a[1] - b[1]);
    return d[0][0];
  }
  function onDragOver(e, sid) {
    e.preventDefault();
    hoverPane = sid;
    hoverSide = sideFromEvent(e, e.currentTarget);
    edgeSide = null;
  }
  function onDrop(e, sid) {
    e.preventDefault();
    const side = sideFromEvent(e, e.currentTarget);
    const host = $dragHost;
    const pane = $dragPane;
    const ws = $dragWs;
    dragWs.set(null);
    dragPane.set(null);
    dragHost.set(null);
    hoverPane = null;
    if (host) onConnectHostSplit?.(sid, side, host);
    else if (pane) movePane(sid, side, pane);
    else if (ws) splitWith(sid, side, ws);
  }

  // A pane is a valid drop target for a host drag (sidebar), a tab drag (from
  // another workspace) or a pane drag (any pane but itself).
  $: canDrop = (sid) =>
    !!$dragHost || ($dragWs && $dragWs !== $activeWs) || ($dragPane && $dragPane !== sid);

  // Outer edge zones let a dragged pane become a full-side column/row (root
  // split). Only shown while dragging a pane within a multi-pane workspace.
  $: edgeActive = !!$dragPane && isSplit;
  let edgeSide = null;
  function onEdgeOver(e, side) {
    e.preventDefault();
    edgeSide = side;
    hoverPane = null;
  }
  function onEdgeDrop(e, side) {
    e.preventDefault();
    const pane = $dragPane;
    dragPane.set(null);
    edgeSide = null;
    if (pane) movePaneToEdge(side, pane);
  }
  $: if (!$dragPane) edgeSide = null;
  function previewStyle(side) {
    switch (side) {
      case "left": return "left:0; top:0; width:50%; height:100%";
      case "right": return "left:50%; top:0; width:50%; height:100%";
      case "top": return "left:0; top:0; width:100%; height:50%";
      default: return "left:0; top:50%; width:100%; height:50%";
    }
  }
</script>

<svelte:window onpointermove={onMove} onpointerup={onUp} />

<div class="panes-box" class:resizing={!!drag} bind:this={boxEl}>
  {#each $sessions as s (s.id)}
    {@const r = rects[s.id]}
    <div
      class="pane"
      class:split={isSplit}
      class:focused={isSplit && s.id === focusedSid}
      style={r ? `left:${r.x}%; top:${r.y}%; width:${r.w}%; height:${r.h}%` : "display:none"}
      onpointerdown={() => r && focusPane(s.id)}
    >
      {#if isSplit}
        <div
          class="phead"
          title="Drag to move this pane"
          draggable="true"
          ondragstart={() => dragPane.set(s.id)}
          ondragend={() => dragPane.set(null)}
        >
          <span class="ptitle">{s.title}</span>
          <button
            class="pclose"
            title="Close this pane"
            onclick={(e) => { e.stopPropagation(); closePane(s.id); }}
          >✕</button>
        </div>
      {/if}
      <div class="pbody">
        <Terminal sessionId={s.id} active={!!r && s.id === focusedSid} />
        {#if s.hostId && ($linkState[s.id] === "disconnected" || $linkState[s.id] === "reconnecting")}
          <div class="disc">
            {#if $linkState[s.id] === "reconnecting"}
              <div class="disc-msg">Reconnecting…</div>
            {:else}
              <div class="disc-msg">Disconnected</div>
              <div class="disc-actions">
                <button onclick={() => reconnectNow(s.id)}>Reconnect now</button>
                <button class="ghost" onclick={() => cancelReconnect(s.id)}>Stop</button>
              </div>
            {/if}
          </div>
        {/if}
      </div>
      {#if r && canDrop(s.id)}
        <div
          class="drop"
          ondragover={(e) => onDragOver(e, s.id)}
          ondrop={(e) => onDrop(e, s.id)}
        >
          {#if hoverPane === s.id}
            <div class="preview" style={previewStyle(hoverSide)}></div>
          {/if}
        </div>
      {/if}
    </div>
  {/each}

  {#each dividers as d (d.id)}
    <div class="divider" style={divStyle(d)} onpointerdown={(e) => startResize(e, d)}></div>
  {/each}

  {#if edgeActive}
    <div class="edge left" ondragover={(e) => onEdgeOver(e, "left")} ondrop={(e) => onEdgeDrop(e, "left")}></div>
    <div class="edge right" ondragover={(e) => onEdgeOver(e, "right")} ondrop={(e) => onEdgeDrop(e, "right")}></div>
    <div class="edge top" ondragover={(e) => onEdgeOver(e, "top")} ondrop={(e) => onEdgeDrop(e, "top")}></div>
    <div class="edge bottom" ondragover={(e) => onEdgeOver(e, "bottom")} ondrop={(e) => onEdgeDrop(e, "bottom")}></div>
    {#if edgeSide}<div class="preview edge-preview" style={previewStyle(edgeSide)}></div>{/if}
  {/if}
</div>

<style>
  .panes-box { position: relative; width: 100%; height: 100%; }
  .panes-box.resizing { user-select: none; }
  .pane {
    position: absolute;
    overflow: hidden;
    box-sizing: border-box;
    border: 1px solid transparent;
    display: flex;
    flex-direction: column;
    padding: 4px;
  }
  .pane.split { border-color: var(--border); }
  .pane.focused { border-color: var(--accent); }
  .phead {
    flex: 0 0 auto;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    height: 24px;
    padding: 0 4px 0 8px;
    font-size: 11px;
    opacity: 0.8;
    cursor: grab;
  }
  .phead:active { cursor: grabbing; }
  .ptitle { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pclose {
    background: none;
    border: 0;
    color: var(--fg);
    opacity: 0.5;
    cursor: pointer;
    font-size: 11px;
    padding: 2px 4px;
    line-height: 1;
    border-radius: 4px;
  }
  .pclose:hover { opacity: 1; background: #3a1e1e; color: #ffd7d7; }
  .pbody { flex: 1; min-height: 0; position: relative; }
  .disc {
    position: absolute; inset: 0; z-index: 7;
    display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 12px;
    background: rgba(12, 12, 18, 0.55); backdrop-filter: blur(2px);
  }
  .disc-msg { font-size: 13px; opacity: 0.9; }
  .disc-actions { display: flex; gap: 8px; }
  .disc-actions button {
    background: var(--accent); border: 0; color: #fff; border-radius: 6px;
    padding: 6px 12px; font: 12px system-ui; cursor: pointer;
  }
  .disc-actions button.ghost { background: var(--field); border: 1px solid var(--border); color: var(--fg); }
  .disc-actions button:hover { opacity: 0.9; }
  .divider {
    position: absolute;
    z-index: 4;
    background: transparent;
  }
  .divider:hover { background: rgba(108, 92, 231, 0.35); }
  .drop {
    position: absolute;
    inset: 0;
    z-index: 5;
  }
  .preview {
    position: absolute;
    background: rgba(108, 92, 231, 0.3);
    border: 2px solid var(--accent);
    box-sizing: border-box;
    pointer-events: none;
    transition: all 0.08s ease;
  }
  /* Outer drop zones: thin bands along the workspace edges for root splits. */
  .edge { position: absolute; z-index: 6; }
  .edge.left { left: 0; top: 0; width: 15%; height: 100%; }
  .edge.right { right: 0; top: 0; width: 15%; height: 100%; }
  .edge.top { left: 15%; width: 70%; top: 0; height: 15%; }
  .edge.bottom { left: 15%; width: 70%; bottom: 0; height: 15%; }
  .edge-preview { z-index: 6; }
</style>
