//! The goal in a saved game and in the dumps.

use super::*;

fn bits(v: f32) -> i32 {
    v.to_bits() as i32
}

/// The checksum after the base goal's: the site's bits, the player, the building, class and technology ids, the
/// size, the first tick's amount and the flags.
pub fn checksum(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) -> i64 {
    host.identity(goal, sim_world).checksum()
}

impl BuildIdentity {
    pub(in crate::units) fn checksum(self) -> i64 {
        let BuildIdentity { state: b, player, target, class_type, node } = self;
        let target = target.unwrap_or(0) as i32;
        let mut sum = bits(b.location[0]);
        for v in [b.location[1], b.location[2], b.center[0]] {
            sum = sum.wrapping_add(bits(v));
        }
        sum = sum.wrapping_add(bits(b.center[1]).wrapping_add(player));
        for v in [
            target,
            TechnologyId::to_record(b.technology),
            b.target_type.raw().into(),
            b.scale,
            b.first_tick_amount,
            class_type,
            i32::from(b.worker_counted),
            i32::from(b.first_tick_adjusted),
            i32::from(b.repair),
            node,
        ] {
            sum = sum.wrapping_add(v);
        }
        i64::from(sum)
    }

    pub(in crate::units) fn dump(self, host: &mut dyn BuildHost) {
        let BuildIdentity { state: b, player, target, class_type, node } = self;
        let g = "OUT OF SYNCH DUMP:  EEUGBuildRepair";
        let [x, y, z] = b.location.map(f64::from);
        host.append(&format!("{g} Target Location ({x:6.6}, {y:6.6}, {z:6.6})\n"));
        let [x, y, z] = b.center.map(f64::from);
        host.append(&format!("{g} Target Center ({x:6.6}, {y:6.6}, {z:6.6})\n"));
        host.append(&format!("{g} Player Number {player}\n"));
        let id = target.unwrap_or(u32::MAX);
        host.append(&format!("{g} Target Unit ID #{}\n", hex8(id)));
        host.append(&format!("{g} Target Class {class_type}\n"));
        host.append(&format!("{g} Target Tech Tree Node ID {node}\n"));
        host.append(&format!("{g} Target Tech Tree ID {}\n", TechnologyId::to_record(b.technology)));
        host.append(&format!("{g} Target Type {}\n", b.target_type.raw()));
        host.append(&format!("{g} Target Scale {}\n", b.scale));
        host.append(&format!("{g} Amount added to First Tick {}\n", b.first_tick_amount));
        host.append(&format!("{g} Construction Worker Count Incremented Flag Value {}\n", i32::from(b.worker_counted)));
        host.append(&format!("{g} First Tick Adjustment Made Flag Value {}\n", i32::from(b.first_tick_adjusted)));
        host.append(&format!("{g} Is Repair Flag Value {}\n", i32::from(b.repair)));
    }
}

/// The out-of-synch dump.
pub fn dump(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) {
    host.identity(goal, sim_world).dump(host);
}

pub(super) fn flag(value: bool) -> &'static str {
    if value {
        "true"
    } else {
        "false"
    }
}

/// `GetDebugLine`: the site's tile, the building's type and the builder-counted flag.
pub fn debug_line(goal: GoalId, host: &mut dyn BuildHost, sim_world: &crate::World) {
    let b = state(host, goal, sim_world);
    host.append(&format!(
        "build at {},{}, obj {} ({}):",
        um_floor(b.location[0]),
        um_floor(b.location[1]),
        b.target_type.raw(),
        flag(b.worker_counted)
    ));
}

fn save_point(p: [f32; 3], host: &mut dyn BuildHost) -> i32 {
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

fn load_point(p: &mut [f32; 3], host: &mut dyn BuildHost) -> i32 {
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

/// `Save`'s part after the base goal's: the building's id (-1 once gone), the flags, the first tick's amount, the
/// repair flag and, from 0.254, the site and its centre; the first failing status.
pub fn save(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &crate::World) -> i32 {
    let b = state(host, goal, sim_world);
    let id = match b.target {
        Held::Object(t) => host.unit_id(t, sim_world),
        _ => u32::MAX,
    };
    let mut result = host.write_u32(id);
    if result != 0 {
        return result;
    }
    result = host.write_bool(b.worker_counted);
    if result != 0 {
        return result;
    }
    result = host.write_bool(b.first_tick_adjusted);
    if result != 0 {
        return result;
    }
    result = host.write_i32(b.first_tick_amount);
    if result == 0 {
        result = host.write_bool(b.repair);
    }
    if result == 0 && save_has_live_state(major, minor) {
        result = save_point(b.location, host);
        if result == 0 {
            result = save_point(b.center, host);
        }
    }
    result
}

/// `Load`'s part after the base goal's (the building's id resolved by `repair`).
pub fn load(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> i32 {
    load_state(state(host, goal, sim_world), goal, (major, minor), host, sim_world)
}

pub(in crate::units) fn load_state(
    mut b: Build,
    goal: GoalId,
    (major, minor): (u32, u32),
    host: &mut dyn BuildHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut id = 0u32;
    let mut result = host.read_u32(&mut id);
    if result != 0 {
        return result;
    }
    b.target = Held::Saved(id);
    put_for(host, goal, b, sim_world);
    result = host.read_bool(&mut b.worker_counted);
    if result == 0 {
        result = host.read_bool(&mut b.first_tick_adjusted);
    }
    if result == 0 {
        result = host.read_i32(&mut b.first_tick_amount);
        if result == 0 {
            result = host.read_bool(&mut b.repair);
        }
        if result == 0 && save_has_live_state(major, minor) {
            result = load_point(&mut b.location, host);
            if result == 0 {
                result = load_point(&mut b.center, host);
            }
        }
    }
    put_for(host, goal, b, sim_world);
    result
}

/// `RepairPointers`: the building from its id (referenced) and its player, class, technology, node, size and (before
/// 0.254) site; 3 when the building or its technology is missing. Saves up to 0.76 clear the builder-counted flag.
pub fn repair(goal: GoalId, major: u32, minor: u32, host: &mut dyn BuildHost, sim_world: &mut crate::World) -> i32 {
    host.restore_build(goal, (major, minor), sim_world)
}
