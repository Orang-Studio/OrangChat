export const COMMUNITY_TAG_ICONS = [
  { id: 'leaf', label: 'Leaf', defaultColor: 0x4ade80 },
  { id: 'sword', label: 'Sword', defaultColor: 0x38bdf8 },
  { id: 'heart', label: 'Heart', defaultColor: 0xfb7185 },
  { id: 'flame', label: 'Flame', defaultColor: 0xff7a18 },
  { id: 'drop', label: 'Drop', defaultColor: 0x22d3ee },
  { id: 'skull', label: 'Skull', defaultColor: 0xe5e7eb },
  { id: 'moon', label: 'Moon', defaultColor: 0xa78bfa },
  { id: 'bolt', label: 'Bolt', defaultColor: 0xfacc15 },
  { id: 'star', label: 'Star', defaultColor: 0xfacc15 },
  { id: 'mushroom', label: 'Mushroom', defaultColor: 0xef4444 },
  { id: 'crown', label: 'Crown', defaultColor: 0xfacc15 },
  { id: 'shield', label: 'Shield', defaultColor: 0x818cf8 },
  { id: 'gem', label: 'Gem', defaultColor: 0x22d3ee },
  { id: 'cat', label: 'Cat', defaultColor: 0xf472b6 },
  { id: 'gamepad', label: 'Gamepad', defaultColor: 0x34d399 },
  { id: 'rocket', label: 'Rocket', defaultColor: 0xff7a18 },
] as const;

export type CommunityTagIconId = (typeof COMMUNITY_TAG_ICONS)[number]['id'];

export const COMMUNITY_TAG_ICON_IDS: readonly CommunityTagIconId[] =
  COMMUNITY_TAG_ICONS.map((icon) => icon.id);

export const COMMUNITY_TAG_COLORS: readonly number[] = [
  0x4ade80,
  0x34d399,
  0x22d3ee,
  0x38bdf8,
  0x818cf8,
  0xa78bfa,
  0xf472b6,
  0xfb7185,
  0xef4444,
  0xff7a18,
  0xfacc15,
  0xe5e7eb,
];

export interface CommunityTag {
  serverId: string;
  serverName: string;
  tag: string;
  icon: CommunityTagIconId;
  color: number | null;
}

export function isCommunityTagIconId(value: string): value is CommunityTagIconId {
  return (COMMUNITY_TAG_ICON_IDS as readonly string[]).includes(value);
}