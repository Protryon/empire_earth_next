//! Bind the pointer repair to the live unit and its owning player.

use super::*;
use crate::ids::PatrolGroupId;
use crate::units::cu_body::game::Game;
use crate::units::dop_records::RecordEdit;
use crate::units::{cu_body, cu_fwd_view, goal_calls, goal_obj, goals, host_fwd, player_lists, rec, tech_cases};
use crate::world::unit_fields::behavior_id_from_index;
use crate::world::{game_hooks as world, unit::PendingComplexUnitRefs};

struct Repair {
    unit: u64,
    version: Version,
}

impl GoalRepair for Repair {
    fn queues(&self) -> usize {
        goals::unit_queues(self.unit).len()
    }
    fn goal(&self, queue: usize, index: usize) -> Option<u64> {
        goals::with_queue(self.unit, queue, |q| q.goal(index)).flatten()
    }
    fn repair(&mut self, goal: u64) -> i32 {
        goal_obj::invoke(
            goal,
            crate::units::rust_goal::EE_UNITS_GOAL_REPAIR,
            (self.version.major.into(), self.version.minor.into()),
        ) as i32
    }
    fn kind(&self, goal: u64) -> u8 {
        goal_obj::goal_kind_at(goal as usize)
    }
    fn restore_attacker(&mut self, goal: u64) {
        use crate::combat::goal_attack::*;
        if ee_combat_attack_of(goal).attacker != self.unit {
            ee_combat_attack_set_field(goal, 0, self.unit);
        }
    }
    fn repatrol(&mut self) {
        crate::units::player_rest::add_to_repatrol(
            &mut crate::units::player_rest::game::Game,
            self.player(),
            self.unit,
        );
    }
    fn auto(&self, goal: u64) -> bool {
        goal_calls::ee_units_location_goal_of(goal).auto_waypoint
    }
    fn resume_build(&mut self, goal: u64) {
        self.edit(UnitEdit::CurrentResearch(crate::units::build::technology(goal)));
    }
    fn clear(&mut self, queue: usize) {
        goals::clear_queue(self.unit, queue);
    }
    fn idle_after_failure(&mut self) {
        if self.has_class() && self.command() != 6000 {
            cu_body::start_action(&mut Game::default(), self.unit, ACTION_IDLE);
            if self.read(|u| u.complex.mCurrentPhysicsAction) != PHYSICS_ACTION_REPAIRED {
                self.edit(UnitEdit::PhysicsAction(PHYSICS_ACTION_REPAIRED));
            }
        }
    }
}

pub(crate) fn model_parts(unit: u64) -> i64 {
    let model = host_fwd::unit_model(unit);
    world::shared().graphics.turret_count(model) as i64
}

impl Repair {
    fn read<R: Default>(&self, f: impl FnOnce(&Unit) -> R) -> R {
        rec::with_unit(self.unit, f).unwrap_or_default()
    }
    fn pending(&self, f: impl FnOnce(&PendingComplexUnitRefs) -> u32) -> u32 {
        self.read(|u| u.pending_load_refs().map_or(0, f))
    }
    fn player(&self) -> u64 {
        rec::unit_player_handle(self.unit)
    }
    fn has_class(&self) -> bool {
        self.read(|u| u.unit.mUnitClass.is_some())
    }
    fn edit(&self, edit: UnitEdit) {
        RecordEdit::Unit(edit).commit(self.unit);
    }
    fn command(&self) -> u32 {
        goal_obj::with_world_read(|t| rec::unit_view(t, self.unit).map_or(0, |u| u.command_type()))
    }

