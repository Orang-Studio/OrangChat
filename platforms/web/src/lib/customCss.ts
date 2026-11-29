import { useEffect } from "react";
import { useAuthStore } from "../stores/auth";

const STYLE_ID = "oc-custom-css";

export function applyCustomCss(css: string | null | undefined): void {
  let el = document.getElementById(STYLE_ID) as HTMLStyleElement | null;
  if (!css) {
    el?.remove();
    return;
  }
  if (!el) {
    el = document.createElement("style");
    el.id = STYLE_ID;
    document.head.appendChild(el);
  }
  el.textContent = css.replace(/@import\s+(?:url\([^)]*\)|"[^"]*"|'[^']*')[^;]*;?/gi, "");
}

export function useCustomCss(): void {
  const css = useAuthStore((s) => s.user?.customCss);
  useEffect(() => {
    applyCustomCss(css ?? null);
    return () => applyCustomCss(null);
  }, [css]);
}