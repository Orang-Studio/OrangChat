import {
  PAIR_SECRET_BYTES,
  addDeviceStatementBytes,
  decodeDeviceTransferQr,
  encodeDeviceTransferInviteQr,
  deviceBundleBytes,
  encodeDeviceTransferQr,
  fromBase64,
  importAgreementPublicKey,
  logEntryHash,
  logSignatureBytes,
  pairSas,
  randomBytes,
  toBase64,
  transferBundleKey,
  type E2eePlatform,
} from '@orangchat/shared';
import type {
  QrApproveE2eePayload,
  QrPollE2eeTransfer,
  QrScanE2eePending,
} from '../auth/api';
import {
  enrolAuthorizedDevice,
  getMyDevices,
  requestTransferGrant,
  startTransfer,
  takeTransferBlob,
} from './api';
import {
  authorizeNewDevice,
  deviceName,
  forgetOwnPin,
  generateKeys,
  markDeviceSeenSafely,
  platform,
  selfMonitor,
  sign,
  verifyList,
} from './identity';
import {
  allEpochKeys,
  allPins,
  getPin,
  loadIdentity,
  pinPeer,
  saveEpochKey,
  saveIdentity,
  type EpochKeyEntry,
  type PinnedPeer,
} from './keystore';
import { shareStorageKey } from './storageKey';
import { openAnswerer, openOfferer, relayPut, relayTake, type Channel } from './transport';

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export function toBase64Url(bytes: Uint8Array): string {
  return toBase64(bytes).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/g, '');
}

export function fromBase64Url(value: string): Uint8Array {
  const normalized = value.trim().replace(/-/g, '+').replace(/_/g, '/');
  const padded =
    normalized.length % 4 === 0
      ? normalized
      : normalized + '='.repeat(4 - (normalized.length % 4));
  return fromBase64(padded);
}

interface Hello {
  name: string;
  platform: E2eePlatform;
  bundleSig: string;
  ikSigPub?: string;
  ikDhPub?: string;
}

interface BundlePinEntry {
  userId: string;
  genesisCommitment: string;
  verifiedAt?: string | null;
  headSeq?: number;
  headHash?: string;
  entryHashes?: string[];
}

interface BundleBody {
  keys?: { channelId: string; epoch: number; key: string }[];
  pins?: BundlePinEntry[];
  verifiedPeers?: BundlePinEntry[];
}

async function sealJson(key: CryptoKey, value: unknown): Promise<Uint8Array> {
  const nonce = randomBytes(12);
  const ciphertext = new Uint8Array(
    await crypto.subtle.encrypt(
      { name: 'AES-GCM', iv: nonce as BufferSource },
      key,
      encoder.encode(JSON.stringify(value)) as BufferSource,
    ),
  );
  const out = new Uint8Array(nonce.length + ciphertext.length);
  out.set(nonce);
  out.set(ciphertext, nonce.length);
  return out;
}

async function openJson<T>(key: CryptoKey, bytes: Uint8Array): Promise<T> {
  const plaintext = await crypto.subtle.decrypt(
    { name: 'AES-GCM', iv: bytes.subarray(0, 12) as BufferSource },
    key,
    bytes.subarray(12) as BufferSource,
  );
  return JSON.parse(decoder.decode(new Uint8Array(plaintext))) as T;
}

export interface PendingEnrolment {
  transferId: string;
  qr: string;
  pairSecret: Uint8Array;
  ikSig: CryptoKeyPair;
  ikDh: CryptoKeyPair;
  ikSigPub: Uint8Array;
  ikDhPub: Uint8Array;
  bundleSig: Uint8Array;
}

