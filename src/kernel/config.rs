use egui::Color32;
use serde::{Deserialize, Serialize};

pub const APPEARANCE_VFS_PATH: &str = "/sys/appearance.json";
pub const USER_PREFS_VFS_PATH: &str = "/sys/user_prefs.json";

/// Preferências persistentes do usuário no BigOS (`/sys/user_prefs.json`).
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct UserPrefs {
    pub tutorial_completed: bool,
}

impl UserPrefs {
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }
}

/// Padrões procedurais retrô desenhados via `egui::Painter`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallpaperPattern {
    Solid,
    TechGrid,
    Dither90s,
    Scanlines,
    Checkerboard,
}

impl WallpaperPattern {
    pub const ALL: &'static [WallpaperPattern] = &[
        WallpaperPattern::Solid,
        WallpaperPattern::TechGrid,
        WallpaperPattern::Dither90s,
        WallpaperPattern::Scanlines,
        WallpaperPattern::Checkerboard,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WallpaperPattern::Solid => "Liso",
            WallpaperPattern::TechGrid => "Grade Tecnica",
            WallpaperPattern::Dither90s => "Pontilhado (Dithering 90s)",
            WallpaperPattern::Scanlines => "Listras Horizontais (Scanlines)",
            WallpaperPattern::Checkerboard => "Xadrez Classico",
        }
    }
}

/// Modo de exibição de imagem externa de papel de parede.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WallpaperMode {
    Centered,
    Tile,
    Stretched,
}

impl WallpaperMode {
    pub const ALL: &'static [WallpaperMode] = &[
        WallpaperMode::Centered,
        WallpaperMode::Tile,
        WallpaperMode::Stretched,
    ];

    pub fn label(self) -> &'static str {
        match self {
            WallpaperMode::Centered => "Centralizado",
            WallpaperMode::Tile => "Lado a Lado (Tile)",
            WallpaperMode::Stretched => "Esticado",
        }
    }
}

/// Intensidade do chanfro 3D clássico.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BevelDepth {
    Flat,
    Subtle,
    Classic3D,
}

impl BevelDepth {
    pub const ALL: &'static [BevelDepth] = &[
        BevelDepth::Flat,
        BevelDepth::Subtle,
        BevelDepth::Classic3D,
    ];

    pub fn label(self) -> &'static str {
        match self {
            BevelDepth::Flat => "Plano",
            BevelDepth::Subtle => "Sutil",
            BevelDepth::Classic3D => "Alto-Relevo Classico",
        }
    }

    pub fn stroke_width(self) -> f32 {
        match self {
            BevelDepth::Flat => 0.0,
            BevelDepth::Subtle => 1.0,
            BevelDepth::Classic3D => 2.0,
        }
    }
}

/// Escala global da tipografia monoespaçada do BigOS.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontScale {
    Small,
    Normal,
    Large,
}

impl FontScale {
    pub const ALL: &'static [FontScale] = &[FontScale::Small, FontScale::Normal, FontScale::Large];

    pub fn label(self) -> &'static str {
        match self {
            FontScale::Small => "Pequena",
            FontScale::Normal => "Normal",
            FontScale::Large => "Grande",
        }
    }

    pub fn multiplier(self) -> f32 {
        match self {
            FontScale::Small => 0.9,
            FontScale::Normal => 1.0,
            FontScale::Large => 1.15,
        }
    }
}

/// Presets clássicos de esquema de cores inspirados nos anos 90.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemePreset {
    BigOsDefault,
    IrixIndigo,
    AmigaWorkbench,
    PhosphorTerminal,
    HotDogStand,
}

impl ThemePreset {
    pub const ALL: &'static [ThemePreset] = &[
        ThemePreset::BigOsDefault,
        ThemePreset::IrixIndigo,
        ThemePreset::AmigaWorkbench,
        ThemePreset::PhosphorTerminal,
        ThemePreset::HotDogStand,
    ];

    pub fn name(self) -> &'static str {
        match self {
            ThemePreset::BigOsDefault => "BigOS Padrao",
            ThemePreset::IrixIndigo => "IRIX Indigo",
            ThemePreset::AmigaWorkbench => "Amiga Workbench",
            ThemePreset::PhosphorTerminal => "Terminal Fosforo",
            ThemePreset::HotDogStand => "Hot Dog Stand",
        }
    }
}

