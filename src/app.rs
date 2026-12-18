use crate::board::{BoardView, Geom};
use crate::game::{self, Edge, Level, Rng};
use crate::theme::{self, Theme};
use crate::ui::*;
use lglass::canvas::*;
use lglass::miniquad::*;
use lglass::motion::Motion;
use lglass::spring::*;
use lglass::{Glass, GlassRenderer, Platform, Shape};

#[derive(Clone, Copy, PartialEq)]
pub enum Scene {
    Menu,
    Game,
}

#[derive(Clone)]
pub struct Settings {
    pub platform: Platform,
    pub appearance: usize, // 0 light, 1 dark, 2 system
    pub strength: f32,     // glass tint strength 0..1
    pub accent: Option<usize>,
    pub p1: Option<usize>,
    pub p2: Option<usize>,
    pub motion: bool,
    pub haptics: bool,
    pub native_platform: Platform,
}

impl Settings {
    fn encode(&self, setup: &Setup) -> String {
        let opt = |o: Option<usize>| o.map(|v| v as i32).unwrap_or(-1);
        format!(
            "platform={}\nappearance={}\ntint={:.3}\naccent={}\np1={}\np2={}\nmotion={}\nhaptics={}\nsize={}\nlevel={}\nfirst={}\n",
            Platform::ALL.iter().position(|p| *p == self.platform).unwrap_or(0),
            self.appearance,
            self.strength,
            opt(self.accent),
            opt(self.p1),
            opt(self.p2),
            self.motion as u8,
            self.haptics as u8,
            setup.size,
            setup.level,
            setup.first as u8,
        )
    }

    /// Apply saved values (anything missing or out of range is ignored).
    fn apply(&mut self, setup: &mut Setup, text: &str) {
        let m = crate::store::parse(text);
        let num = |k: &str| m.get(k).and_then(|v| v.parse::<i32>().ok());
        let swatch = |k: &str| num(k).filter(|v| *v >= 0 && (*v as usize) < SWATCHES.len()).map(|v| v as usize);
        if let Some(v) = num("platform").filter(|v| (0..Platform::ALL.len() as i32).contains(v)) {
            self.platform = Platform::ALL[v as usize];
        }
        if let Some(v) = num("appearance").filter(|v| (0..3).contains(v)) {
            self.appearance = v as usize;
        }
        if let Some(v) = m.get("tint").and_then(|v| v.parse::<f32>().ok()) {
            self.strength = v.clamp(0.0, 1.0);
        }
        self.accent = swatch("accent");
        self.p1 = swatch("p1");
        self.p2 = swatch("p2");
        if let Some(v) = num("motion") {
            self.motion = v != 0;
        }
        if let Some(v) = num("haptics") {
            self.haptics = v != 0;
        }
        if let Some(v) = num("size").filter(|v| (0..4).contains(v)) {
            setup.size = v as usize;
        }
        if let Some(v) = num("level").filter(|v| (0..3).contains(v)) {
            setup.level = v as usize;
        }
        if let Some(v) = num("first") {
            setup.first = v != 0;
        }
    }
}

pub struct Setup {
    pub size: usize,
    pub level: usize,
    pub first: bool,
    pub vs_ai: bool,
}

struct GameState {
    view: BoardView,
    vs_ai: bool,
    level: Level,
    human: [bool; 2],
    names: [String; 2],
    ai_timer: f32,
    ai_pick: Option<Edge>,
    over_timer: f32,
    pulse: [Spring; 2],
    bubble: SpringRect,
    edge_down: Option<Edge>,
}

#[derive(Default, Clone)]
pub struct ShotCfg {
    pub path: Option<String>,
    pub scene: String,
    pub tilt: Option<[f32; 2]>,
    pub size: (i32, i32),
    pub theme: Option<Platform>,
    pub light: bool,
    pub sheet: String,
    pub frames: u32,
    pub colors: Option<[Option<usize>; 3]>,
    /// headless touch test: tap the middle of the first free edge (finger down, then up on a later frame)
    pub tap: bool,
    /// headless: press and hold a widget (id, x offset in px from its centre) from frame 1 on
    pub hold: Option<(String, f32)>,
    /// headless: click a widget (press on frame 1, release on frame 2), then let the UI settle
    pub click: Option<String>,
    /// headless: load the saved settings file like a normal launch does
    pub use_saved: bool,
}

pub struct App {
    ctx: Box<dyn RenderingBackend>,
    r: GlassRenderer,
    c: Canvas,
    ui: Ui,
    st: Settings,
    setup: Setup,
    scene: Scene,
    menu_a: Spring,
    game_a: Spring,
    setup_a: Spring,
    settings_a: Spring,
    howto_a: Spring,
    over_a: Spring,
    game: Option<GameState>,
    hero: BoardView,
    hero_script: Vec<Edge>,
    hero_i: usize,
    hero_t: f32,
    motion: Motion,
    rng: Rng,
    time: f32,
    last: f64,
    sys_dark: Option<bool>,
    keys: [bool; 4],
    rdrag: Option<(f32, f32)>,
    touch: bool,
    par: Spring2,
    shot: ShotCfg,
    frame: u32,
    fb: (u32, u32),
    dpi: f32,
    grav: [f32; 2],
    saved: String,
    save_timer: f32,
    /// CI only: set from the Android system property `debug.lboxes.selftest`; the app then plays a whole game by itself (see ci/android-smoke.sh)
    selftest: Option<f32>,
    selftest_moves: u32,
}

/// Colour choices offered for the accent and each player.
pub const SWATCHES: [u32; 8] = [0x0A84FF, 0x30D158, 0x40C8E0, 0xBF5AF2, 0xFF375F, 0xFF9F0A, 0xFFD60A, 0x8E8E93];

/// Android only: is the CI self-test requested through `adb shell setprop debug.lboxes.selftest 1`?
fn selftest_requested() -> bool {
    #[cfg(target_os = "android")]
    {
        use std::ffi::{c_char, c_int};
        extern "C" {
            fn __system_property_get(name: *const c_char, value: *mut c_char) -> c_int;
        }
        let mut buf = [0 as c_char; 92]; // PROP_VALUE_MAX
        // SAFETY: bionic fills `buf` with a NUL-terminated string of at most PROP_VALUE_MAX bytes.
        let n = unsafe { __system_property_get(c"debug.lboxes.selftest".as_ptr(), buf.as_mut_ptr()) };
        n > 0 && buf[0] as u8 == b'1'
    }
    #[cfg(not(target_os = "android"))]
    {
        // desktops: `LBOXES_SELFTEST=1 lboxes` (handy for checking the self-test logic without an emulator)
        std::env::var("LBOXES_SELFTEST").map(|v| v == "1").unwrap_or(false)
    }
}

fn fonts() -> Vec<&'static [u8]> {
    vec![
        include_bytes!("../assets/fonts/Inter-Regular.ttf"),
        include_bytes!("../assets/fonts/Inter-SemiBold.ttf"),
        include_bytes!("../assets/fonts/Inter-Bold.ttf"),
        include_bytes!("../assets/fonts/Roboto-Regular.ttf"),
        include_bytes!("../assets/fonts/Roboto-Medium.ttf"),
        include_bytes!("../assets/fonts/Roboto-Bold.ttf"),
    ]
}

