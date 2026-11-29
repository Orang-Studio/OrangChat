import { useEffect, useMemo, useRef, useState } from "react";
import { useQueries } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { Hash, Search, Users } from "lucide-react";
import { Avatar } from "../../components/Avatar";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { cn } from "../../lib/cn";
import { useAuthStore } from "../../stores/auth";
import { useUnreadStore } from "../../stores/unread";
import { conversationName, otherParticipants, useConversations } from "../dms/queries";
import { getServerDetail } from "../servers/api";
import { serverKeys, useServers } from "../servers/queries";
import { rankSwitcherItems } from "./quickSwitcherMatch";

export interface SwitcherCandidate {
  id: string;
  kind: "channel" | "dm" | "server";
  label: string;
  subtitle?: string;
  keywords: string;
  to: string;
  channelId?: string;
  unread?: boolean;
  mentionCount?: number;
  icon: React.ReactNode;
}

interface QuickSwitcherDialogProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function QuickSwitcherDialog({ open, onOpenChange }: QuickSwitcherDialogProps) {
  const navigate = useNavigate();
  const selfId = useAuthStore((s) => s.user?.id);
  const unreads = useUnreadStore((s) => s.channels);
  const { data: conversations } = useConversations();
  const { data: servers } = useServers();
  const [query, setQuery] = useState("");
  const [activeIndex, setActiveIndex] = useState(0);
  const listRef = useRef<HTMLUListElement>(null);

  const serverDetailQueries = useQueries({
    queries: (servers ?? []).map((server) => ({
      queryKey: serverKeys.detail(server.id),
      queryFn: () => getServerDetail(server.id),
      enabled: open,
      staleTime: 60_000,
    })),
  });

  useEffect(() => {
    if (!open) {
      setQuery("");
      setActiveIndex(0);
    }
  }, [open]);

  const candidates = useMemo<SwitcherCandidate[]>(() => {
    const out: SwitcherCandidate[] = [];

    for (const convo of conversations ?? []) {
      const name = conversationName(convo, selfId);
      const others = otherParticipants(convo, selfId);
      const other = others[0];
      const unreadInfo = unreads[convo.id];
      const handles = others.map((u) => `${u.username} ${u.displayName}`).join(" ");
      out.push({
        id: `dm:${convo.id}`,
        kind: "dm",
        label: name,
        subtitle: convo.type === "group_dm" ? `${convo.participants.length} members` : other ? `@${other.username}` : "Direct Message",
        keywords: `${name} ${handles} dm`,
        to: `/dms/${convo.id}`,
        channelId: convo.id,
        unread: Boolean(unreadInfo?.unread),
        mentionCount: unreadInfo?.mentionCount ?? 0,
        icon:
          convo.type === "group_dm" || !other ? (
            <Users aria-hidden className="size-4 shrink-0 text-ink-muted" />
          ) : (
            <Avatar user={other} className="size-6 shrink-0" />
          ),
      });
    }

    for (let i = 0; i < (servers ?? []).length; i++) {
      const server = servers![i]!;
      const detail = serverDetailQueries[i]?.data;
      const textChannels = (detail?.channels ?? [])
        .filter((c) => c.type === "text")
        .sort((a, b) => a.position - b.position);

      for (const ch of textChannels) {
        const chName = ch.name ?? "channel";
        const unreadInfo = unreads[ch.id];
        out.push({
          id: `ch:${ch.id}`,
          kind: "channel",
          label: chName,
          subtitle: server.name,
          keywords: `#${chName} ${chName} ${server.name}`,
          to: `/servers/${server.id}/channels/${ch.id}`,
          channelId: ch.id,
          unread: Boolean(unreadInfo?.unread),
          mentionCount: unreadInfo?.mentionCount ?? 0,
          icon: <Hash aria-hidden className="size-4 shrink-0 text-ink-muted" />,
        });
      }

      if (textChannels.length === 0) {
        out.push({
          id: `srv:${server.id}`,
          kind: "server",
          label: server.name,
          subtitle: "Server",
          keywords: `${server.name} server`,
          to: `/servers/${server.id}`,
          icon: (
            <span className="grid size-6 shrink-0 place-items-center rounded-md bg-surface-3 text-xs font-semibold text-ink-secondary">
              {server.name.slice(0, 1).toUpperCase()}
            </span>
          ),
        });
      }
    }

    return out;
  }, [conversations, servers, serverDetailQueries, selfId, unreads]);

