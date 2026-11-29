import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ChevronDown,
  Laptop,
  Lock,
  LockOpen,
  Monitor,
  Plus,
  ShieldAlert,
  Smartphone,
} from "lucide-react";
import type { E2eeDevice } from "@orangchat/shared";
import { Button } from "../../components/ui/Button";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { cn } from "../../lib/cn";
import { formatFullTime, formatShortRelativeTime } from "../../lib/time";
import { useAuthStore } from "../../stores/auth";
import { getMyDevices } from "../e2ee/api";
import { HowEncryptionWorksLink } from "../e2ee/HowEncryptionWorks";
import { enrol, revoke, selfMonitor, verifyList } from "../e2ee/identity";
import { loadIdentity } from "../e2ee/keystore";
import { TransferDialog } from "../e2ee/TransferDialog";
import { KeyErasureSection } from "./KeyErasureSection";
import { t, tCount } from "../../lib/i18n";

const ICONS = {
  web: Monitor,
  desktop: Laptop,
  android: Smartphone,
} as const;

function DeviceCard({
  device,
  isThisDevice,
  onRemove,
}: {
  device: E2eeDevice;
  isThisDevice: boolean;
  onRemove?: () => void;
}) {
  const Icon = ICONS[device.platform] ?? Monitor;
  const revoked = device.revokedAt !== null;
  return (
    <li
      className={cn(
        "flex items-center gap-3 rounded-xl bg-surface-2 p-3",
        isThisDevice && "ring-1 ring-primary/50",
        revoked && "opacity-60",
      )}
    >
      <span className="grid size-10 shrink-0 place-items-center rounded-full bg-surface-3">
        <Icon aria-hidden className="size-5 text-ink-secondary" />
      </span>
      <div className="min-w-0 flex-1">
        <p className="truncate text-sm font-semibold text-ink">{device.name}</p>
        <p className="truncate text-xs text-ink-muted" title={formatFullTime(device.lastSeenAt)}>
          {isThisDevice
            ? t("encryptionTab.thisDevice")
            : revoked
              ? t("encryptionTab.revoked")
              : t("encryptionTab.lastSeenAt", { time: formatShortRelativeTime(device.lastSeenAt) })}
        </p>
      </div>
      {onRemove && (
        <Button size="sm" variant="ghost" className="text-danger hover:text-danger" onClick={onRemove}>
          {t("encryptionTab.remove")}
        </Button>
      )}
    </li>
  );
}

