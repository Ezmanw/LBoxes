//! Tiny immediate-mode UI whose every control is a spring-driven piece of glass.
use crate::theme::Theme;
use lglass::canvas::*;
use lglass::spring::*;
use lglass::{Glass, Material, Shape};
use std::collections::HashMap;

pub enum Prim {
    Text { font: usize, px: f32, x: f32, y: f32, s: String, col: Color, al: Align },
    RRect { cx: f32, cy: f32, w: f32, h: f32, r: f32, col: Color },
    /// Filled polygon (triangle fan around `center`).
    Poly { pts: Vec<[f32; 2]>, center: [f32; 2], col: Color },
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
    pub drag: bool,
    pub x0: f32,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Icon {
    Back,
    Close,
    Undo,
    Gear,
    Shake,
    Help,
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


pub fn mixc(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t, a[3] + (b[3] - a[3]) * t]
}

pub fn hid(s: &str) -> u64 {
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
            Widget { it, v: Spring::new(0.0, SpringCfg::LIQUID), rect: SpringRect::new([cx, cy, 10.0, 10.0], SpringCfg::new(0.3, 0.62)), aux: Spring::new(0.0, SpringCfg::SMOOTH), drag: false, x0: 0.0 }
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
            _ => Shape::pill(cx, cy, w, h),
        }
    }

    fn tint_for(&self, kind: Kind) -> Material {
        let mut m = self.th.mat;
        if kind == Kind::Primary {
            let ac = self.th.accent;
            let a = match self.th.platform {
                lglass::Platform::Apple => 0.22 + 0.55 * self.th.tint_k,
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
        if !self.th.is_glass() {
            self.flat_button(layer, px, py, pw, ph, label, kind, hov, press);
            return clicked;
        }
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
        if !self.th.is_glass() {
            self.flat_icon_button(layer, px, py, ps, icon, hov, press);
            return clicked;
        }
        if !jelly {
            jw = 1.0 + press * grow;
            jh = jw;
        }
        let c = if jelly { c } else { (px, py) };
        let shape = match self.th.platform {
            lglass::Platform::Apple => Shape::circle(c.0, c.1, ps * 0.5 * jw.max(jh).min(1.6)),
            lglass::Platform::Material3 => Shape::rect(c.0, c.1, ps * jw, ps * jh, ps * 0.5 * (1.0 - 0.4 * press)),
            _ => Shape::circle(c.0, c.1, ps * 0.5),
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
            Icon::Help => {
                let f = self.th.bold();
                self.prim(layer, Prim::Text { font: f, px: r * 1.15, x, y, s: "?".to_string(), col, al: Align::Center });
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
        let glass = self.th.is_glass();
        let inside = self.inside(px, py, tw, th_);
        let (hover, held, clicked) = self.logic(id, layer, inside);
        let (mx, my, dt, accent) = (self.mx, self.my, self.dt, self.th.accent);
        let s = self.s;
        let pressed_now = self.pressed && hover;
        // geometry the thumb travels through (same numbers the glass thumb uses below)
        let inset = 2.5 * s;
        let rest_w = (th_ - 2.0 * inset) * 1.38;
        let travel = tw * 0.5 - rest_w * 0.5 - inset;
        let flat_cfg = !glass;
        let wdg = self.widget(id, px, py);
        wdg.v.cfg = if flat_cfg { SpringCfg::new(0.16, 1.0) } else { SpringCfg::new(0.32, 0.6) };
        if pressed_now {
            wdg.drag = false;
            wdg.x0 = mx;
        }
        if held && (mx - wdg.x0).abs() > 4.0 * s {
            wdg.drag = true;
        }
        if wdg.drag && held {
            // dragging the thumb: it follows the pointer and the state flips at the midpoint
            let k = ((mx - (px - travel)) / (2.0 * travel)).clamp(0.0, 1.0);
            *on = k > 0.5;
            wdg.v.set(k);
        } else {
            if clicked && !wdg.drag {
                *on = !*on;
            }
            wdg.v.set(if *on { 1.0 } else { 0.0 });
        }
        if !held {
            wdg.drag = false;
        }
        wdg.v.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (k, press) = (wdg.v.x, wdg.it.press.x);
        let hov = wdg.it.hover.x;
        if !glass {
            self.flat_toggle(layer, px, py, k, hov, press);
            return;
        }
        // iOS 26 switch: a flat capsule track and a clear glass lens for the thumb (no glossy track).
        let (tl, gl) = self.track_glass_layers(layer);
        let a = k.clamp(0.0, 1.0);
        let off = if self.th.dark { [1.0, 1.0, 1.0, 0.18] } else { [0.0, 0.0, 0.0, 0.10] };
        let on = [accent[0], accent[1], accent[2], 0.92];
        let tc = self.fade(mixc(off, on, a));
        self.prim(tl, Prim::RRect { cx: px, cy: py, w: tw, h: th_, r: th_ * 0.5, col: tc });
        let rest_h = th_ - 2.0 * inset;
        let vel = wdg_vel(&self.w, id);
        // while held (or dragged) the thumb pops out of the track: wider, taller, clear
        let thumb_w = rest_w * (1.0 + 0.62 * press) * (1.0 + (vel * 0.0002).min(0.2));
        let thumb_h = rest_h * (1.0 + 0.62 * press);
        let tx = px + (k - 0.5) * 2.0 * travel;
        let mut mm = self.th.mat;
        // rests as a near-white lens, clears up while pressed (as on iOS 26)
        mm.tint = [1.0, 1.0, 1.0, 0.82 - 0.42 * press];
        mm.specular *= 0.7;
        mm.blur = 0.0;
        mm.shadow = [if self.th.dark { 0.18 } else { 0.14 }, 2.0, 5.0];
        self.glass(gl, Glass::new(Shape::pill(tx, py, thumb_w, thumb_h), mm).press(press * 0.6));
    }

    /// Where a glass control puts its flat parts (below) and its glass (above).
    fn track_glass_layers(&self, layer: usize) -> (usize, usize) {
        if layer >= 1 {
            (layer - 1, layer)
        } else {
            (0, 1)
        }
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
        wdg.v.cfg = SpringCfg::new(0.12, 1.0);
        wdg.v.set(*val);
        wdg.v.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let (k, press) = (wdg.v.x, wdg.it.press.x);
        let hov = wdg.it.hover.x;
        if !self.th.is_glass() {
            self.flat_slider(layer, px, py, pw, k, hov, press);
            return;
        }
        // The track (grey + accent fill) is drawn underneath; the popped-out thumb is a magnifying lens over it, so
        // the fill is *seen through the glass*. A magnifying lens only samples a narrow slice of the track around its
        // centre, so the fill edge is placed relative to that slice: while pressed, 0% leaves the lens grey, 100% fills
        // it completely, and everything between sweeps linearly across it (not just near the middle).
        let s = self.s;
        let left = px - pw * 0.5;
        let kk = k.clamp(0.0, 1.0);
        let p = press.clamp(0.0, 1.0);
        let (rest_w, rest_h) = (30.0 * s, 22.0 * s);
        let (tw2, th2) = (rest_w * (1.0 + 0.8 * p) + 6.0 * s * (press - p).max(0.0), rest_h * (1.0 + 0.72 * p));
        let mag = 1.0 + 0.65 * p;
        // thumb centre: under the finger at rest, held inside the track while popped out so the lens stays on it
        let hwp = 0.5 * rest_w * 1.8;
        let tx_rest = left + kk * pw;
        let tx_lens = left + hwp + kk * (pw - 2.0 * hwp);
        let tx = tx_rest + (tx_lens - tx_rest) * p;
        // the lens shows the track magnified, so a fill edge `d` from its centre appears `d * mag` from the centre of
        // the glass: to make the green cover exactly `value` of the lens width, the edge must sit within +-width/(2*mag)
        let reach = tw2 * 0.5 / mag;
        let fill_lens = tx + (2.0 * kk - 1.0) * reach;
        let fill_end = tx_rest + (fill_lens - tx_rest) * p;
        let th_ = 8.0 * s;
        let (tl, gl) = self.track_glass_layers(layer);
        let off = if self.th.dark { [1.0, 1.0, 1.0, 0.20] } else { [0.0, 0.0, 0.0, 0.12] };
        self.prim(tl, Prim::RRect { cx: px, cy: py, w: pw, h: th_, r: th_ * 0.5, col: self.fade(off) });
        let fw = (fill_end - left).clamp(0.0, pw);
        if fw > 1.0 {
            self.prim(tl, Prim::RRect { cx: left + fw * 0.5, cy: py, w: fw, h: th_, r: th_ * 0.5, col: self.fade([accent[0], accent[1], accent[2], 0.95]) });
        }
        let mut mm = self.th.mat;
        mm.tint = [1.0, 1.0, 1.0, 0.82 - 0.76 * p];
        mm.specular *= 0.7;
        mm.blur = 0.0;
        mm.magnify = mag; // the lens enlarges the track beneath it
        mm.shadow = [if self.th.dark { 0.18 } else { 0.14 }, 2.0, 5.0];
        self.glass(gl, Glass::new(Shape::pill(tx, py, tw2, th2), mm).press(press));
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
        let flat_cfg = !self.th.is_glass();
        let wdg = self.widget(id, px, py);
        if first {
            wdg.rect.snap(target);
        }
        wdg.rect.set_cfg(if flat_cfg { SpringCfg::new(0.15, 1.0) } else { SpringCfg::new(0.3, 0.62) });
        wdg.rect.set(target);
        wdg.rect.step(dt);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let r = wdg.rect.get();
        let press = wdg.it.press.x;
        let vx = wdg.rect.c.x.v;
        if !self.th.is_glass() {
            self.flat_segmented(layer, px, py, pw, ph, items, *sel, r);
            return changed;
        }
        let (tl, gl) = self.track_glass_layers(layer);
        let off = if self.th.dark { [1.0, 1.0, 1.0, 0.12] } else { [0.0, 0.0, 0.0, 0.07] };
        self.prim(tl, Prim::RRect { cx: px, cy: py, w: pw, h: ph, r: ph * 0.5, col: self.fade(off) });
        // thumb: a clear glass lens that stretches with velocity and swells while pressed
        let stretch = 1.0 + (vx.abs() * 0.0007).min(0.5);
        let mut mm = self.th.mat;
        let ac = self.th.accent;
        let k = self.th.tint_k;
        mm.tint = [ac[0] * 0.5 + 0.5, ac[1] * 0.5 + 0.5, ac[2] * 0.5 + 0.5, 0.05 + 0.20 * k];
        if !self.th.dark {
            mm.tint = [ac[0], ac[1], ac[2], 0.10 + 0.25 * k];
        } else {
            mm.tint = [ac[0], ac[1], ac[2], 0.10 + 0.30 * k];
        }
        mm.specular *= 0.6;
        mm.blur = 0.0;
        mm.shadow[0] *= 0.5;
        let (tw, th_) = (r[2] * stretch * (1.0 + 0.08 * press), r[3] * (1.0 + 0.12 * press) / stretch.sqrt());
        self.glass(gl, Glass::new(Shape::pill(r[0], r[1], tw, th_), mm).press(press * 0.7));
        for (i, it) in items.iter().enumerate() {
            let active = i == *sel;
            let col = if active { tcol } else { tsec };
            let f = if active { self.th.semi() } else { self.th.font };
            let p = Prim::Text { font: f, px: 15.0 * self.s, x: left + seg * (i as f32 + 0.5), y: py, s: it.to_string(), col: self.fade(col), al: Align::Center };
            self.prim(gl, p);
        }
        changed
    }
}


impl Ui {
    fn fl(&mut self, layer: usize, p: Prim) {
        self.layers[layer].prims.push(p);
    }
    fn fillc(&self, c: Color) -> Color {
        self.fade(c)
    }
    fn rr(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32, r: f32, c: Color) {
        let c = self.fillc(c);
        self.fl(layer, Prim::RRect { cx, cy, w, h, r, col: c });
    }
    fn st(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32, r: f32, t: f32, c: Color) {
        let c = self.fillc(c);
        self.fl(layer, Prim::Stroke { cx, cy, w, h, r, t, col: c });
    }
    fn txt(&mut self, layer: usize, font: usize, px: f32, x: f32, y: f32, s: &str, c: Color, al: Align) {
        let c = self.fillc(c);
        self.fl(layer, Prim::Text { font, px, x, y, s: s.to_string(), col: c, al });
    }

    /// Effective flat control height for a layout slot of height `h` units.
    fn eh(&self, h: f32) -> f32 {
        let k = match self.th.platform {
            lglass::Platform::Gnome => 0.82,
            lglass::Platform::Fluent => 0.74,
            _ => 0.84,
        };
        (h * k).min(48.0) * self.s
    }

    fn flat_button(&mut self, layer: usize, px: f32, py: f32, pw: f32, ph: f32, label: &str, kind: Kind, hov: f32, press: f32) {
        use lglass::Platform::*;
        let th = self.th;
        let s = self.s;
        let hh = self.eh(ph / s);
        let primary = kind == Kind::Primary;
        let r = match th.platform {
            Gnome => if primary { hh * 0.5 } else { 6.0 * s },
            Fluent => 4.0 * s,
            _ => hh * 0.5,
        };
        let (fill, txt) = match (th.platform, primary) {
            (_, true) => (th.accent, th.on_accent),
            (Material3, false) => (th.tonal, th.on_tonal),
            _ => (th.control, th.text),
        };
        let overlay = if primary { th.on_accent } else { th.text };
        let amt = hov * if th.platform == Material3 { 0.08 } else { 0.07 } + press * 0.07;
        let mut f = fill;
        // composite the state layer over the fill, keeping the fill's own alpha
        f = [f[0] + (overlay[0] - f[0]) * amt, f[1] + (overlay[1] - f[1]) * amt, f[2] + (overlay[2] - f[2]) * amt, f[3].max(amt)];
        if th.platform == Gnome && !primary && th.dark {
            f[3] = (fill[3] + hov * 0.04 + press * 0.08).min(1.0);
        }
        if th.platform == Gnome && !primary && !th.dark {
            f = [0.0, 0.0, 0.0, fill[3] + hov * 0.04 + press * 0.07];
        }
        self.rr(layer, px, py, pw, hh, r, f);
        if th.platform == Fluent && !primary {
            self.st(layer, px, py, pw, hh, r, 1.0, th.outline);
        }
        let ta = if th.platform == Fluent { 1.0 - 0.15 * press } else { 1.0 };
        let font = if th.platform == Fluent && !primary { th.font } else { th.semi() };
        self.txt(layer, font, 15.0 * s, px, py, label, [txt[0], txt[1], txt[2], txt[3] * ta], Align::Center);
    }

    fn flat_icon_button(&mut self, layer: usize, px: f32, py: f32, ps: f32, icon: Icon, hov: f32, press: f32) {
        use lglass::Platform::*;
        let th = self.th;
        let s = self.s;
        let d = match th.platform {
            Gnome => 36.0 * s,
            Fluent => 34.0 * s,
            _ => 40.0 * s,
        }
        .min(ps);
        match th.platform {
            Gnome => {
                let f = if th.dark { [1.0, 1.0, 1.0, 0.10 + 0.05 * hov + 0.07 * press] } else { [0.0, 0.0, 0.0, 0.08 + 0.04 * hov + 0.07 * press] };
                self.rr(layer, px, py, d, d, d * 0.5, f);
            }
            Fluent => {
                let a = 0.06 * hov + 0.05 * press;
                if a > 0.003 {
                    let c = if th.dark { [1.0, 1.0, 1.0, a] } else { [0.0, 0.0, 0.0, a] };
                    self.rr(layer, px, py, d, d, 4.0 * s, c);
                }
            }
            _ => {
                let a = 0.08 * hov + 0.10 * press;
                if a > 0.003 {
                    let c = [th.text[0], th.text[1], th.text[2], a];
                    self.rr(layer, px, py, d, d, d * 0.5, c);
                }
            }
        }
        let col = self.fade(th.text);
        self.draw_icon(layer, icon, px, py, d * 0.5, col);
    }

    fn flat_toggle(&mut self, layer: usize, px: f32, py: f32, k: f32, hov: f32, press: f32) {
        use lglass::Platform::*;
        let th = self.th;
        let s = self.s;
        let k = k.clamp(-0.1, 1.1);
        match th.platform {
            Gnome => {
                // libadwaita switch: 46x26 track, 20px white knob
                let (w, h) = (46.0 * s, 26.0 * s);
                let off = if th.dark { [1.0, 1.0, 1.0, 0.12 + 0.04 * hov] } else { [0.0, 0.0, 0.0, 0.11 + 0.04 * hov] };
                let track = mixc(off, th.accent, k);
                self.rr(layer, px, py, w, h, h * 0.5, track);
                let x = px + (k - 0.5) * (w - h);
                self.rr(layer, x, py + 0.5 * s, 21.0 * s, 21.0 * s, 10.5 * s, [0.0, 0.0, 0.0, 0.18]);
                self.rr(layer, x, py, 20.0 * s, 20.0 * s, 10.0 * s, [1.0, 1.0, 1.0, 1.0]);
            }
            Fluent => {
                // WinUI ToggleSwitch: 40x20, 12px knob (grows on hover, stretches on press)
                let (w, h) = (40.0 * s, 20.0 * s);
                let fillc = mixc([th.accent[0], th.accent[1], th.accent[2], 0.0], th.accent, k);
                self.rr(layer, px, py, w, h, h * 0.5, fillc);
                let sc = mixc(th.text2, th.accent, k);
                self.st(layer, px, py, w, h, h * 0.5, 1.0, sc);
                let kw = (12.0 + 2.0 * hov + 3.0 * press) * s;
                let kh = (12.0 + 2.0 * hov) * s;
                let x = px + (k - 0.5) * (w - 22.0 * s);
                let kc = mixc(th.text2, th.on_accent, k);
                self.rr(layer, x, py, kw, kh, kh * 0.5, kc);
            }
            _ => {
                // M3 switch: 52x32, thumb 16 -> 24 (28 pressed)
                let (w, h) = (52.0 * s, 32.0 * s);
                let off_track = th.control;
                let track = mixc(off_track, th.accent, k);
                self.rr(layer, px, py, w, h, h * 0.5, track);
                if k < 0.98 {
                    self.st(layer, px, py, w, h, h * 0.5, 2.0 * s, [th.outline[0], th.outline[1], th.outline[2], th.outline[3] * (1.0 - k)]);
                }
                let tr = (8.0 + 4.0 * k + 2.0 * press) * s;
                let x = px + (k - 0.5) * (w - 32.0 * s) + 0.0;
                let tc = mixc(th.outline, th.on_accent, k);
                self.rr(layer, x, py, tr * 2.0, tr * 2.0, tr, tc);
            }
        }
    }

    fn flat_slider(&mut self, layer: usize, px: f32, py: f32, pw: f32, k: f32, hov: f32, press: f32) {
        use lglass::Platform::*;
        let th = self.th;
        let s = self.s;
        let left = px - pw * 0.5;
        let tx = left + pw * k.clamp(0.0, 1.0);
        match th.platform {
            Gnome => {
                let trough = if th.dark { [1.0, 1.0, 1.0, 0.12] } else { [0.0, 0.0, 0.0, 0.11] };
                self.rr(layer, px, py, pw, 8.0 * s, 4.0 * s, trough);
                self.rr(layer, left + (tx - left) * 0.5, py, (tx - left).max(0.0), 8.0 * s, 4.0 * s, th.accent);
                self.rr(layer, tx, py + 0.5 * s, 21.0 * s, 21.0 * s, 10.5 * s, [0.0, 0.0, 0.0, 0.2]);
                self.rr(layer, tx, py, 20.0 * s, 20.0 * s, 10.0 * s, [1.0, 1.0, 1.0, 1.0]);
            }
            Fluent => {
                let track = if th.dark { [1.0, 1.0, 1.0, 0.54] } else { [0.0, 0.0, 0.0, 0.44] };
                self.rr(layer, px, py, pw, 4.0 * s, 2.0 * s, track);
                self.rr(layer, left + (tx - left) * 0.5, py, (tx - left).max(0.0), 4.0 * s, 2.0 * s, th.accent);
                let outer = th.surface;
                self.rr(layer, tx, py, 22.0 * s, 22.0 * s, 11.0 * s, [0.0, 0.0, 0.0, 0.12]);
                self.rr(layer, tx, py, 20.0 * s, 20.0 * s, 10.0 * s, if th.dark { [0.27, 0.27, 0.27, 1.0] } else { [1.0, 1.0, 1.0, 1.0] });
                let _ = outer;
                let ir = (6.0 + 1.0 * hov - 1.5 * press) * s;
                self.rr(layer, tx, py, ir * 2.0, ir * 2.0, ir, th.accent);
            }
            _ => {
                self.rr(layer, px, py, pw, 4.0 * s, 2.0 * s, th.tonal);
                self.rr(layer, left + (tx - left) * 0.5, py, (tx - left).max(0.0), 4.0 * s, 2.0 * s, th.accent);
                let hr = (10.0 + press * 1.0) * s;
                self.rr(layer, tx, py, hr * 2.0, hr * 2.0, hr, th.accent);
            }
        }
    }

    fn flat_segmented(&mut self, layer: usize, px: f32, py: f32, pw: f32, ph: f32, items: &[&str], sel: usize, r: [f32; 4]) {
        use lglass::Platform::*;
        let th = self.th;
        let s = self.s;
        let n = items.len();
        let seg = pw / n as f32;
        let left = px - pw * 0.5;
        let hh = self.eh(ph / s).max(34.0 * s);
        match th.platform {
            Gnome => {
                // AdwToggleGroup
                self.rr(layer, px, py, pw, hh, 8.0 * s, th.control);
                let th_ = hh - 6.0 * s;
                if !th.dark {
                    self.rr(layer, r[0], r[1] + 0.5 * s, r[2], th_, 6.0 * s, [0.0, 0.0, 0.0, 0.14]);
                }
                self.rr(layer, r[0], r[1], r[2], th_, 6.0 * s, th.tonal);
            }
            Fluent => {
                // SelectorBar: text with a sliding accent pill beneath the selected item
                let ix = r[0];
                self.rr(layer, ix, py + hh * 0.5 + 1.0 * s, 16.0 * s, 3.0 * s, 1.5 * s, th.accent);
                self.rr(layer, px, py + hh * 0.5 + 6.0 * s, pw, 1.0 * s, 0.5 * s, th.outline);
            }
            _ => {
                // M3 single-choice segmented button
                let hh = 40.0 * s;
                self.rr(layer, r[0], py, seg, hh, hh * 0.5, [0.0, 0.0, 0.0, 0.0]);
                // selected container slides under the outline
                let (sx, sw) = (r[0], r[2] + 6.0 * s);
                self.rr(layer, sx, py, sw, hh - 2.0 * s, (hh - 2.0 * s) * 0.5, th.tonal);
                self.st(layer, px, py, pw, hh, hh * 0.5, 1.0 * s, th.outline);
                for i in 1..n {
                    let x = left + seg * i as f32;
                    if i != sel && i != sel + 1 {
                        self.rr(layer, x, py, 1.0 * s, hh * 0.55, 0.5 * s, [th.outline[0], th.outline[1], th.outline[2], th.outline[3] * 0.0]);
                    }
                }
            }
        }
        for (i, it) in items.iter().enumerate() {
            let active = i == sel;
            let col = if active {
                match th.platform {
                    Fluent => th.text,
                    Gnome => th.on_tonal,
                    _ => th.on_tonal,
                }
            } else {
                th.text2
            };
            let f = if active { th.semi() } else { th.font };
            let ty = if th.platform == Fluent { py - 4.0 * s } else { py };
            self.txt(layer, f, 15.0 * s, left + seg * (i as f32 + 0.5), ty, it, col, Align::Center);
        }
    }

    /// Flat rounded rect in units with optional stroke (colour, width in units).
    pub fn card_rect(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32, r: f32, fill: Color, stroke: Option<(Color, f32)>) {
        let (px, py, pw, ph, rr) = (self.gx(cx), self.gy(cy), w * self.s, h * self.s, r * self.s);
        self.rr(layer, px, py, pw, ph, rr, fill);
        if let Some((c, t)) = stroke {
            let t = t * self.s;
            self.st(layer, px, py, pw, ph, rr, t, c);
        }
    }

    /// Colour swatch; `None` colour = "theme default". Returns true when clicked.
    pub fn swatch(&mut self, layer: usize, name: &str, cx: f32, cy: f32, d: f32, col: Option<Color>, selected: bool) -> bool {
        let id = hid(name);
        let (px, py, pd) = (self.gx(cx), self.gy(cy), d * self.s);
        let inside = self.inside(px, py, pd * 1.25, pd * 1.25);
        let (hover, held, clicked) = self.logic(id, layer, inside);
        let (mx, my, dt) = (self.mx, self.my, self.dt);
        let wdg = self.widget(id, px, py);
        wdg.it.update(dt, (px, py), (mx, my), hover, held);
        let sel_k = {
            wdg.v.set(if selected { 1.0 } else { 0.0 });
            wdg.v.step(dt);
            wdg.v.x
        };
        let sc = 1.0 + 0.14 * wdg.it.hover.x + 0.1 * wdg.it.press.x;
        let r = pd * 0.5 * sc;
        let t = self.th.text;
        match col {
            Some(c) => self.fl(layer, Prim::Circle { cx: px, cy: py, r, col: self.fade([c[0], c[1], c[2], 1.0]) }),
            None => {
                self.fl(layer, Prim::Stroke { cx: px, cy: py, w: r * 2.0 - 2.0 * self.s, h: r * 2.0 - 2.0 * self.s, r: r - self.s, t: 1.5 * self.s, col: self.fade([t[0], t[1], t[2], 0.5]) });
                self.fl(layer, Prim::Line { a: [px - r * 0.45, py + r * 0.45], b: [px + r * 0.45, py - r * 0.45], t: 1.5 * self.s, col: self.fade([t[0], t[1], t[2], 0.5]) });
            }
        }
        if sel_k > 0.02 {
            let rr = r + 4.0 * self.s * sel_k.min(1.0);
            self.fl(layer, Prim::Stroke { cx: px, cy: py, w: rr * 2.0, h: rr * 2.0, r: rr, t: 2.0 * self.s, col: self.fade([t[0], t[1], t[2], 0.9 * sel_k.min(1.0)]) });
        }
        clicked
    }

    /// Card / slab behind content (board, hero). Glass on Apple, flat elsewhere.
    pub fn card(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32) {
        let th = self.th;
        let (px, py, pw, ph) = (self.gx(cx), self.gy(cy), w * self.s, h * self.s);
        let r = th.panel_r * self.s;
        use lglass::Platform::*;
        match th.platform {
            Apple => {
                let mut m = th.mat;
                m.blur = 0.2;
                self.glass(layer, Glass::new(Shape::squircle(px, py, pw, ph, r), m));
            }
            Gnome => {
                self.fl(layer, Prim::Shadow { cx: px, cy: py + 1.0 * self.s, w: pw, h: ph, r, soft: 6.0 * self.s, col: self.fade([0.0, 0.0, 0.0, if th.dark { 0.25 } else { 0.07 }]) });
                self.rr(layer, px, py, pw, ph, r, th.surface);
                self.st(layer, px, py, pw, ph, r, 1.0 * self.s, th.outline);
            }
            Fluent => {
                self.rr(layer, px, py, pw, ph, r, th.surface);
                self.st(layer, px, py, pw, ph, r, 1.0 * self.s, th.outline);
            }
            Material3 => {
                self.rr(layer, px, py, pw, ph, r, th.surface);
            }
        }
    }

    /// Modal sheet / dialog surface.
    pub fn sheet(&mut self, layer: usize, cx: f32, cy: f32, w: f32, h: f32) {
        let th = self.th;
        let (px, py, pw, ph) = (self.gx(cx), self.gy(cy), w * self.s, h * self.s);
        use lglass::Platform::*;
        let r = match th.platform {
            Apple => 34.0,
            Gnome => 18.0,
            Fluent => 8.0,
            Material3 => 28.0,
        } * self.s;
        match th.platform {
            Apple => {
                let mut m = th.mat;
                m.blur = 0.9;
                let (tc, ta) = if th.dark { ([0.10, 0.10, 0.11], 0.55) } else { ([0.97, 0.96, 0.93], 0.62) };
                m.tint = [tc[0], tc[1], tc[2], ta];
                m.shadow[0] = if th.dark { 0.0 } else { 0.14 };
                self.glass(layer, Glass::new(Shape::squircle(px, py, pw, ph, r), m));
            }
            Gnome => {
                self.fl(layer, Prim::Shadow { cx: px, cy: py + 2.0 * self.s, w: pw, h: ph, r, soft: 14.0 * self.s, col: self.fade([0.0, 0.0, 0.0, 0.28]) });
                self.rr(layer, px, py, pw, ph, r, if th.dark { [0.22, 0.22, 0.22, 1.0] } else { th.surface });
                self.st(layer, px, py, pw, ph, r, 1.0 * self.s, th.outline);
            }
            Fluent => {
                self.fl(layer, Prim::Shadow { cx: px, cy: py + 8.0 * self.s, w: pw, h: ph, r, soft: 28.0 * self.s, col: self.fade([0.0, 0.0, 0.0, 0.30]) });
                self.rr(layer, px, py, pw, ph, r, if th.dark { [0.17, 0.17, 0.17, 1.0] } else { [0.98, 0.98, 0.98, 1.0] });
                self.st(layer, px, py, pw, ph, r, 1.0 * self.s, th.outline);
            }
            Material3 => {
                self.rr(layer, px, py, pw, ph, r, if th.dark { [0.17, 0.16, 0.19, 1.0] } else { [0.93, 0.90, 0.94, 1.0] });
            }
        }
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
