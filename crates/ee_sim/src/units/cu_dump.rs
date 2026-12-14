//! `EEComplexUnit`'s debug text (the units' lane, round 7; was EEComplexUnit.cpp): `OutOfSynchDump` (the out-of-sync
//! file's lines of a unit) and `Describe` (its one-line debug text). Every C++ statement is one operation of
//! `ee_units_cu_host` (EEComplexUnit.cpp): each `fprintf`, `sprintf` and append with the original's format; the loops
//! and choices are here. Only an out-of-sync report or the debug overlay reaches these.

use crate::units::cu_body::*;
use crate::units::cu_life::*;

// ---- the statements (`op`; the report owns its output buffer)
/// Part b of the formatted unit record.
pub const EE_UNITS_CU_DUMP_PART: i32 = 901;
/// the action line
pub const EE_UNITS_CU_DUMP_ACTION: i32 = 902;
/// `mActiveGroup == NULL`
pub const EE_UNITS_CU_NO_ACTIVE_GROUP: i32 = 903;
/// the "no active group" line
pub const EE_UNITS_CU_DUMP_NO_GROUP: i32 = 904;
/// the active group's action line
pub const EE_UNITS_CU_DUMP_GROUP: i32 = 905;
/// the goals' header line
pub const EE_UNITS_CU_DUMP_GOALS: i32 = 906;
/// queue `b`'s header line (its number of goals)
pub const EE_UNITS_CU_DUMP_QUEUE: i32 = 907;
/// goal (`b`, `c`)'s kind line
pub const EE_UNITS_CU_DUMP_GOAL_KIND: i32 = 908;
/// goal (`b`, `c`)'s `DumpOutOfSynch(file)`
pub const EE_UNITS_CU_DUMP_GOAL: i32 = 909;
/// goal (`b`, `c`)'s `GetGoalLocation(the location f)`
pub const EE_UNITS_CU_DUMP_GOAL_LOCATION: i32 = 910;
/// the location f's x line
pub const EE_UNITS_CU_DUMP_LOCATION: i32 = 911;
/// goal (`b`, `c`)'s `GetIsAutoWaypoint() == true`
pub const EE_UNITS_CU_GOAL_AUTO_WAYPOINT: i32 = 912;
/// the "is an auto waypoint" line
pub const EE_UNITS_CU_DUMP_AUTO_WAYPOINT: i32 = 913;
/// the current goal's line
pub const EE_UNITS_CU_DUMP_GOAL_STATE: i32 = 914;
/// the waypoints' size line
pub const EE_UNITS_CU_DUMP_WAYPOINT_SIZE: i32 = 915;
/// waypoint `b`'s line
pub const EE_UNITS_CU_DUMP_WAYPOINT: i32 = 916;
/// the area effects' header line
pub const EE_UNITS_CU_DUMP_AREA_HEADER: i32 = 917;
/// `mAffectingAreaEffects.GetSize()`
pub const EE_UNITS_CU_AFFECTING_SIZE: i32 = 918;
/// the "affected by" header line
pub const EE_UNITS_CU_DUMP_AFFECTING_HEADER: i32 = 919;
/// `mAffectingAreaEffects.mItems[b]->Dump(file)`
pub const EE_UNITS_CU_DUMP_AFFECTING: i32 = 920;
/// the "generated" header line
pub const EE_UNITS_CU_DUMP_GENERATED_HEADER: i32 = 921;
/// `mAreaEffects.mItems[b]->Dump(file)`
pub const EE_UNITS_CU_DUMP_AREA_EFFECT: i32 = 922;
/// `mGoalState != NULL`
pub const EE_UNITS_CU_HAS_GOAL_STATE_NOW: i32 = 923;
// Describe's (`a` the caller's UWideString; units round 22: its texts are describe_text's)
/// `mCollisionState`
pub const EE_UNITS_CU_COLLISION_STATE: i32 = 927;
/// the goal state's `GetGoalLocation(the location f)`
pub const EE_UNITS_CU_DUMP_STATE_LOCATION: i32 = 932;
/// the location f's y line
pub const EE_UNITS_CU_DUMP_LOCATION_Y: i32 = 933;
/// the location f's z line
pub const EE_UNITS_CU_DUMP_LOCATION_Z: i32 = 934;
/// the "is not an auto waypoint" line
pub const EE_UNITS_CU_DUMP_NOT_AUTO_WAYPOINT: i32 = 935;

