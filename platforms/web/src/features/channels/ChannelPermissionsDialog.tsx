import { useEffect, useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Check, Loader2, RotateCcw, Slash, X } from "lucide-react";
import {
  Permissions,
  parsePermissions,
  serializePermissions,
  type Channel,
  type ChannelOverwrite,
  type PermissionName,
  type Role,
} from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { RoleIcon, getRoleIcon, roleColorHex } from "../../components/RoleIcon";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import {
  deleteChannelRolePermission,
  listChannelPermissions,
  putChannelRolePermission,
} from "./api";

const CHANNEL_PERMISSION_GROUPS: [string, PermissionName[]][] = [
  ["General", ["VIEW_CHANNEL", "MANAGE_CHANNELS", "MANAGE_ROLES"]],
  [
    "Text",
    [
      "SEND_MESSAGES",
      "EMBED_LINKS",
      "ATTACH_FILES",
      "ADD_REACTIONS",
      "MENTION_EVERYONE",
      "MANAGE_MESSAGES",
      "READ_MESSAGE_HISTORY",
    ],
  ],
  [
    "Voice",
    [
      "CONNECT",
      "SPEAK",
      "VIDEO",
      "SCREEN_SHARE",
      "MUTE_MEMBERS",
      "DEAFEN_MEMBERS",
      "MOVE_MEMBERS",
    ],
  ],
];

const ALL_CHANNEL_PERMS = CHANNEL_PERMISSION_GROUPS.flatMap(([, names]) => names).reduce(
  (acc, name) => acc | Permissions[name],
  0n,
);

const permLabel = (name: PermissionName) =>
  name.charAt(0) + name.slice(1).toLowerCase().replaceAll("_", " ");

type PermState = "deny" | "inherit" | "allow";

