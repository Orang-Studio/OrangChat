import { describe, expect, it } from 'vitest';
import {
  base64ToBytes,
  bytesToBase64,
  decodeThumbHashToDataURL,
  rgbaToThumbHash,
  thumbHashToApproximateAspectRatio,
  thumbHashToAverageRGBA,
  thumbHashToDataURL,
  thumbHashToRGBA,
} from './thumbhash.js';

describe('thumbhash', () => {
  it('round-trips a solid orange landscape image', () => {
    const w = 32;
    const h = 16;
    const rgba = new Uint8Array(w * h * 4);
    for (let i = 0; i < w * h; i += 1) {
      rgba[i * 4] = 255;
      rgba[i * 4 + 1] = 106;
      rgba[i * 4 + 2] = 26;
      rgba[i * 4 + 3] = 255;
    }

    const hash = rgbaToThumbHash(w, h, rgba);
    expect(hash.length).toBeGreaterThanOrEqual(5);

    const ratio = thumbHashToApproximateAspectRatio(hash);
    expect(ratio).toBeGreaterThan(1.4);

    const avg = thumbHashToAverageRGBA(hash);
    expect(avg.r).toBeGreaterThan(0.9);
    expect(avg.g).toBeGreaterThan(0.3);
    expect(avg.g).toBeLessThan(0.55);
    expect(avg.b).toBeLessThan(0.2);
    expect(avg.a).toBe(1);

    const decoded = thumbHashToRGBA(hash);
    expect(decoded.w).toBe(32);
    expect(decoded.h).toBeGreaterThan(0);
    expect(decoded.rgba.length).toBe(decoded.w * decoded.h * 4);

    const url = thumbHashToDataURL(hash);
    expect(url.startsWith('data:image/png;base64,')).toBe(true);
    const png = base64ToBytes(url.slice('data:image/png;base64,'.length));
    expect(Array.from(png.slice(0, 8))).toEqual([137, 80, 78, 71, 13, 10, 26, 10]);

    const b64 = bytesToBase64(hash);
    expect(decodeThumbHashToDataURL(b64)).toBe(url);
  });

  it('handles alpha and invalid inputs gracefully', () => {
    const w = 8;
    const h = 8;
    const rgba = new Uint8Array(w * h * 4);
    for (let i = 0; i < w * h; i += 1) {
      rgba[i * 4] = 40;
      rgba[i * 4 + 1] = 180;
      rgba[i * 4 + 2] = 220;
      rgba[i * 4 + 3] = i < 32 ? 128 : 255;
    }
    const hash = rgbaToThumbHash(w, h, rgba);
    const avg = thumbHashToAverageRGBA(hash);
    expect(avg.a).toBeLessThan(1);
    expect(decodeThumbHashToDataURL('')).toBeNull();
    expect(decodeThumbHashToDataURL('not-valid-base64!!!')).toBeNull();
  });
});