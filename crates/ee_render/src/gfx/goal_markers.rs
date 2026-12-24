//! The goal markers (`EEGraphicalGoalManager.cpp`, the class pair `EEGraphicalGoal` / `EEGraphicalGoalManager`): the
//! "go here" lines and icons of the current player's selected units' queued goals, as a whole Rust object. The markers
//! by player, then by type (a `BTreeMap` of `BTreeMap`s of vectors, walked in key order as the original's
//! `std::map`s), `Rebuild`'s walk over the selection, its queues and goals (which marker types a unit's kind shows for
//! which queue, the icons' spacing, the ground points), `AddGoal`, `TrimGoals`, `Update` and the destructor.
//!
//! The game answers through [`GoalQueries`]: the player's and the selected units' facts, the goals' locations and
//! targets, the map's ground and the effects (a marker's effect made, moved and destroyed through `gEffectManager`).
//! Every marker effect is local only and unsaved, so this is the player's view, not the simulation's state; it runs
//! in the simulation tick (`EEEffectManager::Update`). Selected buildings with a common rally point share its flag.

use crate::gfx::effect_reads::EffectScope;
use ee_sim::unit_ids::EEUnitCategory;
use std::collections::{BTreeMap, BTreeSet};

use ee_base::math::types::Ge3DPoint;
use ee_sim::ids::{PlayerId, UnitId};

/// `kGoalSpacing` (0x441294): the icons' spacing across the queues.
const EE_GFX_MARKER_GOAL_SPACING: f32 = 0.4;
/// `kGoalHeight` (0x441298): the markers' height above the ground.
const EE_GFX_MARKER_GOAL_HEIGHT: f32 = 0.02;
/// A marker's type: 0 a marching line, 1 a waypoint icon, 2..6 the rally flags (a building's, a fighter's, a
/// bomber's, an atomic bomber's, a paratrooper's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerType(u8);

impl MarkerType {
    pub const LINE: MarkerType = MarkerType(0);
    /// every type, in order
    pub const ALL: [MarkerType; 7] =
        [MarkerType(0), MarkerType(1), MarkerType(2), MarkerType(3), MarkerType(4), MarkerType(5), MarkerType(6)];

    /// its place among [`MarkerType::ALL`]
    pub fn index(self) -> usize {
        usize::from(self.0)
    }

    fn is_rally_flag(self) -> bool {
        matches!(self.0, 2..=6)
    }
}

impl std::fmt::Display for MarkerType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}

/// The unit type `Rebuild` tells from the other buildings.
const EE_GFX_MARKER_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
/// The goal kinds `Rebuild` tells apart (`EEUnitGoal.h`'s `kGoalLocation` 1, `kGoalAttackUnit` 2,
/// `kGoalLoadGarrison` 12); any other is `Other`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GoalKind {
    Location,
    AttackUnit,
    LoadGarrison,
    #[default]
    Other,
}

impl GoalKind {
    /// The kind of a goal record's `kind`.
    pub fn of(raw: i64) -> GoalKind {
        match raw {
            1 => GoalKind::Location,
            2 => GoalKind::AttackUnit,
            12 => GoalKind::LoadGarrison,
            _ => GoalKind::Other,
        }
    }
}

/// One marker (`EEGraphicalGoal`, 0x28 bytes in the original).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GoalMarker {
    pub from: Ge3DPoint,
    pub to: Ge3DPoint,
    /// its effect's handle (0: none: the graphic effect is above the detail setting)
    pub effect: u32,
    pub kind: MarkerType,
    pub changed: bool,
}

/// The player `Rebuild` places markers for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxGoalPlayer {
    /// its epoch is Atomic - WW2 or later
    pub late_epoch: bool,
    pub shift_mode: bool,
    /// its selected group's units
    pub unit_count: u32,
}

/// A selected unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxGoalUnit {
    pub category: EEUnitCategory,
    pub unit_type: u32,
    pub air_traffic_type: i32,
    /// `tile != NULL`
    pub on_tile: bool,
    /// `container != NULL`
    pub held: bool,
    pub queue_count: u32,
}

