import { useCallback, useEffect, useMemo, useState, type ReactNode } from "react";
import { useSearchParams } from "react-router-dom";
import {
  AtSign,
  Hash,
  Info,
  Loader2,
  Lock,
  Menu,
  MoreVertical,
  Search,
  ShieldAlert,
  TriangleAlert,
  Users,
  type LucideIcon,
} from "lucide-react";
import {
  Permissions,
  hasPermission,
  type Channel,
  type Message,
  type Role,
  type ServerMember,
  type User,
} from "@orangchat/shared";
import {
  resolveMemberRoleIcon,
  resolveMemberRoles,
  type ResolvedRoleIcon,
} from "../../components/RoleIcon";
import { useAuthStore } from "../../stores/auth";
import { panelActions } from "../../stores/panels";
import { cn } from "../../lib/cn";
import { useAppBackground } from "../../lib/appBackground";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "../../components/ui/DropdownMenu";
import { useMyPermissions } from "../servers/queries";
import { useMessages } from "../messages/queries";
import { discardMessage, retryMessage, useFailedMessages } from "./outbox";
import { SearchDialog } from "../search/SearchDialog";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { setActiveChannel } from "../unread/active";
import { markChannelRead } from "../unread/api";
import { unreadActions } from "../../stores/unread";
import { readWatermarkActions, useReadWatermark } from "../../stores/readWatermark";
import { clearConversationNotifications } from "../../lib/notifications";
import { useDocumentTitle } from "../../lib/useDocumentTitle";
import { useE2eeChannel } from "../e2ee/useE2eeChannel";
import { useChannelRoom } from "./socket-actions";
import { MessageList } from "./MessageList";
import { ConnectionBanner } from "./ConnectionBanner";
import { CallDock } from "../voice/CallStage";
import { Tooltip } from "../../components/ui/Tooltip";
import { Composer } from "./Composer";
import { TypingIndicator } from "./TypingIndicator";
import { t } from "../../lib/i18n";

export interface HeaderMenuItem {
  label: string;
  icon: LucideIcon;
  onSelect: () => void;
  danger?: boolean;
  disabled?: boolean;
}

interface ChatViewProps {
  channel: Channel;
  members: ServerMember[];
  roles?: Role[];
  serverOwnerId?: string;
  headerActions?: ReactNode;
  headerMenu?: HeaderMenuItem[];
  headerIcon?: ReactNode;
  headerSubtitle?: ReactNode;
  intro?: ReactNode;
  encryptionBadge?: ReactNode;
  encryptionNotice?: ReactNode;
}

const HEADER_ICON = { dm: AtSign, group_dm: Users } as const;

