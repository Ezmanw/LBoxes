//! Per-platform design languages. Each platform gets its own palette, wallpaper, type,
//! shape language, glass material and motion feel — the default is whatever the OS uses.
use lglass::canvas::{rgba, Color};
use lglass::spring::SpringCfg;
use lglass::{BackdropParams, Material, Platform};

pub const FONT_INTER: usize = 0; // regular, +1 semibold, +2 bold
pub const FONT_ROBOTO: usize = 3; // regular, +1 medium, +2 bold

#[derive(Clone, Copy)]
pub struct Theme {
    pub platform: Platform,
    pub dark: bool,
    pub mat: Material,
    pub bd: BackdropParams,
    pub text: Color,
    pub text2: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub players: [Color; 2],
    pub font: usize,
    /// Corner style: None = fully round (pill); Some(r) = fixed radius in u.
    pub corner: Option<f32>,
    pub panel_r: f32,
    pub press: SpringCfg,
    /// Press scale delta (+ grows like liquid glass, - shrinks like Fluent/M3).
    pub grow: f32,
    pub groove: Color,
    pub scrim: Color,
    /// Apple-style jelly (stretch while moving).
    pub jelly: bool,
    pub line_w: f32,
    pub title_weight: usize,
}

fn c(r: f32, g: f32, b: f32, a: f32) -> [f32; 4] {
    [r, g, b, a]
}

impl Theme {
    pub fn new(platform: Platform, dark: bool, strength: f32) -> Self {
        let mut mat = platform.material(dark);
        // "glass strength" scales the optical effects of whatever material is active
        mat.refraction = (mat.refraction * strength).min(2.0);
        mat.specular *= strength.max(0.3);
        mat.dispersion *= strength;
        let d = dark;
        let mut t = match platform {
            Platform::Apple => Theme {
                platform,
                dark,
                mat,
                bd: green(platform, d),
                text: if d { [1.0, 1.0, 1.0, 0.96] } else { [0.05, 0.06, 0.10, 0.92] },
                text2: if d { [1.0, 1.0, 1.0, 0.62] } else { [0.05, 0.06, 0.10, 0.58] },
                accent: if d { rgba(0x0A84FF) } else { rgba(0x007AFF) },
                on_accent: [1.0; 4],
                players: if d { [rgba(0x2E9BFF), rgba(0xFF5C7A)] } else { [rgba(0x007AFF), rgba(0xFF2D55)] },
                font: FONT_INTER,
                corner: None,
                panel_r: 38.0,
                press: SpringCfg::LIQUID,
                grow: 0.12,
                groove: if d { [1.0, 1.0, 1.0, 0.16] } else { [0.0, 0.0, 0.0, 0.14] },
                scrim: if d { [0.0, 0.03, 0.01, 0.55] } else { [0.1, 0.2, 0.14, 0.34] },
                jelly: true,
                line_w: 1.0,
                title_weight: 2,
            },
            Platform::Fluent => Theme {
                platform,
                dark,
                mat,
                bd: green(platform, d),
                text: if d { [1.0, 1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0, 0.9] },
                text2: if d { [1.0, 1.0, 1.0, 0.7] } else { [0.0, 0.0, 0.0, 0.62] },
                accent: if d { rgba(0x60CDFF) } else { rgba(0x0067C0) },
                on_accent: if d { [0.0, 0.0, 0.0, 0.9] } else { [1.0; 4] },
                players: if d { [rgba(0x60CDFF), rgba(0xFF7A9C)] } else { [rgba(0x0067C0), rgba(0xC42B1C)] },
                font: FONT_INTER,
                corner: Some(8.0),
                panel_r: 12.0,
                press: SpringCfg::new(0.22, 0.95),
                grow: -0.03,
                groove: if d { [1.0, 1.0, 1.0, 0.14] } else { [0.0, 0.0, 0.0, 0.12] },
                scrim: if d { [0.0, 0.0, 0.0, 0.40] } else { [0.0, 0.0, 0.0, 0.22] },
                jelly: false,
                line_w: 0.85,
                title_weight: 1,
            },
            Platform::Gnome => Theme {
                platform,
                dark,
                mat,
                bd: green(platform, d),
                text: if d { [1.0, 1.0, 1.0, 1.0] } else { [0.12, 0.12, 0.13, 1.0] },
                text2: if d { [1.0, 1.0, 1.0, 0.62] } else { [0.0, 0.0, 0.0, 0.58] },
                accent: if d { rgba(0x78AEED) } else { rgba(0x3584E4) },
                on_accent: if d { [0.0, 0.0, 0.0, 0.85] } else { [1.0; 4] },
                players: if d { [rgba(0x78AEED), rgba(0xF66151)] } else { [rgba(0x3584E4), rgba(0xE01B24)] },
                font: FONT_INTER,
                corner: Some(12.0),
                panel_r: 16.0,
                press: SpringCfg::new(0.25, 1.0),
                grow: 0.0,
                groove: if d { [1.0, 1.0, 1.0, 0.10] } else { [0.0, 0.0, 0.0, 0.10] },
                scrim: if d { [0.0, 0.0, 0.0, 0.5] } else { [0.0, 0.0, 0.0, 0.3] },
                jelly: false,
                line_w: 0.9,
                title_weight: 2,
            },
            Platform::Material3 => Theme {
                platform,
                dark,
                mat,
                bd: green(platform, d),
                text: if d { rgba(0xE6E0E9) } else { rgba(0x1D1B20) },
                text2: if d { rgba(0xCAC4D0) } else { rgba(0x49454F) },
                accent: if d { rgba(0xD0BCFF) } else { rgba(0x6750A4) },
                on_accent: if d { rgba(0x381E72) } else { [1.0; 4] },
                players: if d { [rgba(0xD0BCFF), rgba(0xEFB8C8)] } else { [rgba(0x6750A4), rgba(0x984061)] },
                font: FONT_ROBOTO,
                corner: None,
                panel_r: 28.0,
                press: SpringCfg::new(0.36, 0.58),
                grow: -0.04,
                groove: if d { [1.0, 1.0, 1.0, 0.12] } else { [0.0, 0.0, 0.0, 0.10] },
                scrim: if d { [0.0, 0.0, 0.0, 0.5] } else { [0.12, 0.1, 0.16, 0.3] },
                jelly: false,
                line_w: 1.0,
                title_weight: 1,
            },
        };
        t.mat.merge = 0.0;
        t
    }
    pub fn bold(&self) -> usize {
        self.font + self.title_weight
    }
    pub fn semi(&self) -> usize {
        self.font + 1
    }
    /// Corner radius for a control of height h.
    pub fn r(&self, h: f32) -> f32 {
        match self.corner {
            None => h * 0.5,
            Some(r) => r.min(h * 0.5),
        }
    }
}