impl App {
    pub fn new(shot: ShotCfg) -> Self {
        let mut ctx = window::new_rendering_backend();
        let r = GlassRenderer::new(&mut *ctx);
        let c = Canvas::new(&mut *ctx, &fonts());
        let native = crate::sensors::web_platform().unwrap_or_else(Platform::detect);
        let st = Settings { platform: shot.theme.unwrap_or(native), appearance: if shot.path.is_some() { if shot.light { 0 } else { 1 } } else { 2 }, strength: 0.5, accent: None, p1: None, p2: None, motion: true, haptics: true, native_platform: native };
        let mut st = st;
        if let Some(c) = shot.colors {
            st.accent = c[0];
            st.p1 = c[1];
            st.p2 = c[2];
        }
        let sys_dark = if shot.path.is_some() { None } else { crate::sensors::web_dark().or_else(theme::system_dark) };
        let th = Theme::new(st.platform, true, 1.0);
        let mut hero = BoardView::new(3, 3);
        hero.labels = ["A".into(), "B".into()];
        // scripted showcase game for the menu
        let script = vec![
            Edge::H(0, 0), Edge::V(0, 0), Edge::H(1, 0), Edge::V(0, 1), Edge::H(0, 1), Edge::V(1, 1), Edge::H(1, 1), Edge::V(1, 0),
            Edge::V(0, 2), Edge::H(0, 2), Edge::H(1, 2), Edge::V(1, 3), Edge::V(0, 3), Edge::H(2, 0), Edge::V(2, 0), Edge::H(3, 0),
        ];
        let mut app = Self {
            ctx,
            r,
            c,
            ui: Ui::new(th),
            st,
            setup: Setup { size: 1, level: 1, first: true, vs_ai: true },
            scene: Scene::Menu,
            menu_a: Spring::new(1.0, SpringCfg::new(0.45, 0.85)),
            game_a: Spring::new(0.0, SpringCfg::new(0.45, 0.85)),
            setup_a: Spring::new(0.0, SpringCfg::new(0.4, 0.68)),
            settings_a: Spring::new(0.0, SpringCfg::new(0.4, 0.68)),
            howto_a: Spring::new(0.0, SpringCfg::new(0.4, 0.68)),
            over_a: Spring::new(0.0, SpringCfg::new(0.45, 0.62)),
            game: None,
            hero,
            hero_script: script,
            hero_i: 0,
            hero_t: 0.0,
            motion: Motion::new(),
            rng: Rng(0x2545F4914F6CDD1D),
            time: 0.0,
            last: date::now(),
            sys_dark,
            keys: [false; 4],
            rdrag: None,
            touch: false,
            par: Spring2::new(0.0, 0.0, SpringCfg::new(0.8, 0.8)),
            shot,
            frame: 0,
            fb: (0, 0),
            dpi: 1.0,
            grav: [0.0, 0.1],
            saved: String::new(),
            save_timer: 0.0,
            selftest: if selftest_requested() { Some(0.0) } else { None },
            selftest_moves: 0,
        };
        // remember the player's choices between launches (not in headless screenshot runs)
        if app.shot.path.is_none() || app.shot.use_saved {
            if let Some(text) = crate::store::load() {
                app.st.apply(&mut app.setup, &text);
            }
            app.saved = app.st.encode(&app.setup);
        }
        app.apply_shot_scene();
        app
    }

    /// CI self-test (Android emulator): start a pass-and-play game and place edges by itself, firing the same
    /// haptic and animation paths a real game does, then log the outcome to logcat.
    fn selftest_tick(&mut self, dt: f32) {
        let Some(t) = self.selftest else { return };
        let t = t + dt;
        self.selftest = Some(t);
        if self.game.is_none() && t > 1.5 {
            self.start_game(false);
            self.game_a.set(1.0);
            self.menu_a.set(0.0);
            lglass::miniquad::info!("LBOXES_SELFTEST started");
        }
        let step = (t / 0.3) as u32;
        if let Some(g) = self.game.as_mut() {
            if !g.view.board.is_over() && step > self.selftest_moves + 5 {
                if let Some(e) = g.view.board.free_edges().first().cloned() {
                    let done = g.view.play(e);
                    self.selftest_moves += 1;
                    let h = if done.is_empty() { crate::haptics::Haptic::Tick } else { crate::haptics::Haptic::Bump };
                    self.haptic(h);
                    if self.selftest_moves.is_multiple_of(8) {
                        lglass::miniquad::info!("LBOXES_SELFTEST moves={}", self.selftest_moves);
                    }
                }
            } else if g.view.board.is_over() && self.selftest_moves != u32::MAX {
                lglass::miniquad::info!("LBOXES_SELFTEST done moves={} scores={:?}", self.selftest_moves, g.view.board.scores);
                self.selftest_moves = u32::MAX;
                self.haptic(crate::haptics::Haptic::Thud);
            }
        }
    }

    /// A haptic tap, if the player has them on and this device can do them.
    fn haptic(&self, h: crate::haptics::Haptic) {
        if self.st.haptics && crate::haptics::available() {
            crate::haptics::play(h);
        }
    }

    fn dark(&self) -> bool {
        match self.st.appearance {
            0 => false,
            1 => true,
            _ => self.sys_dark.unwrap_or(true),
        }
    }

    fn apply_shot_scene(&mut self) {
        let sc = self.shot.scene.clone();
        if sc.is_empty() {
            return;
        }
        match sc.as_str() {
            "game" | "over" | "setup" | "settings" => {
                if sc == "game" || sc == "over" {
                    self.setup.size = 1;
                    self.start_game(true);
                    let g = self.game.as_mut().unwrap();
                    let mut rng = Rng(0xC0FFEE);
                    let total = g.view.board.all_edges().len();
                    let target = if sc == "over" { total } else { total * 6 / 10 };
                    for _ in 0..target {
                        if g.view.board.is_over() {
                            break;
                        }
                        let lv = if g.view.board.turn == 0 { Level::Hard } else { Level::Medium };
                        let e = game::choose(&g.view.board, lv, &mut rng);
                        g.view.play(e);
                    }
                    g.human = [true, false];
                    self.scene = Scene::Game;
                    self.menu_a.snap(0.0);
                    self.game_a.snap(1.0);
                    if sc == "over" {
                        g.over_timer = 2.0;
                    }
                } else if sc == "setup" {
                    self.setup_a.set(1.0);
                } else {
                    self.settings_a.set(1.0);
                }
            }
            _ => {}
        }
        if self.shot.sheet == "setup" {
            self.setup_a.set(1.0);
        }
        if self.shot.sheet == "settings" {
            self.settings_a.set(1.0);
        }
        if self.shot.sheet == "howto" {
            self.howto_a.set(1.0);
        }
    }

    fn start_game(&mut self, vs_ai: bool) {
        let n = 3 + self.setup.size;
        let mut view = BoardView::new(n, n);
        let level = [Level::Easy, Level::Medium, Level::Hard][self.setup.level];
        let (human, names): ([bool; 2], [String; 2]) = if vs_ai {
            if self.setup.first {
                ([true, false], ["You".into(), "Computer".into()])
            } else {
                ([false, true], ["Computer".into(), "You".into()])
            }
        } else {
            ([true, true], ["Player 1".into(), "Player 2".into()])
        };
        view.labels = if vs_ai {
            if self.setup.first { ["Y".into(), "C".into()] } else { ["C".into(), "Y".into()] }
        } else {
            ["1".into(), "2".into()]
        };
        self.game = Some(GameState {
            view,
            vs_ai,
            level,
            human,
            names,
            ai_timer: 0.0,
            ai_pick: None,
            over_timer: -1.0,
            pulse: [Spring::new(0.0, SpringCfg::BOUNCY), Spring::new(0.0, SpringCfg::BOUNCY)],
            bubble: SpringRect::new([0.0, 0.0, 10.0, 10.0], SpringCfg::new(0.38, 0.55)),
            edge_down: None,
        });
        self.over_a.snap(0.0);
        self.scene = Scene::Game;
    }

    /// Space (in layout units) the system reserves at the top and bottom: the notch / Dynamic Island and the
    /// home indicator on iPhones. miniquad does not expose the real safe area, so these are conservative
    /// fixed values; everywhere else (desktop, Android: the window already sits inside the system bars) it is zero.
    fn safe_insets(&self) -> (f32, f32) {
        if cfg!(target_os = "ios") {
            (50.0 * self.dpi / self.ui.s, 30.0 * self.dpi / self.ui.s)
        } else {
            (0.0, 0.0)
        }
    }