  const results = useMemo(() => rankSwitcherItems(candidates, query).slice(0, 30), [candidates, query]);

  useEffect(() => {
    setActiveIndex(0);
  }, [query, results.length]);

  useEffect(() => {
    const activeEl = listRef.current?.children[activeIndex] as HTMLElement | undefined;
    activeEl?.scrollIntoView({ block: "nearest" });
  }, [activeIndex]);

  const openTarget = (item: SwitcherCandidate) => {
    onOpenChange(false);
    navigate(item.to);
  };

  const onInputKeyDown = (event: React.KeyboardEvent<HTMLInputElement>) => {
    if (event.key === "ArrowDown") {
      event.preventDefault();
      if (results.length > 0) setActiveIndex((i) => (i + 1) % results.length);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      if (results.length > 0) setActiveIndex((i) => (i - 1 + results.length) % results.length);
    } else if (event.key === "Enter") {
      const target = results[activeIndex];
      if (target) {
        event.preventDefault();
        openTarget(target);
      }
    }
  };

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title="Quick Switcher" className="max-w-lg">
        <div className="relative mt-2">
          <Search
            aria-hidden
            className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-ink-muted"
          />
          <input
            autoFocus
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={onInputKeyDown}
            placeholder="Jump to a channel or conversation..."
            aria-label="Jump to a channel or conversation"
            className="h-11 w-full rounded-lg border border-border bg-surface-1 pl-9 pr-3 text-base text-ink placeholder:text-ink-muted outline-none focus:border-primary md:h-10 md:text-sm"
          />
        </div>

        <div className="mt-3 max-h-[50dvh] overflow-y-auto">
          {results.length === 0 ? (
            <p className="py-8 text-center text-sm text-ink-muted">
              No matching channels or conversations.
            </p>
          ) : (
            <ul ref={listRef} role="listbox" className="flex flex-col gap-0.5">
              {results.map((item, idx) => {
                const selected = idx === activeIndex;
                return (
                  <li key={item.id} role="option" aria-selected={selected}>
                    <button
                      type="button"
                      onMouseEnter={() => setActiveIndex(idx)}
                      onClick={() => openTarget(item)}
                      className={cn(
                        "flex w-full items-center gap-2.5 rounded-lg px-2.5 py-2 text-left text-sm transition-colors",
                        selected ? "bg-surface-3 text-ink" : "text-ink-secondary hover:bg-surface-3/60",
                      )}
                    >
                      {item.icon}
                      <span className="min-w-0 flex-1 truncate font-medium text-ink">
                        {item.label}
                      </span>
                      {item.subtitle && (
                        <span className="max-w-[40%] truncate text-xs text-ink-muted">
                          {item.subtitle}
                        </span>
                      )}
                      {item.mentionCount && item.mentionCount > 0 ? (
                        <span className="rounded-full bg-danger px-1.5 py-0.5 text-[10px] font-semibold text-white">
                          {item.mentionCount}
                        </span>
                      ) : item.unread ? (
                        <span
                          aria-label="Unread"
                          className="size-2 shrink-0 rounded-full bg-primary"
                        />
                      ) : null}
                    </button>
                  </li>
                );
              })}
            </ul>
          )}
        </div>

        <p className="mt-2 flex items-center justify-between border-t border-border pt-2 text-[11px] text-ink-muted">
          <span>↑↓ Navigate · Enter Open · Esc Close</span>
          <span>Ctrl+K</span>
        </p>
      </DialogContent>
    </Dialog>
  );
}