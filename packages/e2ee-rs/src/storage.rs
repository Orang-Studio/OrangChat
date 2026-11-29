use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;
use crate::epoch::ConversationKey;
use crate::identity::DeviceIdentity;
use crate::{from_base64, random_array, to_base64, E2eeError, Result, WRAP_NONCE_BYTES};
const STORE_FILE_MAGIC: &[u8; 4] = b"OCES";
const STORE_FILE_VERSION: u8 = 1;
const PROTECTION_PLAIN: u8 = 0;
const PROTECTION_PASSPHRASE_ARGON2ID: u8 = 1;
const PROTECTION_MASTER_KEY: u8 = 2;
const ARGON2_SALT_LEN: usize = 16;
pub trait SecretProvider: Send + Sync {
    fn load_secret(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>>;
    fn store_secret(&self, key: &str, value: &[u8]) -> Result<()>;
    fn delete_secret(&self, key: &str) -> Result<()>;
}

#[derive(Default)]
pub struct MemorySecretProvider {entries: Mutex<BTreeMap<String, Zeroizing<Vec<u8>>>>,}

impl MemorySecretProvider {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretProvider for MemorySecretProvider {
    fn load_secret(&self, key: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| E2eeError::Storage("secret provider lock poisoned".into()))?;
        Ok(guard.get(key).cloned())
    }

    fn store_secret(&self, key: &str, value: &[u8]) -> Result<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| E2eeError::Storage("secret provider lock poisoned".into()))?;
        guard.insert(key.to_string(), Zeroizing::new(value.to_vec()));
        Ok(())
    }

    fn delete_secret(&self, key: &str) -> Result<()> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| E2eeError::Storage("secret provider lock poisoned".into()))?;
        guard.remove(key);
        Ok(())
    }
}

#[derive(Clone)]
pub enum KeyProtection {
    Unencrypted,
    Passphrase(Zeroizing<String>),
    MasterKey(Zeroizing<[u8; 32]>),
}

