import { existsSync, renameSync, statSync, unlinkSync } from "node:fs";
import { createConnection, createServer, type Server, type Socket } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";

export type PresenceKind = "music" | "app";

export interface RichPresence {
  name: string;
  details: string | null;
  source: string | null;
  album: string | null;
  imageUrl: string | null;
  startedAt: string | null;
  endsAt: string | null;
}

export interface AppInfo {
  name: string | null;
  icon: string | null;
  assets: Record<string, string>;
}

export type AppLookup = (clientId: string) => Promise<AppInfo>;

const OP_HANDSHAKE = 0;
const OP_FRAME = 1;
const OP_CLOSE = 2;
const OP_PING = 3;
const OP_PONG = 4;
const MAX_FRAME = 64 * 1024;
const SLOTS = 10;
const UPSTREAM_TIMEOUT_MS = 500;
const WATCHDOG_MS = 10_000;
const LISTENING = 2;
const OTHER_TYPES = new Set([0, 3, 5]);
const CDN = "https://cdn.discordapp.com";

export function encodeFrame(op: number, body: unknown): Buffer {
  const json = Buffer.from(JSON.stringify(body));
  const header = Buffer.alloc(8);
  header.writeUInt32LE(op, 0);
  header.writeUInt32LE(json.length, 4);
  return Buffer.concat([header, json]);
}

export interface Frame {
  op: number;
  body: Record<string, unknown>;
  raw: Buffer;
}

export class FrameReader {
  private buffer = Buffer.alloc(0);

  push(chunk: Buffer): Frame[] | null {
    this.buffer = Buffer.concat([this.buffer, chunk]);
    const frames: Frame[] = [];
    while (this.buffer.length >= 8) {
      const op = this.buffer.readUInt32LE(0);
      const length = this.buffer.readUInt32LE(4);
      if (length > MAX_FRAME) return null;
      if (this.buffer.length < 8 + length) break;
      const raw = this.buffer.subarray(0, 8 + length);
      this.buffer = this.buffer.subarray(8 + length);
      let body: unknown;
      try {
        body = JSON.parse(raw.subarray(8).toString("utf8"));
      } catch {
        return null;
      }
      frames.push({
        op,
        body: body && typeof body === "object" ? (body as Record<string, unknown>) : {},
        raw,
      });
    }
    return frames;
  }
}

function record(value: unknown): Record<string, unknown> {
  return value && typeof value === "object" ? (value as Record<string, unknown>) : {};
}

function text(value: unknown): string | null {
  if (typeof value !== "string") return null;
  const trimmed = value.trim();
  return trimmed ? trimmed.slice(0, 128) : null;
}

function isoTime(value: unknown): string | null {
  if (typeof value !== "number" || !Number.isFinite(value) || value <= 0) return null;
  const date = new Date(value < 1e12 ? value * 1000 : value);
  return Number.isNaN(date.getTime()) ? null : date.toISOString();
}

export function imageUrl(clientId: string, key: unknown, app: AppInfo): string | null {
  if (typeof key !== "string" || !key) return null;
  if (key.startsWith("https://")) return key;
  if (key.startsWith("mp:")) return `https://media.discordapp.net/${key.slice(3)}`;
  const asset = app.assets[key] ?? (/^\d{17,20}$/.test(key) ? key : null);
  return asset ? `${CDN}/app-assets/${clientId}/${asset}.png` : null;
}

