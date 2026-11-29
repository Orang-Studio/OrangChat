import { useMemo, useState } from "react";
import { Link, useMatch, useNavigate } from "react-router-dom";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { Bell, Check, ChevronDown, Hash, LogOut, MicOff, Plus, Settings, Shield, UserPlus, Volume2 } from "lucide-react";
import {
  Permissions,
  hasPermission,
  type Channel,
  type Role,
  type Server,
  type ServerMember,
} from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { useChannelUnread } from "../../stores/unread";
import { Avatar } from "../../components/Avatar";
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
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuTrigger,
} from "../../components/ui/ContextMenu";
import { ChannelPermissionsDialog } from "./ChannelPermissionsDialog";
import { leaveServer } from "../servers/api";
import { serverKeys } from "../servers/queries";
import {
  LEVEL_LABEL,
  serverNotificationActions,
  useServerNotificationPrefs,
  type NotificationLevel,
} from "../servers/notificationPrefs";
import { useMyPermissions } from "../servers/queries";
import { ServerSettingsDialog } from "../servers/ServerSettingsDialog";
import { useVoiceChannels } from "../voice/useVoiceChannels";
import {
  useOtherDeviceIn,
  useVoiceParticipants,
  useVoiceStore,
  voiceActions,
} from "../voice/store";
import { CreateChannelDialog } from "./CreateChannelDialog";
import { toggleCategoryCollapsed, useCollapsedCategories } from "./collapsedCategories";
import { getServerCommunityFields } from "../../components/CommunityTagBadge";
import { InviteDialog } from "./InviteDialog";
import { t } from "../../lib/i18n";
import { UserName } from "../../components/UserName";

interface ChannelSidebarProps {
  server: Server;
  channels: Channel[];
  members: ServerMember[];
  roles: Role[];
  activeChannelId: string | undefined;
}

function TextChannelLink({
  channel,
  active,
  onOpenPermissions,
}: {
  channel: Channel;
  active: boolean;
  onOpenPermissions?: () => void;
}) {
  const { unread, mentionCount } = useChannelUnread(channel.id);
  const showUnread = unread && !active;

  return (
    <div className="group relative flex items-center">
      <Link
        to={`/servers/${channel.serverId}/channels/${channel.id}`}
        aria-current={active ? "page" : undefined}
        className={cn(
          "relative flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-2.5 text-sm font-medium transition-colors md:py-1.5",
          onOpenPermissions && "pr-8",
          active
            ? "bg-primary-soft text-ink"
            : showUnread
              ? "text-ink hover:bg-surface-2"
              : "text-ink-secondary hover:bg-surface-2 hover:text-ink",
        )}
      >
        {showUnread && (
          <span
            aria-hidden
            className="absolute -left-1 top-1/2 h-2 w-1 -translate-y-1/2 rounded-full bg-ink"
          />
        )}
        <Hash
          aria-hidden
          className={cn("size-4 shrink-0", active ? "text-ink" : "text-ink-muted")}
        />
        <span className="truncate">{channel.name}</span>
        {mentionCount > 0 && !active && (
          <span className="ml-auto min-w-[1.25rem] shrink-0 rounded-full bg-danger px-1.5 py-0.5 text-center text-[11px] font-bold leading-none text-white">
            {mentionCount > 99 ? "99+" : mentionCount}
          </span>
        )}
      </Link>
      {onOpenPermissions && (
        <button
          type="button"
          onClick={(e) => {
            e.stopPropagation();
            onOpenPermissions();
          }}
          aria-label={`Permissions for ${channel.name}`}
          title="Channel permissions"
          className="absolute right-1.5 hidden rounded p-1 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink group-hover:flex focus-visible:flex"
        >
          <Shield aria-hidden className="size-3.5" />
        </button>
      )}
    </div>
  );
}

const EMPTY_COLLAPSED: string[] = [];

