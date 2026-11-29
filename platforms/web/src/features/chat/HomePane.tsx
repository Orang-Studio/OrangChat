import { Menu } from "lucide-react";
import { useConnectionStore } from "../../stores/connection";
import { panelActions } from "../../stores/panels";
import { LogoMark } from "../../components/LogoMark";
import { useServers } from "../servers/queries";
import { useAppBackground } from "../../lib/appBackground";
import { t } from "../../lib/i18n";

export function HomePane() {
  const status = useConnectionStore((s) => s.status);
  const { data: servers } = useServers();
  const appBackgroundUrl = useAppBackground((s) => s.url);
  const backgroundOpacity = useAppBackground((s) => s.opacity);

  return (
    <div className="relative flex flex-1 flex-col items-center justify-center gap-4 overflow-hidden bg-surface-2 p-6 text-center">
      {appBackgroundUrl && (
        <div aria-hidden className="pointer-events-none absolute inset-0 z-0 overflow-hidden">
          <img
            src={appBackgroundUrl}
            alt=""
            className="h-full w-full object-cover"
            style={{ opacity: backgroundOpacity }}
          />
          <div
            className="absolute inset-0"
            style={{
              background:
                "linear-gradient(180deg, color-mix(in srgb, var(--oc-surface-0) 46%, transparent) 0%, color-mix(in srgb, var(--oc-surface-1) 24%, transparent) 48%, color-mix(in srgb, var(--oc-surface-0) 54%, transparent) 100%)",
            }}
          />
        </div>
      )}
      <button
        type="button"
        onClick={panelActions.openLeft}
        aria-label={t("homePane.openNavigation")}
        className="absolute left-2 top-2 z-10 rounded-lg p-2 text-ink-secondary transition-colors hover:bg-surface-3 hover:text-ink md:hidden"
      >
        <Menu aria-hidden className="size-5" />
      </button>
      <LogoMark className="relative z-10 size-20 drop-shadow-lg" />
      <h1 className="relative z-10 text-2xl font-bold tracking-tight">
        {t("homePane.orang")}<span className="text-primary">{t("homePane.chat")}</span>
      </h1>
      <p className="relative z-10 max-w-sm text-sm text-ink-secondary">
        {servers && servers.length > 0
          ? "Pick a server on the rail or a conversation on the left to jump back in."
          : "No servers yet - hit the + button on the left to create one or join with an invite code."}
      </p>
      {status !== "connected" && (
        <p className="relative z-10 rounded-lg bg-primary-soft px-3 py-1.5 text-xs text-warning">
          {status === "connecting"
            ? "Connecting to the server…"
            : "Offline - reconnecting…"}
        </p>
      )}
    </div>
  );
}