export async function beginEnrolment(userId: string): Promise<PendingEnrolment> {
  const { ikSig, ikDh, ikSigPub, ikDhPub } = await generateKeys();
  const bundleSig = await sign(ikSig.privateKey, deviceBundleBytes({ userId, ikSigPub, ikDhPub }));
  const { transferId } = await startTransfer();
  const pairSecret = randomBytes(PAIR_SECRET_BYTES);

  const hello: Hello = {
    name: deviceName(),
    platform: platform(),
    bundleSig: toBase64(bundleSig),
    ikSigPub: toBase64(ikSigPub),
    ikDhPub: toBase64(ikDhPub),
  };
  await relayPut(transferId, 'hello', encoder.encode(JSON.stringify(hello))).catch(() => {});

  return {
    transferId,
    qr: encodeDeviceTransferQr({ transferId, ikSigPub, ikDhPub, pairSecret }),
    pairSecret,
    ikSig,
    ikDh,
    ikSigPub,
    ikDhPub,
    bundleSig,
  };
}

async function channelOrRelay(open: () => Promise<Channel>): Promise<Channel | null> {
  try {
    return await open();
  } catch {
    return null;
  }
}

export interface NewDeviceHandshake {
  sas: string;
  finish: () => Promise<void>;
  cancel: () => void;
}

export async function awaitAdoption(
  pending: PendingEnrolment,
  userId: string,
): Promise<NewDeviceHandshake> {
  const channel = await channelOrRelay(() => openAnswerer(pending.transferId));

  const handshakeBytes = channel
    ? await channel.receive()
    : await relayTake(pending.transferId, 'handshake');
  const ephemeralPub = await importAgreementPublicKey(handshakeBytes);
  const shared = new Uint8Array(
    await crypto.subtle.deriveBits(
      { name: 'ECDH', public: ephemeralPub },
      pending.ikDh.privateKey,
      256,
    ),
  );

  const sas = await pairSas(shared, pending.pairSecret);

  return {
    sas,
    cancel: () => channel?.close(),
    finish: async () => {
      const key = await transferBundleKey(shared, pending.pairSecret);
      const sealed = channel
        ? await channel.receive()
        : await relayTake(pending.transferId, 'bundle');
      const bundle = await openJson<BundleBody>(key, sealed);

      for (const entry of bundle.keys ?? []) {
        await saveEpochKey(entry.channelId, entry.epoch, fromBase64(entry.key));
      }
      await importBundlePins(bundle);
      channel?.close();

      const mine = toBase64(pending.ikSigPub);
      let deviceId: string | null = null;
      for (let attempt = 0; attempt < 30 && deviceId === null; attempt += 1) {
        const list = await getMyDevices().catch(() => null);
        deviceId = list?.devices.find((d) => d.ikSigPub === mine)?.id ?? null;
        if (deviceId === null) await new Promise((resolve) => setTimeout(resolve, 1000));
      }
      if (deviceId === null) {
        throw new Error('The other device did not finish adding this one. Start again.');
      }

      await saveIdentity({
        userId,
        deviceId,
        identityGeneration: '',
        ikSig: pending.ikSig,
        ikDh: pending.ikDh,
        ikSigPub: pending.ikSigPub,
        ikDhPub: pending.ikDhPub,
      });
      await forgetOwnPin(userId);
      await selfMonitor(userId);
      await markDeviceSeenSafely(deviceId);
    },
  };
}

export interface OldDeviceHandshake {
  sas: string;
  finish: (code: string, loginToken?: string) => Promise<void>;
  cancel: () => void;
}

export interface PendingInvitation {
  transferId: string;
  pairSecret: Uint8Array;
  qr: string;
}

export async function beginDesktopInvitation(): Promise<PendingInvitation> {
  if (!(await loadIdentity())) {
    throw new Error('This device has no encryption identity to copy from.');
  }
  const { transferId } = await startTransfer();
  const pairSecret = randomBytes(PAIR_SECRET_BYTES);
  return {
    transferId,
    pairSecret,
    qr: encodeDeviceTransferInviteQr({ transferId, pairSecret }),
  };
}

