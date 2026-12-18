//! Per-platform design languages with each system's own colour roles.
//! Apple = Liquid Glass over solid black / cream. Fluent, libadwaita and Material 3 are drawn the
//! way those systems draw themselves: flat, tonal, hairline borders, almost no shadow.
use lglass::canvas::{rgba, Color};
use lglass::spring::SpringCfg;
use lglass::{Material, Platform};

pub const FONT_INTER: usize = 0; // regular, +1 semibold, +2 bold
pub const FONT_ROBOTO: usize = 3; // regular, +1 medium, +2 bold

#[derive(Clone, Copy)]
pub struct Theme {
    pub platform: Platform,
    pub dark: bool,
    /// Glass material (Apple only).
    pub mat: Material,
    /// Solid window background.
    pub bg: Color,
    /// Card / container fill.
    pub surface: Color,
    /// Header bar fill (libadwaita / M3 app bar).
    pub header: Color,
    /// Default button / control fill.
    pub control: Color,
    /// Tonal fill (M3 secondary container / selected segment).
    pub tonal: Color,
    pub on_tonal: Color,
    pub outline: Color,
    pub text: Color,
    pub text2: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub players: [Color; 2],
    /// Flat tile fills and the text on them.
    pub pc: [Color; 2],
    pub on_pc: [Color; 2],
    pub font: usize,
    pub press: SpringCfg,
    pub grow: f32,
    pub groove: Color,
    pub scrim: Color,
    pub jelly: bool,
    pub line_w: f32,
    pub title_weight: usize,
    pub panel_r: f32,
    /// 0..1: how strongly colours tint glass (Apple).
    pub tint_k: f32,
}

fn hx(h: u32) -> Color {
    rgba(h)
}
fn ha(h: u32, a: f32) -> Color {
    let c = rgba(h);
    [c[0], c[1], c[2], a]
}

