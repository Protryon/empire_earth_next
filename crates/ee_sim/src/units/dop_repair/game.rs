//! Bind the pointer repair to the live unit and its owning player.

use super::*;
use crate::units::cu_body::game::Game;
use crate::units::dop_records::RecordUpdate;
use crate::units::{cu_body, goals, host_fwd, player_lists, rec};

use crate::units::player_units::wonders::{Pause, Pending};
use crate::world::preload::PreloadPost;
use std::ops::ControlFlow;

struct Repair {
    walk: GoalRepairs,
    stranded: bool,
}

enum Stage {
    Goals(Returned),
    Ghost(links::CreatedAttacker),
    Model,
    Research,
    Wonder(Option<Pending>),
    Links,
    Tail(RepairTail),
}

enum Work {
    RepairGoal(Option<crate::ids::GoalId>, crate::units::goal_obj::GoalCall),
    Clear(usize),
    Idle,
    Create(crate::units::world_save::GhostInit),
    Frame(i64),
    Load(PreloadPost),
    Wonder(Pause),
    Tail(RepairTail, TailWork),
    Publish(Stage),
}

impl Repair {
    // Repair uses the stats graphic, even while the linked model is a foundation.
    fn stats_model(world: &crate::World, handle: u64) -> host_fwd::UnitModel {
        let record = rec::unit_in(world, handle);
        let model = record.and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        host_fwd::UnitModel::from_record(world, record, model.map_or(0, |stats| stats.links.mModel.raw() as u64))
    }
    fn repair_model(world: &mut crate::World, unit: u64) -> Option<i64> {
        let model = host_fwd::UnitModel::linked(world, rec::unit_in(world, unit));
        let parts = model.graphics.turret_count(model.handle);
        if let Some(u) = rec::unit_mut_in(world, unit) {
            UnitEdit::ResizeTurrets(parts).apply(u);
        }
        let model = Self::stats_model(world, unit);
        let (start, last) = model
            .graphics
            .fields(model.handle)
            .map(|g| (g.mStartFrames[model.animation], g.mLastFrames[model.animation]))
            .unwrap_or_default();
        (last <= model.frame).then_some(i64::from(start))
    }

    fn restore_behavior(&self, world: &mut crate::World, unit: u64) {
        let Some((u, class)) = rec::unit_and_class_in(world, unit) else {
            return;
        };
        let restored = restored_behavior(world, u, class, (self.walk.version.major, self.walk.version.minor));
        let player = rec::player_handle_in(world, u.rts.mPlayer);
        let Some(u) = rec::unit_mut_in(world, unit) else {
            return;
        };
        UnitEdit::Behavior(restored).apply(u);
        if player != 0 {
            let model = Self::stats_model(world, unit);
            let count = model.graphics.weapon_count(model.handle, model.animation);
            if count.is_some_and(|count| count <= model.weapon_tag as u32) {
                if let Some(u) = rec::unit_mut_in(world, unit) {
                    UnitEdit::WeaponTag(0).apply(u);
                }
            }
        }
    }

    fn restore_links(&self, world: &mut crate::World, unit: u64) {
        links::Held.apply(world, unit);
        if self.stranded {
            let player = crate::units::player_units::Roster::OwnerOf(crate::ids::UnitHandle::from_u64(unit))
                .resolve_key(world)
                .expect("live player for mLists");
            player_lists::append_stranded(world, player, vec![unit]);
        }
        self.restore_behavior(world, unit);
        links::Resource::Last.apply(world, unit);
    }
}

/// Keep progressing in the current world until a callback, a media post,
/// or a pending output requires leaving it. Rebind by handle on return.
impl RecordUpdate for (&mut Repair, Stage) {
    type Output = Option<Work>;

