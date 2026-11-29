use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use orangchat_e2ee::identity::{parse_agreement_public_key, SignedLogEntry,};
use orangchat_e2ee::log::{DeviceLogKind, DeviceRecord, LogRecord, VerifiedIdentity};
use orangchat_e2ee::message::{decode_envelope, decode_message_payload, open_message, seal_message_payload, MessageContext, MessagePayload, SealedAttachmentRef,};
use orangchat_e2ee::{from_base64, random_array, to_base64, to_hex, verify_identity, ConversationKey, DeviceIdentity, GossipedHead, PinnedPeer, E2EE_VERSION, PAYLOAD_VERSION, WRAP_NONCE_BYTES,};
use p256::ecdh::EphemeralSecret;
use p256::elliptic_curve::Generate;
use p256::pkcs8::EncodePublicKey;
use rand::rngs::SysRng;
use rand_core::UnwrapErr;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;
use crate::api::types::{E2eeDevice, E2eeDeviceList, E2eeLogEntry, E2eeLogEntryInput};

#[derive(Debug, Clone, PartialEq)]
pub struct DecryptedMessage {
    pub text: String,
    pub attachments: Vec<SealedAttachmentRef>,
    pub sent_at: String,
    pub reply_to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedEnvelope {
    pub ciphertext: String,
    pub enc_epoch: i32,
    pub enc_version: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferHello {
    pub name: String,
    pub platform: String,
    pub bundle_sig: String,
    #[serde(default)]
    pub ik_sig_pub: Option<String>,
    #[serde(default)]
    pub ik_dh_pub: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferBundleKey {
    pub channel_id: String,
    pub epoch: u64,
    pub key: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferBundle {
    #[serde(default)]
    pub keys: Vec<TransferBundleKey>,
    #[serde(default)]
    pub pins: Vec<PinnedPeer>,
}

pub fn default_device_name() -> String {
    let os = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        other => other,
    };
    format!("OrangChat Desktop ({os})")
}

pub fn device_record_from_dto(device: &E2eeDevice) -> Result<DeviceRecord, String> {
    let authorization_sig = match &device.authorization_sig {
        Some(s) => Some(from_base64(s).map_err(|e| format!("decode authorizationSig: {e}"))?),
        None => None,
    };
    Ok(DeviceRecord {
        id: device.id.clone(),
        ik_sig_pub: from_base64(&device.ik_sig_pub).map_err(|e| format!("decode ikSigPub: {e}"))?,
        ik_dh_pub: from_base64(&device.ik_dh_pub).map_err(|e| format!("decode ikDhPub: {e}"))?,
        bundle_sig: from_base64(&device.bundle_sig).map_err(|e| format!("decode bundleSig: {e}"))?,
        authorized_by: device.authorized_by.clone(),
        authorization_sig,
        revoked: device.revoked_at.is_some(),
    })
}

pub fn log_record_from_dto(entry: &E2eeLogEntry) -> Result<LogRecord, String> {
    let kind = match entry.kind.as_str() {
        "genesis" => DeviceLogKind::Genesis,
        "add-device" => DeviceLogKind::AddDevice,
        "revoke" => DeviceLogKind::Revoke,
        other => return Err(format!("unknown device log kind: {other}")),
    };
    let seq = u64::try_from(entry.seq).map_err(|_| format!("negative log seq {}", entry.seq))?;
    let prev_hash = match &entry.prev_hash {
        Some(s) => Some(from_base64(s).map_err(|e| format!("decode prevHash: {e}"))?),
        None => None,
    };
    Ok(LogRecord {
        seq,
        kind,
        payload: from_base64(&entry.payload).map_err(|e| format!("decode payload: {e}"))?,
        entry_hash: from_base64(&entry.entry_hash).map_err(|e| format!("decode entryHash: {e}"))?,
        prev_hash,
        signature: from_base64(&entry.signature).map_err(|e| format!("decode signature: {e}"))?,
    })
}

pub fn verify_device_list(list: &E2eeDeviceList) -> Result<VerifiedIdentity, String> {
    let devices: Vec<DeviceRecord> = list
        .devices
        .iter()
        .map(device_record_from_dto)
        .collect::<Result<_, _>>()?;
    let log: Vec<LogRecord> = list
        .log
        .iter()
        .map(log_record_from_dto)
        .collect::<Result<_, _>>()?;
    verify_identity(&list.user_id, &devices, &log).map_err(|e| e.to_string())
}

pub fn entry_hashes_of(list: &E2eeDeviceList) -> Vec<String> {
    let max_seq = list
        .log
        .iter()
        .filter_map(|e| usize::try_from(e.seq).ok())
        .max();
    let Some(max_seq) = max_seq else {
        return Vec::new();
    };
    let mut hashes = vec![String::new(); max_seq + 1];
    for entry in &list.log {
        if let Ok(idx) = usize::try_from(entry.seq) {
            if idx < hashes.len() {
                hashes[idx] = entry.entry_hash.clone();
            }
        }
    }
    hashes
}

pub fn log_entry_input(signed: &SignedLogEntry) -> E2eeLogEntryInput {
    E2eeLogEntryInput {
        payload: to_base64(&signed.payload),
        prev_hash: signed.prev_hash.as_ref().map(|h| to_base64(h)),
        entry_hash: to_base64(&signed.entry_hash),
        signature: to_base64(&signed.signature),
    }
}

pub fn seal_transfer_json<T: Serialize>(key: &[u8; 32], value: &T) -> Result<Vec<u8>, String> {
    let plaintext = serde_json::to_vec(value).map_err(|e| format!("encode transfer json: {e}"))?;
    let nonce = random_array::<WRAP_NONCE_BYTES>();
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "invalid transfer key".to_string())?;
    let nonce_ga = Nonce::from(nonce);
    let ciphertext = cipher
        .encrypt(&nonce_ga, plaintext.as_slice())
        .map_err(|_| "encrypt transfer bundle failed".to_string())?;
    let mut out = Vec::with_capacity(WRAP_NONCE_BYTES + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn open_transfer_json<T: DeserializeOwned>(key: &[u8; 32], sealed: &[u8]) -> Result<T, String> {
    if sealed.len() <= WRAP_NONCE_BYTES + 16 {
        return Err("transfer bundle is too short".into());
    }
    let (nonce_slice, ciphertext) = sealed.split_at(WRAP_NONCE_BYTES);
    let nonce_arr: [u8; WRAP_NONCE_BYTES] = nonce_slice
        .try_into()
        .map_err(|_| "invalid transfer nonce".to_string())?;
    let cipher = Aes256Gcm::new_from_slice(key).map_err(|_| "invalid transfer key".to_string())?;
    let nonce_ga = Nonce::from(nonce_arr);
    let plaintext = cipher
        .decrypt(&nonce_ga, ciphertext)
        .map_err(|_| "decrypt transfer bundle failed".to_string())?;
    serde_json::from_slice(&plaintext).map_err(|e| format!("parse transfer json: {e}"))
}

pub fn generate_ephemeral_ecdh(
    recipient_ik_dh_spki: &[u8],
) -> Result<(Vec<u8>, Zeroizing<[u8; 32]>), String> {
    let recipient_pub =
        parse_agreement_public_key(recipient_ik_dh_spki).map_err(|e| e.to_string())?;
    let ephemeral = EphemeralSecret::generate_from_rng(&mut UnwrapErr(SysRng));
    let ephemeral_pub = ephemeral
        .public_key()
        .to_public_key_der()
        .map_err(|e| format!("encode ephemeral SPKI: {e}"))?
        .as_bytes()
        .to_vec();
    let shared = ephemeral.diffie_hellman(&recipient_pub);
    let mut out = Zeroizing::new([0u8; 32]);
    out.copy_from_slice(shared.raw_secret_bytes());
    Ok((ephemeral_pub, out))
}

pub fn seal_outgoing_message(
    conversation_key: &ConversationKey,
    identity: &DeviceIdentity,
    channel_id: &str,
    epoch: u64,
    sender_device_id: &str,
    sender_user_id: &str,
    seq: u64,
    text: &str,
    reply_to: Option<&str>,
    heads: Vec<GossipedHead>,
) -> Result<SealedEnvelope, String> {
    let sent_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let client_id = to_hex(&random_array::<16>());
    let payload = MessagePayload {
        v: PAYLOAD_VERSION,
        text: text.to_string(),
        sent_at,
        client_id,
        reply_to: reply_to.map(ToString::to_string),
        attachments: None,
        heads: if heads.is_empty() { None } else { Some(heads) },
    };
    let ctx = MessageContext {
        channel_id: channel_id.to_string(),
        epoch,
        sender_device_id: sender_device_id.to_string(),
        sender_user_id: sender_user_id.to_string(),
        seq,
    };
    let ciphertext = seal_message_payload(conversation_key, &ctx, &payload, identity.signing_key())
        .map_err(|e| e.to_string())?;
    Ok(SealedEnvelope {
        ciphertext,
        enc_epoch: epoch as i32,
        enc_version: i32::from(E2EE_VERSION),
    })
}

pub fn open_incoming_ciphertext(
    conversation_key: &ConversationKey,
    channel_id: &str,
    ciphertext_b64: &str,
    sender_ik_sig_spki: &[u8],
) -> Result<(orangchat_e2ee::MessageEnvelope, DecryptedMessage, Vec<GossipedHead>), String> {
    let raw = from_base64(ciphertext_b64).map_err(|e| format!("decode ciphertext: {e}"))?;
    let envelope = decode_envelope(&raw).map_err(|e| e.to_string())?;
    let plaintext =
        open_message(conversation_key, channel_id, &envelope, sender_ik_sig_spki)
            .map_err(|e| e.to_string())?;
    let payload = decode_message_payload(&plaintext).map_err(|e| e.to_string())?;
    let heads = payload.heads.unwrap_or_default();
    let decrypted = DecryptedMessage {
        text: payload.text,
        attachments: payload.attachments.unwrap_or_default(),
        sent_at: payload.sent_at,
        reply_to: payload.reply_to,
    };
    Ok((envelope, decrypted, heads))
}

#[cfg(test)]
mod tests {
    use super::*;
    use orangchat_e2ee::identity::{
        decode_device_transfer_invite_qr, encode_device_transfer_invite_qr, pair_sas,
        safety_number, safety_numbers_match, transfer_bundle_key, DeviceTransferInviteQr,
    };
    use orangchat_e2ee::{
        generate_conversation_key, generate_epoch_id, unwrap_conversation_key,
        wrap_conversation_key, ENVELOPE_MAGIC, PAIR_SECRET_BYTES,
    };

    #[test]
    fn seal_open_message_round_trip_oce1_wire_format() {
        let sender = DeviceIdentity::generate().unwrap();
        let recipient = DeviceIdentity::generate().unwrap();
        let ck = generate_conversation_key();
        let epoch_id = generate_epoch_id();

        let wrapped =
            wrap_conversation_key(&ck, &epoch_id, "dev-bob", recipient.ik_dh_pub_spki()).unwrap();
        let unwrapped =
            unwrap_conversation_key(recipient.agreement_key(), &epoch_id, "dev-bob", &wrapped)
                .unwrap();

        let sealed = seal_outgoing_message(
            &ck,
            &sender,
            "dm-chan-1",
            1,
            "dev-alice",
            "user-alice",
            0,
            "hello from native desktop",
            Some("msg-parent"),
            vec![],
        )
        .unwrap();
        assert_eq!(sealed.enc_epoch, 1);
        assert_eq!(sealed.enc_version, 1);

        let raw = from_base64(&sealed.ciphertext).unwrap();
        assert_eq!(&raw[0..4], ENVELOPE_MAGIC);
        assert_eq!(raw[4], E2EE_VERSION);

        let (env, decrypted, _) = open_incoming_ciphertext(
            &unwrapped,
            "dm-chan-1",
            &sealed.ciphertext,
            sender.ik_sig_pub_spki(),
        )
        .unwrap();
        assert_eq!(env.epoch, 1);
        assert_eq!(env.seq, 0);
        assert_eq!(env.sender_device_id, "dev-alice");
        assert_eq!(env.sender_user_id, "user-alice");
        assert_eq!(decrypted.text, "hello from native desktop");
        assert_eq!(decrypted.reply_to.as_deref(), Some("msg-parent"));
        assert!(decrypted.attachments.is_empty());

        let impostor = DeviceIdentity::generate().unwrap();
        assert!(open_incoming_ciphertext(
            &unwrapped,
            "dm-chan-1",
            &sealed.ciphertext,
            impostor.ik_sig_pub_spki(),
        )
        .is_err());
        assert!(open_incoming_ciphertext(
            &unwrapped,
            "wrong-channel",
            &sealed.ciphertext,
            sender.ik_sig_pub_spki(),
        )
        .is_err());
    }

    #[test]
    fn safety_number_format_and_symmetry() {
        let a = random_array::<32>();
        let b = random_array::<32>();
        let sn_ab = safety_number(&a, &b);
        let sn_ba = safety_number(&b, &a);
        assert_eq!(sn_ab, sn_ba);
        let groups: Vec<&str> = sn_ab.split(' ').collect();
        assert_eq!(groups.len(), 12);
        assert!(groups.iter().all(|g| g.len() == 5 && g.chars().all(|c| c.is_ascii_digit())));
        assert!(safety_numbers_match(&sn_ab.replace(' ', ""), &sn_ab));
    }

    #[test]
    fn transfer_invite_sas_and_bundle_round_trip() {
        let new_dev = DeviceIdentity::generate().unwrap();
        let transfer_id = to_hex(&random_array::<16>());
        let pair_secret = random_array::<PAIR_SECRET_BYTES>().to_vec();
        let qr = encode_device_transfer_invite_qr(&DeviceTransferInviteQr {
            transfer_id: transfer_id.clone(),
            pair_secret: pair_secret.clone(),
        });
        let decoded = decode_device_transfer_invite_qr(&qr).unwrap();
        assert_eq!(decoded.transfer_id, transfer_id);
        assert_eq!(decoded.pair_secret, pair_secret);

        let (ephemeral_pub, approver_shared) =
            generate_ephemeral_ecdh(new_dev.ik_dh_pub_spki()).unwrap();
        let new_dev_shared = new_dev.diffie_hellman(&ephemeral_pub).unwrap();
        assert_eq!(approver_shared.as_ref(), new_dev_shared.as_ref());

        let sas_approver = pair_sas(approver_shared.as_ref(), &pair_secret);
        let sas_new = pair_sas(new_dev_shared.as_ref(), &decoded.pair_secret);
        assert_eq!(sas_approver, sas_new);
        assert_eq!(sas_approver.len(), 6);

        let ck = generate_conversation_key();
        let bundle = TransferBundle {
            keys: vec![TransferBundleKey {
                channel_id: "dm-7".into(),
                epoch: 2,
                key: to_base64(ck.as_bytes()),
            }],
            pins: vec![],
        };
        let key_a = transfer_bundle_key(approver_shared.as_ref(), &pair_secret);
        let key_b = transfer_bundle_key(new_dev_shared.as_ref(), &decoded.pair_secret);
        let sealed = seal_transfer_json(&key_a, &bundle).unwrap();
        let opened: TransferBundle = open_transfer_json(&key_b, &sealed).unwrap();
        assert_eq!(opened.keys.len(), 1);
        assert_eq!(opened.keys[0].channel_id, "dm-7");
        assert_eq!(opened.keys[0].epoch, 2);
        assert_eq!(from_base64(&opened.keys[0].key).unwrap(), ck.as_bytes());
    }
}