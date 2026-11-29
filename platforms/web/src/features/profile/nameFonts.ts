import { useCallback, useEffect, useMemo } from "react";
import { useQuery } from "@tanstack/react-query";
import {
  BUILTIN_NAME_FONTS,
  type NameFont,
  type NameFontCatalog,
} from "@orangchat/shared";
import { ApiError, api } from "../../lib/api";

const CACHE_KEY = "oc:name-font-catalog";

export const nameFontCatalogKey = ["profile", "name-fonts"] as const;

const FALLBACK: NameFontCatalog = { rev: "builtin", fonts: [...BUILTIN_NAME_FONTS] };

function readCache(): NameFontCatalog | null {
  try {
    const raw = localStorage.getItem(CACHE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as NameFontCatalog;
    return typeof parsed?.rev === "string" && Array.isArray(parsed.fonts) ? parsed : null;
  } catch {
    return null;
  }
}

function writeCache(catalog: NameFontCatalog) {
  try {
    localStorage.setItem(CACHE_KEY, JSON.stringify(catalog));
  } catch {
  }
}

async function fetchCatalog(): Promise<NameFontCatalog> {
  const cached = readCache();
  const path = cached
    ? `/profile/name-fonts?rev=${encodeURIComponent(cached.rev)}`
    : "/profile/name-fonts";
  try {
    const fresh = await api<NameFontCatalog>(path);
    writeCache(fresh);
    return fresh;
  } catch (error) {
    if (cached && error instanceof ApiError && (error.status === 304 || error.status >= 500)) {
      return cached;
    }
    throw error;
  }
}

function useInjectedStylesheets(fonts: NameFont[]) {
  const urls = useMemo(
    () => [...new Set(fonts.map((f) => f.cssUrl).filter((u): u is string => !!u))].sort(),
    [fonts],
  );
  const key = urls.join("\n");

  useEffect(() => {
    if (!key) return;
    const links = key.split("\n").map((url) => {
      const existing = document.head.querySelector<HTMLLinkElement>(
        `link[data-oc-name-font="${CSS.escape(url)}"]`,
      );
      if (existing) return null;
      const link = document.createElement("link");
      link.rel = "stylesheet";
      link.href = url;
      link.dataset.ocNameFont = url;
      document.head.append(link);
      return link;
    });
    return () => {
      for (const link of links) link?.remove();
    };
  }, [key]);
}

export function useNameFontCatalog(): NameFontCatalog {
  const { data } = useQuery({
    queryKey: nameFontCatalogKey,
    queryFn: fetchCatalog,
    placeholderData: () => readCache() ?? undefined,
    staleTime: 30 * 60_000,
    gcTime: Infinity,
    retry: 1,
  });
  const catalog = data ?? FALLBACK;
  useInjectedStylesheets(catalog.fonts);
  return catalog;
}

export function useNameFonts(): NameFont[] {
  return useNameFontCatalog().fonts;
}

export function useNameFontMap(): Record<string, NameFont> {
  const fonts = useNameFonts();
  return useMemo(() => Object.fromEntries(fonts.map((f) => [f.slug, f])), [fonts]);
}

export interface NameStyleSource {
  nameColor?: number | null;
  nameColorEnd?: number | null;
  nameFont?: string | null;
}

export const nameHex = (color: number) => `#${(color & 0xffffff).toString(16).padStart(6, "0")}`;

export function nameGradient(start: number, end: number): React.CSSProperties {
  return {
    backgroundImage: `linear-gradient(90deg, ${nameHex(start)}, ${nameHex(end)})`,
    WebkitBackgroundClip: "text",
    backgroundClip: "text",
    color: "transparent",
    WebkitTextFillColor: "transparent",
    width: "fit-content",
    maxWidth: "100%",
  };
}

export function nameStyle(
  user: NameStyleSource | null | undefined,
  fonts: Record<string, NameFont>,
): React.CSSProperties | undefined {
  if (!user) return undefined;
  const color = user.nameColor;
  const end = user.nameColorEnd;
  const font = user.nameFont ? fonts[user.nameFont] : undefined;
  if (color == null && !font) return undefined;
  let style: React.CSSProperties = {};
  if (color != null) {
    style = end == null ? { color: nameHex(color) } : nameGradient(color, end);
  }
  if (font) {
    style.fontFamily = `"${font.cssFamily}", var(--oc-font-sans)`;
    if (font.bold === false) style.fontWeight = "normal";
  }
  return style;
}

export function useNameStyle() {
  const fonts = useNameFontMap();
  return useCallback(
    (user: NameStyleSource | null | undefined) => nameStyle(user, fonts),
    [fonts],
  );
}