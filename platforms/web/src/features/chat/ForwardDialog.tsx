import { useMemo, useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { Hash, Loader2, Paperclip, Send, Users } from "lucide-react";
import type { Attachment, Message, SealedAttachmentRef } from "@orangchat/shared";
import { Avatar } from "../../components/Avatar";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { cn } from "../../lib/cn";
import { useAuthStore } from "../../stores/auth";
import { toast } from "../../stores/toasts";
import { conversationName, otherParticipants, useConversations } from "../dms/queries";
import { useServerDetail } from "../servers/queries";
import {
  fetchDecryptedBlob,
  isSealedThumbnail,
  sealedAttachmentsOf,
} from "../e2ee/attachments";
import { isEncrypted, refreshChannelState, useE2eeStore } from "../e2ee/store";
import { uploadAttachment, uploadSealedAttachment } from "./attachments";
import type { OutgoingMessagePayload } from "./outbox";
import { sendMessage } from "./socket-actions";
import { t } from "../../lib/i18n";

interface ForwardDialogProps {
  message: Message;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

async function downloadAttachmentAsFile(attachment: Attachment, fromEncrypted: boolean): Promise<File> {
  const sealedRef = sealedAttachmentsOf(attachment.id);
  if (sealedRef) {
    const blob = await fetchDecryptedBlob(sealedRef, attachment.url);
    return new File([blob], sealedRef.filename || attachment.filename, {
      type: sealedRef.contentType || attachment.contentType || "application/octet-stream",
    });
  }
  if (fromEncrypted) {
    throw new Error("Encrypted attachment cannot be decrypted on this device");
  }
  const token = useAuthStore.getState().accessToken;
  const headers: Record<string, string> = {};
  if (token && attachment.url.startsWith("/api/")) {
    headers.Authorization = `Bearer ${token}`;
  }
  const response = await fetch(attachment.url, { credentials: "include", headers });
  if (!response.ok) {
    throw new Error(`Could not download "${attachment.filename}"`);
  }
  const blob = await response.blob();
  return new File([blob], attachment.filename, {
    type: attachment.contentType || blob.type || "application/octet-stream",
  });
}

async function prepareForwardedAttachments(
  attachments: readonly Attachment[],
  sourceEncrypted: boolean,
  targetChannelId: string,
  targetIsDm: boolean,
): Promise<
  Pick<
    OutgoingMessagePayload,
    "attachmentIds" | "spoilerAttachmentIds" | "optimisticAttachments" | "sealedAttachments"
  >
> {
  const forwardable = attachments.filter((att) => !isSealedThumbnail(att.id));
  if (forwardable.length === 0) return {};

  let targetEncrypted = isEncrypted(targetChannelId);
  if (targetIsDm && !targetEncrypted && !useE2eeStore.getState().channels[targetChannelId]) {
    try {
      const state = await refreshChannelState(targetChannelId);
      targetEncrypted = state.e2ee;
    } catch {
    }
  }

  const attachmentIds: string[] = [];
  const spoilerAttachmentIds: string[] = [];
  const optimisticAttachments: Attachment[] = [];
  const sealedAttachments: SealedAttachmentRef[] = [];

  for (const att of forwardable) {
    const file = await downloadAttachmentAsFile(att, sourceEncrypted);
    if (targetEncrypted) {
      const uploaded = await uploadSealedAttachment(file);
      attachmentIds.push(
        uploaded.attachment.id,
        ...uploaded.supportingAttachments.map((s) => s.id),
      );
      optimisticAttachments.push(uploaded.attachment, ...uploaded.supportingAttachments);
      sealedAttachments.push({
        ...uploaded.ref,
        ...(att.spoiler ? { spoiler: true } : {}),
      });
    } else {
      const uploaded = await uploadAttachment(file);
      attachmentIds.push(uploaded.id);
      if (att.spoiler) spoilerAttachmentIds.push(uploaded.id);
      optimisticAttachments.push({
        ...uploaded,
        ...(att.spoiler ? { spoiler: true } : {}),
      });
    }
  }

  return {
    attachmentIds,
    ...(spoilerAttachmentIds.length > 0 ? { spoilerAttachmentIds } : {}),
    optimisticAttachments,
    ...(sealedAttachments.length > 0 ? { sealedAttachments } : {}),
  };
}

export function ForwardDialog({ message, open, onOpenChange }: ForwardDialogProps) {
  const navigate = useNavigate();
  const { serverId } = useParams();
  const selfId = useAuthStore((s) => s.user?.id);
  const { data: conversations } = useConversations();
  const { data: serverDetail } = useServerDetail(open ? serverId : undefined);
  const [query, setQuery] = useState("");
  const [sendingTo, setSendingTo] = useState<string | null>(null);

  const normalized = query.trim().toLowerCase();
  const forwardableAttachments = useMemo(
    () => message.attachments.filter((att) => !isSealedThumbnail(att.id)),
    [message.attachments],
  );

  const channels = useMemo(
    () =>
      (serverDetail?.channels ?? [])
        .filter((c) => c.type === "text" && c.id !== message.channelId)
        .sort((a, b) => a.position - b.position)
        .filter((c) => !normalized || (c.name ?? "").toLowerCase().includes(normalized)),
    [serverDetail, message.channelId, normalized],
  );

  const dms = useMemo(
    () =>
      (conversations ?? [])
        .filter((c) => c.id !== message.channelId)
        .filter(
          (c) => !normalized || conversationName(c, selfId).toLowerCase().includes(normalized),
        ),
    [conversations, message.channelId, normalized, selfId],
  );

  const forward = async (channelId: string, to: string, targetIsDm: boolean) => {
    setSendingTo(channelId);
    try {
      const attachmentFields = await prepareForwardedAttachments(
        forwardableAttachments,
        Boolean(message.ciphertext),
        channelId,
        targetIsDm,
      );
      await sendMessage({
        channelId,
        content: message.content,
        ...attachmentFields,
      });
      onOpenChange(false);
      navigate(to);
    } catch (error) {
      toast.error(
        error instanceof Error ? `Could not forward message: ${error.message}` : "Could not forward message",
      );
    } finally {
      setSendingTo(null);
    }
  };

  const Row = ({
    channelId,
    to,
    targetIsDm,
    icon,
    label,
  }: {
    channelId: string;
    to: string;
    targetIsDm: boolean;
    icon: React.ReactNode;
    label: string;
  }) => (
    <li>
      <button
        type="button"
        disabled={sendingTo !== null}
        onClick={() => void forward(channelId, to, targetIsDm)}
        className={cn(
          "flex w-full items-center gap-2.5 rounded-lg px-2 py-2 text-left text-sm transition-colors",
          "hover:bg-surface-3 disabled:opacity-50",
        )}
      >
        {icon}
        <span className="min-w-0 flex-1 truncate">{label}</span>
        {sendingTo === channelId ? (
          <Loader2 aria-hidden className="size-4 shrink-0 animate-spin text-ink-muted" />
        ) : (
          <Send aria-hidden className="size-4 shrink-0 text-ink-muted" />
        )}
      </button>
    </li>
  );

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent title={t("forwardDialog.forwardMessage")} className="max-w-md">
        <div className="mt-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-sm text-ink-secondary">
          {message.content ? (
            <p className="line-clamp-3">{message.content}</p>
          ) : (
            <p className="text-ink-muted">(attachment only)</p>
          )}
          {forwardableAttachments.length > 0 && (
            <p className="mt-1 flex items-center gap-1 text-xs text-ink-muted">
              <Paperclip aria-hidden className="size-3.5 shrink-0" />
              {forwardableAttachments.length === 1
                ? forwardableAttachments[0]!.filename
                : `${forwardableAttachments.length} attachments`}
            </p>
          )}
        </div>
        <input
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t("forwardDialog.searchChannelsAndDms")}
          aria-label={t("forwardDialog.searchForwardTargets")}
          className="mt-3 h-10 w-full rounded-lg border border-border bg-surface-1 px-3 text-sm outline-none focus:border-primary"
        />

        <div className="mt-3 max-h-80 overflow-y-auto">
          {channels.length > 0 && (
            <>
              <p className="px-2 pb-1 pt-2 text-xs font-semibold uppercase tracking-wide text-ink-muted">
                {serverDetail?.server.name ?? "This server"}
              </p>
              <ul>
                {channels.map((channel) => (
                  <Row
                    key={channel.id}
                    channelId={channel.id}
                    to={`/servers/${channel.serverId}/channels/${channel.id}`}
                    targetIsDm={false}
                    icon={<Hash aria-hidden className="size-4 shrink-0 text-ink-muted" />}
                    label={channel.name ?? "channel"}
                  />
                ))}
              </ul>
            </>
          )}

          {dms.length > 0 && (
            <>
              <p className="px-2 pb-1 pt-2 text-xs font-semibold uppercase tracking-wide text-ink-muted">
                {t("forwardDialog.directMessages")}
              </p>
              <ul>
                {dms.map((conversation) => {
                  const other = otherParticipants(conversation, selfId)[0];
                  const name = conversationName(conversation, selfId);
                  return (
                    <Row
                      key={conversation.id}
                      channelId={conversation.id}
                      to={`/dms/${conversation.id}`}
                      targetIsDm
                      icon={
                        conversation.type === "group_dm" || !other ? (
                          <Users aria-hidden className="size-4 shrink-0 text-ink-muted" />
                        ) : (
                          <Avatar user={other} className="size-6 shrink-0" />
                        )
                      }
                      label={name}
                    />
                  );
                })}
              </ul>
            </>
          )}

          {channels.length === 0 && dms.length === 0 && (
            <p className="py-8 text-center text-sm text-ink-muted">
              {t("forwardDialog.nowhereToForwardThisToYet")}
            </p>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}