import { ExternalLink, Gamepad2, Headphones, Music2, Play } from "lucide-react";
import type { UserActivity } from "@orangchat/shared";
import { cn } from "../lib/cn";
import { t } from "../lib/i18n";
import { useNow } from "../lib/useNow";

function isListening(kind: UserActivity["kind"]): boolean {
  return kind === "listening" || kind === "spotify" || kind === "music";
}

function formatElapsed(startedAt: string, now: number): string | null {
  const started = Date.parse(startedAt);
  if (!Number.isFinite(started)) return null;
  return clock(now - started);
}

function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1_000));
  const seconds = total % 60;
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3_600);
  return hours > 0
    ? `${hours}:${minutes.toString().padStart(2, "0")}:${seconds.toString().padStart(2, "0")}`
    : `${minutes}:${seconds.toString().padStart(2, "0")}`;
}

function ElapsedTime({ startedAt, compact }: { startedAt: string; compact: boolean }) {
  const now = useNow();
  const elapsed = formatElapsed(startedAt, now);
  if (!elapsed) return null;
  const label = t("activityStatus.forDuration", { duration: elapsed });
  return compact ? (
    <span className="oc-pf-activity-elapsed"> · {label}</span>
  ) : (
    <span className="oc-pf-activity-elapsed block text-xs">{label}</span>
  );
}

function TrackProgress({ startedAt, endsAt }: { startedAt: number; endsAt: number }) {
  const now = useNow();
  const length = endsAt - startedAt;
  const elapsed = Math.min(Math.max(now - startedAt, 0), length);
  return (
    <span className="oc-pf-activity-progress mt-1 flex items-center gap-2 text-[11px] tabular-nums text-ink-muted">
      <span>{clock(elapsed)}</span>
      <span className="oc-pf-activity-bar h-1 flex-1 overflow-hidden rounded-full bg-surface-1">
        <span
          className="block h-full rounded-full bg-ink-secondary"
          style={{ width: `${(elapsed / length) * 100}%` }}
        />
      </span>
      <span>{clock(length)}</span>
    </span>
  );
}

export function ActivityStatus({
  activities,
  className,
  linked = true,
  compact = true,
}: {
  activities?: UserActivity[];
  className?: string;
  linked?: boolean;
  compact?: boolean;
}) {
  const activity = activities?.find((item) => isListening(item.kind)) ?? activities?.[0];
  if (!activity) return null;
  const listening = isListening(activity.kind);
  const Icon = listening ? Music2 : Gamepad2;
  const ActionIcon = listening ? Headphones : Play;
  const actionLabel = listening ? "Listen along" : "Play along";
  const label = t(listening ? "common.listeningTo" : "common.playing");
  const started = activity.startedAt ? Date.parse(activity.startedAt) : NaN;
  const ends = activity.endsAt ? Date.parse(activity.endsAt) : NaN;
  const hasProgress = Number.isFinite(started) && Number.isFinite(ends) && ends > started;
  const artwork = activity.imageUrl ? (
    <img
      src={activity.imageUrl}
      alt=""
      className={cn(
        "oc-pf-activity-artwork shrink-0 rounded object-cover",
        compact ? "size-4" : "size-16",
      )}
    />
  ) : (
    <span
      className={cn(
        "oc-pf-activity-artwork flex shrink-0 items-center justify-center rounded",
        compact ? "size-4 bg-surface-3" : "size-16 bg-surface-2",
      )}
    >
      <Icon aria-hidden className={cn("oc-pf-activity-icon", compact ? "size-3" : "size-6")} />
    </span>
  );

  if (compact) {
    const compactContent = activity.source ? (
      <>
        <Icon aria-hidden className="oc-pf-activity-icon size-3.5 shrink-0 text-success" />
        <span className="oc-pf-activity-text truncate">
          <span className="oc-pf-activity-name font-medium text-ink-secondary">
            {activity.source}
          </span>
        </span>
      </>
    ) : (
      <>
        {artwork}
        <span className="oc-pf-activity-text truncate">
          {label}{" "}
          <span className="oc-pf-activity-name font-medium text-ink-secondary">
            {activity.name}
          </span>
        </span>
      </>
    );

    const compactClass = cn(
      "flex min-w-0 items-center gap-1.5 text-xs text-ink-muted",
      className,
    );

    return activity.url && linked ? (
      <a
        href={activity.url}
        target="_blank"
        rel="noreferrer"
        title={`${label} ${activity.source ?? activity.name}`}
        data-kind={activity.kind}
        className={cn(compactClass, "hover:text-ink")}
      >
        {compactContent}
      </a>
    ) : (
      <span data-kind={activity.kind} className={compactClass}>
        {compactContent}
      </span>
    );
  }

  return (
    <div
      data-kind={activity.kind}
      className={cn(
        "flex min-w-0 flex-col gap-2.5 rounded-lg bg-surface-3 px-3 py-2.5 text-xs text-ink-muted",
        className,
      )}
    >
      <div className="oc-pf-activity-body flex min-w-0 flex-1 flex-col gap-1.5">
        <span className="oc-pf-activity-label text-xs font-medium text-ink-muted">
          {label}
          {activity.source && <span className="oc-pf-activity-source"> {activity.source}</span>}
        </span>
        <div className="flex min-w-0 items-center gap-2.5">
          {artwork}
          <div className="oc-pf-activity-text oc-pf-activity-meta min-w-0 flex-1">
            <span className="oc-pf-activity-name block truncate text-sm font-semibold text-ink-secondary">
              {activity.name}
            </span>
            {activity.details && (
              <span className="oc-pf-activity-details block truncate text-xs text-ink-muted">
                {activity.details}
              </span>
            )}
            {activity.album && (
              <span className="oc-pf-activity-album block truncate text-xs text-ink-muted">
                {activity.album}
              </span>
            )}
            {hasProgress ? (
              <TrackProgress startedAt={started} endsAt={ends} />
            ) : (
              activity.startedAt && <ElapsedTime startedAt={activity.startedAt} compact={false} />
            )}
          </div>
        </div>
      </div>

      {activity.url && linked && (
        <a
          href={activity.url}
          target="_blank"
          rel="noreferrer"
          className="oc-pf-activity-action inline-flex w-full items-center justify-center gap-1.5 border border-border bg-surface-2 px-2.5 py-1.5 text-xs font-medium text-ink transition-colors hover:border-border-strong hover:bg-surface-1"
        >
          <ActionIcon aria-hidden className="size-3.5 shrink-0" />
          <span>{actionLabel}</span>
          <ExternalLink aria-hidden className="size-3 shrink-0 text-ink-muted" />
        </a>
      )}
    </div>
  );
}