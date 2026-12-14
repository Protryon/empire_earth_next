//! TEST ONLY: the active groups' sweep (AGPL records; R5b.4 round 35, the golden of the active group's bodies),
//! moved whole from EEActiveGroupSweep.cpp (the units' lane, round 5). No capture game makes an active group plan
//! (EE-SIM's human idles, the computer players send only walls and the unit sweep sets goals directly), so with
//! EE_SIM_CAPTURE and --group-sweep (the capture's groups profile), when the game ends, every player's units get real
//! group commands: an `EEActiveGroup` of its first mobile units (and its airports and navy yards) for each case
//! (moves far and near, alone and together, queued; attacks on a unit and on the ground; gather and drop off; heal;
//! explore; patrol; unload; disband; the four spreads; the reserved destination tests), each planned as the
//! commands plan it (`SetGoal`, `mAction`, the player's pending groups, `Plan`). After each case one record (the
//! host's: the group as left, every selected unit's goal, queues, command, place in the formation and active group,
//! the player's pending groups, and one random draw). The game is over: nothing simulates after it. Seed 6 faults in
//! its sweep (a group path found at once hands a unit `SetGoal(goal, true)`, whose keep-current branch reads
//! `mCommand->mType`); its golden is not recorded.
//!
//! The units are chosen and the records written over the views; the host (sweep_game.rs, game core round 26: was
//! EEPhysicsSweep.cpp's) makes the groups and the goals and answers the members' calls, one call each; the spreads,
//! keeps and reserved tests are the group's Rust bodies (ag_host.rs).

use crate::app::capture_record;
#[cfg(not(test))]
use crate::units::ag_host;

/// The group bodies the sweep calls (ag_host.rs; a unit test reaches none of them).
#[cfg(test)]
mod ag_host {
    pub fn ee_units_ag_spread_around_unit(_g: u64, _t: u64, _x: i32, _y: i32) {}
    pub fn ee_units_ag_spread_around_resource(_g: u64, _t: u64) {}
    pub fn ee_units_ag_spread_around_tile(_g: u64, _x: i32, _y: i32, _u: u8) {}
    pub fn ee_units_ag_keep_attackers(_g: u64) {}
    pub fn ee_units_ag_keep_mobile(_g: u64) {}
    pub fn reservations(_g: u64, _p: [f32; 3]) -> (bool, bool) {
        (false, false)
    }
}
use crate::units::ag_fields::EeUnitsActiveGroupFields;
use crate::units::unit_geom::position;
use crate::world::{UnitView, WorldRead, WorldView};

/// Values recorded around movement and planning, including the single
/// random draw at the end of each capture.
pub trait GroupCapture {
    fn move_goal(&mut self, point: [f32; 3], yaw: f32) -> u64;
    fn move_together(&mut self, goal: u64, together: bool);
    fn goal_location(&mut self, goal: u64) -> [f32; 3];
    fn pending_count(&mut self, player: u64) -> u32;
    fn random(&mut self) -> i32;
}
pub trait ActiveGroups: GroupCapture {
    fn create_group(&mut self, player: u64) -> u64;
    fn add_member(&mut self, group: u64, unit: u64);
    fn set_formation(&mut self, group: u64, formation: u64);
    fn set_goal(&mut self, group: u64, goal: u64, queued: bool);
    fn enqueue_and_plan(&mut self, group: u64);
    fn tell(&mut self, group: u64, unit: u64);
    fn attack_unit(&mut self, unit: u64, target: u64) -> u64;
    fn attack_ground(&mut self, target: [f32; 3]) -> u64;
    fn gather(&mut self, resource: u64, storage: u64) -> u64;
    fn heal(&mut self, target: u64) -> u64;
    fn explore(&mut self) -> u64;
    fn unload(&mut self, unit: u64, tile: (i64, i64)) -> u64;
    fn patrol(&mut self, patrol: u64) -> u64;
}

