//! `terminute-app`: the Tauri 2 desktop shell.
//!
//! Bridges the UI to the encrypted host vault (`terminute-core`) and to live
//! SSH sessions (`terminute-ssh`). Sessions are keyed by a generated id so one
//! window can hold many tabs and many windows can share one unlocked vault.
//! Secrets live only in the backend: the decrypted vault and the master
//! password stay here and are never emitted to the frontend or logged.
#![forbid(unsafe_code)]
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use terminute_core::{AuthKind, ExportDoc, Host, Snippet, Snippets, Vault};
use terminute_local::{is_elevated, open_local, LocalSession};
use terminute_ssh::{connect, Auth, DirEntry, Forward, HostKeyRequest, Session, Sftp, SshParams};
use terminute_theme::Theme;
use tokio::sync::{mpsc, oneshot, Mutex};

/// A server key awaiting the user's trust-on-first-use decision.
struct PendingHostKey {
    reply: oneshot::Sender<bool>,
    hostport: String,
    fingerprint: String,
}

/// The unlocked vault plus the master password, kept only to re-seal on change.
struct VaultState {
    vault: Vault,
    password: String,
    name: String,
}

/// A live shell, either remote (SSH) or local (PTY). Both expose the same
/// `send` / `resize` / `close`, so the IPC commands drive them identically.
enum Sess {
    Ssh(Session),
    Local(LocalSession),
}

impl Sess {
    async fn send(&self, data: Vec<u8>) -> Result<(), String> {
        match self {
            Sess::Ssh(s) => s.send(data).await.map_err(|e| e.to_string()),
            Sess::Local(s) => s.send(data).await,
        }
    }

    async fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        match self {
            Sess::Ssh(s) => s.resize(cols, rows).await.map_err(|e| e.to_string()),
            Sess::Local(s) => s.resize(cols, rows).await,
        }
    }

    async fn close(&self) -> Result<(), String> {
        match self {
            Sess::Ssh(s) => s.close().await.map_err(|e| e.to_string()),
            Sess::Local(s) => s.close().await,
        }
    }
}

#[derive(Default)]
struct AppState {
    vault: Arc<Mutex<Option<VaultState>>>,
    sessions: Arc<Mutex<HashMap<String, Sess>>>,
    pending_hostkey: Arc<Mutex<HashMap<String, PendingHostKey>>>,
    sftp: Arc<Mutex<HashMap<String, Arc<Sftp>>>>,
    forwards: Arc<Mutex<HashMap<String, (Forward, ForwardMeta)>>>,
    /// Host id a freshly opened window should auto-connect to (duplicate in new window).
    pending_connect: Arc<Mutex<Option<String>>>,
}

// ---------------------------------------------------------------------------
// Vault
// ---------------------------------------------------------------------------

/// Root folder holding one `<name>.dat` per vault.
fn vaults_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("vaults");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Keep vault names to safe filename characters (no path traversal).
fn sanitize_vault_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    if n.is_empty() {
        return Err("vault name cannot be empty".into());
    }
    if !n
        .chars()
        .all(|c| c.is_alphanumeric() || c == ' ' || c == '-' || c == '_')
    {
        return Err("vault name may only contain letters, numbers, spaces, - and _".into());
    }
    Ok(n.to_string())
}

fn vault_file(app: &AppHandle, name: &str) -> Result<PathBuf, String> {
    Ok(vaults_dir(app).join(format!("{}.dat", sanitize_vault_name(name)?)))
}

fn list_vault_names(app: &AppHandle) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(vaults_dir(app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            (p.extension().and_then(|s| s.to_str()) == Some("dat"))
                .then(|| p.file_stem().and_then(|s| s.to_str()).map(str::to_string))
                .flatten()
        })
        .collect();
    names.sort();
    names
}

/// One-time move of a legacy single `vault.dat` into `vaults/default.dat`.
fn migrate_legacy_vault(app: &AppHandle) {
    let old = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("vault.dat");
    if old.exists() {
        let dest = vaults_dir(app).join("default.dat");
        if !dest.exists() {
            let _ = std::fs::rename(&old, &dest);
        }
    }
}

