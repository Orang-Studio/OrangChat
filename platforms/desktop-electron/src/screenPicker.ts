import { BrowserWindow, desktopCapturer, ipcMain } from "electron";
import type { Session } from "electron";
import { join } from "node:path";
import { isAppUrl } from "./config";

interface PickerSource {
  id: string;
  name: string;
  thumbnail: string;
  appIcon: string | null;
  isScreen: boolean;
}

let openPicker: BrowserWindow | null = null;

const isWayland =
  process.platform === "linux" &&
  Boolean(process.env.WAYLAND_DISPLAY || process.env.XDG_SESSION_TYPE === "wayland");

async function pickSource(
  parent: BrowserWindow | null,
): Promise<Electron.DesktopCapturerSource | null> {
  const sources = await desktopCapturer.getSources({
    types: ["screen", "window"],
    thumbnailSize: { width: 320, height: 180 },
    fetchWindowIcons: true,
  });

  if (sources.length === 0) return null;

  if (isWayland && sources.length === 1) {
    return sources[0]!;
  }

  const payload: PickerSource[] = sources
    .map((s) => ({
      id: s.id,
      name: s.name,
      thumbnail: s.thumbnail.isEmpty() ? "" : s.thumbnail.toDataURL(),
      appIcon: s.appIcon && !s.appIcon.isEmpty() ? s.appIcon.toDataURL() : null,
      isScreen: s.id.startsWith("screen:"),
    }));

  openPicker?.destroy();

  const picker = new BrowserWindow({
    width: 760,
    height: 560,
    parent: parent ?? undefined,
    modal: Boolean(parent),
    show: false,
    resizable: false,
    minimizable: false,
    maximizable: false,
    fullscreenable: false,
    title: "Choose what to share",
    backgroundColor: "#16171b",
    autoHideMenuBar: true,
    webPreferences: {
      preload: join(__dirname, "pickerPreload.js"),
      contextIsolation: true,
      nodeIntegration: false,
      sandbox: true,
    },
  });
  openPicker = picker;

  return new Promise<Electron.DesktopCapturerSource | null>((resolve) => {
    let settled = false;
    const finish = (id: string | null) => {
      if (settled) return;
      settled = true;
      ipcMain.removeHandler("picker:sources");
      ipcMain.removeListener("picker:choose", onChoose);
      if (openPicker === picker) openPicker = null;
      if (!picker.isDestroyed()) picker.destroy();
      resolve(id ? (sources.find((s) => s.id === id) ?? null) : null);
    };

    const onChoose = (event: Electron.IpcMainEvent, id: unknown) => {
      if (event.sender !== picker.webContents) return;
      finish(typeof id === "string" && payload.some((s) => s.id === id) ? id : null);
    };

    ipcMain.handle("picker:sources", (event) =>
      event.sender === picker.webContents ? payload : [],
    );
    ipcMain.on("picker:choose", onChoose);
    picker.once("closed", () => finish(null));
    picker.once("ready-to-show", () => picker.show());
    void picker.loadFile(join(__dirname, "picker.html"));
  });
}

export function registerScreenPicker(session: Session, getParent: () => BrowserWindow | null): void {
  session.setDisplayMediaRequestHandler((request, callback) => {
    const parent = getParent();
    if (!parent || request.frame !== parent.webContents.mainFrame || !isAppUrl(request.securityOrigin)) {
      callback({});
      return;
    }
    void (async () => {
      try {
        const source = await pickSource(parent);
        if (!source || parent.isDestroyed() || request.frame !== parent.webContents.mainFrame ||
            !isAppUrl(parent.webContents.getURL())) {
          callback({});
          return;
        }
        const wantsLoopback = request.audioRequested && process.platform === "win32";
        callback(wantsLoopback ? { video: source, audio: "loopback" } : { video: source });
      } catch {
        callback({});
      }
    })();
  });
}