//! `terminute-ssh`: a thin async wrapper over `russh` for interactive shell
//! sessions.
//!
//! The library knows nothing about the UI or how host keys are stored. On an
//! unknown server key it asks the caller to approve a fingerprint over a
//! channel (`HostKeyRequest`); the caller owns the known-hosts store and the
//! trust-on-first-use prompt.
#![forbid(unsafe_code)]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client;
use russh::keys::{load_secret_key, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg};
use russh_sftp::client::SftpSession;
use serde::Serialize;
use tokio::io::{copy_bidirectional, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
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
    #[error("sftp: {0}")]
    Sftp(String),
    #[error("port forward: {0}")]
    Forward(String),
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
    /// Inbound channels from a server-side (remote) port forward. Only consumed
    /// when this connection runs a remote forward; otherwise idle.
    forwarded_tx: mpsc::Sender<Channel<client::Msg>>,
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

    /// A connection arrived on a remote forward: accept it and hand the channel
    /// to the forward task (which pipes it to the local target).
    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<client::Msg>,
        _connected_address: &str,
        _connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: client::ChannelOpenHandle,
        _session: &mut client::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        let _ = self.forwarded_tx.send(channel).await;
        Ok(())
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
    /// Receiver for inbound remote-forward channels; taken by `forward_remote`.
    forwarded_rx: Mutex<Option<mpsc::Receiver<Channel<client::Msg>>>>,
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

    let (forwarded_tx, forwarded_rx) = mpsc::channel::<Channel<client::Msg>>(32);
    let handler = Handler {
        hostkey_tx,
        forwarded_tx,
    };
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
        forwarded_rx: Mutex::new(Some(forwarded_rx)),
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

    /// Open an SFTP session over this connection.
    pub async fn open_sftp(&self) -> Result<Sftp, SshError> {
        let channel = self.handle.channel_open_session().await?;
        channel.request_subsystem(true, "sftp").await?;
        let inner = SftpSession::new(channel.into_stream())
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))?;
        Ok(Sftp {
            inner,
            _keepalive: self.handle.clone(),
        })
    }

    /// Local forward: listen on `127.0.0.1:local_port` and tunnel each connection
    /// to `remote_host:remote_port` on the server side.
    pub async fn forward_local(
        &self,
        local_port: u16,
        remote_host: String,
        remote_port: u16,
    ) -> Result<Forward, SshError> {
        let listener = TcpListener::bind(("127.0.0.1", local_port))
            .await
            .map_err(|e| SshError::Forward(e.to_string()))?;
        let handle = self.handle.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, peer)) = listener.accept().await {
                let handle = handle.clone();
                let host = remote_host.clone();
                tokio::spawn(async move {
                    let Ok(channel) = handle
                        .channel_open_direct_tcpip(
                            host,
                            remote_port as u32,
                            "127.0.0.1",
                            peer.port() as u32,
                        )
                        .await
                    else {
                        return;
                    };
                    let mut stream = channel.into_stream();
                    let _ = copy_bidirectional(&mut socket, &mut stream).await;
                });
            }
        });
        Ok(Forward {
            task,
            handle: self.handle.clone(),
            cancel_remote: None,
        })
    }

    /// Remote forward: ask the server to listen on its `127.0.0.1:remote_port` and
    /// tunnel each connection back to `local_host:local_port` on this machine.
    /// (The server binds loopback; widening it needs `GatewayPorts` on the server.)
    pub async fn forward_remote(
        &self,
        remote_port: u16,
        local_host: String,
        local_port: u16,
    ) -> Result<Forward, SshError> {
        let bind = "127.0.0.1".to_string();
        let mut rx =
            self.forwarded_rx.lock().unwrap().take().ok_or_else(|| {
                SshError::Forward("connection already has a remote forward".into())
            })?;
        self.handle
            .tcpip_forward(bind.clone(), remote_port as u32)
            .await
            .map_err(|e| SshError::Forward(e.to_string()))?;
        let task = tokio::spawn(async move {
            while let Some(channel) = rx.recv().await {
                let host = local_host.clone();
                tokio::spawn(async move {
                    let Ok(mut target) = TcpStream::connect((host.as_str(), local_port)).await
                    else {
                        return;
                    };
                    let mut stream = channel.into_stream();
                    let _ = copy_bidirectional(&mut target, &mut stream).await;
                });
            }
        });
        Ok(Forward {
            task,
            handle: self.handle.clone(),
            cancel_remote: Some((bind, remote_port as u32)),
        })
    }

    /// Dynamic forward: a minimal SOCKS5 proxy on `127.0.0.1:local_port`. Each
    /// SOCKS CONNECT opens a direct-tcpip channel to the requested target.
    pub async fn forward_dynamic(&self, local_port: u16) -> Result<Forward, SshError> {
        let listener = TcpListener::bind(("127.0.0.1", local_port))
            .await
            .map_err(|e| SshError::Forward(e.to_string()))?;
        let handle = self.handle.clone();
        let task = tokio::spawn(async move {
            while let Ok((mut socket, peer)) = listener.accept().await {
                let handle = handle.clone();
                tokio::spawn(async move {
                    let Ok((host, port)) = socks5_connect_target(&mut socket).await else {
                        return;
                    };
                    let Ok(channel) = handle
                        .channel_open_direct_tcpip(
                            host,
                            port as u32,
                            "127.0.0.1",
                            peer.port() as u32,
                        )
                        .await
                    else {
                        return;
                    };
                    let mut stream = channel.into_stream();
                    let _ = copy_bidirectional(&mut socket, &mut stream).await;
                });
            }
        });
        Ok(Forward {
            task,
            handle: self.handle.clone(),
            cancel_remote: None,
        })
    }
}