/// `kGoalLocation`
const GOAL_LOCATION: i64 = 1;
fn locations<H: CuHost + ?Sized>(h: &mut H, unit: u64, location: &mut [f32; 4]) {
    for op in [EE_UNITS_CU_DUMP_LOCATION, EE_UNITS_CU_DUMP_LOCATION_Y, EE_UNITS_CU_DUMP_LOCATION_Z] {
        h.cu(op, unit, 0, 0, 0, location);
    }
}

/// Snapshot the fixed fields of the dump from the same world as its two text sections.
fn dump_fill(w: &crate::World, record: &crate::world::Unit) -> crate::units::unit_bulk::EeUnitsComplexDumpIn {
    let c = &record.complex;
    let a = c.mAngularVelocity;
    let point = c.mProjectileStart;
    crate::units::unit_bulk::EeUnitsComplexDumpIn {
        player_id: record.rts.mPlayer.and_then(|id| w.player(id)).map_or(0, |p| p.rts.mPlayerID),
        tile_x: record.rts.mTileX,
        tile_y: record.rts.mTileY,
        angular_velocity: [a.yaw, a.pitch, a.roll],
        build_queue: c.mBuildQueue.len(),
        citizen_build_queue: c.mCitizenBuildQueue.len(),
        collision_tile: [c.mCollisionTile.mX, c.mCollisionTile.mY],
        frame: record.physical_model.frame as i32,
        projectile_start: [point.x, point.y, point.z],
        location: record.physical_model.location.m,
    }
}