/// A queued goal.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeGfxGoalStep {
    pub from: Ge3DPoint,
    pub kind: GoalKind,
    /// a location goal's automatic waypoint (no marker)
    pub auto_waypoint: bool,
    /// a garrison's container or an attack's target was found (`target` then: None when it names no live unit)
    pub has_target: bool,
    pub target: Option<UnitId>,
    /// `GetGoalLocation`
    pub to: Ge3DPoint,
}

/// Re-read both endpoints at the start of a segment. A previous marker's
/// creation may have changed the selected unit or its queued locations.
#[derive(Clone, Copy)]
pub struct GoalSegment {
    pub unit: u32,
    pub queue: u32,
    pub goal: u32,
    pub previous: Option<u32>,
    pub on_tile: bool,
    pub previous_target: Option<UnitId>,
}

impl GoalSegment {
    /// A missing target definition carries the previous target only for
    /// attack and garrison orders. An explicitly empty target clears it.
    pub fn target(self, step: &EeGfxGoalStep) -> Option<UnitId> {
        match step.kind {
            GoalKind::LoadGarrison | GoalKind::AttackUnit => {
                if step.has_target {
                    step.target
                } else {
                    self.previous_target
                }
            }
            _ => None,
        }
    }
}

/// A rebuild remembers only the selected group ID. Every queue read resolves
/// current membership again after any intervening effect creation.
pub struct MarkerSelection {
    pub player: PlayerId,
    pub group: Option<ee_sim::ids::GroupId>,
    pub facts: EeGfxGoalPlayer,
}

/// Read the projected marker data from the world borrowed by this tick.
/// Implementations must not retain references across a marker creation.
pub trait GoalQueries: Sync + Send {
    fn player_count(&self, world: &ee_sim::World) -> u32;
    fn selection(&self, world: &ee_sim::World) -> MarkerSelection;
    fn unit(&self, group: ee_sim::ids::GroupId, index: u32, world: &ee_sim::World) -> EeGfxGoalUnit;
    fn goal_count(&self, group: ee_sim::ids::GroupId, index: u32, queue: u32, world: &ee_sim::World) -> u32;
    fn goal(&self, group: ee_sim::ids::GroupId, segment: GoalSegment, world: &ee_sim::World) -> EeGfxGoalStep;
    fn ground(&self, world: &ee_sim::World, point: &Ge3DPoint) -> Option<Ge3DPoint>;
}

/// The markers' questions (the tests' log).
pub trait GoalHost {
    fn player_count(&mut self, sim_world: &ee_sim::World) -> u32;
    fn player(&mut self, sim_world: &ee_sim::World) -> (PlayerId, EeGfxGoalPlayer);
    fn unit(&mut self, unit: u32, sim_world: &ee_sim::World) -> EeGfxGoalUnit;
    fn goal_count(&mut self, unit: u32, queue: u32, sim_world: &ee_sim::World) -> u32;
    fn goal(&mut self, segment: GoalSegment, sim_world: &ee_sim::World) -> EeGfxGoalStep;
    fn ground(&mut self, point: &Ge3DPoint, world: &ee_sim::World) -> Option<Ge3DPoint>;
    fn create(&mut self, marker: MarkerType, player: PlayerId, sim_world: &mut ee_sim::World) -> u32;
    fn destroy(&mut self, effect: u32, sim_world: &ee_sim::World);
    fn move_line(&mut self, effect: u32, from: &Ge3DPoint, to: &Ge3DPoint, sim_world: &ee_sim::World);
    fn move_icon(&mut self, effect: u32, to: &Ge3DPoint, sim_world: &ee_sim::World);
}

struct Markers<'a> {
    group: Option<ee_sim::ids::GroupId>,
    token: EffectScope<'a>,
    host: &'a dyn GoalQueries,
}

