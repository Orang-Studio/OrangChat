import { useState } from "react";
import * as Popover from "@radix-ui/react-popover";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { ArrowRight, Loader2, Users } from "lucide-react";
import {
  COMMUNITY_TAG_COLORS,
  COMMUNITY_TAG_ICONS,
  isCommunityTagIconId as isSharedCommunityTagIconId,
  type CommunityTag,
  type CommunityTagIconId,
  type SelfUser,
  type Server,
  type User,
} from "@orangchat/shared";
import { api } from "../lib/api";
import { cn } from "../lib/cn";
import { ServerIcon } from "../features/servers/ServerIcon";
import { serverKeys } from "../features/servers/queries";

export { COMMUNITY_TAG_COLORS, COMMUNITY_TAG_ICONS };
export type { CommunityTag, CommunityTagIconId };

const ICON_DEFAULT_COLOR: Record<CommunityTagIconId, number> = Object.fromEntries(
  COMMUNITY_TAG_ICONS.map((item) => [item.id, item.defaultColor]),
) as Record<CommunityTagIconId, number>;

export function isCommunityTagIconId(value: string | null | undefined): value is CommunityTagIconId {
  return typeof value === "string" && isSharedCommunityTagIconId(value);
}

export function intColorToHex(color: number): string {
  const clamped = Math.max(0, Math.min(0xffffff, Math.floor(color)));
  return `#${clamped.toString(16).padStart(6, "0")}`;
}

export function communityTagColorHex(
  icon: CommunityTagIconId,
  color?: number | null,
): string {
  const resolved = color ?? ICON_DEFAULT_COLOR[icon] ?? 0xe5e7eb;
  return intColorToHex(resolved);
}

export type ServerCommunityFields = Pick<
  Server,
  "vanityCode" | "vanityInviteEnabled" | "communityTag" | "communityTagIcon" | "communityTagColor"
>;

export type SelfUserWithCommunityFields = SelfUser;

export function getCommunityTag(
  user: { communityTag?: CommunityTag | null } | User | SelfUser | null | undefined,
): CommunityTag | null {
  if (!user?.communityTag?.tag) return null;
  return user.communityTag;
}

export function getSelfCommunityTagServerId(user: SelfUser | null | undefined): string | null {
  if (!user) return null;
  if (user.communityTagServerId !== undefined) return user.communityTagServerId ?? null;
  return user.communityTag?.serverId ?? null;
}

export function getServerCommunityFields(server: Server | null | undefined): ServerCommunityFields {
  if (!server) return {};
  return {
    vanityCode: server.vanityCode,
    vanityInviteEnabled: server.vanityInviteEnabled,
    communityTag: server.communityTag,
    communityTagIcon: server.communityTagIcon,
    communityTagColor: server.communityTagColor,
  };
}

