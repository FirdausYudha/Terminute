//! `terminute-theme`: the appearance model - colors, fonts, and background.
//!
//! Pure data + validation + bundled presets; no UI. The whole thing serializes
//! to one `appearance.json` outside the vault (themes are not secret). Every
//! field has a default so partial or older files still load.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// App-chrome colors. These map 1:1 to the CSS variables the UI already uses
/// (`--accent`, `--panel`, …); `bg` is a full CSS background value so a preset
/// can ship a gradient.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct UiColors {
    pub accent: String,
    pub bg: String,
    pub panel: String,
    pub field: String,
    pub border: String,
    pub bar: String,
    pub fg: String,
}

const DEFAULT_BG: &str = "radial-gradient(1100px 760px at 72% 16%, rgba(27, 60, 120, 0.55), rgba(0, 0, 0, 0)), linear-gradient(160deg, #0c1a3a 0%, #0a1026 58%, #070b1a 100%)";

impl Default for UiColors {
    fn default() -> Self {
        Self {
            accent: "#6c5ce7".into(),
            bg: DEFAULT_BG.into(),
            panel: "#1c1c26".into(),
            field: "#0e0e14".into(),
            border: "#333333".into(),
            bar: "rgba(28, 28, 38, 0.82)".into(),
            fg: "#e8e8ea".into(),
        }
    }
}

/// Terminal colors + font. `ansi` is the 16-colour palette in xterm order
/// (black, red, green, yellow, blue, magenta, cyan, white, then the 8 bright).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct TerminalTheme {
    pub bg: String,
    pub fg: String,
    pub cursor: String,
    pub selection: String,
    pub ansi: Vec<String>,
    pub font_family: String,
    pub font_size: u16,
}

fn default_ansi() -> Vec<String> {
    [
        "#1e1e28", "#ff5c57", "#5af78e", "#f3f99d", "#57c7ff", "#ff6ac1", "#9aedfe", "#f1f1f0",
        "#686868", "#ff5c57", "#5af78e", "#f3f99d", "#57c7ff", "#ff6ac1", "#9aedfe", "#ffffff",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

impl Default for TerminalTheme {
    fn default() -> Self {
        Self {
            bg: "#0a1026".into(),
            fg: "#e8e8ea".into(),
            cursor: "#6c5ce7".into(),
            selection: "rgba(108, 92, 231, 0.3)".into(),
            ansi: default_ansi(),
            font_family: "JetBrains Mono, Consolas, monospace".into(),
            font_size: 14,
        }
    }
}

/// A colour wash over the background.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Tint {
    pub color: String,
    pub strength: f32,
}

impl Default for Tint {
    fn default() -> Self {
        Self {
            color: "#000000".into(),
            strength: 0.0,
        }
    }
}

/// The background layer behind the workspace. With no image, the `ui.bg`
/// gradient shows and `opacity`/`blur` are moot.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Background {
    #[serde(default)]
    pub image: Option<String>,
    #[serde(default = "default_fit")]
    pub fit: String,
    #[serde(default = "default_position")]
    pub position: String,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
    #[serde(default)]
    pub blur: f32,
    #[serde(default)]
    pub vignette: f32,
    #[serde(default)]
    pub tint: Tint,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            image: None,
            fit: default_fit(),
            position: default_position(),
            opacity: default_opacity(),
            blur: 0.0,
            vignette: 0.0,
            tint: Tint::default(),
        }
    }
}

fn default_fit() -> String {
    "cover".into()
}
fn default_position() -> String {
    "center".into()
}
fn default_opacity() -> f32 {
    0.35
}

/// The sidebar "glass": how transparent, how dimmed, and how blurred it is over
/// the workspace background. Lets the panel read cleanly on top of an image.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct SidebarStyle {
    /// Panel background alpha (0 = fully see-through, 1 = opaque).
    #[serde(default = "default_sidebar_opacity")]
    pub opacity: f32,
    /// Extra black overlay (0 = none, 1 = black).
    #[serde(default)]
    pub dim: f32,
    /// Backdrop blur in pixels.
    #[serde(default = "default_sidebar_blur")]
    pub blur: f32,
}

impl Default for SidebarStyle {
    fn default() -> Self {
        Self {
            opacity: default_sidebar_opacity(),
            dim: 0.0,
            blur: default_sidebar_blur(),
        }
    }
}

fn default_sidebar_opacity() -> f32 {
    0.82
}
fn default_sidebar_blur() -> f32 {
    6.0
}

/// The whole appearance: one of these is the live theme.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Theme {
    #[serde(default = "default_name")]
    pub name: String,
    #[serde(default)]
    pub ui: UiColors,
    #[serde(default)]
    pub terminal: TerminalTheme,
    #[serde(default = "default_ui_font")]
    pub ui_font: String,
    #[serde(default)]
    pub background: Background,
    #[serde(default)]
    pub sidebar: SidebarStyle,
}