impl GoalHost for Markers<'_> {
    fn player_count(&mut self, sim_world: &ee_sim::World) -> u32 {
        self.host.player_count(sim_world)
    }
    fn player(&mut self, sim_world: &ee_sim::World) -> (PlayerId, EeGfxGoalPlayer) {
        let selected = self.host.selection(sim_world);
        self.group = selected.group;
        (selected.player, selected.facts)
    }
    fn unit(&mut self, unit: u32, sim_world: &ee_sim::World) -> EeGfxGoalUnit {
        self.host.unit(self.group.expect("nonempty marker selection"), unit, sim_world)
    }
    fn goal_count(&mut self, unit: u32, queue: u32, sim_world: &ee_sim::World) -> u32 {
        self.host.goal_count(self.group.expect("nonempty marker selection"), unit, queue, sim_world)
    }
    fn goal(&mut self, segment: GoalSegment, sim_world: &ee_sim::World) -> EeGfxGoalStep {
        self.host.goal(self.group.expect("nonempty marker selection"), segment, sim_world)
    }
    fn ground(&mut self, point: &Ge3DPoint, world: &ee_sim::World) -> Option<Ge3DPoint> {
        self.host.ground(world, point)
    }
    fn create(&mut self, marker: MarkerType, player: PlayerId, sim_world: &mut ee_sim::World) -> u32 {
        super::manager_obj::goal_create(self.token, marker, player, sim_world)
    }
    fn destroy(&mut self, effect: u32, sim_world: &ee_sim::World) {
        super::manager_obj::goal_destroy(self.token, sim_world, effect)
    }
    fn move_line(&mut self, effect: u32, from: &Ge3DPoint, to: &Ge3DPoint, sim_world: &ee_sim::World) {
        super::manager_obj::goal_move_line(self.token, sim_world, effect, from, to)
    }
    fn move_icon(&mut self, effect: u32, to: &Ge3DPoint, sim_world: &ee_sim::World) {
        super::manager_obj::goal_move_icon(self.token, sim_world, effect, to)
    }
}

/// How `Rebuild` sorts a selected unit (its first matching test).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UnitKind {
    /// an airplane or a planet spaceship
    Aircraft,
    /// an airport
    Special,
    /// a naval or space building with air traffic
    Carrier,
    /// another building
    Citizen,
    Other,
}

fn unit_kind(u: &EeGfxGoalUnit) -> UnitKind {
    if u.category == EEUnitCategory::kUnitCategoryAirplane || u.category == EEUnitCategory::kUnitCategoryPlanetSpaceship
    {
        UnitKind::Aircraft
    } else if u.unit_type == EE_GFX_MARKER_TYPE_AIRPORT {
        UnitKind::Special
    } else if (u.category == EEUnitCategory::kUnitCategoryNavalBuilding
        || u.category == EEUnitCategory::kUnitCategorySpaceBuilding)
        && u.air_traffic_type != 0
    {
        UnitKind::Carrier
    } else if u.category == EEUnitCategory::kUnitCategoryBuilding {
        UnitKind::Citizen
    } else {
        UnitKind::Other
    }
}

/// `EEGraphicalGoalManager`: the markers by player, then by type.
#[derive(Debug, Default)]
pub struct EeGfxGoalMarkers {
    pub goals: BTreeMap<PlayerId, BTreeMap<MarkerType, Vec<GoalMarker>>>,
    /// The player who had more than one building rally order on the last rebuild, even if they shared a flag.
    multiple_rallies: Option<PlayerId>,
}

impl EeGfxGoalMarkers {
    pub fn new() -> Self {
        EeGfxGoalMarkers::default()
    }

    /// A player's markers of a type (the empty list made when missing, as `operator[]` did).
    fn list(&mut self, player: PlayerId, marker: MarkerType) -> &mut Vec<GoalMarker> {
        self.goals.entry(player).or_default().entry(marker).or_default()
    }

    /// `GetGoalCount`.
    pub fn count(&mut self, player: PlayerId, marker: MarkerType) -> u32 {
        self.list(player, marker).len() as u32
    }