export function toPresence(
  clientId: string,
  activity: unknown,
  app: AppInfo,
): { kind: PresenceKind; presence: RichPresence } | null {
  if (!activity || typeof activity !== "object") return null;
  const a = activity as Record<string, unknown>;
  const type = typeof a.type === "number" ? a.type : 0;
  const assets = record(a.assets);
  const timestamps = record(a.timestamps);
  const startedAt = isoTime(timestamps.start);
  const endsAt = isoTime(timestamps.end);
  const icon = app.icon ? `${CDN}/app-icons/${clientId}/${app.icon}.png` : null;
  const image = imageUrl(clientId, assets.large_image, app) ?? imageUrl(clientId, assets.small_image, app);
  if (type === LISTENING) {
    const name = text(a.details) ?? text(a.name) ?? text(app.name);
    if (!name) return null;
    return {
      kind: "music",
      presence: {
        name,
        details: text(a.state),
        source: text(app.name),
        album: text(assets.large_text),
        imageUrl: image ?? icon,
        startedAt,
        endsAt,
      },
    };
  }
  if (!OTHER_TYPES.has(type)) return null;
  const name = text(a.name) ?? text(app.name);
  if (!name) return null;
  const lines = [text(a.details), text(a.state)].filter((line): line is string => !!line);
  return {
    kind: "app",
    presence: {
      name,
      details: lines.length ? lines.join(" · ").slice(0, 128) : null,
      source: text(app.name),
      album: null,
      imageUrl: image ?? icon,
      startedAt,
      endsAt,
    },
  };
}

export async function fetchAppInfo(clientId: string): Promise<AppInfo> {
  if (!/^\d{1,20}$/.test(clientId)) return { name: null, icon: null, assets: {} };
  const id = encodeURIComponent(clientId);
  const get = async (url: string): Promise<unknown> => {
    const response = await fetch(url, { redirect: "error", signal: AbortSignal.timeout(5_000) });
    return response.ok ? response.json() : null;
  };
  const [rpc, assets] = await Promise.all([
    get(`https://discord.com/api/v9/applications/${id}/rpc`).catch(() => null),
    get(`https://discord.com/api/v9/oauth2/applications/${id}/assets`).catch(() => null),
  ]);
  const info = record(rpc);
  const map: Record<string, string> = {};
  if (Array.isArray(assets)) {
    for (const item of assets) {
      const asset = record(item);
      if (typeof asset.name === "string" && typeof asset.id === "string") map[asset.name] = asset.id;
    }
  }
  return {
    name: typeof info.name === "string" ? info.name : null,
    icon: typeof info.icon === "string" ? info.icon : null,
    assets: map,
  };
}

export function ipcPath(slot: number): string {
  if (process.platform === "win32") return `\\\\?\\pipe\\discord-ipc-${slot}`;
  const dir =
    process.env.XDG_RUNTIME_DIR ||
    process.env.TMPDIR ||
    process.env.TMP ||
    process.env.TEMP ||
    tmpdir();
  return join(dir, `discord-ipc-${slot}`);
}

function connectTo(path: string): Promise<Socket | null> {
  return new Promise((resolve) => {
    const socket = createConnection(path);
    const done = (result: Socket | null) => {
      clearTimeout(timer);
      socket.removeAllListeners("connect");
      socket.removeAllListeners("error");
      if (!result) socket.destroy();
      resolve(result);
    };
    const timer = setTimeout(() => done(null), UPSTREAM_TIMEOUT_MS);
    socket.once("connect", () => done(socket));
    socket.once("error", () => done(null));
  });
}

async function isAlive(path: string): Promise<boolean> {
  const socket = await connectTo(path);
  socket?.destroy();
  return !!socket;
}

function listen(server: Server, path: string): Promise<boolean> {
  return new Promise((resolve) => {
    const onError = () => {
      server.removeListener("listening", onListening);
      resolve(false);
    };
    const onListening = () => {
      server.removeListener("error", onError);
      resolve(true);
    };
    server.once("error", onError);
    server.once("listening", onListening);
    server.listen(path);
  });
}

function inode(path: string): number | null {
  try {
    return statSync(path).ino;
  } catch {
    return null;
  }
}

const READY = {
  cmd: "DISPATCH",
  evt: "READY",
  data: {
    v: 1,
    config: {
      cdn_host: "cdn.discordapp.com",
      api_endpoint: "//discord.com/api",
      environment: "production",
    },
    user: {
      id: "0",
      username: "OrangChat",
      discriminator: "0",
      global_name: "OrangChat",
      avatar: null,
      bot: false,
      flags: 0,
      premium_type: 0,
    },
  },
};