    fn geom(&self, wu: f32, hu: f32, rows: usize, cols: usize) -> (Geom, f32, f32, f32, f32) {
        let s = self.ui.s;
        let (sat, sab) = self.safe_insets();
        let top = 112.0 + sat;
        let bottom = 96.0 + sab;
        let area_h = hu - top - bottom;
        let cell = ((wu - 24.0) / (cols as f32 + 1.0)).min(area_h / (rows as f32 + 1.0)).clamp(20.0, 112.0);
        let cy = top + area_h * 0.5;
        let (bw, bh) = ((cols as f32 + 1.0) * cell, (rows as f32 + 1.0) * cell);
        let g = Geom { ox: (wu * 0.5 - cols as f32 * cell * 0.5) * s, oy: (cy - rows as f32 * cell * 0.5) * s, cell: cell * s };
        (g, wu * 0.5, cy, bw, bh)
    }

    // ---------------------------------------------------------------- simulation + UI building
    fn sim(&mut self, dt: f32) {
        self.time += dt;
        let (fw, fh) = (self.fb.0 as f32, self.fb.1 as f32);
        // motion: sensors if present, else keyboard / right-drag virtual tilt + idle sway
        let kx = (self.keys[3] as i32 - self.keys[2] as i32) as f32;
        let ky = (self.keys[1] as i32 - self.keys[0] as i32) as f32;
        let mut tilt = [kx * 0.9, ky * 0.9];
        if let Some(d) = self.rdrag {
            tilt = [((self.ui.mx - d.0) / (fw * 0.25)).clamp(-1.0, 1.0), ((self.ui.my - d.1) / (fh * 0.25)).clamp(-1.0, 1.0)];
        }
        if let Some(t) = self.shot.tilt {
            tilt = t;
        }
        if !self.motion.has_sensor {
            self.motion.virtual_tilt(tilt[0], tilt[1]);
        }
        if let Some(m) = crate::sensors::poll() {
            self.motion.feed_gravity(m[0], m[1], m[2]);
            self.motion.feed_accel(m[3], m[4], m[5]);
        }
        self.motion.update(dt);
        let mut grav = self.motion.gravity;
        if !self.motion.has_sensor {
            grav[0] += 0.07 * (self.time * 0.8).sin();
            grav[1] += 0.12 + 0.04 * (self.time * 1.1).cos();
        }
        if !self.st.motion {
            grav = [0.0, 0.0];
        } else if self.motion.has_sensor {
            // A real sensor reports a full 1 g when upright; keep the sag natural, not exaggerated.
            grav = [grav[0] * 0.38, grav[1] * 0.38];
        }
        self.grav = grav;
        let launch = if self.st.motion { self.motion.take_launch() } else { None };
        // parallax backdrop
        let (px, py) = ((self.ui.mx / fw.max(1.0) - 0.5) * 18.0 + grav[0] * 14.0, (self.ui.my / fh.max(1.0) - 0.5) * 18.0 + grav[1] * 10.0);
        self.par.set(if self.touch && !self.ui.down { 0.0 } else { px }, if self.touch && !self.ui.down { 0.0 } else { py });
        self.par.step(dt);
        self.menu_a.set(if self.scene == Scene::Menu { 1.0 } else { 0.0 });
        self.game_a.set(if self.scene == Scene::Game { 1.0 } else { 0.0 });
        // Liquid Glass bounces; the other design systems ease without overshoot.
        let bouncy = self.ui.th.is_glass();
        for s in [&mut self.menu_a, &mut self.game_a, &mut self.setup_a, &mut self.over_a, &mut self.settings_a, &mut self.howto_a] {
            s.cfg = if bouncy { SpringCfg::new(0.4, 0.68) } else { SpringCfg::new(0.22, 1.0) };
            s.step(dt);
        }
        // hero loop
        self.hero_t += dt;
        if self.hero_t > 0.55 {
            self.hero_t = 0.0;
            if self.hero_i < self.hero_script.len() {
                let e = self.hero_script[self.hero_i];
                self.hero.play(e);
                self.hero_i += 1;
            } else if self.hero_i < self.hero_script.len() + 5 {
                self.hero_i += 1;
            } else {
                self.hero = BoardView::new(3, 3);
                self.hero.labels = ["A".into(), "B".into()];
                self.hero_i = 0;
            }
        }
        let cellh = 52.0 * self.ui.s;
        if let Some(l) = launch {
            self.haptic(crate::haptics::Haptic::Thud);
            self.hero.launch(l.dir, l.strength, &mut self.rng, cellh);
            if let Some(g) = self.game.as_mut() {
                let cell = 56.0 * self.ui.s;
                g.view.launch(l.dir, l.strength, &mut self.rng, cell);
            }
        }
        let hg = self.hero_geom();
        self.hero.update(dt, hg, grav, None);
    }

    fn hero_geom(&self) -> Geom {
        let (wu, hu) = (self.fb.0 as f32 / self.ui.s, self.fb.1 as f32 / self.ui.s);
        let cell = (hu * 0.105).clamp(40.0, 64.0).min((wu - 80.0) / 4.0);
        Geom { ox: (wu * 0.5 - 1.5 * cell) * self.ui.s, oy: (hu * 0.40 - 1.5 * cell) * self.ui.s, cell: cell * self.ui.s }
    }

    fn build_ui(&mut self, dt: f32) {
        let s = self.ui.s;
        let (wu, hu) = (self.fb.0 as f32 / s, self.fb.1 as f32 / s);
        let th = self.ui.th;
        let modal = self.setup_a.x > 0.02 || self.settings_a.x > 0.02 || self.howto_a.x > 0.02 || self.over_a.x > 0.02 || self.setup_a.target > 0.5 || self.settings_a.target > 0.5 || self.howto_a.target > 0.5;
        // ---- menu
        if self.menu_a.x > 0.01 {
            self.ui.a = self.menu_a.x.clamp(0.0, 1.0);
            self.ui.oy = (1.0 - self.menu_a.x) * -24.0;
            self.ui.block = if modal { 2 } else { 0 };
            self.build_menu(wu, hu);
        }
        // ---- game
        if self.game_a.x > 0.01 && self.game.is_some() {
            self.ui.a = self.game_a.x.clamp(0.0, 1.0);
            self.ui.oy = (1.0 - self.game_a.x) * 24.0;
            self.ui.block = if modal { 2 } else { 0 };
            self.build_game(wu, hu, dt);
        }
        self.ui.ox = 0.0;
        self.ui.oy = 0.0;
        self.ui.a = 1.0;
        // ---- modals
        let dim = self.setup_a.x.max(self.settings_a.x).max(self.howto_a.x).max(self.over_a.x * 0.8).clamp(0.0, 1.0);
        if dim > 0.01 {
            let sc = th.scrim;
            self.ui.prim(1, Prim::RRect { cx: wu * s * 0.5, cy: hu * s * 0.5, w: wu * s, h: hu * s, r: 0.0, col: [sc[0], sc[1], sc[2], sc[3] * dim] });
        }
        self.ui.block = 2;
        if self.over_a.x > 0.01 {
            self.build_over(wu, hu);
        }
        if self.setup_a.x > 0.01 {
            self.build_setup(wu, hu);
        }
        if self.settings_a.x > 0.01 {
            self.build_settings(wu, hu);
        }
        if self.howto_a.x > 0.01 {
            self.build_howto(wu, hu);
        }
        self.ui.ox = 0.0;
        self.ui.oy = 0.0;
        self.ui.a = 1.0;
    }

    fn panel(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32, a: f32) {
        self.ui.a = a;
        self.ui.oy = (1.0 - a) * 36.0;
        self.ui.sheet(layer, cx, cy, w, h);
    }

