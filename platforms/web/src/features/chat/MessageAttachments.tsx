import { useEffect, useRef, useState, type ReactNode } from 'react';
import {
  Download,
  EyeOff,
  FileWarning,
  Loader2,
  Lock,
  Maximize2,
  Paperclip,
  ShieldAlert,
} from 'lucide-react';
import {
  base64ToBytes,
  thumbHashToApproximateAspectRatio,
  type Attachment,
  type SealedAttachmentRef,
} from '@orangchat/shared';
import { Button } from '../../components/ui/Button';
import { cn } from '../../lib/cn';
import {
  MAX_INLINE_SEALED,
  blurDataUrl,
  isSealedThumbnail,
  sealedAttachmentsOf,
  sealedObjectUrl,
  thumbHashDataUrl,
} from '../e2ee/attachments';
import { formatBytes, formatTime, inlineUrl, UPLOADING_ID_PREFIX } from './attachments';
import { AudioPlayer } from './AudioPlayer';
import { ImageLightbox } from './ImageLightbox';
import type { MediaContext } from './MediaSenderBar';
import type { MediaOrigin } from './useMediaZoom';
import { ImageContextMenu } from './ImageContextMenu';
import { VideoLightbox } from './VideoLightbox';
import { OrangMoveAttribution } from './OrangMoveAttribution';
import { useUploadingAttachment } from './uploading';
import { t } from "../../lib/i18n";

const MIN_ASPECT = 0.6;
const MAX_ASPECT = 2;
const DEFAULT_ASPECT = 16 / 9;

const VIDEO_MAX_WIDTH = 384;
const VIDEO_MAX_HEIGHT = 480;

const IMAGE_MAX_WIDTH = 384;
const IMAGE_MAX_HEIGHT = 320;

const measuredImages = new Map<string, { width: number; height: number }>();

function imageBox(width?: number, height?: number) {
  if (!width || !height) return null;
  const scale = Math.min(IMAGE_MAX_WIDTH / width, IMAGE_MAX_HEIGHT / height, 1);
  return { width: Math.round(width * scale), aspect: `${width} / ${height}` };
}

const UNKNOWN_IMAGE_BOX = {
  width: IMAGE_MAX_WIDTH,
  aspect: `${IMAGE_MAX_WIDTH} / ${Math.round(IMAGE_MAX_WIDTH / DEFAULT_ASPECT)}`,
};

function videoBox(width?: number, height?: number) {
  const aspect =
    width && height ? Math.min(MAX_ASPECT, Math.max(MIN_ASPECT, width / height)) : DEFAULT_ASPECT;
  return { aspect, maxWidth: Math.min(VIDEO_MAX_WIDTH, VIDEO_MAX_HEIGHT * aspect) };
}

const isExpired = (a: Attachment) =>
  a.expiresAt !== undefined &&
  a.expiresAt !== null &&
  new Date(a.expiresAt).getTime() <= Date.now();

function expiryLabel(expiresAt: string): string {
  const remainingMs = new Date(expiresAt).getTime() - Date.now();
  if (remainingMs <= 0) return 'Expired';
  const minutes = Math.round(remainingMs / 60_000);
  if (minutes < 1) return 'Expires in under a minute';
  return `Expires in ${minutes} min`;
}

function useExpiryTick(attachments: Attachment[]) {
  const ticking = attachments.some((a) => a.expiresAt && !isExpired(a));
  const [, force] = useState(0);
  useEffect(() => {
    if (!ticking) return;
    const id = setInterval(() => force((n) => n + 1), 30_000);
    return () => clearInterval(id);
  }, [ticking]);
}

function Expired({ attachment }: { attachment: Attachment }) {
  return (
    <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
      <FileWarning aria-hidden className="size-4 shrink-0" />
      <div className="min-w-0">
        <p className="truncate text-xs font-medium line-through">{attachment.filename}</p>
        <p className="text-[11px]">{t("messageAttachments.expiredLargeFilesAreOnlyKept")}</p>
      </div>
    </div>
  );
}