fn out_of_synch_dump<H: CuHost + ?Sized>(h: &mut H, unit: u64) {
    let q = |h: &mut H, op: i32, b: i64, c: i64| h.cu(op, unit, 0, b, c, &mut [0.0; 4]);
    let mut location = [0.0f32; 4];
    h.cu(EE_UNITS_CU_DUMP_PART, unit, 0, 0, 0, &mut [0.0; 4]);
    q(h, EE_UNITS_CU_DUMP_ACTION, 0, 0);
    if q(h, EE_UNITS_CU_NO_ACTIVE_GROUP, 0, 0) != 0 {
        q(h, EE_UNITS_CU_DUMP_NO_GROUP, 0, 0);
    } else {
        q(h, EE_UNITS_CU_DUMP_GROUP, 0, 0);
    }
    q(h, EE_UNITS_CU_DUMP_GOALS, 0, 0);
    let mut i = 0;
    while i < q(h, EE_UNITS_CU_GOAL_QUEUE_COUNT, 0, 0) {
        q(h, EE_UNITS_CU_DUMP_QUEUE, i, 0);
        let count = q(h, EE_UNITS_CU_QUEUE_GOAL_COUNT, i, 0);
        for j in 0..count {
            q(h, EE_UNITS_CU_DUMP_GOAL_KIND, i, j);
            q(h, EE_UNITS_CU_DUMP_GOAL, i, j);
            h.cu(EE_UNITS_CU_DUMP_GOAL_LOCATION, unit, 0, i, j, &mut location);
            locations(h, unit, &mut location);
            let goal = h.cu(crate::units::cu_world::EE_UNITS_CU_QUEUE_GOAL_AT, unit, 0, i, j, &mut [0.0; 4]) as u64;
            if h.cu(EE_UNITS_CU_GOAL_KIND_OF, unit, goal, 0, 0, &mut [0.0; 4]) == GOAL_LOCATION {
                if q(h, EE_UNITS_CU_GOAL_AUTO_WAYPOINT, i, j) != 0 {
                    q(h, EE_UNITS_CU_DUMP_AUTO_WAYPOINT, i, j);
                } else {
                    q(h, EE_UNITS_CU_DUMP_NOT_AUTO_WAYPOINT, i, j);
                }
            }
            q(h, EE_UNITS_CU_DUMP_GOAL, i, j);
        }
        i += 1;
    }
    if q(h, EE_UNITS_CU_HAS_GOAL_STATE_NOW, 0, 0) != 0 {
        q(h, EE_UNITS_CU_DUMP_GOAL_STATE, 0, 0);
        h.cu(EE_UNITS_CU_DUMP_STATE_LOCATION, unit, 0, 0, 0, &mut location);
        locations(h, unit, &mut location);
    }
    h.cu(EE_UNITS_CU_DUMP_PART, unit, 0, 1, 0, &mut [0.0; 4]);
    q(h, EE_UNITS_CU_DUMP_WAYPOINT_SIZE, 0, 0);
    let mut w = 0;
    while w < q(h, crate::units::cu_world::EE_UNITS_CU_WAYPOINT_COUNT, 0, 0) {
        q(h, EE_UNITS_CU_DUMP_WAYPOINT, w, 0);
        w += 1;
    }
    q(h, EE_UNITS_CU_DUMP_AREA_HEADER, 0, 0);
    if q(h, EE_UNITS_CU_AFFECTING_SIZE, 0, 0) != 0 {
        q(h, EE_UNITS_CU_DUMP_AFFECTING_HEADER, 0, 0);
        let mut k = 0;
        while k < q(h, EE_UNITS_CU_AFFECTING_COUNT, 0, 0) {
            q(h, EE_UNITS_CU_DUMP_AFFECTING, k, 0);
            k += 1;
        }
    }
    if q(h, crate::units::cu_world::EE_UNITS_CU_AREA_EFFECTS_SIZE, 0, 0) == 0 {
        return;
    }
    q(h, EE_UNITS_CU_DUMP_GENERATED_HEADER, 0, 0);
    let mut k = 0;
    while k < q(h, EE_UNITS_CU_AREA_EFFECT_COUNT, 0, 0) {
        q(h, EE_UNITS_CU_DUMP_AREA_EFFECT, k, 0);
        k += 1;
    }
}

