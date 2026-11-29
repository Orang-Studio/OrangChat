import { useEffect, useState } from 'react';
import { Check, Copy } from 'lucide-react';
import { Button } from '../../components/ui/Button';

async function copyText(text: string): Promise<boolean> {
  try {
    if (navigator.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
  }
  try {
    const area = document.createElement('textarea');
    area.value = text;
    area.setAttribute('readonly', '');
    area.style.position = 'fixed';
    area.style.opacity = '0';
    document.body.appendChild(area);
    area.select();
    const ok = document.execCommand('copy');
    document.body.removeChild(area);
    return ok;
  } catch {
    return false;
  }
}

export function QrCode({
  value,
  label,
  copyable = true,
}: {
  value: string;
  label: string;
  copyable?: boolean;
}) {
  const [svg, setSvg] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      const qr = await import('qrcode');
      const rendered = await qr.toString(value, { type: 'svg', margin: 1, width: 208 });
      if (!cancelled) setSvg(rendered);
    })();
    return () => {
      cancelled = true;
    };
  }, [value]);

  useEffect(() => {
    setCopied(false);
  }, [value]);

  const handleCopy = () => {
    void copyText(value).then((ok) => {
      if (!ok) return;
      setCopied(true);
      window.setTimeout(() => setCopied(false), 2000);
    });
  };

  return (
    <div className="flex w-full flex-col items-center gap-2.5">
      <div className="mx-auto flex size-52 items-center justify-center rounded-xl bg-white p-2">
        {svg ? (
          <div
            aria-label={label}
            className="size-full [&>svg]:size-full"
            dangerouslySetInnerHTML={{ __html: svg }}
          />
        ) : (
          <div className="size-full animate-pulse rounded-lg bg-surface-3" />
        )}
      </div>

      {copyable && value && (
        <div className="flex w-full max-w-xs items-center gap-2 border border-border bg-surface-1 px-2.5 py-1.5 text-left">
          <code
            title={value}
            className="min-w-0 flex-1 select-all truncate font-mono text-[11px] text-ink-secondary"
          >
            {value}
          </code>
          <Button
            type="button"
            size="sm"
            variant="secondary"
            className="h-7 shrink-0 px-2 text-xs"
            onClick={handleCopy}
          >
            {copied ? (
              <>
                <Check aria-hidden className="size-3.5 text-success" />
                Copied
              </>
            ) : (
              <>
                <Copy aria-hidden className="size-3.5" />
                Copy code
              </>
            )}
          </Button>
        </div>
      )}
    </div>
  );
}