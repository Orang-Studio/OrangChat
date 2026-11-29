import type { AuthResult, AuthTokens, PresenceDevice, SelfUser } from "@orangchat/shared";
import { authStoreActions, useAuthStore } from "../../stores/auth";
import { connectSocket, socket } from "../../lib/socket";
import { clearCachedMedia } from "../../lib/serviceWorker";
import { registerGamePresence } from "../presence/gamePresence";
import { clearOutbox } from "../chat/outbox";
import { clearMessageCache } from "../e2ee/cache";
import { clearSealedAttachmentCache } from "../e2ee/attachments";
import { voiceActions } from "../voice/store";
import {
  activateOfflineQueryCache,
  clearOfflineQueryCache,
  restoreOfflineSession,
} from "../../lib/offlineQueryCache";

const REFRESH_MARGIN_MS = 30_000;
const RETRY_DELAY_MS = 5_000;
const CONNECT_ERROR_REFRESH_COOLDOWN_MS = 4_000;
export const AUTH_CHANNEL_NAME = "orangchat-auth";
const AUTH_REFRESH_LOCK_NAME = "orangchat-auth-refresh";
export const clientDevice: PresenceDevice =
  typeof window !== "undefined" && "orangchatDesktop" in window ? "desktop" : "browser";

type AuthBroadcastMessage =
  | { type: "session"; user: SelfUser; tokens: AuthTokens; tabId: string; at: number }
  | { type: "logout"; tabId: string; at: number };

const TAB_ID =
  typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
    ? crypto.randomUUID()
    : `tab-${Math.random().toString(36).slice(2)}`;

let refreshTimer: ReturnType<typeof setTimeout> | undefined;
let refreshInFlight: Promise<boolean> | null = null;
let bootstrapped = false;
let handlersInstalled = false;
let lastConnectErrorRefresh = 0;
let sessionGeneration = 0;
let authChannel: BroadcastChannel | null = null;
let lastSyncedRefreshAt = 0;
let lastSyncedLogoutAt = 0;

function ensureAuthChannel(): BroadcastChannel | null {
  if (authChannel) return authChannel;
  if (typeof BroadcastChannel === "undefined") return null;
  try {
    const channel = new BroadcastChannel(AUTH_CHANNEL_NAME);
    channel.onmessage = (event: MessageEvent<AuthBroadcastMessage>) => {
      const msg = event.data;
      if (!msg || typeof msg !== "object" || msg.tabId === TAB_ID) return;
      if (msg.type === "session" && msg.user && msg.tokens) {
        lastSyncedRefreshAt = Math.max(lastSyncedRefreshAt, msg.at || Date.now());
        applySession(msg.user, msg.tokens, { broadcast: false });
      } else if (msg.type === "logout") {
        lastSyncedLogoutAt = Math.max(lastSyncedLogoutAt, msg.at || Date.now());
        endLocalSession({ broadcast: false });
      }
    };
    authChannel = channel;
    return channel;
  } catch {
    return null;
  }
}

function broadcastAuth(msg: AuthBroadcastMessage): void {
  try {
    ensureAuthChannel()?.postMessage(msg);
  } catch {
  }
}

async function withRefreshLock<T>(fn: () => Promise<T>): Promise<T> {
  const locks =
    typeof navigator !== "undefined" && navigator.locks && typeof navigator.locks.request === "function"
      ? navigator.locks
      : null;
  if (!locks) return fn();
  try {
    return await locks.request(AUTH_REFRESH_LOCK_NAME, fn);
  } catch {
    return fn();
  }
}

export function applySession(
  user: SelfUser,
  tokens: AuthTokens,
  options: { broadcast?: boolean } = {},
): void {
  ensureAuthChannel();
  authStoreActions.setSession(user, tokens.accessToken);
  void activateOfflineQueryCache(user);
  scheduleProactiveRefresh(tokens.expiresIn);
  socket.auth = { token: tokens.accessToken, device: clientDevice };
  connectSocket();
  if (options.broadcast !== false) {
    const at = Date.now();
    lastSyncedRefreshAt = Math.max(lastSyncedRefreshAt, at);
    broadcastAuth({ type: "session", user, tokens, tabId: TAB_ID, at });
  }
}

export function refreshSession(staleAccessToken?: string): Promise<boolean> {
  ensureAuthChannel();
  const current = useAuthStore.getState().accessToken;
  if (staleAccessToken && current && current !== staleAccessToken) {
    return Promise.resolve(true);
  }
  refreshInFlight ??= doRefresh(staleAccessToken).finally(() => {
    refreshInFlight = null;
  });
  return refreshInFlight;
}

