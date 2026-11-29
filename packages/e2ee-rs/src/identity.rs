use hkdf::Hkdf;
use p256::ecdsa::signature::{Signer, Verifier};
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use p256::elliptic_curve::Generate;
use p256::pkcs8::{DecodePrivateKey, DecodePublicKey, EncodePrivateKey, EncodePublicKey};
use p256::{PublicKey, SecretKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256, Sha512};
use zeroize::Zeroizing;

use crate::log::{log_entry_hash, log_signature_bytes};
use crate::{
    domain, encode_fields, from_base64, os_rng, random_array, to_base64, to_hex, E2eeError, Field,
    Result, E2EE_VERSION, SAFETY_NUMBER_DIGITS,
};

#[derive(Debug, Clone, Copy)]
pub struct DeviceBundle<'a> {
    pub user_id: &'a str,
    pub ik_sig_pub: &'a [u8],
    pub ik_dh_pub: &'a [u8],
}

pub struct Pkcs8KeyPair {
    pub ik_sig_pkcs8: Zeroizing<Vec<u8>>,
    pub ik_dh_pkcs8: Zeroizing<Vec<u8>>,
}

pub struct DeviceIdentity {
    ik_sig: SigningKey,
    ik_dh: SecretKey,
    ik_sig_pub_spki: Vec<u8>,
    ik_dh_pub_spki: Vec<u8>,
}