    /// The app icon, rendered with Lglass itself (`--scene icon --size 1024x1024 --shot icon.png`).
    fn build_icon(&mut self) {
        use lglass::{Glass, Material, Shape};
        let mut m = Material::liquid(true);
        m.shadow[0] = 0.0;
        m.refraction = 1.4;
        m.blur = 0.12;
        let blue = [0.04, 0.52, 1.0];
        let orange = [1.0, 0.62, 0.04];
        let p = |c: usize, r: usize| [512.0 + (c as f32 - 1.0) * 262.0, 512.0 + (r as f32 - 1.0) * 262.0];
        // one finished box (blue) bounded by its four strings, plus a few more strings around it
        let tint = |col: [f32; 3], a: f32| {
            let mut mm = m;
            mm.tint = [col[0], col[1], col[2], a];
            mm
        };
        // two finished boxes on opposite corners (blue top-left, orange bottom-right), each bounded by its strings
        let g0 = &mut self.ui.layers[0].glass;
        let mid = |a: [f32; 2], b: [f32; 2]| [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5];
        let c00 = mid(p(0, 0), p(1, 1));
        let c11 = mid(p(1, 1), p(2, 2));
        g0.push(Glass::new(Shape::rect(c00[0], c00[1], 262.0, 262.0, 8.0), tint(blue, 0.50)));
        g0.push(Glass::new(Shape::rect(c11[0], c11[1], 262.0, 262.0, 8.0), tint(orange, 0.46)));
        let strings: [([f32; 2], [f32; 2], [f32; 3]); 8] = [
            (p(0, 0), p(1, 0), blue),
            (p(0, 1), p(1, 1), orange),
            (p(0, 0), p(0, 1), blue),
            (p(1, 0), p(1, 1), orange),
            (p(1, 1), p(2, 1), orange),
            (p(1, 2), p(2, 2), blue),
            (p(1, 1), p(1, 2), blue),
            (p(2, 1), p(2, 2), orange),
        ];
        let g1 = &mut self.ui.layers[1].glass;
        for (a, b, col) in strings {
            g1.push(Glass::new(Shape::tube(a, b, [0.0, 0.0], 25.0), { let mut mm = tint(col, 0.72); mm.refraction = 1.5; mm }));
        }
        for r in 0..3 {
            for c in 0..3 {
                let q = p(c, r);
                let mut mm = m;
                mm.magnify = 1.2;
                mm.blur = 0.0;
                mm.tint = [1.0, 1.0, 1.0, 0.20];
                g1.push(Glass::new(Shape::circle(q[0], q[1], 38.0), mm));
            }
        }
        self.ui.s = 3.4;
    }

    fn build_menu(&mut self, wu: f32, hu: f32) {
        let th = self.ui.th;
        let s = self.ui.s;
        let cx = wu * 0.5;
        // hero board on a glass slab
        let hg = self.hero_geom();
        let cell = hg.cell / s;
        let (hcx, hcy) = (hg.ox / s + 1.5 * cell, hg.oy / s + 1.5 * cell);
        let (pw, ph) = (cell * 4.2, cell * 4.2);
        self.ui.card(0, hcx, hcy, pw, ph);
        let (ox, oy) = (self.ui.ox * s, self.ui.oy * s);
        let g2 = Geom { ox: hg.ox + ox, oy: hg.oy + oy, cell: hg.cell };
        self.hero.draw(&mut self.ui, g2, 1, th.players[0], false, None);
        // title
        let title_y = (hcy - ph * 0.5 - 62.0).max(46.0);
        self.ui.text(0, th.bold(), 44.0, cx, title_y, "Dots & Boxes", th.text, Align::Center);
        self.ui.text(0, th.font, 15.0, cx, title_y + 34.0, &format!("{} edition", th.platform.name()), th.text2, Align::Center);
        // buttons
        let by = hcy + ph * 0.5 + 56.0;
        let bw = 280.0f32.min(wu - 56.0);
        let gap = 62.0;
        // a game in progress can be resumed instead of being thrown away
        let resumable = self.game.as_ref().map(|g| !g.view.board.is_over() && !g.view.board.history.is_empty()).unwrap_or(false);
        let mut row = 0.0;
        if resumable {
            if self.ui.button(0, "m_resume", cx, by, bw, 52.0, "Resume game", Kind::Primary) {
                self.scene = Scene::Game;
            }
            row = 1.0;
        }
        let kind = if resumable { Kind::Normal } else { Kind::Primary };
        if self.ui.button(0, "m_play", cx, by + gap * row, bw, 52.0, "Play vs Computer", kind) {
            self.setup.vs_ai = true;
            self.setup_a.set(1.0);
        }
        if self.ui.button(0, "m_pass", cx, by + gap * (row + 1.0), bw, 52.0, "Pass & Play", Kind::Normal) {
            self.setup.vs_ai = false;
            self.setup_a.set(1.0);
        }
        if self.ui.button(0, "m_set", cx, by + gap * (row + 2.0), bw, 52.0, "Settings", Kind::Normal) {
            self.settings_a.set(1.0);
        }
        let (sat, _) = self.safe_insets();
        if self.ui.icon_button(0, "m_help", wu - 36.0, 44.0 + sat, 46.0, Icon::Help) {
            self.howto_a.set(1.0);
        }
        let hint = if self.motion.has_sensor { "Tilt your device — lines droop. Shake to launch." } else { "Right-drag or arrows to tilt · Space to shake" };
        let (_, sab) = self.safe_insets();
        self.ui.text(0, th.font, 13.0, cx, hu - 22.0 - sab, hint, th.text2, Align::Center);
    }

