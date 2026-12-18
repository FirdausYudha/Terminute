import { writable, derived, get } from "svelte/store";
import { api } from "./ipc.js";
import { getTerm } from "./terminals.js";
import { leaf, sessionsIn, mapLeaf, prune, setR, insertBeside } from "./layout.js";

export const vaultState = writable({ unlocked: false, current: null, vaults: [] });
export const hosts = writable([]); // HostMeta[]
export const groups = writable([]); // Group[]

// All open SSH connections: { id, title, hostId }.
export const sessions = writable([]);

// Tabs. Each workspace owns a split tree of sessions; a single-session tab is
// just a one-leaf workspace. { id, layout: <tree>, focused: sessionId }.
export const workspaces = writable([]);
export const activeWs = writable(null);

// Keystroke broadcast to every pane of the active workspace.
export const broadcast = writable(false);
// A workspace tab being dragged (drives the split drop zones).
export const dragWs = writable(null);
// A single pane (session id) being dragged within/between workspaces.
export const dragPane = writable(null);
// A saved host being dragged from the sidebar (opens as a split on drop).
export const dragHost = writable(null); // { id, name } | null

// Per-session link status: "connected" | "disconnected" | "reconnecting".
// Drives the pane's reconnect overlay. Absent means connected/unknown.
export const linkState = writable({});

// The focused session of the active workspace. Read-only here; change it with
// focusPane / selectWorkspaceByIndex / cycleWorkspace.
export const activeSession = derived([workspaces, activeWs], ([$ws, $a]) => {
  const w = $ws.find((x) => x.id === $a);
  return w ? w.focused : null;
});

let _wid = 0; // workspace id counter
let _nid = 0; // split-node id counter

// Hosts with a connect in flight: [{ id, name }].
export const connecting = writable([]);

export const snippets = writable([]);
export async function refreshSnippets() {
  snippets.set(await api.snippetList());
}

export const forwards = writable([]);
export async function refreshForwards() {
  forwards.set(await api.forwardList());
}

export async function refreshVault() {
  const st = await api.vaultStatus();
  vaultState.set(st);
  if (st.unlocked) await refreshHosts();
}

export async function refreshHosts() {
  const [h, g] = await Promise.all([api.hostList(), api.groupList()]);
  hosts.set(h);
  groups.set(g);
}

// A new connection opens as its own single-pane workspace tab.
export function addSession(session) {
  sessions.update((s) => [...s, session]);
  const w = { id: `ws-${++_wid}`, layout: leaf(session.id), focused: session.id };
  workspaces.update((list) => [...list, w]);
  activeWs.set(w.id);
  linkState.update((m) => ({ ...m, [session.id]: "connected" }));
}

// Open a new session as a split beside an existing pane (used when a host is
// dragged from the sidebar onto an open terminal). Falls back to its own tab if
// the target pane has gone away.
export function addSessionSplit(session, targetSid, side) {
  const list = get(workspaces);
  const tgt = list.find((w) => sessionsIn(w.layout).includes(targetSid));
  if (!tgt) return addSession(session);
  sessions.update((s) => [...s, session]);
  const layout = insertBeside(tgt.layout, targetSid, leaf(session.id), side, ++_nid);
  workspaces.set(list.map((w) => (w.id === tgt.id ? { ...w, layout, focused: session.id } : w)));
  activeWs.set(tgt.id);
  linkState.update((m) => ({ ...m, [session.id]: "connected" }));
}

// Remove a session: prune it from its workspace, drop the workspace if it
// empties, and keep a valid active workspace.
export function removeSession(id) {
  clearTimeout(reconnectTimers[id]);
  delete reconnectTimers[id];
  linkState.update((m) => { const n = { ...m }; delete n[id]; return n; });
  sessions.update((list) => list.filter((s) => s.id !== id));
  workspaces.update((list) => {
    const out = [];
    for (const w of list) {
      if (!sessionsIn(w.layout).includes(id)) {
        out.push(w);
        continue;
      }
      const pl = prune(w.layout, id);
      if (!pl) continue; // workspace emptied
      const focused = w.focused === id ? sessionsIn(pl)[0] : w.focused;
      out.push({ ...w, layout: pl, focused });
    }
    return out;
  });
  activeWs.update((a) => {
    const list = get(workspaces);
    if (list.some((w) => w.id === a)) return a;
    return list.length ? list[list.length - 1].id : null;
  });
}

