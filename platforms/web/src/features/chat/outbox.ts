import { useMemo } from "react";
import { create } from "zustand";
import { useShallow } from "zustand/react/shallow";
import type {
  Attachment,
  ClientToServerEvents,
  Message,
  SealedAttachmentRef,
} from "@orangchat/shared";
import { socket } from "../../lib/socket";
import { useAuthStore } from "../../stores/auth";
import { toast } from "../../stores/toasts";
import { seal } from "../e2ee/conversation";
import {
  allQueued,
  clearQueuedMessages,
  deleteQueued,
  openLocal,
  putQueued,
  sealLocal,
} from "../e2ee/keystore";
import { isEncrypted } from "../e2ee/store";
import { StrictModeError } from "../e2ee/strict";

export interface OutgoingMessagePayload {
  channelId: string;
  content: string;
  replyToId?: string;
  attachmentIds?: string[];
  spoilerAttachmentIds?: string[];
  optimisticAttachments?: Attachment[];
  sealedAttachments?: SealedAttachmentRef[];
}

interface PendingOutgoing {
  localId: string;
  authorId: string;
  payload: OutgoingMessagePayload;
  message: Message;
  sealedCiphertext?: string;
  awaitingVerification?: boolean;
  failed?: boolean;
  failure?: string;
  holding?: boolean;
}

export type AttachmentPatch = Pick<
  OutgoingMessagePayload,
  "attachmentIds" | "spoilerAttachmentIds" | "optimisticAttachments" | "sealedAttachments"
>;

interface OutboxState {
  entries: PendingOutgoing[];
  error: string | null;
}

export const useMessageOutbox = create<OutboxState>(() => ({
  entries: [],
  error: null,
}));

let appendConfirmed: ((message: Message) => void | Promise<void>) | null = null;
let registered = false;
let flushing = false;

class SocketDisconnectedError extends Error {}

const encoder = new TextEncoder();
const decoder = new TextDecoder();

const removeEntry = (localId: string) => {
  useMessageOutbox.setState((state) => ({
    entries: state.entries.filter((entry) => entry.localId !== localId),
  }));
  void deleteQueued(localId).catch(() => {});
};

async function persistQueued(entry: PendingOutgoing): Promise<void> {
  try {
    const sealed = await sealLocal(
      encoder.encode(
        JSON.stringify({ payload: entry.payload, createdAt: entry.message.createdAt }),
      ),
    );
    await putQueued({
      id: entry.localId,
      authorId: entry.authorId,
      channelId: entry.payload.channelId,
      queuedAt: entry.message.createdAt,
      ...sealed,
    });
  } catch {
  }
}

export async function restoreQueuedMessages(): Promise<void> {
  const author = useAuthStore.getState().user;
  if (!author) return;

  let records;
  try {
    records = await allQueued();
  } catch {
    return;
  }

  const restored: PendingOutgoing[] = [];
  for (const record of records) {
    if (record.authorId !== author.id) {
      await deleteQueued(record.id).catch(() => {});
      continue;
    }
    try {
      const body = JSON.parse(decoder.decode(await openLocal(record))) as {
        payload: OutgoingMessagePayload;
        createdAt: string;
      };
      restored.push({
        localId: record.id,
        authorId: record.authorId,
        payload: body.payload,
        awaitingVerification: true,
        message: {
          id: record.id,
          clientId: record.id,
          channelId: body.payload.channelId,
          author,
          content: body.payload.content,
          createdAt: body.createdAt,
          editedAt: null,
          replyToId: body.payload.replyToId ?? null,
          attachments: body.payload.optimisticAttachments ?? [],
          reactions: [],
          pinned: false,
          pinnedAt: null,
        },
      });
    } catch {
      await deleteQueued(record.id).catch(() => {});
    }
  }

  if (restored.length === 0) return;
  useMessageOutbox.setState((state) => ({
    entries: [
      ...restored.filter((r) => !state.entries.some((e) => e.localId === r.localId)),
      ...state.entries,
    ],
  }));
  void flushOutbox();
}