async function oldDeviceHandshake(input: {
  transferId: string;
  pairSecret: Uint8Array;
  ikSigPub: Uint8Array;
  ikDhPub: Uint8Array;
  hello: Hello;
  channel: Channel | null;
}): Promise<OldDeviceHandshake> {
  const identity = await loadIdentity();
  if (!identity) throw new Error('This device has no encryption identity to copy from.');

  const ephemeral = await crypto.subtle.generateKey({ name: 'ECDH', namedCurve: 'P-256' }, true, [
    'deriveBits',
  ]);
  const recipient = await importAgreementPublicKey(input.ikDhPub);
  const shared = new Uint8Array(
    await crypto.subtle.deriveBits({ name: 'ECDH', public: recipient }, ephemeral.privateKey, 256),
  );
  const ephemeralPub = new Uint8Array(await crypto.subtle.exportKey('spki', ephemeral.publicKey));

  if (input.channel) input.channel.send(ephemeralPub);
  else await relayPut(input.transferId, 'handshake', ephemeralPub);

  const sas = await pairSas(shared, input.pairSecret);
  return {
    sas,
    cancel: () => input.channel?.close(),
    finish: async (code: string, loginToken?: string) => {
      const { grant } = await requestTransferGrant({
        transferId: input.transferId,
        ikSigPub: toBase64(input.ikSigPub),
        ikDhPub: toBase64(input.ikDhPub),
        code,
        ...(loginToken ? { loginToken } : {}),
      });

      const keys: EpochKeyEntry[] = await allEpochKeys();
      const verifiedPins = (await allPins()).filter((p) => p.verifiedAt !== null);
      const body: BundleBody = {
        keys: keys.map((entry) => ({
          channelId: entry.channelId,
          epoch: entry.epoch,
          key: toBase64(entry.key),
        })),
        pins: verifiedPins,
      };
      const key = await transferBundleKey(shared, input.pairSecret);
      const sealed = await sealJson(key, body);

      if (input.channel) input.channel.send(sealed);
      else await relayPut(input.transferId, 'bundle', sealed);

      await authorizeNewDevice({
        transferId: input.transferId,
        grant,
        name: input.hello.name,
        platform: input.hello.platform,
        ikSigPub: input.ikSigPub,
        ikDhPub: input.ikDhPub,
        bundleSig: fromBase64(input.hello.bundleSig),
      });
      void shareStorageKey().catch(() => {});
      input.channel?.close();
    },
  };
}

export async function awaitInvitedDevice(pending: PendingInvitation): Promise<OldDeviceHandshake> {
  const hello = await readHello(pending.transferId, 45);
  if (!hello.ikSigPub || !hello.ikDhPub) {
    throw new Error('The phone sent an incomplete identity. Update it and start again.');
  }
  return oldDeviceHandshake({
    transferId: pending.transferId,
    pairSecret: pending.pairSecret,
    ikSigPub: fromBase64(hello.ikSigPub),
    ikDhPub: fromBase64(hello.ikDhPub),
    hello,
    channel: null,
  });
}

export async function adoptScannedDevice(raw: string): Promise<OldDeviceHandshake> {
  const scanned = decodeDeviceTransferQr(raw);
  const hello = await readHello(scanned.transferId);
  const channel = await channelOrRelay(() => openOfferer(scanned.transferId));
  return oldDeviceHandshake({
    transferId: scanned.transferId,
    pairSecret: scanned.pairSecret,
    ikSigPub: scanned.ikSigPub,
    ikDhPub: scanned.ikDhPub,
    hello,
    channel,
  });
}

