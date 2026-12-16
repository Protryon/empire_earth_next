//! Bind the pointer repair to the live unit and its owning player.

use super::*;
use crate::units::cu_body::game::Game;
use crate::units::dop_records::{RecordEdit, RecordUpdate};
use crate::units::{cu_body, goal_calls, goals, host_fwd, player_lists, rec};
use crate::world::unit_fields::behavior_id_from_index;

struct Repair<'a> {
    owner: &'a dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    version: Version,
}

impl Repair<'_> {
    // Repair uses the stats graphic, even while the linked model is a foundation.
    fn stats_model(world: &crate::World, handle: u64) -> host_fwd::UnitModel {
        let record = rec::unit_in(world, handle);
        let model = record.and_then(|u| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats)));
        host_fwd::UnitModel::from_record(world, record, model.map_or(0, |stats| stats.links.mModel.raw() as u64))
    }
    fn model_and_wonder(&self, references: std::ops::ControlFlow<crate::units::world_save::GhostInit, bool>) -> bool {
        let references = references.map_break(|init| links::CreatedAttacker {
            unit: crate::units::u12a_small::game::create_unit(self.owner),
            init,
        });
        let (missing_owner, model) = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            let missing_owner = match references {
                std::ops::ControlFlow::Continue(missing_owner) => missing_owner,
                std::ops::ControlFlow::Break(ghost) => ghost.apply(step.world, step.handle),
            };
            let model = host_fwd::UnitModel::linked(step.world, rec::unit_in(step.world, step.handle));
            let parts = model.assets.graphics.turret_count(model.handle);
            if let Some(u) = rec::unit_mut_in(step.world, step.handle) {
                UnitEdit::ResizeTurrets(parts).apply(u);
            }
            (missing_owner, Self::stats_model(step.world, step.handle))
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
        missing_owner
    }

    fn restore_behavior(&self, world: &mut crate::World, unit: u64) {
        let Some((u, class)) = rec::unit_and_class_in(world, unit) else {
            return;
        };
        let index = u.pending_load_refs().map_or(0, |p| p.behavior);
        let restored = behavior(self.version, index, u.complex.mBehavior, class.and_then(|c| c.links.mBehavior), |i| {
            behavior_id_from_index(world, i)
        });
        let player = rec::player_handle_in(world, u.rts.mPlayer);
        let Some(u) = rec::unit_mut_in(world, unit) else {
            return;
        };
        UnitEdit::Behavior(restored).apply(u);
        if player != 0 {
            let model = Self::stats_model(world, unit);
            let part = model.assets.graphics.part(model.handle, model.animation, crate::geom::graphic::Tags::Count);
            if part.tag_count.is_some_and(|count| count as u32 <= model.weapon_tag as u32) {
                if let Some(u) = rec::unit_mut_in(world, unit) {
                    UnitEdit::WeaponTag(0).apply(u);
                }
            }
        }
    }

    fn restore_links_and_effects(&self, stranded: bool, auto: bool) {
        use crate::tech::{area_effect::UnitEffectList, area_records::AreaLinks};
        let (saved, expired) = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            let world = step.world;
            links::Held.apply(world, step.handle);
            if stranded {
                let player = crate::units::player_units::Roster::OwnerOf(step.handle).resolve(world);
                player_lists::append_stranded(world, player, vec![step.handle]);
            }
            self.restore_behavior(world, step.handle);
            links::Resource::Last.apply(world, step.handle);
            let u = world.units().get_by_handle(step.handle).expect("live effect owner");
            let expired = (u.unit.mHitPoints < 1)
                .then(|| AreaLinks::capture(world, step.handle, UnitEffectList::Generated).expect("live effect owner"));
            (u.complex.mNumAreaEffects, expired)
        });
        let edit = if let Some(links) = expired {
            links.release(self.owner);
            Some(UnitEdit::ClearReleasedEffects)
        } else {
            crate::units::cu_world::make_area_effects(&mut Game::for_owner(self.owner), self.unit);
            crate::save_versions::EESaveHasRunningState(self.version.major, self.version.minor)
                .then_some(UnitEdit::AreaEffects(saved))
        };
        let count = crate::units::step::UnitStep::for_owner(self.owner, self.unit, |step| {
            if let Some(edit) = edit {
                RecordEdit::Unit(edit).apply(step.world, step.handle);
            }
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
        let Self { unit, version, phase } = self;
        if matches!(phase, RepairPhase::StartIdle) {
            cu_body::start_action(&mut Game::for_owner(owner), unit, ACTION_IDLE);
        }
        let mut walk = GoalRepairs::new(version, phase);
        let mut returned = Returned::Start;
        loop {
            returned = match (&mut walk, returned).commit_in(owner, unit) {
                GoalWork::Repair(goal, call) => {
                    let status = call.invoke_in(owner, (version.major.into(), version.minor.into())) as i32;
                    Returned::Goal { goal, status }
                }
                GoalWork::Clear(queue) => {
                    goals::clear_queue_in(owner, unit, queue);
                    Returned::Cleared(queue)
                }
                GoalWork::Idle => {
                    cu_body::start_action(&mut Game::for_owner(owner), unit, ACTION_IDLE);
                    Returned::Idled
                }
                GoalWork::Classless => return,
                GoalWork::Ready { missing_transport, references } => {
                    let repair = Repair { owner, unit, version };
                    let missing_owner = repair.model_and_wonder(references);
                    repair.restore_links_and_effects(missing_transport || missing_owner, walk.auto);
                    return;
                }
            };
        }
    }
}
