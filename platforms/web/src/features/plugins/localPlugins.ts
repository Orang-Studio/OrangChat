import { create } from "zustand";
import type { PluginContext } from "./types";

export const MAX_LOCAL_PLUGIN_BYTES = 10 * 1024 * 1024;
export const ALLOWED_LOCAL_PLUGIN_EXTENSIONS = [".js", ".mjs", ".css", ".json"] as const;

export type LocalPluginKind = "js" | "mjs" | "css" | "json";

export interface LocalPluginMeta {
  id: string;
  name: string;
  filename: string;
  kind: LocalPluginKind;
  size: number;
  enabled: boolean;
  uploadedAt: string;
}

export interface LocalPluginRecord extends LocalPluginMeta {
  content: string;
}

export interface LocalPluginStorage {
  getAll(): Promise<LocalPluginRecord[]>;
  get(id: string): Promise<LocalPluginRecord | null>;
  put(record: LocalPluginRecord): Promise<void>;
  delete(id: string): Promise<void>;
}

const DB_NAME = "orangchat-local-plugins";
const DB_VERSION = 1;
const STORE_NAME = "plugins";

export function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export function stripCssImports(css: string): string {
  return css.replace(/@import\s+(?:url\([^)]*\)|"[^"]*"|'[^']*')[^;]*;?/gi, "");
}

export function detectPluginKind(filename: string): LocalPluginKind | null {
  const lower = filename.trim().toLowerCase();
  if (lower.endsWith(".mjs")) return "mjs";
  if (lower.endsWith(".js")) return "js";
  if (lower.endsWith(".css")) return "css";
  if (lower.endsWith(".json")) return "json";
  return null;
}

export function validateLocalPluginFile(file: {
  name: string;
  size: number;
}): { ok: true; kind: LocalPluginKind } | { ok: false; error: string } {
  const kind = detectPluginKind(file.name);
  if (!kind) {
    return {
      ok: false,
      error: `Unsupported file type "${file.name}". Allowed formats: ${ALLOWED_LOCAL_PLUGIN_EXTENSIONS.join(", ")}.`,
    };
  }
  if (file.size > MAX_LOCAL_PLUGIN_BYTES) {
    return {
      ok: false,
      error: `File "${file.name}" is ${formatBytes(file.size)}, which exceeds the 10 MB (${formatBytes(MAX_LOCAL_PLUGIN_BYTES)}) limit.`,
    };
  }
  return { ok: true, kind };
}

export function derivePluginName(filename: string, kind: LocalPluginKind, content: string): string {
  if (kind === "json") {
    try {
      const parsed = JSON.parse(content) as { name?: unknown };
      if (typeof parsed.name === "string" && parsed.name.trim()) {
        return parsed.name.trim().slice(0, 80);
      }
    } catch {
    }
  }
  const stem = filename.replace(/\.[^.]+$/, "").trim();
  return stem.slice(0, 80) || filename;
}

export function createMemoryLocalPluginStorage(): LocalPluginStorage {
  const map = new Map<string, LocalPluginRecord>();
  return {
    async getAll() {
      return [...map.values()].sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
    },
    async get(id) {
      return map.get(id) ?? null;
    },
    async put(record) {
      map.set(record.id, { ...record });
    },
    async delete(id) {
      map.delete(id);
    },
  };
}

