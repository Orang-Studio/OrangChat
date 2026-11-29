import { useMemo, useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import { Ban, Check, Copy, Link2, Plus, Trash2 } from "lucide-react";
import {
  Permissions,
  hasPermission,
  parsePermissions,
  serializePermissions,
  type PermissionName,
  type Role,
  type Server,
} from "@orangchat/shared";
import { cn } from "../../lib/cn";
import { Avatar } from "../../components/Avatar";
import { ImageField } from "../../components/ImageField";
import { Button } from "../../components/ui/Button";
import { ConfirmDialog } from "../../components/ui/ConfirmDialog";
import { Dialog, DialogContent } from "../../components/ui/Dialog";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "../../components/ui/Tabs";
import { TextField } from "../../components/ui/TextField";
import { EmojiTab } from "../emojis/EmojiTab";
import { SoundTab } from "../soundboard/SoundTab";
import { AuditLogTab } from "./AuditLogTab";
import { CommunityTagTab } from "./CommunityTagTab";
import { inviteUrl } from "./invite-url";
import { getServerCommunityFields } from "../../components/CommunityTagBadge";
import { useAuthStore } from "../../stores/auth";
import { toast } from "../../stores/toasts";
import { errorMessage } from "../../lib/errors";
import { createRole, deleteRole, listBans, unbanMember, updateRole } from "../roles/api";
import { deleteServer, updateServer } from "./api";
import { serverKeys, useMyPermissions } from "./queries";
import { t } from "../../lib/i18n";
import { UserName } from "../../components/UserName";
import { ROLE_ICONS, RoleIcon, getRoleIcon, roleIconLabel } from "../../components/RoleIcon";

interface ServerSettingsDialogProps {
  server: Server;
  roles: Role[];
  open: boolean;
  onOpenChange: (open: boolean) => void;
}

const PERMISSION_GROUPS: [string, PermissionName[]][] = [
  ["General", ["ADMINISTRATOR", "MANAGE_SERVER", "MANAGE_ROLES", "MANAGE_CHANNELS", "MANAGE_INVITES", "MANAGE_EXPRESSIONS", "MANAGE_EVENTS"]],
  ["Membership", ["KICK_MEMBERS", "BAN_MEMBERS", "MANAGE_NICKNAMES", "MANAGE_MESSAGES"]],
  ["Text", ["VIEW_CHANNEL", "SEND_MESSAGES", "EMBED_LINKS", "ATTACH_FILES", "ADD_REACTIONS", "MENTION_EVERYONE", "READ_MESSAGE_HISTORY"]],
  ["Voice", ["CONNECT", "SPEAK", "VIDEO", "SCREEN_SHARE", "MUTE_MEMBERS", "DEAFEN_MEMBERS", "MOVE_MEMBERS"]],
];

const ALL_ROLE_PERMS = PERMISSION_GROUPS.flatMap(([, names]) => names).reduce(
  (acc, name) => acc | Permissions[name],
  0n,
);

const permissionLabel = (name: PermissionName) =>
  name.charAt(0) + name.slice(1).toLowerCase().replaceAll("_", " ");

const roleHex = (color: number) => `#${color.toString(16).padStart(6, "0")}`;

// overview
function OverviewTab({ server, onClosed }: { server: Server; onClosed: () => void }) {
  const selfUser = useAuthStore((s) => s.user);
  const selfId = selfUser?.id;
  const client = useQueryClient();
  const navigate = useNavigate();
  const { data: perms } = useMyPermissions(server.id);
  const canManage = perms !== undefined && hasPermission(perms, Permissions.MANAGE_SERVER);
  const isOwner = server.ownerId === selfId;
  const hasVanityBeta = Boolean(selfUser?.vanityBetaAccess);
  const serverExt = getServerCommunityFields(server);
  const showVanitySection = Boolean(isOwner && hasVanityBeta);
  const canEditVanity = Boolean(isOwner && hasVanityBeta);

  const [name, setName] = useState(server.name);
  const [iconUrl, setIconUrl] = useState(server.iconUrl ?? "");
  const [iconPreview, setIconPreview] = useState("");
  const [description, setDescription] = useState(server.description ?? "");
  const [vanityCode, setVanityCode] = useState(serverExt.vanityCode ?? "");
  const [vanityCopied, setVanityCopied] = useState(false);
  const [deleteOpen, setDeleteOpen] = useState(false);

  const saveMutation = useMutation({
    mutationFn: () =>
      updateServer(server.id, {
        name: name.trim(),
        iconUrl: iconUrl.trim() ? iconUrl.trim() : null,
        description: description.trim() ? description.trim() : null,
      }),
    onSuccess: () => {
      client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });
      client.invalidateQueries({ queryKey: serverKeys.list });
    },
  });

  const vanityTrimmed = vanityCode.trim().toLowerCase();
  const currentVanity = serverExt.vanityCode ?? "";
  const vanityDirty = vanityTrimmed !== currentVanity;
  const vanityValid =
    vanityTrimmed.length === 0 || /^[a-z0-9][a-z0-9_-]{1,31}$/.test(vanityTrimmed);

  const vanityMutation = useMutation({
    mutationFn: (nextCode: string | null) =>
      updateServer(server.id, { vanityCode: nextCode }),
    onSuccess: (_updated, nextCode) => {
      setVanityCode(nextCode ?? "");
      client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });
      client.invalidateQueries({ queryKey: serverKeys.list });
      toast.success(nextCode ? "Vanity invite URL saved" : "Vanity invite URL cleared");
    },
    onError: (err) => toast.error(errorMessage(err, "Couldn't update vanity invite URL")),
  });

  const copyVanityLink = async () => {
    const slug = vanityTrimmed || currentVanity;
    if (!slug) return;
    try {
      await navigator.clipboard.writeText(inviteUrl(slug));
      setVanityCopied(true);
      setTimeout(() => setVanityCopied(false), 2000);
    } catch {
      toast.error("Couldn't copy invite link");
    }
  };

  const deleteMutation = useMutation({
    mutationFn: () => deleteServer(server.id),
    onSuccess: () => {
      onClosed();
      navigate("/app");
    },
  });

  return (
    <div className="space-y-4">
      <TextField
        label={t("serverSettingsDialog.serverName")}
        value={name}
        onChange={(e) => setName(e.target.value)}
        maxLength={100}
        disabled={!canManage}
      />
      <ImageField
        label={t("serverSettingsDialog.serverIcon")}
        kind="avatar"
        rounded="md"
        value={iconUrl}
        preview={iconPreview}
        onChange={(url, preview) => {
          setIconUrl(url);
          setIconPreview(preview);
        }}
        hint={t("serverSettingsDialog.leaveEmptyForInitials")}
        disabled={!canManage}
      />
      <label className="block">
        <span className="mb-1.5 block text-sm font-medium text-ink-secondary">{t("serverSettingsDialog.description")}</span>
        <textarea
          value={description}
          onChange={(e) => setDescription(e.target.value)}
          maxLength={1024}
          rows={3}
          disabled={!canManage}
          placeholder={t("serverSettingsDialog.whatIsThisServerAbout")}
          className="w-full resize-y rounded-lg border border-border bg-surface-1 px-3 py-2 text-sm text-ink placeholder:text-ink-muted hover:border-border-strong disabled:opacity-60"
        />
        <span className="mt-1 block text-xs text-ink-muted">
          {t("serverSettingsDialog.shownOnInvitePage", { count: description.length })}
        </span>
      </label>
      {saveMutation.isError && (
        <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
          {saveMutation.error.message}
        </p>
      )}
      {canManage && (
        <Button
          loading={saveMutation.isPending}
          disabled={!name.trim()}
          onClick={() => saveMutation.mutate()}
        >
          {t("serverSettingsDialog.saveChanges")}
        </Button>
      )}

      {showVanitySection && (
        <div className="space-y-3 border border-border-strong bg-surface-2 p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Link2 aria-hidden className="size-4 text-ink-secondary" />
              <h3 className="font-mono text-xs font-semibold uppercase tracking-[0.12em] text-ink">
                Vanity Invite URL
              </h3>
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              <span className="border border-border-strong bg-surface-3 px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wider text-ink">
                BETA · PRIVATE TESTERS
              </span>
              <span className="border border-border-strong bg-surface-3 px-2 py-0.5 font-mono text-[10px] font-semibold uppercase tracking-wider text-ink-secondary">
                INFINITE · NEVER EXPIRES
              </span>
            </div>
          </div>

          <p className="text-xs text-ink-muted">
            Permanent custom invite link for this server. Anyone using this URL joins directly with
            no expiration or use limit.
          </p>

          <div className="flex flex-wrap items-stretch gap-2">
            <div className="flex min-w-0 flex-1 items-stretch border border-border-strong bg-surface-1 focus-within:border-ink">
              <span className="flex shrink-0 select-none items-center border-r border-border bg-surface-2 px-2.5 font-mono text-xs text-ink-muted">
                https://chat.oranges.lt/invite/
              </span>
              <input
                type="text"
                value={vanityCode}
                disabled={!canEditVanity}
                maxLength={32}
                placeholder="oranges"
                aria-label="Vanity invite slug"
                onChange={(e) =>
                  setVanityCode(e.target.value.toLowerCase().replace(/[^a-z0-9_-]/g, ""))
                }
                className="min-w-0 flex-1 bg-transparent px-2.5 py-2 font-mono text-xs font-semibold text-ink placeholder:font-normal placeholder:text-ink-muted focus:outline-none disabled:cursor-not-allowed disabled:opacity-60"
              />
            </div>

            <button
              type="button"
              disabled={!vanityTrimmed && !currentVanity}
              onClick={() => void copyVanityLink()}
              className="inline-flex h-9 shrink-0 items-center justify-center gap-1.5 border border-border-strong bg-surface-3 px-3 text-xs font-medium text-ink transition-colors hover:bg-surface-4 disabled:pointer-events-none disabled:opacity-45"
            >
              {vanityCopied ? (
                <>
                  <Check aria-hidden className="size-3.5 text-success" />
                  <span>Copied</span>
                </>
              ) : (
                <>
                  <Copy aria-hidden className="size-3.5" />
                  <span>Copy Link</span>
                </>
              )}
            </button>
          </div>

          {!vanityValid && (
            <p className="text-xs text-danger">
              Use 2–32 lowercase letters, numbers, hyphens, or underscores.
            </p>
          )}

          {canEditVanity && (
            <div className="flex flex-wrap items-center gap-2 pt-0.5">
              <button
                type="button"
                disabled={!vanityDirty || !vanityValid || vanityMutation.isPending}
                onClick={() => vanityMutation.mutate(vanityTrimmed || null)}
                className="inline-flex h-8 items-center justify-center border border-ink bg-ink px-3.5 text-xs font-semibold uppercase tracking-wider text-surface-0 transition-colors hover:bg-ink/90 disabled:pointer-events-none disabled:opacity-45"
              >
                {vanityMutation.isPending ? "Saving..." : "Save Vanity URL"}
              </button>
              {currentVanity && (
                <button
                  type="button"
                  disabled={vanityMutation.isPending}
                  onClick={() => vanityMutation.mutate(null)}
                  className="inline-flex h-8 items-center justify-center border border-border-strong bg-transparent px-3 text-xs font-medium text-ink-secondary transition-colors hover:bg-surface-3 hover:text-ink disabled:pointer-events-none disabled:opacity-45"
                >
                  Disable
                </button>
              )}
            </div>
          )}
        </div>
      )}

      {isOwner && (
        <div className="rounded-xl border border-danger/40 p-4">
          <p className="font-semibold text-danger">{t("serverSettingsDialog.dangerZone")}</p>
          <p className="mt-1 text-sm text-ink-secondary">
            {t("serverSettingsDialog.deletingAServerRemovesAllIts")}
          </p>
          <Button variant="danger" size="sm" className="mt-3" onClick={() => setDeleteOpen(true)}>
            {t("serverSettingsDialog.deleteServer")}
          </Button>
          <ConfirmDialog
            open={deleteOpen}
            onOpenChange={setDeleteOpen}
            title={`Delete ${server.name}?`}
            description={t("serverSettingsDialog.thisPermanentlyDeletesTheServerIts")}
            confirmLabel={t("serverSettingsDialog.deleteForever")}
            danger
            loading={deleteMutation.isPending}
            error={deleteMutation.error?.message}
            onConfirm={() => deleteMutation.mutate()}
          />
        </div>
      )}
    </div>
  );
}