    fn build_game(&mut self, wu: f32, hu: f32, dt: f32) {
        let th = self.ui.th;
        let s = self.ui.s;
        let (rows, cols) = {
            let g = self.game.as_ref().unwrap();
            (g.view.board.rows, g.view.board.cols)
        };
        let (geo, bcx, bcy, bw, bh) = self.geom(wu, hu, rows, cols);
        let cx = wu * 0.5;
        let modal = self.setup_a.x > 0.02 || self.settings_a.x > 0.02;
        // board slab
        self.ui.card(0, bcx, bcy, bw, bh);
        let apple = th.is_glass();
        let (sat, sab) = self.safe_insets();
        let top = sat + if apple { 52.0 } else { match th.platform { Platform::Gnome => 23.0, Platform::Fluent => 34.0, _ => 32.0 } };
        let row_y = sat + if apple { 52.0 } else { 88.0 };
        if !apple {
            match th.platform {
                Platform::Gnome => {
                    self.ui.rrect(0, wu * 0.5, (46.0 + sat) * 0.5, wu, 46.0 + sat, 0.0, th.header);
                    self.ui.rrect(0, wu * 0.5, 46.5 + sat, wu, 1.0, 0.0, th.outline);
                    self.ui.text(0, th.semi(), 15.5, wu * 0.5, top, "Dots & Boxes", th.text, Align::Center);
                }
                Platform::Fluent => self.ui.text(0, th.semi(), 19.0, 64.0, top, "Dots & Boxes", th.text, Align::Left),
                _ => self.ui.text(0, th.font, 22.0, wu * 0.5, top, "Dots & Boxes", th.text, Align::Center),
            }
        }
        let bx = if apple { 36.0 } else { 30.0 };
        if self.ui.icon_button(0, "g_back", bx, top, 46.0, Icon::Back) {
            self.scene = Scene::Menu;
        }
        if self.ui.icon_button(0, "g_set", wu - bx, top, 46.0, Icon::Gear) {
            self.settings_a.set(1.0);
        }
        let cap_w = if apple { (wu - 180.0).clamp(220.0, 380.0) } else { (wu - 40.0).min(420.0) };
        let cap_h = 60.0;
        if apple {
            let sh2 = Shape::pill(self.ui.gx(cx), self.ui.gy(row_y), cap_w * s, cap_h * s);
            let mut cm = th.mat;
            cm.blur = 0.2;
            self.ui.glass(0, Glass::new(sh2, cm));
        }
        // game borrow
        let (turn, scores, over, names, vs_ai, human) = {
            let g = self.game.as_ref().unwrap();
            (g.view.board.turn as usize, g.view.board.scores, g.view.board.is_over(), g.names.clone(), g.vs_ai, g.human)
        };
        {
            let g = self.game.as_mut().unwrap();
            let half = cap_w * 0.5;
            let tx = if turn == 0 { cx - half * 0.5 } else { cx + half * 0.5 };
            let target = [(tx) * s, (row_y + self.ui.oy) * s, (half - 6.0) * s, (cap_h - 8.0) * s];
            if g.bubble.get()[2] < 20.0 {
                g.bubble.snap(target);
            }
            g.bubble.set(target);
            g.bubble.step(dt);
            for p in g.pulse.iter_mut() {
                p.step(dt);
            }
        }
        if apple {
            let g = self.game.as_ref().unwrap();
            let r = g.bubble.get();
            let col = th.players[turn];
            let mut bm = th.mat;
            bm.tint = [col[0], col[1], col[2], 0.40];
            bm.blur = 0.0;
            let vx = g.bubble.c.x.v;
            let stretch = 1.0 + (vx.abs() * 0.0006).min(0.45);
            let bs = Shape::pill(r[0], r[1], r[2] * stretch, r[3] / stretch.sqrt());
            if !over {
                self.ui.glass(1, Glass::new(bs, bm).press(0.0));
            }
        } else {
            for i in 0..2 {
                let x = if i == 0 { cx - cap_w * 0.25 } else { cx + cap_w * 0.25 };
                let w = cap_w * 0.5 - 6.0;
                let active = turn == i && !over;
                match th.platform {
                    Platform::Gnome => {
                        self.ui.card_rect(1, x, row_y, w, 54.0, 12.0, th.surface, Some((if active { th.accent } else { th.outline }, if active { 2.0 } else { 1.0 })));
                    }
                    Platform::Fluent => {
                        self.ui.card_rect(1, x, row_y, w, 54.0, 8.0, th.surface, Some((th.outline, 1.0)));
                        if active {
                            self.ui.rrect(1, x - w * 0.5 + 7.0, row_y, 3.0, 24.0, 1.5, th.accent);
                        }
                    }
                    _ => {
                        self.ui.card_rect(1, x, row_y, w, 54.0, 16.0, if active { th.tonal } else { th.control }, None);
                    }
                }
            }
        }
        for i in 0..2 {
            let x = if i == 0 { cx - cap_w * 0.25 } else { cx + cap_w * 0.25 };
            let pulse = self.game.as_ref().unwrap().pulse[i].x;
            let name = names[i].clone();
            let active = turn == i && !over;
            let col = if apple { th.text } else if active && th.platform == Platform::Material3 { th.on_tonal } else if active { th.accent } else { th.text };
            self.ui.text(1, th.font, 12.5, x, row_y - 14.0, &name, [th.text2[0], th.text2[1], th.text2[2], th.text2[3]], Align::Center);
            self.ui.text(1, th.bold(), 24.0 * (1.0 + 0.35 * pulse.clamp(-0.3, 1.0)), x, row_y + 9.0, &scores[i].to_string(), col, Align::Center);
            let pc = th.players[i];
            self.ui.prim(1, Prim::Circle { cx: self.ui.gx(if i == 0 { x - cap_w * 0.25 + 18.0 } else { x + cap_w * 0.25 - 18.0 }), cy: self.ui.gy(row_y), r: 4.5 * s, col: [pc[0], pc[1], pc[2], self.ui.a] });
        }
        // bottom bar
        let by = hu - 54.0 - sab;
        let st_w = (wu - 170.0).clamp(160.0, 320.0);
        let ai_turn = vs_ai && !human[turn];
        let status = if over { "Game over".to_string() } else if vs_ai { if ai_turn { "Computer is thinking…".into() } else { "Your turn — tap an edge".to_string() } } else { format!("{}'s turn", names[turn]) };
        if apple {
            let sp = Shape::pill(self.ui.gx(cx), self.ui.gy(by), st_w * s, 44.0 * s);
            let mut sm = th.mat;
            sm.blur = 0.2;
            self.ui.glass(0, Glass::new(sp, sm));
        }
        self.ui.text(1, th.font, 15.0, cx, by, &status, if apple { th.text } else { th.text2 }, Align::Center);
        let can_undo = {
            let g = self.game.as_ref().unwrap();
            !g.view.board.history.is_empty() && !over
        };
        // nothing to undo: dim the button (and, below 0.6 opacity, it ignores input)
        let a_before = self.ui.a;
        if !can_undo {
            self.ui.a = a_before * 0.4;
        }
        let undo_clicked = self.ui.icon_button(0, "g_undo", cx - st_w * 0.5 - 40.0, by, 46.0, Icon::Undo);
        self.ui.a = a_before;
        if undo_clicked && can_undo {
            let g = self.game.as_mut().unwrap();
            // undo back to the last human move
            loop {
                g.view.undo();
                if g.view.board.history.is_empty() || !g.vs_ai || g.human[g.view.board.turn as usize] {
                    break;
                }
            }
            g.ai_timer = 0.0;
            g.ai_pick = None;
        }
        if self.ui.icon_button(0, "g_shake", cx + st_w * 0.5 + 40.0, by, 46.0, Icon::Shake) {
            let d = [(self.rng.f() - 0.5) * 2.0, -0.4 - self.rng.f() * 0.6];
            self.motion.virtual_shake(d, 1.1);
        }
        // ---- interaction with the board
        let human_turn = !over && !ai_turn && !modal;
        let (mx, my) = (self.ui.mx, self.ui.my);
        let mut hover = None;
        if human_turn && self.game_a.x > 0.9 && (!self.touch || self.ui.down || self.ui.released) && self.ui.block < 2 {
            hover = self.game.as_ref().unwrap().view.nearest_edge(geo, mx, my, self.touch);
        }
        let mut fx: Vec<crate::haptics::Haptic> = Vec::new();
        {
            let down = self.ui.down;
            let pressed = self.ui.pressed;
            let released = self.ui.released;
            let g = self.game.as_mut().unwrap();
            if pressed {
                g.edge_down = hover;
            }
            if released {
                if let (true, Some(e)) = (human_turn && g.edge_down == hover, hover) {
                    let who = g.view.board.turn as usize;
                    let done = g.view.play(e);
                    fx.push(if done.is_empty() { crate::haptics::Haptic::Tick } else { crate::haptics::Haptic::Bump });
                    if !done.is_empty() {
                        g.pulse[who].set(1.0);
                        g.pulse[who].x = 1.0;
                        g.pulse[who].set(0.0);
                    }
                }
                g.edge_down = None;
            }
            let _ = down;
        }
        // AI
        {
            let g = self.game.as_mut().unwrap();
            let t = g.view.board.turn as usize;
            if g.vs_ai && !g.human[t] && !g.view.board.is_over() && self.over_a.target < 0.5 {
                g.ai_timer += dt;
                if g.ai_pick.is_none() && g.ai_timer > 0.65 {
                    g.ai_pick = Some(game::choose(&g.view.board, g.level, &mut self.rng));
                    g.ai_timer = 0.0;
                } else if let Some(e) = g.ai_pick {
                    if g.ai_timer > 0.32 {
                        let done = g.view.play(e);
                        fx.push(if done.is_empty() { crate::haptics::Haptic::Tick } else { crate::haptics::Haptic::Bump });
                        if !done.is_empty() {
                            g.pulse[t].x = 1.0;
                            g.pulse[t].set(0.0);
                        }
                        g.ai_pick = None;
                        g.ai_timer = 0.0;
                    }
                }
            } else {
                g.ai_pick = None;
            }
            if g.view.board.is_over() {
                if g.over_timer < 0.0 {
                    g.over_timer = 0.0;
                }
                g.over_timer += dt;
                // only while the game scene is active: after "Main Menu" the game fades out underneath
                // and must not pop the sheet back open
                if g.over_timer > 1.1 && self.over_a.target < 0.5 && self.scene == Scene::Game {
                    self.over_a.set(1.0);
                    fx.push(crate::haptics::Haptic::Thud);
                }
            }
        }
        for h in fx {
            self.haptic(h);
        }
        // board update + draw
        let (ghost, turn_col) = {
            let g = self.game.as_ref().unwrap();
            let gh = hover.or(g.ai_pick);
            (gh, th.players[g.view.board.turn as usize])
        };
        let grav = self.grav;
        let gview = self.game.as_mut().unwrap();
        let (ox, oy) = (self.ui.ox * s, self.ui.oy * s);
        gview.view.update(dt, geo, grav, ghost);
        let geo2 = Geom { ox: geo.ox + ox, oy: geo.oy + oy, cell: geo.cell };
        let down = self.ui.down;
        let gv = &self.game.as_ref().unwrap().view;
        gv.draw(&mut self.ui, geo2, 1, turn_col, down, ghost);
    }

