import { useEffect, useState } from "react";
import { useMutation } from "@tanstack/react-query";
import { Check, Clock, Copy, Infinity as InfinityIcon } from "lucide-react";
import { getServerCommunityFields } from "../../components/CommunityTagBadge";
import { Button } from "../../components/ui/Button";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { createInvite } from "../servers/api";
import { inviteUrl } from "../servers/invite-url";
import { useServers } from "../servers/queries";
import { t } from "../../lib/i18n";

interface InviteDialogProps {
  serverId: string;
  vanityCode?: string | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function InviteDialog({
  serverId,
  vanityCode: vanityCodeProp,
  open,
  onOpenChange,
}: InviteDialogProps) {
  const [copied, setCopied] = useState(false);
  const [useTemporary, setUseTemporary] = useState(false);
  const { data: servers } = useServers();

  const resolvedVanityCode =
    vanityCodeProp ??
    getServerCommunityFields(servers?.find((s) => s.id === serverId)).vanityCode ??
    null;

  const hasVanity = Boolean(resolvedVanityCode);
  const showingVanity = hasVanity && !useTemporary;

  const mutation = useMutation({
    mutationFn: () => createInvite(serverId, { expiresInSeconds: 7 * 24 * 3600 }),
  });

  const { data, isPending, mutate, reset } = mutation;
  useEffect(() => {
    if (open && !showingVanity && !data && !isPending) mutate();
  }, [open, showingVanity, data, isPending, mutate]);

  const handleOpenChange = (next: boolean) => {
    onOpenChange(next);
    if (!next) {
      setCopied(false);
      setUseTemporary(false);
    }
  };

  const link = showingVanity
    ? inviteUrl(resolvedVanityCode!)
    : data
      ? inviteUrl(data.code)
      : null;

  const copy = async () => {
    if (!link) return;
    await navigator.clipboard.writeText(link);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <Dialog open={open} onOpenChange={handleOpenChange}>
      <DialogContent
        title={t("inviteDialog.invitePeople")}
        description={t("inviteDialog.shareThisLinkItUnfurlsInto")}
      >
        <div className="space-y-3">
          {showingVanity && (
            <div className="flex items-center justify-between gap-2">
              <span className="inline-flex items-center gap-1.5 border border-border-strong bg-surface-3 px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wider text-ink-secondary">
                <InfinityIcon aria-hidden className="size-3" />
                INFINITE · NEVER EXPIRES
              </span>
            </div>
          )}

          {!showingVanity && mutation.isError ? (
            <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
              {mutation.error.message}
            </p>
          ) : (
            <div className="flex items-center gap-2">
              <code className="flex-1 truncate rounded-lg border border-border bg-surface-1 px-3 py-2.5 font-mono text-sm">
                {link ?? "Generating…"}
              </code>
              <Button
                variant="secondary"
                size="icon"
                onClick={() => void copy()}
                disabled={!link}
                aria-label={copied ? "Copied" : "Copy invite link"}
              >
                {copied ? (
                  <Check aria-hidden className="size-4 text-success" />
                ) : (
                  <Copy aria-hidden className="size-4" />
                )}
              </Button>
            </div>
          )}

          {hasVanity && (
            <div className="flex items-center justify-between border-t border-border pt-2.5 text-xs text-ink-muted">
              <span>
                {showingVanity
                  ? "Permanent vanity invite link"
                  : "Temporary invite · expires in 7 days"}
              </span>
              {showingVanity ? (
                <button
                  type="button"
                  onClick={() => {
                    setCopied(false);
                    reset();
                    setUseTemporary(true);
                  }}
                  className="inline-flex items-center gap-1 font-medium text-ink-secondary transition-colors hover:text-ink"
                >
                  <Clock aria-hidden className="size-3.5" />
                  Create temporary link
                </button>
              ) : (
                <button
                  type="button"
                  onClick={() => {
                    setCopied(false);
                    setUseTemporary(false);
                  }}
                  className="inline-flex items-center gap-1 font-medium text-ink-secondary transition-colors hover:text-ink"
                >
                  <InfinityIcon aria-hidden className="size-3.5" />
                  Use permanent link
                </button>
              )}
            </div>
          )}
        </div>
      </DialogContent>
    </Dialog>
  );
}