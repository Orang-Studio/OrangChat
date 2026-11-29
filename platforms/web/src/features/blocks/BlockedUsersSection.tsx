import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { User } from "@orangchat/shared";
import { Avatar } from "../../components/Avatar";
import { UserName } from "../../components/UserName";
import { t } from "../../lib/i18n";
import { SectionTitle } from "../settings/controls";
import { unblockUser } from "./api";
import { removeBlockedFromCache, useBlockedUsers } from "./queries";

export function BlockedUsersSection() {
  const client = useQueryClient();
  const { data, isLoading } = useBlockedUsers();

  const unblock = useMutation({
    mutationFn: (userId: string) => unblockUser(userId),
    onSuccess: (_result, userId) => {
      removeBlockedFromCache(client, userId);
      client.invalidateQueries({ queryKey: ["profile", userId] });
    },
  });

  const blocked: User[] = data ?? [];

  return (
    <div className="space-y-3 border-t border-border pt-5">
      <SectionTitle>{t("privacyTab.blockedUsers")}</SectionTitle>
      <p className="text-sm text-ink-secondary">{t("privacyTab.blockedUsersHint")}</p>
      {isLoading ? null : blocked.length === 0 ? (
        <p className="text-sm text-ink-muted">{t("privacyTab.noBlockedUsers")}</p>
      ) : (
        <ul className="rounded-lg border border-border">
          {blocked.map((user) => (
            <li
              key={user.id}
              className="flex items-center gap-3 border-t border-border px-3 py-2.5 first:border-t-0"
            >
              <Avatar user={user} className="size-8" />
              <span className="min-w-0 flex-1">
                <UserName user={user} className="block truncate text-sm font-medium" />
                <span className="block truncate text-xs text-ink-muted">@{user.username}</span>
              </span>
              <button
                type="button"
                onClick={() => unblock.mutate(user.id)}
                disabled={unblock.isPending && unblock.variables === user.id}
                className="shrink-0 rounded-lg border border-border px-2.5 py-1 text-xs font-medium transition-colors hover:bg-surface-2 disabled:opacity-50"
              >
                {t("profileMenu.unblock")}
              </button>
            </li>
          ))}
        </ul>
      )}
      {unblock.isError && (
        <p role="alert" className="text-sm text-danger">
          {unblock.error.message}
        </p>
      )}
    </div>
  );
}