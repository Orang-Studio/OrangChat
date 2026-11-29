import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  ChevronDown,
  ChevronUp,
  Headphones,
  HeadphoneOff,
  Maximize2,
  Mic,
  MicOff,
  Minimize2,
  PhoneOff,
  ScreenShare,
  ScreenShareOff,
  Video,
  VideoOff,
  type LucideIcon,
} from "lucide-react";
import type { User } from "@orangchat/shared";
import { Avatar } from "../../components/Avatar";
import { cn } from "../../lib/cn";
import { useAuthStore } from "../../stores/auth";
import { SoundboardPanel } from "../soundboard/SoundboardPanel";
import { conversationName, useConversations } from "../dms/queries";
import { callActions, useCallStore } from "./callStore";
import { dockActions, useDockStore } from "./dock";
import type { VideoTile } from "./livekit";
import { useVoiceStore, voiceActions } from "./store";
import { t } from "../../lib/i18n";
import { UserName } from "../../components/UserName";

function VideoSurface({ tile, contain = false }: { tile: VideoTile; contain?: boolean }) {
  const ref = useRef<HTMLVideoElement>(null);
  const screen = tile.source === "screen";

  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    tile.attach(el);
    return () => tile.detach(el);
  }, [tile]);

  return (
    <video
      ref={ref}
      autoPlay
      playsInline
      muted={tile.isLocal}
      className={cn(
        "size-full",
        contain || screen ? "object-contain" : "object-cover",
        tile.isLocal && !screen && "-scale-x-100",
      )}
    />
  );
}

function FocusedVideo({ tile, onClose }: { tile: VideoTile; onClose: () => void }) {
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

  return (
    <div className="fixed inset-0 z-50 flex flex-col bg-black">
      <button
        type="button"
        onClick={onClose}
        aria-label={t("callStage.closeFullScreen")}
        className="absolute inset-0 cursor-zoom-out"
      />
      <VideoSurface tile={tile} contain />
      <span className="pointer-events-none absolute bottom-6 left-1/2 -translate-x-1/2 rounded-full bg-black/70 px-3 py-1 text-sm text-white">
        {tile.source === "screen" ? screenLabel(tile) : tile.name}
      </span>
    </div>
  );
}

const keyOf = (tile: VideoTile) =>
  `${tile.identity}:${tile.isLocal ? "self" : "remote"}:${tile.source}`;

const screenLabel = (tile: VideoTile) =>
  tile.isLocal ? t("callStage.yourScreen") : t("callStage.nameSScreen", { name: tile.name });

function ScreenCard({ tile, onExpand }: { tile: VideoTile; onExpand: () => void }) {
  return (
    <div className="relative h-full min-h-0 overflow-hidden rounded-xl border border-primary/60 bg-black">
      <VideoSurface tile={tile} />
      <button
        type="button"
        onClick={onExpand}
        aria-label={`Expand ${screenLabel(tile)}`}
        title={`Expand ${screenLabel(tile)}`}
        className="absolute inset-0 z-10 cursor-zoom-in"
      />
      <span className="pointer-events-none absolute inset-x-0 bottom-0 flex items-center gap-1.5 bg-gradient-to-t from-black/80 to-transparent p-3 pt-10 font-semibold text-white">
        <ScreenShare aria-hidden className="size-4 shrink-0 text-primary" />
        <span className="truncate">{screenLabel(tile)}</span>
      </span>
    </div>
  );
}

function VoiceBadge({ icon: Icon, label }: { icon: LucideIcon; label: string }) {
  return (
    <span
      title={label}
      className="grid size-6 place-items-center rounded-full bg-black/60 text-danger"
    >
      <Icon aria-label={label} className="size-3.5" />
    </span>
  );
}

type CallStatus = "connected" | "ringing" | "waiting";

