//! Owned orders. Each goal belongs to exactly one queue. The current and active
//! aliases can differ when an automatic waypoint leads the main queue.
use super::{attacks::Attack, Row, UnitArchive};
use crate::combat::goal_dispatch::GOAL_ATTACK_UNIT;
use crate::{
    ids::{GoalId, SavedUnitId},
    units::{
        goal_obj::{goal_base_in, GoalBaseSnapshot},
        location::{EeUnitsLocationGoal, GOAL_LOCATION},
    },
    world::{unit::UnitsById, Goal, GoalKind},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer, Result};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Body {
    Location(EeUnitsLocationGoal),
    Attack(Attack),
}

impl Body {
    fn target(&self) -> Option<SavedUnitId> {
        match self {
            Self::Location(_) => None,
            Self::Attack(attack) => Some(attack.target),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    base: GoalBaseSnapshot,
    body: Body,
    current: bool,
    active: bool,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub(super) struct QueuedGoals {
    counter: u32,
    queues: BTreeMap<(SavedUnitId, usize), Vec<Entry>>,
}

impl QueuedGoals {
    pub(super) fn present(&self) -> bool {
        self.counter != 0 || !self.queues.is_empty()
    }

    pub(super) fn has_attacks(&self) -> bool {
        self.attacks().next().is_some()
    }

    fn attacks(&self) -> impl Iterator<Item = (SavedUnitId, Attack)> + '_ {
        self.queues.iter().flat_map(|(&(id, _), entries)| {
            entries.iter().filter_map(move |entry| match entry.body {
                Body::Location(_) => None,
                Body::Attack(attack) => Some((id, attack)),
            })
        })
    }

    pub(super) fn check_content(
        &self,
        world: &World,
        archive: &UnitArchive,
        prior: Option<&Self>,
    ) -> std::result::Result<(), &'static str> {
        let accounted =
            prior.into_iter().flat_map(Self::attacks).filter_map(|(id, _)| id.player()).collect::<BTreeSet<_>>();
        for (owner, attack) in self.attacks() {
            attack.check_content(world, archive, owner)?;
            let seat = owner.player().ok_or("invalid attack owner")?;
            if !accounted.contains(&seat) && world.player(seat).is_none_or(|p| p.fields.mNumAttacks != 0) {
                return Err("unexpected player attacks");
            }
        }
        Ok(())
    }

    pub(super) fn check_counts(
        &self,
        world: &World,
        ids: &UnitsById,
        mut extra: BTreeMap<SavedUnitId, (u32, u32)>,
    ) -> std::result::Result<(), &'static str> {
        let mut counts = BTreeMap::new();
        for (owner, attack) in self.attacks() {
            let (holds, attackers) = extra.get_mut(&attack.target).ok_or("attack target not retained")?;
            *holds = holds.checked_sub(1).ok_or("missing attack reference")?;
            let key = ids.resolve(attack.target).map_err(|_| "missing attack target")?;
            if attack.nonhuman && world.units().get(key).unwrap().rts.mTileNode.is_some() {
                *attackers = attackers.checked_sub(1).ok_or("missing attacker count")?;
            }
            let count = counts.entry(owner.player().ok_or("missing attack player")?).or_insert(0i32);
            *count = count.checked_add(i32::from(attack.player_counted)).ok_or("attack count overflow")?;
        }
        if extra.values().any(|&v| v != (0, 0)) {
            return Err("unaccounted unit references");
        }
        for (player, count) in counts {
            if world.player(player).is_none_or(|p| p.fields.mNumAttacks != count) {
                return Err("incorrect player attack count");
            }
        }
        Ok(())
    }

