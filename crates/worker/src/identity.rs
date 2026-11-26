//! The worker's ed25519 key in `<folder>/.muster/worker.json` (mode 0600).

use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as B64;
use ed25519_dalek::{Signer, SigningKey};
use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};

#[derive(Serialize, Deserialize)]
struct KeyFile {
    /// ed25519 secret key (32 bytes), base64.
    secret_key: String,
    /// ed25519 public key, base64. Informational; the secret key is the source of truth.
    public_key: String,
}

pub struct Identity {
    key: SigningKey,
}

impl Identity {
    /// Load the key, or create it on first start. Refuses a key file other users can read.
    pub fn load_or_create(path: &Path) -> Result<Self> {
        if path.exists() {
            let mode = fs::metadata(path)?.permissions().mode();
            if mode & 0o077 != 0 {
                return Err(Error::Key(format!(
                    "{} is readable by others (mode {:o}). Run: chmod 600 {}",
                    path.display(),
                    mode & 0o777,
                    path.display()
                )));
            }
            let file: KeyFile = serde_json::from_slice(&fs::read(path)?)?;
            let bytes = B64
                .decode(&file.secret_key)
                .map_err(|e| Error::Key(e.to_string()))?;
            let secret: [u8; 32] = bytes
                .try_into()
                .map_err(|_| Error::Key("secret key is not 32 bytes".into()))?;
            return Ok(Self {
                key: SigningKey::from_bytes(&secret),
            });
        }
        let secret: [u8; 32] = rand::random();
        let me = Self {
            key: SigningKey::from_bytes(&secret),
        };
        let file = KeyFile {
            secret_key: B64.encode(secret),
            public_key: me.public_key(),
        };
        let mut f = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(&serde_json::to_vec_pretty(&file)?)?;
        f.sync_all()?;
        Ok(me)
    }

    pub fn public_key(&self) -> String {
        B64.encode(self.key.verifying_key().to_bytes())
    }

    /// Sign the challenge nonce (base64 in, base64 signature out).
    pub fn sign_nonce(&self, nonce_b64: &str) -> Result<String> {
        let nonce = B64
            .decode(nonce_b64)
            .map_err(|e| Error::Key(format!("bad nonce: {e}")))?;
        Ok(B64.encode(self.key.sign(&nonce).to_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};

    #[test]
    fn creates_0600_and_reloads_same_key() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("worker.json");
        let a = Identity::load_or_create(&p).unwrap();
        assert_eq!(
            fs::metadata(&p).unwrap().permissions().mode() & 0o777,
            0o600
        );
        let b = Identity::load_or_create(&p).unwrap();
        assert_eq!(a.public_key(), b.public_key());

        let nonce = B64.encode([7u8; 32]);
        let sig = B64.decode(a.sign_nonce(&nonce).unwrap()).unwrap();
        let vk: [u8; 32] = B64.decode(a.public_key()).unwrap().try_into().unwrap();
        let vk = VerifyingKey::from_bytes(&vk).unwrap();
        let sig = Signature::from_slice(&sig).unwrap();
        vk.verify(&[7u8; 32], &sig).unwrap();
    }

    #[test]
    fn refuses_key_readable_by_others() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("worker.json");
        Identity::load_or_create(&p).unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o644)).unwrap();
        let err = Identity::load_or_create(&p).err().unwrap();
        assert!(err.to_string().contains("readable by others"), "{err}");
    }
}