// roles
function RoleEditor({ server, role }: { server: Server; role: Role }) {
  const client = useQueryClient();
  const isEveryone = role.name === "@everyone";

  const [name, setName] = useState(role.name);
  const [color, setColor] = useState(roleHex(role.color));
  const [icon, setIcon] = useState<string | null>(() => getRoleIcon(role));
  const [permissions, setPermissions] = useState(() => parsePermissions(role.permissions));
  const [deleteOpen, setDeleteOpen] = useState(false);

  const invalidate = () =>
    client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });

  const saveMutation = useMutation({
    mutationFn: () =>
      updateRole(server.id, role.id, {
        ...(isEveryone
          ? {}
          : { name: name.trim(), color: parseInt(color.slice(1), 16), icon: icon || null }),
        permissions: serializePermissions(permissions),
      }),
    onSuccess: invalidate,
  });

  const deleteMutation = useMutation({
    mutationFn: () => deleteRole(server.id, role.id),
    onSuccess: () => {
      invalidate();
      setDeleteOpen(false);
    },
  });

  const togglePermission = (bit: bigint, granted: boolean) =>
    setPermissions((prev) => (granted ? prev | bit : prev & ~bit));

  const previewColor = parseInt(color.slice(1), 16) !== 0 ? color : undefined;

  return (
    <div className="space-y-4">
      {!isEveryone && (
        <>
          <div className="flex items-end gap-3">
            <div className="flex-1">
              <TextField
                label={t("serverSettingsDialog.roleName")}
                value={name}
                onChange={(e) => setName(e.target.value)}
                maxLength={100}
              />
            </div>
            <label className="flex flex-col gap-1.5 text-sm font-medium text-ink-secondary">
              {t("serverSettingsDialog.color")}
              <input
                type="color"
                value={color}
                onChange={(e) => setColor(e.target.value)}
                className="h-10 w-14 cursor-pointer rounded-lg border border-border bg-surface-1"
              />
            </label>
          </div>

          <div className="space-y-1.5">
            <span className="block font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary">
              ROLE ICON
            </span>
            <div className="grid grid-cols-7 gap-1 sm:grid-cols-11">
              <button
                type="button"
                aria-label="None"
                aria-pressed={icon === null}
                title="None"
                onClick={() => setIcon(null)}
                className={cn(
                  "flex h-9 items-center justify-center border transition-colors",
                  icon === null
                    ? "border-ink bg-surface-3 text-ink"
                    : "border-border bg-surface-1 text-ink-muted hover:border-border-strong hover:bg-surface-2 hover:text-ink",
                )}
              >
                <Ban aria-hidden className="size-3.5" />
              </button>
              {ROLE_ICONS.map((id) => {
                const active = icon === id;
                return (
                  <button
                    key={id}
                    type="button"
                    aria-label={roleIconLabel(id)}
                    aria-pressed={active}
                    title={roleIconLabel(id)}
                    onClick={() => setIcon(id)}
                    className={cn(
                      "flex h-9 items-center justify-center border transition-colors",
                      active
                        ? "border-ink bg-surface-3 text-ink"
                        : "border-border bg-surface-1 text-ink-secondary hover:border-border-strong hover:bg-surface-2 hover:text-ink",
                    )}
                  >
                    <RoleIcon
                      icon={id}
                      color={active ? previewColor : undefined}
                      title={roleIconLabel(id)}
                      className="size-4"
                    />
                  </button>
                );
              })}
            </div>
          </div>
        </>
      )}

      <div className="space-y-2">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-mono text-[11px] font-semibold uppercase tracking-[0.12em] text-ink-secondary">
            PERMISSIONS
          </span>
          <div className="flex items-center gap-1.5">
            <Button
              type="button"
              variant="secondary"
              size="sm"
              className="h-7 px-2.5 font-mono text-[11px] uppercase tracking-wider"
              onClick={() => setPermissions(ALL_ROLE_PERMS)}
            >
              Turn On
            </Button>
            <Button
              type="button"
              variant="secondary"
              size="sm"
              className="h-7 px-2.5 font-mono text-[11px] uppercase tracking-wider"
              onClick={() => setPermissions(0n)}
            >
              Turn Off
            </Button>
          </div>
        </div>

        <div className="max-h-64 space-y-3 overflow-y-auto rounded-xl border border-border p-3">
          {PERMISSION_GROUPS.map(([group, names]) => (
            <fieldset key={group}>
              <legend className="pb-1 text-xs font-semibold uppercase tracking-wide text-ink-muted">
                {group}
              </legend>
              <div className="grid grid-cols-2 gap-x-3 gap-y-1">
                {names.map((permName) => {
                  const bit = Permissions[permName];
                  return (
                    <label
                      key={permName}
                      className="flex cursor-pointer items-center gap-2 text-sm"
                    >
                      <input
                        type="checkbox"
                        checked={(permissions & bit) === bit}
                        onChange={(e) => togglePermission(bit, e.target.checked)}
                        className="accent-ink"
                      />
                      {permissionLabel(permName)}
                    </label>
                  );
                })}
              </div>
            </fieldset>
          ))}
        </div>
      </div>

      {(saveMutation.isError || deleteMutation.isError) && (
        <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
          {saveMutation.error?.message ?? deleteMutation.error?.message}
        </p>
      )}

      <div className="flex items-center gap-2">
        <Button size="sm" loading={saveMutation.isPending} onClick={() => saveMutation.mutate()}>
          {t("serverSettingsDialog.saveRole")}
        </Button>
        {!isEveryone && (
          <Button variant="ghost" size="sm" className="text-danger hover:text-danger" onClick={() => setDeleteOpen(true)}>
            <Trash2 aria-hidden className="size-4" />
            {t("common.delete")}
          </Button>
        )}
      </div>

      <ConfirmDialog
        open={deleteOpen}
        onOpenChange={setDeleteOpen}
        title={`Delete ${role.name}?`}
        description={t("serverSettingsDialog.membersLoseThisRoleImmediately")}
        confirmLabel={t("serverSettingsDialog.deleteRole")}
        danger
        loading={deleteMutation.isPending}
        onConfirm={() => deleteMutation.mutate()}
      />
    </div>
  );
}

