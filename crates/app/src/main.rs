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
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_dialog::DialogExt;
use terminute_core::{AuthKind, ExportDoc, Host, Snippet, Snippets, Vault};
use terminute_ssh::{connect, Auth, HostKeyRequest, Session, SshParams};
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
}

#[derive(Default)]
struct AppState {
    vault: Arc<Mutex<Option<VaultState>>>,
    sessions: Arc<Mutex<HashMap<String, Session>>>,
    pending_hostkey: Arc<Mutex<HashMap<String, PendingHostKey>>>,
}

// ---------------------------------------------------------------------------
// Vault
// ---------------------------------------------------------------------------

fn vault_path(app: &AppHandle) -> PathBuf {
    let dir = app
        .path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir());
    let _ = std::fs::create_dir_all(&dir);
    dir.join("vault.dat")
}

fn persist(path: &Path, vs: &VaultState) -> Result<(), String> {
    vs.vault.save(path, &vs.password).map_err(|e| e.to_string())
}

#[derive(Serialize)]
struct VaultStatus {
    exists: bool,
    unlocked: bool,
}

#[tauri::command]
async fn vault_status(app: AppHandle, state: State<'_, AppState>) -> Result<VaultStatus, String> {
    Ok(VaultStatus {
        exists: vault_path(&app).exists(),
        unlocked: state.vault.lock().await.is_some(),
    })
}

#[tauri::command]
async fn vault_create(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<(), String> {
    let path = vault_path(&app);
    if path.exists() {
        return Err("a vault already exists; unlock it instead".into());
    }
    let vs = VaultState {
        vault: Vault::default(),
        password,
    };
    persist(&path, &vs)?;
    *state.vault.lock().await = Some(vs);
    Ok(())
}

#[tauri::command]
async fn vault_unlock(
    app: AppHandle,
    state: State<'_, AppState>,
    password: String,
) -> Result<(), String> {
    let path = vault_path(&app);
    let vault = Vault::unlock(&path, &password).map_err(|e| e.to_string())?;
    *state.vault.lock().await = Some(VaultState { vault, password });
    Ok(())
}

#[tauri::command]
async fn vault_lock(state: State<'_, AppState>) -> Result<(), String> {
    *state.vault.lock().await = None;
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
    persist(&vault_path(&app), vs)?;
    Ok(id)
}

#[tauri::command]
async fn host_delete(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let mut guard = state.vault.lock().await;
    let vs = guard.as_mut().ok_or("vault is locked")?;
    vs.vault.delete_host(&id);
    persist(&vault_path(&app), vs)
}

/// Clone a saved host (secret included — it stays in the backend) under a new id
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
    persist(&vault_path(&app), vs)?;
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
    persist(&vault_path(&app), vs)?;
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
    persist(&vault_path(&app), vs)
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
        let guard = state.vault.lock().await;
        let vs = guard.as_ref().ok_or("vault is locked")?;
        let host = vs.vault.host(host_id).ok_or("no such host")?;
        SshParams {
            host: host.host.clone(),
            port: host.port,
            user: host.user.clone(),
            auth: auth_from_host(host),
        }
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

    let (hk_tx, mut hk_rx) = mpsc::channel::<HostKeyRequest>(1);

    // Host-key gate: trust-on-first-use against known_hosts; prompt the UI on
    // an unknown key, reject loudly on a changed one.
    {
        let app = app.clone();
        let pending = state.pending_hostkey.clone();
        let hostport = hostport.clone();
        let session_id = session_id.clone();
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
    }

    let conn = connect(params, hk_tx).await.map_err(|e| e.to_string())?;
    let (session, mut out) = conn.open_shell().await.map_err(|e| e.to_string())?;

    // Stream shell output to the frontend, tagged with the session id.
    {
        let app = app.clone();
        let sessions = state.sessions.clone();
        let session_id = session_id.clone();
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

    state
        .sessions
        .lock()
        .await
        .insert(session_id.clone(), session);
    Ok(session_id)
}

#[tauri::command]
async fn ssh_send(
    state: State<'_, AppState>,
    session_id: String,
    data: String,
) -> Result<(), String> {
    match state.sessions.lock().await.get(&session_id) {
        Some(s) => s.send(data.into_bytes()).await.map_err(|e| e.to_string()),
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
// Appearance (theme + background) — not secret, stored outside the vault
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

    let meta = std::fs::metadata(&src).map_err(|e| e.to_string())?;
    if meta.len() > 15 * 1024 * 1024 {
        return Err("image too large (max 15 MB)".into());
    }
    let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("img");
    let dest = backgrounds_dir(&app).join(format!("{}.{}", uuid::Uuid::new_v4(), ext));
    std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
    Ok(Some(dest.to_string_lossy().into_owned()))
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
    persist(&vault_path(&app), vs)?;
    Ok(true)
}

// ---------------------------------------------------------------------------
// Snippets — plain command snippets, not secret, stored outside the vault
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
        .build()
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            vault_status,
            vault_create,
            vault_unlock,
            vault_lock,
            host_list,
            group_list,
            host_save,
            host_delete,
            host_duplicate,
            group_save,
            group_delete,
            ssh_connect,
            ssh_send,
            ssh_resize,
            ssh_close,
            ssh_hostkey_decision,
            window_new,
            theme_get,
            theme_save,
            theme_presets,
            choose_background,
            export_hosts,
            import_hosts,
            snippet_list,
            snippet_save,
            snippet_delete
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Terminute application");
}
