import { describe, expect, it } from "vitest";
import {
  detectChessContent,
  detectInstagramUrl,
  formatOrangTask,
  orangTaskQuickAddUrl,
  stripInstagramTracking,
} from "./orangIntegrations";

describe("orangIntegrations", () => {
  it("detects Instagram reel, post, and tv URLs and strips tracking params", () => {
    expect(detectInstagramUrl("watch https://www.instagram.com/reel/ABC123_x/?igsh=xyz")).toBe(
      "https://www.instagram.com/reel/ABC123_x/?igsh=xyz",
    );
    expect(detectInstagramUrl("https://instagram.com/reels/XYZ999/")).toBe(
      "https://instagram.com/reels/XYZ999/",
    );
    expect(detectInstagramUrl("https://instagram.com/p/PostId123/")).toBe(
      "https://instagram.com/p/PostId123/",
    );
    expect(detectInstagramUrl("https://instagram.com/tv/TvId123/")).toBe(
      "https://instagram.com/tv/TvId123/",
    );
    expect(detectInstagramUrl("https://instagram.com/username")).toBeNull();
    expect(
      stripInstagramTracking("https://www.instagram.com/reel/ABC123/?igsh=abc&utm_source=ig"),
    ).toBe("https://www.instagram.com/reel/ABC123/");
  });

  it("detects PGN, valid FEN, and chess game links", () => {
    expect(detectChessContent('[Event "Casual"]\n1. e4 e5 2. Nf3 Nc6')).toMatchObject({
      kind: "pgn",
    });
    expect(detectChessContent("Check this opening: 1. e4 e5 2. Qh5")).toMatchObject({
      kind: "pgn",
    });
    expect(
      detectChessContent("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq e3 0 1"),
    ).toMatchObject({ kind: "fen" });
    expect(detectChessContent("https://www.chess.com/game/live/123456789")).toMatchObject({
      kind: "url",
      payload: "https://www.chess.com/game/live/123456789",
    });
    expect(detectChessContent("https://lichess.org/AbCdEfGh1234")).toMatchObject({
      kind: "url",
      payload: "https://lichess.org/AbCdEfGh1234",
    });
    expect(detectChessContent("rnbqkbnr/9/8/8/8/8/8/8 w KQkq - 0 1")).toBeNull();
    expect(detectChessContent("just normal chat 1. hello world")).toBeNull();
  });

  it("formats OrangTask quick-add text and URL", () => {
    const formatted = formatOrangTask("Ada", "Ship   the\nweb release");
    expect(formatted).toBe("[OrangChat] Ada: Ship the web release");
    expect(orangTaskQuickAddUrl(formatted)).toBe(
      `https://task.oranges.lt/?quickAdd=${encodeURIComponent(formatted)}`,
    );
  });
});