async function readHello(transferId: string, attempts = 10): Promise<Hello> {
  const bytes = await relayTake(transferId, 'hello', { attempts, everyMs: 2000 }).catch(() => null);
  if (!bytes) {
    throw new Error(
      'The new device did not send its own signature. Start the transfer again on both devices.',
    );
  }
  const hello = JSON.parse(decoder.decode(bytes)) as Partial<Hello>;
  if (typeof hello.bundleSig !== 'string' || hello.bundleSig.length === 0) {
    throw new Error(
      'The new device did not send its own signature. Start the transfer again on both devices.',
    );
  }
  return {
    name: typeof hello.name === 'string' && hello.name ? hello.name : 'New device',
    platform: hello.platform === 'android' || hello.platform === 'desktop' ? hello.platform : 'web',
    bundleSig: hello.bundleSig,
    ikSigPub: typeof hello.ikSigPub === 'string' ? hello.ikSigPub : undefined,
    ikDhPub: typeof hello.ikDhPub === 'string' ? hello.ikDhPub : undefined,
  };
}

async function importBundlePins(bundle: BundleBody): Promise<void> {
  const entries = [...(bundle.pins ?? []), ...(bundle.verifiedPeers ?? [])];
  for (const item of entries) {
    if (!item.userId || !item.genesisCommitment) continue;
    const existing = await getPin(item.userId);
    const verifiedAt = item.verifiedAt ?? existing?.verifiedAt ?? new Date().toISOString();
    const nextPin: PinnedPeer =
      existing && existing.genesisCommitment === item.genesisCommitment
        ? {
            ...existing,
            verifiedAt,
          }
        : {
            userId: item.userId,
            genesisCommitment: item.genesisCommitment,
            verifiedAt,
            headSeq: typeof item.headSeq === 'number' ? item.headSeq : 0,
            headHash: typeof item.headHash === 'string' ? item.headHash : '',
            entryHashes: Array.isArray(item.entryHashes) ? item.entryHashes : [],
          };
    await pinPeer(nextPin).catch(() => {});
  }
}

export interface QrLoginE2eePending {
  ikSig: CryptoKeyPair;
  ikDh: CryptoKeyPair;
  ikSigPub: Uint8Array;
  ikDhPub: Uint8Array;
  pairSecret: Uint8Array;
  deviceName: string;
  platform: 'web' | 'desktop';
}

export async function beginQrLoginE2ee(): Promise<QrLoginE2eePending> {
  const { ikSig, ikDh, ikSigPub, ikDhPub } = await generateKeys();
  return {
    ikSig,
    ikDh,
    ikSigPub,
    ikDhPub,
    pairSecret: randomBytes(PAIR_SECRET_BYTES),
    deviceName: deviceName(),
    platform: platform(),
  };
}

export async function approveQrLoginE2ee(
  pending: QrScanE2eePending,
  pairSecret: Uint8Array,
): Promise<QrApproveE2eePayload | null> {
  const identity = await loadIdentity();
  if (!identity) return null;

  const list = await getMyDevices();
  await verifyList(list);
  const prevHash = list.head
    ? fromBase64(list.head.entryHash)
    : pending.logHead
      ? fromBase64(pending.logHead.entryHash)
      : null;

  const newIkSigPub = fromBase64(pending.ikSigPub);
  const newIkDhPub = fromBase64(pending.ikDhPub);
  const payload = addDeviceStatementBytes(
    { userId: identity.userId, ikSigPub: newIkSigPub, ikDhPub: newIkDhPub },
    pending.transferId,
  );
  const authorizationSig = await sign(identity.ikSig.privateKey, payload);
  const entryHash = await logEntryHash(prevHash, payload);
  const entrySig = await sign(identity.ikSig.privateKey, logSignatureBytes(entryHash));

  const recipient = await importAgreementPublicKey(newIkDhPub);
  const shared = new Uint8Array(
    await crypto.subtle.deriveBits({ name: 'ECDH', public: recipient }, identity.ikDh.privateKey, 256),
  );
  const bundleKey = await transferBundleKey(shared, pairSecret);

  const keys = await allEpochKeys();
  const verifiedPins = (await allPins()).filter((p) => p.verifiedAt !== null);
  const body: BundleBody = {
    keys: keys.map((entry) => ({
      channelId: entry.channelId,
      epoch: entry.epoch,
      key: toBase64(entry.key),
    })),
    pins: verifiedPins,
  };
  const sealed = await sealJson(bundleKey, body);

  return {
    transferId: pending.transferId,
    authorizedBy: identity.deviceId,
    authorizationSig: toBase64(authorizationSig),
    log: {
      payload: toBase64(payload),
      prevHash: prevHash ? toBase64(prevHash) : null,
      entryHash: toBase64(entryHash),
      signature: toBase64(entrySig),
    },
    encryptedBundle: toBase64(sealed),
    ephemeralPub: toBase64(identity.ikDhPub),
  };
}

