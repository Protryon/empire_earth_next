//! TEST ONLY: the active groups' sweep (AGPL records; R5b.4 round 35, the golden of the active group's bodies),
//! moved whole from EEActiveGroupSweep.cpp (the units' lane, round 5). No capture game makes an active group plan
//! (EE-SIM's human idles, the computer players send only walls and the unit sweep sets goals directly), so with
//! EE_SIM_CAPTURE and --group-sweep (the capture's groups profile), when the game ends, every player's units get real
//! group commands: an `EEActiveGroup` of its first mobile units (and its airports and navy yards) for each case
//! (moves far and near, alone and together, queued; attacks on a unit and on the ground; gather and drop off; heal;
//! explore; patrol; unload; disband; the four spreads; the reserved destination tests), each planned as the
//! commands plan it (`SetGoal`, `action`, the player's pending groups, `Plan`). After each case one record (the
//! host's: the group as left, every selected unit's goal, queues, command, place in the formation and active group,
//! the player's pending groups, and one random draw). The game is over: nothing simulates after it. Seed 6 faults in
//! its sweep (a group path found at once hands a unit `SetGoal(goal, true)`, whose keep-current branch reads
//! `mCommand->mType`); its golden is not recorded.
//!
//! Orders and capture records run on borrowed world data up to the next
//! goal callback. Goal locations may change later queues and commands.

use super::{
    goal_obj::{GoalCall, GoalRecord, GoalSeed},
    group_obj::{self as go, GroupOrder},
    player::PlayerMutation,
};
use crate::app::capture_record;
use crate::ids::{PlayerHandle, UnitHandle};
#[cfg(not(test))]
use crate::unit_ids::EEUnitActionID;
use crate::units::unit_geom::position;
use crate::world::UnitView;
#[cfg(not(test))]
use ee_data::known;

const TAG: u32 = u32::from_le_bytes(*b"AGPL");

fn moving(location: [f32; 3], together: bool, yaw: f32) -> GoalSeed {
    GoalSeed::Location(super::location::EeUnitsLocationGoal {
        location,
        forced_move: true,
        should_face: yaw != 0.,
        yaw,
        group_movement: together,
        ..Default::default()
    })
}

