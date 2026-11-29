pub mod protocol;
pub mod store;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Mutex as StdMutex;
use std::time::{Duration, Instant};
use orangchat_e2ee::identity::{decode_device_transfer_invite_qr, decode_device_transfer_qr, encode_device_transfer_invite_qr, encode_device_transfer_qr, generate_identity_generation, genesis_statement_bytes, pair_sas, safety_number, transfer_bundle_key, DeviceTransferInviteQr, DeviceTransferQr, SignedLogEntry,};
use orangchat_e2ee::log::{check_against_pin, log_entry_hash, log_signature_bytes};
use orangchat_e2ee::message::decode_envelope;
use orangchat_e2ee::storage::LocalIdentity;
use orangchat_e2ee::{from_base64, generate_conversation_key, generate_epoch_id, random_array, to_base64, unwrap_conversation_key, wrap_conversation_key, ConversationKey, DeviceIdentity, GossipedHead, PinnedPeer, WrappedKey, EPOCH_MAX_MESSAGES, PAIR_SECRET_BYTES,};
use tokio::sync::Mutex as AsyncMutex;
use crate::api::client::ApiClient;
use crate::api::types::{E2eeAddDeviceBody, E2eeChannelState, E2eeDevice, E2eeEnrollGenesisBody, E2eeEnvelopeInput, E2eeMintEpochBody, E2eeRevokeDeviceBody, E2eeTransferGrantBody, Message, QrE2eeTransfer,};
pub use protocol::{DecryptedMessage, SealedEnvelope};
use protocol::{ default_device_name, entry_hashes_of, generate_ephemeral_ecdh, log_entry_input, open_incoming_ciphertext, open_transfer_json, seal_outgoing_message, seal_transfer_json, verify_device_list, TransferBundle, TransferBundleKey, TransferHello,};
use store::{DesktopKeyStore, StoreData};
const DEVICE_CACHE_TTL: Duration = Duration::from_secs(15);
const CHANNEL_STATE_TTL: Duration = Duration::from_secs(5);
const EPOCH_MAX_AGE_SECS: i64 = 30 * 24 * 60 * 60;
const RELAY_POLL_ATTEMPTS: usize = 45;
const RELAY_POLL_INTERVAL: Duration = Duration::from_secs(2);

#[allow(dead_code)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum E2eeStatus {
    Uninitialized,
    Ready {
        device_id: String,
        device_count: usize,
    },
    NeedsDeviceLink {
        existing_devices: Vec<E2eeDevice>,
    },
    Error(String),
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct PendingApproverTransfer {
    pub transfer_id: String,
    pub pair_secret: Vec<u8>,
    pub qr: String,
}

#[allow(dead_code)]
pub struct EnrolmentSession {
    pub transfer_id: String,
    pub pair_secret: Vec<u8>,
    pub qr: String,
    pub identity: DeviceIdentity,
}

#[allow(dead_code)]
pub struct EnrolmentAdoption {
    pub transfer_id: String,
    pub pair_secret: Vec<u8>,
    pub shared_secret: [u8; 32],
    pub sas: String,
    pub identity: DeviceIdentity,
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub struct ApproverHandshake {
    pub transfer_id: String,
    pub pair_secret: Vec<u8>,
    pub ik_sig_pub: Vec<u8>,
    pub ik_dh_pub: Vec<u8>,
    pub hello: TransferHello,
    pub shared_secret: [u8; 32],
    pub sas: String,
}

#[allow(dead_code)]
pub struct PendingQrE2eeSession {
    pub identity: DeviceIdentity,
    pub pair_secret: Vec<u8>,
    pub device_name: String,
    pub platform: String,
}

#[allow(dead_code)]
impl PendingQrE2eeSession {
    pub fn generate() -> Result<Self, String> {
        let identity = DeviceIdentity::generate().map_err(|e| e.to_string())?;
        let pair_secret = random_array::<PAIR_SECRET_BYTES>().to_vec();
        Ok(Self {
            identity,
            pair_secret,
            device_name: default_device_name(),
            platform: "desktop".to_string(),
        })
    }

    pub fn ik_sig_pub_b64(&self) -> String {
        self.identity.ik_sig_pub_b64()
    }

    pub fn ik_dh_pub_b64(&self) -> String {
        self.identity.ik_dh_pub_b64()
    }

    pub fn pair_secret_b64url(&self) -> String {
        to_base64(&self.pair_secret)
            .replace('+', "-")
            .replace('/', "_")
            .trim_end_matches('=')
            .to_string()
    }

