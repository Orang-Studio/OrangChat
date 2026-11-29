import { useEffect, useState } from "react";
import { create } from "zustand";
import { fromBase64, openFile } from "@orangchat/shared";
import { api } from "../../lib/api";
import { readVault, updateVault } from "../e2ee/storageKey";
import { MAX_LOCAL_ATTACHMENT, uploadSealedBlob } from "./attachments";

export interface FavoriteGifFile {
  id: string;
  url: string;
  fileId: string;
  key: string;
  nonce: string;
}

export interface FavoriteGif {
  url: string;
  label: string;
  savedAt: number;
  source?: string;
  preview?: string;
  width?: number;
  height?: number;
  file?: FavoriteGifFile;
  pending?: boolean;
}

const STORAGE_KEY = "oc-favorite-gifs";
const VAULT = "favorite-gifs";
const SYNCED_KEY = "oc-favorite-gifs-synced";
const MAX_SAVED = 100;

function parse(raw: unknown): FavoriteGif[] {
  if (!Array.isArray(raw)) return [];
  return raw.filter(
    (g): g is FavoriteGif =>
      typeof g === "object" && g !== null && typeof (g as FavoriteGif).url === "string",
  );
}

function read(): FavoriteGif[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? parse(JSON.parse(raw)) : [];
  } catch {
    return [];
  }
}

function commit(next: FavoriteGif[]): void {
  const kept = new Set(next.map((g) => g.url));
  for (const gone of useFavoriteGifs.getState().gifs)
    if (!kept.has(gone.url) && isLocalGif(gone.url))
      void localGifs("readwrite", (store) => store.delete(gone.url));
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {}
  useFavoriteGifs.setState({ gifs: next });
}

interface FavoriteGifStore {
  gifs: FavoriteGif[];
  toggle: (gif: Omit<FavoriteGif, "savedAt">) => void;
  remove: (url: string) => void;
}

export const useFavoriteGifs = create<FavoriteGifStore>((_, get) => ({
  gifs: read(),
  toggle: (gif) => {
    if (get().gifs.some((g) => g.url === gif.url)) return get().remove(gif.url);
    commit([{ ...gif, savedAt: Date.now(), pending: true }, ...get().gifs].slice(0, MAX_SAVED));
    syncFavoriteGifs();
  },

  remove: (url) => {
    const gone = get().gifs.find((g) => g.url === url);
    commit(get().gifs.filter((g) => g.url !== url));
    if (gone?.pending) return;
    enqueue(async () => {
      await updateVault(VAULT, (current) => wire(remoteList(current)?.filter((g) => g.url !== url) ?? []));
      if (gone?.file) await api(`/me/vault-files/${gone.file.id}`, { method: "DELETE" });
    });
  },
}));

const remoteList = (value: unknown): FavoriteGif[] | null =>
  typeof value === "object" && value !== null ? parse((value as { gifs?: unknown }).gifs) : null;

const wire = (gifs: FavoriteGif[]) => ({
  v: 1,
  gifs: gifs.slice(0, MAX_SAVED).map(({ pending: _, ...gif }) => gif),
});

let queue = Promise.resolve();

function enqueue(run: () => Promise<void>): void {
  queue = queue.then(run).catch(() => {});
}

async function uploadLocal(gif: FavoriteGif): Promise<FavoriteGifFile | undefined> {
  const blob = await localGifs<Blob | undefined>("readonly", (store) => store.get(gif.url));
  if (!blob || blob.size > MAX_LOCAL_ATTACHMENT) return undefined;
  const uploaded = await uploadSealedBlob(new Uint8Array(await blob.arrayBuffer()), {});
  await api(`/me/vault-files/${uploaded.attachment.id}`, { method: "POST" });
  const { fileId, key, nonce } = uploaded;
  return { id: uploaded.attachment.id, url: uploaded.attachment.url, fileId, key, nonce };
}