fn moving(h: &mut dyn GroupCapture, point: [f32; 3], together: bool, yaw: f32) -> u64 {
    let goal = h.move_goal(point, yaw);
    h.move_together(goal, together);
    goal
}

// ee/EEUnitAction.h
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
const ACTION_ATTACK_ENEMY_UNIT: i64 = 2001;
const ACTION_ATTACK_LOCATION: i64 = 2002;
const ACTION_GATHER_RESOURCE: i64 = 4004;
const ACTION_DROPOFF_RESOURCE: i64 = 4011;
const ACTION_HEAL_UNIT: i64 = 16001;
const ACTION_FIND_UNEXPLORED_AREA: i64 = 11002;
const ACTION_UNLOAD_TRANSPORT: i64 = 12001;
const ACTION_DISBAND: i64 = 7001;
const ACTION_MOVE_TO_NEXT_PATROL_POINT: i64 = 8013;
// ee/EEUnitClassIDs.h
const TYPE_AIRPORT: u64 = 0x42;
const TYPE_NAVY_YARD: u64 = 0x41;

const TAG: u32 = u32::from_le_bytes(*b"AGPL");

struct Sweep<'h> {
    h: &'h mut dyn ActiveGroups,
    player: u64,
    case: i64,
}

impl Sweep<'_> {
    /// A new active group of the player: the units that live and are valid added, formation kind `formation` set
    fn group(&mut self, units: &[u64], formation: i64) -> u64 {
        let g = self.h.create_group(self.player);
        for &u in units {
            // SAFETY: the sweep runs on the physics thread inside its hold of the world
            if crate::units::rec::with_unit(u, |v| v.unit.mHitPoints > 0 && v.rts.mIsValid).unwrap_or(false) {
                self.h.add_member(g, u);
            }
        }
        let f = crate::formations::units::formation_new(formation as i32);
        if f != 0 {
            self.h.set_formation(g, f);
            crate::formations::units::formation_dereference(f);
        }
        g
    }
    /// `Run(group, goal, action, queued)`; `action` < 0: the goal set alone (the spreads'); `special` the group's
    /// `mIsSpecialAttack` first
    fn run(&mut self, g: u64, goal: u64, action: i64, queued: bool, special: bool) {
        if special {
            group_fields(g, |f| f.mIsSpecialAttack = true);
        }
        self.h.set_goal(g, goal, queued);
        if action >= 0 {
            // the commands' way: the action, into the pending groups, Plan
            group_fields(g, |f| f.mAction = action as i32);
            self.h.enqueue_and_plan(g);
        }
    }
    fn record(&mut self, g: u64, units: &[u64], answers: u32) {
        let case = self.case;
        self.case += 1;
        record_call(self.h, case, self.player, g, units, answers);
    }
}

fn usable(u: &UnitView<'_>) -> bool {
    let Some(c) = u.complex_unit() else { return false };
    u.hit_points() > 0
        && c.valid()
        && c.has_tile_node()
        && c.tile_xy().0 != -10000
        && c.stats().is_some()
        && c.class().is_some()
}

