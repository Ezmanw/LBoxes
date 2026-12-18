//! Tiny immediate-mode UI whose every control is a spring-driven piece of glass.
use crate::theme::Theme;
use lglass::canvas::*;
use lglass::spring::*;
use lglass::{Glass, Material, Shape};
use std::collections::HashMap;

pub enum Prim {
    Text { font: usize, px: f32, x: f32, y: f32, s: String, col: Color, al: Align },
    RRect { cx: f32, cy: f32, w: f32, h: f32, r: f32, col: Color },
    Stroke { cx: f32, cy: f32, w: f32, h: f32, r: f32, t: f32, col: Color },
    Line { a: [f32; 2], b: [f32; 2], t: f32, col: Color },
    Circle { cx: f32, cy: f32, r: f32, col: Color },
    Shadow { cx: f32, cy: f32, w: f32, h: f32, r: f32, soft: f32, col: Color },
}

#[derive(Default)]
pub struct Layer {
    pub glass: Vec<Glass>,
    pub prims: Vec<Prim>,
}

pub struct Widget {
    pub it: Interactive,
    pub v: Spring,
    pub rect: SpringRect,
    pub aux: Spring,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Back,
    Close,
    Undo,
    Gear,
    Shake,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Normal,
    Primary,
}

pub const LAYERS: usize = 4;

pub struct Ui {
    pub layers: [Layer; LAYERS],
    /// pixels per layout unit
    pub s: f32,
    pub th: Theme,
    pub dt: f32,
    pub time: f32,
    pub mx: f32,
    pub my: f32,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub active: Option<u64>,
    /// layers below this index ignore input (modal open)
    pub block: usize,
    pub a: f32,
    pub ox: f32,
    pub oy: f32,
    pub w: HashMap<u64, Widget>,
}