/// Configuração completa de aparência, tema, papel de parede e geometria do BigOS.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemAppearance {
    pub theme_name: String,
    pub dark_mode: bool,

    // Paleta de cores [R, G, B]
    pub desktop_bg: [u8; 3],
    pub desktop_pattern_color: [u8; 3],
    pub surface: [u8; 3],
    pub surface_light: [u8; 3],
    pub surface_dark: [u8; 3],
    pub input_bg: [u8; 3],
    pub title_active: [u8; 3],
    pub title_active_accent: [u8; 3],
    pub title_inactive: [u8; 3],
    pub accent: [u8; 3],
    pub text_dark: [u8; 3],
    pub text_light: [u8; 3],
    pub text_muted: [u8; 3],
    pub bevel_light: [u8; 3],
    pub bevel_shadow: [u8; 3],
    pub border_dark: [u8; 3],

    // Papel de parede
    pub wallpaper_pattern: WallpaperPattern,
    pub wallpaper_mode: WallpaperMode,
    #[serde(default)]
    pub wallpaper_vfs_path: Option<String>,

    // Estilo & geometria
    pub rounding: f32,
    pub bevel_depth: BevelDepth,
    pub font_scale: FontScale,
}

impl Default for SystemAppearance {
    fn default() -> Self {
        Self::from_preset(ThemePreset::BigOsDefault)
    }
}

impl SystemAppearance {
    pub fn from_preset(preset: ThemePreset) -> Self {
        match preset {
            ThemePreset::BigOsDefault => Self {
                theme_name: preset.name().to_string(),
                dark_mode: false,
                desktop_bg: [46, 82, 102],
                desktop_pattern_color: [56, 96, 118],
                surface: [184, 189, 196],
                surface_light: [206, 211, 218],
                surface_dark: [154, 160, 168],
                input_bg: [232, 235, 240],
                title_active: [43, 91, 132],
                title_active_accent: [64, 118, 164],
                title_inactive: [122, 130, 140],
                accent: [218, 152, 54],
                text_dark: [20, 24, 28],
                text_light: [242, 245, 248],
                text_muted: [76, 84, 94],
                bevel_light: [240, 243, 248],
                bevel_shadow: [82, 90, 100],
                border_dark: [30, 34, 40],
                wallpaper_pattern: WallpaperPattern::TechGrid,
                wallpaper_mode: WallpaperMode::Centered,
                wallpaper_vfs_path: None,
                rounding: 0.0,
                bevel_depth: BevelDepth::Classic3D,
                font_scale: FontScale::Normal,
            },
            ThemePreset::IrixIndigo => Self {
                theme_name: preset.name().to_string(),
                dark_mode: false,
                desktop_bg: [58, 66, 114],
                desktop_pattern_color: [72, 82, 136],
                surface: [186, 190, 206],
                surface_light: [212, 216, 232],
                surface_dark: [148, 154, 174],
                input_bg: [230, 233, 244],
                title_active: [74, 62, 138],
                title_active_accent: [104, 92, 172],
                title_inactive: [126, 130, 148],
                accent: [142, 112, 214],
                text_dark: [22, 22, 34],
                text_light: [244, 244, 252],
                text_muted: [78, 82, 104],
                bevel_light: [242, 244, 252],
                bevel_shadow: [84, 88, 112],
                border_dark: [28, 28, 44],
                wallpaper_pattern: WallpaperPattern::Dither90s,
                wallpaper_mode: WallpaperMode::Centered,
                wallpaper_vfs_path: None,
                rounding: 0.0,
                bevel_depth: BevelDepth::Classic3D,
                font_scale: FontScale::Normal,
            },
            ThemePreset::AmigaWorkbench => Self {
                theme_name: preset.name().to_string(),
                dark_mode: false,
                desktop_bg: [0, 85, 170],
                desktop_pattern_color: [16, 104, 188],
                surface: [232, 236, 242],
                surface_light: [250, 252, 255],
                surface_dark: [188, 196, 208],
                input_bg: [255, 255, 255],
                title_active: [0, 85, 170],
                title_active_accent: [255, 136, 0],
                title_inactive: [120, 138, 162],
                accent: [255, 136, 0],
                text_dark: [12, 14, 18],
                text_light: [255, 255, 255],
                text_muted: [62, 76, 98],
                bevel_light: [255, 255, 255],
                bevel_shadow: [64, 84, 112],
                border_dark: [10, 14, 22],
                wallpaper_pattern: WallpaperPattern::Solid,
                wallpaper_mode: WallpaperMode::Centered,
                wallpaper_vfs_path: None,
                rounding: 0.0,
                bevel_depth: BevelDepth::Classic3D,
                font_scale: FontScale::Normal,
            },
            ThemePreset::PhosphorTerminal => Self {
                theme_name: preset.name().to_string(),
                dark_mode: true,
                desktop_bg: [12, 20, 16],
                desktop_pattern_color: [22, 38, 28],
                surface: [28, 40, 32],
                surface_light: [42, 58, 46],
                surface_dark: [18, 28, 22],
                input_bg: [14, 22, 16],
                title_active: [30, 92, 48],
                title_active_accent: [98, 224, 128],
                title_inactive: [36, 48, 40],
                accent: [232, 174, 52],
                text_dark: [130, 242, 152],
                text_light: [226, 255, 232],
                text_muted: [92, 164, 108],
                bevel_light: [76, 132, 92],
                bevel_shadow: [10, 16, 12],
                border_dark: [4, 8, 6],
                wallpaper_pattern: WallpaperPattern::Scanlines,
                wallpaper_mode: WallpaperMode::Centered,
                wallpaper_vfs_path: None,
                rounding: 0.0,
                bevel_depth: BevelDepth::Classic3D,
                font_scale: FontScale::Normal,
            },
            ThemePreset::HotDogStand => Self {
                theme_name: preset.name().to_string(),
                dark_mode: false,
                desktop_bg: [255, 245, 0],
                desktop_pattern_color: [255, 200, 0],
                surface: [235, 24, 24],
                surface_light: [255, 92, 48],
                surface_dark: [185, 12, 12],
                input_bg: [255, 255, 160],
                title_active: [255, 230, 0],
                title_active_accent: [255, 0, 0],
                title_inactive: [170, 30, 30],
                accent: [255, 255, 0],
                text_dark: [16, 10, 10],
                text_light: [16, 10, 10],
                text_muted: [70, 12, 12],
                bevel_light: [255, 245, 110],
                bevel_shadow: [120, 8, 8],
                border_dark: [10, 10, 10],
                wallpaper_pattern: WallpaperPattern::Checkerboard,
                wallpaper_mode: WallpaperMode::Tile,
                wallpaper_vfs_path: None,
                rounding: 0.0,
                bevel_depth: BevelDepth::Classic3D,
                font_scale: FontScale::Normal,
            },
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|e| e.to_string())
    }