fn persist(app: &AppHandle, vs: &VaultState) -> Result<(), String> {
    let path = vault_file(app, &vs.name)?;
    vs.vault
        .save(&path, &vs.password)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct VaultStatus {
    unlocked: bool,
    current: Option<String>,
    vaults: Vec<String>,
}

#[tauri::command]
async fn vault_status(app: AppHandle, state: State<'_, AppState>) -> Result<VaultStatus, String> {
    migrate_legacy_vault(&app);
    let guard = state.vault.lock().await;
    Ok(VaultStatus {
        unlocked: guard.is_some(),
        current: guard.as_ref().map(|vs| vs.name.clone()),
        vaults: list_vault_names(&app),
    })
}

#[tauri::command]
async fn vault_create(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: String,
) -> Result<(), String> {
    if password.is_empty() {
        return Err("password cannot be empty".into());
    }
    let path = vault_file(&app, &name)?;
    if path.exists() {
        return Err("a vault with that name already exists".into());
    }
    let vs = VaultState {
        vault: Vault::default(),
        password,
        name: sanitize_vault_name(&name)?,
    };
    persist(&app, &vs)?;
    *state.vault.lock().await = Some(vs);
    Ok(())
}

#[tauri::command]
async fn vault_unlock(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
    password: String,
) -> Result<(), String> {
    let path = vault_file(&app, &name)?;
    let vault = Vault::unlock(&path, &password).map_err(|e| e.to_string())?;
    *state.vault.lock().await = Some(VaultState {
        vault,
        password,
        name: sanitize_vault_name(&name)?,
    });
    Ok(())
}

#[tauri::command]
async fn vault_lock(state: State<'_, AppState>) -> Result<(), String> {
    *state.vault.lock().await = None;
    Ok(())
}

#[tauri::command]
async fn vault_change_password(
    app: AppHandle,
    state: State<'_, AppState>,
    current: String,
    new: String,
) -> Result<(), String> {
    if new.is_empty() {
        return Err("new password cannot be empty".into());
    }
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    if current != vs.password {
        return Err("current password is incorrect".into());
    }
    vs.password = new;
    persist(&app, vs)?;
    Ok(())
}

/// Permanently delete a vault file. If it is the currently open one, lock it.
/// The UI confirms first; this cannot be undone.
#[tauri::command]
async fn vault_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), String> {
    let clean = sanitize_vault_name(&name)?;
    let path = vault_file(&app, &name)?;
    if !path.exists() {
        return Err("no such vault".into());
    }
    std::fs::remove_file(&path).map_err(|e| e.to_string())?;
    let mut guard = state.vault.lock().await;
    if guard.as_ref().is_some_and(|vs| vs.name == clean) {
        *guard = None;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Hosts / groups (require an unlocked vault)
// ---------------------------------------------------------------------------

#[tauri::command]
async fn host_list(state: State<'_, AppState>) -> Result<Vec<terminute_core::HostMeta>, String> {
    match state.vault.lock().await.as_ref() {
        Some(vs) => Ok(vs.vault.metas()),
        None => Err("vault is locked".into()),
    }
}

#[tauri::command]
async fn group_list(state: State<'_, AppState>) -> Result<Vec<terminute_core::Group>, String> {
    match state.vault.lock().await.as_ref() {
        Some(vs) => Ok(vs.vault.groups.clone()),
        None => Err("vault is locked".into()),
    }
}

#[derive(Deserialize)]
struct HostInput {
    id: Option<String>,
    name: String,
    group_id: Option<String>,
    host: String,
    port: u16,
    user: String,
    auth: AuthKind,
    /// `None` = leave the stored secret unchanged (on edit); `Some("")` =
    /// clear it; `Some(value)` = set it.
    #[serde(default)]
    secret: Option<String>,
}

#[tauri::command]
async fn host_save(
    app: AppHandle,
    state: State<'_, AppState>,
    host: HostInput,
) -> Result<String, String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;

    let id = host.id.clone().unwrap_or_default();
    // Decide the secret: keep the existing one when the UI sends `None`.
    let secret = match host.secret {
        Some(s) if s.is_empty() => None,
        Some(s) => Some(s),
        None if id.is_empty() => None,
        None => vs.vault.host(&id).and_then(|h| h.secret.clone()),
    };

    let id = vs.vault.upsert_host(Host {
        id,
        name: host.name,
        group_id: host.group_id,
        host: host.host,
        port: host.port,
        user: host.user,
        auth: host.auth,
        secret,
    });
    persist(&app, vs)?;
    Ok(id)
}

#[tauri::command]
async fn host_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    vs.vault.delete_host(&id);
    persist(&app, vs)
}

/// Clone a saved host (secret included - it stays in the backend) under a new id
/// and a "… copy" name. Returns the new id.
#[tauri::command]
async fn host_duplicate(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<String, String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    let src = vs.vault.host(&id).ok_or("no such host")?.clone();
    let new_id = vs.vault.upsert_host(Host {
        id: String::new(),
        name: format!("{} copy", src.name),
        ..src
    });
    persist(&app, vs)?;
    Ok(new_id)
}

#[derive(Deserialize)]
struct GroupInput {
    id: Option<String>,
    name: String,
}

#[tauri::command]
async fn group_save(
    app: AppHandle,
    state: State<'_, AppState>,
    group: GroupInput,
) -> Result<String, String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    let id = vs.vault.upsert_group(terminute_core::Group {
        id: group.id.unwrap_or_default(),
        name: group.name,
    });
    persist(&app, vs)?;
    Ok(id)
}

#[tauri::command]
async fn group_delete(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
) -> Result<(), String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    vs.vault.delete_group(&id);
    persist(&app, vs)
}

// ---------------------------------------------------------------------------
// Known hosts (host-key trust-on-first-use)
// ---------------------------------------------------------------------------

