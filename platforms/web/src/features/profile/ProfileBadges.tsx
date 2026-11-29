import * as Tooltip from "@radix-ui/react-tooltip";
import { badgeAsset, resolveBadges } from "@orangchat/shared";
import { cn } from "../../lib/cn";

export function ProfileBadges({
  badges,
  className,
}: {
  badges: readonly string[];
  className?: string;
}) {
  const resolved = resolveBadges(badges);
  if (resolved.length === 0) return null;

  return (
    <Tooltip.Provider delayDuration={120} skipDelayDuration={150}>
      <div
        role="list"
        aria-label="Badges"
        className={cn(
          "oc-pf-badges inline-flex max-w-full flex-wrap items-center gap-1 rounded-md border border-border/80 bg-surface-2/85 px-1.5 py-1 shadow-xs",
          className,
        )}
      >
        {resolved.map((badge) => {
          const explanation = `${badge.label}: ${badge.description}`;
          const accentHex = `#${badge.color.toString(16).padStart(6, "0")}`;

          return (
            <Tooltip.Root key={badge.id}>
              <Tooltip.Trigger asChild>
                <button
                  type="button"
                  role="listitem"
                  aria-label={explanation}
                  className="group flex size-5 shrink-0 items-center justify-center rounded-sm transition-transform duration-150 hover:scale-110 focus-visible:scale-110 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
                >
                  <img
                    src={badgeAsset(badge.id)}
                    alt=""
                    width={20}
                    height={20}
                    loading="lazy"
                    draggable={false}
                    data-badge={badge.id}
                    className={cn(
                      "oc-pf-badge size-5 shrink-0 select-none object-contain drop-shadow-[0_1px_1px_rgba(0,0,0,0.28)]",
                      `oc-pf-badge-${badge.id.replace(/_/g, "-")}`,
                    )}
                  />
                </button>
              </Tooltip.Trigger>
              <Tooltip.Portal>
                <Tooltip.Content
                  side="top"
                  sideOffset={7}
                  collisionPadding={10}
                  className="oc-menu-surface z-50 max-w-60 rounded-lg border border-border-strong bg-surface-4 px-2.5 py-2 text-left shadow-xl"
                >
                  <div className="flex items-start gap-2">
                    <img
                      src={badgeAsset(badge.id)}
                      alt=""
                      width={20}
                      height={20}
                      draggable={false}
                      className="mt-0.5 size-5 shrink-0 object-contain"
                    />
                    <div className="min-w-0">
                      <div className="flex items-center gap-1.5">
                        <span className="text-xs font-semibold leading-tight text-ink">
                          {badge.label}
                        </span>
                        <span
                          aria-hidden
                          className="size-1.5 shrink-0 rounded-full"
                          style={{ backgroundColor: accentHex }}
                        />
                      </div>
                      <p className="mt-0.5 text-[11px] leading-snug text-ink-secondary">
                        {badge.description}
                      </p>
                    </div>
                  </div>
                  <Tooltip.Arrow className="fill-surface-4" />
                </Tooltip.Content>
              </Tooltip.Portal>
            </Tooltip.Root>
          );
        })}
      </div>
    </Tooltip.Provider>
  );
}