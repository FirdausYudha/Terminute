// Thin wrappers over the Tauri IPC bridge (withGlobalTauri). Keeping the
// command names and argument shapes in one place.
const invoke = window.__TAURI__?.core?.invoke;

export const hasTauri = !!invoke;

export const api = {
  vaultStatus: () => invoke("vault_status"),
  vaultCreate: (password) => invoke("vault_create", { password }),
  vaultUnlock: (password) => invoke("vault_unlock", { password }),
  vaultLock: () => invoke("vault_lock"),

  hostList: () => invoke("host_list"),
  groupList: () => invoke("group_list"),
  hostSave: (host) => invoke("host_save", { host }),
  hostDelete: (id) => invoke("host_delete", { id }),
  groupSave: (group) => invoke("group_save", { group }),
  groupDelete: (id) => invoke("group_delete", { id }),

  sshConnect: (req) => invoke("ssh_connect", { req }),
  sshSend: (sessionId, data) => invoke("ssh_send", { sessionId, data }),
  sshResize: (sessionId, cols, rows) => invoke("ssh_resize", { sessionId, cols, rows }),
  sshClose: (sessionId) => invoke("ssh_close", { sessionId }),
  hostkeyDecision: (sessionId, accept) =>
    invoke("ssh_hostkey_decision", { sessionId, accept }),

  newWindow: () => invoke("window_new"),
};

export const listen = (event, cb) => window.__TAURI__?.event?.listen(event, cb);
