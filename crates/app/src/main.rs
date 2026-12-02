//! `terminute-app`: the Tauri 2 desktop shell.
//!
//! Spike scope: open a window with the web UI and bridge it to `terminute-ssh`
//! over scoped IPC commands. The vault and theming are wired in later phases.
#![forbid(unsafe_code)]
// Hide the console window on Windows release builds.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use terminute_ssh::{connect, Auth, HostKeyRequest, Session, SshParams};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::sync::{mpsc, oneshot, Mutex};

/// A server key awaiting the user's trust-on-first-use decision.
struct PendingHostKey {
    reply: oneshot::Sender<bool>,
    hostport: String,
    fingerprint: String,
}

#[derive(Default)]
struct AppState {
    session: Arc<Mutex<Option<Session>>>,
    pending_hostkey: Arc<Mutex<Option<PendingHostKey>>>,
}

#[derive(Deserialize)]
struct ConnectParams {
    host: String,
    port: u16,
    user: String,
    password: Option<String>,
    key_path: Option<String>,
    passphrase: Option<String>,
}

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

#[tauri::command]
async fn ssh_connect(
    app: AppHandle,
    state: State<'_, AppState>,
    params: ConnectParams,
) -> Result<(), String> {
    let auth = match (&params.password, &params.key_path) {
        (Some(pw), _) if !pw.is_empty() => Auth::Password(pw.clone()),
        (_, Some(kp)) if !kp.is_empty() => Auth::Key {
            path: PathBuf::from(kp),
            passphrase: params.passphrase.clone().filter(|s| !s.is_empty()),
        },
        _ => return Err("provide a password or a key path".into()),
    };
    let hostport = format!("{}:{}", params.host, params.port);

    let (hk_tx, mut hk_rx) = mpsc::channel::<HostKeyRequest>(1);
    let pending = state.pending_hostkey.clone();

    // Host-key gate: trust-on-first-use against known_hosts; prompt the UI on an
    // unknown key, reject loudly on a changed one.
    {
        let app = app.clone();
        let hostport = hostport.clone();
        tokio::spawn(async move {
            while let Some(req) = hk_rx.recv().await {
                match load_known_hosts(&app).get(&hostport) {
                    Some(stored) if *stored == req.fingerprint => {
                        let _ = req.reply.send(true);
                    }
                    Some(_) => {
                        let _ = app.emit("ssh-hostkey-changed", &req.fingerprint);
                        let _ = req.reply.send(false);
                    }
                    None => {
                        *pending.lock().await = Some(PendingHostKey {
                            reply: req.reply,
                            hostport: hostport.clone(),
                            fingerprint: req.fingerprint.clone(),
                        });
                        let _ = app.emit("ssh-hostkey-prompt", &req.fingerprint);
                    }
                }
            }
        });
    }

    let (session, mut out) = connect(
        SshParams {
            host: params.host,
            port: params.port,
            user: params.user,
            auth,
        },
        hk_tx,
    )
    .await
    .map_err(|e| e.to_string())?;

    // Stream shell output to the frontend as raw bytes.
    {
        let app = app.clone();
        tokio::spawn(async move {
            while let Some(bytes) = out.recv().await {
                let _ = app.emit("ssh-data", bytes);
            }
            let _ = app.emit("ssh-closed", ());
        });
    }

    *state.session.lock().await = Some(session);
    Ok(())
}

#[tauri::command]
async fn ssh_send(state: State<'_, AppState>, data: String) -> Result<(), String> {
    match state.session.lock().await.as_ref() {
        Some(s) => s.send(data.into_bytes()).await.map_err(|e| e.to_string()),
        None => Err("no active session".into()),
    }
}

#[tauri::command]
async fn ssh_resize(state: State<'_, AppState>, cols: u16, rows: u16) -> Result<(), String> {
    if let Some(s) = state.session.lock().await.as_ref() {
        let _ = s.resize(cols, rows).await;
    }
    Ok(())
}

#[tauri::command]
async fn ssh_hostkey_decision(
    app: AppHandle,
    state: State<'_, AppState>,
    accept: bool,
) -> Result<(), String> {
    if let Some(p) = state.pending_hostkey.lock().await.take() {
        if accept {
            save_known_host(&app, &p.hostport, &p.fingerprint);
        }
        let _ = p.reply.send(accept);
    }
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(AppState::default())
        .invoke_handler(tauri::generate_handler![
            ssh_connect,
            ssh_send,
            ssh_resize,
            ssh_hostkey_decision
        ])
        .run(tauri::generate_context!())
        .expect("error while running the Terminute application");
}
