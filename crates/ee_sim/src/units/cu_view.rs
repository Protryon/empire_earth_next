//! Typed complex-unit services and shared reads for goals, classes and combat.

use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::atc;
use crate::units::cu_body::CuHost;
use crate::units::cu_records::RecordQuery;

use crate::units::goals;
use crate::units::rec;

pub(super) use crate::units::eu_more::record::UnitEdit;

/// Keep the distinction between a missing viewer and an unowned unit.
#[derive(Clone, Copy)]
pub(super) struct Ownership {
    pub(super) viewer: Option<PlayerHandle>,
    pub(super) owner: Option<PlayerHandle>,
}

#[derive(Clone, Copy)]
pub(super) struct LocalOwnership;
impl RecordQuery for LocalOwnership {
    type Value = Ownership;
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> Ownership {
        let viewer = crate::world::WorldView::from_world(world)
            .and_then(|w| w.current_player())
            .and_then(|p| PlayerHandle::from_u64(p.handle()));
        let owner = rec::player_handle_in(world, rec::unit_in(world, unit).and_then(|u| u.rts.mPlayer));
        Ownership { viewer, owner: PlayerHandle::from_u64(owner) }
    }
}

impl crate::units::uai_cond::UaiHost for crate::units::cls_host::ClsGame<'_> {
    fn conversion(&mut self, priest: u64, target: u64, sim_world: &mut crate::World) -> (bool, Option<bool>) {
        crate::units::ucp_people::game::conversion(
            self.owner,
            UnitHandle::from_u64(priest),
            UnitHandle::from_u64(target),
            sim_world,
        )
    }

    fn target_decision(
        &mut self,
        unit: u64,
        target: u64,
        sim_world: &mut crate::World,
    ) -> crate::units::uai_cond::TargetDecision {
        use super::goal_obj::GoalMutation;
        crate::units::uai_cond::NearbyTarget { unit, target }.commit_for(self.owner, sim_world)
    }
    fn new_attack(&mut self, unit: u64, target: u64, sim_world: &mut crate::World) -> GoalId {
        crate::units::goal_calls::attack_in(
            self.owner,
            false,
            UnitHandle::from_u64(unit),
            UnitHandle::from_u64(target),
            false,
            sim_world,
        )
    }
    fn set_goal(&mut self, unit: u64, goal: GoalId, keep: bool, sim_world: &mut crate::World) {
        crate::units::goals::unit_set_goal_in(
            self.owner,
            unit,
            goals::QueueEntry { index: 0, goal: Some(goal) },
            keep,
            sim_world,
        );
    }
    fn finish_search(&mut self, unit: u64, attacked: Option<u64>, sim_world: &mut crate::World) {
        use super::goal_obj::GoalMutation;
        super::uai_cond::SearchComplete { unit, attacked }.commit_for(self.owner, sim_world);
    }
    fn find_drop(&mut self, unit: u64, point: &mut [f32; 3], sim_world: &mut crate::World) -> u64 {
        crate::ids::UnitHandle::opt_u64(crate::combat::cg_query::find_drop_location_for(
            self.owner,
            UnitHandle::from_u64(unit),
            None,
            point,
            sim_world,
        ))
    }
    fn pop_build_target(&mut self, unit: u64, sim_world: &mut crate::World) -> u64 {
        UnitHandle::opt_u64(crate::units::cu_world::pop_build_target(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            UnitHandle::from_u64(unit),
            sim_world,
        ))
    }
    fn new_build_repair(&mut self, unit: u64, site: u64, sim_world: &mut crate::World) -> GoalId {
        crate::units::goal_calls::build_by_worker(
            self.owner,
            UnitHandle::from_u64(unit).expect("a builder"),
            UnitHandle::from_u64(site).expect("a listed building site"),
            sim_world,
        )
    }
    fn start_action(&mut self, unit: u64, action: i32, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.owner),
            UnitHandle::from_u64(unit),
            i64::from(action),
            sim_world,
        );
    }
    fn select_to_release(&mut self, unit: u64, class: Option<UnitClassHandle>, sim_world: &mut crate::World) -> bool {
        super::cls_host::ConditionAction::Select(class).run(self, UnitHandle::from_u64(unit), sim_world)
    }
    fn erupt_volcano(&mut self, unit: u64, class: Option<UnitClassHandle>, sim_world: &mut crate::World) -> bool {
        crate::units::uc_rest::game::erupt_volcano(self.owner, class, UnitHandle::from_u64(unit), sim_world)
    }
    fn has_sunk(&mut self, unit: u64, class: Option<UnitClassHandle>, sim_world: &crate::World) -> bool {
        crate::units::uck_dispatch::game::has_sunk(self.owner, class, UnitHandle::from_u64(unit), sim_world)
    }
}

