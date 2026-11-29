import { useCallback, useEffect, useRef, useState } from "react";
import { useNavigate } from "react-router-dom";
import { Loader2, RefreshCw, ShieldCheck, Smartphone } from "lucide-react";
import { toBase64 } from "@orangchat/shared";
import { Button } from "../../components/ui/Button";
import { QrCode } from "../e2ee/QrCode";
import {
  beginQrLoginE2ee,
  completeQrLoginE2ee,
  toBase64Url,
  type QrLoginE2eePending,
} from "../e2ee/transfer";
import { qrPoll, qrStart } from "./api";
import { applySession } from "./session";
import { t } from "../../lib/i18n";

const linkFor = (token: string, pairSecret?: Uint8Array) =>
  pairSecret
    ? `orangchat://login?token=${encodeURIComponent(token)}&p=${toBase64Url(pairSecret)}`
    : `orangchat://login?token=${encodeURIComponent(token)}`;

export function QrLogin({ onBack }: { onBack: () => void }) {
  const navigate = useNavigate();
  const [token, setToken] = useState<string | null>(null);
  const [qrUri, setQrUri] = useState<string | null>(null);
  const [phase, setPhase] = useState<
    "loading" | "waiting" | "scanned" | "enrolling" | "expired" | "error"
  >("loading");
  const pendingE2ee = useRef<QrLoginE2eePending | null>(null);

  const begin = useCallback(async () => {
    setPhase("loading");
    setQrUri(null);
    pendingE2ee.current = null;
    try {
      let e2ee: QrLoginE2eePending | null = null;
      try {
        e2ee = await beginQrLoginE2ee();
      } catch {
        e2ee = null;
      }
      pendingE2ee.current = e2ee;

      const started = await qrStart(
        e2ee
          ? {
              ikSigPub: toBase64(e2ee.ikSigPub),
              ikDhPub: toBase64(e2ee.ikDhPub),
              deviceName: e2ee.deviceName,
              platform: e2ee.platform,
            }
          : undefined,
      );
      setToken(started.token);
      setQrUri(linkFor(started.token, e2ee?.pairSecret));
      setPhase("waiting");
    } catch {
      setPhase("error");
    }
  }, []);

  useEffect(() => {
    void begin();
  }, [begin]);

  const savedNavigate = useRef(navigate);
  savedNavigate.current = navigate;
  useEffect(() => {
    if (
      !token ||
      phase === "loading" ||
      phase === "enrolling" ||
      phase === "expired" ||
      phase === "error"
    ) {
      return;
    }
    let stop = false;
    const tick = async () => {
      if (stop) return;
      try {
        const res = await qrPoll(token);
        if (stop) return;
        if (res.status === "approved" && res.session) {
          applySession(res.session.user, res.session.tokens);
          const pending = pendingE2ee.current;
          if (res.e2eeTransfer && pending) {
            setPhase("enrolling");
            try {
              await completeQrLoginE2ee(pending, res.session.user.id, res.e2eeTransfer);
            } catch {
            }
          }
          if (!stop) savedNavigate.current("/app", { replace: true });
          return;
        }
        if (res.status === "expired") {
          setPhase("expired");
          return;
        }
        if (res.status === "scanned") setPhase("scanned");
      } catch {
      }
      if (!stop) timer = window.setTimeout(tick, 2000);
    };
    let timer = window.setTimeout(tick, 2000);
    return () => {
      stop = true;
      window.clearTimeout(timer);
    };
  }, [token, phase]);

  return (
    <div className="flex flex-col items-center gap-4 text-center">
      <div className="relative w-full">
        {qrUri ? (
          <QrCode value={qrUri} label={t("qrLogin.signInQrCode")} />
        ) : (
          <div className="mx-auto flex size-52 items-center justify-center rounded-xl bg-white p-2">
            <div className="size-full animate-pulse rounded-lg bg-surface-3" />
          </div>
        )}
        {phase === "expired" && (
          <div className="absolute inset-0 mx-auto flex size-52 flex-col items-center justify-center gap-2 rounded-xl bg-black/75 text-white">
            <p className="text-sm font-medium">{t("qrLogin.codeExpired")}</p>
            <Button type="button" size="sm" variant="secondary" onClick={() => void begin()}>
              <RefreshCw aria-hidden className="size-4" />
              {t("qrLogin.newCode")}
            </Button>
          </div>
        )}
      </div>

      <div className="space-y-1">
        {phase === "enrolling" ? (
          <p className="flex items-center justify-center gap-1.5 text-sm font-medium text-success">
            <Loader2 aria-hidden className="size-4 animate-spin" />
            Transferring encryption keys…
          </p>
        ) : phase === "scanned" ? (
          <p className="flex items-center justify-center gap-1.5 text-sm font-medium text-primary">
            <Smartphone aria-hidden className="size-4" />
            {t("qrLogin.confirmOnYourPhone")}
          </p>
        ) : (
          <p className="text-sm font-medium">{t("qrLogin.scanWithTheOrangchatApp")}</p>
        )}
        <p className="text-xs text-ink-secondary">
          {t("qrLogin.openOrangchatOnYourPhoneAnd")}
        </p>
        {pendingE2ee.current && phase !== "error" && (
          <p className="flex items-center justify-center gap-1 text-[11px] text-ink-muted">
            <ShieldCheck aria-hidden className="size-3.5 text-success" />
            Verified devices will also transfer encryption keys automatically.
          </p>
        )}
        {phase === "error" && (
          <p role="alert" className="text-xs text-danger">
            {t("qrLogin.couldNotStartQrSignIn")}{" "}
            <button type="button" className="underline" onClick={() => void begin()}>
              {t("qrLogin.tryAgain")}
            </button>
          </p>
        )}
      </div>

      <button type="button" onClick={onBack} className="text-sm text-ink-secondary hover:underline">
        {t("qrLogin.useEmailAndPasswordInstead")}
      </button>
    </div>
  );
}