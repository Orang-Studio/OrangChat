import { app } from "electron";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export interface Settings {
  closeToTray: boolean;
  autoLaunch: boolean;
  zoomLevel: number;
  toggleShortcut: string;
  gameOverrides: GameOverride[];
}

export interface GameOverride {process: string; name: string;}
const SETTINGS_VERSION = 2;
const DEFAULTS: Settings = {
  closeToTray: process.platform !== "linux",
  autoLaunch: false,
  zoomLevel: 0,
  toggleShortcut: "CommandOrControl+Shift+O",
  gameOverrides: [],
};

let cache: Settings | null = null;

function file(): string {
  return join(app.getPath("userData"), "settings.json");
}

function persist(settings: Settings): void {
  try {
    const target = file();
    const temporary = `${target}.${process.pid}.tmp`;
    writeFileSync(
      temporary,
      JSON.stringify({ ...settings, settingsVersion: SETTINGS_VERSION }, null, 2),
    );
    renameSync(temporary, target);
  } catch {
  }
}

export function getSettings(): Settings {
  if (cache) return cache;
  try {
    const parsed: unknown = JSON.parse(readFileSync(file(), "utf8"));
    if (!parsed || typeof parsed !== "object") throw new Error("invalid settings");
    const saved = parsed as Partial<Settings> & { settingsVersion?: unknown };
    const legacyLinuxDefaults =
      process.platform === "linux" && saved.settingsVersion !== SETTINGS_VERSION;
    cache = {
      closeToTray: legacyLinuxDefaults
        ? false
        : typeof saved.closeToTray === "boolean"
          ? saved.closeToTray
          : DEFAULTS.closeToTray,
      autoLaunch: typeof saved.autoLaunch === "boolean" ? saved.autoLaunch : DEFAULTS.autoLaunch,
      zoomLevel: clampZoom(
        typeof saved.zoomLevel === "number" ? saved.zoomLevel : DEFAULTS.zoomLevel,
      ),
      toggleShortcut:
        typeof saved.toggleShortcut === "string" && saved.toggleShortcut.trim()
          ? saved.toggleShortcut
          : DEFAULTS.toggleShortcut,
      gameOverrides: sanitizeGameOverrides(saved.gameOverrides),
    };
    if (saved.settingsVersion !== SETTINGS_VERSION) persist(cache);
  } catch {
    cache = { ...DEFAULTS };
  }
  return cache;
}

export function updateSettings(patch: Partial<Settings>): Settings {
  const next = { ...getSettings(), ...patch };
  if (patch.zoomLevel !== undefined) next.zoomLevel = clampZoom(patch.zoomLevel);
  if (patch.gameOverrides !== undefined) {
    next.gameOverrides = sanitizeGameOverrides(patch.gameOverrides);
  }
  cache = next;
  persist(next);
  return next;
}

export function clampZoom(level: number): number {
  if (!Number.isFinite(level)) return 0;
  return Math.min(5, Math.max(-3, level));
}

export function sanitizeGameOverrides(value: unknown): GameOverride[] {
  if (!Array.isArray(value)) return [];

  const overrides = new Map<string, GameOverride>();
  for (const item of value.slice(0, 100)) {
    if (!item || typeof item !== "object") continue;
    const candidate = item as { process?: unknown; name?: unknown };
    if (typeof candidate.process !== "string" || typeof candidate.name !== "string") continue;
    const processName = candidate.process
      .trim()
      .replace(/\\/g, "/")
      .split("/")
      .pop()
      ?.toLowerCase()
      .replace(/\.app$/i, "");
    const name = candidate.name.trim();
    if (!processName || !name || processName.length > 260 || name.length > 128) continue;
    overrides.set(processName, { process: processName, name });
  }
  return [...overrides.values()];
}