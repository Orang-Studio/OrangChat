import { create } from "zustand";
import type { Attachment } from "@orangchat/shared";
export interface UploadingAttachmentState {
  key: string;
  filename: string;
  size: number;
  contentType: string;
  spoiler: boolean;
  preview?: string;
  progress: number;
  attachment?: Attachment;
  error?: string;
  settledAt?: number;
}

interface UploadingState {entries: Record<string, UploadingAttachmentState>;}
const SETTLED_TTL_MS = 5 * 60_000;
const useUploadingStore = create<UploadingState>(() => ({ entries: {} }));
export function registerUploading(state: UploadingAttachmentState): void {
  useUploadingStore.setState((prev) => {
    const now = Date.now();
    const entries: Record<string, UploadingAttachmentState> = {};
    for (const entry of Object.values(prev.entries)) {
      if (entry.settledAt === undefined || now - entry.settledAt < SETTLED_TTL_MS) {
        entries[entry.key] = entry;
      }
    }
    entries[state.key] = state;
    return { entries };
  });
}

export type UploadingPatch = Partial<
  Pick<UploadingAttachmentState, "progress" | "attachment" | "error">
>;

export function patchUploading(key: string, patch: UploadingPatch): void {
  useUploadingStore.setState((prev) => {
    const entry = prev.entries[key];
    if (!entry) return prev;
    const next = { ...entry, ...patch };
    if (next.attachment !== undefined || next.error !== undefined) {
      next.settledAt = Date.now();
    }
    return { entries: { ...prev.entries, [key]: next } };
  });
}

export const useUploadingAttachment = (key: string): UploadingAttachmentState | undefined =>
  useUploadingStore((state) => state.entries[key]);