fn known_hosts_path(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir.join("known_hosts.json")
}

fn load_known_hosts(app: &AppHandle) -> HashMap<String, String> {
    std::fs::read_to_string(known_hosts_path(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_known_host(app: &AppHandle, hostport: &str, fingerprint: &str) {
    let mut map = load_known_hosts(app);
    map.insert(hostport.to_string(), fingerprint.to_string());
    if let Ok(s) = serde_json::to_string_pretty(&map) {
        let _ = std::fs::write(known_hosts_path(app), s);
    }
}

/// Spawn the trust-on-first-use gate for one connection attempt: auto-accept a
/// known key, reject (and warn) a changed one, prompt the UI on an unknown one.
/// Returns the sender the ssh layer talks to. Shared by shell / SFTP / forwards.
fn spawn_hostkey_gate(
    app: AppHandle,
    pending: Arc<Mutex<HashMap<String, PendingHostKey>>>,
    session_id: String,
    hostport: String,
) -> mpsc::Sender<HostKeyRequest> {
    let (hk_tx, mut hk_rx) = mpsc::channel::<HostKeyRequest>(1);
    tokio::spawn(async move {
        while let Some(req) = hk_rx.recv().await {
            match load_known_hosts(&app).get(&hostport) {
                Some(stored) if *stored == req.fingerprint => {
                    let _ = req.reply.send(true);
                }
                Some(_) => {
                    let _ = app.emit(
                        "ssh-hostkey-changed",
                        HostKeyEvent {
                            session_id: session_id.clone(),
                            fingerprint: req.fingerprint,
                        },
                    );
                    let _ = req.reply.send(false);
                }
                None => {
                    pending.lock().await.insert(
                        session_id.clone(),
                        PendingHostKey {
                            reply: req.reply,
                            hostport: hostport.clone(),
                            fingerprint: req.fingerprint.clone(),
                        },
                    );
                    let _ = app.emit(
                        "ssh-hostkey-prompt",
                        HostKeyEvent {
                            session_id: session_id.clone(),
                            fingerprint: req.fingerprint,
                        },
                    );
                }
            }
        }
    });
    hk_tx
}

/// Resolve connection params + `host:port` for a saved host.
async fn params_for_host(
    state: &State<'_, AppState>,
    host_id: &str,
) -> Result<(SshParams, String), String> {
    let guard = state.vault.lock().await;
    let vs = guard.as_ref().ok_or("vault is locked")?;
    let host = vs.vault.host(host_id).ok_or("no such host")?;
    let hostport = format!("{}:{}", host.host, host.port);
    Ok((
        SshParams {
            host: host.host.clone(),
            port: host.port,
            user: host.user.clone(),
            auth: auth_from_host(host),
        },
        hostport,
    ))
}

// ---------------------------------------------------------------------------
// Sessions
// ---------------------------------------------------------------------------

/// A connect request: either a saved host (`host_id`) or ad-hoc fields.
#[derive(Deserialize)]
struct ConnectReq {
    host_id: Option<String>,
    host: Option<String>,
    port: Option<u16>,
    user: Option<String>,
    password: Option<String>,
    key_path: Option<String>,
    passphrase: Option<String>,
}

#[derive(Clone, Serialize)]
struct DataEvent {
    session_id: String,
    bytes: Vec<u8>,
}

#[derive(Clone, Serialize)]
struct HostKeyEvent {
    session_id: String,
    fingerprint: String,
}

fn auth_from_host(host: &Host) -> Auth {
    match &host.auth {
        AuthKind::Password => Auth::Password(host.secret.clone().unwrap_or_default()),
        AuthKind::Key { path } => Auth::Key {
            path: PathBuf::from(path),
            passphrase: host.secret.clone().filter(|s| !s.is_empty()),
        },
    }
}

#[tauri::command]
async fn ssh_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    req: ConnectReq,
) -> Result<String, String> {
    // Resolve connection params from a saved host or from ad-hoc fields.
    let params = if let Some(host_id) = &req.host_id {
        let (params, _hostport) = params_for_host(&state, host_id).await?;
        params
    } else {
        let host = req.host.clone().ok_or("provide host_id or host")?;
        let auth = match (&req.password, &req.key_path) {
            (Some(pw), _) if !pw.is_empty() => Auth::Password(pw.clone()),
            (_, Some(kp)) if !kp.is_empty() => Auth::Key {
                path: PathBuf::from(kp),
                passphrase: req.passphrase.clone().filter(|s| !s.is_empty()),
            },
            _ => return Err("provide a password or a key path".into()),
        };
        SshParams {
            host,
            port: req.port.unwrap_or(22),
            user: req.user.clone().unwrap_or_else(|| "root".into()),
            auth,
        }
    };

    let session_id = uuid::Uuid::new_v4().to_string();
    let hostport = format!("{}:{}", params.host, params.port);
    let hk_tx = spawn_hostkey_gate(
        app.clone(),
        state.pending_hostkey.clone(),
        session_id.clone(),
        hostport,
    );

    let conn = connect(params, hk_tx).await.map_err(|e| e.to_string())?;
    let (session, out) = conn.open_shell().await.map_err(|e| e.to_string())?;

    spawn_stream(app.clone(), state.sessions.clone(), session_id.clone(), out);
    state
        .sessions
        .lock()
        .await
        .insert(session_id.clone(), Sess::Ssh(session));
    Ok(session_id)
}

/// Re-open a dropped SSH connection under the SAME session id, so the existing
/// terminal pane keeps streaming without the frontend swapping ids. Used by
/// auto-reconnect. Only works for saved hosts (needs their stored credentials).
#[tauri::command]
async fn ssh_reconnect(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    host_id: String,
) -> Result<(), String> {
    let (params, hostport) = params_for_host(&state, &host_id).await?;
    let hk_tx = spawn_hostkey_gate(
        app.clone(),
        state.pending_hostkey.clone(),
        session_id.clone(),
        hostport,
    );
    let conn = connect(params, hk_tx).await.map_err(|e| e.to_string())?;
    let (session, out) = conn.open_shell().await.map_err(|e| e.to_string())?;
    spawn_stream(app.clone(), state.sessions.clone(), session_id.clone(), out);
    state
        .sessions
        .lock()
        .await
        .insert(session_id.clone(), Sess::Ssh(session));
    Ok(())
}

/// Pipe a shell's raw output to the frontend as `ssh-data` events, and on EOF
/// drop the session and emit `ssh-closed`. Shared by SSH and local shells.
fn spawn_stream(
    app: AppHandle,
    sessions: Arc<Mutex<HashMap<String, Sess>>>,
    session_id: String,
    mut out: mpsc::Receiver<Vec<u8>>,
) {
    tokio::spawn(async move {
        while let Some(bytes) = out.recv().await {
            let _ = app.emit(
                "ssh-data",
                DataEvent {
                    session_id: session_id.clone(),
                    bytes,
                },
            );
        }
        sessions.lock().await.remove(&session_id);
        let _ = app.emit("ssh-closed", &session_id);
    });
}

/// Which local shell to open, and whether it must run elevated.
#[derive(Deserialize)]
struct LocalReq {
    /// `"powershell"` / `"cmd"` on Windows; anything else is the OS default shell.
    shell: String,
    /// Windows only: request an Administrator shell.
    #[serde(default)]
    elevated: bool,
}

/// Open a local PTY shell (CMD / PowerShell / `$SHELL`). An elevated request on
/// a non-elevated Windows app relaunches the whole app as Administrator (one UAC
/// prompt) and returns `"__relaunch__"`; otherwise returns the new session id.
#[tauri::command]
async fn local_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    req: LocalReq,
) -> Result<String, String> {
    if cfg!(windows) && req.elevated && !is_elevated() {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        std::process::Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                &format!("Start-Process -FilePath '{}' -Verb RunAs", exe.display()),
            ])
            .spawn()
            .map_err(|e| e.to_string())?;
        app.exit(0);
        return Ok("__relaunch__".into());
    }

    let (session, out) = open_local(&req.shell, 80, 24)?;
    let session_id = uuid::Uuid::new_v4().to_string();
    spawn_stream(app.clone(), state.sessions.clone(), session_id.clone(), out);
    state
        .sessions
        .lock()
        .await
        .insert(session_id.clone(), Sess::Local(session));
    Ok(session_id)
}