function ParticipantCard({
  user,
  tile,
  status,
  speaking,
  muted,
  deafened,
  onExpand,
}: {
  user: User;
  tile?: VideoTile;
  status: CallStatus;
  speaking: boolean;
  muted: boolean;
  deafened: boolean;
  onExpand?: () => void;
}) {
  const pending = status !== "connected";

  return (
    <div
      className={cn(
        "relative flex h-full min-h-0 items-center justify-center overflow-hidden rounded-xl border bg-surface-2 transition-shadow",
        speaking
          ? "border-success shadow-[0_0_28px_rgba(63,189,110,0.5)]"
          : "border-border",
      )}
    >
      <div
        className={cn(
          "grid size-full place-items-center transition-all duration-300",
          pending && "grayscale",
        )}
      >
        {tile ? (
          <VideoSurface tile={tile} />
        ) : (
          <Avatar user={user} status={user.status} className="size-24" />
        )}
      </div>
      {tile && onExpand && (
        <button
          type="button"
          onClick={onExpand}
          aria-label={`Expand ${user.displayName}'s camera`}
          title={`Expand ${user.displayName}'s camera`}
          className="absolute inset-0 z-10 cursor-zoom-in"
        />
      )}
      {pending && (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-0 bg-black/55 transition-opacity duration-300"
        />
      )}
      {(muted || deafened) && (
        <div className="absolute right-2 top-2 flex gap-1.5">
          {muted && <VoiceBadge icon={MicOff} label={t("callStage.muted")} />}
          {deafened && <VoiceBadge icon={HeadphoneOff} label={t("callStage.deafened")} />}
        </div>
      )}
      <div className="absolute inset-x-0 bottom-0 flex items-end justify-between bg-gradient-to-t from-black/80 to-transparent p-3 pt-10">
        <UserName user={user} className="font-semibold text-white" />
        <span
          className={cn(
            "rounded-full bg-black/60 px-2 py-1 text-xs",
            status === "connected" && "text-success",
            status === "ringing" && "animate-pulse text-warning",
            status === "waiting" && "text-white/60",
          )}
        >
          {speaking
            ? t("callStage.speaking")
            : status === "connected"
              ? t("callStage.inCall")
              : status === "ringing"
                ? t("callStage.ringingStatus")
                : t("callStage.notInCall")}
        </span>
      </div>
    </div>
  );
}

function StageAvatar({
  user,
  status,
  speaking,
  muted,
  deafened,
  size = "lg",
}: {
  user: User;
  status: CallStatus;
  speaking: boolean;
  muted: boolean;
  deafened: boolean;
  size?: "sm" | "lg";
}) {
  const pending = status !== "connected";

  return (
    <div className="flex min-w-0 flex-col items-center gap-1.5">
      <span className="relative inline-block">
        <Avatar
          user={user}
          className={cn(
            "transition-all duration-200",
            size === "lg" ? "size-16" : "size-11",
            speaking && "ring-[3px] ring-success ring-offset-2 ring-offset-black/60",
            pending && "grayscale opacity-60",
            status === "ringing" && "animate-pulse",
          )}
        />
        {(muted || deafened) && (
          <span
            title={deafened ? t("callStage.deafened") : t("callStage.muted")}
            className={cn(
              "absolute -bottom-0.5 -right-0.5 grid place-items-center rounded-full bg-surface-0 text-danger ring-2 ring-black/60",
              size === "lg" ? "size-5" : "size-4",
            )}
          >
            {deafened ? (
              <HeadphoneOff aria-label={t("callStage.deafened")} className="size-3" />
            ) : (
              <MicOff aria-label={t("callStage.muted")} className="size-3" />
            )}
          </span>
        )}
      </span>
    </div>
  );
}

function PillButton({
  label,
  active,
  danger,
  onClick,
  children,
}: {
  label: string;
  active?: boolean;
  danger?: boolean;
  onClick: () => void;
  children: React.ReactNode;
}) {
  return (
    <button
      type="button"
      aria-label={label}
      title={label}
      aria-pressed={danger ? undefined : active}
      onClick={onClick}
      className={cn(
        "grid size-9 shrink-0 place-items-center rounded-xl transition-colors",
        danger
          ? "bg-danger text-white hover:opacity-90"
          : active
            ? "bg-white text-black hover:bg-white/90"
            : "text-white hover:bg-white/15",
      )}
    >
      {children}
    </button>
  );
}

