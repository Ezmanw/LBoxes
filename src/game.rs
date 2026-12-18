//! Dots & Boxes rules + AI.
use std::collections::HashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Edge {
    /// Horizontal edge on dot-row r (0..=rows), between dot columns c and c+1 (c in 0..cols).
    H(usize, usize),
    /// Vertical edge on dot-column c (0..=cols), between dot rows r and r+1 (r in 0..rows).
    V(usize, usize),
}

#[derive(Clone, Debug)]
pub struct Board {
    pub rows: usize,
    pub cols: usize,
    h: Vec<Option<u8>>,
    v: Vec<Option<u8>>,
    pub boxes: Vec<Option<u8>>,
    pub scores: [u32; 2],
    pub turn: u8,
    pub history: Vec<(Edge, u8, Vec<(usize, usize)>)>,
}

impl Board {
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            rows,
            cols,
            h: vec![None; (rows + 1) * cols],
            v: vec![None; rows * (cols + 1)],
            boxes: vec![None; rows * cols],
            scores: [0; 2],
            turn: 0,
            history: vec![],
        }
    }
    pub fn owner(&self, e: Edge) -> Option<u8> {
        match e {
            Edge::H(r, c) => self.h[r * self.cols + c],
            Edge::V(r, c) => self.v[r * (self.cols + 1) + c],
        }
    }
    fn slot(&mut self, e: Edge) -> &mut Option<u8> {
        match e {
            Edge::H(r, c) => &mut self.h[r * self.cols + c],
            Edge::V(r, c) => &mut self.v[r * (self.cols + 1) + c],
        }
    }
    pub fn box_owner(&self, r: usize, c: usize) -> Option<u8> {
        self.boxes[r * self.cols + c]
    }
    pub fn sides(&self, r: usize, c: usize) -> u8 {
        [Edge::H(r, c), Edge::H(r + 1, c), Edge::V(r, c), Edge::V(r, c + 1)].iter().filter(|e| self.owner(**e).is_some()).count() as u8
    }
    pub fn all_edges(&self) -> Vec<Edge> {
        let mut v = Vec::with_capacity(self.h.len() + self.v.len());
        for r in 0..=self.rows {
            for c in 0..self.cols {
                v.push(Edge::H(r, c));
            }
        }
        for r in 0..self.rows {
            for c in 0..=self.cols {
                v.push(Edge::V(r, c));
            }
        }
        v
    }
    pub fn free_edges(&self) -> Vec<Edge> {
        self.all_edges().into_iter().filter(|e| self.owner(*e).is_none()).collect()
    }
    /// Boxes touching an edge.
    pub fn adjacent(&self, e: Edge) -> Vec<(usize, usize)> {
        let mut out = vec![];
        match e {
            Edge::H(r, c) => {
                if r > 0 {
                    out.push((r - 1, c));
                }
                if r < self.rows {
                    out.push((r, c));
                }
            }
            Edge::V(r, c) => {
                if c > 0 {
                    out.push((r, c - 1));
                }
                if c < self.cols {
                    out.push((r, c));
                }
            }
        }
        out
    }
    pub fn is_over(&self) -> bool {
        self.scores[0] + self.scores[1] == (self.rows * self.cols) as u32
    }
    /// Plays an edge for the player to move. Returns boxes completed.
    pub fn play(&mut self, e: Edge) -> Option<Vec<(usize, usize)>> {
        if self.owner(e).is_some() {
            return None;
        }
        let who = self.turn;
        *self.slot(e) = Some(who);
        let mut done = vec![];
        for (r, c) in self.adjacent(e) {
            if self.sides(r, c) == 4 && self.boxes[r * self.cols + c].is_none() {
                self.boxes[r * self.cols + c] = Some(who);
                self.scores[who as usize] += 1;
                done.push((r, c));
            }
        }
        if done.is_empty() {
            self.turn = 1 - who;
        }
        self.history.push((e, who, done.clone()));
        Some(done)
    }
    pub fn undo(&mut self) -> Option<Edge> {
        let (e, who, done) = self.history.pop()?;
        *self.slot(e) = None;
        for (r, c) in &done {
            self.boxes[r * self.cols + c] = None;
        }
        self.scores[who as usize] -= done.len() as u32;
        self.turn = who;
        Some(e)
    }
    /// Playing `e` would hand the opponent a box (create a 3-sided box).
    fn gives_box(&self, e: Edge) -> bool {
        self.adjacent(e).iter().any(|&(r, c)| self.sides(r, c) == 2)
    }
    fn captures(&self, e: Edge) -> usize {
        self.adjacent(e).iter().filter(|&&(r, c)| self.sides(r, c) == 3).count()
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Easy,
    Medium,
    Hard,
}