    fn apply(self, world: &mut crate::World, unit: u64) -> Self::Output {
        let (repair, mut stage) = self;
        let version = repair.walk.version;
        loop {
            stage = match stage {
                Stage::Goals(returned) => match (&mut repair.walk, returned).apply(world, unit) {
                    GoalWork::Repair(goal, call) => return Some(Work::RepairGoal(goal, call)),
                    GoalWork::Clear(queue) => return Some(Work::Clear(queue)),
                    GoalWork::Idle => return Some(Work::Idle),
                    GoalWork::Classless => return None,
                    GoalWork::Ready { missing_transport, references } => {
                        repair.stranded = missing_transport;
                        match references {
                            ControlFlow::Continue(missing_owner) => repair.stranded |= missing_owner,
                            ControlFlow::Break(init) => return Some(Work::Create(init)),
                        }
                        Stage::Model
                    }
                },
                Stage::Ghost(ghost) => {
                    repair.stranded |= ghost.apply(world, unit);
                    Stage::Model
                }
                Stage::Model => {
                    if let Some(frame) = Repair::repair_model(world, unit) {
                        return Some(Work::Frame(frame));
                    }
                    Stage::Research
                }
                Stage::Research => {
                    if let Some(post) = research_post(world, unit) {
                        return Some(Work::Load(post));
                    }
                    Stage::Wonder(None)
                }
                Stage::Wonder(pending) => {
                    let power = pending.or_else(|| repair_wonder(world, unit, version));
                    if let Some(call) = power.and_then(|power| power.advance(world)) {
                        return Some(Work::Wonder(call));
                    }
                    Stage::Links
                }
                Stage::Links => {
                    repair.restore_links(world, unit);
                    Stage::Tail(RepairTail::begin(world, unit, version))
                }
                Stage::Tail(mut tail) => {
                    let work = tail.advance(world, unit, version, repair.walk.auto)?;
                    return Some(Work::Tail(tail, work));
                }
            };
            if world.has_outputs() {
                return Some(Work::Publish(stage));
            }
        }
    }
}

impl PendingRepair {
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) {
        let Self { unit, version, phase } = self;
        if matches!(phase, RepairPhase::StartIdle) {
            cu_body::start_action(
                &mut Game::for_owner(owner),
                crate::ids::UnitHandle::from_u64(unit),
                ACTION_IDLE,
                sim_world,
            );
        }
        if crate::save_versions::EESaveHasGhosts(version.major, version.minor) {
            use crate::units::world_save::{request_ghost, GhostRequest};
            if let Some(id) = links::missing_owner(sim_world, unit) {
                if let GhostRequest::Create(init) = request_ghost(sim_world, id) {
                    let handle = crate::units::u12a_small::game::create_unit(owner, sim_world);
                    init.apply(sim_world, handle);
                }
            }
        }
        let mut repair = Repair { walk: GoalRepairs::new(version, phase), stranded: false };
        let mut stage = Stage::Goals(Returned::Start);
        while let Some(work) = (&mut repair, stage).commit_in(owner, unit, sim_world) {
            stage = match work {
                Work::RepairGoal(goal, call) => {
                    let status = call.invoke_in(
                        owner,
                        crate::units::rust_goal::GoalArgs::Version(version.major, version.minor),
                        sim_world,
                    ) as i32;
                    Stage::Goals(Returned::Goal { goal, status })
                }
                Work::Clear(queue) => {
                    goals::clear_queue_in(owner, unit, queue, sim_world);
                    Stage::Goals(Returned::Cleared(queue))
                }
                Work::Idle => {
                    cu_body::start_action(
                        &mut Game::for_owner(owner),
                        crate::ids::UnitHandle::from_u64(unit),
                        ACTION_IDLE,
                        sim_world,
                    );
                    Stage::Goals(Returned::Idled)
                }
                Work::Create(init) => Stage::Ghost(links::CreatedAttacker {
                    unit: crate::units::u12a_small::game::create_unit(owner, sim_world),
                    init,
                }),
                Work::Frame(start) => {
                    crate::units::cu_small::set_animation_frame(
                        &mut Game::for_owner(owner),
                        crate::ids::UnitHandle::from_u64(unit),
                        start,
                        sim_world,
                    );
                    Stage::Research
                }
                Work::Load(post) => {
                    post.post(sim_world);
                    Stage::Wonder(None)
                }
                Work::Wonder(call) => Stage::Wonder(Some(call.resume(owner, sim_world))),
                Work::Publish(next) => next,
                Work::Tail(tail, work) => {
                    match work {
                        TailWork::Effects(work) => work.deliver(owner, sim_world),
                        TailWork::Pop => goals::pop_delete_queue(owner, unit, 0, false, sim_world),
                    }
                    Stage::Tail(tail)
                }
            };
        }
    }
}