impl std::fmt::Debug for KeyProtection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unencrypted => f.write_str("KeyProtection::Unencrypted"),
            Self::Passphrase(_) => f.write_str("KeyProtection::Passphrase([REDACTED])"),
            Self::MasterKey(_) => f.write_str("KeyProtection::MasterKey([REDACTED])"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredIdentityRecord {
    pub user_id: String,
    pub device_id: String,
    pub identity_generation: String,
    pub ik_sig_pkcs8_b64: String,
    pub ik_dh_pkcs8_b64: String,
}

pub struct LocalIdentity {
    pub user_id: String,
    pub device_id: String,
    pub identity_generation: String,
    pub identity: DeviceIdentity,
}

impl std::fmt::Debug for LocalIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LocalIdentity")
            .field("user_id", &self.user_id)
            .field("device_id", &self.device_id)
            .field("identity", &self.identity)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinnedPeer {
    pub user_id: String,
    pub genesis_commitment: String,
    pub verified_at: Option<String>,
    pub head_seq: u64,
    pub head_hash: String,
    pub entry_hashes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredEpochRecord {
    channel_id: String,
    epoch: u64,
    key_b64: String,
    next_seq: u64,
}

#[derive(Debug, Clone)]
pub struct EpochKeyEntry {
    pub channel_id: String,
    pub epoch: u64,
    pub key: ConversationKey,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StorePayload {
    identity: Option<StoredIdentityRecord>,
    epochs: BTreeMap<String, StoredEpochRecord>,
    pins: BTreeMap<String, PinnedPeer>,
}

pub trait KeyStore: Send + Sync {
    fn load_identity(&self) -> Result<Option<LocalIdentity>>;
    fn save_identity(&self, local: &LocalIdentity) -> Result<()>;
    fn delete_identity(&self) -> Result<()>;

    fn save_epoch_key(&self, channel_id: &str, epoch: u64, key: &ConversationKey) -> Result<()>;
    fn load_epoch_key(&self, channel_id: &str, epoch: u64) -> Result<Option<ConversationKey>>;
    fn reserve_seq(&self, channel_id: &str, epoch: u64) -> Result<u64>;
    fn known_epochs(&self, channel_id: &str) -> Result<Vec<u64>>;
    fn all_epoch_keys(&self) -> Result<Vec<EpochKeyEntry>>;

    fn get_pin(&self, user_id: &str) -> Result<Option<PinnedPeer>>;
    fn pin_peer(&self, pin: PinnedPeer) -> Result<()>;
    fn delete_pin(&self, user_id: &str) -> Result<()>;
}

pub struct FileKeyStore {
    path: PathBuf,
    protection: KeyProtection,
    lock: Mutex<()>,
}

impl FileKeyStore {
    pub fn new(path: impl Into<PathBuf>, protection: KeyProtection) -> Self {
        Self {
            path: path.into(),
            protection,
            lock: Mutex::new(()),
        }
    }

    pub fn with_secret_provider(
        path: impl Into<PathBuf>,
        provider: &dyn SecretProvider,
        secret_key: &str,
    ) -> Result<Self> {
        let master_key = match provider.load_secret(secret_key)? {
            Some(existing) => {
                if existing.len() != 32 {
                    return Err(E2eeError::InvalidLength {
                        field: "master_key",
                        expected: 32,
                        actual: existing.len(),
                    });
                }
                let mut arr = Zeroizing::new([0u8; 32]);
                arr.copy_from_slice(&existing);
                arr
            }
            None => {
                let fresh = Zeroizing::new(random_array::<32>());
                provider.store_secret(secret_key, fresh.as_ref())?;
                fresh
            }
        };
        Ok(Self::new(path, KeyProtection::MasterKey(master_key)))
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_state_unlocked(&self) -> Result<StorePayload> {
        if !self.path.exists() {
            return Ok(StorePayload::default());
        }
        let raw = fs::read(&self.path)?;
        if raw.len() < 6 || &raw[0..4] != STORE_FILE_MAGIC {
            return Err(E2eeError::Storage("not an OrangChat E2EE key store file".into()));
        }
        if raw[4] != STORE_FILE_VERSION {
            return Err(E2eeError::Storage(format!(
                "unsupported key store version {}",
                raw[4]
            )));
        }
        let mode = raw[5];
        let body = &raw[6..];
        let plaintext: Zeroizing<Vec<u8>> = match (mode, &self.protection) {
            (PROTECTION_PLAIN, KeyProtection::Unencrypted) => Zeroizing::new(body.to_vec()),
            (PROTECTION_PASSPHRASE_ARGON2ID, KeyProtection::Passphrase(passphrase)) => {
                if body.len() < ARGON2_SALT_LEN + WRAP_NONCE_BYTES + 16 {
                    return Err(E2eeError::Storage("truncated encrypted key store".into()));
                }
                let salt = &body[..ARGON2_SALT_LEN];
                let nonce = &body[ARGON2_SALT_LEN..ARGON2_SALT_LEN + WRAP_NONCE_BYTES];
                let ciphertext = &body[ARGON2_SALT_LEN + WRAP_NONCE_BYTES..];
                let key = derive_argon2_key(passphrase.as_bytes(), salt)?;
                let aad = &raw[..6 + ARGON2_SALT_LEN];
                decrypt_store_blob(&key, nonce, ciphertext, aad)?
            }
            (PROTECTION_MASTER_KEY, KeyProtection::MasterKey(master_key)) => {
                if body.len() < WRAP_NONCE_BYTES + 16 {
                    return Err(E2eeError::Storage("truncated encrypted key store".into()));
                }
                let (nonce, ciphertext) = body.split_at(WRAP_NONCE_BYTES);
                let aad = &raw[..6];
                decrypt_store_blob(master_key, nonce, ciphertext, aad)?
            }
            _ => {
                return Err(E2eeError::Storage(
                    "key store protection mode does not match file header".into(),
                ))
            }
        };
        Ok(serde_json::from_slice(&plaintext)?)
    }

    fn write_state_unlocked(&self, state: &StorePayload) -> Result<()> {
        let plaintext = Zeroizing::new(serde_json::to_vec(state)?);
        let mut out = Vec::new();
        out.extend_from_slice(STORE_FILE_MAGIC);
        out.push(STORE_FILE_VERSION);

        match &self.protection {
            KeyProtection::Unencrypted => {
                out.push(PROTECTION_PLAIN);
                out.extend_from_slice(&plaintext);
            }
            KeyProtection::Passphrase(passphrase) => {
                out.push(PROTECTION_PASSPHRASE_ARGON2ID);
                let salt = random_array::<ARGON2_SALT_LEN>();
                out.extend_from_slice(&salt);
                let aad = out.clone();
                let key = derive_argon2_key(passphrase.as_bytes(), &salt)?;
                let nonce = random_array::<WRAP_NONCE_BYTES>();
                let ciphertext = encrypt_store_blob(&key, &nonce, &plaintext, &aad)?;
                out.extend_from_slice(&nonce);
                out.extend_from_slice(&ciphertext);
            }
            KeyProtection::MasterKey(master_key) => {
                out.push(PROTECTION_MASTER_KEY);
                let aad = out.clone();
                let nonce = random_array::<WRAP_NONCE_BYTES>();
                let ciphertext = encrypt_store_blob(master_key, &nonce, &plaintext, &aad)?;
                out.extend_from_slice(&nonce);
                out.extend_from_slice(&ciphertext);
            }
        }

        write_atomic_secure(&self.path, &out)
    }
}

fn derive_argon2_key(passphrase: &[u8], salt: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let params = Params::new(19 * 1024, 2, 1, Some(32))
        .map_err(|e| E2eeError::Crypto(format!("argon2 params: {e}")))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase, salt, key.as_mut())
        .map_err(|e| E2eeError::Crypto(format!("argon2 key derivation: {e}")))?;
    Ok(key)
}

fn encrypt_store_blob(
    key: &[u8; 32],
    nonce: &[u8; WRAP_NONCE_BYTES],
    plaintext: &[u8],
    aad: &[u8],
) -> Result<Vec<u8>> {
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| E2eeError::Crypto("invalid store encryption key length".into()))?;
    let nonce_ga = Nonce::from(*nonce);
    cipher
        .encrypt(
            &nonce_ga,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("failed to encrypt key store".into()))
}

fn decrypt_store_blob(
    key: &[u8; 32],
    nonce: &[u8],
    ciphertext: &[u8],
    aad: &[u8],
) -> Result<Zeroizing<Vec<u8>>> {
    let nonce_arr: [u8; WRAP_NONCE_BYTES] = nonce.try_into().map_err(|_| {
        E2eeError::InvalidLength {
            field: "store_nonce",
            expected: WRAP_NONCE_BYTES,
            actual: nonce.len(),
        }
    })?;
    let cipher = Aes256Gcm::new_from_slice(key)
        .map_err(|_| E2eeError::Crypto("invalid store decryption key length".into()))?;
    let nonce_ga = Nonce::from(nonce_arr);
    let pt = cipher
        .decrypt(
            &nonce_ga,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| E2eeError::Storage("wrong passphrase or corrupted key store".into()))?;
    Ok(Zeroizing::new(pt))
}

fn write_atomic_secure(path: &Path, data: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let tmp_suffix = crate::to_hex(&random_array::<8>());
    let tmp_path = path.with_extension(format!("tmp.{tmp_suffix}"));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut file = opts.open(&tmp_path)?;
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))?;
    }

    fs::rename(&tmp_path, path)?;
    Ok(())
}