/// `EEActiveGroupCaptureSweep()` over a host.
pub fn sweep(h: &mut dyn ActiveGroups) {
    // SAFETY: the physics thread's sweep, at the game's end, reads the world it steps
    crate::units::goal_obj::with_world_read(|t| {
        let Some(world) = WorldView::global(t) else { return };
        let n = world.num_players() as usize;
        // the resources (gaia's first units with an amount) and each player's newest usable unit (the targets)
        let mut resources = Vec::new();
        let mut newest = vec![0u64; n];
        for (p, last) in newest.iter_mut().enumerate() {
            let Some(player) = world.player(p) else { continue };
            for u in player.units() {
                if p == 0 && u.resource_amount() > 0 && u.has_tile_node() && resources.len() < 4 {
                    resources.push(u.handle());
                }
                if p != 0 && usable(&u) {
                    *last = u.complex_unit_handle();
                }
            }
        }
        for p in 1..n {
            let Some(player) = world.player(p) else { continue };
            let (mut mobile, mut buildings) = (Vec::new(), Vec::new());
            for u in player.units() {
                if !usable(&u) {
                    continue;
                }
                let Some(c) = u.complex_unit() else { continue };
                let (Some(stats), Some(class)) = (c.stats(), c.class()) else { continue };
                let velocity: f32 = stats.upgrade().fields.mMaxVelocity;
                let ty = class.unit_type();
                if velocity > 0.0 && mobile.len() < 10 {
                    mobile.push(c.handle());
                } else if (ty == TYPE_AIRPORT || ty == TYPE_NAVY_YARD || class.tile_size() > 1) && buildings.len() < 3 {
                    buildings.push(c.handle());
                }
            }
            if mobile.is_empty() {
                continue;
            }
            let mut all = mobile.clone();
            all.extend_from_slice(&buildings);
            let mut target = 0;
            for k in 1..n {
                if target != 0 {
                    break;
                }
                target = newest[(p + k) % n];
            }
            // SAFETY: live units of the world (the views' handles)
            let view = |u: u64| crate::units::rec::unit_view(t, u).expect("a live unit");
            if target == 0 || view(target).player().map(|q| q.handle()) == Some(player.handle()) {
                target = *mobile.last().expect("a mobile unit");
            }
            let far = position(&view(target));
            let mut near = position(&view(mobile[0]));
            near[0] += 2.0;
            near[1] += 2.0;
            let resource = if resources.is_empty() { 0 } else { resources[p % resources.len()] };
            let storage = buildings.first().copied().unwrap_or(mobile[0]);
            let (tx, ty) = view(target).tile_xy();
            let mut s = Sweep { h: &mut *h, player: player.handle(), case: 0 };
            // moves: far and alone, far and together, near and queued, near and together, every formation kind
            for f in 0..8i64 {
                let g = s.group(if f < 4 { &all } else { &mobile }, f);
                let goal = moving(s.h, if f & 2 != 0 { near } else { far }, f & 1 != 0, 0.25 * f as f32);
                s.run(g, goal, ACTION_PREPARE_TO_MOVE, f >= 4, false);
                s.record(g, &all, 0);
            }
            // attacks: a unit (special), a unit queued, the ground
            for k in 0..3 {
                let g = s.group(&all, 1);
                let goal = if k < 2 { s.h.attack_unit(mobile[0], target) } else { s.h.attack_ground(far) };
                let action = if k < 2 { ACTION_ATTACK_ENEMY_UNIT } else { ACTION_ATTACK_LOCATION };
                s.run(g, goal, action, k == 1, k == 0);
                s.record(g, &all, 0);
            }
            // gather, then drop off, plain and queued
            if resource != 0 {
                for k in 0..4 {
                    let g = s.group(&mobile, 0);
                    let goal = s.h.gather(resource, storage);
                    let action = if k < 2 { ACTION_GATHER_RESOURCE } else { ACTION_DROPOFF_RESOURCE };
                    s.run(g, goal, action, k & 1 != 0, false);
                    s.record(g, &mobile, 0);
                }
            }
            // heal, explore, unload, disband
            let g = s.group(&all, 2);
            let goal = s.h.heal(*mobile.last().expect("a unit"));
            s.run(g, goal, ACTION_HEAL_UNIT, false, false);
            s.record(g, &all, 0);
            let g = s.group(&all, 3);
            let goal = s.h.explore();
            s.run(g, goal, ACTION_FIND_UNEXPLORED_AREA, false, false);
            s.record(g, &all, 0);
            let g = s.group(&all, 4);
            let goal = s.h.unload(mobile[0], (tx, ty));
            s.run(g, goal, ACTION_UNLOAD_TRANSPORT, false, false);
            s.record(g, &all, 0);
            let g = s.group(&mobile, 0);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, ACTION_DISBAND, false, false);
            s.record(g, &mobile, 0);
            // patrol along the player's first town patrol with a last point (the host finds it)
            let patrol = find_patrol(player.handle());
            if patrol != 0 {
                let g = s.group(&all, 5);
                let goal = s.h.patrol(patrol);
                s.run(g, goal, ACTION_MOVE_TO_NEXT_PATROL_POINT, false, false);
                s.record(g, &all, 0);
            }
            // the spreads (a fresh group of all the units each)
            let g = s.group(&all, 1);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_unit(g, target, tx as i32, ty as i32);
            s.record(g, &all, 0);
            if resource != 0 {
                let g = s.group(&all, 1);
                let goal = moving(s.h, far, false, 0.0);
                s.run(g, goal, -1, true, false);
                ag_host::ee_units_ag_spread_around_resource(g, resource);
                s.record(g, &all, 0);
            }
            let (sx, sy) = view(storage).tile_xy();
            let g = s.group(&all, 2);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_tile(g, sx as i32, sy as i32, 0);
            s.record(g, &all, 0);
            let g = s.group(&all, 2);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_tile(g, tx as i32, ty as i32, 1);
            s.record(g, &all, 0);
            let g = s.group(&all, 0);
            ag_host::ee_units_ag_keep_attackers(g);
            s.record(g, &all, 0);
            let g = s.group(&all, 0);
            ag_host::ee_units_ag_keep_mobile(g);
            s.record(g, &all, 0);
            // the reserved destinations: every unit's position told, then points at, near and away from them
            let g = s.group(&all, 0);
            for &u in &all {
                s.h.tell(g, u);
            }
            let mut answers = 0u32;
            for &u in all.iter().take(5) {
                let at = position(&view(u));
                for o in [0.0f32, 0.2, 7.0] {
                    let probe = [at[0] + o, at[1] + o, at[2]];
                    #[cfg(not(test))]
                    let (reserved, taken) = (
                        crate::units::ag::is_reserved(&mut ag_host::AgGame, g, probe),
                        crate::units::ag::is_cell_taken(&mut ag_host::AgGame, g, probe),
                    );
                    #[cfg(test)]
                    let (reserved, taken) = ag_host::reservations(g, probe);
                    answers = answers << 2 | u32::from(reserved) | u32::from(taken) << 1;
                }
            }
            s.record(g, &all, answers);
        }
    });
}