    /// `AddGoal`: a new marker (its effect made) when the list has none at `index` yet.
    fn add<H: GoalHost>(
        &mut self,
        h: &mut H,
        player: PlayerId,
        index: u32,
        marker: MarkerType,
        sim_world: &mut ee_sim::World,
    ) {
        if index >= self.count(player, marker) {
            let effect = h.create(marker, player, sim_world);
            self.list(player, marker).push(GoalMarker { effect, kind: marker, ..Default::default() });
        }
    }

    /// `TrimGoals`: the markers past `count` destroyed from the end.
    fn trim<H: GoalHost>(
        &mut self,
        h: &mut H,
        player: PlayerId,
        marker: MarkerType,
        count: u32,
        sim_world: &ee_sim::World,
    ) {
        // Most players never have a marker: look without making their lists.
        let Some(list) = self.goals.get_mut(&player).and_then(|kinds| kinds.get_mut(&marker)) else { return };
        while list.len() as u32 > count {
            let m = list.pop().expect("a marker");
            h.destroy(m.effect, sim_world);
        }
    }

    /// `Rebuild`: the player's markers for the selected units' queued goals (units only in shift mode, buildings
    /// always), then the leftovers and every other player's trimmed.
    fn rebuild<H: GoalHost>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) {
        let (player, p) = h.player(sim_world);
        let mut counts = [0u32; MarkerType::ALL.len()];
        let mut flags = BTreeSet::new();
        let mut building_rallies = 0u32;
        let mut target: Option<UnitId> = None;
        for u in 0..p.unit_count {
            let unit = h.unit(u, sim_world);
            let kind = unit_kind(&unit);
            let (other, citizen, special, aircraft, carrier) = (
                kind == UnitKind::Other,
                kind == UnitKind::Citizen,
                kind == UnitKind::Special,
                kind == UnitKind::Aircraft,
                kind == UnitKind::Carrier,
            );
            if !special && !citizen && !carrier && !p.shift_mode {
                continue;
            }
            if !unit.on_tile && !unit.held {
                continue;
            }
            for q in 0..unit.queue_count {
                let mut previous = None;
                let goals = h.goal_count(u, q, sim_world);
                for g in 0..goals {
                    let step = h.goal(
                        GoalSegment {
                            unit: u,
                            queue: q,
                            goal: g,
                            previous,
                            on_tile: unit.on_tile,
                            previous_target: target,
                        },
                        sim_world,
                    );
                    if step.kind == GoalKind::Location && step.auto_waypoint {
                        continue;
                    }
                    let from = step.from;
                    let to = step.to;
                    target = step.target;
                    for t in MarkerType::ALL {
                        let mut offset = Ge3DPoint { x: 0.0, y: 0.0, z: EE_GFX_MARKER_GOAL_HEIGHT };
                        match t.0 {
                            0 => {
                                if !(other && q == 0)
                                    && !(special && q != 0 && ((q != 3 && q != 4) || p.late_epoch))
                                    // The original checked the untrimmed list here. It included both the
                                    // previous tick's orders and any extra ones already visited this tick.
                                    && !(citizen && q == 1 && (self.multiple_rallies == Some(player) || building_rallies > 1))
                                    && !aircraft
                                    && !(carrier && p.shift_mode)
                                {
                                    continue;
                                }
                                if special {
                                    offset.x = q.wrapping_sub(2) as i32 as f32 * EE_GFX_MARKER_GOAL_SPACING;
                                }
                            }
                            1 => {
                                if !(other && q == 0) && !(carrier && p.shift_mode && q == 0) && !aircraft {
                                    continue;
                                }
                            }
                            2 => {
                                if !citizen || q != 1 {
                                    continue;
                                }
                                building_rallies += 1;
                            }
                            3 => {
                                if !special && !aircraft && !carrier {
                                    continue;
                                }
                                if q != 1 {
                                    continue;
                                }
                                if special {
                                    offset.x = -EE_GFX_MARKER_GOAL_SPACING; // `kGoalSpacing * -1.0f`
                                }
                            }
                            4 => {
                                if !special || q != 2 {
                                    continue;
                                }
                                offset.x = 0.0;
                            }
                            5 => {
                                if !special || !p.late_epoch || q != 3 {
                                    continue;
                                }
                                offset.x = EE_GFX_MARKER_GOAL_SPACING;
                            }
                            _ => {
                                if !special || !p.late_epoch || q != 4 {
                                    continue;
                                }
                                offset.x = EE_GFX_MARKER_GOAL_SPACING + EE_GFX_MARKER_GOAL_SPACING;
                            }
                        }
                        // SetRallyGoal clones the order into each building's queue. Draw only one flag
                        // at that exact map point. Keep line and waypoint effects separate, and retain
                        // the different flags for each kind of aircraft.
                        if t.is_rally_flag()
                            && !flags.insert((t, (to.x + offset.x).to_bits(), (to.y + offset.y).to_bits()))
                        {
                            continue;
                        }
                        let index = counts[t.index()];
                        self.add(h, player, index, t, sim_world);
                        let mut from_point = match h.ground(&from, sim_world) {
                            Some(ground) if g > 0 => ground,
                            _ => from,
                        };
                        if g > 0 {
                            from_point = add(from_point, offset);
                        }
                        if from_point.z < 0.0 {
                            from_point.z = 0.0;
                        }
                        let mut to_point = h.ground(&to, sim_world).unwrap_or(to);
                        to_point = add(to_point, offset);
                        if to_point.z < 0.0 {
                            to_point.z = 0.0;
                        }
                        let m = &mut self.list(player, t)[index as usize];
                        m.from = from_point;
                        m.to = to_point;
                        m.changed = true;
                        counts[t.index()] += 1;
                    }
                    previous = Some(g);
                }
            }
        }
        self.multiple_rallies = (building_rallies > 1).then_some(player);
        let players = h.player_count(sim_world);
        for other in (0..players as usize).filter_map(PlayerId::from_index) {
            for t in MarkerType::ALL {
                if other != player {
                    self.trim(h, other, t, 0, sim_world);
                } else {
                    self.trim(h, player, t, counts[t.index()], sim_world);
                }
            }
        }
    }

    /// `Update`: the current player's markers rebuilt, then every changed marker's effect moved (a line to its ends,
    /// an icon to its `to`).
    pub fn update<H: GoalHost>(&mut self, h: &mut H, sim_world: &mut ee_sim::World) {
        self.rebuild(h, sim_world);
        for kinds in self.goals.values_mut() {
            for list in kinds.values_mut() {
                for m in list.iter_mut() {
                    if !m.changed {
                        continue;
                    }
                    match m.kind.0 {
                        0 => h.move_line(m.effect, &m.from, &m.to, sim_world),
                        1..=6 => h.move_icon(m.effect, &m.to, sim_world),
                        _ => {}
                    }
                    m.changed = false;
                }
            }
        }
    }

    /// The destructor's walk: every marker's effect destroyed, in the maps' order.
    pub fn clear<H: GoalHost>(&mut self, h: &mut H, sim_world: &ee_sim::World) {
        for kinds in self.goals.values() {
            for list in kinds.values() {
                for m in list {
                    h.destroy(m.effect, sim_world);
                }
            }
        }
        self.goals.clear();
        self.multiple_rallies = None;
    }
}

