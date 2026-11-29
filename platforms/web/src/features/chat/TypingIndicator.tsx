import type { ServerMember } from "@orangchat/shared";
import { useAuthStore } from "../../stores/auth";
import { typingLine, useTypingTexts, useTypingUserIds } from "./typing";

interface TypingIndicatorProps {
  channelId: string;
  members: ServerMember[];
}

export function TypingIndicator({ channelId, members }: TypingIndicatorProps) {
  const selfId = useAuthStore((s) => s.user?.id);
  const userIds = useTypingUserIds(channelId, selfId);
  const texts = useTypingTexts();

  const text = typingLine(
    userIds.map((id) => {
      const member = members.find((m) => m.userId === id);
      return {
        name: member ? (member.nickname ?? member.user.displayName) : "Someone",
        text: texts[id],
      };
    }),
  );

  if (!text) {
    return <div aria-hidden className="h-5" />;
  }

  return (
    <p aria-live="polite" className="h-5 truncate px-4 text-xs text-ink-secondary">
      <span className="font-semibold">{text}</span>
    </p>
  );
}