/// Query the OS appearance (native desktop). `None` = unknown.
pub fn system_dark() -> Option<bool> {
    #[cfg(any(target_os = "linux"))]
    {
        let o = std::process::Command::new("gsettings").args(["get", "org.gnome.desktop.interface", "color-scheme"]).output().ok()?;
        let s = String::from_utf8_lossy(&o.stdout).to_string();
        if s.contains("dark") {
            return Some(true);
        }
        if s.contains("light") || s.contains("default") {
            return Some(false);
        }
        None
    }
    #[cfg(target_os = "macos")]
    {
        let o = std::process::Command::new("defaults").args(["read", "-g", "AppleInterfaceStyle"]).output().ok()?;
        Some(String::from_utf8_lossy(&o.stdout).contains("Dark"))
    }
    #[cfg(target_os = "windows")]
    {
        let o = std::process::Command::new("reg")
            .args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"])
            .output()
            .ok()?;
        Some(String::from_utf8_lossy(&o.stdout).contains("0x0"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// Deep-green wallpapers, one per design language (dark / light).
fn green(p: Platform, d: bool) -> BackdropParams {
    let (base, blobs, size, motion) = match (p, d) {
        (Platform::Apple, true) => ([0.012, 0.055, 0.038], [c(0.03, 0.30, 0.18, 0.95), c(0.05, 0.38, 0.23, 0.90), c(0.02, 0.21, 0.16, 0.90), c(0.09, 0.32, 0.13, 0.70)], 0.40, 1.0),
        (Platform::Apple, false) => ([0.80, 0.90, 0.83], [c(0.60, 0.82, 0.67, 0.95), c(0.72, 0.89, 0.70, 0.90), c(0.54, 0.78, 0.72, 0.90), c(0.84, 0.93, 0.76, 0.70)], 0.45, 1.0),
        (Platform::Fluent, true) => ([0.008, 0.065, 0.055], [c(0.0, 0.32, 0.26, 0.95), c(0.03, 0.23, 0.21, 0.90), c(0.0, 0.36, 0.22, 0.80), c(0.05, 0.17, 0.15, 0.80)], 0.55, 0.5),
        (Platform::Fluent, false) => ([0.84, 0.93, 0.89], [c(0.55, 0.85, 0.75, 0.95), c(0.66, 0.90, 0.82, 0.90), c(0.60, 0.88, 0.70, 0.80), c(0.76, 0.93, 0.88, 0.80)], 0.55, 0.5),
        (Platform::Gnome, true) => ([0.085, 0.115, 0.098], [c(0.12, 0.30, 0.20, 0.50), c(0.10, 0.22, 0.18, 0.40), c(0.18, 0.32, 0.15, 0.35), c(0.08, 0.20, 0.20, 0.30)], 0.60, 0.35),
        (Platform::Gnome, false) => ([0.91, 0.94, 0.92], [c(0.70, 0.86, 0.76, 0.70), c(0.78, 0.90, 0.80, 0.60), c(0.74, 0.88, 0.84, 0.55), c(0.86, 0.93, 0.80, 0.45)], 0.60, 0.35),
        (Platform::Material3, true) => ([0.055, 0.085, 0.065], [c(0.12, 0.29, 0.18, 0.85), c(0.15, 0.26, 0.21, 0.75), c(0.10, 0.21, 0.16, 0.90), c(0.19, 0.29, 0.14, 0.60)], 0.50, 0.6),
        (Platform::Material3, false) => ([0.95, 0.98, 0.95], [c(0.78, 0.92, 0.80, 1.0), c(0.84, 0.95, 0.84, 0.95), c(0.76, 0.91, 0.86, 0.90), c(0.88, 0.96, 0.80, 0.70)], 0.50, 0.6),
    };
    BackdropParams { time: 0.0, base, blobs, blob_size: size, motion, grid: 0.0, parallax: [0.0; 2] }
}
