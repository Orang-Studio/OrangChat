
const { PI, cos, max, min, round, abs } = Math;

function clamp01(x: number): number {
  return min(max(x, 0), 1);
}

export function rgbaToThumbHash(w: number, h: number, rgba: ArrayLike<number>): Uint8Array {
  if (w <= 0 || h <= 0 || w > 100 || h > 100) {
    throw new Error(`${w}x${h} doesn't fit in 100x100`);
  }

  let avg_r = 0;
  let avg_g = 0;
  let avg_b = 0;
  let avg_a = 0;

  for (let i = 0, j = 0; i < w * h; i += 1, j += 4) {
    const alpha = (rgba[j + 3] ?? 255) / 255;
    avg_r += (alpha / 255) * (rgba[j] ?? 0);
    avg_g += (alpha / 255) * (rgba[j + 1] ?? 0);
    avg_b += (alpha / 255) * (rgba[j + 2] ?? 0);
    avg_a += alpha;
  }
  if (avg_a > 0) {
    avg_r /= avg_a;
    avg_g /= avg_a;
    avg_b /= avg_a;
  }

  const hasAlpha = avg_a < w * h;
  const l_limit = hasAlpha ? 5 : 7;
  const lx = max(1, round((l_limit * w) / max(w, h)));
  const ly = max(1, round((l_limit * h) / max(w, h)));
  const l = new Float32Array(w * h);
  const p = new Float32Array(w * h);
  const q = new Float32Array(w * h);
  const a = new Float32Array(w * h);

  for (let i = 0, j = 0; i < w * h; i += 1, j += 4) {
    const alpha = (rgba[j + 3] ?? 255) / 255;
    const r = avg_r * (1 - alpha) + (alpha / 255) * (rgba[j] ?? 0);
    const g = avg_g * (1 - alpha) + (alpha / 255) * (rgba[j + 1] ?? 0);
    const b = avg_b * (1 - alpha) + (alpha / 255) * (rgba[j + 2] ?? 0);
    l[i] = (r + g + b) / 3;
    p[i] = (r + g) / 2 - b;
    q[i] = r - g;
    a[i] = alpha;
  }

  const encodeChannel = (
    channel: Float32Array,
    nx: number,
    ny: number,
  ): [number, number[], number] => {
    let dc = 0;
    const ac: number[] = [];
    let scale = 0;
    const fx = new Float32Array(w);
    for (let cy = 0; cy < ny; cy += 1) {
      for (let cx = 0; cx * ny < nx * (ny - cy); cx += 1) {
        let f = 0;
        for (let x = 0; x < w; x += 1) fx[x] = cos((PI / w) * cx * (x + 0.5));
        for (let y = 0; y < h; y += 1) {
          const fy = cos((PI / h) * cy * (y + 0.5));
          const row = y * w;
          for (let x = 0; x < w; x += 1) {
            f += channel[row + x]! * fx[x]! * fy;
          }
        }
        f /= w * h;
        if (cx > 0 || cy > 0) {
          ac.push(f);
          scale = max(scale, abs(f));
        } else {
          dc = f;
        }
      }
    }
    if (scale > 0) {
      for (let i = 0; i < ac.length; i += 1) {
        ac[i] = 0.5 + (0.5 / scale) * ac[i]!;
      }
    }
    return [dc, ac, scale];
  };

  const [l_dc, l_ac, l_scale] = encodeChannel(l, max(3, lx), max(3, ly));
  const [p_dc, p_ac, p_scale] = encodeChannel(p, 3, 3);
  const [q_dc, q_ac, q_scale] = encodeChannel(q, 3, 3);
  const [a_dc, a_ac, a_scale] = hasAlpha ? encodeChannel(a, 5, 5) : [1, [], 0];

  const isLandscape = w > h;
  const header24 =
    round(63 * l_dc) |
    (round(31.5 + 31.5 * p_dc) << 6) |
    (round(31.5 + 31.5 * q_dc) << 12) |
    (round(31 * l_scale) << 18) |
    ((hasAlpha ? 1 : 0) << 23);
  const header16 =
    (isLandscape ? ly : lx) |
    (round(63 * p_scale) << 3) |
    (round(63 * q_scale) << 9) |
    ((isLandscape ? 1 : 0) << 15);

  const hash: number[] = [
    header24 & 255,
    (header24 >> 8) & 255,
    header24 >> 16,
    header16 & 255,
    header16 >> 8,
  ];
  if (hasAlpha) {
    hash.push(round(15 * a_dc) | (round(15 * a_scale) << 4));
  }

  const ac_start = hasAlpha ? 6 : 5;
  let ac_index = 0;
  const channels = hasAlpha ? [l_ac, p_ac, q_ac, a_ac] : [l_ac, p_ac, q_ac];
  for (const ac of channels) {
    for (const f of ac) {
      const slot = ac_start + (ac_index >> 1);
      hash[slot] = (hash[slot] ?? 0) | (round(15 * f) << ((ac_index & 1) << 2));
      ac_index += 1;
    }
  }
  return new Uint8Array(hash);
}