function renderIconGeometry(icon: CommunityTagIconId) {
  switch (icon) {
    case "leaf":
      return (
        <>
          <path d="M13.5 2.5C8.5 2.5 4.2 5.2 3.5 10.6c-.1.7.1 1.4.5 1.9L2.2 14.3a.75.75 0 1 0 1.06 1.06l1.8-1.8c.5.4 1.2.6 1.9.5 5.4-.7 8.1-5 8.1-10a1.6 1.6 0 0 0-1.56-1.56ZM6.3 10.8l4.4-4.4a.65.65 0 0 1 .92.92l-4.4 4.4a.65.65 0 1 1-.92-.92Z" />
        </>
      );
    case "sword":
      return (
        <>
          <path d="M13.8 1.8a.6.6 0 0 1 .6.6v2.7c0 .3-.12.6-.34.82L8.4 11.6l1.1 1.1a.65.65 0 0 1 0 .92l-.6.6a.65.65 0 0 1-.92 0l-1.2-1.2-1.9 1.9a.75.75 0 0 1-1.06 0l-.7-.7a.75.75 0 0 1 0-1.06l1.9-1.9-1.2-1.2a.65.65 0 0 1 0-.92l.6-.6a.65.65 0 0 1 .92 0l1.1 1.1 5.66-5.66c.22-.22.52-.34.82-.34h.98Z" />
        </>
      );
    case "heart":
      return (
        <>
          <path d="M8 14.2c-.3 0-.6-.12-.84-.34C3.5 10.7 1.6 8.6 1.6 5.9A3.6 3.6 0 0 1 5.2 2.3c1.18 0 2.22.58 2.8 1.48A3.38 3.38 0 0 1 10.8 2.3a3.6 3.6 0 0 1 3.6 3.6c0 2.7-1.9 4.8-5.56 7.96-.24.22-.54.34-.84.34Z" />
        </>
      );
    case "flame":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M8.6 1.4c.25 1.9-.65 3.1-1.6 4.2-.85.98-1.55 1.85-1.45 3.15.05.55.45.85.85.65.45-.2.55-.8.8-1.35.35-.75.9-1.35 1.65-1.55-.1 1.15.65 2.05 1.25 2.75.85.98 1.5 1.95 1.25 3.35-.35 1.95-2.1 3.15-4.15 3.15-2.6 0-4.6-1.95-4.6-4.7 0-2.6 1.55-4.55 3.1-6.3C6.8 3.4 7.75 2.4 8.6 1.4Zm-.8 9.2c-1.15.65-1.6 1.55-1.25 2.45.3.75 1.05 1.15 1.85 1.05.95-.1 1.55-.85 1.45-1.85-.08-.85-.6-1.35-1.25-1.85-.28-.2-.56-.1-.8.2Z"
          />
        </>
      );
    case "drop":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M8 1.5c.35 0 .68.18.88.48 1.55 2.35 4.22 5.6 4.22 8.12A5.1 5.1 0 0 1 8 15.2a5.1 5.1 0 0 1-5.1-5.1c0-2.52 2.67-5.77 4.22-8.12.2-.3.53-.48.88-.48ZM5.6 9.8a.65.65 0 0 0-1.28.22 3.35 3.35 0 0 0 2.6 2.66.65.65 0 1 0 .25-1.28A2.05 2.05 0 0 1 5.6 9.8Z"
          />
        </>
      );
    case "skull":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M8 1.6c-3.55 0-6.2 2.45-6.2 5.75 0 2.05 1.05 3.75 2.65 4.65v1.65c0 .5.4.9.9.9h1.15v-1.45h.9v1.45h1.2v-1.45h.9v1.45h1.15c.5 0 .9-.4.9-.9V12c1.6-.9 2.65-2.6 2.65-4.65C14.2 4.05 11.55 1.6 8 1.6ZM5.75 8.85a1.35 1.35 0 1 1 0-2.7 1.35 1.35 0 0 1 0 2.7Zm4.5 0a1.35 1.35 0 1 1 0-2.7 1.35 1.35 0 0 1 0 2.7ZM7.4 10.8l.6-1.05.6 1.05H7.4Z"
          />
        </>
      );
    case "moon":
      return (
        <>
          <path d="M9.6 2.1a.6.6 0 0 0-.68-.83A6.5 6.5 0 1 0 14.73 10a.6.6 0 0 0-.83-.68A4.65 4.65 0 0 1 9.6 2.1Z" />
          <path d="M12.6 2.4l.45 1.15 1.15.45-1.15.45-.45 1.15-.45-1.15L11 4l1.15-.45.45-1.15Z" />
        </>
      );
    case "bolt":
      return (
        <>
          <path d="M9.6 1.3 3.2 8.7a.55.55 0 0 0 .42.9h3.55l-1 5.1a.55.55 0 0 0 .96.46l6.1-7.4a.55.55 0 0 0-.42-.9H9.3l1.25-5.1a.55.55 0 0 0-.95-.46Z" />
        </>
      );
    case "star":
      return (
        <>
          <path d="M8 1.4l2 4.15 4.55.62a.55.55 0 0 1 .31.94l-3.32 3.18.82 4.52a.55.55 0 0 1-.8.58L8 13.2l-3.56 2.19a.55.55 0 0 1-.8-.58l.82-4.52-3.32-3.18a.55.55 0 0 1 .31-.94L6 5.55 8 1.4Z" />
        </>
      );
    case "mushroom":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M8 2C4.2 2 1.6 4.75 1.6 8.1c0 .75.6 1.35 1.35 1.35h10.1c.75 0 1.35-.6 1.35-1.35C14.4 4.75 11.8 2 8 2ZM5.3 6.2a1.1 1.1 0 1 1 0-2.2 1.1 1.1 0 0 1 0 2.2Zm5.2 1.2a1.25 1.25 0 1 1 0-2.5 1.25 1.25 0 0 1 0 2.5Z"
          />
          <path d="M5.7 10.45h4.6v2.65c0 .8-.65 1.4-1.45 1.4H7.15c-.8 0-1.45-.6-1.45-1.4v-2.65Z" />
        </>
      );
    case "crown":
      return (
        <>
          <path d="M1.9 4.5a.7.7 0 0 1 1.13-.33L5.6 6.7l1.8-3.35a.68.68 0 0 1 1.2 0L10.4 6.7l2.57-2.53a.7.7 0 0 1 1.13.33l-.85 6.8a1 1 0 0 1-1 .88H3.75a1 1 0 0 1-1-.88L1.9 4.5Z" />
          <rect x="2.9" y="13" width="10.2" height="1.5" rx="0.5" />
        </>
      );
    case "shield":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M8 1.5 2.4 3.7a.7.7 0 0 0-.45.65v3.5c0 3.4 2.45 5.95 5.78 6.82.18.05.36.05.54 0 3.33-.87 5.78-3.42 5.78-6.82v-3.5a.7.7 0 0 0-.45-.65L8 1.5Zm0 2.35L11.85 5.4v2.45c0 2.1-1.4 3.8-3.85 4.65V3.85Z"
          />
        </>
      );
    case "gem":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M4.3 2.3h7.4l2.9 3.9a.7.7 0 0 1-.06.9l-6 7.2a.7.7 0 0 1-1.08 0l-6-7.2a.7.7 0 0 1-.06-.9l2.9-3.9Zm.8 1.4-1.5 2.1h2.7l.75-2.1H5.1Zm3.85 0 .75 2.1h2.7l-1.5-2.1H8.95ZM6.25 7l1.75 4.9L9.75 7h-3.5Z"
          />
        </>
      );
    case "cat":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M3.1 2.2a.6.6 0 0 1 .95-.25l2.15 1.8c.57-.17 1.18-.25 1.8-.25s1.23.08 1.8.25l2.15-1.8a.6.6 0 0 1 .95.25l.85 3.6c.4.8.65 1.7.65 2.65 0 3.25-2.85 5.45-6.4 5.45S1.6 11.7 1.6 8.45c0-.95.25-1.85.65-2.65l.85-3.6ZM5.7 9.1a1.05 1.05 0 1 0 0-2.1 1.05 1.05 0 0 0 0 2.1Zm4.6 0a1.05 1.05 0 1 0 0-2.1 1.05 1.05 0 0 0 0 2.1Zm-2.3 1.75 1.05-.85H6.95L8 10.85Z"
          />
        </>
      );
    case "gamepad":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M4.6 4.2h6.8c1.9 0 3.35 1.65 3.55 3.75l.25 2.65a2.1 2.1 0 0 1-3.55 1.7l-1.45-1.35H5.8L4.35 12.3A2.1 2.1 0 0 1 .8 10.6l.25-2.65C1.25 5.85 2.7 4.2 4.6 4.2Zm.2 2.2v1.2H3.6v1.1h1.2v1.2h1.1V8.7h1.2V7.6H5.9V6.4H4.8Zm6.35 1.15a.8.8 0 1 0 0-1.6.8.8 0 0 0 0 1.6Zm1.35 1.9a.8.8 0 1 0 0-1.6.8.8 0 0 0 0 1.6Z"
          />
        </>
      );
    case "rocket":
      return (
        <>
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M14.1 1.9a.6.6 0 0 0-.55-.55c-2.6-.1-5.15.85-7 2.7L5.1 5.5H2.8a.6.6 0 0 0-.48.24L1.3 7.1a.55.55 0 0 0 .35.86l2.35.42 3.62 3.62.42 2.35a.55.55 0 0 0 .86.35l1.36-1.02a.6.6 0 0 0 .24-.48v-2.3l1.45-1.45c1.85-1.85 2.8-4.4 2.7-7ZM10.35 6.8a1.15 1.15 0 1 1 0-2.3 1.15 1.15 0 0 1 0 2.3Z"
          />
          <path d="M3.1 11.45c-.9.35-1.45 1.2-1.5 2.35 1.15-.05 2-.6 2.35-1.5l-.85-.85Z" />
        </>
      );
  }
}

