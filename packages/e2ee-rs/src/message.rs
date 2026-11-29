use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use p256::ecdsa::SigningKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;
use crate::epoch::ConversationKey;
use crate::identity::{sign_raw, verify_signature};
use crate::log::GossipedHead;
use crate::{domain, encode_fields, to_base64, E2eeError, Field, Result, E2EE_VERSION, ENVELOPE_MAGIC, MESSAGE_NONCE, PAYLOAD_VERSION,};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageContext {
    pub channel_id: String,
    pub epoch: u64,
    pub sender_device_id: String,
    pub sender_user_id: String,
    pub seq: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageEnvelope {
    pub version: u8,
    pub epoch: u64,
    pub seq: u64,
    pub sender_device_id: String,
    pub sender_user_id: String,
    pub ciphertext: Vec<u8>,
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SealedThumbRef {
    pub file_id: String,
    pub attachment_id: String,
    pub key: String,
    pub nonce: String,
    pub content_type: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SealedAttachmentRef {
    pub file_id: String,
    pub attachment_id: String,
    pub key: String,
    pub nonce: String,
    pub filename: String,
    pub content_type: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spoiler: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blur: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbhash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumb: Option<SealedThumbRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePayload {
    pub v: u32,
    pub text: String,
    pub sent_at: String,
    pub client_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_to: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<SealedAttachmentRef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub heads: Option<Vec<GossipedHead>>,
}

impl MessagePayload {
    pub fn new(
        text: impl Into<String>,
        sent_at: impl Into<String>,
        client_id: impl Into<String>,
    ) -> Self {
        Self {
            v: PAYLOAD_VERSION,
            text: text.into(),
            sent_at: sent_at.into(),
            client_id: client_id.into(),
            reply_to: None,
            attachments: None,
            heads: None,
        }
    }
}

pub fn encode_message_payload(payload: &MessagePayload) -> Result<Vec<u8>> {
    let mut normalized = payload.clone();
    normalized.v = PAYLOAD_VERSION;
    Ok(serde_json::to_vec(&normalized)?)
}

pub fn decode_message_payload(bytes: &[u8]) -> Result<MessagePayload> {
    let text = String::from_utf8(bytes.to_vec())?;
    let legacy = |t: String| MessagePayload {
        v: PAYLOAD_VERSION,
        text: t,
        sent_at: String::new(),
        client_id: String::new(),
        reply_to: None,
        attachments: None,
        heads: None,
    };

    if !text.starts_with('{') {
        return Ok(legacy(text));
    }

    let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(&text)
    else {
        return Ok(legacy(text));
    };

    let Some(v_num) = map.get("v").and_then(|v| v.as_u64()) else {
        return Ok(legacy(text));
    };
    let Some(msg_text) = map.get("text").and_then(|v| v.as_str()) else {
        return Ok(legacy(text));
    };

    let v = u32::try_from(v_num)
        .map_err(|_| E2eeError::UnsupportedPayloadVersion(u32::MAX))?;
    if v > PAYLOAD_VERSION {
        return Err(E2eeError::UnsupportedPayloadVersion(v));
    }

    let sent_at = map
        .get("sentAt")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let client_id = map
        .get("clientId")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_string();
    let reply_to = map
        .get("replyTo")
        .and_then(|v| v.as_str())
        .map(ToString::to_string);
    let attachments = map
        .get("attachments")
        .filter(|v| v.is_array())
        .and_then(|v| serde_json::from_value::<Vec<SealedAttachmentRef>>(v.clone()).ok());
    let heads = map
        .get("heads")
        .filter(|v| v.is_array())
        .and_then(|v| serde_json::from_value::<Vec<GossipedHead>>(v.clone()).ok());

    Ok(MessagePayload {
        v,
        text: msg_text.to_string(),
        sent_at,
        client_id,
        reply_to,
        attachments,
        heads,
    })
}

pub fn message_aad(ctx: &MessageContext) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::MESSAGE_KEY),
        Field::Str(&ctx.channel_id),
        Field::U64(ctx.epoch),
        Field::Str(&ctx.sender_device_id),
        Field::Str(&ctx.sender_user_id),
        Field::U64(ctx.seq),
    ])
}