async function emitPending(entry: PendingOutgoing): Promise<Message> {
  if (!socket.connected) throw new SocketDisconnectedError();
  const {
    optimisticAttachments: _optimisticAttachments,
    sealedAttachments,
    ...plainPayload
  } = entry.payload;

  let wirePayload: Parameters<ClientToServerEvents["message:send"]>[0] = plainPayload;
  if (isEncrypted(entry.payload.channelId)) {
    const sealed = await seal(entry.payload.channelId, {
      text: entry.payload.content,
      clientId: entry.localId,
      sentAt: entry.message.createdAt,
      replyTo: entry.payload.replyToId ?? null,
      attachments: sealedAttachments,
    });
    entry.sealedCiphertext = sealed.ciphertext;
    wirePayload = {
      ...plainPayload,
      spoilerAttachmentIds: undefined,
      content: "",
      ...sealed,
    };
  }

  return new Promise((resolve, reject) => {
    const disconnected = () => {
      cleanup();
      reject(new SocketDisconnectedError());
    };
    const cleanup = () => socket.off("disconnect", disconnected);
    socket.once("disconnect", disconnected);
    socket.emit("message:send", wirePayload, (response) => {
      cleanup();
      if (response.ok) resolve(response.data);
      else reject(new Error(response.error));
    });
  });
}

async function confirmEntry(entry: PendingOutgoing, sent: Message): Promise<void> {
  await appendConfirmed?.({ ...sent, clientId: entry.localId });
  removeEntry(entry.localId);
}

function markAwaitingVerification(localId: string): void {
  useMessageOutbox.setState((state) => ({
    entries: state.entries.map((entry) =>
      entry.localId === localId ? { ...entry, awaitingVerification: true } : entry,
    ),
  }));
}

async function flushOutbox(): Promise<void> {
  if (flushing || !socket.connected) return;
  flushing = true;
  try {
    const blocked = new Set<string>();

    const currentAuthor = useAuthStore.getState().user?.id;
    for (const stale of useMessageOutbox.getState().entries) {
      if (stale.authorId !== currentAuthor) removeEntry(stale.localId);
    }

    while (socket.connected) {
      const entry = useMessageOutbox
        .getState()
        .entries.find(
          (candidate) =>
            !blocked.has(candidate.payload.channelId) &&
            !candidate.failed &&
            !candidate.holding,
        );
      if (!entry) break;

      if (entry.authorId !== useAuthStore.getState().user?.id) {
        removeEntry(entry.localId);
        continue;
      }

      try {
        const sent = await emitPending(entry);
        await confirmEntry(entry, sent);
      } catch (error) {
        if (error instanceof SocketDisconnectedError) break;
        if (error instanceof StrictModeError) {
          blocked.add(entry.payload.channelId);
          markAwaitingVerification(entry.localId);
          await persistQueued(entry);
          continue;
        }
        const failure = error instanceof Error ? error.message : "Failed to send message";
        useMessageOutbox.setState((state) => ({
          entries: state.entries.map((candidate) =>
            candidate.localId === entry.localId
              ? { ...candidate, failed: true, failure }
              : candidate,
          ),
        }));
        toast.error(`Message not sent: ${failure}`);
      }
    }
  } finally {
    flushing = false;
    if (
      socket.connected &&
      useMessageOutbox
        .getState()
        .entries.some((e) => !e.awaitingVerification && !e.failed && !e.holding)
    ) {
      queueMicrotask(() => void flushOutbox());
    }
  }
}

export function registerMessageOutbox(
  onConfirmed: (message: Message) => void | Promise<void>,
): void {
  appendConfirmed = onConfirmed;
  if (registered) return;
  registered = true;
  socket.on("connect", () => void flushOutbox());
  void restoreQueuedMessages();
}

export function retryBlockedMessages(): void {
  useMessageOutbox.setState((state) => ({
    entries: state.entries.map((entry) => ({ ...entry, awaitingVerification: false })),
  }));
  void flushOutbox();
}

