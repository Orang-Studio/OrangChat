import { describe, expect, it, vi } from 'vitest';
import { makeVideoPreview } from './attachments';
import {
  isSealedThumbnail,
  rememberSealedAttachments,
  sealedAttachmentsOf,
} from '../e2ee/attachments';

vi.mock('../auth/session', () => ({ refreshSession: vi.fn() }));

describe('sealed media preview metadata', () => {
  it('keeps a sealed video thumbnail linked to its main attachment', () => {
    const ref = {
      fileId: 'video-file',
      attachmentId: 'video-row',
      key: 'video-key',
      nonce: 'video-nonce',
      filename: 'clip.mp4',
      contentType: 'video/mp4',
      size: 1234,
      duration: 41.25,
      thumb: {
        fileId: 'thumb-file',
        attachmentId: 'thumb-row',
        key: 'thumb-key',
        nonce: 'thumb-nonce',
        contentType: 'image/webp',
        size: 456,
      },
    } as const;

    rememberSealedAttachments([ref]);

    expect(sealedAttachmentsOf('video-row')?.duration).toBe(41.25);
    expect(sealedAttachmentsOf('thumb-row')?.attachmentId).toBe('thumb-row');
    expect(isSealedThumbnail('thumb-row')).toBe(true);
  });
});

describe('video preview input', () => {
  it('skips a file with an explicit non-video MIME type', async () => {
    const file = new File(['sample'], 'clip.mp4', { type: 'text/plain' });
    await expect(makeVideoPreview(file)).resolves.toEqual({ preview: null });
  });

  it('loads an untyped MP4 through a temporary video URL and releases it', async () => {
    const createUrl = vi.spyOn(URL, 'createObjectURL');
    const revokeUrl = vi.spyOn(URL, 'revokeObjectURL');
    const video = {
      duration: 3,
      videoWidth: 0,
      videoHeight: 0,
      seekable: { length: 0 },
      onloadedmetadata: null as (() => void) | null,
      set src(value: string) {
        expect(value.startsWith('blob:')).toBe(true);
        this.onloadedmetadata?.();
      },
    };
    vi.stubGlobal('document', { createElement: () => video });
    try {
      const file = new File(['sample'], 'clip.mp4');
      await expect(makeVideoPreview(file)).resolves.toEqual({ duration: 3, preview: null });
      expect(createUrl.mock.calls[0]?.[0]).toHaveProperty('type', 'video/mp4');
      expect(revokeUrl).toHaveBeenCalledWith(createUrl.mock.results[0]?.value);
    } finally {
      vi.unstubAllGlobals();
      createUrl.mockRestore();
      revokeUrl.mockRestore();
    }
  });
});