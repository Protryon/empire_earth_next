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
//! Group setup, reservations and publication run on borrowed records. The host creates goals
//! and runs Plan only after publication releases the world.

use crate::app::{capture::Recording, capture_record};
#[cfg(not(test))]
use crate::units::ag_host;
use std::sync::Arc;

/// The group bodies the sweep calls (ag_host.rs; a unit test reaches none of them).
#[cfg(test)]
mod ag_host {
    pub fn ee_units_ag_spread_around_unit(
        _: &dyn crate::world::game_hooks::GameWorld,
        _g: u64,
        _t: u64,
        _x: i32,
        _y: i32,
    ) {
    }
    pub fn ee_units_ag_spread_around_resource(_: &dyn crate::world::game_hooks::GameWorld, _g: u64, _t: u64) {}
    pub fn ee_units_ag_spread_around_tile(
        _: &dyn crate::world::game_hooks::GameWorld,
        _g: u64,
        _x: i32,
        _y: i32,
        _u: u8,
    ) {
    }
    pub fn ee_units_ag_keep_attackers(_: &dyn crate::world::game_hooks::GameWorld, _g: u64) {}
    pub fn ee_units_ag_keep_mobile(_: &dyn crate::world::game_hooks::GameWorld, _g: u64) {}
}
use super::{
    group_obj::{self as go, GroupOrder},
    player::PlayerMutation,
};
use crate::units::unit_geom::position;
use crate::world::{RecordRead, UnitView, WorldView};

/// Values recorded around movement and planning, including the single
/// random draw at the end of each capture.
pub trait GroupCapture {
    fn move_goal(&mut self, point: [f32; 3], yaw: f32) -> u64;
    fn move_together(&mut self, goal: u64, together: bool);
    fn goal_sample(&mut self, goal: u64) -> (u8, u32, [f32; 3]);
}
pub trait ActiveGroups: GroupCapture {
    fn plan(&mut self, group: u64);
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

/// Spreads install a goal alone. Commands also enter the player's pending list before Plan.
fn publish<G: go::GroupHost>(world: &mut crate::World, mut order: GroupOrder) {
    let group = order.group;
    let enqueue = order.action.is_some();
    order.together = order.goal.map(|goal| G::goal_moves_together(world, goal));
    let player = order.apply_in(world).expect("live sweep group");
    if enqueue {
        world
            .player_by_handle_mut(player)
            .and_then(|p| p.group_lists.as_mut())
            .expect("live player for group lists")
            .pending
            .push(group);
    }
}

fn reserve_positions(world: &mut crate::World, group: u64, units: &[u64]) -> Vec<[f32; 3]> {
    let mut probes = Vec::with_capacity(5);
    for &unit in units {
        let reservation = UnitView::from_world_handle(world, unit).map(|u| (u.id(), position(&u)));
        let (id, at) = reservation.unwrap_or_default();
        go::tell_group(world, group as go::G, id, at);
        if probes.len() < 5 {
            probes.push(reservation.expect("a live unit").1);
        }
    }
    probes
}

struct Sweep<'h, G> {
    records: &'h RecordRead<'h>,
    owner: &'h Arc<Recording>,
    groups: &'h mut G,
    h: &'h mut dyn ActiveGroups,
    player: u64,
    case: i64,
}

