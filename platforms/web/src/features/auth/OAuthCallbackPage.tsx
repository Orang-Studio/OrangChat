import { useEffect } from "react";
import { Navigate, useLocation } from "react-router-dom";
import { useAuthStore } from "../../stores/auth";
import { SplashScreen } from "../../components/SplashScreen";
import { refreshSession } from "./session";
import { OAUTH_POPUP_MESSAGE } from "./oauthPopup";

export function OAuthCallbackPage() {
  const status = useAuthStore((s) => s.status);
  const popup = Boolean(window.opener);

  useEffect(() => {
    if (popup) return;
    if (useAuthStore.getState().status === "loading") {
      void refreshSession();
    }
  }, [popup]);

  useEffect(() => {
    if (!popup || !window.opener) return;
    window.opener.postMessage({ type: OAUTH_POPUP_MESSAGE, ok: true }, window.location.origin);
    window.close();
  }, [popup]);

  if (popup) return <SplashScreen />;

  if (status === "authenticated") return <Navigate to="/app" replace />;
  if (status === "guest") return <Navigate to="/login?error=oauth_failed" replace />;
  return <SplashScreen />;
}

export function MobileOAuthCallbackPage() {
  const location = useLocation();
  const params = new URLSearchParams(location.search);
  const token = params.get("token");
  const oauth2fa = params.get("oauth2fa");
  const error = params.get("error");
  const deepLink = token
    ? `orangchat://login?oauthToken=${encodeURIComponent(token)}`
    : oauth2fa
      ? `orangchat://login?oauth2fa=${encodeURIComponent(oauth2fa)}`
      : error
        ? `orangchat://login?oauthError=${encodeURIComponent(error)}`
        : null;

  useEffect(() => {
    if (deepLink) {
      window.location.replace(deepLink);
    }
  }, [deepLink]);

  if (!deepLink) {
    return <Navigate to="/login?error=oauth_failed" replace />;
  }

  return (
    <div className="oc-auth-oranges flex min-h-screen flex-col items-center justify-center gap-4 px-6 text-center">
      <div className="oc-auth-card flex max-w-sm flex-col items-center gap-4 p-6">
        <h1 className="text-lg font-semibold tracking-tight text-[#f5f5f5]">
          Returning to OrangChat
        </h1>
        <p className="text-xs text-[rgba(245,245,245,0.6)]">
          If the OrangChat app didn&apos;t open automatically, tap the button below to finish
          signing in.
        </p>
        <a
          href={deepLink}
          className="inline-flex h-10 w-full items-center justify-center border border-[#f5f5f5] bg-[#f5f5f5] px-5 text-sm font-semibold text-[#0a0a0a] transition-colors hover:border-[#ff7a18] hover:bg-[#ff7a18]"
        >
          Open OrangChat
        </a>
      </div>
    </div>
  );
}