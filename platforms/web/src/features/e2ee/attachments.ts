import {
  bytesToBase64,
  decodeThumbHashToDataURL,
  fromBase64,
  openFile,
  rgbaToThumbHash,
  sealFile,
  toBase64,
  type SealedAttachmentRef,
} from '@orangchat/shared';

const refs = new Map<string, SealedAttachmentRef>();

type SealedBlobRef = Pick<
  SealedAttachmentRef,
  'fileId' | 'attachmentId' | 'key' | 'nonce' | 'contentType'
>;

export function rememberSealedAttachments(list: readonly SealedAttachmentRef[] | undefined): void {
  for (const ref of list ?? []) {
    refs.set(ref.attachmentId, ref);
    if (ref.thumb)
      refs.set(ref.thumb.attachmentId, { ...ref, ...ref.thumb, filename: ref.filename });
  }
}

export function sealedAttachmentsOf(attachmentId: string): SealedAttachmentRef | null {
  return refs.get(attachmentId) ?? null;
}

export function isSealedThumbnail(attachmentId: string): boolean {
  const ref = refs.get(attachmentId);
  return ref?.thumb?.attachmentId === attachmentId;
}

const objectUrls = new Map<string, Promise<string>>();

async function fetchSealed(ref: SealedBlobRef, url: string): Promise<Blob> {
  const response = await fetch(url, { credentials: 'include' });
  if (!response.ok) throw new Error('This attachment could not be downloaded.');
  const ciphertext = new Uint8Array(await response.arrayBuffer());
  const plaintext = await openFile(
    fromBase64(ref.key),
    fromBase64(ref.nonce),
    ref.fileId,
    ciphertext,
  );
  return new Blob([plaintext.slice().buffer], { type: ref.contentType });
}

export async function fetchDecryptedBlob(ref: SealedBlobRef, url: string): Promise<Blob> {
  return fetchSealed(ref, url);
}

export function clearSealedAttachmentCache(): void {
  refs.clear();
  for (const pending of objectUrls.values()) {
    void pending.then((url) => URL.revokeObjectURL(url)).catch(() => {});
  }
  objectUrls.clear();
}

export function sealedObjectUrl(ref: SealedBlobRef, url: string): Promise<string> {
  const existing = objectUrls.get(ref.attachmentId);
  if (existing) return existing;
  const created = fetchSealed(ref, url).then((blob) => URL.createObjectURL(blob));
  objectUrls.set(ref.attachmentId, created);
  created.catch(() => objectUrls.delete(ref.attachmentId));
  return created;
}

export const MAX_INLINE_SEALED = 64 * 1024 * 1024;

export interface SealedUpload {
  file: File;
  fileId: string;
  key: string;
  nonce: string;
}

export async function sealForUpload(bytes: Uint8Array): Promise<SealedUpload> {
  const sealed = await sealFile(bytes);
  return {
    file: new File([sealed.bytes.slice().buffer], 'sealed.ocf', {
      type: 'application/octet-stream',
    }),
    fileId: sealed.fileId,
    key: toBase64(sealed.key),
    nonce: toBase64(sealed.nonce),
  };
}

export interface LocalPreview {
  width: number;
  height: number;
  thumbhash?: string;
}

const THUMBHASH_MAX_EDGE = 100;

export function computeThumbHash(
  source: CanvasImageSource,
  width: number,
  height: number,
): string | undefined {
  if (width <= 0 || height <= 0) return undefined;
  try {
    const scale = Math.min(1, THUMBHASH_MAX_EDGE / Math.max(width, height));
    const w = Math.max(1, Math.round(width * scale));
    const h = Math.max(1, Math.round(height * scale));
    const canvas = document.createElement('canvas');
    canvas.width = w;
    canvas.height = h;
    const context = canvas.getContext('2d', { willReadFrequently: true });
    if (!context) return undefined;
    context.drawImage(source, 0, 0, w, h);
    const { data } = context.getImageData(0, 0, w, h);
    const hash = rgbaToThumbHash(w, h, data);
    return bytesToBase64(hash);
  } catch {
    return undefined;
  }
}

const thumbHashUrlCache = new Map<string, string>();
const MAX_THUMBHASH_CACHE = 512;

export function thumbHashDataUrl(thumbhash: string | null | undefined): string | undefined {
  if (!thumbhash) return undefined;
  const cached = thumbHashUrlCache.get(thumbhash);
  if (cached) return cached;
  const decoded = decodeThumbHashToDataURL(thumbhash);
  if (!decoded) return undefined;
  if (thumbHashUrlCache.size >= MAX_THUMBHASH_CACHE) {
    const oldest = thumbHashUrlCache.keys().next().value;
    if (oldest !== undefined) thumbHashUrlCache.delete(oldest);
  }
  thumbHashUrlCache.set(thumbhash, decoded);
  return decoded;
}

export function blurDataUrl(blur: string | undefined): string | undefined {
  return blur ? `data:image/jpeg;base64,${blur}` : undefined;
}

export async function makePreview(file: File): Promise<LocalPreview | null> {
  if (!file.type.startsWith('image/')) return null;
  if (typeof createImageBitmap !== 'function') return null;

  let bitmap: ImageBitmap;
  try {
    bitmap = await createImageBitmap(file);
  } catch {
    return null;
  }

  try {
    return {
      width: bitmap.width,
      height: bitmap.height,
      thumbhash: computeThumbHash(bitmap, bitmap.width, bitmap.height),
    };
  } finally {
    bitmap.close();
  }
}

export async function imageSize(file: File): Promise<{ width: number; height: number } | null> {
  if (!file.type.startsWith('image/')) return null;
  if (typeof createImageBitmap !== 'function') return null;
  try {
    const bitmap = await createImageBitmap(file);
    const size = { width: bitmap.width, height: bitmap.height };
    bitmap.close();
    return size;
  } catch {
    return null;
  }
}