export function thumbHashToRGBA(hash: ArrayLike<number>): {
  w: number;
  h: number;
  rgba: Uint8Array;
} {
  if (hash.length < 5) {
    throw new Error('thumbhash: input is too short');
  }

  const header24 = (hash[0]! & 255) | ((hash[1]! & 255) << 8) | ((hash[2]! & 255) << 16);
  const header16 = (hash[3]! & 255) | ((hash[4]! & 255) << 8);

  const l_dc = (header24 & 63) / 63;
  const p_dc = ((header24 >> 6) & 63) / 31.5 - 1;
  const q_dc = ((header24 >> 12) & 63) / 31.5 - 1;
  const l_scale = ((header24 >> 18) & 31) / 31;
  const hasAlpha = (header24 >> 23) !== 0;

  const p_scale = ((header16 >> 3) & 63) / 63;
  const q_scale = ((header16 >> 9) & 63) / 63;
  const isLandscape = (header16 >> 15) !== 0;

  const lx = max(3, isLandscape ? (hasAlpha ? 5 : 7) : header16 & 7);
  const ly = max(3, isLandscape ? header16 & 7 : hasAlpha ? 5 : 7);
  const a_dc = hasAlpha ? ((hash[5] ?? 0) & 15) / 15 : 1;
  const a_scale = (((hash[5] ?? 0) >> 4) & 15) / 15;

  const ac_start = hasAlpha ? 6 : 5;
  let ac_index = 0;
  const decodeChannel = (nx: number, ny: number, scale: number): number[] => {
    const ac: number[] = [];
    for (let cy = 0; cy < ny; cy += 1) {
      for (let cx = cy > 0 ? 0 : 1; cx * ny < nx * (ny - cy); cx += 1) {
        const byte = hash[ac_start + (ac_index >> 1)] ?? 0;
        const nibble = (byte >> ((ac_index & 1) << 2)) & 15;
        ac.push((nibble / 7.5 - 1) * scale);
        ac_index += 1;
      }
    }
    return ac;
  };

  const l_ac = decodeChannel(lx, ly, l_scale);
  const p_ac = decodeChannel(3, 3, p_scale * 1.25);
  const q_ac = decodeChannel(3, 3, q_scale * 1.25);
  const a_ac = hasAlpha ? decodeChannel(5, 5, a_scale) : [];

  const ratio = thumbHashToApproximateAspectRatio(hash);
  const w = max(1, round(ratio > 1 ? 32 : 32 * ratio));
  const h = max(1, round(ratio > 1 ? 32 / ratio : 32));
  const rgba = new Uint8Array(w * h * 4);
  const fx = new Float32Array(max(lx, 5));
  const fy = new Float32Array(max(ly, 5));

  for (let y = 0, i = 0; y < h; y += 1) {
    for (let x = 0; x < w; x += 1, i += 4) {
      let l = l_dc;
      let p = p_dc;
      let q = q_dc;
      let a = a_dc;

      for (let cx = 0, n = max(lx, hasAlpha ? 5 : 3); cx < n; cx += 1) {
        fx[cx] = cos((PI / w) * (x + 0.5) * cx);
      }
      for (let cy = 0, n = max(ly, hasAlpha ? 5 : 3); cy < n; cy += 1) {
        fy[cy] = cos((PI / h) * (y + 0.5) * cy);
      }

      for (let cy = 0, j = 0; cy < ly; cy += 1) {
        const fy2 = fy[cy]! * 2;
        for (let cx = cy > 0 ? 0 : 1; cx * ly < lx * (ly - cy); cx += 1, j += 1) {
          l += l_ac[j]! * fx[cx]! * fy2;
        }
      }

      for (let cy = 0, j = 0; cy < 3; cy += 1) {
        const fy2 = fy[cy]! * 2;
        for (let cx = cy > 0 ? 0 : 1; cx < 3 - cy; cx += 1, j += 1) {
          const f = fx[cx]! * fy2;
          p += p_ac[j]! * f;
          q += q_ac[j]! * f;
        }
      }

      if (hasAlpha) {
        for (let cy = 0, j = 0; cy < 5; cy += 1) {
          const fy2 = fy[cy]! * 2;
          for (let cx = cy > 0 ? 0 : 1; cx < 5 - cy; cx += 1, j += 1) {
            a += a_ac[j]! * fx[cx]! * fy2;
          }
        }
      }

      const b = l - (2 / 3) * p;
      const r = (3 * l - b + q) / 2;
      const g = r - q;
      rgba[i] = round(255 * clamp01(r));
      rgba[i + 1] = round(255 * clamp01(g));
      rgba[i + 2] = round(255 * clamp01(b));
      rgba[i + 3] = round(255 * clamp01(a));
    }
  }

  return { w, h, rgba };
}

