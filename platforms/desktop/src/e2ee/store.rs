use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use directories::BaseDirs;
use orangchat_e2ee::storage::LocalIdentity;
use orangchat_e2ee::{from_base64, random_array, to_base64, to_hex, ConversationKey, DeviceIdentity, PinnedPeer,};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredDesktopIdentity {
    pub user_id: String,
    pub device_id: String,
    pub identity_generation: String,
    pub ik_sig_pkcs8_b64: String,
    pub ik_dh_pkcs8_b64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredDesktopEpoch {
    pub channel_id: String,
    pub epoch: u64,
    pub key_b64: String,
    pub next_seq: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedDeviceKey {
    pub user_id: String,
    pub ik_sig_pub: String,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoreData {
    #[serde(default)]
    pub identity: Option<StoredDesktopIdentity>,
    #[serde(default)]
    pub epochs: BTreeMap<String, StoredDesktopEpoch>,
    #[serde(default)]
    pub pins: BTreeMap<String, PinnedPeer>,
    #[serde(default)]
    pub device_keys: BTreeMap<String, CachedDeviceKey>,
}

impl StoreData {
    pub fn load_identity(&self) -> Result<Option<LocalIdentity>, String> {
        let Some(rec) = &self.identity else {
            return Ok(None);
        };
        let sig_der = from_base64(&rec.ik_sig_pkcs8_b64).map_err(|e| e.to_string())?;
        let dh_der = from_base64(&rec.ik_dh_pkcs8_b64).map_err(|e| e.to_string())?;
        let identity = DeviceIdentity::from_pkcs8_der(&sig_der, &dh_der).map_err(|e| e.to_string())?;
        Ok(Some(LocalIdentity {
            user_id: rec.user_id.clone(),
            device_id: rec.device_id.clone(),
            identity_generation: rec.identity_generation.clone(),
            identity,
        }))
    }

    pub fn set_identity(&mut self, local: &LocalIdentity) -> Result<(), String> {
        let exported = local.identity.to_pkcs8_der().map_err(|e| e.to_string())?;
        self.identity = Some(StoredDesktopIdentity {
            user_id: local.user_id.clone(),
            device_id: local.device_id.clone(),
            identity_generation: local.identity_generation.clone(),
            ik_sig_pkcs8_b64: to_base64(&exported.ik_sig_pkcs8),
            ik_dh_pkcs8_b64: to_base64(&exported.ik_dh_pkcs8),
        });
        Ok(())
    }

    pub fn clear_identity(&mut self) {
        self.identity = None;
    }

    pub fn save_epoch_key(&mut self, channel_id: &str, epoch: u64, key: &ConversationKey) {
        let map_key = epoch_map_key(channel_id, epoch);
        let next_seq = self.epochs.get(&map_key).map(|e| e.next_seq).unwrap_or(0);
        self.epochs.insert(
            map_key,
            StoredDesktopEpoch {
                channel_id: channel_id.to_string(),
                epoch,
                key_b64: to_base64(key.as_bytes()),
                next_seq,
            },
        );
    }

    pub fn load_epoch_key(
        &self,
        channel_id: &str,
        epoch: u64,
    ) -> Result<Option<ConversationKey>, String> {
        let Some(rec) = self.epochs.get(&epoch_map_key(channel_id, epoch)) else {
            return Ok(None);
        };
        let raw = from_base64(&rec.key_b64).map_err(|e| e.to_string())?;
        ConversationKey::from_slice(&raw)
            .map(Some)
            .map_err(|e| e.to_string())
    }

    pub fn reserve_seq(&mut self, channel_id: &str, epoch: u64) -> Result<u64, String> {
        let rec = self
            .epochs
            .get_mut(&epoch_map_key(channel_id, epoch))
            .ok_or_else(|| format!("missing epoch key for {channel_id}:{epoch}"))?;
        let seq = rec.next_seq;
        rec.next_seq = seq
            .checked_add(1)
            .ok_or_else(|| "sequence counter overflow".to_string())?;
        Ok(seq)
    }

    pub fn all_epoch_keys(&self) -> Result<Vec<(String, u64, ConversationKey)>, String> {
        let mut out = Vec::with_capacity(self.epochs.len());
        for rec in self.epochs.values() {
            let raw = from_base64(&rec.key_b64).map_err(|e| e.to_string())?;
            let ck = ConversationKey::from_slice(&raw).map_err(|e| e.to_string())?;
            out.push((rec.channel_id.clone(), rec.epoch, ck));
        }
        Ok(out)
    }

    pub fn get_pin(&self, user_id: &str) -> Option<&PinnedPeer> {
        self.pins.get(user_id)
    }

    pub fn set_pin(&mut self, pin: PinnedPeer) {
        self.pins.insert(pin.user_id.clone(), pin);
    }

    pub fn delete_pin(&mut self, user_id: &str) {
        self.pins.remove(user_id);
    }

    pub fn all_verified_pins(&self) -> Vec<PinnedPeer> {
        self.pins
            .values()
            .filter(|p| p.verified_at.is_some())
            .cloned()
            .collect()
    }

    pub fn remember_device_key(&mut self, device_id: &str, user_id: &str, ik_sig_pub: &str) {
        self.device_keys.insert(
            device_id.to_string(),
            CachedDeviceKey {
                user_id: user_id.to_string(),
                ik_sig_pub: ik_sig_pub.to_string(),
            },
        );
    }

    pub fn device_key(&self, device_id: &str) -> Option<&CachedDeviceKey> {
        self.device_keys.get(device_id)
    }
}

#[derive(Debug, Clone)]
pub struct DesktopKeyStore {
    path: PathBuf,
}

impl DesktopKeyStore {
    pub fn for_user(user_id: &str) -> Self {
        let safe_id: String = user_id
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let base = BaseDirs::new()
            .map(|d| d.data_local_dir().join("orangchat"))
            .unwrap_or_else(|| PathBuf::from(".orangchat"));
        Self {
            path: base.join(format!("e2ee_{safe_id}.json")),
        }
    }

    #[allow(dead_code)]
    pub fn at_path(path: PathBuf) -> Self {
        Self { path }
    }

    #[allow(dead_code)]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<StoreData, String> {
        if !self.path.exists() {
            return Ok(StoreData::default());
        }
        let raw = fs::read(&self.path).map_err(|e| format!("read keystore: {e}"))?;
        serde_json::from_slice(&raw).map_err(|e| format!("parse keystore: {e}"))
    }

    pub fn save(&self, data: &StoreData) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| format!("create keystore dir: {e}"))?;
            }
        }
        let json = serde_json::to_vec_pretty(data).map_err(|e| format!("serialize keystore: {e}"))?;
        let suffix = to_hex(&random_array::<8>());
        let tmp_path = self.path.with_extension(format!("json.tmp.{suffix}"));
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut file = opts
            .open(&tmp_path)
            .map_err(|e| format!("open temp keystore: {e}"))?;
        file.write_all(&json)
            .map_err(|e| format!("write temp keystore: {e}"))?;
        file.sync_all()
            .map_err(|e| format!("sync temp keystore: {e}"))?;
        drop(file);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("chmod keystore: {e}"))?;
        }
        fs::rename(&tmp_path, &self.path).map_err(|e| format!("commit keystore: {e}"))?;
        Ok(())
    }
}

