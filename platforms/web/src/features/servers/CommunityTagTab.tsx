import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Check, Info, Palette, Trash2, X } from "lucide-react";
import type { Server } from "@orangchat/shared";
import {
  COMMUNITY_TAG_COLORS,
  COMMUNITY_TAG_ICONS,
  CommunityTagBadge,
  CommunityTagIcon,
  communityTagColorHex,
  getCommunityTag,
  getServerCommunityFields,
  intColorToHex,
  isCommunityTagIconId,
  type CommunityTag,
  type CommunityTagIconId,
  type SelfUserWithCommunityFields,
} from "../../components/CommunityTagBadge";
import { Avatar } from "../../components/Avatar";
import { UserName } from "../../components/UserName";
import { cn } from "../../lib/cn";
import { authStoreActions, useAuthStore } from "../../stores/auth";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import { updateServer } from "./api";
import { serverKeys } from "./queries";

interface CommunityTagTabProps {
  server: Server;
  isOwner: boolean;
}

const hexToInt = (hex: string) => parseInt(hex.replace("#", ""), 16);

export function CommunityTagTab({ server, isOwner }: CommunityTagTabProps) {
  const selfUser = useAuthStore((s) => s.user);
  const client = useQueryClient();
  const ext = getServerCommunityFields(server);

  const initialTag = ext.communityTag ?? "";
  const initialIcon: CommunityTagIconId = isCommunityTagIconId(ext.communityTagIcon)
    ? ext.communityTagIcon
    : "leaf";
  const initialColor: number =
    ext.communityTagColor ??
    COMMUNITY_TAG_ICONS.find((i) => i.id === initialIcon)?.defaultColor ??
    COMMUNITY_TAG_COLORS[0]!;

  const [tagText, setTagText] = useState(initialTag);
  const [selectedIcon, setSelectedIcon] = useState<CommunityTagIconId>(initialIcon);
  const [selectedColor, setSelectedColor] = useState<number>(initialColor);

  const trimmed = tagText.trim();
  const hasExistingTag = Boolean(ext.communityTag);
  const validTag = trimmed.length >= 2 && trimmed.length <= 4;
  const dirty =
    trimmed !== initialTag ||
    selectedIcon !== initialIcon ||
    selectedColor !== (ext.communityTagColor ?? initialColor);

  const syncSelfEquippedTag = (nextTag: string | null, nextIcon: CommunityTagIconId, nextColor: number) => {
    if (!selfUser) return;
    const equipped = getCommunityTag(selfUser);
    const shouldAutoEquip = isOwner && nextTag && (!equipped || equipped.serverId === server.id);

    if (shouldAutoEquip) {
      authStoreActions.patchUser({
        communityTag: {
          serverId: server.id,
          serverName: server.name,
          tag: nextTag,
          icon: nextIcon,
          color: nextColor,
        },
        communityTagServerId: server.id,
      } as Partial<SelfUserWithCommunityFields>);
      return;
    }

    if (!equipped || equipped.serverId !== server.id) return;

    if (!nextTag || nextTag !== initialTag) {
      authStoreActions.patchUser({
        communityTag: null,
        communityTagServerId: null,
      } as Partial<SelfUserWithCommunityFields>);
    } else {
      authStoreActions.patchUser({
        communityTag: {
          serverId: server.id,
          serverName: server.name,
          tag: nextTag,
          icon: nextIcon,
          color: nextColor,
        },
      } as Partial<SelfUserWithCommunityFields>);
    }
  };

  const saveMutation = useMutation({
    mutationFn: () =>
      updateServer(server.id, {
        communityTag: trimmed,
        communityTagIcon: selectedIcon,
        communityTagColor: selectedColor,
      }),
    onSuccess: () => {
      syncSelfEquippedTag(trimmed, selectedIcon, selectedColor);
      void client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });
      void client.invalidateQueries({ queryKey: serverKeys.list });
      toast.success("Community Tag saved");
    },
    onError: (err) => toast.error(errorMessage(err, "Couldn't save Community Tag")),
  });

  const removeMutation = useMutation({
    mutationFn: () =>
      updateServer(server.id, {
        communityTag: null,
        communityTagIcon: null,
        communityTagColor: null,
      }),
    onSuccess: () => {
      setTagText("");
      syncSelfEquippedTag(null, selectedIcon, selectedColor);
      void client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });
      void client.invalidateQueries({ queryKey: serverKeys.list });
      toast.success("Community Tag removed");
    },
    onError: (err) => toast.error(errorMessage(err, "Couldn't remove Community Tag")),
  });

  const previewTag: CommunityTag = {
    serverId: server.id,
    serverName: server.name,
    tag: trimmed || "ORNG",
    icon: selectedIcon,
    color: selectedColor,
  };

  const isPresetColor = COMMUNITY_TAG_COLORS.includes(selectedColor);
  const currentHex = communityTagColorHex(selectedIcon, selectedColor);

  return (
    <div className="space-y-5">
      {/* live preview banner */}
      <div className="border border-border-strong bg-surface-1 p-4">
        <div className="mb-3 flex items-center justify-between gap-2">
          <span className="font-mono text-[10px] font-semibold uppercase tracking-[0.14em] text-ink-muted">
            LIVE PREVIEW
          </span>
          <span className="font-mono text-[10px] uppercase tracking-wider text-ink-muted">
            {trimmed ? `${trimmed.length}/4 CHARS` : "SAMPLE"}
          </span>
        </div>
        <div className="flex items-start gap-3 border border-border bg-surface-2 px-3.5 py-3">
          {selfUser ? (
            <Avatar user={selfUser} className="mt-0.5 size-9 shrink-0" />
          ) : (
            <span className="mt-0.5 flex size-9 shrink-0 items-center justify-center border border-border-strong bg-surface-3 font-mono text-xs font-bold text-ink">
              U
            </span>
          )}
          <div className="min-w-0 flex-1">
            <div className="flex flex-wrap items-center gap-1.5">
              {selfUser ? (
                <UserName user={selfUser} className="text-sm font-semibold text-ink" />
              ) : (
                <span className="text-sm font-semibold text-ink">YourName</span>
              )}
              <CommunityTagBadge
                tag={previewTag}
                size="sm"
                interactive={false}
                className={cn(!trimmed && "opacity-60")}
              />
              <span className="text-[11px] text-ink-muted">Today at 12:00</span>
            </div>
            <p className="mt-0.5 text-sm text-ink-secondary">
              Representing {server.name} across chat.
            </p>
          </div>
        </div>
      </div>

      {!isOwner && (
        <div className="flex items-start gap-2.5 border border-border-strong bg-surface-2 px-3.5 py-2.5 text-xs text-ink-secondary">
          <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-ink-muted" />
          <span>
            Read-only preview. Only the server owner can create or edit the Community Tag.
          </span>
        </div>
      )}

      {/* tag name input */}
      <div className="space-y-1.5">
        <div className="flex items-center justify-between">
          <label
            htmlFor="oc-server-community-tag"
            className="font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary"
          >
            TAG NAME
          </label>
          <span
            className={cn(
              "font-mono text-[11px] tabular-nums",
              trimmed.length > 0 && trimmed.length < 2 ? "text-danger" : "text-ink-muted",
            )}
          >
            {tagText.length}/4
          </span>
        </div>
        <div className="flex items-center gap-2">
          <div className="relative flex-1">
            <input
              id="oc-server-community-tag"
              type="text"
              value={tagText}
              disabled={!isOwner}
              maxLength={4}
              placeholder="ORNG"
              onChange={(e) => setTagText(e.target.value.slice(0, 4))}
              className="w-full border border-border-strong bg-surface-1 px-3 py-2 font-mono text-sm font-bold tracking-wider text-ink placeholder:font-normal placeholder:text-ink-muted focus:border-ink focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
            />
            {isOwner && tagText.length > 0 && (
              <button
                type="button"
                aria-label="Clear tag name"
                onClick={() => setTagText("")}
                className="absolute right-2 top-1/2 -translate-y-1/2 p-1 text-ink-muted transition-colors hover:text-ink"
              >
                <X aria-hidden className="size-3.5" />
              </button>
            )}
          </div>
          <div className="flex shrink-0 items-center border border-border bg-surface-2 px-3 py-2">
            <CommunityTagBadge tag={previewTag} size="md" interactive={false} className={cn(!trimmed && "opacity-60")} />
          </div>
        </div>
        <p className="text-xs text-ink-muted">
          2–4 characters (e.g. ORNG, SL, DEV). Members can equip this badge next to their name.
        </p>
      </div>

      {/* info notice banner */}
      <div className="flex items-start gap-2.5 border border-border bg-surface-2 px-3.5 py-2.5 text-xs leading-relaxed text-ink-secondary">
        <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-ink-muted" />
        <span>
          Updating your Community Tag text will require members to re-equip it. Changing just the
          icon or color keeps it equipped.
        </span>
      </div>

      <div className="space-y-2">
        <span className="block font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary">
          CHOOSE BADGE
        </span>
        <div className="grid grid-cols-4 gap-1.5 sm:grid-cols-8">
          {COMMUNITY_TAG_ICONS.map((item) => {
            const active = selectedIcon === item.id;
            return (
              <button
                key={item.id}
                type="button"
                disabled={!isOwner}
                aria-label={item.label}
                aria-pressed={active}
                title={item.label}
                onClick={() => setSelectedIcon(item.id)}
                className={cn(
                  "group relative flex flex-col items-center justify-center gap-1 border py-2.5 transition-colors disabled:cursor-not-allowed disabled:opacity-60",
                  active
                    ? "border-ink bg-surface-3 text-ink"
                    : "border-border bg-surface-2 text-ink-secondary hover:border-border-strong hover:bg-surface-3",
                )}
              >
                <CommunityTagIcon
                  icon={item.id}
                  color={active ? selectedColor : item.defaultColor}
                  className="size-4.5"
                />
                <span className="font-mono text-[9px] uppercase tracking-wider text-ink-muted group-hover:text-ink-secondary">
                  {item.label}
                </span>
                {active && (
                  <span
                    aria-hidden
                    className="absolute right-1 top-1 size-1.5 bg-ink"
                  />
                )}
              </button>
            );
          })}
        </div>
      </div>

      <div className="space-y-2">
        <div className="flex items-center justify-between">
          <span className="font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary">
            CHOOSE COLOR
          </span>
          <span className="font-mono text-[11px] uppercase text-ink-muted">
            {currentHex}
          </span>
        </div>
        <div className="grid grid-cols-6 gap-1.5 sm:grid-cols-13">
          {COMMUNITY_TAG_COLORS.map((swatch) => {
            const active = selectedColor === swatch;
            const hex = intColorToHex(swatch);
            return (
              <button
                key={swatch}
                type="button"
                disabled={!isOwner}
                aria-label={`Select color ${hex}`}
                aria-pressed={active}
                title={hex}
                onClick={() => setSelectedColor(swatch)}
                className={cn(
                  "relative flex h-10 items-center justify-center border transition-colors disabled:cursor-not-allowed disabled:opacity-60",
                  active
                    ? "border-ink bg-surface-3"
                    : "border-border bg-surface-2 hover:border-border-strong hover:bg-surface-3",
                )}
              >
                <CommunityTagIcon icon={selectedIcon} color={swatch} className="size-4.5" />
                {active && (
                  <span
                    aria-hidden
                    className="absolute bottom-0.5 right-0.5 flex size-3 items-center justify-center bg-ink text-surface-0"
                  >
                    <Check className="size-2.5 stroke-[3]" />
                  </span>
                )}
              </button>
            );
          })}

          <label
            title="Custom color"
            className={cn(
              "relative flex h-10 cursor-pointer items-center justify-center border border-dashed transition-colors",
              !isPresetColor
                ? "border-ink bg-surface-3"
                : "border-border-strong bg-surface-2 hover:border-ink hover:bg-surface-3",
              !isOwner && "pointer-events-none opacity-60",
            )}
          >
            <input
              type="color"
              disabled={!isOwner}
              aria-label="Custom badge color"
              value={currentHex}
              onChange={(e) => setSelectedColor(hexToInt(e.target.value))}
              className="absolute inset-0 cursor-pointer opacity-0"
            />
            {!isPresetColor ? (
              <CommunityTagIcon icon={selectedIcon} color={selectedColor} className="size-4.5" />
            ) : (
              <Palette aria-hidden className="size-4 text-ink-secondary" />
            )}
          </label>
        </div>
      </div>

      {/* actions */}
      {isOwner && (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-border pt-4">
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={!validTag || !dirty || saveMutation.isPending || removeMutation.isPending}
              onClick={() => saveMutation.mutate()}
              className="inline-flex h-9 items-center justify-center gap-2 border border-ink bg-ink px-4 text-xs font-semibold uppercase tracking-wider text-surface-0 transition-colors hover:bg-ink/90 disabled:pointer-events-none disabled:opacity-45"
            >
              {saveMutation.isPending ? "Saving..." : "Save Community Tag"}
            </button>
            {hasExistingTag && (
              <button
                type="button"
                disabled={saveMutation.isPending || removeMutation.isPending}
                onClick={() => removeMutation.mutate()}
                className="inline-flex h-9 items-center justify-center gap-1.5 border border-danger/50 bg-transparent px-3 text-xs font-semibold uppercase tracking-wider text-danger transition-colors hover:bg-danger/10 disabled:pointer-events-none disabled:opacity-45"
              >
                <Trash2 aria-hidden className="size-3.5" />
                {removeMutation.isPending ? "Removing..." : "Remove Tag"}
              </button>
            )}
          </div>
          {!validTag && trimmed.length > 0 && (
            <span className="text-xs text-danger">Tag must be 2–4 characters.</span>
          )}
        </div>
      )}
    </div>
  );
}