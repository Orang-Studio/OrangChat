import { useEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import * as Popover from "@radix-ui/react-popover";
import { Check, ChevronRight, IdCard, Pencil } from "lucide-react";
import type { PresenceStatus, SelfUser } from "@orangchat/shared";
import { authStoreActions } from "../stores/auth";
import { presenceActions, usePresenceStore } from "../stores/presence";
import { toast } from "../stores/toasts";
import { socket } from "../lib/socket";
import { cn } from "../lib/cn";
import { clientDevice } from "../features/auth/session";
import { updateProfile } from "../features/auth/api";
import { ProfileBadges } from "../features/profile/ProfileBadges";
import { ProfileEffectOverlay } from "../features/profile/ProfileEffectOverlay";
import { useResolvedProfileEffect } from "../features/profile/profileEffects";
import { Avatar } from "./Avatar";
import { ActivityStatus } from "./ActivityStatus";
import { CommunityTagBadge, getCommunityTag } from "./CommunityTagBadge";
import { DeviceIndicators } from "./DeviceIndicators";
import { StatusIcon } from "./StatusIcon";
import { UserName } from "./UserName";

interface StatusOption {
  value: PresenceStatus;
  label: string;
  description?: string;
}

const SELF_STATUS_OPTIONS: readonly StatusOption[] = [
  {
    value: "online",
    label: "Online",
  },
  {
    value: "idle",
    label: "Idle",
    description: "Stepped away for a moment",
  },
  {
    value: "dnd",
    label: "Do Not Disturb",
    description: "Mute desktop notifications",
  },
  {
    value: "offline",
    label: "Invisible",
    description: "Appear offline while staying connected",
  },
];

function selfStatusLabel(status: PresenceStatus): string {
  return SELF_STATUS_OPTIONS.find((opt) => opt.value === status)?.label ?? "Online";
}

const hex = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

export interface SelfProfilePopoverProps {
  user: SelfUser;
  onEditProfile: () => void;
  children: ReactNode;
}

export function SelfProfilePopover({
  user,
  onEditProfile,
  children,
}: SelfProfilePopoverProps) {
  const [open, setOpen] = useState(false);
  const [statusOpen, setStatusOpen] = useState(false);
  const [copied, setCopied] = useState(false);
  const copyTimer = useRef<ReturnType<typeof setTimeout> | null>(null);

  const livePresence = usePresenceStore((s) => s[user.id]);
  const liveStatus: PresenceStatus = livePresence?.status ?? user.status ?? "online";
  const liveDevices = livePresence?.devices?.length
    ? livePresence.devices
    : user.devices?.length
      ? user.devices
      : [clientDevice];
  const liveActivities = livePresence?.activities ?? user.activities;

  const effectId = useResolvedProfileEffect(user.profileCss, { userId: user.id });
  const accent = user.accentColor != null ? hex(user.accentColor) : undefined;

  useEffect(() => {
    return () => {
      if (copyTimer.current) clearTimeout(copyTimer.current);
    };
  }, []);

  const handleOpenChange = (next: boolean) => {
    setOpen(next);
    if (!next) {
      setStatusOpen(false);
    }
  };

  const handleSelectStatus = (nextStatus: PresenceStatus) => {
    socket.emit("presence:update", nextStatus);
    authStoreActions.patchUser({ status: nextStatus });
    presenceActions.set(user.id, {
      status: nextStatus,
      devices: liveDevices,
      activities: liveActivities ?? [],
    });
    void updateProfile({ status: nextStatus }).catch(() => {
    });
    setStatusOpen(false);
  };

  const handleEditProfile = () => {
    setOpen(false);
    setStatusOpen(false);
    onEditProfile();
  };

  const handleCopyUserId = async () => {
    try {
      await navigator.clipboard.writeText(user.id);
      setCopied(true);
      if (copyTimer.current) clearTimeout(copyTimer.current);
      copyTimer.current = setTimeout(() => setCopied(false), 2000);
    } catch {
      toast.error("Couldn't copy User ID");
    }
  };

  return (
    <Popover.Root open={open} onOpenChange={handleOpenChange}>
      <Popover.Trigger asChild>{children}</Popover.Trigger>
      <Popover.Portal>
        <Popover.Content
          side="top"
          align="start"
          sideOffset={10}
          collisionPadding={12}
          className="oc-menu-surface z-50 w-[308px] max-w-[calc(100vw-1.5rem)] outline-none"
        >
          <div
            data-status={liveStatus}
            data-profile-effect={effectId}
            style={{ "--oc-pf-accent": accent ?? "var(--oc-primary)" } as CSSProperties}
            className="relative isolate overflow-hidden rounded-xl border border-border-strong bg-surface-2 shadow-2xl"
          >
            <ProfileEffectOverlay effectId={effectId} />

            {/* banner */}
            <div className="relative z-[1] h-[86px] w-full bg-[var(--oc-pf-accent)]">
              {user.bannerUrl ? (
                <img
                  src={user.bannerUrl}
                  alt=""
                  className="size-full object-cover"
                />
              ) : (
                <div
                  aria-hidden
                  className="size-full bg-gradient-to-br from-white/15 via-transparent to-black/30"
                />
              )}
            </div>

            {/* body */}
            <div className="relative z-[1] px-3.5 pb-3.5">
              <div className="flex items-end justify-between gap-2">
                <div className="-mt-10 mb-2">
                  <span className="inline-flex rounded-full bg-surface-2 p-1.5 shadow-sm">
                    <Avatar
                      user={{
                        displayName: user.displayName,
                        avatarUrl: user.avatarUrl,
                        devices: liveDevices,
                      }}
                      status={liveStatus}
                      className="size-[68px]"
                      imgClassName="rounded-full"
                      fallbackClassName="rounded-full text-xl"
                    />
                  </span>
                </div>

                {user.badges?.length > 0 && (
                  <div className="mb-2 min-w-0">
                    <ProfileBadges badges={user.badges} />
                  </div>
                )}
              </div>

              {/* identity */}
              <div className="min-w-0">
                <UserName
                  as="h2"
                  user={user}
                  name={user.displayName}
                  className="truncate text-base font-bold leading-snug text-ink"
                />
                <div className="mt-0.5 flex min-w-0 flex-wrap items-center gap-x-1.5 gap-y-0.5 text-xs text-ink-secondary">
                  <span className="truncate">@{user.username}</span>
                  {user.pronouns && (
                    <>
                      <span aria-hidden className="text-ink-muted">
                        ·
                      </span>
                      <span className="truncate text-ink-muted">{user.pronouns}</span>
                    </>
                  )}
                  <CommunityTagBadge tag={getCommunityTag(user)} size="sm" />
                  <DeviceIndicators status={liveStatus} devices={liveDevices} />
                </div>
              </div>

              {/* live activity card */}
              {liveActivities && liveActivities.length > 0 && (
                <div className="mt-3">
                  <ActivityStatus activities={liveActivities} compact={false} />
                </div>
              )}

              {/* interactive action card */}
              <div className="mt-3 overflow-hidden rounded-lg border border-border bg-surface-1/80 backdrop-blur-[2px]">
                {/* edit profile */}
                <button
                  type="button"
                  onClick={handleEditProfile}
                  className="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm font-medium text-ink transition-colors hover:bg-surface-3 focus-visible:bg-surface-3 focus-visible:outline-none"
                >
                  <Pencil aria-hidden className="size-4 shrink-0 text-ink-secondary" />
                  <span className="flex-1 truncate">Edit Profile</span>
                </button>

                {/* status switcher */}
                <div className="border-t border-border/75">
                  <button
                    type="button"
                    aria-expanded={statusOpen}
                    onClick={() => setStatusOpen((prev) => !prev)}
                    className="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm font-medium text-ink transition-colors hover:bg-surface-3 focus-visible:bg-surface-3 focus-visible:outline-none"
                  >
                    <StatusIcon status={liveStatus} label={null} className="size-3.5" />
                    <span className="flex-1 truncate">{selfStatusLabel(liveStatus)}</span>
                    <ChevronRight
                      aria-hidden
                      className={cn(
                        "size-4 shrink-0 text-ink-muted transition-transform duration-150",
                        statusOpen && "rotate-90 text-ink",
                      )}
                    />
                  </button>

                  {statusOpen && (
                    <div
                      role="radiogroup"
                      aria-label="Set online status"
                      className="border-t border-border/60 bg-surface-0/50 p-1.5"
                    >
                      {SELF_STATUS_OPTIONS.map((option) => {
                        const active = liveStatus === option.value;
                        return (
                          <button
                            key={option.value}
                            type="button"
                            role="radio"
                            aria-checked={active}
                            onClick={() => handleSelectStatus(option.value)}
                            className={cn(
                              "flex w-full items-center gap-2.5 rounded-md px-2.5 py-1.5 text-left transition-colors",
                              active
                                ? "bg-primary-soft text-ink"
                                : "text-ink-secondary hover:bg-surface-3 hover:text-ink",
                            )}
                          >
                            <StatusIcon status={option.value} label={null} className="size-3.5" />
                            <div className="min-w-0 flex-1">
                              <div className="truncate text-xs font-semibold leading-tight text-ink">
                                {option.label}
                              </div>
                              {option.description && (
                                <div className="truncate text-[11px] leading-tight text-ink-muted">
                                  {option.description}
                                </div>
                              )}
                            </div>
                            {active && (
                              <Check aria-hidden className="size-3.5 shrink-0 text-primary" />
                            )}
                          </button>
                        );
                      })}
                    </div>
                  )}
                </div>

                {/* copy user id */}
                <div className="border-t border-border/75">
                  <button
                    type="button"
                    onClick={() => void handleCopyUserId()}
                    className="flex w-full items-center gap-2.5 px-3 py-2 text-left text-sm font-medium text-ink transition-colors hover:bg-surface-3 focus-visible:bg-surface-3 focus-visible:outline-none"
                  >
                    {copied ? (
                      <Check aria-hidden className="size-4 shrink-0 text-success" />
                    ) : (
                      <IdCard aria-hidden className="size-4 shrink-0 text-ink-secondary" />
                    )}
                    <span className={cn("flex-1 truncate", copied && "text-success")}>
                      {copied ? "Copied!" : "Copy User ID"}
                    </span>
                  </button>
                </div>
              </div>
            </div>
          </div>
        </Popover.Content>
      </Popover.Portal>
    </Popover.Root>
  );
}