interface ClientState {
  clientId: string;
  presence: { kind: PresenceKind; presence: RichPresence } | null;
  at: number;
}

export class DiscordIpc {
  private server: Server | null = null;
  private path: string | null = null;
  private ino: number | null = null;
  private moved: { from: string; to: string } | null = null;
  private watchdog: NodeJS.Timeout | null = null;
  private starting = false;
  private enabled = false;
  private readonly clients = new Map<Socket, ClientState>();
  private readonly apps = new Map<string, Promise<AppInfo>>();
  private readonly last: Record<PresenceKind, string> = { music: "null", app: "null" };

  constructor(
    private readonly onChange: (kind: PresenceKind, presence: RichPresence | null) => void,
    private readonly lookup: AppLookup = fetchAppInfo,
  ) {}

  setEnabled(enabled: boolean): void {
    this.enabled = enabled;
    if (enabled) void this.start();
    else this.stop();
  }

  dispose(): void {
    this.enabled = false;
    this.stop();
  }

  get socketPath(): string | null {
    return this.path;
  }

  private app(clientId: string): Promise<AppInfo> {
    let info = this.apps.get(clientId);
    if (!info) {
      info = this.lookup(clientId).catch(() => ({ name: null, icon: null, assets: {} }));
      this.apps.set(clientId, info);
    }
    return info;
  }

  private async start(): Promise<void> {
    if (this.server || this.starting) return;
    this.starting = true;
    try {
      for (let slot = 0; slot < SLOTS && this.enabled; slot++) {
        if (await this.claim(ipcPath(slot), slot === 0 && process.platform !== "win32")) break;
      }
    } finally {
      this.starting = false;
    }
    if (this.server && !this.watchdog) this.watchdog = setInterval(() => void this.check(), WATCHDOG_MS);
  }

  private freeSlot(): string | null {
    for (let slot = SLOTS - 1; slot > 0; slot--) {
      const path = ipcPath(slot);
      if (!existsSync(path)) return path;
    }
    return null;
  }

  private async claim(path: string, takeOver: boolean): Promise<boolean> {
    let moved: { from: string; to: string } | null = null;
    if (process.platform !== "win32" && existsSync(path)) {
      if (await isAlive(path)) {
        const to = takeOver ? this.freeSlot() : null;
        if (!to) return false;
        try {
          renameSync(path, to);
        } catch {
          return false;
        }
        moved = { from: path, to };
      } else {
        try {
          unlinkSync(path);
        } catch {
          return false;
        }
      }
    }
    const server = createServer((socket) => this.accept(socket));
    const listening = await listen(server, path);
    if (!listening || !this.enabled) {
      if (listening) server.close();
      if (moved) this.putBack(moved);
      return !this.enabled;
    }
    server.on("error", () => this.stop());
    this.server = server;
    this.path = path;
    this.ino = inode(path);
    this.moved = moved;
    return true;
  }

  private putBack(moved: { from: string; to: string }): void {
    if (existsSync(moved.from) || !existsSync(moved.to)) return;
    try {
      renameSync(moved.to, moved.from);
    } catch {
    }
  }

  private closeServer(): void {
    const server = this.server;
    if (!server) return;
    const ours = !this.path || process.platform === "win32" || inode(this.path) === this.ino;
    if (ours) server.close();
    else server.unref();
    this.server = null;
    this.path = null;
    this.ino = null;
  }

  private async check(): Promise<void> {
    if (!this.enabled || !this.server || !this.path) return;
    if (process.platform === "win32" || inode(this.path) === this.ino) return;
    const moved = this.moved;
    this.closeServer();
    this.moved = null;
    if (moved && !(await isAlive(moved.to))) {
      try {
        unlinkSync(moved.to);
      } catch {
        // already gone
      }
    }
    await this.start();
  }

