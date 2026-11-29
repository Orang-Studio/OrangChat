import type { ReactNode } from "react";
import { t } from "../../lib/i18n";

interface AuthLayoutProps {
  title: string;
  subtitle?: string;
  children: ReactNode;
  footer?: ReactNode;
}

export function AuthLayout({ title, subtitle, children, footer }: AuthLayoutProps) {
  return (
    <main className="oc-auth-oranges flex min-h-dvh flex-col items-center justify-center gap-6 p-6">
      <div className="flex flex-col items-center gap-1 text-center">
        <span className="text-xl font-semibold tracking-tight text-[#f5f5f5]">
          {t("authLayout.orang")}
          <span className="text-[#ff7a18]">{t("authLayout.chat")}</span>
        </span>
        <span className="font-mono text-[11px] uppercase tracking-[0.08em] text-[rgba(245,245,245,0.4)]">
          oranges.lt
        </span>
      </div>

      <section className="oc-auth-card w-full max-w-[380px] p-6">
        <h1 className="text-lg font-semibold tracking-tight text-[#f5f5f5]">{title}</h1>
        {subtitle && (
          <p className="mt-1 text-xs text-[rgba(245,245,245,0.55)]">{subtitle}</p>
        )}
        <div className="mt-5">{children}</div>
      </section>

      {footer && <div className="text-xs text-[rgba(245,245,245,0.55)]">{footer}</div>}
      <nav
        aria-label={t("authLayout.legal")}
        className="flex flex-wrap justify-center gap-x-4 gap-y-1 font-mono text-[11px] uppercase tracking-[0.04em] text-[rgba(245,245,245,0.38)]"
      >
        <a href="/terms" className="hover:text-[#f5f5f5]">
          {t("authLayout.terms")}
        </a>
        <a href="/privacy" className="hover:text-[#f5f5f5]">
          {t("authLayout.privacy")}
        </a>
        <a href="/cookies" className="hover:text-[#f5f5f5]">
          {t("authLayout.cookies")}
        </a>
        <a href="/guidelines" className="hover:text-[#f5f5f5]">
          {t("authLayout.guidelines")}
        </a>
      </nav>
    </main>
  );
}