export function syncFavoriteGifs(): void {
  enqueue(async () => {
    const stored = await readVault(VAULT);
    if (!stored) return;
    const remote = remoteList(stored.value);
    let first = remote === null;
    try {
      first ||= !localStorage.getItem(SYNCED_KEY);
    } catch {}
    const unsynced = (gifs: FavoriteGif[]) => gifs.filter((g) => first || g.pending);
    let merged = remote;
    if (unsynced(useFavoriteGifs.getState().gifs).length > 0) {
      for (const gif of unsynced(useFavoriteGifs.getState().gifs)) {
        if (!isLocalGif(gif.url) || gif.file) continue;
        const file = await uploadLocal(gif).catch(() => undefined);
        if (file)
          commit(useFavoriteGifs.getState().gifs.map((g) => (g.url === gif.url ? { ...g, file } : g)));
      }
      const ready = unsynced(useFavoriteGifs.getState().gifs).filter((g) => !isLocalGif(g.url) || g.file);
      const written = await updateVault(VAULT, (current) => {
        const list = remoteList(current) ?? [];
        return wire([...ready.filter((g) => !list.some((r) => r.url === g.url)), ...list]);
      });
      merged = written && written.gifs;
    }
    if (!merged) return;
    const synced = new Set(merged.map((g) => g.url));
    const waiting = useFavoriteGifs
      .getState()
      .gifs.filter((g) => (first || g.pending) && !synced.has(g.url))
      .map((g) => ({ ...g, pending: true }));
    try {
      localStorage.setItem(SYNCED_KEY, "1");
    } catch {}
    commit([...waiting, ...merged].slice(0, MAX_SAVED));
  });
}

export function isGif(contentType: string | null | undefined, filename: string): boolean {
  if (contentType === "image/gif") return true;
  return contentType == null && filename.toLowerCase().endsWith(".gif");
}

const LOCAL = "local-gif:";

export const isLocalGif = (url: string) => url.startsWith(LOCAL);

let db: Promise<IDBDatabase> | null = null;

function localGifs<T>(
  mode: IDBTransactionMode,
  run: (store: IDBObjectStore) => IDBRequest<T>,
): Promise<T> {
  db ??= new Promise((resolve, reject) => {
    const request = indexedDB.open("oc-favorite-gifs", 1);
    request.onupgradeneeded = () => request.result.createObjectStore("gifs");
    request.onsuccess = () => resolve(request.result);
    request.onerror = () => reject(request.error);
  });
  return db.then(
    (conn) =>
      new Promise<T>((resolve, reject) => {
        const request = run(conn.transaction("gifs", mode).objectStore("gifs"));
        request.onsuccess = () => resolve(request.result);
        request.onerror = () => reject(request.error);
      }),
  );
}

export async function saveLocalGif(gif: Blob, label: string, source: string): Promise<void> {
  const url = LOCAL + crypto.randomUUID();
  await localGifs("readwrite", (store) => store.put(gif, url));
  useFavoriteGifs.getState().toggle({ url, label, source });
}

const downloads = new Map<string, Promise<Blob | undefined>>();

async function download(url: string): Promise<Blob | undefined> {
  const file = useFavoriteGifs.getState().gifs.find((g) => g.url === url)?.file;
  if (!file) return undefined;
  const res = await fetch(file.url, { credentials: "include" });
  if (!res.ok) return undefined;
  const plain = await openFile(
    fromBase64(file.key),
    fromBase64(file.nonce),
    file.fileId,
    new Uint8Array(await res.arrayBuffer()),
  );
  const blob = new Blob([plain.slice().buffer], { type: "image/gif" });
  await localGifs("readwrite", (store) => store.put(blob, url));
  return blob;
}

export async function loadLocalGif(url: string): Promise<Blob | undefined> {
  const stored = await localGifs<Blob | undefined>("readonly", (store) => store.get(url));
  if (stored) return stored;
  let pending = downloads.get(url);
  if (!pending) {
    pending = download(url).finally(() => downloads.delete(url));
    downloads.set(url, pending);
  }
  return pending;
}

export function useGifSrc(url: string): string | undefined {
  const [src, setSrc] = useState(isLocalGif(url) ? undefined : url);
  useEffect(() => {
    if (!isLocalGif(url)) return setSrc(url);
    let objectUrl: string | undefined;
    let live = true;
    void loadLocalGif(url).then((blob) => {
      if (!live || !blob) return;
      objectUrl = URL.createObjectURL(blob);
      setSrc(objectUrl);
    });
    return () => {
      live = false;
      if (objectUrl) URL.revokeObjectURL(objectUrl);
    };
  }, [url]);
  return src;
}