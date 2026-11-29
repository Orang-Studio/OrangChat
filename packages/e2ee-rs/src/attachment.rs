use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use zeroize::Zeroizing;
use crate::message::SealedAttachmentRef;
use crate::{domain, encode_fields, from_base64, random_array, to_base64, to_hex, E2eeError, Field, Result, WRAP_NONCE_BYTES,};

#[derive(Clone)]
pub struct SealedFile {
    pub file_id: String,
    pub key: Zeroizing<[u8; 32]>,
    pub nonce: [u8; WRAP_NONCE_BYTES],
    pub bytes: Vec<u8>,
}

impl std::fmt::Debug for SealedFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SealedFile")
            .field("file_id", &self.file_id)
            .field("ciphertext_len", &self.bytes.len())
            .finish_non_exhaustive()
    }
}

impl SealedFile {
    pub fn to_attachment_ref(
        &self,
        attachment_id: impl Into<String>,
        filename: impl Into<String>,
        content_type: impl Into<String>,
        plaintext_size: u64,
    ) -> SealedAttachmentRef {
        SealedAttachmentRef {
            file_id: self.file_id.clone(),
            attachment_id: attachment_id.into(),
            key: to_base64(self.key.as_ref()),
            nonce: to_base64(&self.nonce),
            filename: filename.into(),
            content_type: content_type.into(),
            size: plaintext_size,
            duration: None,
            width: None,
            height: None,
            spoiler: None,
            blur: None,
            thumbhash: None,
            thumb: None,
        }
    }

}

pub fn attachment_aad(file_id: &str) -> Vec<u8> {
    encode_fields(&[Field::Str(domain::ATTACHMENT), Field::Str(file_id)])
}

pub fn seal_file(plaintext: &[u8]) -> Result<SealedFile> {
    let file_id = to_hex(&random_array::<16>());
    let key = random_array::<32>();
    let nonce = random_array::<WRAP_NONCE_BYTES>();
    seal_file_with(file_id, key, nonce, plaintext)
}

pub fn seal_file_with(
    file_id: String,
    key: [u8; 32],
    nonce: [u8; WRAP_NONCE_BYTES],
    plaintext: &[u8],
) -> Result<SealedFile> {
    let aad = attachment_aad(&file_id);
    let cipher = Aes256Gcm::new_from_slice(&key)
        .map_err(|_| E2eeError::Crypto("invalid AES-256 key length".into()))?;
    let nonce_ga = Nonce::from(nonce);
    let bytes = cipher
        .encrypt(
            &nonce_ga,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM attachment encryption failed".into()))?;
    Ok(SealedFile {
        file_id,
        key: Zeroizing::new(key),
        nonce,
        bytes,
    })
}

pub fn open_file(
    raw_key: &[u8],
    nonce: &[u8],
    file_id: &str,
    ciphertext: &[u8],
) -> Result<Vec<u8>> {
    if raw_key.len() != 32 {
        return Err(E2eeError::InvalidLength {
            field: "attachment_key",
            expected: 32,
            actual: raw_key.len(),
        });
    }
    if nonce.len() != WRAP_NONCE_BYTES {
        return Err(E2eeError::InvalidLength {
            field: "attachment_nonce",
            expected: WRAP_NONCE_BYTES,
            actual: nonce.len(),
        });
    }
    let nonce_arr: [u8; WRAP_NONCE_BYTES] = nonce.try_into().map_err(|_| {
        E2eeError::InvalidLength {
            field: "attachment_nonce",
            expected: WRAP_NONCE_BYTES,
            actual: nonce.len(),
        }
    })?;
    let aad = attachment_aad(file_id);
    let cipher = Aes256Gcm::new_from_slice(raw_key)
        .map_err(|_| E2eeError::Crypto("invalid AES-256 key length".into()))?;
    let nonce_ga = Nonce::from(nonce_arr);
    cipher
        .decrypt(
            &nonce_ga,
            Payload {
                msg: ciphertext,
                aad: &aad,
            },
        )
        .map_err(|_| E2eeError::Crypto("AES-256-GCM attachment decryption failed".into()))
}

pub fn open_attachment_ref(
    attachment_ref: &SealedAttachmentRef,
    ciphertext: &[u8],
) -> Result<Vec<u8>> {
    let key = Zeroizing::new(from_base64(&attachment_ref.key)?);
    let nonce = from_base64(&attachment_ref.nonce)?;
    open_file(&key, &nonce, &attachment_ref.file_id, ciphertext)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random_bytes;

    #[test]
    fn seal_and_open_attachment_round_trip() {
        let plaintext = random_bytes(1024);
        let sealed = seal_file(&plaintext).unwrap();
        assert_eq!(sealed.file_id.len(), 32);

        let opened = open_file(
            sealed.key.as_ref(),
            &sealed.nonce,
            &sealed.file_id,
            &sealed.bytes,
        )
        .unwrap();
        assert_eq!(opened, plaintext);

        assert!(open_file(
            sealed.key.as_ref(),
            &sealed.nonce,
            "different-file",
            &sealed.bytes
        )
        .is_err());

        let att_ref = sealed.to_attachment_ref("att-1", "photo.png", "image/png", 1024);
        assert_eq!(open_attachment_ref(&att_ref, &sealed.bytes).unwrap(), plaintext);
    }

    #[test]
    fn fresh_key_nonce_and_id_per_file() {
        let a = seal_file(b"same").unwrap();
        let b = seal_file(b"same").unwrap();
        assert_ne!(a.file_id, b.file_id);
        assert_ne!(a.key.as_ref(), b.key.as_ref());
        assert_ne!(a.nonce, b.nonce);
    }
}