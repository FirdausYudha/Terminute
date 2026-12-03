//! `terminute-ssh`: a thin async wrapper over `russh` for interactive shell
//! sessions.
//!
//! The library knows nothing about the UI or how host keys are stored. On an
//! unknown server key it asks the caller to approve a fingerprint over a
//! channel (`HostKeyRequest`); the caller owns the known-hosts store and the
//! trust-on-first-use prompt.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use russh::client;
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::ChannelMsg;
use tokio::sync::{mpsc, oneshot};

const DEFAULT_COLS: u32 = 80;
const DEFAULT_ROWS: u32 = 24;

#[derive(Debug, thiserror::Error)]
pub enum SshError {
    #[error(transparent)]
    Russh(#[from] russh::Error),
    #[error("authentication failed")]
    AuthFailed,
    #[error("host key rejected")]
    HostKeyRejected,
    #[error("could not load private key: {0}")]
    KeyLoad(String),
    #[error("session closed")]
    Closed,
}

/// How to authenticate to the server.
pub enum Auth {
    Password(String),
    Key {
        path: PathBuf,
        passphrase: Option<String>,
    },
}

/// Everything needed to open a session.
pub struct SshParams {
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: Auth,
}

/// The library's request for the caller to approve a server key. The caller
/// checks its known-hosts store and replies `true` to trust, `false` to reject.
pub struct HostKeyRequest {
    pub fingerprint: String,
    pub reply: oneshot::Sender<bool>,
}

enum Cmd {
    Input(Vec<u8>),
    Resize { cols: u16, rows: u16 },
    Close,
}

/// A live interactive shell. Drop it (or call [`Session::close`]) to end it; the
/// underlying [`Connection`] stays up while any channel is open.
pub struct Session {
    cmd_tx: mpsc::Sender<Cmd>,
}

impl Session {
    /// Send bytes typed by the user to the remote shell.
    pub async fn send(&self, data: Vec<u8>) -> Result<(), SshError> {
        self.cmd_tx
            .send(Cmd::Input(data))
            .await
            .map_err(|_| SshError::Closed)
    }

    /// Tell the remote shell the terminal was resized.
    pub async fn resize(&self, cols: u16, rows: u16) -> Result<(), SshError> {
        self.cmd_tx
            .send(Cmd::Resize { cols, rows })
            .await
            .map_err(|_| SshError::Closed)
    }

    /// Close the session.
    pub async fn close(&self) -> Result<(), SshError> {
        self.cmd_tx
            .send(Cmd::Close)
            .await
            .map_err(|_| SshError::Closed)
    }
}

struct Handler {
    hostkey_tx: mpsc::Sender<HostKeyRequest>,
}

impl client::Handler for Handler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let fingerprint = fingerprint(server_public_key);
        let (reply, rx) = oneshot::channel();
        if self
            .hostkey_tx
            .send(HostKeyRequest { fingerprint, reply })
            .await
            .is_err()
        {
            return Ok(false);
        }
        Ok(rx.await.unwrap_or(false))
    }
}

fn fingerprint(key: &PublicKeyOrCertificate) -> String {
    use russh::keys::ssh_key::HashAlg;
    match key {
        PublicKeyOrCertificate::PublicKey { key, .. } => {
            key.fingerprint(HashAlg::Sha256).to_string()
        }
        PublicKeyOrCertificate::Certificate(cert) => {
            cert.public_key().fingerprint(HashAlg::Sha256).to_string()
        }
    }
}

/// An authenticated SSH connection. One transport multiplexes any number of
/// channels — an interactive shell, SFTP, port-forward tunnels. Methods take
/// `&self`; each spawned channel task holds an `Arc` clone, so the connection
/// stays up as long as anything it opened is alive.
pub struct Connection {
    handle: Arc<client::Handle<Handler>>,
}