impl std::fmt::Debug for DeviceIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceIdentity")
            .field("fingerprint", &self.fingerprint())
            .field("ik_sig_pub_b64", &self.ik_sig_pub_b64())
            .field("ik_dh_pub_b64", &self.ik_dh_pub_b64())
            .finish_non_exhaustive()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedLogEntry {
    pub payload: Vec<u8>,
    pub prev_hash: Option<[u8; 32]>,
    pub entry_hash: [u8; 32],
    pub signature: [u8; 64],
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEntryWire {
    pub payload: String,
    pub prev_hash: Option<String>,
    pub entry_hash: String,
    pub signature: String,
}

impl DeviceIdentity {
    pub fn generate() -> Result<Self> {
        let ik_sig = SigningKey::generate_from_rng(&mut os_rng());
        let ik_dh = SecretKey::generate_from_rng(&mut os_rng());
        Self::from_keys(ik_sig, ik_dh)
    }

    pub fn from_keys(ik_sig: SigningKey, ik_dh: SecretKey) -> Result<Self> {
        let sig_pub = PublicKey::from(*ik_sig.verifying_key());
        let ik_sig_pub_spki = sig_pub
            .to_public_key_der()
            .map_err(|e| E2eeError::InvalidKey(format!("encode ik_sig SPKI: {e}")))?
            .as_bytes()
            .to_vec();
        let ik_dh_pub_spki = ik_dh
            .public_key()
            .to_public_key_der()
            .map_err(|e| E2eeError::InvalidKey(format!("encode ik_dh SPKI: {e}")))?
            .as_bytes()
            .to_vec();
        Ok(Self {
            ik_sig,
            ik_dh,
            ik_sig_pub_spki,
            ik_dh_pub_spki,
        })
    }

    pub fn from_pkcs8_der(ik_sig_pkcs8: &[u8], ik_dh_pkcs8: &[u8]) -> Result<Self> {
        let sig_secret = SecretKey::from_pkcs8_der(ik_sig_pkcs8)
            .map_err(|e| E2eeError::InvalidKey(format!("decode ik_sig PKCS#8: {e}")))?;
        let ik_sig = SigningKey::from(sig_secret);
        let ik_dh = SecretKey::from_pkcs8_der(ik_dh_pkcs8)
            .map_err(|e| E2eeError::InvalidKey(format!("decode ik_dh PKCS#8: {e}")))?;
        Self::from_keys(ik_sig, ik_dh)
    }

    pub fn to_pkcs8_der(&self) -> Result<Pkcs8KeyPair> {
        let sig_secret = SecretKey::from_slice(&self.ik_sig.to_bytes())
            .map_err(|e| E2eeError::InvalidKey(format!("extract ik_sig secret: {e}")))?;
        let sig_doc = sig_secret
            .to_pkcs8_der()
            .map_err(|e| E2eeError::InvalidKey(format!("encode ik_sig PKCS#8: {e}")))?;
        let dh_doc = self
            .ik_dh
            .to_pkcs8_der()
            .map_err(|e| E2eeError::InvalidKey(format!("encode ik_dh PKCS#8: {e}")))?;
        Ok(Pkcs8KeyPair {
            ik_sig_pkcs8: Zeroizing::new(sig_doc.as_bytes().to_vec()),
            ik_dh_pkcs8: Zeroizing::new(dh_doc.as_bytes().to_vec()),
        })
    }

    pub fn signing_key(&self) -> &SigningKey {
        &self.ik_sig
    }

    pub fn agreement_key(&self) -> &SecretKey {
        &self.ik_dh
    }

    pub fn ik_sig_pub_spki(&self) -> &[u8] {
        &self.ik_sig_pub_spki
    }

    pub fn ik_dh_pub_spki(&self) -> &[u8] {
        &self.ik_dh_pub_spki
    }

    pub fn ik_sig_pub_b64(&self) -> String {
        to_base64(&self.ik_sig_pub_spki)
    }

    pub fn ik_dh_pub_b64(&self) -> String {
        to_base64(&self.ik_dh_pub_spki)
    }

    pub fn bundle<'a>(&'a self, user_id: &'a str) -> DeviceBundle<'a> {
        DeviceBundle {
            user_id,
            ik_sig_pub: &self.ik_sig_pub_spki,
            ik_dh_pub: &self.ik_dh_pub_spki,
        }
    }

    pub fn fingerprint(&self) -> String {
        device_fingerprint(&self.ik_sig_pub_spki, &self.ik_dh_pub_spki)
    }

    pub fn sign(&self, message: &[u8]) -> [u8; 64] {
        sign_raw(&self.ik_sig, message)
    }

    pub fn sign_bundle(&self, user_id: &str) -> [u8; 64] {
        self.sign(&device_bundle_bytes(self.bundle(user_id)))
    }

    pub fn sign_genesis(&self, user_id: &str, identity_generation: &str) -> SignedLogEntry {
        let payload = genesis_statement_bytes(self.bundle(user_id), identity_generation);
        let entry_hash = log_entry_hash(None, &payload);
        let signature = self.sign(&log_signature_bytes(&entry_hash));
        SignedLogEntry {
            payload,
            prev_hash: None,
            entry_hash,
            signature,
        }
    }

    pub fn sign_add_device(
        &self,
        user_id: &str,
        new_ik_sig_pub: &[u8],
        new_ik_dh_pub: &[u8],
        transfer_id: &str,
        prev_hash: [u8; 32],
    ) -> ([u8; 64], SignedLogEntry) {
        let new_bundle = DeviceBundle {
            user_id,
            ik_sig_pub: new_ik_sig_pub,
            ik_dh_pub: new_ik_dh_pub,
        };
        let payload = add_device_statement_bytes(new_bundle, transfer_id);
        let authorization_sig = self.sign(&payload);
        let entry_hash = log_entry_hash(Some(&prev_hash), &payload);
        let signature = self.sign(&log_signature_bytes(&entry_hash));
        (
            authorization_sig,
            SignedLogEntry {
                payload,
                prev_hash: Some(prev_hash),
                entry_hash,
                signature,
            },
        )
    }

    pub fn sign_revoke(
        &self,
        user_id: &str,
        target_device_id: &str,
        revoked_at: &str,
        prev_hash: [u8; 32],
    ) -> SignedLogEntry {
        let payload = revoke_statement_bytes(user_id, target_device_id, revoked_at);
        let entry_hash = log_entry_hash(Some(&prev_hash), &payload);
        let signature = self.sign(&log_signature_bytes(&entry_hash));
        SignedLogEntry {
            payload,
            prev_hash: Some(prev_hash),
            entry_hash,
            signature,
        }
    }

    pub fn diffie_hellman(&self, peer_spki: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
        let peer_pub = parse_agreement_public_key(peer_spki)?;
        let shared =
            p256::ecdh::diffie_hellman(self.ik_dh.to_nonzero_scalar(), peer_pub.as_affine());
        let mut out = Zeroizing::new([0u8; 32]);
        out.copy_from_slice(shared.raw_secret_bytes());
        Ok(out)
    }
}

pub fn generate_identity_generation() -> String {
    to_hex(&random_array::<16>())
}

pub fn sign_raw(signing_key: &SigningKey, message: &[u8]) -> [u8; 64] {
    let sig: Signature = signing_key.sign(message);
    let mut out = [0u8; 64];
    out.copy_from_slice(sig.to_bytes().as_ref());
    out
}

pub fn parse_agreement_public_key(spki: &[u8]) -> Result<PublicKey> {
    PublicKey::from_public_key_der(spki)
        .map_err(|e| E2eeError::InvalidKey(format!("invalid P-256 ECDH SPKI key: {e}")))
}

pub fn verify_signature(spki: &[u8], message: &[u8], signature: &[u8]) -> bool {
    if signature.len() != 64 {
        return false;
    }
    let Ok(key) = VerifyingKey::from_public_key_der(spki) else {
        return false;
    };
    let Ok(sig) = Signature::from_slice(signature) else {
        return false;
    };
    key.verify(message, &sig).is_ok()
}

pub fn device_bundle_bytes(bundle: DeviceBundle<'_>) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::DEVICE_BUNDLE),
        Field::Str(bundle.user_id),
        Field::Bytes(bundle.ik_sig_pub),
        Field::Bytes(bundle.ik_dh_pub),
    ])
}