#[tauri::command]
async fn ssh_send(
    state: State<'_, AppState>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    match state.sessions.lock().await.get(&session_id) {
        Some(s) => s.send(data.into_bytes()).await,
        None => Err("no such session".into()),
    }
}

#[tauri::command]
async fn ssh_resize(
    state: State<'_, AppState>,
    session_id: String,
    cols: u16,
    rows: u16,
) -> Result<(), String> {
    if let Some(s) = state.sessions.lock().await.get(&session_id) {
        let _ = s.resize(cols, rows).await;
    }
    Ok(())
}

#[tauri::command]
async fn ssh_close(state: State<'_, AppState>, session_id: String) -> Result<(), String> {
    if let Some(s) = state.sessions.lock().await.remove(&session_id) {
        let _ = s.close().await;
    }
    Ok(())
}

#[tauri::command]
async fn ssh_hostkey_decision(
    app: AppHandle,
    state: State<'_, AppState>,
    session_id: String,
    accept: bool,
) -> Result<(), String> {
    if let Some(p) = state.pending_hostkey.lock().await.remove(&session_id) {
        if accept {
            save_known_host(&app, &p.hostport, &p.fingerprint);
        }
        let _ = p.reply.send(accept);
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Appearance (theme + background) - not secret, stored outside the vault
// ---------------------------------------------------------------------------

fn appearance_path(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir.join("appearance.json")
}

fn backgrounds_dir(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir())
        .join("backgrounds");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

/// Delete every stored background except the one the current theme uses, so the
/// folder doesn't accumulate every image ever picked. Called on app exit.
fn prune_backgrounds(app: &AppHandle) {
    let keep = std::fs::read_to_string(appearance_path(app))
        .ok()
        .and_then(|s| serde_json::from_str::<Theme>(&s).ok())
        .and_then(|t| t.background.image)
        .and_then(|p| {
            std::path::Path::new(&p)
                .file_name()
                .map(|n| n.to_os_string())
        });
    if let Ok(rd) = std::fs::read_dir(backgrounds_dir(app)) {
        for entry in rd.flatten() {
            let p = entry.path();
            if p.is_file() && p.file_name().map(|n| n.to_os_string()) != keep {
                let _ = std::fs::remove_file(&p);
            }
        }
    }
}

#[tauri::command]
async fn theme_get(app: AppHandle) -> Result<Theme, String> {
    Ok(std::fs::read_to_string(appearance_path(&app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

#[tauri::command]
async fn theme_save(app: AppHandle, theme: Theme) -> Result<(), String> {
    theme.validate()?;
    let s = serde_json::to_string_pretty(&theme).map_err(|e| e.to_string())?;
    std::fs::write(appearance_path(&app), s).map_err(|e| e.to_string())
}

#[tauri::command]
async fn theme_presets() -> Result<Vec<Theme>, String> {
    Ok(terminute_theme::presets())
}

/// Open a file dialog, copy the chosen image into the app's backgrounds dir,
/// and return its stored path (the UI turns it into an asset URL). `None` if
/// the user cancelled.
#[tauri::command]
async fn choose_background(app: AppHandle) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "gif", "webp", "bmp"])
        .blocking_pick_file();
    let Some(fp) = picked else { return Ok(None) };
    let src = fp.into_path().map_err(|e| e.to_string())?;

    // No size cap (user wants any GIF). Backgrounds are streamed over the
    // bgimg:// protocol (see serve_background), so large files don't hit IPC.
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("img");
    let dest = backgrounds_dir(&app).join(format!("{}.{}", uuid::Uuid::new_v4(), ext));
    std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
    Ok(Some(dest.to_string_lossy().into_owned()))
}

/// Image MIME from magic bytes (users sometimes save, e.g., an AVIF as .png,
/// and CSS data: URLs don't content-sniff), falling back to the extension.
fn image_mime(bytes: &[u8], ext: Option<&str>) -> &'static str {
    if bytes.len() >= 12 {
        if bytes.starts_with(&[0x89, 0x50, 0x4E, 0x47]) {
            return "image/png";
        }
        if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
            return "image/jpeg";
        }
        if bytes.starts_with(b"GIF8") {
            return "image/gif";
        }
        if &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
            return "image/webp";
        }
        if bytes.starts_with(&[0x42, 0x4D]) {
            return "image/bmp";
        }
        if &bytes[4..8] == b"ftyp" {
            match &bytes[8..12] {
                b"avif" | b"avis" => return "image/avif",
                b"heic" | b"heix" | b"mif1" => return "image/heic",
                _ => {}
            }
        }
    }
    match ext {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("avif") => "image/avif",
        _ => "application/octet-stream",
    }
}

