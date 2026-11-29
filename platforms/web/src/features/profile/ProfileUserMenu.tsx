import { useMutation, useQueryClient } from "@tanstack/react-query";
import { IdCard, MoreHorizontal } from "lucide-react";
import type { User } from "@orangchat/shared";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuSub,
  DropdownMenuSubContent,
  DropdownMenuSubTrigger,
  DropdownMenuTrigger,
} from "../../components/ui/DropdownMenu";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import { t } from "../../lib/i18n";
import { blockUser, unblockUser } from "../blocks/api";
import { addBlockedToCache, removeBlockedFromCache } from "../blocks/queries";
import { createDm } from "../dms/api";
import { upsertConversation } from "../dms/queries";
import { sendMessage } from "../chat/socket-actions";
import { getServerCommunityFields } from "../../components/CommunityTagBadge";
import { createInvite } from "../servers/api";
import { inviteUrl } from "../servers/invite-url";
import { useServers } from "../servers/queries";
import { profileKey } from "./queries";

export function ProfileUserMenu({
  user,
  blocking,
  onViewFullProfile,
}: {
  user: User;
  blocking: boolean;
  onViewFullProfile: () => void;
}) {
  const client = useQueryClient();
  const { data: servers } = useServers();

  const blockMutation = useMutation({
    mutationFn: () => (blocking ? unblockUser(user.id).then(() => null) : blockUser(user.id)),
    onSuccess: (blocked) => {
      if (blocked) addBlockedToCache(client, blocked);
      else removeBlockedFromCache(client, user.id);
      void client.invalidateQueries({ queryKey: ["friends"] });
      void client.invalidateQueries({ queryKey: profileKey(user.id) });
      toast.success(
        blocked
          ? t("profileMenu.blockedUser", { name: user.displayName })
          : t("profileMenu.unblockedUser", { name: user.displayName }),
      );
    },
    onError: (error) => toast.error(errorMessage(error, "Couldn't update the block")),
  });

  const inviteMutation = useMutation({
    mutationFn: async (serverId: string) => {
      const target = servers?.find((s) => s.id === serverId);
      const vanityCode = getServerCommunityFields(target).vanityCode;
      const code = vanityCode
        ? vanityCode
        : (await createInvite(serverId, { expiresInSeconds: 7 * 24 * 3600 })).code;
      const conversation = await createDm([user.id]);
      upsertConversation(client, conversation);
      await sendMessage({ channelId: conversation.id, content: inviteUrl(code) });
    },
    onSuccess: () => toast.success(t("profileMenu.inviteSent", { name: user.displayName })),
    onError: (error) => toast.error(errorMessage(error, "Couldn't send the invite")),
  });

  const copyId = async () => {
    try {
      await navigator.clipboard.writeText(user.id);
      toast.success(t("profileMenu.userIdCopied"));
    } catch {
      toast.error(t("profileMenu.userIdCopyFailed"));
    }
  };

  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          aria-label={t("profileMenu.more")}
          title={t("profileMenu.more")}
          className="flex size-8 items-center justify-center rounded-full bg-surface-1/80 text-ink shadow ring-1 ring-border backdrop-blur transition-colors hover:bg-surface-1"
        >
          <MoreHorizontal aria-hidden className="size-4" />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <DropdownMenuItem onSelect={onViewFullProfile}>
          {t("profileMenu.viewFullProfile")}
        </DropdownMenuItem>
        <DropdownMenuSub>
          <DropdownMenuSubTrigger disabled={!servers?.length}>
            {t("profileMenu.inviteToServer")}
          </DropdownMenuSubTrigger>
          <DropdownMenuSubContent>
            {servers?.map((server) => (
              <DropdownMenuItem
                key={server.id}
                disabled={inviteMutation.isPending}
                onSelect={() => inviteMutation.mutate(server.id)}
              >
                {server.name}
              </DropdownMenuItem>
            ))}
          </DropdownMenuSubContent>
        </DropdownMenuSub>
        <DropdownMenuSeparator />
        <DropdownMenuItem
          danger={!blocking}
          disabled={blockMutation.isPending}
          onSelect={() => blockMutation.mutate()}
        >
          {blocking ? t("profileMenu.unblock") : t("profileMenu.block")}
        </DropdownMenuItem>
        <DropdownMenuSeparator />
        <DropdownMenuItem onSelect={copyId}>
          <IdCard aria-hidden className="size-4" />
          {t("profileMenu.copyUserId")}
        </DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}