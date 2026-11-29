import { describe, expect, it } from "vitest";
import {
  PROFILE_EFFECTS,
  extractProfileEffect,
  isProfileEffectId,
  setProfileEffectInCss,
  stripProfileEffectFromCss,
} from "./profileEffects";

describe("profileEffects catalog", () => {
  it("contains all 8 curated profile effects", () => {
    expect(PROFILE_EFFECTS.map((e) => e.id)).toEqual([
      "none",
      "embers",
      "sakura",
      "neon-rain",
      "aurora",
      "matrix",
      "starfield",
      "glitch",
    ]);
  });

  it("validates known and unknown effect IDs", () => {
    expect(isProfileEffectId("embers")).toBe(true);
    expect(isProfileEffectId("neon-rain")).toBe(true);
    expect(isProfileEffectId("none")).toBe(true);
    expect(isProfileEffectId("unknown")).toBe(false);
    expect(isProfileEffectId("")).toBe(false);
    expect(isProfileEffectId(null)).toBe(false);
    expect(isProfileEffectId(undefined)).toBe(false);
  });
});

describe("extractProfileEffect", () => {
  it("returns 'none' when css is empty or has no marker", () => {
    expect(extractProfileEffect(null)).toBe("none");
    expect(extractProfileEffect(undefined)).toBe("none");
    expect(extractProfileEffect("")).toBe("none");
    expect(extractProfileEffect(".oc-pf-body { background: #000; }")).toBe("none");
  });

  it("extracts valid effect IDs regardless of whitespace or casing", () => {
    expect(extractProfileEffect("/* oc-effect:embers */")).toBe("embers");
    expect(extractProfileEffect("/*   oc-effect : neon-rain   */\n.oc-pf-name { color: red; }")).toBe(
      "neon-rain",
    );
    expect(extractProfileEffect("/* OC-EFFECT:AURORA */")).toBe("aurora");
  });

  it("returns 'none' for unknown or malformed effect IDs", () => {
    expect(extractProfileEffect("/* oc-effect:laser-cats */")).toBe("none");
    expect(extractProfileEffect("/* oc-effect: */")).toBe("none");
    expect(extractProfileEffect("/* oc-effect:embers; alert(1) */")).toBe("none");
  });
});

describe("setProfileEffectInCss", () => {
  const sampleCss = [
    "/* My custom theme */",
    ".oc-pf-body { background: #1a1030; color: #e9d5ff; }",
    "@media (max-width: 400px) { .oc-pf-name { font-size: 14px; } }",
  ].join("\n");

  it("round-trips every valid effect ID while preserving arbitrary custom CSS untouched", () => {
    for (const effect of PROFILE_EFFECTS) {
      const updated = setProfileEffectInCss(sampleCss, effect.id);
      expect(extractProfileEffect(updated)).toBe(effect.id);
      expect(stripProfileEffectFromCss(updated)).toBe(sampleCss);
    }
  });

  it("replaces an existing marker without accumulating blank lines or duplicates", () => {
    const first = setProfileEffectInCss(sampleCss, "embers");
    const second = setProfileEffectInCss(first, "sakura");
    const third = setProfileEffectInCss(second, "starfield");

    expect(extractProfileEffect(third)).toBe("starfield");
    expect(third).toBe(`/* oc-effect:starfield */\n${sampleCss}`);
    expect(third.match(/oc-effect/g)?.length).toBe(1);
  });

  it("removes the marker cleanly when set to 'none' or an unknown ID", () => {
    const withEffect = setProfileEffectInCss(sampleCss, "glitch");
    expect(setProfileEffectInCss(withEffect, "none")).toBe(sampleCss);
    expect(setProfileEffectInCss(withEffect, "not-a-real-effect")).toBe(sampleCss);
  });

  it("handles empty or null base CSS cleanly", () => {
    expect(setProfileEffectInCss(null, "matrix")).toBe("/* oc-effect:matrix */");
    expect(setProfileEffectInCss("", "aurora")).toBe("/* oc-effect:aurora */");
    expect(setProfileEffectInCss("/* oc-effect:embers */", "none")).toBe("");
    expect(setProfileEffectInCss(undefined, "none")).toBe("");
  });

  it("strips duplicate markers anywhere in the stylesheet", () => {
    const messy = `/* oc-effect:embers */\n${sampleCss}\n/* oc-effect:sakura */\n`;
    const cleaned = setProfileEffectInCss(messy, "neon-rain");
    expect(extractProfileEffect(cleaned)).toBe("neon-rain");
    expect(cleaned.match(/oc-effect/g)?.length).toBe(1);
    expect(cleaned).toContain(".oc-pf-body { background: #1a1030; color: #e9d5ff; }");
  });
});