pub fn message_key_info(sender_device_id: &str, seq: u64) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::MESSAGE_KEY),
        Field::Str(sender_device_id),
        Field::U64(seq),
    ])
}

pub fn derive_message_key_bytes(
    conversation_key: &ConversationKey,
    sender_device_id: &str,
    seq: u64,
) -> Zeroizing<[u8; 32]> {
    let info = message_key_info(sender_device_id, seq);
    let hk = Hkdf::<Sha256>::new(Some(&[]), conversation_key.as_bytes());
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(&info, okm.as_mut())
        .expect("32 bytes is valid HKDF-SHA256 output length");
    okm
}

pub fn message_signature_payload(
    ctx: &MessageContext,
    ciphertext: &[u8],
    nonce: &[u8],
    aad: &[u8],
) -> Vec<u8> {
    let mut hasher = Sha256::new();
    hasher.update(ciphertext);
    hasher.update(nonce);
    hasher.update(aad);
    let digest: [u8; 32] = hasher.finalize().into();

    encode_fields(&[
        Field::Str(domain::MESSAGE_SIG),
        Field::Str(&ctx.channel_id),
        Field::U64(ctx.epoch),
        Field::Str(&ctx.sender_device_id),
        Field::Str(&ctx.sender_user_id),
        Field::U64(ctx.seq),
        Field::Bytes(&digest),
    ])
}

pub fn encode_envelope(envelope: &MessageEnvelope) -> Result<Vec<u8>> {
    if envelope.version != E2EE_VERSION {
        return Err(E2eeError::UnsupportedEnvelopeVersion(envelope.version));
    }
    let body = encode_fields(&[
        Field::U64(envelope.epoch),
        Field::U64(envelope.seq),
        Field::Str(&envelope.sender_device_id),
        Field::Str(&envelope.sender_user_id),
        Field::Bytes(&envelope.signature),
        Field::Bytes(&envelope.ciphertext),
    ]);
    let mut out = Vec::with_capacity(5 + body.len());
    out.extend_from_slice(ENVELOPE_MAGIC);
    out.push(envelope.version);
    out.extend_from_slice(&body);
    Ok(out)
}

pub fn decode_envelope(bytes: &[u8]) -> Result<MessageEnvelope> {
    if bytes.len() < 5 || &bytes[0..4] != ENVELOPE_MAGIC {
        return Err(E2eeError::InvalidEnvelope("not a message envelope".into()));
    }
    let version = bytes[4];
    if version != E2EE_VERSION {
        return Err(E2eeError::UnsupportedEnvelopeVersion(version));
    }

    let mut at = 5usize;
    let next_slice = |cursor: &mut usize| -> Result<&[u8]> {
        if *cursor + 4 > bytes.len() {
            return Err(E2eeError::InvalidEnvelope("truncated envelope".into()));
        }
        let len = u32::from_be_bytes([
            bytes[*cursor],
            bytes[*cursor + 1],
            bytes[*cursor + 2],
            bytes[*cursor + 3],
        ]) as usize;
        *cursor += 4;
        if *cursor + len > bytes.len() {
            return Err(E2eeError::InvalidEnvelope("truncated envelope".into()));
        }
        let slice = &bytes[*cursor..*cursor + len];
        *cursor += len;
        Ok(slice)
    };

    let next_u64 = |cursor: &mut usize| -> Result<u64> {
        let raw = next_slice(cursor)?;
        if raw.len() != 8 {
            return Err(E2eeError::InvalidEnvelope(
                "malformed integer in envelope".into(),
            ));
        }
        Ok(u64::from_be_bytes(raw.try_into().expect("8 bytes")))
    };

    let epoch = next_u64(&mut at)?;
    let seq = next_u64(&mut at)?;
    let sender_device_id = String::from_utf8(next_slice(&mut at)?.to_vec())?;
    let sender_user_id = String::from_utf8(next_slice(&mut at)?.to_vec())?;
    let signature = next_slice(&mut at)?.to_vec();
    let ciphertext = next_slice(&mut at)?.to_vec();

    if at != bytes.len() {
        return Err(E2eeError::InvalidEnvelope(
            "trailing bytes in envelope".into(),
        ));
    }

    Ok(MessageEnvelope {
        version,
        epoch,
        seq,
        sender_device_id,
        sender_user_id,
        ciphertext,
        signature,
    })
}

