// Registry of live xterm instances by session id, plus the single app-level
// stream listener that routes backend output to them.
//
// Why one global listener instead of a listen() per Terminal: the backend emits
// ssh-data the instant a PTY/SSH shell starts, but a Terminal mounts and calls
// listen() asynchronously. Tauri does not buffer events for a listener that is
// not attached yet, so early output was dropped - including the ConPTY cursor
// query (ESC[6n) that PowerShell/cmd block on, which left the shell with no
// prompt (a blank tab) when opening and closing shells quickly. Attaching one
// listener at app start and buffering output until the term registers closes
// that race for every transport.
import { listen } from "./ipc.js";

const reg = new Map(); // session id -> xterm instance
const pending = new Map(); // session id -> Uint8Array[] buffered before its term mounts
let started = false;
let onClosed = null; // (sessionId) => void, set by the app to drive reconnect

// Register a callback run when a session's stream closes (for auto-reconnect).
export function setClosedHandler(fn) {
  onClosed = fn;
}

// ponytail: cap buffered chunks per session so a second window (which also
// receives these events but never registers this session's term) can't grow
// unbounded. Startup output is tiny; raise if a slow-mounting term truncates.
const MAX_PENDING_CHUNKS = 64;

// Attach the ssh-data / ssh-closed listeners once, before any session opens.
export async function initTermStream() {
  if (started) return;
  started = true;
  await listen("ssh-data", (e) => {
    const { session_id, bytes } = e.payload;
    const data = new Uint8Array(bytes);
    const term = reg.get(session_id);
    if (term) {
      term.write(data);
      return;
    }
    const buf = pending.get(session_id);
    if (buf) {
      if (buf.length < MAX_PENDING_CHUNKS) buf.push(data);
    } else {
      pending.set(session_id, [data]);
    }
  });
  await listen("ssh-closed", (e) => {
    pending.delete(e.payload);
    reg.get(e.payload)?.writeln("\r\n[disconnected]");
    onClosed?.(e.payload);
  });
}

export function registerTerm(id, term) {
  reg.set(id, term);
  const buf = pending.get(id);
  if (buf) {
    for (const d of buf) term.write(d);
    pending.delete(id);
  }
  return () => {
    if (reg.get(id) === term) reg.delete(id);
    pending.delete(id);
  };
}

export function getTerm(id) {
  return reg.get(id);
}
