import { Ban, Check, Sparkles } from "lucide-react";
import { cn } from "../../lib/cn";
import {
  PROFILE_EFFECTS,
  type ProfileEffectId,
} from "./profileEffects";
import { ProfileEffectOverlay } from "./ProfileEffectOverlay";

export interface ProfileEffectPickerProps {
  value: ProfileEffectId;
  onChange: (effectId: ProfileEffectId) => void;
  bannerUrl?: string | null;
  accentColor?: string | null;
  disabled?: boolean;
  className?: string;
}

export function ProfileEffectPicker({
  value,
  onChange,
  bannerUrl,
  accentColor,
  disabled = false,
  className,
}: ProfileEffectPickerProps) {
  return (
    <div className={cn("space-y-2.5", className)}>
      <div className="flex items-center justify-between gap-2">
        <div className="flex items-center gap-1.5">
          <Sparkles aria-hidden className="size-3.5 text-primary" />
          <span className="text-xs font-semibold uppercase tracking-wide text-ink-muted">
            Profile Effect
          </span>
        </div>
        {value !== "none" && (
          <button
            type="button"
            disabled={disabled}
            onClick={() => onChange("none")}
            className="text-xs font-medium text-ink-muted transition-colors hover:text-ink disabled:opacity-50"
          >
            Clear effect
          </button>
        )}
      </div>

      <div
        role="radiogroup"
        aria-label="Profile Effect"
        className="grid grid-cols-2 gap-2.5 sm:grid-cols-4"
      >
        {PROFILE_EFFECTS.map((effect) => {
          const selected = value === effect.id;
          return (
            <button
              key={effect.id}
              type="button"
              role="radio"
              aria-checked={selected}
              disabled={disabled}
              onClick={() => onChange(effect.id)}
              title={effect.description}
              className={cn(
                "group relative flex flex-col overflow-hidden rounded-lg border text-left transition-all",
                "focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary focus-visible:ring-offset-1 focus-visible:ring-offset-surface-1",
                "disabled:pointer-events-none disabled:opacity-50",
                selected
                  ? "border-primary bg-primary-soft ring-1 ring-primary/40"
                  : "border-border bg-surface-2 hover:border-border-strong hover:bg-surface-3",
              )}
            >
              <div
                className="relative h-20 w-full overflow-hidden border-b border-border/60"
                style={{
                  background:
                    effect.id === "none" && accentColor
                      ? `linear-gradient(135deg, ${accentColor}33 0%, var(--oc-surface-3) 100%)`
                      : effect.previewBg,
                }}
              >
                {bannerUrl && effect.id !== "none" && (
                  <img
                    src={bannerUrl}
                    alt=""
                    className="size-full object-cover opacity-30"
                  />
                )}

                <div
                  aria-hidden
                  className="pointer-events-none absolute inset-x-2 bottom-2 flex items-center gap-1.5"
                >
                  <span className="size-5 shrink-0 rounded-full border border-white/25 bg-black/45" />
                  <span className="flex flex-1 flex-col gap-1">
                    <span className="h-1.5 w-12 rounded-full bg-white/30" />
                    <span className="h-1 w-8 rounded-full bg-white/15" />
                  </span>
                </div>

                {effect.id === "none" ? (
                  <div className="absolute inset-0 flex items-center justify-center text-ink-muted">
                    <Ban aria-hidden className="size-5 opacity-60" />
                  </div>
                ) : (
                  <ProfileEffectOverlay effectId={effect.id} variant="preview" />
                )}

                {selected && (
                  <span
                    aria-hidden
                    className="absolute right-1.5 top-1.5 z-20 flex size-5 items-center justify-center rounded-full bg-primary text-ink-on-primary shadow"
                  >
                    <Check className="size-3 stroke-[3]" />
                  </span>
                )}
              </div>

              {/* label row */}
              <div className="flex min-w-0 flex-col px-2.5 py-2">
                <span className="flex items-center gap-1.5 truncate text-xs font-semibold text-ink">
                  <span
                    aria-hidden
                    className="size-2 shrink-0 rounded-full"
                    style={{ backgroundColor: effect.accent }}
                  />
                  <span className="truncate">{effect.name}</span>
                </span>
                <span className="mt-0.5 line-clamp-1 text-[11px] leading-tight text-ink-muted">
                  {effect.description}
                </span>
              </div>
            </button>
          );
        })}
      </div>
    </div>
  );
}