export async function completeQrLoginE2ee(
  pending: QrLoginE2eePending,
  userId: string,
  transfer: QrPollE2eeTransfer,
): Promise<void> {
  const bundleSig = await sign(
    pending.ikSig.privateKey,
    deviceBundleBytes({ userId, ikSigPub: pending.ikSigPub, ikDhPub: pending.ikDhPub }),
  );

  const device = await enrolAuthorizedDevice({
    name: pending.deviceName,
    platform: pending.platform,
    ikSigPub: toBase64(pending.ikSigPub),
    ikDhPub: toBase64(pending.ikDhPub),
    bundleSig: toBase64(bundleSig),
    transferId: transfer.transferId,
    grant: transfer.grant,
    authorizedBy: transfer.authorizedBy,
    authorizationSig: transfer.authorizationSig,
    log: transfer.log,
  });

  let rawBlob: Uint8Array | null = null;
  for (let attempt = 0; attempt < 5; attempt += 1) {
    try {
      const res = await takeTransferBlob(transfer.transferId, 'bundle');
      rawBlob = fromBase64(res.blob);
      break;
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 400));
    }
  }

  if (rawBlob) {
    const candidatePeerKeys: string[] = [];
    let sealedBytes = rawBlob;

    try {
      const asText = decoder.decode(rawBlob);
      if (asText.startsWith('{')) {
        const wrapper = JSON.parse(asText) as {
          ephemeralPub?: string;
          bundle?: string;
          ciphertext?: string;
        };
        if (typeof wrapper.ephemeralPub === 'string') {
          candidatePeerKeys.push(wrapper.ephemeralPub);
        }
        const inner = wrapper.bundle ?? wrapper.ciphertext;
        if (typeof inner === 'string') {
          sealedBytes = fromBase64(inner);
        }
      }
    } catch {
    }

    if (transfer.ephemeralPub) candidatePeerKeys.push(transfer.ephemeralPub);
    if (transfer.approverIkDhPub) candidatePeerKeys.push(transfer.approverIkDhPub);

    const list = await getMyDevices().catch(() => null);
    const approver = list?.devices.find((d) => d.id === transfer.authorizedBy);
    if (approver?.ikDhPub) candidatePeerKeys.push(approver.ikDhPub);

    const uniqueKeys = [...new Set(candidatePeerKeys)];
    let opened: BundleBody | null = null;
    for (const pubB64 of uniqueKeys) {
      try {
        const peerPub = await importAgreementPublicKey(fromBase64(pubB64));
        const shared = new Uint8Array(
          await crypto.subtle.deriveBits({ name: 'ECDH', public: peerPub }, pending.ikDh.privateKey, 256),
        );
        const key = await transferBundleKey(shared, pending.pairSecret);
        opened = await openJson<BundleBody>(key, sealedBytes);
        break;
      } catch {
      }
    }

    if (opened) {
      for (const entry of opened.keys ?? []) {
        await saveEpochKey(entry.channelId, entry.epoch, fromBase64(entry.key));
      }
      await importBundlePins(opened);
    }
  }

  await saveIdentity({
    userId,
    deviceId: device.id,
    identityGeneration: '',
    ikSig: pending.ikSig,
    ikDh: pending.ikDh,
    ikSigPub: pending.ikSigPub,
    ikDhPub: pending.ikDhPub,
  });
  await forgetOwnPin(userId);
  await selfMonitor(userId);
  await markDeviceSeenSafely(device.id);
}