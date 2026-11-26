//! The vault (ADR-026): the broker's own long-lived Claude token from `claude setup-token`, the
//! one login the broker lends. Never the owner's own Claude Code keychain item: one refresher
//! per login (SP-1, single-writer rule).
//!
//! `<data>/vault.json` holds the token sealed with XChaCha20-Poly1305. The 32-byte key lives in
//! the macOS Keychain (service `muster-vault`, account = the data folder), or in `<data>/vault.key`
//! (mode 0600) on other systems and in tests. The token is never logged, audited or returned.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use muster_proto::api::VaultStatus;
use muster_proto::worker::Secret;
use serde::{Deserialize, Serialize};
use tokio::io::AsyncWriteExt;

pub const DAY_MS: u64 = 24 * 60 * 60 * 1000;
/// `claude setup-token` gives a one-year token.
pub const DEFAULT_DAYS: u64 = 365;
/// Needs you: Sign in again, this many days before the token ends.
pub const SIGN_IN_AGAIN_DAYS: i64 = 7;
const KEYCHAIN_SERVICE: &str = "muster-vault";
const AAD: &[u8] = b"muster-vault/claude/v1";
const MAX_TOKEN: usize = 4096;

/// Where the vault key lives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultKey {
    /// The macOS login Keychain, through `/usr/bin/security`.
    Keychain,
    /// `<data>/vault.key`, mode 0600. Other systems and tests.
    File,
}

#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("keychain: {0}")]
    Keychain(String),
    #[error("the vault key does not open the stored token")]
    Crypto,
    #[error("{0}")]
    BadToken(&'static str),
}

#[derive(Default, Serialize, Deserialize)]
struct VaultFile {
    claude: Option<Sealed>,
}

#[derive(Serialize, Deserialize)]
struct Sealed {
    nonce: String,
    ciphertext: String,
    expires_ms: u64,
    saved_ms: u64,
}

struct Login {
    token: Secret,
    expires_ms: u64,
}

pub(crate) struct Vault {
    data_dir: PathBuf,
    key: VaultKey,
    claude: Mutex<Option<Login>>,
    /// Serializes writes to `vault.json`.
    write: tokio::sync::Mutex<()>,
}

