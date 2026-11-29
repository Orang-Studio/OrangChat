import { useMemo, useState } from "react";
import { Check, Download, Palette, Search } from "lucide-react";
import { THEMES, type Theme } from "@orangchat/marketplace";
import { Button } from "../../components/ui/Button";
import { useInstalledTheme } from "../plugins/themes";
import { t, tNodes } from "../../lib/i18n";

function Swatches({ vars }: { vars: Record<string, string> }) {
  return (
    <div className="flex flex-wrap gap-1">
      {Object.values(vars)
        .slice(0, 10)
        .map((color, index) => (
          <span
            key={`${color}-${index}`}
            className="size-5 rounded border border-border"
            style={{ background: color }}
          />
        ))}
    </div>
  );
}

function ThemeCard({ theme }: { theme: Theme }) {
  const installed = useInstalledTheme((state) => state.installed);
  const library = useInstalledTheme((state) => state.library);
  const install = useInstalledTheme((state) => state.install);
  const remove = useInstalledTheme((state) => state.remove);
  const active = installed?.id === theme.id;
  const inLibrary = library.some((item) => item.id === theme.id);

  return (
    <li className="rounded-lg border border-border bg-surface-2 p-3">
      <div className="flex items-start justify-between gap-3">
        <div className="min-w-0">
          <div className="flex items-center gap-2">
            <p className="text-sm font-medium">{theme.name}</p>
            {active && (
              <span className="border border-primary/50 bg-primary-soft px-1.5 py-0.5 font-mono text-[10px] uppercase tracking-wider text-primary">
                Active
              </span>
            )}
          </div>
          <p className="text-xs text-ink-muted">by {theme.authors.join(", ")}</p>
        </div>
        <div className="flex items-center gap-1.5">
          <Button
            type="button"
            size="sm"
            variant={active ? "secondary" : "primary"}
            onClick={() => (active ? remove(theme.id) : install(theme))}
          >
            {active ? (
              <>
                <Check aria-hidden className="size-4" />
                {t("marketplaceThemes.installed")}
              </>
            ) : (
              <>
                <Download aria-hidden className="size-4" />
                {inLibrary ? "Activate" : t("marketplaceThemes.install")}
              </>
            )}
          </Button>
        </div>
      </div>
      {theme.description && <p className="mt-2 text-sm text-ink-secondary">{theme.description}</p>}
      <div className="mt-3">
        <Swatches vars={theme.vars} />
      </div>
    </li>
  );
}

export function MarketplaceThemes() {
  const [query, setQuery] = useState("");
  const filtered = useMemo(() => {
    const normalized = query.trim().toLowerCase();
    if (!normalized) return THEMES;
    return THEMES.filter(
      (theme) =>
        theme.name.toLowerCase().includes(normalized) ||
        theme.description?.toLowerCase().includes(normalized) ||
        theme.authors.some((author) => author.toLowerCase().includes(normalized)),
    );
  }, [query]);

  return (
    <div className="space-y-4">
      <div className="flex items-start gap-3 rounded-lg border border-border bg-surface-2 px-3 py-2.5">
        <Palette aria-hidden className="mt-0.5 size-4 shrink-0 text-ink-secondary" />
        <p className="text-xs text-ink-secondary">
          {tNodes("marketplaceThemes.intro", {
            repo: (
              <a
                href="https://github.com/Orang-Studio/orangchat-marketplace"
                target="_blank"
                rel="noreferrer"
                className="oc-link"
              >
                {t("marketplaceThemes.seeTheMarketplaceRepo")}
              </a>
            ),
          })}
        </p>
      </div>

      <div className="relative">
        <Search
          aria-hidden
          className="pointer-events-none absolute left-3 top-1/2 size-4 -translate-y-1/2 text-ink-muted"
        />
        <input
          aria-label={t("marketplaceThemes.searchThemes")}
          placeholder={t("marketplaceThemes.searchThemes")}
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          className="h-10 w-full rounded-lg border border-border bg-surface-1 pl-9 pr-3 text-sm outline-none focus:border-primary"
        />
      </div>

      {filtered.length === 0 ? (
        <p className="py-8 text-center text-sm text-ink-muted">
          {t("marketplaceThemes.noThemesMatch", { query })}
        </p>
      ) : (
        <ul className="space-y-2">
          {filtered.map((theme) => (
            <ThemeCard key={theme.id} theme={theme} />
          ))}
        </ul>
      )}
    </div>
  );
}