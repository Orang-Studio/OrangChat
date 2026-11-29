import { create } from "zustand";
import { applyBrandReplacement } from "./brandReplacement";

export const APP_BG_OPACITY_MIN = 0.05;
export const APP_BG_OPACITY_MAX = 0.45;
export const APP_BG_OPACITY_DEFAULT = 0.18;

export interface LocalPrefs {
  fontScale: number;
  reducedMotion: boolean;
  highContrast: boolean;
  underlineLinks: boolean;
  messageDensity: "cozy" | "compact";
  sendOnEnter: boolean;
  iHateAdas: boolean;
  developerMode: boolean;
  appBackgroundUrl: string | null;
  appBackgroundOpacity: number;
  micDeviceId: string;
  cameraDeviceId: string;
  speakerDeviceId: string;
  joinMuted: boolean;
  joinWithVideo: boolean;
}

const STORAGE_KEY = "oc-prefs";

export const DEFAULT_PREFS: LocalPrefs = {
  fontScale: 1,
  reducedMotion: false,
  highContrast: false,
  underlineLinks: false,
  messageDensity: "cozy",
  sendOnEnter: true,
  iHateAdas: false,
  developerMode: false,
  appBackgroundUrl: null,
  appBackgroundOpacity: APP_BG_OPACITY_DEFAULT,
  micDeviceId: "default",
  cameraDeviceId: "default",
  speakerDeviceId: "default",
  joinMuted: false,
  joinWithVideo: false,
};

export const FONT_SCALE_MIN = 0.85;
export const FONT_SCALE_MAX = 1.5;

export function clampBackgroundOpacity(value: number): number {
  if (!Number.isFinite(value)) return APP_BG_OPACITY_DEFAULT;
  return Math.min(Math.max(value, APP_BG_OPACITY_MIN), APP_BG_OPACITY_MAX);
}

function read(): LocalPrefs {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    if (!raw) return { ...DEFAULT_PREFS };
    const parsed = JSON.parse(raw) as Partial<LocalPrefs>;
    return {
      ...DEFAULT_PREFS,
      ...parsed,
      appBackgroundOpacity: clampBackgroundOpacity(
        parsed.appBackgroundOpacity ?? DEFAULT_PREFS.appBackgroundOpacity,
      ),
    };
  } catch {
    return { ...DEFAULT_PREFS };
  }
}

function write(prefs: LocalPrefs): void {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
  }
}

export const usePrefs = create<LocalPrefs>(() => read());

export function applyPrefs(prefs: LocalPrefs): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  const scale = Math.min(Math.max(prefs.fontScale, FONT_SCALE_MIN), FONT_SCALE_MAX);
  root.style.fontSize = `${16 * scale}px`;
  root.dataset.reduceMotion = prefs.reducedMotion ? "true" : "false";
  root.dataset.contrast = prefs.highContrast ? "high" : "normal";
  root.dataset.underlineLinks = prefs.underlineLinks ? "true" : "false";
  root.dataset.density = prefs.messageDensity;
  applyBrandReplacement(prefs.iHateAdas);
}

export function setPref<K extends keyof LocalPrefs>(key: K, value: LocalPrefs[K]): void {
  explicitlySet.add(key);
  const normalized =
    key === "appBackgroundOpacity"
      ? (clampBackgroundOpacity(value as number) as LocalPrefs[K])
      : value;
  const next = { ...usePrefs.getState(), [key]: normalized };
  usePrefs.setState(next, true);
  write(next);
  applyPrefs(next);
}

export const getPrefs = () => usePrefs.getState();

const explicitlySet = new Set<keyof LocalPrefs>();

function followOs(key: "reducedMotion" | "highContrast", matches: boolean): void {
  if (explicitlySet.has(key)) return;
  const next = { ...usePrefs.getState(), [key]: matches };
  usePrefs.setState(next, true);
  applyPrefs(next);
}

export function initPrefs(): void {
  const stored = read();
  let parsed: Partial<LocalPrefs> = {};
  let raw: string | null = null;
  try {
    raw = localStorage.getItem(STORAGE_KEY);
  } catch {
    /* ignore */
  }
  try {
    parsed = JSON.parse(raw ?? "{}") as Partial<LocalPrefs>;
  } catch {
    /* ignore */
  }
  for (const key of Object.keys(parsed)) explicitlySet.add(key as keyof LocalPrefs);
  usePrefs.setState(stored, true);
  if (!explicitlySet.has("reducedMotion")) {
    followOs("reducedMotion", window.matchMedia?.("(prefers-reduced-motion: reduce)").matches ?? false);
  }
  if (!explicitlySet.has("highContrast")) {
    followOs("highContrast", window.matchMedia?.("(prefers-contrast: more)").matches ?? false);
  }
  window.matchMedia?.("(prefers-reduced-motion: reduce)").addEventListener("change", (e) =>
    followOs("reducedMotion", e.matches),
  );
  window.matchMedia?.("(prefers-contrast: more)").addEventListener("change", (e) =>
    followOs("highContrast", e.matches),
  );
  applyPrefs(usePrefs.getState());
}