export interface CommunityTagIconProps {
  icon: CommunityTagIconId;
  color?: number | null;
  className?: string;
}

export function CommunityTagIcon({ icon, color, className }: CommunityTagIconProps) {
  const safeIcon: CommunityTagIconId = isCommunityTagIconId(icon) ? icon : "star";
  const hex = communityTagColorHex(safeIcon, color);

  return (
    <svg
      viewBox="0 0 16 16"
      fill="currentColor"
      aria-hidden="true"
      style={{ color: hex }}
      className={cn("size-3.5 shrink-0", className)}
    >
      {renderIconGeometry(safeIcon)}
    </svg>
  );
}

export interface CommunityTagInfo {
  serverId: string;
  serverName: string;
  iconUrl: string | null;
  memberCount: number;
  tag: string;
  icon: CommunityTagIconId;
  color: number | null;
  isMember: boolean;
}

export interface CommunityTagBadgeProps {
  tag: CommunityTag | null | undefined;
  size?: "sm" | "md";
  interactive?: boolean;
  className?: string;
}

function StaticTagPill({
  tag,
  size,
  className,
}: {
  tag: CommunityTag;
  size: "sm" | "md";
  className?: string;
}) {
  return (
    <span
      data-keep-radius
      title={`Community Tag · ${tag.serverName}`}
      aria-label={`Community Tag ${tag.tag} from ${tag.serverName}`}
      className={cn(
        "inline-flex shrink-0 select-none items-center rounded-[4px] border border-border-strong bg-surface-2 font-bold leading-tight tracking-wide text-ink align-middle",
        size === "md"
          ? "gap-1.5 px-2 py-0.5 text-[11px]"
          : "gap-1 px-1.5 py-[1px] text-[10px]",
        className,
      )}
    >
      <CommunityTagIcon
        icon={tag.icon}
        color={tag.color}
        className={size === "md" ? "size-3.5" : "size-3"}
      />
      <span className="leading-none">{tag.tag}</span>
    </span>
  );
}