function CallControls({
  muted,
  deafened,
  video,
  screenSharing,
  onHangUp,
  className,
}: {
  muted: boolean;
  deafened: boolean;
  video: boolean;
  screenSharing: boolean;
  onHangUp: () => void;
  className?: string;
}) {
  const group = "flex items-center gap-1 rounded-2xl bg-surface-0/80 p-1 backdrop-blur";

  return (
    <div className={cn("flex flex-wrap items-center justify-center gap-2", className)}>
      <div className={group}>
        <PillButton
          label={muted ? t("callStage.unmute") : t("callStage.mute")}
          active={muted}
          onClick={() => void voiceActions.toggleMute()}
        >
          {muted ? <MicOff className="size-4" /> : <Mic className="size-4" />}
        </PillButton>
        <PillButton
          label={deafened ? t("callStage.undeafen") : t("callStage.deafen")}
          active={deafened}
          onClick={() => void voiceActions.toggleDeafen()}
        >
          {deafened ? <HeadphoneOff className="size-4" /> : <Headphones className="size-4" />}
        </PillButton>
      </div>
      <div className={group}>
        <PillButton
          label={video ? t("callStage.turnCameraOff") : t("callStage.turnCameraOn")}
          active={video}
          onClick={() => void voiceActions.toggleCamera()}
        >
          {video ? <Video className="size-4" /> : <VideoOff className="size-4" />}
        </PillButton>
        <PillButton
          label={
            screenSharing
              ? t("callStage.stopSharingYourScreen")
              : t("callStage.shareYourScreen")
          }
          active={screenSharing}
          onClick={() => void voiceActions.toggleScreenShare()}
        >
          {screenSharing ? (
            <ScreenShareOff className="size-4" />
          ) : (
            <ScreenShare className="size-4" />
          )}
        </PillButton>
        <SoundboardPanel className="grid size-9 shrink-0 place-items-center rounded-xl p-0 text-white hover:bg-white/15 hover:text-white" />
      </div>
      <button
        type="button"
        aria-label={t("callStage.hangUp")}
        title={t("callStage.hangUp")}
        onClick={onHangUp}
        className="grid h-11 w-14 shrink-0 place-items-center rounded-2xl bg-danger text-white transition-opacity hover:opacity-90"
      >
        <PhoneOff className="size-5" />
      </button>
    </div>
  );
}

function useCallView() {
  const call = useCallStore((s) => s.current);
  const session = useVoiceStore((s) => s.session);
  const tiles = useVoiceStore((s) => s.videoTiles);
  const speakingIds = useVoiceStore((s) => s.speakingIds);
  const voiceStates = useVoiceStore((s) => s.participants[call?.channelId ?? ""]);
  const self = useAuthStore((s) => s.user);
  const { data: conversations } = useConversations();

  const conversation = conversations?.find((item) => item.id === call?.channelId);
  const users = useMemo(() => {
    if (conversation) return conversation.participants;
    const fallback = [self, call?.caller].filter(Boolean) as User[];
    return [...new Map(fallback.map((user) => [user.id, user])).values()];
  }, [call?.caller, conversation, self]);

  const connected = new Set(call?.participants ?? []);
  const ringing = new Set(call?.ringing ?? []);
  const present = users.filter(
    (user) => user.id === self?.id || connected.has(user.id) || ringing.has(user.id),
  );

  return {
    call,
    session,
    tiles,
    speakingIds,
    users: present,
    connected,
    ringing,
    title: conversation
      ? conversationName(conversation, self?.id)
      : (call?.caller.displayName ?? ""),
    cameraById: new Map(
      tiles.filter((tile) => tile.source === "camera").map((tile) => [tile.identity, tile]),
    ),
    screenTiles: tiles.filter((tile) => tile.source === "screen"),
    statusOf: (userId: string): CallStatus =>
      connected.has(userId) ? "connected" : ringing.has(userId) ? "ringing" : "waiting",
    voiceFor: (userId: string) =>
      userId === self?.id
        ? { muted: session?.muted === true, deafened: session?.deafened === true }
        : {
            muted: voiceStates?.[userId]?.muted === true,
            deafened: voiceStates?.[userId]?.deafened === true,
          },
  };
}