async function doRefresh(staleAccessToken?: string): Promise<boolean> {
  const requestedAt = Date.now();
  return withRefreshLock(async () => {
    const current = useAuthStore.getState().accessToken;
    if (staleAccessToken && current && current !== staleAccessToken) {
      return true;
    }
    if (lastSyncedRefreshAt >= requestedAt && useAuthStore.getState().accessToken) {
      return true;
    }
    if (lastSyncedLogoutAt >= requestedAt) {
      return false;
    }

    const generation = sessionGeneration;
    let res: Response;
    try {
      res = await fetch("/api/auth/refresh", {
        method: "POST",
        credentials: "include",
      });
    } catch {
      await fallBackToOfflineSession(generation);
      return false;
    }

    if (generation !== sessionGeneration) return false;

    if (!res.ok) {
      if (res.status === 401 || res.status === 403) {
        endLocalSession();
        return false;
      }
      await fallBackToOfflineSession(generation);
      return false;
    }

    try {
      const body = (await res.json()) as AuthResult | AuthTokens;
      if (generation !== sessionGeneration) return false;
      const tokens: AuthTokens = "tokens" in body ? body.tokens : body;
      const user =
        ("user" in body ? body.user : null) ??
        useAuthStore.getState().user ??
        (await fetchMe(tokens.accessToken));
      if (generation !== sessionGeneration) return false;
      if (!user) {
        endLocalSession();
        return false;
      }
      applySession(user, tokens);
      return true;
    } catch {
      await fallBackToOfflineSession(generation);
      return false;
    }
  });
}

async function fetchMe(accessToken: string): Promise<SelfUser | null> {
  const res = await fetch("/api/auth/me", {
    headers: { Authorization: `Bearer ${accessToken}` },
    credentials: "include",
  });
  if (!res.ok && res.status !== 401 && res.status !== 403) {
    throw new Error(`Session check failed (${res.status})`);
  }
  return res.ok ? ((await res.json()) as SelfUser) : null;
}

export function bootstrapSession(): void {
  if (bootstrapped) return;
  bootstrapped = true;
  ensureAuthChannel();
  registerGamePresence();
  installConnectivityHandlers();
  void refreshSession();
}

export async function logout(): Promise<void> {
  endLocalSession({ broadcast: true });
  try {
    await fetch("/api/auth/logout", {
      method: "POST",
      credentials: "include",
    });
  } catch {
  }
}

function endLocalSession(options: { broadcast?: boolean } = {}): void {
  sessionGeneration += 1;
  clearTimeout(refreshTimer);
  void voiceActions.leave({ silent: true });
  socket.disconnect();
  authStoreActions.clear();
  clearOutbox();
  clearSealedAttachmentCache();
  void clearMessageCache();
  clearOfflineQueryCache();
  clearCachedMedia();
  if (options.broadcast !== false) {
    const at = Date.now();
    lastSyncedLogoutAt = Math.max(lastSyncedLogoutAt, at);
    broadcastAuth({ type: "logout", tabId: TAB_ID, at });
  }
}

export function __resetSessionStateForTest(): void {
  clearTimeout(refreshTimer);
  refreshTimer = undefined;
  refreshInFlight = null;
  bootstrapped = false;
  handlersInstalled = false;
  lastConnectErrorRefresh = 0;
  sessionGeneration = 0;
  lastSyncedRefreshAt = 0;
  lastSyncedLogoutAt = 0;
  if (authChannel) {
    authChannel.close();
    authChannel = null;
  }
}

async function fallBackToOfflineSession(generation: number): Promise<void> {
  if (generation !== sessionGeneration) return;
  if (!useAuthStore.getState().user) {
    const cached = await restoreOfflineSession();
    if (generation !== sessionGeneration) return;
    if (cached) authStoreActions.setOfflineSession(cached);
  }
  if (generation !== sessionGeneration) return;
  scheduleRetry();
}

function scheduleProactiveRefresh(expiresInSeconds: number): void {
  clearTimeout(refreshTimer);
  const delay = Math.max(expiresInSeconds * 1000 - REFRESH_MARGIN_MS, 15_000);
  refreshTimer = setTimeout(() => void refreshSession(), delay);
}

function scheduleRetry(): void {
  clearTimeout(refreshTimer);
  refreshTimer = setTimeout(() => void refreshSession(), RETRY_DELAY_MS);
}

function installConnectivityHandlers(): void {
  if (handlersInstalled) return;
  handlersInstalled = true;

  const nudge = () => {
    if (!useAuthStore.getState().user) return;
    if (socket.connected) return;
    connectSocket();
  };

  socket.on("connect_error", (err) => {
    if (!useAuthStore.getState().user) return;
    if (!/unauthorized/i.test(err.message)) return;
    const now = Date.now();
    if (now - lastConnectErrorRefresh < CONNECT_ERROR_REFRESH_COOLDOWN_MS) return;
    lastConnectErrorRefresh = now;
    void refreshSession();
  });

  if (typeof window !== "undefined") {
    window.addEventListener("online", nudge);
    window.addEventListener("focus", nudge);
  }
  if (typeof document !== "undefined") {
    document.addEventListener("visibilitychange", () => {
      if (!document.hidden) nudge();
    });
  }
}