export function EncryptionTab() {
  const queryClient = useQueryClient();
  const userId = useAuthStore((s) => s.user?.id);
  const [error, setError] = useState<string | null>(null);
  const [transferOpen, setTransferOpen] = useState(false);
  const [removeTarget, setRemoveTarget] = useState<E2eeDevice | null>(null);

  const local = useQuery({
    queryKey: ["e2ee", "local"],
    queryFn: () => loadIdentity(),
  });

  const devices = useQuery({
    queryKey: ["e2ee", "devices"],
    queryFn: async () => {
      const list = await getMyDevices();
      if (list.devices.length === 0) return { list, verified: null };
      return { list, verified: await verifyList(list) };
    },
    retry: false,
  });

  const invalidate = () => {
    void queryClient.invalidateQueries({ queryKey: ["e2ee"] });
  };

  const enrolMutation = useMutation({
    mutationFn: () => {
      if (!userId) throw new Error("Not signed in");
      return enrol(userId);
    },
    onSuccess: () => {
      setError(null);
      invalidate();
    },
    onError: (e: Error) => setError(e.message),
  });

  const revokeMutation = useMutation({
    mutationFn: (deviceId: string) => revoke(deviceId),
    onSuccess: () => {
      setError(null);
      setRemoveTarget(null);
      invalidate();
    },
    onError: (e: Error) => setError(e.message),
  });

  const monitorMutation = useMutation({
    mutationFn: () => {
      if (!userId) throw new Error("Not signed in");
      return selfMonitor(userId);
    },
    onSuccess: () => {
      setError(null);
      invalidate();
    },
    onError: (e: Error) => setError(e.message),
  });

  const identity = local.data ?? null;
  const list = devices.data?.list;
  const verifyFailure = devices.error instanceof Error ? devices.error.message : null;
  const active = (list?.devices ?? []).filter((d) => d.revokedAt === null);
  const removed = (list?.devices ?? []).filter((d) => d.revokedAt !== null);
  const hasOtherDevices = active.length > 0;
  const sorted = [...active].sort((a, b) =>
    a.id === identity?.deviceId ? -1 : b.id === identity?.deviceId ? 1 : b.lastSeenAt.localeCompare(a.lastSeenAt),
  );

  const title = identity
    ? t("encryptionTab.heroOnTitle")
    : hasOtherDevices
      ? t("encryptionTab.addThisDevice")
      : t("encryptionTab.heroOffTitle");
  const body = identity
    ? t("encryptionTab.heroOnBody")
    : hasOtherDevices
      ? t("encryptionTab.heroAddBody")
      : t("encryptionTab.heroOffBody");

  return (
    <div className="space-y-6">
      <section
        className={cn(
          "flex flex-col items-center gap-3 rounded-2xl p-6 text-center md:flex-row md:gap-5 md:p-5 md:text-left",
          identity ? "bg-success/10" : "bg-primary/10",
        )}
      >
        <span
          className={cn(
            "grid size-16 shrink-0 place-items-center rounded-full md:size-14",
            identity ? "bg-success/15 text-success" : "bg-primary/15 text-primary",
          )}
        >
          {identity ? <Lock aria-hidden className="size-8 md:size-7" /> : <LockOpen aria-hidden className="size-8 md:size-7" />}
        </span>
        <div className="min-w-0 flex-1 space-y-1">
          <h2 className="text-lg font-bold text-ink">{title}</h2>
          <p className="text-sm leading-relaxed text-ink-secondary">{body}</p>
          <HowEncryptionWorksLink />
        </div>
        {identity ? (
          <Button className="w-full md:w-auto" onClick={() => setTransferOpen(true)}>
            <Plus aria-hidden className="size-4" />
            {t("encryptionTab.addADevice")}
          </Button>
        ) : hasOtherDevices ? (
          <Button className="w-full md:w-auto" onClick={() => setTransferOpen(true)}>
            {t("encryptionTab.addThisDevice")}
          </Button>
        ) : (
          <Button
            className="w-full md:w-auto"
            onClick={() => enrolMutation.mutate()}
            disabled={enrolMutation.isPending}
          >
            {enrolMutation.isPending ? t("encryptionTab.settingUp") : t("encryptionTab.setUp")}
          </Button>
        )}
      </section>

      {(error || verifyFailure) && (
        <div role="alert" className="flex items-start gap-3 rounded-xl bg-danger-soft px-3 py-2.5">
          <ShieldAlert aria-hidden className="mt-0.5 size-5 shrink-0 text-danger" />
          <p className="text-sm">{error ?? verifyFailure}</p>
        </div>
      )}

      <section className="space-y-3">
        <h3 className="text-base font-semibold text-ink">{t("encryptionTab.yourDevices")}</h3>
        {devices.isLoading && <p className="text-sm text-ink-muted">{t("common.loading")}</p>}
        {list && list.devices.length === 0 && (
          <p className="text-sm text-ink-muted">{t("encryptionTab.noDevicesAreEnrolledOnThis")}</p>
        )}
        <ul className="grid gap-2 md:grid-cols-2">
          {sorted.map((device) => (
            <DeviceCard
              key={device.id}
              device={device}
              isThisDevice={device.id === identity?.deviceId}
              onRemove={identity && device.id !== identity.deviceId ? () => setRemoveTarget(device) : undefined}
            />
          ))}
        </ul>
        {removed.length > 0 && (
          <details className="group">
            <summary className="flex cursor-pointer list-none items-center gap-1 text-sm text-ink-muted hover:text-ink">
              <ChevronDown aria-hidden className="size-4 transition-transform group-open:rotate-180" />
              {t("encryptionTab.removedDevices", { count: removed.length })}
            </summary>
            <ul className="mt-2 grid gap-2 md:grid-cols-2">
              {removed.map((device) => (
                <DeviceCard key={device.id} device={device} isThisDevice={false} />
              ))}
            </ul>
          </details>
        )}
      </section>

      <details className="group rounded-xl bg-surface-2">
        <summary className="flex cursor-pointer list-none items-center justify-between px-4 py-3 text-sm font-medium text-ink-secondary hover:text-ink">
          {t("encryptionTab.advanced")}
          <ChevronDown aria-hidden className="size-4 transition-transform group-open:rotate-180" />
        </summary>
        <div className="space-y-5 px-4 pb-4">
          <section className="space-y-2">
            <h4 className="text-sm font-semibold text-ink">{t("encryptionTab.theLogbook")}</h4>
            <p className="text-sm text-ink-muted">{t("encryptionTab.logbookShort")}</p>
            {list?.head && (
              <p className="font-mono text-xs text-ink-muted">
                {tCount("encryptionTab.entriesHead", list.head.seq + 1, {
                  hash: list.head.entryHash.slice(0, 16),
                })}
              </p>
            )}
            <Button
              size="sm"
              variant="secondary"
              onClick={() => monitorMutation.mutate()}
              disabled={monitorMutation.isPending}
            >
              {monitorMutation.isPending ? t("encryptionTab.checkingLogbook") : t("encryptionTab.checkLogbook")}
            </Button>
          </section>
          <KeyErasureSection stuck={hasOtherDevices && !identity} keyed={identity !== null} />
        </div>
      </details>

      {transferOpen && (
        <TransferDialog
          open
          onOpenChange={(next) => {
            setTransferOpen(next);
            if (!next) invalidate();
          }}
          role={identity ? "old" : "new"}
        />
      )}

      <ConfirmDialog
        open={removeTarget !== null}
        onOpenChange={(open) => !open && setRemoveTarget(null)}
        title={t("encryptionTab.removeConfirmTitle", { name: removeTarget?.name ?? "" })}
        description={t("encryptionTab.removeConfirmBody")}
        confirmLabel={t("encryptionTab.remove")}
        danger
        loading={revokeMutation.isPending}
        onConfirm={() => removeTarget && revokeMutation.mutate(removeTarget.id)}
      />
    </div>
  );
}