/// Unit `u`'s view.
fn view<'t>(t: &'t WorldRead, u: u64) -> Option<UnitView<'t>> {
    // SAFETY: a live unit the sweep handed out
    crate::units::rec::unit_view(t, u)
}

/// A store on group `g`'s record (`EeUnitsActiveGroupFields`).
fn group_fields(g: u64, f: impl FnOnce(&mut EeUnitsActiveGroupFields)) {
    crate::units::group_obj::with_fields_mut(g, f);
}

/// Player `player`'s first town patrol group with a last point (0: none).
fn find_patrol(player: u64) -> u64 {
    let towns = crate::units::player_lists::player_list(player, crate::units::player_lists::PlayerList::Towns);
    for town in towns {
        if town == 0 {
            continue;
        }
        let patrol = crate::astar::objects::with_town_fields(town, |t| t.mPatrolGroup)
            .flatten()
            .map_or(0, crate::ids::PatrolGroupId::to_raw);
        if patrol != 0 && last_point(patrol) != 0 {
            return patrol;
        }
    }
    0
}

#[cfg(not(test))]
fn last_point(patrol: u64) -> u64 {
    crate::units::patrol_group::game_last(patrol)
}
#[cfg(test)]
fn last_point(_patrol: u64) -> u64 {
    0
}

/// The record's goal: its kind (-1: none), id and location.
fn record_goal(h: &mut dyn GroupCapture, r: &mut capture_record::Record, goal: u64) {
    if goal == 0 {
        r.i32(-1);
        return;
    }
    let (kind, id) = goal_kind_id(goal);
    r.i32(i32::from(kind));
    r.u32(id);
    let p = h.goal_location(goal);
    r.f32(p[0]);
    r.f32(p[1]);
    r.f32(p[2]);
}

