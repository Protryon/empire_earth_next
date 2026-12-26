//! The next engine's per-player state (`EECPNextState`, EECPNext.cpp before; lane A, round 3): the epoch and income
//! bookkeeping, the scouting memory (the enemies' armies, towns, gather spots and towers), the gather safety's
//! threat memory, the events since the last step, the strategy's Lua state and its script, and the last step's order
//! results. The computer player owns the record and detaches it before closing the interpreter.
//!
//! This module holds what is pure over the record (the tested logic); `next_game` reads the world into it.

#![allow(clippy::needless_range_loop)] // the C++'s loops over parallel arrays

use crate::ai::lua_host::LuaHost;
use crate::ai::next_save::{EeAiNextSpot, NextSave, OrderResult, StrategyEvent, PLAYERS, RESOURCES, RING};
use crate::ai::reflex_times::ReflexTimes;
use crate::ids::PlayerId;
use crate::units::uu_tiles::Tile;

/// `kNextThreatRange`: tiles: seen enemy soldiers this near a resource keep gatherers off it
pub const THREAT_RANGE: i32 = 9;
/// `kNextThreatMs`: ... remembered this long after they were last seen
pub const THREAT_MS: i32 = 20000;
/// `kNextTowerMargin`: tiles past a tower's range (the gatherers stand round the mine)
pub const TOWER_MARGIN: i32 = 3;
/// `kNextSpotRange`: gather spots this near are one spot
const SPOT_RANGE: i32 = 8;
const SPOTS_PER_PLAYER: i32 = 8;
const TOWERS_PER_PLAYER: i32 = 32;
/// `kNextTowerAvoid`: a gather spot this near a known tower is not a raid's (the view's citizen_x)
const TOWER_AVOID: i32 = 9;

/// `EECPNextBlocked*`
pub const BLOCKED_NONE: i32 = 0;
pub const BLOCKED_UNEXPLORED: i32 = 1;
pub const BLOCKED_ENEMY_NEAR: i32 = 2;
pub const BLOCKED_DANGER: i32 = 3;
pub const BLOCKED_AREA: i32 = 4;
pub const BLOCKED_TOWER: i32 = 5;

/// What an enemy unit is to the computer player's scan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeenKind {
    Soldier,
    Citizen,
    Boat,
    Tower,
    Building,
    Ship,
}

/// What the army remembers of an enemy's place (`EECPNextSpot`): a gather spot (unit 0), a tower, a threat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Spot {
    pub player: i32,
    pub x: i32,
    pub y: i32,
    pub time: i32,
    pub unit: i32,
}

/// An enemy unit the player sees now (`EECPNextSeen`; rebuilt each step, not saved).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    pub unit: i32,
    pub player: i32,
    pub x: i32,
    pub y: i32,
    pub kind: SeenKind,
    pub strength: i32,
    pub hit_points: i32,
    pub continent: u16,
}

impl Seen {
    /// Without its strength, hit points and land, as a saved game has it.
    fn at(kind: SeenKind, unit: i32, player: i32, [x, y]: [i32; 2]) -> Self {
        Self { unit, player, x, y, kind, strength: 0, hit_points: 0, continent: 0 }
    }
}

/// Capabilities attached to the selected AI id, independent of the loaded Lua module.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Capabilities {
    pub sees_all: bool,
    pub fills_garrison: bool,
}

/// A player owns its strategy. Saving and the site queries reach it through
/// a shared World borrow, so it is a cell. Resolve it again after any Lua
/// call: the script can replace the strategy. Never run or drop an
/// interpreter while editing its strategy. The box keeps moving a strategy cheap.
#[derive(Debug, Default)]
pub(crate) struct LiveNext(Box<std::cell::RefCell<NextState>>);

impl LiveNext {
    pub(super) fn apply<R>(&self, edit: impl FnOnce(&mut NextState) -> R) -> R {
        edit(&mut self.0.borrow_mut())
    }

    /// The player's slot number and strategy, made when missing. The caller
    /// can read the rest of the world while it edits the strategy.
    pub(super) fn for_player(world: &mut crate::World, me: super::CpHandle) -> (PlayerId, &Self, &crate::World) {
        let player = world.player_by_handle_mut(me.0).expect("registered player");
        let id = player.player_id();
        Self::ensure_in(&mut player.computer_mut().expect("computer player").objects);
        let world = &*world;
        (id, Self::existing_in(world, me).expect("strategy made above"), world)
    }

    pub(super) fn ensure_in(objects: &mut crate::cp::objects::EeCpObjects) -> &Self {
        objects.strategy.get_or_insert_with(Self::default)
    }

    pub(super) fn existing(objects: &crate::cp::objects::EeCpObjects) -> Option<&Self> {
        objects.strategy.as_ref()
    }

    /// A computer player's AI id (empty: none yet, or a human).
    pub(crate) fn ai_of(player: &crate::world::Player) -> Vec<u8> {
        let state = player.computer().and_then(|cp| Self::existing(&cp.objects));
        state.map(|state| state.apply(|s| s.ai.clone())).unwrap_or_default()
    }

    #[cfg(test)]
    pub(crate) fn give_ai(player: &mut crate::world::Player, ai: &[u8]) {
        Self::ensure_in(&mut player.computer_mut().expect("computer player").objects).apply(|s| s.ai = ai.to_vec());
    }

    pub(super) fn existing_in(world: &crate::World, me: super::CpHandle) -> Option<&Self> {
        let (_, objects) = crate::cp::Selection::select_in(me, world).expect("registered computer player");
        Self::existing(objects)
    }
}

/// Looking through a script's whole memory after each step took 4% of the simulation, and a valid script always passes.
pub(super) const MEMORY_CHECK_STEPS: i32 = 16;

