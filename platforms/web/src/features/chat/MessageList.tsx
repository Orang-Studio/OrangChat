import { Fragment, useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react';
import { ArrowDown, Loader2 } from 'lucide-react';
import { useVirtualizer } from '@tanstack/react-virtual';
import {
  callNotice,
  describeSystemNotice,
  isSystemNotice,
  systemNoticeKind,
  type Message,
  type Role,
  type User,
} from '@orangchat/shared';
import type { ResolvedRoleIcon } from '../../components/RoleIcon';
import { dayKey, daysAgo, formatDayLabel, withinGroupWindow } from '../../lib/time';
import { CallCard } from '../voice/CallCard';
import { MessageItem } from './MessageItem';
import { t } from "../../lib/i18n";

interface MessageListProps {
  messages: Message[];
  channel: { id: string; name: string | null; serverId: string | null };
  pendingMessageIds: Set<string>;
  failedMessages: { localId: string; failure: string }[];
  onRetryMessage: (localId: string) => void;
  onDiscardMessage: (localId: string) => void;
  channelName: string;
  hasBackground?: boolean;
  hasOlder: boolean;
  isLoadingOlder: boolean;
  onLoadOlder: () => void;
  selfId: string | undefined;
  canManage: boolean;
  onReply: (message: Message) => void;
  mentionNames?: Record<string, string>;
  mentionUsers?: Record<string, { id: string; name: string }>;
  intro?: ReactNode;
  jumpToId?: string | null;
  replyToId?: string | null;
  mentionProfiles?: Record<string, User>;
  authorRoleIcons?: Record<string, ResolvedRoleIcon>;
  authorRoles?: Record<string, Role[]>;
  onJumpHandled?: () => void;
  readWatermark?: string | null;
  onReadUpTo?: (message: Message) => void;
}

const JUMP_MAX_PAGES = 12;

const JUMP_VIEWPORT_FRACTION = 0.28;

const ESTIMATED_BAND_PX = 140;
const OVERSCAN = 6;

const BOTTOM_THRESHOLD_PX = 24;

function SystemNotice({
  message,
  channel,
  selfId,
  profiles,
}: {
  message: Message;
  channel: { id: string; name: string | null; serverId: string | null };
  selfId: string | undefined;
  profiles?: Record<string, User>;
}) {
  const kind = systemNoticeKind(message);
  const call = callNotice(message);
  if (call) {
    return (
      <CallCard
        message={message}
        notice={call}
        channel={channel}
        selfId={selfId}
        profiles={profiles}
      />
    );
  }

  const name = message.author.id === selfId ? 'You' : message.author.displayName;
  const text = (kind && describeSystemNotice(kind, name)) ?? message.content;
  return (
    <div className="flex items-center gap-3 px-4 py-2">
      <span aria-hidden className="h-px min-w-6 flex-1 bg-border" />
      <p role="status" className="max-w-prose text-center text-xs leading-relaxed text-ink-muted">
        {text}
      </p>
      <span aria-hidden className="h-px min-w-6 flex-1 bg-border" />
    </div>
  );
}

function DaySeparator({ iso }: { iso: string }) {
  const days = daysAgo(iso);
  const label =
    days === 0
      ? t("messageList.today")
      : days === 1
        ? t("messageList.yesterday")
        : formatDayLabel(iso);
  return (
    <div role="separator" aria-label={label} className="flex items-center gap-3 px-4 py-2">
      <span aria-hidden className="h-px flex-1 bg-border" />
      <span className="text-xs font-semibold uppercase tracking-wide text-ink-muted">
        {label}
      </span>
      <span aria-hidden className="h-px flex-1 bg-border" />
    </div>
  );
}

export function MessageList({
  messages,
  channel,
  pendingMessageIds,
  failedMessages,
  onRetryMessage,
  onDiscardMessage,
  channelName,
  hasBackground = false,
  hasOlder,
  isLoadingOlder,
  onLoadOlder,
  selfId,
  canManage,
  onReply,
  mentionNames,
  mentionUsers,
  intro,
  jumpToId,
  replyToId,
  mentionProfiles,
  authorRoleIcons,
  authorRoles,
  onJumpHandled,
  readWatermark,
  onReadUpTo,
}: MessageListProps) {
  const scroller = useRef<HTMLDivElement>(null);
  const [flashId, setFlashId] = useState<string | null>(null);
  const [missingJump, setMissingJump] = useState(false);
  const flashTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const [atBottom, setAtBottom] = useState(true);
  const atBottomRef = useRef(true);
  const enteredWatermarkRef = useRef(readWatermark ?? null);

  const pinnedRef = useRef(true);
  const lastBottomAtRef = useRef(Date.now());
  const touchY = useRef<number | null>(null);
  const LEAVE_GRACE_MS = 250;

  const onScroll = useCallback(() => {
    const el = scroller.current;
    if (!el) return;
    const bottom = el.scrollTop + el.clientHeight >= el.scrollHeight - BOTTOM_THRESHOLD_PX;
    if (bottom) {
      pinnedRef.current = true;
      lastBottomAtRef.current = Date.now();
    } else if (Date.now() - lastBottomAtRef.current > LEAVE_GRACE_MS) {
      pinnedRef.current = false;
    }
    if (bottom !== atBottomRef.current) {
      atBottomRef.current = bottom;
      setAtBottom(bottom);
    }
  }, []);

  const failedById = useMemo(
    () => new Map(failedMessages.map((f) => [f.localId, f.failure])),
    [failedMessages],
  );

  useEffect(() => {
    if (!atBottom || !onReadUpTo) return;
    const newest = messages[messages.length - 1];
    if (newest) onReadUpTo(newest);
  }, [messages, atBottom, onReadUpTo]);

  const isUnread = useCallback(
    (m: Message) => {
      const watermark = enteredWatermarkRef.current;
      return !!watermark && m.createdAt > watermark && m.author.id !== selfId;
    },
    [selfId],
  );
  const firstUnreadIndex = useMemo(
    () => messages.findIndex(isUnread),
    [messages, isUnread],
  );
  const newCount = useMemo(
    () => messages.filter(isUnread).length,
    [messages, isUnread],
  );

  const latest = useRef({ hasOlder, isLoadingOlder, onLoadOlder });
  latest.current = { hasOlder, isLoadingOlder, onLoadOlder };

  useEffect(() => () => clearTimeout(flashTimer.current), []);

  const byId = useMemo(() => {
    const map = new Map<string, Message>();
    for (const m of messages) map.set(m.id, m);
    return map;
  }, [messages]);

  const rows = useMemo(
    () =>
      messages.map((message, i) => {
        const prev = messages[i - 1];
        const notice = isSystemNotice(message);
        const newDay = !prev || dayKey(prev.createdAt) !== dayKey(message.createdAt);
        const compact =
          !!prev &&
          !newDay &&
          !isSystemNotice(prev) &&
          !notice &&
          prev.author.id === message.author.id &&
          !message.replyToId &&
          withinGroupWindow(prev.createdAt, message.createdAt);
        return { message, compact, notice, newDay };
      }),
    [messages],
  );

  const dividerIndex = atBottom ? -1 : firstUnreadIndex;

  const bands = useMemo(() => {
    const out: { key: string; start: number; notice: boolean; rows: typeof rows }[] = [];
    rows.forEach((row, i) => {
      const open = out[out.length - 1];
      const breaks =
        !open || row.notice || open.notice || !row.compact || i === dividerIndex;
      if (breaks) {
        out.push({
          key: row.message.clientId ?? row.message.id,
          start: i,
          notice: row.notice,
          rows: [row],
        });
      } else {
        open.rows.push(row);
      }
    });
    return out;
  }, [rows, dividerIndex]);

  const count = bands.length + 1;

  const bandIndexOfMessage = useMemo(() => {
    const map = new Map<string, number>();
    bands.forEach((band, i) => {
      for (const row of band.rows) map.set(row.message.id, i + 1);
    });
    return map;
  }, [bands]);

  const virtualizer = useVirtualizer({
    count,
    getScrollElement: () => scroller.current,
    estimateSize: () => ESTIMATED_BAND_PX,
    overscan: OVERSCAN,
    getItemKey: (index) => (index === 0 ? 'header' : (bands[index - 1]?.key ?? index)),
    anchorTo: 'end',
    followOnAppend: 'auto',
    scrollEndThreshold: BOTTOM_THRESHOLD_PX,
    paddingEnd: 8,
  });

  const virtualItems = virtualizer.getVirtualItems();
  const totalSize = virtualizer.getTotalSize();

  useLayoutEffect(() => {
    if (!pinnedRef.current) return;
    const el = scroller.current;
    if (!el) return;
    const distance = el.scrollHeight - el.scrollTop - el.clientHeight;
    if (distance > 0) el.scrollTop = el.scrollHeight;
  }, [totalSize, messages.length]);

  useEffect(() => {
    if (!hasOlder || isLoadingOlder) return;
    if (virtualItems[0] && virtualItems[0].index === 0) onLoadOlder();
  }, [virtualItems, hasOlder, isLoadingOlder, onLoadOlder]);

  const bandIndexRef = useRef(bandIndexOfMessage);
  bandIndexRef.current = bandIndexOfMessage;

  const jumpTo = useCallback(
    async (messageId: string) => {
      setMissingJump(false);
      for (let page = 0; page <= JUMP_MAX_PAGES; page++) {
        const index = bandIndexRef.current.get(messageId);
        if (index !== undefined) {
          const el = scroller.current;
          if (!el) return;
          setFlashId(messageId);
          clearTimeout(flashTimer.current);
          flashTimer.current = setTimeout(() => setFlashId(null), 2000);
          const offsetOf = (target: HTMLElement) =>
            target.getBoundingClientRect().top -
            el.getBoundingClientRect().top -
            el.clientHeight * JUMP_VIEWPORT_FRACTION;
          const onScreen = el.querySelector<HTMLElement>(
            `[data-message-id="${CSS.escape(messageId)}"]`,
          );
          if (onScreen) {
            el.scrollTo({ top: el.scrollTop + offsetOf(onScreen), behavior: 'smooth' });
            return;
          }
          for (let attempt = 0; attempt < 8; attempt++) {
            virtualizer.scrollToIndex(index, { align: 'start' });
            await new Promise(requestAnimationFrame);
            const target = el.querySelector<HTMLElement>(
              `[data-message-id="${CSS.escape(messageId)}"]`,
            );
            if (!target) continue;
            const off = offsetOf(target);
            if (Math.abs(off) < 2) return;
            el.scrollTop += off;
            await new Promise(requestAnimationFrame);
          }
          return;
        }
        if (!latest.current.hasOlder) break;
        if (!latest.current.isLoadingOlder) latest.current.onLoadOlder();
        await new Promise((resolve) => setTimeout(resolve, 250));
      }
      setMissingJump(true);
      setTimeout(() => setMissingJump(false), 4000);
    },
    [virtualizer],
  );

  const jumpToRef = useRef(jumpTo);
  jumpToRef.current = jumpTo;
  const jump = useCallback((messageId: string) => {
    pinnedRef.current = false;
    void jumpToRef.current(messageId);
  }, []);

  useEffect(() => {
    if (!jumpToId || messages.length === 0) return;
    jump(jumpToId);
    onJumpHandled?.();
  }, [jumpToId, messages.length > 0]);

  const renderRow = (row: (typeof rows)[number], groupEnd: boolean) => (
    <MessageItem
      key={row.message.clientId ?? row.message.id}
      message={row.message}
      pending={pendingMessageIds.has(row.message.id) && !failedById.has(row.message.id)}
      failed={failedById.has(row.message.id)}
      failure={failedById.get(row.message.id)}
      onRetry={onRetryMessage}
      onDiscard={onDiscardMessage}
      compact={row.compact}
      groupEnd={groupEnd}
      hasBackground={hasBackground}
      replyTo={row.message.replyToId ? byId.get(row.message.replyToId) : undefined}
      isOwn={row.message.author.id === selfId}
      canManage={canManage}
      onReply={onReply}
      onJumpTo={jump}
      flash={flashId === row.message.id}
      replying={replyToId === row.message.id}
      mentionNames={mentionNames}
      mentionUsers={mentionUsers}
      selfId={selfId}
      mentionProfiles={mentionProfiles}
      authorRoleIcon={authorRoleIcons?.[row.message.author.id]}
      authorRoles={authorRoles?.[row.message.author.id]}
      mentionRoles={authorRoles}
    />
  );

  const header = hasOlder ? (
    <div className="flex justify-center py-4">
      {isLoadingOlder && <Loader2 aria-hidden className="size-5 animate-spin text-ink-muted" />}
    </div>
  ) : (
    (intro ?? (
      <div className="px-4 pb-2 pt-6">
        <h2 className="text-xl font-bold">
          {t("messageList.welcomeToChannel", { channel: channelName })}
        </h2>
        <p className="text-sm text-ink-secondary">{t("messageList.thisIsTheStartOfThe")}</p>
      </div>
    ))
  );

  const renderBand = (band: (typeof bands)[number]) => (
    <Fragment>
      {band.rows[0]!.newDay && <DaySeparator iso={band.rows[0]!.message.createdAt} />}
      {band.start === dividerIndex && (
        <div
          role="separator"
          aria-label={t("messageList.newMessagesStartHere")}
          className="flex items-center gap-3 px-4 py-2"
        >
          <span aria-hidden className="h-px flex-1 bg-border" />
          <span className="text-xs font-semibold uppercase tracking-wide text-ink-muted">
            {t("messageList.newMessages")}
          </span>
          <span aria-hidden className="h-px flex-1 bg-border" />
        </div>
      )}
      {band.notice ? (
        <SystemNotice
          message={band.rows[0]!.message}
          channel={channel}
          selfId={selfId}
          profiles={mentionProfiles}
        />
      ) : (
        band.rows.map((row, i) => renderRow(row, i === band.rows.length - 1))
      )}
    </Fragment>
  );

  return (
    <div className="relative z-10 flex min-h-0 flex-1 flex-col bg-transparent">
      {missingJump && (
        <p
          role="status"
          className="absolute inset-x-0 top-2 z-10 mx-auto w-fit rounded-lg border border-border bg-surface-4 px-3 py-1.5 text-xs text-ink-secondary shadow-lg"
        >
          {t("messageList.couldntFindThatMessageItMay")}
        </p>
      )}
      <div
        ref={scroller}
        onScroll={onScroll}
        onWheel={(e) => {
          if (e.deltaY < 0) pinnedRef.current = false;
        }}
        onTouchStart={(e) => {
          touchY.current = e.touches[0]?.clientY ?? null;
        }}
        onTouchMove={(e) => {
          const start = touchY.current;
          const y = e.touches[0]?.clientY;
          if (start == null || y == null) return;
          if (y - start > 8) pinnedRef.current = false;
        }}
        onKeyDown={(e) => {
          if (e.key === 'ArrowUp' || e.key === 'PageUp' || e.key === 'Home') {
            pinnedRef.current = false;
          }
        }}
        className="flex-1 overflow-y-auto pb-2 [overflow-anchor:none]"
        role="log"
        aria-label={`Messages in ${channelName}`}
      >
        <div className="flex min-h-full flex-col">
          <div style={{ height: totalSize }} className="relative mt-auto w-full">
            {virtualItems.map((item) => (
              <div
                key={item.key}
                data-index={item.index}
                ref={virtualizer.measureElement}
                className="absolute left-0 top-0 w-full"
                style={{ transform: `translateY(${item.start}px)` }}
              >
                {item.index === 0 ? header : renderBand(bands[item.index - 1]!)}
              </div>
            ))}
          </div>
        </div>
      </div>

      {!atBottom && (
        <button
          type="button"
          onClick={() => {
            const el = scroller.current;
            pinnedRef.current = true;
            lastBottomAtRef.current = Date.now();
            if (el) el.scrollTo({ top: el.scrollHeight, behavior: 'smooth' });
          }}
          className="absolute bottom-3 left-1/2 z-10 flex -translate-x-1/2 items-center gap-1.5 rounded-full border border-border bg-surface-3 px-3 py-1.5 text-xs font-medium text-ink shadow-lg transition-colors hover:bg-surface-4"
        >
          <ArrowDown aria-hidden className="size-3.5" />
          {newCount > 0
            ? `${newCount > 99 ? '99+' : newCount} new message${newCount === 1 ? '' : 's'}`
            : 'Jump to present'}
        </button>
      )}
    </div>
  );
}