    /// Resolve in the target arena and assign before referencing the peer.
    fn link(&self, target: u64, field: impl FnOnce(&mut EeUnitsComplexUnitFields) -> &mut Option<UnitId>) -> bool {
        rec::with_units_mut(|units| {
            let id = units.id_of_handle(target);
            if let Some(dst) = units.get_by_handle_mut(self.unit) {
                *field(&mut dst.complex) = id;
            }
            id.is_some()
        })
    }
    fn citizens_and_cargo(&self) {
        for i in 0..self.read(|u| u.complex.mCitizenBuildQueue.len()) {
            let saved = self.pending(|p| p.citizen_build_queue.get(i).copied().unwrap_or(0));
            let citizen = world::world_unit(saved);
            if self.link(citizen, |c| &mut c.mCitizenBuildQueue[i]) {
                cu_fwd_view::unit_reference(citizen);
            }
        }
        let count = self.read(|u| u.pending_load_refs().map_or(0, |p| p.cargo.len()));
        let mut cargo = Vec::with_capacity(count);
        for i in 0..count {
            let saved = self.pending(|p| p.cargo[i]);
            if player_lists::player_op(
                self.player(),
                player_lists::EE_UNITS_LISTS_LOADED_IDS,
                player_lists::ListOp::Has(saved.into()),
            ) != 0
            {
                continue;
            }
            let peer = world::world_complex(self.pending(|p| p.cargo[i]));
            cu_fwd_view::unit_reference(peer);
            cargo.push(rec::unit_id(peer));
        }
        self.edit(UnitEdit::RestoreCargo(cargo));
    }
    fn patrol(&self, result: i32) -> i32 {
        let saved = self.pending(|p| p.patrol_group);
        if saved == u32::MAX {
            self.edit(UnitEdit::Patrol(None));
            return result;
        }
        let group = crate::units::player_body::patrol_group(
            &mut crate::units::group_host::GameGroups,
            self.player(),
            saved.into(),
        );
        self.edit(UnitEdit::Patrol(PatrolGroupId::from_raw(group)));
        if let Some(id) = self.read(|u| u.complex.mPatrolGroup) {
            crate::units::patrol_group::reference(id.to_raw());
            result
        } else {
            3
        }
    }
    fn part(&self, saved: u32, field: impl FnOnce(&mut EeUnitsComplexUnitFields) -> &mut Option<UnitId>) -> bool {
        let target = world::world_complex(saved);
        self.link(target, field);
        if target != 0 {
            cu_fwd_view::unit_reference(target);
        }
        target != 0
    }
    fn parts_and_container(&self) -> bool {
        self.part(self.pending(|p| p.previous_part), |c| &mut c.mPreviousPart);
        self.part(self.pending(|p| p.next_part), |c| &mut c.mNextPart);
        self.part(self.pending(|p| p.home_base), |c| &mut c.mHomeBase);
        let carrier = world::world_complex(self.pending(|p| p.container));
        self.link(carrier, |c| &mut c.mContainer);
        if carrier == 0 {
            return false;
        }
        let can_carry = rec::with_unit_class(carrier, |_, class| class.fields.mTransportCapacity >= 1).unwrap_or(false);
        let valid = can_carry
            && rec::with_units(|units| {
                let Some(passenger) = units.id_of_handle(self.unit) else { return false };
                let Some(id) = units.get(passenger).map(|u| u.rts.mUnitID) else { return false };
                units.get_by_handle(carrier).is_some_and(|u| carries(u, passenger, id))
            });
        if valid {
            cu_fwd_view::unit_reference(carrier);
        } else {
            self.link(0, |c| &mut c.mContainer);
        }
        !valid
    }

    fn research(&self) {
        let current = self.read(|u| u.complex.mCurrentResearch);
        if current == TECH_NONE {
            self.edit(UnitEdit::ProductionTime(0));
        } else if current < TECH_LIMIT && !tech_cases::repair_technology(self.unit, current, false) {
            self.edit(UnitEdit::CurrentResearch(TECH_NONE));
            self.edit(UnitEdit::ProductionTime(0));
        }
        if cu_fwd_view::class_test(
            crate::units::cls_dispatch::EE_UNITS_BODY_IS_LAND_BUILDING,
            rec::unit_class_handle(self.unit),
        ) != 0
        {
            let current = self.read(|u| u.complex.mCurrentResearch);
            if current != TECH_NONE && current < TECH_LIMIT {
                tech_cases::repair_technology(self.unit, current, true);
            }
        }
        let queue = self.read(|u| u.complex.mBuildQueue.clone());
        let restored = repair_build_queue(queue, |tech| tech_cases::repair_technology(self.unit, tech, true));
        self.edit(UnitEdit::BuildQueue(restored));
    }