pub fn seal_message(
    conversation_key: &ConversationKey,
    ctx: &MessageContext,
    plaintext: &[u8],
    signing_key: &SigningKey,
) -> Result<MessageEnvelope> {
    let mk = derive_message_key_bytes(conversation_key, &ctx.sender_device_id, ctx.seq);
    let aad = message_aad(ctx);
    let cipher = Aes256Gcm::new_from_slice(mk.as_ref())
        .map_err(|_| E2eeError::Crypto("invalid message key length".into()))?;
    let nonce_ga = Nonce::from(MESSAGE_NONCE);
    let ciphertext = cipher
        .encrypt(
            &nonce_ga,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM message encryption failed".into()))?;

    let sig_payload = message_signature_payload(ctx, &ciphertext, &MESSAGE_NONCE, &aad);
    let signature = sign_raw(signing_key, &sig_payload).to_vec();

    Ok(MessageEnvelope {
        version: E2EE_VERSION,
        epoch: ctx.epoch,
        seq: ctx.seq,
        sender_device_id: ctx.sender_device_id.clone(),
        sender_user_id: ctx.sender_user_id.clone(),
        ciphertext,
        signature,
    })
}

pub fn open_message(
    conversation_key: &ConversationKey,
    channel_id: &str,
    envelope: &MessageEnvelope,
    sender_ik_sig_spki: &[u8],
) -> Result<Vec<u8>> {
    if envelope.version != E2EE_VERSION {
        return Err(E2eeError::UnsupportedEnvelopeVersion(envelope.version));
    }
    let ctx = MessageContext {
        channel_id: channel_id.to_string(),
        epoch: envelope.epoch,
        sender_device_id: envelope.sender_device_id.clone(),
        sender_user_id: envelope.sender_user_id.clone(),
        seq: envelope.seq,
    };
    let aad = message_aad(&ctx);
    let sig_payload = message_signature_payload(&ctx, &envelope.ciphertext, &MESSAGE_NONCE, &aad);
    if !verify_signature(sender_ik_sig_spki, &sig_payload, &envelope.signature) {
        return Err(E2eeError::InvalidSignature);
    }

    let mk = derive_message_key_bytes(conversation_key, &envelope.sender_device_id, envelope.seq);
    let cipher = Aes256Gcm::new_from_slice(mk.as_ref())
        .map_err(|_| E2eeError::Crypto("invalid message key length".into()))?;
    let nonce_ga = Nonce::from(MESSAGE_NONCE);
    cipher
        .decrypt(
            &nonce_ga,
            Payload {
                msg: &envelope.ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM message decryption failed".into()))
}

pub fn seal_message_payload(
    conversation_key: &ConversationKey,
    ctx: &MessageContext,
    payload: &MessagePayload,
    signing_key: &SigningKey,
) -> Result<String> {
    let plaintext = encode_message_payload(payload)?;
    let envelope = seal_message(conversation_key, ctx, &plaintext, signing_key)?;
    Ok(to_base64(&encode_envelope(&envelope)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::epoch::generate_conversation_key;
    use crate::identity::DeviceIdentity;
    use crate::{random_bytes, to_hex};

    fn sample_ctx() -> MessageContext {
        MessageContext {
            channel_id: "chan1".into(),
            epoch: 3,
            sender_device_id: "devA".into(),
            sender_user_id: "userA".into(),
            seq: 7,
        }
    }

    #[test]
    fn pinned_message_key_vector_matches_ts_and_android() {
        let mut raw = [0u8; 32];
        for (i, b) in raw.iter_mut().enumerate() {
            *b = i as u8;
        }
        let ck = ConversationKey::from_bytes(raw);
        let mk7 = derive_message_key_bytes(&ck, "device-1", 7);
        assert_eq!(
            to_hex(mk7.as_ref()),
            "1774769631917b635b4cf1e539494c4e995e9c8e6dd104957494366dddf0571e"
        );
        let mk8 = derive_message_key_bytes(&ck, "device-1", 8);
        assert_ne!(mk7.as_ref(), mk8.as_ref());
    }

    #[test]
    fn envelope_round_trip_and_rejection() {
        let env = MessageEnvelope {
            version: E2EE_VERSION,
            epoch: 42,
            seq: 9,
            sender_device_id: "device-1".into(),
            sender_user_id: "user-1".into(),
            ciphertext: random_bytes(64),
            signature: random_bytes(64),
        };
        let encoded = encode_envelope(&env).unwrap();
        assert_eq!(&encoded[0..4], b"OCE1");
        assert_eq!(decode_envelope(&encoded).unwrap(), env);

        // trailing bytes rejected
        let mut padded = encoded.clone();
        padded.push(0);
        assert!(decode_envelope(&padded).is_err());

        // unsupported version rejected
        let mut bad_ver = encoded;
        bad_ver[4] = 99;
        assert!(matches!(
            decode_envelope(&bad_ver),
            Err(E2eeError::UnsupportedEnvelopeVersion(99))
        ));

        // garbage rejected
        assert!(decode_envelope(&[1, 2, 3]).is_err());
    }

    #[test]
    fn seal_open_round_trip_and_tamper_checks() {
        let ck = generate_conversation_key();
        let sender = DeviceIdentity::generate().unwrap();
        let impostor = DeviceIdentity::generate().unwrap();
        let ctx = sample_ctx();

        let env = seal_message(&ck, &ctx, b"hello world", sender.signing_key()).unwrap();
        assert_eq!(env.signature.len(), 64);

        let opened = open_message(&ck, &ctx.channel_id, &env, sender.ik_sig_pub_spki()).unwrap();
        assert_eq!(opened, b"hello world");

        // wrong channel
        assert!(open_message(&ck, "other-channel", &env, sender.ik_sig_pub_spki()).is_err());

        let mut bad_epoch = env.clone();
        bad_epoch.epoch = 4;
        assert!(open_message(&ck, &ctx.channel_id, &bad_epoch, sender.ik_sig_pub_spki()).is_err());

        let mut bad_seq = env.clone();
        bad_seq.seq = 8;
        assert!(open_message(&ck, &ctx.channel_id, &bad_seq, sender.ik_sig_pub_spki()).is_err());

        let forged = seal_message(&ck, &ctx, b"hi", impostor.signing_key()).unwrap();
        assert!(matches!(
            open_message(&ck, &ctx.channel_id, &forged, sender.ik_sig_pub_spki()),
            Err(E2eeError::InvalidSignature)
        ));
    }

    #[test]
    fn payload_json_and_legacy_fallback() {
        let mut payload = MessagePayload::new("hello", "2026-07-26T10:00:00.000Z", "local-1");
        payload.reply_to = Some("msg-9".into());
        payload.heads = Some(vec![GossipedHead {
            user_id: "u".into(),
            seq: 2,
            entry_hash: "aGVhZA==".into(),
        }]);
        let decoded = decode_message_payload(&encode_message_payload(&payload).unwrap()).unwrap();
        assert_eq!(decoded, payload);

        let legacy = decode_message_payload(b"just text").unwrap();
        assert_eq!(legacy.text, "just text");
        assert_eq!(legacy.client_id, "");

        let broken = decode_message_payload(b"{not json").unwrap();
        assert_eq!(broken.text, "{not json");

        // newer version rejected
        assert!(matches!(
            decode_message_payload(br#"{"v":99,"text":"hi"}"#),
            Err(E2eeError::UnsupportedPayloadVersion(99))
        ));
    }
}