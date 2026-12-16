//! Bind the pointer repair to the live unit and its owning player.

use super::*;
use crate::units::cu_body::game::Game;
use crate::units::dop_records::{RecordEdit, RecordUpdate};
use crate::units::{cu_body, goal_calls, goal_obj, goals, host_fwd, player_lists, rec};
use crate::world::unit_fields::behavior_id_from_index;

struct Repair<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    version: Version,
}

impl GoalRepair for Repair<'_> {
    fn queues(&self) -> usize {
        goals::queue_count(self.owner, self.unit)
    }
    fn repair(&mut self, queue: usize, index: usize) -> Option<(u64, i32)> {
        let (goal, call) = rec::with_world_unit_in(self.owner, self.unit, |world, _, u| {
            let goal = u.owned_goal_queue(queue)?.goal(index)?;
            let call = goal_obj::GoalCall::from_record(
                goal,
                crate::units::rust_goal::GoalAction::Repair,
                world.goals().get_raw(goal),
            );
            Some((goal, call))
        })??;
        let status = call.invoke_in(self.owner, (self.version.major.into(), self.version.minor.into()));
        Some((goal, status as i32))
    }
    fn finish(&mut self, repaired: Repaired) -> bool {
        repaired.commit_in(self.owner, self.unit)
    }
    fn clear(&mut self, queue: usize) {
        goals::clear_queue_in(self.owner, self.unit, queue);
    }
    fn idle_after_failure(&mut self) {
        let idle = rec::with_world_unit_in(self.owner, self.unit, |w, _, u| {
            u.unit.mUnitClass.is_some()
                && crate::world::UnitView::from_world_handle(w, self.unit).map_or(0, |u| u.command_type()) != 6000
        })
        .unwrap_or(false);
        if idle {
            cu_body::start_action(&mut Game::for_owner(self.owner), self.unit, ACTION_IDLE);
            crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
                if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
                    if u.complex.mCurrentPhysicsAction != PHYSICS_ACTION_REPAIRED {
                        UnitEdit::PhysicsAction(PHYSICS_ACTION_REPAIRED).apply(u);
                    }
                }
            });
        }
    }
}