function createIndexedDbStorage(): LocalPluginStorage {
  const fallback = createMemoryLocalPluginStorage();

  const openDb = (): Promise<IDBDatabase | null> => {
    if (typeof indexedDB === "undefined") return Promise.resolve(null);
    return new Promise((resolve) => {
      try {
        const req = indexedDB.open(DB_NAME, DB_VERSION);
        req.onupgradeneeded = () => {
          const db = req.result;
          if (!db.objectStoreNames.contains(STORE_NAME)) {
            db.createObjectStore(STORE_NAME, { keyPath: "id" });
          }
        };
        req.onsuccess = () => resolve(req.result);
        req.onerror = () => resolve(null);
      } catch {
        resolve(null);
      }
    });
  };

  return {
    async getAll() {
      const db = await openDb();
      if (!db) return fallback.getAll();
      return new Promise((resolve, reject) => {
        const tx = db.transaction(STORE_NAME, "readonly");
        const req = tx.objectStore(STORE_NAME).getAll();
        req.onsuccess = () => {
          const items = (req.result as LocalPluginRecord[]) ?? [];
          items.sort((a, b) => b.uploadedAt.localeCompare(a.uploadedAt));
          resolve(items);
        };
        req.onerror = () => reject(req.error ?? new Error("Failed to read local plugins"));
      });
    },
    async get(id) {
      const db = await openDb();
      if (!db) return fallback.get(id);
      return new Promise((resolve, reject) => {
        const tx = db.transaction(STORE_NAME, "readonly");
        const req = tx.objectStore(STORE_NAME).get(id);
        req.onsuccess = () => resolve((req.result as LocalPluginRecord | undefined) ?? null);
        req.onerror = () => reject(req.error ?? new Error("Failed to read local plugin"));
      });
    },
    async put(record) {
      const db = await openDb();
      if (!db) return fallback.put(record);
      return new Promise((resolve, reject) => {
        const tx = db.transaction(STORE_NAME, "readwrite");
        tx.objectStore(STORE_NAME).put(record);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error ?? new Error("Failed to save local plugin"));
      });
    },
    async delete(id) {
      const db = await openDb();
      if (!db) return fallback.delete(id);
      return new Promise((resolve, reject) => {
        const tx = db.transaction(STORE_NAME, "readwrite");
        tx.objectStore(STORE_NAME).delete(id);
        tx.oncomplete = () => resolve();
        tx.onerror = () => reject(tx.error ?? new Error("Failed to delete local plugin"));
      });
    },
  };
}

function toMeta(record: LocalPluginRecord): LocalPluginMeta {
  return {
    id: record.id,
    name: record.name,
    filename: record.filename,
    kind: record.kind,
    size: record.size,
    enabled: record.enabled,
    uploadedAt: record.uploadedAt,
  };
}

interface LocalPluginRuntimeContext extends PluginContext {
  onUnload: (fn: () => void) => void;
}

const runningDisposers = new Map<string, () => void>();
let localPluginsActive = true;
let activeStorage: LocalPluginStorage = createIndexedDbStorage();

export function setLocalPluginStorageForTesting(storage: LocalPluginStorage): void {
  activeStorage = storage;
}

function injectLocalStyle(pluginId: string, css: string): () => void {
  if (typeof document === "undefined") return () => {};
  const el = document.createElement("style");
  el.dataset.ocLocalPlugin = pluginId;
  el.textContent = stripCssImports(css);
  document.head.appendChild(el);
  return () => el.remove();
}

function removeAllPluginStyles(pluginId: string): void {
  if (typeof document === "undefined") return;
  document
    .querySelectorAll(`style[data-oc-local-plugin="${CSS.escape(pluginId)}"]`)
    .forEach((node) => node.remove());
}