function ChannelRow({
  channel,
  activeId,
  members,
  canConnect,
  onOpenPermissions,
}: {
  channel: Channel;
  activeId: string | undefined;
  members: ServerMember[];
  canConnect: boolean;
  onOpenPermissions?: (channel: Channel) => void;
}) {
  const openPerms = onOpenPermissions ? () => onOpenPermissions(channel) : undefined;
  const content =
    channel.type === "voice" ? (
      <VoiceChannelRow
        channel={channel}
        members={members}
        canConnect={canConnect}
        onOpenPermissions={openPerms}
      />
    ) : (
      <TextChannelLink
        channel={channel}
        active={channel.id === activeId}
        onOpenPermissions={openPerms}
      />
    );

  if (!openPerms) return content;

  return (
    <ContextMenu>
      <ContextMenuTrigger asChild>
        <div>{content}</div>
      </ContextMenuTrigger>
      <ContextMenuContent>
        <ContextMenuItem onSelect={openPerms}>
          <Shield aria-hidden className="size-4" />
          Permissions
        </ContextMenuItem>
      </ContextMenuContent>
    </ContextMenu>
  );
}

function VoiceChannelRow({
  channel,
  members,
  canConnect,
  onOpenPermissions,
}: {
  channel: Channel;
  members: ServerMember[];
  canConnect: boolean;
  onOpenPermissions?: () => void;
}) {
  const participants = useVoiceParticipants(channel.id);
  const isHere = useVoiceStore((s) => s.session?.channelId === channel.id);
  const otherDevice = useOtherDeviceIn(channel.id);

  const resolve = (userId: string) => members.find((m) => m.userId === userId);

  return (
    <div>
      <div className="group relative flex items-center">
        <button
          type="button"
          disabled={!canConnect}
          onClick={() =>
            otherDevice
              ? voiceActions.disconnectDevice(otherDevice.sessionId)
              : void voiceActions.join(channel)
          }
          title={
            otherDevice
              ? `Connected on another device - click to disconnect it`
              : canConnect
                ? `Join ${channel.name}`
                : "Missing Connect permission"
          }
          className={cn(
            "flex w-full items-center gap-2 rounded-md px-2 py-2.5 text-sm font-medium transition-colors md:py-1.5",
            onOpenPermissions && "pr-8",
            isHere
              ? "bg-primary-soft text-ink"
              : "text-ink-secondary hover:bg-surface-2 hover:text-ink",
            otherDevice && "shadow-[inset_0_0_0_1px_rgba(63,189,110,0.6)]",
            !canConnect && "cursor-not-allowed opacity-60",
          )}
        >
          <Volume2
            aria-hidden
            className={cn(
              "size-4 shrink-0",
              otherDevice ? "text-success" : isHere ? "text-ink" : "text-ink-muted",
            )}
          />
          <span className="truncate">{channel.name}</span>
          {participants.length > 0 && (
            <span className="ml-auto text-xs text-ink-muted">{participants.length}</span>
          )}
        </button>
        {onOpenPermissions && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              onOpenPermissions();
            }}
            aria-label={`Permissions for ${channel.name}`}
            title="Channel permissions"
            className="absolute right-1.5 hidden rounded p-1 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink group-hover:flex focus-visible:flex"
          >
            <Shield aria-hidden className="size-3.5" />
          </button>
        )}
      </div>
      {participants.length > 0 && (
        <ul className="ml-6 space-y-0.5 py-0.5">
          {participants.map((p) => {
            const member = resolve(p.userId);
            const name = member ? (member.nickname ?? member.user.displayName) : "Someone";
            return (
              <li
                key={p.userId}
                className="flex items-center gap-2 rounded-lg px-2 py-1 text-sm text-ink-secondary"
              >
                <Avatar
                  user={member?.user ?? { displayName: name, avatarUrl: null }}
                  className="size-5"
                />
                <UserName
                  user={member?.user}
                  name={name}
                  className="min-w-0 flex-1 truncate"
                />
                {p.screenSharing && (
                  <span
                    title={`${name} is sharing their screen`}
                    className="shrink-0 rounded border border-primary px-1 text-[10px] font-bold uppercase leading-tight text-primary"
                  >
                    {t("channelSidebar.live")}
                  </span>
                )}
                {(p.muted || p.deafened) && (
                  <MicOff aria-hidden className="size-3.5 shrink-0 text-ink-muted" />
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

export function ChannelSidebar({
  server,
  channels,
  members,
  roles,
  activeChannelId: channelId,
}: ChannelSidebarProps) {
  const { data: perms } = useMyPermissions(server.id);
  const collapsedIds = useCollapsedCategories((s) => s.byServer[server.id] ?? EMPTY_COLLAPSED);
  const toggleCategory = (id: string) => toggleCategoryCollapsed(server.id, id);
  const [inviteOpen, setInviteOpen] = useState(false);
  const [createOpen, setCreateOpen] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [leaveOpen, setLeaveOpen] = useState(false);
  const [permChannel, setPermChannel] = useState<Channel | null>(null);
  const prefs = useServerNotificationPrefs(server.id);
  const client = useQueryClient();
  const navigate = useNavigate();
  const active = useMatch("/servers/:serverId/*")?.params.serverId === server.id;
  const leave = useMutation({
    mutationFn: () => leaveServer(server.id),
    onSuccess: () => {
      client.invalidateQueries({ queryKey: serverKeys.list });
      client.removeQueries({ queryKey: serverKeys.detail(server.id) });
      setLeaveOpen(false);
      if (active) navigate("/app");
    },
  });

  const can = (p: bigint) => perms !== undefined && hasPermission(perms, p);
  const canInvite = can(Permissions.MANAGE_INVITES);
  const canManageChannels = can(Permissions.MANAGE_CHANNELS);
  const canManageRoles = can(Permissions.MANAGE_ROLES);
  const canConnect = can(Permissions.CONNECT);
  const showSettings =
    can(Permissions.MANAGE_SERVER) ||
    can(Permissions.MANAGE_ROLES) ||
    can(Permissions.BAN_MEMBERS) ||
    can(Permissions.MANAGE_EXPRESSIONS);

  const { uncategorized, categories } = useMemo(() => {
    const sorted = [...channels].sort((a, b) => a.position - b.position);
    const cats = sorted.filter((c) => c.type === "category");
    const rest = sorted.filter((c) => c.type !== "category");
    return {
      uncategorized: rest.filter(
        (c) => !c.parentCategoryId || !cats.some((cat) => cat.id === c.parentCategoryId),
      ),
      categories: cats.map((category) => ({
        category,
        children: rest.filter((c) => c.parentCategoryId === category.id),
      })),
    };
  }, [channels]);

  const voiceChannelIds = useMemo(
    () => channels.filter((c) => c.type === "voice").map((c) => c.id),
    [channels],
  );
  useVoiceChannels(voiceChannelIds);

  return (
    <div className="flex w-[var(--oc-sidebar-w,15rem)] max-w-[calc(100vw-4.5rem)] shrink-0 flex-col bg-surface-1">
      <DropdownMenu>
        <DropdownMenuTrigger className="flex h-12 items-center justify-between border-b border-border px-4 text-left font-semibold transition-colors hover:bg-surface-2">
          <span className="truncate">{server.name}</span>
          <ChevronDown aria-hidden className="size-4 shrink-0 text-ink-muted" />
        </DropdownMenuTrigger>
        <DropdownMenuContent className="w-52">
          <DropdownMenuItem disabled={!canInvite} onSelect={() => setInviteOpen(true)}>
            <UserPlus aria-hidden className="size-4" />
            {t("channelSidebar.invitePeople")}
          </DropdownMenuItem>
          {canManageChannels && (
            <DropdownMenuItem onSelect={() => setCreateOpen(true)}>
              <Plus aria-hidden className="size-4" />
              {t("channelSidebar.createChannel")}
            </DropdownMenuItem>
          )}
          {showSettings && (
            <DropdownMenuItem onSelect={() => setSettingsOpen(true)}>
              <Settings aria-hidden className="size-4" />
              {t("channelSidebar.serverSettings")}
            </DropdownMenuItem>
          )}
          <DropdownMenuSub>
            <DropdownMenuSubTrigger>
              <Bell aria-hidden className="size-4" />
              {t("serverContextMenu.notificationSettings")}
            </DropdownMenuSubTrigger>
            <DropdownMenuSubContent>
              {(Object.keys(LEVEL_LABEL) as NotificationLevel[]).map((level) => (
                <DropdownMenuItem
                  key={level}
                  onSelect={() => serverNotificationActions.setLevel(server.id, level)}
                >
                  <span className="w-4 shrink-0">
                    {prefs.level === level && <Check aria-hidden className="size-4" />}
                  </span>
                  {LEVEL_LABEL[level]}
                </DropdownMenuItem>
              ))}
            </DropdownMenuSubContent>
          </DropdownMenuSub>
          <DropdownMenuSeparator />
          <DropdownMenuItem danger onSelect={() => setLeaveOpen(true)}>
            <LogOut aria-hidden className="size-4" />
            {t("serverContextMenu.leaveServer")}
          </DropdownMenuItem>
        </DropdownMenuContent>
      </DropdownMenu>

      {/* channels */}
      <nav aria-label={t("channelSidebar.channels")} className="flex-1 space-y-0.5 overflow-y-auto p-2">
        <div className="flex items-center justify-between px-2 pb-1 pt-2">
          <span className="text-xs font-semibold uppercase tracking-wide text-ink-muted">
            {t("channelSidebar.channels")}
          </span>
          {canManageChannels && (
            <button
              type="button"
              onClick={() => setCreateOpen(true)}
              aria-label={t("channelSidebar.createChannel")}
              className="rounded-lg p-2 text-ink-muted transition-colors hover:bg-surface-2 hover:text-ink"
            >
              <Plus aria-hidden className="size-5" />
            </button>
          )}
        </div>

        {uncategorized.map((channel) => (
          <ChannelRow
            key={channel.id}
            channel={channel}
            activeId={channelId}
            members={members}
            canConnect={canConnect}
            onOpenPermissions={canManageRoles ? setPermChannel : undefined}
          />
        ))}

        {categories.map(({ category, children }) => {
          const collapsed = collapsedIds.includes(category.id);
          const categoryHeader = (
            <button
              type="button"
              aria-expanded={!collapsed}
              onClick={() => toggleCategory(category.id)}
              className="flex w-full items-center gap-1 px-2 pb-1 text-xs font-semibold uppercase tracking-wide text-ink-muted transition-colors hover:text-ink"
            >
              <ChevronDown
                aria-hidden
                className={cn("size-3 shrink-0 transition-transform", collapsed && "-rotate-90")}
              />
              <span className="truncate">{category.name}</span>
            </button>
          );
          return (
            <div key={category.id} className="pt-2">
              {canManageRoles ? (
                <ContextMenu>
                  <ContextMenuTrigger asChild>
                    <div>{categoryHeader}</div>
                  </ContextMenuTrigger>
                  <ContextMenuContent>
                    <ContextMenuItem onSelect={() => setPermChannel(category)}>
                      <Shield aria-hidden className="size-4" />
                      Permissions
                    </ContextMenuItem>
                  </ContextMenuContent>
                </ContextMenu>
              ) : (
                categoryHeader
              )}
              {!collapsed && (
                <div className="space-y-0.5">
                  {children.map((channel) => (
                    <ChannelRow
                      key={channel.id}
                      channel={channel}
                      activeId={channelId}
                      members={members}
                      canConnect={canConnect}
                      onOpenPermissions={canManageRoles ? setPermChannel : undefined}
                    />
                  ))}
                  {children.length === 0 && (
                    <p className="px-2 py-1 text-xs text-ink-muted">{t("channelSidebar.empty")}</p>
                  )}
                </div>
              )}
            </div>
          );
        })}

        {channels.length === 0 && (
          <p className="px-2 py-4 text-sm text-ink-muted">{t("channelSidebar.noChannelsYet")}</p>
        )}
      </nav>

      <ConfirmDialog
        open={leaveOpen}
        onOpenChange={setLeaveOpen}
        title={`Leave ${server.name}?`}
        description={t("serverRail.youllNeedANewInviteTo")}
        confirmLabel={t("serverRail.leaveServer")}
        danger
        loading={leave.isPending}
        error={leave.error?.message}
        onConfirm={() => leave.mutate()}
      />
      <InviteDialog
        serverId={server.id}
        vanityCode={getServerCommunityFields(server).vanityCode}
        open={inviteOpen}
        onOpenChange={setInviteOpen}
      />
      <CreateChannelDialog
        serverId={server.id}
        open={createOpen}
        onOpenChange={setCreateOpen}
        categories={categories.map((c) => c.category)}
      />
      <ServerSettingsDialog
        server={server}
        roles={roles}
        open={settingsOpen}
        onOpenChange={setSettingsOpen}
      />
      <ChannelPermissionsDialog
        channel={permChannel}
        roles={roles}
        open={permChannel !== null}
        onOpenChange={(open) => {
          if (!open) setPermChannel(null);
        }}
      />
    </div>
  );
}