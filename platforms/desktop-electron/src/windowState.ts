import { app, screen } from "electron";
import { readFileSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";

export interface WindowState {
  width: number;
  height: number;
  x?: number;
  y?: number;
  maximized: boolean;
}

const DEFAULTS: WindowState = { width: 1280, height: 820, maximized: false };
const MIN_WIDTH = 940;
const MIN_HEIGHT = 560;
const MAX_DIMENSION = 8192;
function file(): string {return join(app.getPath("userData"), "window-state.json");}

function isVisibleOnSomeDisplay(state: WindowState): boolean {
  if (state.x === undefined || state.y === undefined) return false;
  return screen.getAllDisplays().some(({ workArea }) => {
    return (
      state.x! >= workArea.x - 8 &&
      state.y! >= workArea.y - 8 &&
      state.x! + state.width <= workArea.x + workArea.width + 8 &&
      state.y! + state.height <= workArea.y + workArea.height + 8
    );
  });
}

export function loadWindowState(): WindowState {
  let saved: Partial<WindowState>;
  try {
    const parsed: unknown = JSON.parse(readFileSync(file(), "utf8"));
    if (!parsed || typeof parsed !== "object") return { ...DEFAULTS };
    saved = parsed as Partial<WindowState>;
  } catch {
    return { ...DEFAULTS };
  }

  const dimension = (value: unknown, minimum: number, fallback: number): number => {
    if (typeof value !== "number" || !Number.isFinite(value)) return fallback;
    return Math.min(MAX_DIMENSION, Math.max(minimum, Math.round(value)));
  };
  const position = (value: unknown): number | undefined =>
    typeof value === "number" && Number.isFinite(value) ? Math.round(value) : undefined;

  const state: WindowState = {
    width: dimension(saved.width, MIN_WIDTH, DEFAULTS.width),
    height: dimension(saved.height, MIN_HEIGHT, DEFAULTS.height),
    x: position(saved.x),
    y: position(saved.y),
    maximized: saved.maximized === true,
  };

  if (!isVisibleOnSomeDisplay(state)) {
    delete state.x;
    delete state.y;
  }
  return state;
}

export function saveWindowState(state: WindowState): void {
  try {
    const target = file();
    const temporary = `${target}.${process.pid}.tmp`;
    writeFileSync(temporary, JSON.stringify(state, null, 2));
    renameSync(temporary, target);
  } catch {
  }
}