#[cfg(not(test))]
pub use live::active_group_sweep;

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::app::capture::Recording;
    use crate::formations::FormationKind;
    use crate::units::{ag, ag_host, goal_calls};
    use crate::world::{game_hooks::GameWorld, WorldView};
    use std::sync::Arc;

    enum SweepGoal {
        Ready(crate::ids::GoalId),
        Seed(GoalSeed),
    }

    impl From<GoalSeed> for SweepGoal {
        fn from(seed: GoalSeed) -> Self {
            Self::Seed(seed)
        }
    }

    struct Sweep<'h, G> {
        arena: &'h dyn GameWorld,
        owner: &'h Arc<Recording>,
        groups: &'h mut G,
        player: PlayerHandle,
        case: i64,
    }

    impl<G: crate::units::group_obj::GroupHost> Sweep<'_, G> {
        /// A new active group of the player: the units that live and are valid added, formation kind `formation` set
        fn group(
            &mut self,
            units: &[UnitHandle],
            formation: FormationKind,
            sim_world: &mut crate::World,
        ) -> crate::ids::GroupId {
            self.group_when(units, formation, |_, _| Some(()), sim_world).unwrap().0
        }

        /// Allocate only when the target exists. Resume from the next member
        /// after each removal or release, checking it against the refreshed world.
        fn group_when<T>(
            &mut self,
            units: &[UnitHandle],
            formation: FormationKind,
            prepare: impl FnOnce(&crate::World, crate::ids::PlayerHandle) -> Option<T>,
            sim_world: &mut crate::World,
        ) -> Option<(crate::ids::GroupId, T)> {
            self.build(units, formation, prepare, |_, _, target| target, sim_world)
        }

        fn build<T, R>(
            &mut self,
            units: &[UnitHandle],
            formation: FormationKind,
            prepare: impl FnOnce(&crate::World, crate::ids::PlayerHandle) -> Option<T>,
            finish: impl FnOnce(&mut crate::World, crate::ids::GroupId, T) -> R,
            sim_world: &mut crate::World,
        ) -> Option<(crate::ids::GroupId, R)> {
            let mut finish = Some(finish);
            let mut completed = None;
            let mut prepare = Some(prepare);
            let mut created = None;
            let mut members = units.iter().copied();
            loop {
                let pending = self.arena.update_in(sim_world, |world| {
                    if let Some(prepare) = prepare.take() {
                        let target = prepare(world, self.player)?;
                        created = Some((go::new_active_group(world, Some(self.player)), target));
                    }
                    let group = created.as_ref()?.0;
                    for unit in members.by_ref() {
                        if crate::units::rec::unit_in(world, unit)
                            .is_some_and(|v| v.unit.hit_points > 0 && v.rts.is_valid)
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
                        crate::formations::units::FormationSource::New(formation),
                    );
                    let (_, target) = created.take().expect("sweep group");
                    completed = Some((group, finish.take().expect("one completion")(world, group, target)));
                    None
                });
                let Some((group, unit, departure)) = pending else { return completed };
                go::finish_admission(self.groups, group, unit, Some(departure), sim_world);
            }
        }
        /// `Run(group, goal, action, queued)`; no `action`: the goal set alone (the spreads'); `special` the group's
        /// `is_special_attack` first
        fn run(
            &mut self,
            g: crate::ids::GroupId,
            goal: impl Into<SweepGoal>,
            action: Option<EEUnitActionID>,
            queued: bool,
            special: bool,
            sim_world: &mut crate::World,
        ) {
            let mut plan = ag::Plan::new(g);
            let call = self.arena.update_in(sim_world, |world| {
                let goal = match goal.into() {
                    SweepGoal::Ready(goal) => goal,
                    SweepGoal::Seed(seed) => seed.insert_in(world, true).expect("a resolved sweep goal"),
                };
                let order = GroupOrder {
                    group: g,
                    goal: Some(Some(goal)),
                    queued: Some(queued),
                    action,
                    special_attack: special,
                    ..GroupOrder::new(g)
                };
                publish::<G>(world, order);
                if action.is_some() {
                    ag_host::prepare_order(world, &mut plan)
                } else {
                    None
                }
            });
            if action.is_some() {
                plan.location = call.map(|call| call.location_for_owner(self.arena, sim_world));
                ag::plan_from(&mut ag_host::AgGame { owner: self.arena, markers: true }, plan, sim_world);
            }
        }
        fn record(
            &mut self,
            g: crate::ids::GroupId,
            units: &[UnitHandle],
            probes: &[[f32; 3]],
            sim_world: &mut crate::World,
        ) {
            let case = self.case;
            self.case += 1;
            let mut r = capture_record::Record::for_recording(TAG, self.owner.clone());
            r.i32(case as i32);
            let mut pass = CapturePass::new(self.player, g, units, probes);
            loop {
                match self.arena.update_in(sim_world, |world| pass.advance(world, &mut r)) {
                    CaptureStep::Location(call) => {
                        write_location(&mut r, call.location_for_owner(self.arena, sim_world))
                    }
                    CaptureStep::FinalDraw(draw) => {
                        if !write_draw(&mut r, draw, self.arena, sim_world) {
                            return;
                        }
                        break;
                    }
                }
            }
            r.commit();
        }
    }

    fn usable<'a>(
        world: &'a crate::World,
        u: &UnitView<'a>,
    ) -> Option<(UnitView<'a>, crate::world::StatsView<'a>, crate::world::ClassView<'a>)> {
        let c = u.complex_unit_in(world)?;
        if u.hit_points() <= 0 || !c.valid() || !c.has_tile_node() || c.tile_xy().is_none() {
            return None;
        }
        let stats = c.stats()?;
        let class = c.class_in(world)?;
        Some((c, stats, class))
    }

    /// Capture the targets once. Each player's own roster is read later, after the preceding orders.
    fn targets(world: &crate::World) -> Option<(Vec<UnitHandle>, Vec<Option<UnitHandle>>)> {
        let view = WorldView::from_world(world)?;
        let mut resources = Vec::new();
        let mut newest = vec![None; view.num_players() as usize];
        for (p, last) in newest.iter_mut().enumerate() {
            let Some(player) = view.player(p) else { continue };
            for u in player.units_in(world) {
                if p == 0 {
                    if u.resource_amount() > 0 && u.has_tile_node() && resources.len() < 4 {
                        resources.push(u.key());
                    }
                } else if let Some((c, _, _)) = usable(world, &u) {
                    *last = Some(c.key());
                }
            }
        }
        Some((resources, newest))
    }

    struct Roster {
        player: PlayerHandle,
        mobile: Vec<UnitHandle>,
        buildings: Vec<UnitHandle>,
    }

    fn roster(world: &crate::World, index: usize) -> Option<Roster> {
        let player = WorldView::from_world(world)?.player(index)?;
        let (mut mobile, mut buildings) = (Vec::new(), Vec::new());
        for u in player.units_in(world) {
            let Some((c, stats, class)) = usable(world, &u) else { continue };
            let velocity: f32 = stats.upgrade().fields.max_velocity;
            let ty = class.unit_type();
            if velocity > 0.0 && mobile.len() < 10 {
                mobile.push(c.key());
            } else if (ty == known::unit::B_AIRPORT || ty == known::unit::B_NAVY_YARD || class.tile_size() > 1)
                && buildings.len() < 3
            {
                buildings.push(c.key());
            }
        }
        (!mobile.is_empty()).then_some(Roster { player: player.key(), mobile, buildings })
    }

    struct SweepPlayers {
        targets: Option<(Vec<UnitHandle>, Vec<Option<UnitHandle>>)>,
        player: usize,
    }
    struct CaseTargets {
        unit: UnitHandle,
        far: [f32; 3],
        near: [f32; 3],
        tile: (i64, i64),
    }
    impl SweepPlayers {
        fn next(&mut self, world: &crate::World) -> Option<(Roster, Option<UnitHandle>, CaseTargets)> {
            if self.targets.is_none() {
                self.targets = targets(world);
            }
            let (resources, newest) = self.targets.as_ref()?;
            let n = newest.len();
            while self.player < n {
                let index = self.player;
                self.player += 1;
                let Some(roster) = roster(world, index) else { continue };
                let target = (1..n).find_map(|k| newest[(index + k) % n]);
                let resource = (!resources.is_empty()).then(|| resources[index % resources.len()]);
                let view = |u| UnitView::from_world_handle(world, u).expect("a live unit");
                let target = target
                    .filter(|&unit| view(unit).player_in(world).map(|q| q.key()) != Some(roster.player))
                    .unwrap_or_else(|| *roster.mobile.last().expect("a mobile unit"));
                let far = position(&view(target));
                let mut near = position(&view(roster.mobile[0]));
                near[0] += 2.;
                near[1] += 2.;
                return Some((
                    roster,
                    resource,
                    CaseTargets { unit: target, far, near, tile: view(target).tile_or_far() },
                ));
            }
            None
        }
    }

    /// Exercise the group commands without retaining a world borrow across any order.
    fn sweep(
        arena: &dyn crate::world::game_hooks::GameWorld,
        owner: &Arc<Recording>,
        groups: &mut impl crate::units::group_obj::GroupHost,
        sim_world: &mut crate::World,
    ) {
        let mut players = SweepPlayers { targets: None, player: 1 };
        while let Some((roster, resource, target)) = players.next(sim_world) {
            let Roster { player, mobile, buildings } = roster;
            let CaseTargets { unit: target, far, near, tile: (tx, ty) } = target;
            let mut all = mobile.clone();
            all.extend_from_slice(&buildings);
            let storage = buildings.first().copied().unwrap_or(mobile[0]);
            let mut s = Sweep { arena, owner, groups: &mut *groups, player, case: 0 };
            // moves: far and alone, far and together, near and queued, near and together, every formation kind
            for formation in FormationKind::ALL {
                let f = formation as u32;
                let g = s.group(if f < 4 { &all } else { &mobile }, formation, sim_world);
                let goal = moving(if f & 2 != 0 { near } else { far }, f & 1 != 0, 0.25 * f as f32);
                s.run(g, goal, Some(EEUnitActionID::kActionPrepareToMove), f >= 4, false, sim_world);
                s.record(g, &all, &[], sim_world);
            }
            // attacks: a unit (special), a unit queued, the ground
            for k in 0..3 {
                let g = s.group(&all, FormationKind::LongLine, sim_world);
                let goal = if k < 2 {
                    SweepGoal::Ready(goal_calls::attack_in(
                        arena,
                        true,
                        Some(mobile[0]),
                        Some(target),
                        false,
                        sim_world,
                    ))
                } else {
                    SweepGoal::Seed(GoalSeed::Ground(far))
                };
                let action =
                    if k < 2 { EEUnitActionID::kActionAttackEnemyUnit } else { EEUnitActionID::kActionAttackLocation };
                s.run(g, goal, Some(action), k == 1, k == 0, sim_world);
                s.record(g, &all, &[], sim_world);
            }
            // gather, then drop off, plain and queued
            if let Some(resource) = resource {
                for k in 0..4 {
                    let g = s.group(&mobile, FormationKind::ShortLine, sim_world);
                    let goal = GoalSeed::Gather { resource: Some(resource), storage: Some(storage) };
                    let action = if k < 2 {
                        EEUnitActionID::kActionGatherResource
                    } else {
                        EEUnitActionID::kActionDropoffResource
                    };
                    s.run(g, goal, Some(action), k & 1 != 0, false, sim_world);
                    s.record(g, &mobile, &[], sim_world);
                }
            }
            // heal, explore, unload, disband
            let g = s.group(&all, FormationKind::LooseLine, sim_world);
            let goal = SweepGoal::Ready(goal_calls::heal_in(arena, true, *mobile.last().expect("a unit"), sim_world));
            s.run(g, goal, Some(EEUnitActionID::kActionHealUnit), false, false, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&all, FormationKind::StaggeredLine, sim_world);
            let goal = GoalSeed::Explore;
            s.run(g, goal, Some(EEUnitActionID::kActionFindUnexploredArea), false, false, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&all, FormationKind::DeepWedge, sim_world);
            let goal = SweepGoal::Ready(goal_calls::unload_in(
                arena,
                true,
                mobile[0],
                [tx as f32 as i32, ty as f32 as i32],
                sim_world,
            ));
            s.run(g, goal, Some(EEUnitActionID::kActionUnloadTransport), false, false, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&mobile, FormationKind::ShortLine, sim_world);
            let goal = moving(far, false, 0.0);
            s.run(g, goal, Some(EEUnitActionID::kActionDisband), false, false, sim_world);
            s.record(g, &mobile, &[], sim_world);
            // patrol along the player's first town patrol with a last point (the host finds it)
            if let Some((g, patrol)) = s.group_when(
                &all,
                FormationKind::ShallowWedge,
                crate::units::player_lists::first_town_patrol,
                sim_world,
            ) {
                let goal = GoalSeed::TownPatrol(patrol);
                s.run(g, goal, Some(EEUnitActionID::kActionMoveToNextPatrolPoint), false, false, sim_world);
                s.record(g, &all, &[], sim_world);
            }
            // the spreads (a fresh group of all the units each)
            let g = s.group(&all, FormationKind::LongLine, sim_world);
            let goal = moving(far, false, 0.0);
            s.run(g, goal, None, false, false, sim_world);
            ag_host::GroupAction::AroundUnit { target: Some(target), tile: [tx as i32, ty as i32] }
                .apply(arena, g, sim_world);
            s.record(g, &all, &[], sim_world);
            if resource.is_some() {
                let g = s.group(&all, FormationKind::LongLine, sim_world);
                let goal = moving(far, false, 0.0);
                s.run(g, goal, None, true, false, sim_world);
                ag_host::GroupAction::AroundResource(resource).apply(arena, g, sim_world);
                s.record(g, &all, &[], sim_world);
            }
            let (g, (sx, sy)) = s
                .group_when(
                    &all,
                    FormationKind::LooseLine,
                    |world, _| Some(UnitView::from_world_handle(world, storage).expect("live storage").tile_or_far()),
                    sim_world,
                )
                .unwrap();
            let goal = moving(far, false, 0.0);
            s.run(g, goal, None, false, false, sim_world);
            ag_host::GroupAction::AroundTile([sx as i32, sy as i32]).apply(arena, g, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&all, FormationKind::LooseLine, sim_world);
            let goal = moving(far, false, 0.0);
            s.run(g, goal, None, false, false, sim_world);
            ag_host::GroupAction::ForUnload([tx as i32, ty as i32]).apply(arena, g, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&all, FormationKind::ShortLine, sim_world);
            ag_host::GroupAction::KeepAttackers.apply(arena, g, sim_world);
            s.record(g, &all, &[], sim_world);
            let g = s.group(&all, FormationKind::ShortLine, sim_world);
            ag_host::GroupAction::KeepMobile.apply(arena, g, sim_world);
            s.record(g, &all, &[], sim_world);
            // the reserved destinations: every unit's position told, then points at, near and away from them
            let (g, probes) = s
                .build(
                    &all,
                    FormationKind::ShortLine,
                    |_, _| Some(()),
                    |world, group, ()| reserve_positions(world, group, &all),
                    sim_world,
                )
                .expect("probe group");
            s.record(g, &all, &probes, sim_world);
        }
    }

    /// `EEActiveGroupCaptureSweep()` (EE-SIM's game end, with the capture's groups profile): the capture only takes AGPL
    /// records while it runs, and alone.
    pub fn active_group_sweep(
        arena: &dyn crate::world::game_hooks::GameWorld,
        owner: &Arc<Recording>,
        sim_world: &mut crate::World,
    ) {
        if !owner.active() {
            return;
        }
        owner.only(&[TAG]);
        owner.exclusive(true);
        sweep(arena, owner, &mut crate::units::group_host::GameGroups::for_owner(arena), sim_world);
        owner.exclusive(false);
        owner.only(&[]);
    }
}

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