    pub fn qr_login_uri(&self, token: &str) -> String {
        let encoded: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
        format!(
            "orangchat://login?token={encoded}&p={}",
            self.pair_secret_b64url()
        )
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum CodeLinkOutcome {
    Linked(E2eeStatus),
    ApproverReady(ApproverHandshake),
}

struct CachedDevices {
    devices: Vec<E2eeDevice>,
    expires_at: Instant,
}

struct ManagerState {
    data: StoreData,
    status: E2eeStatus,
    plaintext_cache: HashMap<String, DecryptedMessage>,
    peer_cache: HashMap<String, CachedDevices>,
    self_devices_cache: Option<CachedDevices>,
    channel_state_cache: HashMap<String, (Instant, E2eeChannelState)>,
    active_transfer_sas: Option<String>,
    pending_approver: Option<PendingApproverTransfer>,
}

pub struct E2eeManager {
    user_id: String,
    store: DesktopKeyStore,
    state: StdMutex<ManagerState>,
    op_lock: AsyncMutex<()>,
}

#[allow(dead_code)]
impl E2eeManager {
    pub fn new(user_id: String) -> Self {
        let store = DesktopKeyStore::for_user(&user_id);
        Self::from_store(user_id, store)
    }

    pub fn with_store_path(user_id: String, path: PathBuf) -> Self {
        Self::from_store(user_id, DesktopKeyStore::at_path(path))
    }

    fn from_store(user_id: String, store: DesktopKeyStore) -> Self {
        let data = store.load().unwrap_or_default();
        Self {
            user_id,
            store,
            state: StdMutex::new(ManagerState {
                data,
                status: E2eeStatus::Uninitialized,
                plaintext_cache: HashMap::new(),
                peer_cache: HashMap::new(),
                self_devices_cache: None,
                channel_state_cache: HashMap::new(),
                active_transfer_sas: None,
                pending_approver: None,
            }),
            op_lock: AsyncMutex::new(()),
        }
    }

    pub fn user_id(&self) -> &str {
        &self.user_id
    }

    pub fn status(&self) -> E2eeStatus {
        self.state.lock().unwrap().status.clone()
    }

    pub fn device_id(&self) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .data
            .identity
            .as_ref()
            .filter(|id| id.user_id == self.user_id)
            .map(|id| id.device_id.clone())
    }

    pub fn active_transfer_sas(&self) -> Option<String> {
        self.state.lock().unwrap().active_transfer_sas.clone()
    }

    pub fn cached_plaintext(&self, message_id: &str) -> Option<String> {
        self.state
            .lock()
            .unwrap()
            .plaintext_cache
            .get(message_id)
            .map(|m| m.text.clone())
    }

    pub fn cached_decrypted(&self, message_id: &str) -> Option<DecryptedMessage> {
        self.state
            .lock()
            .unwrap()
            .plaintext_cache
            .get(message_id)
            .cloned()
    }

    pub fn invalidate_caches(&self) {
        let mut st = self.state.lock().unwrap();
        st.peer_cache.clear();
        st.self_devices_cache = None;
        st.channel_state_cache.clear();
    }

    fn set_status(&self, status: E2eeStatus) -> E2eeStatus {
        self.state.lock().unwrap().status = status.clone();
        status
    }

    fn load_local_identity(&self) -> Result<Option<LocalIdentity>, String> {
        let st = self.state.lock().unwrap();
        let Some(local) = st.data.load_identity()? else {
            return Ok(None);
        };
        if local.user_id != self.user_id {
            return Ok(None);
        }
        Ok(Some(local))
    }

    fn require_identity(&self) -> Result<LocalIdentity, String> {
        self.load_local_identity()?
            .ok_or_else(|| "This device has no encryption identity yet.".to_string())
    }

    fn save_store_data(&self, mutate: impl FnOnce(&mut StoreData) -> Result<(), String>) -> Result<(), String> {
        let mut st = self.state.lock().unwrap();
        mutate(&mut st.data)?;
        self.store.save(&st.data)
    }

    pub async fn bootstrap(&self, api: &ApiClient) -> E2eeStatus {
        let _guard = self.op_lock.lock().await;
        match self.bootstrap_inner(api).await {
            Ok(status) => self.set_status(status),
            Err(err) => self.set_status(E2eeStatus::Error(err)),
        }
    }

    async fn bootstrap_inner(&self, api: &ApiClient) -> Result<E2eeStatus, String> {
        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("fetch devices: {e}"))?;
        let active: Vec<E2eeDevice> = list
            .devices
            .iter()
            .filter(|d| d.revoked_at.is_none())
            .cloned()
            .collect();

        if let Some(local) = self.load_local_identity()? {
            if !list.log.is_empty() {
                if let Ok(verified) = verify_device_list(&list) {
                    if verified.authorized_device_ids.contains(&local.device_id) {
                        self.record_verified_list(&self.user_id, &list, &verified, false)?;
                        let _ = api.e2ee_mark_seen(&local.device_id).await;
                        return Ok(E2eeStatus::Ready {
                            device_id: local.device_id,
                            device_count: verified.authorized_device_ids.len(),
                        });
                    }
                }
            }
            let _ = self.save_store_data(|d| {
                d.clear_identity();
                d.delete_pin(&self.user_id);
                Ok(())
            });
        }

        if active.is_empty() {
            let identity = DeviceIdentity::generate().map_err(|e| e.to_string())?;
            let identity_generation = generate_identity_generation();
            let bundle_sig = identity.sign_bundle(&self.user_id);
            let signed_log = match &list.head {
                None => identity.sign_genesis(&self.user_id, &identity_generation),
                Some(head) => {
                    let prev = from_base64(&head.entry_hash).map_err(|e| e.to_string())?;
                    let prev_arr: [u8; 32] = prev
                        .try_into()
                        .map_err(|_| "invalid log head hash".to_string())?;
                    let payload = genesis_statement_bytes(
                        identity.bundle(&self.user_id),
                        &identity_generation,
                    );
                    let entry_hash = log_entry_hash(Some(&prev_arr), &payload);
                    let signature = identity.sign(&log_signature_bytes(&entry_hash));
                    SignedLogEntry {
                        payload,
                        prev_hash: Some(prev_arr),
                        entry_hash,
                        signature,
                    }
                }
            };
            let device = api
                .e2ee_enroll_genesis(&E2eeEnrollGenesisBody {
                    name: default_device_name(),
                    platform: "desktop".to_string(),
                    ik_sig_pub: identity.ik_sig_pub_b64(),
                    ik_dh_pub: identity.ik_dh_pub_b64(),
                    bundle_sig: to_base64(&bundle_sig),
                    identity_generation: identity_generation.clone(),
                    log: log_entry_input(&signed_log),
                })
                .await
                .map_err(|e| format!("enroll genesis device: {e}"))?;

            let local = LocalIdentity {
                user_id: self.user_id.clone(),
                device_id: device.id.clone(),
                identity_generation,
                identity,
            };
            self.save_store_data(|d| {
                d.set_identity(&local)?;
                d.delete_pin(&self.user_id);
                Ok(())
            })?;

            if let Ok(refreshed) = api.e2ee_my_devices(None).await {
                if let Ok(verified) = verify_device_list(&refreshed) {
                    let _ = self.record_verified_list(&self.user_id, &refreshed, &verified, false);
                }
            }
            let _ = api.e2ee_mark_seen(&device.id).await;
            self.invalidate_caches();
            return Ok(E2eeStatus::Ready {
                device_id: device.id,
                device_count: 1,
            });
        }

        Ok(E2eeStatus::NeedsDeviceLink {
            existing_devices: active,
        })
    }