function Flagged({ attachment, context }: { attachment: Attachment; context?: MediaContext }) {
  const [revealed, setRevealed] = useState(false);
  if (revealed) return <Body attachment={attachment} context={context} />;

  return (
    <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
      <ShieldAlert aria-hidden className="size-4 shrink-0 text-danger" />
      <div className="min-w-0 flex-1">
        <p className="text-xs font-medium text-ink">{t("messageAttachments.inappropriateContent")}</p>
        <p className="text-[11px]">
          {t("messageAttachments.hiddenByModeration")}
          {attachment.filename && ` · ${attachment.filename}`}
        </p>
      </div>
      <Button type="button" size="sm" className="shrink-0" onClick={() => setRevealed(true)}>
        {t("messageAttachments.show")}
      </Button>
    </div>
  );
}

function SpoilerShade({ children }: { children: ReactNode }) {
  const [revealed, setRevealed] = useState(false);
  const covered = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (covered.current) covered.current.inert = true;
  }, [revealed]);

  if (revealed) return <>{children}</>;

  return (
    <div className="relative inline-block max-w-full overflow-hidden rounded-xl">
      <div ref={covered} aria-hidden className="pointer-events-none scale-105 select-none blur-xl">
        {children}
      </div>
      <button
        type="button"
        onClick={() => setRevealed(true)}
        className="absolute inset-0 grid place-items-center rounded-xl bg-surface-0/30 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
      >
        <span className="flex items-center gap-1.5 rounded-full bg-surface-0/85 px-3 py-1 text-[11px] font-semibold uppercase tracking-wide text-ink">
          <EyeOff aria-hidden className="size-3.5" />
          {t("messageAttachments.spoiler")}
        </span>
      </button>
    </div>
  );
}

function FileCard({ attachment }: { attachment: Attachment }) {
  return (
    <div className="max-w-sm">
      <a
        href={attachment.url}
        download={attachment.filename}
        className="flex items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 transition-colors hover:border-border-strong"
      >
        <Paperclip aria-hidden className="size-4 shrink-0 text-ink-muted" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-xs font-medium text-ink">{attachment.filename}</p>
          <p className="text-[11px] text-ink-muted">
            {formatBytes(attachment.size)}
            {attachment.expiresAt && ` · ${expiryLabel(attachment.expiresAt)}`}
          </p>
        </div>
        <Download aria-hidden className="size-4 shrink-0 text-ink-muted" />
      </a>
      {attachment.expiresAt && <OrangMoveAttribution className="mt-1 inline-block" />}
    </div>
  );
}

