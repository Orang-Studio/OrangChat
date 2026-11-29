import { useMemo, useState } from "react";
import { Calculator, Film, HardDriveUpload, Loader2, X } from "lucide-react";
import { FaChessKnight } from "react-icons/fa";
import type { Attachment } from "@orangchat/shared";
import { api } from "../../lib/api";
import { cn } from "../../lib/cn";
import { evaluateOrangCalc } from "../../lib/orangCalc";
import {
  detectChessContent,
  detectInstagramUrl,
  INSTADOWNLOAD_URL,
  LARGE_TRANSFER_BYTES,
  ORANGCALC_URL,
  ORANGMATE_URL,
  ORANGMOVE_URL,
  stripInstagramTracking,
  type InstaDownloadResult,
} from "../../lib/orangIntegrations";
import { toast } from "../../stores/toasts";
import type { PendingUpload } from "./ComposerAttachments";

interface ComposerAssistantPopupProps {
  channelId: string;
  draft: string;
  uploads: PendingUpload[];
  hasBackground?: boolean;
  onReplaceDraft: (next: string) => void;
  onAttachExternal: (attachment: Attachment) => void;
}

export function ComposerAssistantPopup({
  channelId,
  draft,
  uploads,
  hasBackground = false,
  onReplaceDraft,
  onAttachExternal,
}: ComposerAssistantPopupProps) {
  const [dismissedCalc, setDismissedCalc] = useState<string | null>(null);
  const [dismissedInsta, setDismissedInsta] = useState<string | null>(null);
  const [dismissedMove, setDismissedMove] = useState<string | null>(null);
  const [dismissedMate, setDismissedMate] = useState<string | null>(null);
  const [instaBusy, setInstaBusy] = useState(false);

  const calc = useMemo(() => evaluateOrangCalc(draft), [draft]);
  const instaUrl = useMemo(() => detectInstagramUrl(draft), [draft]);
  const chess = useMemo(() => detectChessContent(draft), [draft]);

  const largeUploads = useMemo(
    () => uploads.filter((u) => !u.error && (u.ephemeral || u.size >= LARGE_TRANSFER_BYTES)),
    [uploads],
  );
  const moveKey = largeUploads.map((u) => u.key).join(",");

  const showCalc = calc !== null && dismissedCalc !== calc.displayExpr;
  const showInsta = instaUrl !== null && dismissedInsta !== instaUrl;
  const showMove = largeUploads.length > 0 && dismissedMove !== moveKey;
  const showMate = chess !== null && dismissedMate !== chess.payload;

  if (!showCalc && !showInsta && !showMove && !showMate) return null;

  const handleInsertCalc = () => {
    if (!calc) return;
    const next = `${draft.slice(0, calc.start)}${calc.result}${draft.slice(calc.end)}`;
    onReplaceDraft(next);
  };

  const handleConvertInsta = async () => {
    if (!instaUrl || instaBusy) return;
    setInstaBusy(true);
    try {
      const res = await api<InstaDownloadResult>("/integrations/instadownload", {
        method: "POST",
        json: { url: instaUrl, channelId },
      });
      if (res.attachment) {
        onAttachExternal(res.attachment);
        const next = draft
          .replace(instaUrl, "")
          .replace(/[ \t]{2,}/g, " ")
          .trim();
        onReplaceDraft(next);
        setDismissedInsta(instaUrl);
        toast.success("Converted Instagram video attached");
      } else {
        const cleanUrl = res.cleanUrl ?? stripInstagramTracking(instaUrl);
        if (cleanUrl !== instaUrl) {
          onReplaceDraft(draft.replace(instaUrl, cleanUrl));
        }
        setDismissedInsta(cleanUrl);
        toast.info(res.note ?? res.message ?? "Tracking parameters removed from Instagram link.");
      }
    } catch (err) {
      toast.error(err instanceof Error ? err.message : "Failed to convert Instagram video");
    } finally {
      setInstaBusy(false);
    }
  };

  const handleOpenMate = () => {
    if (!chess) return;
    void navigator.clipboard?.writeText(chess.payload).catch(() => {});
    window.open(ORANGMATE_URL, "_blank", "noopener,noreferrer");
    toast.success("Copied game & opened OrangMate");
  };

  const rowClass = cn(
    "flex flex-wrap items-center gap-2 border border-border-strong px-3 py-2 text-xs text-ink",
    hasBackground ? "bg-surface-1/85 backdrop-blur-md dark:bg-[#0f0f0f]/90" : "bg-surface-1",
  );

  const actionButtonClass =
    "inline-flex h-6 shrink-0 items-center gap-1 border border-border-strong bg-ink px-2.5 text-[11px] font-semibold text-surface-0 transition-opacity hover:opacity-90 disabled:opacity-50";

  const learnMoreClass =
    "shrink-0 text-[11px] text-ink-muted underline decoration-border-strong underline-offset-2 transition-colors hover:text-ink";

  const closeButtonClass =
    "shrink-0 p-1 text-ink-muted transition-colors hover:bg-surface-3 hover:text-ink";

  return (
    <div className="mb-1.5 flex flex-col gap-1" role="region" aria-label="Composer assistant">
      {showCalc && calc && (
        <div className={rowClass}>
          <Calculator aria-hidden className="size-3.5 shrink-0 text-ink-secondary" />
          <span className="min-w-0 flex-1 truncate">
            OrangCalc calculated:{" "}
            <span className="font-mono font-medium text-ink">
              {calc.displayExpr} = {calc.result}
            </span>
          </span>
          <div className="flex items-center gap-2">
            <button type="button" onClick={handleInsertCalc} className={actionButtonClass}>
              Insert
            </button>
            <a
              href={ORANGCALC_URL}
              target="_blank"
              rel="noopener noreferrer"
              className={learnMoreClass}
            >
              Learn more
            </a>
            <button
              type="button"
              aria-label="Dismiss OrangCalc suggestion"
              onClick={() => setDismissedCalc(calc.displayExpr)}
              className={closeButtonClass}
            >
              <X aria-hidden className="size-3.5" />
            </button>
          </div>
        </div>
      )}

      {showInsta && instaUrl && (
        <div className={rowClass}>
          <Film aria-hidden className="size-3.5 shrink-0 text-ink-secondary" />
          <span className="min-w-0 flex-1">
            Do you want to convert this Instagram video to a normal video without tracking and end
            credits?
          </span>
          <div className="flex items-center gap-2">
            <button
              type="button"
              disabled={instaBusy}
              onClick={() => void handleConvertInsta()}
              className={actionButtonClass}
            >
              {instaBusy && <Loader2 aria-hidden className="size-3 animate-spin" />}
              Yes
            </button>
            <a
              href={INSTADOWNLOAD_URL}
              target="_blank"
              rel="noopener noreferrer"
              className={learnMoreClass}
            >
              Learn more
            </a>
            <button
              type="button"
              aria-label="Dismiss InstaDownload prompt"
              onClick={() => setDismissedInsta(instaUrl)}
              className={closeButtonClass}
            >
              <X aria-hidden className="size-3.5" />
            </button>
          </div>
        </div>
      )}

      {showMove && (
        <div className={rowClass}>
          <HardDriveUpload aria-hidden className="size-3.5 shrink-0 text-ink-secondary" />
          <span className="min-w-0 flex-1">
            Large file transfer — This was made into reality by OrangMove service!
          </span>
          <div className="flex items-center gap-2">
            <a
              href={ORANGMOVE_URL}
              target="_blank"
              rel="noopener noreferrer"
              className={learnMoreClass}
            >
              Learn more
            </a>
            <button
              type="button"
              aria-label="Dismiss OrangMove notice"
              onClick={() => setDismissedMove(moveKey)}
              className={closeButtonClass}
            >
              <X aria-hidden className="size-3.5" />
            </button>
          </div>
        </div>
      )}

      {showMate && chess && (
        <div className={rowClass}>
          <FaChessKnight aria-hidden className="size-3.5 shrink-0 text-ink-secondary" />
          <span className="min-w-0 flex-1">Chess game detected — Analyze in OrangMate</span>
          <div className="flex items-center gap-2">
            <button type="button" onClick={handleOpenMate} className={actionButtonClass}>
              Open OrangMate
            </button>
            <button
              type="button"
              aria-label="Dismiss OrangMate suggestion"
              onClick={() => setDismissedMate(chess.payload)}
              className={closeButtonClass}
            >
              <X aria-hidden className="size-3.5" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}