impl<G: crate::units::group_obj::GroupHost> Sweep<'_, G> {
    /// A new active group of the player: the units that live and are valid added, formation kind `formation` set
    fn group(&mut self, units: &[u64], formation: i64) -> u64 {
        self.group_when(units, formation, |_, _| Some(())).unwrap().0
    }

    /// Allocate only when the target exists. Resume from the next member
    /// after each removal or release, checking it against the refreshed world.
    fn group_when<T>(
        &mut self,
        units: &[u64],
        formation: i64,
        prepare: impl FnOnce(&crate::World, u64) -> Option<T>,
    ) -> Option<(u64, T)> {
        let mut prepare = Some(prepare);
        let mut created = None;
        let mut members = units.iter().copied();
        loop {
            let pending = self.groups.update_world(|world| {
                if let Some(prepare) = prepare.take() {
                    let target = prepare(world, self.player)?;
                    created = Some((go::new_active_group(world, self.player), target));
                }
                let group = created.as_ref()?.0;
                for unit in members.by_ref() {
                    if crate::units::rec::unit_in(world, unit).is_some_and(|v| v.unit.mHitPoints > 0 && v.rts.mIsValid)
                    {
                        let check = go::Admission::Check { remove_old: true };
                        if let Some(departure) = check.apply(world, group, unit) {
                            return Some((group, unit, departure));
                        }
                    }
                }
                crate::formations::units::replace_group_in(
                    world,
                    group,
                    crate::formations::units::FormationSource::New(formation as i32),
                );
                None
            });
            let Some((group, unit, departure)) = pending else { return created };
            go::finish_admission(self.groups, group, unit, Some(departure));
        }
    }
    /// `Run(group, goal, action, queued)`; `action` < 0: the goal set alone (the spreads'); `special` the group's
    /// `mIsSpecialAttack` first
    fn run(&mut self, g: u64, goal: u64, action: i64, queued: bool, special: bool) {
        let order = GroupOrder {
            group: g,
            goal: Some(goal),
            queued: Some(queued),
            action: (action >= 0).then_some(action as i32),
            special_attack: special,
            ..Default::default()
        };
        self.groups.update_world(|world| publish::<G>(world, order));
        if action >= 0 {
            self.h.plan(g);
        }
    }
    fn record(&mut self, g: u64, units: &[u64], probes: &[[f32; 3]]) {
        let case = self.case;
        self.case += 1;
        let mut r = capture_record::Record::for_recording(TAG, self.owner.clone());
        r.i32(case as i32);
        let random = self.groups.inspect(|world, _| {
            record_group(&mut r, world, self.player, g, probes);
            world.shared.random.clone()
        });
        record_call(self.records, self.groups, self.h, &mut r, g, units, &random);
        r.commit();
    }
}

fn usable<'a>(
    world: &crate::World,
    u: &UnitView<'a>,
) -> Option<(UnitView<'a>, crate::world::StatsView<'a>, crate::world::ClassView<'a>)> {
    let c = u.complex_unit_in(world)?;
    if u.hit_points() <= 0 || !c.valid() || !c.has_tile_node() || c.tile_xy().0 == -10000 {
        return None;
    }
    let stats = c.stats()?;
    let class = c.class_in(world)?;
    Some((c, stats, class))
}

/// Capture the targets once. Each player's own roster is read later, after the preceding orders.
fn targets(world: &crate::World) -> Option<(Vec<u64>, Vec<u64>)> {
    let view = WorldView::from_world(world)?;
    let mut resources = Vec::new();
    let mut newest = vec![0u64; view.num_players() as usize];
    for (p, last) in newest.iter_mut().enumerate() {
        let Some(player) = view.player(p) else { continue };
        for u in player.units_in(world) {
            if p == 0 {
                if u.resource_amount() > 0 && u.has_tile_node() && resources.len() < 4 {
                    resources.push(u.handle());
                }
            } else if let Some((c, _, _)) = usable(world, &u) {
                *last = c.handle();
            }
        }
    }
    Some((resources, newest))
}

struct Roster {
    player: u64,
    mobile: Vec<u64>,
    buildings: Vec<u64>,
}

fn roster(world: &crate::World, index: usize) -> Option<Roster> {
    let player = WorldView::from_world(world)?.player(index)?;
    let (mut mobile, mut buildings) = (Vec::new(), Vec::new());
    for u in player.units_in(world) {
        let Some((c, stats, class)) = usable(world, &u) else { continue };
        let velocity: f32 = stats.upgrade().fields.mMaxVelocity;
        let ty = class.unit_type();
        if velocity > 0.0 && mobile.len() < 10 {
            mobile.push(c.handle());
        } else if (ty == TYPE_AIRPORT || ty == TYPE_NAVY_YARD || class.tile_size() > 1) && buildings.len() < 3 {
            buildings.push(c.handle());
        }
    }
    (!mobile.is_empty()).then_some(Roster { player: player.handle(), mobile, buildings })
}