pub fn genesis_statement_bytes(bundle: DeviceBundle<'_>, identity_generation: &str) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::GENESIS),
        Field::Str(bundle.user_id),
        Field::Bytes(bundle.ik_sig_pub),
        Field::Bytes(bundle.ik_dh_pub),
        Field::Str(identity_generation),
    ])
}

pub fn genesis_commitment(bundle: DeviceBundle<'_>, identity_generation: &str) -> [u8; 32] {
    Sha256::digest(genesis_statement_bytes(bundle, identity_generation)).into()
}

pub fn add_device_statement_bytes(bundle: DeviceBundle<'_>, transfer_id: &str) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::ADD_DEVICE),
        Field::Str(bundle.user_id),
        Field::Bytes(bundle.ik_sig_pub),
        Field::Bytes(bundle.ik_dh_pub),
        Field::Str(transfer_id),
    ])
}

pub fn revoke_statement_bytes(user_id: &str, device_id: &str, revoked_at: &str) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::REVOKE),
        Field::Str(user_id),
        Field::Str(device_id),
        Field::Str(revoked_at),
    ])
}

pub fn erase_keys_statement_bytes(user_id: &str, device_id: &str, issued_at: &str) -> Vec<u8> {
    encode_fields(&[
        Field::Str(domain::ERASE_KEYS),
        Field::Str(user_id),
        Field::Str(device_id),
        Field::Str(issued_at),
    ])
}

pub fn device_fingerprint(ik_sig_pub: &[u8], ik_dh_pub: &[u8]) -> String {
    let encoded = encode_fields(&[Field::Bytes(ik_sig_pub), Field::Bytes(ik_dh_pub)]);
    to_hex(&Sha256::digest(encoded))
}

fn digit_groups(digest: &[u8], groups: usize) -> String {
    let mut out = Vec::with_capacity(groups);
    for i in 0..groups {
        let chunk = &digest[i * 5..i * 5 + 5];
        let mut value: u64 = 0;
        for &byte in chunk {
            value = (value << 8) | u64::from(byte);
        }
        out.push(format!("{:05}", value % 100_000));
    }
    out.join(" ")
}

pub fn safety_number(commitment_a: &[u8], commitment_b: &[u8]) -> String {
    let (low, high) = if to_hex(commitment_a) <= to_hex(commitment_b) {
        (commitment_a, commitment_b)
    } else {
        (commitment_b, commitment_a)
    };
    let digest = Sha512::digest(encode_fields(&[
        Field::Str(domain::SAFETY_NUMBER),
        Field::Bytes(low),
        Field::Bytes(high),
    ]));
    digit_groups(&digest, 12)
}

pub fn group_safety_number(commitments: &[&[u8]]) -> String {
    let mut sorted: Vec<(&[u8], String)> = commitments.iter().map(|&c| (c, to_hex(c))).collect();
    sorted.sort_by(|a, b| a.1.cmp(&b.1));

    let mut fields = Vec::with_capacity(sorted.len() + 1);
    fields.push(Field::Str(domain::GROUP_SAFETY_NUMBER));
    for (bytes, _) in &sorted {
        fields.push(Field::Bytes(bytes));
    }
    let digest = Sha512::digest(encode_fields(&fields));
    digit_groups(&digest, 12)
}

