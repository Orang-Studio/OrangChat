import { useEffect } from "react";
import { Outlet, useNavigate } from "react-router-dom";
import { TooltipProvider } from "../components/ui/Tooltip";
import { useCustomCss } from "../lib/customCss";
import { useAppIcon } from "../lib/appIcon";
import { getUnreads } from "../features/unread/api";
import { loadStrictOverrides } from "../features/e2ee/strict";
import { unreadActions } from "../stores/unread";
import { loadMessagePreviews, restorePushNotifications, setNotificationNavigator, } from "../lib/notifications";
import { takePendingInvite } from "../features/servers/invite-url";
import { CallStage } from "../features/voice/CallStage";
import { CallErrorToast } from "../features/voice/CallErrorToast";
import { IncomingCallDialog } from "../features/voice/IncomingCallDialog";
import { getActiveChannel } from "../features/unread/active";
import { WhatsNewDialog } from "../features/updates/WhatsNewDialog";
import { UpdateGate } from "../features/updates/UpdateGate";
import { SecurityAlertOverlay } from "../features/e2ee/SecurityAlertOverlay";

export function AppShell() {
  useCustomCss();
  useAppIcon();
  const navigate = useNavigate();

  useEffect(() => {
    setNotificationNavigator((href) => navigate(href));
  }, [navigate]);

  useEffect(() => {
    getUnreads()
      .then((items) => {
        const active = getActiveChannel();
        unreadActions.hydrate(items.filter((item) => item.channelId !== active));
      })
      .catch(() => {});
    void restorePushNotifications().catch(() => {});
    void loadMessagePreviews();
    void loadStrictOverrides();
  }, []);

  useEffect(() => {
    const code = takePendingInvite();
    if (code) navigate(`/invite/${code}`, { replace: true });
  }, [navigate]);

  return (
    <TooltipProvider>
      <div className="flex h-[var(--oc-vvh,100dvh)] overflow-hidden pb-[env(safe-area-inset-bottom)] pt-[env(safe-area-inset-top)]">
        <Outlet />
      </div>
      <IncomingCallDialog />
      <CallStage />
      <CallErrorToast />
      <WhatsNewDialog />
      <UpdateGate />
      <SecurityAlertOverlay />
    </TooltipProvider>
  );
}