/// `GE3DPoint::operator+=`.
fn add(a: Ge3DPoint, b: Ge3DPoint) -> Ge3DPoint {
    Ge3DPoint { x: a.x + b.x, y: a.y + b.y, z: a.z + b.z }
}

impl EeGfxGoalMarkers {
    /// `Update` (every tick, `EEEffectManager::Update`) through the game's host.
    pub fn update_in(&mut self, token: EffectScope<'_>, host: &dyn GoalQueries, sim_world: &mut ee_sim::World) {
        self.update(&mut Markers { token, host, group: None }, sim_world);
    }

    /// The destructor's work: every marker's effect destroyed through the game's host, none left.
    pub fn clear_in(&mut self, token: EffectScope<'_>, host: &dyn GoalQueries, sim_world: &ee_sim::World) {
        self.clear(&mut Markers { token, host, group: None }, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: PlayerId = PlayerId::new(1).unwrap();

    #[derive(Default)]
    struct World {
        player: EeGfxGoalPlayer,
        units: Vec<(EeGfxGoalUnit, Vec<Vec<EeGfxGoalStep>>)>,
        players: u32,
        next: u32,
        log: Vec<String>,
    }

    fn pt(x: f32, y: f32, z: f32) -> Ge3DPoint {
        Ge3DPoint { x, y, z }
    }

    impl GoalHost for World {
        fn player_count(&mut self, _sim_world: &ee_sim::World) -> u32 {
            self.players
        }
        fn player(&mut self, _sim_world: &ee_sim::World) -> (PlayerId, EeGfxGoalPlayer) {
            (ONE, self.player)
        }
        fn unit(&mut self, unit: u32, _sim_world: &ee_sim::World) -> EeGfxGoalUnit {
            self.units[unit as usize].0
        }
        fn goal_count(&mut self, unit: u32, queue: u32, _sim_world: &ee_sim::World) -> u32 {
            self.units[unit as usize].1.get(queue as usize).map_or(0, |q| q.len() as u32)
        }
        fn goal(&mut self, segment: GoalSegment, _sim_world: &ee_sim::World) -> EeGfxGoalStep {
            let queue = &self.units[segment.unit as usize].1[segment.queue as usize];
            let mut step = queue[segment.goal as usize];
            step.from = match segment.previous {
                Some(index) => queue[index as usize].to,
                None if segment.on_tile => pt(1.0, 1.0, 0.5),
                None => pt(2.0, 2.0, 0.5),
            };
            step.target = segment.target(&step);
            if step.target.is_some() {
                step.to.x += 100.0;
            }
            step
        }
        fn ground(&mut self, point: &Ge3DPoint, _world: &ee_sim::World) -> Option<Ge3DPoint> {
            (point.x >= 0.0).then_some(pt(point.x, point.y, -1.0))
        }
        fn create(&mut self, marker: MarkerType, player: PlayerId, _sim_world: &mut ee_sim::World) -> u32 {
            self.next += 1;
            self.log.push(format!("create {marker} {} -> {}", player.raw(), self.next));
            self.next
        }
        fn destroy(&mut self, effect: u32, _: &ee_sim::World) {
            self.log.push(format!("destroy {effect}"));
        }
        fn move_line(&mut self, effect: u32, from: &Ge3DPoint, to: &Ge3DPoint, _: &ee_sim::World) {
            self.log.push(format!("line {effect} {:?} {:?}", (from.x, from.y, from.z), (to.x, to.y, to.z)));
        }
        fn move_icon(&mut self, effect: u32, to: &Ge3DPoint, _: &ee_sim::World) {
            self.log.push(format!("icon {effect} {:?}", (to.x, to.y, to.z)));
        }
    }

    fn goal(kind: GoalKind, to: Ge3DPoint) -> EeGfxGoalStep {
        EeGfxGoalStep { kind, to, ..Default::default() }
    }

    fn soldier(queues: Vec<Vec<EeGfxGoalStep>>) -> (EeGfxGoalUnit, Vec<Vec<EeGfxGoalStep>>) {
        let n = queues.len() as u32;
        (
            EeGfxGoalUnit {
                category: EEUnitCategory::kUnitCategoryHelicopter,
                on_tile: true,
                queue_count: n,
                ..Default::default()
            },
            queues,
        )
    }

    #[test]
    fn a_soldiers_queue_gives_lines_and_waypoints_in_shift_mode_only() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 3, ..Default::default() };
        w.units.push(soldier(vec![vec![
            goal(GoalKind::Location, pt(5.0, 6.0, 0.0)),
            goal(GoalKind::Location, pt(7.0, 8.0, 0.0)),
        ]]));
        let mut m = EeGfxGoalMarkers::new();
        m.update(&mut w, sim_world);
        assert!(w.log.is_empty());
        w.player.shift_mode = true;
        w.player.unit_count = 1;
        m.update(&mut w, sim_world);
        assert_eq!(
            w.log,
            [
                "create 0 1 -> 1",
                "create 1 1 -> 2",
                "create 0 1 -> 3",
                "create 1 1 -> 4",
                // the first line starts at the unit, unraised; the second at the first goal on the ground, raised
                "line 1 (1.0, 1.0, 0.5) (5.0, 6.0, 0.0)",
                "line 3 (5.0, 6.0, 0.0) (7.0, 8.0, 0.0)",
                "icon 2 (5.0, 6.0, 0.0)",
                "icon 4 (7.0, 8.0, 0.0)",
            ]
        );
        assert_eq!(m.goals[&ONE][&MarkerType(0)][1].from, pt(5.0, 6.0, 0.0));
        // the next tick with one goal fewer: the leftovers trimmed by type (every marker is moved each tick)
        w.log.clear();
        w.units[0].1[0].pop();
        m.update(&mut w, sim_world);
        assert_eq!(
            w.log,
            ["destroy 3", "destroy 4", "line 1 (1.0, 1.0, 0.5) (5.0, 6.0, 0.0)", "icon 2 (5.0, 6.0, 0.0)"]
        );
        // the other players have no lists
        assert_eq!(m.goals.keys().copied().collect::<Vec<_>>(), [ONE]);
        w.log.clear();
        m.clear(&mut w, sim_world);
        assert_eq!(w.log, ["destroy 1", "destroy 2"]);
    }

