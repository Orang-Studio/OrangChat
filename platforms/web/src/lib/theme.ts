import { create } from "zustand";

export type Theme = "dark" | "light";

export type ThemePresetId =
  | "default-dark"
  | "obsidian"
  | "light"
  | "amoled"
  | "midnight"
  | "sunset"
  | "forest"
  | "sakura"
  | "cyber"
  | "nord"
  | "crimson"
  | "terminal"
  | "oceanic"
  | "solarized";

export interface ThemePreset {
  id: ThemePresetId;
  name: string;
  description: string;
  colorScheme: Theme;
  swatches: [string, string, string, string];
  vars: Record<string, string>;
}

function buildVars(t: {
  s0: string;
  s1: string;
  s2: string;
  s3: string;
  s4: string;
  border: string;
  borderStrong: string;
  ink: string;
  inkSecondary: string;
  inkMuted: string;
  inkOnPrimary: string;
  primary: string;
  primaryHover: string;
  primaryActive: string;
  primarySoft: string;
  success?: string;
  warning?: string;
  danger?: string;
  info?: string;
}): Record<string, string> {
  return {
    "--oc-surface-0": t.s0,
    "--oc-surface-1": t.s1,
    "--oc-surface-2": t.s2,
    "--oc-surface-3": t.s3,
    "--oc-surface-4": t.s4,
    "--oc-bg-0": t.s0,
    "--oc-bg-1": t.s1,
    "--oc-bg-2": t.s2,
    "--oc-border": t.border,
    "--oc-border-strong": t.borderStrong,
    "--oc-ink": t.ink,
    "--oc-ink-secondary": t.inkSecondary,
    "--oc-ink-muted": t.inkMuted,
    "--oc-ink-on-primary": t.inkOnPrimary,
    "--oc-text": t.ink,
    "--oc-text-secondary": t.inkSecondary,
    "--oc-text-muted": t.inkMuted,
    "--oc-primary": t.primary,
    "--oc-primary-hover": t.primaryHover,
    "--oc-primary-active": t.primaryActive,
    "--oc-primary-soft": t.primarySoft,
    "--oc-accent": t.primary,
    "--oc-accent-hover": t.primaryHover,
    "--oc-accent-soft": t.primarySoft,
    ...(t.success ? { "--oc-success": t.success } : {}),
    ...(t.warning ? { "--oc-warning": t.warning } : {}),
    ...(t.danger ? { "--oc-danger": t.danger } : {}),
    ...(t.info ? { "--oc-info": t.info } : {}),
  };
}

