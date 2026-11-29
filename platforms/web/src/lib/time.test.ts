import { describe, expect, it } from "vitest";
import { formatMessageTime } from "./time";

function localIso(year: number, month: number, day: number, hour: number, minute: number): string {
  return new Date(year, month - 1, day, hour, minute).toISOString();
}

describe("formatMessageTime", () => {
  const now = new Date(2026, 8, 16, 12, 0);

  it("shows only the time for messages from today", () => {
    expect(formatMessageTime(localIso(2026, 9, 16, 9, 57), now)).toBe("9:57");
  });

  it("labels messages from yesterday", () => {
    expect(formatMessageTime(localIso(2026, 9, 15, 9, 57), now)).toBe("Yesterday at 9:57");
  });

  it("shows a numeric date for older messages", () => {
    expect(formatMessageTime(localIso(2026, 9, 14, 6, 16), now)).toBe("09/14/2026 6:16");
  });
});