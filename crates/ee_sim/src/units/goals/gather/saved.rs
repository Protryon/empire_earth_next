//! The goal in a saved game and in the dumps.

use super::*;

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

fn id_or(unit: Held, none: u32, host: &mut dyn GatherHost, sim_world: &crate::World) -> u32 {
    match unit {
        Held::Object(u) => host.unit_id(u, sim_world),
        _ => none,
    }
}

/// The checksum after the base goal's: the waiting area's and destination's bits, the ids, the flags.
pub fn checksum(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) -> i64 {
    checksum_of(state(host, goal, sim_world), |held| id_or(held, 0, host, sim_world))
}

pub(in crate::units) fn checksum_of(g: Gather, mut id: impl FnMut(Held) -> u32) -> i64 {
    let mut sum = 0i32;
    for v in g.waiting_area.iter().chain(g.destination.iter()) {
        sum = sum.wrapping_add(bits(*v));
    }
    sum = sum.wrapping_add(id(g.resource) as i32);
    sum = sum.wrapping_add(id(g.storage) as i32);
    sum = sum.wrapping_add(i32::from(g.waiting)).wrapping_add(i32::from(g.gathering));
    i64::from(sum)
}

/// The out-of-synch dump.
pub fn dump(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) {
    let g = state(host, goal, sim_world);
    let p = "OUT OF SYNCH DUMP:  EEUGGather - ";
    for (name, point) in [("Waiting Area", g.waiting_area), ("Actual Destination", g.destination)] {
        for (axis, v) in ["X", "Y", "Z"].iter().zip(point) {
            host.append(&format!("{p}{name} {axis}: {:6.6}\n", f64::from(v)));
        }
    }
    let r = id_or(g.resource, u32::MAX, host, sim_world);
    host.append(&format!("{p}Resource Target ID: #{}\n", hex8(r)));
    let s = id_or(g.storage, u32::MAX, host, sim_world);
    host.append(&format!("{p}Storage Target ID: #{}\n", hex8(s)));
    host.append(&format!("{p}Gathering Flag {}\n", i32::from(g.gathering)));
    host.append(&format!("{p}Waiting Flag {}\n", i32::from(g.waiting)));
}

/// `GetDebugLine`: "gather" or "dropoff", the resource's id and tile (its type and amount when gathering).
pub fn debug_line(goal: GoalId, host: &mut dyn GatherHost, sim_world: &crate::World) {
    let g = state(host, goal, sim_world);
    host.append(if g.gathering { "gather" } else { "dropoff" });
    if let Held::Object(r) = g.resource {
        let id = host.unit_id(r, sim_world) & 0xff_ffff;
        let u = host.build_unit(Some(r), sim_world);
        if g.gathering {
            host.append(&format!(
                "(uid {id}, at {},{}, type {}, amount {})",
                u.tile_x,
                u.tile_y,
                u.resource_type.raw(),
                u.resource_amount
            ));
        } else {
            host.append(&format!("(uid {id}, at {},{})", u.tile_x, u.tile_y));
        }
    }
    host.append(":");
}

