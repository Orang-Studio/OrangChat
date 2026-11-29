use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use hkdf::Hkdf;
use p256::ecdh::EphemeralSecret;
use p256::elliptic_curve::Generate;
use p256::pkcs8::EncodePublicKey;
use p256::SecretKey;
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};
use crate::identity::parse_agreement_public_key;
use crate::{
    domain, encode_fields, from_base64, os_rng, random_array, to_hex, E2eeError, Field, Result,
    CONVERSATION_KEY_BYTES, WRAP_NONCE_BYTES,
};

#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct ConversationKey([u8; CONVERSATION_KEY_BYTES]);

impl std::fmt::Debug for ConversationKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ConversationKey([REDACTED])")
    }
}

impl ConversationKey {
    pub fn generate() -> Self {
        Self(random_array::<CONVERSATION_KEY_BYTES>())
    }

    pub fn from_bytes(bytes: [u8; CONVERSATION_KEY_BYTES]) -> Self {
        Self(bytes)
    }

    pub fn from_slice(bytes: &[u8]) -> Result<Self> {
        if bytes.len() != CONVERSATION_KEY_BYTES {
            return Err(E2eeError::InvalidLength {
                field: "conversation_key",
                expected: CONVERSATION_KEY_BYTES,
                actual: bytes.len(),
            });
        }
        let mut arr = [0u8; CONVERSATION_KEY_BYTES];
        arr.copy_from_slice(bytes);
        Ok(Self(arr))
    }

    pub fn as_bytes(&self) -> &[u8; CONVERSATION_KEY_BYTES] {
        &self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WrappedKey {
    pub ephemeral_pub: Vec<u8>,
    pub wrap_nonce: [u8; WRAP_NONCE_BYTES],
    pub wrapped: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WrappedKeyWire {
    pub device_id: String,
    pub ephemeral_pub: String,
    pub wrap_nonce: String,
    pub wrapped: String,
}

impl WrappedKey {
    pub fn from_wire(ephemeral_pub_b64: &str, wrap_nonce_b64: &str, wrapped_b64: &str) -> Result<Self> {
        let ephemeral_pub = from_base64(ephemeral_pub_b64)?;
        let nonce_vec = from_base64(wrap_nonce_b64)?;
        if nonce_vec.len() != WRAP_NONCE_BYTES {
            return Err(E2eeError::InvalidLength {
                field: "wrap_nonce",
                expected: WRAP_NONCE_BYTES,
                actual: nonce_vec.len(),
            });
        }
        let mut wrap_nonce = [0u8; WRAP_NONCE_BYTES];
        wrap_nonce.copy_from_slice(&nonce_vec);
        let wrapped = from_base64(wrapped_b64)?;
        Ok(Self {
            ephemeral_pub,
            wrap_nonce,
            wrapped,
        })
    }
}

pub fn generate_conversation_key() -> ConversationKey {
    ConversationKey::generate()
}

pub fn generate_epoch_id() -> String {
    to_hex(&random_array::<16>())
}

pub fn wrap_aad(epoch_id: &str, device_id: &str) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::CK_WRAP),
        Field::Str(epoch_id),
        Field::Str(device_id),
    ])
}

pub fn derive_wrap_key(shared_secret: &[u8], epoch_id: &str) -> Zeroizing<[u8; 32]> {
    let hk = Hkdf::<Sha256>::new(Some(epoch_id.as_bytes()), shared_secret);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(domain::CK_WRAP.as_bytes(), okm.as_mut())
        .expect("32 bytes is valid HKDF-SHA256 output length");
    okm
}