export function CallDock({ channelId }: { channelId: string }) {
  const active = useCallStore((s) => s.current?.channelId === channelId);
  return active ? <ActiveCallDock channelId={channelId} /> : null;
}

function ActiveCallDock({ channelId }: { channelId: string }) {
  const view = useCallView();
  const [collapsed, setCollapsed] = useState(false);
  const [fullscreen, setFullscreen] = useState(false);
  const [focused, setFocused] = useState<string | null>(null);

  const { call, session } = view;

  useLayoutEffect(() => {
    dockActions.mount(channelId);
    return () => dockActions.unmount(channelId);
  }, [channelId]);

  const focusedTile = view.tiles.find((tile) => keyOf(tile) === focused);
  useEffect(() => {
    if (focused && !focusedTile) setFocused(null);
  }, [focused, focusedTile]);

  if (!call || !session) return null;

  const hangUp = () => void callActions.leave();
  const hasVideo = view.screenTiles.length > 0 || view.cameraById.size > 0;
  const subtitle =
    call.phase === "outgoing"
      ? t("callStage.ringingStatus")
      : t("callStage.connectedInCall", { count: view.connected.size });

  if (fullscreen) {
    return (
      <FullscreenCall
        view={view}
        onHangUp={hangUp}
        onClose={() => setFullscreen(false)}
        focused={focused}
        onFocus={setFocused}
      />
    );
  }

  return (
    <div className="shrink-0 border-b border-border bg-gradient-to-b from-black to-surface-0 text-white">
      <div className="flex items-center gap-2 px-3 pt-2">
        <p className="min-w-0 truncate text-xs font-semibold text-white/70">
          <span className={call.phase === "outgoing" ? "text-warning" : "text-success"}>
            {call.phase === "outgoing"
              ? t("callStage.calling")
              : t("callStage.callConnected")}
          </span>
          <span className="mx-1.5 text-white/30">·</span>
          {view.title}
        </p>
        <div className="ml-auto flex items-center gap-1">
          <button
            type="button"
            onClick={() => setFullscreen(true)}
            aria-label={t("callStage.fullScreen")}
            title={t("callStage.fullScreen")}
            className="rounded-lg p-1.5 text-white/60 transition-colors hover:bg-white/10 hover:text-white"
          >
            <Maximize2 aria-hidden className="size-4" />
          </button>
          <button
            type="button"
            onClick={() => setCollapsed((value) => !value)}
            aria-label={collapsed ? t("callStage.expandCall") : t("callStage.collapseCall")}
            title={collapsed ? t("callStage.expandCall") : t("callStage.collapseCall")}
            className="rounded-lg p-1.5 text-white/60 transition-colors hover:bg-white/10 hover:text-white"
          >
            {collapsed ? (
              <ChevronDown aria-hidden className="size-4" />
            ) : (
              <ChevronUp aria-hidden className="size-4" />
            )}
          </button>
        </div>
      </div>

      {collapsed ? (
        <div className="flex items-center gap-3 px-3 py-2">
          <div className="flex items-center gap-1.5">
            {view.users.slice(0, 6).map((user) => (
              <StageAvatar
                key={user.id}
                user={user}
                size="sm"
                status={view.statusOf(user.id)}
                speaking={view.speakingIds.includes(user.id)}
                {...view.voiceFor(user.id)}
              />
            ))}
          </div>
          <span className="truncate text-xs text-white/50">{subtitle}</span>
          <CallControls
            className="ml-auto"
            muted={session.muted}
            deafened={session.deafened}
            video={session.video}
            screenSharing={session.screenSharing}
            onHangUp={hangUp}
          />
        </div>
      ) : (
        <div className="flex flex-col items-center gap-3 px-3 pb-3 pt-2">
          {hasVideo ? (
            <div
              className={cn(
                "grid h-[min(38vh,20rem)] w-full auto-rows-fr gap-2",
                view.screenTiles.length + view.cameraById.size > 1 && "sm:grid-cols-2",
              )}
            >
              {view.screenTiles.map((tile) => (
                <ScreenCard
                  key={keyOf(tile)}
                  tile={tile}
                  onExpand={() => setFocused(keyOf(tile))}
                />
              ))}
              {view.users
                .filter((user) => view.cameraById.has(user.id))
                .map((user) => {
                  const camera = view.cameraById.get(user.id)!;
                  return (
                    <ParticipantCard
                      key={user.id}
                      user={user}
                      tile={camera}
                      status={view.statusOf(user.id)}
                      speaking={view.speakingIds.includes(user.id)}
                      onExpand={() => setFocused(keyOf(camera))}
                      {...view.voiceFor(user.id)}
                    />
                  );
                })}
            </div>
          ) : null}
          <div className="flex flex-wrap items-start justify-center gap-4">
            {view.users
              .filter((user) => !hasVideo || !view.cameraById.has(user.id))
              .map((user) => (
                <StageAvatar
                  key={user.id}
                  user={user}
                  status={view.statusOf(user.id)}
                  speaking={view.speakingIds.includes(user.id)}
                  {...view.voiceFor(user.id)}
                />
              ))}
          </div>
          <CallControls
            muted={session.muted}
            deafened={session.deafened}
            video={session.video}
            screenSharing={session.screenSharing}
            onHangUp={hangUp}
          />
        </div>
      )}
      {focusedTile && <FocusedVideo tile={focusedTile} onClose={() => setFocused(null)} />}
    </div>
  );
}

