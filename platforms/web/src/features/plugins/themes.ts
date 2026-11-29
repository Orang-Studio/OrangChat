import { create } from "zustand";
import type { Theme } from "@orangchat/marketplace";

export interface InstalledTheme {
  id: string;
  name: string;
  authors?: string[];
  description?: string;
  vars: Record<string, string>;
}

const LEGACY_STORAGE_KEY = "oc-theme-install";
const LIBRARY_STORAGE_KEY = "oc-theme-library";

interface PersistedThemeLibrary {
  activeId: string | null;
  library: InstalledTheme[];
}

function isValidTheme(value: unknown): value is InstalledTheme {
  if (!value || typeof value !== "object") return false;
  const candidate = value as Partial<InstalledTheme>;
  return (
    typeof candidate.id === "string" &&
    typeof candidate.name === "string" &&
    typeof candidate.vars === "object" &&
    candidate.vars !== null
  );
}

function readLibrary(): PersistedThemeLibrary {
  try {
    const rawLib = localStorage.getItem(LIBRARY_STORAGE_KEY);
    if (rawLib) {
      const parsed = JSON.parse(rawLib) as Partial<PersistedThemeLibrary>;
      const library = Array.isArray(parsed.library) ? parsed.library.filter(isValidTheme) : [];
      const activeId =
        typeof parsed.activeId === "string" && library.some((t) => t.id === parsed.activeId)
          ? parsed.activeId
          : null;
      return { activeId, library };
    }
    const legacyRaw = localStorage.getItem(LEGACY_STORAGE_KEY);
    if (legacyRaw) {
      const parsed = JSON.parse(legacyRaw) as unknown;
      if (isValidTheme(parsed)) {
        return { activeId: parsed.id, library: [parsed] };
      }
    }
  } catch {
    /* ignore */
  }
  return { activeId: null, library: [] };
}

function writeLibrary(state: PersistedThemeLibrary): void {
  try {
    localStorage.setItem(LIBRARY_STORAGE_KEY, JSON.stringify(state));
    const activeTheme = state.activeId
      ? state.library.find((t) => t.id === state.activeId) ?? null
      : null;
    if (activeTheme) localStorage.setItem(LEGACY_STORAGE_KEY, JSON.stringify(activeTheme));
    else localStorage.removeItem(LEGACY_STORAGE_KEY);
  } catch {
    /* ignore */
  }
}

const STYLE_ID = "oc-installed-theme";
let active = true;

function applyVars(vars: Record<string, string> | null): void {
  if (typeof document === "undefined") return;
  let el = document.getElementById(STYLE_ID) as HTMLStyleElement | null;
  if (!vars) {
    el?.remove();
    return;
  }
  if (!el) {
    el = document.createElement("style");
    el.id = STYLE_ID;
    document.head.appendChild(el);
  }
  const body = Object.entries(vars)
    .filter(([k, v]) => /^--oc-[a-z0-9-]+$/.test(k) && /^[#a-zA-Z0-9(),.%/ -]+$/.test(v))
    .map(([k, v]) => `${k}: ${v};`)
    .join(" ");
  el.textContent = `:root { ${body} }`;
}

function activeThemeOf(state: PersistedThemeLibrary): InstalledTheme | null {
  if (!state.activeId) return null;
  return state.library.find((t) => t.id === state.activeId) ?? null;
}

interface ThemeStore {
  installed: InstalledTheme | null;
  library: InstalledTheme[];
  activeId: string | null;
  install: (theme: Theme | InstalledTheme) => void;
  activate: (id: string) => void;
  deactivate: () => void;
  remove: (id: string) => void;
  uninstall: () => void;
}

const initial = readLibrary();

export const useInstalledTheme = create<ThemeStore>((set, get) => ({
  installed: activeThemeOf(initial),
  library: initial.library,
  activeId: initial.activeId,
  install: (theme) => {
    const vars: Record<string, string> = {};
    for (const [k, v] of Object.entries(theme.vars)) {
      if (typeof v === "string") vars[k] = v;
    }
    const entry: InstalledTheme = {
      id: theme.id,
      name: theme.name,
      authors: "authors" in theme ? theme.authors : undefined,
      description: "description" in theme ? theme.description : undefined,
      vars,
    };
    const prev = get().library;
    const library = prev.some((t) => t.id === entry.id)
      ? prev.map((t) => (t.id === entry.id ? entry : t))
      : [...prev, entry];
    const next: PersistedThemeLibrary = { activeId: entry.id, library };
    if (active) applyVars(entry.vars);
    writeLibrary(next);
    set({ installed: entry, library, activeId: entry.id });
  },

  activate: (id) => {
    const library = get().library;
    const target = library.find((t) => t.id === id);
    if (!target) return;
    const next: PersistedThemeLibrary = { activeId: target.id, library };
    if (active) applyVars(target.vars);
    writeLibrary(next);
    set({ installed: target, activeId: target.id });
  },

  deactivate: () => {
    const library = get().library;
    const next: PersistedThemeLibrary = { activeId: null, library };
    applyVars(null);
    writeLibrary(next);
    set({ installed: null, activeId: null });
  },

  remove: (id) => {
    const library = get().library.filter((t) => t.id !== id);
    const activeId = get().activeId === id ? null : get().activeId;
    const next: PersistedThemeLibrary = { activeId, library };
    const activeTheme = activeThemeOf(next);
    if (active) applyVars(activeTheme?.vars ?? null);
    else applyVars(null);
    writeLibrary(next);
    set({ installed: activeTheme, library, activeId });
  },

  uninstall: () => {
    const currentId = get().activeId;
    if (currentId) {
      get().remove(currentId);
    } else {
      get().deactivate();
    }
  },
}));

export function setInstalledThemeActive(next: boolean): void {
  active = next;
  const activeTheme = activeThemeOf(readLibrary());
  applyVars(next ? (activeTheme?.vars ?? null) : null);
}

export function initInstalledTheme(initiallyActive = true): void {
  setInstalledThemeActive(initiallyActive);
}