fn reserve_positions(world: &mut crate::World, group: crate::ids::GroupId, units: &[UnitHandle]) -> Vec<[f32; 3]> {
    let mut probes = Vec::with_capacity(5);
    for &unit in units {
        let reservation = UnitView::from_world_handle(world, unit).map(|u| (u.id(), position(&u)));
        let (id, at) = reservation.unwrap_or_default();
        go::tell_group(world, group, id, at);
        if probes.len() < 5 {
            probes.push(reservation.expect("a live unit").1);
        }
    }
    probes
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
fn record_group(
    r: &mut capture_record::Record,
    w: &crate::World,
    player: PlayerHandle,
    g: crate::ids::GroupId,
    probes: &[[f32; 3]],
) {
    let pid = w.player_by_handle(player).map_or(0, |pl| pl.raw_id());
    r.u32(pid);
    let group = w.groups().get(g);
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
    r.u32(u32::from(fields.moves_together));
    let lists = w.player_by_handle(player).and_then(|p| p.group_lists.as_ref()).expect("live player for group lists");
    r.u32(lists.pending.len() as u32);
}

/// The queue length is read after the current goal callback. Each queue
/// is copied only as we reach it. A location call may edit a later queue.
struct CapturePass<'a> {
    player: PlayerHandle,
    group: crate::ids::GroupId,
    probes: Option<&'a [[f32; 3]]>,
    members: std::slice::Iter<'a, UnitHandle>,
    current: Option<UnitHandle>,
    queues: Option<std::ops::Range<usize>>,
    goals: std::vec::IntoIter<Option<crate::ids::GoalId>>,
}

