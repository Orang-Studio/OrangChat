use gpui::{hsla, rgb, Hsla};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

pub const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("obsidian", "Oranges.lt Obsidian"),
    ("dark", "Default Dark"),
    ("light", "Light"),
    ("amoled", "AMOLED"),
    ("midnight", "Midnight"),
    ("sunset", "Sunset"),
    ("forest", "Forest"),
    ("sakura", "Sakura"),
    ("cyber", "Cyber"),
    ("nord", "Nord"),
    ("crimson", "Crimson"),
    ("terminal", "Terminal"),
    ("oceanic", "Oceanic"),
    ("solarized", "Solarized"),
];

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub mode: ThemeMode,
    pub surface_0: Hsla,
    pub surface_1: Hsla,
    pub surface_2: Hsla,
    pub surface_3: Hsla,
    pub surface_4: Hsla,
    pub border: Hsla,
    pub border_strong: Hsla,
    pub ink: Hsla,
    pub ink_secondary: Hsla,
    pub ink_muted: Hsla,
    pub ink_on_primary: Hsla,
    pub primary: Hsla,
    pub primary_hover: Hsla,
    pub primary_active: Hsla,
    pub primary_soft: Hsla,
    pub success: Hsla,
    pub warning: Hsla,
    pub danger: Hsla,
    pub info: Hsla,
}

fn soft(hex: u32, alpha: f32) -> Hsla {
    let mut c: Hsla = rgb(hex).into();
    c.a = alpha;
    c
}

#[allow(clippy::too_many_arguments)]
fn build_dark(
    s0: u32,
    s1: u32,
    s2: u32,
    s3: u32,
    s4: u32,
    border: u32,
    border_strong: u32,
    ink: u32,
    ink_secondary: u32,
    ink_muted: u32,
    ink_on_primary: u32,
    primary: u32,
    primary_hover: u32,
    primary_active: u32,
    soft_alpha: f32,
) -> Theme {
    Theme {
        mode: ThemeMode::Dark,
        surface_0: rgb(s0).into(),
        surface_1: rgb(s1).into(),
        surface_2: rgb(s2).into(),
        surface_3: rgb(s3).into(),
        surface_4: rgb(s4).into(),
        border: rgb(border).into(),
        border_strong: rgb(border_strong).into(),
        ink: rgb(ink).into(),
        ink_secondary: rgb(ink_secondary).into(),
        ink_muted: rgb(ink_muted).into(),
        ink_on_primary: rgb(ink_on_primary).into(),
        primary: rgb(primary).into(),
        primary_hover: rgb(primary_hover).into(),
        primary_active: rgb(primary_active).into(),
        primary_soft: soft(primary, soft_alpha),
        success: rgb(0x4ade80).into(),
        warning: rgb(0xe2ab35).into(),
        danger: rgb(0xf87171).into(),
        info: rgb(0x93c5fd).into(),
    }
}

impl Theme {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    pub fn by_id(id: &str) -> Self {
        match id {
            "obsidian" => Self::obsidian(),
            "dark" | "default-dark" => Self::default_dark(),
            "light" => Self::light(),
            "amoled" => Self::amoled(),
            "midnight" => Self::midnight(),
            "sunset" => Self::sunset(),
            "forest" => Self::forest(),
            "sakura" => Self::sakura(),
            "cyber" => Self::cyber(),
            "nord" => Self::nord(),
            "crimson" => Self::crimson(),
            "terminal" => Self::terminal(),
            "oceanic" => Self::oceanic(),
            "solarized" => Self::solarized(),
            _ => Self::obsidian(),
        }
    }

    pub fn swatches(id: &str) -> [u32; 4] {
        match id {
            "obsidian" => [0x0a0a0a, 0x0f0f0f, 0x161616, 0xff7a18],
            "dark" | "default-dark" => [0x08090c, 0x14151b, 0x24262f, 0xff6a1a],
            "light" => [0xededeb, 0xf5f5f3, 0xffffff, 0x0a0a0a],
            "amoled" => [0x000000, 0x050505, 0x111111, 0xfafafa],
            "midnight" => [0x090c1c, 0x111732, 0x1b234a, 0x6366f1],
            "sunset" => [0x140c12, 0x1e131b, 0x2d1d28, 0xfb7185],
            "forest" => [0x09110c, 0x101c15, 0x182b20, 0x34d399],
            "sakura" => [0x160f19, 0x201725, 0x2c2033, 0xf472b6],
            "cyber" => [0x070912, 0x0d1020, 0x141933, 0x22d3ee],
            "nord" => [0x242933, 0x2e3440, 0x3b4252, 0x88c0d0],
            "crimson" => [0x12090b, 0x1a0e11, 0x261519, 0xef4444],
            "terminal" => [0x040a05, 0x08120a, 0x102114, 0x22c55e],
            "oceanic" => [0x071318, 0x0c1d24, 0x132c36, 0x38bdf8],
            "solarized" => [0x14110e, 0x1c1814, 0x27221c, 0xeab308],
            _ => [0x0a0a0a, 0x0f0f0f, 0x161616, 0xff7a18],
        }
    }

