import { create } from "zustand";

interface PanelState {
  left: boolean;
  right: boolean;
  desktopAsideOpen: boolean;
}

export const usePanelStore = create<PanelState>(() => ({
  left: false,
  right: false,
  desktopAsideOpen: true,
}));

export const panelActions = {
  openLeft: () => usePanelStore.setState({ left: true, right: false }),
  openRight: () => usePanelStore.setState({ left: false, right: true }),
  toggleRight: () =>
    usePanelStore.setState((s) => ({ left: false, right: !s.right })),
  toggleDesktopAside: () =>
    usePanelStore.setState((s) => ({ desktopAsideOpen: !s.desktopAsideOpen })),
  closeAll: () => usePanelStore.setState({ left: false, right: false }),
};