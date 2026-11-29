import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { SelfUser } from "@orangchat/shared";

vi.mock("../../lib/socket", () => ({
  socket: {
    auth: {},
    connected: false,
    on: vi.fn(),
    disconnect: vi.fn(),
  },
  connectSocket: vi.fn(),
}));
vi.mock("../../lib/serviceWorker", () => ({ clearCachedMedia: vi.fn() }));
vi.mock("../presence/gamePresence", () => ({ registerGamePresence: vi.fn() }));
vi.mock("../chat/outbox", () => ({ clearOutbox: vi.fn() }));
vi.mock("../e2ee/cache", () => ({ clearMessageCache: vi.fn().mockResolvedValue(undefined) }));
vi.mock("../e2ee/attachments", () => ({ clearSealedAttachmentCache: vi.fn() }));
vi.mock("../voice/store", () => ({ voiceActions: { leave: vi.fn().mockResolvedValue(undefined) } }));
vi.mock("../../lib/offlineQueryCache", () => ({
  activateOfflineQueryCache: vi.fn().mockResolvedValue(undefined),
  clearOfflineQueryCache: vi.fn(),
  restoreOfflineSession: vi.fn().mockResolvedValue(null),
}));

import { useAuthStore, authStoreActions } from "../../stores/auth";
import { socket } from "../../lib/socket";
import {
  __resetSessionStateForTest,
  AUTH_CHANNEL_NAME,
  applySession,
  logout,
  refreshSession,
} from "./session";

const fakeUser = {
  id: "u1",
  email: "alice@example.com",
  username: "alice",
  displayName: "Alice",
} as unknown as SelfUser;

class FakeBroadcastChannel {
  static instances: FakeBroadcastChannel[] = [];
  name: string;
  onmessage: ((event: MessageEvent) => void) | null = null;
  closed = false;

  constructor(name: string) {
    this.name = name;
    FakeBroadcastChannel.instances.push(this);
  }

  postMessage(data: unknown) {
    for (const peer of FakeBroadcastChannel.instances) {
      if (peer !== this && !peer.closed && peer.name === this.name && peer.onmessage) {
        peer.onmessage({ data } as MessageEvent);
      }
    }
  }

  close() {
    this.closed = true;
    FakeBroadcastChannel.instances = FakeBroadcastChannel.instances.filter((c) => c !== this);
  }
}

describe("auth session coordination", () => {
  const originalFetch = globalThis.fetch;
  const originalBroadcastChannel = globalThis.BroadcastChannel;
  const originalNavigator = globalThis.navigator;

  beforeEach(() => {
    vi.useFakeTimers();
    __resetSessionStateForTest();
    FakeBroadcastChannel.instances = [];
    useAuthStore.setState({ status: "loading", user: null, accessToken: null });
    globalThis.BroadcastChannel = FakeBroadcastChannel as unknown as typeof BroadcastChannel;
    Object.defineProperty(globalThis, "navigator", {
      value: {},
      configurable: true,
      writable: true,
    });
  });

  afterEach(() => {
    __resetSessionStateForTest();
    vi.useRealTimers();
    globalThis.fetch = originalFetch;
    globalThis.BroadcastChannel = originalBroadcastChannel;
    Object.defineProperty(globalThis, "navigator", {
      value: originalNavigator,
      configurable: true,
      writable: true,
    });
    vi.clearAllMocks();
  });

  it("deduplicates concurrent refreshSession calls within the same tab", async () => {
    const fetchMock = vi.fn().mockResolvedValue({
      ok: true,
      status: 200,
      json: async () => ({
        user: fakeUser,
        tokens: { accessToken: "tok-1", expiresIn: 900 },
      }),
    });
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const [a, b, c] = await Promise.all([refreshSession(), refreshSession(), refreshSession()]);
    expect([a, b, c]).toEqual([true, true, true]);
    expect(fetchMock).toHaveBeenCalledTimes(1);
    expect(useAuthStore.getState().accessToken).toBe("tok-1");
    expect(useAuthStore.getState().status).toBe("authenticated");
  });

  it("skips refresh when caller presents an already-superseded access token", async () => {
    authStoreActions.setSession(fakeUser, "tok-new");
    const fetchMock = vi.fn();
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    const ok = await refreshSession("tok-old");
    expect(ok).toBe(true);
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("uses navigator.locks + BroadcastChannel so a second tab skips duplicate refresh", async () => {
    const fetchMock = vi.fn();
    globalThis.fetch = fetchMock as unknown as typeof fetch;

    Object.defineProperty(globalThis, "navigator", {
      value: {
        locks: {
          request: async (_name: string, cb: () => Promise<boolean>) => {
            const otherTab = new FakeBroadcastChannel(AUTH_CHANNEL_NAME);
            otherTab.postMessage({
              type: "session",
              user: fakeUser,
              tokens: { accessToken: "tok-from-tab-a", expiresIn: 900 },
              tabId: "other-tab",
              at: Date.now() + 1,
            });
            otherTab.close();
            return cb();
          },
        },
      },
      configurable: true,
      writable: true,
    });

    const ok = await refreshSession();
    expect(ok).toBe(true);
    expect(fetchMock).not.toHaveBeenCalled();
    expect(useAuthStore.getState().accessToken).toBe("tok-from-tab-a");
  });

  it("propagates logout across tabs via BroadcastChannel", () => {
    applySession(fakeUser, { accessToken: "tok-live", expiresIn: 900 });
    expect(useAuthStore.getState().status).toBe("authenticated");

    const otherTab = new FakeBroadcastChannel(AUTH_CHANNEL_NAME);
    otherTab.postMessage({ type: "logout", tabId: "other-tab", at: Date.now() });
    otherTab.close();

    expect(useAuthStore.getState().status).toBe("guest");
    expect(useAuthStore.getState().accessToken).toBeNull();
    expect(socket.disconnect).toHaveBeenCalled();
  });

  it("broadcasts logout to sibling tabs when logout() is called", async () => {
    globalThis.fetch = vi.fn().mockResolvedValue({ ok: true, status: 200 }) as unknown as typeof fetch;
    applySession(fakeUser, { accessToken: "tok-live", expiresIn: 900 });

    const peer = new FakeBroadcastChannel(AUTH_CHANNEL_NAME);
    const received: unknown[] = [];
    peer.onmessage = (event) => received.push(event.data);

    await logout();
    peer.close();

    expect(useAuthStore.getState().status).toBe("guest");
    expect(received.some((m) => (m as { type?: string }).type === "logout")).toBe(true);
  });

  it("does not drop authenticated state on transient 5xx errors", async () => {
    authStoreActions.setSession(fakeUser, "tok-live");
    globalThis.fetch = vi.fn().mockResolvedValue({
      ok: false,
      status: 503,
    }) as unknown as typeof fetch;

    const ok = await refreshSession();
    expect(ok).toBe(false);
    expect(useAuthStore.getState().status).toBe("authenticated");
    expect(useAuthStore.getState().user?.id).toBe("u1");
  });

  it("clears session on definitive 401 refresh rejection", async () => {
    authStoreActions.setSession(fakeUser, "tok-live");
    globalThis.fetch = vi.fn().mockResolvedValue({
      ok: false,
      status: 401,
    }) as unknown as typeof fetch;

    const ok = await refreshSession();
    expect(ok).toBe(false);
    expect(useAuthStore.getState().status).toBe("guest");
    expect(useAuthStore.getState().accessToken).toBeNull();
  });
});