    pub fn from_json(json: &str) -> Result<Self, String> {
        serde_json::from_str(json).map_err(|e| e.to_string())
    }

    /// Detecta temas berrantes/saturados (como `Hot Dog Stand` ou combinações neon agressivas)
    /// para disparar reclamações dramáticas do assistente Big.
    pub fn is_ugly(&self) -> bool {
        if self.theme_name.eq_ignore_ascii_case("Hot Dog Stand") {
            return true;
        }
        let loud_surface = is_garish_color(self.surface);
        let loud_desktop = is_garish_color(self.desktop_bg);
        let loud_title = is_garish_color(self.title_active);
        loud_surface || (loud_desktop && loud_title)
    }

    /// Recalcula sombras/luzes derivadas quando o usuário altera a cor de superfície manualmente.
    pub fn sync_derived_surface_colors(&mut self) {
        self.surface_light = shift_rgb(self.surface, 24);
        self.surface_dark = shift_rgb(self.surface, -30);
        self.bevel_light = shift_rgb(self.surface, 52);
        self.bevel_shadow = shift_rgb(self.surface, -88);
    }

    pub fn color(rgb: [u8; 3]) -> Color32 {
        Color32::from_rgb(rgb[0], rgb[1], rgb[2])
    }
}

fn shift_rgb(rgb: [u8; 3], delta: i16) -> [u8; 3] {
    [
        (rgb[0] as i16 + delta).clamp(0, 255) as u8,
        (rgb[1] as i16 + delta).clamp(0, 255) as u8,
        (rgb[2] as i16 + delta).clamp(0, 255) as u8,
    ]
}

fn is_garish_color(rgb: [u8; 3]) -> bool {
    let r = rgb[0] as f32 / 255.0;
    let g = rgb[1] as f32 / 255.0;
    let b = rgb[2] as f32 / 255.0;
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let sat = if max > 0.0 { (max - min) / max } else { 0.0 };
    // Muito saturado e muito luminoso (vermelho puro, amarelo neon, magenta/verde berrante)
    sat >= 0.85 && max >= 0.85
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appearance_presets_and_json_roundtrip() {
        let default = SystemAppearance::default();
        assert!(!default.is_ugly());

        let hot_dog = SystemAppearance::from_preset(ThemePreset::HotDogStand);
        assert!(hot_dog.is_ugly());

        let json = hot_dog.to_json().unwrap();
        let restored = SystemAppearance::from_json(&json).unwrap();
        assert_eq!(hot_dog, restored);
    }
}
