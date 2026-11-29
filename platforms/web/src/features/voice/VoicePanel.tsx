import { useEffect, useState } from "react";
import {
  Headphones,
  HeadphoneOff,
  Mic,
  MicOff,
  PhoneOff,
  ScreenShare,
  ScreenShareOff,
  Signal,
  Video,
  VideoOff,
} from "lucide-react";
import { cn } from "../../lib/cn";
import { SoundboardPanel } from "../soundboard/SoundboardPanel";
import { callActions, useCallStore } from "./callStore";
import { useVoiceStore, voiceActions } from "./store";

function ActionButton({
  label,
  active,
  onClick,
  children,
}: {
  label: string;
  active?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-pressed={active}
      onClick={onClick}
      className={cn(
        "grid h-9 place-items-center rounded-lg transition-colors",
        active
          ? "bg-surface-4 text-ink"
          : "bg-surface-2/70 text-ink-secondary hover:bg-surface-3 hover:text-ink",
      )}
    >
      {children}
    </button>
  );
}

export function VoicePanel() {
  const session = useVoiceStore((s) => s.session);
  const call = useCallStore((s) => s.current);
  const [ping, setPing] = useState<number | null>(null);
  const live = session?.status === "connected";
  useEffect(() => {
    if (!live) return setPing(null);
    let stop = false;
    const poll = async () => {
      const ms = await (await import("./livekit")).getPingMs();
      if (!stop) setPing(ms);
    };
    void poll();
    const id = setInterval(poll, 3000);
    return () => {
      stop = true;
      clearInterval(id);
    };
  }, [live]);
  if (!session) return null;

  const ringingOut = call?.channelId === session.channelId && call.phase === "outgoing";
  const connected = session.status === "connected" && !ringingOut;
  const label =
    session.status === "error"
      ? "Voice error"
      : ringingOut
        ? "Calling…"
        : session.status === "connected"
          ? "Voice connected"
          : "Connecting…";

  const hangUp = () => {
    if (call?.channelId === session.channelId) void callActions.leave();
    else void voiceActions.leave();
  };

  return (
    <div className="border-t border-border bg-gradient-to-br from-surface-0 to-primary-soft/25 p-2">
      <div className="flex items-center gap-2.5 px-1 py-1">
        <span
          title={live ? (ping === null ? "Ping: measuring…" : `Ping: ${ping} ms`) : undefined}
          className={cn(
            "grid size-9 shrink-0 place-items-center rounded-xl bg-surface-2/70",
            connected && "text-success",
            (session.status === "connecting" || ringingOut) && "animate-pulse text-warning",
            session.status === "error" && "text-danger",
          )}
        >
          <Signal aria-hidden className="size-4" />
        </span>
        <div className="min-w-0 flex-1 leading-tight">
          <p
            className={cn(
              "truncate text-sm font-bold",
              connected ? "text-success" : "text-ink-secondary",
            )}
          >
            {label}
          </p>
          <p className="truncate text-xs text-ink-muted">
            {session.status === "error" ? session.error : session.channelName}
          </p>
        </div>
        <button
          type="button"
          aria-label={call ? "Hang up" : "Disconnect"}
          title={call ? "Hang up" : "Disconnect"}
          onClick={hangUp}
          className="rounded-lg p-2 text-ink-secondary transition-colors hover:bg-danger/15 hover:text-danger"
        >
          <PhoneOff aria-hidden className="size-4" />
        </button>
      </div>
      <div className="mt-1.5 grid auto-cols-fr grid-flow-col gap-1.5">
        <ActionButton
          label={session.muted ? "Unmute" : "Mute"}
          active={session.muted}
          onClick={() => void voiceActions.toggleMute()}
        >
          {session.muted ? (
            <MicOff aria-hidden className="size-4 text-danger" />
          ) : (
            <Mic aria-hidden className="size-4" />
          )}
        </ActionButton>
        <ActionButton
          label={session.deafened ? "Undeafen" : "Deafen"}
          active={session.deafened}
          onClick={() => void voiceActions.toggleDeafen()}
        >
          {session.deafened ? (
            <HeadphoneOff aria-hidden className="size-4 text-danger" />
          ) : (
            <Headphones aria-hidden className="size-4" />
          )}
        </ActionButton>
        <ActionButton
          label={session.video ? "Turn camera off" : "Turn camera on"}
          active={session.video}
          onClick={() => void voiceActions.toggleCamera()}
        >
          {session.video ? (
            <Video aria-hidden className="size-4 text-primary" />
          ) : (
            <VideoOff aria-hidden className="size-4" />
          )}
        </ActionButton>
        <ActionButton
          label={session.screenSharing ? "Stop sharing your screen" : "Share your screen"}
          active={session.screenSharing}
          onClick={() => void voiceActions.toggleScreenShare()}
        >
          {session.screenSharing ? (
            <ScreenShareOff aria-hidden className="size-4 text-primary" />
          ) : (
            <ScreenShare aria-hidden className="size-4" />
          )}
        </ActionButton>
        <SoundboardPanel className="grid h-9 place-items-center rounded-lg bg-surface-2/70 p-0 text-ink-secondary hover:bg-surface-3 hover:text-ink" />
      </div>
    </div>
  );
}