    #[test]
    fn selected_buildings_share_one_flag_per_rally_point() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 2, ..Default::default() };
        let building = EeGfxGoalUnit {
            category: EEUnitCategory::kUnitCategoryBuilding,
            on_tile: true,
            queue_count: 2,
            ..Default::default()
        };
        let rally = goal(GoalKind::Location, pt(5.0, 6.0, 0.0));
        w.units = vec![(building, vec![vec![], vec![rally]]); 3];
        w.player.unit_count = 3;
        let mut markers = EeGfxGoalMarkers::new();
        let flag = MarkerType(2);
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, MarkerType::LINE), 1);
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, MarkerType::LINE), 3);
        assert_eq!(markers.count(ONE, flag), 1);
        assert_eq!(w.log.iter().filter(|entry| entry.starts_with("create 2 ")).count(), 1);
        assert_eq!(w.log.iter().filter(|entry| *entry == "icon 1 (5.0, 6.0, 0.0)").count(), 2);

        // Distinct destinations even within the same tile. A new shared order retires the extra effect.
        w.units[1].1[1][0].to.x += 0.25;
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, flag), 2);
        assert_eq!(markers.goals[&ONE][&flag][1].to.x, 5.25);
        let second = markers.goals[&ONE][&flag][1].effect;
        w.units[1].1[1][0] = rally;
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, flag), 1);
        assert!(w.log.contains(&format!("destroy {second}")));

        w.player.unit_count = 0;
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, flag), 0);
        assert_eq!(markers.count(ONE, MarkerType::LINE), 0);
        assert!(w.log.contains(&"destroy 1".to_string()));
        w.player.unit_count = 1;
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, flag), 1);
        assert_eq!(markers.count(ONE, MarkerType::LINE), 0);
    }

    #[test]
    fn an_airports_queues_spread_its_flags_and_targets_carry_over() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 2, ..Default::default() };
        w.player = EeGfxGoalPlayer { late_epoch: true, shift_mode: false, unit_count: 1 };
        let mut attack = goal(GoalKind::AttackUnit, pt(1.0, 1.0, 0.0));
        attack.has_target = true;
        attack.target = UnitId::from_raw(1 << 32 | 9);
        // a garrison goal with no container found keeps the attack's target
        let garrison = goal(GoalKind::LoadGarrison, pt(2.0, 2.0, 0.0));
        let queues =
            vec![vec![], vec![attack, garrison], vec![], vec![], vec![goal(GoalKind::Other, pt(3.0, 3.0, 0.0))]];
        w.units.push((
            EeGfxGoalUnit { unit_type: EE_GFX_MARKER_TYPE_AIRPORT, held: true, queue_count: 5, ..Default::default() },
            queues,
        ));
        let mut m = EeGfxGoalMarkers::new();
        m.update(&mut w, sim_world);
        // queue 1: a line (offset (1 - 2) * 0.4) and the type 3 flag (offset -0.4) for both goals; queue 4: a line
        // (offset 0.8) and the type 6 flag (0.8)
        let lines = &m.goals[&ONE][&MarkerType(0)];
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].to, pt(101.0 - 0.4, 1.0, 0.0));
        assert_eq!(lines[0].from, pt(2.0, 2.0, 0.5));
        // the second line starts at the first goal's own location (not its target's), on the ground and raised
        assert_eq!(lines[1].from, pt(1.0 - 0.4, 1.0, 0.0));
        assert_eq!(lines[1].to, pt(102.0 - 0.4, 2.0, 0.0));
        assert_eq!(lines[2].to, pt(3.0 + 0.8, 3.0, 0.0));
        assert_eq!(m.goals[&ONE][&MarkerType(3)].len(), 2);
        assert_eq!(m.goals[&ONE][&MarkerType(3)][0].to, pt(101.0 - 0.4, 1.0, 0.0));
        assert_eq!(m.goals[&ONE][&MarkerType(6)].len(), 1);
        assert_eq!(m.goals[&ONE][&MarkerType(6)][0].to, pt(3.0 + 0.8, 3.0, 0.0));
    }

    #[test]
    fn airports_share_matching_flags_but_keep_their_lines_and_distinct_aircraft_flags() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 2, ..Default::default() };
        let airport = EeGfxGoalUnit {
            unit_type: EE_GFX_MARKER_TYPE_AIRPORT,
            on_tile: true,
            queue_count: 3,
            ..Default::default()
        };
        let rally = goal(GoalKind::Location, pt(4.0, 4.0, 0.0));
        w.units = vec![(airport, vec![vec![], vec![rally], vec![rally]]); 2];
        w.player.unit_count = 2;
        let mut markers = EeGfxGoalMarkers::new();
        markers.update(&mut w, sim_world);
        assert_eq!(markers.count(ONE, MarkerType::LINE), 4);
        assert_eq!(markers.count(ONE, MarkerType(3)), 1);
        assert_eq!(markers.count(ONE, MarkerType(4)), 1);
    }

    #[test]
    fn automatic_waypoints_do_not_replace_the_previous_visible_endpoint() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 2, ..Default::default() };
        w.player.shift_mode = true;
        w.player.unit_count = 1;
        let mut auto = goal(GoalKind::Location, pt(6.0, 2.0, 0.0));
        auto.auto_waypoint = true;
        w.units.push(soldier(vec![vec![
            auto,
            goal(GoalKind::Location, pt(3.0, 4.0, 0.0)),
            auto,
            goal(GoalKind::Location, pt(8.0, 9.0, 0.0)),
        ]]));
        let mut markers = EeGfxGoalMarkers::new();
        markers.update(&mut w, sim_world);
        let lines = &markers.goals[&ONE][&MarkerType::LINE];
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].from, pt(1.0, 1.0, 0.0));
        assert_eq!(lines[1].from, lines[0].to);
    }

    #[test]
    fn auto_waypoints_and_unplaced_units_give_nothing() {
        let sim_world = &mut ee_sim::World::new();
        let mut w = World { players: 2, ..Default::default() };
        w.player = EeGfxGoalPlayer { late_epoch: false, shift_mode: true, unit_count: 2 };
        let mut auto = goal(GoalKind::Location, pt(1.0, 1.0, 0.0));
        auto.auto_waypoint = true;
        w.units.push(soldier(vec![vec![auto]]));
        let mut away = soldier(vec![vec![goal(GoalKind::Location, pt(1.0, 1.0, 0.0))]]);
        away.0.on_tile = false;
        w.units.push(away);
        let mut m = EeGfxGoalMarkers::new();
        m.update(&mut w, sim_world);
        assert!(w.log.is_empty());
    }
}