export function ImagePreview({
  attachment,
  context,
}: {
  attachment: Attachment;
  context?: MediaContext;
}) {
  const [broken, setBroken] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [origin, setOrigin] = useState<MediaOrigin | null>(null);
  const thumb = useRef<HTMLImageElement>(null);
  const [, remeasure] = useState(0);

  useEffect(() => {
    setLoaded(Boolean(thumb.current?.complete && thumb.current.naturalWidth > 0));
  }, [attachment.url]);

  if (broken) return <FileCard attachment={attachment} />;

  const placeholder = thumbHashDataUrl(attachment.thumbhash);
  const known =
    attachment.width && attachment.height
      ? { width: attachment.width, height: attachment.height }
      : measuredImages.get(attachment.url);
  let fallbackBox = UNKNOWN_IMAGE_BOX;
  if (!known && attachment.thumbhash) {
    try {
      const ratio = thumbHashToApproximateAspectRatio(base64ToBytes(attachment.thumbhash));
      if (Number.isFinite(ratio) && ratio > 0) {
        const clamped = Math.min(MAX_ASPECT, Math.max(MIN_ASPECT, ratio));
        fallbackBox =
          imageBox(Math.round(IMAGE_MAX_WIDTH), Math.round(IMAGE_MAX_WIDTH / clamped)) ??
          UNKNOWN_IMAGE_BOX;
      }
    } catch {
    }
  }
  const box = imageBox(known?.width, known?.height) ?? fallbackBox;

  return (
    <figure className="max-w-sm">
      <ImageContextMenu attachment={attachment}>
        <button
          type="button"
          onClick={() => {
            setOrigin(thumb.current?.getBoundingClientRect() ?? null);
            setExpanded(true);
          }}
          onContextMenu={(event) => event.stopPropagation()}
          aria-label={`Expand ${attachment.filename}`}
          className="relative block cursor-zoom-in overflow-hidden rounded-xl focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary"
          style={
            placeholder && !loaded
              ? {
                  backgroundImage: `url(${placeholder})`,
                  backgroundSize: 'cover',
                  backgroundPosition: 'center',
                }
              : undefined
          }
        >
          <img
            ref={thumb}
            src={attachment.url}
            alt={attachment.filename}
            width={attachment.width}
            height={attachment.height}
            loading="lazy"
            decoding="async"
            onError={() => setBroken(true)}
            onLoad={(event) => {
              setLoaded(true);
              if (attachment.width && attachment.height) return;
              if (measuredImages.has(attachment.url)) return;
              const { naturalWidth, naturalHeight } = event.currentTarget;
              if (!naturalWidth || !naturalHeight) return;
              if (attachment.url.startsWith('blob:')) return;
              measuredImages.set(attachment.url, {
                width: naturalWidth,
                height: naturalHeight,
              });
              remeasure((n) => n + 1);
            }}
            style={{ width: box.width, aspectRatio: box.aspect }}
            className={cn(
              'rounded-xl border border-border object-contain h-auto max-w-full transition-opacity duration-200',
              !known && !placeholder && 'bg-surface-1',
              placeholder && !loaded ? 'opacity-0' : 'opacity-100',
            )}
          />
        </button>
      </ImageContextMenu>
      <figcaption className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[11px] text-ink-muted">
        <span className="truncate">{attachment.filename}</span>
        {attachment.expiresAt && (
          <>
            <span className="shrink-0 text-warning">· {expiryLabel(attachment.expiresAt)}</span>
            <OrangMoveAttribution className="shrink-0" />
          </>
        )}
      </figcaption>
      {expanded && (
        <ImageLightbox
          attachment={attachment}
          context={context}
          origin={origin}
          open
          onOpenChange={setExpanded}
        />
      )}
    </figure>
  );
}

export function AudioAttachment({ attachment }: { attachment: Attachment }) {
  const [broken, setBroken] = useState(false);
  if (broken) return <FileCard attachment={attachment} />;

  return (
    <AudioPlayer
      attachment={attachment}
      expiryLabel={attachment.expiresAt ? expiryLabel(attachment.expiresAt) : undefined}
      onError={() => setBroken(true)}
    />
  );
}

