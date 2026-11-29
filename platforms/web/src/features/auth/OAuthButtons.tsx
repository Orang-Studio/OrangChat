import { useEffect, useMemo, useState, type ComponentType, type SVGProps } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import * as RadixDialog from "@radix-ui/react-dialog";
import { ArrowUpRight, Globe, Loader2, X } from "lucide-react";
import { FcGoogle } from "react-icons/fc";
import { FaApple, FaDiscord, FaFacebook, FaMicrosoft } from "react-icons/fa";
import { getOAuthProviders, type OAuthProviderInfo } from "./api";
import { refreshSession } from "./session";
import { OAUTH_POPUP_MESSAGE } from "./oauthPopup";

interface ProviderSpec {
  id: string;
  label: string;
  Icon: ComponentType<SVGProps<SVGSVGElement>>;
  iconClass?: string;
  defaultNote?: string;
}

const CANONICAL_PROVIDERS: ProviderSpec[] = [
  { id: "google", label: "Google", Icon: FcGoogle },
  { id: "discord", label: "Discord", Icon: FaDiscord, iconClass: "text-[#f5f5f5]" },
  { id: "microsoft", label: "Microsoft", Icon: FaMicrosoft, iconClass: "text-[#f5f5f5]" },
  { id: "facebook", label: "Facebook", Icon: FaFacebook, iconClass: "text-[#f5f5f5]" },
];

interface ResolvedProvider extends ProviderSpec {
  configured: boolean;
  note: string | null;
}

export function OAuthModal({
  open,
  onOpenChange,
  openInNewTab,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  openInNewTab: boolean;
}) {
  const { data, isLoading, isError } = useQuery({
    queryKey: ["oauth-providers"],
    queryFn: getOAuthProviders,
    enabled: open,
    staleTime: 60_000,
    retry: false,
  });

  const providers = useMemo<ResolvedProvider[]>(() => {
    const byId = new Map<string, OAuthProviderInfo>();
    for (const item of data ?? []) {
      byId.set(item.id.toLowerCase(), item);
    }
    return CANONICAL_PROVIDERS.map((spec) => {
      const server = byId.get(spec.id);
      const configured = server
        ? Boolean(server.configured ?? server.enabled ?? false)
        : isError
          ? spec.id === "google" || spec.id === "discord"
          : false;
      const note = server?.note ?? (!configured ? (spec.defaultNote ?? null) : null);
      const label = server?.label ?? server?.name ?? spec.label;
      return {
        ...spec,
        label,
        configured,
        note,
      };
    });
  }, [data, isError]);

  return (
    <RadixDialog.Root open={open} onOpenChange={onOpenChange}>
      <RadixDialog.Portal>
        <RadixDialog.Overlay className="fixed inset-0 z-40 bg-black/75 backdrop-blur-xs" />
        <RadixDialog.Content className="fixed left-1/2 top-1/2 z-50 w-[calc(100vw-2rem)] max-w-[400px] -translate-x-1/2 -translate-y-1/2 border border-[rgba(245,245,245,0.16)] bg-[#0f0f0f] p-6 text-[#f5f5f5] focus:outline-none">
          <div className="flex items-start justify-between gap-4">
            <div>
              <RadixDialog.Title className="text-base font-semibold tracking-tight text-[#f5f5f5]">
                Continue with OAuth
              </RadixDialog.Title>
              <RadixDialog.Description className="mt-1 text-xs text-[rgba(245,245,245,0.55)]">
                Choose an identity provider to sign in to OrangChat.
              </RadixDialog.Description>
            </div>
            <RadixDialog.Close
              aria-label="Close"
              className="-mr-1 -mt-1 p-1.5 text-[rgba(245,245,245,0.5)] transition-colors hover:bg-[rgba(245,245,245,0.08)] hover:text-[#f5f5f5]"
            >
              <X aria-hidden className="size-4" />
            </RadixDialog.Close>
          </div>

          <div className="mt-5 space-y-2">
            {isLoading ? (
              <div className="flex items-center justify-center gap-2 border border-[rgba(245,245,245,0.1)] bg-[#080808] py-8 text-xs text-[rgba(245,245,245,0.55)]">
                <Loader2 aria-hidden className="size-4 animate-spin" />
                Loading providers...
              </div>
            ) : (
              providers.map(({ id, label, Icon, iconClass, configured, note }) =>
                configured ? (
                  <a
                    key={id}
                    href={`/api/auth/oauth/${id}`}
                    target={openInNewTab ? "_blank" : undefined}
                    rel={openInNewTab ? "opener" : undefined}
                    className="flex h-11 w-full items-center justify-between gap-3 border border-[rgba(245,245,245,0.16)] bg-[#080808] px-3.5 text-sm text-[#f5f5f5] transition-colors hover:border-[rgba(245,245,245,0.4)] hover:bg-[rgba(245,245,245,0.06)]"
                  >
                    <span className="flex items-center gap-3">
                      <Icon aria-hidden className={`size-4 shrink-0 ${iconClass ?? ""}`} />
                      <span className="font-medium">Continue with {label}</span>
                    </span>
                    <ArrowUpRight aria-hidden className="size-4 text-[rgba(245,245,245,0.45)]" />
                  </a>
                ) : (
                  <div
                    key={id}
                    title={note ?? `${label} is not configured on this server`}
                    aria-disabled="true"
                    className="flex min-h-11 w-full cursor-not-allowed items-center justify-between gap-3 border border-[rgba(245,245,245,0.08)] bg-[#080808]/60 px-3.5 py-2 text-sm text-[rgba(245,245,245,0.4)]"
                  >
                    <span className="flex min-w-0 items-center gap-3">
                      <Icon aria-hidden className="size-4 shrink-0 opacity-45" />
                      <span className="min-w-0">
                        <span className="block truncate font-medium">{label}</span>
                        {note && (
                          <span className="block truncate text-[11px] text-[rgba(245,245,245,0.35)]">
                            {note}
                          </span>
                        )}
                      </span>
                    </span>
                    <span className="shrink-0 border border-[rgba(245,245,245,0.12)] px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-[rgba(245,245,245,0.4)]">
                      Not configured
                    </span>
                  </div>
                ),
              )
            )}
          </div>
        </RadixDialog.Content>
      </RadixDialog.Portal>
    </RadixDialog.Root>
  );
}