    fn gathered_and_owner(&self) -> bool {
        let gathered = world::world_eeunit(self.pending(|p| p.gathered_resource));
        self.link(0, |c| &mut c.mGatheredResource);
        if usable_resource(gathered) {
            crate::units::cu_misc::set_gathered_resource(&mut Game::default(), self.unit, gathered);
        }
        let id = self.pending(|p| p.last_attacker);
        let mut attacker = world::world_complex(id);
        self.link(attacker, |c| &mut c.mLastAttacker);
        if attacker == 0 && crate::save_versions::EESaveHasGhosts(self.version.major, self.version.minor) {
            attacker = host_fwd::find_loaded_ghost(id);
            self.link(attacker, |c| &mut c.mLastAttacker);
        }
        if attacker != 0 {
            cu_fwd_view::unit_reference(attacker);
        }
        let lost_owner = match self.pending(|p| p.owner) {
            0 | u32::MAX => {
                self.link(0, |c| &mut c.mOwner);
                false
            }
            id => !self.part(id, |c| &mut c.mOwner),
        };
        let mine = self.pending(|p| p.mine);
        let mine = if mine == u32::MAX || !self.has_class() { 0 } else { world::world_eeunit(mine) };
        self.link(mine, |c| &mut c.mMine);
        if mine != 0 {
            cu_fwd_view::unit_reference(mine);
        }
        lost_owner
    }

    fn model_and_wonder(&self) {
        let parts = model_parts(self.unit) as usize;
        self.edit(UnitEdit::ResizeTurrets(parts));
        let model = host_fwd::unit_stats_model(self.unit) as u64;
        let (anim, frame) = self.read(|u| (u.complex.mAnimation as usize, u.physical_model.frame));
        let (start, last) =
            rec::with_graphic_fields(model, |g| (g.mStartFrames[anim], g.mLastFrames[anim])).unwrap_or_default();
        if last <= frame {
            crate::units::cu_small::set_animation_frame(&mut Game::default(), self.unit, start as i64);
        }
        let research = self.read(|u| u.complex.mCurrentResearch);
        if research != TECH_NONE {
            host_fwd::preload_post(crate::world::preload::MediaPost::LoadTechnology, self.player(), research);
        }
        let tech = rec::with_unit_class(self.unit, |_, class| class.fields.mTechnology).unwrap_or_default();
        let node = host_fwd::tech_node_ptr(self.player(), i64::from(tech));
        let kind = rec::with_node_data(node, |d| d.fields.mKind);
        let (hp, built) = self.read(|u| (u.unit.mHitPoints, u.complex.mIsBuilt));
        if let Some(loading) = wonder_timer(self.version, kind, hp, built) {
            let refs = crate::units::player::refs_of(self.player()).expect("a player host");
            crate::units::player::with_ref(&refs, |p| p.add_wonder(self.unit as i64, loading));
        }
    }
    fn held_and_holder(&self, stranded: bool) {
        self.edit(UnitEdit::Herd(None));
        for i in (0..self.read(|u| u.complex.mHeldUnits.len())).rev() {
            let saved = self.pending(|p| p.held_units.get(i).copied().unwrap_or(0));
            let held = world::world_complex(saved);
            if self.link(held, |c| &mut c.mHeldUnits[i]) {
                cu_fwd_view::unit_reference(held);
            } else {
                self.edit(UnitEdit::EraseHeld(i));
            }
        }
        match self.pending(|p| p.holder) {
            u32::MAX => {
                self.link(0, |c| &mut c.mHolder);
            }
            id => {
                self.part(id, |c| &mut c.mHolder);
            }
        }
        if stranded {
            player_lists::player_op(
                self.player(),
                player_lists::EE_UNITS_LISTS_STRANDED,
                player_lists::ListOp::Add(self.unit),
            );
        }
    }