    fn build_over(&mut self, wu: f32, hu: f32) {
        let th = self.ui.th;
        let a = self.over_a.x.clamp(0.0, 1.0);
        let cx = wu * 0.5;
        let cy = hu * 0.5;
        self.panel(2, cx, cy, 330.0, 330.0, a);
        let (names, scores, vs_ai, human) = {
            let g = self.game.as_ref().unwrap();
            (g.names.clone(), g.view.board.scores, g.vs_ai, g.human)
        };
        let (title, tc) = if scores[0] == scores[1] {
            ("It's a draw".to_string(), th.text)
        } else {
            let w = if scores[0] > scores[1] { 0 } else { 1 };
            let t = if vs_ai { if human[w] { "You win!".to_string() } else { "Computer wins".to_string() } } else { format!("{} wins!", names[w]) };
            (t, th.players[w])
        };
        self.ui.text(3, th.bold(), 30.0, cx, cy - 104.0, &title, tc, Align::Center);
        self.ui.text(3, th.bold(), 54.0, cx, cy - 44.0, &format!("{}  –  {}", scores[0], scores[1]), th.text, Align::Center);
        self.ui.text(3, th.font, 14.0, cx, cy + 2.0, &format!("{}  ·  {}", names[0], names[1]), th.text2, Align::Center);
        if self.ui.button(3, "o_again", cx, cy + 56.0, 250.0, 48.0, "Play Again", Kind::Primary) {
            let vs = self.game.as_ref().unwrap().vs_ai;
            self.start_game(vs);
            self.over_a.set(0.0);
        }
        if self.ui.button(3, "o_menu", cx, cy + 114.0, 250.0, 44.0, "Main Menu", Kind::Normal) {
            self.over_a.set(0.0);
            self.scene = Scene::Menu;
            if let Some(g) = self.game.as_mut() {
                g.over_timer = -1.0e6; // never re-arm the sheet for this finished game
            }
        }
    }

    fn build_setup(&mut self, wu: f32, hu: f32) {
        let th = self.ui.th;
        let a = self.setup_a.x.clamp(0.0, 1.0);
        let cx = wu * 0.5;
        let h = if self.setup.vs_ai { 392.0 } else { 262.0 };
        let cy = hu * 0.5;
        let top = cy - h * 0.5;
        let w = 340.0f32.min(wu - 24.0);
        self.panel(2, cx, cy, w, h, a);
        let iw = w - 52.0;
        self.ui.text(3, th.bold(), 26.0, cx, top + 38.0, if self.setup.vs_ai { "Play vs Computer" } else { "Pass & Play" }, th.text, Align::Center);
        self.ui.text(3, th.semi(), 13.0, cx - iw * 0.5, top + 82.0, "BOARD SIZE", th.text2, Align::Left);
        let mut sz = self.setup.size;
        self.ui.segmented(3, "s_size", cx, top + 114.0, iw, 42.0, &["3×3", "4×4", "5×5", "6×6"], &mut sz);
        self.setup.size = sz;
        let mut y = top + 114.0;
        if self.setup.vs_ai {
            self.ui.text(3, th.semi(), 13.0, cx - iw * 0.5, y + 46.0, "DIFFICULTY", th.text2, Align::Left);
            let mut lv = self.setup.level;
            self.ui.segmented(3, "s_lvl", cx, y + 78.0, iw, 42.0, &["Easy", "Medium", "Hard"], &mut lv);
            self.setup.level = lv;
            y += 78.0 + 54.0;
            self.ui.text(3, th.font, 16.0, cx - iw * 0.5, y, "I play first", th.text, Align::Left);
            let mut f = self.setup.first;
            self.ui.toggle(3, "s_first", cx + iw * 0.5 - 27.0, y, &mut f);
            self.setup.first = f;
            y += 20.0;
        } else {
            y -= 8.0;
        }
        let by = top + h - 44.0;
        let _ = y;
        if self.ui.button(3, "s_cancel", cx - iw * 0.25 - 4.0, by, iw * 0.5 - 8.0, 46.0, "Cancel", Kind::Normal) {
            self.setup_a.set(0.0);
        }
        if self.ui.button(3, "s_start", cx + iw * 0.25 + 4.0, by, iw * 0.5 - 8.0, 46.0, "Start", Kind::Primary) {
            self.setup_a.set(0.0);
            let vs = self.setup.vs_ai;
            self.start_game(vs);
        }
    }

    fn build_howto(&mut self, wu: f32, hu: f32) {
        let th = self.ui.th;
        let a = self.howto_a.x.clamp(0.0, 1.0);
        let cx = wu * 0.5;
        let h = 440.0f32.min(hu - 16.0);
        let cy = hu * 0.5;
        let top = cy - h * 0.5;
        let w = 360.0f32.min(wu - 16.0);
        self.panel(2, cx, cy, w, h, a);
        let left = cx - (w - 52.0) * 0.5;
        self.ui.text(3, th.bold(), 24.0, cx, top + 34.0, "How to play", th.text, Align::Center);
        let rules: [(&str, &str); 4] = [
            ("1", "Take turns drawing a line between two\nneighbouring dots."),
            ("2", "Draw the fourth side of a box to claim it,\nand you go again."),
            ("3", "When every box is taken, the player\nwith the most boxes wins."),
            ("4", "Tilt your phone and the lines droop.\nShake it to launch the pieces."),
        ];
        for (i, (n, text)) in rules.iter().enumerate() {
            let y = top + 92.0 + i as f32 * 66.0;
            self.ui.card_rect(3, left + 14.0, y + 8.0, 28.0, 28.0, 14.0, th.accent, None);
            self.ui.text(3, th.bold(), 15.0, left + 14.0, y + 8.0, n, th.on_accent, Align::Center);
            for (li, line) in text.lines().enumerate() {
                self.ui.text(3, th.font, 14.5, left + 40.0, y + li as f32 * 20.0, line, th.text, Align::Left);
            }
        }
        if self.ui.button(3, "h_done", cx, top + h - 38.0, w - 52.0, 46.0, "Got it", Kind::Primary) {
            self.howto_a.set(0.0);
        }
    }

