import { useEffect, useState } from 'react';
import {
  Check,
  Laptop,
  Loader2,
  QrCode as QrCodeIcon,
  ScanLine,
  ShieldCheck,
  Smartphone,
} from 'lucide-react';
import { QR_KIND } from '@orangchat/shared';
import { Button } from '../../components/ui/Button';
import { cn } from '../../lib/cn';
import { qrApprove, qrScan, type QrScanResponse } from '../auth/api';
import { loadIdentity } from '../e2ee/keystore';
import { QrCode } from '../e2ee/QrCode';
import { QrScanner } from '../e2ee/QrScanner';
import { TransferDialog } from '../e2ee/TransferDialog';
import {
  approveQrLoginE2ee,
  beginDesktopInvitation,
  fromBase64Url,
  type PendingInvitation,
} from '../e2ee/transfer';
import { t } from "../../lib/i18n";

interface ParsedSignInCode {
  token: string;
  pairSecret: Uint8Array | null;
}

function parseSignInCode(raw: string): ParsedSignInCode {
  const url = new URL(raw.trim());
  if (url.protocol !== 'orangchat:' || url.hostname !== QR_KIND.signIn) {
    throw new Error('That is not an OrangChat sign-in code.');
  }
  const token = url.searchParams.get('token')?.trim();
  if (!token) throw new Error('This sign-in code is missing its token.');
  const rawPair = url.searchParams.get('p')?.trim();
  let pairSecret: Uint8Array | null = null;
  if (rawPair) {
    try {
      const bytes = fromBase64Url(rawPair);
      if (bytes.length > 0) pairSecret = bytes;
    } catch {
      pairSecret = null;
    }
  }
  return { token, pairSecret };
}

type TabMode = 'approve' | 'link';