pub fn normalize_safety_number(input: &str) -> Option<String> {
    let digits: String = input.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() != SAFETY_NUMBER_DIGITS {
        return None;
    }
    let mut out = String::with_capacity(SAFETY_NUMBER_DIGITS + 11);
    for (idx, chunk) in digits.as_bytes().chunks(5).enumerate() {
        if idx > 0 {
            out.push(' ');
        }
        out.push_str(std::str::from_utf8(chunk).expect("ASCII digits"));
    }
    Some(out)
}

pub fn safety_numbers_match(typed: &str, expected: &str) -> bool {
    match (
        normalize_safety_number(typed),
        normalize_safety_number(expected),
    ) {
        (Some(left), Some(right)) => crate::bytes_equal(left.as_bytes(), right.as_bytes()),
        _ => false,
    }
}

pub fn pair_sas(shared_secret: &[u8], pair_secret: &[u8]) -> String {
    let digest = Sha256::digest(encode_fields(&[
        Field::Str(domain::PAIR_SAS),
        Field::Bytes(shared_secret),
        Field::Bytes(pair_secret),
    ]));
    let value = u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]]);
    format!("{:06}", value % 1_000_000)
}

pub fn transfer_bundle_key(shared_secret: &[u8], pair_secret: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut ikm = Zeroizing::new(Vec::with_capacity(shared_secret.len() + pair_secret.len()));
    ikm.extend_from_slice(shared_secret);
    ikm.extend_from_slice(pair_secret);
    let hk = Hkdf::<Sha256>::new(Some(&[]), &ikm);
    let mut okm = Zeroizing::new([0u8; 32]);
    hk.expand(domain::TRANSFER_BUNDLE.as_bytes(), okm.as_mut())
        .expect("32 bytes is valid HKDF-SHA256 output length");
    okm
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QrKind {
    SignIn,
    DeviceTransfer,
    ContactVerify,
}

impl QrKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::SignIn => "login",
            Self::DeviceTransfer => "device-transfer",
            Self::ContactVerify => "verify",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceTransferQr {
    pub transfer_id: String,
    pub ik_sig_pub: Vec<u8>,
    pub ik_dh_pub: Vec<u8>,
    pub pair_secret: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceTransferInviteQr {
    pub transfer_id: String,
    pub pair_secret: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContactVerifyQr {
    pub user_id: String,
    pub ik_sig_pub: Vec<u8>,
    pub ik_dh_pub: Vec<u8>,
    pub genesis_commitment: Vec<u8>,
}

pub fn qr_kind_of(raw: &str) -> Option<QrKind> {
    let trimmed = raw.trim();
    let rest = trimmed.strip_prefix("orangchat://")?;
    let (kind, _) = rest.split_once('?')?;
    match kind {
        "login" => Some(QrKind::SignIn),
        "device-transfer" => Some(QrKind::DeviceTransfer),
        "verify" => Some(QrKind::ContactVerify),
        _ => None,
    }
}

fn encode_query(pairs: &[(&str, String)]) -> String {
    let mut ser = url::form_urlencoded::Serializer::new(String::new());
    for (k, v) in pairs {
        ser.append_pair(k, v);
    }
    ser.finish()
}

pub fn encode_device_transfer_qr(payload: &DeviceTransferQr) -> String {
    let query = encode_query(&[
        ("v", E2EE_VERSION.to_string()),
        ("m", "device".to_string()),
        ("t", payload.transfer_id.clone()),
        ("s", to_base64(&payload.ik_sig_pub)),
        ("d", to_base64(&payload.ik_dh_pub)),
        ("p", to_base64(&payload.pair_secret)),
    ]);
    format!("orangchat://{}?{query}", QrKind::DeviceTransfer.as_str())
}

pub fn encode_device_transfer_invite_qr(payload: &DeviceTransferInviteQr) -> String {
    let query = encode_query(&[
        ("v", E2EE_VERSION.to_string()),
        ("m", "invite".to_string()),
        ("t", payload.transfer_id.clone()),
        ("p", to_base64(&payload.pair_secret)),
    ]);
    format!("orangchat://{}?{query}", QrKind::DeviceTransfer.as_str())
}

pub fn encode_contact_verify_qr(payload: &ContactVerifyQr) -> String {
    let query = encode_query(&[
        ("v", E2EE_VERSION.to_string()),
        ("u", payload.user_id.clone()),
        ("s", to_base64(&payload.ik_sig_pub)),
        ("d", to_base64(&payload.ik_dh_pub)),
        ("g", to_base64(&payload.genesis_commitment)),
    ]);
    format!("orangchat://{}?{query}", QrKind::ContactVerify.as_str())
}

fn parse_qr_params(raw: &str, expected: QrKind) -> Result<std::collections::HashMap<String, String>> {
    let kind = qr_kind_of(raw).ok_or_else(|| E2eeError::InvalidQr("not an OrangChat code".into()))?;
    if kind != expected {
        return Err(E2eeError::InvalidQr(format!(
            "this is a {} code, not a {} code",
            kind.as_str(),
            expected.as_str()
        )));
    }
    let trimmed = raw.trim();
    let (_, query) = trimmed
        .split_once('?')
        .ok_or_else(|| E2eeError::InvalidQr("missing query".into()))?;
    let params: std::collections::HashMap<String, String> =
        url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
    if params.get("v").map(String::as_str) != Some("1") {
        return Err(E2eeError::InvalidQr(
            "this code was made by a different app version".into(),
        ));
    }
    Ok(params)
}

fn required_param<'a>(
    params: &'a std::collections::HashMap<String, String>,
    key: &str,
) -> Result<&'a str> {
    params
        .get(key)
        .map(String::as_str)
        .filter(|v| !v.is_empty())
        .ok_or_else(|| E2eeError::InvalidQr(format!("code is missing {key}")))
}

fn parse_transfer_id(params: &std::collections::HashMap<String, String>) -> Result<String> {
    let value = required_param(params, "t")?;
    if value.len() != 32
        || !value
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    {
        return Err(E2eeError::InvalidQr("code has an invalid transfer id".into()));
    }
    Ok(value.to_string())
}

pub fn decode_device_transfer_qr(raw: &str) -> Result<DeviceTransferQr> {
    let params = parse_qr_params(raw, QrKind::DeviceTransfer)?;
    if params.get("m").map(String::as_str) == Some("invite") {
        return Err(E2eeError::InvalidQr(
            "this transfer invitation must be scanned by the new device".into(),
        ));
    }
    Ok(DeviceTransferQr {
        transfer_id: parse_transfer_id(&params)?,
        ik_sig_pub: from_base64(required_param(&params, "s")?)?,
        ik_dh_pub: from_base64(required_param(&params, "d")?)?,
        pair_secret: from_base64(required_param(&params, "p")?)?,
    })
}

pub fn decode_device_transfer_invite_qr(raw: &str) -> Result<DeviceTransferInviteQr> {
    let params = parse_qr_params(raw, QrKind::DeviceTransfer)?;
    if params.get("m").map(String::as_str) != Some("invite") {
        return Err(E2eeError::InvalidQr(
            "this device code must be scanned by an authorized device".into(),
        ));
    }
    Ok(DeviceTransferInviteQr {
        transfer_id: parse_transfer_id(&params)?,
        pair_secret: from_base64(required_param(&params, "p")?)?,
    })
}

pub fn decode_contact_verify_qr(raw: &str) -> Result<ContactVerifyQr> {
    let params = parse_qr_params(raw, QrKind::ContactVerify)?;
    Ok(ContactVerifyQr {
        user_id: required_param(&params, "u")?.to_string(),
        ik_sig_pub: from_base64(required_param(&params, "s")?)?,
        ik_dh_pub: from_base64(required_param(&params, "d")?)?,
        genesis_commitment: from_base64(required_param(&params, "g")?)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::random_bytes;

    #[test]
    fn statement_encodings_match_pinned_ts_vectors() {
        let bundle = DeviceBundle {
            user_id: "u",
            ik_sig_pub: &[1],
            ik_dh_pub: &[2],
        };
        assert_eq!(
            to_hex(&device_bundle_bytes(bundle)),
            "0000001a6f72616e67636861742f6465766963652d62756e646c652f7631000000017500000001010000000102"
        );
        assert_eq!(
            to_hex(&genesis_statement_bytes(bundle, "gen")),
            "000000146f72616e67636861742f67656e657369732f76310000000175000000010100000001020000000367656e"
        );
        assert_eq!(
            to_hex(&revoke_statement_bytes("u", "d", "2026-01-01T00:00:00.000Z")),
            "000000136f72616e67636861742f7265766f6b652f76310000000175000000016400000018323032362d30312d30315430303a30303a30302e3030305a"
        );
        assert_eq!(
            to_hex(&erase_keys_statement_bytes(
                "u",
                "d",
                "2026-01-01T00:00:00.000Z"
            )),
            "000000176f72616e67636861742f65726173652d6b6579732f76310000000175000000016400000018323032362d30312d30315430303a30303a30302e3030305a"
        );
    }

    #[test]
    fn identity_generation_spki_pkcs8_and_signing() {
        let id = DeviceIdentity::generate().unwrap();
        assert_eq!(id.ik_sig_pub_spki().len(), 91);
        assert_eq!(id.ik_dh_pub_spki().len(), 91);
        assert_eq!(id.fingerprint().len(), 64);

        let sig = id.sign_bundle("user-1");
        assert_eq!(sig.len(), 64);
        assert!(verify_signature(
            id.ik_sig_pub_spki(),
            &device_bundle_bytes(id.bundle("user-1")),
            &sig
        ));
        assert!(!verify_signature(
            id.ik_sig_pub_spki(),
            &device_bundle_bytes(id.bundle("user-2")),
            &sig
        ));

        let exported = id.to_pkcs8_der().unwrap();
        let restored =
            DeviceIdentity::from_pkcs8_der(&exported.ik_sig_pkcs8, &exported.ik_dh_pkcs8).unwrap();
        assert_eq!(restored.ik_sig_pub_spki(), id.ik_sig_pub_spki());
        assert_eq!(restored.ik_dh_pub_spki(), id.ik_dh_pub_spki());
        assert_eq!(restored.fingerprint(), id.fingerprint());
    }

    #[test]
    fn safety_numbers_are_symmetric_and_formatted() {
        let a = random_bytes(32);
        let b = random_bytes(32);
        let sn_ab = safety_number(&a, &b);
        let sn_ba = safety_number(&b, &a);
        assert_eq!(sn_ab, sn_ba);
        assert_eq!(sn_ab.split(' ').count(), 12);
        assert_eq!(sn_ab.replace(' ', "").len(), 60);
        assert!(safety_numbers_match(&sn_ab.replace(' ', "-"), &sn_ab));
        assert!(!safety_numbers_match(&sn_ab[..10], &sn_ab));

        let c = random_bytes(32);
        assert_eq!(
            group_safety_number(&[&a, &b, &c]),
            group_safety_number(&[&c, &a, &b])
        );
    }

    #[test]
    fn desktop_invitation_qr_matches_pinned_vector() {
        let secret: Vec<u8> = (0u8..32).collect();
        let encoded = encode_device_transfer_invite_qr(&DeviceTransferInviteQr {
            transfer_id: "a".repeat(32),
            pair_secret: secret.clone(),
        });
        assert_eq!(
            encoded,
            "orangchat://device-transfer?v=1&m=invite&t=aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa&p=AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8%3D"
        );
        let decoded = decode_device_transfer_invite_qr(&encoded).unwrap();
        assert_eq!(decoded.transfer_id, "a".repeat(32));
        assert_eq!(decoded.pair_secret, secret);
        assert!(decode_device_transfer_qr(&encoded).is_err());
    }

    #[test]
    fn qr_type_tags_reject_cross_scanning() {
        let transfer = DeviceTransferQr {
            transfer_id: "a".repeat(32),
            ik_sig_pub: random_bytes(8),
            ik_dh_pub: random_bytes(8),
            pair_secret: random_bytes(32),
        };
        let verify = ContactVerifyQr {
            user_id: "user-1".into(),
            ik_sig_pub: random_bytes(8),
            ik_dh_pub: random_bytes(8),
            genesis_commitment: random_bytes(32),
        };
        let t_uri = encode_device_transfer_qr(&transfer);
        let v_uri = encode_contact_verify_qr(&verify);
        assert_eq!(decode_device_transfer_qr(&t_uri).unwrap(), transfer);
        assert_eq!(decode_contact_verify_qr(&v_uri).unwrap(), verify);
        assert!(decode_contact_verify_qr(&t_uri).is_err());
        assert!(decode_device_transfer_qr(&v_uri).is_err());
        assert!(decode_contact_verify_qr("orangchat://login?token=abc").is_err());
    }
}