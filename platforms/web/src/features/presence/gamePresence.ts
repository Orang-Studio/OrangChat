import {
  desktop,
  type GamePresenceReport,
  type RichPresence,
  type RichPresenceKind,
} from "../../lib/desktop";
import { socket } from "../../lib/socket";
import { useAuthStore } from "../../stores/auth";

let registered = false;

export function registerGamePresence(): void {
  if (registered) return;
  registered = true;

  const setEnabled = desktop?.setGamePresenceEnabled;
  const onDetected = desktop?.onGameDetected;
  const onRichPresence = desktop?.onRichPresence;
  if (!setEnabled && !onDetected && !onRichPresence) return;

  const pushEnabled = () => setEnabled?.(useAuthStore.getState().user?.gameActivity === true);

  let lastReport: GamePresenceReport = null;
  const lastRich: Record<RichPresenceKind, RichPresence | null> = { music: null, app: null };

  const emit = (report: GamePresenceReport) => {
    const user = useAuthStore.getState().user;
    if (!user || (!user.gameActivity && report !== null)) return;
    socket.emit("activity:game", report);
  };

  const emitRich = (kind: RichPresenceKind, activity: RichPresence | null) => {
    const user = useAuthStore.getState().user;
    if (!user || (!user.gameActivity && activity !== null)) return;
    socket.emit("activity:rpc", { kind, activity });
  };

  onDetected?.((report: GamePresenceReport) => {
    lastReport = report;
    emit(report);
  });

  onRichPresence?.((kind: RichPresenceKind, presence: RichPresence | null) => {
    lastRich[kind] = presence;
    emitRich(kind, presence);
  });

  socket.on("connect", () => {
    if (lastReport) emit(lastReport);
    for (const kind of ["music", "app"] as const) {
      const presence = lastRich[kind];
      if (presence) emitRich(kind, presence);
    }
  });

  useAuthStore.subscribe((state, previous) => {
    if (
      state.user?.gameActivity === previous.user?.gameActivity &&
      !!state.user === !!previous.user
    ) {
      return;
    }
    pushEnabled();
  });
  pushEnabled();
}