    pub fn description(id: &str) -> &'static str {
        match id {
            "obsidian" => "Architectural obsidian monochrome with hairline borders.",
            "dark" | "default-dark" => "Classic OrangChat charcoal slate surfaces.",
            "light" => "Crisp daylight surfaces with deep charcoal ink.",
            "amoled" => "True #000000 pixels tuned for OLED displays.",
            "midnight" => "Deep indigo night sky with electric cobalt accents.",
            "sunset" => "Warm plum twilight with coral rose highlights.",
            "forest" => "Calm pine canopy with vivid moss emerald.",
            "sakura" => "Velvety dusk mauve kissed with blossom pink.",
            "cyber" => "Synthwave carbon grid charged with electric cyan.",
            "nord" => "Arctic slate blues inspired by the Nord palette.",
            "crimson" => "Smoky obsidian burgundy with bold scarlet accents.",
            "terminal" => "CRT phosphor green on pitch-dark console glass.",
            "oceanic" => "Abyssal teal depths illuminated by bright aqua.",
            "solarized" => "Warm espresso slate paired with golden amber.",
            _ => "Architectural obsidian monochrome with hairline borders.",
        }
    }

    pub fn obsidian() -> Self {
        Self {
            mode: ThemeMode::Dark,
            surface_0: rgb(0x0a0a0a).into(),
            surface_1: rgb(0x0c0c0c).into(),
            surface_2: rgb(0x0f0f0f).into(),
            surface_3: rgb(0x161616).into(),
            surface_4: rgb(0x1e1e1e).into(),
            border: rgb(0x1f1f1f).into(),
            border_strong: rgb(0x333333).into(),
            ink: rgb(0xf5f5f5).into(),
            ink_secondary: rgb(0xa3a3a3).into(),
            ink_muted: rgb(0x737373).into(),
            ink_on_primary: rgb(0x0a0a0a).into(),
            primary: rgb(0xff7a18).into(),
            primary_hover: rgb(0xff8f3a).into(),
            primary_active: rgb(0xe8690c).into(),
            primary_soft: soft(0xff7a18, 0.14),
            success: rgb(0x4ade80).into(),
            warning: rgb(0xe2ab35).into(),
            danger: rgb(0xf87171).into(),
            info: rgb(0x93c5fd).into(),
        }
    }

    pub fn for_settings(self) -> Self {
        if self.mode == ThemeMode::Light {
            Self { primary: rgb(0xe8690c).into(), primary_soft: soft(0xe8690c, 0.10), ..Self::light() }
        } else {
            Self { surface_1: rgb(0x0a0a0a).into(), ..Self::obsidian() }
        }
    }

    pub fn dark() -> Self {
        Self::default_dark()
    }

    pub fn default_dark() -> Self {
        build_dark(
            0x08090c, 0x0e0f13, 0x14151b, 0x1c1e26, 0x24262f,
            0x21232c, 0x353845,
            0xf3f4f7, 0xb0b3bf, 0x71747f, 0x1c0e02,
            0xff6a1a, 0xff8340, 0xee5d0e, 0.16,
        )
    }

    pub fn light() -> Self {
        Self {
            mode: ThemeMode::Light,
            surface_0: rgb(0xededeb).into(),
            surface_1: rgb(0xf5f5f3).into(),
            surface_2: rgb(0xffffff).into(),
            surface_3: rgb(0xecece9).into(),
            surface_4: rgb(0xe2e2de).into(),
            border: rgb(0xdededa).into(),
            border_strong: rgb(0xc4c4be).into(),
            ink: rgb(0x0a0a0a).into(),
            ink_secondary: rgb(0x4a4a4a).into(),
            ink_muted: rgb(0x737373).into(),
            ink_on_primary: rgb(0xffffff).into(),
            primary: rgb(0x0a0a0a).into(),
            primary_hover: rgb(0x262626).into(),
            primary_active: rgb(0x171717).into(),
            primary_soft: hsla(0.0, 0.0, 0.04, 0.08),
            success: rgb(0x2e9e4f).into(),
            warning: rgb(0xb3821d).into(),
            danger: rgb(0xd13b32).into(),
            info: rgb(0x2f7fc2).into(),
        }
    }

    pub fn amoled() -> Self {
        build_dark(
            0x000000, 0x000000, 0x050505, 0x0f0f0f, 0x181818,
            0x1a1a1a, 0x2b2b2b,
            0xfafafa, 0xa1a1aa, 0x686872, 0x000000,
            0xfafafa, 0xe4e4e7, 0xd4d4d8, 0.14,
        )
    }

    pub fn midnight() -> Self {
        build_dark(
            0x090c1c, 0x0e1328, 0x131936, 0x1c244a, 0x253060,
            0x252e56, 0x38457a,
            0xeef2ff, 0xb4c0eb, 0x7380b0, 0xffffff,
            0x6366f1, 0x818cf8, 0x4f46e5, 0.18,
        )
    }

    pub fn sunset() -> Self {
        build_dark(
            0x140c12, 0x1a1018, 0x22151f, 0x2e1c29, 0x3a2534,
            0x422a3a, 0x5b3b50,
            0xfff1f2, 0xe2b8c3, 0x9e7380, 0x1d070c,
            0xfb7185, 0xfda4af, 0xf43f5e, 0.17,
        )
    }

    pub fn forest() -> Self {
        build_dark(
            0x09110c, 0x0e1812, 0x132119, 0x1b2e23, 0x233a2d,
            0x233b2d, 0x355844,
            0xecfdf5, 0xa7cdb9, 0x688c79, 0x042116,
            0x34d399, 0x6ee7b7, 0x10b981, 0.16,
        )
    }

    pub fn sakura() -> Self {
        build_dark(
            0x160f19, 0x1c1321, 0x231929, 0x2e2136, 0x3a2b44,
            0x3e2d49, 0x574066,
            0xfdf2f8, 0xd8b8cc, 0x947489, 0x230716,
            0xf472b6, 0xf9a8d4, 0xec4899, 0.16,
        )
    }

    pub fn cyber() -> Self {
        build_dark(
            0x070912, 0x0b0f1d, 0x101528, 0x171f3a, 0x1f2a4c,
            0x222e52, 0x33477a,
            0xecfeff, 0x99c4d6, 0x5c7e96, 0x041a21,
            0x22d3ee, 0x67e8f9, 0x06b6d4, 0.16,
        )
    }

    pub fn nord() -> Self {
        build_dark(
            0x242933, 0x292f3a, 0x2e3440, 0x3b4252, 0x434c5e,
            0x3f4759, 0x525d73,
            0xeceff4, 0xd8dee9, 0x8d99ae, 0x1b262c,
            0x88c0d0, 0x9dd0de, 0x6eb0c3, 0.17,
        )
    }

    pub fn crimson() -> Self {
        build_dark(
            0x12090b, 0x180d10, 0x201216, 0x2b181d, 0x382026,
            0x3d2229, 0x57323c,
            0xfef2f2, 0xddb6bc, 0x976d74, 0xffffff,
            0xef4444, 0xf87171, 0xdc2626, 0.17,
        )
    }

    pub fn terminal() -> Self {
        build_dark(
            0x040a05, 0x071009, 0x0b170e, 0x122416, 0x19321f,
            0x1b3621, 0x2c5635,
            0xdcfce7, 0x86d69d, 0x4b855c, 0x031a09,
            0x22c55e, 0x4ade80, 0x16a34a, 0.16,
        )
    }

    pub fn oceanic() -> Self {
        build_dark(
            0x071318, 0x0b1a21, 0x10242d, 0x17323f, 0x1f4151,
            0x1d3b49, 0x2d576b,
            0xf0f9ff, 0xa8c9d8, 0x628799, 0x041c29,
            0x38bdf8, 0x7dd3fc, 0x0ea5e9, 0.17,
        )
    }

    pub fn solarized() -> Self {
        build_dark(
            0x14110e, 0x1a1612, 0x211d18, 0x2c261f, 0x383028,
            0x3a3229, 0x52473b,
            0xfaf5eb, 0xcfc2ad, 0x8d806e, 0x1f1603,
            0xeab308, 0xfacc15, 0xca8a04, 0.17,
        )
    }

    pub fn status_color(&self, status: &str) -> Hsla {
        match status {
            "online" => self.success,
            "idle" => self.warning,
            "dnd" => self.danger,
            _ => self.ink_muted,
        }
    }
}