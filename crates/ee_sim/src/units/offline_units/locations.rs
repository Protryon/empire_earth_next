//! Owned location orders without target references or group paths. Queue
//! membership owns each goal once. The current and active links are aliases
//! into the main queue and can differ across an automatic waypoint.
use super::{Row, UnitArchive};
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

#[derive(Clone, Debug, PartialEq)]
struct Location {
    base: GoalBaseSnapshot,
    body: EeUnitsLocationGoal,
    current: bool,
    active: bool,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub(super) struct Locations {
    counter: u32,
    queues: BTreeMap<(SavedUnitId, usize), Vec<Location>>,
}

impl Locations {
    pub(super) fn present(&self) -> bool {
        self.counter != 0 || !self.queues.is_empty()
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
            let key = ids.resolve(unit_id).map_err(|_| "missing location owner")?;
            let u = world.units().get(key).ok_or("missing unit")?;
            let mut current = u.complex.mGoalState;
            let mut active = u.complex.mActiveGoal;
            for index in 0..idle.orders.queue_count() {
                let queue = u.owned_goal_queue(index).ok_or("foreign goal queue")?;
                if queue.goals.is_empty() {
                    continue;
                }
                if !full {
                    return Err("location queues require a complete roster");
                }
                let mut entries = Vec::new();
                for &raw in &queue.goals {
                    let key = GoalId::from_raw(raw).ok_or("invalid queued goal")?;
                    let goal = world.goals().get(key).ok_or("missing queued goal")?;
                    let GoalKind::Location(body) = &goal.state else { return Err("unsupported queued goal") };
                    if goal.kind != GOAL_LOCATION || body.group_movement || body.group_path_state != 0 {
                        return Err("unsupported location links");
                    }
                    let base = goal_base_in(world, raw).ok_or("missing goal base")?;
                    entries.push(Location {
                        base,
                        body: *body,
                        current: current == Some(key),
                        active: active == Some(key),
                    });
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
                let goal = entry.body;
                // A rewound counter would give the next order an existing ID.
                // Wrapped goal sequences need a separate representation.
                if entry.base.id == 0
                    || entry.base.id > self.counter
                    || !ids.insert(entry.base.id)
                    || !goal.location.into_iter().all(f32::is_finite)
                    || !goal.yaw.is_finite()
                {
                    return Err("duplicate or invalid location goal");
                }
                if (entry.current && (index != 0 || position != 0))
                    || (entry.active && (index != 0 || goal.auto_waypoint || active))
                {
                    return Err("invalid location link");
                }
                active |= entry.active;
            }
        }
        Ok(())
    }

    pub(super) fn accepts(&self, previous: &Self) -> bool {
        previous.queues.iter().all(|(key, entries)| {
            self.queues
                .get(key)
                .is_some_and(|saved| entries.iter().map(|e| e.base.id).eq(saved.iter().map(|e| e.base.id)))
        })
    }

    pub(super) fn apply(&self, world: &mut World, ids: &UnitsById) {
        for (&(owner, index), entries) in &self.queues {
            let key = ids.resolve(owner).expect("validated owner");
            for (position, entry) in entries.iter().enumerate() {
                let prior = world.units().get(key).unwrap().owned_goal_queue(index).unwrap().goal(position);
                let base = entry.base;
                let id = if let Some(raw) = prior {
                    GoalId::from_raw(raw).expect("validated location")
                } else {
                    let goal = world.goals_mut().alloc(GOAL_LOCATION, base.b1c, base.creation_time);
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
                *world.goals_mut().get_mut(id).expect("owned goal") = Goal {
                    is_active: base.is_active,
                    kind: GOAL_LOCATION,
                    action: base.action,
                    start_time: base.start_time,
                    creation_time: base.creation_time,
                    id: base.id,
                    path_attempts: base.path_attempts,
                    b1c: base.b1c,
                    b1d: base.b1d,
                    state: GoalKind::Location(entry.body),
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
        f.write_u32(self.counter)?;
        f.write_u32(self.queues.len().try_into().map_err(|_| Error::Failed)?)?;
        for (&(unit, index), queue) in &self.queues {
            f.write_u32(unit.raw())?;
            f.write_u32(index.try_into().map_err(|_| Error::Failed)?)?;
            f.write_u32(queue.len().try_into().map_err(|_| Error::Failed)?)?;
            for entry in queue {
                let b = entry.base;
                let g = entry.body;
                f.write_u32(b.id)?;
                f.write_u32(b.action)?;
                f.write_u32(b.start_time)?;
                f.write_u32(b.creation_time)?;
                f.write_i32(b.path_attempts)?;
                for v in g.location {
                    f.write_f32(v)?;
                }
                f.write_f32(g.yaw)?;
                f.write_u8(
                    u8::from(b.is_active)
                        | u8::from(b.b1c) << 1
                        | u8::from(b.b1d) << 2
                        | u8::from(g.forced_move) << 3
                        | u8::from(g.should_face) << 4
                        | u8::from(g.auto_waypoint) << 5
                        | u8::from(entry.current) << 6
                        | u8::from(entry.active) << 7,
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn read(f: &mut MemoryBuffer) -> Result<Self> {
        let counter = f.read_u32()?;
        let mut queues = BTreeMap::new();
        for _ in 0..f.read_u32()? {
            let key = (SavedUnitId::new(f.read_u32()?), f.read_u32()? as usize);
            if queues.last_key_value().is_some_and(|(last, _)| *last >= key) {
                return Err(Error::Failed);
            }
            let mut entries = Vec::new();
            for _ in 0..f.read_u32()? {
                let id = f.read_u32()?;
                let action = f.read_u32()?;
                let start_time = f.read_u32()?;
                let creation_time = f.read_u32()?;
                let path_attempts = f.read_i32()?;
                let location = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
                let yaw = f.read_f32()?;
                let flags = f.read_u8()?;
                let base = GoalBaseSnapshot {
                    id,
                    action,
                    start_time,
                    creation_time,
                    path_attempts,
                    kind: GOAL_LOCATION,
                    is_active: flags & 1 != 0,
                    b1c: flags & 2 != 0,
                    b1d: flags & 4 != 0,
                };
                let body = EeUnitsLocationGoal {
                    location,
                    yaw,
                    forced_move: flags & 8 != 0,
                    should_face: flags & 16 != 0,
                    auto_waypoint: flags & 32 != 0,
                    ..Default::default()
                };
                entries.push(Location { base, body, current: flags & 64 != 0, active: flags & 128 != 0 });
            }
            queues.insert(key, entries);
        }
        let saved = Self { counter, queues };
        if !saved.present() {
            return Err(Error::Failed);
        }
        Ok(saved)
    }
}