fn epoch_map_key(channel_id: &str, epoch: u64) -> String {
    format!("{channel_id}:{epoch}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use orangchat_e2ee::generate_conversation_key;

    fn temp_path(tag: &str) -> PathBuf {
        let suffix = to_hex(&random_array::<8>());
        std::env::temp_dir().join(format!("orangchat-desktop-e2ee-{tag}-{suffix}.json"))
    }

    #[test]
    fn keystore_save_load_round_trip_and_unix_perms() {
        let path = temp_path("roundtrip");
        let store = DesktopKeyStore::at_path(path.clone());
        assert!(store.load().unwrap().identity.is_none());

        let id = DeviceIdentity::generate().unwrap();
        let fp = id.fingerprint();
        let ck = generate_conversation_key();

        let mut data = StoreData::default();
        data.set_identity(&LocalIdentity {
            user_id: "user-42".into(),
            device_id: "dev-1".into(),
            identity_generation: "gen-abc".into(),
            identity: id,
        })
        .unwrap();
        data.save_epoch_key("chan-1", 1, &ck);
        assert_eq!(data.reserve_seq("chan-1", 1).unwrap(), 0);
        assert_eq!(data.reserve_seq("chan-1", 1).unwrap(), 1);
        data.set_pin(PinnedPeer {
            user_id: "user-99".into(),
            genesis_commitment: "Y29tbWl0".into(),
            verified_at: None,
            head_seq: 2,
            head_hash: "aGFzaA==".into(),
            entry_hashes: vec!["aDA=".into(), "aDE=".into(), "aGFzaA==".into()],
        });
        data.remember_device_key("dev-99", "user-99", "spki-b64");
        store.save(&data).unwrap();

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let mut reloaded = store.load().unwrap();
        let local = reloaded.load_identity().unwrap().unwrap();
        assert_eq!(local.user_id, "user-42");
        assert_eq!(local.device_id, "dev-1");
        assert_eq!(local.identity_generation, "gen-abc");
        assert_eq!(local.identity.fingerprint(), fp);

        let loaded_ck = reloaded.load_epoch_key("chan-1", 1).unwrap().unwrap();
        assert_eq!(loaded_ck.as_bytes(), ck.as_bytes());
        assert_eq!(reloaded.reserve_seq("chan-1", 1).unwrap(), 2);
        assert_eq!(reloaded.get_pin("user-99").unwrap().head_seq, 2);
        assert_eq!(reloaded.device_key("dev-99").unwrap().ik_sig_pub, "spki-b64");

        let _ = fs::remove_file(&path);
    }
}