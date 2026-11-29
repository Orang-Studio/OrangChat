export const GIF_MAX_DIM = 498;

const TRANSPARENT = 255;

const binOf = (r: number, g: number, b: number) => ((r >> 3) << 10) | ((g >> 3) << 5) | (b >> 3);
const channel = (bin: number, c: number) => (bin >> (10 - c * 5)) & 31;

function quantize(counts: Uint32Array, maxColors: number): { palette: number[]; lookup: Uint8Array } {
  type Box = { bins: number[]; channel: number; range: number };
  const boxOf = (bins: number[]): Box => {
    const box = { bins, channel: 0, range: 0 };
    for (let c = 0; c < 3; c++) {
      let lo = 31;
      let hi = 0;
      for (const bin of bins) {
        const v = channel(bin, c);
        if (v < lo) lo = v;
        if (v > hi) hi = v;
      }
      if (hi - lo > box.range) [box.channel, box.range] = [c, hi - lo];
    }
    return box;
  };
  const all: number[] = [];
  for (let bin = 0; bin < counts.length; bin++) if (counts[bin]) all.push(bin);
  const boxes = [boxOf(all)];

  while (boxes.length < maxColors) {
    let pick = -1;
    boxes.forEach((box, i) => {
      if (box.range > 0 && (pick < 0 || box.range > boxes[pick]!.range)) pick = i;
    });
    if (pick < 0) break;
    const c = boxes[pick]!.channel;
    const bins = boxes[pick]!.bins.sort((a, b) => channel(a, c) - channel(b, c));
    const total = bins.reduce((sum, bin) => sum + counts[bin]!, 0);
    let seen = 0;
    let cut = 1;
    while (cut < bins.length - 1 && (seen += counts[bins[cut - 1]!]!) < total / 2) cut++;
    boxes.splice(pick, 1, boxOf(bins.slice(0, cut)), boxOf(bins.slice(cut)));
  }

  const palette: number[] = [];
  const lookup = new Uint8Array(counts.length);
  boxes.forEach(({ bins }, i) => {
    const sum = [0, 0, 0];
    let weight = 0;
    for (const bin of bins) {
      lookup[bin] = i;
      for (let c = 0; c < 3; c++) sum[c]! += ((channel(bin, c) << 3) | 4) * counts[bin]!;
      weight += counts[bin]!;
    }
    palette.push(...sum.map((s) => Math.round(s / Math.max(1, weight))));
  });
  return { palette, lookup };
}

function lzw(indices: Uint8Array, out: number[]): void {
  const clear = 256;
  const bytes: number[] = [];
  let acc = 0;
  let bits = 0;
  let size = 9;
  const emit = (code: number) => {
    acc |= code << bits;
    bits += size;
    while (bits >= 8) {
      bytes.push(acc & 0xff);
      acc >>= 8;
      bits -= 8;
    }
  };

  let dict = new Map<number, number>();
  let next = clear + 2;
  emit(clear);
  let prefix = indices[0]!;
  for (let i = 1; i < indices.length; i++) {
    const key = (prefix << 8) | indices[i]!;
    const code = dict.get(key);
    if (code !== undefined) {
      prefix = code;
      continue;
    }
    emit(prefix);
    if (next === 4096) {
      emit(clear);
      dict = new Map();
      next = clear + 2;
      size = 9;
    } else {
      if (next >= 1 << size) size++;
      dict.set(key, next++);
    }
    prefix = indices[i]!;
  }
  emit(prefix);
  emit(clear + 1);
  if (bits > 0) bytes.push(acc & 0xff);

  out.push(8);
  for (let i = 0; i < bytes.length; i += 255) {
    const block = bytes.slice(i, i + 255);
    out.push(block.length, ...block);
  }
  out.push(0);
}

export function encodeGif(rgba: Uint8Array | Uint8ClampedArray, width: number, height: number): Uint8Array {
  const pixels = width * height;
  const counts = new Uint32Array(1 << 15);
  let transparent = false;
  for (let p = 0; p < pixels; p++) {
    const o = p * 4;
    if (rgba[o + 3]! < 128) transparent = true;
    else counts[binOf(rgba[o]!, rgba[o + 1]!, rgba[o + 2]!)]!++;
  }

  const { palette, lookup } = quantize(counts, transparent ? 255 : 256);
  const indices = new Uint8Array(pixels);
  for (let p = 0; p < pixels; p++) {
    const o = p * 4;
    indices[p] = rgba[o + 3]! < 128 ? TRANSPARENT : lookup[binOf(rgba[o]!, rgba[o + 1]!, rgba[o + 2]!)]!;
  }

  const u16 = (v: number) => [v & 0xff, v >> 8];
  const table = new Array<number>(768).fill(0);
  palette.forEach((v, i) => (table[i] = v));
  const out: number[] = [
    ...[..."GIF89a"].map((c) => c.charCodeAt(0)),
    ...u16(width),
    ...u16(height),
    0xf7, 0, 0,
    ...table,
    0x21, 0xf9, 4, transparent ? 1 : 0, 0, 0, TRANSPARENT, 0,
    0x2c, 0, 0, 0, 0, ...u16(width), ...u16(height), 0,
  ];
  lzw(indices, out);
  out.push(0x3b);
  return Uint8Array.from(out);
}

export async function toStillGif(image: Blob): Promise<Blob> {
  if (image.type === "image/gif") return image;
  const bitmap = await createImageBitmap(image);
  const scale = Math.min(1, GIF_MAX_DIM / Math.max(bitmap.width, bitmap.height));
  const width = Math.max(1, Math.round(bitmap.width * scale));
  const height = Math.max(1, Math.round(bitmap.height * scale));
  const canvas = new OffscreenCanvas(width, height);
  const ctx = canvas.getContext("2d")!;
  ctx.drawImage(bitmap, 0, 0, width, height);
  bitmap.close();
  const gif = encodeGif(ctx.getImageData(0, 0, width, height).data, width, height);
  return new Blob([gif as BlobPart], { type: "image/gif" });
}