use std::collections::{HashMap, HashSet};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use thiserror::Error;
use crate::identity::{device_bundle_bytes, verify_signature, DeviceBundle};
use crate::storage::PinnedPeer;
use crate::{bytes_equal, domain, encode_fields, to_base64, Field};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeviceLogKind {
    #[serde(rename = "genesis")]
    Genesis,
    #[serde(rename = "add-device")]
    AddDevice,
    #[serde(rename = "revoke")]
    Revoke,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogChainEntry {
    pub seq: u64,
    pub payload: Vec<u8>,
    pub entry_hash: Vec<u8>,
    pub prev_hash: Option<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRecord {
    pub id: String,
    pub ik_sig_pub: Vec<u8>,
    pub ik_dh_pub: Vec<u8>,
    pub bundle_sig: Vec<u8>,
    pub authorized_by: Option<String>,
    pub authorization_sig: Option<Vec<u8>>,
    pub revoked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    pub seq: u64,
    pub kind: DeviceLogKind,
    pub payload: Vec<u8>,
    pub entry_hash: Vec<u8>,
    pub prev_hash: Option<Vec<u8>>,
    pub signature: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogHead {
    pub seq: u64,
    pub entry_hash: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedIdentity {
    pub genesis_device_id: String,
    pub genesis_commitment: [u8; 32],
    pub authorized_device_ids: Vec<String>,
    pub head: LogHead,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum LogChainProblem {
    #[error("device log is empty")]
    Empty,
    #[error("sequence gap at index {at}")]
    SeqGap { at: usize },
    #[error("genesis log entry must not have a previous hash")]
    GenesisHasPrev,
    #[error("previous hash mismatch at index {at}")]
    PrevMismatch { at: usize },
    #[error("entry hash mismatch at index {at}")]
    HashMismatch { at: usize },
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum IdentityProblem {
    #[error("log chain error: {0}")]
    Chain(#[from] LogChainProblem),
    #[error("account has no genesis device")]
    NoGenesis,
    #[error("account has multiple genesis devices")]
    MultipleGenesis,
    #[error("device {device_id} bundle self-signature failed")]
    BadBundleSignature { device_id: String },
    #[error("log entry {seq} contains an unknown or mismatched statement")]
    UnknownStatement { seq: u64 },
    #[error("log entry {seq} signature failed")]
    BadEntrySignature { seq: u64 },
    #[error("log entry {seq} was signed by an unauthorized device")]
    UnauthorizedSigner { seq: u64 },
    #[error("device {device_id} authorization signature failed")]
    BadAuthorization { device_id: String },
    #[error("device {device_id} is present without an authorizing log entry")]
    UnintroducedDevice { device_id: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PinAlertKind {
    #[error("account encryption identity changed")]
    IdentityChanged,
    #[error("account device log rolled back")]
    LogRollback,
    #[error("an entry previously seen is missing from the device log")]
    LogOmission,
    #[error("account device log has forked")]
    LogFork,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GossipedHead {
    pub user_id: String,
    pub seq: u64,
    pub entry_hash: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GossipVerdict {
    Agrees,
    Fork,
    Ahead,
}

pub fn log_entry_hash(prev_hash: Option<&[u8]>, payload: &[u8]) -> [u8; 32] {
    let encoded = encode_fields(&[
        Field::Str(domain::LOG_ENTRY),
        Field::Bytes(prev_hash.unwrap_or(&[])),
        Field::Bytes(payload),
    ]);
    Sha256::digest(encoded).into()
}

pub fn log_signature_bytes(entry_hash: &[u8]) -> Vec<u8> {
    encode_fields(&[Field::Str(domain::LOG_ENTRY), Field::Bytes(entry_hash)])
}

pub fn verify_log_chain(entries: &[LogChainEntry]) -> std::result::Result<(), LogChainProblem> {
    if entries.is_empty() {
        return Err(LogChainProblem::Empty);
    }
    let mut prev: Option<&[u8]> = None;
    for (i, entry) in entries.iter().enumerate() {
        if entry.seq != i as u64 {
            return Err(LogChainProblem::SeqGap { at: i });
        }
        if i == 0 && entry.prev_hash.is_some() {
            return Err(LogChainProblem::GenesisHasPrev);
        }
        if i > 0 {
            let Some(ref entry_prev) = entry.prev_hash else {
                return Err(LogChainProblem::PrevMismatch { at: i });
            };
            if !bytes_equal(entry_prev, prev.unwrap_or(&[])) {
                return Err(LogChainProblem::PrevMismatch { at: i });
            }
        }
        let expected = log_entry_hash(entry.prev_hash.as_deref(), &entry.payload);
        if !bytes_equal(&expected, &entry.entry_hash) {
            return Err(LogChainProblem::HashMismatch { at: i });
        }
        prev = Some(&entry.entry_hash);
    }
    Ok(())
}

pub fn verify_identity(
    user_id: &str,
    devices: &[DeviceRecord],
    log: &[LogRecord],
) -> std::result::Result<VerifiedIdentity, IdentityProblem> {
    let chain_entries: Vec<LogChainEntry> = log
        .iter()
        .map(|e| LogChainEntry {
            seq: e.seq,
            payload: e.payload.clone(),
            entry_hash: e.entry_hash.clone(),
            prev_hash: e.prev_hash.clone(),
        })
        .collect();
    verify_log_chain(&chain_entries)?;

    let by_id: HashMap<&str, &DeviceRecord> =
        devices.iter().map(|d| (d.id.as_str(), d)).collect();
    let genesis_devices: Vec<&DeviceRecord> = devices
        .iter()
        .filter(|d| d.authorized_by.is_none())
        .collect();
    if genesis_devices.is_empty() {
        return Err(IdentityProblem::NoGenesis);
    }
    if genesis_devices.len() > 1 {
        return Err(IdentityProblem::MultipleGenesis);
    }
    let genesis_device = genesis_devices[0];

    for device in devices {
        let bundle = DeviceBundle {
            user_id,
            ik_sig_pub: &device.ik_sig_pub,
            ik_dh_pub: &device.ik_dh_pub,
        };
        if !verify_signature(
            &device.ik_sig_pub,
            &device_bundle_bytes(bundle),
            &device.bundle_sig,
        ) {
            return Err(IdentityProblem::BadBundleSignature {
                device_id: device.id.clone(),
            });
        }
    }

    let mut authorized: HashSet<String> = HashSet::new();
    let mut authorized_order: Vec<String> = Vec::new();
    let mut introduced: HashSet<String> = HashSet::new();
    let mut genesis_commitment: Option<[u8; 32]> = None;

    let match_by_prefix = |payload: &[u8], domain_str: &str| -> Option<&DeviceRecord> {
        devices.iter().find(|d| {
            let prefix = encode_fields(&[
                Field::Str(domain_str),
                Field::Str(user_id),
                Field::Bytes(&d.ik_sig_pub),
                Field::Bytes(&d.ik_dh_pub),
            ]);
            payload.starts_with(&prefix)
        })
    };

    for entry in log {
        match entry.kind {
            DeviceLogKind::Genesis => {
                let Some(device) = match_by_prefix(&entry.payload, domain::GENESIS) else {
                    return Err(IdentityProblem::UnknownStatement { seq: entry.seq });
                };
                if device.id != genesis_device.id {
                    return Err(IdentityProblem::UnknownStatement { seq: entry.seq });
                }
                if !verify_signature(
                    &device.ik_sig_pub,
                    &log_signature_bytes(&entry.entry_hash),
                    &entry.signature,
                ) {
                    return Err(IdentityProblem::BadEntrySignature { seq: entry.seq });
                }
                genesis_commitment = Some(Sha256::digest(&entry.payload).into());
                if authorized.insert(device.id.clone()) {
                    authorized_order.push(device.id.clone());
                }
                introduced.insert(device.id.clone());
            }
            DeviceLogKind::AddDevice => {
                let Some(device) = match_by_prefix(&entry.payload, domain::ADD_DEVICE) else {
                    return Err(IdentityProblem::UnknownStatement { seq: entry.seq });
                };
                let Some(ref auth_by) = device.authorized_by else {
                    return Err(IdentityProblem::UnknownStatement { seq: entry.seq });
                };
                let Some(&authorizer) = by_id.get(auth_by.as_str()) else {
                    return Err(IdentityProblem::UnauthorizedSigner { seq: entry.seq });
                };
                if !authorized.contains(&authorizer.id) {
                    return Err(IdentityProblem::UnauthorizedSigner { seq: entry.seq });
                }
                let Some(ref auth_sig) = device.authorization_sig else {
                    return Err(IdentityProblem::BadAuthorization {
                        device_id: device.id.clone(),
                    });
                };
                if !verify_signature(&authorizer.ik_sig_pub, &entry.payload, auth_sig) {
                    return Err(IdentityProblem::BadAuthorization {
                        device_id: device.id.clone(),
                    });
                }
                if !verify_signature(
                    &authorizer.ik_sig_pub,
                    &log_signature_bytes(&entry.entry_hash),
                    &entry.signature,
                ) {
                    return Err(IdentityProblem::BadEntrySignature { seq: entry.seq });
                }
                if authorized.insert(device.id.clone()) {
                    authorized_order.push(device.id.clone());
                }
                introduced.insert(device.id.clone());
            }
            DeviceLogKind::Revoke => {
                let target = devices.iter().find(|d| {
                    let prefix = encode_fields(&[
                        Field::Str(domain::REVOKE),
                        Field::Str(user_id),
                        Field::Str(&d.id),
                    ]);
                    entry.payload.starts_with(&prefix)
                });
                let Some(target) = target else {
                    return Err(IdentityProblem::UnknownStatement { seq: entry.seq });
                };

                let sig_msg = log_signature_bytes(&entry.entry_hash);
                let signed_by_authorized = devices.iter().any(|candidate| {
                    authorized.contains(&candidate.id)
                        && verify_signature(&candidate.ik_sig_pub, &sig_msg, &entry.signature)
                });
                if !signed_by_authorized {
                    return Err(IdentityProblem::BadEntrySignature { seq: entry.seq });
                }
                authorized.remove(&target.id);
                authorized_order.retain(|id| id != &target.id);
            }
        }
    }

    for device in devices {
        if !device.revoked && !introduced.contains(&device.id) {
            return Err(IdentityProblem::UnintroducedDevice {
                device_id: device.id.clone(),
            });
        }
    }

    let genesis_commitment = genesis_commitment.ok_or(IdentityProblem::NoGenesis)?;
    let last = log.last().expect("verify_log_chain rejected empty log");
    Ok(VerifiedIdentity {
        genesis_device_id: genesis_device.id.clone(),
        genesis_commitment,
        authorized_device_ids: authorized_order,
        head: LogHead {
            seq: last.seq,
            entry_hash: last.entry_hash.clone(),
        },
    })
}

pub fn check_against_pin(
    pin: &PinnedPeer,
    verified: &VerifiedIdentity,
    entry_hashes_b64: &[String],
) -> std::result::Result<(), PinAlertKind> {
    if pin.genesis_commitment != to_base64(&verified.genesis_commitment) {
        return Err(PinAlertKind::IdentityChanged);
    }
    if pin.head_seq > verified.head.seq {
        return Err(PinAlertKind::LogRollback);
    }
    for (seq, seen) in pin.entry_hashes.iter().enumerate() {
        let Some(current) = entry_hashes_b64.get(seq) else {
            return Err(PinAlertKind::LogOmission);
        };
        if current != seen {
            return Err(PinAlertKind::LogFork);
        }
    }
    Ok(())
}

pub fn check_gossiped_head(head: &GossipedHead, known: &[String]) -> GossipVerdict {
    let Ok(seq) = usize::try_from(head.seq) else {
        return GossipVerdict::Ahead;
    };
    match known.get(seq) {
        None => GossipVerdict::Ahead,
        Some(local) if local == &head.entry_hash => GossipVerdict::Agrees,
        Some(_) => GossipVerdict::Fork,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::{add_device_statement_bytes, DeviceIdentity};

    fn make_chain_entry(seq: u64, payload: &[u8], prev: Option<&[u8]>) -> LogChainEntry {
        LogChainEntry {
            seq,
            payload: payload.to_vec(),
            entry_hash: log_entry_hash(prev, payload).to_vec(),
            prev_hash: prev.map(|p| p.to_vec()),
        }
    }

    #[test]
    fn verify_log_chain_catches_all_tampering() {
        assert_eq!(verify_log_chain(&[]), Err(LogChainProblem::Empty));

        let e0 = make_chain_entry(0, b"genesis", None);
        let e1 = make_chain_entry(1, b"add", Some(&e0.entry_hash));
        let e2 = make_chain_entry(2, b"revoke", Some(&e1.entry_hash));
        assert_eq!(verify_log_chain(&[e0.clone(), e1.clone(), e2.clone()]), Ok(()));

        // rewritten payload
        let mut tampered = e1.clone();
        tampered.payload = b"different".to_vec();
        assert_eq!(
            verify_log_chain(&[e0.clone(), tampered]),
            Err(LogChainProblem::HashMismatch { at: 1 })
        );

        // sequence gap
        assert_eq!(
            verify_log_chain(&[e0.clone(), e2]),
            Err(LogChainProblem::SeqGap { at: 1 })
        );

        let bad_prev = log_entry_hash(None, &[9]);
        let rerooted = make_chain_entry(1, b"add", Some(&bad_prev));
        assert_eq!(
            verify_log_chain(&[e0, rerooted]),
            Err(LogChainProblem::PrevMismatch { at: 1 })
        );
    }

    fn build_account(user_id: &str) -> (DeviceIdentity, DeviceRecord, Vec<LogRecord>) {
        let id = DeviceIdentity::generate().unwrap();
        let bundle_sig = id.sign_bundle(user_id).to_vec();
        let signed = id.sign_genesis(user_id, "generation-1");
        let device = DeviceRecord {
            id: "device-genesis".into(),
            ik_sig_pub: id.ik_sig_pub_spki().to_vec(),
            ik_dh_pub: id.ik_dh_pub_spki().to_vec(),
            bundle_sig,
            authorized_by: None,
            authorization_sig: None,
            revoked: false,
        };
        let log = vec![LogRecord {
            seq: 0,
            kind: DeviceLogKind::Genesis,
            payload: signed.payload,
            entry_hash: signed.entry_hash.to_vec(),
            prev_hash: None,
            signature: signed.signature.to_vec(),
        }];
        (id, device, log)
    }

    #[test]
    fn verify_identity_accepts_genesis_add_and_revoke() {
        let (genesis_id, genesis_dev, mut log) = build_account("user-1");
        let v1 = verify_identity("user-1", std::slice::from_ref(&genesis_dev), &log).unwrap();
        assert_eq!(v1.genesis_device_id, "device-genesis");
        assert_eq!(v1.authorized_device_ids, vec!["device-genesis"]);

        let dev2_id = DeviceIdentity::generate().unwrap();
        let prev0: [u8; 32] = log[0].entry_hash.as_slice().try_into().unwrap();
        let (auth_sig, add_entry) = genesis_id.sign_add_device(
            "user-1",
            dev2_id.ik_sig_pub_spki(),
            dev2_id.ik_dh_pub_spki(),
            &"a".repeat(32),
            prev0,
        );
        let dev2 = DeviceRecord {
            id: "device-2".into(),
            ik_sig_pub: dev2_id.ik_sig_pub_spki().to_vec(),
            ik_dh_pub: dev2_id.ik_dh_pub_spki().to_vec(),
            bundle_sig: dev2_id.sign_bundle("user-1").to_vec(),
            authorized_by: Some("device-genesis".into()),
            authorization_sig: Some(auth_sig.to_vec()),
            revoked: false,
        };
        log.push(LogRecord {
            seq: 1,
            kind: DeviceLogKind::AddDevice,
            payload: add_entry.payload,
            entry_hash: add_entry.entry_hash.to_vec(),
            prev_hash: Some(prev0.to_vec()),
            signature: add_entry.signature.to_vec(),
        });

        let v2 = verify_identity("user-1", &[genesis_dev.clone(), dev2.clone()], &log).unwrap();
        assert_eq!(v2.authorized_device_ids, vec!["device-genesis", "device-2"]);

        // revoke device-2
        let prev1 = add_entry.entry_hash;
        let revoke_entry = genesis_id.sign_revoke(
            "user-1",
            "device-2",
            "2026-11-23T00:00:00.000Z",
            prev1,
        );
        log.push(LogRecord {
            seq: 2,
            kind: DeviceLogKind::Revoke,
            payload: revoke_entry.payload,
            entry_hash: revoke_entry.entry_hash.to_vec(),
            prev_hash: Some(prev1.to_vec()),
            signature: revoke_entry.signature.to_vec(),
        });
        let mut dev2_revoked = dev2;
        dev2_revoked.revoked = true;
        let v3 = verify_identity("user-1", &[genesis_dev, dev2_revoked], &log).unwrap();
        assert_eq!(v3.authorized_device_ids, vec!["device-genesis"]);
    }

    #[test]
    fn verify_identity_rejects_injected_device_and_wrong_account() {
        let (_genesis_id, genesis_dev, log) = build_account("user-1");

        // wrong user id
        assert_eq!(
            verify_identity("user-2", std::slice::from_ref(&genesis_dev), &log),
            Err(IdentityProblem::BadBundleSignature {
                device_id: "device-genesis".into()
            })
        );

        // server-injected device
        let rogue = DeviceIdentity::generate().unwrap();
        let rogue_bundle = rogue.bundle("user-1");
        let injected = DeviceRecord {
            id: "device-injected".into(),
            ik_sig_pub: rogue.ik_sig_pub_spki().to_vec(),
            ik_dh_pub: rogue.ik_dh_pub_spki().to_vec(),
            bundle_sig: rogue.sign_bundle("user-1").to_vec(),
            authorized_by: Some("device-genesis".into()),
            authorization_sig: Some(
                rogue
                    .sign(&add_device_statement_bytes(rogue_bundle, &"x".repeat(32)))
                    .to_vec(),
            ),
            revoked: false,
        };
        assert_eq!(
            verify_identity("user-1", &[genesis_dev, injected], &log),
            Err(IdentityProblem::UnintroducedDevice {
                device_id: "device-injected".into()
            })
        );
    }

    #[test]
    fn head_gossip_verdicts() {
        let known = vec![
            "aGVhZDA=".to_string(),
            "aGVhZDE=".to_string(),
            "aGVhZDI=".to_string(),
        ];
        assert_eq!(
            check_gossiped_head(
                &GossipedHead {
                    user_id: "u".into(),
                    seq: 1,
                    entry_hash: "aGVhZDE=".into()
                },
                &known
            ),
            GossipVerdict::Agrees
        );
        assert_eq!(
            check_gossiped_head(
                &GossipedHead {
                    user_id: "u".into(),
                    seq: 1,
                    entry_hash: "b3RoZXI=".into()
                },
                &known
            ),
            GossipVerdict::Fork
        );
        assert_eq!(
            check_gossiped_head(
                &GossipedHead {
                    user_id: "u".into(),
                    seq: 7,
                    entry_hash: "aGVhZDc=".into()
                },
                &known
            ),
            GossipVerdict::Ahead
        );
    }
}