function FullscreenCall({
  view,
  onHangUp,
  onClose,
  focused,
  onFocus,
}: {
  view: ReturnType<typeof useCallView>;
  onHangUp: () => void;
  onClose: () => void;
  focused: string | null;
  onFocus: (key: string | null) => void;
}) {
  const { call, session } = view;
  const focusedTile = view.tiles.find((tile) => keyOf(tile) === focused);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !focused) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [focused, onClose]);

  if (!call || !session) return null;

  return (
    <div className="fixed inset-0 z-30 flex flex-col bg-surface-1 p-4 sm:p-6">
      <header className="mb-4 flex items-center justify-between gap-4">
        <div>
          <p className="text-xs font-semibold uppercase tracking-wide text-success">
            {call.phase === "outgoing" ? t("callStage.calling") : t("callStage.callConnected")}
          </p>
          <h1 className="text-xl font-bold">{view.title}</h1>
          <p className="text-sm text-ink-muted">
            {t("callStage.participantsSummary", {
              connected: view.connected.size,
              ringing: view.ringing.size,
            })}
          </p>
        </div>
        <button
          type="button"
          onClick={onClose}
          className="rounded-lg border border-border bg-surface-2 p-2 text-ink-muted hover:text-ink"
          aria-label={t("callStage.exitFullScreen")}
          title={t("callStage.exitFullScreen")}
        >
          <Minimize2 className="size-5" />
        </button>
      </header>

      <div
        className={cn(
          "grid min-h-0 flex-1 auto-rows-[minmax(12rem,1fr)] gap-3 overflow-auto",
          view.users.length + view.screenTiles.length > 1 && "sm:grid-cols-2",
        )}
      >
        {view.screenTiles.map((tile) => (
          <ScreenCard key={keyOf(tile)} tile={tile} onExpand={() => onFocus(keyOf(tile))} />
        ))}
        {view.users.map((user) => {
          const camera = view.cameraById.get(user.id);
          return (
            <ParticipantCard
              key={user.id}
              user={user}
              tile={camera}
              status={view.statusOf(user.id)}
              speaking={view.speakingIds.includes(user.id)}
              onExpand={camera ? () => onFocus(keyOf(camera)) : undefined}
              {...view.voiceFor(user.id)}
            />
          );
        })}
      </div>
      <footer className="pt-4">
        <CallControls
          muted={session.muted}
          deafened={session.deafened}
          video={session.video}
          screenSharing={session.screenSharing}
          onHangUp={onHangUp}
        />
      </footer>
      {focusedTile && <FocusedVideo tile={focusedTile} onClose={() => onFocus(null)} />}
    </div>
  );
}

