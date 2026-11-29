import { describe, expect, it } from "vitest";
import { encodeGif } from "./gifEncoder";

function decodeIndices(gif: Uint8Array, pixels: number): number[] {
  let at = 13 + 768 + 8 + 10;
  const minSize = gif[at++]!;
  const data: number[] = [];
  for (let len = gif[at++]!; len > 0; len = gif[at++]!) {
    data.push(...gif.subarray(at, at + len));
    at += len;
  }
  const clear = 1 << minSize;
  let dict: number[][] = [];
  let size = minSize + 1;
  let prev: number[] | null = null;
  const out: number[] = [];
  for (let bit = 0; ; ) {
    let code = 0;
    for (let i = 0; i < size; i++, bit++) code |= ((data[bit >> 3]! >> (bit & 7)) & 1) << i;
    if (code === clear) {
      dict = Array.from({ length: clear + 2 }, (_, i) => [i]);
      size = minSize + 1;
      prev = null;
      continue;
    }
    if (code === clear + 1) break;
    const entry: number[] = code < dict.length ? dict[code]! : [...prev!, prev![0]!];
    out.push(...entry);
    if (prev) dict.push([...prev, entry[0]!]);
    if (dict.length === 1 << size && size < 12) size++;
    prev = entry;
  }
  expect(out.length).toBe(pixels);
  return out;
}

describe("encodeGif", () => {
  it("round-trips pixels through its palette and LZW stream", () => {
    const [w, h] = [300, 200];
    const rgba = new Uint8Array(w * h * 4);
    for (let p = 0; p < w * h; p++) {
      rgba.set([(p * 7) & 255, (p >> 3) & 255, (p * 13) & 255, p % 97 === 0 ? 0 : 255], p * 4);
    }
    const gif = encodeGif(rgba, w, h);
    expect(new TextDecoder().decode(gif.subarray(0, 6))).toBe("GIF89a");
    expect(gif[gif.length - 1]).toBe(0x3b);

    const indices = decodeIndices(gif, w * h);
    for (let p = 0; p < w * h; p++) {
      if (rgba[p * 4 + 3] === 0) {
        expect(indices[p]).toBe(255);
        continue;
      }
      const c = indices[p]! * 3 + 13;
      for (let k = 0; k < 3; k++) expect(Math.abs(gif[c + k]! - rgba[p * 4 + k]!)).toBeLessThan(72);
    }
  });
});