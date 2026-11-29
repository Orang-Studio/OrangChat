import { create } from "zustand";
import type { VoiceDevicePayload, VoiceStatePayload } from "@orangchat/shared";
import { useConnectionStore } from "../../stores/connection";
import { getPrefs } from "../../lib/prefs";
import { playLeaveSound } from "../../lib/ringtone";
import { socket } from "../../lib/socket";
import { withAck } from "../../lib/socketAck";
import { stopSoundboardClips } from "../soundboard/playback";
import { getVoiceParticipants } from "./api";
import type { VideoTile } from "./livekit";

const livekit = () => import("./livekit");

export type VoiceSessionStatus = "connecting" | "connected" | "error";

export interface VoiceSession {
  channelId: string;
  channelName: string;
  serverId: string | null;
  status: VoiceSessionStatus;
  error: string | null;
  muted: boolean;
  deafened: boolean;
  video: boolean;
  screenSharing: boolean;
}

interface VoiceState {
  session: VoiceSession | null;
  participants: Record<string, Record<string, VoiceStatePayload>>;
  videoTiles: VideoTile[];
  speakingIds: string[];
  devices: VoiceDevicePayload[];
  mediaError: string | null;
}

export const useVoiceStore = create<VoiceState>(() => ({
  session: null,
  participants: {},
  videoTiles: [],
  speakingIds: [],
  devices: [],
  mediaError: null,
}));

function cameraErrorMessage(err: unknown): string {
  const name = err instanceof Error ? err.name : "";
  switch (name) {
    case "NotAllowedError":
    case "SecurityError":
      return "Camera blocked. Allow camera access for this site in your browser, then try again.";
    case "NotFoundError":
    case "OverconstrainedError":
      return "No camera found. Check the camera picked in Settings is still plugged in.";
    case "NotReadableError":
      return "Your camera is already in use by another app.";
    default:
      return err instanceof Error && err.message
        ? `Could not start the camera: ${err.message}`
        : "Could not start the camera.";
  }
}

function screenErrorMessage(err: unknown): string | null {
  const name = err instanceof Error ? err.name : "";
  switch (name) {
    case "NotAllowedError":
      return null;
    case "NotFoundError":
      return "No screen available to share.";
    case "NotReadableError":
      return "Your screen could not be captured. Another app may be holding it.";
    default:
      return err instanceof Error && err.message
        ? `Could not share your screen: ${err.message}`
        : "Could not share your screen.";
  }
}

const JOIN_ATTEMPTS = 3;
const JOIN_RETRY_MS = 1500;

async function establish(
  channel: { id: string; name: string | null; serverId: string | null },
  video: boolean,
  muted: boolean,
): Promise<void> {
  const stillHere = () => useVoiceStore.getState().session?.channelId === channel.id;
  const connect = async () => {
    const creds = await withAck<{ token: string; url: string }>((ack) =>
      socket.emit("voice:join", channel.id, ack),
    );
    const lk = await livekit();
    lk.setTileSink((videoTiles) => useVoiceStore.setState({ videoTiles }));
    lk.setSpeakerSink((speakingIds) => useVoiceStore.setState({ speakingIds }));
    lk.setScreenShareEndedSink(() => voiceActions.applyScreenShareEnded());
    lk.setConnectionLostSink(() => void voiceActions.recover());
    const { cameraError } = await lk.connectVoice(creds.url, creds.token, {
      micEnabled: !muted,
      deafened: false,
      cameraEnabled: video,
    });
    if (cameraError) {
      useVoiceStore.setState((s) => ({
        ...(s.session?.channelId === channel.id
          ? { session: { ...s.session, video: false } }
          : {}),
        mediaError: cameraErrorMessage(cameraError),
      }));
    }
    const videoOn = video && !cameraError;
    if (videoOn) socket.emit("voice:update", { channelId: channel.id, video: true });
    if (muted) socket.emit("voice:update", { channelId: channel.id, muted: true });
    getVoiceParticipants(channel.id)
      .then((list) => voiceActions.seedParticipants(channel.id, list))
      .catch(() => {
      });
    useVoiceStore.setState((s) =>
      s.session?.channelId === channel.id
        ? { session: { ...s.session, status: "connected" } }
        : {},
    );
  };

  let failure: unknown;
  for (let attempt = 0; attempt < JOIN_ATTEMPTS; attempt++) {
    if (attempt > 0) {
      await new Promise((resolve) => setTimeout(resolve, JOIN_RETRY_MS * attempt));
      if (!stillHere()) return;
    }
    try {
      await connect();
      return;
    } catch (err) {
      failure = err;
      socket.emit("voice:leave", channel.id);
      const lk = await livekit();
      await lk.disconnectVoice();
      useVoiceStore.setState({ videoTiles: [], speakingIds: [] });
    }
  }
  if (!stillHere()) return;

  const message = failure instanceof Error ? failure.message : "Failed to join voice";
  const { useCallStore, callActions } = await import("./callStore");
  if (useCallStore.getState().current?.channelId === channel.id) await callActions.leave();
  else await voiceActions.leave({ silent: true });
  useVoiceStore.setState({ mediaError: message });
}