impl crate::units::cu_body::UnitProperties for crate::units::cu_body::game::Game<'_> {
    fn model_sound1_frame(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u32 {
        graphic.fields().map(|g| g.mSound1Frames[part as usize]).unwrap_or(0)
    }
    fn model_sound2_frame(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u32 {
        graphic.fields().map(|g| g.mSound2Frames[part as usize]).unwrap_or(0)
    }
    fn graphic_start_frame(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u32 {
        graphic.fields().map(|g| g.mStartFrames[part as usize]).unwrap_or(0)
    }
    fn graphic_frame_count(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u32 {
        graphic.fields().map(|g| g.mFrameCounts[part as usize]).unwrap_or(0)
    }
    fn graphic_last_frame(
        &mut self,
        graphic: &super::cu_body::AnimationModel,
        part: i64,
        _sim_world: &mut crate::World,
    ) -> u32 {
        graphic.fields().map(|g| g.mLastFrames[part as usize]).unwrap_or(0)
    }
    fn unit_start_action(&mut self, other: Option<UnitHandle>, action: i64, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(self, other, action as i32 as i64, sim_world);
    }
    fn move_to_location(
        &mut self,
        unit: Option<UnitHandle>,
        update: bool,
        point: [f32; 2],
        sim_world: &mut crate::World,
    ) {
        crate::units::cu_world::move_to_location(self, unit, point[0], point[1], update, sim_world);
    }

    fn try_spawn_on_death(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let owner = self.world_owner();
        if let Some(spawn) =
            rec::with_unit_and_class_in(owner, unit, super::uc_create::death_spawn, sim_world).flatten()
        {
            super::uc_body::create_death_unit(
                &mut super::uc_body::game::Game::for_owner(owner),
                spawn,
                unit,
                sim_world,
            );
        }
    }
    fn start_action(&mut self, unit: Option<UnitHandle>, action: i64, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(self, unit, action as i32 as i64, sim_world);
    }
    fn play_effect(&mut self, unit: Option<UnitHandle>, technology: i64, sim_world: &mut crate::World) {
        crate::units::cu_misc::play_effect(self, unit, technology as i32 as i64, sim_world);
    }
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_life::clear_goals(self, unit, 0, sim_world);
    }
    fn update_jit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_cargo::update_jit(self, unit, sim_world);
    }
    fn cancel_queued_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_cargo::cancel_queued_production(self, unit, sim_world);
    }
    fn relink_inactive_part(
        &mut self,
        unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::cu_misc::relink_part(self.world_owner(), unit, part, true, sim_world);
    }
    fn add_build_target_unit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        crate::units::cu_cargo::add_build_target(self, unit, target, sim_world);
    }
    fn release_cargo(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_cargo::release_cargo(self, unit, cargo, sim_world);
    }
    fn set_animation_state(&mut self, unit: Option<UnitHandle>, animation: i64, sim_world: &mut crate::World) {
        crate::units::cu_body::set_animation(self, unit, animation as i32 as i64, -1, false, sim_world);
    }
    fn clear_gathered_resource(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::cu_misc::set_gathered_resource(self, unit, None, sim_world);
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        crate::units::cu_misc::clear_goal_queue(self, unit, index as u32 as i64, sim_world);
    }
    fn set_owner(&mut self, unit: Option<UnitHandle>, owner: Option<UnitHandle>, sim_world: &mut crate::World) {
        crate::units::u12a_small::set_owner(self, UnitHandle::opt_u64(unit), UnitHandle::opt_u64(owner), sim_world);
    }
    fn release_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        super::audio::VoiceChange::Clear.apply(self.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    }
    fn copy_sound(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        super::audio::VoiceChange::Copy(UnitHandle::opt_u64(other)).apply(
            self.world_owner(),
            UnitHandle::opt_u64(unit),
            sim_world,
        );
    }
    fn atc_remove_airport(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World) {
        atc::remove_airport(self.world_owner(), UnitHandle::opt_u64(unit), traffic_type, sim_world);
    }
    fn atc_clear_airport_queue(&mut self, unit: Option<UnitHandle>, queue: i64, sim_world: &mut crate::World) {
        atc::clear_airport_queue(self.world_owner(), UnitHandle::opt_u64(unit), (queue as i32).into(), sim_world);
    }
    fn approach_attach(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) {
        crate::units::uu_fill::approach_attach_point(
            &mut crate::units::uu_line::game::Game::for_owner(self.world_owner()),
            unit,
            sim_world,
        );
    }
    fn model_frame(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        crate::units::host_fwd::unit_frame(self.world_owner(), UnitHandle::opt_u64(unit), sim_world)
    }

    fn is_air_base(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        rec::with_unit_class_in(self.world_owner(), unit, |_, c| c.fields.is_air_base(), sim_world).unwrap_or(false)
    }
    fn queued_goal(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &crate::World) -> Option<GoalId> {
        goals::queued_goal_in(UnitHandle::opt_u64(unit), index as u32 as usize, sim_world)
    }
    fn refresh_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        goals::refresh_both_for(self.world_owner(), UnitHandle::opt_u64(unit), sim_world);
    }
}