impl Vault {
    /// Open the vault. A missing key or an unreadable file leaves it empty (stage 1: no lending).
    pub(crate) async fn open(data_dir: &Path, key: VaultKey) -> Self {
        let vault = Self {
            data_dir: data_dir.to_path_buf(),
            key,
            claude: Mutex::new(None),
            write: tokio::sync::Mutex::new(()),
        };
        match vault.load().await {
            Ok(login) => *vault.lock() = login,
            Err(e) => tracing::warn!(error = %e, "the vault is empty: cannot read vault.json"),
        }
        vault
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Option<Login>> {
        self.claude.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn file(&self) -> PathBuf {
        self.data_dir.join("vault.json")
    }

    async fn load(&self) -> Result<Option<Login>, VaultError> {
        let raw = match tokio::fs::read(self.file()).await {
            Ok(raw) => raw,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        let file: VaultFile = serde_json::from_slice(&raw)?;
        let Some(sealed) = file.claude else {
            return Ok(None);
        };
        let Some(key) = self.read_key().await? else {
            return Err(VaultError::Crypto);
        };
        let nonce = B64.decode(&sealed.nonce).map_err(|_| VaultError::Crypto)?;
        let ct = B64
            .decode(&sealed.ciphertext)
            .map_err(|_| VaultError::Crypto)?;
        if nonce.len() != 24 {
            return Err(VaultError::Crypto);
        }
        let plain = XChaCha20Poly1305::new(Key::from_slice(&key))
            .decrypt(XNonce::from_slice(&nonce), Payload { msg: &ct, aad: AAD })
            .map_err(|_| VaultError::Crypto)?;
        let token = String::from_utf8(plain).map_err(|_| VaultError::Crypto)?;
        Ok(Some(Login {
            token: Secret(token),
            expires_ms: sealed.expires_ms,
        }))
    }

    /// Store a new token, replacing the old one.
    pub(crate) async fn put(
        &self,
        token: &str,
        expires_ms: Option<u64>,
        now: u64,
    ) -> Result<VaultStatus, VaultError> {
        let token = token.trim();
        if token.is_empty() {
            return Err(VaultError::BadToken(
                "Paste the token from claude setup-token",
            ));
        }
        if token.len() > MAX_TOKEN || !token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(VaultError::BadToken(
                "That does not look like a token: one line, no spaces",
            ));
        }
        let expires_ms = expires_ms.unwrap_or(now + DEFAULT_DAYS * DAY_MS);
        if expires_ms <= now {
            return Err(VaultError::BadToken("That end date has passed"));
        }
        let _w = self.write.lock().await;
        let key = self.key_or_create().await?;
        let nonce: [u8; 24] = rand::random();
        let ct = XChaCha20Poly1305::new(Key::from_slice(&key))
            .encrypt(
                XNonce::from_slice(&nonce),
                Payload {
                    msg: token.as_bytes(),
                    aad: AAD,
                },
            )
            .map_err(|_| VaultError::Crypto)?;
        let file = VaultFile {
            claude: Some(Sealed {
                nonce: B64.encode(nonce),
                ciphertext: B64.encode(ct),
                expires_ms,
                saved_ms: now,
            }),
        };
        write_private(&self.file(), &serde_json::to_vec_pretty(&file)?).await?;
        *self.lock() = Some(Login {
            token: Secret(token.to_string()),
            expires_ms,
        });
        Ok(self.status(now))
    }

    pub(crate) fn status(&self, now: u64) -> VaultStatus {
        match &*self.lock() {
            None => VaultStatus {
                present: false,
                expires_ms: None,
                days_left: None,
                sign_in_again: false,
            },
            Some(l) => {
                let days_left = (l.expires_ms as i64 - now as i64).div_euclid(DAY_MS as i64);
                VaultStatus {
                    present: true,
                    expires_ms: Some(l.expires_ms),
                    days_left: Some(days_left),
                    sign_in_again: days_left < SIGN_IN_AGAIN_DAYS,
                }
            }
        }
    }

    /// The token to lend, while it has not ended.
    pub(crate) fn lendable(&self, now: u64) -> Option<Secret> {
        self.lock()
            .as_ref()
            .filter(|l| l.expires_ms > now)
            .map(|l| l.token.clone())
    }

    async fn read_key(&self) -> Result<Option<[u8; 32]>, VaultError> {
        match self.key {
            VaultKey::File => match tokio::fs::read_to_string(self.key_file()).await {
                Ok(s) => Ok(Some(parse_key(&s)?)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            },
            VaultKey::Keychain => {
                let out = tokio::process::Command::new("/usr/bin/security")
                    .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a"])
                    .arg(self.account()?)
                    .arg("-w")
                    .kill_on_drop(true)
                    .output()
                    .await?;
                if !out.status.success() {
                    return Ok(None);
                }
                Ok(Some(parse_key(&String::from_utf8_lossy(&out.stdout))?))
            }
        }
    }

    async fn key_or_create(&self) -> Result<[u8; 32], VaultError> {
        if let Some(k) = self.read_key().await? {
            return Ok(k);
        }
        let key: [u8; 32] = rand::random();
        let hex = hex(&key);
        match self.key {
            VaultKey::File => write_private(&self.key_file(), hex.as_bytes()).await?,
            VaultKey::Keychain => {
                // `security -i` reads the command from stdin, so the key is never on a command line.
                let account = self.account()?;
                let mut child = tokio::process::Command::new("/usr/bin/security")
                    .arg("-i")
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::piped())
                    .kill_on_drop(true)
                    .spawn()?;
                if let Some(mut stdin) = child.stdin.take() {
                    let line = format!(
                        "add-generic-password -U -s {KEYCHAIN_SERVICE} -a \"{account}\" -w \"{hex}\"\n"
                    );
                    stdin.write_all(line.as_bytes()).await?;
                }
                let out = child.wait_with_output().await?;
                if !out.status.success() {
                    return Err(VaultError::Keychain(format!(
                        "security add-generic-password failed: {}",
                        String::from_utf8_lossy(&out.stderr).trim()
                    )));
                }
            }
        }
        // Read back, so a key that did not stick fails now and not after a restart.
        self.read_key()
            .await?
            .filter(|k| *k == key)
            .ok_or_else(|| VaultError::Keychain("the new vault key could not be read back".into()))
    }

    fn key_file(&self) -> PathBuf {
        self.data_dir.join("vault.key")
    }

    /// The Keychain account: the data folder, so two brokers on one Mac keep separate keys.
    fn account(&self) -> Result<String, VaultError> {
        let a = self.data_dir.to_string_lossy().into_owned();
        if a.chars().any(|c| c == '"' || c == '\\' || c.is_control()) {
            return Err(VaultError::Keychain(
                "the data folder path has a quote, backslash or control character".into(),
            ));
        }
        Ok(a)
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn parse_key(s: &str) -> Result<[u8; 32], VaultError> {
    let s = s.trim();
    let mut key = [0u8; 32];
    if s.len() != 64 {
        return Err(VaultError::Crypto);
    }
    for (i, k) in key.iter_mut().enumerate() {
        *k = u8::from_str_radix(&s[2 * i..2 * i + 2], 16).map_err(|_| VaultError::Crypto)?;
    }
    Ok(key)
}

/// Write a file only its owner can read (mode 0600), replacing it in one step.
async fn write_private(path: &Path, data: &[u8]) -> Result<(), VaultError> {
    let tmp = path.with_extension("tmp");
    let _ = tokio::fs::remove_file(&tmp).await;
    let mut f = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)
        .await?;
    f.write_all(data).await?;
    f.sync_all().await?;
    drop(f);
    tokio::fs::rename(&tmp, path).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn round_trips_with_a_file_key_and_status_has_no_token() {
        let dir = std::env::temp_dir().join(format!("muster-vault-{}", rand::random::<u64>()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let now = 1_000 * DAY_MS;
        let v = Vault::open(&dir, VaultKey::File).await;
        assert!(!v.status(now).present);
        assert!(v.lendable(now).is_none());
        let st = v.put("sk-ant-oat01-secret", None, now).await.unwrap();
        assert_eq!(st.days_left, Some(DEFAULT_DAYS as i64));
        assert!(!st.sign_in_again);
        // Sealed on disk, the key file is private.
        let raw = std::fs::read_to_string(dir.join("vault.json")).unwrap();
        assert!(!raw.contains("sk-ant-oat01-secret"));
        use std::os::unix::fs::PermissionsExt;
        for f in ["vault.json", "vault.key"] {
            let mode = std::fs::metadata(dir.join(f)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "{f}");
        }
        // A fresh open reads it back.
        let v2 = Vault::open(&dir, VaultKey::File).await;
        assert_eq!(v2.lendable(now).unwrap().0, "sk-ant-oat01-secret");
        assert!(v2.lendable(now + 400 * DAY_MS).is_none());
        // Sign in again 7 days before the end.
        assert!(v2.status(now + 359 * DAY_MS).sign_in_again);
        // A wrong key does not open it.
        std::fs::write(dir.join("vault.key"), "00".repeat(32)).unwrap();
        assert!(!Vault::open(&dir, VaultKey::File).await.status(now).present);
        assert!(v.put("two words", None, now).await.is_err());
        assert!(v.put("x", Some(now - 1), now).await.is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
