import { create } from "zustand";

interface DockState {
  channelId: string | null;
}

export const useDockStore = create<DockState>(() => ({ channelId: null }));

export const dockActions = {
  mount(channelId: string) {
    useDockStore.setState({ channelId });
  },
  unmount(channelId: string) {
    useDockStore.setState((s) => (s.channelId === channelId ? { channelId: null } : s));
  },
};