export function thumbHashToAverageRGBA(hash: ArrayLike<number>): {
  r: number;
  g: number;
  b: number;
  a: number;
} {
  if (hash.length < 5) {
    throw new Error('thumbhash: input is too short');
  }
  const header = (hash[0]! & 255) | ((hash[1]! & 255) << 8) | ((hash[2]! & 255) << 16);
  const l = (header & 63) / 63;
  const p = ((header >> 6) & 63) / 31.5 - 1;
  const q = ((header >> 12) & 63) / 31.5 - 1;
  const hasAlpha = (header >> 23) !== 0;
  const a = hasAlpha ? ((hash[5] ?? 0) & 15) / 15 : 1;
  const b = l - (2 / 3) * p;
  const r = (3 * l - b + q) / 2;
  const g = r - q;
  return {
    r: clamp01(r),
    g: clamp01(g),
    b: clamp01(b),
    a: clamp01(a),
  };
}

export function thumbHashToApproximateAspectRatio(hash: ArrayLike<number>): number {
  if (hash.length < 5) {
    throw new Error('thumbhash: input is too short');
  }
  const header = (hash[3]! & 255) | ((hash[4]! & 255) << 8);
  const hasAlpha = ((hash[2]! & 255) & 0x80) !== 0;
  const isLandscape = (header & 0x8000) !== 0;
  const lx = isLandscape ? (hasAlpha ? 5 : 7) : header & 7;
  const ly = isLandscape ? header & 7 : hasAlpha ? 5 : 7;
  return max(1, lx) / max(1, ly);
}

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let i = 0; i < 256; i += 1) {
    let c = i;
    for (let k = 0; k < 8; k += 1) {
      c = (c & 1) !== 0 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    }
    table[i] = c >>> 0;
  }
  return table;
})();

export function bytesToBase64(bytes: Uint8Array): string {
  if (typeof btoa === 'function') {
    let binary = '';
    for (let i = 0; i < bytes.length; i += 1) {
      binary += String.fromCharCode(bytes[i]!);
    }
    return btoa(binary);
  }
  const Buf = (globalThis as { Buffer?: { from(data: Uint8Array): { toString(enc: string): string } } })
    .Buffer;
  if (Buf) {
    return Buf.from(bytes).toString('base64');
  }
  throw new Error('thumbhash: base64 encoding is unavailable in this environment');
}