export function queueMessage(
  payload: OutgoingMessagePayload,
  awaitAttachments?: () => Promise<AttachmentPatch>,
): Message {
  const author = useAuthStore.getState().user;
  if (!author) throw new Error("Not signed in");
  const localId = `pending:${crypto.randomUUID()}`;
  const message: Message = {
    id: localId,
    clientId: localId,
    channelId: payload.channelId,
    author,
    content: payload.content,
    createdAt: new Date().toISOString(),
    editedAt: null,
    replyToId: payload.replyToId ?? null,
    attachments: payload.optimisticAttachments ?? [],
    reactions: [],
    pinned: false,
    pinnedAt: null,
  };
  const holding = awaitAttachments !== undefined;
  useMessageOutbox.setState((state) => ({
    entries: [...state.entries, { localId, authorId: author.id, payload, message, holding }],
    error: null,
  }));
  if (!awaitAttachments) {
    void flushOutbox();
    return message;
  }
  void awaitAttachments()
    .then((patch) => releaseHold(localId, patch))
    .catch((err: unknown) => failHold(localId, err instanceof Error ? err.message : "Attachment failed to upload"));
  return message;
}

function failHold(localId: string, failure: string): void {
  useMessageOutbox.setState((state) => ({
    entries: state.entries.map((candidate) =>
      candidate.localId === localId
        ? { ...candidate, holding: false, failed: true, failure }
        : candidate,
    ),
  }));
  toast.error(`Message not sent: ${failure}`);
}

function releaseHold(localId: string, patch: AttachmentPatch): void {
  const entry = useMessageOutbox.getState().entries.find((e) => e.localId === localId);
  if (!entry) return;
  const payload = { ...entry.payload, ...patch };
  if (payload.content.length === 0 && (payload.attachmentIds ?? []).length === 0) {
    removeEntry(localId);
    return;
  }
  useMessageOutbox.setState((state) => ({
    entries: state.entries.map((candidate) =>
      candidate.localId === localId
        ? {
            ...candidate,
            holding: false,
            payload,
            message: { ...candidate.message, attachments: payload.optimisticAttachments ?? [] },
          }
        : candidate,
    ),
  }));
  void flushOutbox();
}

export function matchPendingLocalId(message: Message): string | undefined {
  return useMessageOutbox.getState().entries.find(
    (candidate) =>
      !candidate.failed &&
      !candidate.holding &&
      candidate.authorId === message.author.id &&
      candidate.payload.channelId === message.channelId &&
      (message.ciphertext
        ? candidate.sealedCiphertext === message.ciphertext
        : candidate.payload.content === message.content) &&
      (candidate.payload.replyToId ?? null) === message.replyToId,
  )?.localId;
}

export function resolvePending(localId: string): void {
  removeEntry(localId);
}

export function usePendingMessages(channelId: string | undefined): Message[] {
  const selfId = useAuthStore((state) => state.user?.id);
  return useMessageOutbox(
    useShallow((state) =>
      state.entries
        .filter((entry) => entry.authorId === selfId && entry.payload.channelId === channelId)
        .map((entry) => entry.message),
    ),
  );
}

export function useBlockedByVerification(channelId: string | undefined): boolean {
  return useMessageOutbox((state) =>
    state.entries.some(
      (entry) => entry.payload.channelId === channelId && entry.awaitingVerification === true,
    ),
  );
}

export function retryMessage(localId: string): void {
  useMessageOutbox.setState((state) => ({
    entries: state.entries.map((entry) =>
      entry.localId === localId
        ? { ...entry, failed: false, failure: undefined }
        : entry,
    ),
  }));
  void flushOutbox();
}

export function discardMessage(localId: string): void {
  removeEntry(localId);
}

export function clearOutbox(): void {
  useMessageOutbox.setState({ entries: [], error: null });
  void clearQueuedMessages().catch(() => {});
}

export function useFailedMessages(
  channelId: string | undefined,
): { localId: string; message: Message; failure: string }[] {
  const selfId = useAuthStore((state) => state.user?.id);
  const failed = useMessageOutbox(
    useShallow((state) =>
      state.entries.filter(
        (entry) =>
          entry.authorId === selfId &&
          entry.payload.channelId === channelId &&
          entry.failed,
      ),
    ),
  );
  return useMemo(
    () =>
      failed.map((entry) => ({
        localId: entry.localId,
        message: entry.message,
        failure: entry.failure ?? "Failed to send message",
      })),
    [failed],
  );
}