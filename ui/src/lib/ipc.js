// Thin wrappers over the Tauri IPC bridge (withGlobalTauri). Keeping the
// command names and argument shapes in one place.
const invoke = window.__TAURI__?.core?.invoke;

export const hasTauri = !!invoke;

export const api = {
  vaultStatus: () => invoke("vault_status"),
  vaultCreate: (name, password) => invoke("vault_create", { name, password }),
  vaultUnlock: (name, password) => invoke("vault_unlock", { name, password }),
  vaultLock: () => invoke("vault_lock"),
  vaultChangePassword: (current, next) =>
    invoke("vault_change_password", { current, new: next }),
  vaultDelete: (name) => invoke("vault_delete", { name }),

  hostList: () => invoke("host_list"),
  groupList: () => invoke("group_list"),
  hostSave: (host) => invoke("host_save", { host }),
  hostDelete: (id) => invoke("host_delete", { id }),
  hostDuplicate: (id) => invoke("host_duplicate", { id }),
  groupSave: (group) => invoke("group_save", { group }),
  groupDelete: (id) => invoke("group_delete", { id }),

  sshConnect: (req) => invoke("ssh_connect", { req }),
  sshReconnect: (sessionId, hostId) => invoke("ssh_reconnect", { sessionId, hostId }),
  sshSend: (sessionId, data) => invoke("ssh_send", { sessionId, data }),
  sshResize: (sessionId, cols, rows) => invoke("ssh_resize", { sessionId, cols, rows }),
  sshClose: (sessionId) => invoke("ssh_close", { sessionId }),
  localConnect: (shell, elevated) => invoke("local_connect", { req: { shell, elevated } }),
  hostkeyDecision: (sessionId, accept) =>
    invoke("ssh_hostkey_decision", { sessionId, accept }),

  newWindow: () => invoke("window_new"),
  newWindowConnect: (hostId) => invoke("window_new_connect", { hostId }),
  takePendingConnect: () => invoke("take_pending_connect"),
  appExit: () => invoke("app_exit"),
  openUrl: (url) => invoke("open_url", { url }),
  captureSave: (bytes) => invoke("capture_save", { bytes }),

  themeGet: () => invoke("theme_get"),
  themeSave: (theme) => invoke("theme_save", { theme }),
  themePresets: () => invoke("theme_presets"),
  chooseBackground: () => invoke("choose_background"),
  // Resolve a stored background to a bgimg:// URL the webview can stream.
  backgroundUrl: (path) =>
    window.__TAURI__.core.convertFileSrc(String(path).split(/[\\/]/).pop(), "bgimg"),
  exportHosts: (includeSecrets, password) =>
    invoke("export_hosts", { includeSecrets, password: password ?? null }),
  importHosts: (password) => invoke("import_hosts", { password: password ?? null }),

  snippetList: () => invoke("snippet_list"),
  snippetSave: (snippet) => invoke("snippet_save", { snippet }),
  snippetDelete: (id) => invoke("snippet_delete", { id }),

  sftpOpen: (hostId) => invoke("sftp_open", { hostId }),
  sftpList: (sftpId, path) => invoke("sftp_list", { sftpId, path }),
  sftpRealpath: (sftpId, path) => invoke("sftp_realpath", { sftpId, path }),
  sftpMkdir: (sftpId, path) => invoke("sftp_mkdir", { sftpId, path }),
  sftpRename: (sftpId, from, to) => invoke("sftp_rename", { sftpId, from, to }),
  sftpDelete: (sftpId, path, isDir) => invoke("sftp_delete", { sftpId, path, isDir }),
  sftpDownload: (sftpId, remotePath) => invoke("sftp_download", { sftpId, remotePath }),
  sftpUpload: (sftpId, remoteDir) => invoke("sftp_upload", { sftpId, remoteDir }),
  sftpClose: (sftpId) => invoke("sftp_close", { sftpId }),

  forwardAdd: (hostId, spec) => invoke("forward_add", { hostId, spec }),
  forwardList: () => invoke("forward_list"),
  forwardRemove: (forwardId) => invoke("forward_remove", { forwardId }),
};

export const listen = (event, cb) => window.__TAURI__?.event?.listen(event, cb);
