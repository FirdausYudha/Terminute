//! `terminute-local`: local interactive shells over a PTY (ConPTY on Windows,
//! openpty on Unix), exposing the same handle shape as `terminute-ssh::Session`
//! so the Tauri backend and the whole terminal/pane UI drive both the same way.
//!
//! A separate crate (not a module of `terminute-app`) because the app crate is
//! `#![forbid(unsafe_code)]` and the Windows elevation check needs `unsafe`
//! (via the `is_elevated` crate).

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use tokio::sync::mpsc;

/// Control messages to the PTY driver thread.
enum Cmd {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Close,
}

/// A live local shell. Same method surface as `terminute_ssh::Session`
/// (`send` / `resize` / `close`), so callers can hold either behind one enum.
/// Dropping it ends the shell (the driver thread kills the child).
pub struct LocalSession {
    cmd_tx: mpsc::UnboundedSender<Cmd>,
}

impl LocalSession {
    /// Send bytes typed by the user to the shell.
    pub async fn send(&self, data: Vec<u8>) -> Result<(), String> {
        self.cmd_tx
            .send(Cmd::Input(data))
            .map_err(|_| "shell closed".to_string())
    }

    /// Tell the shell the terminal was resized.
    pub async fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
        self.cmd_tx
            .send(Cmd::Resize { cols, rows })
            .map_err(|_| "shell closed".to_string())
    }

    /// End the shell.
    pub async fn close(&self) -> Result<(), String> {
        self.cmd_tx
            .send(Cmd::Close)
            .map_err(|_| "shell closed".to_string())
    }
}

/// Build the shell command for the requested kind. On Windows `"cmd"` picks
/// cmd.exe, anything else PowerShell; on Unix the user's `$SHELL` (login).
fn build_cmd(shell: &str) -> CommandBuilder {
    #[cfg(windows)]
    let mut cmd = match shell {
        "cmd" => CommandBuilder::new("cmd.exe"),
        _ => CommandBuilder::new("powershell.exe"),
    };
    #[cfg(unix)]
    let mut cmd = {
        let _ = shell;
        let sh = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".into());
        let mut c = CommandBuilder::new(sh);
        c.arg("-l"); // login shell, so profile/PATH are set up
        c
    };
    // Start in the user's home directory when we can resolve it.
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        cmd.cwd(home);
    }
    cmd
}

/// Spawn a local shell on a PTY. Returns a [`LocalSession`] and a receiver of raw
/// output bytes - identical to `terminute_ssh::Connection::open_shell`, so the
/// backend's existing streaming/close handling applies unchanged.
pub fn open_local(
    shell: &str,
    cols: u16,
    rows: u16,
) -> Result<(LocalSession, mpsc::Receiver<Vec<u8>>), String> {
    let pair = native_pty_system()
        .openpty(PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;

    let mut child = pair
        .slave
        .spawn_command(build_cmd(shell))
        .map_err(|e| e.to_string())?;
    // The slave handle is only needed to spawn; drop it.
    drop(pair.slave);

    let mut reader = pair.master.try_clone_reader().map_err(|e| e.to_string())?;
    let mut writer = pair.master.take_writer().map_err(|e| e.to_string())?;
    let mut killer = child.clone_killer();
    // The master is shared so the exit watcher can drop it: on Windows ConPTY the
    // output reader only reaches EOF once the master is dropped, so a shell that
    // exits on its own (e.g. the user types `exit`) must drop it to end the read.
    let master: Arc<Mutex<Option<Box<dyn MasterPty + Send>>>> =
        Arc::new(Mutex::new(Some(pair.master)));

    let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>(256);
    let (cmd_tx, mut cmd_rx) = mpsc::unbounded_channel::<Cmd>();

    // Reader thread: blocking PTY reads -> output channel. Ends on EOF, which
    // drops out_tx so the backend emits the close event.
    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if out_tx.blocking_send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });

    // Exit watcher: block until the child exits, then drop the master to force
    // the reader's EOF (and thus the close event).
    {
        let master = master.clone();
        std::thread::spawn(move || {
            let _ = child.wait();
            *master.lock().unwrap() = None;
        });
    }

    // Driver thread: owns the writer and a killer; resizes via the shared master.
    std::thread::spawn(move || {
        while let Some(cmd) = cmd_rx.blocking_recv() {
            match cmd {
                Cmd::Input(data) => {
                    if writer.write_all(&data).is_err() {
                        break;
                    }
                    let _ = writer.flush();
                }
                Cmd::Resize { cols, rows } => {
                    if let Some(m) = master.lock().unwrap().as_ref() {
                        let _ = m.resize(PtySize {
                            rows,
                            cols,
                            pixel_width: 0,
                            pixel_height: 0,
                        });
                    }
                }
                Cmd::Close => break,
            }
        }
        let _ = killer.kill();
        *master.lock().unwrap() = None;
    });

    Ok((LocalSession { cmd_tx }, out_rx))
}

/// Whether this process is already running elevated (Administrator). Used to
/// decide if an admin shell request must relaunch the app. Always false off
/// Windows, where "admin" means `sudo` inside the shell instead.
pub fn is_elevated() -> bool {
    #[cfg(windows)]
    {
        is_elevated::is_elevated()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    // Round-trips a command through a real local shell: write `echo terminute`,
    // expect the string back. Uses cmd on Windows and `$SHELL` on Unix, so it
    // runs in CI on both. ConPTY probes the terminal with a cursor-position
    // query (`ESC[6n`) and stalls until answered, exactly as the real xterm.js
    // frontend answers it - so the test replies the same way.
    #[tokio::test]
    async fn echo_roundtrip() {
        let shell = if cfg!(windows) { "cmd" } else { "default" };
        let (session, mut out) = open_local(shell, 80, 24).expect("open local shell");
        session
            .send(b"echo terminute\r\n".to_vec())
            .await
            .expect("send");

        let mut acc = String::new();
        let _ = tokio::time::timeout(Duration::from_secs(20), async {
            while let Some(chunk) = out.recv().await {
                let s = String::from_utf8_lossy(&chunk);
                if s.contains("\u{1b}[6n") {
                    let _ = session.send(b"\x1b[1;1R".to_vec()).await;
                }
                acc.push_str(&s);
                if acc.contains("terminute") {
                    return;
                }
            }
        })
        .await;

        assert!(acc.contains("terminute"), "shell output was: {acc:?}");

        // Exiting the shell must end the output stream (reader hits EOF). This
        // guards the Windows ConPTY case where the master has to be dropped.
        session.send(b"exit\r\n".to_vec()).await.expect("send exit");
        let closed = tokio::time::timeout(Duration::from_secs(10), async {
            while out.recv().await.is_some() {}
        })
        .await;
        assert!(closed.is_ok(), "output stream did not close after `exit`");
    }
}