impl Theme {
    pub fn new(platform: Platform, dark: bool, strength: f32) -> Self {
        let mut mat = platform.material(dark);
        mat.refraction = (mat.refraction * strength).min(2.0);
        mat.specular *= strength.max(0.3);
        let d = dark;
        let base = Theme {
            platform,
            dark,
            mat,
            bg: hx(0),
            surface: hx(0),
            header: hx(0),
            control: hx(0),
            tonal: hx(0),
            on_tonal: hx(0),
            outline: hx(0),
            text: hx(0),
            text2: hx(0),
            accent: hx(0),
            on_accent: hx(0xFFFFFF),
            players: [hx(0); 2],
            pc: [hx(0); 2],
            on_pc: [hx(0); 2],
            font: FONT_INTER,
            press: SpringCfg::LIQUID,
            grow: 0.0,
            groove: hx(0),
            scrim: hx(0),
            jelly: false,
            line_w: 1.0,
            title_weight: 2,
            panel_r: 12.0,
            tint_k: 0.5,
        };
        match platform {
            Platform::Apple => Theme {
                bg: if d { hx(0x000000) } else { hx(0xF4F0E6) },
                surface: if d { ha(0xFFFFFF, 0.07) } else { ha(0xFFFFFF, 0.5) },
                text: if d { [1.0, 1.0, 1.0, 1.0] } else { [0.0, 0.0, 0.0, 0.92] },
                text2: if d { [1.0, 1.0, 1.0, 0.60] } else { [0.0, 0.0, 0.0, 0.55] },
                accent: if d { hx(0x0A84FF) } else { hx(0x007AFF) },
                players: if d { [hx(0x0A84FF), hx(0xFF9F0A)] } else { [hx(0x007AFF), hx(0xFF9500)] },
                groove: if d { [1.0, 1.0, 1.0, 0.13] } else { [0.0, 0.0, 0.0, 0.12] },
                scrim: if d { [0.0, 0.0, 0.0, 0.5] } else { [0.0, 0.0, 0.0, 0.18] },
                press: SpringCfg::LIQUID,
                grow: 0.12,
                jelly: true,
                title_weight: 2,
                panel_r: 36.0,
                ..base
            },
            Platform::Fluent => Theme {
                // WinUI 3 / Windows 11 (Mica base, card + control fills, stroke colours)
                bg: if d { hx(0x202020) } else { hx(0xF3F3F3) },
                surface: if d { hx(0x2B2B2B) } else { hx(0xFBFBFB) },
                header: if d { hx(0x202020) } else { hx(0xF3F3F3) },
                control: if d { hx(0x2F2F2F) } else { hx(0xFBFBFB) },
                tonal: if d { ha(0xFFFFFF, 0.09) } else { ha(0x000000, 0.06) },
                on_tonal: if d { hx(0xFFFFFF) } else { hx(0x1A1A1A) },
                outline: if d { ha(0xFFFFFF, 0.09) } else { ha(0x000000, 0.10) },
                text: if d { hx(0xFFFFFF) } else { hx(0x1A1A1A) },
                text2: if d { ha(0xFFFFFF, 0.79) } else { ha(0x000000, 0.61) },
                accent: if d { hx(0x60CDFF) } else { hx(0x0067C0) },
                on_accent: if d { hx(0x000000) } else { hx(0xFFFFFF) },
                players: if d { [hx(0x60CDFF), hx(0xFF8C3A)] } else { [hx(0x0067C0), hx(0xD2560A)] },
                pc: if d { [hx(0x0B4A66), hx(0x6B3410)] } else { [hx(0xD0E7F8), hx(0xFBDDC8)] },
                on_pc: if d { [hx(0xFFFFFF), hx(0xFFFFFF)] } else { [hx(0x003E73), hx(0x6B2A00)] },
                press: SpringCfg::new(0.2, 1.0),
                grow: 0.0,
                groove: if d { ha(0xFFFFFF, 0.10) } else { ha(0x000000, 0.10) },
                scrim: if d { ha(0x000000, 0.45) } else { ha(0x000000, 0.30) },
                line_w: 0.9,
                title_weight: 1,
                panel_r: 8.0,
                ..base
            },
            Platform::Gnome => Theme {
                // libadwaita 1.x named colours
                bg: if d { hx(0x242424) } else { hx(0xFAFAFA) },
                surface: if d { hx(0x303030) } else { hx(0xFFFFFF) },
                header: if d { hx(0x303030) } else { hx(0xEBEBEB) },
                control: if d { ha(0xFFFFFF, 0.10) } else { ha(0x000000, 0.08) },
                tonal: if d { ha(0xFFFFFF, 0.14) } else { hx(0xFFFFFF) },
                on_tonal: if d { hx(0xFFFFFF) } else { hx(0x323232) },
                outline: if d { ha(0xFFFFFF, 0.08) } else { ha(0x000000, 0.12) },
                text: if d { hx(0xFFFFFF) } else { hx(0x323232) },
                text2: if d { ha(0xFFFFFF, 0.6) } else { ha(0x000000, 0.55) },
                accent: hx(0x3584E4),
                on_accent: hx(0xFFFFFF),
                players: if d { [hx(0x62A0EA), hx(0xFFA348)] } else { [hx(0x3584E4), hx(0xE66100)] },
                pc: if d { [hx(0x1B3F6B), hx(0x6B3A0B)] } else { [hx(0xDCE9FA), hx(0xFCE3CF)] },
                on_pc: if d { [hx(0xFFFFFF), hx(0xFFFFFF)] } else { [hx(0x1A5FB4), hx(0xA64B00)] },
                press: SpringCfg::new(0.22, 1.0),
                grow: 0.0,
                groove: if d { ha(0xFFFFFF, 0.09) } else { ha(0x000000, 0.10) },
                scrim: ha(0x000000, if d { 0.5 } else { 0.35 }),
                line_w: 0.9,
                title_weight: 2,
                panel_r: 12.0,
                ..base
            },
            Platform::Material3 => Theme {
                // Material 3 baseline (purple seed) colour roles
                bg: if d { hx(0x141218) } else { hx(0xFEF7FF) },
                surface: if d { hx(0x211F26) } else { hx(0xF3EDF7) },
                header: if d { hx(0x141218) } else { hx(0xFEF7FF) },
                control: if d { hx(0x2B2930) } else { hx(0xECE6F0) },
                tonal: if d { hx(0x4A4458) } else { hx(0xE8DEF8) },
                on_tonal: if d { hx(0xE8DEF8) } else { hx(0x1D192B) },
                outline: if d { hx(0x938F99) } else { hx(0x79747E) },
                text: if d { hx(0xE6E0E9) } else { hx(0x1D1B20) },
                text2: if d { hx(0xCAC4D0) } else { hx(0x49454F) },
                accent: if d { hx(0xD0BCFF) } else { hx(0x6750A4) },
                on_accent: if d { hx(0x381E72) } else { hx(0xFFFFFF) },
                players: if d { [hx(0xD0BCFF), hx(0xEFB8C8)] } else { [hx(0x6750A4), hx(0x7D5260)] },
                pc: if d { [hx(0x4F378B), hx(0x633B48)] } else { [hx(0xEADDFF), hx(0xFFD8E4)] },
                on_pc: if d { [hx(0xEADDFF), hx(0xFFD8E4)] } else { [hx(0x21005D), hx(0x31111D)] },
                font: FONT_ROBOTO,
                press: SpringCfg::new(0.34, 0.7),
                grow: 0.0,
                groove: if d { ha(0xFFFFFF, 0.10) } else { ha(0x000000, 0.10) },
                scrim: ha(0x000000, 0.32),
                line_w: 1.0,
                title_weight: 1,
                panel_r: 28.0,
                ..base
            },
        }
    }
    /// Apply user colour choices (accent / player colours) on top of the platform defaults.
    pub fn with_colors(mut self, accent: Option<Color>, p1: Option<Color>, p2: Option<Color>, tint_k: f32) -> Self {
        self.tint_k = tint_k;
        if let Some(a) = accent {
            self.accent = a;
            let lum = 0.299 * a[0] + 0.587 * a[1] + 0.114 * a[2];
            self.on_accent = if lum > 0.62 { [0.0, 0.0, 0.0, 0.9] } else { [1.0, 1.0, 1.0, 1.0] };
            if self.platform == Platform::Material3 {
                self.apply_m3_seed(a);
            }
        }
        if let Some(c) = p1 {
            self.players[0] = c;
        }
        if let Some(c) = p2 {
            self.players[1] = c;
        }
        if accent.is_some() || p1.is_some() || p2.is_some() {
            let mixc = |a: Color, b: Color, t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, 1.0];
            for i in 0..2 {
                let p = self.players[i];
                if self.platform != Platform::Material3 || p1.is_some() || p2.is_some() {
                    self.pc[i] = mixc(self.surface, p, if self.dark { 0.40 } else { 0.22 });
                    self.on_pc[i] = if self.dark { mixc(p, [1.0; 4], 0.82) } else { mixc(p, [0.0, 0.0, 0.0, 1.0], 0.5) };
                }
            }
        }
        self
    }
    /// Material You: regenerate the whole tonal palette from a seed colour (the accent), as Android's
    /// dynamic colour does, instead of leaving the baseline purple surfaces under a different accent.
    fn apply_m3_seed(&mut self, seed: Color) {
        let (h, sat, _) = rgb_to_hsl(seed);
        let d = self.dark;
        let chroma = sat.clamp(0.0, 0.75);
        let t = |s: f32, l: f32| hsl_to_rgb(h, (s * (0.35 + chroma)).clamp(0.0, 1.0), l);
        if d {
            self.bg = t(0.40, 0.08);
            self.header = self.bg;
            self.surface = t(0.35, 0.13);
            self.control = t(0.32, 0.17);
            self.tonal = t(0.40, 0.30);
            self.on_tonal = t(0.90, 0.91);
            self.outline = t(0.12, 0.58);
            self.text = t(0.20, 0.91);
            self.text2 = t(0.18, 0.80);
            self.accent = hsl_to_rgb(h, (0.35 + chroma * 0.6).clamp(0.0, 0.9), 0.78);
            self.on_accent = t(0.9, 0.20);
        } else {
            self.bg = t(1.0, 0.985);
            self.header = self.bg;
            self.surface = t(0.55, 0.95);
            self.control = t(0.45, 0.92);
            self.tonal = t(0.70, 0.90);
            self.on_tonal = t(0.60, 0.14);
            self.outline = t(0.12, 0.47);
            self.text = t(0.15, 0.12);
            self.text2 = t(0.15, 0.30);
            self.accent = hsl_to_rgb(h, (0.30 + chroma * 0.6).clamp(0.0, 0.85), 0.36);
            self.on_accent = [1.0, 1.0, 1.0, 1.0];
        }
        // players follow the seed: primary + a tertiary a little way round the colour wheel
        self.players[0] = self.accent;
        let ter = (h + 0.14).fract();
        self.players[1] = if d { hsl_to_rgb(ter, 0.55, 0.80) } else { hsl_to_rgb(ter, 0.45, 0.38) };
        self.groove = if d { [1.0, 1.0, 1.0, 0.10] } else { [0.0, 0.0, 0.0, 0.10] };
    }

    pub fn is_glass(&self) -> bool {
        self.platform == Platform::Apple
    }
    pub fn bold(&self) -> usize {
        self.font + self.title_weight
    }
    pub fn semi(&self) -> usize {
        self.font + 1
    }
}

