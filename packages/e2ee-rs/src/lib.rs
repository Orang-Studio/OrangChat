pub mod attachment;
pub mod epoch;
pub mod identity;
pub mod log;
pub mod message;
pub mod storage;
pub mod thumbhash;

use aes_gcm::aead::Generate;
use base64::Engine;
use rand::rngs::SysRng;
use rand_core::{Rng, UnwrapErr};
use subtle::ConstantTimeEq;
use thiserror::Error;

pub const E2EE_VERSION: u8 = 1;

pub const PAYLOAD_VERSION: u32 = 1;

pub const ENVELOPE_MAGIC: &[u8; 4] = b"OCE1";

pub const MESSAGE_NONCE: [u8; 12] = [0u8; 12];

pub const WRAP_NONCE_BYTES: usize = 12;

pub const CONVERSATION_KEY_BYTES: usize = 32;

pub const PAIR_SECRET_BYTES: usize = 32;

pub const EPOCH_MAX_MESSAGES: u64 = 10_000;

pub const SAFETY_NUMBER_DIGITS: usize = 60;

pub mod domain {
    pub const CK_WRAP: &str = "orangchat/ck-wrap/v1";
    pub const MESSAGE_KEY: &str = "orangchat/msg/v1";
    pub const MESSAGE_SIG: &str = "orangchat/msg-sig/v1";
    pub const DEVICE_BUNDLE: &str = "orangchat/device-bundle/v1";
    pub const GENESIS: &str = "orangchat/genesis/v1";
    pub const ADD_DEVICE: &str = "orangchat/add-device/v1";
    pub const REVOKE: &str = "orangchat/revoke/v1";
    pub const ERASE_KEYS: &str = "orangchat/erase-keys/v1";
    pub const LOG_ENTRY: &str = "orangchat/device-log/v1";
    pub const SAFETY_NUMBER: &str = "orangchat/safety-number/v1";
    pub const GROUP_SAFETY_NUMBER: &str = "orangchat/group-safety-number/v1";
    pub const PAIR_SAS: &str = "orangchat/pair-sas/v1";
    pub const TRANSFER_BUNDLE: &str = "orangchat/transfer-bundle/v1";
    pub const ATTACHMENT: &str = "orangchat/attachment/v1";
    pub const STORAGE_KEY: &str = "orangchat/storage-key/v1";
    pub const VAULT: &str = "orangchat/vault/v1";
}

#[derive(Debug, Error)]
pub enum E2eeError {
    #[error("invalid key material: {0}")]
    InvalidKey(String),

    #[error("invalid length for {field}: expected {expected}, got {actual}")]
    InvalidLength {
        field: &'static str,
        expected: usize,
        actual: usize,
    },

    #[error("base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("hex decode error: {0}")]
    Hex(#[from] hex::FromHexError),

    #[error("utf-8 decode error: {0}")]
    Utf8(#[from] std::string::FromUtf8Error),

    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("crypto error: {0}")]
    Crypto(String),

    #[error("message signature does not verify")]
    InvalidSignature,

    #[error("malformed message envelope: {0}")]
    InvalidEnvelope(String),

    #[error("unsupported envelope version {0}")]
    UnsupportedEnvelopeVersion(u8),

    #[error("this message needs a newer version of OrangChat (payload v{0})")]
    UnsupportedPayloadVersion(u32),

    #[error("malformed QR code: {0}")]
    InvalidQr(String),

    #[error("identity verification failed: {0}")]
    Identity(#[from] log::IdentityProblem),

    #[error("storage error: {0}")]
    Storage(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, E2eeError>;

#[derive(Debug, Clone, Copy)]
pub enum Field<'a> {
    Bytes(&'a [u8]),
    Str(&'a str),
    U64(u64),
}

impl<'a> From<&'a [u8]> for Field<'a> {
    fn from(value: &'a [u8]) -> Self {
        Self::Bytes(value)
    }
}

impl<'a, const N: usize> From<&'a [u8; N]> for Field<'a> {
    fn from(value: &'a [u8; N]) -> Self {
        Self::Bytes(value.as_slice())
    }
}

impl<'a> From<&'a Vec<u8>> for Field<'a> {
    fn from(value: &'a Vec<u8>) -> Self {
        Self::Bytes(value.as_slice())
    }
}

impl<'a> From<&'a str> for Field<'a> {
    fn from(value: &'a str) -> Self {
        Self::Str(value)
    }
}

impl<'a> From<&'a String> for Field<'a> {
    fn from(value: &'a String) -> Self {
        Self::Str(value.as_str())
    }
}

