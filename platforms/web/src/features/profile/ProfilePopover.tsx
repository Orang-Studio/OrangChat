import { useState, type ReactNode } from "react";
import * as Popover from "@radix-ui/react-popover";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Check, Loader2, MessageSquare, UserPlus } from "lucide-react";
import { useNavigate } from "react-router-dom";
import type { Role, User } from "@orangchat/shared";
import { getCommunityTag } from "../../components/CommunityTagBadge";
import { Button } from "../../components/ui/Button";
import { usePresenceStore } from "../../stores/presence";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import { t } from "../../lib/i18n";
import { createDm } from "../dms/api";
import { upsertConversation } from "../dms/queries";
import { acceptFriendRequest, sendFriendRequestById } from "../friends/api";
import { useFriendRequests } from "../friends/queries";
import { useWidgetCatalogMap } from "./widgetCatalog";
import { ProfileCard } from "./ProfileCard";
import { ProfileDialog } from "./ProfileDialog";
import { ProfileMutuals } from "./ProfileMutuals";
import { ProfileUserMenu } from "./ProfileUserMenu";
import { profileKey, useUserProfile } from "./queries";
import { useResolvedProfileEffect } from "./profileEffects";

function HeaderButton({
  label,
  onClick,
  disabled,
  busy,
  children,
}: {
  label: string;
  onClick?: () => void;
  disabled?: boolean;
  busy?: boolean;
  children: ReactNode;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      disabled={disabled || busy}
      aria-label={label}
      title={label}
      className="flex size-8 items-center justify-center rounded-full bg-surface-1/80 text-ink shadow ring-1 ring-border backdrop-blur transition-colors hover:bg-surface-1 disabled:opacity-60"
    >
      {busy ? <Loader2 aria-hidden className="size-4 animate-spin" /> : children}
    </button>
  );
}

export function ProfilePopover({
  user,
  serverRoles,
  children,
  align = "start",
  side = "right",
}: {
  user: User;
  serverRoles?: Role[];
  children: ReactNode;
  align?: "start" | "center" | "end";
  side?: "top" | "right" | "bottom" | "left";
}) {
  const [open, setOpen] = useState(false);
  const [fullOpen, setFullOpen] = useState(false);
  const client = useQueryClient();
  const navigate = useNavigate();
  const widgetCatalog = useWidgetCatalogMap();
  const { data: requests } = useFriendRequests();
  const { data: profile, isPending } = useUserProfile(user.id, open);
  const presence = usePresenceStore((s) => s[user.id]);

  const shown = profile?.user ?? user;
  const profileEffect = useResolvedProfileEffect(shown.profileCss, { userId: shown.id });
  const relation = profile?.relation ?? "none";
  const isSelf = relation === "self";
  const incoming = requests?.incoming.find((r) => r.user.id === user.id);

  const messageMutation = useMutation({
    mutationFn: () => createDm([user.id]),
    onSuccess: (conversation) => {
      upsertConversation(client, conversation);
      setOpen(false);
      navigate(`/dms/${conversation.id}`);
    },
    onError: (error) => toast.error(errorMessage(error, "Couldn't start a conversation")),
  });

  const addMutation = useMutation({
    mutationFn: async () => {
      if (incoming) await acceptFriendRequest(incoming.id);
      else await sendFriendRequestById(user.id);
    },
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: ["friends"] });
      void client.invalidateQueries({ queryKey: profileKey(user.id) });
    },
    onError: (error) => toast.error(errorMessage(error, "Couldn't send the friend request")),
  });

  const friendButton = () => {
    if (relation === "friend") {
      return (
        <HeaderButton label={t("profilePopover.alreadyFriends")} disabled>
          <Check aria-hidden className="size-4 text-success" />
        </HeaderButton>
      );
    }
    if (relation === "outgoing") {
      return (
        <HeaderButton label={t("profileDialog.requestSent")} disabled>
          <UserPlus aria-hidden className="size-4" />
        </HeaderButton>
      );
    }
    if (relation === "blocked") return null;
    return (
      <HeaderButton
        label={incoming ? t("profileDialog.accept") : t("profileDialog.addFriend")}
        busy={addMutation.isPending}
        onClick={() => addMutation.mutate()}
      >
        <UserPlus aria-hidden className="size-4" />
      </HeaderButton>
    );
  };

  return (
    <>
      <Popover.Root open={open} onOpenChange={setOpen}>
        <Popover.Trigger asChild>{children}</Popover.Trigger>
        <Popover.Portal>
          <Popover.Content
            side={side}
            align={align}
            sideOffset={8}
            collisionPadding={12}
            className="z-50 w-80 max-w-[calc(100vw-1.5rem)] outline-none"
          >
            <div className="rounded-lg shadow-xl">
              <ProfileCard
                compact
                data={{
                  displayName: shown.displayName,
                  username: shown.username,
                  avatarUrl: shown.avatarUrl,
                  bannerUrl: shown.bannerUrl,
                  accentColor: shown.accentColor,
                  nameColor: shown.nameColor,
                  nameColorEnd: shown.nameColorEnd,
                  nameFont: shown.nameFont,
                  pronouns: shown.pronouns,
                  bio: shown.bio,
                  status: presence?.status ?? shown.status,
                  devices: presence?.devices ?? shown.devices,
                  activities: presence?.activities ?? shown.activities,
                  createdAt: shown.createdAt,
                  badges: shown.badges,
                  communityTag: getCommunityTag(shown),
                  profileCss: shown.profileCss,
                  profileEffect,
                  profileWidgets: shown.profileWidgets,
                  profileFields: shown.profileFields,
                  widgetCatalog,
                  roles: serverRoles,
                }}
                onAvatarClick={() => {
                  setOpen(false);
                  setFullOpen(true);
                }}
                headerActions={
                  isSelf ? null : (
                    <>
                      {friendButton()}
                      <ProfileUserMenu
                        user={shown}
                        blocking={profile?.blocking ?? false}
                        onViewFullProfile={() => {
                          setOpen(false);
                          setFullOpen(true);
                        }}
                      />
                    </>
                  )
                }
                meta={
                  isPending && !profile ? null : (
                    <ProfileMutuals
                      friends={profile?.mutualFriends ?? []}
                      servers={profile?.mutualServers ?? []}
                    />
                  )
                }
                actions={
                  isSelf ? undefined : (
                    <Button
                      variant="secondary"
                      className="flex-1"
                      loading={messageMutation.isPending}
                      onClick={() => messageMutation.mutate()}
                    >
                      <MessageSquare aria-hidden className="size-4" />
                      {t("profileDialog.message")}
                    </Button>
                  )
                }
              />
            </div>
          </Popover.Content>
        </Popover.Portal>
      </Popover.Root>
      {fullOpen && (
        <ProfileDialog user={shown} serverRoles={serverRoles} open onOpenChange={setFullOpen} />
      )}
    </>
  );
}