async function runJsPlugin(
  pluginId: string,
  code: string,
  ctx: LocalPluginRuntimeContext,
  disposers: (() => void)[],
): Promise<void> {
  if (typeof Blob !== "undefined" && typeof URL !== "undefined" && typeof URL.createObjectURL === "function") {
    const blobUrl = URL.createObjectURL(new Blob([code], { type: "text/javascript" }));
    try {
      const mod = (await import(/* @vite-ignore */ blobUrl)) as {
        default?:
          | ((c: LocalPluginRuntimeContext) => void | (() => void))
          | { start?: (c: LocalPluginRuntimeContext) => void | (() => void); stop?: () => void };
        start?: (c: LocalPluginRuntimeContext) => void | (() => void);
        stop?: () => void;
      };
      const entry = mod.default;
      if (typeof entry === "function") {
        const teardown = entry(ctx);
        if (typeof teardown === "function") disposers.push(teardown);
        return;
      }
      if (entry && typeof entry === "object" && typeof entry.start === "function") {
        const teardown = entry.start(ctx);
        if (typeof teardown === "function") disposers.push(teardown);
        if (typeof entry.stop === "function") disposers.push(() => entry.stop?.());
        return;
      }
      if (typeof mod.start === "function") {
        const teardown = mod.start(ctx);
        if (typeof teardown === "function") disposers.push(teardown);
        if (typeof mod.stop === "function") disposers.push(() => mod.stop?.());
        return;
      }
      return;
    } catch (esmErr) {
      try {
        const fn = new Function("ctx", code) as (c: LocalPluginRuntimeContext) => unknown;
        const result = fn(ctx);
        if (typeof result === "function") disposers.push(result as () => void);
        return;
      } catch (fallbackErr) {
        console.error(`[local-plugins] ${pluginId} failed to execute`, esmErr, fallbackErr);
        throw fallbackErr instanceof Error ? fallbackErr : new Error("Plugin execution failed");
      }
    } finally {
      URL.revokeObjectURL(blobUrl);
    }
  }

  const fn = new Function("ctx", code) as (c: LocalPluginRuntimeContext) => unknown;
  const result = fn(ctx);
  if (typeof result === "function") disposers.push(result as () => void);
}