pub fn wrap_conversation_key(
    conversation_key: &ConversationKey,
    epoch_id: &str,
    device_id: &str,
    recipient_ik_dh_spki: &[u8],
) -> Result<WrappedKey> {
    let recipient_pub = parse_agreement_public_key(recipient_ik_dh_spki)?;
    let ephemeral = EphemeralSecret::generate_from_rng(&mut os_rng());
    let ephemeral_pub = ephemeral
        .public_key()
        .to_public_key_der()
        .map_err(|e| E2eeError::InvalidKey(format!("encode ephemeral SPKI: {e}")))?
        .as_bytes()
        .to_vec();
    let shared = ephemeral.diffie_hellman(&recipient_pub);
    let wrap_key = derive_wrap_key(shared.raw_secret_bytes(), epoch_id);

    let wrap_nonce = random_array::<WRAP_NONCE_BYTES>();
    let aad = wrap_aad(epoch_id, device_id);
    let cipher = Aes256Gcm::new_from_slice(wrap_key.as_ref())
        .map_err(|_| E2eeError::Crypto("invalid wrap key length".into()))?;
    let nonce_ga = Nonce::from(wrap_nonce);
    let wrapped = cipher
        .encrypt(
            &nonce_ga,
            Payload {
                msg: conversation_key.as_bytes(),
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM wrap encryption failed".into()))?;

    Ok(WrappedKey {
        ephemeral_pub,
        wrap_nonce,
        wrapped,
    })
}

pub fn unwrap_conversation_key(
    our_ik_dh_priv: &SecretKey,
    epoch_id: &str,
    device_id: &str,
    envelope: &WrappedKey,
) -> Result<ConversationKey> {
    let ephemeral_pub = parse_agreement_public_key(&envelope.ephemeral_pub)?;
    let shared =
        p256::ecdh::diffie_hellman(our_ik_dh_priv.to_nonzero_scalar(), ephemeral_pub.as_affine());
    let wrap_key = derive_wrap_key(shared.raw_secret_bytes(), epoch_id);

    let aad = wrap_aad(epoch_id, device_id);
    let cipher = Aes256Gcm::new_from_slice(wrap_key.as_ref())
        .map_err(|_| E2eeError::Crypto("invalid wrap key length".into()))?;
    let nonce_ga = Nonce::from(envelope.wrap_nonce);
    let plaintext = Zeroizing::new(
        cipher
            .decrypt(
                &nonce_ga,
                Payload {
                    msg: &envelope.wrapped,
                    aad: &aad,
                },
            )
            .map_err(|_| E2eeError::Crypto("AES-256-GCM unwrap decryption failed".into()))?,
    );
    ConversationKey::from_slice(&plaintext)
}

pub fn seal_vault(
    storage_key: &[u8; 32],
    key_id: &str,
    name: &str,
    plaintext: &[u8],
) -> Result<Vec<u8>> {
    let nonce = random_array::<WRAP_NONCE_BYTES>();
    let aad = encode_fields(&[Field::Str(domain::VAULT), Field::Str(key_id), Field::Str(name)]);
    let cipher = Aes256Gcm::new_from_slice(storage_key)
        .map_err(|_| E2eeError::Crypto("invalid storage key length".into()))?;
    let nonce_ga = Nonce::from(nonce);
    let ciphertext = cipher
        .encrypt(
            &nonce_ga,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM vault seal failed".into()))?;
    let mut out = Vec::with_capacity(WRAP_NONCE_BYTES + ciphertext.len());
    out.extend_from_slice(&nonce);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

pub fn open_vault(
    storage_key: &[u8; 32],
    key_id: &str,
    name: &str,
    sealed: &[u8],
) -> Result<Vec<u8>> {
    if sealed.len() < WRAP_NONCE_BYTES + 16 {
        return Err(E2eeError::Crypto("vault blob is too short".into()));
    }
    let (nonce, ciphertext) = sealed.split_at(WRAP_NONCE_BYTES);
    let nonce_arr: [u8; WRAP_NONCE_BYTES] = nonce.try_into().expect("12 bytes");
    let aad = encode_fields(&[Field::Str(domain::VAULT), Field::Str(key_id), Field::Str(name)]);
    let cipher = Aes256Gcm::new_from_slice(storage_key)
        .map_err(|_| E2eeError::Crypto("invalid storage key length".into()))?;
    let nonce_ga = Nonce::from(nonce_arr);
    cipher
        .decrypt(
            &nonce_ga,
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM vault open failed".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::DeviceIdentity;

    #[test]
    fn conversation_key_wrap_unwrap_and_aad_binding() {
        let ck = generate_conversation_key();
        let recipient = DeviceIdentity::generate().unwrap();
        let epoch_id = generate_epoch_id();
        assert_eq!(epoch_id.len(), 32);

        let wrapped =
            wrap_conversation_key(&ck, &epoch_id, "device-1", recipient.ik_dh_pub_spki()).unwrap();
        let unwrapped =
            unwrap_conversation_key(recipient.agreement_key(), &epoch_id, "device-1", &wrapped)
                .unwrap();
        assert_eq!(unwrapped.as_bytes(), ck.as_bytes());

        assert!(unwrap_conversation_key(
            recipient.agreement_key(),
            &epoch_id,
            "device-2",
            &wrapped
        )
        .is_err());
        assert!(unwrap_conversation_key(
            recipient.agreement_key(),
            "different-epoch",
            "device-1",
            &wrapped
        )
        .is_err());

        let wrapped2 =
            wrap_conversation_key(&ck, &epoch_id, "device-1", recipient.ik_dh_pub_spki()).unwrap();
        assert_ne!(wrapped.ephemeral_pub, wrapped2.ephemeral_pub);
        assert_ne!(wrapped.wrap_nonce, wrapped2.wrap_nonce);
    }

    #[test]
    fn vault_seal_open_binds_key_id_and_name() {
        let key = random_array::<32>();
        let sealed = seal_vault(&key, "k1", "favorite-gifs", b"hi").unwrap();
        assert_eq!(open_vault(&key, "k1", "favorite-gifs", &sealed).unwrap(), b"hi");
        assert!(open_vault(&key, "k1", "drafts", &sealed).is_err());
        assert!(open_vault(&key, "k2", "favorite-gifs", &sealed).is_err());
    }
}