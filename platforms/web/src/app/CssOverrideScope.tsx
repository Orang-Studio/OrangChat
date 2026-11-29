import { useLayoutEffect } from "react";
import { useLocation } from "react-router-dom";
import { setPluginsActive } from "../features/plugins/store";
import { setLocalPluginsActive } from "../features/plugins/localPlugins";
import { setInstalledThemeActive } from "../features/plugins/themes";
import { applyCustomCss } from "../lib/customCss";

const FIXED_DESIGN_PATHS = new Set([
  "/",
  "/terms",
  "/privacy",
  "/cookies",
  "/guidelines",
  "/legal-notice",
]);

export function allowsCssOverrides(pathname: string): boolean {
  const normalized = pathname.length > 1 ? pathname.replace(/\/+$/, "") : pathname;
  return !FIXED_DESIGN_PATHS.has(normalized);
}

export function setCssOverridesForPath(pathname: string): void {
  const enabled = allowsCssOverrides(pathname);
  setInstalledThemeActive(enabled);
  setPluginsActive(enabled);
  setLocalPluginsActive(enabled);
  if (!enabled) applyCustomCss(null);
}

export function CssOverrideScope() {
  const { pathname } = useLocation();

  useLayoutEffect(() => {
    setCssOverridesForPath(pathname);
  }, [pathname]);

  return null;
}