// xorshift – tiny deterministic-friendly RNG, no deps (works on wasm).
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }
    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// How many boxes the opponent could take in a row if I play `e` (greedy chain eat).
fn sacrifice_cost(b: &Board, e: Edge) -> usize {
    let mut t = b.clone();
    let me = t.turn;
    t.play(e);
    if t.turn == me && !t.boxes.is_empty() && t.scores[me as usize] > b.scores[me as usize] {
        return 0;
    }
    let mut taken = 0;
    loop {
        let cap = t.free_edges().into_iter().find(|&x| t.captures(x) > 0);
        match cap {
            Some(x) => {
                let n = t.captures(x);
                t.play(x);
                taken += n;
            }
            None => break,
        }
    }
    taken
}

pub fn choose(b: &Board, level: Level, rng: &mut Rng) -> Edge {
    let free = b.free_edges();
    let caps: Vec<Edge> = free.iter().cloned().filter(|e| b.captures(*e) > 0).collect();
    let safe: Vec<Edge> = free.iter().cloned().filter(|e| !b.gives_box(*e) && b.captures(*e) == 0).collect();
    match level {
        Level::Easy => {
            if !caps.is_empty() && rng.f() < 0.7 {
                return caps[rng.below(caps.len())];
            }
            free[rng.below(free.len())]
        }
        Level::Medium => {
            if !caps.is_empty() {
                return caps[rng.below(caps.len())];
            }
            if !safe.is_empty() {
                return safe[rng.below(safe.len())];
            }
            *free.iter().min_by_key(|e| sacrifice_cost(b, **e)).unwrap()
        }
        Level::Hard => {
            if free.len() <= 16 {
                if let Some(e) = solve(b) {
                    return e;
                }
            }
            if !caps.is_empty() {
                return caps[rng.below(caps.len())];
            }
            if !safe.is_empty() {
                return safe[rng.below(safe.len())];
            }
            *free.iter().min_by_key(|e| sacrifice_cost(b, **e)).unwrap()
        }
    }
}

