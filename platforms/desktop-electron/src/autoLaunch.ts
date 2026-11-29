import { app } from "electron";
import { mkdirSync, readFileSync, unlinkSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const LINUX_AUTOSTART_FILE = "orangchat.desktop";
function linuxAutostartPath(): string {return join(app.getPath("appData"), "autostart", LINUX_AUTOSTART_FILE);}
function desktopArg(value: string): string {return `"${value.replace(/([\\"])/g, "\\$1")}"`;}
function applyLinuxAutoLaunch(enabled: boolean): void {
  const path = linuxAutostartPath();
  if (!enabled) {
    try {
      unlinkSync(path);
    } catch {
    }
    return;
  }

  const directory = join(app.getPath("appData"), "autostart");
  const executable = process.env.APPIMAGE || process.execPath;
  const command = [desktopArg(executable), "--hidden"];
  if (!app.isPackaged) command.splice(1, 0, desktopArg(app.getAppPath()));
  mkdirSync(directory, { recursive: true });
  writeFileSync(
    path,
    [
      "[Desktop Entry]",
      "Type=Application",
      "Version=1.0",
      "Name=OrangChat",
      `Exec=${command.join(" ")}`,
      "Terminal=false",
      "X-GNOME-Autostart-enabled=true",
      "",
    ].join("\n"),
  );
}

export function applyAutoLaunch(enabled: boolean): void {
  if (process.platform === "linux") {
    try {
      applyLinuxAutoLaunch(enabled);
    } catch {
    }
    return;
  }
  if (process.platform !== "win32" && process.platform !== "darwin") return;
  app.setLoginItemSettings({
    openAtLogin: enabled,
    args: ["--hidden"],
  });
}

export function syncAutoLaunch(desired: boolean): void {
  if (process.platform === "linux") {
    try {
      const path = linuxAutostartPath();
      let enabled = false;
      try {
        enabled = readFileSync(path, "utf8").includes("Name=OrangChat");
      } catch {
        enabled = false;
      }
      if (enabled !== desired) applyLinuxAutoLaunch(desired);
    } catch {
    }
    return;
  }
  if (process.platform !== "win32" && process.platform !== "darwin") return;
  const current = app.getLoginItemSettings({ args: ["--hidden"] }).openAtLogin;
  if (current !== desired) applyAutoLaunch(desired);
}