    fn build_settings(&mut self, wu: f32, hu: f32) {
        let th = self.ui.th;
        let a = self.settings_a.x.clamp(0.0, 1.0);
        let cx = wu * 0.5;
        let glass = th.is_glass();
        let hap = crate::haptics::available();
        let h = (if glass { 524.0f32 } else { 482.0f32 } + if hap { 54.0 } else { 0.0 }).min(hu - 16.0);
        let cy = hu * 0.5;
        let top = cy - h * 0.5;
        let w = 360.0f32.min(wu - 16.0);
        self.panel(2, cx, cy, w, h, a);
        let iw = w - 52.0;
        let left = cx - iw * 0.5;
        self.ui.text(3, th.bold(), 24.0, cx, top + 34.0, "Settings", th.text, Align::Center);
        // theme
        let native = if self.st.platform == self.st.native_platform { " · this device" } else { "" };
        self.ui.text(3, th.semi(), 12.5, left, top + 76.0, "THEME", th.text2, Align::Left);
        self.ui.text(3, th.font, 12.5, left + iw, top + 76.0, &format!("{}{}", self.st.platform.name(), native), th.text2, Align::Right);
        let mut idx = Platform::ALL.iter().position(|p| *p == self.st.platform).unwrap_or(0);
        if self.ui.segmented(3, "t_theme", cx, top + 104.0, iw, 40.0, &["Glass", "Fluent", "GTK", "Material"], &mut idx) {
            self.st.platform = Platform::ALL[idx];
        }
        self.ui.text(3, th.semi(), 12.5, left, top + 152.0, "APPEARANCE", th.text2, Align::Left);
        let mut ap = self.st.appearance;
        self.ui.segmented(3, "t_app", cx, top + 180.0, iw, 40.0, &["Light", "Dark", "System"], &mut ap);
        self.st.appearance = ap;
        // colours
        self.ui.text(3, th.semi(), 12.5, left, top + 230.0, "COLOUR", th.text2, Align::Left);
        let rows: [(&str, usize); 3] = [("Accent", 0), ("You", 1), ("Opponent", 2)];
        for (ri, (label, which)) in rows.iter().enumerate() {
            let y = top + 258.0 + ri as f32 * 32.0;
            self.ui.text(3, th.font, 14.0, left, y, label, th.text, Align::Left);
            let cur = match which {
                0 => self.st.accent,
                1 => self.st.p1,
                _ => self.st.p2,
            };
            for ci in 0..=SWATCHES.len() {
                let x = left + 84.0 + ci as f32 * 25.0 + 10.0;
                let (col, sel) = if ci == 0 { (None, cur.is_none()) } else { (Some(lglass::canvas::rgba(SWATCHES[ci - 1])), cur == Some(ci - 1)) };
                if self.ui.swatch(3, &format!("sw{}_{}", which, ci), x, y, 20.0, col, sel) {
                    let v = if ci == 0 { None } else { Some(ci - 1) };
                    match which {
                        0 => self.st.accent = v,
                        1 => self.st.p1 = v,
                        _ => self.st.p2 = v,
                    }
                }
            }
        }
        let mut y = top + 258.0 + 3.0 * 32.0 + 6.0;
        if glass {
            self.ui.text(3, th.font, 14.0, left, y + 10.0, "Tint", th.text, Align::Left);
            let mut v = self.st.strength;
            self.ui.slider(3, "t_tint", left + 84.0 + (iw - 84.0) * 0.5, y + 10.0, iw - 84.0 - 24.0, &mut v);
            self.st.strength = v;
            y += 40.0;
        }
        self.ui.text(3, th.font, 15.0, left, y + 14.0, "Tilt & shake", th.text, Align::Left);
        self.ui.text(3, th.font, 11.5, left, y + 33.0, "Lines droop with gravity · shake to launch", th.text2, Align::Left);
        let mut mo = self.st.motion;
        self.ui.toggle(3, "t_motion", cx + iw * 0.5 - 27.0, y + 22.0, &mut mo);
        self.st.motion = mo;
        if hap {
            y += 54.0;
            self.ui.text(3, th.font, 15.0, left, y + 14.0, "Haptics", th.text, Align::Left);
            self.ui.text(3, th.font, 11.5, left, y + 33.0, "A tap for each line and box", th.text2, Align::Left);
            let mut hp = self.st.haptics;
            self.ui.toggle(3, "t_haptics", cx + iw * 0.5 - 27.0, y + 22.0, &mut hp);
            self.st.haptics = hp;
        }
        if self.ui.button(3, "t_done", cx, top + h - 38.0, iw, 46.0, "Done", Kind::Primary) {
            self.settings_a.set(0.0);
        }
    }

    // ---------------------------------------------------------------- render
    fn render(&mut self) {
        let (w, h) = self.fb;
        self.r.resize(&mut *self.ctx, w, h);
        let th = self.ui.th;
        if self.shot.scene == "icon" {
            self.r.begin_scene(&mut *self.ctx, [0.02, 0.03, 0.05]);
            self.r.backdrop(
                &mut *self.ctx,
                &lglass::BackdropParams {
                    time: 3.0,
                    base: [0.035, 0.04, 0.05],
                    blobs: [[0.10, 0.32, 0.85, 0.34], [0.0, 0.0, 0.0, 0.0], [0.95, 0.52, 0.12, 0.26], [0.0, 0.0, 0.0, 0.0]],
                    blob_size: 0.48,
                    motion: 0.0,
                    grid: 0.0,
                    parallax: [0.0, 0.0],
                },
            );
        } else {
            self.r.begin_scene(&mut *self.ctx, [th.bg[0], th.bg[1], th.bg[2]]);
        }
        self.r.end_pass(&mut *self.ctx);
        let s = self.ui.s;
        for li in 0..LAYERS {
            let glass = std::mem::take(&mut self.ui.layers[li].glass);
            self.r.glass(&mut *self.ctx, &glass, s);
            let prims = std::mem::take(&mut self.ui.layers[li].prims);
            if prims.is_empty() {
                continue;
            }
            self.r.overlay(&mut *self.ctx);
            self.c.begin(w as f32, h as f32);
            for p in prims {
                match p {
                    Prim::Text { font, px, x, y, s, col, al } => {
                        self.c.text(&mut *self.ctx, font, px, x, y, &s, col, al);
                    }
                    Prim::Poly { pts, center, col } => self.c.poly(&mut *self.ctx, &pts, center, col),
                    Prim::RRect { cx, cy, w, h, r, col } => self.c.rrect(&mut *self.ctx, cx, cy, w, h, r, col),
                    Prim::Stroke { cx, cy, w, h, r, t, col } => self.c.stroke(&mut *self.ctx, cx, cy, w, h, r, t, col),
                    Prim::Line { a, b, t, col } => self.c.line(&mut *self.ctx, a, b, t, col),
                    Prim::Circle { cx, cy, r, col } => self.c.circle(&mut *self.ctx, cx, cy, r, col),
                    Prim::Shadow { cx, cy, w, h, r, soft, col } => self.c.shadow(&mut *self.ctx, cx, cy, w, h, r, soft, col),
                }
            }
            self.c.flush(&mut *self.ctx);
            self.r.end_pass(&mut *self.ctx);
        }
        self.r.present(&mut *self.ctx);
    }

    fn frame_body(&mut self, dt: f32) {
        let (sw, sh) = window::screen_size();
        self.fb = (sw.max(8.0) as u32, sh.max(8.0) as u32);
        self.dpi = window::dpi_scale();
        // Size the UI from the physical pixels: a phone's dpi_scale() can read 1.0, which made the
        // whole UI tiny. 430x740 units must fit; desktops keep a sane cap, phones fill the screen.
        let fit = (sw / 430.0).min(sh / 740.0);
        let s = if cfg!(any(target_os = "android", target_os = "ios")) { fit.max(0.78) } else { fit.clamp(0.78 * self.dpi, 1.7 * self.dpi) };
        let sw = |i: Option<usize>| i.map(|i| lglass::canvas::rgba(SWATCHES[i]));
        let th = Theme::new(self.st.platform, self.dark(), 1.0).with_colors(sw(self.st.accent), sw(self.st.p1), sw(self.st.p2), self.st.strength);
        self.ui.th = th;
        self.ui.begin(s, dt);
        self.sim(dt);
        self.selftest_tick(dt);
        if self.shot.scene == "icon" {
            self.build_icon();
        } else {
            self.build_ui(dt);
        }
        self.ui.end();
        self.persist(dt);
    }

    /// Write settings shortly after they change (debounced so dragging a slider is not a write storm).
    fn persist(&mut self, dt: f32) {
        if self.shot.path.is_some() && !self.shot.use_saved {
            return;
        }
        let now = self.st.encode(&self.setup);
        if now != self.saved {
            self.save_timer += dt;
            if self.save_timer > 0.6 {
                crate::store::save(&now);
                self.saved = now;
                self.save_timer = 0.0;
            }
        } else {
            self.save_timer = 0.0;
        }
    }
}