export function OAuthButtons() {
  const navigate = useNavigate();
  const [open, setOpen] = useState(false);
  const openInNewTab = "orangchatDesktop" in window;

  useEffect(() => {
    if (!openInNewTab) return;
    const onMessage = (event: MessageEvent) => {
      if (event.origin !== window.location.origin) return;
      if (event.data?.type !== OAUTH_POPUP_MESSAGE) return;
      setOpen(false);
      if (event.data.ok) {
        void refreshSession().then((ok) =>
          navigate(ok ? "/app" : "/login?error=oauth_failed", { replace: true }),
        );
      } else if (typeof event.data.oauth2fa === "string" && event.data.oauth2fa.length > 0) {
        navigate(`/login?oauth2fa=${encodeURIComponent(event.data.oauth2fa)}`, { replace: true });
      } else {
        const errorCode =
          typeof event.data.error === "string" && event.data.error.length > 0
            ? event.data.error
            : "oauth_failed";
        navigate(`/login?error=${encodeURIComponent(errorCode)}`, { replace: true });
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [navigate, openInNewTab]);

  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className="flex h-10 w-full items-center justify-between gap-2 border border-[rgba(245,245,245,0.16)] bg-[#080808] px-3.5 text-sm font-medium text-[#f5f5f5] transition-colors hover:border-[rgba(245,245,245,0.34)] hover:bg-[rgba(245,245,245,0.06)]"
      >
        <span className="flex items-center gap-2">
          <Globe aria-hidden className="size-4 text-[rgba(245,245,245,0.7)]" />
          Continue with OAuth
        </span>
        <span aria-hidden className="flex items-center gap-1.5 text-[rgba(245,245,245,0.5)]">
          <FcGoogle className="size-3.5 opacity-80" />
          <FaDiscord className="size-3.5" />
          <FaMicrosoft className="size-3" />
          <FaApple className="size-3.5" />
          <FaFacebook className="size-3.5" />
        </span>
      </button>
      <OAuthModal open={open} onOpenChange={setOpen} openInNewTab={openInNewTab} />
    </>
  );
}

export function OAuthDivider() {
  return (
    <div aria-hidden className="my-5 flex items-center gap-3">
      <span className="h-px flex-1 bg-border" />
      <span className="text-xs uppercase tracking-wide text-ink-muted">or</span>
      <span className="h-px flex-1 bg-border" />
    </div>
  );
}