/// The record (`EECPNextState`).
#[derive(Debug)]
pub struct NextState {
    pub epoch: i32,
    pub epoch_start: u32,
    pub income_total: [i32; RESOURCES],
    pub income_ring: [[i32; RESOURCES]; RING],
    pub income_steps: i32,
    pub seen_army: [i32; PLAYERS],
    pub seen_strength: [i32; PLAYERS],
    pub last_seen: [u32; PLAYERS],
    pub seen_town_x: [i32; PLAYERS],
    pub seen_town_y: [i32; PLAYERS],
    pub events: Vec<StrategyEvent>,
    pub spots: Vec<Spot>,
    pub towers: Vec<Spot>,
    pub seen_citizens: [i32; PLAYERS],
    pub army_x: [i32; PLAYERS],
    pub army_y: [i32; PLAYERS],
    pub seen: Vec<Seen>,
    pub threats: Vec<Spot>,
    pub threats_time: i32,
    pub home: Vec<i32>,
    pub forests: Vec<u16>,
    pub forests_x: i32,
    pub forests_y: i32,
    pub forests_time: u32,
    pub(crate) reflexes: ReflexTimes,
    /// the script's Lua state (`None` until the first step)
    pub lua: Option<LuaHost>,
    pub(crate) capabilities: Option<Capabilities>,
    pub ai: Vec<u8>,
    pub script: Vec<u8>,
    pub started: bool,
    pub failed: bool,
    pub restore: bool,
    pub restore_bytes: Vec<u8>,
    pub results: Vec<OrderResult>,
    pub errors: i32,
    /// TEST ONLY (EE_AI_SAVE_CHECK): a Lua state restored from the last save's bytes
    pub shadow: Option<LuaHost>,
}

impl Default for NextState {
    fn default() -> Self {
        NextState {
            epoch: -1,
            epoch_start: 0,
            income_total: [0; RESOURCES],
            income_ring: [[0; RESOURCES]; RING],
            income_steps: 0,
            seen_army: [0; PLAYERS],
            seen_strength: [0; PLAYERS],
            last_seen: [0; PLAYERS],
            seen_town_x: [-1; PLAYERS],
            seen_town_y: [-1; PLAYERS],
            events: Vec::new(),
            spots: Vec::new(),
            towers: Vec::new(),
            seen_citizens: [0; PLAYERS],
            army_x: [-1; PLAYERS],
            army_y: [-1; PLAYERS],
            seen: Vec::new(),
            threats: Vec::new(),
            threats_time: -1,
            home: Vec::new(),
            forests: Vec::new(),
            reflexes: ReflexTimes::default(),
            forests_x: -1,
            forests_y: -1,
            forests_time: 0,
            lua: None,
            capabilities: None,
            ai: Vec::new(),
            script: Vec::new(),
            started: false,
            failed: false,
            restore: false,
            restore_bytes: Vec::new(),
            results: Vec::new(),
            errors: 0,
            shadow: None,
        }
    }
}

/// A single visibility pass. Only the observations and the last known
/// positions survive it. The sums used to locate an army belong to this pass.
pub(super) struct EnemyScan<'a> {
    state: &'a mut NextState,
    now: i32,
    armies: [ArmyCenter; PLAYERS],
}

#[derive(Clone, Copy, Default)]
struct ArmyCenter {
    x_sum: i64,
    y_sum: i64,
    soldiers: i32,
}

impl EnemyScan<'_> {
    pub(super) fn observe(&mut self, seen: Seen) {
        let Some(army) = self.armies.get_mut(seen.player as usize) else { return };
        self.state.seen.push(seen);
        match seen.kind {
            SeenKind::Soldier => {
                army.x_sum += i64::from(seen.x);
                army.y_sum += i64::from(seen.y);
                army.soldiers += 1;
            }
            SeenKind::Citizen | SeenKind::Boat => self.state.note_gatherer(seen, self.now),
            SeenKind::Tower => self.state.note_tower(seen, self.now),
            SeenKind::Building | SeenKind::Ship => {}
        }
    }

    pub(super) fn finish(self, visible: impl FnMut(Tile) -> bool) {
        for (p, army) in self.armies.iter().enumerate() {
            if army.soldiers > 0 {
                self.state.army_x[p] = (army.x_sum / i64::from(army.soldiers)) as i32;
                self.state.army_y[p] = (army.y_sum / i64::from(army.soldiers)) as i32;
            }
        }
        self.state.forget_missing(self.now, visible);
    }
}

