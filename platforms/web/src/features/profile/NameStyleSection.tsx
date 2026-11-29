import { useMemo } from "react";
import { Palette } from "lucide-react";
import { NAME_FONT_GROUP_ORDER, type NameFont } from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { t } from "../../lib/i18n";
import { nameGradient, nameHex, useNameFonts } from "./nameFonts";

const PRESETS = [
  0xff6a1a, 0xf43f5e, 0xec4899, 0xa855f7, 0x6366f1, 0x3b82f6, 0x06b6d4, 0x10b981, 0x84cc16,
  0xeab308, 0xf97316, 0x64748b,
];

const GRADIENTS: [number, number][] = [
  [0xff6a1a, 0xf43f5e],
  [0xec4899, 0xa855f7],
  [0x06b6d4, 0x6366f1],
  [0x84cc16, 0x10b981],
  [0xeab308, 0xf97316],
  [0x3b82f6, 0x06b6d4],
  [0xa855f7, 0x3b82f6],
  [0xf43f5e, 0xeab308],
];

const GROUP_LABELS: Record<string, string> = {
  sans: "Sans",
  serif: "Serif",
  mono: "Mono",
  display: "Display",
  handwriting: "Handwriting",
};

interface Props {
  name: string;
  color: number | null;
  onColor: (color: number | null) => void;
  colorEnd: number | null;
  onColorEnd: (color: number | null) => void;
  font: string | null;
  onFont: (font: string | null) => void;
}

function Swatch({
  value,
  fallback,
  onChange,
  label,
}: {
  value: number | null;
  fallback: string;
  onChange: (color: number) => void;
  label: string;
}) {
  return (
    <label
      className="relative size-7 cursor-pointer overflow-hidden rounded-full border border-dashed border-border-strong"
      title={label}
      style={value != null ? { background: nameHex(value), borderStyle: "solid" } : undefined}
    >
      <input
        type="color"
        aria-label={label}
        value={value != null ? nameHex(value) : fallback}
        onChange={(e) => onChange(parseInt(e.target.value.slice(1), 16))}
        className="absolute -inset-2 cursor-pointer opacity-0"
      />
      {value == null && (
        <Palette
          aria-hidden
          className="pointer-events-none absolute inset-0 m-auto size-3.5 text-ink-muted"
        />
      )}
    </label>
  );
}

