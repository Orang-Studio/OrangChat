import type { Server, User } from "@orangchat/shared";
import { Avatar } from "../../components/Avatar";
import { tCount } from "../../lib/i18n";

export function ProfileMutuals({
  friends,
  servers,
}: {
  friends: User[];
  servers: Server[];
}) {
  if (!friends.length && !servers.length) return null;

  const parts: string[] = [];
  if (friends.length) parts.push(tCount("profileCard.mutualFriends", friends.length));
  if (servers.length) parts.push(tCount("profileCard.mutualServers", servers.length));

  return (
    <div className="oc-pf-mutuals flex min-w-0 items-center gap-2 text-xs text-ink-secondary">
      {friends.length > 0 && (
        <span className="flex shrink-0 -space-x-1.5">
          {friends.slice(0, 3).map((friend) => (
            <Avatar
              key={friend.id}
              user={friend}
              className="size-4 ring-1 ring-surface-1"
              imgClassName="oc-pf-mutual-avatar"
            />
          ))}
        </span>
      )}
      <span className="truncate">{parts.join(" · ")}</span>
    </div>
  );
}