export interface NameFont {
  slug: string;
  label: string;
  group?: 'sans' | 'serif' | 'mono' | 'display' | 'handwriting' | null;
  cssFamily: string;
  androidFamily?: string | null;
  bold?: boolean;
  cssUrl?: string | null;
}

export interface NameFontCatalog {
  rev: string;
  fonts: NameFont[];
}

const builtin = (
  slug: string,
  label: string,
  group: NonNullable<NameFont['group']>,
  bold: boolean,
): NameFont => ({
  slug,
  label,
  group,
  cssFamily: `OC ${label}`,
  androidFamily: label,
  bold,
});

export const BUILTIN_NAME_FONTS: readonly NameFont[] = [
  builtin('inter', 'Inter', 'sans', true),
  builtin('space-grotesk', 'Space Grotesk', 'sans', true),
  builtin('comfortaa', 'Comfortaa', 'sans', true),
  builtin('lora', 'Lora', 'serif', true),
  builtin('playfair-display', 'Playfair Display', 'serif', true),
  builtin('cinzel', 'Cinzel', 'serif', true),
  builtin('jetbrains-mono', 'JetBrains Mono', 'mono', true),
  builtin('bebas-neue', 'Bebas Neue', 'display', false),
  builtin('orbitron', 'Orbitron', 'display', true),
  builtin('press-start-2p', 'Press Start 2P', 'display', false),
  builtin('pacifico', 'Pacifico', 'handwriting', false),
  builtin('caveat', 'Caveat', 'handwriting', true),
] as const;

export const NAME_FONT_GROUP_ORDER: readonly NonNullable<NameFont['group']>[] = [
  'sans',
  'serif',
  'mono',
  'display',
  'handwriting',
];