export function ChatView({
  channel,
  members,
  roles,
  serverOwnerId,
  headerActions,
  headerMenu,
  headerIcon,
  headerSubtitle,
  intro,
  encryptionBadge,
  encryptionNotice,
}: ChatViewProps) {
  const selfId = useAuthStore((s) => s.user?.id);
  const appBackgroundUrl = useAppBackground((s) => s.url);
  const backgroundOpacity = useAppBackground((s) => s.opacity);
  const effectiveBackgroundUrl = channel.backgroundUrl || appBackgroundUrl;
  const hasBackground = Boolean(effectiveBackgroundUrl);
  const [replyTo, setReplyTo] = useState<Message | null>(null);
  const [searchOpen, setSearchOpen] = useState(false);
  const [topicOpen, setTopicOpen] = useState(false);
  const [searchParams, setSearchParams] = useSearchParams();
  const jumpToId = searchParams.get("m");

  useChannelRoom(channel.id, channel.serverId === null);
  const encryption = useE2eeChannel(channel.id, channel.type);

  useEffect(() => {
    setActiveChannel(channel.id);
    unreadActions.clear(channel.id);
    void clearConversationNotifications(channel.id).catch(() => {});
    void markChannelRead(channel.id).catch(() => {});
    return () => setActiveChannel(null);
  }, [channel.id]);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.key.toLowerCase() !== "f") return;
      if (!searchOpen && document.querySelector('[role="dialog"]')) return;
      event.preventDefault();
      setSearchOpen(true);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [searchOpen]);

  const {
    messages,
    pendingMessageIds,
    isLoading,
    isError,
    refetch,
    hasNextPage,
    fetchNextPage,
    isFetchingNextPage,
  } = useMessages(channel.id);
  const failedMessages = useFailedMessages(channel.id);
  const readWatermark = useReadWatermark(channel.id);
  const advanceRead = useCallback(
    (message: Message) => {
      readWatermarkActions.mark(channel.id, message.id, message.createdAt);
    },
    [channel.id],
  );
  const { data: perms } = useMyPermissions(channel.serverId ?? undefined);
  const canManage = perms !== undefined && hasPermission(perms, Permissions.MANAGE_MESSAGES);

  const loadOlder = useCallback(() => {
    if (hasNextPage && !isFetchingNextPage) void fetchNextPage();
  }, [hasNextPage, isFetchingNextPage, fetchNextPage]);

  const mentionNames = useMemo(() => {
    const map: Record<string, string> = {};
    for (const m of members) map[m.userId] = m.nickname ?? m.user.displayName;
    return map;
  }, [members]);

  const mentionUsers = useMemo(() => {
    const map: Record<string, { id: string; name: string }> = {};
    for (const m of members) {
      map[m.user.username.toLowerCase()] = {
        id: m.userId,
        name: m.nickname ?? m.user.displayName,
      };
    }
    return map;
  }, [members]);

  const mentionProfiles = useMemo(() => {
    const map: Record<string, User> = {};
    for (const m of members) map[m.userId] = m.user;
    return map;
  }, [members]);

  const authorRoleIcons = useMemo(() => {
    if (!channel.serverId) return undefined;
    const map: Record<string, ResolvedRoleIcon> = {};
    for (const m of members) {
      const resolved = resolveMemberRoleIcon(m, roles, serverOwnerId);
      if (resolved) map[m.userId] = resolved;
    }
    return map;
  }, [channel.serverId, members, roles, serverOwnerId]);

  const authorRoles = useMemo(() => {
    if (!channel.serverId || !roles?.length) return undefined;
    const map: Record<string, Role[]> = {};
    for (const m of members) {
      const list = resolveMemberRoles(m, roles);
      if (list.length > 0) map[m.userId] = list;
    }
    return map;
  }, [channel.serverId, members, roles]);

  const channelName = channel.name ?? "channel";
  const HeaderIcon = HEADER_ICON[channel.type as keyof typeof HEADER_ICON] ?? Hash;
  const menuItems: HeaderMenuItem[] = [
    { label: "Search messages", icon: Search, onSelect: () => setSearchOpen(true) },
    ...(headerMenu ?? []),
  ];

  useDocumentTitle(channelName);

  return (
    <section className="relative flex min-w-0 flex-1 flex-col overflow-hidden bg-surface-2">
      {effectiveBackgroundUrl && (
        <div
          aria-hidden
          data-oc-chat-background=""
          className="pointer-events-none absolute inset-0 z-0 overflow-hidden"
        >
          <img
            src={effectiveBackgroundUrl}
            alt=""
            className="h-full w-full object-cover"
            style={{ opacity: backgroundOpacity }}
          />
          <div
            className="absolute inset-0"
            style={{
              background:
                "linear-gradient(180deg, color-mix(in srgb, var(--oc-surface-0) 46%, transparent) 0%, color-mix(in srgb, var(--oc-surface-1) 24%, transparent) 48%, color-mix(in srgb, var(--oc-surface-0) 54%, transparent) 100%)",
            }}
          />
        </div>
      )}

      {/* header */}
      <header
        className={cn(
          "relative z-10 flex h-12 shrink-0 items-center gap-2 border-b border-border px-3 md:px-4",
          hasBackground && "bg-surface-2/70 backdrop-blur-md",
        )}
      >
        <button
          type="button"
          onClick={panelActions.openLeft}
          aria-label={t("chatView.openNavigation")}
          className="-ml-1 rounded-lg p-2 text-ink-secondary transition-colors hover:bg-surface-3 hover:text-ink md:hidden"
        >
          <Menu aria-hidden className="size-5" />
        </button>
        {headerIcon ?? <HeaderIcon aria-hidden className="size-5 shrink-0 text-ink-muted" />}
        <div className="min-w-0">
          <h1 className="truncate font-semibold leading-tight">{channelName}</h1>
          {headerSubtitle}
        </div>
        {channel.topic && (
          <>
            <span aria-hidden className="mx-1 hidden h-4 w-px bg-border md:block" />
            <p
              title={channel.topic}
              className="hidden truncate text-sm text-ink-secondary md:block"
            >
              {channel.topic}
            </p>
            <button
              type="button"
              onClick={() => setTopicOpen(true)}
              aria-label={`Channel topic: ${channel.topic}`}
              className="ml-1 rounded-lg p-1.5 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink md:hidden"
            >
              <Info aria-hidden className="size-4" />
            </button>
          </>
        )}
        <div className="ml-auto flex items-center gap-1">
          {encryption.encrypted &&
            (encryptionBadge ?? (
              <Tooltip label={t("chatView.messagesInThisConversationAreEnd")}>
                <span className="flex items-center gap-1 rounded-lg px-2 py-1 text-xs text-ink-muted">
                  <Lock aria-hidden className="size-4" />
                  <span className="hidden sm:inline">{t("chatView.encrypted")}</span>
                </span>
              </Tooltip>
            ))}
          {headerActions}
          {menuItems.length === 1 ? (
            <button
              type="button"
              onClick={() => setSearchOpen(true)}
              aria-label={t("chatView.searchMessages")}
              className="rounded-lg p-2 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink"
            >
              <Search aria-hidden className="size-5" />
            </button>
          ) : (
            <DropdownMenu>
              <DropdownMenuTrigger
                aria-label={t("chatView.more")}
                title={t("chatView.more")}
                className="rounded-lg p-2 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink"
              >
                <MoreVertical aria-hidden className="size-5" />
              </DropdownMenuTrigger>
              <DropdownMenuContent align="end">
                {menuItems.map(({ label, icon: Icon, onSelect, danger, disabled }) => (
                  <DropdownMenuItem
                    key={label}
                    danger={danger}
                    disabled={disabled}
                    onSelect={onSelect}
                  >
                    <Icon aria-hidden className="size-4" />
                    {label}
                  </DropdownMenuItem>
                ))}
              </DropdownMenuContent>
            </DropdownMenu>
          )}
          {channel.serverId && (
            <button
              type="button"
              onClick={() => {
                if (window.matchMedia("(max-width: 1023px)").matches) {
                  panelActions.toggleRight();
                } else {
                  panelActions.toggleDesktopAside();
                }
              }}
              aria-label={t("chatView.toggleMemberList")}
              title={t("chatView.toggleMemberList")}
              className="rounded-lg p-2 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink"
            >
              <Users aria-hidden className="size-5" />
            </button>
          )}
        </div>
      </header>

      <div className="relative z-10">
        <CallDock channelId={channel.id} />

        <ConnectionBanner />
      </div>

      <SearchDialog
        serverId={channel.serverId ?? undefined}
        currentChannelId={channel.id}
        authors={members.map((m) => m.user)}
        open={searchOpen}
        onOpenChange={setSearchOpen}
      />

      <Dialog open={topicOpen} onOpenChange={setTopicOpen}>
        <DialogContent title={t("chatView.channelTopic")}>
          <p className="text-sm leading-relaxed text-ink-secondary">{channel.topic}</p>
        </DialogContent>
      </Dialog>

      {isError && messages.length === 0 ? (
        <div role="alert" className="relative z-10 flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
          <TriangleAlert aria-hidden className="size-6 text-danger" />
          <p className="text-sm text-ink-secondary">
            {t("chatView.couldntLoadMessagesCheckYourConnection")}
          </p>
          <button
            type="button"
            onClick={() => void refetch()}
            className="rounded-md bg-primary px-3 py-1.5 text-sm font-medium text-ink-on-primary transition-colors hover:bg-primary-hover"
          >
            {t("chatView.tryAgain")}
          </button>
        </div>
      ) : isLoading && messages.length === 0 ? (
        <div className="relative z-10 flex flex-1 items-center justify-center">
          <Loader2 aria-hidden className="size-6 animate-spin text-ink-muted" />
        </div>
      ) : (
        <MessageList
          messages={messages}
          channel={channel}
          pendingMessageIds={pendingMessageIds}
          failedMessages={failedMessages}
          onRetryMessage={retryMessage}
          onDiscardMessage={discardMessage}
          readWatermark={readWatermark}
          onReadUpTo={advanceRead}
          channelName={channelName}
          hasBackground={hasBackground}
          hasOlder={!!hasNextPage}
          isLoadingOlder={isFetchingNextPage}
          onLoadOlder={loadOlder}
          selfId={selfId}
          canManage={canManage}
          onReply={setReplyTo}
          replyToId={replyTo?.id}
          mentionNames={mentionNames}
          mentionUsers={mentionUsers}
          mentionProfiles={mentionProfiles}
          authorRoleIcons={authorRoleIcons}
          authorRoles={authorRoles}
          intro={intro}
          jumpToId={jumpToId}
          onJumpHandled={() =>
            setSearchParams(
              (params) => {
                params.delete("m");
                return params;
              },
              { replace: true },
            )
          }
        />
      )}

      <div className="relative z-10">
        {encryptionNotice}

        {encryption.blocker && (
          <div className="mx-4 mb-2 flex items-start gap-2 rounded-lg border border-border bg-surface-2/80 px-3 py-2 backdrop-blur-md">
            <ShieldAlert aria-hidden className="mt-0.5 size-4 shrink-0 text-ink-muted" />
            <p className="text-xs text-ink-secondary">{encryption.blocker}</p>
          </div>
        )}

        <TypingIndicator channelId={channel.id} members={members} />
        <Composer
          channelId={channel.id}
          channelName={channelName}
          isDm={!channel.serverId}
          hasBackground={hasBackground}
          replyTo={replyTo}
          onClearReply={() => setReplyTo(null)}
          members={members}
        />
      </div>
    </section>
  );
}