/// Parse an HTTP `Range: bytes=start-end` header into an inclusive byte range.
fn parse_range(h: &str, total: u64) -> Option<(u64, u64)> {
    let spec = h.trim().strip_prefix("bytes=")?;
    let (s, e) = spec.split_once('-')?;
    let start: u64 = if s.is_empty() { 0 } else { s.parse().ok()? };
    let end: u64 = if e.is_empty() {
        total.saturating_sub(1)
    } else {
        e.parse().ok()?
    };
    if total == 0 || start > end || end >= total {
        return None;
    }
    Some((start, end))
}

/// Serve a stored background over the `bgimg://` protocol. Streams bytes straight
/// from the backgrounds dir (with Range support) instead of base64-ing the whole
/// file through IPC, so large images (100s of MB) load reliably. Resolves by file
/// name only, so it can't read outside the backgrounds dir.
fn serve_background(
    app: &AppHandle,
    req: &tauri::http::Request<Vec<u8>>,
) -> tauri::http::Response<std::borrow::Cow<'static, [u8]>> {
    use std::borrow::Cow;
    use std::io::{Read, Seek, SeekFrom};
    use tauri::http::{header, Response, StatusCode};

    let nf = || {
        Response::builder()
            .status(StatusCode::NOT_FOUND)
            .body(Cow::Owned(Vec::new()))
            .unwrap()
    };

    let Some(fname) = std::path::Path::new(req.uri().path().trim_start_matches('/')).file_name()
    else {
        return nf();
    };
    let file = backgrounds_dir(app).join(fname);
    let Ok(meta) = std::fs::metadata(&file) else {
        return nf();
    };
    let total = meta.len();
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase());

    if let Some((start, end)) = req
        .headers()
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(|h| parse_range(h, total))
    {
        let len = end - start + 1;
        let read = (|| {
            let mut f = std::fs::File::open(&file).ok()?;
            f.seek(SeekFrom::Start(start)).ok()?;
            let mut buf = vec![0u8; len as usize];
            f.read_exact(&mut buf).ok()?;
            Some(buf)
        })();
        let Some(buf) = read else { return nf() };
        let mime = image_mime(&buf, ext.as_deref());
        return Response::builder()
            .status(StatusCode::PARTIAL_CONTENT)
            .header(header::CONTENT_TYPE, mime)
            .header(header::ACCEPT_RANGES, "bytes")
            .header(
                header::CONTENT_RANGE,
                format!("bytes {start}-{end}/{total}"),
            )
            .header(header::CONTENT_LENGTH, len)
            .body(Cow::Owned(buf))
            .unwrap();
    }

    let Ok(bytes) = std::fs::read(&file) else {
        return nf();
    };
    let mime = image_mime(&bytes, ext.as_deref());
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, mime)
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CONTENT_LENGTH, bytes.len())
        .body(Cow::Owned(bytes))
        .unwrap()
}