function RolesTab({ server, roles }: { server: Server; roles: Role[] }) {
  const client = useQueryClient();
  const sorted = useMemo(() => [...roles].sort((a, b) => b.position - a.position), [roles]);
  const [selectedId, setSelectedId] = useState<string | null>(sorted[0]?.id ?? null);
  const selected = sorted.find((r) => r.id === selectedId) ?? sorted[0];

  const createMutation = useMutation({
    mutationFn: () => createRole(server.id, { name: "new role" }),
    onSuccess: (role) => {
      client.invalidateQueries({ queryKey: serverKeys.detail(server.id) });
      setSelectedId(role.id);
    },
  });

  return (
    <div className="flex gap-4">
      <div className="w-40 shrink-0 space-y-0.5">
        <Button
          variant="secondary"
          size="sm"
          className="mb-2 w-full"
          loading={createMutation.isPending}
          onClick={() => createMutation.mutate()}
        >
          <Plus aria-hidden className="size-4" />
          {t("serverSettingsDialog.newRole")}
        </Button>
        {sorted.map((role) => {
          const icon = getRoleIcon(role);
          const hex = role.color !== 0 ? roleHex(role.color) : undefined;
          return (
            <button
              key={role.id}
              type="button"
              onClick={() => setSelectedId(role.id)}
              className={cn(
                "flex w-full items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm transition-colors",
                selected?.id === role.id ? "bg-surface-3" : "hover:bg-surface-2",
              )}
            >
              <span
                className="size-2.5 shrink-0 rounded-full"
                style={{
                  backgroundColor: hex ?? "var(--oc-ink-muted)",
                }}
              />
              {icon && <RoleIcon icon={icon} color={hex} title={role.name} className="size-3.5" />}
              <span className="truncate">{role.name}</span>
            </button>
          );
        })}
      </div>
      <div className="min-w-0 flex-1">
        {selected ? (
          <RoleEditor key={selected.id} server={server} role={selected} />
        ) : (
          <p className="text-sm text-ink-muted">{t("serverSettingsDialog.noRolesYet")}</p>
        )}
      </div>
    </div>
  );
}

