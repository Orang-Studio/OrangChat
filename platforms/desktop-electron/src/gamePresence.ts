import { execFile } from "node:child_process";
import { readFileSync } from "node:fs";
import { readdir, readFile, readlink } from "node:fs/promises";
import { join } from "node:path";
import {
  getSettings,
  sanitizeGameOverrides,
  updateSettings,
  type GameOverride,
} from "./settings";

export type GamePresenceReport = { gameId: string } | { name: string } | null;

interface RegistryGame {
  id: string;
  executables: string[];
}

const POLL_INTERVAL_MS = 1_500;
const PROCESS_TIMEOUT_MS = 5_000;
const SCAN_STALL_MS = 60_000;
const MAX_CONSECUTIVE_FAILURES = 3;
const PROC_BATCH = 64;
const MAX_ARGS_SCANNED = 64;

const NEVER_A_GAME = new Set([
  "conhost.exe",
  "dolphin",
  "explorer.exe",
  "gameoverlayui",
  "kate",
  "konsole",
  "nautilus",
  "nemo",
  "pcmanfm",
  "plugplay.exe",
  "pressure-vessel-wrap",
  "pv-bwrap",
  "reaper",
  "rpcss.exe",
  "services.exe",
  "srt-logger",
  "start.exe",
  "steam",
  "steam.exe",
  "steamwebhelper",
  "svchost.exe",
  "tabtip.exe",
  "thunar",
  "wine",
  "wine-preloader",
  "wine64",
  "wine64-preloader",
  "winedevice.exe",
  "wineserver",
]);

function normalizeProcessName(value: string): string {
  return (
    value
      .trim()
      .replace(/^"|"$/g, "")
      .replace(/\\/g, "/")
      .split("/")
      .pop()
      ?.toLowerCase()
      .replace(/\.app$/i, "") ?? ""
  );
}

function isPlausibleProcessName(name: string): boolean {
  return name.length > 0 && !/^[-@]/.test(name) && !/[()]/.test(name);
}

function loadRegistry(): RegistryGame[] {
  try {
    const parsed = JSON.parse(readFileSync(join(__dirname, "games.json"), "utf8")) as unknown;
    const games = (parsed as { games?: unknown })?.games;
    if (!Array.isArray(games)) return [];
    return games.flatMap((item): RegistryGame[] => {
      if (!item || typeof item !== "object") return [];
      const candidate = item as { id?: unknown; executables?: unknown };
      if (typeof candidate.id !== "string" || !Array.isArray(candidate.executables)) return [];
      const executables = candidate.executables
        .filter((value): value is string => typeof value === "string")
        .map(normalizeProcessName)
        .filter(Boolean);
      return executables.length > 0 ? [{ id: candidate.id, executables }] : [];
    });
  } catch {
    return [];
  }
}

const registry = loadRegistry();

function firstCsvField(row: string): string {
  const quoted = row.match(/^"((?:[^"]|"")*)"/);
  if (quoted) return quoted[1]!.replace(/""/g, '"');
  return row.split(",", 1)[0] ?? "";
}

function processCommand(): { file: string; args: string[] } {
  return process.platform === "win32"
    ? { file: "tasklist", args: ["/fo", "csv", "/nh"] }
    : { file: "ps", args: ["-eo", "comm="] };
}

async function listViaPs(): Promise<string[]> {
  const { file, args } = processCommand();
  const stdout = await new Promise<string>((resolve, reject) => {
    execFile(
      file,
      args,
      { timeout: PROCESS_TIMEOUT_MS, windowsHide: true, maxBuffer: 4 * 1024 * 1024 },
      (error, output) => (error ? reject(error) : resolve(output)),
    );
  });
  return stdout
    .split(/\r?\n/)
    .map((row) => normalizeProcessName(process.platform === "win32" ? firstCsvField(row) : row))
    .filter(Boolean);
}

