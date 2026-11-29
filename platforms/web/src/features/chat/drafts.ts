import { api } from "../../lib/api";
import { isEncrypted } from "../e2ee/store";

const SYNC_DEBOUNCE_MS = 800;
const keyFor = (channelId: string) => `oc:draft:${channelId}`;

const dirty = new Set<string>();
const timers = new Map<string, ReturnType<typeof setTimeout>>();

function readLocal(channelId: string): string {
  try {
    return localStorage.getItem(keyFor(channelId)) ?? "";
  } catch {
    return "";
  }
}

function writeLocal(channelId: string, content: string): void {
  try {
    if (content) localStorage.setItem(keyFor(channelId), content);
    else localStorage.removeItem(keyFor(channelId));
  } catch {
  }
}

async function pushToServer(channelId: string): Promise<void> {
  if (isEncrypted(channelId)) {
    dirty.delete(channelId);
    return;
  }
  const content = readLocal(channelId);
  try {
    await api(`/channels/${channelId}/draft`, { method: "PUT", json: { content } });
    if (readLocal(channelId) === content) dirty.delete(channelId);
  } catch {
  }
}

export function saveDraft(channelId: string, content: string): void {
  writeLocal(channelId, content);
  dirty.add(channelId);
  clearTimeout(timers.get(channelId));
  timers.set(
    channelId,
    setTimeout(() => void pushToServer(channelId), SYNC_DEBOUNCE_MS),
  );
}

export function saveDraftNow(channelId: string, content: string): void {
  writeLocal(channelId, content);
  dirty.add(channelId);
  clearTimeout(timers.get(channelId));
  void pushToServer(channelId);
}

export function clearDraft(channelId: string): void {
  writeLocal(channelId, "");
  dirty.delete(channelId);
  clearTimeout(timers.get(channelId));
  void api(`/channels/${channelId}/draft`, { method: "DELETE" }).catch(() => {});
}

export async function loadDraft(channelId: string): Promise<string> {
  const local = readLocal(channelId);
  if (local) return local;
  if (isEncrypted(channelId)) return "";
  try {
    const { content } = await api<{ content: string | null }>(
      `/channels/${channelId}/draft`,
    );
    return content ?? "";
  } catch {
    return "";
  }
}

export function flushDrafts(): void {
  for (const channelId of dirty) void pushToServer(channelId);
}

if (typeof window !== "undefined") {
  window.addEventListener("online", flushDrafts);
}