export const BUILTIN_THEMES: ThemePreset[] = [
  {
    id: "default-dark",
    name: "Default Dark",
    description: "Classic OrangChat slate dark with signature orange.",
    colorScheme: "dark",
    swatches: ["#08090c", "#14151b", "#24262f", "#ff6a1a"],
    vars: buildVars({
      s0: "#08090c",
      s1: "#0e0f13",
      s2: "#14151b",
      s3: "#1c1e26",
      s4: "#24262f",
      border: "#21232c",
      borderStrong: "#353845",
      ink: "#f3f4f7",
      inkSecondary: "#b0b3bf",
      inkMuted: "#71747f",
      inkOnPrimary: "#1c0e02",
      primary: "#ff6a1a",
      primaryHover: "#ff8340",
      primaryActive: "#ee5d0e",
      primarySoft: "rgba(255, 106, 26, 0.16)",
    }),
  },
  {
    id: "obsidian",
    name: "Oranges.lt Obsidian",
    description: "Pure #0a0a0a architectural obsidian with sharp hairlines.",
    colorScheme: "dark",
    swatches: ["#0a0a0a", "#0f0f0f", "#161616", "#ff7a18"],
    vars: buildVars({
      s0: "#0a0a0a",
      s1: "#0c0c0c",
      s2: "#0f0f0f",
      s3: "#161616",
      s4: "#1e1e1e",
      border: "rgba(245, 245, 245, 0.08)",
      borderStrong: "rgba(245, 245, 245, 0.14)",
      ink: "#f5f5f5",
      inkSecondary: "#a3a3a3",
      inkMuted: "#737373",
      inkOnPrimary: "#0a0a0a",
      primary: "#ff7a18",
      primaryHover: "#ff8f3a",
      primaryActive: "#e8690c",
      primarySoft: "rgba(255, 122, 24, 0.14)",
    }),
  },
  {
    id: "light",
    name: "Light",
    description: "Crisp daylight surfaces with deep charcoal ink.",
    colorScheme: "light",
    swatches: ["#e6e7ec", "#f5f6f9", "#ffffff", "#e85d04"],
    vars: buildVars({
      s0: "#e6e7ec",
      s1: "#eef0f4",
      s2: "#f5f6f9",
      s3: "#fbfbfd",
      s4: "#ffffff",
      border: "#e2e4ea",
      borderStrong: "#c7cad4",
      ink: "#14161c",
      inkSecondary: "#51535f",
      inkMuted: "#82848f",
      inkOnPrimary: "#ffffff",
      primary: "#e85d04",
      primaryHover: "#f56c12",
      primaryActive: "#cf5203",
      primarySoft: "rgba(232, 93, 4, 0.11)",
    }),
  },
  {
    id: "amoled",
    name: "AMOLED Pitch Black",
    description: "True #000000 pixels engineered for OLED displays.",
    colorScheme: "dark",
    swatches: ["#000000", "#050505", "#111111", "#ff7a18"],
    vars: buildVars({
      s0: "#000000",
      s1: "#000000",
      s2: "#050505",
      s3: "#0f0f0f",
      s4: "#181818",
      border: "#1a1a1a",
      borderStrong: "#2b2b2b",
      ink: "#fafafa",
      inkSecondary: "#a1a1aa",
      inkMuted: "#686872",
      inkOnPrimary: "#000000",
      primary: "#ff7a18",
      primaryHover: "#ff9242",
      primaryActive: "#e56609",
      primarySoft: "rgba(255, 122, 24, 0.16)",
    }),
  },
  {
    id: "midnight",
    name: "Midnight Indigo",
    description: "Deep indigo night sky with electric cobalt accents.",
    colorScheme: "dark",
    swatches: ["#090c1c", "#111732", "#1b234a", "#6366f1"],
    vars: buildVars({
      s0: "#090c1c",
      s1: "#0e1328",
      s2: "#131936",
      s3: "#1c244a",
      s4: "#253060",
      border: "#252e56",
      borderStrong: "#38457a",
      ink: "#eef2ff",
      inkSecondary: "#b4c0eb",
      inkMuted: "#7380b0",
      inkOnPrimary: "#ffffff",
      primary: "#6366f1",
      primaryHover: "#818cf8",
      primaryActive: "#4f46e5",
      primarySoft: "rgba(99, 102, 241, 0.18)",
    }),
  },
  {
    id: "sunset",
    name: "Sunset Ember",
    description: "Warm plum twilight glowing with amber coral.",
    colorScheme: "dark",
    swatches: ["#140c12", "#1e131b", "#2d1d28", "#fb7185"],
    vars: buildVars({
      s0: "#140c12",
      s1: "#1a1018",
      s2: "#22151f",
      s3: "#2e1c29",
      s4: "#3a2534",
      border: "#422a3a",
      borderStrong: "#5b3b50",
      ink: "#fff1f2",
      inkSecondary: "#e2b8c3",
      inkMuted: "#9e7380",
      inkOnPrimary: "#1d070c",
      primary: "#fb7185",
      primaryHover: "#fda4af",
      primaryActive: "#f43f5e",
      primarySoft: "rgba(251, 113, 133, 0.17)",
    }),
  },
  {
    id: "forest",
    name: "Forest Moss",
    description: "Calm pine canopy with vivid moss emerald highlights.",
    colorScheme: "dark",
    swatches: ["#09110c", "#101c15", "#182b20", "#34d399"],
    vars: buildVars({
      s0: "#09110c",
      s1: "#0e1812",
      s2: "#132119",
      s3: "#1b2e23",
      s4: "#233a2d",
      border: "#233b2d",
      borderStrong: "#355844",
      ink: "#ecfdf5",
      inkSecondary: "#a7cdb9",
      inkMuted: "#688c79",
      inkOnPrimary: "#042116",
      primary: "#34d399",
      primaryHover: "#6ee7b7",
      primaryActive: "#10b981",
      primarySoft: "rgba(52, 211, 153, 0.16)",
    }),
  },
  {
    id: "sakura",
    name: "Sakura Dusk",
    description: "Velvety dusk mauve kissed with cherry blossom pink.",
    colorScheme: "dark",
    swatches: ["#160f19", "#201725", "#2c2033", "#f472b6"],
    vars: buildVars({
      s0: "#160f19",
      s1: "#1c1321",
      s2: "#231929",
      s3: "#2e2136",
      s4: "#3a2b44",
      border: "#3e2d49",
      borderStrong: "#574066",
      ink: "#fdf2f8",
      inkSecondary: "#d8b8cc",
      inkMuted: "#947489",
      inkOnPrimary: "#230716",
      primary: "#f472b6",
      primaryHover: "#f9a8d4",
      primaryActive: "#ec4899",
      primarySoft: "rgba(244, 114, 182, 0.16)",
    }),
  },
  {
    id: "cyber",
    name: "Cyber Neon",
    description: "Synthwave carbon grid charged with electric cyan.",
    colorScheme: "dark",
    swatches: ["#070912", "#0d1020", "#141933", "#22d3ee"],
    vars: buildVars({
      s0: "#070912",
      s1: "#0b0f1d",
      s2: "#101528",
      s3: "#171f3a",
      s4: "#1f2a4c",
      border: "#222e52",
      borderStrong: "#33477a",
      ink: "#ecfeff",
      inkSecondary: "#99c4d6",
      inkMuted: "#5c7e96",
      inkOnPrimary: "#041a21",
      primary: "#22d3ee",
      primaryHover: "#67e8f9",
      primaryActive: "#06b6d4",
      primarySoft: "rgba(34, 211, 238, 0.16)",
    }),
  },
  {
    id: "nord",
    name: "Nord Frost",
    description: "Arctic slate blues inspired by the Nord palette.",
    colorScheme: "dark",
    swatches: ["#242933", "#2e3440", "#3b4252", "#88c0d0"],
    vars: buildVars({
      s0: "#242933",
      s1: "#292f3a",
      s2: "#2e3440",
      s3: "#3b4252",
      s4: "#434c5e",
      border: "#3f4759",
      borderStrong: "#525d73",
      ink: "#eceff4",
      inkSecondary: "#d8dee9",
      inkMuted: "#8d99ae",
      inkOnPrimary: "#1b262c",
      primary: "#88c0d0",
      primaryHover: "#9dd0de",
      primaryActive: "#6eb0c3",
      primarySoft: "rgba(136, 192, 208, 0.17)",
    }),
  },
  {
    id: "crimson",
    name: "Crimson Velvet",
    description: "Smoky obsidian burgundy with bold scarlet accents.",
    colorScheme: "dark",
    swatches: ["#12090b", "#1a0e11", "#261519", "#ef4444"],
    vars: buildVars({
      s0: "#12090b",
      s1: "#180d10",
      s2: "#201216",
      s3: "#2b181d",
      s4: "#382026",
      border: "#3d2229",
      borderStrong: "#57323c",
      ink: "#fef2f2",
      inkSecondary: "#ddb6bc",
      inkMuted: "#976d74",
      inkOnPrimary: "#ffffff",
      primary: "#ef4444",
      primaryHover: "#f87171",
      primaryActive: "#dc2626",
      primarySoft: "rgba(239, 68, 68, 0.17)",
    }),
  },
  {
    id: "terminal",
    name: "Retro Terminal",
    description: "CRT phosphor green on pitch-dark console glass.",
    colorScheme: "dark",
    swatches: ["#040a05", "#08120a", "#102114", "#22c55e"],
    vars: buildVars({
      s0: "#040a05",
      s1: "#071009",
      s2: "#0b170e",
      s3: "#122416",
      s4: "#19321f",
      border: "#1b3621",
      borderStrong: "#2c5635",
      ink: "#dcfce7",
      inkSecondary: "#86d69d",
      inkMuted: "#4b855c",
      inkOnPrimary: "#031a09",
      primary: "#22c55e",
      primaryHover: "#4ade80",
      primaryActive: "#16a34a",
      primarySoft: "rgba(34, 197, 94, 0.16)",
    }),
  },
  {
    id: "oceanic",
    name: "Oceanic Deep",
    description: "Abyssal teal depths illuminated by bright aqua.",
    colorScheme: "dark",
    swatches: ["#071318", "#0c1d24", "#132c36", "#38bdf8"],
    vars: buildVars({
      s0: "#071318",
      s1: "#0b1a21",
      s2: "#10242d",
      s3: "#17323f",
      s4: "#1f4151",
      border: "#1d3b49",
      borderStrong: "#2d576b",
      ink: "#f0f9ff",
      inkSecondary: "#a8c9d8",
      inkMuted: "#628799",
      inkOnPrimary: "#041c29",
      primary: "#38bdf8",
      primaryHover: "#7dd3fc",
      primaryActive: "#0ea5e9",
      primarySoft: "rgba(56, 189, 248, 0.17)",
    }),
  },
  {
    id: "solarized",
    name: "Solarized Warm",
    description: "Warm espresso slate paired with golden amber.",
    colorScheme: "dark",
    swatches: ["#14110e", "#1c1814", "#27221c", "#eab308"],
    vars: buildVars({
      s0: "#14110e",
      s1: "#1a1612",
      s2: "#211d18",
      s3: "#2c261f",
      s4: "#383028",
      border: "#3a3229",
      borderStrong: "#52473b",
      ink: "#faf5eb",
      inkSecondary: "#cfc2ad",
      inkMuted: "#8d806e",
      inkOnPrimary: "#1f1603",
      primary: "#eab308",
      primaryHover: "#facc15",
      primaryActive: "#ca8a04",
      primarySoft: "rgba(234, 179, 8, 0.17)",
    }),
  },
];