fn epoch_map_key(channel_id: &str, epoch: u64) -> String {
    format!("{channel_id}:{epoch}")
}

impl KeyStore for FileKeyStore {
    fn load_identity(&self) -> Result<Option<LocalIdentity>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let state = self.read_state_unlocked()?;
        let Some(rec) = state.identity else {
            return Ok(None);
        };
        let sig_der = Zeroizing::new(from_base64(&rec.ik_sig_pkcs8_b64)?);
        let dh_der = Zeroizing::new(from_base64(&rec.ik_dh_pkcs8_b64)?);
        let identity = DeviceIdentity::from_pkcs8_der(&sig_der, &dh_der)?;
        Ok(Some(LocalIdentity {
            user_id: rec.user_id,
            device_id: rec.device_id,
            identity_generation: rec.identity_generation,
            identity,
        }))
    }

    fn save_identity(&self, local: &LocalIdentity) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        let exported = local.identity.to_pkcs8_der()?;
        state.identity = Some(StoredIdentityRecord {
            user_id: local.user_id.clone(),
            device_id: local.device_id.clone(),
            identity_generation: local.identity_generation.clone(),
            ik_sig_pkcs8_b64: to_base64(&exported.ik_sig_pkcs8),
            ik_dh_pkcs8_b64: to_base64(&exported.ik_dh_pkcs8),
        });
        self.write_state_unlocked(&state)
    }

    fn delete_identity(&self) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        state.identity = None;
        self.write_state_unlocked(&state)
    }

    fn save_epoch_key(&self, channel_id: &str, epoch: u64, key: &ConversationKey) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        let map_key = epoch_map_key(channel_id, epoch);
        let next_seq = state
            .epochs
            .get(&map_key)
            .map(|r| r.next_seq)
            .unwrap_or(0);
        state.epochs.insert(
            map_key,
            StoredEpochRecord {
                channel_id: channel_id.to_string(),
                epoch,
                key_b64: to_base64(key.as_bytes()),
                next_seq,
            },
        );
        self.write_state_unlocked(&state)
    }

    fn load_epoch_key(&self, channel_id: &str, epoch: u64) -> Result<Option<ConversationKey>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let state = self.read_state_unlocked()?;
        let Some(rec) = state.epochs.get(&epoch_map_key(channel_id, epoch)) else {
            return Ok(None);
        };
        let raw = Zeroizing::new(from_base64(&rec.key_b64)?);
        Ok(Some(ConversationKey::from_slice(&raw)?))
    }

    fn reserve_seq(&self, channel_id: &str, epoch: u64) -> Result<u64> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        let rec = state
            .epochs
            .get_mut(&epoch_map_key(channel_id, epoch))
            .ok_or_else(|| {
                E2eeError::Storage(format!(
                    "no conversation key stored for channel {channel_id} epoch {epoch}"
                ))
            })?;
        let seq = rec.next_seq;
        rec.next_seq = seq
            .checked_add(1)
            .ok_or_else(|| E2eeError::Storage("sequence counter overflow".into()))?;
        self.write_state_unlocked(&state)?;
        Ok(seq)
    }

    fn known_epochs(&self, channel_id: &str) -> Result<Vec<u64>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let state = self.read_state_unlocked()?;
        let mut epochs: Vec<u64> = state
            .epochs
            .values()
            .filter(|r| r.channel_id == channel_id)
            .map(|r| r.epoch)
            .collect();
        epochs.sort_unstable();
        Ok(epochs)
    }

    fn all_epoch_keys(&self) -> Result<Vec<EpochKeyEntry>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let state = self.read_state_unlocked()?;
        let mut out = Vec::with_capacity(state.epochs.len());
        for rec in state.epochs.values() {
            let raw = Zeroizing::new(from_base64(&rec.key_b64)?);
            out.push(EpochKeyEntry {
                channel_id: rec.channel_id.clone(),
                epoch: rec.epoch,
                key: ConversationKey::from_slice(&raw)?,
            });
        }
        Ok(out)
    }

    fn get_pin(&self, user_id: &str) -> Result<Option<PinnedPeer>> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let state = self.read_state_unlocked()?;
        Ok(state.pins.get(user_id).cloned())
    }

    fn pin_peer(&self, pin: PinnedPeer) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        state.pins.insert(pin.user_id.clone(), pin);
        self.write_state_unlocked(&state)
    }

    fn delete_pin(&self, user_id: &str) -> Result<()> {
        let _guard = self
            .lock
            .lock()
            .map_err(|_| E2eeError::Storage("keystore lock poisoned".into()))?;
        let mut state = self.read_state_unlocked()?;
        state.pins.remove(user_id);
        self.write_state_unlocked(&state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch::generate_conversation_key;

    fn temp_store_path(name: &str) -> PathBuf {
        let suffix = crate::to_hex(&random_array::<8>());
        std::env::temp_dir().join(format!("orangchat-e2ee-test-{name}-{suffix}.oces"))
    }

    #[test]
    fn passphrase_protected_file_store_round_trip_and_perms() {
        let path = temp_store_path("passphrase");
        let store = FileKeyStore::new(
            &path,
            KeyProtection::Passphrase(Zeroizing::new("correct-horse-battery-staple".into())),
        );

        let id = DeviceIdentity::generate().unwrap();
        let expected_fp = id.fingerprint();
        store
            .save_identity(&LocalIdentity {
                user_id: "u1".into(),
                device_id: "d1".into(),
                identity_generation: "gen1".into(),
                identity: id,
            })
            .unwrap();

        let ck = generate_conversation_key();
        store.save_epoch_key("chan-1", 1, &ck).unwrap();
        assert_eq!(store.reserve_seq("chan-1", 1).unwrap(), 0);
        assert_eq!(store.reserve_seq("chan-1", 1).unwrap(), 1);
        store.save_epoch_key("chan-1", 1, &ck).unwrap();
        assert_eq!(store.reserve_seq("chan-1", 1).unwrap(), 2);

        store
            .pin_peer(PinnedPeer {
                user_id: "u2".into(),
                genesis_commitment: "Y29tbWl0".into(),
                verified_at: None,
                head_seq: 0,
                head_hash: "aGFzaA==".into(),
                entry_hashes: vec!["aGFzaA==".into()],
            })
            .unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let reloaded = store.load_identity().unwrap().unwrap();
        assert_eq!(reloaded.identity.fingerprint(), expected_fp);
        assert_eq!(
            store.load_epoch_key("chan-1", 1).unwrap().unwrap().as_bytes(),
            ck.as_bytes()
        );
        assert_eq!(store.get_pin("u2").unwrap().unwrap().head_seq, 0);

        let wrong = FileKeyStore::new(
            &path,
            KeyProtection::Passphrase(Zeroizing::new("wrong-passphrase".into())),
        );
        assert!(wrong.load_identity().is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn secret_provider_master_key_wrapping() {
        let path = temp_store_path("keyring");
        let provider = MemorySecretProvider::new();
        let store = FileKeyStore::with_secret_provider(&path, &provider, "orangchat/e2ee").unwrap();
        let ck = generate_conversation_key();
        store.save_epoch_key("dm-1", 3, &ck).unwrap();

        let store2 =
            FileKeyStore::with_secret_provider(&path, &provider, "orangchat/e2ee").unwrap();
        assert_eq!(
            store2
                .load_epoch_key("dm-1", 3)
                .unwrap()
                .unwrap()
                .as_bytes(),
            ck.as_bytes()
        );
        assert_eq!(store2.known_epochs("dm-1").unwrap(), vec![3]);

        let _ = fs::remove_file(&path);
    }
}