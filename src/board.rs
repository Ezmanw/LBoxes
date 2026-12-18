//! Visual + physical board: glass dots, rope-like glass edges that sag with gravity,
//! tiles that pop in with springs and can be launched by shaking.
use crate::game::{Board, Edge, Rng};
use crate::theme::Theme;
use crate::ui::{mixc, Prim, Ui};
use lglass::canvas::*;
use lglass::spring::*;
use lglass::{Glass, Shape};
use std::collections::HashMap;

pub struct EdgeAnim {
    pub grow: Spring,
    pub flash: Spring,
    pub sag: Spring2,
    pub who: u8,
}
pub struct BoxAnim {
    pub pop: Spring,
    pub off: Spring2,
}

#[derive(Clone, Copy)]
pub struct Geom {
    pub ox: f32,
    pub oy: f32,
    pub cell: f32,
}

pub struct BoardView {
    pub board: Board,
    edges: HashMap<Edge, EdgeAnim>,
    ghosts: HashMap<Edge, EdgeAnim>,
    boxes: Vec<BoxAnim>,
    dots: Vec<(Spring, Spring2)>,
    pub labels: [String; 2],
    pub last: Option<Edge>,
}

fn rope_cfg() -> SpringCfg {
    SpringCfg::new(0.42, 0.16)
}

impl BoardView {
    pub fn new(rows: usize, cols: usize) -> Self {
        let boxes = (0..rows * cols).map(|_| BoxAnim { pop: Spring::new(0.0, SpringCfg::BOUNCY), off: Spring2::new(0.0, 0.0, SpringCfg::new(0.5, 0.22)) }).collect();
        let dots = (0..(rows + 1) * (cols + 1)).map(|_| (Spring::new(0.0, SpringCfg::LIQUID), Spring2::new(0.0, 0.0, SpringCfg::new(0.4, 0.25)))).collect();
        Self { board: Board::new(rows, cols), edges: HashMap::new(), ghosts: HashMap::new(), boxes, dots, labels: ["1".into(), "2".into()], last: None }
    }

    pub fn play(&mut self, e: Edge) -> Vec<(usize, usize)> {
        let who = self.board.turn;
        let done = self.board.play(e).unwrap_or_default();
        let mut g = Spring::new(0.0, SpringCfg::BOUNCY);
        g.set(1.0);
        let mut f = Spring::new(1.0, SpringCfg::new(0.5, 1.0));
        f.set(0.0);
        let sag = self.ghosts.remove(&e).map(|a| a.sag).unwrap_or_else(|| Spring2::new(0.0, 0.0, rope_cfg()));
        self.edges.insert(e, EdgeAnim { grow: g, flash: f, sag, who });
        for (r, c) in &done {
            let b = &mut self.boxes[r * self.board.cols + c];
            b.pop = Spring::new(0.0, SpringCfg::BOUNCY);
            b.pop.set(1.0);
        }
        self.last = Some(e);
        done
    }

    pub fn undo(&mut self) {
        if let Some(e) = self.board.undo() {
            self.edges.remove(&e);
        }
        for r in 0..self.board.rows {
            for c in 0..self.board.cols {
                if self.board.box_owner(r, c).is_none() {
                    self.boxes[r * self.board.cols + c].pop.snap(0.0);
                }
            }
        }
    }