/// Exact endgame search (net score for the player to move, extra turns on capture).
fn solve(b: &Board) -> Option<Edge> {
    let edges = b.all_edges();
    if edges.len() > 128 {
        return None;
    }
    let idx: HashMap<Edge, usize> = edges.iter().cloned().enumerate().map(|(i, e)| (e, i)).collect();
    let mut sides = vec![];
    for r in 0..b.rows {
        for c in 0..b.cols {
            if b.box_owner(r, c).is_none() {
                let m = [Edge::H(r, c), Edge::H(r + 1, c), Edge::V(r, c), Edge::V(r, c + 1)].iter().fold(0u128, |m, e| m | (1u128 << idx[e]));
                sides.push(m);
            }
        }
    }
    let mut mask = 0u128;
    for (i, e) in edges.iter().enumerate() {
        if b.owner(*e).is_some() {
            mask |= 1 << i;
        }
    }
    let mut memo: HashMap<u128, i32> = HashMap::new();
    fn val(mask: u128, n: usize, sides: &[u128], memo: &mut HashMap<u128, i32>) -> i32 {
        if let Some(v) = memo.get(&mask) {
            return *v;
        }
        let mut best = i32::MIN;
        let mut any = false;
        for i in 0..n {
            if mask >> i & 1 == 1 {
                continue;
            }
            any = true;
            let nm = mask | (1 << i);
            let done = sides.iter().filter(|&&s| s >> i & 1 == 1 && nm & s == s).count() as i32;
            let v = if done > 0 { done + val(nm, n, sides, memo) } else { -val(nm, n, sides, memo) };
            best = best.max(v);
        }
        let r = if any { best } else { 0 };
        memo.insert(mask, r);
        r
    }
    let mut best: Option<(i32, Edge)> = None;
    for (i, e) in edges.iter().enumerate() {
        if mask >> i & 1 == 1 {
            continue;
        }
        let nm = mask | (1 << i);
        let done = sides.iter().filter(|&&s| s >> i & 1 == 1 && nm & s == s).count() as i32;
        let v = if done > 0 { done + val(nm, edges.len(), &sides, &mut memo) } else { -val(nm, edges.len(), &sides, &mut memo) };
        if best.is_none_or(|(bv, _)| v > bv) {
            best = Some((v, *e));
        }
    }
    best.map(|(_, e)| e)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capture_gives_extra_turn() {
        let mut b = Board::new(1, 1);
        b.play(Edge::H(0, 0));
        b.play(Edge::H(1, 0));
        b.play(Edge::V(0, 0));
        assert_eq!(b.turn, 1);
        let d = b.play(Edge::V(0, 1)).unwrap();
        assert_eq!(d.len(), 1);
        assert_eq!(b.turn, 1);
        assert!(b.is_over());
        b.undo();
        assert_eq!(b.scores, [0, 0]);
    }
    #[test]
    fn ai_plays_full_games() {
        for lv in [Level::Easy, Level::Medium, Level::Hard] {
            let mut b = Board::new(3, 3);
            let mut rng = Rng(0x9E3779B97F4A7C15);
            let mut n = 0;
            while !b.is_over() {
                let e = choose(&b, lv, &mut rng);
                assert!(b.play(e).is_some());
                n += 1;
                assert!(n < 100);
            }
            assert_eq!(b.scores[0] + b.scores[1], 9);
        }
    }
    #[test]
    fn undo_restores_everything() {
        let mut b = Board::new(2, 2);
        let mut rng = Rng(42);
        let snapshot = (b.scores, b.turn, b.free_edges().len());
        for _ in 0..6 {
            let e = choose(&b, Level::Medium, &mut rng);
            b.play(e);
        }
        while b.undo().is_some() {}
        assert_eq!((b.scores, b.turn, b.free_edges().len()), snapshot);
        assert!(b.boxes.iter().all(|x| x.is_none()));
    }

    #[test]
    fn playing_a_taken_edge_is_rejected() {
        let mut b = Board::new(2, 2);
        assert!(b.play(Edge::H(0, 0)).is_some());
        assert!(b.play(Edge::H(0, 0)).is_none());
    }

    #[test]
    fn every_ai_move_is_legal_on_every_board_size() {
        for n in 2..=6 {
            for lv in [Level::Easy, Level::Medium, Level::Hard] {
                let mut b = Board::new(n, n);
                let mut rng = Rng(7 + n as u64);
                let mut moves = 0;
                while !b.is_over() {
                    let e = choose(&b, lv, &mut rng);
                    assert!(b.owner(e).is_none(), "AI chose a taken edge");
                    b.play(e);
                    moves += 1;
                }
                assert_eq!(moves, 2 * n * (n + 1));
                assert_eq!(b.scores[0] + b.scores[1], (n * n) as u32);
            }
        }
    }

    #[test]
    fn ai_always_takes_a_free_box_when_hard_and_nearly_done() {
        // three sides of the only box are drawn: the capturing move must be chosen
        let mut b = Board::new(1, 1);
        b.play(Edge::H(0, 0));
        b.play(Edge::H(1, 0));
        b.play(Edge::V(0, 0));
        let mut rng = Rng(1);
        for lv in [Level::Medium, Level::Hard] {
            assert_eq!(choose(&b, lv, &mut rng), Edge::V(0, 1));
        }
    }

    #[test]
    fn hard_beats_easy_mostly() {
        let mut wins = 0;
        for s in 0..8u64 {
            let mut b = Board::new(3, 3);
            let mut rng = Rng(0x1234567 + s * 7919);
            while !b.is_over() {
                let lv = if b.turn == 0 { Level::Hard } else { Level::Easy };
                let e = choose(&b, lv, &mut rng);
                b.play(e);
            }
            if b.scores[0] > b.scores[1] {
                wins += 1;
            }
        }
        assert!(wins >= 6, "hard won {wins}/8");
    }
}
