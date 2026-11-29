import { create } from "zustand";
import { useAuthStore } from "../../stores/auth";

export type ProfileEffectId =
  | "none"
  | "embers"
  | "sakura"
  | "neon-rain"
  | "aurora"
  | "matrix"
  | "starfield"
  | "glitch";

export interface ProfileEffectDef {
  id: ProfileEffectId;
  name: string;
  description: string;
  accent: string;
  previewBg: string;
}

export const PROFILE_EFFECTS: readonly ProfileEffectDef[] = [
  {
    id: "none",
    name: "None",
    description: "Clean card with no animated overlay.",
    accent: "#71747f",
    previewBg: "linear-gradient(135deg, #1c1e26 0%, #14151b 100%)",
  },
  {
    id: "embers",
    name: "Ember Glow",
    description: "Warm breathing amber glow in the background.",
    accent: "#ff6a1a",
    previewBg: "linear-gradient(155deg, #2b1206 0%, #170a04 55%, #110c0a 100%)",
  },
  {
    id: "sakura",
    name: "Sakura Petals",
    description: "Drifting pink cherry blossom petals.",
    accent: "#f472b6",
    previewBg: "linear-gradient(155deg, #2c1322 0%, #1b1019 55%, #130f16 100%)",
  },
  {
    id: "neon-rain",
    name: "Neon Rain",
    description: "Cyan and magenta diagonal cyber rain streaks.",
    accent: "#22d3ee",
    previewBg: "linear-gradient(155deg, #0b1929 0%, #160f26 55%, #0c0d16 100%)",
  },
  {
    id: "aurora",
    name: "Aurora Drift",
    description: "Shifting northern-lights ribbon shimmer.",
    accent: "#34d399",
    previewBg: "linear-gradient(155deg, #082420 0%, #101b2c 55%, #111320 100%)",
  },
  {
    id: "matrix",
    name: "Digital Rain",
    description: "Subtle cascading green monospace glyphs.",
    accent: "#22c55e",
    previewBg: "linear-gradient(155deg, #071d10 0%, #0a140e 55%, #090d0b 100%)",
  },
  {
    id: "starfield",
    name: "Starlight Twinkle",
    description: "Twinkling stars with occasional shooting stars.",
    accent: "#93c5fd",
    previewBg: "linear-gradient(155deg, #0d1630 0%, #121226 55%, #0b0c16 100%)",
  },
  {
    id: "glitch",
    name: "VHS Scanlines",
    description: "Chromatic scanline flicker along the banner edge.",
    accent: "#e879f9",
    previewBg: "linear-gradient(155deg, #211028 0%, #131524 55%, #0f1018 100%)",
  },
] as const;

export const PROFILE_EFFECT_MAP: Record<ProfileEffectId, ProfileEffectDef> = PROFILE_EFFECTS.reduce(
  (acc, item) => {
    acc[item.id] = item;
    return acc;
  },
  {} as Record<ProfileEffectId, ProfileEffectDef>,
);

const EFFECT_IDS = new Set<string>(PROFILE_EFFECTS.map((e) => e.id));

const EFFECT_MARKER_RE = /\/\*\s*oc-effect\s*:\s*([a-z0-9-]+)\s*\*\//i;
const EFFECT_MARKER_GLOBAL_RE = /\/\*\s*oc-effect\s*:\s*[^\s*]+\s*\*\/[ \t]*(?:\r?\n)?/gi;

export function isProfileEffectId(value: string | null | undefined): value is ProfileEffectId {
  return typeof value === "string" && EFFECT_IDS.has(value);
}

export function extractProfileEffect(css: string | null | undefined): ProfileEffectId {
  if (!css) return "none";
  const match = EFFECT_MARKER_RE.exec(css);
  if (!match?.[1]) return "none";
  const candidate = match[1].toLowerCase();
  return isProfileEffectId(candidate) ? candidate : "none";
}

export function stripProfileEffectFromCss(css: string | null | undefined): string {
  if (!css) return "";
  return css.replace(EFFECT_MARKER_GLOBAL_RE, "");
}

export function setProfileEffectInCss(
  css: string | null | undefined,
  effectId: ProfileEffectId | string,
): string {
  const cleaned = stripProfileEffectFromCss(css);
  const normalized = typeof effectId === "string" ? effectId.toLowerCase() : "none";
  if (!isProfileEffectId(normalized) || normalized === "none") {
    return cleaned;
  }
  const marker = `/* oc-effect:${normalized} */`;
  if (!cleaned) return marker;
  return `${marker}\n${cleaned}`;
}

interface ProfileEffectPreviewState {
  previewEffect: ProfileEffectId | null;
}

export const useProfileEffectPreviewStore = create<ProfileEffectPreviewState>(() => ({
  previewEffect: null,
}));

export function useResolvedProfileEffect(
  profileCss: string | null | undefined,
  options?: { userId?: string; override?: ProfileEffectId | null },
): ProfileEffectId {
  const selfId = useAuthStore((s) => s.user?.id);
  const preview = useProfileEffectPreviewStore((s) => s.previewEffect);

  if (options?.override !== undefined) {
    return isProfileEffectId(options.override) ? options.override : "none";
  }

  if (options?.userId && selfId && options.userId === selfId && preview !== null) {
    return preview;
  }

  return extractProfileEffect(profileCss);
}