export function workspaceSessionIds(wsId) {
  const w = get(workspaces).find((x) => x.id === wsId);
  return w ? sessionsIn(w.layout) : [];
}

// Close a whole workspace tab (all of its sessions).
export async function closeWorkspace(wsId) {
  for (const sid of workspaceSessionIds(wsId)) {
    markClosing(sid);
    await api.sshClose(sid).catch(() => {});
    removeSession(sid);
  }
}

// --- Auto-reconnect -------------------------------------------------------
// A dropped SSH shell (not closed by the user) reconnects under the same
// session id after a delay the user sets (localStorage "reconnectSecs", 0 = off).
const reconnectTimers = {}; // session id -> setTimeout handle
const closingIds = new Set(); // sessions the user is deliberately closing

// Mark a session as being closed on purpose, so its ssh-closed event does not
// trigger a reconnect. Call before api.sshClose.
export function markClosing(id) {
  closingIds.add(id);
  clearTimeout(reconnectTimers[id]);
}

function reconnectSecs() {
  const n = Number(localStorage.getItem("reconnectSecs"));
  return Number.isFinite(n) && n >= 0 ? n : 5;
}

// Called by terminals.js when a shell's stream ends. Decides reconnect vs.
// intentional close.
export function handleClosed(id) {
  if (closingIds.has(id)) {
    closingIds.delete(id);
    return;
  }
  scheduleReconnect(id);
}

export function scheduleReconnect(id) {
  const s = get(sessions).find((x) => x.id === id);
  linkState.update((m) => ({ ...m, [id]: "disconnected" }));
  if (!s || !s.hostId) return; // local shells / ad-hoc: no credentials to retry
  const secs = reconnectSecs();
  if (secs <= 0) return; // auto-reconnect off; the manual button still works
  clearTimeout(reconnectTimers[id]);
  reconnectTimers[id] = setTimeout(() => reconnectNow(id), secs * 1000);
}

export async function reconnectNow(id) {
  clearTimeout(reconnectTimers[id]);
  const s = get(sessions).find((x) => x.id === id);
  if (!s || !s.hostId) return;
  linkState.update((m) => ({ ...m, [id]: "reconnecting" }));
  getTerm(id)?.reset();
  try {
    await api.sshReconnect(id, s.hostId);
    linkState.update((m) => ({ ...m, [id]: "connected" }));
  } catch (_) {
    linkState.update((m) => ({ ...m, [id]: "disconnected" }));
    scheduleReconnect(id); // keep retrying on the same interval
  }
}

// Stop trying to reconnect this session (leaves the pane showing disconnected).
export function cancelReconnect(id) {
  clearTimeout(reconnectTimers[id]);
  linkState.update((m) => { const n = { ...m }; delete n[id]; return n; });
}

// Focus a pane by session id; makes its workspace the active tab.
export function focusPane(sid) {
  const w = get(workspaces).find((x) => sessionsIn(x.layout).includes(sid));
  if (!w) return;
  workspaces.update((list) =>
    list.map((x) => (x.id === w.id ? { ...x, focused: sid } : x)));
  activeWs.set(w.id);
}

export function selectWorkspaceByIndex(i) {
  const list = get(workspaces);
  if (i >= 0 && i < list.length) activeWs.set(list[i].id);
}

export function cycleWorkspace(dir) {
  const list = get(workspaces);
  if (!list.length) return;
  const i = list.findIndex((w) => w.id === get(activeWs));
  activeWs.set(list[(i + dir + list.length) % list.length].id);
}

