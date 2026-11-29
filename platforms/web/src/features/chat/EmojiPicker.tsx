import { useEffect, useMemo, useRef, useState } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { Clock, Search } from "lucide-react";
import type { Emoji } from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { useUsableEmojis } from "../emojis/queries";
import { useServers } from "../servers/queries";
import { EMOJI_CATEGORIES } from "./emoji-data";
import { searchEmoji } from "./emoji-search";
import { useRecentEmojis } from "./recentEmojis";
import { t } from "../../lib/i18n";

export interface EmojiPick {
  insert: string;
  custom?: Emoji;
}

type Section =
  | { id: string; title: string; label: string; kind: "recent"; entries: EmojiPick[] }
  | { id: string; title: string; label: string; kind: "custom"; emojis: Emoji[] }
  | { id: string; title: string; label: string; kind: "unicode"; emojis: string[] };

type VirtualRow =
  | { kind: "header"; id: string; title: string }
  | { kind: "row"; id: string; items: { key: string; pick: EmojiPick }[] };

const SEARCH_LIMIT = 64;
const COLUMNS = 8;
const HEADER_HEIGHT = 28;
const ROW_HEIGHT = 40;

function customGroups(emojis: Emoji[], names: Record<string, string>): Section[] {
  const byServer = new Map<string, Emoji[]>();
  for (const emoji of emojis) {
    const list = byServer.get(emoji.serverId) ?? [];
    list.push(emoji);
    byServer.set(emoji.serverId, list);
  }
  return [...byServer.entries()].map(([serverId, list]) => ({
    id: `custom-${serverId}`,
    kind: "custom" as const,
    title: names[serverId] ?? t("expressionPicker.custom"),
    label: list[0]?.name ?? "?",
    emojis: list,
  }));
}

export function resolveRecent(recent: string[], custom: Emoji[]): EmojiPick[] {
  return recent.flatMap((insert) => {
    const name = /^:([^:\s]+):$/.exec(insert)?.[1];
    if (!name) return [{ insert }];
    const match = custom.find((e) => e.name.toLowerCase() === name.toLowerCase());
    return match ? [{ insert, custom: match }] : [];
  });
}

function sectionsFor(
  query: string,
  recent: EmojiPick[],
  custom: Emoji[],
  serverNames: Record<string, string>,
): Section[] {
  const q = query.trim().toLowerCase();
  if (!q) {
    return [
      ...(recent.length > 0
        ? [
            {
              id: "recent",
              kind: "recent" as const,
              title: t("expressionPicker.recentlyUsed"),
              label: "recent",
              entries: recent,
            },
          ]
        : []),
      ...customGroups(custom, serverNames),
      ...EMOJI_CATEGORIES.map((category) => ({
        id: `category-${category.name}`,
        kind: "unicode" as const,
        title: category.name,
        label: category.emojis[0] ?? "?",
        emojis: category.emojis,
      })),
    ];
  }

  const hits = custom.filter((e) => e.name.toLowerCase().includes(q));
  const unicode = searchEmoji(q, SEARCH_LIMIT).map((e) => e.char);
  return [
    ...(hits.length > 0
      ? [
          {
            id: "search-custom",
            kind: "custom" as const,
            title: t("expressionPicker.custom"),
            label: hits[0]!.name,
            emojis: hits,
          },
        ]
      : []),
    ...(unicode.length > 0
      ? [
          {
            id: "search-unicode",
            kind: "unicode" as const,
            title: t("expressionPicker.searchResults"),
            label: unicode[0]!,
            emojis: unicode,
          },
        ]
      : []),
  ];
}

function flattenSections(sections: Section[]): {
  rows: VirtualRow[];
  sectionStartIndex: Map<string, number>;
} {
  const rows: VirtualRow[] = [];
  const sectionStartIndex = new Map<string, number>();

  for (const section of sections) {
    sectionStartIndex.set(section.id, rows.length);
    rows.push({ kind: "header", id: `h:${section.id}`, title: section.title });

    const items: { key: string; pick: EmojiPick }[] =
      section.kind === "recent"
        ? section.entries.map((entry) => ({ key: entry.insert, pick: entry }))
        : section.kind === "custom"
          ? section.emojis.map((emoji) => ({
              key: emoji.id,
              pick: { insert: `:${emoji.name}:`, custom: emoji },
            }))
          : section.emojis.map((emoji) => ({ key: emoji, pick: { insert: emoji } }));

    for (let i = 0; i < items.length; i += COLUMNS) {
      rows.push({
        kind: "row",
        id: `r:${section.id}:${i}`,
        items: items.slice(i, i + COLUMNS),
      });
    }
  }

  return { rows, sectionStartIndex };
}

function firstPick(sections: Section[]): EmojiPick | undefined {
  const section = sections[0];
  if (!section) return undefined;
  if (section.kind === "recent") return section.entries[0];
  if (section.kind === "custom") {
    const emoji = section.emojis[0];
    return emoji && { insert: `:${emoji.name}:`, custom: emoji };
  }
  const char = section.emojis[0];
  return char ? { insert: char } : undefined;
}

const CELL = "grid h-10 w-full place-items-center rounded-lg text-xl hover:bg-surface-2";

