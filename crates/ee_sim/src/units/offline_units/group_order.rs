//! Orders owned by the group itself, independent of cloned per-unit goals.
//! Live path requests and their intermediate destination maps require a path
//! manager checkpoint and are rejected by the enclosing group snapshot.
use crate::{
    units::{
        ag_fields::EeUnitsActiveGroupFields,
        goal_obj::{goal_base_in, GoalBaseSnapshot},
        location::{EeUnitsLocationGoal, GOAL_LOCATION},
    },
    world::{Goal, GoalKind},
    World,
};
use ee_base::fs::{Error, FsFile, FsWrite, MemoryBuffer};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct GroupOrder {
    pub fields: EeUnitsActiveGroupFields,
    goal: Option<(GoalBaseSnapshot, EeUnitsLocationGoal)>,
}

impl GroupOrder {
    pub fn capture(w: &World, fields: EeUnitsActiveGroupFields, key: u64) -> Result<Self, &'static str> {
        let goal = if key == 0 {
            None
        } else {
            let base = goal_base_in(w, key).ok_or("missing group goal")?;
            match &w.goals().get_raw(key).unwrap().state {
                GoalKind::Location(g) if base.kind == GOAL_LOCATION => Some((base, *g)),
                _ => return Err("unsupported group goal"),
            }
        };
        Ok(Self { fields, goal })
    }
    pub fn id(&self) -> Option<u32> {
        self.goal.map(|(b, _)| b.id)
    }
    pub fn valid(&self) -> bool {
        self.fields.values().into_iter().all(f32::is_finite)
            && self.goal.is_none_or(|(_, g)| g.location.into_iter().all(f32::is_finite) && g.yaw.is_finite())
    }
    pub fn bind(&self, w: &mut World) -> u64 {
        let Some((b, location)) = self.goal else { return 0 };
        let key = w.goals_mut().alloc(b.kind, b.b1c, b.creation_time);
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
            state: GoalKind::Location(location),
        };
        key.to_raw()
    }

    pub fn write(&self, f: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        let a = self.fields;
        f.write_i32(a.mAction)?;
        for value in a.values() {
            f.write_f32(value)?;
        }
        for flag in [a.mIsFinished, a.mIsQueued, a.mMovesTogether, a.mIsSpecialAttack, self.goal.is_some()] {
            f.write_u8(u8::from(flag))?;
        }
        if let Some((b, g)) = self.goal {
            for v in [b.id, b.action, b.start_time, b.creation_time] {
                f.write_u32(v)?;
            }
            f.write_i32(b.path_attempts)?;
            for value in g.location {
                f.write_f32(value)?;
            }
            f.write_f32(g.yaw)?;
            for flag in [b.is_active, b.b1c, b.b1d, g.forced_move, g.should_face, g.auto_waypoint, g.group_movement] {
                f.write_u8(u8::from(flag))?;
            }
            f.write_u8(g.group_path_state)?;
        }
        Ok(())
    }

    pub fn read(f: &mut MemoryBuffer) -> ee_base::fs::Result<Self> {
        fn flag(f: &mut MemoryBuffer) -> ee_base::fs::Result<bool> {
            match f.read_u8()? {
                0 => Ok(false),
                1 => Ok(true),
                _ => Err(Error::Failed),
            }
        }
        let action = f.read_i32()?;
        let mut values = [0.; 17];
        for v in &mut values {
            *v = f.read_f32()?;
        }
        let mut fields = EeUnitsActiveGroupFields {
            mAction: action,
            mIsFinished: flag(f)?,
            mIsQueued: flag(f)?,
            mMovesTogether: flag(f)?,
            mIsSpecialAttack: flag(f)?,
            ..Default::default()
        };
        fields.set_values(&values);
        let goal = if flag(f)? {
            let id = f.read_u32()?;
            let action = f.read_u32()?;
            let start_time = f.read_u32()?;
            let creation_time = f.read_u32()?;
            let path_attempts = f.read_i32()?;
            let location = [f.read_f32()?, f.read_f32()?, f.read_f32()?];
            let yaw = f.read_f32()?;
            let base = GoalBaseSnapshot {
                kind: GOAL_LOCATION,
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
                EeUnitsLocationGoal {
                    location,
                    yaw,
                    forced_move: flag(f)?,
                    should_face: flag(f)?,
                    auto_waypoint: flag(f)?,
                    group_movement: flag(f)?,
                    group_path_state: f.read_u8()?,
                },
            ))
        } else {
            None
        };
        Ok(Self { fields, goal })
    }
}