export function NameStyleSection({
  name,
  color,
  onColor,
  colorEnd,
  onColorEnd,
  font,
  onFont,
}: Props) {
  const fonts = useNameFonts();
  const grouped = useMemo(() => {
    const buckets = new Map<string, NameFont[]>();
    for (const f of fonts) {
      const key = f.group ?? "display";
      const bucket = buckets.get(key);
      if (bucket) bucket.push(f);
      else buckets.set(key, [f]);
    }
    const known = NAME_FONT_GROUP_ORDER.filter((g) => buckets.has(g));
    const extra = [...buckets.keys()].filter((g) => !known.includes(g as never)).sort();
    return [...known, ...extra].map((g) => [g, buckets.get(g) ?? []] as const);
  }, [fonts]);

  const sample = name.trim() || t("userSettingsDialog.yourName");
  const gradient = color != null && colorEnd != null;

  const colorStyle = () =>
    color == null ? {} : gradient ? nameGradient(color, colorEnd) : { color: nameHex(color) };

  const tileStyle = (f: NameFont | null) => ({
    ...colorStyle(),
    ...(f
      ? {
          fontFamily: `"${f.cssFamily}", var(--oc-font-sans)`,
          fontWeight: f.bold === false ? ("normal" as const) : undefined,
        }
      : {}),
  });

  const pickPreset = (preset: number) => {
    onColor(preset);
    onColorEnd(null);
  };

  return (
    <div className="space-y-4">
      <div className="space-y-2">
        <label className="block text-sm font-medium text-ink-secondary">
          {t("userSettingsDialog.nameColor")}
        </label>
        <div className="flex flex-wrap items-center gap-1.5">
          {PRESETS.map((preset) => (
            <button
              key={preset}
              type="button"
              onClick={() => pickPreset(preset)}
              aria-label={nameHex(preset)}
              aria-pressed={color === preset && !gradient}
              style={{ background: nameHex(preset) }}
              className={cn(
                "size-7 rounded-full border-2 transition-transform hover:scale-110",
                color === preset && !gradient ? "border-ink" : "border-transparent",
              )}
            />
          ))}
          <Swatch
            value={null}
            fallback={color != null ? nameHex(color) : "#ff6a1a"}
            onChange={(c) => onColor(c)}
            label={t("userSettingsDialog.customColor")}
          />
          {color != null && (
            <button
              type="button"
              onClick={() => {
                onColor(null);
                onColorEnd(null);
              }}
              className="text-sm text-ink-muted transition-colors hover:text-ink"
            >
              {t("userSettingsDialog.clear")}
            </button>
          )}
        </div>

        <p className="pt-1 text-[11px] font-semibold uppercase tracking-wide text-ink-muted">
          {t("userSettingsDialog.nameGradient")}
        </p>
        <div className="flex flex-wrap items-center gap-1.5">
          {GRADIENTS.map(([from, to]) => {
            const active = color === from && colorEnd === to;
            return (
              <button
                key={`${from}-${to}`}
                type="button"
                onClick={() => {
                  onColor(from);
                  onColorEnd(to);
                }}
                aria-label={`${nameHex(from)} - ${nameHex(to)}`}
                aria-pressed={active}
                style={{
                  backgroundImage: `linear-gradient(90deg, ${nameHex(from)}, ${nameHex(to)})`,
                }}
                className={cn(
                  "h-7 w-12 rounded-full border-2 transition-transform hover:scale-105",
                  active ? "border-ink" : "border-transparent",
                )}
              />
            );
          })}
        </div>

        {color != null && (
          <div className="flex flex-wrap items-center gap-2 pt-1">
            <span className="text-xs text-ink-muted">{t("userSettingsDialog.gradientFrom")}</span>
            <Swatch
              value={color}
              fallback="#ff6a1a"
              onChange={onColor}
              label={t("userSettingsDialog.gradientFrom")}
            />
            <span className="text-xs text-ink-muted">{t("userSettingsDialog.gradientTo")}</span>
            <Swatch
              value={colorEnd}
              fallback={nameHex(color)}
              onChange={onColorEnd}
              label={t("userSettingsDialog.gradientTo")}
            />
            {colorEnd != null && (
              <button
                type="button"
                onClick={() => onColorEnd(null)}
                className="text-sm text-ink-muted transition-colors hover:text-ink"
              >
                {t("userSettingsDialog.clear")}
              </button>
            )}
          </div>
        )}
      </div>

      <div className="space-y-2">
        <label className="block text-sm font-medium text-ink-secondary">
          {t("userSettingsDialog.nameFont")}
        </label>

        <button
          type="button"
          onClick={() => onFont(null)}
          aria-pressed={font === null}
          className={cn(
            "w-full rounded-lg border px-3 py-2 text-left text-sm transition-colors",
            font === null
              ? "border-primary bg-primary-soft"
              : "border-border bg-surface-1 hover:border-border-strong",
          )}
        >
          <span className="font-semibold" style={tileStyle(null)}>
            {sample}
          </span>
          <span className="ml-2 text-xs text-ink-muted">
            {t("userSettingsDialog.appDefaultFont")}
          </span>
        </button>

        {grouped.map(([group, list]) => (
          <div key={group} className="space-y-1.5">
            <p className="text-[11px] font-semibold uppercase tracking-wide text-ink-muted">
              {GROUP_LABELS[group] ?? group}
            </p>
            <div className="grid grid-cols-2 gap-1.5">
              {list.map((f) => (
                <button
                  key={f.slug}
                  type="button"
                  onClick={() => onFont(f.slug)}
                  aria-pressed={font === f.slug}
                  title={f.label}
                  className={cn(
                    "min-w-0 rounded-lg border px-3 py-2 text-left transition-colors",
                    font === f.slug
                      ? "border-primary bg-primary-soft"
                      : "border-border bg-surface-1 hover:border-border-strong",
                  )}
                >
                  <span className="block truncate text-sm font-semibold" style={tileStyle(f)}>
                    {sample}
                  </span>
                  <span className="block truncate text-[11px] text-ink-muted">{f.label}</span>
                </button>
              ))}
            </div>
          </div>
        ))}
      </div>
    </div>
  );
}