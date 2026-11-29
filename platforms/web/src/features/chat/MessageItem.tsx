import { memo, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import * as Popover from "@radix-ui/react-popover";
import { EyeOff, Pencil, Pin, Reply, Trash2, TriangleAlert } from "lucide-react";
import type { Message, Role, User } from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { isUnreadable } from "../e2ee/decrypt";
import { ContextMenu, ContextMenuTrigger } from "../../components/ui/ContextMenu";
import { setMessagePinned } from "../messages/api";
import { formatFullTime, formatMessageClockTime, formatMessageTime } from "../../lib/time";
import { Avatar } from "../../components/Avatar";
import { RichText, mentionsViewer } from "../../lib/markdown";
import { useAuthStore } from "../../stores/auth";
import { useEmojiMap, withMessageEmojis } from "../emojis/queries";
import { ProfileDialog } from "../profile/ProfileDialog";
import { ProfilePopover } from "../profile/ProfilePopover";
import { useBlockedIds } from "../blocks/queries";
import { isDirectMediaMessage, LinkEmbeds } from "./LinkEmbeds";
import { OrangMateCard } from "./OrangMateCard";
import { MessageAttachments } from "./MessageAttachments";
import {
  ReactionEmoji,
  ReactionPicker,
  ReactionPopoverContent,
  ReactionStrip,
  reactionValue,
  reactWith,
  useReactionQuickPicks,
} from "./Reactions";
import { deleteMessage, editMessage } from "./socket-actions";
import { MessageContextMenu } from "./MessageContextMenu";
import { ForwardDialog } from "./ForwardDialog";
import { ReportMessageDialog } from "./ReportMessageDialog";
import { BotTag } from "../../components/BotTag";
import { CommunityTagBadge, getCommunityTag } from "../../components/CommunityTagBadge";
import { RoleIcon, type ResolvedRoleIcon } from "../../components/RoleIcon";
import { t } from "../../lib/i18n";
import { UserName } from "../../components/UserName";

export interface MessageItemProps {
  message: Message;
  pending?: boolean;
  failed?: boolean;
  failure?: string;
  onRetry?: (localId: string) => void;
  onDiscard?: (localId: string) => void;
  compact: boolean;
  groupEnd?: boolean;
  hasBackground?: boolean;
  replyTo?: Message;
  isOwn: boolean;
  canManage: boolean;
  onReply: (message: Message) => void;
  onJumpTo?: (messageId: string) => void;
  flash?: boolean;
  replying?: boolean;
  mentionNames?: Record<string, string>;
  mentionUsers?: Record<string, { id: string; name: string }>;
  selfId?: string;
  mentionProfiles?: Record<string, User>;
  authorRoleIcon?: ResolvedRoleIcon;
  authorRoles?: Role[];
  mentionRoles?: Record<string, Role[]>;
}

function EditForm({ message, onDone }: { message: Message; onDone: () => void }) {
  const [draft, setDraft] = useState(message.content);
  const [error, setError] = useState<string | null>(null);
  const [saving, setSaving] = useState(false);
  const editor = useRef<HTMLTextAreaElement>(null);

  useEffect(() => {
    setDraft(message.content);
  }, [message.content]);

  useLayoutEffect(() => {
    const field = editor.current;
    if (!field) return;
    field.focus();
    field.setSelectionRange(field.value.length, field.value.length);
  }, []);

  const mayBeEmpty = message.attachments.length > 0;

  const save = async () => {
    if (saving) return;
    const content = draft.trim();
    if (content === message.content || (!content && !mayBeEmpty)) return onDone();
    setSaving(true);
    setError(null);
    try {
      await editMessage(message, content);
      onDone();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Edit failed");
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="mt-0.5">
      <textarea
        ref={editor}
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
        disabled={saving}
        onKeyDown={(e) => {
          if (e.key === "Enter" && !e.shiftKey) {
            e.preventDefault();
            void save();
          }
          if (e.key === "Escape" && !saving) onDone();
        }}
        rows={Math.min(6, draft.split("\n").length)}
        autoFocus
        className="w-full resize-none rounded-lg border border-border bg-surface-1 px-3 py-2 text-base md:text-sm"
      />
      <div className="mt-1 flex items-center justify-between gap-2 text-xs text-ink-muted">
        <span>
          {t("messageItem.enterToSaveEscToCancel")}
          {error && <span className="ml-2 text-danger">{error}</span>}
        </span>
        <span className="flex shrink-0 gap-1">
          <button
            type="button"
            disabled={saving}
            onClick={onDone}
            className="rounded-md px-2 py-1 text-ink-secondary transition-colors hover:bg-surface-3 hover:text-ink disabled:opacity-50"
          >
            {t("common.cancel")}
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={() => void save()}
            className="rounded-md bg-primary px-2 py-1 font-medium text-ink-on-primary transition-colors hover:bg-primary-hover disabled:opacity-50"
          >
            {saving ? "Saving..." : "Save"}
          </button>
        </span>
      </div>
    </div>
  );
}

function MessageItemImpl({
  message,
  pending = false,
  failed = false,
  failure,
  onRetry,
  onDiscard,
  compact,
  groupEnd = true,
  hasBackground = false,
  replyTo,
  isOwn,
  canManage,
  onReply,
  onJumpTo,
  flash = false,
  replying = false,
  mentionNames,
  mentionUsers,
  selfId,
  mentionProfiles,
  authorRoleIcon,
  authorRoles,
  mentionRoles,
}: MessageItemProps) {
  const [editing, setEditing] = useState(false);
  const [touchActions, setTouchActions] = useState(false);
  const [profileUser, setProfileUser] = useState<User | null>(null);
  const [forwardOpen, setForwardOpen] = useState(false);
  const [reportOpen, setReportOpen] = useState(false);
  const [pickerOpen, setPickerOpen] = useState(false);
  const [revealed, setRevealed] = useState(false);
  const blockedIds = useBlockedIds();
  const hoverPicks = useReactionQuickPicks(3);
  const usableEmojis = useEmojiMap();
  const emojis = useMemo(
    () => withMessageEmojis(usableEmojis, message.emojis),
    [usableEmojis, message.emojis],
  );
  const selfUsername = useAuthStore((s) => s.user?.username);
  const pinged = !isOwn && !pending && mentionsViewer(message.content, selfId, selfUsername);

  const onTap = (e: React.MouseEvent) => {
    if (!window.matchMedia("(pointer: coarse)").matches) return;
    if ((e.target as HTMLElement).closest("button, a, textarea")) return;
    setTouchActions((v) => !v);
  };

  const blocked = !isOwn && blockedIds.has(message.author.id);
  if (blocked && !revealed) {
    return (
      <div className="oc-message-blocked px-4 py-0.5">
        <button
          type="button"
          onClick={() => setRevealed(true)}
          className="flex w-full items-center gap-2 rounded-lg border border-border bg-surface-2/60 px-3 py-1.5 text-left text-xs text-ink-muted transition-colors hover:bg-surface-2 hover:text-ink"
        >
          <EyeOff aria-hidden className="size-3.5 shrink-0" />
          <span className="truncate">{t("messageItem.blockedMessage")}</span>
          <span className="ml-auto shrink-0 font-medium">{t("messageItem.showBlocked")}</span>
        </button>
      </div>
    );
  }

  return (
    <>
      <Popover.Root open={pickerOpen} onOpenChange={setPickerOpen}>
      <ContextMenu>
        <ContextMenuTrigger asChild disabled={pending || failed}>
          <Popover.Anchor asChild>
          <div
            data-message-id={message.id}
            onClick={pending || failed ? undefined : onTap}
            aria-label={
              pending ? "Sending message" : failed ? "Message failed to send" : undefined
            }
            className={cn(
              "oc-message group relative bg-transparent px-4",
              hasBackground ? "hover:bg-white/[0.04]" : "hover:bg-surface-3/40",
              compact ? "pt-0" : "pt-0.5",
              groupEnd ? "pb-0.5" : "pb-0",
              !compact && "oc-message-lead mt-3",
              touchActions && (hasBackground ? "bg-white/[0.04]" : "bg-surface-3/40"),
              pending && "pointer-events-none opacity-50",
              failed && "bg-danger/5",
              pinged && "oc-message-pinged border-l-2 border-primary bg-primary/[0.06] hover:bg-primary/10",
              replying && "oc-message-replying bg-primary/[0.08] hover:bg-primary/10",
              flash && "bg-primary/15 hover:bg-primary/15",
            )}
          >
            {message.pinned && (
              <p className="mb-0.5 flex items-center gap-1.5 pl-12 text-xs text-ink-muted">
                <Pin aria-hidden className="size-3.5" />
                {t("messageItem.pinned")}
              </p>
            )}

            {message.replyToId && (
              <button
                type="button"
                onClick={() => onJumpTo?.(message.replyToId!)}
                title={t("messageItem.jumpToTheRepliedMessage")}
                className="mb-0.5 flex w-full items-center gap-1.5 pl-12 pr-2 text-left text-xs text-ink-muted transition-colors hover:text-ink"
              >
                <Reply aria-hidden className="size-3.5 shrink-0 -scale-x-100" />
                {replyTo ? (
                  <>
                    <UserName
                      user={replyTo.author}
                      className="shrink-0 font-medium text-ink-secondary"
                    />
                    <span className="truncate">{replyTo.content}</span>
                  </>
                ) : (
                  <span className="italic">{t("messageItem.originalMessage")}</span>
                )}
              </button>
            )}

            <div className="flex items-start gap-3">
              {compact ? (
                <span className="w-9 shrink-0 pt-1 text-right text-[10px] leading-5 text-ink-muted opacity-0 group-hover:opacity-100">
                  {formatMessageClockTime(message.createdAt)}
                </span>
              ) : (
                <ProfilePopover user={message.author} serverRoles={authorRoles}>
                  <button
                    type="button"
                    aria-label={`View ${message.author.displayName}'s profile`}
                    className="mt-0.5 shrink-0"
                  >
                    <Avatar user={message.author} />
                  </button>
                </ProfilePopover>
              )}

              <div className="min-w-0 flex-1">
                {!compact && (
                  <p className="flex flex-wrap items-center gap-1.5">
                    <ProfilePopover user={message.author} serverRoles={authorRoles}>
                      <button type="button" className="font-semibold hover:underline">
                        <UserName user={message.author} />
                      </button>
                    </ProfilePopover>
                    {authorRoleIcon && (
                      <RoleIcon
                        icon={authorRoleIcon.icon}
                        color={authorRoleIcon.color}
                        title={authorRoleIcon.title}
                        className="size-3.5"
                      />
                    )}
                    <CommunityTagBadge tag={getCommunityTag(message.author)} size="sm" />
                    {message.author.bot ? <BotTag /> : null}
                    <time
                      dateTime={message.createdAt}
                      title={formatFullTime(message.createdAt)}
                      className="text-xs text-ink-muted"
                    >
                      {formatMessageTime(message.createdAt)}
                    </time>
                  </p>
                )}

                {editing ? (
                  <EditForm message={message} onDone={() => setEditing(false)} />
                ) : (
                  <div
                    className={cn(
                      "break-words text-sm leading-relaxed",
                      (failed || isUnreadable(message)) && "text-danger",
                    )}
                  >
                    {!isDirectMediaMessage(message.content) && (
                      <RichText
                        content={message.content}
                        mentions={mentionNames}
                         mentionUsers={mentionUsers}
                         selfId={selfId}
                         emojis={emojis}
                         onMentionClick={(userId) => {
                           const user = mentionProfiles?.[userId];
                           if (user) setProfileUser(user);
                         }}
                      />
                    )}
                    {message.editedAt && (
                      <span
                        title={formatFullTime(message.editedAt)}
                        className="ml-1.5 text-[10px] text-ink-muted"
                      >
                        {t("messageItem.edited")}
                      </span>
                    )}
                  </div>
                )}

                {!editing && (
                  <MessageAttachments
                    attachments={message.attachments}
                    context={{
                      message,
                      mentions: mentionNames,
                      mentionUsers,
                      selfId,
                    }}
                  />
                )}

                {!editing && <LinkEmbeds content={message.content} />}
                {!editing && <OrangMateCard content={message.content} />}

                {failed && (
                  <div className="mt-1 flex flex-wrap items-center gap-x-2 gap-y-1 text-xs">
                    <span className="flex min-w-0 items-center gap-1.5 font-medium text-danger">
                      <TriangleAlert aria-hidden className="size-3.5 shrink-0" />
                      <span className="truncate">{failure ?? "Failed to send"}</span>
                    </span>
                    <button
                      type="button"
                      onClick={() => onRetry?.(message.id)}
                      className="font-semibold text-primary transition-colors hover:text-primary-hover"
                    >
                      {t("common.retry")}
                    </button>
                    <button
                      type="button"
                      onClick={() => onDiscard?.(message.id)}
                      className="font-semibold text-danger transition-colors hover:text-danger/80"
                    >
                      {t("common.delete")}
                    </button>
                  </div>
                )}

                <ReactionStrip message={message} className="mt-1" />
              </div>
            </div>

            {!editing && !pending && !failed && (
              <div
                className={cn(
                  "absolute -top-3 right-4 hidden items-center gap-0.5 rounded-lg border border-border p-0.5 shadow group-hover:flex",
                  hasBackground ? "bg-surface-2/80 backdrop-blur-md" : "bg-surface-2",
                  touchActions && "flex",
                )}
              >
                {hoverPicks.map((pick) => {
                  const value = reactionValue(pick);
                  return (
                    <button
                      key={value}
                      type="button"
                      title={pick.custom ? `:${pick.custom.name}:` : pick.insert}
                      onClick={() => reactWith(message, pick)}
                      className="hidden rounded p-1 text-base leading-none transition-colors hover:bg-surface-3 md:block"
                    >
                      <ReactionEmoji emoji={value} emojis={emojis} />
                    </button>
                  );
                })}
                <ReactionPicker message={message} />
                <button
                  type="button"
                  aria-label={t("messageItem.reply")}
                  onClick={() => onReply(message)}
                  className="rounded p-1.5 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink md:p-1"
                >
                  <Reply aria-hidden className="size-4" />
                </button>
                {isOwn && (
                  <button
                    type="button"
                    aria-label={t("messageItem.editMessage")}
                    onClick={() => setEditing(true)}
                    className="rounded p-1.5 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink md:p-1"
                  >
                    <Pencil aria-hidden className="size-4" />
                  </button>
                )}
                {(isOwn || canManage) && (
                  <button
                    type="button"
                    aria-label={t("messageItem.deleteMessage")}
                    onClick={() =>
                      void deleteMessage({
                        channelId: message.channelId,
                        messageId: message.id,
                      })
                    }
                    className="rounded p-1.5 text-ink-muted transition-colors hover:bg-surface-3 hover:text-danger md:p-1"
                  >
                    <Trash2 aria-hidden className="size-4" />
                  </button>
                )}
              </div>
            )}

            {profileUser && (
              <ProfileDialog
                user={profileUser}
                serverRoles={mentionRoles?.[profileUser.id]}
                open
                onOpenChange={(open) => {
                  if (!open) setProfileUser(null);
                }}
              />
            )}
          </div>
          </Popover.Anchor>
        </ContextMenuTrigger>
        {!pending && !failed && (
          <MessageContextMenu
            message={message}
            isOwn={isOwn}
            canManage={canManage}
            onReply={() => onReply(message)}
            onEdit={() => setEditing(true)}
            onForward={() => setForwardOpen(true)}
            onReport={() => setReportOpen(true)}
            onTogglePin={() =>
              void setMessagePinned(message.channelId, message.id, !message.pinned).catch(() => {})
            }
            onOpenReactionPicker={() => window.setTimeout(() => setPickerOpen(true), 0)}
          />
        )}
      </ContextMenu>
      {pickerOpen && (
        <ReactionPopoverContent message={message} onDone={() => setPickerOpen(false)} />
      )}
      </Popover.Root>

      {forwardOpen && (
        <ForwardDialog message={message} open={forwardOpen} onOpenChange={setForwardOpen} />
      )}
      {reportOpen && (
        <ReportMessageDialog message={message} open={reportOpen} onOpenChange={setReportOpen} />
      )}
    </>
  );
}

export const MessageItem = memo(MessageItemImpl);