export function VideoAttachment({
  attachment,
  context,
}: {
  attachment: Attachment;
  context?: MediaContext;
}) {
  const [broken, setBroken] = useState(false);
  const [expanded, setExpanded] = useState(false);
  const [startTime, setStartTime] = useState(0);
  const [playing, setPlaying] = useState(false);
  const [origin, setOrigin] = useState<MediaOrigin | null>(null);
  const frame = useRef<HTMLDivElement>(null);

  if (broken) return <FileCard attachment={attachment} />;

  const expand = (video: HTMLVideoElement | null) => {
    if (video) {
      setStartTime(video.currentTime);
      video.pause();
    }
    setOrigin(frame.current?.getBoundingClientRect() ?? null);
    setExpanded(true);
  };

  const { aspect, maxWidth } = videoBox(attachment.width, attachment.height);
  const thumbPlaceholder = thumbHashDataUrl(attachment.thumbhash);
  const videoPoster = attachment.thumbnailUrl ?? thumbPlaceholder;

  return (
    <figure style={{ maxWidth }}>
      <div
        ref={frame}
        style={{
          aspectRatio: aspect,
          ...(thumbPlaceholder
            ? {
                backgroundImage: `url(${thumbPlaceholder})`,
                backgroundSize: 'cover',
                backgroundPosition: 'center',
              }
            : {}),
        }}
        className="group relative w-full overflow-hidden rounded-xl border border-border bg-black"
      >
        <video
          src={attachment.url}
          poster={videoPoster}
          aria-label={attachment.filename}
          controls
          controlsList="nodownload"
          playsInline
          preload="none"
          onError={() => setBroken(true)}
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onDoubleClick={(event) => expand(event.currentTarget)}
          className="size-full bg-transparent object-contain"
        />
        {!playing && attachment.duration !== undefined && (
          <span className="pointer-events-none absolute bottom-1.5 right-1.5 rounded bg-black/70 px-1.5 py-0.5 text-[10px] font-semibold tabular-nums text-white">
            {formatTime(attachment.duration)}
          </span>
        )}
        <button
          type="button"
          onClick={(event) =>
            expand(
              event.currentTarget.parentElement?.querySelector<HTMLVideoElement>('video') ?? null,
            )
          }
          aria-label={`Expand ${attachment.filename}`}
          className="absolute right-2 top-2 grid size-8 place-items-center rounded-md bg-black/65 text-white opacity-90 transition hover:bg-black/80 focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-primary group-hover:opacity-100"
        >
          <Maximize2 aria-hidden className="size-4" />
        </button>
      </div>
      <figcaption className="mt-0.5 flex flex-wrap items-center gap-x-1.5 gap-y-0.5 text-[11px] text-ink-muted">
        <span className="truncate">{attachment.filename}</span>
        {attachment.expiresAt && (
          <>
            <span className="shrink-0 text-warning">· {expiryLabel(attachment.expiresAt)}</span>
            <OrangMoveAttribution className="shrink-0" />
          </>
        )}
      </figcaption>
      {expanded && (
        <VideoLightbox
          attachment={attachment}
          context={context}
          origin={origin}
          open
          startTime={startTime}
          onOpenChange={setExpanded}
        />
      )}
    </figure>
  );
}

function Body({ attachment, context }: { attachment: Attachment; context?: MediaContext }) {
  const inline = { ...attachment, url: inlineUrl(attachment) };
  if (attachment.contentType.startsWith('image/'))
    return <ImagePreview attachment={inline} context={context} />;
  if (attachment.contentType.startsWith('audio/')) return <AudioAttachment attachment={inline} />;
  if (attachment.contentType.startsWith('video/'))
    return <VideoAttachment attachment={inline} context={context} />;
  return <FileCard attachment={attachment} />;
}