/// A running port forward. Dropping it (or calling [`Forward::stop`]) tears down
/// the listener; connections already piping finish on their own.
pub struct Forward {
    task: tokio::task::JoinHandle<()>,
    handle: Arc<client::Handle<Handler>>,
    /// For a remote forward: the `(bind, port)` to cancel on the server.
    cancel_remote: Option<(String, u32)>,
}

impl Forward {
    /// Stop accepting new connections (and, for a remote forward, tell the server
    /// to stop listening).
    pub async fn stop(mut self) {
        self.task.abort();
        if let Some((addr, port)) = self.cancel_remote.take() {
            let _ = self.handle.cancel_tcpip_forward(addr, port).await;
        }
    }
}

impl Drop for Forward {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Minimal SOCKS5 (no-auth) handshake: negotiate, read a CONNECT request, reply
/// success, and return the requested `(host, port)`. Rejects anything else.
async fn socks5_connect_target(sock: &mut TcpStream) -> std::io::Result<(String, u16)> {
    let bad = |m: &str| std::io::Error::new(std::io::ErrorKind::InvalidData, m.to_string());

    // Greeting: VER, NMETHODS, METHODS…
    if sock.read_u8().await? != 0x05 {
        return Err(bad("not socks5"));
    }
    let n = sock.read_u8().await? as usize;
    let mut methods = vec![0u8; n];
    sock.read_exact(&mut methods).await?;
    // Choose "no authentication".
    sock.write_all(&[0x05, 0x00]).await?;

    // Request: VER, CMD, RSV, ATYP, DST.ADDR, DST.PORT
    let ver = sock.read_u8().await?;
    let cmd = sock.read_u8().await?;
    let _rsv = sock.read_u8().await?;
    let atyp = sock.read_u8().await?;
    if ver != 0x05 || cmd != 0x01 {
        // Only CONNECT is supported.
        let _ = sock
            .write_all(&[0x05, 0x07, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
            .await;
        return Err(bad("unsupported socks command"));
    }
    let host = match atyp {
        0x01 => {
            let mut a = [0u8; 4];
            sock.read_exact(&mut a).await?;
            format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3])
        }
        0x03 => {
            let len = sock.read_u8().await? as usize;
            let mut d = vec![0u8; len];
            sock.read_exact(&mut d).await?;
            String::from_utf8_lossy(&d).into_owned()
        }
        0x04 => {
            let mut a = [0u8; 16];
            sock.read_exact(&mut a).await?;
            std::net::Ipv6Addr::from(a).to_string()
        }
        _ => return Err(bad("bad address type")),
    };
    let port = sock.read_u16().await?;
    // Success reply (BND.ADDR 0.0.0.0:0 — clients ignore it for CONNECT).
    sock.write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
        .await?;
    Ok((host, port))
}

/// One entry in a remote directory listing. Secret-free; safe to send to the UI.
#[derive(Debug, Clone, Serialize)]
pub struct DirEntry {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    /// Modified time, seconds since the Unix epoch, if the server reports it.
    pub modified: Option<u64>,
    /// Unix mode bits, if the server reports them.
    pub permissions: Option<u32>,
}

/// A live SFTP session. Holds an `Arc` of the connection so it stays up.
pub struct Sftp {
    inner: SftpSession,
    _keepalive: Arc<client::Handle<Handler>>,
}

impl Sftp {
    /// List a directory (excluding `.` and `..`).
    pub async fn list(&self, path: &str) -> Result<Vec<DirEntry>, SshError> {
        let rd = self
            .inner
            .read_dir(path)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))?;
        let mut out = Vec::new();
        for e in rd {
            let name = e.file_name();
            if name == "." || name == ".." {
                continue;
            }
            let md = e.metadata();
            out.push(DirEntry {
                name,
                is_dir: md.is_dir(),
                size: md.size.unwrap_or(0),
                modified: md.mtime.map(u64::from),
                permissions: md.permissions,
            });
        }
        // Directories first, then by name (case-insensitive).
        out.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(out)
    }

    /// Resolve a path to its absolute form (e.g. the home dir for `.`).
    pub async fn canonicalize(&self, path: &str) -> Result<String, SshError> {
        self.inner
            .canonicalize(path)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))
    }

    /// Read a whole remote file into memory.
    pub async fn read(&self, path: &str) -> Result<Vec<u8>, SshError> {
        self.inner
            .read(path)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))
    }

    /// Write a whole file to the remote path (overwrites/creates).
    pub async fn write(&self, path: &str, data: &[u8]) -> Result<(), SshError> {
        self.inner
            .write(path, data)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))
    }

    pub async fn mkdir(&self, path: &str) -> Result<(), SshError> {
        self.inner
            .create_dir(path)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<(), SshError> {
        self.inner
            .rename(from, to)
            .await
            .map_err(|e| SshError::Sftp(e.to_string()))
    }

    pub async fn remove(&self, path: &str, is_dir: bool) -> Result<(), SshError> {
        let r = if is_dir {
            self.inner.remove_dir(path).await
        } else {
            self.inner.remove_file(path).await
        };
        r.map_err(|e| SshError::Sftp(e.to_string()))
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

        // SFTP on the same connection: resolve home and list it.
        let sftp = conn.open_sftp().await.expect("open sftp");
        let home = sftp.canonicalize(".").await.expect("realpath");
        let _ = sftp.list(&home).await.expect("list home");

        session.close().await.ok();
    }
}