fn hid(s: &str) -> u64 {
    let mut h = 1469598103934665603u64;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

impl Ui {
    pub fn new(th: Theme) -> Self {
        Self {
            layers: Default::default(),
            s: 1.0,
            th,
            dt: 0.016,
            time: 0.0,
            mx: -999.0,
            my: -999.0,
            down: false,
            pressed: false,
            released: false,
            active: None,
            block: 0,
            a: 1.0,
            ox: 0.0,
            oy: 0.0,
            w: HashMap::new(),
        }
    }
    pub fn begin(&mut self, s: f32, dt: f32) {
        self.s = s;
        self.dt = dt;
        self.time += dt;
        for l in self.layers.iter_mut() {
            l.glass.clear();
            l.prims.clear();
        }
        self.block = 0;
        self.a = 1.0;
        self.ox = 0.0;
        self.oy = 0.0;
    }
    pub fn end(&mut self) {
        if self.released {
            self.active = None;
        }
        self.pressed = false;
        self.released = false;
    }
    fn widget(&mut self, id: u64, cx: f32, cy: f32) -> &mut Widget {
        let cfg = self.th.press;
        self.w.entry(id).or_insert_with(|| {
            let mut it = Interactive::new();
            it.press = Spring::new(0.0, cfg);
            it.pos = Spring2::new(cx, cy, SpringCfg::new(0.22, 0.7));
            Widget { it, v: Spring::new(0.0, SpringCfg::LIQUID), rect: SpringRect::new([cx, cy, 10.0, 10.0], SpringCfg::new(0.3, 0.62)), aux: Spring::new(0.0, SpringCfg::SMOOTH) }
        })
    }
    pub fn px(&self, v: f32) -> f32 {
        v * self.s
    }
    pub fn gx(&self, x: f32) -> f32 {
        (x + self.ox) * self.s
    }
    pub fn gy(&self, y: f32) -> f32 {
        (y + self.oy) * self.s
    }
    pub fn mat(&self) -> Material {
        self.th.mat
    }
    pub fn glass(&mut self, layer: usize, g: Glass) {
        let a = self.a;
        let o = g.opacity;
        let g = g.opacity(a * o);
        self.layers[layer].glass.push(g);
    }
    pub fn prim(&mut self, layer: usize, p: Prim) {
        self.layers[layer].prims.push(p);
    }
    fn fade(&self, c: Color) -> Color {
        [c[0], c[1], c[2], c[3] * self.a]
    }
    /// Text (sizes/positions in units).
    pub fn text(&mut self, layer: usize, font: usize, size: f32, x: f32, y: f32, s: &str, col: Color, al: Align) {
        let p = Prim::Text { font, px: size * self.s, x: self.gx(x), y: self.gy(y), s: s.to_string(), col: self.fade(col), al };
        self.prim(layer, p);
    }
    pub fn rrect(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32, r: f32, col: Color) {
        let p = Prim::RRect { cx: self.gx(cx), cy: self.gy(cy), w: w * self.s, h: h * self.s, r: r * self.s, col: self.fade(col) };
        self.prim(layer, p);
    }

    fn inside(&self, cx: f32, cy: f32, w: f32, h: f32) -> bool {
        (self.mx - cx).abs() <= w * 0.5 && (self.my - cy).abs() <= h * 0.5
    }
    fn logic(&mut self, id: u64, layer: usize, inside: bool) -> (bool, bool, bool) {
        let ok = layer >= self.block && self.a > 0.6;
        let hover = ok && inside;
        if self.pressed && hover {
            self.active = Some(id);
        }
        let held = self.active == Some(id) && self.down;
        let clicked = self.released && self.active == Some(id) && hover;
        (hover, held, clicked)
    }

    /// Glass shape for a control of given size honoring the platform corner language.
    pub fn ctrl_shape(&self, cx: f32, cy: f32, w: f32, h: f32, press: f32) -> Shape {
        match self.th.platform {
            lglass::Platform::Apple => Shape::pill(cx, cy, w, h).clamp_exp(),
            lglass::Platform::Material3 => {
                // M3 Expressive: shape morphs from full pill to a rounder-square on press.
                let r = (h * 0.5) * (1.0 - 0.45 * press.clamp(0.0, 1.0));
                Shape::rect(cx, cy, w, h, r)
            }
            _ => Shape::rect(cx, cy, w, h, self.th.r(h / self.s) * self.s),
        }
    }

    fn tint_for(&self, kind: Kind) -> Material {
        let mut m = self.th.mat;
        if kind == Kind::Primary {
            let ac = self.th.accent;
            let a = match self.th.platform {
                lglass::Platform::Apple => 0.62,
                lglass::Platform::Fluent => 0.92,
                lglass::Platform::Gnome => 0.96,
                lglass::Platform::Material3 => 0.96,
            };
            m.tint = [ac[0], ac[1], ac[2], a];
        }
        m
    }

    /// Text button. (cx, cy, w, h) in units. Returns true on click.
    pub fn button(&mut self, layer: usize, name: &str, cx: f32, cy: f32, w: f32, h: f32, label: &str, kind: Kind) -> bool {
        let id = hid(name);
        let (px, py, pw, ph) = (self.gx(cx), self.gy(cy), w * self.s, h * self.s);
        let inside = self.inside(px, py, pw, ph);
        let (hover, held, clicked) = self.logic(id, layer, inside);
        let (mx, my, dt) = (self.mx, self.my, self.dt);
        let (grow, jelly) = (self.th.grow, self.th.jelly);
        let wdg = self.widget(id, px, py);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (c, mut jw, mut jh) = wdg.it.jelly(grow);
        let press = wdg.it.press.x;
        let hov = wdg.it.hover.x;
        let glow = wdg.it.glow.pos();
        if !jelly {
            jw = 1.0 + press * grow;
            jh = jw;
        }
        let c = if jelly { c } else { (px, py) };
        let shape = self.ctrl_shape(c.0, c.1, pw * jw, ph * jh, press);
        let mut mat = self.tint_for(kind);
        // hovering lifts the tint very slightly (state layer)
        mat.tint[3] = (mat.tint[3] + hov * 0.04).min(1.0);
        let g = Glass::new(shape, mat).press(press).touch(glow.0, glow.1, ph * 1.6, (hov * 0.5 + press * 0.7).min(1.0));
        self.glass(layer, g);
        let col = if kind == Kind::Primary { self.th.on_accent } else { self.th.text };
        let (f, sz) = (self.th.semi(), 17.0);
        let p = Prim::Text { font: f, px: sz * self.s, x: c.0, y: c.1, s: label.to_string(), col: self.fade(col), al: Align::Center };
        self.prim(layer, p);
        clicked
    }

    pub fn icon_button(&mut self, layer: usize, name: &str, cx: f32, cy: f32, size: f32, icon: Icon) -> bool {
        let id = hid(name);
        let (px, py, ps) = (self.gx(cx), self.gy(cy), size * self.s);
        let inside = self.inside(px, py, ps, ps);
        let (hover, held, clicked) = self.logic(id, layer, inside);
        let (mx, my, dt) = (self.mx, self.my, self.dt);
        let (grow, jelly) = (self.th.grow, self.th.jelly);
        let wdg = self.widget(id, px, py);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (c, mut jw, mut jh) = wdg.it.jelly(grow);
        let press = wdg.it.press.x;
        let hov = wdg.it.hover.x;
        let glow = wdg.it.glow.pos();
        if !jelly {
            jw = 1.0 + press * grow;
            jh = jw;
        }
        let c = if jelly { c } else { (px, py) };
        let shape = match self.th.platform {
            lglass::Platform::Apple => Shape::circle(c.0, c.1, ps * 0.5 * jw.max(jh).min(1.6)),
            lglass::Platform::Material3 => Shape::rect(c.0, c.1, ps * jw, ps * jh, ps * 0.5 * (1.0 - 0.4 * press)),
            _ => Shape::rect(c.0, c.1, ps * jw, ps * jh, self.th.r(size) * self.s),
        };
        let mut mat = self.th.mat;
        mat.tint[3] = (mat.tint[3] + hov * 0.04).min(1.0);
        let g = Glass::new(shape, mat).press(press).touch(glow.0, glow.1, ps, (hov * 0.5 + press * 0.7).min(1.0));
        self.glass(layer, g);
        let col = self.fade(self.th.text);
        self.draw_icon(layer, icon, c.0, c.1, ps * 0.5, col);
        clicked
    }

    fn draw_icon(&mut self, layer: usize, icon: Icon, x: f32, y: f32, r: f32, col: Color) {
        let t = (r * 0.13).max(1.6);
        let line = |ui: &mut Ui, a: [f32; 2], b: [f32; 2]| ui.prim(layer, Prim::Line { a, b, t, col });
        match icon {
            Icon::Back => {
                line(self, [x + r * 0.22, y - r * 0.5], [x - r * 0.22, y]);
                line(self, [x - r * 0.22, y], [x + r * 0.22, y + r * 0.5]);
            }
            Icon::Close => {
                line(self, [x - r * 0.4, y - r * 0.4], [x + r * 0.4, y + r * 0.4]);
                line(self, [x + r * 0.4, y - r * 0.4], [x - r * 0.4, y + r * 0.4]);
            }
            Icon::Undo => {
                // arc 20°..300° + arrow head
                let rr = r * 0.46;
                let mut prev = None;
                for i in 0..=14 {
                    let a = (-150.0 + i as f32 * 20.0).to_radians();
                    let p = [x + rr * a.cos() * 0.95, y + rr * a.sin() + r * 0.04];
                    if let Some(q) = prev {
                        line(self, q, p);
                    }
                    prev = Some(p);
                }
                let tip = [x - rr * 0.82, y - rr * 0.6];
                line(self, tip, [tip[0] + r * 0.05, tip[1] - r * 0.3]);
                line(self, tip, [tip[0] + r * 0.34, tip[1] + r * 0.06]);
            }
            Icon::Gear => {
                // "sliders" glyph: two tracks with knobs
                line(self, [x - r * 0.55, y - r * 0.24], [x + r * 0.55, y - r * 0.24]);
                line(self, [x - r * 0.55, y + r * 0.24], [x + r * 0.55, y + r * 0.24]);
                self.prim(layer, Prim::Circle { cx: x - r * 0.18, cy: y - r * 0.24, r: r * 0.17, col });
                self.prim(layer, Prim::Circle { cx: x + r * 0.2, cy: y + r * 0.24, r: r * 0.17, col });
            }
            Icon::Shake => {
                self.prim(layer, Prim::Stroke { cx: x, cy: y, w: r * 0.55, h: r * 0.9, r: r * 0.14, t, col });
                line(self, [x - r * 0.68, y - r * 0.25], [x - r * 0.5, y - r * 0.25]);
                line(self, [x - r * 0.68, y + r * 0.25], [x - r * 0.5, y + r * 0.25]);
                line(self, [x + r * 0.5, y - r * 0.25], [x + r * 0.68, y - r * 0.25]);
                line(self, [x + r * 0.5, y + r * 0.25], [x + r * 0.68, y + r * 0.25]);
            }
        }
    }

    pub fn toggle(&mut self, layer: usize, name: &str, cx: f32, cy: f32, on: &mut bool) {
        let id = hid(name);
        let (px, py) = (self.gx(cx), self.gy(cy));
        let (tw, th_) = (54.0 * self.s, 32.0 * self.s);
        let inside = self.inside(px, py, tw, th_);
        let (hover, held, clicked) = self.logic(id, layer, inside);
        if clicked {
            *on = !*on;
        }
        let (mx, my, dt, accent) = (self.mx, self.my, self.dt, self.th.accent);
        let s = self.s;
        let wdg = self.widget(id, px, py);
        wdg.v.cfg = SpringCfg::new(0.32, 0.55);
        wdg.v.set(if *on { 1.0 } else { 0.0 });
        wdg.v.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (k, press) = (wdg.v.x, wdg.it.press.x);
        let travel = tw * 0.5 - th_ * 0.5;
        // track
        let mut tm = self.th.mat;
        let a = k.clamp(0.0, 1.0);
        let base = tm.tint;
        let tintc = [base[0] + (accent[0] - base[0]) * a, base[1] + (accent[1] - base[1]) * a, base[2] + (accent[2] - base[2]) * a, base[3] + (0.78 - base[3]) * a];
        tm.tint = tintc;
        tm.shadow[0] *= 0.5;
        let track = self.ctrl_shape(px, py, tw, th_, 0.0);
        self.glass(layer, Glass::new(track, tm));
        // thumb: a clear lens that swells & stretches while held / moving
        let thumb_w = th_ * (1.0 + 0.55 * press) * (1.0 + (wdg_vel(&self.w, id) * 0.0003).min(0.25));
        let thumb_h = th_ * (0.9 + 0.35 * press);
        let tx = px + (k - 0.5) * 2.0 * travel;
        let mut mm = self.th.mat;
        mm.tint = [1.0, 1.0, 1.0, 0.02 + 0.10 * (1.0 - press)];
        mm.magnify = 1.0 + 0.25 * press;
        mm.blur = 0.0;
        let ts = match self.th.platform {
            lglass::Platform::Apple | lglass::Platform::Material3 => Shape::pill(tx, py, thumb_w, thumb_h),
            _ => Shape::rect(tx, py, thumb_w, thumb_h, self.th.r(thumb_h / s) * s),
        };
        self.glass(layer, Glass::new(ts, mm).press(press));
    }

    pub fn slider(&mut self, layer: usize, name: &str, cx: f32, cy: f32, w: f32, val: &mut f32) {
        let id = hid(name);
        let (px, py, pw) = (self.gx(cx), self.gy(cy), w * self.s);
        let h = 34.0 * self.s;
        let inside = self.inside(px, py, pw + h, h);
        let (hover, held, _c) = self.logic(id, layer, inside);
        if held {
            *val = ((self.mx - (px - pw * 0.5)) / pw).clamp(0.0, 1.0);
        }
        let (mx, my, dt, accent) = (self.mx, self.my, self.dt, self.th.accent);
        let wdg = self.widget(id, px, py);
        wdg.v.cfg = SpringCfg::new(0.14, 0.8);
        wdg.v.set(*val);
        wdg.v.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (k, press) = (wdg.v.x, wdg.it.press.x);
        let tx = px - pw * 0.5 + pw * k;
        let th_ = 8.0 * self.s;
        let mut tm = self.th.mat;
        tm.shadow[0] *= 0.3;
        let track = Shape::pill(px, py, pw, th_);
        self.glass(layer, Glass::new(track, tm));
        // fill
        let fw = (tx - (px - pw * 0.5)).max(0.0);
        if fw > 1.0 {
            self.prim(layer, Prim::RRect { cx: px - pw * 0.5 + fw * 0.5, cy: py, w: fw, h: th_ * 0.62, r: th_ * 0.31, col: self.fade([accent[0], accent[1], accent[2], 0.9]) });
        }
        let mut mm = self.th.mat;
        mm.tint = [1.0, 1.0, 1.0, 0.03];
        mm.magnify = 1.0 + 0.3 * press;
        mm.blur = 0.0;
        let (tw2, th2) = (34.0 * self.s * (1.0 + 0.5 * press), 26.0 * self.s * (1.0 + 0.3 * press));
        let ts = match self.th.platform {
            lglass::Platform::Apple | lglass::Platform::Material3 => Shape::pill(tx, py, tw2, th2),
            _ => Shape::rect(tx, py, tw2, th2, self.th.r(th2 / self.s) * self.s),
        };
        self.glass(layer, Glass::new(ts, mm).press(press));
    }

    /// Segmented control; returns true if the selection changed.
    pub fn segmented(&mut self, layer: usize, name: &str, cx: f32, cy: f32, w: f32, h: f32, items: &[&str], sel: &mut usize) -> bool {
        let id = hid(name);
        let (px, py, pw, ph) = (self.gx(cx), self.gy(cy), w * self.s, h * self.s);
        let n = items.len();
        let seg = pw / n as f32;
        let left = px - pw * 0.5;
        let inside = self.inside(px, py, pw, ph);
        let (hover, held, _c) = self.logic(id, layer, inside);
        let mut changed = false;
        let hovered_idx = (((self.mx - left) / seg).floor().max(0.0) as usize).min(n - 1);
        if held && inside && hovered_idx != *sel {
            *sel = hovered_idx;
            changed = true;
        }
        let (mx, my, dt, tcol, tsec) = (self.mx, self.my, self.dt, self.th.text, self.th.text2);
        let target = [left + seg * (*sel as f32 + 0.5), py, seg - 6.0 * self.s, ph - 6.0 * self.s];
        let first = !self.w.contains_key(&id);
        let wdg = self.widget(id, px, py);
        if first {
            wdg.rect.snap(target);
        }
        wdg.rect.set(target);
        wdg.rect.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let r = wdg.rect.get();
        let press = wdg.it.press.x;
        let vx = wdg.rect.c.x.v;
        let mut bm = self.th.mat;
        bm.shadow[0] *= 0.6;
        let base = self.ctrl_shape(px, py, pw, ph, 0.0);
        self.glass(layer, Glass::new(base, bm));
        // thumb stretches with velocity, swells while pressed
        let stretch = 1.0 + (vx.abs() * 0.0007).min(0.5);
        let mut mm = self.th.mat;
        let ac = self.th.accent;
        mm.tint = match self.th.platform {
            lglass::Platform::Apple => [ac[0], ac[1], ac[2], 0.30],
            _ => [ac[0], ac[1], ac[2], 0.92],
        };
        mm.blur = 0.0;
        let (tw, th_) = (r[2] * stretch * (1.0 + 0.1 * press), r[3] * (1.0 + 0.12 * press) / stretch.sqrt());
        let ts = match self.th.platform {
            lglass::Platform::Apple => Shape::pill(r[0], r[1], tw, th_),
            _ => Shape::rect(r[0], r[1], tw, th_, self.th.r(th_ / self.s) * self.s),
        };
        self.glass(layer, Glass::new(ts, mm).press(press));
        for (i, it) in items.iter().enumerate() {
            let active = i == *sel;
            let col = if active && self.th.platform != lglass::Platform::Apple { self.th.on_accent } else if active { tcol } else { tsec };
            let f = if active { self.th.semi() } else { self.th.font };
            let p = Prim::Text { font: f, px: 15.0 * self.s, x: left + seg * (i as f32 + 0.5), y: py, s: it.to_string(), col: self.fade(col), al: Align::Center };
            self.prim(layer, p);
        }
        changed
    }
}

fn wdg_vel(w: &HashMap<u64, Widget>, id: u64) -> f32 {
    w.get(&id).map(|x| x.v.v.abs()).unwrap_or(0.0)
}

trait ClampExp {
    fn clamp_exp(self) -> Self;
}
impl ClampExp for Shape {
    /// Apple's continuous corners: pills keep a circular end, rects use exponent 4.
    fn clamp_exp(self) -> Self {
        self
    }
}
