import { useEffect, useRef, useState } from 'react';
import { Camera, CameraOff, ClipboardPaste } from 'lucide-react';
import { qrKindOf, type QrKind } from '@orangchat/shared';
import { Button } from '../../components/ui/Button';
import { t } from "../../lib/i18n";

type Detector = {
  detect: (source: CanvasImageSource) => Promise<{ rawValue: string }[]>;
};

interface BarcodeDetectorCtor {
  new (options?: { formats?: string[] }): Detector;
  getSupportedFormats?: () => Promise<string[]>;
}

function detectorCtor(): BarcodeDetectorCtor | null {
  const ctor = (globalThis as { BarcodeDetector?: BarcodeDetectorCtor }).BarcodeDetector;
  return typeof ctor === 'function' ? ctor : null;
}

function hasMediaDevices(): boolean {
  return typeof navigator !== 'undefined' && typeof navigator.mediaDevices?.getUserMedia === 'function';
}

const KIND_LABEL: Record<QrKind, string> = {
  login: 'sign-in',
  'device-transfer': 'device transfer',
  verify: 'contact verification',
};

export function QrScanner({
  expect,
  onScan,
  onCancel,
}: {
  expect: QrKind;
  onScan: (raw: string) => void;
  onCancel?: () => void;
}) {
  const video = useRef<HTMLVideoElement>(null);
  const canCamera = hasMediaDevices();
  const hasNativeDetector = detectorCtor() !== null;
  const [cameraActive, setCameraActive] = useState(canCamera && hasNativeDetector);
  const [error, setError] = useState<string | null>(null);
  const [pasted, setPasted] = useState('');

  useEffect(() => {
    if (!cameraActive || !canCamera) return;
    const Ctor = detectorCtor();

    let stream: MediaStream | null = null;
    let stopped = false;
    let frame = 0;

    const stop = () => {
      stopped = true;
      cancelAnimationFrame(frame);
      stream?.getTracks().forEach((track) => track.stop());
    };

    void (async () => {
      try {
        stream = await navigator.mediaDevices.getUserMedia({
          video: { facingMode: 'environment' },
        });
        if (stopped) return stop();
        const element = video.current;
        if (!element) return stop();
        element.srcObject = stream;
        await element.play();

        if (!Ctor) return;

        const detector = new Ctor({ formats: ['qr_code'] });
        const tick = async () => {
          if (stopped) return;
          try {
            const found = await detector.detect(element);
            const raw = found[0]?.rawValue;
            if (raw) {
              const kind = qrKindOf(raw);
              if (kind === expect) {
                stop();
                onScan(raw);
                return;
              }
              if (kind !== null) {
                setError(
                  `That is a ${KIND_LABEL[kind]} code. This screen only accepts a ${KIND_LABEL[expect]} code.`,
                );
              }
            }
          } catch {
          }
          frame = requestAnimationFrame(() => void tick());
        };
        frame = requestAnimationFrame(() => void tick());
      } catch {
        setError('This browser would not give OrangChat the camera. Paste the code below instead.');
        setCameraActive(false);
      }
    })();

    return stop;
  }, [expect, cameraActive, canCamera, onScan]);

  const submitManual = (value?: string) => {
    const raw = (value ?? pasted).trim();
    const kind = qrKindOf(raw);
    if (kind === null) {
      setError('That is not an OrangChat code.');
      return;
    }
    if (kind !== expect) {
      setError(
        `That is a ${KIND_LABEL[kind]} code. This screen only accepts a ${KIND_LABEL[expect]} code.`,
      );
      return;
    }
    setError(null);
    onScan(raw);
  };

  const pasteFromClipboard = async () => {
    if (!navigator.clipboard?.readText) return;
    try {
      const text = (await navigator.clipboard.readText()).trim();
      if (!text) return;
      setPasted(text);
      setError(null);
      if (qrKindOf(text) === expect) {
        onScan(text);
      }
    } catch {
      setError('Could not read from clipboard. Paste the code directly into the box below.');
    }
  };

  return (
    <div className="space-y-3">
      {cameraActive && (
        <div className="space-y-1.5">
          <div className="overflow-hidden border border-border bg-black">
            <video
              ref={video}
              muted
              playsInline
              aria-label={t("qrScanner.cameraPreviewForScanningACode")}
              className="aspect-square max-h-64 w-full object-cover"
            />
          </div>
          {!hasNativeDetector && (
            <p className="text-xs text-ink-muted">
              This browser does not expose automatic camera QR decoding. Copy the code from the
              other device and paste it below.
            </p>
          )}
        </div>
      )}

      <div className="space-y-2 border border-border bg-surface-1 p-3">
        <div className="flex items-center justify-between gap-2">
          <label htmlFor="qr-manual" className="block text-xs font-medium text-ink-secondary">
            {t("qrScanner.pasteTheCodeTextInsteadIt")} <code className="font-mono">orangchat://</code>
          </label>
          {typeof navigator !== 'undefined' && typeof navigator.clipboard?.readText === 'function' && (
            <button
              type="button"
              onClick={() => void pasteFromClipboard()}
              className="text-xs font-medium text-primary hover:underline"
            >
              Paste from clipboard
            </button>
          )}
        </div>
        <textarea
          id="qr-manual"
          rows={2}
          value={pasted}
          placeholder={`orangchat://${expect}?...`}
          onChange={(event) => {
            setPasted(event.target.value);
            setError(null);
          }}
          className="w-full border border-border bg-surface-0 p-2 font-mono text-xs text-ink placeholder:text-ink-muted focus:border-primary focus:outline-none"
        />
        <div className="flex flex-wrap items-center gap-2">
          <Button type="button" size="sm" onClick={() => submitManual()} disabled={pasted.trim() === ''}>
            <ClipboardPaste aria-hidden className="size-4" />
            {t("qrScanner.useThisCode")}
          </Button>
          {canCamera && (
            <Button
              type="button"
              size="sm"
              variant="ghost"
              onClick={() => {
                setCameraActive((active) => !active);
                setError(null);
              }}
            >
              {cameraActive ? (
                <>
                  <CameraOff aria-hidden className="size-4" />
                  Hide camera
                </>
              ) : (
                <>
                  <Camera aria-hidden className="size-4" />
                  {t("qrScanner.useTheCamera")}
                </>
              )}
            </Button>
          )}
          {onCancel && (
            <Button type="button" size="sm" variant="ghost" onClick={onCancel}>
              {t("common.cancel")}
            </Button>
          )}
        </div>
      </div>

      {error && (
        <p role="alert" className="text-xs text-danger">
          {error}
        </p>
      )}
    </div>
  );
}