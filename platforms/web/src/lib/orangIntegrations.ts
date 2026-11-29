import type { Attachment } from "@orangchat/shared";

export const ORANGCALC_URL = "https://github.com/Orang-Studio/OrangCalc/tree/linux";
export const INSTADOWNLOAD_URL = "https://github.com/Orang-Studio/InstaDownload";
export const ORANGMOVE_URL = "https://move.oranges.lt/";
export const ORANGMATE_URL = "https://mate.oranges.lt/";
export const ORANGTASK_URL = "https://task.oranges.lt/";

export const LARGE_TRANSFER_BYTES = 8 * 1024 * 1024;

const INSTAGRAM_URL_RE =
  /https?:\/\/(?:www\.|m\.)?instagram\.com\/(?:reel|reels|p|tv)\/[A-Za-z0-9_-]+(?:\/[^\s]*)?(?:\?[^\s]*)?/i;

const CHESS_URL_RE =
  /https?:\/\/(?:www\.)?(?:chess\.com\/game\/[^\s]+|lichess\.org\/[A-Za-z0-9]{8,12}(?:[/#?][^\s]*)?)/i;

const PGN_HEADER_RE = /\[Event\s+"[^"]+"\]/;
const PGN_MOVES_RE =
  /(?:^|\s)1\.\s*(?:[KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?[+#]?|O-O(?:-O)?)\s+(?:[KQRBN]?[a-h]?[1-8]?x?[a-h][1-8](?:=[QRBN])?[+#]?|O-O(?:-O)?)(?:\s|$)/;

const FEN_RE =
  /\b([prnbqkPRNBQK1-8]{1,8}(?:\/[prnbqkPRNBQK1-8]{1,8}){7})\s+([wb])\s+(-|[KQkq]{1,4})\s+(-|[a-h][36])(?:\s+\d+\s+\d+)?\b/;

export interface ChessDetection {
  kind: "pgn" | "fen" | "url";
  payload: string;
  preview: string;
}

export interface InstaDownloadResult {
  converted?: boolean;
  attachment?: Attachment;
  cleanUrl?: string;
  note?: string;
  message?: string;
}

function trimUrlTail(raw: string): string {
  return raw.replace(/[.,;:!?)'"\]]+$/g, "");
}

export function detectInstagramUrl(text: string): string | null {
  const match = INSTAGRAM_URL_RE.exec(text);
  return match ? trimUrlTail(match[0]) : null;
}

export function stripInstagramTracking(rawUrl: string): string {
  try {
    const u = new URL(rawUrl);
    for (const key of Array.from(u.searchParams.keys())) {
      if (key === "igsh" || key === "igshid" || key.startsWith("utm_") || key === "fbclid") {
        u.searchParams.delete(key);
      }
    }
    return u.toString();
  } catch {
    return rawUrl;
  }
}

function isValidFenBoard(board: string): boolean {
  const ranks = board.split("/");
  if (ranks.length !== 8) return false;
  for (const rank of ranks) {
    let files = 0;
    for (const ch of rank) {
      if (ch >= "1" && ch <= "8") {
        files += Number(ch);
      } else if (/[prnbqkPRNBQK]/.test(ch)) {
        files += 1;
      } else {
        return false;
      }
    }
    if (files !== 8) return false;
  }
  return true;
}

export function detectChessContent(text: string): ChessDetection | null {
  if (!text.trim()) return null;

  const urlMatch = CHESS_URL_RE.exec(text);
  if (urlMatch) {
    const url = trimUrlTail(urlMatch[0]);
    return { kind: "url", payload: url, preview: url };
  }

  const fenMatch = FEN_RE.exec(text);
  if (fenMatch && isValidFenBoard(fenMatch[1]!)) {
    const fen = fenMatch[0].trim();
    return { kind: "fen", payload: fen, preview: fen };
  }

  if (PGN_HEADER_RE.test(text) || PGN_MOVES_RE.test(text)) {
    const trimmed = text.trim();
    const firstLine =
      trimmed
        .split(/\r?\n/)
        .map((line) => line.trim())
        .find((line) => line.length > 0 && !line.startsWith("[")) ?? trimmed.split(/\r?\n/)[0]!;
    return {
      kind: "pgn",
      payload: trimmed,
      preview: firstLine.length > 120 ? `${firstLine.slice(0, 117)}...` : firstLine,
    };
  }

  return null;
}

export function formatOrangTask(author: string, content: string, fallback = "Message"): string {
  const compact = content.replace(/\s+/g, " ").trim() || fallback;
  const snippet = compact.length > 160 ? `${compact.slice(0, 157)}...` : compact;
  return `[OrangChat] ${author}: ${snippet}`;
}

export function orangTaskQuickAddUrl(taskText: string): string {
  return `${ORANGTASK_URL}?quickAdd=${encodeURIComponent(taskText)}`;
}