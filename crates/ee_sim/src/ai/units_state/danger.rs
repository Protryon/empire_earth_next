//! The danger layers and routes over the cells, in deterministic order.
//! The route's open list pops its distinct (cost, cell) pairs in ascending order whatever the heap, so a
//! `MinQueue` (crate::order) pops them as `std::pop_heap` with `std::greater` did.

use super::{DangerMark, Layer, Remembered, Trade, UnitsState, DANGER_CELL, INFLUENCE_SPREAD, LOST_MS, MAX_TRADES};
use crate::units::uu_tiles::Tile;

impl UnitsState {
    /// `EECPUnitsTrade` credits only a victim on the map.
    pub(in crate::ai) fn trade(&mut self, tile: Option<Tile>, Trade { lost, dealt }: Trade, now: i32) {
        let Some([x, y]) = tile else { return };
        if self.danger_w <= 0 || (lost <= 0 && dealt <= 0) {
            return;
        }
        let cx = x / DANGER_CELL;
        let cy = y / DANGER_CELL;
        if cx < 0 || cy < 0 || cx >= self.danger_w || cy >= self.danger_h {
            return;
        }
        let key = (now / 60000, cy * self.danger_w + cx);
        if !self.trades.contains_key(&key) && self.trades.len() >= MAX_TRADES {
            self.trades.pop_first(); // the oldest minute goes first
        }
        let total = self.trades.entry(key).or_default();
        total.lost = total.lost.wrapping_add(lost);
        total.dealt = total.dealt.wrapping_add(dealt);
    }

    /// The layer's vector.
    pub fn layer(&self, layer: Layer) -> &Vec<i32> {
        match layer {
            Layer::Threat => &self.threat,
            Layer::Lost => &self.lost,
            Layer::Influence => &self.influence,
        }
    }

    /// `EECPUnitsLayerAt`.
    pub fn layer_at(&self, layer: Layer, x: i32, y: i32) -> i32 {
        let v = self.layer(layer);
        if x < 0 || y < 0 || v.is_empty() {
            return 0;
        }
        let cx = x / DANGER_CELL;
        let cy = y / DANGER_CELL;
        if cx >= self.danger_w || cy >= self.danger_h {
            return 0;
        }
        v[(cy * self.danger_w + cx) as usize]
    }

    /// `EECPUnitsDangerAdd`: `value` added to every cell whose centre is within `range` tiles of (x, y).
    pub fn danger_add(&mut self, x: i32, y: i32, range: i32, value: i32) {
        let c = DANGER_CELL;
        let (x0, x1, y0, y1) = ((x - range) / c, (x + range) / c, (y - range) / c, (y + range) / c);
        let mut cy = if y0 < 0 { 0 } else { y0 };
        while cy <= y1 && cy < self.danger_h {
            let mut cx = if x0 < 0 { 0 } else { x0 };
            while cx <= x1 && cx < self.danger_w {
                let dx = cx * c + c / 2 - x;
                let dy = cy * c + c / 2 - y;
                let r = range + c / 2;
                if dx * dx + dy * dy <= r * r {
                    let v = &mut self.threat[(cy * self.danger_w + cx) as usize];
                    *v = if *v + value > 30000 { 30000 } else { *v + value };
                }
                cx += 1;
            }
            cy += 1;
        }
    }

    /// `EECPUnitsInfluenceAdd`.
    pub fn influence_add(&mut self, x: i32, y: i32, value: i32) {
        let cx0 = x / DANGER_CELL;
        let cy0 = y / DANGER_CELL;
        let r = INFLUENCE_SPREAD;
        for cy in cy0 - r..=cy0 + r {
            for cx in cx0 - r..=cx0 + r {
                if cx < 0 || cy < 0 || cx >= self.danger_w || cy >= self.danger_h {
                    continue;
                }
                let dx = if cx > cx0 { cx - cx0 } else { cx0 - cx };
                let dy = if cy > cy0 { cy - cy0 } else { cy0 - cy };
                let d = if dx > dy { dx } else { dy };
                let v = value as i64 * (r + 1 - d) as i64 / (r + 1) as i64;
                let at = (cy * self.danger_w + cx) as usize;
                let sum = self.influence[at] as i64 + v;
                self.influence[at] = if sum > 1_000_000_000 {
                    1_000_000_000
                } else if sum < -1_000_000_000 {
                    -1_000_000_000
                } else {
                    sum as i32
                };
            }
        }
    }

    /// `EECPUnitsDangerBuild`'s start: the layers sized for the map and the threat cleared.
    pub fn danger_begin(&mut self, map_w: i32, map_h: i32) {
        self.danger_w = (map_w + DANGER_CELL - 1) / DANGER_CELL;
        self.danger_h = (map_h + DANGER_CELL - 1) / DANGER_CELL;
        self.threat.clear();
        self.threat.resize((self.danger_w * self.danger_h) as usize, 0);
    }

