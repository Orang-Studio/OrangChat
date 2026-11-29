import { t } from "../lib/i18n";
export function BotTag({ className = "" }: { className?: string }) {
  return (
    <span
      aria-label={t("botTag.botAccount")}
      className={`shrink-0 rounded bg-primary/15 px-1 py-px text-[10px] font-semibold uppercase leading-tight tracking-wide text-primary ${className}`}
    >
      {t("botTag.bot")}
    </span>
  );
}