// bans
function BansTab({ server }: { server: Server }) {
  const client = useQueryClient();
  const bansQuery = useQuery({
    queryKey: ["bans", server.id],
    queryFn: () => listBans(server.id),
  });

  const unbanMutation = useMutation({
    mutationFn: (userId: string) => unbanMember(server.id, userId),
    onSuccess: () => client.invalidateQueries({ queryKey: ["bans", server.id] }),
  });

  if (bansQuery.isLoading) {
    return <p className="py-6 text-center text-sm text-ink-muted">{t("serverSettingsDialog.loadingBans")}</p>;
  }
  if (bansQuery.isError) {
    return (
      <p role="alert" className="rounded-lg bg-primary-soft px-3 py-2 text-sm text-danger">
        {bansQuery.error.message}
      </p>
    );
  }

  const bans = bansQuery.data ?? [];
  if (bans.length === 0) {
    return <p className="py-6 text-center text-sm text-ink-muted">{t("serverSettingsDialog.noBannedUsers")}</p>;
  }

  return (
    <ul className="max-h-72 space-y-1 overflow-y-auto">
      {bans.map((ban) => (
        <li key={ban.user.id} className="flex items-center gap-2.5 rounded-lg px-2 py-1.5">
          <Avatar user={ban.user} className="size-8" />
          <span className="min-w-0 flex-1">
            <UserName user={ban.user} className="block truncate text-sm font-medium" />
            {ban.reason && (
              <span className="block truncate text-xs text-ink-muted">{ban.reason}</span>
            )}
          </span>
          <Button
            variant="secondary"
            size="sm"
            loading={unbanMutation.isPending && unbanMutation.variables === ban.user.id}
            onClick={() => unbanMutation.mutate(ban.user.id)}
          >
            {t("serverSettingsDialog.unban")}
          </Button>
        </li>
      ))}
    </ul>
  );
}