/// Exercise the group commands without retaining a world borrow across any order.
pub fn sweep(
    arena: &dyn crate::world::game_hooks::GameWorld,
    owner: &Arc<Recording>,
    groups: &mut impl crate::units::group_obj::GroupHost,
    h: &mut dyn ActiveGroups,
) {
    let Some((resources, newest)) = groups.inspect(|world, _| targets(world)) else { return };
    let n = newest.len();
    crate::world::RecordRead::scope_for(arena, |t| {
        for p in 1..n {
            let Some(Roster { player, mobile, buildings }) = groups.inspect(|world, _| roster(world, p)) else {
                continue;
            };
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
            if target == 0 || view(target).player().map(|q| q.handle()) == Some(player) {
                target = *mobile.last().expect("a mobile unit");
            }
            let far = position(&view(target));
            let mut near = position(&view(mobile[0]));
            near[0] += 2.0;
            near[1] += 2.0;
            let resource = if resources.is_empty() { 0 } else { resources[p % resources.len()] };
            let storage = buildings.first().copied().unwrap_or(mobile[0]);
            let (tx, ty) = view(target).tile_xy();
            let mut s = Sweep { records: t, owner, groups: &mut *groups, h: &mut *h, player, case: 0 };
            // moves: far and alone, far and together, near and queued, near and together, every formation kind
            for f in 0..8i64 {
                let g = s.group(if f < 4 { &all } else { &mobile }, f);
                let goal = moving(s.h, if f & 2 != 0 { near } else { far }, f & 1 != 0, 0.25 * f as f32);
                s.run(g, goal, ACTION_PREPARE_TO_MOVE, f >= 4, false);
                s.record(g, &all, &[]);
            }
            // attacks: a unit (special), a unit queued, the ground
            for k in 0..3 {
                let g = s.group(&all, 1);
                let goal = if k < 2 { s.h.attack_unit(mobile[0], target) } else { s.h.attack_ground(far) };
                let action = if k < 2 { ACTION_ATTACK_ENEMY_UNIT } else { ACTION_ATTACK_LOCATION };
                s.run(g, goal, action, k == 1, k == 0);
                s.record(g, &all, &[]);
            }
            // gather, then drop off, plain and queued
            if resource != 0 {
                for k in 0..4 {
                    let g = s.group(&mobile, 0);
                    let goal = s.h.gather(resource, storage);
                    let action = if k < 2 { ACTION_GATHER_RESOURCE } else { ACTION_DROPOFF_RESOURCE };
                    s.run(g, goal, action, k & 1 != 0, false);
                    s.record(g, &mobile, &[]);
                }
            }
            // heal, explore, unload, disband
            let g = s.group(&all, 2);
            let goal = s.h.heal(*mobile.last().expect("a unit"));
            s.run(g, goal, ACTION_HEAL_UNIT, false, false);
            s.record(g, &all, &[]);
            let g = s.group(&all, 3);
            let goal = s.h.explore();
            s.run(g, goal, ACTION_FIND_UNEXPLORED_AREA, false, false);
            s.record(g, &all, &[]);
            let g = s.group(&all, 4);
            let goal = s.h.unload(mobile[0], (tx, ty));
            s.run(g, goal, ACTION_UNLOAD_TRANSPORT, false, false);
            s.record(g, &all, &[]);
            let g = s.group(&mobile, 0);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, ACTION_DISBAND, false, false);
            s.record(g, &mobile, &[]);
            // patrol along the player's first town patrol with a last point (the host finds it)
            if let Some((g, patrol)) = s.group_when(&all, 5, super::player_lists::first_town_patrol) {
                let goal = s.h.patrol(patrol.to_raw());
                s.run(g, goal, ACTION_MOVE_TO_NEXT_PATROL_POINT, false, false);
                s.record(g, &all, &[]);
            }
            // the spreads (a fresh group of all the units each)
            let g = s.group(&all, 1);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_unit(arena, g, target, tx as i32, ty as i32);
            s.record(g, &all, &[]);
            if resource != 0 {
                let g = s.group(&all, 1);
                let goal = moving(s.h, far, false, 0.0);
                s.run(g, goal, -1, true, false);
                ag_host::ee_units_ag_spread_around_resource(arena, g, resource);
                s.record(g, &all, &[]);
            }
            let (sx, sy) = view(storage).tile_xy();
            let g = s.group(&all, 2);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_tile(arena, g, sx as i32, sy as i32, 0);
            s.record(g, &all, &[]);
            let g = s.group(&all, 2);
            let goal = moving(s.h, far, false, 0.0);
            s.run(g, goal, -1, false, false);
            ag_host::ee_units_ag_spread_around_tile(arena, g, tx as i32, ty as i32, 1);
            s.record(g, &all, &[]);
            let g = s.group(&all, 0);
            ag_host::ee_units_ag_keep_attackers(arena, g);
            s.record(g, &all, &[]);
            let g = s.group(&all, 0);
            ag_host::ee_units_ag_keep_mobile(arena, g);
            s.record(g, &all, &[]);
            // the reserved destinations: every unit's position told, then points at, near and away from them
            let g = s.group(&all, 0);
            let probes = s.groups.update_world(|world| reserve_positions(world, g, &all));
            s.record(g, &all, &probes);
        }
    });
}