    pub async fn link_with_transfer_code(
        &self,
        api: &ApiClient,
        code_or_qr: &str,
        device_name: &str,
    ) -> Result<E2eeStatus, String> {
        let _guard = self.op_lock.lock().await;
        let invite = decode_device_transfer_invite_qr(code_or_qr).map_err(|e| e.to_string())?;
        if invite.pair_secret.len() != PAIR_SECRET_BYTES {
            return Err("Transfer invitation is malformed.".into());
        }

        let new_identity = DeviceIdentity::generate().map_err(|e| e.to_string())?;
        let bundle_sig = new_identity.sign_bundle(&self.user_id);
        let name = if device_name.trim().is_empty() {
            default_device_name()
        } else {
            device_name.trim().chars().take(64).collect()
        };
        let hello = TransferHello {
            name,
            platform: "desktop".to_string(),
            bundle_sig: to_base64(&bundle_sig),
            ik_sig_pub: Some(new_identity.ik_sig_pub_b64()),
            ik_dh_pub: Some(new_identity.ik_dh_pub_b64()),
        };
        let hello_bytes = serde_json::to_vec(&hello).map_err(|e| e.to_string())?;
        api.e2ee_store_transfer_blob(&invite.transfer_id, "hello", &to_base64(&hello_bytes))
            .await
            .map_err(|e| format!("send transfer hello: {e}"))?;

        let ephemeral_pub = self
            .poll_transfer_blob(api, &invite.transfer_id, "handshake", RELAY_POLL_ATTEMPTS)
            .await?;
        let shared = new_identity
            .diffie_hellman(&ephemeral_pub)
            .map_err(|e| e.to_string())?;
        let sas = pair_sas(shared.as_ref(), &invite.pair_secret);
        self.state.lock().unwrap().active_transfer_sas = Some(sas);

        let sealed_bundle = self
            .poll_transfer_blob(api, &invite.transfer_id, "bundle", RELAY_POLL_ATTEMPTS)
            .await;
        let sealed_bundle = match sealed_bundle {
            Ok(b) => b,
            Err(e) => {
                self.state.lock().unwrap().active_transfer_sas = None;
                return Err(e);
            }
        };
        let bundle_key = transfer_bundle_key(shared.as_ref(), &invite.pair_secret);
        let bundle: TransferBundle = open_transfer_json(&bundle_key, &sealed_bundle)?;

        let own_sig_b64 = new_identity.ik_sig_pub_b64();
        let mut enrolled_device_id: Option<String> = None;
        for _ in 0..30 {
            if let Ok(list) = api.e2ee_my_devices(None).await {
                if let Some(dev) = list
                    .devices
                    .iter()
                    .find(|d| d.ik_sig_pub == own_sig_b64 && d.revoked_at.is_none())
                {
                    enrolled_device_id = Some(dev.id.clone());
                    break;
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        self.state.lock().unwrap().active_transfer_sas = None;
        let device_id = enrolled_device_id
            .ok_or_else(|| "Approving device did not finish adding this device.".to_string())?;

        let local = LocalIdentity {
            user_id: self.user_id.clone(),
            device_id: device_id.clone(),
            identity_generation: String::new(),
            identity: new_identity,
        };
        self.save_store_data(|data| {
            import_transfer_bundle(data, &self.user_id, &bundle);
            data.set_identity(&local)?;
            data.delete_pin(&self.user_id);
            Ok(())
        })?;

        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("verify linked device: {e}"))?;
        let verified = verify_device_list(&list)?;
        self.record_verified_list(&self.user_id, &list, &verified, false)?;
        let _ = api.e2ee_mark_seen(&device_id).await;
        self.invalidate_caches();

        let status = E2eeStatus::Ready {
            device_id,
            device_count: verified.authorized_device_ids.len(),
        };
        Ok(self.set_status(status))
    }

    pub async fn begin_enrolment(
        &self,
        api: &ApiClient,
        device_name: &str,
    ) -> Result<EnrolmentSession, String> {
        let new_identity = DeviceIdentity::generate().map_err(|e| e.to_string())?;
        let bundle_sig = new_identity.sign_bundle(&self.user_id);
        let started = api
            .e2ee_create_transfer()
            .await
            .map_err(|e| format!("create transfer: {e}"))?;
        let pair_secret = random_array::<PAIR_SECRET_BYTES>().to_vec();
        let name = if device_name.trim().is_empty() {
            default_device_name()
        } else {
            device_name.trim().chars().take(64).collect()
        };
        let hello = TransferHello {
            name,
            platform: "desktop".to_string(),
            bundle_sig: to_base64(&bundle_sig),
            ik_sig_pub: Some(new_identity.ik_sig_pub_b64()),
            ik_dh_pub: Some(new_identity.ik_dh_pub_b64()),
        };
        let hello_bytes = serde_json::to_vec(&hello).map_err(|e| e.to_string())?;
        api.e2ee_store_transfer_blob(&started.transfer_id, "hello", &to_base64(&hello_bytes))
            .await
            .map_err(|e| format!("send transfer hello: {e}"))?;
        let qr = encode_device_transfer_qr(&DeviceTransferQr {
            transfer_id: started.transfer_id.clone(),
            ik_sig_pub: new_identity.ik_sig_pub_spki().to_vec(),
            ik_dh_pub: new_identity.ik_dh_pub_spki().to_vec(),
            pair_secret: pair_secret.clone(),
        });
        Ok(EnrolmentSession {
            transfer_id: started.transfer_id,
            pair_secret,
            qr,
            identity: new_identity,
        })
    }

    pub async fn await_enrolment_handshake(
        &self,
        api: &ApiClient,
        session: EnrolmentSession,
    ) -> Result<EnrolmentAdoption, String> {
        let ephemeral_pub = self
            .poll_transfer_blob(api, &session.transfer_id, "handshake", RELAY_POLL_ATTEMPTS)
            .await?;
        let shared = session
            .identity
            .diffie_hellman(&ephemeral_pub)
            .map_err(|e| e.to_string())?;
        let sas = pair_sas(shared.as_ref(), &session.pair_secret);
        let mut shared_arr = [0u8; 32];
        if shared.as_ref().len() != 32 {
            return Err("invalid shared secret length".into());
        }
        shared_arr.copy_from_slice(shared.as_ref());
        Ok(EnrolmentAdoption {
            transfer_id: session.transfer_id.clone(),
            pair_secret: session.pair_secret.clone(),
            shared_secret: shared_arr,
            sas,
            identity: session.identity,
        })
    }

    pub async fn finish_enrolment(
        &self,
        api: &ApiClient,
        adoption: EnrolmentAdoption,
    ) -> Result<E2eeStatus, String> {
        let _guard = self.op_lock.lock().await;
        let sealed_bundle = self
            .poll_transfer_blob(api, &adoption.transfer_id, "bundle", RELAY_POLL_ATTEMPTS)
            .await?;
        let bundle_key = transfer_bundle_key(&adoption.shared_secret, &adoption.pair_secret);
        let bundle: TransferBundle = open_transfer_json(&bundle_key, &sealed_bundle)?;

        let own_sig_b64 = adoption.identity.ik_sig_pub_b64();
        let mut enrolled_device_id: Option<String> = None;
        for _ in 0..30 {
            if let Ok(list) = api.e2ee_my_devices(None).await {
                if let Some(dev) = list
                    .devices
                    .iter()
                    .find(|d| d.ik_sig_pub == own_sig_b64 && d.revoked_at.is_none())
                {
                    enrolled_device_id = Some(dev.id.clone());
                    break;
                }
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
        let device_id = enrolled_device_id
            .ok_or_else(|| "The other device did not finish adding this one. Start again.".to_string())?;

        let local = LocalIdentity {
            user_id: self.user_id.clone(),
            device_id: device_id.clone(),
            identity_generation: String::new(),
            identity: adoption.identity,
        };
        self.save_store_data(|data| {
            import_transfer_bundle(data, &self.user_id, &bundle);
            data.set_identity(&local)?;
            data.delete_pin(&self.user_id);
            Ok(())
        })?;

        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("verify linked device: {e}"))?;
        let verified = verify_device_list(&list)?;
        self.record_verified_list(&self.user_id, &list, &verified, false)?;
        let _ = api.e2ee_mark_seen(&device_id).await;
        self.invalidate_caches();

        let status = E2eeStatus::Ready {
            device_id,
            device_count: verified.authorized_device_ids.len(),
        };
        Ok(self.set_status(status))
    }

    pub async fn start_device_transfer_as_approver(
        &self,
        api: &ApiClient,
    ) -> Result<String, String> {
        let _ = self.require_identity()?;
        let started = api
            .e2ee_create_transfer()
            .await
            .map_err(|e| format!("create transfer: {e}"))?;
        let pair_secret = random_array::<PAIR_SECRET_BYTES>().to_vec();
        let qr = encode_device_transfer_invite_qr(&DeviceTransferInviteQr {
            transfer_id: started.transfer_id.clone(),
            pair_secret: pair_secret.clone(),
        });
        self.state.lock().unwrap().pending_approver = Some(PendingApproverTransfer {
            transfer_id: started.transfer_id,
            pair_secret,
            qr: qr.clone(),
        });
        Ok(qr)
    }

    pub async fn await_approver_handshake(
        &self,
        api: &ApiClient,
    ) -> Result<ApproverHandshake, String> {
        let _ = self.require_identity()?;
        let pending = self
            .state
            .lock()
            .unwrap()
            .pending_approver
            .clone()
            .ok_or_else(|| "No pending device transfer invitation.".to_string())?;
        let hello_bytes = self
            .poll_transfer_blob(api, &pending.transfer_id, "hello", RELAY_POLL_ATTEMPTS)
            .await?;
        let hello: TransferHello =
            serde_json::from_slice(&hello_bytes).map_err(|e| format!("parse hello: {e}"))?;
        let ik_sig_b64 = hello
            .ik_sig_pub
            .as_deref()
            .ok_or_else(|| "New device did not include signing key.".to_string())?;
        let ik_dh_b64 = hello
            .ik_dh_pub
            .as_deref()
            .ok_or_else(|| "New device did not include agreement key.".to_string())?;
        let ik_sig_pub = from_base64(ik_sig_b64).map_err(|e| e.to_string())?;
        let ik_dh_pub = from_base64(ik_dh_b64).map_err(|e| e.to_string())?;
        let (ephemeral_pub, shared) = generate_ephemeral_ecdh(&ik_dh_pub)?;
        api.e2ee_store_transfer_blob(
            &pending.transfer_id,
            "handshake",
            &to_base64(&ephemeral_pub),
        )
        .await
        .map_err(|e| format!("send handshake: {e}"))?;
        let sas = pair_sas(shared.as_ref(), &pending.pair_secret);
        self.state.lock().unwrap().active_transfer_sas = Some(sas.clone());
        Ok(ApproverHandshake {
            transfer_id: pending.transfer_id,
            pair_secret: pending.pair_secret,
            ik_sig_pub,
            ik_dh_pub,
            hello,
            shared_secret: *shared,
            sas,
        })
    }

    pub async fn finish_approver_transfer(
        &self,
        api: &ApiClient,
        handshake: &ApproverHandshake,
        security_code: &str,
        login_token: Option<&str>,
    ) -> Result<E2eeDevice, String> {
        let local = self.require_identity()?;
        let grant_res = api
            .e2ee_transfer_grant(&E2eeTransferGrantBody {
                transfer_id: handshake.transfer_id.clone(),
                ik_sig_pub: to_base64(&handshake.ik_sig_pub),
                ik_dh_pub: to_base64(&handshake.ik_dh_pub),
                code: Some(security_code.trim().to_string()),
                login_token: login_token.map(ToString::to_string),
            })
            .await
            .map_err(|e| format!("transfer grant: {e}"))?;

        let (keys, pins) = {
            let st = self.state.lock().unwrap();
            (st.data.all_epoch_keys()?, st.data.all_verified_pins())
        };
        let bundle = TransferBundle {
            keys: keys
                .into_iter()
                .map(|(channel_id, epoch, ck)| TransferBundleKey {
                    channel_id,
                    epoch,
                    key: to_base64(ck.as_bytes()),
                })
                .collect(),
            pins,
        };
        let bundle_key = transfer_bundle_key(&handshake.shared_secret, &handshake.pair_secret);
        let sealed = seal_transfer_json(&bundle_key, &bundle)?;
        api.e2ee_store_transfer_blob(&handshake.transfer_id, "bundle", &to_base64(&sealed))
            .await
            .map_err(|e| format!("send bundle: {e}"))?;

        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("fetch devices: {e}"))?;
        let _ = verify_device_list(&list)?;
        let prev_hash_b64 = list
            .head
            .as_ref()
            .ok_or_else(|| "Account log has no head.".to_string())?
            .entry_hash
            .as_str();
        let prev_hash: [u8; 32] = from_base64(prev_hash_b64)
            .map_err(|e| e.to_string())?
            .try_into()
            .map_err(|_| "invalid head hash".to_string())?;
        let (auth_sig, add_entry) = local.identity.sign_add_device(
            &self.user_id,
            &handshake.ik_sig_pub,
            &handshake.ik_dh_pub,
            &handshake.transfer_id,
            prev_hash,
        );
        let platform = match handshake.hello.platform.as_str() {
            "android" | "desktop" | "web" => handshake.hello.platform.clone(),
            _ => "web".to_string(),
        };
        let added = api
            .e2ee_add_device(&E2eeAddDeviceBody {
                name: if handshake.hello.name.trim().is_empty() {
                    "New device".to_string()
                } else {
                    handshake.hello.name.clone()
                },
                platform,
                ik_sig_pub: to_base64(&handshake.ik_sig_pub),
                ik_dh_pub: to_base64(&handshake.ik_dh_pub),
                bundle_sig: handshake.hello.bundle_sig.clone(),
                transfer_id: handshake.transfer_id.clone(),
                grant: grant_res.grant,
                authorized_by: local.device_id,
                authorization_sig: to_base64(&auth_sig),
                log: log_entry_input(&add_entry),
            })
            .await
            .map_err(|e| format!("authorize device: {e}"))?;

        {
            let mut st = self.state.lock().unwrap();
            st.active_transfer_sas = None;
            st.pending_approver = None;
        }
        self.invalidate_caches();
        Ok(added)
    }

    pub async fn request_transfer_email_code(&self, api: &ApiClient) -> Result<String, String> {
        let resp = api
            .e2ee_request_transfer_email_code()
            .await
            .map_err(|e| format!("request transfer email code: {e}"))?;
        Ok(resp.login_token)
    }

    pub async fn finish_approver_transfer_with_email(
        &self,
        api: &ApiClient,
        handshake: &ApproverHandshake,
        email_code: &str,
        login_token: &str,
    ) -> Result<E2eeDevice, String> {
        self.finish_approver_transfer(api, handshake, email_code, Some(login_token))
            .await
    }

    pub async fn approve_from_enrolment_qr(
        &self,
        api: &ApiClient,
        raw: &str,
    ) -> Result<ApproverHandshake, String> {
        let _ = self.require_identity()?;
        let normalized = normalize_transfer_code_uri(raw, false);
        let decoded = decode_device_transfer_qr(&normalized).map_err(|e| e.to_string())?;
        if decoded.pair_secret.len() != PAIR_SECRET_BYTES {
            return Err("Transfer code is malformed.".into());
        }
        let hello_bytes = self
            .poll_transfer_blob(api, &decoded.transfer_id, "hello", 5)
            .await?;
        let hello: TransferHello =
            serde_json::from_slice(&hello_bytes).map_err(|e| format!("parse hello: {e}"))?;
        let (ephemeral_pub, shared) = generate_ephemeral_ecdh(&decoded.ik_dh_pub)?;
        api.e2ee_store_transfer_blob(
            &decoded.transfer_id,
            "handshake",
            &to_base64(&ephemeral_pub),
        )
        .await
        .map_err(|e| format!("send handshake: {e}"))?;
        let sas = pair_sas(shared.as_ref(), &decoded.pair_secret);
        self.state.lock().unwrap().active_transfer_sas = Some(sas.clone());
        Ok(ApproverHandshake {
            transfer_id: decoded.transfer_id,
            pair_secret: decoded.pair_secret,
            ik_sig_pub: decoded.ik_sig_pub,
            ik_dh_pub: decoded.ik_dh_pub,
            hello,
            shared_secret: *shared,
            sas,
        })
    }

    pub async fn parse_and_link_code(
        &self,
        api: &ApiClient,
        raw: &str,
        device_name: &str,
    ) -> Result<E2eeStatus, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Paste a device transfer code first.".into());
        }
        let invite_candidate = normalize_transfer_code_uri(trimmed, true);
        if decode_device_transfer_invite_qr(&invite_candidate).is_ok() {
            return self
                .link_with_transfer_code(api, &invite_candidate, device_name)
                .await;
        }
        let device_candidate = normalize_transfer_code_uri(trimmed, false);
        if decode_device_transfer_qr(&device_candidate).is_ok() {
            if self.load_local_identity()?.is_some() {
                return Err(
                    "This is an enrolment code from a new device. Use 'Approve New Device' to confirm it."
                        .into(),
                );
            }
            return Err(
                "This code belongs to a new device and must be approved from an already-verified device."
                    .into(),
            );
        }
        Err("Unrecognized OrangChat transfer code.".into())
    }