impl App {
    pub fn grav_default() -> [f32; 2] {
        [0.0, 0.1]
    }
}

impl EventHandler for App {
    fn update(&mut self) {}
    fn draw(&mut self) {
        let now = date::now();
        let mut dt = ((now - self.last) as f32).clamp(0.0, 0.05);
        self.last = now;
        if self.shot.path.is_some() {
            dt = 1.0 / 60.0;
            if self.frame == 0 {
                // settle all animations deterministically before the first rendered frame
                for _ in 0..self.shot.frames.max(60) {
                    self.frame_body(dt);
                    self.ui.layers.iter_mut().for_each(|l| {
                        l.glass.clear();
                        l.prims.clear();
                    });
                }
            }
        }
        if let Some(name) = self.shot.click.clone() {
            if self.frame == 1 || self.frame == 2 {
                if let Some(w) = self.ui.w.get(&hid(&name)) {
                    let (x, y) = w.it.pos.pos();
                    if self.frame == 1 {
                        self.mouse_motion_event(x, y);
                        self.mouse_button_down_event(MouseButton::Left, x, y);
                    } else {
                        self.mouse_button_up_event(MouseButton::Left, x, y);
                    }
                }
            }
        }
        if let Some((name, dx)) = self.shot.hold.clone() {
            if self.frame == 1 {
                if let Some(w) = self.ui.w.get(&hid(&name)) {
                    let (x, y) = w.it.pos.pos();
                    self.mouse_motion_event(x + dx, y);
                    self.mouse_button_down_event(MouseButton::Left, x + dx, y);
                }
            }
        }
        if self.shot.tap && self.game.is_some() && (self.frame == 1 || self.frame == 2) {
            let (wu, hu) = (self.fb.0 as f32 / self.ui.s, self.fb.1 as f32 / self.ui.s);
            let (rows, cols) = {
                let b = &self.game.as_ref().unwrap().view.board;
                (b.rows, b.cols)
            };
            let (geo, ..) = self.geom(wu, hu, rows, cols);
            let g = self.game.as_mut().unwrap();
            g.view.board.turn = 0;
            if let Some(e) = g.view.board.free_edges().first().cloned() {
                let (a, b) = g.view.endpoints(e, geo);
                let (x, y) = ((a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5);
                if self.frame == 1 {
                    println!("TAP: moves before = {}", self.game.as_ref().unwrap().view.board.history.len());
                    self.touch_event(TouchPhase::Started, 0, x, y);
                } else {
                    self.touch_event(TouchPhase::Ended, 0, x, y);
                }
            }
        }
        self.frame_body(dt);
        self.render();
        self.frame += 1;
        if self.shot.tap && self.frame == 4 {
            println!("TAP: moves after  = {}", self.game.as_ref().map(|g| g.view.board.history.len()).unwrap_or(0));
        }
        if let Some(p) = self.shot.path.clone() {
            if self.frame == if self.shot.click.is_some() { 150 } else if self.shot.tap || self.shot.hold.is_some() { 12 } else { 3 } {
                let (w, h, px) = self.r.read_pixels(&mut *self.ctx);
                #[cfg(not(target_arch = "wasm32"))]
                lglass::save_png(&p, w, h, &px).expect("png");
                #[cfg(target_arch = "wasm32")]
                let _ = (&p, w, h, &px);
                window::quit();
            }
        }
    }
    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        self.ui.mx = x;
        self.ui.my = y;
        self.touch = false;
    }
    fn mouse_button_down_event(&mut self, b: MouseButton, x: f32, y: f32) {
        self.ui.mx = x;
        self.ui.my = y;
        match b {
            MouseButton::Left => {
                self.ui.down = true;
                self.ui.pressed = true;
            }
            MouseButton::Right => self.rdrag = Some((x, y)),
            _ => {}
        }
    }
    fn mouse_button_up_event(&mut self, b: MouseButton, x: f32, y: f32) {
        self.ui.mx = x;
        self.ui.my = y;
        match b {
            MouseButton::Left => {
                self.ui.down = false;
                self.ui.released = true;
            }
            MouseButton::Right => self.rdrag = None,
            _ => {}
        }
    }
    fn touch_event(&mut self, phase: TouchPhase, _id: u64, x: f32, y: f32) {
        self.touch = true;
        match phase {
            TouchPhase::Started => {
                self.ui.mx = x;
                self.ui.my = y;
                self.ui.down = true;
                self.ui.pressed = true;
            }
            TouchPhase::Moved => {
                self.ui.mx = x;
                self.ui.my = y;
            }
            _ => {
                self.ui.mx = x;
                self.ui.my = y;
                self.ui.down = false;
                self.ui.released = true;
            }
        }
    }
    fn key_down_event(&mut self, k: KeyCode, _: KeyMods, _: bool) {
        match k {
            KeyCode::Up | KeyCode::W => self.keys[0] = true,
            KeyCode::Down | KeyCode::S => self.keys[1] = true,
            KeyCode::Left | KeyCode::A => self.keys[2] = true,
            KeyCode::Right | KeyCode::D => self.keys[3] = true,
            KeyCode::Space => {
                let d = [(self.rng.f() - 0.5) * 2.0, -0.4 - self.rng.f() * 0.6];
                self.motion.virtual_shake(d, 1.2);
            }
            KeyCode::Escape => {
                if self.setup_a.target > 0.5 || self.settings_a.target > 0.5 || self.howto_a.target > 0.5 {
                    self.howto_a.set(0.0);
                    self.setup_a.set(0.0);
                    self.settings_a.set(0.0);
                } else if self.scene == Scene::Game {
                    self.scene = Scene::Menu;
                }
            }
            _ => {}
        }
    }
    fn key_up_event(&mut self, k: KeyCode, _: KeyMods) {
        match k {
            KeyCode::Up | KeyCode::W => self.keys[0] = false,
            KeyCode::Down | KeyCode::S => self.keys[1] = false,
            KeyCode::Left | KeyCode::A => self.keys[2] = false,
            KeyCode::Right | KeyCode::D => self.keys[3] = false,
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> (Settings, Setup) {
        (
            Settings { platform: Platform::Apple, appearance: 2, strength: 0.5, accent: None, p1: None, p2: None, motion: true, haptics: true, native_platform: Platform::Apple },
            Setup { size: 1, level: 1, first: true, vs_ai: true },
        )
    }

    #[test]
    fn settings_round_trip() {
        let (mut st, mut setup) = defaults();
        st.platform = Platform::Material3;
        st.appearance = 0;
        st.strength = 0.25;
        st.accent = Some(1);
        st.p2 = Some(4);
        st.motion = false;
        setup.size = 3;
        setup.level = 2;
        setup.first = false;
        let text = st.encode(&setup);

        let (mut st2, mut setup2) = defaults();
        st2.apply(&mut setup2, &text);
        assert_eq!(st2.platform, Platform::Material3);
        assert_eq!((st2.appearance, st2.accent, st2.p1, st2.p2, st2.motion), (0, Some(1), None, Some(4), false));
        assert!((st2.strength - 0.25).abs() < 1e-3);
        assert_eq!((setup2.size, setup2.level, setup2.first), (3, 2, false));
    }

    #[test]
    fn corrupt_or_out_of_range_values_are_ignored() {
        let (mut st, mut setup) = defaults();
        st.apply(&mut setup, "platform=99\nappearance=-4\ntint=banana\naccent=77\nsize=12\nlevel=x\n\u{0}\u{0}garbage");
        assert_eq!(st.platform, Platform::Apple);
        assert_eq!(st.appearance, 2);
        assert!((st.strength - 0.5).abs() < 1e-6);
        assert_eq!(st.accent, None);
        assert_eq!((setup.size, setup.level), (1, 1));
    }
}