export async function startLocalPlugin(record: LocalPluginRecord): Promise<void> {
  if (runningDisposers.has(record.id)) return;
  const disposers: (() => void)[] = [];

  const ctx: LocalPluginRuntimeContext = {
    css: (text: string) => {
      const dispose = injectLocalStyle(record.id, text);
      disposers.push(dispose);
      return dispose;
    },
    setting: () => undefined,
    onUnload: (fn: () => void) => {
      disposers.push(fn);
    },
  };

  try {
    if (record.kind === "css") {
      ctx.css(record.content);
    } else if (record.kind === "json") {
      const parsed = JSON.parse(record.content) as {
        css?: unknown;
        vars?: unknown;
        code?: unknown;
      };
      if (parsed.vars && typeof parsed.vars === "object" && !Array.isArray(parsed.vars)) {
        const rules = Object.entries(parsed.vars as Record<string, unknown>)
          .filter(
            ([k, v]) =>
              typeof v === "string" &&
              /^--oc-[a-z0-9-]+$/.test(k) &&
              /^[#a-zA-Z0-9(),.%/ -]+$/.test(v),
          )
          .map(([k, v]) => `${k}: ${v as string};`)
          .join(" ");
        if (rules) ctx.css(`:root { ${rules} }`);
      }
      if (typeof parsed.css === "string" && parsed.css.trim()) {
        ctx.css(parsed.css);
      }
      if (typeof parsed.code === "string" && parsed.code.trim()) {
        await runJsPlugin(record.id, parsed.code, ctx, disposers);
      }
    } else {
      await runJsPlugin(record.id, record.content, ctx, disposers);
    }

    runningDisposers.set(record.id, () => {
      for (const dispose of disposers) {
        try {
          dispose();
        } catch (err) {
          console.error(`[local-plugins] ${record.id} failed to stop`, err);
        }
      }
      removeAllPluginStyles(record.id);
    });
  } catch (err) {
    for (const dispose of disposers) {
      try {
        dispose();
      } catch {
        /* ignore */
      }
    }
    removeAllPluginStyles(record.id);
    throw err;
  }
}

export function stopLocalPlugin(pluginId: string): void {
  runningDisposers.get(pluginId)?.();
  runningDisposers.delete(pluginId);
  removeAllPluginStyles(pluginId);
}

interface LocalPluginStore {
  plugins: LocalPluginMeta[];
  loaded: boolean;
  errors: Record<string, string>;
  hydrate: () => Promise<void>;
  uploadFile: (file: File) => Promise<LocalPluginMeta>;
  setEnabled: (id: string, enabled: boolean) => Promise<void>;
  remove: (id: string) => Promise<void>;
}

export const useLocalPlugins = create<LocalPluginStore>((set) => ({
  plugins: [],
  loaded: false,
  errors: {},
  hydrate: async () => {
    const records = await activeStorage.getAll();
    set({ plugins: records.map(toMeta), loaded: true });
    if (localPluginsActive) {
      for (const rec of records) {
        if (!rec.enabled) continue;
        try {
          await startLocalPlugin(rec);
        } catch (err) {
          const msg = err instanceof Error ? err.message : "Failed to load local plugin";
          set((s) => ({ errors: { ...s.errors, [rec.id]: msg } }));
        }
      }
    }
  },

  uploadFile: async (file: File) => {
    const check = validateLocalPluginFile(file);
    if (!check.ok) throw new Error(check.error);
    const content = await file.text();
    if (check.kind === "json") {
      try {
        JSON.parse(content);
      } catch {
        throw new Error(`"${file.name}" is not valid JSON.`);
      }
    }
    const id =
      typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
        ? `local-${crypto.randomUUID()}`
        : `local-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;

    const record: LocalPluginRecord = {
      id,
      name: derivePluginName(file.name, check.kind, content),
      filename: file.name,
      kind: check.kind,
      size: file.size,
      enabled: true,
      uploadedAt: new Date().toISOString(),
      content,
    };

    await activeStorage.put(record);
    const meta = toMeta(record);
    set((s) => ({
      plugins: [meta, ...s.plugins],
      loaded: true,
    }));

    if (localPluginsActive) {
      try {
        await startLocalPlugin(record);
        set((s) => {
          const { [record.id]: _, ...rest } = s.errors;
          return { errors: rest };
        });
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Plugin failed to start";
        set((s) => ({ errors: { ...s.errors, [record.id]: msg } }));
      }
    }

    return meta;
  },

  setEnabled: async (id: string, enabled: boolean) => {
    const record = await activeStorage.get(id);
    if (!record) return;
    const updated: LocalPluginRecord = { ...record, enabled };
    await activeStorage.put(updated);
    set((s) => ({
      plugins: s.plugins.map((p) => (p.id === id ? { ...p, enabled } : p)),
    }));
    if (enabled && localPluginsActive) {
      try {
        await startLocalPlugin(updated);
        set((s) => {
          const { [id]: _, ...rest } = s.errors;
          return { errors: rest };
        });
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Plugin failed to start";
        set((s) => ({ errors: { ...s.errors, [id]: msg } }));
      }
    } else {
      stopLocalPlugin(id);
      set((s) => {
        const { [id]: _, ...rest } = s.errors;
        return { errors: rest };
      });
    }
  },

  remove: async (id: string) => {
    stopLocalPlugin(id);
    await activeStorage.delete(id);
    set((s) => {
      const { [id]: _, ...rest } = s.errors;
      return {
        plugins: s.plugins.filter((p) => p.id !== id),
        errors: rest,
      };
    });
  },
}));

export function setLocalPluginsActive(next: boolean): void {
  localPluginsActive = next;
  if (!next) {
    for (const id of [...runningDisposers.keys()]) stopLocalPlugin(id);
    return;
  }
  void activeStorage.getAll().then(async (records) => {
    for (const rec of records) {
      if (!rec.enabled) continue;
      try {
        await startLocalPlugin(rec);
      } catch (err) {
        const msg = err instanceof Error ? err.message : "Failed to load local plugin";
        useLocalPlugins.setState((s) => ({ errors: { ...s.errors, [rec.id]: msg } }));
      }
    }
  });
}

export async function initLocalPlugins(initiallyActive = true): Promise<void> {
  localPluginsActive = initiallyActive;
  await useLocalPlugins.getState().hydrate();
}