impl From<u64> for Field<'_> {
    fn from(value: u64) -> Self {
        Self::U64(value)
    }
}

impl From<u32> for Field<'_> {
    fn from(value: u32) -> Self {
        Self::U64(u64::from(value))
    }
}

pub fn encode_fields(fields: &[Field<'_>]) -> Vec<u8> {
    let total_len: usize = fields
        .iter()
        .map(|f| {
            4 + match f {
                Field::Bytes(b) => b.len(),
                Field::Str(s) => s.len(),
                Field::U64(_) => 8,
            }
        })
        .sum();
    let mut out = Vec::with_capacity(total_len);
    for field in fields {
        match field {
            Field::Bytes(bytes) => {
                let len = u32::try_from(bytes.len()).expect("e2ee field exceeds u32::MAX bytes");
                out.extend_from_slice(&len.to_be_bytes());
                out.extend_from_slice(bytes);
            }
            Field::Str(s) => {
                let bytes = s.as_bytes();
                let len = u32::try_from(bytes.len()).expect("e2ee field exceeds u32::MAX bytes");
                out.extend_from_slice(&len.to_be_bytes());
                out.extend_from_slice(bytes);
            }
            Field::U64(n) => {
                out.extend_from_slice(&8u32.to_be_bytes());
                out.extend_from_slice(&n.to_be_bytes());
            }
        }
    }
    out
}

pub fn bytes_equal(a: &[u8], b: &[u8]) -> bool {
    a.ct_eq(b).into()
}

pub fn to_base64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

pub fn from_base64(value: &str) -> Result<Vec<u8>> {
    Ok(base64::engine::general_purpose::STANDARD.decode(value)?)
}

pub fn to_hex(bytes: &[u8]) -> String {
    hex::encode(bytes)
}

pub(crate) fn os_rng() -> UnwrapErr<SysRng> {
    UnwrapErr(SysRng)
}

pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut out = vec![0u8; len];
    os_rng().fill_bytes(&mut out);
    out
}

pub fn random_array<const N: usize>() -> [u8; N] {
    <[u8; N]>::generate_from_rng(&mut os_rng())
}

pub use attachment::{open_attachment_ref, open_file, seal_file, SealedFile};
pub use epoch::{
    generate_conversation_key, generate_epoch_id, open_vault, seal_vault, unwrap_conversation_key,
    wrap_conversation_key, ConversationKey, WrappedKey, WrappedKeyWire,
};
pub use identity::{
    device_fingerprint, genesis_commitment, group_safety_number, normalize_safety_number, pair_sas,
    safety_number, safety_numbers_match, transfer_bundle_key, verify_signature, DeviceBundle,
    DeviceIdentity,
};
pub use log::{
    check_against_pin, check_gossiped_head, log_entry_hash, log_signature_bytes, verify_identity,
    verify_log_chain, DeviceLogKind, DeviceRecord, GossipVerdict, GossipedHead, IdentityProblem,
    LogChainEntry, LogChainProblem, LogHead, LogRecord, PinAlertKind, VerifiedIdentity,
};
pub use message::{
    decode_envelope, decode_message_payload, derive_message_key_bytes, encode_envelope,
    encode_message_payload, open_message, seal_message, seal_message_payload,
    MessageContext, MessageEnvelope, MessagePayload, SealedAttachmentRef, SealedThumbRef,
};
pub use storage::{
    FileKeyStore, KeyProtection, KeyStore, MemorySecretProvider, PinnedPeer, SecretProvider,
};
pub use thumbhash::{
    rgba_to_thumb_hash, thumb_hash_to_approximate_aspect_ratio, thumb_hash_to_rgba,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn canonical_encoding_matches_ts_vectors() {
        assert_eq!(
            to_hex(&encode_fields(&[Field::Str("hi"), Field::Bytes(&[])])),
            "00000002686900000000"
        );
        assert_ne!(
            encode_fields(&[Field::Str("ab"), Field::Str("c")]),
            encode_fields(&[Field::Str("a"), Field::Str("bc")])
        );
        assert_eq!(
            to_hex(&encode_fields(&[Field::U64(1)])),
            "000000080000000000000001"
        );
    }

    #[test]
    fn base64_round_trip() {
        let data = random_bytes(257);
        let decoded = from_base64(&to_base64(&data)).unwrap();
        assert!(bytes_equal(&data, &decoded));
    }
}