impl Repair<'_> {
    fn edit(&self, edit: UnitEdit) {
        RecordEdit::Unit(edit).commit_in(self.owner, self.unit);
    }
    fn patrol(&self, result: i32) -> i32 {
        crate::units::dop_records::RestorePatrol(result).commit_in(self.owner, self.unit)
    }
    fn research(&self) {
        RepairResearch.commit_in(self.owner, self.unit);
    }

    fn gathered_and_owner(&self) -> bool {
        if let Some(gathered) = links::Resource::Gathered.commit_in(self.owner, self.unit) {
            crate::units::cu_misc::set_gathered_resource(&mut Game::for_owner(self.owner), self.unit, gathered);
        }
        let allow_ghosts = crate::save_versions::EESaveHasGhosts(self.version.major, self.version.minor);
        match (links::References { allow_ghosts }).commit_in(self.owner, self.unit) {
            std::ops::ControlFlow::Continue(missing_owner) => missing_owner,
            std::ops::ControlFlow::Break(init) => {
                let unit = crate::units::u12a_small::game::create_unit(self.owner);
                links::CreatedAttacker { unit, init }.commit_in(self.owner, self.unit)
            }
        }
    }
    // Repair uses the stats graphic, even while the linked model is a foundation.
    fn stats_model(world: &crate::World, handle: u64) -> host_fwd::UnitModel {
        let record = rec::unit_in(world, handle);
        let model = record.and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        host_fwd::UnitModel::from_record(world, record, model.map_or(0, |stats| stats.links.mModel.raw() as u64))
    }
    fn model_and_wonder(&self) {
        let model = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            let model = host_fwd::UnitModel::linked(step.world, rec::unit_in(step.world, step.handle));
            let parts = model.assets.graphics.turret_count(model.handle);
            if let Some(u) = rec::unit_mut_in(step.world, step.handle) {
                UnitEdit::ResizeTurrets(parts).apply(u);
            }
            Self::stats_model(step.world, step.handle)
        });
        let (start, last) = model
            .assets
            .graphics
            .fields(model.handle)
            .map(|g| (g.mStartFrames[model.animation], g.mLastFrames[model.animation]))
            .unwrap_or_default();
        if last <= model.frame {
            crate::units::cu_small::set_animation_frame(&mut Game::for_owner(self.owner), self.unit, start as i64);
        }
        // Resolve the research post first. A post can wake the preloader,
        // so only start the wonder walk once it has returned.
        use crate::units::player_units::wonders::{Pause, Pending};
        use crate::units::tech_cases::UnitPreload;
        enum Action {
            Load(UnitPreload),
            Wonder(Pause),
        }
        let mut posted = false;
        let mut pending: Option<Pending> = None;
        loop {
            let pause = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
                let world = step.world;
                let power = match pending.take() {
                    Some(power) => power,
                    None => {
                        let (unit, class) = rec::unit_and_class_in(world, step.handle)?;
                        if !posted && unit.complex.mCurrentResearch != TECH_NONE {
                            return Some(Action::Load(UnitPreload::read(
                                world,
                                step.handle,
                                crate::world::preload::MediaPost::LoadTechnology,
                                unit.complex.mCurrentResearch,
                            )));
                        }
                        let tech = class.map_or(0, |c| c.fields.mTechnology);
                        let kind = unit
                            .rts
                            .mPlayer
                            .and_then(|id| world.player(id))
                            .and_then(|p| p.objects.mTechnologies)
                            .and_then(|tree| world.tech().tree_get(tree, tech))
                            .and_then(|node| world.tech().node_data(node))
                            .map(|n| n.fields.mKind);
                        let loading = wonder_timer(self.version, kind, unit.unit.mHitPoints, unit.complex.mIsBuilt)?;
                        let player = rec::player_handle_in(world, unit.rts.mPlayer);
                        assert_ne!(player, 0, "a player host");
                        Pending::added(player, step.handle, loading)
                    }
                };
                power.advance(world).map(Action::Wonder)
            });
            match pause {
                Some(Action::Load(post)) => {
                    post.post();
                    posted = true;
                }
                Some(Action::Wonder(call)) => pending = Some(call.resume(self.owner)),
                None => break,
            }
        }
    }
    fn restore_links_and_behavior(&self, stranded: bool) {
        crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            let world = step.world;
            links::Held.apply(world, step.handle);
            if stranded {
                let player = crate::units::player_units::Roster::OwnerOf(step.handle).resolve(world);
                player_lists::append_stranded(world, player, vec![step.handle]);
            }
            let Some((u, class)) = rec::unit_and_class_in(world, step.handle) else {
                return;
            };
            let index = u.pending_load_refs().map_or(0, |p| p.behavior);
            let restored =
                behavior(self.version, index, u.complex.mBehavior, class.and_then(|c| c.links.mBehavior), |i| {
                    behavior_id_from_index(world, i)
                });
            let player = rec::player_handle_in(world, u.rts.mPlayer);
            let Some(u) = rec::unit_mut_in(world, step.handle) else {
                return;
            };
            UnitEdit::Behavior(restored).apply(u);
            if player != 0 {
                let model = Self::stats_model(world, step.handle);
                let part = model.assets.graphics.part(model.handle, model.animation, crate::geom::graphic::Tags::Count);
                if part.tag_count.is_some_and(|count| count as u32 <= model.weapon_tag as u32) {
                    if let Some(u) = rec::unit_mut_in(world, step.handle) {
                        UnitEdit::WeaponTag(0).apply(u);
                    }
                }
            }
        });
        if let Some(last) = links::Resource::Last.commit_in(self.owner, self.unit) {
            crate::units::cu_world::set_last_resource(&mut Game::for_owner(self.owner), self.unit, last);
        }
    }

    fn effects_and_goals(&self, auto: bool) {
        use crate::tech::{area_effect::UnitEffectList, area_records::AreaLinks};
        let (saved, expired) = crate::units::unit_queries::UnitQueries { unit: self.unit, class: 0 }
            .inspect_target_for(self.owner, |target| {
                let u = target.unit().expect("live effect owner");
                let expired = (u.unit.mHitPoints < 1).then(|| {
                    AreaLinks::capture(target.world, self.unit, UnitEffectList::Generated).expect("live effect owner")
                });
                (u.complex.mNumAreaEffects, expired)
            });
        if let Some(links) = expired {
            links.release(self.owner);
            self.edit(UnitEdit::ClearReleasedEffects);
        } else {
            crate::units::cu_world::make_area_effects(&mut Game::for_owner(self.owner), self.unit);
            if crate::save_versions::EESaveHasRunningState(self.version.major, self.version.minor) {
                self.edit(UnitEdit::AreaEffects(saved));
            }
        }
        let count = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            goals::refresh_both_in(step.world, step.handle);
            goals::with_queue_in(step.world, step.handle, 0, |q| q.len()).unwrap_or(0)
        });
        if auto {
            trim_waypoints(count, || {
                let trailing = rec::with_world_unit_in(self.owner, self.unit, |world, _, u| {
                    let goal = *u.owned_goal_queue(0)?.goals.last()?;
                    let record = world.goals().get_raw(goal)?;
                    Some(
                        record.kind == Goal::kGoalLocation as u8
                            && goal_calls::location_goal_of_in(world, goal).auto_waypoint,
                    )
                })
                .flatten();
                if trailing != Some(true) {
                    return false;
                }
                goals::pop_delete_queue(self.owner, self.unit, 0, false);
                true
            });
        }
        crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            let world = step.world;
            let Some((u, class)) = rec::unit_and_class_in(world, step.handle) else {
                return;
            };
            let rot = class.map_or(0, |c| c.fields.mRottingTime);
            if rot < u.complex.mRottingAwayTime {
                RecordEdit::Unit(UnitEdit::RottingTime(rot)).apply(world, step.handle);
            }
            if self.version.major == 0 && self.version.minor <= 0xca {
                RecordEdit::ClassDeletability.apply(world, step.handle);
            }
            let Some((u, class)) = rec::unit_and_class_in(world, step.handle) else {
                return;
            };
            if class.is_some_and(|c| matches!(c.fields.mCategory, 6 | 0x16))
                && crate::world::UnitView::from_world_handle(world, step.handle)
                    .is_some_and(|u| u.command_type() == 6001)
                && u.unit.mResourceAmount != 0
            {
                RecordEdit::Unit(UnitEdit::Resource(0)).apply(world, step.handle);
            }
        });
    }
}

impl PendingRepair {
    pub fn finish(self, owner: &dyn crate::world::game_hooks::GameWorld) {
        let Self { unit, version, mut phase } = self;
        let mut repair = Repair { owner, unit, version };
        if matches!(phase, RepairPhase::StartIdle) {
            cu_body::start_action(&mut Game::for_owner(owner), unit, ACTION_IDLE);
            phase = RestoreLinks.commit_in(owner, unit);
        }
        if matches!(phase, RepairPhase::Classless) {
            repair_goals(&mut repair, version, false);
            return;
        }
        let (result, auto) = repair_goals(&mut repair, version, true);
        repair.patrol(result);
        let missing_transport = links::Parts.commit_in(owner, unit);
        repair.research();
        let missing_owner = repair.gathered_and_owner();
        repair.model_and_wonder();
        repair.restore_links_and_behavior(missing_transport || missing_owner);
        repair.effects_and_goals(auto);
    }
}