/// `Describe(text)`'s own text after the base unit's: the action (`"act %s:"`, with a command), the collision state
/// (`"coll %d"`) and tile (`" / tile(%ld,%ld)"`, when colliding), `":"` and the velocity (`"vel %.4f:"`).
pub fn describe_text(action: Option<&str>, collision: u16, tile: (i32, i32), velocity: f32) -> String {
    let mut s = action.map_or(String::new(), |a| format!("act {a}:"));
    s.push_str(&format!("coll {collision}"));
    if collision != 0 {
        s.push_str(&format!(" / tile({},{})", tile.0, tile.1));
    }
    s.push_str(&format!(":vel {:.4}:", f64::from(velocity)));
    s
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_body::game::Game;

    use crate::ids::{AreaEffectHandle, GoalId, GroupId};
    struct Report<F> {
        format_goal: F,
        text: String,
        parts: [String; 2],
        goal: Option<GoalId>,
        group: Option<GroupId>,
        affecting: Vec<AreaEffectHandle>,
        generated: Vec<AreaEffectHandle>,
    }

    /// Format one live complex unit. Release the world before formatting goals.
    pub fn unit_dump(unit: u64, format_goal: impl Fn(usize) -> String) -> Option<String> {
        if !crate::units::cu_fwd_view::is_complex(unit) {
            return None;
        }
        let mut report = crate::world::game_hooks::with_world(|w| {
            let record = crate::units::rec::unit_in(w, unit)?;
            let class = w.class(record.unit.mUnitClass?)?;
            let stats = w.upgrade(record.unit.mStats?.raw_u64())?;
            let input = dump_fill(w, record);
            let parts = std::array::from_fn(|part| {
                crate::units::unit_bulk::dump(
                    part as u32,
                    &record.rts,
                    &record.unit,
                    &record.complex,
                    &class.fields,
                    &stats.fields,
                    &input,
                )
            });
            Some(Report {
                format_goal,
                text: String::new(),
                parts,
                goal: record.complex.mGoalState,
                group: record.complex.mActiveGroup,
                affecting: record.complex.mAffectingAreaEffects.items().to_vec(),
                generated: record.complex.mAreaEffects.items().to_vec(),
            })
        })?;
        out_of_synch_dump(&mut report, unit);
        Some(report.text)
    }

    impl<F: Fn(usize) -> String> CuHost for Report<F> {
        fn take_contacts(&mut self, unit: u64) -> Vec<u64> {
            Game::default().take_contacts(unit)
        }

        fn cu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64, fl: &mut [f32; 4]) -> i64 {
            let mut put = |text: &str| {
                self.text.push_str(text);
                0
            };
            match op {
                EE_UNITS_CU_NO_ACTIVE_GROUP => i64::from(self.group.is_none()),
                EE_UNITS_CU_HAS_GOAL_STATE_NOW => i64::from(self.goal.is_some()),
                EE_UNITS_CU_AFFECTING_SIZE | EE_UNITS_CU_AFFECTING_COUNT => self.affecting.len() as i64,
                crate::units::cu_world::EE_UNITS_CU_AREA_EFFECTS_SIZE | EE_UNITS_CU_AREA_EFFECT_COUNT => self.generated.len() as i64,
                EE_UNITS_CU_DUMP_PART => put(&self.parts[b as usize]),
                EE_UNITS_CU_DUMP_ACTION => {
                    let kind = Game::default().cu(EE_UNITS_CU_COMMAND_TYPE, unit, 0, 0, 0, &mut [0.0; 4]) as u32;
                    let raw_name = crate::units::script::action_name(kind);
                    let name_bytes = raw_name.strip_suffix(b"\0").unwrap_or(raw_name);
                    let line = format!("OUT OF SYNCH DUMP:  Action:             {}({})\n", String::from_utf8_lossy(name_bytes), kind as i32);
                    put(&line)
                }
                EE_UNITS_CU_DUMP_NO_GROUP => put("OUT OF SYNCH DUMP:  This unit has no active group\n"),
                EE_UNITS_CU_DUMP_GOALS => put("OUT OF SYNCH DUMP:  **************    GOALS        *************\n"),
                EE_UNITS_CU_DUMP_LOCATION | EE_UNITS_CU_DUMP_LOCATION_Y | EE_UNITS_CU_DUMP_LOCATION_Z => {
                    let (axis, v) = match op {
                        EE_UNITS_CU_DUMP_LOCATION => ('x', fl[0]),
                        EE_UNITS_CU_DUMP_LOCATION_Y => ('y', fl[1]),
                        _ => ('z', fl[2]),
                    };
                    if !v.is_finite() {
                        return 0;
                    }
                    put(&format!("OUT OF SYNCH DUMP:  Goal Location ({axis}): {:6.6}\n", f64::from(v)))
                }
                EE_UNITS_CU_DUMP_AUTO_WAYPOINT => put("OUT OF SYNCH DUMP:  Location Goal Is An AutoWaypoint\n"),
                EE_UNITS_CU_DUMP_NOT_AUTO_WAYPOINT => put("OUT OF SYNCH DUMP:  Location Goal Is Not An AutoWaypoint\n"),
                EE_UNITS_CU_DUMP_GOAL_STATE => {
                    let goal = self.goal.map_or(0,GoalId::to_raw) as usize;
                    let kind = crate::units::goal_obj::goal_kind_at(goal);
                    put(&format!("OUT OF SYNCH DUMP:  Current Goal:\t{:6}\n", kind as i32))
                }
                EE_UNITS_CU_DUMP_AREA_HEADER => put("OUT OF SYNCH DUMP:  **************************** Unit Area Effects ********************\n\n"),
                EE_UNITS_CU_DUMP_AFFECTING_HEADER => put("OUT OF SYNCH DUMP:  **************************** Unit Area Effects Affected By ********************\n"),
                EE_UNITS_CU_DUMP_GENERATED_HEADER => put("\nOUT OF SYNCH DUMP:  **************************** Unit Area Effects Generated ********************\n"),
                EE_UNITS_CU_DUMP_QUEUE => {
                    let len = crate::units::goals::with_queue(unit, b as usize, |q| q.len()).unwrap_or(0);
                    put(&format!("OUT OF SYNCH DUMP:  ************** GOAL Queue({:6}) Number Of Goals({:6}) *************\n", b as i32, len))
                }
                EE_UNITS_CU_DUMP_WAYPOINT_SIZE => {
                    let len = crate::units::waypoints::with_list(unit, |w| w.len()).unwrap_or(0);
                    put(&format!("OUT OF SYNCH DUMP:  Waypoint Size:{}\n", len))
                }
                EE_UNITS_CU_DUMP_GOAL_KIND => {
                    let g = crate::units::goals::with_queue(unit, b as usize, |q| q.goal(c as usize)).flatten().unwrap_or(0);
                    put(&format!("OUT OF SYNCH DUMP:  Goal Number({:6}) Has a type of:\t{:6}\n", c as i32, i32::from(crate::units::goal_obj::goal_kind_at(g as usize))))
                }
                EE_UNITS_CU_DUMP_GROUP => {
                    let group = self.group.map_or(0,GroupId::to_raw);
                    let action = crate::units::group_obj::active_group_fields(group).mAction;
                    let text = format!("OUT OF SYNCH DUMP:  This unit has an active group with an action of {action}\n");
                    put(&text)
                }

                EE_UNITS_CU_DUMP_AFFECTING | EE_UNITS_CU_DUMP_AREA_EFFECT => {
                    let effects=if op==EE_UNITS_CU_DUMP_AFFECTING {&self.affecting} else {&self.generated};
                    let Some(&item) = effects.get(b as usize) else {return 0;};
                    put(&crate::world::game_hooks::area_records().dump(item))
                }
                EE_UNITS_CU_DUMP_GOAL => {
                    let goal = crate::units::goals::with_queue(unit, b as usize, |q| q.goal(c as usize)).flatten().unwrap_or(0);
                    put(&(self.format_goal)(goal as usize))
                }
                EE_UNITS_CU_DUMP_WAYPOINT => {
                    let Some([x, y, z]) = crate::units::waypoints::with_list(unit, |w| w.get(b as usize).map(|wp| wp.location)).flatten() else { return 0 };
                    put(&format!("OUT OF SYNCH DUMP:  Waypoint[{}]: X:{:.6}, Y:{:.6}, Z:{:.6}\n", b as i32, f64::from(x), f64::from(y), f64::from(z)))
                }
                _ => Game::default().cu(op, unit, a, b, c, fl),
            }
        }
    }

    /// `EEComplexUnit::Describe(text)` on `unit`.
    pub fn ee_units_cu_describe(unit: crate::ids::UnitId, text: &mut ee_base::ustring::EeUWideStringObj) {
        use crate::units::eu_describe::game::ee_units_eu_describe;
        ee_units_eu_describe(unit, text, false);
        let Some((unit, has_cmd, tile, collision_state, velocity, goal)) = crate::world::game_hooks::with_world(|w| {
            let unit = w.units().handle_of(unit)?;
            let cx = &crate::units::rec::unit_in(w, unit)?.complex;
            Some((
                unit,
                cx.mCommand.is_some(),
                (cx.mCollisionTile.mX, cx.mCollisionTile.mY),
                cx.mCollisionState,
                cx.mVelocity,
                cx.mGoalState,
            ))
        }) else {
            return;
        };
        let action = has_cmd.then(|| {
            let name = crate::units::script::action_name(Game::default().cu(
                EE_UNITS_CU_COMMAND_TYPE,
                unit,
                0,
                0,
                0,
                &mut [0.0; 4],
            ) as u32);
            String::from_utf8_lossy(name.strip_suffix(b"\0").unwrap_or(name)).into_owned()
        });
        text.append_str(&describe_text(action.as_deref(), collision_state, tile, velocity));
        if let Some(goal) = goal {
            use crate::units::rust_goal::{EeUnitsGoalContext, EE_UNITS_GOAL_DEBUG_LINE};
            let context = EeUnitsGoalContext { text: std::ptr::from_mut(text).cast(), ..Default::default() };
            crate::units::goal_obj::call_in(EE_UNITS_GOAL_DEBUG_LINE, goal.to_raw(), 0, 0, context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<(i32, i64, i64)>,
        queue_count: Vec<i64>,
    }

    impl CuHost for Mock {
        fn cu(&mut self, op: i32, unit: u64, a: u64, b: i64, c: i64, _f: &mut [f32; 4]) -> i64 {
            assert_eq!((unit, a), (1, 0));
            self.log.push((op, b, c));
            match op {
                EE_UNITS_CU_GOAL_QUEUE_COUNT => {
                    if self.queue_count.is_empty() {
                        0
                    } else {
                        self.queue_count.remove(0)
                    }
                }
                EE_UNITS_CU_QUEUE_GOAL_COUNT => 2,
                EE_UNITS_CU_GOAL_KIND_OF => GOAL_LOCATION,
                EE_UNITS_CU_HAS_COMMAND | EE_UNITS_CU_COLLISION_STATE => 1,
                _ => 0,
            }
        }
    }

    impl Mock {
        fn count(&self, op: i32) -> usize {
            self.log.iter().filter(|e| e.0 == op).count()
        }
    }

    #[test]
    fn the_dump_writes_each_goal_twice_with_its_location() {
        let mut h = Mock { queue_count: vec![1, 1], ..Default::default() };
        out_of_synch_dump(&mut h, 1);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_GOAL), 4);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_LOCATION), 2);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_LOCATION_Z), 2);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_NOT_AUTO_WAYPOINT), 2);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_GROUP), 1);
        assert_eq!(h.count(EE_UNITS_CU_DUMP_GENERATED_HEADER), 0);
        let parts: Vec<i64> = h.log.iter().filter(|e| e.0 == EE_UNITS_CU_DUMP_PART).map(|e| e.1).collect();
        assert_eq!(parts, [0, 1]);
    }

    #[test]
    fn describe_text_is_the_sprintfs() {
        assert_eq!(describe_text(Some("Idle"), 0, (3, 4), 1.5), "act Idle:coll 0:vel 1.5000:");
        assert_eq!(describe_text(None, 2, (3, -4), 0.25), "coll 2 / tile(3,-4):vel 0.2500:");
    }

    #[test]
    fn dump_includes_both_queues_and_the_full_transform() {
        let mut unit = crate::world::Unit::new(true);
        unit.rts.mTileX = 13;
        unit.rts.mTileY = -9;
        unit.complex.mBuildQueue.push(Default::default());
        unit.complex.mCitizenBuildQueue = vec![None, None];
        unit.complex.mCollisionTile.mX = 41;
        unit.complex.mCollisionTile.mY = -2;
        unit.complex.mAngularVelocity.yaw = 1.;
        unit.complex.mAngularVelocity.pitch = 2.;
        unit.complex.mAngularVelocity.roll = 3.;
        unit.complex.mProjectileStart.x = 4.;
        unit.complex.mProjectileStart.y = 5.;
        unit.complex.mProjectileStart.z = 6.;
        unit.physical_model.frame = u32::MAX;
        let matrix = std::array::from_fn(|r| std::array::from_fn(|c| (4 * r + c) as f32));
        unit.physical_model.location.m = matrix;
        let input = dump_fill(&crate::World::new(), &unit);
        assert_eq!((input.tile_x, input.tile_y, input.frame, input.player_id), (13, -9, -1, 0));
        assert_eq!((input.build_queue, input.citizen_build_queue), (1, 2));
        assert_eq!(input.collision_tile, [41, -2]);
        assert_eq!(input.angular_velocity, [1., 2., 3.]);
        assert_eq!(input.projectile_start, [4., 5., 6.]);
        assert_eq!(input.location, matrix);
    }
}