function SealedBody({
  attachment,
  sealed,
  all,
  context,
}: {
  attachment: Attachment;
  sealed: SealedAttachmentRef;
  all: Attachment[];
  context?: MediaContext;
}) {
  const [url, setUrl] = useState<string | null>(null);
  const [failed, setFailed] = useState(false);
  const [wanted, setWanted] = useState(sealed.size <= MAX_INLINE_SEALED);
  const isVideo = sealed.contentType.startsWith('video/');

  const [sharp, setSharp] = useState<string | null>(null);
  const thumbPlaceholder = thumbHashDataUrl(sealed.thumbhash) ?? null;
  const legacyBlur = blurDataUrl(sealed.blur) ?? null;
  const poster = sharp ?? thumbPlaceholder ?? legacyBlur;
  const useLegacyBlurStyle = !sharp && !thumbPlaceholder && Boolean(legacyBlur);
  const box = isVideo ? videoBox(sealed.width, sealed.height) : null;
  const still = isVideo ? null : imageBox(sealed.width, sealed.height);
  const posterFrame = box
    ? { style: { maxWidth: box.maxWidth, aspectRatio: box.aspect }, className: 'w-full' }
    : still
      ? { style: { width: still.width, aspectRatio: still.aspect }, className: 'max-w-full' }
      : { style: undefined, className: 'max-w-sm' };
  useEffect(() => {
    if (!isVideo || !sealed.thumb) return;
    const thumbRow = all.find((a) => a.id === sealed.thumb!.attachmentId);
    if (!thumbRow) return;
    let cancelled = false;
    void sealedObjectUrl(sealed.thumb, thumbRow.url)
      .then((resolved) => !cancelled && setSharp(resolved))
      .catch(() => {
      });
    return () => {
      cancelled = true;
    };
  }, [isVideo, sealed, all]);

  useEffect(() => {
    if (!wanted || url || failed) return;
    let cancelled = false;
    void sealedObjectUrl(sealed, attachment.url)
      .then((resolved) => !cancelled && setUrl(resolved))
      .catch(() => !cancelled && setFailed(true));
    return () => {
      cancelled = true;
    };
  }, [wanted, url, failed, sealed, attachment.url]);

  if (failed) {
    return (
      <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
        <FileWarning aria-hidden className="size-4 shrink-0" />
        <div className="min-w-0">
          <p className="truncate text-xs font-medium">{sealed.filename}</p>
          <p className="text-[11px]">{t("messageAttachments.thisFileCouldNotBeDecrypted")}</p>
        </div>
      </div>
    );
  }

  if (!wanted) {
    if (poster) {
      return (
        <div
          style={posterFrame.style}
          className={cn(
            'relative overflow-hidden rounded-xl border border-border bg-black',
            posterFrame.className,
          )}
        >
          <img
            src={poster}
            alt={sealed.filename}
            className={cn('size-full object-cover', useLegacyBlurStyle && 'scale-105 blur-md')}
          />
          <div className="absolute inset-x-0 bottom-0 flex items-center gap-2 bg-gradient-to-t from-black/70 to-transparent px-3 pb-2 pt-10">
            {sealed.duration != null && (
              <span className="rounded bg-black/60 px-1.5 py-0.5 text-[11px] font-medium text-white">
                {formatTime(sealed.duration)}
              </span>
            )}
            <div className="flex-1" />
            <Button type="button" size="sm" onClick={() => setWanted(true)}>
              {t("messageAttachments.decrypt")}
            </Button>
          </div>
        </div>
      );
    }
    return (
      <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2">
        <Lock aria-hidden className="size-4 shrink-0 text-ink-muted" />
        <div className="min-w-0 flex-1">
          <p className="truncate text-xs font-medium text-ink">{sealed.filename}</p>
          <p className="text-[11px] text-ink-muted">
            {t("messageAttachments.sizeEncrypted", { size: formatBytes(sealed.size) })}
          </p>
        </div>
        <Button type="button" size="sm" className="shrink-0" onClick={() => setWanted(true)}>
          {t("messageAttachments.decrypt")}
        </Button>
      </div>
    );
  }

  if (!url) {
    if (poster) {
      return (
        <div
          style={posterFrame.style}
          className={cn(
            'relative overflow-hidden rounded-xl border border-border bg-black',
            posterFrame.className,
          )}
        >
          <img
            src={poster}
            alt={sealed.filename}
            className={cn('size-full object-cover', useLegacyBlurStyle && 'scale-105 blur-md')}
          />
          <div className="absolute inset-0 flex items-center justify-center bg-black/30">
            <Lock aria-hidden className="size-5 text-white/90" />
          </div>
        </div>
      );
    }
    return (
      <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
        <Lock aria-hidden className="size-4 shrink-0" />
        <p className="truncate text-xs">
          {t("messageAttachments.decryptingFile", { filename: sealed.filename })}
        </p>
      </div>
    );
  }

  return (
    <Body
      context={context}
      attachment={{
        ...attachment,
        url,
        ...(poster ? { thumbnailUrl: poster } : {}),
        ...(sealed.thumbhash ? { thumbhash: sealed.thumbhash } : {}),
        ...(sealed.duration != null ? { duration: sealed.duration } : {}),
        ...(sealed.width != null && sealed.height != null
          ? { width: sealed.width, height: sealed.height }
          : {}),
      }}
    />
  );
}

