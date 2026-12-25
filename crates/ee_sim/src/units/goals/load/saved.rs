//! The goal in a saved game and in the dumps.

use super::*;

/// The checksum's part: the destination's bits, the unit count, the container's id, the tiles, the distance's bits
/// (the garrison's valid flag, cost and upgrade).
pub fn checksum(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) -> i64 {
    state(host, goal, sim_world).map_or(0, |l| manifest_checksum(&l, host, sim_world))
}

fn manifest_checksum(l: &Load, host: &mut dyn LoadHost, sim_world: &crate::World) -> i64 {
    checksum_of(l, |held| match held {
        Held::Object(handle) => host.unit_id(handle, sim_world),
        _ => 0,
    })
}

pub(in crate::units) fn checksum_of(l: &Load, identity: impl FnOnce(Held) -> u32) -> i64 {
    let id = identity(l.container);
    let mut sum = l.destination.iter().fold(0u32, |s, v| s.wrapping_add(v.to_bits()));
    sum = sum.wrapping_add(l.units.len() as u32);
    for v in [l.unit_tile.1, l.unit_tile.0, l.container_tile.1, l.container_tile.0] {
        sum = sum.wrapping_add(v as u32);
    }
    sum = sum.wrapping_add(id).wrapping_add(l.distance.to_bits());
    if l.garrison() {
        sum = sum.wrapping_add(u32::from(l.valid)).wrapping_add(l.cost as u32).wrapping_add(l.upgrade_number() as u32);
    }
    i64::from(sum as i32)
}

/// The out-of-synch dump (the garrison's lines, then the base's).
pub fn dump(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let Some(l) = state(host, goal, sim_world) else { return };
    if l.garrison() {
        let g = "OUT OF SYNCH DUMP:  EEUGLoadGarrison - ";
        host.append(&format!("{g}Garrison upgrade is {}\n", l.upgrade_number()));
        host.append(&format!("{g}Garrison Cost is {}\n", l.cost));
        host.append(&format!("{g}Is Valid is {}\n", i32::from(l.valid)));
    }
    let b = "OUT OF SYNCH DUMP:  EEUGLoadContainer - ";
    for (axis, v) in ["X", "Y", "Z"].iter().zip(l.destination) {
        host.append(&format!("{b}Actual Destination {axis}: {:6.6}\n", f64::from(v)));
    }
    host.append(&format!("{b}Loadable Unit List Size is {}\n", l.units.len()));
    let id = match l.container {
        Held::Object(c) => host.unit_id(c, sim_world),
        _ => u32::MAX,
    };
    host.append(&format!("{b}Container Unit ID is #{}\n", hex8(id)));
    host.append(&format!("{b}Container Rendevous Tile X is {}\n", l.container_tile.0));
    host.append(&format!("{b}Container Rendevous Tile Y is {}\n", l.container_tile.1));
    host.append(&format!("{b}Loadable Unit Rendevous Tile X is {}\n", l.unit_tile.0));
    host.append(&format!("{b}Loadable Unit Rendevous Tile Y is {}\n", l.unit_tile.1));
    host.append(&format!("{b}Minimum Loading Distance Squared is {:6.6}\n", f64::from(l.distance)));
}

/// `GetDebugLine`
pub fn debug_line(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) {
    let garrison = state(host, goal, sim_world).is_some_and(|l| l.garrison());
    host.append(if garrison { "Load Garrison" } else { "Load Transport" });
}

/// `U2DPoint<long>::Save`
fn save_tile(t: Tile, host: &mut dyn LoadHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.write_i32(t.0);
    if result != 0 {
        return result;
    }
    host.write_i32(t.1)
}

/// `U2DPoint<long>::Load` (the fields read so far kept)
fn load_tile(t: &mut Tile, host: &mut dyn LoadHost) -> i32 {
    if !host.file_open() {
        return 4;
    }
    let result = host.read_i32(&mut t.0);
    if result != 0 {
        return result;
    }
    host.read_i32(&mut t.1)
}

