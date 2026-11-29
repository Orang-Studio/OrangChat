import { useEffect, useState } from "react";
import { Navigate, Outlet, useMatch, useOutletContext, useParams } from "react-router-dom";
import { Loader2 } from "lucide-react";
import { PanelShell } from "./PanelShell";
import { DmSidebar } from "../features/dms/DmSidebar";
import { GroupMemberList } from "../features/dms/GroupMemberList";
import { useConversations } from "../features/dms/queries";
import { ChannelSidebar } from "../features/channels/ChannelSidebar";
import { MemberList } from "../features/members/MemberList";
import { ChatView } from "../features/chat/ChatView";
import { QuickSwitcherDialog } from "../features/search/QuickSwitcherDialog";
import { useServerDetail } from "../features/servers/queries";
import type { ServerDetail } from "../features/servers/api";
import { t } from "../lib/i18n";
export function MainLayout() {
  const serverMatch = useMatch("/servers/:serverId/*");
  const serverId = serverMatch?.params.serverId;
  const channelId = useMatch("/servers/:serverId/channels/:channelId")?.params.channelId;
  const dmChannelId = useMatch("/dms/:channelId")?.params.channelId;
  const { data: conversations } = useConversations();
  const activeGroupDm = dmChannelId
    ? conversations?.find((c) => c.id === dmChannelId && c.type === "group_dm")
    : undefined;
  const { data: detail, isLoading, error } = useServerDetail(serverId);
  const [quickSwitcherOpen, setQuickSwitcherOpen] = useState(false);

  useEffect(() => {
    const onKeyDown = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
      if (event.key.toLowerCase() !== "k") return;
      event.preventDefault();
      setQuickSwitcherOpen((open) => !open);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const switcher = (
    <QuickSwitcherDialog open={quickSwitcherOpen} onOpenChange={setQuickSwitcherOpen} />
  );

  if (!serverId) {
    return (
      <>
        <PanelShell
          sidebar={<DmSidebar />}
          aside={activeGroupDm ? <GroupMemberList conversation={activeGroupDm} /> : undefined}
        >
          <Outlet />
        </PanelShell>
        {switcher}
      </>
    );
  }

  if (isLoading) {
    return (
      <>
        <PanelShell sidebar={<div className="w-[var(--oc-sidebar-w,15rem)] max-w-[calc(100vw-4.5rem)] shrink-0 bg-surface-1" />}>
          <div className="flex flex-1 items-center justify-center bg-surface-2">
            <Loader2 aria-hidden className="size-6 animate-spin text-ink-muted" />
          </div>
        </PanelShell>
        {switcher}
      </>
    );
  }

  if (!detail) {
    return (
      <>
        <PanelShell sidebar={<div className="w-[var(--oc-sidebar-w,15rem)] max-w-[calc(100vw-4.5rem)] shrink-0 bg-surface-1" />}>
          <div className="flex flex-1 flex-col items-center justify-center gap-2 bg-surface-2 p-6 text-center">
            <p className="font-semibold">{t("serverView.couldntLoadThisServer")}</p>
            <p className="text-sm text-ink-secondary">
              {error instanceof Error ? error.message : "It may have been deleted."}
            </p>
          </div>
        </PanelShell>
        {switcher}
      </>
    );
  }

  return (
    <>
      <PanelShell
        sidebar={
          <ChannelSidebar
            server={detail.server}
            channels={detail.channels}
            members={detail.members}
            roles={detail.roles}
            activeChannelId={channelId}
          />
        }
        aside={
          <MemberList server={detail.server} roles={detail.roles} members={detail.members} />
        }
      >
        <Outlet context={detail} />
      </PanelShell>
      {switcher}
    </>
  );
}

export function ServerChannelContent() {
  const detail = useOutletContext<ServerDetail>();
  const { serverId, channelId } = useParams();
  const textChannels = detail.channels
    .filter((c) => c.type === "text")
    .sort((a, b) => a.position - b.position);
  const channel = channelId ? detail.channels.find((c) => c.id === channelId) : undefined;

  if (!channel && textChannels.length > 0) {
    return <Navigate to={`/servers/${serverId}/channels/${textChannels[0]!.id}`} replace />;
  }

  return channel ? (
    <ChatView
      key={channel.id}
      channel={channel}
      members={detail.members}
      roles={detail.roles}
      serverOwnerId={detail.server.ownerId}
    />
  ) : (
    <div className="flex flex-1 items-center justify-center bg-surface-2 p-6 text-center text-sm text-ink-secondary">
      {t("serverView.noTextChannelsYetCreateOne")}
    </div>
  );
}