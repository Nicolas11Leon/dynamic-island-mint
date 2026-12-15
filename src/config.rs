use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    LiquidGlass,
    Obsidian,
    FrostedLight,
    Custom,
}

impl ThemePreset {
    pub fn as_str(&self) -> &'static str {
        match self {
            ThemePreset::LiquidGlass => "Liquid Glass",
            ThemePreset::Obsidian => "Obsidian OLED",
            ThemePreset::FrostedLight => "Frosted Light",
            ThemePreset::Custom => "Custom",
        }
    }

    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => ThemePreset::LiquidGlass,
            1 => ThemePreset::Obsidian,
            2 => ThemePreset::FrostedLight,
            _ => ThemePreset::Custom,
        }
    }

    pub fn to_index(self) -> usize {
        match self {
            ThemePreset::LiquidGlass => 0,
            ThemePreset::Obsidian => 1,
            ThemePreset::FrostedLight => 2,
            ThemePreset::Custom => 3,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub theme: ThemePreset,
    pub custom_bg_rgba: [f64; 4],
    pub custom_accent_rgb: [f64; 3],
    pub glass_opacity: f64,
    pub adaptive_album_glow: bool,

    pub top_margin: i32,
    pub horizontal_offset: i32,
    pub clock_24h: bool,
    pub clock_show_seconds: bool,

    pub enable_music: bool,
    pub enable_notifications: bool,
    pub enable_calls: bool,
    pub enable_volume_osd: bool,
    pub enable_mic_indicator: bool,

    pub notification_timeout_secs: u64,
    pub spring_stiffness: f64,
    pub spring_damping: f64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            theme: ThemePreset::LiquidGlass,
            custom_bg_rgba: [0.07, 0.08, 0.11, 0.78],
            custom_accent_rgb: [0.38, 0.68, 1.0],
            glass_opacity: 0.78,
            adaptive_album_glow: true,

            top_margin: 8,
            horizontal_offset: 0,
            clock_24h: false,
            clock_show_seconds: false,

            enable_music: true,
            enable_notifications: true,
            enable_calls: true,
            enable_volume_osd: true,
            enable_mic_indicator: true,

            notification_timeout_secs: 5,
            spring_stiffness: 310.0,
            spring_damping: 26.0,
        }
    }
}

impl Config {
    pub fn config_path() -> PathBuf {
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        base.join("liquid-island").join("config.toml")
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        if let Ok(content) = fs::read_to_string(&path) {
            if let Ok(cfg) = toml::from_str::<Config>(&content) {
                return cfg;
            }
        }
        let cfg = Self::default();
        let _ = cfg.save();
        cfg
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let toml_str = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(&path, toml_str).map_err(|e| e.to_string())
    }

    pub fn resolved_palette(&self) -> ThemePalette {
        match self.theme {
            ThemePreset::LiquidGlass => ThemePalette {
                bg: [0.06, 0.07, 0.10, self.glass_opacity.clamp(0.35, 0.96)],
                specular_top: [1.0, 1.0, 1.0, 0.34],
                specular_bottom: [1.0, 1.0, 1.0, 0.08],
                inner_tint: [0.65, 0.80, 1.0, 0.07],
                text_primary: [0.97, 0.98, 1.0, 1.0],
                text_secondary: [0.72, 0.77, 0.86, 0.92],
                accent: self.custom_accent_rgb,
                is_light: false,
            },
            ThemePreset::Obsidian => ThemePalette {
                bg: [0.02, 0.02, 0.03, 0.95],
                specular_top: [1.0, 1.0, 1.0, 0.16],
                specular_bottom: [1.0, 1.0, 1.0, 0.04],
                inner_tint: [1.0, 1.0, 1.0, 0.02],
                text_primary: [0.98, 0.98, 0.99, 1.0],
                text_secondary: [0.66, 0.68, 0.74, 0.90],
                accent: self.custom_accent_rgb,
                is_light: false,
            },
            ThemePreset::FrostedLight => ThemePalette {
                bg: [0.94, 0.96, 0.99, self.glass_opacity.clamp(0.55, 0.95)],
                specular_top: [1.0, 1.0, 1.0, 0.85],
                specular_bottom: [0.75, 0.80, 0.90, 0.35],
                inner_tint: [1.0, 1.0, 1.0, 0.25],
                text_primary: [0.08, 0.10, 0.14, 1.0],
                text_secondary: [0.30, 0.35, 0.44, 0.92],
                accent: [0.15, 0.45, 0.95],
                is_light: true,
            },
            ThemePreset::Custom => ThemePalette {
                bg: self.custom_bg_rgba,
                specular_top: [1.0, 1.0, 1.0, 0.28],
                specular_bottom: [1.0, 1.0, 1.0, 0.07],
                inner_tint: [
                    self.custom_accent_rgb[0],
                    self.custom_accent_rgb[1],
                    self.custom_accent_rgb[2],
                    0.06,
                ],
                text_primary: [0.97, 0.98, 1.0, 1.0],
                text_secondary: [0.74, 0.78, 0.86, 0.90],
                accent: self.custom_accent_rgb,
                is_light: false,
            },
        }
    }
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct ThemePalette {
    pub bg: [f64; 4],
    pub specular_top: [f64; 4],
    pub specular_bottom: [f64; 4],
    pub inner_tint: [f64; 4],
    pub text_primary: [f64; 4],
    pub text_secondary: [f64; 4],
    pub accent: [f64; 3],
    pub is_light: bool,
}