#[cfg(not(test))]
fn goal_kind_id(goal: u64) -> (u8, u32) {
    crate::units::goal_obj::kind_id(goal)
}
#[cfg(test)]
fn goal_kind_id(goal: u64) -> (u8, u32) {
    (goal as u8, goal as u32)
}

/// The group's units (`GetNumUnits`, `GetUnit`) and its record (`mFields`): its 17 speeds from `mSpeed` on, whether
/// it moves together.
#[cfg(not(test))]
fn group_state(g: u64) -> (Vec<u64>, [f32; 17], bool) {
    let units = crate::units::group_obj::units(g as usize as crate::units::group_obj::G);
    let f = crate::units::group_obj::active_group_fields(g);
    (units, f.values(), f.mMovesTogether)
}
#[cfg(test)]
fn group_state(_g: u64) -> (Vec<u64>, [f32; 17], bool) {
    (Vec::new(), [0.0; 17], false)
}

/// The AGPL record: the group as left, every unit's goal, queues, command, formation place and group, one draw.
// `c_ulong`/`c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#[allow(clippy::unnecessary_cast)]
fn record_call(h: &mut dyn GroupCapture, case: i64, player: u64, g: u64, units: &[u64], answers: u32) {
    let mut r = capture_record::Record::new(TAG);
    r.i32(case as i32);
    let pid = crate::world::game_hooks::with_world(|w| {
        w.player_id_of_addr(player as usize).and_then(|id| w.player(id)).map_or(0, |pl| pl.raw_id())
    });
    crate::units::goal_obj::with_world_read(|t| {
        r.u32(pid);
        r.u32(answers);
        let (members, speeds, together) = group_state(g);
        r.u32(members.len() as u32);
        for &m in &members {
            r.u32(view(t, m).map_or(0, |v| v.id()));
        }
        for v in speeds {
            r.f32(v);
        }
        r.u32(u32::from(together));
        r.u32(h.pending_count(player));
        for &u in units {
            let Some(v) = view(t, u) else { continue };
            r.u32(v.id());
            r.i32(v.hit_points() as i32);
            record_goal(h, &mut r, v.goal_handle());
            let queues = v.goal_queues();
            r.u32(queues.len() as u32);
            for qi in 0..queues.len() {
                let goals = queue_goals(v.handle(), qi);
                r.u32(goals.len() as u32);
                for goal in goals {
                    record_goal(h, &mut r, goal);
                }
            }
            let c = v.complex_fields();
            r.u32(v.command_type());
            r.u32(c.mFormationSlot);
            r.i32(c.mFormationRank);
            r.u32(u32::from(c.mIsSpecialAttack));
            r.u32(u32::from(v.active_group_handle() == g));
            r.u32(u32::from(v.active_group_handle() != 0));
        }
    });
    r.i32(h.random());
    r.commit();
}

/// A goal queue's goals in order.
#[cfg(not(test))]
fn queue_goals(unit: u64, index: usize) -> Vec<u64> {
    crate::units::goals::with_queue(unit, index, |q| q.goals.clone()).unwrap_or_default()
}
#[cfg(test)]
fn queue_goals(_unit: u64, _index: usize) -> Vec<u64> {
    Vec::new()
}

/// `EEActiveGroupCaptureSweep()` (EE-SIM's game end, with the capture's groups profile): the capture only takes AGPL
/// records while it runs, and alone.
#[cfg(not(test))]
pub fn ee_units_ag_sweep() {
    if !capture_record::active() {
        return;
    }
    let tag = TAG;
    // SAFETY: one tag
    crate::app::capture::ee_app_capture_only(&[tag]);
    crate::app::capture::ee_app_capture_exclusive(true);
    sweep(&mut crate::units::sweep_game::Game);
    crate::app::capture::ee_app_capture_exclusive(false);
    // SAFETY: no tag
    crate::app::capture::ee_app_capture_only(&[]);
}

#[cfg(test)]
#[path = "ag_sweep_tests.rs"]
mod tests;
