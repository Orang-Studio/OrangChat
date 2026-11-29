import { useId, useMemo, type CSSProperties, type ReactNode } from "react";
import { Camera, Loader2, Pencil } from "lucide-react";
import type {
  Connection,
  PresenceDevice,
  PresenceStatus,
  ProfileWidget,
  ProfileWidgetDefinition,
  Role,
  UserActivity,
} from "@orangchat/shared";
import { Avatar } from "../../components/Avatar";
import { CommunityTagBadge, type CommunityTag } from "../../components/CommunityTagBadge";
import { RoleIcon, getRoleIcon, roleColorHex } from "../../components/RoleIcon";
import { UserName } from "../../components/UserName";
import { DeviceIndicators } from "../../components/DeviceIndicators";
import { cn } from "../../lib/cn";
import { sanitizeProfileCss } from "../../lib/profileCss";
import { t } from "../../lib/i18n";
import { ProfileWidgets } from "./ProfileWidgetRenderer";
import { ProfileEffectOverlay } from "./ProfileEffectOverlay";
import { extractProfileEffect, type ProfileEffectId } from "./profileEffects";

export interface ProfileCardData {
  displayName: string;
  username: string;
  avatarUrl: string | null;
  bannerUrl: string | null;
  accentColor: number | null;
  nameColor: number | null;
  nameColorEnd: number | null;
  nameFont: string | null;
  pronouns: string | null;
  bio: string | null;
  status?: PresenceStatus;
  devices?: PresenceDevice[];
  activities?: UserActivity[];
  createdAt?: string;
  badges?: readonly string[];
  communityTag?: CommunityTag | null;
  profileWidgets?: ProfileWidget[] | null;
  profileFields?: Record<string, string> | null;
  widgetCatalog?: Record<string, ProfileWidgetDefinition> | null;
  profileCss?: string | null;

  profileEffect?: ProfileEffectId | null;
  connections?: Connection[];
  roles?: Role[];
}

export interface ProfileCardEdit {
  onPickAvatar: () => void;
  onPickBanner: () => void;
  busy?: "avatar" | "banner" | null;
}

const hex = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

function EditOverlay({
  label,
  rounded,
  busy,
  onClick,
}: {
  label: string;
  rounded: "full" | "md";
  busy?: boolean;
  onClick: () => void;
}) {
  return (
    <button
      type="button"
      onClick={onClick}
      aria-label={label}
      title={label}
      className={cn(
        "absolute inset-0 z-10 flex items-center justify-center bg-black/45 text-white opacity-0 transition-opacity",
        "hover:opacity-100 focus-visible:opacity-100 focus-visible:outline-none",
        busy && "opacity-100",
        rounded === "full" ? "rounded-full" : "",
      )}
    >
      {busy ? (
        <Loader2 aria-hidden className="size-5 animate-spin" />
      ) : (
        <Camera aria-hidden className="size-5" />
      )}
    </button>
  );
}

function EditBadge() {
  return (
    <span
      aria-hidden
      className="pointer-events-none absolute right-1 top-1 z-20 flex size-5 items-center justify-center rounded-full bg-surface-2 text-ink shadow ring-1 ring-border"
    >
      <Pencil aria-hidden className="size-3" />
    </span>
  );
}

