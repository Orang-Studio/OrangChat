import { create } from "zustand";
import {
  APP_BG_OPACITY_DEFAULT,
  clampBackgroundOpacity,
  getPrefs,
  setPref,
} from "./prefs";

const DB_NAME = "orangchat-app-background";
const STORE_NAME = "blobs";
const WALLPAPER_KEY = "wallpaper";
const IDB_MARKER = "idb:wallpaper";
const MAX_WALLPAPER_BYTES = 10 * 1024 * 1024;

function openDb(): Promise<IDBDatabase | null> {
  if (typeof indexedDB === "undefined") return Promise.resolve(null);
  return new Promise((resolve) => {
    try {
      const req = indexedDB.open(DB_NAME, 1);
      req.onupgradeneeded = () => {
        const db = req.result;
        if (!db.objectStoreNames.contains(STORE_NAME)) {
          db.createObjectStore(STORE_NAME);
        }
      };
      req.onsuccess = () => resolve(req.result);
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
}

async function saveWallpaperBlob(blob: Blob): Promise<boolean> {
  const db = await openDb();
  if (!db) return false;
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).put(blob, WALLPAPER_KEY);
      tx.oncomplete = () => resolve(true);
      tx.onerror = () => resolve(false);
    } catch {
      resolve(false);
    }
  });
}

async function loadWallpaperBlob(): Promise<Blob | null> {
  const db = await openDb();
  if (!db) return null;
  return new Promise((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, "readonly");
      const req = tx.objectStore(STORE_NAME).get(WALLPAPER_KEY);
      req.onsuccess = () => resolve(req.result instanceof Blob ? req.result : null);
      req.onerror = () => resolve(null);
    } catch {
      resolve(null);
    }
  });
}

async function deleteWallpaperBlob(): Promise<void> {
  const db = await openDb();
  if (!db) return;
  await new Promise<void>((resolve) => {
    try {
      const tx = db.transaction(STORE_NAME, "readwrite");
      tx.objectStore(STORE_NAME).delete(WALLPAPER_KEY);
      tx.oncomplete = () => resolve();
      tx.onerror = () => resolve();
    } catch {
      resolve();
    }
  });
}

let activeObjectUrl: string | null = null;

function revokeActiveObjectUrl() {
  if (activeObjectUrl) {
    URL.revokeObjectURL(activeObjectUrl);
    activeObjectUrl = null;
  }
}

export interface AppBackgroundState {
  url: string | null;
  source: "none" | "upload" | "url";
  opacity: number;
  setUploadedBackground: (file: File) => Promise<void>;
  setUrlBackground: (url: string) => Promise<void>;
  clearBackground: () => Promise<void>;
  setOpacity: (opacity: number) => void;
}

function initialState(): Pick<AppBackgroundState, "url" | "source" | "opacity"> {
  const prefs = getPrefs();
  const raw = prefs.appBackgroundUrl;
  if (!raw) {
    return {
      url: null,
      source: "none",
      opacity: clampBackgroundOpacity(prefs.appBackgroundOpacity ?? APP_BG_OPACITY_DEFAULT),
    };
  }
  if (raw === IDB_MARKER) {
    return {
      url: null,
      source: "upload",
      opacity: clampBackgroundOpacity(prefs.appBackgroundOpacity ?? APP_BG_OPACITY_DEFAULT),
    };
  }
  return {
    url: raw,
    source: "url",
    opacity: clampBackgroundOpacity(prefs.appBackgroundOpacity ?? APP_BG_OPACITY_DEFAULT),
  };
}

export const useAppBackground = create<AppBackgroundState>((set) => ({
  ...initialState(),

  setUploadedBackground: async (file: File) => {
    if (!file.type.startsWith("image/")) {
      throw new Error("Please select an image file (PNG, JPEG, WebP, or GIF).");
    }
    if (file.size > MAX_WALLPAPER_BYTES) {
      throw new Error("Background image must be 10 MB or smaller.");
    }
    const stored = await saveWallpaperBlob(file);
    revokeActiveObjectUrl();
    if (stored) {
      const objectUrl = URL.createObjectURL(file);
      activeObjectUrl = objectUrl;
      setPref("appBackgroundUrl", IDB_MARKER);
      set({ url: objectUrl, source: "upload" });
      return;
    }
    const dataUrl = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader();
      reader.onload = () => resolve(String(reader.result));
      reader.onerror = () => reject(new Error("Could not read image file."));
      reader.readAsDataURL(file);
    });
    setPref("appBackgroundUrl", dataUrl);
    set({ url: dataUrl, source: "upload" });
  },

  setUrlBackground: async (rawUrl: string) => {
    const trimmed = rawUrl.trim();
    if (!trimmed) {
      await useAppBackground.getState().clearBackground();
      return;
    }
    revokeActiveObjectUrl();
    await deleteWallpaperBlob();
    setPref("appBackgroundUrl", trimmed);
    set({ url: trimmed, source: "url" });
  },

  clearBackground: async () => {
    revokeActiveObjectUrl();
    await deleteWallpaperBlob();
    setPref("appBackgroundUrl", null);
    set({ url: null, source: "none" });
  },

  setOpacity: (next: number) => {
    const clamped = clampBackgroundOpacity(next);
    setPref("appBackgroundOpacity", clamped);
    set({ opacity: clamped });
  },
}));

export async function initAppBackground(): Promise<void> {
  const prefs = getPrefs();
  const opacity = clampBackgroundOpacity(prefs.appBackgroundOpacity ?? APP_BG_OPACITY_DEFAULT);
  if (prefs.appBackgroundUrl === IDB_MARKER) {
    const blob = await loadWallpaperBlob();
    if (blob) {
      revokeActiveObjectUrl();
      const objectUrl = URL.createObjectURL(blob);
      activeObjectUrl = objectUrl;
      useAppBackground.setState({ url: objectUrl, source: "upload", opacity });
      return;
    }
    setPref("appBackgroundUrl", null);
    useAppBackground.setState({ url: null, source: "none", opacity });
    return;
  }
  useAppBackground.setState({
    url: prefs.appBackgroundUrl,
    source: prefs.appBackgroundUrl ? "url" : "none",
    opacity,
  });
}