fn default_name() -> String {
    "Midnight".into()
}
fn default_ui_font() -> String {
    "system-ui, sans-serif".into()
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            name: default_name(),
            ui: UiColors::default(),
            terminal: TerminalTheme::default(),
            ui_font: default_ui_font(),
            background: Background::default(),
            sidebar: SidebarStyle::default(),
        }
    }
}

/// A colour is accepted if it looks like a hex (`#rgb`/`#rrggbb`/`#rrggbbaa`)
/// or a `rgb(...)`/`rgba(...)` function. Lenient on purpose - the UI, not this,
/// is the colour picker; this only catches obvious garbage.
fn is_color(s: &str) -> bool {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        matches!(hex.len(), 3 | 4 | 6 | 8) && hex.chars().all(|c| c.is_ascii_hexdigit())
    } else {
        s.starts_with("rgb(") || s.starts_with("rgba(")
    }
}

impl Theme {
    /// Reject obviously invalid themes. `ui.bg` is skipped (it may be a gradient).
    pub fn validate(&self) -> Result<(), String> {
        let t = &self.terminal;
        if t.ansi.len() != 16 {
            return Err(format!(
                "terminal palette must have 16 colours, got {}",
                t.ansi.len()
            ));
        }
        let mut solids = vec![
            &self.ui.accent,
            &self.ui.panel,
            &self.ui.field,
            &self.ui.border,
            &self.ui.bar,
            &self.ui.fg,
            &t.bg,
            &t.fg,
            &t.cursor,
            &t.selection,
            &self.background.tint.color,
        ];
        solids.extend(t.ansi.iter());
        for c in solids {
            if !is_color(c) {
                return Err(format!("not a colour: {c:?}"));
            }
        }
        if !(6..=48).contains(&t.font_size) {
            return Err(format!("font size {} out of range (6-48)", t.font_size));
        }
        let s = &self.sidebar;
        for (name, v, hi) in [
            ("opacity", s.opacity, 1.0),
            ("dim", s.dim, 1.0),
            ("blur", s.blur, 40.0),
        ] {
            if !(0.0..=hi).contains(&v) {
                return Err(format!("sidebar {name} {v} out of range (0-{hi})"));
            }
        }
        Ok(())
    }
}

/// The bundled themes offered in the picker. The first is the default.
pub fn presets() -> Vec<Theme> {
    let midnight = Theme::default();

    let light = Theme {
        name: "Daylight".into(),
        ui: UiColors {
            accent: "#5a4bd4".into(),
            bg: "linear-gradient(160deg, #eef1f8 0%, #e3e8f5 100%)".into(),
            panel: "#ffffff".into(),
            field: "#f1f3fa".into(),
            border: "#d2d7e4".into(),
            bar: "rgba(255, 255, 255, 0.85)".into(),
            fg: "#1a1c22".into(),
        },
        terminal: TerminalTheme {
            bg: "#f7f8fc".into(),
            fg: "#1a1c22".into(),
            cursor: "#5a4bd4".into(),
            selection: "rgba(90, 75, 212, 0.25)".into(),
            ..TerminalTheme::default()
        },
        ..Theme::default()
    };

    let contrast = Theme {
        name: "High contrast".into(),
        ui: UiColors {
            accent: "#00e0ff".into(),
            bg: "#000000".into(),
            panel: "#0a0a0a".into(),
            field: "#000000".into(),
            border: "#555555".into(),
            bar: "rgba(0, 0, 0, 0.95)".into(),
            fg: "#ffffff".into(),
        },
        terminal: TerminalTheme {
            bg: "#000000".into(),
            fg: "#ffffff".into(),
            cursor: "#00e0ff".into(),
            selection: "rgba(0, 224, 255, 0.4)".into(),
            ..TerminalTheme::default()
        },
        ..Theme::default()
    };

    vec![midnight, light, contrast]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_are_valid_and_roundtrip() {
        for p in presets() {
            p.validate()
                .unwrap_or_else(|e| panic!("{} invalid: {e}", p.name));
            let json = serde_json::to_string(&p).unwrap();
            let back: Theme = serde_json::from_str(&json).unwrap();
            assert_eq!(p, back);
        }
    }

    #[test]
    fn partial_json_fills_defaults() {
        // Only a name - everything else must default.
        let t: Theme = serde_json::from_str(r#"{"name":"mine"}"#).unwrap();
        assert_eq!(t.name, "mine");
        assert_eq!(t.terminal.ansi.len(), 16);
        assert_eq!(t.background.fit, "cover");
        assert_eq!(t.ui.accent, "#6c5ce7");
    }

    #[test]
    fn validate_rejects_bad_color_and_size() {
        let mut t = Theme::default();
        t.terminal.fg = "not-a-color".into();
        assert!(t.validate().is_err());

        let mut t = Theme::default();
        t.terminal.font_size = 200;
        assert!(t.validate().is_err());

        let mut t = Theme::default();
        t.terminal.ansi.pop();
        assert!(t.validate().is_err());
    }
}
