import * as RadixDialog from "@radix-ui/react-dialog";
import { useRef, useState } from "react";
import { Bookmark, Download, Loader2, RotateCcw, X, ZoomIn, ZoomOut } from "lucide-react";
import type { Attachment } from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { formatBytes } from "./attachments";
import { isGif, saveLocalGif, useFavoriteGifs } from "./favoriteGifs";
import { toStillGif } from "./gifEncoder";
import { ImageContextMenu } from "./ImageContextMenu";
import { MediaSenderBar, type MediaContext } from "./MediaSenderBar";
import { useMediaZoom, type MediaOrigin } from "./useMediaZoom";
import { t } from "../../lib/i18n";
const CLICK_ZOOM = 2.5;
const DRAG_THRESHOLD = 4;
function clampOffset(value: number, contentSize: number, containerSize: number): number {
  const max = Math.max(0, (contentSize - containerSize) / 2);
  return Math.min(max, Math.max(-max, value));
}

export function ImageLightbox({
  attachment,
  context,
  origin,
  open,
  onOpenChange,
}: {
  attachment: Attachment;
  context?: MediaContext;
  origin?: MediaOrigin | null;
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  const favoriteGifs = useFavoriteGifs((s) => s.gifs);
  const toggleFavorite = useFavoriteGifs((s) => s.toggle);
  const removeFavorite = useFavoriteGifs((s) => s.remove);
  const gif =
    isGif(attachment.contentType, attachment.filename) && !attachment.url.startsWith("blob:");
  const gifUrl = new URL(attachment.url, window.location.origin).toString();
  const savedEntry = favoriteGifs.find((g) => g.url === gifUrl || g.source === attachment.id);
  const saved = savedEntry !== undefined;
  const [converting, setConverting] = useState(false);
  const [favoriteError, setFavoriteError] = useState<string | null>(null);

  const onFavorite = async () => {
    if (savedEntry) return removeFavorite(savedEntry.url);
    if (gif) return toggleFavorite({ url: gifUrl, label: attachment.filename });
    setConverting(true);
    setFavoriteError(null);
    try {
      const res = await fetch(attachment.url, { credentials: "include" });
      if (!res.ok) throw new Error(t("imageLightbox.loadImageFailed"));
      const label = attachment.filename.replace(/\.[^.]+$/, "") + ".gif";
      await saveLocalGif(await toStillGif(await res.blob()), label, attachment.id);
    } catch (err) {
      setFavoriteError(err instanceof Error ? err.message : t("imageLightbox.saveAsGifFailed"));
    } finally {
      setConverting(false);
    }
  };
  const [transform, setTransform] = useState({ scale: 1, x: 0, y: 0 });
  const [dragging, setDragging] = useState(false);
  const [natural, setNatural] = useState<{ w: number; h: number } | null>(null);
  const scale = transform.scale;
  const zoom = useMediaZoom(origin);
  const containerRef = useRef<HTMLDivElement>(null);
  const imgRef = useRef<HTMLImageElement>(null);
  const drag = useRef<{ x: number; y: number; panX: number; panY: number; moved: boolean } | null>(
    null,
  );

  const zoomAt = (clientX: number, clientY: number, targetScale: number) => {
    const container = containerRef.current;
    const img = imgRef.current;
    if (!container || !img) return;
    const rect = container.getBoundingClientRect();
    const k = targetScale / transform.scale;
    const x = clampOffset(
      (1 - k) * (clientX - (rect.left + rect.width / 2)) + k * transform.x,
      img.offsetWidth * targetScale,
      rect.width,
    );
    const y = clampOffset(
      (1 - k) * (clientY - (rect.top + rect.height / 2)) + k * transform.y,
      img.offsetHeight * targetScale,
      rect.height,
    );
    setTransform({ scale: targetScale, x, y });
  };

  const onImgPointerDown = (e: React.PointerEvent<HTMLImageElement>) => {
    if (e.button !== 0) return;
    e.stopPropagation();
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = { x: e.clientX, y: e.clientY, panX: transform.x, panY: transform.y, moved: false };
  };

  const onImgPointerMove = (e: React.PointerEvent<HTMLImageElement>) => {
    const state = drag.current;
    if (!state) return;
    const dx = e.clientX - state.x;
    const dy = e.clientY - state.y;
    if (!state.moved && (Math.abs(dx) > DRAG_THRESHOLD || Math.abs(dy) > DRAG_THRESHOLD)) {
      state.moved = true;
      setDragging(true);
    }
    if (!state.moved || transform.scale <= 1) return;
    const container = containerRef.current;
    const img = imgRef.current;
    if (!container || !img) return;
    const rect = container.getBoundingClientRect();
    setTransform((t) => ({
      ...t,
      x: clampOffset(state.panX + dx, img.offsetWidth * t.scale, rect.width),
      y: clampOffset(state.panY + dy, img.offsetHeight * t.scale, rect.height),
    }));
  };

  const onImgPointerUp = (e: React.PointerEvent<HTMLImageElement>) => {
    e.stopPropagation();
    const state = drag.current;
    drag.current = null;
    setDragging(false);
    if (!state) return;
    if (state.moved) return;
    if (transform.scale > 1) {
      setTransform({ scale: 1, x: 0, y: 0 });
    } else {
      zoomAt(e.clientX, e.clientY, CLICK_ZOOM);
    }
  };

  const onImgPointerCancel = () => {
    drag.current = null;
    setDragging(false);
  };

  return (
    <RadixDialog.Root open={open} onOpenChange={onOpenChange}>
      <RadixDialog.Portal>
        <RadixDialog.Overlay className="oc-backdrop fixed inset-0 z-40 bg-black/80" />
        <RadixDialog.Content
          aria-describedby={undefined}
          className="fixed inset-0 z-50 flex flex-col focus:outline-none"
          onCloseAutoFocus={(e) => e.preventDefault()}
        >
          <RadixDialog.Title className="sr-only">{attachment.filename}</RadixDialog.Title>

           <div className="oc-chrome-top absolute inset-x-0 top-0 z-10 flex items-center gap-3 bg-black/40 px-4 py-2.5 text-white">
            <div className="min-w-0 flex-1">
              <p className="truncate text-sm font-medium">{attachment.filename}</p>
              {attachment.size > 0 && (
                <p className="text-[11px] text-white/60">{formatBytes(attachment.size)}</p>
              )}
            </div>
            <button
              type="button"
              aria-pressed={saved}
              aria-label={t(saved ? "imageLightbox.removeFavouriteGif" : gif ? "imageLightbox.favouriteGif" : "imageLightbox.saveAsGif")}
              title={favoriteError ?? undefined}
              disabled={converting}
              onClick={() => void onFavorite()}
              className={cn(
                "flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors hover:bg-white/15 disabled:opacity-60",
                favoriteError && "text-red-300",
              )}
            >
              {converting ? (
                <Loader2 aria-hidden className="size-4 animate-spin" />
              ) : (
                <Bookmark aria-hidden className={`size-4 ${saved ? "fill-current" : ""}`} />
              )}
              {t(saved ? "imageLightbox.favourited" : gif ? "imageLightbox.favourite" : "imageLightbox.saveAsGif")}
            </button>
            <button
              type="button"
              aria-label={t("imageLightbox.zoomOut")}
              disabled={scale <= 1}
              onClick={() => setTransform((t) => ({ scale: Math.max(1, t.scale - 0.5), x: 0, y: 0 }))}
              className="rounded-lg p-1.5 transition-colors hover:bg-white/15 disabled:opacity-40"
            >
              <ZoomOut aria-hidden className="size-4" />
            </button>
            <button
              type="button"
              aria-label={t("imageLightbox.resetZoom")}
              disabled={scale === 1}
              onClick={() => setTransform({ scale: 1, x: 0, y: 0 })}
              className="rounded-lg p-1.5 transition-colors hover:bg-white/15 disabled:opacity-40"
            >
              <RotateCcw aria-hidden className="size-4" />
            </button>
            <button
              type="button"
              aria-label={t("imageLightbox.zoomIn")}
              disabled={scale >= 4}
              onClick={() => setTransform((t) => ({ scale: Math.min(4, t.scale + 0.5), x: 0, y: 0 }))}
              className="rounded-lg p-1.5 transition-colors hover:bg-white/15 disabled:opacity-40"
            >
              <ZoomIn aria-hidden className="size-4" />
            </button>
            <a
              href={attachment.url}
              download={attachment.filename}
              aria-label={`Download ${attachment.filename}`}
              className="flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 text-xs font-medium transition-colors hover:bg-white/15"
            >
              <Download aria-hidden className="size-4" />
              {t("common.download")}
            </a>
            <RadixDialog.Close
              aria-label={t("common.close")}
              className="rounded-lg p-1.5 transition-colors hover:bg-white/15"
            >
              <X aria-hidden className="size-4" />
            </RadixDialog.Close>
          </div>

           <div
             ref={containerRef}
             className={cn(
               "absolute inset-0 flex items-center justify-center p-4 pt-16",
               context && "pb-32",
             )}
            onClick={() => onOpenChange(false)}
          >
            <div
              ref={zoom.ref}
              className="flex max-h-full max-w-full"
              style={natural ? { aspectRatio: `${natural.w} / ${natural.h}` } : undefined}
            >
              <ImageContextMenu attachment={attachment}>
                <img
                  ref={imgRef}
                  src={attachment.url}
                  alt={attachment.filename}
                  draggable={false}
                  onLoad={(e) => {
                    setNatural({ w: e.currentTarget.naturalWidth, h: e.currentTarget.naturalHeight });
                    zoom.onReady();
                  }}
                  onClick={(e) => e.stopPropagation()}
                  onContextMenu={(e) => e.stopPropagation()}
                  onDragStart={(e) => e.preventDefault()}
                  onPointerDown={onImgPointerDown}
                  onPointerMove={onImgPointerMove}
                  onPointerUp={onImgPointerUp}
                  onPointerCancel={onImgPointerCancel}
                  className={cn(
                    "max-h-full max-w-full touch-none select-none object-contain transition-transform",
                    scale > 1 ? (dragging ? "cursor-grabbing" : "cursor-grab") : "cursor-zoom-in",
                  )}
                  style={{
                    transform: `translate(${transform.x}px, ${transform.y}px) scale(${transform.scale})`,
                    transitionDuration: dragging ? "0ms" : "220ms",
                  }}
                />
              </ImageContextMenu>
            </div>
          </div>

          {context && (
            <MediaSenderBar
              context={context}
              className="oc-chrome-bottom absolute inset-x-0 bottom-0 z-10"
            />
          )}
        </RadixDialog.Content>
      </RadixDialog.Portal>
    </RadixDialog.Root>
  );
}