function Resolved({
  attachment,
  all,
  context,
}: {
  attachment: Attachment;
  all: Attachment[];
  context?: MediaContext;
}) {
  const sealed = sealedAttachmentsOf(attachment.id);
  return sealed ? (
    <SealedBody attachment={attachment} sealed={sealed} all={all} context={context} />
  ) : (
    <Body attachment={attachment} context={context} />
  );
}

function StaticFileCard({ filename, size }: { filename: string; size: number }) {
  return (
    <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
      <Paperclip aria-hidden className="size-4 shrink-0" />
      <div className="min-w-0">
        <p className="truncate text-xs font-medium text-ink">{filename}</p>
        <p className="text-[11px]">{formatBytes(size)}</p>
      </div>
    </div>
  );
}

function UploadingAttachment({ attachment }: { attachment: Attachment }) {
  const entry = useUploadingAttachment(attachment.id.slice(UPLOADING_ID_PREFIX.length));
  const [previewBroken, setPreviewBroken] = useState(false);

  if (!entry) return <StaticFileCard filename={attachment.filename} size={attachment.size} />;
  if (entry.attachment) return <Body attachment={entry.attachment} />;

  if (entry.error) {
    return (
      <div className="flex max-w-sm items-center gap-2 rounded-lg border border-danger bg-surface-1 px-3 py-2">
        <FileWarning aria-hidden className="size-4 shrink-0 text-danger" />
        <div className="min-w-0">
          <p className="truncate text-xs font-medium">{entry.filename}</p>
          <p className="text-[11px] text-danger" title={entry.error}>
            {entry.error}
          </p>
        </div>
      </div>
    );
  }

  if (entry.contentType.startsWith('image/') && entry.preview && !previewBroken) {
    return (
      <figure className="max-w-sm">
        <div className="relative overflow-hidden rounded-xl border border-border">
          <img
            src={entry.preview}
            alt={entry.filename}
            onError={() => setPreviewBroken(true)}
            className="max-h-80 w-auto max-w-full rounded-xl"
          />
          <div className="absolute inset-0 grid place-items-center bg-surface-0/40">
            <span className="flex items-center gap-1.5 rounded-full bg-surface-0/85 px-3 py-1 text-[11px] font-semibold uppercase tracking-wide text-ink">
              <Loader2 aria-hidden className="size-3.5 animate-spin" />
              Uploading
            </span>
          </div>
        </div>
        <figcaption className="mt-0.5 truncate text-[11px] text-ink-muted">
          {entry.filename}
        </figcaption>
      </figure>
    );
  }

  return (
    <div className="flex max-w-sm items-center gap-2 rounded-lg border border-border bg-surface-1 px-3 py-2 text-ink-muted">
      <Loader2 aria-hidden className="size-4 shrink-0 animate-spin" />
      <div className="min-w-0 flex-1">
        <p className="truncate text-xs font-medium text-ink">{entry.filename}</p>
        <p className="text-[11px]">Uploading · {formatBytes(entry.size)}</p>
      </div>
    </div>
  );
}

export function MessageAttachments({
  attachments,
  context,
}: {
  attachments: Attachment[];
  context?: MediaContext;
}) {
  useExpiryTick(attachments);
  const visible = attachments.filter((attachment) => !isSealedThumbnail(attachment.id));
  if (visible.length === 0) return null;

  return (
    <ul className="mt-1.5 flex flex-col gap-1.5">
      {visible.map((a) => (
        <li key={a.id}>
          {a.id.startsWith(UPLOADING_ID_PREFIX) ? (
            a.spoiler ? (
              <SpoilerShade>
                <UploadingAttachment attachment={a} />
              </SpoilerShade>
            ) : (
              <UploadingAttachment attachment={a} />
            )
          ) : a.flagged ? (
            <Flagged attachment={a} context={context} />
          ) : isExpired(a) ? (
            <Expired attachment={a} />
          ) : a.spoiler ? (
            <SpoilerShade>
              <Resolved attachment={a} all={attachments} context={context} />
            </SpoilerShade>
          ) : (
            <Resolved attachment={a} all={attachments} context={context} />
          )}
        </li>
      ))}
    </ul>
  );
}