function FloatingCall() {
  const view = useCallView();
  const navigate = useNavigate();
  const { call, session } = view;
  if (!call || !session) return null;

  const hangUp = () => void callActions.leave();

  return (
    <div className="fixed bottom-4 right-4 z-30 w-[min(22rem,calc(100vw-2rem))] rounded-2xl border border-border bg-surface-0/95 p-3 text-white shadow-2xl backdrop-blur">
      <button
        type="button"
        onClick={() => navigate(`/dms/${call.channelId}`)}
        aria-label={t("callStage.returnToCall")}
        className="mb-3 flex w-full items-center gap-3 text-left"
      >
        <div className="flex -space-x-2">
          {view.users.slice(0, 4).map((user) => (
            <StageAvatar
              key={user.id}
              user={user}
              size="sm"
              status={view.statusOf(user.id)}
              speaking={view.speakingIds.includes(user.id)}
              {...view.voiceFor(user.id)}
            />
          ))}
        </div>
        <div className="min-w-0 flex-1">
          <p className="truncate text-sm font-semibold">{view.title}</p>
          <p className="text-xs text-white/50">
            {call.phase === "outgoing"
              ? t("callStage.ringingStatus")
              : t("callStage.connectedInCall", { count: view.connected.size })}
          </p>
        </div>
      </button>
      <CallControls
        muted={session.muted}
        deafened={session.deafened}
        video={session.video}
        screenSharing={session.screenSharing}
        onHangUp={hangUp}
      />
    </div>
  );
}

export function CallStage() {
  const call = useCallStore((s) => s.current);
  const dockedChannelId = useDockStore((s) => s.channelId);
  const tiles = useVoiceStore((s) => s.videoTiles);
  const [focusedKey, setFocusedKey] = useState<string | null>(null);

  const focusedTile = tiles.find((tile) => keyOf(tile) === focusedKey);
  useEffect(() => {
    if (focusedKey && !focusedTile) setFocusedKey(null);
  }, [focusedKey, focusedTile]);

  if (call) return dockedChannelId === call.channelId ? null : <FloatingCall />;
  if (tiles.length === 0) return null;

  return (
    <>
      <div className="pointer-events-none fixed right-4 bottom-4 z-30 grid w-[min(90vw,26rem)] grid-cols-2 gap-2">
        {tiles.map((tile) => {
          const label =
            tile.source === "screen" ? screenLabel(tile) : `${tile.name}'s camera`;
          return (
            <button
              type="button"
              key={keyOf(tile)}
              onClick={() => setFocusedKey(keyOf(tile))}
              aria-label={`Expand ${label}`}
              title={`Expand ${label}`}
              className={cn(
                "pointer-events-auto aspect-video cursor-zoom-in overflow-hidden rounded-lg border bg-black shadow-lg",
                tile.source === "screen" ? "border-primary/60" : "border-border",
              )}
            >
              <VideoSurface tile={tile} />
            </button>
          );
        })}
      </div>
      {focusedTile && <FocusedVideo tile={focusedTile} onClose={() => setFocusedKey(null)} />}
    </>
  );
}