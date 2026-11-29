import { EMOJI_TABLE } from "./emoji-shortcodes";

export interface UnicodeEmoji {
  char: string;
  name: string;
  aliases: string[];
  keywords: string[];
}

let entries: UnicodeEmoji[] | undefined;
let byShortcode: Map<string, UnicodeEmoji> | undefined;

function load(): UnicodeEmoji[] {
  if (entries) return entries;
  entries = EMOJI_TABLE.split("\n").map((row) => {
    const [char = "", codes = "", keywords = ""] = row.split("\t");
    const aliases = codes.split(",");
    return { char, name: aliases[0]!, aliases, keywords: keywords.split(" ") };
  });
  byShortcode = new Map();
  for (const entry of entries) {
    for (const alias of entry.aliases) byShortcode.set(alias, entry);
  }
  return entries;
}

export function emojiForShortcode(name: string): string | undefined {
  load();
  return byShortcode!.get(name.toLowerCase())?.char;
}

export function activeShortcode(
  value: string,
  caret: number,
): { start: number; query: string } | null {
  const m = /(^|\s):([a-z0-9_+-]{2,32})$/i.exec(value.slice(0, caret));
  if (!m) return null;
  return { start: caret - m[2]!.length - 1, query: m[2]!.toLowerCase() };
}

export function searchEmoji(query: string, limit = 24): UnicodeEmoji[] {
  const q = query.toLowerCase();
  if (!q) return [];
  const exact: UnicodeEmoji[] = [];
  const prefix: UnicodeEmoji[] = [];
  const loose: UnicodeEmoji[] = [];
  for (const entry of load()) {
    if (entry.aliases.some((a) => a === q)) exact.push(entry);
    else if (entry.aliases.some((a) => a.startsWith(q))) prefix.push(entry);
    else if (
      entry.aliases.some((a) => a.includes(q)) ||
      entry.keywords.some((k) => k.startsWith(q))
    ) {
      loose.push(entry);
    }
    if (exact.length >= limit) break;
  }
  return [...exact, ...prefix, ...loose].slice(0, limit);
}