export function ServerSettingsDialog({
  server,
  roles,
  open,
  onOpenChange,
}: ServerSettingsDialogProps) {
  const selfId = useAuthStore((s) => s.user?.id);
  const { data: perms } = useMyPermissions(server.id);
  const can = (p: bigint) => perms !== undefined && hasPermission(perms, p);
  const isOwner = server.ownerId === selfId;
  const canManage = can(Permissions.MANAGE_SERVER);
  const canCommunityTag = isOwner || canManage;
  const canRoles = can(Permissions.MANAGE_ROLES);
  const canBans = can(Permissions.BAN_MEMBERS);
  const canExpressions = can(Permissions.MANAGE_EXPRESSIONS);
  const canAudit = can(Permissions.VIEW_AUDIT_LOG);

  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent
        title={t("serverSettingsDialog.serverSettings")}
        className="oc-settings-oranges max-w-[760px] rounded-none border border-border-strong bg-surface-0 p-5 shadow-none md:p-6"
      >
        <p className="mb-3 font-mono text-[11px] uppercase tracking-[0.14em] text-ink-muted">
          SERVER // {server.name}
        </p>
        <Tabs defaultValue="overview">
          <TabsList className="flex flex-wrap gap-0 border-b border-border pb-0">
            <TabsTrigger
              value="overview"
              className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
            >
              {t("serverSettingsDialog.overview")}
            </TabsTrigger>
            {canCommunityTag && (
              <TabsTrigger
                value="community-tag"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                Community Tag
              </TabsTrigger>
            )}
            {canRoles && (
              <TabsTrigger
                value="roles"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                {t("serverSettingsDialog.roles")}
              </TabsTrigger>
            )}
            {canExpressions && (
              <TabsTrigger
                value="emojis"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                {t("serverSettingsDialog.emoji")}
              </TabsTrigger>
            )}
            {canExpressions && (
              <TabsTrigger
                value="sounds"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                {t("serverSettingsDialog.sounds")}
              </TabsTrigger>
            )}
            {canBans && (
              <TabsTrigger
                value="bans"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                {t("serverSettingsDialog.bans")}
              </TabsTrigger>
            )}
            {canAudit && (
              <TabsTrigger
                value="audit"
                className="rounded-none border-b-2 border-transparent px-3.5 py-2 font-mono text-xs uppercase tracking-wider data-[state=active]:border-ink data-[state=active]:bg-surface-3 data-[state=active]:text-ink"
              >
                {t("serverSettingsDialog.auditLog")}
              </TabsTrigger>
            )}
          </TabsList>
          <TabsContent value="overview" className="pt-5">
            <OverviewTab server={server} onClosed={() => onOpenChange(false)} />
          </TabsContent>
          {canCommunityTag && (
            <TabsContent value="community-tag" className="pt-5">
              <CommunityTagTab key={server.id} server={server} isOwner={isOwner} />
            </TabsContent>
          )}
          {canRoles && (
            <TabsContent value="roles" className="pt-5">
              <RolesTab server={server} roles={roles} />
            </TabsContent>
          )}
          {canExpressions && (
            <TabsContent value="emojis" className="pt-5">
              <EmojiTab server={server} />
            </TabsContent>
          )}
          {canExpressions && (
            <TabsContent value="sounds" className="pt-5">
              <SoundTab server={server} />
            </TabsContent>
          )}
          {canBans && (
            <TabsContent value="bans" className="pt-5">
              <BansTab server={server} />
            </TabsContent>
          )}
          {canAudit && (
            <TabsContent value="audit" className="pt-5">
              <AuditLogTab server={server} />
            </TabsContent>
          )}
        </Tabs>
      </DialogContent>
    </Dialog>
  );
}