    pub(super) fn capture(
        world: &World,
        ids: &UnitsById,
        rows: &BTreeMap<SavedUnitId, Row>,
        full: bool,
    ) -> std::result::Result<Self, &'static str> {
        let mut saved = Self::default();
        for (&unit_id, row) in rows {
            let Some(idle) = &row.idle else { continue };
            let key = ids.resolve(unit_id).map_err(|_| "missing goal owner")?;
            let u = world.units().get(key).ok_or("missing unit")?;
            let mut current = u.complex.mGoalState;
            let mut active = u.complex.mActiveGoal;
            for index in 0..idle.orders.queue_count() {
                let queue = u.owned_goal_queue(index).ok_or("foreign goal queue")?;
                if queue.goals.is_empty() {
                    continue;
                }
                if !full {
                    return Err("goal queues require a complete roster");
                }
                let mut entries = Vec::new();
                for &raw in &queue.goals {
                    let key = GoalId::from_raw(raw).ok_or("invalid queued goal")?;
                    let goal = world.goals().get(key).ok_or("missing queued goal")?;
                    let body = match (&goal.state, goal.kind) {
                        (GoalKind::Location(g), GOAL_LOCATION) if !g.group_movement && g.group_path_state == 0 => {
                            Body::Location(*g)
                        }
                        (GoalKind::AttackUnit(g), GOAL_ATTACK_UNIT) => {
                            Body::Attack(Attack::capture(world, ids, unit_id, *g)?)
                        }
                        _ => return Err("unsupported queued goal"),
                    };
                    let base = goal_base_in(world, raw).ok_or("missing goal base")?;
                    entries.push(Entry { base, body, current: current == Some(key), active: active == Some(key) });
                    if current == Some(key) {
                        current = None;
                    }
                    if active == Some(key) {
                        active = None;
                    }
                }
                saved.queues.insert((unit_id, index), entries);
            }
            if current.is_some() || active.is_some() {
                return Err("unowned unit goal link");
            }
        }
        if full {
            if world.goals().len() != saved.queues.values().map(Vec::len).sum::<usize>() {
                return Err("unowned live goal");
            }
            saved.counter = world.goal_counter();
        }
        Ok(saved)
    }

    pub(super) fn validate(&self, archive: &UnitArchive) -> std::result::Result<(), &'static str> {
        if archive.player.is_some() && self.present() {
            return Err("partial goal archive");
        }
        let mut ids = BTreeSet::new();
        for (&(unit, index), entries) in &self.queues {
            let owner = archive.rows.get(&unit).and_then(|row| row.idle.as_ref()).ok_or("invalid goal owner")?;
            if entries.is_empty() || index >= owner.orders.queue_count() {
                return Err("invalid queue index");
            }
            let mut active = false;
            for (position, entry) in entries.iter().enumerate() {
                let automatic = match entry.body {
                    Body::Location(goal) => {
                        if !goal.location.into_iter().all(f32::is_finite) || !goal.yaw.is_finite() {
                            return Err("invalid location goal");
                        }
                        goal.auto_waypoint
                    }
                    Body::Attack(a) => {
                        let target = archive.rows.get(&a.target).ok_or("missing attack target")?;
                        if target.idle.is_none()
                            || a.target == unit
                            || !a.location.map(f32::from_bits).into_iter().all(f32::is_finite)
                        {
                            return Err("unsupported attack target");
                        }
                        false
                    }
                };
                // A rewound counter would give the next order an existing ID.
                // Wrapped goal sequences need a separate representation.
                if entry.base.id == 0 || entry.base.id > self.counter || !ids.insert(entry.base.id) {
                    return Err("duplicate or invalid goal");
                }
                if (entry.current && (index != 0 || position != 0))
                    || (entry.active && (index != 0 || automatic || active))
                {
                    return Err("invalid goal link");
                }
                active |= entry.active;
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, previous: &Self) -> bool {
        previous.queues.iter().all(|(key, entries)| {
            self.queues.get(key).is_some_and(|saved| {
                entries
                    .iter()
                    .map(|e| (e.base.id, e.body.target()))
                    .eq(saved.iter().map(|e| (e.base.id, e.body.target())))
            })
        })
    }

    pub(super) fn apply(&self, world: &mut World, ids: &UnitsById) {
        for (&(owner, index), entries) in &self.queues {
            let key = ids.resolve(owner).expect("validated owner");
            for (position, entry) in entries.iter().enumerate() {
                let prior = world.units().get(key).unwrap().owned_goal_queue(index).unwrap().goal(position);
                let base = entry.base;
                let id = if let Some(raw) = prior {
                    GoalId::from_raw(raw).expect("validated goal")
                } else {
                    let goal = world.goals_mut().alloc(base.kind, base.b1c, base.creation_time);
                    world
                        .units_mut()
                        .get_mut(key)
                        .unwrap()
                        .owned_goal_queue_mut(index)
                        .unwrap()
                        .goals
                        .push(goal.to_raw());
                    goal
                };
                let state = match entry.body {
                    Body::Location(g) => GoalKind::Location(g),
                    Body::Attack(a) => {
                        let attacker = world.units().handle_of(key).unwrap();
                        GoalKind::AttackUnit(a.bind(world, ids, attacker, prior.is_none()))
                    }
                };
                *world.goals_mut().get_mut(id).expect("owned goal") = Goal {
                    is_active: base.is_active,
                    kind: base.kind,
                    action: base.action,
                    start_time: base.start_time,
                    creation_time: base.creation_time,
                    id: base.id,
                    path_attempts: base.path_attempts,
                    b1c: base.b1c,
                    b1d: base.b1d,
                    state,
                };
                let cx = &mut world.units_mut().get_mut(key).unwrap().complex;
                if entry.current {
                    cx.mGoalState = Some(id);
                }
                if entry.active {
                    cx.mActiveGoal = Some(id);
                }
            }
        }
        world.goals_mut().set_counter(self.counter);
    }

    pub(super) fn write(&self, f: &mut MemoryBuffer) -> Result<()> {
        let tagged = self.has_attacks();
        f.write_u32(self.counter)?;
        f.write_u32(self.queues.len().try_into().map_err(|_| Error::Failed)?)?;
        for (&(unit, index), queue) in &self.queues {
            f.write_u32(unit.raw())?;
            f.write_u32(index.try_into().map_err(|_| Error::Failed)?)?;
            f.write_u32(queue.len().try_into().map_err(|_| Error::Failed)?)?;
            for entry in queue {
                let b = entry.base;
                if tagged {
                    f.write_u8(b.kind)?;
                }
                f.write_u32(b.id)?;
                f.write_u32(b.action)?;
                f.write_u32(b.start_time)?;
                f.write_u32(b.creation_time)?;
                f.write_i32(b.path_attempts)?;
                let flags = match entry.body {
                    Body::Location(g) => {
                        for v in g.location {
                            f.write_f32(v)?;
                        }
                        f.write_f32(g.yaw)?;
                        u8::from(g.forced_move) << 3 | u8::from(g.should_face) << 4 | u8::from(g.auto_waypoint) << 5
                    }
                    Body::Attack(a) => {
                        f.write_u32(a.target.raw())?;
                        for v in a.location {
                            f.write_u32(v)?;
                        }
                        for v in a.tile {
                            f.write_i32(v)?;
                        }
                        f.write_u32(a.sidestep)?;
                        u8::from(a.convert) << 3 | u8::from(a.player_counted) << 4 | u8::from(a.nonhuman) << 5
                    }
                };
                f.write_u8(
                    u8::from(b.is_active)
                        | u8::from(b.b1c) << 1
                        | u8::from(b.b1d) << 2
                        | flags
                        | u8::from(entry.current) << 6
                        | u8::from(entry.active) << 7,
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer, tagged: bool) -> Result<Self> {
        let counter = f.read_u32()?;
        let mut queues = BTreeMap::new();
        for _ in 0..f.read_u32()? {
            let key = (SavedUnitId::new(f.read_u32()?), f.read_u32()? as usize);
            if queues.last_key_value().is_some_and(|(last, _)| *last >= key) {
                return Err(Error::Failed);
            }
            let mut entries = Vec::new();
            for _ in 0..f.read_u32()? {
                let kind = if tagged { f.read_u8()? } else { GOAL_LOCATION };
                let id = f.read_u32()?;
                let action = f.read_u32()?;
                let start_time = f.read_u32()?;
                let creation_time = f.read_u32()?;
                let path_attempts = f.read_i32()?;
                let (body, flags) = match kind {
                    GOAL_LOCATION => {
                        let location = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
                        let yaw = f.read_f32()?;
                        let flags = f.read_u8()?;
                        (
                            Body::Location(EeUnitsLocationGoal {
                                location,
                                yaw,
                                forced_move: flags & 8 != 0,
                                should_face: flags & 16 != 0,
                                auto_waypoint: flags & 32 != 0,
                                ..Default::default()
                            }),
                            flags,
                        )
                    }
                    GOAL_ATTACK_UNIT => {
                        let target = SavedUnitId::new(f.read_u32()?);
                        let location = [f.read_u32()?, f.read_u32()?, f.read_u32()?];
                        let tile = [f.read_i32()?, f.read_i32()?];
                        let sidestep = f.read_u32()?;
                        let flags = f.read_u8()?;
                        (
                            Body::Attack(Attack {
                                target,
                                location,
                                tile,
                                sidestep,
                                convert: flags & 8 != 0,
                                player_counted: flags & 16 != 0,
                                nonhuman: flags & 32 != 0,
                            }),
                            flags,
                        )
                    }
                    _ => return Err(Error::Failed),
                };
                let base = GoalBaseSnapshot {
                    id,
                    action,
                    start_time,
                    creation_time,
                    path_attempts,
                    kind,
                    is_active: flags & 1 != 0,
                    b1c: flags & 2 != 0,
                    b1d: flags & 4 != 0,
                };
                entries.push(Entry { base, body, current: flags & 64 != 0, active: flags & 128 != 0 });
            }
            queues.insert(key, entries);
        }
        let saved = Self { counter, queues };
        if !saved.present() || tagged != saved.has_attacks() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}