function EmojiButton({ pick, onPick }: { pick: EmojiPick; onPick: (pick: EmojiPick) => void }) {
  return (
    <button
      type="button"
      title={pick.custom ? `:${pick.custom.name}:` : pick.insert}
      onClick={() => onPick(pick)}
      className={CELL}
    >
      {pick.custom ? (
        <img
          src={pick.custom.url}
          alt={`:${pick.custom.name}:`}
          loading="lazy"
          className="size-6 object-contain"
        />
      ) : (
        pick.insert
      )}
    </button>
  );
}

export function EmojiPickerPanel({
  onPick,
  autoFocus = false,
  className,
}: {
  onPick: (pick: EmojiPick) => void;
  autoFocus?: boolean;
  className?: string;
}) {
  const { data: emojis } = useUsableEmojis();
  const { data: servers } = useServers();
  const record = useRecentEmojis((s) => s.record);
  const [openingRecent] = useState(useRecentEmojis((s) => s.emojis));
  const [query, setQuery] = useState("");
  const scroller = useRef<HTMLDivElement>(null);

  const custom = useMemo(() => emojis ?? [], [emojis]);
  const serverNames = useMemo(
    () => Object.fromEntries((servers ?? []).map((s) => [s.id, s.name])),
    [servers],
  );
  const recent = useMemo(
    () => resolveRecent(openingRecent, custom),
    [openingRecent, custom],
  );
  const sections = useMemo(
    () => sectionsFor(query, recent, custom, serverNames),
    [query, recent, custom, serverNames],
  );
  const { rows, sectionStartIndex } = useMemo(
    () => flattenSections(sections),
    [sections],
  );

  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scroller.current,
    estimateSize: (index) => (rows[index]?.kind === "header" ? HEADER_HEIGHT : ROW_HEIGHT),
    overscan: 4,
  });

  useEffect(() => {
    virtualizer.scrollToOffset(0);
  }, [query, virtualizer]);

  const pick = (picked: EmojiPick) => {
    record(picked.insert);
    onPick(picked);
  };

  const jumpTo = (id: string) => {
    const index = sectionStartIndex.get(id);
    if (index !== undefined) {
      virtualizer.scrollToIndex(index, { align: "start" });
    }
  };

  const virtualRows = virtualizer.getVirtualItems();

  return (
    <div className={cn("flex min-h-0 flex-1 flex-col", className)}>
      <div className="relative mb-1.5">
        <Search
          aria-hidden
          className="pointer-events-none absolute left-2.5 top-1/2 size-3.5 -translate-y-1/2 text-ink-muted"
        />
        <input
          value={query}
          autoFocus={autoFocus}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key !== "Enter") return;
            const first = firstPick(sections);
            if (first) {
              event.preventDefault();
              pick(first);
            }
          }}
          placeholder={t("expressionPicker.searchEmoji")}
          aria-label={t("expressionPicker.searchEmoji")}
          className="w-full rounded-lg border border-border bg-surface-1 py-1.5 pl-8 pr-3 text-sm outline-none focus:border-primary"
        />
      </div>

      {sections.length > 1 && (
        <div className="mb-1.5 flex shrink-0 gap-0.5 overflow-x-auto border-b border-border pb-1.5">
          {sections.map((section) => (
            <button
              key={section.id}
              type="button"
              title={section.title}
              aria-label={section.title}
              onClick={() => jumpTo(section.id)}
              className="grid size-7 shrink-0 place-items-center rounded-md text-base hover:bg-surface-2"
            >
              {section.kind === "recent" ? (
                <Clock aria-hidden className="size-4 text-ink-muted" />
              ) : section.kind === "custom" ? (
                <img
                  src={section.emojis[0]?.url}
                  alt=""
                  loading="lazy"
                  className="size-4 object-contain"
                />
              ) : (
                section.label
              )}
            </button>
          ))}
        </div>
      )}

      <div ref={scroller} className="min-h-0 flex-1 overflow-y-auto">
        {sections.length === 0 ? (
          <p className="grid h-full place-items-center text-xs text-ink-muted">
            {t("expressionPicker.noEmojiFound")}
          </p>
        ) : (
          <div
            className="relative w-full"
            style={{ height: `${virtualizer.getTotalSize()}px` }}
          >
            {virtualRows.map((vRow) => {
              const row = rows[vRow.index];
              if (!row) return null;
              return (
                <div
                  key={row.id}
                  style={{
                    position: "absolute",
                    top: 0,
                    left: 0,
                    width: "100%",
                    height: `${vRow.size}px`,
                    transform: `translateY(${vRow.start}px)`,
                  }}
                >
                  {row.kind === "header" ? (
                    <h3 className="flex h-7 items-center bg-surface-4 px-1 text-[11px] font-semibold uppercase tracking-wide text-ink-muted">
                      {row.title}
                    </h3>
                  ) : (
                    <div className="grid grid-cols-8">
                      {row.items.map(({ key, pick: itemPick }) => (
                        <EmojiButton key={key} pick={itemPick} onPick={pick} />
                      ))}
                    </div>
                  )}
                </div>
              );
            })}
          </div>
        )}
      </div>
    </div>
  );
}