    /// A remembered enemy's threat (`attack`: its owner's class upgrade's attack, `range` its floored range).
    pub fn danger_remembered(&mut self, r: &Remembered, attack: i32, range: i32, now: i32) {
        if attack <= 0 {
            return;
        }
        let range = range + if r.building != 0 { 2 } else { 1 };
        let age = now - r.seen;
        let mut value = attack;
        if r.building == 0 && age > 0 {
            // a soldier seen a while ago counts less (none after memory_ms)
            let ms = self.memory_ms;
            value = attack * (ms - if age < ms { age } else { ms }) / if ms > 0 { ms } else { 1 };
        }
        if value > 0 {
            self.danger_add(r.x, r.y, if range < 2 { 2 } else { range }, value);
        }
    }

    /// The hurt spots and the marks into the threat layer (the old ones go), then the lost layer.
    pub fn danger_spots_and_lost(&mut self, now: i32) {
        let mut k = 0;
        while k < self.hurt.len() {
            if now - self.hurt[k].1 > 120_000 {
                self.hurt.remove(k);
                continue;
            }
            let (place, _) = self.hurt[k];
            self.danger_add(place % 65536, place / 65536, 6, 5);
            k += 1;
        }
        let mut k = 0;
        while k < self.marks.len() {
            if now >= self.marks[k].until {
                self.marks.remove(k);
                continue;
            }
            let m = self.marks[k];
            self.danger_add(m.x, m.y, m.r, m.value);
            k += 1;
        }
        // the lost layer: where own units lost more hit points than they dealt in the last LOST_MS, the difference
        // over 10 on the cell and half of it on the cells round it (Age of AI's DANGER_LOST, cover.c)
        let n = (self.danger_w * self.danger_h) as usize;
        self.lost.clear();
        self.lost.resize(n, 0);
        let minute = now / 60000 - LOST_MS / 60000;
        while let Some((&(m, _), _)) = self.trades.first_key_value() {
            if m >= minute {
                break;
            }
            self.trades.pop_first();
        }
        for (&(_, c), &Trade { lost, dealt }) in &self.trades {
            let net = lost.wrapping_sub(dealt);
            if net <= 0 || c < 0 || c >= self.danger_w * self.danger_h {
                continue;
            }
            let v = net / 10;
            let v = if v > 30000 { 30000 } else { v };
            let cx = c % self.danger_w;
            let cy = c / self.danger_w;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let nx = cx + dx;
                    let ny = cy + dy;
                    if nx < 0 || ny < 0 || nx >= self.danger_w || ny >= self.danger_h {
                        continue;
                    }
                    let cell = &mut self.lost[(ny * self.danger_w + nx) as usize];
                    let add = if dx == 0 && dy == 0 { v } else { v / 2 };
                    *cell = if *cell + add > 30000 { 30000 } else { *cell + add };
                }
            }
        }
        self.influence.clear();
        self.influence.resize(n, 0);
    }

    /// A remembered enemy's weight on the influence layer (`attack` as in `danger_remembered`).
    pub fn influence_remembered(&mut self, r: &Remembered, attack: i32, now: i32) {
        if attack <= 0 {
            return;
        }
        let age = now - r.seen;
        let mut v = r.hp.wrapping_mul(attack);
        if r.building == 0 && age > 0 {
            let ms = self.memory_ms;
            v = (v as i64 * (ms - if age < ms { age } else { ms }) as i64 / if ms > 0 { ms } else { 1 } as i64) as i32;
        }
        if v > 0 {
            self.influence_add(r.x, r.y, -v);
        }
    }

    /// `ai.mark`'s add (the mark is kept; at once in the threat layer when there is one).
    pub fn mark(&mut self, m: DangerMark) {
        self.marks.push(m);
        if self.danger_w > 0 {
            self.danger_add(m.x, m.y, m.r, m.value);
        }
    }

    /// A missing layer has no budget cost. Valid scans mark usage even
    /// when the subsequent Lua charge fails.
    pub(in crate::ai) fn scan_danger(&mut self, layer: Layer, [x1, y1, x2, y2]: [i32; 4]) -> Option<(i32, i32, i32)> {
        if self.danger_w <= 0 || self.layer(layer).is_empty() {
            return None;
        }
        self.used = true;
        Some(self.danger_box(layer, x1, y1, x2, y2))
    }

    /// `ai.danger_box`: the highest and the summed value of the cells over the box (in tiles) and the cells read.
    pub fn danger_box(&self, layer: Layer, x1: i32, y1: i32, x2: i32, y2: i32) -> (i32, i32, i32) {
        let v = self.layer(layer);
        let (mut x1, mut y1, mut x2, mut y2) = (x1 / DANGER_CELL, y1 / DANGER_CELL, x2 / DANGER_CELL, y2 / DANGER_CELL);
        if x1 > x2 {
            std::mem::swap(&mut x1, &mut x2);
        }
        if y1 > y2 {
            std::mem::swap(&mut y1, &mut y2);
        }
        x1 = x1.max(0);
        y1 = y1.max(0);
        if x2 >= self.danger_w {
            x2 = self.danger_w - 1;
        }
        if y2 >= self.danger_h {
            y2 = self.danger_h - 1;
        }
        let (mut max, mut sum, mut cells) = (0_i32, 0_i32, 0_i32);
        for cy in y1..=y2 {
            for cx in x1..=x2 {
                let c = v[(cy * self.danger_w + cx) as usize];
                if c > max {
                    max = c;
                }
                sum = sum.wrapping_add(c);
                cells += 1;
            }
        }
        (max, sum, cells)
    }

    /// `EECPUnitsCellRoute`'s A* over the cells, from (x1, y1) to (x2, y2): 10 a straight step, 14 a diagonal, plus
    /// `avoid` x the threat and `avoid_lost` x the lost layer of the cell entered; `open(cx, cy)` whether a cell is
    /// on the start's area (the goal cell always is). The cells of the way end in `ids` (start to goal) -> the cells
    /// closed, or None: no way.
    #[allow(clippy::too_many_arguments)]
    pub fn cell_route(
        &mut self,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
        avoid: i32,
        avoid_lost: i32,
        mut cell_open: impl FnMut(i32, i32) -> bool,
    ) -> (bool, i32) {
        let mut expanded: i32 = 0;
        let w = self.danger_w;
        let h = self.danger_h;
        let n = w * h;
        let start = (y1 / DANGER_CELL) * w + x1 / DANGER_CELL;
        let goal = (y2 / DANGER_CELL) * w + x2 / DANGER_CELL;
        if start < 0 || start >= n || goal < 0 || goal >= n {
            return (false, 0);
        }
        if self.lost.len() as i32 != n {
            self.lost.clear();
            self.lost.resize(n as usize, 0);
        }
        self.g.clear();
        self.g.resize(n as usize, -1);
        self.from.clear();
        self.from.resize(n as usize, -1);
        self.open.clear();
        self.open.resize(n as usize, 0); // 2 closed, 3 blocked
        let mut heap: crate::order::MinQueue<(i32, i32)> = crate::order::MinQueue::new();
        self.g[start as usize] = 0;
        let gx = goal % w;
        let gy = goal / w;
        heap.push((0, start));
        const STEP: [[i32; 3]; 8] =
            [[1, 0, 10], [-1, 0, 10], [0, 1, 10], [0, -1, 10], [1, 1, 14], [1, -1, 14], [-1, 1, 14], [-1, -1, 14]];
        let mut found = false;
        while let Some((_, c)) = heap.pop() {
            if self.open[c as usize] == 2 {
                continue;
            }
            self.open[c as usize] = 2;
            expanded += 1;
            if c == goal {
                found = true;
                break;
            }
            let cx = c % w;
            let cy = c / w;
            for s in &STEP {
                let nx = cx + s[0];
                let ny = cy + s[1];
                if nx < 0 || ny < 0 || nx >= w || ny >= h {
                    continue;
                }
                let d = ny * w + nx;
                if self.open[d as usize] >= 2 {
                    continue;
                }
                if d != goal && !cell_open(nx, ny) {
                    self.open[d as usize] = 3;
                    continue;
                }
                let g = self.g[c as usize]
                    .wrapping_add(s[2])
                    .wrapping_add(avoid.wrapping_mul(self.threat_or_zero(d)))
                    .wrapping_add(avoid_lost.wrapping_mul(self.lost[d as usize]));
                if self.g[d as usize] >= 0 && self.g[d as usize] <= g {
                    continue;
                }
                self.g[d as usize] = g;
                self.from[d as usize] = c;
                let dx = if nx > gx { nx - gx } else { gx - nx };
                let dy = if ny > gy { ny - gy } else { gy - ny };
                let hh = 10 * if dx > dy { dx } else { dy } + 4 * if dx < dy { dx } else { dy };
                heap.push((g + hh, d));
            }
        }
        if !found {
            return (false, expanded);
        }
        self.ids.clear();
        let mut c = goal;
        while c >= 0 {
            self.ids.push(c);
            c = self.from[c as usize];
        }
        self.ids.reverse();
        (true, expanded)
    }

    // the C++ indexed mThreat[d] directly: the layer always has the cells when the route runs (DangerBuild before)
    fn threat_or_zero(&self, d: i32) -> i32 {
        self.threat.get(d as usize).copied().unwrap_or(0)
    }

    /// `ai.route`'s waypoints from `ids` (the cells of the way): where the direction changes, at most 15 (every
    /// second corner goes), into `ids2`.
    pub fn route_corners(&mut self) -> (i32, [i32; 15], usize) {
        self.ids2.clear();
        let mut k = 1;
        while k + 1 < self.ids.len() {
            let (a, b, c) = (self.ids[k - 1], self.ids[k], self.ids[k + 1]);
            if b - a != c - b {
                self.ids2.push(b);
            }
            k += 1;
        }
        let mut cells = [0; 15];
        while self.ids2.len() > cells.len() {
            let mut k = 1;
            while k < self.ids2.len() {
                self.ids2.remove(k);
                k += 1;
            }
        }
        let count = self.ids2.len();
        cells[..count].copy_from_slice(&self.ids2);
        (self.danger_w, cells, count)
    }
}