export function QrSignInTab() {
  const [mode, setMode] = useState<TabMode>('approve');
  const [hasIdentity, setHasIdentity] = useState<boolean | null>(null);

  const [parsed, setParsed] = useState<ParsedSignInCode | null>(null);
  const [scanInfo, setScanInfo] = useState<QrScanResponse | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [approving, setApproving] = useState(false);
  const [approved, setApproved] = useState(false);
  const [transferredE2ee, setTransferredE2ee] = useState(false);
  const [scannerKey, setScannerKey] = useState(0);

  const [invitation, setInvitation] = useState<PendingInvitation | null>(null);
  const [inviteLoading, setInviteLoading] = useState(false);
  const [inviteError, setInviteError] = useState<string | null>(null);
  const [transferOpen, setTransferOpen] = useState(false);

  useEffect(() => {
    void loadIdentity()
      .then((id) => setHasIdentity(id !== null))
      .catch(() => setHasIdentity(false));
  }, [transferOpen]);

  const generateLinkQr = () => {
    setInviteLoading(true);
    setInviteError(null);
    void beginDesktopInvitation()
      .then((next) => setInvitation(next))
      .catch((cause: Error) =>
        setInviteError(cause.message || 'Could not create a device link code.'),
      )
      .finally(() => setInviteLoading(false));
  };

  useEffect(() => {
    if (mode === 'link' && hasIdentity && !invitation && !inviteLoading && !inviteError) {
      generateLinkQr();
    }
  }, [mode, hasIdentity, invitation, inviteLoading, inviteError]);

  const scan = (raw: string) => {
    setError(null);
    setApproved(false);
    setTransferredE2ee(false);
    try {
      const next = parseSignInCode(raw);
      setApproving(true);
      void qrScan(next.token)
        .then((info) => {
          setParsed(next);
          setScanInfo(info);
        })
        .catch((cause: Error) => {
          setError(cause.message || 'Could not use that sign-in code.');
          setScannerKey((key) => key + 1);
        })
        .finally(() => setApproving(false));
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not read that sign-in code.');
      setScannerKey((key) => key + 1);
    }
  };

  const canAutoTransfer = Boolean(hasIdentity && parsed?.pairSecret && scanInfo?.e2ee);

  const approve = async () => {
    if (!parsed) return;
    setApproving(true);
    setError(null);
    try {
      let e2eePayload = undefined;
      if (canAutoTransfer && scanInfo?.e2ee && parsed.pairSecret) {
        try {
          e2eePayload = (await approveQrLoginE2ee(scanInfo.e2ee, parsed.pairSecret)) ?? undefined;
        } catch {
          e2eePayload = undefined;
        }
      }
      await qrApprove(parsed.token, e2eePayload);
      setTransferredE2ee(Boolean(e2eePayload));
      setApproved(true);
    } catch (cause) {
      setError(cause instanceof Error ? cause.message : 'Could not approve this sign-in.');
    } finally {
      setApproving(false);
    }
  };

  const resetApprove = () => {
    setParsed(null);
    setScanInfo(null);
    setApproved(false);
    setTransferredE2ee(false);
    setError(null);
    setScannerKey((key) => key + 1);
  };

  return (
    <div className="space-y-4">
      <div
        role="tablist"
        aria-label="QR sign-in and device linking"
        className="grid grid-cols-2 border border-border bg-surface-1 p-1"
      >
        <button
          type="button"
          role="tab"
          aria-selected={mode === 'approve'}
          onClick={() => setMode('approve')}
          className={cn(
            'flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium transition-colors',
            mode === 'approve'
              ? 'bg-surface-3 text-ink'
              : 'text-ink-muted hover:text-ink',
          )}
        >
          <ScanLine aria-hidden className="size-3.5" />
          Approve Sign-In
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={mode === 'link'}
          onClick={() => setMode('link')}
          className={cn(
            'flex items-center justify-center gap-1.5 px-3 py-2 text-xs font-medium transition-colors',
            mode === 'link'
              ? 'bg-surface-3 text-ink'
              : 'text-ink-muted hover:text-ink',
          )}
        >
          <QrCodeIcon aria-hidden className="size-3.5" />
          Show Device QR
        </button>
      </div>

      {mode === 'approve' ? (
        approved ? (
          <div className="space-y-4">
            <div className="border border-success/30 bg-success/10 p-4 text-center">
              <Check aria-hidden className="mx-auto size-7 text-success" />
              <p className="mt-2 text-sm font-medium">{t("qrSignInTab.signInApproved")}</p>
              <p className="mt-1 text-xs text-ink-secondary">
                {transferredE2ee
                  ? 'The other device can finish signing in and will receive your encryption keys and verified contacts automatically.'
                  : t("qrSignInTab.theOtherDeviceCanNowFinish")}
              </p>
            </div>
            <Button type="button" variant="secondary" className="w-full" onClick={resetApprove}>
              <ScanLine aria-hidden className="size-4" />
              {t("qrSignInTab.scanAnotherCode")}
            </Button>
          </div>
        ) : parsed ? (
          <div className="space-y-4">
            <div className="space-y-2 border border-border bg-surface-1 p-4">
              <div className="flex items-center gap-2">
                <ShieldCheck aria-hidden className="size-5 text-primary" />
                <p className="text-sm font-medium">{t("qrSignInTab.approveThisSignIn")}</p>
              </div>
              <p className="text-xs text-ink-secondary">
                {t("qrSignInTab.onlyApproveACodeShownOn")}
              </p>
              {(scanInfo?.e2ee?.deviceName || scanInfo?.userAgent || scanInfo?.ip) && (
                <div className="border border-border bg-surface-0 px-3 py-2 text-xs text-ink-secondary">
                  {scanInfo.e2ee?.deviceName && (
                    <p className="font-medium text-ink">{scanInfo.e2ee.deviceName}</p>
                  )}
                  {scanInfo.userAgent && (
                    <p className="truncate text-ink-muted">{scanInfo.userAgent}</p>
                  )}
                  {scanInfo.ip && <p className="font-mono text-[11px] text-ink-muted">{scanInfo.ip}</p>}
                </div>
              )}
              {canAutoTransfer && (
                <p className="flex items-center gap-1.5 text-xs text-success">
                  <ShieldCheck aria-hidden className="size-3.5 shrink-0" />
                  Encryption keys and verified contacts will transfer automatically.
                </p>
              )}
            </div>
            {error && (
              <p role="alert" className="text-sm text-danger">
                {error}
              </p>
            )}
            <div className="flex gap-2">
              <Button
                type="button"
                className="flex-1"
                loading={approving}
                onClick={() => void approve()}
              >
                <ShieldCheck aria-hidden className="size-4" />
                {t("qrSignInTab.approveSignIn")}
              </Button>
              <Button type="button" variant="ghost" disabled={approving} onClick={resetApprove}>
                {t("common.cancel")}
              </Button>
            </div>
          </div>
        ) : (
          <div className="space-y-4">
            <div>
              <p className="text-sm font-medium">{t("qrSignInTab.scanASignInCode")}</p>
              <p className="mt-1 text-sm text-ink-secondary">
                {t("qrSignInTab.pointYourCameraAtTheQr")}
              </p>
            </div>
            <QrScanner key={scannerKey} expect={QR_KIND.signIn} onScan={scan} />
            {approving && (
              <p className="text-xs text-ink-muted">{t("qrSignInTab.checkingSignInCode")}</p>
            )}
            {error && (
              <p role="alert" className="text-sm text-danger">
                {error}
              </p>
            )}
          </div>
        )
      ) : (
        <div className="space-y-4">
          {hasIdentity ? (
            <>
              <div className="border border-border bg-surface-1 p-3">
                <p className="flex items-center gap-2 text-sm font-medium">
                  <Smartphone aria-hidden className="size-4 text-primary" />
                  Link another device to this account
                </p>
                <p className="mt-1 text-xs text-ink-secondary">
                  Scan this QR code or copy the code below on another device to link it with your
                  encryption keys, or open the guided transfer flow.
                </p>
              </div>
              {inviteLoading ? (
                <div className="flex items-center justify-center gap-2 py-10 text-sm text-ink-muted">
                  <Loader2 aria-hidden className="size-5 animate-spin" />
                  Creating link code…
                </div>
              ) : invitation ? (
                <QrCode value={invitation.qr} label="Device link QR code" />
              ) : null}
              {inviteError && (
                <p role="alert" className="text-xs text-danger">
                  {inviteError}
                </p>
              )}
              <div className="flex flex-wrap gap-2">
                <Button
                  type="button"
                  className="flex-1"
                  onClick={() => setTransferOpen(true)}
                >
                  <Laptop aria-hidden className="size-4" />
                  Start guided device link
                </Button>
                <Button
                  type="button"
                  variant="secondary"
                  onClick={generateLinkQr}
                  disabled={inviteLoading}
                >
                  New code
                </Button>
              </div>
            </>
          ) : (
            <div className="space-y-3 border border-border bg-surface-1 p-4">
              <p className="flex items-center gap-2 text-sm font-medium">
                <Laptop aria-hidden className="size-4 text-primary" />
                Add this browser to your encrypted devices
              </p>
              <p className="text-xs text-ink-secondary">
                This browser does not hold your encryption identity yet. Generate a transfer QR
                code and scan or paste it on a device where encryption is already active.
              </p>
              <Button type="button" className="w-full" onClick={() => setTransferOpen(true)}>
                <QrCodeIcon aria-hidden className="size-4" />
                Show QR code for this device
              </Button>
            </div>
          )}

          {transferOpen && (
            <TransferDialog
              open
              onOpenChange={setTransferOpen}
              role={hasIdentity ? 'old' : 'new'}
            />
          )}
        </div>
      )}
    </div>
  );
}