/// Connect and authenticate. `hostkey_tx` receives one [`HostKeyRequest`] during
/// the handshake if the server key needs approval. Open a shell (or, later, SFTP
/// / a forward) on the returned [`Connection`].
pub async fn connect(
    params: SshParams,
    hostkey_tx: mpsc::Sender<HostKeyRequest>,
) -> Result<Connection, SshError> {
    let config = Arc::new(client::Config {
        inactivity_timeout: Some(Duration::from_secs(3600)),
        ..Default::default()
    });

    let handler = Handler { hostkey_tx };
    let mut handle = client::connect(config, (params.host.as_str(), params.port), handler).await?;

    let authed = match params.auth {
        Auth::Password(password) => {
            handle
                .authenticate_password(params.user.as_str(), password)
                .await?
        }
        Auth::Key { path, passphrase } => {
            let key = load_secret_key(&path, passphrase.as_deref())
                .map_err(|e| SshError::KeyLoad(e.to_string()))?;
            let key = PrivateKeyWithHashAlg::new(Arc::new(key), None);
            handle
                .authenticate_publickey(params.user.as_str(), key)
                .await?
        }
    };
    if !authed.success() {
        return Err(SshError::AuthFailed);
    }

    Ok(Connection {
        handle: Arc::new(handle),
    })
}

impl Connection {
    /// Open an interactive PTY shell. Returns the [`Session`] handle and a
    /// receiver of raw output bytes from the remote shell.
    pub async fn open_shell(&self) -> Result<(Session, mpsc::Receiver<Vec<u8>>), SshError> {
        let mut channel = self.handle.channel_open_session().await?;
        channel
            .request_pty(
                true,
                "xterm-256color",
                DEFAULT_COLS,
                DEFAULT_ROWS,
                0,
                0,
                &[],
            )
            .await?;
        channel.request_shell(true).await?;

        let (cmd_tx, mut cmd_rx) = mpsc::channel::<Cmd>(64);
        let (out_tx, out_rx) = mpsc::channel::<Vec<u8>>(256);
        let keepalive = self.handle.clone();

        tokio::spawn(async move {
            // Hold the connection open for the life of this shell.
            let _keepalive = keepalive;
            loop {
                tokio::select! {
                    msg = channel.wait() => match msg {
                        Some(ChannelMsg::Data { data }) => {
                            if out_tx.send(data.to_vec()).await.is_err() {
                                break;
                            }
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) => {
                            let _ = out_tx.send(data.to_vec()).await;
                        }
                        Some(ChannelMsg::Eof) | Some(ChannelMsg::Close) | None => break,
                        _ => {}
                    },
                    cmd = cmd_rx.recv() => match cmd {
                        Some(Cmd::Input(data)) => {
                            if channel.data_bytes(data).await.is_err() {
                                break;
                            }
                        }
                        Some(Cmd::Resize { cols, rows }) => {
                            let _ = channel.window_change(cols as u32, rows as u32, 0, 0).await;
                        }
                        Some(Cmd::Close) | None => break,
                    },
                }
            }
        });

        Ok((Session { cmd_tx }, out_rx))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Manual check against ANY reachable SSH server (no Docker needed). Set
    //   TERMINUTE_TEST_HOST [TERMINUTE_TEST_PORT] TERMINUTE_TEST_USER TERMINUTE_TEST_PASS
    // then: cargo test -p terminute-ssh -- --ignored --nocapture
    // With no host set it skips, so it never fails CI.
    #[tokio::test]
    #[ignore]
    async fn connects_with_password() {
        let Ok(host) = std::env::var("TERMINUTE_TEST_HOST") else {
            eprintln!("skipped: set TERMINUTE_TEST_HOST / _PORT / _USER / _PASS to run");
            return;
        };
        let port = std::env::var("TERMINUTE_TEST_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(22);
        let user = std::env::var("TERMINUTE_TEST_USER").unwrap_or_else(|_| "root".into());
        let pass = std::env::var("TERMINUTE_TEST_PASS").unwrap_or_default();

        let (hk_tx, mut hk_rx) = mpsc::channel::<HostKeyRequest>(1);
        tokio::spawn(async move {
            while let Some(req) = hk_rx.recv().await {
                let _ = req.reply.send(true);
            }
        });

        let conn = connect(
            SshParams {
                host,
                port,
                user,
                auth: Auth::Password(pass),
            },
            hk_tx,
        )
        .await
        .expect("connect");
        let (session, mut out) = conn.open_shell().await.expect("open shell");

        let first = tokio::time::timeout(Duration::from_secs(10), out.recv())
            .await
            .expect("timeout")
            .expect("output");
        assert!(!first.is_empty());
        session.close().await.ok();
    }
}
