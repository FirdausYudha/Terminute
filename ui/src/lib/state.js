import { writable } from "svelte/store";
import { api } from "./ipc.js";

export const vaultState = writable({ exists: false, unlocked: false });
export const hosts = writable([]); // HostMeta[]
export const groups = writable([]); // Group[]

// Open sessions (tabs). Each: { id, title }.
export const sessions = writable([]);
export const activeSession = writable(null);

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

export function addSession(session) {
  sessions.update((s) => [...s, session]);
  activeSession.set(session.id);
}

export function removeSession(id) {
  let next = null;
  sessions.update((list) => {
    const i = list.findIndex((s) => s.id === id);
    const out = list.filter((s) => s.id !== id);
    // Activate a neighbour when the closed tab was active.
    next = out.length ? (out[i] || out[i - 1] || out[0]).id : null;
    return out;
  });
  activeSession.update((cur) => (cur === id ? next : cur));
}
