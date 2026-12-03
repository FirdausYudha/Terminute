// Registry of live xterm instances by session id, so the context menu can
// copy/capture from the active terminal without prop-drilling.
const reg = new Map();

export function registerTerm(id, term) {
  reg.set(id, term);
  return () => {
    if (reg.get(id) === term) reg.delete(id);
  };
}

export function getTerm(id) {
  return reg.get(id);
}
