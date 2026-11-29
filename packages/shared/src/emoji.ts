const NAME = "[a-z0-9_-]{2,32}";
const ID = "[a-z0-9]+";
export const EMOJI_TOKEN_SOURCE = `<(a?):(${NAME}):(${ID})>`;
export const EMOJI_SHORTCODE_SOURCE = `:(${NAME}):`;

export interface EmojiToken {
  id: string;
  name: string;
  animated?: boolean;
}

export function emojiToken(emoji: EmojiToken): string {
  return `<${emoji.animated ? "a" : ""}:${emoji.name}:${emoji.id}>`;
}

export type EmojiSegment =
  | { readonly kind: "text"; readonly text: string }
  | {
      readonly kind: "emoji";
      readonly animated: boolean;
      readonly name: string;
      readonly id: string;
      readonly raw: string;
    };

export function tokenizeEmoji(content: string): EmojiSegment[] {
  const re = new RegExp(EMOJI_TOKEN_SOURCE, "gi");
  const segments: EmojiSegment[] = [];
  let last = 0;
  for (let m = re.exec(content); m !== null; m = re.exec(content)) {
    if (m.index > last) segments.push({ kind: "text", text: content.slice(last, m.index) });
    segments.push({
      kind: "emoji",
      animated: m[1]!.toLowerCase() === "a",
      name: m[2]!,
      id: m[3]!,
      raw: m[0],
    });
    last = m.index + m[0].length;
  }
  if (last < content.length) segments.push({ kind: "text", text: content.slice(last) });
  return segments;
}

export function resolveShortcodes(
  content: string,
  resolve: (name: string) => EmojiToken | undefined,
): string {
  return replaceShortcodes(content, (name) => {
    const emoji = resolve(name);
    return emoji ? emojiToken(emoji) : undefined;
  });
}

export function replaceShortcodes(
  content: string,
  resolve: (name: string) => string | undefined,
): string {
  const shortcode = new RegExp(EMOJI_SHORTCODE_SOURCE, "gi");
  return tokenizeEmoji(content)
    .map((segment) =>
      segment.kind === "emoji"
        ? segment.raw
        : segment.text.replace(shortcode, (whole, name: string) =>
            resolve(name.toLowerCase()) ?? whole,
          ),
    )
    .join("");
}

export interface EmojiSpan {
  readonly start: number;
  readonly end: number;
}

export function emojiSpans(
  content: string,
  known: (name: string) => boolean,
): EmojiSpan[] {
  const re = new RegExp(`${EMOJI_TOKEN_SOURCE}|${EMOJI_SHORTCODE_SOURCE}`, "gi");
  const spans: EmojiSpan[] = [];
  for (let m = re.exec(content); m !== null; m = re.exec(content)) {
    const shortcode = m[4];
    if (shortcode !== undefined && !known(shortcode.toLowerCase())) continue;
    spans.push({ start: m.index, end: m.index + m[0].length });
  }
  return spans;
}

export function customEmojiIds(content: string): string[] {
  const ids: string[] = [];
  for (const segment of tokenizeEmoji(content)) {
    if (segment.kind === "emoji" && !ids.includes(segment.id)) ids.push(segment.id);
  }
  return ids;
}