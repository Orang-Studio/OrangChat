import { execFile } from "node:child_process";
import { promisify } from "node:util";
import { app, session, type BrowserWindow } from "electron";
import { autoUpdater } from "electron-updater";
import { messageBoxWhenVisible } from "./modal";

const execFileAsync = promisify(execFile);

const CHECK_INTERVAL_MS = 6 * 60 * 60 * 1000;

const AUR_PKG = "orangchat-bin";

let getWindow: () => BrowserWindow | null = () => null;
let prepareQuit: () => void = () => {};

let wired = false;
let interactive = false;
let checking = false;
let notifiedVersion: string | null = null;

function activeWindow(): BrowserWindow | null {
  const window = getWindow();
  return window && !window.isDestroyed() ? window : null;
}

function messageBox(
  options: Electron.MessageBoxOptions,
): Promise<Electron.MessageBoxReturnValue> {
  return messageBoxWhenVisible(activeWindow(), options);
}

async function promptToInstall(version: string): Promise<void> {
  const { response } = await messageBox({
    type: "info",
    title: "Update ready",
    message: `OrangChat ${version} is ready to install.`,
    detail: "Restart OrangChat now to finish installing it?",
    buttons: ["Restart now", "Later"],
    defaultId: 0,
    cancelId: 1,
  });

  if (response === 0) {
    prepareQuit();
    await session.defaultSession.cookies.flushStore();
    setImmediate(() => autoUpdater.quitAndInstall());
  }
}

function wireEvents(): void {
  if (wired) return;
  wired = true;

  autoUpdater.autoDownload = true;
  autoUpdater.autoInstallOnAppQuit = true;
  autoUpdater.logger = null;

  autoUpdater.on("update-available", (info) => {
    if (!interactive) return;
    interactive = false;
    void messageBox({
      type: "info",
      title: "Update available",
      message: `OrangChat ${info.version} is available.`,
      detail: "It's downloading now. You'll be asked to restart once it's ready.",
      buttons: ["OK"],
    });
  });

  autoUpdater.on("update-not-available", (info) => {
    checking = false;
    if (!interactive) return;
    interactive = false;
    void messageBox({
      type: "info",
      title: "You're up to date",
      message: `OrangChat ${info.version ?? app.getVersion()} is the latest version.`,
      buttons: ["OK"],
    });
  });

  autoUpdater.on("error", (error) => {
    checking = false;
    if (!interactive) return;
    interactive = false;
    void messageBox({
      type: "error",
      title: "Update check failed",
      message: "Couldn't check for updates.",
      detail: String(error?.message ?? error),
      buttons: ["OK"],
    });
  });

  autoUpdater.on("update-downloaded", async (info) => {
    checking = false;
    interactive = false;
    if (notifiedVersion === info.version) return;
    notifiedVersion = info.version;

    await promptToInstall(info.version);
  });
}

async function runCheck(userInitiated: boolean): Promise<void> {
  if (userInitiated) interactive = true;
  if (checking) return;
  checking = true;
  try {
    const result = await autoUpdater.checkForUpdates();
    if (!result) {
      checking = false;
      if (!interactive) return;
      interactive = false;
      void messageBox({
        type: "error",
        title: "Update check failed",
        message: "Couldn't check for updates.",
        detail: inactiveUpdaterReason(),
        buttons: ["OK"],
      });
    }
  } catch {
    checking = false;
  }
}

let aurInstall: boolean | null = null;

async function isAurInstall(): Promise<boolean> {
  if (aurInstall !== null) return aurInstall;
  if (process.platform !== "linux" || process.env.APPIMAGE) return (aurInstall = false);
  try {
    await execFileAsync("pacman", ["-Qi", AUR_PKG]);
    return (aurInstall = true);
  } catch {
    return (aurInstall = false);
  }
}

