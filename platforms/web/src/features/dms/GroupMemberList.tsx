import { useState } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { MessageSquare, UserPlus, UserRound } from "lucide-react";
import type { Conversation, User } from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { Avatar } from "../../components/Avatar";
import { DeviceIndicators } from "../../components/DeviceIndicators";
import { UserName } from "../../components/UserName";
import { BotTag } from "../../components/BotTag";
import { CommunityTagBadge, getCommunityTag } from "../../components/CommunityTagBadge";
import { ActivityStatus } from "../../components/ActivityStatus";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuTrigger,
} from "../../components/ui/ContextMenu";
import { useAuthStore } from "../../stores/auth";
import { ProfileDialog } from "../profile/ProfileDialog";
import { ProfilePopover } from "../profile/ProfilePopover";
import { createDm } from "./api";
import { upsertConversation } from "./queries";
import { NewDmDialog } from "./NewDmDialog";
import { t } from "../../lib/i18n";

function GroupMemberRow({ user }: { user: User }) {
  const selfId = useAuthStore((s) => s.user?.id);
  const navigate = useNavigate();
  const client = useQueryClient();
  const [profileOpen, setProfileOpen] = useState(false);

  const offline = user.status === "offline";
  const isSelf = user.id === selfId;

  const dmMutation = useMutation({
    mutationFn: () => createDm([user.id]),
    onSuccess: (conversation) => {
      upsertConversation(client, conversation);
      navigate(`/dms/${conversation.id}`);
    },
  });

  return (
    <li>
      <ContextMenu>
        <ContextMenuTrigger asChild>
          <div>
            <ProfilePopover user={user} side="left">
              <button
                type="button"
                className={cn(
                  "flex w-full items-center gap-2.5 rounded-lg px-2 py-2 text-left transition-colors hover:bg-surface-2 data-[state=open]:bg-surface-2 md:py-1.5",
                  offline && "opacity-50",
                )}
              >
                <Avatar user={user} className="size-8" />
                <span className="min-w-0 flex-1">
                  <span className="flex min-w-0 items-center gap-1.5">
                    <UserName
                      user={user}
                      name={user.displayName}
                      className="truncate text-sm font-medium"
                    />
                    <CommunityTagBadge tag={getCommunityTag(user)} size="sm" />
                    {user.bot ? <BotTag /> : null}
                  </span>
                  <span className="flex min-w-0 items-center gap-1.5 text-xs text-ink-muted">
                    <span className="truncate">@{user.username}</span>
                    <DeviceIndicators status={user.status} devices={user.devices} />
                  </span>
                  <ActivityStatus activities={user.activities} className="mt-0.5" />
                </span>
              </button>
            </ProfilePopover>
          </div>
        </ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuLabel>@{user.username}</ContextMenuLabel>
          <ContextMenuItem onSelect={() => setProfileOpen(true)}>
            <UserRound aria-hidden className="size-4" />
            {t("memberList.viewProfile")}
          </ContextMenuItem>
          {!isSelf && (
            <ContextMenuItem onSelect={() => dmMutation.mutate()}>
              <MessageSquare aria-hidden className="size-4" />
              {t("memberList.message")}
            </ContextMenuItem>
          )}
        </ContextMenuContent>
      </ContextMenu>
      {profileOpen && (
        <ProfileDialog user={user} open={profileOpen} onOpenChange={setProfileOpen} />
      )}
    </li>
  );
}

export function GroupMemberList({ conversation }: { conversation: Conversation }) {
  const [addOpen, setAddOpen] = useState(false);

  const online = conversation.participants.filter((u) => u.status !== "offline");
  const offline = conversation.participants.filter((u) => u.status === "offline");
  const byName = (a: User, b: User) => a.displayName.localeCompare(b.displayName);

  return (
    <aside
      aria-label={t("memberList.members")}
      className="flex w-60 max-w-[85vw] shrink-0 flex-col overflow-y-auto border-l border-border bg-surface-1 p-3 lg:w-56 lg:max-w-none"
    >
      <div className="mb-2 flex items-center justify-between px-2">
        <span className="text-xs font-semibold uppercase tracking-wide text-ink-muted">
          {t("memberList.members")} — {conversation.participants.length}
        </span>
        <button
          type="button"
          onClick={() => setAddOpen(true)}
          aria-label="Add people"
          title="Add people"
          className="rounded p-1 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink"
        >
          <UserPlus aria-hidden className="size-3.5" />
        </button>
      </div>

      {online.length > 0 && (
        <>
          <h3 className="px-2 pb-1 text-xs font-semibold uppercase tracking-wide text-ink-muted">
            {t("memberList.onlineCount", { count: online.length })}
          </h3>
          <ul>
            {[...online].sort(byName).map((user) => (
              <GroupMemberRow key={user.id} user={user} />
            ))}
          </ul>
        </>
      )}

      {offline.length > 0 && (
        <>
          <h3 className="px-2 pb-1 pt-3 text-xs font-semibold uppercase tracking-wide text-ink-muted">
            {t("memberList.offlineCount", { count: offline.length })}
          </h3>
          <ul>
            {[...offline].sort(byName).map((user) => (
              <GroupMemberRow key={user.id} user={user} />
            ))}
          </ul>
        </>
      )}

      <NewDmDialog open={addOpen} onOpenChange={setAddOpen} addTo={conversation} />
    </aside>
  );
}