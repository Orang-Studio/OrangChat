import type { PresenceStatus, User } from "@orangchat/shared";
import { cn } from "../lib/cn";
import { deviceLabel, primaryDevice } from "./DeviceIndicators";
import { StatusIcon } from "./StatusIcon";
import { t } from "../lib/i18n";

const STATUS_KEYS = {
  online: "common.online",
  idle: "common.idle",
  dnd: "common.doNotDisturb",
  offline: "common.offline",
} as const;

export function statusLabel(status: PresenceStatus): string {
  return t(STATUS_KEYS[status]);
}

interface AvatarProps {
  user: Pick<User, "displayName" | "avatarUrl"> & Partial<Pick<User, "devices">>;
  status?: PresenceStatus;
  className?: string;
  imgClassName?: string;
  fallbackClassName?: string;
}

export function Avatar({ user, status, className, imgClassName, fallbackClassName }: AvatarProps) {
  const device = primaryDevice(user.devices);
  const label = status
    ? device
      ? `${statusLabel(status)} · ${deviceLabel(device)}`
      : statusLabel(status)
    : "";
  return (
    <span className={cn("relative inline-block size-9 shrink-0 rounded-full", className)}>
      {user.avatarUrl ? (
        <img
          src={user.avatarUrl}
          alt=""
          className={cn("size-full rounded-full object-cover", imgClassName)}
        />
      ) : (
        <span
          aria-hidden
          className={cn(
            "flex size-full items-center justify-center rounded-full bg-primary-soft font-semibold text-primary",
            fallbackClassName,
          )}
        >
          {user.displayName.charAt(0).toUpperCase()}
        </span>
      )}
      {status ? (
        <span
          title={label}
          className="absolute -bottom-0.5 -right-0.5 flex size-[34%] min-h-2.5 min-w-2.5 items-center justify-center rounded-full bg-surface-2"
        >
          <StatusIcon
            status={status}
            mobile={device === "mobile"}
            className={device === "mobile" ? "size-[92%]" : "size-[75%]"}
            label={label}
          />
        </span>
      ) : null}
    </span>
  );
}