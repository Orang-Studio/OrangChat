import { expect, test } from "vitest";
import { typingLine } from "./typing";

test("typingLine groups typers by phrase", () => {
  expect(typingLine([])).toBe(null);
  expect(typingLine([{ name: "A" }])).toBe("A is typing…");
  expect(typingLine([{ name: "A", text: "is using the keyboard" }])).toBe("A is using the keyboard…");
  expect(typingLine([{ name: "A" }, { name: "B" }])).toBe("A and B are typing…");
  expect(typingLine([{ name: "A", text: "is using the keyboard" }, { name: "B" }])).toBe(
    "A is using the keyboard and B is typing…",
  );
  expect(typingLine([{ name: "A", text: "zooms..." }, { name: "B", text: "zooms" }])).toBe(
    "A and B zooms…",
  );
});