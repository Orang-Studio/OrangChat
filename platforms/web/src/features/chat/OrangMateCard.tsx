import { useMemo, useState } from "react";
import { Check, ExternalLink } from "lucide-react";
import { FaChessKnight } from "react-icons/fa";
import { detectChessContent, ORANGMATE_URL } from "../../lib/orangIntegrations";
import { toast } from "../../stores/toasts";

const KIND_LABEL = {
  pgn: "PGN",
  fen: "FEN",
  url: "Game Link",
} as const;

export function OrangMateCard({ content }: { content: string }) {
  const match = useMemo(() => detectChessContent(content), [content]);
  const [copied, setCopied] = useState(false);

  if (!match) return null;

  const openOrangMate = () => {
    void navigator.clipboard?.writeText(match.payload).catch(() => {});
    window.open(ORANGMATE_URL, "_blank", "noopener,noreferrer");
    setCopied(true);
    toast.success("Copied game & opened OrangMate");
    window.setTimeout(() => setCopied(false), 2000);
  };

  return (
    <div className="mt-2 flex max-w-md items-center gap-3 rounded-lg border border-border-strong bg-surface-1 px-3 py-2.5 text-xs">
      <span className="grid size-8 shrink-0 place-items-center rounded border border-border bg-surface-2 text-ink">
        <FaChessKnight aria-hidden className="size-4" />
      </span>
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-1.5">
          <span className="font-semibold text-ink">OrangMate</span>
          <span className="border border-border-strong px-1 py-0.5 font-mono text-[10px] uppercase text-ink-muted">
            {KIND_LABEL[match.kind]}
          </span>
        </div>
        <p className="mt-0.5 truncate font-mono text-[11px] text-ink-secondary" title={match.payload}>
          {match.preview}
        </p>
      </div>
      <button
        type="button"
        onClick={openOrangMate}
        className="inline-flex shrink-0 items-center gap-1.5 rounded border border-border-strong bg-ink px-2.5 py-1.5 text-xs font-medium text-surface-0 transition-opacity hover:opacity-90"
      >
        {copied ? <Check aria-hidden className="size-3.5" /> : <ExternalLink aria-hidden className="size-3.5" />}
        Analyze in OrangMate
      </button>
    </div>
  );
}