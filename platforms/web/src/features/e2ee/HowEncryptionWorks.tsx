import { useState } from 'react';
import {
  CircleHelp,
  EyeOff,
  KeyRound,
  Lock,
  ScanLine,
  Smartphone,
  TriangleAlert,
} from 'lucide-react';
import { Dialog, DialogContent } from '../../components/ui/Dialog';
import { cn } from '../../lib/cn';
import { t } from "../../lib/i18n";

const POINTS = [
  [Lock, "howEncryptionWorks.lockTitle", "howEncryptionWorks.lockBody"],
  [KeyRound, "howEncryptionWorks.keyTitle", "howEncryptionWorks.keyBody"],
  [ScanLine, "howEncryptionWorks.checkTitle", "howEncryptionWorks.checkBody"],
  [TriangleAlert, "howEncryptionWorks.changedTitle", "howEncryptionWorks.changedBody"],
  [Smartphone, "howEncryptionWorks.deviceTitle", "howEncryptionWorks.deviceBody"],
  [EyeOff, "howEncryptionWorks.visibleTitle", "howEncryptionWorks.visibleBody"],
] as const;

export function HowEncryptionWorks() {
  return (
    <ul className="space-y-4">
      {POINTS.map(([Icon, title, body]) => (
        <li key={title} className="flex items-center gap-3.5">
          <span className="grid size-11 shrink-0 place-items-center rounded-full bg-primary/10 text-primary">
            <Icon aria-hidden className="size-5" />
          </span>
          <div className="min-w-0 flex-1">
            <p className="text-sm font-semibold text-ink">{t(title)}</p>
            <p className="text-sm text-ink-secondary">{t(body)}</p>
          </div>
        </li>
      ))}
    </ul>
  );
}

export function HowEncryptionWorksDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        title={t("howEncryptionWorks.title")}
        className="max-w-md"
      >
        <div className="mt-4">
          <HowEncryptionWorks />
        </div>
      </DialogContent>
    </Dialog>
  );
}

export function HowEncryptionWorksLink({ className }: { className?: string }) {
  const [open, setOpen] = useState(false);
  return (
    <>
      <button
        type="button"
        onClick={() => setOpen(true)}
        className={cn(
          'inline-flex items-center gap-1.5 text-xs text-ink-muted underline-offset-2 transition-colors hover:text-ink hover:underline',
          className,
        )}
      >
        <CircleHelp aria-hidden className="size-3.5" />
        {t("howEncryptionWorks.howDoesThisWork")}
      </button>
      <HowEncryptionWorksDialog open={open} onOpenChange={setOpen} />
    </>
  );
}