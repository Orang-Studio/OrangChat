import { describe, expect, it } from "vitest";
import { rankSwitcherItems, scoreMatch } from "./quickSwitcherMatch";

describe("QuickSwitcherDialog matching", () => {
  it("ranks prefix matches above substring and fuzzy matches", () => {
    const prefix = scoreMatch("gen", "general");
    const substring = scoreMatch("gen", "my-general");
    const fuzzy = scoreMatch("gnl", "general");
    const miss = scoreMatch("xyz", "general");

    expect(prefix).toBeGreaterThan(substring);
    expect(substring).toBeGreaterThan(fuzzy);
    expect(fuzzy).toBeGreaterThan(0);
    expect(miss).toBe(-1);
  });

  it("prioritizes unread items when query is empty and filters accurately when typing", () => {
    const items = [
      { label: "announcements", keywords: "#announcements Main", unread: false },
      { label: "general", keywords: "#general Main", unread: true },
      { label: "Alice", keywords: "Alice alice_dev dm", unread: false },
    ];

    const initial = rankSwitcherItems(items, "");
    expect(initial[0]?.label).toBe("general");

    const filtered = rankSwitcherItems(items, "alice_dev");
    expect(filtered.map((i) => i.label)).toEqual(["Alice"]);
  });
});