async function readProcessNames(pid: string): Promise<string[]> {
  const [comm, cmdline, exe] = await Promise.all([
    readFile(`/proc/${pid}/comm`, "utf8").catch(() => ""),
    readFile(`/proc/${pid}/cmdline`, "utf8").catch(() => ""),
    readlink(`/proc/${pid}/exe`).catch(() => ""),
  ]);

  const argv = cmdline.split("\0").filter(Boolean);
  if (argv.length === 0) return [];

  const names = [comm, argv[0]!, exe.replace(/ \(deleted\)$/, "")];
  for (const arg of argv.slice(1, MAX_ARGS_SCANNED)) {
    if (!arg.startsWith("-") && /\.exe$/i.test(arg)) names.push(arg);
  }
  return names.map(normalizeProcessName).filter(isPlausibleProcessName);
}

async function listViaProc(): Promise<string[]> {
  const pids = (await readdir("/proc")).filter((entry) => /^\d+$/.test(entry));
  const names: string[] = [];
  for (let index = 0; index < pids.length; index += PROC_BATCH) {
    const batch = await Promise.all(pids.slice(index, index + PROC_BATCH).map(readProcessNames));
    for (const list of batch) names.push(...list);
  }
  return names;
}

export async function listRunningProcesses(): Promise<string[]> {
  const names = process.platform === "linux" ? await listViaProc() : await listViaPs();
  return [...new Set(names)]
    .filter((name) => !NEVER_A_GAME.has(name))
    .sort((a, b) => a.localeCompare(b));
}

function reportKey(report: GamePresenceReport): string {
  if (!report) return "none";
  return "gameId" in report ? `game:${report.gameId}` : `name:${report.name}`;
}

export class GamePresence {
  private enabled: boolean | undefined;
  private timer: ReturnType<typeof setInterval> | undefined;
  private lastReportKey: string | undefined;
  private scanning = false;
  private scanStartedAt = 0;
  private failures = 0;

  constructor(private readonly report: (value: GamePresenceReport) => void) {}

  setEnabled(enabled: boolean): void {
    if (this.enabled === enabled) return;
    this.enabled = enabled;
    clearInterval(this.timer);
    this.timer = undefined;

    if (!enabled) {
      this.publish(null);
      return;
    }

    void this.scan();
    this.timer = setInterval(() => void this.scan(), POLL_INTERVAL_MS);
  }

  async listProcesses(): Promise<string[]> {
    if (this.enabled !== true) return [];
    try {
      return await listRunningProcesses();
    } catch {
      return [];
    }
  }

  getOverrides(): GameOverride[] {
    return getSettings().gameOverrides;
  }

  setOverrides(value: unknown): GameOverride[] {
    const gameOverrides = sanitizeGameOverrides(value);
    updateSettings({ gameOverrides });
    if (this.enabled) void this.scan();
    return gameOverrides;
  }

  dispose(): void {
    clearInterval(this.timer);
    this.timer = undefined;
  }

  private publish(next: GamePresenceReport): void {
    const key = reportKey(next);
    if (key === this.lastReportKey) return;
    this.lastReportKey = key;
    this.report(next);
  }

  private async scan(): Promise<void> {
    if (!this.enabled) return;
    if (this.scanning && Date.now() - this.scanStartedAt < SCAN_STALL_MS) return;
    this.scanning = true;
    this.scanStartedAt = Date.now();
    try {
      const running = new Set(await listRunningProcesses());
      this.failures = 0;
      if (!this.enabled) return;

      let next: GamePresenceReport = null;
      for (const game of registry) {
        if (game.executables.some((executable) => running.has(executable))) {
          next = { gameId: game.id };
          break;
        }
      }
      if (!next) {
        const override = getSettings().gameOverrides.find((item) => running.has(item.process));
        if (override) next = { name: override.name };
      }

      this.publish(next);
    } catch {
      this.failures += 1;
      if (this.failures >= MAX_CONSECUTIVE_FAILURES) this.publish(null);
    } finally {
      this.scanning = false;
    }
  }
}