/// `GE3DPoint::Save` / `GE2DPoint::Load` and `GE3DPoint::Load` (the axes read so far kept)
fn save_point(p: [f32; 3], host: &mut dyn LoadHost) -> i32 {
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

fn load_point(p: &mut [f32], host: &mut dyn LoadHost) -> i32 {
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

/// `Save`'s part after the base goal's: the container's id, the units' count and ids, the distance, the
/// destination, the two tiles (the garrison's cost, upgrade and valid flag); the first failing status.
pub fn save(goal: GoalId, host: &mut dyn LoadHost, sim_world: &crate::World) -> i32 {
    let Some(l) = state(host, goal, sim_world) else { return 0 };
    // (the original read the container unguarded: a goal whose container was not found on load writes -1)
    let id = match l.container {
        Held::Object(c) => host.unit_id(c, sim_world),
        _ => u32::MAX,
    };
    let mut result = host.write_u32(id);
    if result != 0 {
        return result;
    }
    result = host.write_u32(l.units.len() as u32);
    if result != 0 {
        return result;
    }
    for u in &l.units {
        let id = host.unit_id(*u, sim_world);
        result = host.write_u32(id);
        if result != 0 {
            return result;
        }
    }
    result = host.write_f32(l.distance);
    if result != 0 {
        return result;
    }
    result = save_point(l.destination, host);
    if result != 0 {
        return result;
    }
    result = save_tile(l.container_tile, host);
    if result == 0 {
        result = save_tile(l.unit_tile, host);
    }
    if result != 0 || !l.garrison() {
        return result;
    }
    result = host.write_i32(l.cost);
    if result != 0 {
        return result;
    }
    result = host.write_i32(l.upgrade_number());
    if result == 0 {
        result = host.write_bool(l.valid);
    }
    result
}

/// `Load`'s part after the base goal's: the container's and units' ids (resolved by `repair`), the distance, and
/// before 0.221 one point for both tiles (floored) then the destination, after it the destination and the two
/// tiles (the garrison's cost, upgrade and valid flag); the first failing status.
pub fn load(
    goal: GoalId,
    kind: EEUnitGoalKind,
    version: SaveVersion,
    host: &mut dyn LoadHost,
    sim_world: &mut crate::World,
) -> i32 {
    let mut id = u32::MAX;
    let mut result = host.read_u32(&mut id);
    set_container(host, goal, kind, Held::Saved(id), sim_world);
    if result == 0 {
        let mut count = 0u32;
        result = host.read_u32(&mut count);
        if result == 0 {
            clear_units(goal, host, sim_world);
            let mut l = state_or(host, goal, kind, sim_world);
            for _ in 0..count {
                if result != 0 {
                    break;
                }
                let mut id = u32::MAX;
                result = host.read_u32(&mut id);
                if result == 0 {
                    l.unit_ids.push(id);
                }
            }
            if result == 0 {
                result = host.read_f32(&mut l.distance);
            }
            put_for(host, goal, l, sim_world);
        }
    }
    let mut l = state_or(host, goal, kind, sim_world);
    if version < SaveVersion::minor(VERSION_TWO_TILES) {
        if result == 0 {
            let mut point = [0.0f32; 2];
            result = load_point(&mut point, host);
            l.container_tile = (um_floor(point[0]), um_floor(point[1]));
            l.unit_tile = l.container_tile;
            if result == 0 {
                result = load_point(&mut l.destination, host);
            }
        }
    } else if result == 0 {
        result = load_point(&mut l.destination, host);
        if result == 0 {
            result = load_tile(&mut l.container_tile, host);
            if result == 0 {
                result = load_tile(&mut l.unit_tile, host);
            }
        }
    }
    if result == 0 && l.garrison() {
        result = host.read_i32(&mut l.cost);
        if result == 0 {
            let mut upgrade = l.upgrade_number();
            result = host.read_i32(&mut upgrade);
            l.upgrade = Load::upgrade_from_number(upgrade);
            if result == 0 {
                result = host.read_bool(&mut l.valid);
            }
        }
    }
    put_for(host, goal, l, sim_world);
    result
}

/// `RepairPointers`: the container from its id (the unit's complex unit, referenced) and the units found (their
/// complex units, added); 3 and no container when it is gone. The ids are forgotten.
pub fn repair(goal: GoalId, kind: EEUnitGoalKind, host: &mut dyn LoadHost, sim_world: &mut crate::World) -> i32 {
    host.restore_manifest(goal, kind, sim_world)
}

/// New and saved manifests only acquire references. No unit destruction or callbacks
/// can occur between publishing the container and adding its passengers.
pub(in crate::units) struct ManifestKey {
    pub(in crate::units) goal: GoalId,
    pub(in crate::units) kind: EEUnitGoalKind,
}

pub(super) trait ManifestLinks {
    fn resolve(&mut self, id: u32) -> Option<UnitHandle>;
    fn install(&mut self, goal: GoalId, state: Load);
    fn retain(&mut self, unit: UnitHandle);
    fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle);
}

impl ManifestLinks for crate::World {
    fn resolve(&mut self, id: u32) -> Option<UnitHandle> {
        super::super::rust_goal::saved_complex(self, id)
    }
    fn install(&mut self, goal: GoalId, state: Load) {
        Edit::Replace(state).apply_in(self.goals_mut(), goal);
    }
    fn retain(&mut self, unit: UnitHandle) {
        if let Some(id) = self.units().id_of_handle(unit) {
            self.units_mut().add_holder(id);
        }
    }
    fn board(&mut self, manifest: &ManifestKey, unit: UnitHandle) {
        if let GoalEffect::Reference(handle) =
            (Edit::Add { kind: manifest.kind, unit }).apply_in(self.goals_mut(), manifest.goal)
        {
            self.retain(handle);
        }
    }
}

impl super::super::goal_obj::GoalMutation for ManifestKey {
    type Pending = i32;
    fn prepare_in(self, world: &mut crate::World) -> i32 {
        let load = state_in(world, self.goal).map(Arc::unwrap_or_clone).unwrap_or_else(|| Load::empty(self.kind));
        self.link(load, world)
    }
}

impl ManifestKey {
    pub(super) fn link(self, mut load: Load, links: &mut impl ManifestLinks) -> i32 {
        let ids = std::mem::take(&mut load.unit_ids);
        let Some(container) = links.resolve(load.container.saved_id()) else {
            load.container = Held::None;
            links.install(self.goal, load);
            return 3;
        };
        load.container = Held::Object(container);
        links.install(self.goal, load);
        links.retain(container);
        for id in ids {
            if let Some(unit) = links.resolve(id) {
                links.board(&self, unit);
            }
        }
        0
    }
}

pub(in crate::units) enum ManifestRead {
    Clone,
    Checksum,
    Location,
}

impl ManifestRead {
    pub(in crate::units) fn for_action(op: GoalAction) -> Option<Self> {
        Some(match op {
            GoalAction::Clone => Self::Clone,
            GoalAction::Checksum => Self::Checksum,
            GoalAction::Location => Self::Location,
            _ => return None,
        })
    }
    pub(in crate::units) fn run(
        self,
        l: &Load,
        args: GoalArgs,
        io: &mut EeUnitsGoalIo,
        host: &mut dyn LoadHost,
        sim_world: &mut crate::World,
    ) -> i64 {
        match self {
            Self::Clone => {
                io.goal = Some(clone_order(l, args.copy(), host, sim_world));
                0
            }
            Self::Checksum => manifest_checksum(l, host, sim_world),
            Self::Location => {
                io.f[..3].copy_from_slice(&l.destination);
                0
            }
        }
    }
}
