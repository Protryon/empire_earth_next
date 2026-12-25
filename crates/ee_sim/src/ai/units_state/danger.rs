//! The danger layers and routes over the cells, in deterministic order.
//! The route's open list pops its distinct (cost, cell) pairs in ascending order whatever the heap, so a
//! `MinQueue` (crate::order) pops them as `std::pop_heap` with `std::greater` did.

use super::{
    DangerMark, EnemyAttack, Layer, Remembered, RouteCosts, Trade, UnitsState, DANGER_CELL, INFLUENCE_SPREAD, LOST_MS,
    MAX_TRADES,
};
use crate::units::uu_tiles::{wrapping_distance_squared, Tile, TileRect};

/// Cell dimensions shared by the layers. Borrow each destination separately
/// so the ordered enemy memory can stay in place throughout a scan.
#[derive(Clone, Copy)]
struct Grid {
    width: i32,
    height: i32,
}

impl Grid {
    /// `EECPUnitsDangerAdd` includes cells whose centres are within half
    /// a cell of the radius. Lua can supply coordinates outside the map.
    fn danger_add(self, threat: &mut [i32], tile: Tile, range: i32, value: i32) {
        let c = DANGER_CELL;
        let [x0, y0] = tile.map(|p| (p.wrapping_sub(range) / c).max(0));
        let [x1, y1] = tile.map(|p| p.wrapping_add(range) / c);
        let radius = range.wrapping_add(c / 2);
        let limit = radius.wrapping_mul(radius);
        for cy in y0..=y1.min(self.height - 1) {
            for cx in x0..=x1.min(self.width - 1) {
                let center = [cx * c + c / 2, cy * c + c / 2];
                if wrapping_distance_squared(center, tile) <= limit {
                    let v = &mut threat[(cy * self.width + cx) as usize];
                    *v = v.wrapping_add(value).min(30_000);
                }
            }
        }
    }