export const voiceActions = {
  applyVoiceState(payload: VoiceStatePayload): void {
    useVoiceStore.setState((s) => {
      const channel = { ...(s.participants[payload.channelId] ?? {}) };
      if (payload.joined) channel[payload.userId] = payload;
      else delete channel[payload.userId];
      return { participants: { ...s.participants, [payload.channelId]: channel } };
    });
  },

  applyDevices(devices: VoiceDevicePayload[]): void {
    useVoiceStore.setState({ devices });
  },

  seedParticipants(channelId: string, list: VoiceStatePayload[]): void {
    useVoiceStore.setState((s) => ({
      participants: {
        ...s.participants,
        [channelId]: Object.fromEntries(list.map((p) => [p.userId, p])),
      },
    }));
  },

  async join(
    channel: { id: string; name: string | null; serverId: string | null },
    options: { video?: boolean } = {},
  ): Promise<void> {
    const previous = useVoiceStore.getState().session;
    if (previous?.channelId === channel.id && previous.status !== "error") return;
    if (previous) await voiceActions.leave();

    const prefs = getPrefs();
    const video = options.video ?? prefs.joinWithVideo;
    const muted = prefs.joinMuted;
    useVoiceStore.setState({
      mediaError: null,
      session: {
        channelId: channel.id,
        channelName: channel.name ?? "voice",
        serverId: channel.serverId,
        status: "connecting",
        error: null,
        muted,
        deafened: false,
        video,
        screenSharing: false,
      },
    });

    await establish(channel, video, muted);
  },

  async recover(): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session || session.status === "connecting") return;
    useVoiceStore.setState({ session: { ...session, status: "connecting", error: null } });
    await establish(
      { id: session.channelId, name: session.channelName, serverId: session.serverId },
      session.video,
      session.muted,
    );
  },

  async leave(options: { silent?: boolean } = {}): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session) return;
    socket.emit("voice:leave", session.channelId);
    useVoiceStore.setState({
      session: null,
      videoTiles: [],
      speakingIds: [],
      mediaError: null,
    });
    stopSoundboardClips();
    if (!options.silent) playLeaveSound();
    const lk = await livekit();
    lk.setTileSink(null);
    lk.setSpeakerSink(null);
    lk.setScreenShareEndedSink(null);
    lk.setConnectionLostSink(null);
    await lk.disconnectVoice();
  },

  async toggleMute(): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session) return;
    const muted = !session.muted;
    useVoiceStore.setState({ session: { ...session, muted } });
    socket.emit("voice:update", { channelId: session.channelId, muted });
    await (await livekit()).setMicEnabled(!muted);
  },

  async toggleDeafen(): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session) return;
    const deafened = !session.deafened;
    const muted = deafened ? true : session.muted;
    useVoiceStore.setState({ session: { ...session, deafened, muted } });
    socket.emit("voice:update", { channelId: session.channelId, deafened, muted });
    const lk = await livekit();
    lk.setDeafened(deafened);
    await lk.setMicEnabled(!muted);
  },

  async toggleCamera(): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session) return;
    const video = !session.video;
    useVoiceStore.setState({ session: { ...session, video }, mediaError: null });
    try {
      await (await livekit()).setCameraEnabled(video);
      socket.emit("voice:update", { channelId: session.channelId, video });
    } catch (err) {
      useVoiceStore.setState((s) => ({
        ...(s.session?.channelId === session.channelId
          ? { session: { ...s.session, video: !video } }
          : {}),
        mediaError: cameraErrorMessage(err),
      }));
    }
  },

  async toggleScreenShare(): Promise<void> {
    const session = useVoiceStore.getState().session;
    if (!session) return;
    const screenSharing = !session.screenSharing;
    useVoiceStore.setState({ session: { ...session, screenSharing }, mediaError: null });
    try {
      await (await livekit()).setScreenShareEnabled(screenSharing);
      socket.emit("voice:update", { channelId: session.channelId, screenSharing });
    } catch (err) {
      useVoiceStore.setState((s) => ({
        ...(s.session?.channelId === session.channelId
          ? { session: { ...s.session, screenSharing: !screenSharing } }
          : {}),
        mediaError: screenErrorMessage(err),
      }));
    }
  },

  applyScreenShareEnded(): void {
    const session = useVoiceStore.getState().session;
    if (!session?.screenSharing) return;
    useVoiceStore.setState({ session: { ...session, screenSharing: false } });
    socket.emit("voice:update", { channelId: session.channelId, screenSharing: false });
  },

  disconnectDevice(sessionId: string): void {
    socket.emit("voice:device:disconnect", sessionId);
  },

  dismissMediaError(): void {
    useVoiceStore.setState({ mediaError: null });
  },

  restoreAfterReconnect(): void {
    const session = useVoiceStore.getState().session;
    if (!session || session.status === "error") return;
    socket.emit("voice:join", session.channelId, (res) => {
      if (res.ok) {
        socket.emit("voice:update", {
          channelId: session.channelId,
          muted: session.muted,
          deafened: session.deafened,
          video: session.video,
          screenSharing: session.screenSharing,
        });
      }
    });
  },
};

export function useOtherDeviceIn(channelId: string | undefined): VoiceDevicePayload | undefined {
  const devices = useVoiceStore((s) => s.devices);
  const socketId = useConnectionStore((s) => s.socketId);
  if (!channelId || !socketId) return undefined;
  return devices.find((d) => d.channelId === channelId && d.sessionId !== socketId);
}

export function useVoiceParticipants(channelId: string): VoiceStatePayload[] {
  return useVoiceStore((s) => PARTICIPANT_CACHE.get(s.participants[channelId]));
}

const PARTICIPANT_CACHE = {
  map: new WeakMap<object, VoiceStatePayload[]>(),
  empty: [] as VoiceStatePayload[],
  get(channel: Record<string, VoiceStatePayload> | undefined): VoiceStatePayload[] {
    if (!channel) return this.empty;
    let list = this.map.get(channel);
    if (!list) {
      list = Object.values(channel);
      this.map.set(channel, list);
    }
    return list;
  },
};