// Merge the dragged workspace into the pane showing `targetSid`.
export function splitWith(targetSid, side, draggedWsId) {
  const dragged = get(workspaces).find((w) => w.id === draggedWsId);
  const target = get(workspaces).find((w) => sessionsIn(w.layout).includes(targetSid));
  if (!dragged || !target || target.id === draggedWsId) return;
  const dir = side === "left" || side === "right" ? "row" : "col";
  const first = side === "left" || side === "top";
  const insert = dragged.layout;
  const newLayout = mapLeaf(target.layout, targetSid, (lf) => ({
    t: "split",
    id: ++_nid,
    dir,
    a: first ? insert : lf,
    b: first ? lf : insert,
    r: 0.5,
  }));
  const focus = sessionsIn(insert)[0];
  workspaces.update((list) =>
    list
      .filter((w) => w.id !== draggedWsId)
      .map((w) => (w.id === target.id ? { ...w, layout: newLayout, focused: focus } : w)));
  activeWs.set(target.id);
}

// Move an existing pane next to another pane (same or different workspace):
// detach it from where it is, then re-insert it on `side` of the target.
export function movePane(targetSid, side, draggedSid) {
  if (!draggedSid || draggedSid === targetSid) return;
  const list = get(workspaces);
  const src = list.find((w) => sessionsIn(w.layout).includes(draggedSid));
  const tgt = list.find((w) => sessionsIn(w.layout).includes(targetSid));
  if (!src || !tgt) return;

  if (src.id === tgt.id) {
    const pruned = prune(src.layout, draggedSid);
    if (!pruned) return; // target gone too (can't happen: target != dragged)
    const layout = insertBeside(pruned, targetSid, leaf(draggedSid), side, ++_nid);
    workspaces.set(list.map((w) =>
      w.id === src.id ? { ...w, layout, focused: draggedSid } : w));
  } else {
    const prunedSrc = prune(src.layout, draggedSid);
    const tgtLayout = insertBeside(tgt.layout, targetSid, leaf(draggedSid), side, ++_nid);
    const out = [];
    for (const w of list) {
      if (w.id === tgt.id) out.push({ ...w, layout: tgtLayout, focused: draggedSid });
      else if (w.id === src.id) {
        if (prunedSrc) out.push({ ...w, layout: prunedSrc, focused: sessionsIn(prunedSrc)[0] });
      } else out.push(w);
    }
    workspaces.set(out);
  }
  activeWs.set(tgt.id);
}

// Move a pane to an outer edge of its workspace: split at the ROOT so the pane
// becomes a full-height column / full-width row (e.g. turn a top/bottom stack
// into side-by-side). `side` is left|right|top|bottom.
export function movePaneToEdge(side, draggedSid) {
  if (!draggedSid) return;
  const list = get(workspaces);
  const w = list.find((x) => sessionsIn(x.layout).includes(draggedSid));
  if (!w) return;
  const pruned = prune(w.layout, draggedSid);
  if (!pruned) return; // the only pane; nothing to reposition
  const dir = side === "left" || side === "right" ? "row" : "col";
  const first = side === "left" || side === "top";
  const layout = {
    t: "split",
    id: ++_nid,
    dir,
    a: first ? leaf(draggedSid) : pruned,
    b: first ? pruned : leaf(draggedSid),
    r: 0.5,
  };
  workspaces.set(list.map((x) => (x.id === w.id ? { ...x, layout, focused: draggedSid } : x)));
  activeWs.set(w.id);
}

export function setRatio(nodeId, r) {
  const clamped = Math.min(0.9, Math.max(0.1, r));
  workspaces.update((list) =>
    list.map((w) => ({ ...w, layout: setR(w.layout, nodeId, clamped) })));
}

// Route keystrokes: broadcast to every pane of the active workspace when on.
export function routeInput(sessionId, data) {
  if (get(broadcast)) {
    const w = get(workspaces).find((x) => sessionsIn(x.layout).includes(sessionId));
    const ids = w ? sessionsIn(w.layout) : [];
    if (ids.length > 1) {
      for (const sid of ids) api.sshSend(sid, data).catch(() => {});
      return;
    }
  }
  api.sshSend(sessionId, data).catch(() => {});
}
