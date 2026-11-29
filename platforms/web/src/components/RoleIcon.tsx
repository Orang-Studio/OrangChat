import {
  Code2,
  Crown,
  Eye,
  Flame,
  Gamepad2,
  Gem,
  Heart,
  Leaf,
  Lock,
  Megaphone,
  Music,
  Rocket,
  Shield,
  Skull,
  Sparkles,
  Star,
  Sword,
  Trophy,
  Wrench,
  Zap,
  type LucideIcon,
} from "lucide-react";
import type { Role, ServerMember } from "@orangchat/shared";
import { cn } from "../lib/cn";

export const ROLE_ICONS = [
  "crown",
  "shield",
  "sword",
  "star",
  "flame",
  "bolt",
  "gem",
  "heart",
  "code",
  "wrench",
  "megaphone",
  "music",
  "gamepad",
  "skull",
  "rocket",
  "leaf",
  "eye",
  "lock",
  "sparkles",
  "trophy",
] as const;

export type RoleIconId = (typeof ROLE_ICONS)[number];

const ROLE_ICON_META: Record<RoleIconId, { icon: LucideIcon; label: string }> = {
  crown: { icon: Crown, label: "Crown" },
  shield: { icon: Shield, label: "Shield" },
  sword: { icon: Sword, label: "Sword" },
  star: { icon: Star, label: "Star" },
  flame: { icon: Flame, label: "Flame" },
  bolt: { icon: Zap, label: "Bolt" },
  gem: { icon: Gem, label: "Gem" },
  heart: { icon: Heart, label: "Heart" },
  code: { icon: Code2, label: "Code" },
  wrench: { icon: Wrench, label: "Wrench" },
  megaphone: { icon: Megaphone, label: "Megaphone" },
  music: { icon: Music, label: "Music" },
  gamepad: { icon: Gamepad2, label: "Gamepad" },
  skull: { icon: Skull, label: "Skull" },
  rocket: { icon: Rocket, label: "Rocket" },
  leaf: { icon: Leaf, label: "Leaf" },
  eye: { icon: Eye, label: "Eye" },
  lock: { icon: Lock, label: "Lock" },
  sparkles: { icon: Sparkles, label: "Sparkles" },
  trophy: { icon: Trophy, label: "Trophy" },
};

const ROLE_ICON_SET = new Set<string>(ROLE_ICONS);

export function isRoleIconId(value: string | null | undefined): value is RoleIconId {
  return typeof value === "string" && ROLE_ICON_SET.has(value);
}

export function roleIconLabel(id: RoleIconId): string {
  return ROLE_ICON_META[id].label;
}

export function getRoleIcon(role: Role | null | undefined): RoleIconId | null {
  const raw = (role as (Role & { icon?: string | null }) | null | undefined)?.icon;
  return isRoleIconId(raw) ? raw : null;
}

export function roleColorHex(color: number): string | undefined {
  return color !== 0 ? `#${color.toString(16).padStart(6, "0")}` : undefined;
}

export interface ResolvedRoleIcon {
  icon: RoleIconId;
  color?: string;
  title: string;
}

export function resolveMemberRoleIcon(
  member: ServerMember | null | undefined,
  roles: Role[] | undefined,
  ownerId?: string,
): ResolvedRoleIcon | null {
  if (!member) return null;
  if (roles && roles.length > 0) {
    const top = roles
      .filter((r) => member.roleIds.includes(r.id) && getRoleIcon(r) !== null)
      .sort((a, b) => b.position - a.position)[0];
    if (top) {
      const icon = getRoleIcon(top)!;
      return {
        icon,
        color: roleColorHex(top.color),
        title: top.name,
      };
    }
  }
  if (ownerId && member.userId === ownerId) {
    return {
      icon: "crown",
      color: "#eab308",
      title: "Server Owner",
    };
  }
  return null;
}

export function resolveMemberRoles(member: ServerMember | null | undefined, roles: Role[] | undefined): Role[] {
  if (!member || !roles || roles.length === 0) return [];
  return roles
    .filter((r) => r.name !== "@everyone" && member.roleIds.includes(r.id))
    .sort((a, b) => b.position - a.position);
}

export interface RoleIconProps {
  icon: string | null | undefined;
  color?: string;
  title?: string;
  className?: string;
}

export function RoleIcon({ icon, color, title, className }: RoleIconProps) {
  if (!isRoleIconId(icon)) return null;
  const meta = ROLE_ICON_META[icon];
  const Icon = meta.icon;
  const label = title ?? meta.label;
  return (
    <span title={label} className="inline-flex shrink-0 items-center align-middle">
      <Icon
        aria-label={label}
        style={color ? { color } : undefined}
        className={cn("size-3.5 shrink-0 text-ink-secondary", className)}
      />
    </span>
  );
}