    fn behavior_and_resources(&self) {
        let index = self.pending(|p| p.behavior);
        let current = self.read(|u| u.complex.mBehavior);
        let class = rec::with_unit_class(self.unit, |_, class| class.links.mBehavior).flatten();
        self.edit(UnitEdit::Behavior(behavior(self.version, index, current, class, behavior_id_from_index)));
        if self.player() != 0 {
            let model = host_fwd::unit_stats_model(self.unit) as u64;
            let (anim, tag) = self.read(|u| (u.complex.mAnimation as usize, u.complex.mWeaponTagPoint));
            let part = world::shared().graphics.part(model, anim, crate::geom::graphic::Tags::Count);
            if part.tag_count.is_some_and(|count| count as u32 <= tag) {
                self.edit(UnitEdit::WeaponTag(0));
            }
        }
        let last = world::world_eeunit(self.pending(|p| p.last_resource));
        self.link(0, |c| &mut c.mLastResource);
        if usable_resource(last) {
            crate::units::cu_world::set_last_resource(&mut Game::default(), self.unit, last);
        }
    }

    fn effects_and_goals(&self, auto: bool) {
        let (hp, saved) = self.read(|u| (u.unit.mHitPoints, u.complex.mNumAreaEffects));
        if hp < 1 {
            crate::tech::area_records::release_list(self.unit, crate::tech::area_effect::UnitEffectList::Generated);
            self.edit(UnitEdit::ClearReleasedEffects);
        } else {
            crate::units::cu_world::make_area_effects(&mut Game::default(), self.unit);
            if crate::save_versions::EESaveHasRunningState(self.version.major, self.version.minor) {
                self.edit(UnitEdit::AreaEffects(saved));
            }
        }
        goals::refresh_goals(self.unit);
        goals::refresh_active_goal(self.unit);
        if auto {
            trim_waypoints(goals::queue_len(self.unit, 0).unwrap_or(0), || {
                let goal = goals::with_queue(self.unit, 0, |q| q.goal(q.len().wrapping_sub(1))).flatten().unwrap_or(0);
                if goal == 0 || self.kind(goal) != Goal::kGoalLocation as u8 || !self.auto(goal) {
                    return false;
                }
                goals::pop_delete_queue(self.unit, 0, false);
                true
            });
        }
        let rot = rec::with_unit_class(self.unit, |_, class| class.fields.mRottingTime).unwrap_or(0);
        if rot < self.read(|u| u.complex.mRottingAwayTime) {
            self.edit(UnitEdit::RottingTime(rot));
        }
        if self.version.major == 0 && self.version.minor <= 0xca {
            RecordEdit::ClassDeletability.commit(self.unit);
        }
        let category = rec::with_unit_class(self.unit, |_, class| class.fields.mCategory).unwrap_or(0);
        if matches!(category, 6 | 0x16) && self.command() == 6001 && self.read(|u| u.unit.mResourceAmount) != 0 {
            self.edit(UnitEdit::Resource(0));
        }
    }
}

fn usable_resource(unit: u64) -> bool {
    rec::with_unit(unit, |u| u.rts.mUnitID != 0 || u.unit.mResourceType != 0).unwrap_or(false)
}

/// Repair may call back into the world through goals, media and reference
/// changes. Only the saved IDs needed for the next step are fetched at a time.
pub(crate) fn repair_pointers(unit: u64, major: u32, minor: u32) -> i64 {
    let version = Version { major, minor };
    let mut repair = Repair { unit, version };
    if repair.read(|u| u.complex.mCommand.is_none() && u.unit.mUnitClass.is_some()) {
        cu_body::start_action(&mut Game::default(), unit, ACTION_IDLE);
    }
    if !repair.has_class() {
        repair.edit(UnitEdit::ClearClassless);
        return repair_goals(&mut repair, version, false).0.into();
    }
    repair.citizens_and_cargo();
    let (result, auto) = repair_goals(&mut repair, version, true);
    let result = repair.patrol(result);
    let missing_transport = repair.parts_and_container();
    repair.research();
    let missing_owner = repair.gathered_and_owner();
    repair.model_and_wonder();
    repair.held_and_holder(missing_transport || missing_owner);
    repair.behavior_and_resources();
    repair.effects_and_goals(auto);
    result.into()
}