interface ChannelPermissionsDialogProps {
  channel: Channel | null;
  roles: Role[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

export function ChannelPermissionsDialog({
  channel,
  roles,
  open,
  onOpenChange,
}: ChannelPermissionsDialogProps) {
  const client = useQueryClient();
  const sortedRoles = useMemo(() => {
    const everyone = roles.filter((r) => r.name === "@everyone");
    const others = roles
      .filter((r) => r.name !== "@everyone")
      .sort((a, b) => b.position - a.position);
    return [...everyone, ...others];
  }, [roles]);

  const defaultRoleId = sortedRoles[0]?.id ?? null;
  const [selectedRoleId, setSelectedRoleId] = useState<string | null>(defaultRoleId);
  const [allow, setAllow] = useState<bigint>(0n);
  const [deny, setDeny] = useState<bigint>(0n);

  const channelId = channel?.id;
  const queryKey = ["channel-permissions", channelId] as const;

  const { data: overwrites, isLoading, isError, error } = useQuery({
    queryKey,
    queryFn: () => listChannelPermissions(channelId!),
    enabled: open && Boolean(channelId),
  });

  useEffect(() => {
    if (!open) return;
    if (!selectedRoleId || !sortedRoles.some((r) => r.id === selectedRoleId)) {
      setSelectedRoleId(defaultRoleId);
    }
  }, [open, selectedRoleId, sortedRoles, defaultRoleId]);

  const activeOverwrite: ChannelOverwrite | undefined = useMemo(
    () => overwrites?.find((ow) => ow.type === "role" && ow.targetId === selectedRoleId),
    [overwrites, selectedRoleId],
  );

  useEffect(() => {
    if (!open) return;
    setAllow(activeOverwrite ? parsePermissions(activeOverwrite.allow) : 0n);
    setDeny(activeOverwrite ? parsePermissions(activeOverwrite.deny) : 0n);
  }, [open, selectedRoleId, activeOverwrite]);

  const selectedRole = sortedRoles.find((r) => r.id === selectedRoleId) ?? null;

  const setBitState = (bit: bigint, next: PermState) => {
    if (next === "allow") {
      setAllow((prev) => prev | bit);
      setDeny((prev) => prev & ~bit);
    } else if (next === "deny") {
      setDeny((prev) => prev | bit);
      setAllow((prev) => prev & ~bit);
    } else {
      setAllow((prev) => prev & ~bit);
      setDeny((prev) => prev & ~bit);
    }
  };

  const getBitState = (bit: bigint): PermState => {
    if ((allow & bit) === bit) return "allow";
    if ((deny & bit) === bit) return "deny";
    return "inherit";
  };

  const saveMutation = useMutation({
    mutationFn: async () => {
      if (!channelId || !selectedRoleId) return;
      if (allow === 0n && deny === 0n) {
        if (activeOverwrite) {
          await deleteChannelRolePermission(channelId, selectedRoleId);
        }
        return;
      }
      await putChannelRolePermission(
        channelId,
        selectedRoleId,
        serializePermissions(allow),
        serializePermissions(deny),
      );
    },
    onSuccess: () => {
      void client.invalidateQueries({ queryKey });
      toast.success("Channel permissions saved");
    },
    onError: (err) => toast.error(errorMessage(err, "Couldn't save channel permissions")),
  });

  const resetMutation = useMutation({
    mutationFn: async () => {
      if (!channelId || !selectedRoleId) return;
      if (activeOverwrite) {
        await deleteChannelRolePermission(channelId, selectedRoleId);
      }
    },
    onSuccess: () => {
      setAllow(0n);
      setDeny(0n);
      void client.invalidateQueries({ queryKey });
      toast.success("Role override reset");
    },
    onError: (err) => toast.error(errorMessage(err, "Couldn't reset role override")),
  });

  if (!channel) return null;

  const initialAllow = activeOverwrite ? parsePermissions(activeOverwrite.allow) : 0n;
  const initialDeny = activeOverwrite ? parsePermissions(activeOverwrite.deny) : 0n;
  const dirty = allow !== initialAllow || deny !== initialDeny;
  const busy = saveMutation.isPending || resetMutation.isPending;

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        title="Channel permissions"
        className="oc-settings-oranges max-w-[720px] rounded-none border border-border-strong bg-surface-0 p-5 shadow-none md:p-6"
      >
        <p className="mb-4 font-mono text-[11px] uppercase tracking-[0.14em] text-ink-muted">
          CHANNEL // #{channel.name ?? "channel"}
        </p>

        {isLoading ? (
          <div className="flex items-center justify-center gap-2 py-12 text-sm text-ink-muted">
            <Loader2 aria-hidden className="size-4 animate-spin" />
            <span>Loading permissions...</span>
          </div>
        ) : isError ? (
          <p role="alert" className="border border-danger/40 bg-danger/10 px-3 py-2 text-sm text-danger">
            {error instanceof Error ? error.message : "Failed to load permissions"}
          </p>
        ) : (
          <div className="flex flex-col gap-4 md:flex-row">
            <div className="w-full shrink-0 space-y-0.5 md:w-44">
              <p className="mb-1.5 font-mono text-[10px] font-semibold uppercase tracking-[0.12em] text-ink-muted">
                ROLES
              </p>
              <div className="max-h-72 space-y-0.5 overflow-y-auto pr-0.5">
                {sortedRoles.map((role) => {
                  const hasOverride = overwrites?.some(
                    (ow) => ow.type === "role" && ow.targetId === role.id,
                  );
                  const icon = getRoleIcon(role);
                  const hex = roleColorHex(role.color);
                  return (
                    <button
                      key={role.id}
                      type="button"
                      onClick={() => setSelectedRoleId(role.id)}
                      className={cn(
                        "flex w-full items-center gap-2 border px-2.5 py-1.5 text-left text-sm transition-colors",
                        selectedRoleId === role.id
                          ? "border-ink bg-surface-3 text-ink"
                          : "border-transparent text-ink-secondary hover:bg-surface-2 hover:text-ink",
                      )}
                    >
                      <span
                        className="size-2 shrink-0 rounded-full"
                        style={{ backgroundColor: hex ?? "var(--oc-ink-muted)" }}
                      />
                      {icon && <RoleIcon icon={icon} color={hex} title={role.name} className="size-3.5" />}
                      <span className="min-w-0 flex-1 truncate">{role.name}</span>
                      {hasOverride && (
                        <span
                          title="Has override"
                          className="size-1.5 shrink-0 bg-ink"
                        />
                      )}
                    </button>
                  );
                })}
              </div>
            </div>

            <div className="min-w-0 flex-1 space-y-3">
              {selectedRole ? (
                <>
                  <div className="flex flex-wrap items-center justify-between gap-2 border border-border bg-surface-1 px-3 py-2">
                    <div className="flex min-w-0 items-center gap-2">
                      <span className="truncate font-mono text-xs font-semibold uppercase tracking-wider text-ink">
                        {selectedRole.name}
                      </span>
                    </div>
                    <div className="flex flex-wrap items-center gap-1.5">
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setAllow(ALL_CHANNEL_PERMS);
                          setDeny(0n);
                        }}
                        className="inline-flex h-7 items-center justify-center border border-border-strong bg-surface-3 px-2.5 font-mono text-[11px] font-semibold uppercase tracking-wider text-ink transition-colors hover:border-ink hover:bg-surface-4 disabled:opacity-50"
                      >
                        Turn On
                      </button>
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() => {
                          setAllow(0n);
                          setDeny(ALL_CHANNEL_PERMS);
                        }}
                        className="inline-flex h-7 items-center justify-center border border-border-strong bg-surface-2 px-2.5 font-mono text-[11px] font-semibold uppercase tracking-wider text-ink-secondary transition-colors hover:border-ink hover:bg-surface-3 hover:text-ink disabled:opacity-50"
                      >
                        Turn Off
                      </button>
                      <button
                        type="button"
                        disabled={busy || (!activeOverwrite && allow === 0n && deny === 0n)}
                        onClick={() => {
                          if (activeOverwrite) {
                            resetMutation.mutate();
                          } else {
                            setAllow(0n);
                            setDeny(0n);
                          }
                        }}
                        title="Reset overrides to inherit"
                        className="inline-flex h-7 items-center justify-center gap-1 border border-border bg-transparent px-2 font-mono text-[11px] uppercase tracking-wider text-ink-muted transition-colors hover:border-border-strong hover:bg-surface-2 hover:text-ink disabled:pointer-events-none disabled:opacity-40"
                      >
                        <RotateCcw aria-hidden className="size-3" />
                        Reset
                      </button>
                    </div>
                  </div>

                  <div className="max-h-72 space-y-3 overflow-y-auto border border-border bg-surface-1 p-3">
                    {CHANNEL_PERMISSION_GROUPS.map(([group, names]) => (
                      <fieldset key={group}>
                        <legend className="pb-1.5 font-mono text-[10px] font-semibold uppercase tracking-[0.12em] text-ink-muted">
                          {group}
                        </legend>
                        <div className="space-y-1">
                          {names.map((permName) => {
                            const bit = Permissions[permName];
                            const state = getBitState(bit);
                            return (
                              <div
                                key={permName}
                                className="flex items-center justify-between gap-2 border-b border-border/50 py-1.5 last:border-b-0"
                              >
                                <span className="truncate text-sm text-ink">
                                  {permLabel(permName)}
                                </span>
                                <div
                                  role="group"
                                  aria-label={permLabel(permName)}
                                  className="inline-flex shrink-0 border border-border-strong bg-surface-2"
                                >
                                  <button
                                    type="button"
                                    aria-label={`Deny ${permLabel(permName)}`}
                                    aria-pressed={state === "deny"}
                                    onClick={() => setBitState(bit, "deny")}
                                    className={cn(
                                      "flex size-7 items-center justify-center transition-colors",
                                      state === "deny"
                                        ? "bg-danger/20 text-danger"
                                        : "text-ink-muted hover:bg-surface-3 hover:text-ink",
                                    )}
                                  >
                                    <X aria-hidden className="size-3.5" />
                                  </button>
                                  <button
                                    type="button"
                                    aria-label={`Inherit ${permLabel(permName)}`}
                                    aria-pressed={state === "inherit"}
                                    onClick={() => setBitState(bit, "inherit")}
                                    className={cn(
                                      "flex size-7 items-center justify-center border-x border-border-strong transition-colors",
                                      state === "inherit"
                                        ? "bg-surface-4 text-ink"
                                        : "text-ink-muted hover:bg-surface-3 hover:text-ink",
                                    )}
                                  >
                                    <Slash aria-hidden className="size-3" />
                                  </button>
                                  <button
                                    type="button"
                                    aria-label={`Allow ${permLabel(permName)}`}
                                    aria-pressed={state === "allow"}
                                    onClick={() => setBitState(bit, "allow")}
                                    className={cn(
                                      "flex size-7 items-center justify-center transition-colors",
                                      state === "allow"
                                        ? "bg-ink text-surface-0"
                                        : "text-ink-muted hover:bg-surface-3 hover:text-ink",
                                    )}
                                  >
                                    <Check aria-hidden className="size-3.5" />
                                  </button>
                                </div>
                              </div>
                            );
                          })}
                        </div>
                      </fieldset>
                    ))}
                  </div>

                  {(saveMutation.isError || resetMutation.isError) && (
                    <p role="alert" className="border border-danger/40 bg-danger/10 px-3 py-2 text-xs text-danger">
                      {saveMutation.error?.message ?? resetMutation.error?.message}
                    </p>
                  )}

                  <div className="flex items-center justify-end gap-2 pt-1">
                    <button
                      type="button"
                      disabled={busy || !dirty}
                      onClick={() => saveMutation.mutate()}
                      className="inline-flex h-8 items-center justify-center gap-1.5 border border-ink bg-ink px-4 font-mono text-xs font-semibold uppercase tracking-wider text-surface-0 transition-colors hover:bg-ink/90 disabled:pointer-events-none disabled:opacity-45"
                    >
                      {saveMutation.isPending && <Loader2 aria-hidden className="size-3.5 animate-spin" />}
                      {saveMutation.isPending ? "Saving..." : "Save Permissions"}
                    </button>
                  </div>
                </>
              ) : (
                <p className="py-6 text-sm text-ink-muted">No roles available.</p>
              )}
            </div>
          </div>
        )}
      </DialogContent>
    </Dialog>
  );
}