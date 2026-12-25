//! Orders owned by the group itself, independent of cloned per-unit goals.
//! Reserved destinations are keyed by saved unit ID. Outstanding path requests
//! require a manager checkpoint and are rejected by the enclosing snapshot.
use super::{attacks::Attack, gather::GatherOrder, patrol_goal::PatrolGoal};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::{
    combat::goal_objects::GroundGoal,
    ids::SavedUnitId,
    units::{
        ag_fields::EeUnitsActiveGroupFields,
        explore::Explore,
        goal_obj::{goal_base_in, GoalBaseSnapshot},
        location::EeUnitsLocationGoal,
    },
    world::{group::Group, unit::UnitsById, Goal, GoalKind},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
enum Plan {
    Location(EeUnitsLocationGoal),
    Explore(Explore),
    Attack(Attack),
    Ground(GroundGoal),
    Patrol(PatrolGoal),
    Gather(GatherOrder),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GroupOrder {
    pub fields: EeUnitsActiveGroupFields,
    pub destinations: BTreeMap<u32, [f32; 3]>,
    goal: Option<(GoalBaseSnapshot, Plan)>,
}

impl GroupOrder {
    pub fn capture(w: &World, group: &Group, ids: &UnitsById) -> Result<Self, &'static str> {
        let key = group.goal;
        let goal = if key.is_none() {
            None
        } else {
            let base = goal_base_in(w, key).ok_or("missing group goal")?;
            match &w.goals().get(key).unwrap().state {
                GoalKind::Location(g) if base.kind == EEUnitGoalKind::kGoalLocation => Some((base, Plan::Location(*g))),
                GoalKind::Explore(g) if base.kind == EEUnitGoalKind::kGoalExplore => {
                    Some((base, Plan::Explore(g.clone())))
                }
                GoalKind::Gather(g) if base.kind == EEUnitGoalKind::kGoalGather => {
                    Some((base, Plan::Gather(GatherOrder::capture(w, ids, *g)?)))
                }
                GoalKind::Patrol(p) if base.kind == EEUnitGoalKind::kGoalPatrol => {
                    Some((base, Plan::Patrol(PatrolGoal::capture(w, ids, *p)?)))
                }
                GoalKind::AttackGround(g) if base.kind == EEUnitGoalKind::kGoalAttackGround => {
                    Some((base, Plan::Ground(*g)))
                }
                GoalKind::AttackUnit(g) if base.kind == EEUnitGoalKind::kGoalAttackUnit && g.attacker.is_none() => {
                    let actor = *group.units.first().ok_or("empty group attack")?;
                    Some((base, Plan::Attack(Attack::for_actor(w, ids, Some(actor), *g)?)))
                }
                _ => return Err("unsupported group goal"),
            }
        };
        Ok(Self { fields: group.fields, goal, destinations: group.destinations.clone() })
    }
    pub fn targets(&self) -> impl Iterator<Item = SavedUnitId> {
        self.gather_targets().chain(self.attack().map(|a| a.target))
    }

    pub fn gather_targets(&self) -> impl Iterator<Item = SavedUnitId> {
        match self.goal {
            Some((_, Plan::Gather(order))) => order.links,
            _ => [None; 2],
        }
        .into_iter()
        .flatten()
    }

    pub fn attack(&self) -> Option<Attack> {
        match self.goal {
            Some((_, Plan::Attack(a))) => Some(a),
            _ => None,
        }
    }
    pub fn patrol(&self) -> Option<PatrolGoal> {
        match self.goal {
            Some((_, Plan::Patrol(p))) => Some(p),
            _ => None,
        }
    }
    pub fn id(&self) -> Option<u32> {
        self.goal.as_ref().map(|(b, _)| b.id)
    }
    pub fn valid(&self, members: &[SavedUnitId], finished: bool) -> bool {
        if self.fields.is_finished != finished || finished && self.goal.is_some() {
            return false;
        }
        if !self.destinations.is_empty() {
            let allowed = members.iter().map(|id| id.raw()).collect::<BTreeSet<_>>();
            if self.destinations.iter().any(|(key, p)| !allowed.contains(key) || !p.iter().all(|x| x.is_finite())) {
                return false;
            }
        }
        self.fields.values().into_iter().all(f32::is_finite)
            && self.goal.as_ref().is_none_or(|(_, plan)| match plan {
                Plan::Location(g) => g.location.into_iter().all(f32::is_finite) && g.yaw.is_finite(),
                Plan::Explore(_) | Plan::Patrol(_) => true,
                Plan::Gather(g) => {
                    g.validate().is_ok() && !g.links.into_iter().flatten().any(|id| members.contains(&id))
                }
                Plan::Ground(g) => g.target.map(f32::from_bits).into_iter().all(f32::is_finite),
                Plan::Attack(a) => {
                    !members.is_empty()
                        && !members.contains(&a.target)
                        && a.location.map(f32::from_bits).into_iter().all(f32::is_finite)
                }
            })
    }
    pub fn bind(&self, w: &mut World, ids: &UnitsById, members: &[SavedUnitId]) -> Option<crate::ids::GoalId> {
        let (b, plan) = self.goal.as_ref()?;
        let key = w.goals_mut().alloc(b.kind, b.b1c, b.creation_time);
        let state = match plan {
            Plan::Location(g) => GoalKind::Location(*g),
            Plan::Explore(g) => GoalKind::Explore(g.clone()),
            Plan::Ground(g) => GoalKind::AttackGround(*g),
            Plan::Gather(g) => GoalKind::Gather(g.bind(w, ids, true)),
            Plan::Patrol(p) => GoalKind::Patrol(p.bind(w, ids, true)),
            Plan::Attack(a) => {
                let actor = w.units().key_of(ids.resolve(members[0]).unwrap()).unwrap();
                let mut goal = a.bind(w, ids, Some(actor), true);
                goal.attacker = None;
                GoalKind::AttackUnit(goal)
            }
        };
        *w.goals_mut().get_mut(key).unwrap() = Goal {
            is_active: b.is_active,
            kind: b.kind,
            action: b.action,
            start_time: b.start_time,
            creation_time: b.creation_time,
            id: b.id,
            path_attempts: b.path_attempts,
            b1c: b.b1c,
            b1d: b.b1d,
            state,
        };
        Some(key)
    }

    pub fn write(&self, f: &mut MemoryBuffer, extended: bool) -> ee_base::fs::Result<()> {
        let a = self.fields;
        f.write_i32(a.action as i32)?;
        for value in a.values() {
            f.write_f32(value)?;
        }
        for flag in [a.is_finished, a.is_queued, a.moves_together, a.is_special_attack] {
            f.write_u8(u8::from(flag))?;
        }
        // The former presence byte remains zero or one for existing saves.
        f.write_u8(match self.goal {
            None => 0,
            Some((_, Plan::Location(_))) => 1,
            Some((_, Plan::Explore(_))) => 2,
            Some((_, Plan::Attack(_))) => 3,
            Some((_, Plan::Ground(_))) => 4,
            Some((_, Plan::Patrol(_))) => 5,
            Some((_, Plan::Gather(_))) => 6,
        })?;
        if let Some((b, ref plan)) = self.goal {
            for v in [b.id, b.action as u32, b.start_time, b.creation_time] {
                f.write_u32(v)?;
            }
            f.write_i32(b.path_attempts)?;
            if let Plan::Location(g) = plan {
                for value in g.location {
                    f.write_f32(value)?;
                }
                f.write_f32(g.yaw)?;
            }
            for flag in [b.is_active, b.b1c, b.b1d] {
                f.write_u8(u8::from(flag))?;
            }
            match plan {
                Plan::Location(g) => {
                    for flag in [g.forced_move, g.should_face, g.auto_waypoint, g.group_movement] {
                        f.write_u8(u8::from(flag))?;
                    }
                    f.write_u8(g.group_path_state)?;
                }
                Plan::Explore(search) => search.write_checkpoint(f)?,
                Plan::Patrol(p) => p.write(f)?,
                Plan::Ground(g) => {
                    for value in g.target {
                        f.write_u32(value)?;
                    }
                }
                Plan::Gather(g) => {
                    let flags = g.write(f)?;
                    f.write_u8(flags)?;
                }
                Plan::Attack(a) => {
                    let flags = a.write(f)?;
                    f.write_u8(flags | u8::from(a.projectile) << 6)?;
                }
            }
        }
        if extended {
            f.write_u32(self.destinations.len() as u32)?;
            for (&id, p) in &self.destinations {
                f.write_u32(id)?;
                for &v in p {
                    f.write_f32(v)?;
                }
            }
        }
        Ok(())
    }

    pub fn read(f: &mut MemoryBuffer, extended: bool, rows: usize) -> ee_base::fs::Result<Self> {
        fn flag(f: &mut MemoryBuffer) -> ee_base::fs::Result<bool> {
            match f.read_u8()? {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(Error::Failed),
            }
        }
        let action = EEUnitActionID::from_id(f.read_u32()?).ok_or(Error::Failed)?;
        let mut values = [0.; 17];
        for v in &mut values {
            *v = f.read_f32()?;
        }
        let mut fields = EeUnitsActiveGroupFields {
            action,
            is_finished: flag(f)?,
            is_queued: flag(f)?,
            moves_together: flag(f)?,
            is_special_attack: flag(f)?,
            ..Default::default()
        };
        fields.set_values(&values);
        let tag = f.read_u8()?;
        let goal = if tag != 0 {
            let id = f.read_u32()?;
            let action = EEUnitActionID::from_id(f.read_u32()?).ok_or(Error::Failed)?;
            let start_time = f.read_u32()?;
            let creation_time = f.read_u32()?;
            let path_attempts = f.read_i32()?;
            let point = match tag {
                1 => Some(([f.read_f32()?, f.read_f32()?, f.read_f32()?], f.read_f32()?)),
                2..=6 => None,
                _ => return Err(Error::Failed),
            };
            let base = GoalBaseSnapshot {
                kind: match tag {
                    1 => EEUnitGoalKind::kGoalLocation,
                    2 => EEUnitGoalKind::kGoalExplore,
                    3 => EEUnitGoalKind::kGoalAttackUnit,
                    4 => EEUnitGoalKind::kGoalAttackGround,
                    5 => EEUnitGoalKind::kGoalPatrol,
                    _ => EEUnitGoalKind::kGoalGather,
                },
                id,
                action,
                start_time,
                creation_time,
                path_attempts,
                is_active: flag(f)?,
                b1c: flag(f)?,
                b1d: flag(f)?,
            };
            Some((
                base,
                if let Some((location, yaw)) = point {
                    Plan::Location(EeUnitsLocationGoal {
                        location,
                        yaw,
                        forced_move: flag(f)?,
                        should_face: flag(f)?,
                        auto_waypoint: flag(f)?,
                        group_movement: flag(f)?,
                        group_path_state: f.read_u8()?,
                    })
                } else if tag == 2 {
                    Plan::Explore(Explore::read_checkpoint(f)?)
                } else if tag == 6 {
                    let (g, flags) = GatherOrder::read(f)?;
                    if flags & !0x18 != 0 {
                        return Err(Error::Failed);
                    }
                    Plan::Gather(g)
                } else if tag == 5 {
                    Plan::Patrol(PatrolGoal::read(f)?)
                } else if tag == 4 {
                    Plan::Ground(GroundGoal { target: [f.read_u32()?, f.read_u32()?, f.read_u32()?] })
                } else {
                    let (mut a, flags) = Attack::read(f)?;
                    a.projectile = flags & 64 != 0;
                    if flags & !0x78 != 0 {
                        return Err(Error::Failed);
                    }
                    Plan::Attack(a)
                },
            ))
        } else {
            None
        };
        let mut destinations = BTreeMap::new();
        if extended {
            let n = f.read_u32()? as usize;
            if n > rows {
                return Err(Error::Failed);
            }
            for _ in 0..n {
                let key = f.read_u32()?;
                if destinations.last_key_value().is_some_and(|(&previous, _)| previous >= key) {
                    return Err(Error::Failed);
                }
                destinations.insert(key, [f.read_f32()?, f.read_f32()?, f.read_f32()?]);
            }
        }
        Ok(Self { fields, goal, destinations })
    }
}
