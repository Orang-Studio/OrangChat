import {
  fromBase64,
  importAgreementPublicKey,
  openVault,
  randomBytes,
  sealVault,
  storageEnvelopeBytes,
  storageWrapLabel,
  toBase64,
  toHex,
  unwrapConversationKey,
  verifySig,
  wrapConversationKey,
  type E2eeDevice,
} from '@orangchat/shared';
import { api, ApiError } from '../../lib/api';
import { useAuthStore } from '../../stores/auth';
import { getMyDevices } from './api';
import { IdentityError, sign, verifyList } from './identity';
import { loadIdentity, type LocalIdentity } from './keystore';

interface Envelope {
  createdBy: string;
  ephemeralPub: string;
  wrapNonce: string;
  wrapped: string;
  signature: string;
}

interface StorageKeyState {
  keyId: string | null;
  envelope: Envelope | null;
  deviceIds: string[];
}

export interface StorageKey {
  keyId: string;
  key: Uint8Array;
}

const isConflict = (err: unknown) => err instanceof ApiError && err.status === 409;

async function verifiedDevices(): Promise<E2eeDevice[]> {
  const list = await getMyDevices();
  const verified = await verifyList(list);
  return list.devices.filter((d) => verified.authorizedDeviceIds.includes(d.id));
}

async function wrapFor(
  identity: LocalIdentity,
  keyId: string,
  key: Uint8Array,
  devices: readonly E2eeDevice[],
) {
  return Promise.all(
    devices.map(async (device) => {
      const pub = await importAgreementPublicKey(fromBase64(device.ikDhPub));
      const wrap = await wrapConversationKey(key, storageWrapLabel(keyId), device.id, pub);
      const signature = await sign(
        identity.ikSig.privateKey,
        storageEnvelopeBytes(keyId, device.id, wrap),
      );
      return {
        deviceId: device.id,
        createdBy: identity.deviceId,
        ephemeralPub: toBase64(wrap.ephemeralPub),
        wrapNonce: toBase64(wrap.wrapNonce),
        wrapped: toBase64(wrap.wrapped),
        signature: toBase64(signature),
      };
    }),
  );
}

async function open(
  identity: LocalIdentity,
  keyId: string,
  envelope: Envelope,
  devices: readonly E2eeDevice[],
): Promise<Uint8Array> {
  const wrap = {
    ephemeralPub: fromBase64(envelope.ephemeralPub),
    wrapNonce: fromBase64(envelope.wrapNonce),
    wrapped: fromBase64(envelope.wrapped),
  };
  const creator = devices.find((d) => d.id === envelope.createdBy);
  const signed =
    creator &&
    (await verifySig(
      fromBase64(creator.ikSigPub),
      storageEnvelopeBytes(keyId, identity.deviceId, wrap),
      fromBase64(envelope.signature),
    ));
  if (!signed) throw new IdentityError('The storage key was not wrapped by one of your devices.');
  return unwrapConversationKey(identity.ikDh.privateKey, storageWrapLabel(keyId), identity.deviceId, wrap);
}

async function resolve(): Promise<StorageKey | null> {
  const identity = await loadIdentity();
  if (!identity) return null;
  for (let attempt = 0; attempt < 3; attempt++) {
    const [state, devices] = await Promise.all([
      api<StorageKeyState>(`/e2ee/storage-key?deviceId=${encodeURIComponent(identity.deviceId)}`),
      verifiedDevices(),
    ]);
    if (state.keyId && state.envelope) {
      const key = await open(identity, state.keyId, state.envelope, devices);
      const missing = devices.filter((d) => !state.deviceIds.includes(d.id));
      if (missing.length > 0) {
        const envelopes = await wrapFor(identity, state.keyId, key, missing);
        await api('/e2ee/storage-key', { method: 'POST', json: { keyId: state.keyId, envelopes } }).catch(
          () => {},
        );
      }
      return { keyId: state.keyId, key };
    }
    if (state.keyId) return null;

    const keyId = toHex(randomBytes(16));
    const key = randomBytes(32);
    try {
      const envelopes = await wrapFor(identity, keyId, key, devices);
      await api('/e2ee/storage-key', { method: 'POST', json: { keyId, envelopes } });
      return { keyId, key };
    } catch (err) {
      if (!isConflict(err)) throw err;
    }
  }
  return null;
}

let cached: Promise<StorageKey | null> | null = null;
let cachedFor: string | undefined;

export function storageKey(): Promise<StorageKey | null> {
  const userId = useAuthStore.getState().user?.id;
  if (userId !== cachedFor) [cached, cachedFor] = [null, userId];
  cached ??= resolve().then(
    (key) => {
      if (!key) cached = null;
      return key;
    },
    (err: unknown) => {
      cached = null;
      throw err;
    },
  );
  return cached;
}

export function shareStorageKey(): Promise<StorageKey | null> {
  cached = null;
  return storageKey();
}

export function forgetStorageKey(): void {
  cached = null;
}

interface VaultEntry {
  keyId: string | null;
  data: string | null;
  version: number;
}

const textDecoder = new TextDecoder();
const textEncoder = new TextEncoder();

async function readEntry(sk: StorageKey, name: string): Promise<{ value: unknown; version: number }> {
  const entry = await api<VaultEntry>(`/me/vault/${name}`);
  if (!entry.data || entry.keyId !== sk.keyId) return { value: null, version: entry.version };
  const plain = await openVault(sk.key, sk.keyId, name, fromBase64(entry.data));
  return { value: JSON.parse(textDecoder.decode(plain)) as unknown, version: entry.version };
}

export async function readVault(name: string): Promise<{ value: unknown } | null> {
  const sk = await storageKey();
  if (!sk) return null;
  return { value: (await readEntry(sk, name)).value };
}

export async function updateVault<T>(name: string, change: (current: unknown) => T): Promise<T | null> {
  for (let attempt = 0; attempt < 5; attempt++) {
    const sk = await storageKey();
    if (!sk) return null;
    const { value, version } = await readEntry(sk, name);
    const next = change(value);
    const sealed = await sealVault(sk.key, sk.keyId, name, textEncoder.encode(JSON.stringify(next)));
    try {
      await api(`/me/vault/${name}`, {
        method: 'PUT',
        json: { keyId: sk.keyId, data: toBase64(sealed), ifVersion: version },
      });
      return next;
    } catch (err) {
      if (!isConflict(err)) throw err;
      forgetStorageKey();
    }
  }
  throw new Error('Could not save; please try again.');
}