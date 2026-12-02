//! `terminute-core`: the host vault and its model.
//!
//! Pure logic only — no UI and no network code. The whole vault is serialized
//! to JSON and sealed with a master password into one encrypted blob (via
//! `cocoon`: Argon2-class KDF + AEAD, so we never choose ciphers ourselves).
//! Secrets live only inside the decrypted [`Vault`] held by the backend; the
//! [`HostMeta`] view sent to the UI never carries them.
#![forbid(unsafe_code)]

use std::path::Path;

use cocoon::Cocoon;
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// Wrong master password, or the file is not a vault / is corrupt.
    #[error("vault locked, wrong password, or corrupt")]
    Crypto,
    #[error("serialize: {0}")]
    Serde(#[from] serde_json::Error),
}

/// How to authenticate to a host. The `secret` on [`Host`] is the password or
/// the key passphrase depending on this.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AuthKind {
    Password,
    Key { path: String },
}

impl AuthKind {
    fn tag(&self) -> &'static str {
        match self {
            AuthKind::Password => "password",
            AuthKind::Key { .. } => "key",
        }
    }
}

/// A saved host. `secret` is sensitive and is never exposed through [`HostMeta`].
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Host {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub group_id: Option<String>,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth: AuthKind,
    /// Password or key passphrase. Optional (e.g. a key with no passphrase).
    #[serde(default)]
    pub secret: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: String,
    pub name: String,
}

/// Secret-free view of a host, safe to send to the frontend.
#[derive(Serialize, Clone, Debug)]
pub struct HostMeta {
    pub id: String,
    pub name: String,
    pub group_id: Option<String>,
    pub host: String,
    pub port: u16,
    pub user: String,
    pub auth_kind: String,
    pub key_path: Option<String>,
    pub has_secret: bool,
}

/// The whole vault: everything sealed by the master password.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Vault {
    #[serde(default)]
    pub groups: Vec<Group>,
    #[serde(default)]
    pub hosts: Vec<Host>,
}

/// A fresh random id for a host or group.
pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Vault {
    /// Seal the vault into an encrypted blob under `password`.
    pub fn encrypt(&self, password: &str) -> Result<Vec<u8>, VaultError> {
        let json = serde_json::to_vec(self)?;
        let mut cocoon = Cocoon::new(password.as_bytes());
        cocoon.wrap(&json).map_err(|_| VaultError::Crypto)
    }

    /// Open an encrypted blob with `password`.
    pub fn decrypt(blob: &[u8], password: &str) -> Result<Vault, VaultError> {
        let cocoon = Cocoon::new(password.as_bytes());
        let json = cocoon.unwrap(blob).map_err(|_| VaultError::Crypto)?;
        Ok(serde_json::from_slice(&json)?)
    }

    /// Write the sealed vault to `path` (overwrites).
    pub fn save(&self, path: &Path, password: &str) -> Result<(), VaultError> {
        std::fs::write(path, self.encrypt(password)?)?;
        Ok(())
    }

    /// Read and open a sealed vault from `path`.
    pub fn unlock(path: &Path, password: &str) -> Result<Vault, VaultError> {
        Self::decrypt(&std::fs::read(path)?, password)
    }

    /// Secret-free view of every host, for the UI.
    pub fn metas(&self) -> Vec<HostMeta> {
        self.hosts
            .iter()
            .map(|h| HostMeta {
                id: h.id.clone(),
                name: h.name.clone(),
                group_id: h.group_id.clone(),
                host: h.host.clone(),
                port: h.port,
                user: h.user.clone(),
                auth_kind: h.auth.tag().to_string(),
                key_path: match &h.auth {
                    AuthKind::Key { path } => Some(path.clone()),
                    AuthKind::Password => None,
                },
                has_secret: h.secret.as_deref().is_some_and(|s| !s.is_empty()),
            })
            .collect()
    }

    pub fn host(&self, id: &str) -> Option<&Host> {
        self.hosts.iter().find(|h| h.id == id)
    }

    /// Insert a new host (empty id → assigned) or replace the one with its id.
    /// Returns the id.
    pub fn upsert_host(&mut self, mut host: Host) -> String {
        if host.id.is_empty() {
            host.id = new_id();
        }
        let id = host.id.clone();
        match self.hosts.iter_mut().find(|h| h.id == id) {
            Some(slot) => *slot = host,
            None => self.hosts.push(host),
        }
        id
    }

    pub fn delete_host(&mut self, id: &str) {
        self.hosts.retain(|h| h.id != id);
    }

    /// Insert or replace a group; empty id → assigned. Returns the id.
    pub fn upsert_group(&mut self, mut group: Group) -> String {
        if group.id.is_empty() {
            group.id = new_id();
        }
        let id = group.id.clone();
        match self.groups.iter_mut().find(|g| g.id == id) {
            Some(slot) => *slot = group,
            None => self.groups.push(group),
        }
        id
    }

    /// Delete a group; its hosts fall back to ungrouped rather than vanish.
    pub fn delete_group(&mut self, id: &str) {
        self.groups.retain(|g| g.id != id);
        for h in &mut self.hosts {
            if h.group_id.as_deref() == Some(id) {
                h.group_id = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vault {
        let mut v = Vault::default();
        let gid = v.upsert_group(Group {
            id: String::new(),
            name: "prod".into(),
        });
        v.upsert_host(Host {
            id: String::new(),
            name: "web".into(),
            group_id: Some(gid),
            host: "10.0.0.1".into(),
            port: 22,
            user: "deploy".into(),
            auth: AuthKind::Password,
            secret: Some("hunter2".into()),
        });
        v
    }

    #[test]
    fn round_trip_preserves_secret() {
        let v = sample();
        let blob = v.encrypt("master").unwrap();
        let back = Vault::decrypt(&blob, "master").unwrap();
        assert_eq!(back.hosts[0].secret.as_deref(), Some("hunter2"));
        assert_eq!(back.groups[0].name, "prod");
    }

    #[test]
    fn wrong_password_fails() {
        let blob = sample().encrypt("master").unwrap();
        assert!(matches!(
            Vault::decrypt(&blob, "nope"),
            Err(VaultError::Crypto)
        ));
    }

    #[test]
    fn metas_hide_secret_but_flag_it() {
        let metas = sample().metas();
        assert_eq!(metas[0].auth_kind, "password");
        assert!(metas[0].has_secret);
        // HostMeta has no `secret` field at all — this is the frontend's view.
        let json = serde_json::to_string(&metas[0]).unwrap();
        assert!(!json.contains("hunter2"));
    }

    #[test]
    fn crud_and_group_orphaning() {
        let mut v = sample();
        let gid = v.groups[0].id.clone();
        let hid = v.hosts[0].id.clone();

        // update in place (same id) does not duplicate
        let mut edited = v.hosts[0].clone();
        edited.name = "web1".into();
        v.upsert_host(edited);
        assert_eq!(v.hosts.len(), 1);
        assert_eq!(v.host(&hid).unwrap().name, "web1");

        // deleting the group ungroups its host
        v.delete_group(&gid);
        assert!(v.groups.is_empty());
        assert_eq!(v.host(&hid).unwrap().group_id, None);

        v.delete_host(&hid);
        assert!(v.hosts.is_empty());
    }
}