/// Query the OS appearance (native desktop). `None` = unknown.
pub fn system_dark() -> Option<bool> {
    #[cfg(target_os = "linux")]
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

fn rgb_to_hsl(c: Color) -> (f32, f32, f32) {
    let (r, g, b) = (c[0], c[1], c[2]);
    let mx = r.max(g).max(b);
    let mn = r.min(g).min(b);
    let l = (mx + mn) * 0.5;
    if (mx - mn).abs() < 1e-6 {
        return (0.0, 0.0, l);
    }
    let d = mx - mn;
    let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
    let h = if mx == r { ((g - b) / d + if g < b { 6.0 } else { 0.0 }) / 6.0 } else if mx == g { ((b - r) / d + 2.0) / 6.0 } else { ((r - g) / d + 4.0) / 6.0 };
    (h, s, l)
}

fn hsl_to_rgb(h: f32, s: f32, l: f32) -> Color {
    let q = if l < 0.5 { l * (1.0 + s) } else { l + s - l * s };
    let p = 2.0 * l - q;
    let f = |mut t: f32| {
        t = t.rem_euclid(1.0);
        if t < 1.0 / 6.0 {
            p + (q - p) * 6.0 * t
        } else if t < 0.5 {
            q
        } else if t < 2.0 / 3.0 {
            p + (q - p) * (2.0 / 3.0 - t) * 6.0
        } else {
            p
        }
    };
    [f(h + 1.0 / 3.0), f(h), f(h - 1.0 / 3.0), 1.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hsl_round_trips() {
        for c in [[0.2, 0.5, 0.9, 1.0], [0.8, 0.1, 0.1, 1.0], [0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 1.0, 1.0], [0.3, 0.3, 0.3, 1.0]] {
            let (h, s, l) = rgb_to_hsl(c);
            let b = hsl_to_rgb(h, s, l);
            for i in 0..3 {
                assert!((c[i] - b[i]).abs() < 0.01, "{c:?} -> {b:?}");
            }
        }
    }

    #[test]
    fn material3_surfaces_follow_the_accent_hue() {
        let green = rgba(0x30D158);
        for dark in [false, true] {
            let base = Theme::new(Platform::Material3, dark, 1.0);
            let seeded = base.with_colors(Some(green), None, None, 0.5);
            let hue = |c: Color| rgb_to_hsl(c).0;
            // the default purple surfaces must be replaced by green-ish ones, not just the accent
            assert!((hue(seeded.surface) - hue(green)).abs() < 0.08, "surface hue {}", hue(seeded.surface));
            assert!((hue(seeded.tonal) - hue(green)).abs() < 0.08);
            assert!((hue(base.surface) - hue(seeded.surface)).abs() > 0.1);
            // and the player colours follow the seed
            assert_eq!(seeded.players[0], seeded.accent);
        }
    }

    #[test]
    fn explicit_player_colours_win_over_the_seed() {
        let t = Theme::new(Platform::Material3, true, 1.0).with_colors(Some(rgba(0x30D158)), None, Some(rgba(0xFF375F)), 0.5);
        assert_eq!(t.players[1], rgba(0xFF375F));
    }

    #[test]
    fn only_apple_is_glass_and_every_theme_has_contrast() {
        for p in Platform::ALL {
            for dark in [false, true] {
                let t = Theme::new(p, dark, 1.0);
                assert_eq!(t.is_glass(), p == Platform::Apple);
                let lum = |c: Color| 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
                assert!((lum(t.text) - lum(t.bg)).abs() > 0.4, "{p:?} dark={dark}: text/background contrast too low");
                assert!((lum(t.on_accent) - lum(t.accent)).abs() > 0.25, "{p:?} dark={dark}: label on accent unreadable");
            }
        }
    }
}