export function ProfileCard({
  data,
  actions,
  edit,
  headerActions,
  meta,
  onAvatarClick,
  compact = false,
}: {
  data: ProfileCardData;
  actions?: ReactNode;
  edit?: ProfileCardEdit;
  headerActions?: ReactNode;
  meta?: ReactNode;
  onAvatarClick?: () => void;
  compact?: boolean;
}) {
  const accent = data.accentColor != null ? hex(data.accentColor) : undefined;

  const scopeClass = `oc-pf-${useId().replace(/:/g, "-")}`;
  const themeCss = useMemo(
    () => sanitizeProfileCss(data.profileCss, scopeClass),
    [data.profileCss, scopeClass],
  );
  const effectId: ProfileEffectId =
    data.profileEffect !== undefined
      ? (data.profileEffect ?? "none")
      : extractProfileEffect(data.profileCss);

  return (
    <div
      className={cn(
        "oc-profile-card relative isolate overflow-hidden rounded-lg border border-border bg-surface-2 [contain:layout_paint_style]",
        scopeClass,
      )}
      data-status={data.status ?? "offline"}
      data-has-banner={data.bannerUrl ? "true" : "false"}
      data-has-avatar={data.avatarUrl ? "true" : "false"}
      data-profile-effect={effectId}
      style={{ "--oc-pf-accent": accent ?? "var(--oc-surface-4)" } as CSSProperties}
    >
      {themeCss && <style dangerouslySetInnerHTML={{ __html: themeCss }} />}
      <ProfileEffectOverlay effectId={effectId} />
      {headerActions && (
        <div className="oc-pf-header-actions absolute right-2.5 top-2.5 z-20 flex items-center gap-1.5">
          {headerActions}
        </div>
      )}
      <div
        className={cn(
          "oc-pf-banner w-full bg-[var(--oc-pf-accent)]",
          compact ? "h-[90px]" : "h-[112px]",
          edit && "relative isolate cursor-pointer",
        )}
      >
        {data.bannerUrl && (
          <img
            src={data.bannerUrl}
            alt=""
            className="oc-pf-banner-img size-full object-cover"
          />
        )}
        {edit && (
          <>
            <EditOverlay
              label={t("profileCard.changeBanner")}
              rounded="md"
              busy={edit.busy === "banner"}
              onClick={edit.onPickBanner}
            />
            <EditBadge />
          </>
        )}
      </div>
      <div className="oc-pf-inner px-4 pb-4">
        <div className="oc-pf-avatar -mt-[50px] mb-[11px]">
          <span
            className={cn(
              "oc-pf-avatar-frame inline-flex rounded-full bg-surface-2 p-2",
              (edit || onAvatarClick) && "relative cursor-pointer",
            )}
          >
            <Avatar
              user={{
                displayName: data.displayName,
                avatarUrl: data.avatarUrl,
                devices: data.devices,
              }}
              status={data.status}
              className="size-[78px]"
              imgClassName="oc-pf-avatar-img rounded-full"
              fallbackClassName="oc-pf-avatar-fallback rounded-full"
            />
            {onAvatarClick && (
              <button
                type="button"
                onClick={onAvatarClick}
                aria-label={t("profileCard.openFullProfile")}
                title={t("profileCard.openFullProfile")}
                className="absolute inset-0 z-10 rounded-full focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-primary"
              />
            )}
            {edit && (
              <>
                <EditOverlay
                  label={t("profileCard.changeAvatar")}
                  rounded="full"
                  busy={edit.busy === "avatar"}
                  onClick={edit.onPickAvatar}
                />
                <EditBadge />
              </>
            )}
          </span>
        </div>

        <div className="oc-pf-body rounded-lg bg-surface-1 p-3">
          <div className="oc-pf-head flex items-baseline gap-2">
            <UserName
              as="h2"
              user={data}
              name={data.displayName || "-"}
              className="oc-pf-name truncate text-base font-bold"
            />
          </div>
          <div className="oc-pf-identity flex min-w-0 flex-wrap items-center gap-1.5">
            <p className="oc-pf-username truncate text-sm text-ink-secondary">
              @{data.username || "username"}
            </p>
            <CommunityTagBadge tag={data.communityTag} size="sm" interactive={!edit} />
            {data.status && (
              <DeviceIndicators
                status={data.status}
                devices={data.devices ?? []}
                className="oc-pf-devices"
                itemClassName="oc-pf-device"
              />
            )}
          </div>
          {meta && <div className="oc-pf-meta mt-1.5">{meta}</div>}
          {data.roles && data.roles.length > 0 && (
            <div className="oc-pf-roles mt-2 flex flex-wrap gap-1">
              {data.roles.map((role) => {
                const hex = roleColorHex(role.color);
                const icon = getRoleIcon(role);
                return (
                  <span
                    key={role.id}
                    className="inline-flex items-center gap-1 border border-border-strong bg-surface-2 px-1.5 py-0.5 text-[11px] font-medium text-ink"
                  >
                    <span
                      className="size-2 shrink-0 rounded-full"
                      style={{ backgroundColor: hex ?? "var(--oc-ink-muted)" }}
                    />
                    {icon && <RoleIcon icon={icon} color={hex} title={role.name} className="size-3" />}
                    <span className="max-w-[140px] truncate">{role.name}</span>
                  </span>
                );
              })}
            </div>
          )}
          <div className="mt-2">
            <ProfileWidgets data={data} />
          </div>

          {actions && <div className="oc-pf-actions mt-2.5 flex gap-2">{actions}</div>}
        </div>
      </div>
    </div>
  );
}