    /// Entries in a fixed order, so overlapping strings always stack the same way (HashMap order is random per run).
    fn sorted<'a>(&self, m: &'a HashMap<Edge, EdgeAnim>) -> Vec<(&'a Edge, &'a EdgeAnim)> {
        let mut v: Vec<_> = m.iter().collect();
        v.sort_by_key(|(e, _)| **e);
        v
    }

    /// The outline of box (r, c) *as the strings currently lie*: four quadratic curves (top, right, bottom, left),
    /// each with the sag its string has right now. Filling this makes the strings themselves the boundary.
    fn box_outline(&self, r: usize, c: usize, g: Geom, scale: f32, off: [f32; 2]) -> (Vec<[f32; 2]>, [f32; 2]) {
        let sag = |e: Edge| self.edges.get(&e).map(|a| (a.sag.x.x, a.sag.y.x)).unwrap_or((0.0, 0.0));
        // each side runs in clockwise order; `fwd` = the edge's own a->b direction matches that order
        let sides = [(Edge::H(r, c), true), (Edge::V(r, c + 1), true), (Edge::H(r + 1, c), false), (Edge::V(r, c), false)];
        let centre = [g.ox + (c as f32 + 0.5) * g.cell + off[0], g.oy + (r as f32 + 0.5) * g.cell + off[1]];
        let mut pts = Vec::with_capacity(36);
        for (e, fwd) in sides {
            let (a, b) = self.endpoints(e, g);
            let (a, b) = if fwd { (a, b) } else { (b, a) };
            let s = sag(e);
            let m = [(a[0] + b[0]) * 0.5 + s.0, (a[1] + b[1]) * 0.5 + s.1];
            let ctl = [2.0 * m[0] - 0.5 * (a[0] + b[0]), 2.0 * m[1] - 0.5 * (a[1] + b[1])];
            for i in 0..8 {
                let t = i as f32 / 8.0;
                let u = 1.0 - t;
                let p = [u * u * a[0] + 2.0 * u * t * ctl[0] + t * t * b[0], u * u * a[1] + 2.0 * u * t * ctl[1] + t * t * b[1]];
                // grow from the middle while popping in, then sit exactly on the strings
                pts.push([centre[0] + (p[0] + off[0] - centre[0]) * scale, centre[1] + (p[1] + off[1] - centre[1]) * scale]);
            }
        }
        (pts, centre)
    }

    pub fn endpoints(&self, e: Edge, g: Geom) -> ([f32; 2], [f32; 2]) {
        let p = |r: usize, c: usize| [g.ox + c as f32 * g.cell, g.oy + r as f32 * g.cell];
        match e {
            Edge::H(r, c) => (p(r, c), p(r, c + 1)),
            Edge::V(r, c) => (p(r, c), p(r + 1, c)),
        }
    }

    pub fn nearest_edge(&self, g: Geom, x: f32, y: f32, touch: bool) -> Option<Edge> {
        // fingers are fat: accept a wider catch radius than a mouse pointer
        let reach = if touch { 0.5 } else { 0.34 };
        let mut best: Option<(f32, Edge)> = None;
        for e in self.board.free_edges() {
            let (a, b) = self.endpoints(e, g);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l2 = dx * dx + dy * dy;
            let t = (((x - a[0]) * dx + (y - a[1]) * dy) / l2).clamp(0.0, 1.0);
            // ignore the dots themselves: use distance to the middle 80 % of the edge
            let t = t.clamp(0.1, 0.9);
            let (px, py) = (a[0] + dx * t, a[1] + dy * t);
            let d = ((x - px).powi(2) + (y - py).powi(2)).sqrt();
            if d < g.cell * reach && best.is_none_or(|(bd, _)| d < bd) {
                best = Some((d, e));
            }
        }
        best.map(|(_, e)| e)
    }

    /// Advance springs. `gravity` is screen-space (x right, y down), ~1 = fully tilted.
    pub fn update(&mut self, dt: f32, g: Geom, gravity: [f32; 2], ghost: Option<Edge>) {
        let sag_for = |a: [f32; 2], b: [f32; 2]| {
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let l = (dx * dx + dy * dy).sqrt().max(1.0);
            let (ux, uy) = (dx / l, dy / l);
            let along = gravity[0] * ux + gravity[1] * uy;
            let (px, py) = (gravity[0] - along * ux, gravity[1] - along * uy);
            (px * l * 0.19, py * l * 0.19)
        };
        let keys: Vec<Edge> = self.edges.keys().cloned().collect();
        for e in keys {
            let (a, b) = self.endpoints(e, g);
            let (sx, sy) = sag_for(a, b);
            let an = self.edges.get_mut(&e).unwrap();
            an.sag.set(sx, sy);
            an.sag.step(dt);
            an.grow.step(dt);
            an.flash.step(dt);
        }
        if let Some(e) = ghost {
            self.ghosts.entry(e).or_insert_with(|| {
                let mut gr = Spring::new(0.0, SpringCfg::LIQUID);
                gr.set(1.0);
                EdgeAnim { grow: gr, flash: Spring::new(0.0, SpringCfg::SMOOTH), sag: Spring2::new(0.0, 0.0, rope_cfg()), who: 0 }
            });
        }
        let gk: Vec<Edge> = self.ghosts.keys().cloned().collect();
        for e in gk {
            let (a, b) = self.endpoints(e, g);
            let (sx, sy) = sag_for(a, b);
            let want = ghost == Some(e);
            let an = self.ghosts.get_mut(&e).unwrap();
            an.grow.set(if want { 1.0 } else { 0.0 });
            an.sag.set(sx, sy);
            an.sag.step(dt);
            an.grow.step(dt);
        }
        self.ghosts.retain(|e, a| ghost == Some(*e) || a.grow.x > 0.02);
        for b in self.boxes.iter_mut() {
            b.pop.step(dt);
            b.off.set(0.0, 0.0);
            b.off.step(dt);
        }
        // dots lean toward the hovered edge's endpoints
        let hot: Vec<usize> = match ghost {
            Some(Edge::H(r, c)) => vec![r * (self.board.cols + 1) + c, r * (self.board.cols + 1) + c + 1],
            Some(Edge::V(r, c)) => vec![r * (self.board.cols + 1) + c, (r + 1) * (self.board.cols + 1) + c],
            None => vec![],
        };
        for (i, d) in self.dots.iter_mut().enumerate() {
            d.0.set(if hot.contains(&i) { 1.0 } else { 0.0 });
            d.0.step(dt);
            d.1.set(0.0, 0.0);
            d.1.step(dt);
        }
    }

    /// Shake: fling everything in `dir` and let the springs bring it home (jelly).
    pub fn launch(&mut self, dir: [f32; 2], strength: f32, rng: &mut Rng, cell: f32) {
        let k = strength.clamp(0.2, 2.0) * cell * 14.0;
        for b in self.boxes.iter_mut() {
            let j = 0.6 + rng.f() * 0.9;
            b.off.x.impulse(dir[0] * k * j + (rng.f() - 0.5) * k * 0.3);
            b.off.y.impulse(dir[1] * k * j + (rng.f() - 0.5) * k * 0.3);
        }
        for d in self.dots.iter_mut() {
            let j = 0.4 + rng.f() * 0.6;
            d.1.x.impulse(dir[0] * k * 0.5 * j);
            d.1.y.impulse(dir[1] * k * 0.5 * j);
            d.0.impulse(4.0 * strength);
        }
        for e in self.edges.values_mut() {
            e.sag.x.impulse(dir[0] * k * 1.1 + (rng.f() - 0.5) * k * 0.4);
            e.sag.y.impulse(dir[1] * k * 1.1 + (rng.f() - 0.5) * k * 0.4);
            e.flash.impulse(6.0 * strength);
        }
    }


    /// Fluent / libadwaita / Material 3: flat pieces, coloured ropes that still sag with gravity.
    fn draw_flat(&self, ui: &mut Ui, g: Geom, layer: usize, turn_color: Color, ghost: Option<Edge>) {
        let th: Theme = ui.th;
        let a = ui.a;
        let cell = g.cell;
        let fade = |c: Color| [c[0], c[1], c[2], c[3] * a];
        let bez = |p: [f32; 2], q: [f32; 2], sag: (f32, f32)| -> Vec<[f32; 2]> {
            let m = [(p[0] + q[0]) * 0.5 + sag.0, (p[1] + q[1]) * 0.5 + sag.1];
            let c = [2.0 * m[0] - 0.5 * (p[0] + q[0]), 2.0 * m[1] - 0.5 * (p[1] + q[1])];
            (0..=12)
                .map(|i| {
                    let t = i as f32 / 12.0;
                    let u = 1.0 - t;
                    [u * u * p[0] + 2.0 * u * t * c[0] + t * t * q[0], u * u * p[1] + 2.0 * u * t * c[1] + t * t * q[1]]
                })
                .collect()
        };
        for e in self.board.free_edges() {
            let (p, q) = self.endpoints(e, g);
            ui.prim(layer, Prim::Line { a: p, b: q, t: (cell * 0.03).max(1.5), col: fade(th.groove) });
        }
        // owned boxes: the whole cell is filled right up to the strings (they are its boundary)
        for r in 0..self.board.rows {
            for c in 0..self.board.cols {
                let Some(who) = self.board.box_owner(r, c) else { continue };
                let b = &self.boxes[r * self.board.cols + c];
                let pop = b.pop.x.clamp(0.0, 1.0);
                let (cx, cy) = (g.ox + (c as f32 + 0.5) * cell + b.off.x.x, g.oy + (r as f32 + 0.5) * cell + b.off.y.x);
                if pop < 0.02 {
                    continue;
                }
                let (pts, centre) = self.box_outline(r, c, g, pop, [b.off.x.x, b.off.y.x]);
                ui.prim(layer, Prim::Poly { pts, center: centre, col: fade(th.pc[who as usize]) });
                let oc = th.on_pc[who as usize];
                ui.prim(layer, Prim::Text { font: th.bold(), px: cell * 0.46 * pop, x: cx, y: cy, s: self.labels[who as usize].clone(), col: fade(oc), al: Align::Center });
            }
        }
        let thick = cell * 0.085 * th.line_w;
        for (e, an) in self.sorted(&self.edges) {
            let (p, q) = self.endpoints(*e, g);
            let w = thick * an.grow.x.clamp(0.0, 1.25);
            if w < 1.0 {
                continue;
            }
            let pts = bez(p, q, (an.sag.x.x, an.sag.y.x));
            for i in 0..pts.len() - 1 {
                ui.prim(layer, Prim::Line { a: pts[i], b: pts[i + 1], t: w, col: fade(th.players[an.who as usize]) });
            }
        }
        for (e, an) in self.sorted(&self.ghosts) {
            let (p, q) = self.endpoints(*e, g);
            let k = an.grow.x.clamp(0.0, 1.0);
            let w = thick * (0.75 + 0.25 * k);
            let col = mixc(th.surface, turn_color, 0.55 * k);
            let pts = bez(p, q, (an.sag.x.x, an.sag.y.x));
            for i in 0..pts.len() - 1 {
                ui.prim(layer, Prim::Line { a: pts[i], b: pts[i + 1], t: w, col: fade([col[0], col[1], col[2], 1.0]) });
            }
            let _ = ghost;
        }
        let cols = self.board.cols + 1;
        for r in 0..=self.board.rows {
            for c in 0..cols {
                let d = &self.dots[r * cols + c];
                let (x, y) = (g.ox + c as f32 * cell + d.1.x.x, g.oy + r as f32 * cell + d.1.y.x);
                let rad = cell * 0.058 * (1.0 + 0.5 * d.0.x.clamp(-0.3, 1.5));
                ui.prim(layer, Prim::Circle { cx: x, cy: y, r: rad, col: fade([th.text[0], th.text[1], th.text[2], 0.78]) });
            }
        }
    }

    /// Emit this board's glass + overlays. `layer` is the layer for pieces (grooves go to layer-1).
    pub fn draw(&self, ui: &mut Ui, g: Geom, layer: usize, turn_color: Color, mouse_down: bool, ghost: Option<Edge>) {
        let th: Theme = ui.th;
        let s = ui.s;
        let _ = s;
        let cell = g.cell;
        let a = ui.a;
        // grooves for free edges (visible through the glass pieces)
        for e in self.board.free_edges() {
            let (p, q) = self.endpoints(e, g);
            ui.prim(layer - 1, Prim::Line { a: p, b: q, t: (cell * 0.034).max(1.5), col: [th.groove[0], th.groove[1], th.groove[2], th.groove[3] * a] });
        }
        if !th.is_glass() {
            self.draw_flat(ui, g, layer, turn_color, ghost);
            return;
        }
        let mat = th.mat;
        // owned boxes: a tinted glass cell filling the whole box; the strings drawn after it are its boundary
        for r in 0..self.board.rows {
            for c in 0..self.board.cols {
                let Some(who) = self.board.box_owner(r, c) else { continue };
                let b = &self.boxes[r * self.board.cols + c];
                let pop = b.pop.x.clamp(0.0, 1.0);
                let (cx, cy) = (g.ox + (c as f32 + 0.5) * cell + b.off.x.x, g.oy + (r as f32 + 0.5) * cell + b.off.y.x);
                if pop < 0.02 {
                    continue;
                }
                let col = th.players[who as usize];
                // a tinted fill bounded by the strings' own curves; drawn one layer down so the glass strings lie on top
                let (pts, centre) = self.box_outline(r, c, g, pop, [b.off.x.x, b.off.y.x]);
                let ta = 0.14 + 0.46 * th.tint_k;
                ui.prim(layer - 1, Prim::Poly { pts, center: centre, col: [col[0], col[1], col[2], ta * a] });
                let tc = if th.dark { [1.0, 1.0, 1.0, 0.96] } else { [col[0] * 0.45, col[1] * 0.45, col[2] * 0.45, 0.95] };
                ui.prim(layer, Prim::Text { font: th.bold(), px: cell * 0.46 * pop, x: cx, y: cy, s: self.labels[who as usize].clone(), col: [tc[0], tc[1], tc[2], tc[3] * a], al: Align::Center });
            }
        }
        // placed edges
        let ta = 0.20 + 0.56 * th.tint_k;
        for (e, an) in self.sorted(&self.edges) {
            let (p, q) = self.endpoints(*e, g);
            let rad = cell * 0.066 * th.line_w * an.grow.x.clamp(0.0, 1.35);
            if rad < 0.8 {
                continue;
            }
            let col = th.players[an.who as usize];
            let mut m = mat;
            m.tint = [col[0], col[1], col[2], ta];
            m.refraction = 1.5; // strings visibly bend the light behind them
            m.shadow[0] *= 0.6;
            m.shadow[2] = m.shadow[2].min(10.0);
            ui.glass(layer, Glass::new(Shape::tube(p, q, [an.sag.x.x, an.sag.y.x], rad), m).press(an.flash.x.clamp(0.0, 1.0)));
        }
        // ghost / hover preview
        for (e, an) in self.sorted(&self.ghosts) {
            let (p, q) = self.endpoints(*e, g);
            let k = an.grow.x.clamp(0.0, 1.2);
            let rad = cell * 0.056 * th.line_w * (0.7 + 0.3 * k) * if ghost == Some(*e) && mouse_down { 1.25 } else { 1.0 };
            let mut m = mat;
            m.tint = [turn_color[0], turn_color[1], turn_color[2], 0.40];
            m.shadow[0] *= 0.4;
            ui.glass(layer, Glass::new(Shape::tube(p, q, [an.sag.x.x, an.sag.y.x], rad), m).opacity(k.min(1.0) * 0.9).press(if mouse_down { 0.8 } else { 0.0 }));
        }
        // dots: little glass beads
        let cols = self.board.cols + 1;
        for r in 0..=self.board.rows {
            for c in 0..cols {
                let d = &self.dots[r * cols + c];
                let (x, y) = (g.ox + c as f32 * cell + d.1.x.x, g.oy + r as f32 * cell + d.1.y.x);
                let rad = cell * 0.078 * (1.0 + 0.45 * d.0.x.clamp(-0.3, 1.5));
                let mut m = mat;
                m.magnify = 1.25;
                m.blur = 0.0;
                m.tint = if th.dark { [1.0, 1.0, 1.0, 0.10] } else { [1.0, 1.0, 1.0, 0.30] };
                m.shadow[0] *= 0.6;
                m.shadow[1] = 2.0;
                m.shadow[2] = 6.0;
                ui.glass(layer, Glass::new(Shape::circle(x, y, rad), m).press(d.0.x.clamp(0.0, 1.0) * 0.6));
            }
        }
    }
}
