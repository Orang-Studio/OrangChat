import {
  app,
  BrowserWindow,
  globalShortcut,
  Menu,
  ipcMain,
  nativeImage,
  session,
  systemPreferences,
} from "electron";
import { join } from "node:path";
import {
  APP_URL,
  PROTOCOL,
  APP_USER_MODEL_ID,
  isAppUrl,
  deepLinkToAppUrl,
  openExternalIfWeb,
} from "./config";
import { loadWindowState, saveWindowState, type WindowState } from "./windowState";
import { getSettings, updateSettings, clampZoom } from "./settings";
import { registerScreenPicker } from "./screenPicker";
import { registerDownloads } from "./downloads";
import { createTray, setTrayAttention, setTrayIcon } from "./tray";
import { syncAutoLaunch } from "./autoLaunch";
import { setUnreadBadge } from "./badge";
import { messageBoxWhenVisible } from "./modal";
import { GamePresence } from "./gamePresence";
import { DiscordIpc, type PresenceKind, type RichPresence } from "./discordIpc";
import {
  registerUpdater,
  checkForUpdates,
  checkForUpdatesReport,
  type UpdateCheckReport,
} from "./updater";

const MAX_ICON_DATA_URL = 2 * 1024 * 1024;
const SHOW_FALLBACK_MS = 1_500;

function applyAppIcon(window: BrowserWindow | null, image: Electron.NativeImage | null): void {
  const bundled = join(__dirname, "..", "build", "icon.png");
  const resolved = image ?? nativeImage.createFromPath(bundled);
  if (resolved.isEmpty()) return;
  window?.setIcon(resolved);
  setTrayIcon(resolved);
}

let mainWindow: BrowserWindow | null = null;
let gamePresence: GamePresence | null = null;
let discordIpc: DiscordIpc | null = null;
const richPresence: Record<PresenceKind, RichPresence | null> = { music: null, app: null };
let quitting = false;
let quitFlushStarted = false;

const isPrimaryInstance = app.requestSingleInstanceLock();
if (!isPrimaryInstance) {
  app.quit();
}

app.setAppUserModelId(APP_USER_MODEL_ID);

if (process.defaultApp) {
  if (process.argv.length >= 2) {
    app.setAsDefaultProtocolClient(PROTOCOL, process.execPath, [join(process.argv[1]!)]);
  }
} else {
  app.setAsDefaultProtocolClient(PROTOCOL);
}

function deepLinkFrom(argv: string[]): string | null {
  const arg = argv.find((a) => a.startsWith(`${PROTOCOL}://`));
  return arg ? deepLinkToAppUrl(arg) : null;
}

function showWindow(): void {
  if (!mainWindow) return;
  if (mainWindow.isMinimized()) mainWindow.restore();
  if (!mainWindow.isVisible()) mainWindow.show();
  mainWindow.focus();
}