async function checkYayUpdate(): Promise<{ available: boolean; version?: string }> {
  try {
    const { stdout } = await execFileAsync("yay", ["-Qu", AUR_PKG]);
    return parseYayOutput(stdout);
  } catch (error) {
    const err = error as { code?: number | string; stdout?: string; stderr?: string };
    if (err.stdout) return parseYayOutput(err.stdout);
    if (err.code === 1 && !err.stderr?.trim()) return { available: false };
    throw error;
  }
}

function parseYayOutput(stdout: string): { available: boolean; version?: string } {
  const line = stdout.split("\n").find((l) => l.startsWith(`${AUR_PKG} `));
  if (!line) return { available: false };
  return { available: true, version: line.split("->").pop()?.trim() };
}

export function registerUpdater(
  getWindowFn: () => BrowserWindow | null,
  prepareQuitFn: () => void = () => {},
): void {
  getWindow = getWindowFn;
  prepareQuit = prepareQuitFn;

  if (!app.isPackaged) return;

  void isAurInstall().then((aur) => {
    if (aur) return;
    wireEvents();
    void runCheck(false);
    setInterval(() => void runCheck(false), CHECK_INTERVAL_MS);
  });
}

function inactiveUpdaterReason(): string {
  if (process.platform === "linux" && !process.env.APPIMAGE) {
    return "Auto-update only works when OrangChat is run as the downloaded .AppImage file itself, not an extracted copy.";
  }
  return "Updater is not active.";
}

export interface UpdateCheckReport {
  status: "current" | "available" | "downloading" | "error" | "dev";
  version?: string;
  message?: string;
  via?: "yay";
  pkg?: string;
}

export async function checkForUpdatesReport(): Promise<UpdateCheckReport> {
  if (!app.isPackaged) {
    return { status: "dev", message: "Update checks only run in the installed app." };
  }
  if (await isAurInstall()) {
    try {
      const { available, version } = await checkYayUpdate();
      return available
        ? { status: "available", version, via: "yay", pkg: AUR_PKG }
        : { status: "current", version };
    } catch (error) {
      return { status: "error", message: error instanceof Error ? error.message : String(error) };
    }
  }
  if (notifiedVersion) {
    void promptToInstall(notifiedVersion);
    return { status: "available", version: notifiedVersion };
  }

  wireEvents();
  try {
    const result = await autoUpdater.checkForUpdates();
    if (!result) return { status: "error", message: inactiveUpdaterReason() };
    const version = result.updateInfo?.version;
    if (result.isUpdateAvailable) {
      return { status: "available", version };
    }
    return { status: "current", version: version ?? app.getVersion() };
  } catch (error) {
    return {
      status: "error",
      message: error instanceof Error ? error.message : String(error),
    };
  }
}

export function checkForUpdates(): void {
  if (!app.isPackaged) {
    void messageBox({
      type: "info",
      title: "Updates unavailable",
      message: "Update checks only run in the installed app.",
      buttons: ["OK"],
    });
    return;
  }
  void isAurInstall().then(async (aur) => {
    if (aur) {
      await checkForUpdatesViaYay();
      return;
    }
    if (notifiedVersion) {
      void promptToInstall(notifiedVersion);
      return;
    }
    wireEvents();
    void runCheck(true);
  });
}

async function checkForUpdatesViaYay(): Promise<void> {
  try {
    const { available, version } = await checkYayUpdate();
    void messageBox(
      available
        ? {
            type: "info",
            title: "Update available",
            message: `OrangChat ${version ?? ""} is available.`,
            detail: `Run "yay -Syu ${AUR_PKG}" to update.`,
            buttons: ["OK"],
          }
        : {
            type: "info",
            title: "You're up to date",
            message: "OrangChat is the latest version.",
            buttons: ["OK"],
          },
    );
  } catch (error) {
    void messageBox({
      type: "error",
      title: "Update check failed",
      message: "Couldn't check for updates.",
      detail: error instanceof Error ? error.message : String(error),
      buttons: ["OK"],
    });
  }
}