    /// `EECPUnitsInfluenceAdd`.
    fn influence_add(self, influence: &mut [i32], [x, y]: Tile, value: i32) {
        let cx0 = x / DANGER_CELL;
        let cy0 = y / DANGER_CELL;
        let r = INFLUENCE_SPREAD;
        for cy in cy0 - r..=cy0 + r {
            for cx in cx0 - r..=cx0 + r {
                if cx < 0 || cy < 0 || cx >= self.width || cy >= self.height {
                    continue;
                }
                let d = (cx - cx0).abs().max((cy - cy0).abs());
                let v = i64::from(value) * i64::from(r + 1 - d) / i64::from(r + 1);
                let cell = &mut influence[(cy * self.width + cx) as usize];
                *cell = (i64::from(*cell) + v).clamp(-1_000_000_000, 1_000_000_000) as i32;
            }
        }
    }
}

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

    /// Values in row order, or an empty slice before the first scan.
    pub fn layer(&self, layer: Layer) -> &[i32] {
        match layer {
            Layer::Threat => &self.threat,
            Layer::Lost => &self.lost,
            Layer::Influence => &self.influence,
        }
    }

    /// `EECPUnitsLayerAt`.
    pub fn layer_at(&self, layer: Layer, [x, y]: Tile) -> i32 {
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

    fn grid(&self) -> Grid {
        Grid { width: self.danger_w, height: self.danger_h }
    }

    pub fn danger_add(&mut self, tile: Tile, range: i32, value: i32) {
        self.grid().danger_add(&mut self.threat, tile, range, value);
    }

    /// `EECPUnitsDangerBuild`'s start: the layers sized for the map and the threat cleared.
    pub fn danger_begin(&mut self, map_w: i32, map_h: i32) {
        self.danger_w = (map_w + DANGER_CELL - 1) / DANGER_CELL;
        self.danger_h = (map_h + DANGER_CELL - 1) / DANGER_CELL;
        self.threat.clear();
        self.threat.resize((self.danger_w * self.danger_h) as usize, 0);
    }

    /// Influence saturates at each step, so apply friendly units first and
    /// enemies in memory order. Threats from units precede all hurt spots and
    /// marks. Each enemy's upgrade is read only once for both layers.
    pub(in crate::ai) fn danger_units(
        &mut self,
        now: i32,
        friendly: impl IntoIterator<Item = (Tile, i32)>,
        mut upgrade: impl FnMut(&Remembered) -> Option<EnemyAttack>,
    ) {
        let grid = self.grid();
        self.influence.clear();
        self.influence.resize(self.threat.len(), 0);
        for (tile, strength) in friendly {
            grid.influence_add(&mut self.influence, tile, strength);
        }
        for r in self.memory.values() {
            let Some(EnemyAttack { attack, range }) = upgrade(r) else { continue };
            if attack <= 0 {
                continue;
            }
            let tile = [r.x, r.y];
            let age = now.wrapping_sub(r.seen);
            let mut threat = attack;
            let mut influence = r.hp.wrapping_mul(attack);
            if r.building == 0 && age > 0 {
                let left = self.memory_ms - age.min(self.memory_ms);
                let duration = self.memory_ms.max(1);
                // Threat multiplies in a signed word. Influence widens after
                // hit points times attack, before applying the age factor.
                threat = attack.wrapping_mul(left) / duration;
                influence = (i64::from(influence) * i64::from(left) / i64::from(duration)) as i32;
            }
            if threat > 0 {
                let reach = range.wrapping_add(if r.building != 0 { 2 } else { 1 });
                grid.danger_add(&mut self.threat, tile, reach.max(2), threat);
            }
            if influence > 0 {
                grid.influence_add(&mut self.influence, tile, -influence);
            }
        }
    }

    /// The hurt spots and the marks into the threat layer (the old ones go), then the lost layer.
    pub fn danger_spots_and_lost(&mut self, now: i32) {
        let mut k = 0;
        while k < self.hurt.len() {
            if now.wrapping_sub(self.hurt[k].1) > 120_000 {
                self.hurt.remove(k);
                continue;
            }
            let (place, _) = self.hurt[k];
            self.danger_add([place % 65536, place / 65536], 6, 5);
            k += 1;
        }
        let mut k = 0;
        while k < self.marks.len() {
            if now >= self.marks[k].until {
                self.marks.remove(k);
                continue;
            }
            let m = self.marks[k];
            self.danger_add(m.tile, m.radius, m.value);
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
    }

    /// `ai.mark`'s add (the mark is kept; at once in the threat layer when there is one).
    pub fn mark(&mut self, m: DangerMark) {
        self.marks.push(m);
        if self.danger_w > 0 {
            self.danger_add(m.tile, m.radius, m.value);
        }
    }

    /// A missing layer has no budget cost. Valid scans mark usage even
    /// when the subsequent Lua charge fails.
    pub(in crate::ai) fn scan_danger(&mut self, layer: Layer, bounds: TileRect) -> Option<(i32, i32, i32)> {
        if self.danger_w <= 0 || self.layer(layer).is_empty() {
            return None;
        }
        self.used = true;
        Some(self.danger_box(layer, bounds))
    }

    /// `ai.danger_box`: the highest and the summed value of the cells over the box (in tiles) and the cells read.
    pub fn danger_box(&self, layer: Layer, bounds: TileRect) -> (i32, i32, i32) {
        let v = self.layer(layer);
        // Lua accepts the corners in either order. Signed division rounds
        // towards zero, so even tile -1 can contribute the first cell.
        let span = |first: i32, last: i32, extent: i32| {
            let low = first.min(last) / DANGER_CELL;
            let high = first.max(last) / DANGER_CELL;
            low.max(0)..=high.min(extent - 1)
        };
        let (mut max, mut sum, mut cells) = (0_i32, 0_i32, 0_i32);
        for cy in span(bounds.top, bounds.bottom, self.danger_h) {
            for cx in span(bounds.left, bounds.right, self.danger_w) {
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

    /// A* over the danger cells. Straight steps cost 10 and diagonals
    /// cost 14 before charging for the destination cell's danger. The goal
    /// is always open. Lua pays for all expanded cells even on failure.
    pub(in crate::ai) fn cell_route(
        &mut self,
        [x1, y1]: Tile,
        [x2, y2]: Tile,
        costs: RouteCosts,
        mut cell_open: impl FnMut(i32, i32) -> bool,
    ) -> (Option<i32>, i32) {
        let mut expanded: i32 = 0;
        let w = self.danger_w;
        let h = self.danger_h;
        let n = w * h;
        let start = (y1 / DANGER_CELL) * w + x1 / DANGER_CELL;
        let goal = (y2 / DANGER_CELL) * w + x2 / DANGER_CELL;
        if start < 0 || start >= n || goal < 0 || goal >= n {
            return (None, 0);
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
                    .wrapping_add(costs.threat.wrapping_mul(self.threat_or_zero(d)))
                    .wrapping_add(costs.lost.wrapping_mul(self.lost[d as usize]));
                if self.g[d as usize] >= 0 && self.g[d as usize] <= g {
                    continue;
                }
                self.g[d as usize] = g;
                self.from[d as usize] = c;
                let dx = if nx > gx { nx - gx } else { gx - nx };
                let dy = if ny > gy { ny - gy } else { gy - ny };
                let hh = 10 * if dx > dy { dx } else { dy } + 4 * if dx < dy { dx } else { dy };
                heap.push((g.wrapping_add(hh), d));
            }
        }
        if !found {
            return (None, expanded);
        }
        self.ids.clear();
        let mut c = goal;
        while c >= 0 {
            self.ids.push(c);
            c = self.from[c as usize];
        }
        self.ids.reverse();
        (Some(self.g[goal as usize]), expanded)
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