  private stop(): void {
    if (this.watchdog) clearInterval(this.watchdog);
    this.watchdog = null;
    for (const socket of this.clients.keys()) socket.destroy();
    this.clients.clear();
    this.closeServer();
    if (this.moved) this.putBack(this.moved);
    this.moved = null;
    this.publish();
  }

  private async findUpstream(): Promise<Socket | null> {
    for (let slot = 0; slot < SLOTS; slot++) {
      const path = ipcPath(slot);
      if (path === this.path) continue;
      if (process.platform !== "win32" && !existsSync(path)) continue;
      const socket = await connectTo(path);
      if (socket) return socket;
    }
    return null;
  }

  private accept(client: Socket): void {
    const state: ClientState = { clientId: "", presence: null, at: 0 };
    this.clients.set(client, state);
    const reader = new FrameReader();
    let upstream: Socket | null = null;
    let mode: "handshake" | "waiting" | "relay" | "local" = "handshake";
    const queued: Frame[] = [];

    const close = () => {
      upstream?.destroy();
      client.destroy();
    };

    const remember = (activity: unknown) => {
      const at = Date.now();
      state.at = at;
      void this.app(state.clientId).then((app) => {
        if (state.at !== at || !this.clients.has(client)) return;
        state.presence = toPresence(state.clientId, activity, app);
        this.publish();
      });
    };

    const handle = (frame: Frame) => {
      if (frame.op === OP_FRAME && frame.body.cmd === "SET_ACTIVITY") {
        remember(record(frame.body.args).activity);
      }
      if (mode === "relay") {
        upstream?.write(frame.raw);
        return;
      }
      if (frame.op === OP_PING) client.write(encodeFrame(OP_PONG, frame.body));
      else if (frame.op === OP_CLOSE) close();
      else if (frame.op === OP_FRAME) {
        const cmd = frame.body.cmd;
        const nonce = frame.body.nonce ?? null;
        if (cmd === "SET_ACTIVITY") {
          const activity = record(frame.body.args).activity ?? null;
          client.write(encodeFrame(OP_FRAME, { cmd, data: activity, evt: null, nonce }));
        } else {
          client.write(
            encodeFrame(OP_FRAME, {
              cmd,
              evt: "ERROR",
              data: { code: 4000, message: "Unsupported command" },
              nonce,
            }),
          );
        }
      }
    };

    client.on("data", (chunk: Buffer) => {
      const frames = reader.push(chunk);
      if (!frames) return close();
      for (const frame of frames) {
        if (mode === "handshake") {
          if (frame.op !== OP_HANDSHAKE) return close();
          state.clientId = String(frame.body.client_id ?? "");
          if (!/^\d{1,20}$/.test(state.clientId)) return close();
          mode = "waiting";
          void this.findUpstream().then((socket) => {
            if (client.destroyed) return socket?.destroy();
            if (socket) {
              upstream = socket;
              mode = "relay";
              socket.on("data", (data: Buffer) => client.write(data));
              socket.on("close", close);
              socket.on("error", close);
              socket.write(frame.raw);
            } else {
              mode = "local";
              client.write(encodeFrame(OP_FRAME, READY));
            }
            for (const next of queued.splice(0)) handle(next);
          });
        } else if (mode === "waiting") queued.push(frame);
        else handle(frame);
      }
    });
    client.on("close", () => {
      upstream?.destroy();
      this.clients.delete(client);
      this.publish();
    });
    client.on("error", close);
  }

  private publish(): void {
    for (const kind of ["music", "app"] as const) {
      let best: ClientState | null = null;
      for (const entry of this.clients.values()) {
        if (entry.presence?.kind === kind && (!best || entry.at > best.at)) best = entry;
      }
      const presence = best?.presence?.presence ?? null;
      const key = JSON.stringify(presence);
      if (key === this.last[kind]) continue;
      this.last[kind] = key;
      this.onChange(kind, presence);
    }
  }
}