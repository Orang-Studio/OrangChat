import { useMemo } from "react";
import { create } from "zustand";

const TYPING_TTL_MS = 6_000;

interface TypingState {
  byChannel: Record<string, Record<string, number>>;
  texts: Record<string, string | null>;
}

export const useTypingStore = create<TypingState>(() => ({ byChannel: {}, texts: {} }));

const expiryTimers = new Map<string, ReturnType<typeof setTimeout>>();

export function bumpTyping(channelId: string, userId: string, text: string | null): void {
  useTypingStore.setState((s) => ({
    texts: s.texts[userId] === text ? s.texts : { ...s.texts, [userId]: text },
    byChannel: {
      ...s.byChannel,
      [channelId]: {
        ...s.byChannel[channelId],
        [userId]: Date.now() + TYPING_TTL_MS,
      },
    },
  }));

  const key = `${channelId}:${userId}`;
  clearTimeout(expiryTimers.get(key));
  expiryTimers.set(
    key,
    setTimeout(() => {
      expiryTimers.delete(key);
      clearTyping(channelId, userId);
    }, TYPING_TTL_MS),
  );
}

export function clearTyping(channelId: string, userId: string): void {
  useTypingStore.setState((s) => {
    const channel = s.byChannel[channelId];
    if (!channel?.[userId]) return s;
    const { [userId]: _, ...rest } = channel;
    return { byChannel: { ...s.byChannel, [channelId]: rest } };
  });
}

export function useTypingUserIds(
  channelId: string | undefined,
  selfId: string | undefined,
): string[] {
  const channel = useTypingStore((s) =>
    channelId ? s.byChannel[channelId] : undefined,
  );
  return useMemo(() => {
    if (!channel) return [];
    const now = Date.now();
    return Object.keys(channel).filter(
      (id) => id !== selfId && (channel[id] ?? 0) > now,
    );
  }, [channel, selfId]);
}

export const useTypingTexts = () => useTypingStore((s) => s.texts);

export const phrase = (text: string | null | undefined) => text?.replace(/[.…\s]+$/, '') || null;

const joinNames = (names: string[]) =>
  names.length === 1 ? names[0]! : `${names.slice(0, -1).join(', ')} and ${names.at(-1)}`;

export function typingLine(typers: { name: string; text?: string | null }[]): string | null {
  if (typers.length === 0) return null;
  if (typers.length > 3) return 'Several people are typing…';
  const groups = new Map<string | null, string[]>();
  for (const { name, text } of typers) {
    const key = phrase(text);
    groups.set(key, [...(groups.get(key) ?? []), name]);
  }
  const clauses = [...groups].map(
    ([text, names]) => `${joinNames(names)} ${text ?? (names.length > 1 ? 'are typing' : 'is typing')}`,
  );
  return `${joinNames(clauses)}…`;
}