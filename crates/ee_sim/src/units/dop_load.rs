//! Complex unit load sections. Slot indices and build flags belong to one
//! entry at a time. File transfers may synchronously load another unit.

use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::units::dop_records::UnitEdit;
use crate::units::save_prim::SaveIo;
use crate::world::unit_fields::{EeUnitsIgnoredTarget, EeUnitsProductionEntry, EeUnitsTilePoint, UNIT_VARIABLES};
use ee_base::fs::ResultCode as _;
pub(super) trait Restore: SaveIo {
    fn edit(&mut self, edit: UnitEdit, sim_world: &mut crate::World);
}

fn signed(h: &mut (impl SaveIo + ?Sized), old: i64) -> (i32, i64) {
    let mut v = old as i32;
    (h.read_long(&mut v).code(), i64::from(v))
}
fn unsigned(h: &mut (impl SaveIo + ?Sized), old: i64) -> (i32, i64) {
    let mut v = old as u32;
    (h.read_ulong(&mut v).code(), i64::from(v))
}
fn read_float(h: &mut (impl SaveIo + ?Sized), mut v: f32) -> (i32, f32) {
    (h.read_float(&mut v).code(), v)
}
/// The build queue: a `long` count, then (`long` technology, `unsigned long` flag from 0xf8 on, else 0); each
/// entry pushed when its reads succeed. The result.
pub(super) fn build_queue<H: SaveIo + ?Sized>(h: &mut H, minor: u32) -> (i32, Vec<EeUnitsProductionEntry>) {
    let mut entries = Vec::new();
    let mut count = 0;
    let mut r = h.read_long(&mut count).code();
    let (mut tech, mut flag) = (0, 0);
    for _ in 0..count {
        if r != 0 {
            break;
        }
        r = h.read_long(&mut tech).code();
        if r == 0 && minor >= 0xf8 {
            r = h.read_ulong(&mut flag).code();
        }
        if r == 0 {
            entries.push(EeUnitsProductionEntry { technology: TechnologyId::new(tech), flag: flag as i32 });
        }
    }
    (r, entries)
}

/// The citizen queue or the cargo (`clear`, `push`): a `long` count, then the `unsigned long` ids read into the
/// original's `theValue` (`value`, carried in and out). The result.
pub(super) fn ids<H: SaveIo + ?Sized>(h: &mut H, value: &mut i64) -> (i32, Vec<u32>) {
    let mut ids = Vec::new();
    let (mut r, count) = signed(h, 0);
    let mut j = 0i64;
    while j < count && r == 0 {
        (r, *value) = unsigned(h, *value);
        if r == 0 {
            ids.push(*value as u32);
        }
        j += 1;
    }
    (r, ids)
}

/// The held units: a `long` count (the vector resized to it), then the ids into `theValue`; a failed read with
/// elements left leaves for `LoadLateVersions` (the bool). The result.
pub(super) fn held_units<H: Restore + ?Sized>(h: &mut H, value: &mut i64, sim_world: &mut crate::World) -> (i32, bool) {
    let (mut r, count) = signed(h, 0);
    let fits = usize::try_from(count).is_ok_and(|n| h.remaining_bytes().is_none_or(|remaining| n <= remaining / 4));
    if !fits {
        return (1, true);
    }
    h.edit(UnitEdit::ResizeHeld(count as i32 as usize), sim_world);
    for n in 0..count {
        if r != 0 {
            return (r, true);
        }
        (r, *value) = unsigned(h, *value);
        h.edit(UnitEdit::Held(n as usize, *value as u32), sim_world);
    }
    (r, false)
}

/// The unit variables: a `long` count, then `long`s read into the original's `theState` (`state`). The result.
pub(super) fn unit_variables<H: Restore + ?Sized>(h: &mut H, state: &mut i64, sim_world: &mut crate::World) -> i32 {
    let (mut r, count) = signed(h, 0);
    if count > UNIT_VARIABLES as i64 {
        return 1;
    }
    let mut k = 0i64;
    while k < count && r == 0 {
        (r, *state) = signed(h, *state);
        if r == 0 {
            h.edit(UnitEdit::Variable(k as usize, *state as i32), sim_world);
        }
        k += 1;
    }
    r
}

/// The live state read at the load, put back at the first tick.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EeUnitsLiveState {
    pub(super) contacts: Option<Vec<u32>>,
    animation_fraction: f32,
    next_frame: i64,
    collision_radius: f32,
    push_velocity_x: f32,
    push_velocity_y: f32,
    f24c: f32,
    ai_state: i64,
    next_trigger_time: i64,
    /// (tile x, tile y, from x, from y, unit id, time)
    ignored_targets: Vec<[i64; 6]>,
    bounded_path_tiles: Vec<(i64, i64)>,
    running: bool,
    frame: i64,
    flight_time: i64,
    rotting_away_time: i64,
    current_research: i64,
    last_hit_points: i64,
    garrison_count: i64,
    power: i64,
    /// the turret angles as they were before the reads (the load's LoadMedia zeroes them after Load)
    turret_angles: Vec<f32>,
}

impl EeUnitsLiveState {
    /// Exact running-state values supersede the load pose and fractional
    /// previous HP on the first tick of a resumed game.
    pub fn running_frame(&self) -> Option<u32> {
        self.running.then_some(self.frame as u32)
    }

    pub fn running_last_hit_points(&self) -> Option<i32> {
        self.running.then_some(self.last_hit_points as i32)
    }
}