const PRESET_MAP = new Map<ThemePresetId, ThemePreset>(
  BUILTIN_THEMES.map((preset) => [preset.id, preset]),
);

const LEGACY_STORAGE_KEY = "oc-theme";
const PRESET_STORAGE_KEY = "oc-theme-preset";
const STYLE_ID = "oc-builtin-theme";

export function isThemePresetId(value: string | null | undefined): value is ThemePresetId {
  return typeof value === "string" && PRESET_MAP.has(value as ThemePresetId);
}

export function getPresetById(id: ThemePresetId): ThemePreset {
  return PRESET_MAP.get(id) ?? BUILTIN_THEMES[0]!;
}

function readStoredPreset(): ThemePresetId {
  try {
    const preset = localStorage.getItem(PRESET_STORAGE_KEY);
    if (isThemePresetId(preset)) return preset;
    const legacy = localStorage.getItem(LEGACY_STORAGE_KEY);
    if (legacy === "light") return "light";
  } catch {
    /* ignore */
  }
  return "default-dark";
}

function writeStoredPreset(preset: ThemePreset): void {
  try {
    localStorage.setItem(PRESET_STORAGE_KEY, preset.id);
    localStorage.setItem(LEGACY_STORAGE_KEY, preset.colorScheme);
  } catch {
    /* ignore */
  }
}