enum CaptureStep {
    Location(GoalCall),
    FinalDraw(Result<f32, crate::world::game_hooks::PendingDraw>),
}

// A trace may inspect the group or replace the session. Emit only a
// complete record for the session that supplied the final member.
fn write_draw(
    r: &mut capture_record::Record,
    draw: Result<f32, crate::world::game_hooks::PendingDraw>,
    owner: &dyn crate::world::game_hooks::GameWorld,
    sim_world: &mut crate::World,
) -> bool {
    let draw = match draw {
        Ok(draw) => draw,
        Err(wait) => {
            let Some(draw) = wait.finish(owner, sim_world) else { return false };
            draw
        }
    };
    r.i32(ee_base::random::RandomStream::integer_from_draw(draw, 0, 0x3fff_ffff));
    true
}

impl<'a> CapturePass<'a> {
    fn new(
        player: PlayerHandle,
        group: crate::ids::GroupId,
        members: &'a [UnitHandle],
        probes: &'a [[f32; 3]],
    ) -> Self {
        Self {
            player,
            group,
            probes: Some(probes),
            members: members.iter(),
            current: None,
            queues: None,
            goals: Vec::new().into_iter(),
        }
    }

    fn advance(&mut self, world: &mut crate::World, r: &mut capture_record::Record) -> CaptureStep {
        if let Some(probes) = self.probes.take() {
            record_group(r, world, self.player, self.group, probes);
        }
        loop {
            let goal = if let Some(unit) = self.current {
                let v = UnitView::from_world_handle(world, unit).expect("live sweep member");
                let queues = self.queues.get_or_insert_with(|| {
                    let n = v.goal_queue_count_in(world);
                    r.u32(n as u32);
                    0..n
                });
                if let Some(goal) = self.goals.next() {
                    goal
                } else if let Some(index) = queues.next() {
                    let goals =
                        crate::units::goals::with_queue_in(world, unit, index, |q| q.goals.clone()).unwrap_or_default();
                    r.u32(goals.len() as u32);
                    self.goals = goals.into_iter();
                    continue;
                } else {
                    let c = v.complex_fields();
                    r.u32(v.command_type() as u32);
                    r.u32(c.formation_slot);
                    r.i32(c.formation_rank);
                    r.u32(u32::from(c.is_special_attack));
                    r.u32(u32::from(v.active_group_id() == Some(self.group)));
                    r.u32(u32::from(v.active_group_id().is_some()));
                    self.current = None;
                    self.queues = None;
                    continue;
                }
            } else {
                let Some(&unit) = self.members.next() else {
                    return CaptureStep::FinalDraw(world.try_gameplay_draw());
                };
                let Some(v) = UnitView::from_world_handle(world, unit) else { continue };
                self.current = Some(unit);
                r.u32(v.id());
                r.i32(v.hit_points() as i32);
                v.goal_id()
            };
            if goal.is_none() {
                r.i32(-1);
                continue;
            }
            let (kind, id, call) =
                GoalRecord::in_world(world, goal).prepare(goal, super::rust_goal::GoalAction::Location);
            r.i32(kind.map_or(0, |kind| kind as i32));
            r.u32(id);
            return CaptureStep::Location(call);
        }
    }
}

fn write_location(r: &mut capture_record::Record, point: [f32; 3]) {
    for coordinate in point {
        r.f32(coordinate);
    }
}

#[cfg(test)]
#[path = "ag_sweep_tests.rs"]
mod tests;