/// The squared distance (`EECPNextDistance2`: the differences in `long`, the squares in `long long`).
pub(super) fn distance_squared([x, y]: Tile, [x2, y2]: Tile) -> i64 {
    let dx = x.wrapping_sub(x2) as i64;
    let dy = y.wrapping_sub(y2) as i64;
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `EECPNextNear`
pub(super) fn near(from: Tile, to: Tile, range: i32) -> bool {
    distance_squared(from, to) <= (range as i64) * (range as i64)
}

/// The strategy view takes the floor of the nonnegative distance,
/// then stores it in a signed word even for an out-of-map coordinate.
pub fn isqrt(v: i64) -> i32 {
    v.max(0).isqrt() as i32
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum ScriptPlan {
    Missing,
    Failed,
    Ready,
    Open { script: Vec<u8>, seed: u64 },
}

impl NextState {
    /// Native saves can contain a controller choice without a strategy
    /// block or a legacy strategy with no explicit engine. A missing pair
    /// leaves the seat lazy, as it was before the first script turn.
    pub(crate) fn from_native(engine: Option<&[u8]>, strategy: Option<NextSave>) -> Option<Self> {
        if engine.is_none() && strategy.is_none() {
            return None;
        }
        let mut state = Self::default();
        if let Some(id) = engine {
            state.assign_ai(id);
        }
        if let Some(decoded) = strategy {
            state.from_save(decoded);
        }
        Some(state)
    }

    pub(super) fn assign_ai(&mut self, ai: &[u8]) {
        if self.ai != ai {
            self.capabilities = None;
            self.ai = ai.to_vec();
        }
    }

    /// Preparation and the first strategy step choose the same script. A
    /// restored script wins over an override, which wins over the manifest.
    pub(super) fn plan_script(
        &mut self,
        session: &super::Session,
        id: PlayerId,
        game_seed: u32,
        entries: &[crate::ai::manifest::Entry],
    ) -> ScriptPlan {
        if self.script.is_empty() {
            self.script = session.inputs().script_override(id);
            if self.script.is_empty() {
                if self.ai.is_empty() {
                    self.ai = entries.iter().find(|e| e.classic).map_or_else(|| b"none".to_vec(), |e| e.id.clone());
                }
                let end = self.ai.iter().position(|&c| c == 0).unwrap_or(self.ai.len());
                if let Some(index) = crate::ai::manifest::find_id(entries, &self.ai[..end]) {
                    self.script.clone_from(&entries[index].script);
                }
            }
            if self.script.is_empty() {
                return ScriptPlan::Missing;
            }
        }
        if self.failed {
            ScriptPlan::Failed
        } else if self.lua.is_some() {
            ScriptPlan::Ready
        } else {
            ScriptPlan::Open {
                script: self.bind_script(entries),
                seed: super::lua_value::seed(game_seed, id.raw().into()),
            }
        }
    }

    /// Capture the exact script bytes together with the permissions for this AI.
    /// Opening the VM must not keep a player record or require another lookup.
    fn bind_script(&mut self, entries: &[crate::ai::manifest::Entry]) -> Vec<u8> {
        self.capabilities = crate::ai::manifest::find_id(entries, &self.ai)
            .map(|i| Capabilities { sees_all: entries[i].sees_all, fills_garrison: entries[i].fills_garrison });
        self.script.clone()
    }

    /// `EECPNextIncome`'s body: a resource index 0..4 got `amount`
    pub fn income(&mut self, i: i32, amount: i32) {
        if (0..RESOURCES as i32).contains(&i) && amount > 0 {
            self.income_total[i as usize] = self.income_total[i as usize].wrapping_add(amount);
        }
    }

    /// `EECPNextEventAdd`'s body: merged with an event of the same kind and type, at most 256
    pub fn event_add(&mut self, event: StrategyEvent) {
        if let Some(e) = self.events.iter_mut().find(|e| e.same_subject(event)) {
            e.count = e.count.wrapping_add(event.count);
            return;
        }
        if self.events.len() < 256 {
            self.events.push(event);
        }
    }

    /// The epoch at this step: a change after the first sets the epoch start (`EECPNextUpdate`)
    pub fn note_epoch(&mut self, epoch: i32, now: u32) {
        if self.epoch != epoch {
            if self.epoch >= 0 {
                self.epoch_start = now;
            }
            self.epoch = epoch;
        }
    }

    /// The income ring after a step: the totals at this step's slot
    pub fn ring_step(&mut self) {
        let slot = (self.income_steps % RING as i32) as usize;
        self.income_ring[slot] = self.income_total;
        self.income_steps = self.income_steps.wrapping_add(1);
    }

    /// Whether the script's memory is looked through after this step (once [`Self::ring_step`] has counted it): the
    /// player's first step and every [`MEMORY_CHECK_STEPS`]th from there. The count is part of the simulation and of
    /// the save, so every machine looks at the same steps, and so does a loaded game.
    pub(super) fn memory_check_due(&self) -> bool {
        self.income_steps % MEMORY_CHECK_STEPS == 1
    }

    /// What came in over the last 60 steps, by resource (the view's income)
    pub fn income_last(&self, i: usize) -> i32 {
        let slot = (self.income_steps % RING as i32) as usize;
        self.income_total[i].wrapping_sub(self.income_ring[slot][i])
    }

    /// `EECPNextUpdateThreats`: the enemy soldiers in sight this step go into the memory (by unit id); the ones not
    /// seen for `THREAT_MS` are forgotten
    pub fn update_threats(&mut self, now: i32) {
        for k in 0..self.seen.len() {
            let s = self.seen[k];
            if s.kind != SeenKind::Soldier {
                continue;
            }
            let mut known = false;
            for t in self.threats.iter_mut() {
                if t.unit == s.unit {
                    t.x = s.x;
                    t.y = s.y;
                    t.time = now;
                    known = true;
                    break;
                }
            }
            if !known && self.threats.len() < 512 {
                self.threats.push(Spot { player: s.player, x: s.x, y: s.y, time: now, unit: s.unit });
            }
        }
        let mut t = self.threats.len();
        while t > 0 {
            t -= 1;
            if now.wrapping_sub(self.threats[t].time) > THREAT_MS {
                self.threats.remove(t);
            }
        }
        self.threats_time = now;
    }

    /// The first part of `EECPNextSiteThreat`: the remembered soldier nearest the tile within `THREAT_RANGE` (only
    /// the ones in sight at the last scan with `now_only`) -> its unit id (0: none)
    pub fn threat_near(&self, tile: Tile, now_only: bool) -> i32 {
        let mut unit = 0;
        let mut best = 0i64;
        for s in &self.threats {
            if now_only && s.time != self.threats_time {
                continue;
            }
            let d = distance_squared(tile, [s.x, s.y]);
            if d <= (THREAT_RANGE * THREAT_RANGE) as i64 && (unit == 0 || d < best) {
                unit = s.unit;
                best = d;
            }
        }
        unit
    }

    /// `EECPNextTowerAt`: the enemy tower (remembered, or an armed building in sight) whose range + half its size +
    /// `margin` tiles covers the tile -> its unit id, 0 none. `look(unit)` answers a unit's shooting range
    /// (`EECPNextShootRange`, 0: none or gone) and half its tile size (None: no such unit).
    pub fn tower_at(&self, tile: Tile, margin: i32, look: &mut dyn FnMut(i32) -> (i32, Option<i32>)) -> i32 {
        for s in &self.towers {
            let (mut range, half) = look(s.unit);
            let half = half.unwrap_or(1);
            if range == 0 {
                range = 6; // (gone from the world unseen: the memory keeps it, at a guard tower's reach)
            }
            let reach = range.wrapping_add(half).wrapping_add(margin);
            let center = [s.x.wrapping_add(half), s.y.wrapping_add(half)];
            if near(tile, center, reach) {
                return s.unit;
            }
        }
        for s in &self.seen {
            if s.kind != SeenKind::Building {
                continue;
            }
            let (range, half) = look(s.unit);
            if range == 0 {
                continue;
            }
            let half = half.unwrap_or(0);
            let reach = range.wrapping_add(half).wrapping_add(margin);
            let center = [s.x.wrapping_add(half), s.y.wrapping_add(half)];
            if near(tile, center, reach) {
                return s.unit;
            }
        }
        0
    }

    /// `EECPNextIsHome`: one of the start resources by the town
    pub fn is_home(&self, unit: i32) -> bool {
        crate::order::search(&self.home, &unit).is_ok()
    }

    /// `EECPNextUpdateHome`'s pick: the nearest of each resource within reach (`found[r]`: (distance, unit id)), as
    /// many as `WANTED`, the ids sorted
    pub fn set_home(&mut self, mut found: [Vec<(i64, i32)>; RESOURCES]) {
        const WANTED: [usize; RESOURCES] = [2, 0, 1, 2, 2];
        self.home.clear();
        for r in 0..RESOURCES {
            found[r].sort();
            for k in 0..found[r].len().min(WANTED[r]) {
                self.home.push(found[r][k].1);
            }
        }
        self.home.sort();
    }

    /// Rebuild the list of sightings and counts, keeping earlier locations
    /// for players whose army is now out of sight.
    pub(super) fn begin_scan(&mut self, now: i32) -> EnemyScan<'_> {
        self.seen.clear();
        self.seen_citizens = [0; PLAYERS];
        EnemyScan { state: self, now, armies: [ArmyCenter::default(); PLAYERS] }
    }

    /// A citizen or fishing boat seen: a gather spot (one within `SPOT_RANGE` is the same spot, its time renewed;
    /// at most `SPOTS_PER_PLAYER` a player, the oldest replaced)
    fn note_gatherer(&mut self, Seen { player: p, x, y, .. }: Seen, now: i32) {
        self.seen_citizens[p as usize] = self.seen_citizens[p as usize].wrapping_add(1);
        for s in self.spots.iter_mut() {
            if s.player == p && near([s.x, s.y], [x, y], SPOT_RANGE) {
                s.time = now;
                return;
            }
        }
        let mut count = 0;
        let mut oldest: Option<usize> = None;
        for (k, s) in self.spots.iter().enumerate() {
            if s.player == p {
                count += 1;
                if oldest.is_none_or(|o| s.time < self.spots[o].time) {
                    oldest = Some(k);
                }
            }
        }
        let spot = Spot { player: p, x, y, time: now, unit: 0 };
        if count < SPOTS_PER_PLAYER {
            self.spots.push(spot);
        } else if let Some(o) = oldest {
            self.spots[o] = spot;
        }
    }

    /// A tower seen: remembered (its time renewed), at most `TOWERS_PER_PLAYER` a player
    fn note_tower(&mut self, Seen { player: p, x, y, unit, .. }: Seen, now: i32) {
        let mut known = false;
        let mut count = 0;
        for t in self.towers.iter_mut() {
            if t.player == p {
                count += 1;
            }
            if t.unit == unit {
                t.time = now;
                known = true;
            }
        }
        if !known && count < TOWERS_PER_PLAYER {
            self.towers.push(Spot { player: p, x, y, time: now, unit });
        }
    }

    /// Forget missing towers immediately and gathering spots after one
    /// minute. Check both lists in reverse order, as in the original scan.
    fn forget_missing(&mut self, now: i32, mut visible: impl FnMut(Tile) -> bool) {
        let mut t = self.towers.len();
        while t > 0 {
            t -= 1;
            let s = self.towers[t];
            if s.time == now {
                continue;
            }
            if visible([s.x, s.y]) {
                self.towers.remove(t);
            }
        }
        let mut k = self.spots.len();
        while k > 0 {
            k -= 1;
            let s = self.spots[k];
            if now.wrapping_sub(s.time) < 60000 {
                continue;
            }
            if visible([s.x, s.y]) {
                self.spots.remove(k);
            }
        }
    }

    fn near_tower(&self, tile: Tile) -> bool {
        self.towers.iter().any(|t| near(tile, [t.x, t.y], TOWER_AVOID))
    }

    /// `EECPNextBestSpot`: the latest gather spot of a player with no known tower near (away from `not` when set)
    pub fn best_spot(&self, player: i32, not: Option<(i32, i32)>) -> Option<(i32, i32)> {
        let mut best: Option<usize> = None;
        for (k, s) in self.spots.iter().enumerate() {
            if s.player != player
                || self.near_tower([s.x, s.y])
                || not.is_some_and(|(nx, ny)| near([s.x, s.y], [nx, ny], 10))
            {
                continue;
            }
            if best.is_none_or(|b| s.time > self.spots[b].time) {
                best = Some(k);
            }
        }
        best.map(|b| (self.spots[b].x, self.spots[b].y))
    }

    /// The towers remembered of a player
    pub fn towers_of(&self, player: i32) -> i32 {
        self.towers.iter().filter(|t| t.player == player).count() as i32
    }

    /// TEST ONLY (EE_AI_RELOAD=1): keep only what a save holds of the script, as a load does: the next turn restores
    /// it in a new host. False when the memory cannot be saved.
    pub(super) fn park(&mut self, lua: &mut LuaHost) -> bool {
        self.restore = lua.save_memory(&mut self.restore_bytes);
        if !self.restore {
            self.restore_bytes.clear();
        }
        self.restore
    }

    /// The saved block's fields (`EECPNextEncodeState`; `memory` the Lua memory bytes)
    pub fn to_save(&self, memory: &[u8]) -> NextSave {
        let spots = |v: &[Spot]| {
            v.iter()
                .map(|s| EeAiNextSpot { player: s.player, x: s.x, y: s.y, time: s.time, unit: s.unit })
                .collect::<Vec<_>>()
        };
        let mut s = NextSave {
            epoch: self.epoch,
            epoch_start: self.epoch_start,
            income_steps: self.income_steps,
            events: self.events.clone(),
            script: self.script.clone(),
            started: self.started,
            failed: self.failed,
            results: self.results.clone(),
            memory: memory.to_vec(),
            spots: spots(&self.spots),
            towers: spots(&self.towers),
            threats: spots(&self.threats),
            threats_time: self.threats_time,
            home: self.home.clone(),
            buildings: self
                .seen
                .iter()
                .filter(|s| s.kind == SeenKind::Building)
                .map(|s| EeAiNextSpot { player: s.player, x: s.x, y: s.y, time: 0, unit: s.unit })
                .collect(),
            forests_town: [self.forests_x, self.forests_y],
            forests_time: self.forests_time,
            forests: self.forests.clone(),
            reflexes: [self.reflexes.militia, self.reflexes.naval],
            ..NextSave::default()
        };
        for i in 0..RESOURCES {
            s.income_total[i] = self.income_total[i];
        }
        for k in 0..RING {
            for i in 0..RESOURCES {
                s.income_ring[k][i] = self.income_ring[k][i];
            }
        }
        for p in 0..PLAYERS {
            s.seen_army[p] = self.seen_army[p];
            s.seen_strength[p] = self.seen_strength[p];
            s.last_seen[p] = self.last_seen[p];
            s.seen_town_x[p] = self.seen_town_x[p];
            s.seen_town_y[p] = self.seen_town_y[p];
            s.seen_citizens[p] = self.seen_citizens[p];
            s.army_x[p] = self.army_x[p];
            s.army_y[p] = self.army_y[p];
        }
        s
    }

    /// A decoded block into the record (`EECPNextDecodeState`; the Lua state goes, the memory waits in
    /// `restore_bytes` for the first step). Leaves the Lua state pointer to the caller (it frees it first).
    pub fn from_save(&mut self, v: NextSave) {
        let spots = |v: &[EeAiNextSpot]| {
            v.iter().map(|s| Spot { player: s.player, x: s.x, y: s.y, time: s.time, unit: s.unit }).collect::<Vec<_>>()
        };
        self.epoch = v.epoch;
        self.epoch_start = v.epoch_start;
        for i in 0..RESOURCES {
            self.income_total[i] = v.income_total[i];
        }
        for k in 0..RING {
            for i in 0..RESOURCES {
                self.income_ring[k][i] = v.income_ring[k][i];
            }
        }
        self.income_steps = v.income_steps;
        for p in 0..PLAYERS {
            self.seen_army[p] = v.seen_army[p];
            self.seen_strength[p] = v.seen_strength[p];
            self.last_seen[p] = v.last_seen[p];
            self.seen_town_x[p] = v.seen_town_x[p];
            self.seen_town_y[p] = v.seen_town_y[p];
            self.seen_citizens[p] = v.seen_citizens[p];
            self.army_x[p] = v.army_x[p];
            self.army_y[p] = v.army_y[p];
        }
        self.events = v.events;
        self.capabilities = None;
        self.script = v.script;
        self.started = v.started;
        self.failed = v.failed;
        self.results = v.results;
        self.spots = spots(&v.spots);
        self.towers = spots(&v.towers);
        self.threats = spots(&v.threats);
        self.threats_time = v.threats_time;
        self.home = v.home;
        self.seen = v.buildings.iter().map(|s| Seen::at(SeenKind::Building, s.unit, s.player, [s.x, s.y])).collect();
        [self.forests_x, self.forests_y] = v.forests_town;
        self.forests_time = v.forests_time;
        self.forests = v.forests;
        let [militia, naval] = v.reflexes;
        self.reflexes = ReflexTimes { militia, naval };
        self.restore = !v.memory.is_empty();
        self.restore_bytes = v.memory;
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum MicroVm {
    Wait,
    /// The script comes from the saved memory once the deadline is due. Until then only the deadline is kept.
    Schedule,
    Restore,
    Ready,
}

pub(super) fn micro_vm(state: &NextState, due: bool) -> MicroVm {
    if !state.started || state.failed {
        MicroVm::Wait
    } else if state.lua.is_some() {
        MicroVm::Ready
    } else if state.restore {
        // A saved deadline can precede this player's next strategy turn. Skipping it
        // permanently shifts periodic scans scheduled from the last micro callback.
        // So does a first deadline that nobody keeps.
        if due {
            MicroVm::Restore
        } else {
            MicroVm::Schedule
        }
    } else {
        MicroVm::Wait
    }
}

/// FNV-1a 32: the save line's hash of the memory bytes (`EECPNextHash`)
pub fn fnv32(bytes: &[u8]) -> u32 {
    let mut h = 2166136261u32;
    for &b in bytes {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::names::StrategyEventKind;

    #[test]
    fn native_strategy_defers_lua_and_preserves_legacy_engine_selection() {
        assert!(NextState::from_native(None, None).is_none());
        let disabled = NextState::from_native(Some(b"none"), None).unwrap();
        assert_eq!(disabled.ai, b"none");
        assert!(!disabled.restore && disabled.lua.is_none());
        let saved = NextSave {
            script: b"campaign".to_vec(),
            started: true,
            memory: vec![0, 1, 0, 255],
            epoch: 7,
            ..Default::default()
        };
        for id in [None, Some(b"boom".as_slice())] {
            let state = NextState::from_native(id, Some(saved.clone())).unwrap();
            assert_eq!(state.ai, id.unwrap_or_default());
            assert!(state.restore && state.lua.is_none());
            assert_eq!(state.to_save(&state.restore_bytes), saved);
        }
    }

    #[test]
    fn a_loaded_game_checks_the_memory_at_the_same_steps() {
        let due = |state: &mut NextState, steps: std::ops::RangeInclusive<i32>| -> Vec<i32> {
            steps.filter(|_| (state.ring_step(), state.memory_check_due()).1).collect()
        };
        let mut played = NextState::default();
        assert_eq!(due(&mut played, 1..=20), [1, 17]);
        let mut loaded = NextState::from_native(None, Some(played.to_save(&[]))).unwrap();
        assert_eq!(due(&mut played, 21..=70), [33, 49, 65]);
        assert_eq!(due(&mut loaded, 21..=70), [33, 49, 65]);
    }

    #[test]
    fn script_start_respects_saved_names_and_seat_overrides() {
        use crate::ai::{manifest::Entry, Inputs, Session};
        let session = Session::default();
        session.configure(Inputs { scripts: vec!["override".into(), String::new()], ..Default::default() });
        let entries = [Entry {
            id: b"default".to_vec(),
            classic: true,
            script: b"normal".to_vec(),
            sees_all: true,
            ..Default::default()
        }];
        let mut s = NextState::default();
        assert_eq!(
            s.plan_script(&session, PlayerId::new(2).unwrap(), 7, &entries),
            ScriptPlan::Open { script: b"normal".to_vec(), seed: 0x0000_0007_0000_0002 }
        );
        assert_eq!(s.ai, b"default");
        assert!(s.capabilities.unwrap().sees_all);
        s.assign_ai(b"default");
        assert!(s.capabilities.unwrap().sees_all);
        s.assign_ai(b"other");
        assert!(s.capabilities.is_none());
        assert_eq!(
            s.plan_script(&session, PlayerId::new(1).unwrap(), 0, &entries),
            ScriptPlan::Open { script: b"normal".to_vec(), seed: 1 }
        );
        s.script.clear();
        assert_eq!(
            s.plan_script(&session, PlayerId::new(1).unwrap(), u32::MAX, &entries),
            ScriptPlan::Open { script: b"override".to_vec(), seed: 0xffff_ffff_0000_0001 }
        );
        s.failed = true;
        assert_eq!(s.plan_script(&session, PlayerId::new(1).unwrap(), 7, &entries), ScriptPlan::Failed);
        s.script.clear();
        assert_eq!(s.plan_script(&session, PlayerId::new(2).unwrap(), 7, &entries), ScriptPlan::Missing);
    }

    #[test]
    fn restore_resolves_permissions_by_ai_id_before_lua_load() {
        use crate::ai::manifest::Entry;
        let mut state = NextState { ai: b"scout".to_vec(), script: b"override".to_vec(), ..Default::default() };
        let saved = state.to_save(b"memory");
        let entries = [
            Entry { id: b"override".to_vec(), fills_garrison: true, ..Default::default() },
            Entry { id: b"scout".to_vec(), sees_all: true, ..Default::default() },
        ];
        assert_eq!(state.bind_script(&entries), b"override");
        let expected = Some(Capabilities { sees_all: true, fills_garrison: false });
        assert_eq!(state.capabilities, expected);
        state.from_save(saved);
        assert_eq!(state.capabilities, None);
        assert_eq!(state.bind_script(&entries), b"override");
        assert_eq!(state.capabilities, expected);
        let module = state.bind_script(&entries[..1]);
        state.script.clear();
        assert_eq!(module, b"override");
        assert_eq!(state.capabilities, None);
    }

    #[test]
    fn saved_micro_can_resume_before_the_next_strategy_turn() {
        use crate::ai::units_state::micro_step;

        let mut state = NextState::default();
        assert_eq!(micro_vm(&state, true), MicroVm::Wait);
        let live = NextState { started: true, ..NextState::default() };
        state.from_save(live.to_save(b"memory"));
        // The game was saved before its first micro step had a deadline.
        assert_eq!(micro_step(-1, 1_000_125), Some((1_000_375, false)));
        assert_eq!(micro_vm(&state, false), MicroVm::Schedule);
        assert_eq!(micro_step(1_000_375, 1_000_125), None);
        let (deadline, due) = micro_step(1_000_375, 1_000_375).unwrap();
        assert_eq!(deadline, 1_000_625);
        assert_eq!(micro_vm(&state, due), MicroVm::Restore);
        state.failed = true;
        assert_eq!(micro_vm(&state, due), MicroVm::Wait);
        state.from_save(live.to_save(&[]));
        assert_eq!(micro_vm(&state, due), MicroVm::Wait);
    }

    #[test]
    fn tile_offsets_wrap_before_the_squares_widen() {
        assert_eq!(distance_squared([i32::MIN, 4], [i32::MAX, -1]), 26);
        assert_eq!(distance_squared([0, 0], [60_000, 80_000]), 10_000_000_000);
        assert!(near([0, 0], [60_000, 80_000], 100_000));
        assert!(!near([0, 0], [60_000, 80_000], 99_999));
        assert_eq!(distance_squared([i32::MIN; 2], [0; 2]), i64::MIN);
    }

    #[test]
    fn distance_roots_narrow_only_after_the_wide_calculation() {
        let edge = 1_i64 << 62;
        assert_eq!(isqrt(i64::MIN), 0);
        assert_eq!(isqrt(edge - 1), i32::MAX);
        assert_eq!(isqrt(edge), i32::MIN);
        assert_eq!(isqrt(i64::MAX), 3_037_000_499_u32 as i32);
        assert_eq!(isqrt(distance_squared([i32::MIN; 2], [0; 2])), 0);
    }

    #[test]
    fn roots_and_distances() {
        for v in [0i64, 1, 2, 3, 4, 15, 16, 17, 99, 100, 101, 1 << 40, (1 << 40) + 5] {
            let r = isqrt(v) as i64;
            assert!(r * r <= v && (r + 1) * (r + 1) > v, "{v}");
        }
        assert_eq!(isqrt(-5), 0);
        assert_eq!(distance_squared([1, 2], [4, 6]), 25);
        assert!(near([0, 0], [3, 4], 5) && !near([0, 0], [3, 5], 5));
    }

    #[test]
    fn live_events_merge_with_loaded_events_only_for_the_same_subject_and_kind() {
        use crate::ids::{ClassId, PlayerId};
        let player = PlayerId::new(3).unwrap();
        let class = ClassId::new(3);
        let mut s = NextState::default();
        s.event_add(StrategyEvent::from_record(StrategyEventKind::Tribute, 3, i32::MAX));
        s.event_add(StrategyEvent::from_record(StrategyEventKind::Tribute, 259, 4));
        s.event_add(StrategyEvent::help_request(player, 7));
        s.event_add(StrategyEvent::unit_lost(class));
        s.event_add(StrategyEvent::tribute(player, 1));
        assert_eq!(
            s.events,
            [
                StrategyEvent::tribute(player, i32::MIN),
                StrategyEvent::from_record(StrategyEventKind::Tribute, 259, 4),
                StrategyEvent::help_request(player, 7),
                StrategyEvent::unit_lost(class),
            ]
        );
    }

    #[test]
    fn events_merge_and_cap() {
        let mut s = NextState::default();
        use StrategyEventKind::*;
        let event = StrategyEvent::from_record;
        s.event_add(event(UnitLost, 7, 1));
        s.event_add(event(UnitLost, 7, 2));
        s.event_add(event(ProductionLost, 7, 1));
        assert_eq!(s.events, [event(UnitLost, 7, 3), event(ProductionLost, 7, 1)]);
        for k in 0..300 {
            s.event_add(event(AdvanceLost, k, 1));
        }
        assert_eq!(s.events.len(), 256);
    }

    #[test]
    fn epoch_and_income() {
        let mut s = NextState::default();
        s.note_epoch(0, 500);
        assert_eq!((s.epoch, s.epoch_start), (0, 0));
        s.note_epoch(1, 700);
        assert_eq!((s.epoch, s.epoch_start), (1, 700));
        s.income(0, 10);
        s.income(0, -3);
        s.income(5, 10);
        assert_eq!(s.income_total[0], 10);
        assert_eq!(s.income_last(0), 10);
        s.ring_step();
        s.income(0, 4);
        assert_eq!(s.income_last(0), 14); // the slot of step 1 is still 0
        for _ in 0..59 {
            s.ring_step();
        }
        assert_eq!(s.income_last(0), 4); // 60 steps back: the slot of the first step (10)
    }

    #[test]
    fn threats_are_remembered_and_forgotten() {
        let mut s = NextState::default();
        s.seen.push(Seen::at(SeenKind::Soldier, 5, 2, [10, 10]));
        s.seen.push(Seen::at(SeenKind::Citizen, 6, 2, [40, 40]));
        s.update_threats(1000);
        assert_eq!(s.threats, vec![Spot { player: 2, x: 10, y: 10, time: 1000, unit: 5 }]);
        assert_eq!(s.threat_near([12, 12], true), 5);
        assert_eq!(s.threat_near([30, 30], false), 0);
        s.seen.clear();
        s.update_threats(5000);
        assert_eq!(s.threat_near([12, 12], true), 0);
        assert_eq!(s.threat_near([12, 12], false), 5);
        s.update_threats(21001);
        assert!(s.threats.is_empty());
    }

    #[test]
    fn towers_reach() {
        let mut s = NextState::default();
        s.towers.push(Spot { player: 2, x: 20, y: 20, time: 0, unit: 9 });
        // range 5, half 1: reach 5 + 1 + 3 = 9 from (21, 21)
        let mut look = |u: i32| if u == 9 { (5, Some(1)) } else { (0, None) };
        assert_eq!(s.tower_at([30, 21], 3, &mut look), 9);
        assert_eq!(s.tower_at([31, 21], 3, &mut look), 0);
        // gone: the guard tower's 6, half 1
        let mut gone = |_: i32| (0, None);
        assert_eq!(s.tower_at([31, 21], 3, &mut gone), 9);
        s.towers.clear();
        s.seen.push(Seen::at(SeenKind::Building, 4, 0, [0, 0]));
        let mut armed = |u: i32| if u == 4 { (2, Some(2)) } else { (0, None) };
        // range 2, half 2: reach 7 from (2, 2)
        assert_eq!(s.tower_at([9, 2], 3, &mut armed), 4);
        assert_eq!(s.tower_at([10, 2], 3, &mut armed), 0);
    }

    #[test]
    fn spots_and_scan() {
        let mut s = NextState::default();
        s.note_gatherer(Seen::at(SeenKind::Citizen, 17, 2, [10, 10]), 100);
        s.note_gatherer(Seen::at(SeenKind::Boat, 29, 2, [14, 10]), 200); // the same spot
        assert_eq!(s.spots.len(), 1);
        assert_eq!(s.spots[0].time, 200);
        for k in 1..9 {
            s.note_gatherer(Seen::at(SeenKind::Citizen, k, 2, [10 + 20 * k, 10]), 300 + k);
        }
        assert_eq!(s.spots.len(), 8); // the oldest (time 200) replaced
        assert!(s.spots.iter().all(|p| p.time != 200));
        assert_eq!(s.seen_citizens[2], 10);
        s.note_tower(Seen::at(SeenKind::Tower, 77, 3, [5, 5]), 100);
        s.note_tower(Seen::at(SeenKind::Tower, 77, 3, [5, 5]), 150);
        assert_eq!(s.towers, vec![Spot { player: 3, x: 5, y: 5, time: 150, unit: 77 }]);
        let mut scan = s.begin_scan(70_000);
        scan.observe(Seen::at(SeenKind::Soldier, 78, 3, [11, 21]));
        scan.observe(Seen::at(SeenKind::Soldier, 79, 3, [19, 20]));
        scan.finish(|_| true);
        assert_eq!((s.army_x[3], s.army_y[3]), (15, 20));
        assert!(s.towers.is_empty()); // seen and gone
        assert!(s.spots.is_empty()); // a minute old and seen
        assert_eq!(s.best_spot(2, None), None);
    }

    #[test]
    fn a_scan_keeps_its_sightings_in_order_and_each_army_separate() {
        let mut state = NextState::default();
        let last = PLAYERS - 1;
        let soldier = Seen::at(SeenKind::Soldier, 4, last as i32, [i32::MAX, -9]);
        let boat = Seen::at(SeenKind::Boat, 6, 2, [5, 17]);
        let tower = Seen::at(SeenKind::Tower, 7, 2, [15, 19]);
        let others = Seen::at(SeenKind::Soldier, 9, 2, [8, 13]);
        let sightings = [soldier, boat, tower, others, Seen { unit: 5, y: -4, ..soldier }];
        let mut scan = state.begin_scan(21);
        scan.observe(Seen { player: -1, ..boat });
        for seen in sightings {
            scan.observe(seen);
        }
        scan.observe(Seen { player: PLAYERS as i32, ..tower });
        scan.finish(|_| panic!("every remembered tile was seen this turn"));
        assert_eq!(state.seen, sightings);
        assert_eq!((state.army_x[last], state.army_y[last]), (i32::MAX, -6));
        assert_eq!((state.army_x[2], state.army_y[2]), (8, 13));
        assert_eq!(state.seen_citizens[2], 1);
        assert_eq!(state.spots, [Spot { unit: 0, player: 2, x: 5, y: 17, time: 21 }]);
        assert_eq!(state.towers, [Spot { unit: 7, player: 2, x: 15, y: 19, time: 21 }]);

        let mut visits = Vec::new();
        state.begin_scan(60_021).finish(|tile| {
            visits.push(tile);
            false
        });
        assert_eq!(visits, [[15, 19], [5, 17]]);
        assert!(state.seen.is_empty());
        assert_eq!(state.seen_citizens[2], 0);
        assert_eq!((state.army_x[2], state.army_y[2]), (8, 13));
        assert_eq!((state.spots.len(), state.towers.len()), (1, 1));
    }

    #[test]
    fn best_spot_skips_towers_and_the_place() {
        let mut s = NextState::default();
        s.spots.push(Spot { player: 2, x: 10, y: 10, time: 5, unit: 0 });
        s.spots.push(Spot { player: 2, x: 50, y: 50, time: 9, unit: 0 });
        assert_eq!(s.best_spot(2, None), Some((50, 50)));
        assert_eq!(s.best_spot(2, Some((52, 52))), Some((10, 10)));
        s.towers.push(Spot { player: 2, x: 12, y: 10, time: 0, unit: 3 });
        assert_eq!(s.best_spot(2, Some((52, 52))), None);
        assert_eq!(s.towers_of(2), 1);
    }

    #[test]
    fn home_pick() {
        let mut s = NextState::default();
        let mut found: [Vec<(i64, i32)>; RESOURCES] = Default::default();
        found[0] = vec![(9, 30), (4, 31), (1, 32)];
        found[1] = vec![(1, 40)];
        found[2] = vec![(5, 50), (2, 51)];
        found[3] = vec![(3, 60)];
        s.set_home(found);
        assert_eq!(s.home, vec![31, 32, 51, 60]);
        assert!(s.is_home(51) && !s.is_home(50));
    }

    #[test]
    fn save_round_trip() {
        let mut s = NextState { epoch: 2, ..NextState::default() };
        s.event_add(StrategyEvent::from_record(StrategyEventKind::ProductionLost, 3, 4));
        s.spots.push(Spot { player: 2, x: 1, y: 2, time: 3, unit: 0 });
        s.threats.push(Spot { player: 2, x: 5, y: 6, time: 7, unit: 8 });
        s.home = vec![31, 32];
        s.seen.push(Seen::at(SeenKind::Soldier, 6, 0, [0, 0]));
        s.seen.push(Seen::at(SeenKind::Building, 7, 3, [20, 20]));
        (s.forests, s.forests_x, s.forests_y, s.forests_time) = (vec![2, 1], 30, 40, 5000);
        assert!(!s.reflexes.too_soon(true, 6000, 4000));
        s.script = b"boom".to_vec();
        s.started = true;
        let b = crate::ai::next_save::encode(&s.to_save(b"mem"));
        let mut t = NextState::default();
        t.from_save(crate::ai::next_save::decode(&b, 200).unwrap());
        assert_eq!(crate::ai::next_save::encode(&t.to_save(&t.restore_bytes.clone())), b);
        // what the bindings answer until the next scan
        assert!(t.is_home(32) && t.tower_at([21, 21], 0, &mut |_| (3, Some(1))) == 7);
        assert!(t.reflexes.too_soon(true, 9999, 4000) && !t.reflexes.too_soon(false, 9999, 4000));
        assert_eq!((&t.forests, t.forests_x, t.forests_y, t.forests_time), (&vec![2, 1], 30, 40, 5000));
        assert!(t.restore && t.restore_bytes == b"mem" && t.events == s.events && t.army_x[0] == -1);
        assert_eq!(fnv32(b""), 2166136261);
    }
}
