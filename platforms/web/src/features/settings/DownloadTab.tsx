import { useEffect, useMemo, useState } from "react";
import type { IconType } from "react-icons";
import { FaAndroid, FaApple, FaLinux, FaWindows } from "react-icons/fa";
import { SectionTitle } from "./controls";
import { t } from "../../lib/i18n";

interface Platform {
  id: string;
  label: string;
  detail: string;
  href: string;
  Icon: IconType;
  iconClass: string;
  secondary?: { label: string; href: string };
}

interface AndroidManifest {
  versionName?: unknown;
  apkUrl?: unknown;
}

interface DesktopRelease {
  version: string;
  path?: string;
}

const BASE = "https://chat.oranges.lt/download";

const ANDROID_FALLBACK_VER = "1.5.0";
const DESKTOP_FALLBACK_VER = "1.5.0";

function parseElectronLatestYml(raw: string): DesktopRelease | null {
  const versionMatch = /^version:\s*['"]?([0-9]+\.[0-9]+\.[0-9]+(?:-[0-9A-Za-z.-]+)?)['"]?\s*$/m.exec(
    raw,
  );
  if (!versionMatch?.[1]) return null;
  const pathMatch = /^path:\s*['"]?([^\r\n'"]+)['"]?\s*$/m.exec(raw);
  const path = pathMatch?.[1]?.trim();
  const safePath =
    path && !path.includes("/") && !path.includes("\\") && !path.includes("..") ? path : undefined;
  return { version: versionMatch[1], path: safePath };
}

function safeApkUrl(rawUrl: unknown, fallbackVersion: string): string {
  if (typeof rawUrl === "string") {
    try {
      const parsed = new URL(rawUrl, window.location.origin);
      if (
        (parsed.protocol === "https:" || parsed.origin === window.location.origin) &&
        parsed.pathname.toLowerCase().endsWith(".apk")
      ) {
        return parsed.href;
      }
    } catch {
    }
  }
  return `${BASE}/android/orangchat-${fallbackVersion}.apk`;
}

export function DownloadTab() {
  const [android, setAndroid] = useState<{ version: string; href: string }>({
    version: ANDROID_FALLBACK_VER,
    href: `${BASE}/android/orangchat-${ANDROID_FALLBACK_VER}.apk`,
  });
  const [windows, setWindows] = useState<DesktopRelease>({
    version: DESKTOP_FALLBACK_VER,
    path: `OrangChat-Setup-${DESKTOP_FALLBACK_VER}.exe`,
  });
  const [linux, setLinux] = useState<DesktopRelease>({
    version: DESKTOP_FALLBACK_VER,
    path: `OrangChat-${DESKTOP_FALLBACK_VER}-x86_64.AppImage`,
  });

  useEffect(() => {
    const controller = new AbortController();

    void fetch("/download/android/update.json", {
      cache: "no-store",
      signal: controller.signal,
    })
      .then((res) => (res.ok ? (res.json() as Promise<AndroidManifest>) : null))
      .then((manifest) => {
        if (!manifest || typeof manifest.versionName !== "string" || !manifest.versionName.trim()) {
          return;
        }
        const version = manifest.versionName.trim();
        setAndroid({
          version,
          href: safeApkUrl(manifest.apkUrl, version),
        });
      })
      .catch(() => {});

    void fetch("/download/windows/latest.yml", {
      cache: "no-store",
      signal: controller.signal,
    })
      .then((res) => (res.ok ? res.text() : null))
      .then((text) => {
        const parsed = text ? parseElectronLatestYml(text) : null;
        if (parsed) setWindows(parsed);
      })
      .catch(() => {});

    void fetch("/download/linux/latest-linux.yml", {
      cache: "no-store",
      signal: controller.signal,
    })
      .then((res) => (res.ok ? res.text() : null))
      .then((text) => {
        const parsed = text ? parseElectronLatestYml(text) : null;
        if (parsed) setLinux(parsed);
      })
      .catch(() => {});

    return () => controller.abort();
  }, []);

  const platforms = useMemo<Platform[]>(
    () => [
      {
        id: "android",
        label: "Android",
        detail: `v${android.version} · APK · Android 12+`,
        href: android.href,
        Icon: FaAndroid,
        iconClass: "text-[#3ddc84]",
      },
      {
        id: "windows",
        label: "Windows",
        detail: `v${windows.version} · Installer · Windows 10+`,
        href: `${BASE}/windows/${windows.path ?? `OrangChat-Setup-${windows.version}.exe`}`,
        Icon: FaWindows,
        iconClass: "text-[#0078d4]",
      },
      {
        id: "linux",
        label: "Linux",
        detail: `v${linux.version} · AppImage · AUR: orangchat-bin`,
        href: `${BASE}/linux/${linux.path ?? `OrangChat-${linux.version}-x86_64.AppImage`}`,
        Icon: FaLinux,
        iconClass: "text-ink",
        secondary: {
          label: "or download the .tar.gz",
          href: `${BASE}/linux/OrangChat-${linux.version}-x64.tar.gz`,
        },
      },
    ],
    [android, windows, linux],
  );

  return (
    <div className="space-y-6">
      <div>
        <SectionTitle>{t("downloadTab.getTheApp")}</SectionTitle>
        <p className="mb-4 text-sm text-ink-secondary">
          {t("downloadTab.orangchatRunsInYourBrowserBut")}
        </p>
        <ul className="space-y-2">
          {platforms.map(({ id, label, detail, href, Icon, iconClass, secondary }) => (
            <li key={id}>
              <a
                href={href}
                target="_blank"
                rel="noopener noreferrer"
                className="flex items-center gap-3 rounded-lg border border-border bg-surface-1 px-3 py-3 transition-colors hover:bg-surface-3"
              >
                <Icon aria-hidden className={`size-7 shrink-0 ${iconClass}`} />
                <span className="min-w-0 flex-1">
                  <span className="block text-sm font-medium text-ink">{label}</span>
                  <span className="block truncate text-xs text-ink-muted">{detail}</span>
                </span>
                <span className="text-xs font-medium text-primary">{t("common.download")}</span>
              </a>
              {secondary && (
                <a
                  href={secondary.href}
                  target="_blank"
                  rel="noopener noreferrer"
                  className="mt-1 ml-10 block text-xs text-ink-muted underline-offset-2 hover:text-ink hover:underline"
                >
                  {secondary.label}
                </a>
              )}
            </li>
          ))}
        </ul>
        <p className="mt-3 flex items-center gap-1.5 text-xs text-ink-muted">
          <FaApple aria-hidden className="size-3.5" /> {t("downloadTab.macosIosArentAvailableYet")}
        </p>
      </div>
    </div>
  );
}