function applyPresetToDom(preset: ThemePreset): void {
  if (typeof document === "undefined") return;
  const root = document.documentElement;
  root.dataset.theme = preset.colorScheme;
  root.dataset.themePreset = preset.id;

  let el = document.getElementById(STYLE_ID) as HTMLStyleElement | null;
  if (!el) {
    el = document.createElement("style");
    el.id = STYLE_ID;
    document.head.appendChild(el);
  }
  const declarations = Object.entries(preset.vars)
    .map(([k, v]) => `  ${k}: ${v};`)
    .join("\n");
  el.textContent = `@layer oc-tokens {\n:root[data-theme][data-theme-preset="${preset.id}"] {\n  color-scheme: ${preset.colorScheme};\n${declarations}\n}\n}`;
}

interface ThemePresetStore {
  presetId: ThemePresetId;
  setPreset: (id: ThemePresetId) => void;
}

export const useThemePreset = create<ThemePresetStore>((set) => ({
  presetId: readStoredPreset(),
  setPreset: (id) => {
    const preset = getPresetById(id);
    applyPresetToDom(preset);
    writeStoredPreset(preset);
    set({ presetId: preset.id });
  },
}));

export function setThemePreset(id: ThemePresetId): void {
  useThemePreset.getState().setPreset(id);
}

export function initTheme(): void {
  const id = readStoredPreset();
  const preset = getPresetById(id);
  applyPresetToDom(preset);
  useThemePreset.setState({ presetId: preset.id });
}