function createWindow(startHidden: boolean): BrowserWindow {
  const state = loadWindowState();
  const settings = getSettings();
  let offlineDialog: Promise<void> | null = null;

  const showOffline = (reason: string, url: string): void => {
    if (offlineDialog) return;
    offlineDialog = showOfflineDialog(window, reason, url, startHidden).finally(() => {
      offlineDialog = null;
    });
  };

  const window = new BrowserWindow({
    width: state.width,
    height: state.height,
    x: state.x,
    y: state.y,
    minWidth: 940,
    minHeight: 560,
    show: false,
    backgroundColor: "#16171b",
    autoHideMenuBar: true,
    title: "OrangChat",
    icon: join(__dirname, "..", "build", "icon.png"),
    webPreferences: {
      preload: join(__dirname, "preload.js"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
      spellcheck: true,
      backgroundThrottling: false,
      additionalArguments: [`--orangchat-version=${app.getVersion()}`],
    },
  });

  if (state.maximized) window.maximize();

  const showFallback = startHidden
    ? undefined
    : setTimeout(() => {
        if (!window.isDestroyed() && !window.isVisible()) window.show();
      }, SHOW_FALLBACK_MS);

  window.once("ready-to-show", () => {
    clearTimeout(showFallback);
    if (!startHidden) window.show();
  });

  window.webContents.on("did-finish-load", () => {
    window.webContents.setZoomLevel(getSettings().zoomLevel);
    if (!startHidden && !window.isVisible()) window.show();
  });

  window.webContents.on("zoom-changed", (_event, direction) => {
    const next = clampZoom(window.webContents.getZoomLevel() + (direction === "in" ? 0.5 : -0.5));
    window.webContents.setZoomLevel(next);
    updateSettings({ zoomLevel: next });
  });

  window.on("focus", () => {
    window.flashFrame(false);
    setTrayAttention(false);
  });

  const persist = () => {
    if (window.isDestroyed() || !window.isVisible()) return;
    const maximized = window.isMaximized();
    const bounds = maximized ? window.getNormalBounds() : window.getBounds();
    const next: WindowState = { ...bounds, maximized };
    saveWindowState(next);
  };
  window.on("resize", persist);
  window.on("move", persist);

  window.on("close", (event) => {
    persist();
    if (!quitting && getSettings().closeToTray) {
      event.preventDefault();
      window.hide();
    }
  });

  window.webContents.setWindowOpenHandler(({ url }) => {
    if (isAppUrl(url)) return { action: "allow" };
    openExternalIfWeb(url);
    return { action: "deny" };
  });

  window.webContents.on("will-navigate", (event, url) => {
    if (isAppUrl(url)) return;
    event.preventDefault();
    openExternalIfWeb(url);
  });

  window.webContents.on("will-redirect", (event, url, _inPlace, isMainFrame) => {
    if (isMainFrame && !isAppUrl(url)) {
      event.preventDefault();
      openExternalIfWeb(url);
    }
  });

  window.webContents.on("render-process-gone", (_event, details) => {
    if (details.reason === "clean-exit") return;
    void messageBoxWhenVisible(window, {
      type: "error",
      title: "OrangChat stopped responding",
      message: "The app crashed and needs to reload.",
      buttons: ["Reload", "Quit"],
      defaultId: 0,
    }).then(({ response }) => (response === 0 ? window.reload() : quitApp()));
  });

  window.webContents.on("did-fail-load", (_e, errorCode, errorDescription, validatedURL, isMainFrame) => {
    if (!isMainFrame || errorCode === -3) return;
    showOffline(errorDescription, validatedURL);
  });

  window.on("closed", () => {
    if (mainWindow === window) mainWindow = null;
  });

  void window.loadURL(APP_URL).catch((error: unknown) => {
    if (!window.isDestroyed()) {
      showOffline(error instanceof Error ? error.message : "Navigation failed", APP_URL);
    }
  });
  return window;
}

async function showOfflineDialog(
  window: BrowserWindow,
  initialReason: string,
  initialUrl: string,
  startHidden: boolean,
): Promise<void> {
  let reason = initialReason;
  let url = isAppUrl(initialUrl) ? initialUrl : APP_URL;
  while (!window.isDestroyed()) {
    const { response } = await messageBoxWhenVisible(window, {
      type: "warning",
      title: "Can't reach OrangChat",
      message: "Can't reach chat.oranges.lt",
      detail: `${reason}\n\nCheck your internet connection and try again.`,
      buttons: ["Retry", "Quit"],
      defaultId: 0,
      cancelId: 1,
    });
    if (response !== 0) {
      quitApp();
      return;
    }
    try {
      await window.loadURL(url);
      if (!startHidden && !window.isVisible()) window.show();
      return;
    } catch (error) {
      reason = error instanceof Error ? error.message : "Navigation failed";
      url = APP_URL;
    }
  }
}

function quitApp(): void {
  app.quit();
}

function buildMenu(): void {
  Menu.setApplicationMenu(
    Menu.buildFromTemplate([
      {
        label: "&File",
        submenu: [
          { label: "Reload", accelerator: "CmdOrCtrl+R", click: () => mainWindow?.reload() },
          { type: "separator" },
          { label: "Quit", accelerator: "CmdOrCtrl+Q", click: quitApp },
        ],
      },
      {
        label: "&Edit",
        submenu: [
          { role: "undo" },
          { role: "redo" },
          { type: "separator" },
          { role: "cut" },
          { role: "copy" },
          { role: "paste" },
          { role: "selectAll" },
        ],
      },
      {
        label: "&View",
        submenu: [
          { role: "resetZoom" },
          { role: "zoomIn" },
          { role: "zoomOut" },
          { type: "separator" },
          { role: "togglefullscreen" },
          { role: "toggleDevTools" },
        ],
      },
      {
        label: "&Help",
        submenu: [{ label: "Check for Updates…", click: () => checkForUpdates() }],
      },
    ]),
  );
}

app.on("second-instance", (_event, argv) => {
  const link = deepLinkFrom(argv);
  showWindow();
  if (link) void mainWindow?.loadURL(link);
});

app.on("before-quit", (event) => {
  quitting = true;
  if (!app.isReady() || quitFlushStarted) return;
  quitFlushStarted = true;
  event.preventDefault();
  void Promise.race([
    session.defaultSession.cookies.flushStore().catch(() => {
    }),
    new Promise<void>((resolve) => setTimeout(resolve, 1_500)),
  ]).finally(() => app.quit());
});

app.on("will-quit", () => {
  gamePresence?.dispose();
  discordIpc?.dispose();
  globalShortcut.unregisterAll();
});

app.on("window-all-closed", () => {
  if (!getSettings().closeToTray) quitApp();
});

if (
  process.platform === "linux" &&
  (process.env.XDG_SESSION_TYPE === "wayland" || Boolean(process.env.WAYLAND_DISPLAY))
) {
  app.commandLine.appendSwitch("enable-features", "WebRTCPipeWireCapturer");
}

void app.whenReady().then(() => {
  if (!isPrimaryInstance) return;

  const defaultSession = session.defaultSession;

  const appPermissions = new Set([
    "clipboard-read",
    "clipboard-sanitized-write",
    "display-capture",
    "fullscreen",
    "media",
    "notifications",
    "speaker-selection",
  ]);
  defaultSession.setPermissionRequestHandler((_contents, permission, callback, details) => {
    callback(details.isMainFrame && isAppUrl(details.requestingUrl) && appPermissions.has(permission));
  });

  defaultSession.setPermissionCheckHandler((contents, permission, origin, details) =>
    isAppUrl(origin) && appPermissions.has(permission) &&
    (details.isMainFrame || (contents === null && permission === "notifications")),
  );

  if (process.platform === "darwin") {
    void systemPreferences.askForMediaAccess("microphone");
    void systemPreferences.askForMediaAccess("camera");
  }

  registerScreenPicker(defaultSession, () => mainWindow);
  registerDownloads(defaultSession, () => mainWindow);

  ipcMain.on("badge:set", (event, count: unknown) => {
    if (!isTrustedSender(event)) return;
    if (typeof count !== "number" || !Number.isFinite(count)) return;
    setUnreadBadge(mainWindow, count);
  });

  ipcMain.on("window:flash", (event) => {
    if (!isTrustedSender(event)) return;
    if (!mainWindow || mainWindow.isFocused()) return;
    mainWindow.flashFrame(true);
    setTrayAttention(true);
  });

  ipcMain.on("icon:set", (event, dataUrl: unknown) => {
    if (!isTrustedSender(event)) return;
    if (dataUrl === null) {
      applyAppIcon(mainWindow, null);
      return;
    }
    if (typeof dataUrl !== "string" || !dataUrl.startsWith("data:image/")) return;
    if (dataUrl.length > MAX_ICON_DATA_URL) return;
    const image = nativeImage.createFromDataURL(dataUrl);
    if (image.isEmpty()) return;
    applyAppIcon(mainWindow, image);
  });

  gamePresence = new GamePresence((report) => {
    if (!mainWindow || mainWindow.isDestroyed()) return;
    mainWindow.webContents.send("game:detected", report);
  });

  discordIpc = new DiscordIpc((kind, presence) => {
    richPresence[kind] = presence;
    if (!mainWindow || mainWindow.isDestroyed()) return;
    mainWindow.webContents.send("rpc:activity", kind, presence);
  });

  ipcMain.on("game:set-enabled", (event, enabled: unknown) => {
    if (!isTrustedSender(event)) return;
    if (typeof enabled !== "boolean") return;
    gamePresence?.setEnabled(enabled);
    discordIpc?.setEnabled(enabled);
    if (!enabled) return;
    for (const [kind, presence] of Object.entries(richPresence)) {
      if (presence) event.sender.send("rpc:activity", kind, presence);
    }
  });

  ipcMain.handle("game:list-processes", async (event) => {
    if (!isTrustedSender(event)) return [];
    return gamePresence?.listProcesses() ?? [];
  });

  ipcMain.handle("game:get-overrides", (event) => {
    if (!isTrustedSender(event)) return [];
    return gamePresence?.getOverrides() ?? [];
  });

  ipcMain.handle("game:set-overrides", (event, overrides: unknown) => {
    if (!isTrustedSender(event)) return [];
    return gamePresence?.setOverrides(overrides) ?? [];
  });

  ipcMain.handle("updates:check", async (event): Promise<UpdateCheckReport> => {
    if (!isTrustedSender(event)) {
      return { status: "error", message: "Untrusted sender" };
    }
    return checkForUpdatesReport();
  });

  const settings = getSettings();
  syncAutoLaunch(settings.autoLaunch);

  buildMenu();

  const startHidden = process.argv.includes("--hidden") && settings.closeToTray;
  mainWindow = createWindow(startHidden);

  createTray(() => mainWindow, quitApp);
  registerUpdater(
    () => mainWindow,
    () => {
      quitting = true;
    },
  );

  if (settings.toggleShortcut) {
    try {
      globalShortcut.register(settings.toggleShortcut, () => {
        if (mainWindow?.isVisible() && mainWindow.isFocused()) mainWindow.hide();
        else showWindow();
      });
    } catch {
    }
  }

  const link = deepLinkFrom(process.argv);
  if (link) void mainWindow.loadURL(link);
});

function isTrustedSender(
  event: Electron.IpcMainEvent | Electron.IpcMainInvokeEvent,
): boolean {
  return isAppUrl(event.senderFrame?.url ?? "");
}