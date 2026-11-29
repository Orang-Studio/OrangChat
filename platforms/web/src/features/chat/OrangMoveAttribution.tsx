import { cn } from "../../lib/cn";
import { ORANGMOVE_URL } from "../../lib/orangIntegrations";

export function OrangMoveAttribution({ className }: { className?: string }) {
  return (
    <a
      href={ORANGMOVE_URL}
      target="_blank"
      rel="noopener noreferrer"
      onClick={(event) => event.stopPropagation()}
      className={cn(
        "text-[11px] text-ink-muted underline decoration-border-strong underline-offset-2 transition-colors hover:text-ink",
        className,
      )}
    >
      This was made into reality by OrangMove service!
    </a>
  );
}