function InteractiveCommunityTagBadge({
  tag,
  size,
  className,
}: {
  tag: CommunityTag;
  size: "sm" | "md";
  className?: string;
}) {
  const [open, setOpen] = useState(false);
  const navigate = useNavigate();
  const client = useQueryClient();

  const infoQuery = useQuery({
    queryKey: ["community-tag", tag.serverId],
    queryFn: () => api<CommunityTagInfo>(`/servers/${tag.serverId}/community-tag`),
    enabled: open,
    staleTime: 30_000,
  });

  const joinMutation = useMutation({
    mutationFn: () =>
      api<Server>(`/servers/${tag.serverId}/community-tag/join`, { method: "POST" }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: serverKeys.list });
      void client.invalidateQueries({ queryKey: ["community-tag", tag.serverId] });
      setOpen(false);
      navigate(`/servers/${tag.serverId}`);
    },
  });

  const info = infoQuery.data;
  const serverName = info?.serverName ?? tag.serverName;
  const displayTag: CommunityTag = info
    ? {
        serverId: info.serverId,
        serverName: info.serverName,
        tag: info.tag,
        icon: isCommunityTagIconId(info.icon) ? info.icon : tag.icon,
        color: info.color,
      }
    : tag;

  return (
    <Popover.Root open={open} onOpenChange={setOpen}>
      <Popover.Trigger asChild>
        <span
          role="button"
          tabIndex={0}
          data-keep-radius
          title={`Community Tag · ${tag.serverName}`}
          aria-label={`Community Tag ${tag.tag} from ${tag.serverName}`}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            e.preventDefault();
            setOpen((prev) => !prev);
          }}
          onKeyDown={(e) => {
            if (e.key === "Enter" || e.key === " ") {
              e.stopPropagation();
              e.preventDefault();
              setOpen((prev) => !prev);
            }
          }}
          className={cn(
            "inline-flex shrink-0 cursor-pointer select-none items-center rounded-[4px] border border-border-strong bg-surface-2 font-bold leading-tight tracking-wide text-ink align-middle transition-colors hover:border-ink hover:bg-surface-3 focus-visible:outline-none focus-visible:ring-1 focus-visible:ring-ink",
            size === "md"
              ? "gap-1.5 px-2 py-0.5 text-[11px]"
              : "gap-1 px-1.5 py-[1px] text-[10px]",
            className,
          )}
        >
          <CommunityTagIcon
            icon={tag.icon}
            color={tag.color}
            className={size === "md" ? "size-3.5" : "size-3"}
          />
          <span className="leading-none">{tag.tag}</span>
        </span>
      </Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          side="top"
          align="start"
          sideOffset={8}
          collisionPadding={12}
          onClick={(e) => e.stopPropagation()}
          onPointerDown={(e) => e.stopPropagation()}
          className="z-50 w-72 max-w-[calc(100vw-1.5rem)] rounded-none border border-border-strong bg-surface-0 p-3.5 text-ink shadow-xl outline-none"
        >
          <p className="mb-2.5 font-mono text-[10px] font-semibold uppercase tracking-[0.14em] text-ink-muted">
            COMMUNITY TAG
          </p>

          {infoQuery.isLoading ? (
            <div className="flex items-center gap-2 py-4 text-xs text-ink-muted">
              <Loader2 aria-hidden className="size-4 animate-spin" />
              <span>Loading server...</span>
            </div>
          ) : (
            <div className="space-y-3">
              <div className="flex items-center gap-3">
                <ServerIcon
                  name={serverName}
                  iconUrl={info?.iconUrl}
                  className="size-11 shrink-0 bg-surface-2 text-sm text-ink-secondary"
                />
                <div className="min-w-0 flex-1 space-y-1">
                  <div className="flex min-w-0 items-center gap-1.5">
                    <p className="truncate text-sm font-semibold text-ink">{serverName}</p>
                    <StaticTagPill tag={displayTag} size="sm" />
                  </div>
                  {info && (
                    <p className="flex items-center gap-1 text-xs text-ink-muted">
                      <Users aria-hidden className="size-3 shrink-0" />
                      <span>
                        {info.memberCount.toLocaleString()}{" "}
                        {info.memberCount === 1 ? "member" : "members"}
                      </span>
                    </p>
                  )}
                </div>
              </div>

              {infoQuery.isError && (
                <p role="alert" className="border border-danger/40 bg-danger/10 px-2.5 py-1.5 text-xs text-danger">
                  {infoQuery.error instanceof Error
                    ? infoQuery.error.message
                    : "Couldn't load server info"}
                </p>
              )}

              {joinMutation.isError && (
                <p role="alert" className="border border-danger/40 bg-danger/10 px-2.5 py-1.5 text-xs text-danger">
                  {joinMutation.error instanceof Error
                    ? joinMutation.error.message
                    : "Couldn't join server"}
                </p>
              )}

              {info?.isMember ? (
                <button
                  type="button"
                  onClick={() => {
                    setOpen(false);
                    navigate(`/servers/${tag.serverId}`);
                  }}
                  className="inline-flex h-8 w-full items-center justify-center gap-1.5 border border-border-strong bg-surface-2 px-3 font-mono text-xs font-semibold uppercase tracking-wider text-ink transition-colors hover:border-ink hover:bg-surface-3"
                >
                  <span>Open Server</span>
                  <ArrowRight aria-hidden className="size-3.5" />
                </button>
              ) : (
                <button
                  type="button"
                  disabled={joinMutation.isPending || infoQuery.isError}
                  onClick={() => joinMutation.mutate()}
                  className="inline-flex h-8 w-full items-center justify-center gap-1.5 border border-ink bg-ink px-3 font-mono text-xs font-semibold uppercase tracking-wider text-surface-0 transition-colors hover:bg-ink/90 disabled:pointer-events-none disabled:opacity-45"
                >
                  {joinMutation.isPending && (
                    <Loader2 aria-hidden className="size-3.5 animate-spin" />
                  )}
                  <span>{joinMutation.isPending ? "Joining..." : "Join Server"}</span>
                </button>
              )}
            </div>
          )}
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}

export function CommunityTagBadge({
  tag,
  size = "sm",
  interactive = true,
  className,
}: CommunityTagBadgeProps) {
  if (!tag || !tag.tag) return null;
  if (!interactive) {
    return <StaticTagPill tag={tag} size={size} className={className} />;
  }
  return <InteractiveCommunityTagBadge tag={tag} size={size} className={className} />;
}