/// Unit `u`'s view.
fn view<'t>(t: &'t RecordRead, u: u64) -> Option<UnitView<'t>> {
    // SAFETY: a live unit the sweep handed out
    crate::units::rec::unit_view(t, u)
}

/// The record's goal: its kind (-1: none), id and location.
fn record_goal(h: &mut dyn GroupCapture, r: &mut capture_record::Record, goal: u64) {
    if goal == 0 {
        r.i32(-1);
        return;
    }
    let (kind, id, p) = h.goal_sample(goal);
    r.i32(i32::from(kind));
    r.u32(id);
    r.f32(p[0]);
    r.f32(p[1]);
    r.f32(p[2]);
}

/// Preserve probe order and the two answer bits per probe in the capture.
fn probe_answers(world: &crate::World, group: &crate::world::Group, probes: &[[f32; 3]]) -> u32 {
    let mut answers = 0u32;
    for at in probes {
        for o in [0.0f32, 0.2, 7.0] {
            let probe = [at[0] + o, at[1] + o, at[2]];
            let reserved = crate::units::ag::is_reserved(world, group, probe);
            let taken = crate::units::ag::is_cell_taken(world, group, probe);
            answers = answers << 2 | u32::from(reserved) | u32::from(taken) << 1;
        }
    }
    answers
}

/// The group and its owner's pending count are recorded before any per-unit goal calls.
fn record_group(r: &mut capture_record::Record, w: &crate::World, player: u64, g: u64, probes: &[[f32; 3]]) {
    let pid = w.player_id_of_addr(player as usize).and_then(|id| w.player(id)).map_or(0, |pl| pl.raw_id());
    r.u32(pid);
    let group = w.groups().get_raw(g);
    r.u32(group.map_or(0, |group| probe_answers(w, group, probes)));
    let members = group.map_or(&[][..], |gr| gr.units.as_slice());
    r.u32(members.len() as u32);
    for &m in members {
        r.u32(UnitView::from_world_handle(w, m).map_or(0, |v| v.id()));
    }
    let fields = group.map(|gr| gr.fields).unwrap_or_default();
    for v in fields.values() {
        r.f32(v);
    }
    r.u32(u32::from(fields.mMovesTogether));
    let lists = w.player_by_handle(player).and_then(|p| p.group_lists.as_ref()).expect("live player for group lists");
    r.u32(lists.pending.len() as u32);
}

/// Finish the record with each unit's goals, command, formation place and group, then one draw.
#[allow(clippy::unnecessary_cast)]
fn record_call(
    t: &RecordRead,
    groups: &impl crate::units::group_obj::GroupHost,
    h: &mut dyn GroupCapture,
    r: &mut capture_record::Record,
    g: u64,
    units: &[u64],
    random: &ee_base::random::RandomStream,
) {
    for &u in units {
        let Some(v) = view(t, u) else { continue };
        r.u32(v.id());
        r.i32(v.hit_points() as i32);
        record_goal(h, r, v.goal_handle());
        let queues = v.goal_queues();
        r.u32(queues.len() as u32);
        for qi in 0..queues.len() {
            let goals = groups.inspect(|w, _| {
                crate::units::goals::with_queue_in(w, v.handle(), qi, |q| q.goals.clone()).unwrap_or_default()
            });
            r.u32(goals.len() as u32);
            for goal in goals {
                record_goal(h, r, goal);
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
    r.i32(random.generate_int(0, 0x3fff_ffff));
}

/// `EEActiveGroupCaptureSweep()` (EE-SIM's game end, with the capture's groups profile): the capture only takes AGPL
/// records while it runs, and alone.
#[cfg(not(test))]
pub fn ee_units_ag_sweep(arena: &dyn crate::world::game_hooks::GameWorld, owner: &Arc<Recording>) {
    if !owner.active() {
        return;
    }
    owner.only(&[TAG]);
    owner.exclusive(true);
    sweep(
        arena,
        owner,
        &mut crate::units::group_host::GameGroups::for_owner(arena),
        &mut crate::units::sweep_game::UnitSweepHost(arena),
    );
    owner.exclusive(false);
    owner.only(&[]);
}

#[cfg(test)]
#[path = "ag_sweep_tests.rs"]
mod tests;