fn save_point(p: [f32; 3], host: &mut dyn GatherHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p {
        let result = host.write_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

fn load_point(p: &mut [f32; 3], host: &mut dyn GatherHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    for v in p.iter_mut() {
        let result = host.read_f32(v);
        if result != 0 {
            return result;
        }
    }
    0
}

/// `Save`'s part after the base goal's: the resource's and storage's ids (-1 out of the world before 0.272), the
/// gathering flag, the waiting area, the waiting flag, the destination; the first failing status.
pub fn save(goal: GoalId, major: u32, minor: u32, host: &mut dyn GatherHost, sim_world: &crate::World) -> i32 {
    let g = state(host, goal, sim_world);
    let ghosts = major > 0 || minor >= VERSION_GHOST_RESOURCES;
    let mut ids = [u32::MAX; 2];
    for (k, unit) in [g.resource, g.storage].into_iter().enumerate() {
        if let Held::Object(u) = unit {
            if host.unit_valid(u, sim_world) || ghosts {
                ids[k] = host.unit_id(u, sim_world);
            }
        }
    }
    let mut result = host.write_u32(ids[0]);
    if result != 0 {
        return result;
    }
    result = host.write_u32(ids[1]);
    if result != 0 {
        return result;
    }
    result = host.write_bool(g.gathering);
    if result != 0 {
        return result;
    }
    result = save_point(g.waiting_area, host);
    if result != 0 {
        return result;
    }
    result = host.write_bool(g.waiting);
    if result == 0 {
        result = save_point(g.destination, host);
    }
    result
}

/// `Load`'s part after the base goal's (the ids resolved by `repair`).
pub fn load(goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, host, sim_world)
}

pub(in crate::units) fn load_state(
    mut g: Gather,
    goal: GoalId,
    host: &mut dyn GatherHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut id = 0u32;
    let mut result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    g.resource = Held::Saved(id);
    put_for(host, goal, g, sim_world);
    result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    g.storage = Held::Saved(id);
    put_for(host, goal, g, sim_world);
    result = host.read_bool(&mut g.gathering);
    if result == 0 {
        result = load_point(&mut g.waiting_area, host);
    }
    if result == 0 {
        result = host.read_bool(&mut g.waiting);
        if result == 0 {
            result = load_point(&mut g.destination, host);
        }
    }
    put_for(host, goal, g, sim_world);
    result
}

/// `RepairPointers`: the resource and the storage from their ids (or their loaded ghosts), referenced; 3 when one is
/// gone (a missing resource leaves the storage cleared).
pub fn repair(goal: GoalId, host: &mut dyn GatherHost, sim_world: &mut crate::World) -> i32 {
    let g = state(host, goal, sim_world);
    let mut result = 0;
    let id = g.resource.saved_id();
    if id != u32::MAX {
        let r = host.restore_target(goal, SavedTarget::Resource(id), sim_world);
        if let Some(r) = r {
            host.reference(r, sim_world);
        } else {
            result = 3;
        }
    } else {
        Edit::NoResource.apply_for(host, goal, sim_world);
    }
    let id = g.storage.saved_id();
    if result == 0 && id != u32::MAX {
        let s = host.restore_target(goal, SavedTarget::Storage(id), sim_world);
        if let Some(s) = s {
            host.reference(s, sim_world);
        } else {
            result = 3;
        }
    } else {
        Edit::Storage(Held::None).apply_for(host, goal, sim_world);
    }
    result
}

/// `Start`: to the waiting area with a resource, else idle.
pub(super) fn start(g: Gather, unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &mut crate::World) {
    let action = if g.resource.object().is_some() {
        EEUnitActionID::kActionMoveToWaitingArea
    } else {
        EEUnitActionID::kActionIdle
    };
    host.start_action(unit, action, sim_world);
}

/// `Suits`: citizens only
pub(super) fn suits(unit: UnitHandle, host: &mut dyn GatherHost, sim_world: &crate::World) -> bool {
    let category = host.build_unit(Some(unit), sim_world).category;
    category == EEUnitCategory::kUnitCategoryLandCitizen || category == EEUnitCategory::kUnitCategoryNavalCitizen
}

/// Only operations whose state is read *before* the first host call may
/// take their snapshot when resolving the kind. Step and serialization,
/// for example, must still read the live state after their callbacks.
pub(in crate::units) enum GatherRead {
    Clone,
    Evaluate,
    Work,
    Start,
    StartAction,
    Location,
}

impl GatherRead {
    pub(in crate::units) fn for_action(action: GoalAction) -> Option<Self> {
        Some(match action {
            GoalAction::Clone => Self::Clone,
            GoalAction::Evaluate => Self::Evaluate,
            GoalAction::Work => Self::Work,
            GoalAction::Start => Self::Start,
            GoalAction::StartAction => Self::StartAction,
            GoalAction::Location => Self::Location,
            _ => return None,
        })
    }

    pub(in crate::units) fn run(
        self,
        g: Gather,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn GatherHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match (self, args.unit()) {
            (Self::Clone, _) => {
                let copy = host.new_goal(EEUnitGoalKind::kGoalGather, args.copy(), sim_world);
                create(copy, g.resource.object(), g.storage.object(), host, sim_world);
                Edit::CopyMotion(g).apply_for(host, copy, sim_world);
                io.goal = Some(copy);
            }
            (Self::Evaluate, Some(unit)) => return i64::from(evaluate_state(g, unit, args.event(), host, sim_world)),
            (Self::Work, Some(unit)) => {
                if let Some(r) = g.resource.object() {
                    host.gather_work(unit, Some(r), sim_world);
                }
            }
            (Self::Start, Some(unit)) => start(g, unit, host, sim_world),
            (Self::StartAction, _) => return start_action(g) as i64,
            (Self::Evaluate | Self::Work | Self::Start, None) => {}
            (Self::Location, _) => io.f[..3].copy_from_slice(&location(g)),
        }
        0
    }
}