// ---------------------------------------------------------------------------
// Export / import
// ---------------------------------------------------------------------------

#[tauri::command]
async fn export_hosts(
    app: AppHandle,
    state: State<'_, AppState>,
    include_secrets: bool,
    password: Option<String>,
) -> Result<bool, String> {
    // Produce the bytes under the lock, then release it before the dialog.
    let (bytes, name) = {
        let guard = state.vault.lock().await;
        let vs = guard.as_ref().ok_or("vault is locked")?;
        if include_secrets {
            let pw = password.unwrap_or_default();
            if pw.is_empty() {
                return Err("password required for an encrypted backup".into());
            }
            (
                vs.vault.export_encrypted(&pw).map_err(|e| e.to_string())?,
                "terminute-backup.tvault",
            )
        } else {
            let doc = vs.vault.export_plain();
            (
                serde_json::to_vec_pretty(&doc).map_err(|e| e.to_string())?,
                "terminute-hosts.json",
            )
        }
    };

    let Some(fp) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(false);
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(true)
}

#[tauri::command]
async fn import_hosts(
    app: AppHandle,
    state: State<'_, AppState>,
    password: Option<String>,
) -> Result<bool, String> {
    let Some(fp) = app
        .dialog()
        .file()
        .add_filter("Terminute export", &["json", "tvault"])
        .blocking_pick_file()
    else {
        return Ok(false);
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let is_json = path.extension().and_then(|e| e.to_str()) == Some("json");

    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    if is_json {
        let doc: ExportDoc = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
        vs.vault.import_plain(doc);
    } else {
        let pw = password.unwrap_or_default();
        vs.vault
            .import_encrypted(&bytes, &pw)
            .map_err(|e| e.to_string())?;
    }
    persist(&app, vs)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// SFTP - a file manager over a dedicated connection to a saved host
// ---------------------------------------------------------------------------

async fn get_sftp(state: &State<'_, AppState>, sftp_id: &str) -> Result<Arc<Sftp>, String> {
    state
        .sftp
        .lock()
        .await
        .get(sftp_id)
        .cloned()
        .ok_or_else(|| "no such SFTP session".into())
}

#[tauri::command]
async fn sftp_open(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
) -> Result<String, String> {
    let (params, hostport) = params_for_host(&state, &host_id).await?;
    let op_id = uuid::Uuid::new_v4().to_string();
    let hk_tx = spawn_hostkey_gate(
        app.clone(),
        state.pending_hostkey.clone(),
        op_id.clone(),
        hostport,
    );
    let conn = connect(params, hk_tx).await.map_err(|e| e.to_string())?;
    let sftp = conn.open_sftp().await.map_err(|e| e.to_string())?;
    state
        .sftp
        .lock()
        .await
        .insert(op_id.clone(), Arc::new(sftp));
    Ok(op_id)
}

#[tauri::command]
async fn sftp_list(
    state: State<'_, AppState>,
    sftp_id: String,
    path: String,
) -> Result<Vec<DirEntry>, String> {
    get_sftp(&state, &sftp_id)
        .await?
        .list(&path)
        .await
        .map_err(|e| e.to_string())
}

/// Resolve a path to its absolute form (used to turn "." into the home dir).
#[tauri::command]
async fn sftp_realpath(
    state: State<'_, AppState>,
    sftp_id: String,
    path: String,
) -> Result<String, String> {
    get_sftp(&state, &sftp_id)
        .await?
        .canonicalize(&path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sftp_mkdir(
    state: State<'_, AppState>,
    sftp_id: String,
    path: String,
) -> Result<(), String> {
    get_sftp(&state, &sftp_id)
        .await?
        .mkdir(&path)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sftp_rename(
    state: State<'_, AppState>,
    sftp_id: String,
    from: String,
    to: String,
) -> Result<(), String> {
    get_sftp(&state, &sftp_id)
        .await?
        .rename(&from, &to)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn sftp_delete(
    state: State<'_, AppState>,
    sftp_id: String,
    path: String,
    is_dir: bool,
) -> Result<(), String> {
    get_sftp(&state, &sftp_id)
        .await?
        .remove(&path, is_dir)
        .await
        .map_err(|e| e.to_string())
}

/// Download a remote file: read it, then a native save dialog. `false` = cancelled.
#[tauri::command]
async fn sftp_download(
    app: AppHandle,
    state: State<'_, AppState>,
    sftp_id: String,
    remote_path: String,
) -> Result<bool, String> {
    let bytes = get_sftp(&state, &sftp_id)
        .await?
        .read(&remote_path)
        .await
        .map_err(|e| e.to_string())?;
    let name = remote_path.rsplit('/').next().unwrap_or("download");
    let Some(fp) = app.dialog().file().set_file_name(name).blocking_save_file() else {
        return Ok(false);
    };
    let path = fp.into_path().map_err(|e| e.to_string())?;
    std::fs::write(path, bytes).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Upload a local file (native pick dialog) into `remote_dir`. Returns the name
/// written, or `None` if cancelled.
#[tauri::command]
async fn sftp_upload(
    app: AppHandle,
    state: State<'_, AppState>,
    sftp_id: String,
    remote_dir: String,
) -> Result<Option<String>, String> {
    let Some(fp) = app.dialog().file().blocking_pick_file() else {
        return Ok(None);
    };
    let src = fp.into_path().map_err(|e| e.to_string())?;
    let name = src
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("upload")
        .to_string();
    let bytes = std::fs::read(&src).map_err(|e| e.to_string())?;
    let remote = if remote_dir.ends_with('/') {
        format!("{remote_dir}{name}")
    } else {
        format!("{remote_dir}/{name}")
    };
    get_sftp(&state, &sftp_id)
        .await?
        .write(&remote, &bytes)
        .await
        .map_err(|e| e.to_string())?;
    Ok(Some(name))
}

#[tauri::command]
async fn sftp_close(state: State<'_, AppState>, sftp_id: String) -> Result<(), String> {
    state.sftp.lock().await.remove(&sftp_id);
    Ok(())
}

// ---------------------------------------------------------------------------
// Port forwarding - local / remote / dynamic (SOCKS5), each on its own connection
// ---------------------------------------------------------------------------

/// A forward request from the UI. Ports bind `127.0.0.1` in the ssh layer.
#[derive(Deserialize, Serialize, Clone)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ForwardSpec {
    Local {
        local_port: u16,
        remote_host: String,
        remote_port: u16,
    },
    Remote {
        remote_port: u16,
        local_host: String,
        local_port: u16,
    },
    Dynamic {
        local_port: u16,
    },
}

/// Secret-free description of an active forward, for the UI list.
#[derive(Serialize, Clone)]
struct ForwardMeta {
    id: String,
    host_id: String,
    host_name: String,
    spec: ForwardSpec,
}

#[tauri::command]
async fn forward_add(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
    spec: ForwardSpec,
) -> Result<String, String> {
    let (params, hostport) = params_for_host(&state, &host_id).await?;
    let host_name = {
        let guard = state.vault.lock().await;
        let vs = guard.as_ref().ok_or("vault is locked")?;
        vs.vault
            .host(&host_id)
            .map(|h| h.name.clone())
            .unwrap_or_default()
    };
    let op_id = uuid::Uuid::new_v4().to_string();
    let hk_tx = spawn_hostkey_gate(
        app.clone(),
        state.pending_hostkey.clone(),
        op_id.clone(),
        hostport,
    );
    let conn = connect(params, hk_tx).await.map_err(|e| e.to_string())?;
    let forward = match spec.clone() {
        ForwardSpec::Local {
            local_port,
            remote_host,
            remote_port,
        } => {
            conn.forward_local(local_port, remote_host, remote_port)
                .await
        }
        ForwardSpec::Remote {
            remote_port,
            local_host,
            local_port,
        } => {
            conn.forward_remote(remote_port, local_host, local_port)
                .await
        }
        ForwardSpec::Dynamic { local_port } => conn.forward_dynamic(local_port).await,
    }
    .map_err(|e| e.to_string())?;

    let meta = ForwardMeta {
        id: op_id.clone(),
        host_id,
        host_name,
        spec,
    };
    state
        .forwards
        .lock()
        .await
        .insert(op_id.clone(), (forward, meta));
    Ok(op_id)
}

#[tauri::command]
async fn forward_list(state: State<'_, AppState>) -> Result<Vec<ForwardMeta>, String> {
    Ok(state
        .forwards
        .lock()
        .await
        .values()
        .map(|(_, m)| m.clone())
        .collect())
}

#[tauri::command]
async fn forward_remove(state: State<'_, AppState>, forward_id: String) -> Result<(), String> {
    let entry = state.forwards.lock().await.remove(&forward_id);
    if let Some((forward, _)) = entry {
        forward.stop().await;
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Snippets - plain command snippets, not secret, stored outside the vault
// ---------------------------------------------------------------------------

fn snippets_path(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir.join("snippets.json")
}

fn load_snippets(app: &AppHandle) -> Snippets {
    std::fs::read_to_string(snippets_path(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_snippets(app: &AppHandle, s: &Snippets) -> Result<(), String> {
    let json = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    std::fs::write(snippets_path(app), json).map_err(|e| e.to_string())
}

#[tauri::command]
async fn snippet_list(app: AppHandle) -> Result<Vec<Snippet>, String> {
    Ok(load_snippets(&app).items)
}

#[tauri::command]
async fn snippet_save(app: AppHandle, snippet: Snippet) -> Result<String, String> {
    let mut s = load_snippets(&app);
    let id = s.upsert(snippet);
    save_snippets(&app, &s)?;
    Ok(id)
}

#[tauri::command]
async fn snippet_delete(app: AppHandle, id: String) -> Result<(), String> {
    let mut s = load_snippets(&app);
    s.delete(&id);
    save_snippets(&app, &s)
}

// ---------------------------------------------------------------------------
// Windows
// ---------------------------------------------------------------------------

static WIN_SEQ: AtomicU32 = AtomicU32::new(1);

/// Open another window running the same app; it shares the unlocked vault and
/// the session map in this backend.
#[tauri::command]
async fn window_new(app: AppHandle) -> Result<(), String> {
    let label = format!("term-{}", WIN_SEQ.fetch_add(1, Ordering::Relaxed));
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App("index.html".into()))
        .title("Terminute")
        .inner_size(1000.0, 700.0)
        .disable_drag_drop_handler() // let the page's own HTML5 drag-drop (split panes) work
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Open a new window that auto-connects to `host_id` on load.
#[tauri::command]
async fn window_new_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    host_id: String,
) -> Result<(), String> {
    *state.pending_connect.lock().await = Some(host_id);
    window_new(app).await
}

/// A new window calls this once on load to pick up a pending auto-connect.
#[tauri::command]
async fn take_pending_connect(state: State<'_, AppState>) -> Result<Option<String>, String> {
    Ok(state.pending_connect.lock().await.take())
}

#[tauri::command]
async fn app_exit(app: AppHandle) {
    app.exit(0);
}

/// Open a URL in the user's default browser (used for the GitHub link in Help).
#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("only http(s) urls".into());
    }
    #[cfg(target_os = "windows")]
    let r = std::process::Command::new("cmd")
        .args(["/C", "start", "", &url])
        .spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(&url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(&url).spawn();
    r.map(|_| ()).map_err(|e| e.to_string())
}

/// Save PNG bytes (a code capture) via a native save dialog.
#[tauri::command]
async fn capture_save(app: AppHandle, bytes: Vec<u8>) -> Result<Option<String>, String> {
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let name = format!("terminute-capture-{ts}.png");
    let Some(fp) = app
        .dialog()
        .file()
        .add_filter("PNG image", &["png"])
        .set_file_name(&name)
        .blocking_save_file()
    else {
        return Ok(None);
    };
    let mut path = fp.into_path().map_err(|e| e.to_string())?;
    // A custom name typed without an extension saves as "All Files"; keep it a PNG.
    if !path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("png"))
    {
        let mut os = path.into_os_string();
        os.push(".png");
        path = PathBuf::from(os);
    }
    std::fs::write(&path, &bytes).map_err(|e| e.to_string())?;
    Ok(Some(path.to_string_lossy().to_string()))
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .register_uri_scheme_protocol("bgimg", |ctx, req| serve_background(ctx.app_handle(), &req))
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            vault_status,
            vault_create,
            vault_unlock,
            vault_lock,
            vault_change_password,
            vault_delete,
            host_list,
            group_list,
            host_save,
            host_delete,
            host_duplicate,
            group_save,
            group_delete,
            ssh_connect,
            ssh_reconnect,
            ssh_send,
            ssh_resize,
            ssh_close,
            ssh_hostkey_decision,
            local_connect,
            window_new,
            window_new_connect,
            take_pending_connect,
            app_exit,
            open_url,
            capture_save,
            theme_get,
            theme_save,
            theme_presets,
            choose_background,
            export_hosts,
            import_hosts,
            snippet_list,
            snippet_save,
            snippet_delete,
            sftp_open,
            sftp_list,
            sftp_realpath,
            sftp_mkdir,
            sftp_rename,
            sftp_delete,
            sftp_download,
            sftp_upload,
            sftp_close,
            forward_add,
            forward_list,
            forward_remove
        ])
        .build(tauri::generate_context!())
        .expect("error while building the Terminute application")
        .run(|app, event| {
            // Clear piled-up background images when the app exits, keeping the
            // one currently in use so it still shows on next launch.
            if let tauri::RunEvent::Exit = event {
                prune_backgrounds(app);
            }
        });
}