/// The port's live state (0.254; 0.256's running state when `running`): the floats and counters, the ignored
/// targets, the bounded path tiles, then the running counters and the contacts' ids.
/// The caller stages only complete records for the first tick.
pub(super) fn live_state<H: SaveIo + ?Sized>(
    h: &mut H,
    running: bool,
    turret_angles: Vec<f32>,
) -> Result<EeUnitsLiveState, i32> {
    let mut s = EeUnitsLiveState { turret_angles, ..Default::default() };
    let mut live_count = 0i64;
    let mut r;
    macro_rules! long {
        ($op:ident, $f:expr) => {{
            let (res, v) = $op(h, $f);
            $f = v;
            res
        }};
    }
    macro_rules! float {
        ($f:expr) => {{
            let (res, v) = read_float(h, $f);
            $f = v;
            res
        }};
    }
    r = float!(s.animation_fraction);
    if r == 0 {
        r = long!(signed, s.next_frame);
    }
    if r == 0 {
        r = float!(s.collision_radius);
    }
    if r == 0 {
        r = float!(s.push_velocity_x);
    }
    if r == 0 {
        r = float!(s.push_velocity_y);
    }
    if r == 0 {
        r = float!(s.f24c);
    }
    if r == 0 {
        r = long!(signed, s.ai_state);
    }
    if r == 0 {
        r = long!(unsigned, s.next_trigger_time);
    }
    if r == 0 {
        r = long!(unsigned, live_count);
    }
    let mut k = 0i64;
    while k < live_count && r == 0 {
        let mut a = [0i64; 6];
        for (n, v) in a.iter_mut().enumerate() {
            r = if n < 4 { long!(signed, *v) } else { long!(unsigned, *v) };
            if r != 0 {
                break;
            }
        }
        if r == 0 {
            s.ignored_targets.push(a);
        }
        k += 1;
    }
    live_count = 0;
    if r == 0 {
        r = long!(unsigned, live_count);
    }
    let mut k = 0i64;
    while k < live_count && r == 0 {
        let (mut x, mut y) = (0i64, 0i64);
        r = long!(signed, x);
        if r == 0 {
            r = long!(signed, y);
        }
        if r == 0 {
            s.bounded_path_tiles.push((x, y));
        }
        k += 1;
    }
    if r == 0 && running {
        s.running = true;
        r = long!(unsigned, s.frame);
        for f in [
            &mut s.flight_time,
            &mut s.rotting_away_time,
            &mut s.current_research,
            &mut s.last_hit_points,
            &mut s.garrison_count,
            &mut s.power,
        ] {
            if r == 0 {
                let (res, v) = signed(h, *f);
                *f = v;
                r = res;
            }
        }
        if r == 0 {
            r = long!(unsigned, live_count);
        }
        let mut contacts = Vec::new();
        let mut k = 0i64;
        while k < live_count && r == 0 {
            let mut id = 0i64;
            r = long!(unsigned, id);
            if r == 0 {
                contacts.push(id as u32);
            }
            k += 1;
        }
        if r == 0 {
            s.contacts = Some(contacts);
        }
    }
    if r == 0 {
        Ok(s)
    } else {
        Err(r)
    }
}

/// The unit saved by the loader may have been removed or its ID reused.
pub(crate) fn live_apply(
    world: &mut crate::World,
    unit: UnitHandle,
    current: Option<UnitHandle>,
    s: EeUnitsLiveState,
) -> Option<LoadedTurrets> {
    if current != Some(unit) {
        return None;
    }
    let id = world.units().id_of_handle(unit)?;
    let u = world.units_mut().get_mut(id)?;
    let x = &mut u.complex;
    x.animation_fraction = s.animation_fraction;
    x.next_frame = s.next_frame as i32;
    x.collision_radius = s.collision_radius;
    x.push_velocity_x = s.push_velocity_x;
    x.push_velocity_y = s.push_velocity_y;
    x.f24c = s.f24c;
    x.ai_state = s.ai_state as i32;
    x.next_trigger_time = s.next_trigger_time as u32;
    x.ignored_targets.clear();
    x.ignored_targets.extend(s.ignored_targets.iter().map(|entry| EeUnitsIgnoredTarget {
        tile_x: entry[0] as i32,
        tile_y: entry[1] as i32,
        from_x: entry[2] as i32,
        from_y: entry[3] as i32,
        unit_id: entry[4] as u32,
        time: entry[5] as u32,
    }));
    x.bounded_path_tiles.clear();
    x.bounded_path_tiles
        .extend(s.bounded_path_tiles.iter().map(|&(x, y)| EeUnitsTilePoint { x: x as i32, y: y as i32 }));
    if s.running {
        u.physical_model.frame = s.frame as u32;
        x.flight_time = s.flight_time as i32;
        x.rotting_away_time = s.rotting_away_time as i32;
        x.current_research = TechnologyId::from_record(s.current_research as i32);
        x.last_hit_points = s.last_hit_points as i32;
        x.garrison_count = s.garrison_count as i32;
        x.power = s.power as i32;
    }
    Some(LoadedTurrets { id, angles: s.turret_angles })
}

/// A model lookup runs outside the borrow. Apply angles only to the
/// original generation, even if a replacement reused its address.
pub(crate) struct LoadedTurrets {
    id: crate::ids::UnitId,
    angles: Vec<f32>,
}
impl LoadedTurrets {
    pub(crate) fn limit(mut self, parts: usize) -> Option<Self> {
        self.angles.truncate(parts);
        (!self.angles.is_empty()).then_some(self)
    }
    pub(crate) fn apply(self, world: &mut crate::World) {
        if let Some(u) = world.units_mut().get_mut(self.id) {
            let dst = &mut u.complex.turret_angles;
            let n = dst.len().min(self.angles.len());
            dst[..n].copy_from_slice(&self.angles[..n]);
        }
    }
}

#[cfg(test)]
#[path = "dop_load_tests.rs"]
mod tests;
