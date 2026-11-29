import { useMemo } from "react";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Ban, Check, Loader2 } from "lucide-react";
import {
  CommunityTagBadge,
  getSelfCommunityTagServerId,
  getServerCommunityFields,
  isCommunityTagIconId,
  type CommunityTag,
  type SelfUserWithCommunityFields,
} from "../../components/CommunityTagBadge";
import { ServerIcon } from "../servers/ServerIcon";
import { useServers } from "../servers/queries";
import { updateProfile } from "../auth/api";
import { authStoreActions, useAuthStore } from "../../stores/auth";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import { cn } from "../../lib/cn";
import { profileKey } from "./queries";

interface AvailableServerTag {
  serverId: string;
  serverName: string;
  iconUrl: string | null;
  tag: CommunityTag;
}

export function CommunityTagPickerSection() {
  const user = useAuthStore((s) => s.user);
  const client = useQueryClient();
  const { data: servers } = useServers();

  const equippedServerId = getSelfCommunityTagServerId(user);

  const availableTags = useMemo<AvailableServerTag[]>(() => {
    if (!servers) return [];
    const list: AvailableServerTag[] = [];
    for (const server of servers) {
      const ext = getServerCommunityFields(server);
      if (!ext.communityTag) continue;
      list.push({
        serverId: server.id,
        serverName: server.name,
        iconUrl: server.iconUrl,
        tag: {
          serverId: server.id,
          serverName: server.name,
          tag: ext.communityTag,
          icon: isCommunityTagIconId(ext.communityTagIcon) ? ext.communityTagIcon : "star",
          color: ext.communityTagColor ?? null,
        },
      });
    }
    return list;
  }, [servers]);

  const equipMutation = useMutation({
    mutationFn: async (nextServerId: string | null) =>
      updateProfile({ communityTagServerId: nextServerId }),
    onMutate: (nextServerId) => {
      const previousUser = useAuthStore.getState().user;
      const nextEntry = nextServerId
        ? availableTags.find((item) => item.serverId === nextServerId) ?? null
        : null;
      authStoreActions.patchUser({
        communityTagServerId: nextServerId,
        communityTag: nextEntry ? nextEntry.tag : null,
      } as Partial<SelfUserWithCommunityFields>);
      return { previousUser };
    },
    onSuccess: (updated, nextServerId) => {
      authStoreActions.setUser(updated);
      if (user) {
        void client.invalidateQueries({ queryKey: profileKey(user.id) });
      }
      if (nextServerId) {
        const entry = availableTags.find((item) => item.serverId === nextServerId);
        toast.success(
          entry ? `Equipped [${entry.tag.tag}] tag` : "Community Tag updated",
        );
      } else {
        toast.success("Community Tag unequipped");
      }
    },
    onError: (err, _vars, ctx) => {
      if (ctx?.previousUser) {
        authStoreActions.setUser(ctx.previousUser);
      }
      toast.error(errorMessage(err, "Couldn't update Community Tag"));
    },
  });

  if (!user) return null;

  const isNoneActive = equippedServerId == null;

  return (
    <div className="space-y-2.5">
      <div className="flex items-center justify-between gap-2">
        <div>
          <h3 className="font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary">
            COMMUNITY TAG
          </h3>
          <p className="mt-0.5 text-xs text-ink-muted">
            Display a server&apos;s tag pill next to your name across messages, member lists, and profiles.
          </p>
        </div>
        {equipMutation.isPending && (
          <Loader2 aria-hidden className="size-4 shrink-0 animate-spin text-ink-muted" />
        )}
      </div>

      <div className="grid gap-1.5 sm:grid-cols-2">
        {/* none option */}
        <button
          type="button"
          disabled={equipMutation.isPending}
          aria-pressed={isNoneActive}
          onClick={() => {
            if (!isNoneActive) equipMutation.mutate(null);
          }}
          className={cn(
            "flex items-center gap-2.5 border px-3 py-2 text-left transition-colors disabled:opacity-60",
            isNoneActive
              ? "border-ink bg-surface-3 text-ink"
              : "border-border bg-surface-2 text-ink-secondary hover:border-border-strong hover:bg-surface-3 hover:text-ink",
          )}
        >
          <span className="flex size-7 shrink-0 items-center justify-center border border-border bg-surface-1 text-ink-muted">
            <Ban aria-hidden className="size-3.5" />
          </span>
          <span className="min-w-0 flex-1">
            <span className="block truncate text-sm font-medium text-ink">None</span>
            <span className="block truncate text-[11px] text-ink-muted">No tag displayed</span>
          </span>
          {isNoneActive && <Check aria-hidden className="size-4 shrink-0 text-ink" />}
        </button>

        {/* server tag options */}
        {availableTags.map((item) => {
          const active = equippedServerId === item.serverId;
          return (
            <button
              key={item.serverId}
              type="button"
              disabled={equipMutation.isPending}
              aria-pressed={active}
              onClick={() => {
                if (!active) equipMutation.mutate(item.serverId);
              }}
              className={cn(
                "flex items-center gap-2.5 border px-3 py-2 text-left transition-colors disabled:opacity-60",
                active
                  ? "border-ink bg-surface-3 text-ink"
                  : "border-border bg-surface-2 text-ink-secondary hover:border-border-strong hover:bg-surface-3 hover:text-ink",
              )}
            >
              <ServerIcon
                name={item.serverName}
                iconUrl={item.iconUrl}
                className="size-7 shrink-0 bg-surface-1 text-xs text-ink-secondary"
              />
              <span className="min-w-0 flex-1">
                <span className="block truncate text-sm font-medium text-ink">
                  {item.serverName}
                </span>
                <span className="mt-0.5 block">
                  <CommunityTagBadge tag={item.tag} size="sm" interactive={false} />
                </span>
              </span>
              {active && <Check aria-hidden className="size-4 shrink-0 text-ink" />}
            </button>
          );
        })}
      </div>

      {availableTags.length === 0 && (
        <p className="border border-border bg-surface-2 px-3 py-2 text-xs text-ink-muted">
          None of your servers have a Community Tag set up yet. Server owners can create one under
          Server Settings → Community Tag.
        </p>
      )}
    </div>
  );
}