export function base64ToBytes(b64: string): Uint8Array {
  const normalized = b64.trim().replace(/-/g, '+').replace(/_/g, '/');
  const padded =
    normalized.length % 4 === 0
      ? normalized
      : normalized + '='.repeat(4 - (normalized.length % 4));
  if (typeof atob === 'function') {
    const binary = atob(padded);
    const out = new Uint8Array(binary.length);
    for (let i = 0; i < binary.length; i += 1) {
      out[i] = binary.charCodeAt(i);
    }
    return out;
  }
  const Buf = (
    globalThis as {
      Buffer?: { from(data: string, enc: string): Uint8Array };
    }
  ).Buffer;
  if (Buf) {
    return new Uint8Array(Buf.from(padded, 'base64'));
  }
  throw new Error('thumbhash: base64 decoding is unavailable in this environment');
}

export function rgbaToDataURL(w: number, h: number, rgba: ArrayLike<number>): string {
  const row = w * 4 + 1;
  const rawLen = row * h;
  if (rawLen > 65535) {
    throw new Error('thumbhash: image exceeds uncompressed PNG block size');
  }
  const idat = 11 + rawLen;

  const header = [
    137, 80, 78, 71, 13, 10, 26, 10,
    0, 0, 0, 13, 73, 72, 68, 82,
    0, 0, (w >> 8) & 255, w & 255,
    0, 0, (h >> 8) & 255, h & 255,
    8, 6, 0, 0, 0,
    0, 0, 0, 0,
    (idat >>> 24) & 255, (idat >>> 16) & 255, (idat >>> 8) & 255, idat & 255,
    73, 68, 65, 84,
    0x78, 0x01, 0x01,
    rawLen & 255, (rawLen >> 8) & 255,
    ~rawLen & 255, (~rawLen >> 8) & 255,
  ];
  const out = new Uint8Array(header.length + rawLen + 4 + 4 + 12);
  out.set(header, 0);

  let a = 1;
  let b = 0;
  let at = header.length;
  for (let y = 0; y < h; y += 1) {
    out[at] = 0;
    at += 1;
    b = (b + a) % 65521;
    const srcRow = y * w * 4;
    for (let x = 0; x < w * 4; x += 1) {
      const value = (rgba[srcRow + x] ?? 0) & 255;
      out[at] = value;
      at += 1;
      a = (a + value) % 65521;
      b = (b + a) % 65521;
    }
  }

  // adler-32 checksum
  out[at] = (b >>> 8) & 255;
  out[at + 1] = b & 255;
  out[at + 2] = (a >>> 8) & 255;
  out[at + 3] = a & 255;
  at += 4;

  const idatCrcPos = at;
  at += 4;
  const iend = [0, 0, 0, 0, 73, 69, 78, 68, 174, 66, 96, 130];
  out.set(iend, at);

  const crcRanges: [number, number][] = [
    [12, 29],
    [37, idatCrcPos],
  ];
  for (const [start, end] of crcRanges) {
    let c = 0xffffffff;
    for (let i = start; i < end; i += 1) {
      c = CRC_TABLE[(c ^ out[i]!) & 255]! ^ (c >>> 8);
    }
    c = (c ^ 0xffffffff) >>> 0;
    out[end] = (c >>> 24) & 255;
    out[end + 1] = (c >>> 16) & 255;
    out[end + 2] = (c >>> 8) & 255;
    out[end + 3] = c & 255;
  }

  return `data:image/png;base64,${bytesToBase64(out)}`;
}

export function thumbHashToDataURL(hash: ArrayLike<number>): string {
  const { w, h, rgba } = thumbHashToRGBA(hash);
  return rgbaToDataURL(w, h, rgba);
}

export function decodeThumbHashToDataURL(b64: string): string | null {
  if (!b64 || typeof b64 !== 'string') return null;
  try {
    const bytes = base64ToBytes(b64);
    if (bytes.length < 5) return null;
    return thumbHashToDataURL(bytes);
  } catch {
    return null;
  }
}