    pub async fn parse_and_accept_code(
        &self,
        api: &ApiClient,
        raw: &str,
        device_name: &str,
    ) -> Result<CodeLinkOutcome, String> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err("Paste a device transfer code first.".into());
        }
        let invite_candidate = normalize_transfer_code_uri(trimmed, true);
        if decode_device_transfer_invite_qr(&invite_candidate).is_ok() {
            let status = self
                .link_with_transfer_code(api, &invite_candidate, device_name)
                .await?;
            return Ok(CodeLinkOutcome::Linked(status));
        }
        let device_candidate = normalize_transfer_code_uri(trimmed, false);
        if decode_device_transfer_qr(&device_candidate).is_ok() {
            let hs = self.approve_from_enrolment_qr(api, &device_candidate).await?;
            return Ok(CodeLinkOutcome::ApproverReady(hs));
        }
        Err("Unrecognized OrangChat transfer code.".into())
    }

    pub async fn complete_qr_login_transfer(
        &self,
        api: &ApiClient,
        pending: PendingQrE2eeSession,
        transfer: QrE2eeTransfer,
    ) -> Result<E2eeStatus, String> {
        let _guard = self.op_lock.lock().await;
        let bundle_sig = pending.identity.sign_bundle(&self.user_id);
        let name = transfer
            .device_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .unwrap_or_else(|| pending.device_name.clone());
        let platform = match transfer
            .platform
            .as_deref()
            .unwrap_or(pending.platform.as_str())
        {
            "android" | "desktop" | "web" => transfer
                .platform
                .clone()
                .unwrap_or_else(|| pending.platform.clone()),
            _ => "desktop".to_string(),
        };

        let device = api
            .e2ee_add_device(&E2eeAddDeviceBody {
                name,
                platform,
                ik_sig_pub: pending.identity.ik_sig_pub_b64(),
                ik_dh_pub: pending.identity.ik_dh_pub_b64(),
                bundle_sig: to_base64(&bundle_sig),
                transfer_id: transfer.transfer_id.clone(),
                grant: transfer.grant.clone(),
                authorized_by: transfer.authorized_by.clone(),
                authorization_sig: transfer.authorization_sig.clone(),
                log: transfer.log.clone(),
            })
            .await
            .map_err(|e| format!("enrol QR-authorized device: {e}"))?;

        let mut raw_blob: Option<Vec<u8>> = None;
        for _ in 0..5 {
            if let Ok(resp) = api
                .e2ee_fetch_transfer_blob(&transfer.transfer_id, "bundle")
                .await
            {
                if let Ok(decoded) = from_base64(&resp.blob) {
                    raw_blob = Some(decoded);
                    break;
                }
            }
            tokio::time::sleep(Duration::from_millis(400)).await;
        }

        let mut opened_bundle: Option<TransferBundle> = None;
        if let Some(blob_bytes) = raw_blob {
            let mut candidate_keys: Vec<String> = Vec::new();
            let mut sealed_bytes = blob_bytes.clone();

            if let Ok(text) = std::str::from_utf8(&blob_bytes) {
                if text.trim_start().starts_with('{') {
                    if let Ok(wrapper) = serde_json::from_str::<serde_json::Value>(text) {
                        if let Some(eph) = wrapper.get("ephemeralPub").and_then(|v| v.as_str()) {
                            candidate_keys.push(eph.to_string());
                        }
                        if let Some(inner) = wrapper
                            .get("bundle")
                            .or_else(|| wrapper.get("ciphertext"))
                            .and_then(|v| v.as_str())
                        {
                            if let Ok(decoded_inner) = from_base64(inner) {
                                sealed_bytes = decoded_inner;
                            }
                        }
                    }
                }
            }

            if let Some(eph) = &transfer.ephemeral_pub {
                candidate_keys.push(eph.clone());
            }
            if let Some(dh) = &transfer.approver_ik_dh_pub {
                candidate_keys.push(dh.clone());
            }
            if let Ok(list) = api.e2ee_my_devices(None).await {
                if let Some(approver) = list.devices.iter().find(|d| d.id == transfer.authorized_by)
                {
                    candidate_keys.push(approver.ik_dh_pub.clone());
                }
            }

            let mut tried = HashSet::new();
            for pub_b64 in candidate_keys {
                if !tried.insert(pub_b64.clone()) {
                    continue;
                }
                if let Ok(peer_spki) = from_base64(&pub_b64) {
                    if let Ok(shared) = pending.identity.diffie_hellman(&peer_spki) {
                        let key = transfer_bundle_key(shared.as_ref(), &pending.pair_secret);
                        if let Ok(bundle) = open_transfer_json::<TransferBundle>(&key, &sealed_bytes)
                        {
                            opened_bundle = Some(bundle);
                            break;
                        }
                    }
                }
            }
        }

        let local = LocalIdentity {
            user_id: self.user_id.clone(),
            device_id: device.id.clone(),
            identity_generation: String::new(),
            identity: pending.identity,
        };
        self.save_store_data(|data| {
            if let Some(bundle) = &opened_bundle {
                import_transfer_bundle(data, &self.user_id, bundle);
            }
            data.set_identity(&local)?;
            data.delete_pin(&self.user_id);
            Ok(())
        })?;

        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("verify QR-linked device: {e}"))?;
        let verified = verify_device_list(&list)?;
        self.record_verified_list(&self.user_id, &list, &verified, false)?;
        let _ = api.e2ee_mark_seen(&device.id).await;
        self.invalidate_caches();

        let status = E2eeStatus::Ready {
            device_id: device.id,
            device_count: verified.authorized_device_ids.len(),
        };
        Ok(self.set_status(status))
    }

    async fn poll_transfer_blob(
        &self,
        api: &ApiClient,
        transfer_id: &str,
        slot: &str,
        attempts: usize,
    ) -> Result<Vec<u8>, String> {
        for _ in 0..attempts {
            if let Ok(resp) = api.e2ee_fetch_transfer_blob(transfer_id, slot).await {
                return from_base64(&resp.blob).map_err(|e| format!("decode transfer blob: {e}"));
            }
            tokio::time::sleep(RELAY_POLL_INTERVAL).await;
        }
        Err("Transfer timed out. Start again on both devices.".into())
    }

    pub async fn sync_channel_keys(&self, api: &ApiClient, channel_id: &str) -> Result<(), String> {
        let local = self.require_identity()?;
        let resp = api
            .e2ee_epoch_keys(channel_id, &local.device_id, None)
            .await
            .map_err(|e| format!("fetch epoch keys: {e}"))?;
        let mut unwrapped: Vec<(u64, ConversationKey)> = Vec::new();
        for item in &resp.keys {
            let epoch = u64::try_from(item.epoch.epoch).unwrap_or(0);
            if epoch == 0 {
                continue;
            }
            let already = self
                .state
                .lock()
                .unwrap()
                .data
                .load_epoch_key(channel_id, epoch)
                .ok()
                .flatten()
                .is_some();
            if already {
                continue;
            }
            let Ok(wrapped) = WrappedKey::from_wire(
                &item.envelope.ephemeral_pub,
                &item.envelope.wrap_nonce,
                &item.envelope.wrapped,
            ) else {
                continue;
            };
            if let Ok(ck) = unwrap_conversation_key(
                local.identity.agreement_key(),
                &item.epoch.id,
                &local.device_id,
                &wrapped,
            ) {
                unwrapped.push((epoch, ck));
            }
        }
        if !unwrapped.is_empty() {
            self.save_store_data(|data| {
                for (epoch, ck) in &unwrapped {
                    data.save_epoch_key(channel_id, *epoch, ck);
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    pub async fn channel_state(
        &self,
        api: &ApiClient,
        channel_id: &str,
    ) -> Result<E2eeChannelState, String> {
        self.channel_state_cached(api, channel_id, false).await
    }

    async fn channel_state_cached(
        &self,
        api: &ApiClient,
        channel_id: &str,
        force: bool,
    ) -> Result<E2eeChannelState, String> {
        if !force {
            let st = self.state.lock().unwrap();
            if let Some((at, cached)) = st.channel_state_cache.get(channel_id) {
                if at.elapsed() < CHANNEL_STATE_TTL {
                    return Ok(cached.clone());
                }
            }
        }
        let fetched = api
            .e2ee_channel_state(channel_id)
            .await
            .map_err(|e| format!("fetch channel e2ee state: {e}"))?;
        self.state
            .lock()
            .unwrap()
            .channel_state_cache
            .insert(channel_id.to_string(), (Instant::now(), fetched.clone()));
        Ok(fetched)
    }

    pub async fn should_encrypt_channel(&self, api: &ApiClient, channel_id: &str) -> bool {
        if self.device_id().is_none() {
            return false;
        }
        let Ok(state) = self.channel_state(api, channel_id).await else {
            return false;
        };
        state.e2ee || (matches!(state.channel_type.as_str(), "dm" | "group_dm") && state.capable)
    }

    async fn conversation_key_for(
        &self,
        api: &ApiClient,
        channel_id: &str,
        epoch: u64,
    ) -> Result<ConversationKey, String> {
        if let Some(ck) = self
            .state
            .lock()
            .unwrap()
            .data
            .load_epoch_key(channel_id, epoch)?
        {
            return Ok(ck);
        }
        self.sync_channel_keys(api, channel_id).await?;
        self.state
            .lock()
            .unwrap()
            .data
            .load_epoch_key(channel_id, epoch)?
            .ok_or_else(|| "This message was encrypted for a device you no longer have.".to_string())
    }

    pub async fn decrypt_message(
        &self,
        api: &ApiClient,
        channel_id: &str,
        msg: &Message,
    ) -> Result<DecryptedMessage, String> {
        if !msg.is_encrypted() {
            return Ok(DecryptedMessage {
                text: msg.content.clone(),
                attachments: Vec::new(),
                sent_at: msg.created_at.clone(),
                reply_to: msg.reply_to_id.clone(),
            });
        }
        if let Some(cached) = self.cached_decrypted(&msg.id) {
            return Ok(cached);
        }
        let ciphertext_b64 = msg
            .ciphertext
            .as_deref()
            .filter(|c| !c.is_empty())
            .ok_or_else(|| "Message carries no ciphertext.".to_string())?;
        let raw = from_base64(ciphertext_b64).map_err(|e| format!("decode ciphertext: {e}"))?;
        let envelope = decode_envelope(&raw).map_err(|e| e.to_string())?;
        if envelope.sender_user_id != msg.author.id {
            return Err("Signing user does not match message author.".into());
        }
        let ck = self
            .conversation_key_for(api, channel_id, envelope.epoch)
            .await?;
        let sender_ik_sig_spki = self
            .resolve_sender_signing_key(api, &envelope.sender_user_id, &envelope.sender_device_id)
            .await?;
        let (_, decrypted, _) =
            open_incoming_ciphertext(&ck, channel_id, ciphertext_b64, &sender_ik_sig_spki)?;
        self.state
            .lock()
            .unwrap()
            .plaintext_cache
            .insert(msg.id.clone(), decrypted.clone());
        Ok(decrypted)
    }

    pub async fn decrypt_messages(
        &self,
        api: &ApiClient,
        channel_id: &str,
        msgs: &[Message],
    ) -> HashMap<String, Result<DecryptedMessage, String>> {
        let needs_sync = {
            let st = self.state.lock().unwrap();
            msgs.iter().any(|m| {
                m.is_encrypted()
                    && !st.plaintext_cache.contains_key(&m.id)
                    && m.enc_epoch
                        .and_then(|e| u64::try_from(e).ok())
                        .is_some_and(|e| {
                            st.data
                                .load_epoch_key(channel_id, e)
                                .ok()
                                .flatten()
                                .is_none()
                        })
            })
        };
        if needs_sync {
            let _ = self.sync_channel_keys(api, channel_id).await;
        }
        let mut out = HashMap::with_capacity(msgs.len());
        for msg in msgs {
            let res = self.decrypt_message(api, channel_id, msg).await;
            out.insert(msg.id.clone(), res);
        }
        out
    }

    pub async fn encrypt_message(
        &self,
        api: &ApiClient,
        channel_id: &str,
        text: &str,
        reply_to: Option<&str>,
    ) -> Result<SealedEnvelope, String> {
        let _guard = self.op_lock.lock().await;
        let local = self.require_identity()?;
        let (mut epoch, state) = self.ensure_current_epoch(api, channel_id, &local).await?;
        let mut seq = self.reserve_and_save_seq(channel_id, epoch)?;
        if seq >= EPOCH_MAX_MESSAGES {
            epoch = self.mint_new_epoch(api, channel_id, &local, &state).await?;
            seq = self.reserve_and_save_seq(channel_id, epoch)?;
        }
        let ck = self.conversation_key_for(api, channel_id, epoch).await?;
        let heads = self.gossip_heads(&state.member_devices);
        seal_outgoing_message(
            &ck,
            &local.identity,
            channel_id,
            epoch,
            &local.device_id,
            &local.user_id,
            seq,
            text,
            reply_to,
            heads,
        )
    }

    fn reserve_and_save_seq(&self, channel_id: &str, epoch: u64) -> Result<u64, String> {
        let mut seq = 0;
        self.save_store_data(|data| {
            seq = data.reserve_seq(channel_id, epoch)?;
            Ok(())
        })?;
        Ok(seq)
    }

    async fn ensure_current_epoch(
        &self,
        api: &ApiClient,
        channel_id: &str,
        local: &LocalIdentity,
    ) -> Result<(u64, E2eeChannelState), String> {
        let state = self.channel_state_cached(api, channel_id, false).await?;
        let epoch_expired = state
            .current_epoch_created_at
            .as_deref()
            .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| (chrono::Utc::now() - dt.with_timezone(&chrono::Utc)).num_seconds() >= EPOCH_MAX_AGE_SECS)
            .unwrap_or(true);
        let needs_rotation = state.epoch_number <= 0
            || state.rotation_required
            || (state.current_epoch_message_count as u64) >= EPOCH_MAX_MESSAGES
            || epoch_expired;
        if needs_rotation {
            let fresh_state = self.channel_state_cached(api, channel_id, true).await?;
            let epoch = self
                .mint_new_epoch(api, channel_id, local, &fresh_state)
                .await?;
            return Ok((epoch, fresh_state));
        }
        let cur = state.epoch_number as u64;
        if self
            .state
            .lock()
            .unwrap()
            .data
            .load_epoch_key(channel_id, cur)?
            .is_some()
        {
            return Ok((cur, state));
        }
        self.sync_channel_keys(api, channel_id).await?;
        if self
            .state
            .lock()
            .unwrap()
            .data
            .load_epoch_key(channel_id, cur)?
            .is_some()
        {
            return Ok((cur, state));
        }
        let fresh_state = self.channel_state_cached(api, channel_id, true).await?;
        let epoch = self
            .mint_new_epoch(api, channel_id, local, &fresh_state)
            .await?;
        Ok((epoch, fresh_state))
    }

    async fn mint_new_epoch(
        &self,
        api: &ApiClient,
        channel_id: &str,
        local: &LocalIdentity,
        state: &E2eeChannelState,
    ) -> Result<u64, String> {
        let mut user_ids: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        for dev in &state.member_devices {
            if seen.insert(dev.user_id.clone()) {
                user_ids.push(dev.user_id.clone());
            }
        }
        if user_ids.is_empty() {
            return Err("No devices available to encrypt to in this conversation.".into());
        }
        let mut recipients: Vec<E2eeDevice> = Vec::new();
        for uid in &user_ids {
            if uid == &local.user_id {
                recipients.extend(self.resolve_self_devices(api, false).await?);
            } else {
                recipients.extend(self.resolve_peer_devices(api, uid, false).await?);
            }
        }
        if recipients.is_empty() {
            return Err("No verified devices to encrypt to in this conversation.".into());
        }

        let ck = generate_conversation_key();
        let epoch_id = generate_epoch_id();
        let mut envelopes = Vec::with_capacity(recipients.len());
        for dev in &recipients {
            let dh_pub = from_base64(&dev.ik_dh_pub).map_err(|e| e.to_string())?;
            let wrapped = wrap_conversation_key(&ck, &epoch_id, &dev.id, &dh_pub)
                .map_err(|e| e.to_string())?;
            envelopes.push(E2eeEnvelopeInput {
                device_id: dev.id.clone(),
                ephemeral_pub: to_base64(&wrapped.ephemeral_pub),
                wrap_nonce: to_base64(&wrapped.wrap_nonce),
                wrapped: to_base64(&wrapped.wrapped),
            });
        }
        let minted = api
            .e2ee_mint_epoch(
                channel_id,
                &E2eeMintEpochBody {
                    id: epoch_id,
                    created_by: local.device_id.clone(),
                    envelopes,
                    announce: false,
                },
            )
            .await
            .map_err(|e| format!("mint epoch: {e}"))?;
        let epoch = u64::try_from(minted.epoch).map_err(|_| "invalid minted epoch".to_string())?;
        self.save_store_data(|data| {
            data.save_epoch_key(channel_id, epoch, &ck);
            Ok(())
        })?;
        self.state
            .lock()
            .unwrap()
            .channel_state_cache
            .remove(channel_id);
        Ok(epoch)
    }

    fn gossip_heads(&self, member_devices: &[E2eeDevice]) -> Vec<GossipedHead> {
        let st = self.state.lock().unwrap();
        let mut wanted = HashSet::new();
        wanted.insert(self.user_id.as_str());
        for dev in member_devices {
            wanted.insert(dev.user_id.as_str());
        }
        let mut heads = Vec::new();
        for uid in wanted {
            if let Some(pin) = st.data.get_pin(uid) {
                heads.push(GossipedHead {
                    user_id: uid.to_string(),
                    seq: pin.head_seq,
                    entry_hash: pin.head_hash.clone(),
                });
            }
        }
        heads
    }

    pub async fn safety_number(
        &self,
        api: &ApiClient,
        peer_user_id: &str,
    ) -> Result<String, String> {
        if self.state.lock().unwrap().data.get_pin(&self.user_id).is_none() {
            let _ = self.resolve_self_devices(api, true).await?;
        }
        let _ = self.resolve_peer_devices(api, peer_user_id, false).await?;
        let (mine_b64, theirs_b64) = {
            let st = self.state.lock().unwrap();
            let mine = st
                .data
                .get_pin(&self.user_id)
                .ok_or_else(|| "Own encryption identity is not pinned yet.".to_string())?;
            let theirs = st
                .data
                .get_pin(peer_user_id)
                .ok_or_else(|| "Peer encryption identity is not available.".to_string())?;
            (
                mine.genesis_commitment.clone(),
                theirs.genesis_commitment.clone(),
            )
        };
        let mine = from_base64(&mine_b64).map_err(|e| e.to_string())?;
        let theirs = from_base64(&theirs_b64).map_err(|e| e.to_string())?;
        Ok(safety_number(&mine, &theirs))
    }

    pub async fn list_devices(&self, api: &ApiClient) -> Result<Vec<E2eeDevice>, String> {
        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("list devices: {e}"))?;
        if !list.log.is_empty() {
            let verified = verify_device_list(&list)?;
            let _ = self.record_verified_list(&self.user_id, &list, &verified, false);
        }
        Ok(list.devices)
    }

    pub async fn revoke_device(
        &self,
        api: &ApiClient,
        target_device_id: &str,
    ) -> Result<(), String> {
        let _guard = self.op_lock.lock().await;
        let local = self.require_identity()?;
        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("fetch devices: {e}"))?;
        let verified = verify_device_list(&list)?;
        if !verified.authorized_device_ids.contains(&local.device_id) {
            return Err("This device is not authorized to revoke other devices.".into());
        }
        let head = list
            .head
            .as_ref()
            .ok_or_else(|| "Account device log has no head.".to_string())?;
        let prev_hash: [u8; 32] = from_base64(&head.entry_hash)
            .map_err(|e| e.to_string())?
            .try_into()
            .map_err(|_| "invalid head hash".to_string())?;
        let revoked_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let signed = local
            .identity
            .sign_revoke(&self.user_id, target_device_id, &revoked_at, prev_hash);
        api.e2ee_revoke_device(&E2eeRevokeDeviceBody {
            device_id: target_device_id.to_string(),
            signer_device_id: local.device_id.clone(),
            revoked_at,
            log: log_entry_input(&signed),
        })
        .await
        .map_err(|e| format!("revoke device: {e}"))?;

        if target_device_id == local.device_id {
            let _ = self.save_store_data(|d| {
                d.clear_identity();
                Ok(())
            });
            self.set_status(E2eeStatus::Uninitialized);
        }
        self.invalidate_caches();
        Ok(())
    }

    async fn resolve_sender_signing_key(
        &self,
        api: &ApiClient,
        sender_user_id: &str,
        sender_device_id: &str,
    ) -> Result<Vec<u8>, String> {
        let devices = if sender_user_id == self.user_id {
            self.resolve_self_devices(api, false).await?
        } else {
            self.resolve_peer_devices(api, sender_user_id, false).await?
        };
        if let Some(dev) = devices.iter().find(|d| d.id == sender_device_id) {
            return from_base64(&dev.ik_sig_pub).map_err(|e| e.to_string());
        }
        let refreshed = if sender_user_id == self.user_id {
            self.resolve_self_devices(api, true).await?
        } else {
            self.resolve_peer_devices(api, sender_user_id, true).await?
        };
        if let Some(dev) = refreshed.iter().find(|d| d.id == sender_device_id) {
            return from_base64(&dev.ik_sig_pub).map_err(|e| e.to_string());
        }
        let remembered = self
            .state
            .lock()
            .unwrap()
            .data
            .device_key(sender_device_id)
            .filter(|k| k.user_id == sender_user_id)
            .map(|k| k.ik_sig_pub.clone());
        if let Some(ik_sig_b64) = remembered {
            return from_base64(&ik_sig_b64).map_err(|e| e.to_string());
        }
        Err("Message came from a device that is not on the sender's account.".into())
    }

    async fn resolve_self_devices(
        &self,
        api: &ApiClient,
        force: bool,
    ) -> Result<Vec<E2eeDevice>, String> {
        if !force {
            let st = self.state.lock().unwrap();
            if let Some(cached) = &st.self_devices_cache {
                if Instant::now() < cached.expires_at {
                    return Ok(cached.devices.clone());
                }
            }
        }
        let list = api
            .e2ee_my_devices(None)
            .await
            .map_err(|e| format!("fetch own devices: {e}"))?;
        let verified = verify_device_list(&list)?;
        self.record_verified_list(&self.user_id, &list, &verified, false)?;
        let authorized: Vec<E2eeDevice> = list
            .devices
            .into_iter()
            .filter(|d| verified.authorized_device_ids.contains(&d.id))
            .collect();
        self.state.lock().unwrap().self_devices_cache = Some(CachedDevices {
            devices: authorized.clone(),
            expires_at: Instant::now() + DEVICE_CACHE_TTL,
        });
        Ok(authorized)
    }

    async fn resolve_peer_devices(
        &self,
        api: &ApiClient,
        peer_user_id: &str,
        force: bool,
    ) -> Result<Vec<E2eeDevice>, String> {
        if !force {
            let st = self.state.lock().unwrap();
            if let Some(cached) = st.peer_cache.get(peer_user_id) {
                if Instant::now() < cached.expires_at {
                    return Ok(cached.devices.clone());
                }
            }
        }
        let list = api
            .e2ee_peer_devices(peer_user_id, None)
            .await
            .map_err(|e| format!("fetch peer devices: {e}"))?;
        let verified = verify_device_list(&list)?;
        self.record_verified_list(peer_user_id, &list, &verified, true)?;
        let authorized: Vec<E2eeDevice> = list
            .devices
            .into_iter()
            .filter(|d| verified.authorized_device_ids.contains(&d.id))
            .collect();
        self.state.lock().unwrap().peer_cache.insert(
            peer_user_id.to_string(),
            CachedDevices {
                devices: authorized.clone(),
                expires_at: Instant::now() + DEVICE_CACHE_TTL,
            },
        );
        Ok(authorized)
    }

    fn record_verified_list(
        &self,
        user_id: &str,
        list: &crate::api::types::E2eeDeviceList,
        verified: &orangchat_e2ee::VerifiedIdentity,
        enforce_pin: bool,
    ) -> Result<(), String> {
        let hashes = entry_hashes_of(list);
        self.save_store_data(|data| {
            if let Some(existing) = data.get_pin(user_id) {
                if enforce_pin {
                    check_against_pin(existing, verified, &hashes).map_err(|e| e.to_string())?;
                }
            }
            let verified_at = data.get_pin(user_id).and_then(|p| p.verified_at.clone());
            data.set_pin(PinnedPeer {
                user_id: user_id.to_string(),
                genesis_commitment: to_base64(&verified.genesis_commitment),
                verified_at,
                head_seq: verified.head.seq,
                head_hash: to_base64(&verified.head.entry_hash),
                entry_hashes: hashes,
            });
            for dev in &list.devices {
                if verified.authorized_device_ids.contains(&dev.id) {
                    data.remember_device_key(&dev.id, &dev.user_id, &dev.ik_sig_pub);
                }
            }
            Ok(())
        })
    }
}

fn import_transfer_bundle(data: &mut StoreData, self_user_id: &str, bundle: &TransferBundle) {
    for entry in &bundle.keys {
        if let Ok(raw) = from_base64(&entry.key) {
            if let Ok(ck) = ConversationKey::from_slice(&raw) {
                data.save_epoch_key(&entry.channel_id, entry.epoch, &ck);
            }
        }
    }
    for pin in &bundle.pins {
        if pin.user_id.is_empty() || pin.user_id == self_user_id || pin.verified_at.is_none() {
            continue;
        }
        let already_verified = data
            .get_pin(&pin.user_id)
            .is_some_and(|existing| existing.verified_at.is_some());
        if !already_verified {
            data.set_pin(pin.clone());
        }
    }
}

fn normalize_transfer_code_uri(raw: &str, prefer_invite: bool) -> String {
    let trimmed = raw.trim();
    let rewritten = if let Some(rest) = trimmed.strip_prefix("orangchat://transfer?") {
        format!("orangchat://device-transfer?{rest}")
    } else {
        trimmed.to_string()
    };
    let Some((prefix, query)) = rewritten.split_once('?') else {
        return rewritten;
    };
    if prefix != "orangchat://device-transfer" {
        return rewritten;
    }
    let mut params: Vec<(String, String)> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    if !params.iter().any(|(k, _)| k == "v") {
        params.push(("v".into(), "1".into()));
    }
    let has_mode = params.iter().any(|(k, _)| k == "m");
    let has_keys = params.iter().any(|(k, _)| k == "s") && params.iter().any(|(k, _)| k == "d");
    if !has_mode && prefer_invite && !has_keys {
        params.push(("m".into(), "invite".into()));
    }
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in params {
        ser.append_pair(&k, &v);
    }
    format!("orangchat://device-transfer?{}", ser.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use orangchat_e2ee::to_hex;

    #[test]
    fn manager_loads_persisted_identity_and_plaintext_cache() {
        let path = std::env::temp_dir().join(format!(
            "orangchat-e2ee-mgr-{}.json",
            to_hex(&random_array::<8>())
        ));
        let mgr = E2eeManager::with_store_path("u-1".into(), path.clone());
        assert_eq!(mgr.status(), E2eeStatus::Uninitialized);
        assert!(mgr.device_id().is_none());
        assert!(mgr.cached_plaintext("m-1").is_none());

        let id = DeviceIdentity::generate().unwrap();
        let local = LocalIdentity {
            user_id: "u-1".into(),
            device_id: "d-1".into(),
            identity_generation: "g-1".into(),
            identity: id,
        };
        mgr.save_store_data(|d| d.set_identity(&local)).unwrap();

        let mgr2 = E2eeManager::with_store_path("u-1".into(), path.clone());
        assert_eq!(mgr2.device_id().as_deref(), Some("d-1"));

        mgr2.state.lock().unwrap().plaintext_cache.insert(
            "m-1".into(),
            DecryptedMessage {
                text: "secret".into(),
                attachments: vec![],
                sent_at: "2026-01-01T00:00:00.000Z".into(),
                reply_to: None,
            },
        );
        assert_eq!(mgr2.cached_plaintext("m-1").as_deref(), Some("secret"));

        let _ = std::fs::remove_file(&path);
    }
}