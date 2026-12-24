//! Adapt typed service calls to the test fixtures' ordered traces and scripted answers.
use super::{CuHost, UnitActions, UnitProperties, UnitServices};
use crate::ids::TechnologyId;
use crate::ids::{GoalId, GraphicObjectHandle, PlayerHandle, TechNodeId, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::cu_records::Trace;

impl<H: CuHost + ?Sized> UnitProperties for H {
    fn research_node(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        sim_world: &mut crate::World,
    ) -> Option<TechNodeId> {
        TechNodeId::tagged(self.record(
            Trace::ResearchNode,
            unit,
            0,
            i64::from(technology.raw()),
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u64)
    }

    fn current_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<TechNodeId> {
        TechNodeId::tagged(self.record(Trace::CurrentNode, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn unload_research_media(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UnloadResearchMedia, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }

    fn node_unit_class(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        sim_world: &mut crate::World,
    ) -> i64 {
        self.record(Trace::NodeUnitClass, unit, TechNodeId::tag(node), 0, 0, &mut [0.0; 4], sim_world)
    }
    fn set_node_allowed(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        allowed: bool,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::SetNodeAllowed,
            unit,
            TechNodeId::tag(node),
            i64::from(allowed),
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn unit_upgrade(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> u64 {
        self.record(Trace::UnitUpgrade, unit, UnitHandle::opt_u64(target), 0, 0, &mut [0.0; 4], sim_world) as u64
    }
    fn upgrade_area_template(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<super::AreaTemplate> {
        super::AreaTemplate::recorded(self.record(
            Trace::UpgradeAreaTemplate,
            unit,
            PlayerHandle::opt_u64(player),
            index as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        ))
    }
    fn keep_strongest(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::KeepStrongest, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_container(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseContainer, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn held_clear_holder(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
        self.record(Trace::HeldClearHolder, unit, 0, index, 0, &mut [0.0; 4], sim_world);
    }
    fn held_dereference(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
        self.record(Trace::HeldDereference, unit, 0, index, 0, &mut [0.0; 4], sim_world);
    }
    fn build_target_dereference(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
        self.record(Trace::BuildTargetDereference, unit, 0, index, 0, &mut [0.0; 4], sim_world);
    }
    fn build_queue(
        &mut self,
        unit: Option<UnitHandle>,
        step: crate::units::cu_world::BuildQueueStep,
        sim_world: &crate::World,
    ) -> Option<Option<UnitHandle>> {
        use crate::units::cu_records::{Change, Field, Query};
        use crate::units::cu_world::BuildQueueStep;
        match step {
            BuildQueueStep::Start => {}
            BuildQueueStep::ResetProduction => {
                self.write_record(unit, Change::Field(Field::ClearQueue), sim_world);
            }
            BuildQueueStep::RemoveFront => {
                self.write_record(unit, Change::Field(Field::RemoveTarget(0)), sim_world);
            }
        }
        if self.read_record(unit, Query::TargetCount, sim_world) == 0 {
            self.write_record(unit, Change::Field(Field::ClearShiftQueued), sim_world);
            None
        } else {
            // The recorder identifies the front by its owner, without a target read.
            Some(None)
        }
    }
    fn citizen_front_dereference(
        &mut self,
        unit: Option<UnitHandle>,
        _target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::CitizenFrontDereference, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn cargo_dereference_at(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
        self.record(Trace::CargoDereferenceAt, unit, 0, index, 0, &mut [0.0; 4], sim_world);
    }
    fn first_queue_len(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize {
        self.record(Trace::FirstQueueLen, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as usize
    }
    fn queue_front_goal(
        &mut self,
        unit: Option<UnitHandle>,
        queue: usize,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        GoalId::tagged(self.record(Trace::QueueFrontGoal, unit, 0, queue as i64, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn queue_goal_count(&mut self, unit: Option<UnitHandle>, queue: usize, sim_world: &mut crate::World) -> usize {
        self.record(Trace::QueueGoalCount, unit, 0, queue as i64, 0, &mut [0.0; 4], sim_world) as usize
    }
    fn unit_goal_count(&mut self, other: Option<UnitHandle>, queue: usize, sim_world: &mut crate::World) -> usize {
        self.record(Trace::UnitGoalCount, None, UnitHandle::opt_u64(other), queue as i64, 0, &mut [0.0; 4], sim_world)
            as usize
    }
    fn queue_goal_at(
        &mut self,
        unit: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        let (queue, index) = slot;
        GoalId::tagged(
            self.record(Trace::QueueGoalAt, unit, 0, queue as i64, index as i64, &mut [0.0; 4], sim_world) as u64
        )
    }
    fn unit_goal_at(
        &mut self,
        other: Option<UnitHandle>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        let (queue, index) = slot;
        GoalId::tagged(self.record(
            Trace::UnitGoalAt,
            None,
            UnitHandle::opt_u64(other),
            queue as i64,
            index as i64,
            &mut [0.0; 4],
            sim_world,
        ) as u64)
    }
    fn goal_changed(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        slot: (usize, usize),
        sim_world: &mut crate::World,
    ) -> bool {
        let (queue, index) = slot;
        self.record(Trace::GoalChanged, unit, GoalId::tag(goal), queue as i64, index as i64, &mut [0.0; 4], sim_world)
            != 0
    }
    fn stats_area_template(
        &mut self,
        unit: Option<UnitHandle>,
        index: usize,
        sim_world: &mut crate::World,
    ) -> Option<super::AreaTemplate> {
        super::AreaTemplate::recorded(self.record(
            Trace::StatsAreaTemplate,
            unit,
            0,
            index as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as i32 as i64)
    }
    fn model_start_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> i32 {
        self.record(
            Trace::ModelStartFrame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as i32
    }
    fn model_last_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> i32 {
        self.record(
            Trace::ModelLastFrame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as i32
    }
    fn model_sound1_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> u32 {
        self.record(
            Trace::ModelSound1Frame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u32
    }
    fn model_sound2_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> u32 {
        self.record(
            Trace::ModelSound2Frame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u32
    }
    fn graphic_start_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> u32 {
        self.record(
            Trace::GraphicStartFrame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u32
    }
    fn graphic_frame_count(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> u32 {
        self.record(
            Trace::GraphicFrameCount,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u32
    }
    fn graphic_last_frame(&mut self, graphic: &super::AnimationModel, part: i64, sim_world: &mut crate::World) -> u32 {
        self.record(
            Trace::GraphicLastFrame,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u32
    }
    fn replace_cargo_with_this(
        &mut self,
        unit: Option<UnitHandle>,
        replacement: (Option<UnitHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    ) {
        let (container, other) = replacement;
        self.record(
            Trace::ReplaceCargoWithThis,
            unit,
            UnitHandle::opt_u64(container),
            UnitHandle::opt_u64(other) as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn unit_start_action(&mut self, other: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.record(
            Trace::UnitStartAction,
            None,
            UnitHandle::opt_u64(other),
            action as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn cargo_added(
        &mut self,
        unit: Option<UnitHandle>,
        cargo: Option<UnitHandle>,
        flag: bool,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::CargoAdded, unit, UnitHandle::opt_u64(cargo), i64::from(flag), 0, &mut [0.0; 4], sim_world);
    }
    fn cargo_removed(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::CargoRemoved, unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn cargo_unloaded(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::CargoUnloaded, unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn can_stand_on(&mut self, unit: Option<UnitHandle>, tile: (i64, i64), sim_world: &mut crate::World) -> bool {
        let (x, y) = tile;
        self.record(Trace::CanStandOn, unit, 0, x, y, &mut [0.0; 4], sim_world) != 0
    }
    fn move_to_tile(&mut self, unit: Option<UnitHandle>, tile: (i32, i32), sim_world: &mut crate::World) {
        let (x, y) = tile;
        self.record(Trace::MoveToTile, unit, 0, i64::from(x), i64::from(y), &mut [0.0; 4], sim_world);
    }
    fn move_to_update(
        &mut self,
        unit: Option<UnitHandle>,
        update: bool,
        tile: (i32, i32),
        sim_world: &mut crate::World,
    ) {
        let (x, y) = tile;
        self.record(Trace::MoveToUpdate, unit, u64::from(update), i64::from(x), i64::from(y), &mut [0.0; 4], sim_world);
    }
    fn move_to_location(
        &mut self,
        unit: Option<UnitHandle>,
        update: bool,
        point: [f32; 2],
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::MoveToLocation,
            unit,
            0,
            i64::from(update),
            0,
            &mut [point[0], point[1], 0.0, 0.0],
            sim_world,
        );
    }

    fn unit_tile(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<crate::ids::TileHandle> {
        crate::ids::TileHandle::from_u64(self.record(Trace::UnitTile, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn goal_queue_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize {
        self.record(Trace::GoalQueueCount, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as usize
    }
    fn hold_peer(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::HoldPeer, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn try_spawn_on_death(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.read_record(unit, super::DeathObject::Spawn, sim_world) {
            self.record(Trace::CreateDeathUnit, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        }
    }
    fn start_action(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.record(Trace::StartAction, unit, 0, action as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn play_effect(
        &mut self,
        unit: Option<UnitHandle>,
        technology: Option<TechnologyId>,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::PlayEffect,
            unit,
            0,
            i64::from(TechnologyId::to_record(technology)),
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn clear_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ClearGoals, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn update_jit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UpdateJit, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn kill_cargo(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::KillCargo, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn cancel_queued_production(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::CancelQueuedProduction, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_fire_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseFireEffect, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_conversion_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseConversionEffect, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn update_camouflage(&mut self, unit: Option<UnitHandle>, action: EEUnitActionID, sim_world: &mut crate::World) {
        self.record(Trace::UpdateCamouflage, unit, 0, action as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn update_camouflage_command(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UpdateCamouflageCommand, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn relink_inactive_part(
        &mut self,
        unit: Option<UnitHandle>,
        part: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::LinkPartTo, unit, UnitHandle::opt_u64(part), 0, 0, &mut [0.0; 4], sim_world);
        self.record(Trace::DeactivateThis, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn add_build_target_unit(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::AddBuildTargetUnit, unit, UnitHandle::opt_u64(target), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_cargo(&mut self, unit: Option<UnitHandle>, cargo: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseCargo, unit, UnitHandle::opt_u64(cargo), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn take_off_map(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::TakeOffMap, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn set_animation_state(&mut self, unit: Option<UnitHandle>, animation: i64, sim_world: &mut crate::World) {
        self.record(Trace::SetAnimationState, unit, 0, animation, 0, &mut [0.0; 4], sim_world);
    }
    fn update_water_state_off(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UpdateWaterStateOff, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn clear_gathered_resource(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ClearGatheredResource, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn clear_goal_queue(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        self.record(Trace::ClearGoalQueue, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn pay_insurance(&mut self, unit: Option<UnitHandle>, amount: f32, sim_world: &mut crate::World) {
        self.record(Trace::PayInsurance, unit, 0, i64::from(amount.to_bits()), 0, &mut [0.0; 4], sim_world);
    }
    fn copy_animation(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::CopyAnimation, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn clear_holder(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ClearHolder, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn set_owner(&mut self, unit: Option<UnitHandle>, owner: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::SetOwner, unit, UnitHandle::opt_u64(owner), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_heal_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseHealEffect, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn release_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReleaseSound, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn copy_sound(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::CopySound, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn set_animation_frame(&mut self, unit: Option<UnitHandle>, frame: i64, sim_world: &mut crate::World) {
        self.record(Trace::SetAnimationFrame, unit, 0, frame, 0, &mut [0.0; 4], sim_world);
    }
    fn copy_animation_frame(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::CopyAnimationFrame, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn patrol_remove(
        &mut self,
        unit: Option<UnitHandle>,
        _group: crate::ids::PatrolGroupId,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::PatrolRemove, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn patrol_dereference(
        &mut self,
        unit: Option<UnitHandle>,
        _group: crate::ids::PatrolGroupId,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::PatrolDereference, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }

    fn atc_remove_airport(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World) {
        self.record(Trace::AtcRemoveAirport, unit, 0, traffic_type, 0, &mut [0.0; 4], sim_world);
    }
    fn atc_remove_cargo(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World) {
        self.record(Trace::AtcRemoveCargo, unit, 0, traffic_type, 0, &mut [0.0; 4], sim_world);
    }
    fn atc_add_airport(&mut self, unit: Option<UnitHandle>, traffic_type: i64, sim_world: &mut crate::World) {
        self.record(Trace::AtcAddAirport, unit, 0, traffic_type, 0, &mut [0.0; 4], sim_world);
    }
    fn atc_clear_airport_queue(&mut self, unit: Option<UnitHandle>, queue: i64, sim_world: &mut crate::World) {
        self.record(Trace::AtcClearAirportQueue, unit, 0, queue, 0, &mut [0.0; 4], sim_world);
    }
    fn approach_attach(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) {
        self.record(Trace::ApproachAttach, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn model_frame(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> u32 {
        self.record(Trace::ModelFrame, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u32
    }
    fn unit_player(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.record(Trace::UnitPlayer, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn goal_kind_of(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> Option<EEUnitGoalKind> {
        EEUnitGoalKind::from_id(
            self.record(Trace::GoalKindOf, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world) as u32
        )
    }
    fn in_reach(&mut self, unit: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::InReach, unit, UnitHandle::opt_u64(target), 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn cloaked_enemy(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::CloakedEnemy, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn not_current_player(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::NotCurrentPlayer, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn current_player_handle(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<PlayerHandle> {
        PlayerHandle::from_u64(self.record(Trace::CurrentPlayerHandle, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn drop_path(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::DropPath, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn drop_finished_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::DropFinishedGoals, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn is_air_base(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.record(Trace::IsAirBase, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn game_time(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> u32 {
        self.record(Trace::GameTime, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u32
    }
    fn unit_goal_queue_count(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> usize {
        self.record(Trace::UnitGoalQueueCount, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world)
            as usize
    }
    fn queued_goal(&mut self, unit: Option<UnitHandle>, index: i64, sim_world: &crate::World) -> Option<GoalId> {
        GoalId::tagged(self.record(Trace::QueuedGoal, unit, 0, index, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn refresh_goals(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::RefreshGoals, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        self.record(Trace::RefreshActiveGoal, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
}

impl<H: CuHost + ?Sized> UnitServices for H {
    fn edit_unit(
        &mut self,
        unit: Option<UnitHandle>,
        edit: crate::units::uc_body::UnitEdit,
        sim_world: &mut crate::World,
    ) {
        use crate::units::uc_body::UnitEdit;
        let mut f = [0.0; 4];
        let (op, source, a, b) = match edit {
            UnitEdit::ModelFrame(frame) => (Trace::SetModelFrame, unit, 0, i64::from(frame)),
            UnitEdit::ModelScale(scale) => (Trace::SetModelScale, unit, 0, i64::from(scale.to_bits())),
            UnitEdit::Transform(_) => (Trace::ResetLocation, unit, 0, 0),
            UnitEdit::CopyTransform(other) => (Trace::CopyLocation, unit, UnitHandle::opt_u64(other), 0),
            UnitEdit::Color(c) => {
                f = [c.red, c.green, c.blue, 0.0];
                (Trace::SetColor, unit, 0, 0)
            }
            UnitEdit::Position(x, y, z) => {
                f = [x, y, z.unwrap_or_default(), 0.0];
                (if z.is_some() { Trace::SetModelXYZ } else { Trace::SetModelXY }, unit, 0, 0)
            }

            UnitEdit::Command(command) => (Trace::ApplyCommand, unit, crate::ids::ActionHandle::opt_u64(command), 0),
            UnitEdit::NextFrame(frame) => (Trace::SetNextFrame, unit, 0, i64::from(frame)),
            UnitEdit::KeepMapPosition => (Trace::KeepMapPosition, None, UnitHandle::opt_u64(unit), 0),
            _ => panic!("unexpected complex-unit edit"),
        };
        self.record(op, source, a, b, 0, &mut f, sim_world);
    }
    fn resolve_action(
        &mut self,
        unit: Option<UnitHandle>,
        action: EEUnitActionID,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::ActionHandle> {
        crate::ids::ActionHandle::from_u64(self.record(
            Trace::SetCommand,
            unit,
            0,
            action as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u64)
    }
    fn set_land_planet(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        let planet =
            self.record(Trace::LandContinent, None, UnitHandle::opt_u64(unit), 0, 0, &mut [0.0; 4], sim_world) as u16;
        self.record(
            Trace::UnitSetPlanet,
            None,
            UnitHandle::opt_u64(unit),
            i64::from(planet),
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn refund_technology(
        &mut self,
        unit: Option<UnitHandle>,
        node: Option<TechNodeId>,
        fraction: f32,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::RefundTechnology,
            unit,
            TechNodeId::tag(node),
            i64::from(fraction.to_bits()),
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn player_update_selection(
        &mut self,
        part: Option<UnitHandle>,
        player: PlayerHandle,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::PlayerUpdateSelection,
            None,
            UnitHandle::opt_u64(part),
            player.raw_u64() as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn player_clear_selected_viewed(
        &mut self,
        part: Option<UnitHandle>,
        player: PlayerHandle,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::PlayerClearSelectedViewed,
            None,
            UnitHandle::opt_u64(part),
            player.raw_u64() as i64,
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn capture_in_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        result: (bool, i64),
        sim_world: &mut crate::World,
    ) {
        let (reach, before) = result;
        self.record(
            Trace::TCaptureInReach,
            unit,
            UnitHandle::opt_u64(target),
            i64::from(reach),
            before,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn capture_can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        result: bool,
        sim_world: &mut crate::World,
    ) {
        self.record(
            Trace::SCaptureCanReach,
            unit,
            UnitHandle::opt_u64(target),
            i64::from(result),
            0,
            &mut [0.0; 4],
            sim_world,
        );
    }

    fn kill_part(&mut self, part: Option<UnitHandle>, killed: bool, sim_world: &mut crate::World) {
        self.record(Trace::KillPart, None, UnitHandle::opt_u64(part), i64::from(killed), 0, &mut [0.0; 4], sim_world);
    }
    fn kill_unit(&mut self, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::KillUnit, None, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_kill(&mut self, unit: Option<UnitHandle>, flags: i64, sim_world: &mut crate::World) {
        self.record(Trace::UnitKill, unit, 0, flags, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_remove(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UnitRemove, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn remove_cloak_effect(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::RemoveCloakEffect, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn random_point_ahead(
        &mut self,
        unit: Option<UnitHandle>,
        point: &mut [f32; 4],
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::RandomPointAhead, unit, 0, 0, 0, point, sim_world) != 0
    }
    fn part_set_away(&mut self, part: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::PartSetAway, None, UnitHandle::opt_u64(part), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn in_reach_of(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::InReachOf, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn unit_container_dereference(&mut self, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UnitContainerDereference, None, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn holder_release(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::HolderRelease, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_init(
        &mut self,
        unit: Option<UnitHandle>,
        identity: (Option<UnitClassHandle>, i64),
        sim_world: &mut crate::World,
    ) {
        let (kind, player) = identity;
        self.record(Trace::UnitInit, unit, UnitClassHandle::opt_u64(kind), player, 0, &mut [0.0; 4], sim_world);
    }
    fn sound_parameters(
        &mut self,
        unit: Option<UnitHandle>,
        sound: crate::ids::SoundObjectHandle,
        parameters: &mut [f32; 4],
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::SoundParameters, unit, sound.raw_u64(), 0, 0, parameters, sim_world);
    }
    fn swim_animation(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<(bool, i64)> {
        if self.record(Trace::HasSwimAnimation, unit, 0, 0, 0, &mut [0.0; 4], sim_world) == 0 {
            return None;
        }
        let swimming = self.record(Trace::IsSwimming, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0;
        Some((swimming, self.read_record(unit, crate::units::cu_records::Query::Animation, sim_world)))
    }
    fn fanaticism_period(&mut self, sim_world: &mut crate::World) -> i32 {
        self.record(Trace::FanaticismPeriod, None, 0, 0, 0, &mut [0.0; 4], sim_world) as i32
    }
    fn fanaticism_param(&mut self, index: i64, sim_world: &mut crate::World) -> f32 {
        f32::from_bits(self.record(Trace::FanaticismParam, None, 0, index, 0, &mut [0.0; 4], sim_world) as u32)
    }

    fn reference_other(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReferenceOther, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn clear_references(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ClearReferences, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn reset_complex(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ResetComplex, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn free_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::FreeNode, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn reset_rts(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ResetRts, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn generated_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> usize {
        self.record(Trace::GeneratedCount, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as usize
    }
    fn reset_unit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ResetUnit, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn action_changed(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ActionChanged, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_action_changed(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::UnitActionChanged, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_copy_from(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UnitCopyFrom, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }

    fn unit_taken(&mut self, unit: Option<UnitHandle>, suppress: bool, sim_world: &mut crate::World) {
        self.record(Trace::UnitTaken, unit, 0, i64::from(suppress), 0, &mut [0.0; 4], sim_world);
    }
    fn update_free_unit_power(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::UpdateFreeUnitPower, unit, PlayerHandle::opt_u64(player), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn can_produce(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::CanProduce, unit, 0, i64::from(technology.raw()), 0, &mut [0.0; 4], sim_world) != 0
    }
    fn pay(&mut self, unit: Option<UnitHandle>, node: Option<TechNodeId>, sim_world: &mut crate::World) {
        self.record(Trace::Pay, unit, TechNodeId::tag(node), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn can_afford(&mut self, unit: Option<UnitHandle>, node: Option<TechNodeId>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::CanAfford, unit, TechNodeId::tag(node), 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn hero_count(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> i32 {
        self.record(Trace::HeroCount, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as i32
    }
    fn deselect(&mut self, unit: Option<UnitHandle>, part: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::Deselect, unit, UnitHandle::opt_u64(part), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn is_land_building(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> bool {
        self.record(Trace::IsLandBuilding, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn transport_has_room(
        &mut self,
        unit: Option<UnitHandle>,
        check: crate::units::cu_cargo::RoomCheck,
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::TransportHasRoom, unit, UnitHandle::opt_u64(check.complex), 0, 0, &mut [0.0; 4], sim_world)
            != 0
    }
    fn show_local_refund(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<u64> {
        let player = self.unit_player(unit, sim_world);
        if player != self.current_player_handle(unit, sim_world) {
            return None;
        }
        self.record(Trace::DisbandEffect, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        Some(PlayerHandle::opt_u64(player))
    }
    fn reference_unit(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReferenceUnit, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn sight_on_here(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::SightOnHere, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn record_death(&mut self, unit: Option<UnitHandle>, count: super::DeathCount, sim_world: &crate::World) {
        use super::DeathCount;
        let dead = count.target(unit);
        let peer = UnitHandle::opt_u64(dead);
        let cargo = matches!(count, DeathCount::Cargo { .. });
        if let Some(index) = count.loss(|q| {
            if cargo {
                self.read_peer(unit, dead, q, sim_world)
            } else {
                self.read_record(unit, q, sim_world)
            }
        }) {
            let (op, u, p) =
                if cargo { (Trace::UnitStatsReset, None, peer) } else { (Trace::ResetStatistics, unit, 0) };
            self.record(op, u, p, index.into(), 0, &mut [0.; 4], sim_world);
        }
        let (op, other) = if matches!(count, DeathCount::Unit { .. }) {
            (Trace::AddDeadStatistic, 0)
        } else {
            (Trace::UnitDeadStatistic, peer)
        };
        let lower = self.record(op, unit, other, 0, 0, &mut [0.; 4], sim_world) as i32;
        if lower != 0 {
            let (op, u, p) =
                if cargo { (Trace::UnitStatsLower, None, peer) } else { (Trace::LowerStatistics, unit, 0) };
            self.record(op, u, p, lower.into(), 0, &mut [0.; 4], sim_world);
        }
    }
    fn dereference(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::Dereference, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_free_node(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::UnitFreeNode, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn floor_coordinate(&mut self, unit: Option<UnitHandle>, value: f32, sim_world: &mut crate::World) -> i32 {
        self.record(Trace::FloorCoordinate, unit, 0, i64::from(value.to_bits()), 0, &mut [0.0; 4], sim_world) as i32
    }
    fn float_to_long(&mut self, unit: Option<UnitHandle>, value: f32, sim_world: &mut crate::World) -> i32 {
        self.record(Trace::FloatToLong, unit, 0, i64::from(value.to_bits()), 0, &mut [0.0; 4], sim_world) as i32
    }
}

impl<H: CuHost + ?Sized> UnitActions for H {
    fn set_scaled_model(
        &mut self,
        unit: Option<UnitHandle>,
        model: Option<crate::geom::catalog::ModelId>,
        sim_world: &mut crate::World,
    ) {
        let model = model.map_or(0, |model| model.to_raw());
        self.record(Trace::SetPlacedModel, unit, model, 0, 0, &mut [0.0; 4], sim_world);
        self.record(Trace::SetTileScale, unit, 0, 0, 0, &mut [0.; 4], sim_world);
    }
    fn dereference_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::DereferenceSound, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn reference_sound(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ReferenceSound, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn stop_sound(&mut self, unit: Option<UnitHandle>, unless_looping: bool, sim_world: &mut crate::World) {
        self.record(Trace::StopSound, unit, 0, i64::from(unless_looping), 0, &mut [0.0; 4], sim_world);
    }
    fn play_frame_sound(
        &mut self,
        unit: Option<UnitHandle>,
        sound: crate::ids::SoundObjectHandle,
        parameters: &mut [f32; 4],
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::PlayFrameSound, unit, sound.raw_u64(), 0, 0, parameters, sim_world);
    }
    fn clear_model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ClearModel, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn area_effect_radius(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) -> f32 {
        f32::from_bits(self.record(Trace::AreaEffectRadius, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world) as u32)
    }
    fn take_over_load(&mut self, unit: Option<UnitHandle>, other: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::TakeOverLoad, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn try_create_remains(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        if self.read_record(unit, super::DeathObject::Remains, sim_world) {
            self.record(Trace::CreateRemainsUnit, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        }
    }
    fn can_get_to(&mut self, unit: Option<UnitHandle>, tile: (i64, i64), sim_world: &mut crate::World) -> bool {
        let (x, y) = tile;
        self.record(Trace::CanGetTo, unit, 0, x, y, &mut [0.0; 4], sim_world) != 0
    }
    fn continent_id(&mut self, x: i64, y: i64, sim_world: &mut crate::World) -> u16 {
        self.record(Trace::ContinentId, None, 0, x, y, &mut [0.0; 4], sim_world) as u16
    }
    fn release_gatherer(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<Option<UnitHandle>> {
        use crate::units::cu_records::{LinkedUnit, Query};
        self.read_record(unit, LinkedUnit::Gathered, sim_world)?;
        self.record(Trace::SetGathering, unit, 0, 0, 0, &mut [0.; 4], sim_world);
        Some(
            if self.read_record(unit, Query::GatheredValid, sim_world) != 0
                && self.read_record(unit, Query::HasCommand, sim_world) != 0
                && self.record(Trace::CommandType, unit, 0, 0, 0, &mut [0.; 4], sim_world)
                    != EEUnitActionID::kActionWaitForOpenPosition as i64
            {
                UnitHandle::from_u64(self.record(Trace::WaitingGatherer, unit, 0, 0, 0, &mut [0.; 4], sim_world) as u64)
            } else {
                None
            },
        )
    }
    fn append_goal_copy(
        &mut self,
        unit: Option<UnitHandle>,
        entry: crate::units::goals::QueueEntry,
        sim_world: &mut crate::World,
    ) {
        let crate::units::goals::QueueEntry { goal, index: queue } = entry;
        self.record(Trace::QueuePushGoal, unit, GoalId::tag(goal), queue as i64, 0, &mut [0.0; 4], sim_world);
        self.record(Trace::GoalSetQueueOwner, unit, GoalId::tag(goal), queue as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn queue_goal(&mut self, unit: Option<UnitHandle>, entry: (Option<GoalId>, i64), sim_world: &mut crate::World) {
        let (goal, queue) = entry;
        self.record(Trace::QueueGoal, unit, GoalId::tag(goal), queue, 0, &mut [0.0; 4], sim_world);
    }
    fn set_goal(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        options: (bool, i64),
        sim_world: &mut crate::World,
    ) {
        let (keep, queue) = options;
        self.record(Trace::SetGoal, unit, GoalId::tag(goal), i64::from(keep), queue, &mut [0.0; 4], sim_world);
    }
    fn flee_goal(&mut self, unit: Option<UnitHandle>, point: &mut [f32; 4], sim_world: &mut crate::World) {
        self.record(Trace::FleeGoal, unit, 0, 0, 0, point, sim_world);
    }
    fn new_location_goal(&mut self, point: [f32; 2], sim_world: &mut crate::World) -> GoalId {
        GoalId::tagged(self.record(
            Trace::NewLocationGoal,
            None,
            0,
            0,
            0,
            &mut [point[0], point[1], 0.0, 0.0],
            sim_world,
        ) as u64)
        .unwrap()
    }
    fn goal_replace(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        replacement: (Option<UnitHandle>, Option<UnitHandle>),
        sim_world: &mut crate::World,
    ) {
        let (old, new) = replacement;
        self.record(
            Trace::GoalReplace,
            unit,
            GoalId::tag(goal),
            UnitHandle::opt_u64(old) as i64,
            UnitHandle::opt_u64(new) as i64,
            &mut [0.0; 4],
            sim_world,
        );
    }
    fn show_on_minimap(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::ShowOnMinimap, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn start_gathering(
        &mut self,
        unit: Option<UnitHandle>,
        resource: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        use crate::units::cu_records::{Change, Link};
        self.write_record(unit, Change::Link(Link::GatheredResource, resource), sim_world);
        self.reference_other(unit, resource, sim_world);
        self.record(Trace::SetGathering, unit, 0, 1, 0, &mut [0.0; 4], sim_world);
    }
    fn set_animation_model(&mut self, unit: Option<UnitHandle>, frame: u32, sim_world: &mut crate::World) {
        self.record(Trace::SetAnimationModel, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        self.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelFrame(frame), sim_world);
    }
    fn set_part_model(
        &mut self,
        unit: Option<UnitHandle>,
        graphic_part: (Option<GraphicObjectHandle>, i64),
        frame: u32,
        paused: bool,
        sim_world: &mut crate::World,
    ) {
        let (graphic, part) = graphic_part;
        self.record(
            Trace::SetPartModel,
            unit,
            GraphicObjectHandle::opt_u64(graphic),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        );
        self.edit_unit(unit, crate::units::uc_body::UnitEdit::ModelFrame(frame), sim_world);
        use crate::units::cu_records::{Change, Field};
        self.write_record(unit, Change::Field(Field::ClearAnimationTime), sim_world);
        self.write_record(unit, Change::Field(Field::PauseAnimation(paused)), sim_world);
    }
    fn model_sound1(
        &mut self,
        graphic: &super::AnimationModel,
        part: i64,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle> {
        crate::ids::SoundObjectHandle::from_u64(self.record(
            Trace::ModelSound1,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u64)
    }
    fn model_sound2(
        &mut self,
        graphic: &super::AnimationModel,
        part: i64,
        sim_world: &mut crate::World,
    ) -> Option<crate::ids::SoundObjectHandle> {
        crate::ids::SoundObjectHandle::from_u64(self.record(
            Trace::ModelSound2,
            None,
            GraphicObjectHandle::opt_u64(graphic.handle),
            part,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as u64)
    }
    fn set_foundation_model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::SetFoundationModel, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn set_graphic_model(
        &mut self,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<super::AnimationModel> {
        let model = self.model(unit, sim_world);
        self.record(
            Trace::SetGraphicModel,
            unit,
            GraphicObjectHandle::opt_u64(model.handle),
            0,
            0,
            &mut [0.; 4],
            sim_world,
        );
        Some(model)
    }

    fn clear_effects(
        &mut self,
        unit: Option<UnitHandle>,
        list: crate::tech::area_effect::UnitEffectList,
        sim_world: &mut crate::World,
    ) {
        use crate::tech::area_effect::UnitEffectList;
        let op = match list {
            UnitEffectList::Generated => Trace::ClearGenerated,
            UnitEffectList::Affecting => Trace::ClearAffecting,
        };
        self.record(op, None, UnitHandle::opt_u64(unit), 0, 0, &mut [0.; 4], sim_world);
    }
    fn follow_waypoint(
        &mut self,
        unit: Option<UnitHandle>,
        old_tile: Option<crate::ids::TileHandle>,
        sim_world: &crate::World,
    ) {
        use crate::units::cu_records::Query;
        if old_tile != self.unit_tile(unit, sim_world)
            && self.record(Trace::WaypointCount, unit, 0, 0, 0, &mut [0.; 4], sim_world) != 0
            && crate::units::cu_world::follows_height(|field| self.read_record(unit, Query::Class(field), sim_world))
        {
            let mut p = [0.; 4];
            self.record(Trace::NextWaypointPoint, unit, 0, 0, 0, &mut p, sim_world);
            self.record(Trace::SetHeightAtPoint, unit, 0, 0, 0, &mut [p[0], p[1], p[2], 0.], sim_world);
        }
    }
    fn initialize_collision(
        &mut self,
        unit: Option<UnitHandle>,
        class: Option<UnitClassHandle>,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::InitializeCollision, unit, UnitClassHandle::opt_u64(class), 0, 0, &mut [0.; 4], sim_world);
    }

    fn world_can_reach(
        &mut self,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::WorldCanReach, unit, UnitHandle::opt_u64(target), 0, 0, &mut [0.0; 4], sim_world) != 0
    }

    fn model(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> super::AnimationModel {
        super::AnimationModel {
            handle: GraphicObjectHandle::from_u64(
                self.record(Trace::Model, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64
            ),
        }
    }
    fn notice_if_selected(
        &mut self,
        unit: Option<UnitHandle>,
        passenger: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        if self.unit_player(unit, sim_world) != self.current_player_handle(unit, sim_world) {
            return;
        }
        let mut active = |other| self.record(Trace::ActiveGroupHas, unit, other, 0, 0, &mut [0.0; 4], sim_world) != 0;
        if active(UnitHandle::opt_u64(unit)) || (passenger.is_some() && active(UnitHandle::opt_u64(passenger))) {
            self.record(Trace::PostProductionUpdate, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
        }
    }
    fn post_unload_technology(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
        self.record(Trace::PostUnloadTechnology, unit, 0, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn post_load_technology(
        &mut self,
        unit: Option<UnitHandle>,
        technology: TechnologyId,
        sim_world: &mut crate::World,
    ) {
        self.record(Trace::PostLoadTechnology, unit, 0, i64::from(technology.raw()), 0, &mut [0.0; 4], sim_world);
    }
    fn continent_category(&mut self, unit: Option<UnitHandle>, continent: u64, sim_world: &mut crate::World) -> u8 {
        self.record(Trace::ContinentCategory, unit, continent, 0, 0, &mut [0.0; 4], sim_world) as u8
    }
    fn continent_by_id(&mut self, unit: Option<UnitHandle>, continent: u16, sim_world: &mut crate::World) -> u64 {
        self.record(Trace::ContinentById, unit, 0, i64::from(continent), 0, &mut [0.0; 4], sim_world) as u64
    }
    fn reload_range(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> (f32, f32) {
        (
            f32::from_bits(self.record(Trace::ReloadRange, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u32),
            f32::from_bits(self.record(Trace::ReloadRange, unit, 0, 1, 0, &mut [0.0; 4], sim_world) as u32),
        )
    }
    fn other_planet(
        &mut self,
        unit: Option<UnitHandle>,
        destination: crate::units::cu_world::PlanetDestination,
        sim_world: &mut crate::World,
    ) -> bool {
        use crate::units::cu_world::PlanetDestination;
        let current = self.record(Trace::ContinentNonSpace, unit, 0, 0, 0, &mut [0.; 4], sim_world) as u16;
        match destination {
            PlanetDestination::Tile([x, y]) => {
                current != self.record(Trace::TileContinentNonSpace, None, 0, x, y, &mut [0.; 4], sim_world) as u16
            }
            PlanetDestination::Planet(id) => i64::from(current) != id,
        }
    }
    fn continent_at(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> u64 {
        self.record(Trace::ContinentAt, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world) as u64
    }
    fn map_size(&mut self, unit: Option<UnitHandle>, axis: i64, sim_world: &mut crate::World) -> u32 {
        self.record(Trace::MapSize, unit, 0, axis, 0, &mut [0.0; 4], sim_world) as u32
    }
    fn is_space_map(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::IsSpaceMap, unit, 0, 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn report_unload_failure(&mut self, unit: Option<UnitHandle>, transport: bool, sim_world: &crate::World) {
        if let Some(event) = self.read_record(unit, crate::units::cu_cargo::UnloadFailure { transport }, sim_world) {
            self.record(Trace::AddEvent, unit, 0, event.into(), 0, &mut [0.0; 4], sim_world);
        }
    }
    fn goal_queue_clear(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        self.record(Trace::GoalQueueClear, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn queue_pop_front_goal(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        self.record(Trace::QueuePopFrontGoal, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn gather_goal(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<GoalId> {
        GoalId::tagged(self.record(Trace::GatherGoal, unit, 0, 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn find_gather_spot(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> bool {
        self.record(Trace::FindGatherSpot, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn set_unload_transport(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        self.record(Trace::SetUnloadTransport, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn goal_clone(
        &mut self,
        unit: Option<UnitHandle>,
        goal: Option<GoalId>,
        sim_world: &mut crate::World,
    ) -> Option<GoalId> {
        GoalId::tagged(self.record(Trace::GoalClone, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world) as u64)
    }
    fn goal_suits(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) -> bool {
        self.record(Trace::GoalSuits, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world) != 0
    }
    fn goal_start(&mut self, unit: Option<UnitHandle>, goal: Option<GoalId>, sim_world: &mut crate::World) {
        self.record(Trace::GoalStart, unit, GoalId::tag(goal), 0, 0, &mut [0.0; 4], sim_world);
    }
    fn abandon_goal(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        self.record(Trace::AbandonGoal, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn queue_abandon_front(&mut self, unit: Option<UnitHandle>, index: usize, sim_world: &mut crate::World) {
        self.record(Trace::QueueAbandonFront, unit, 0, index as i64, 0, &mut [0.0; 4], sim_world);
    }
    fn install_area_effect(
        &mut self,
        unit: Option<UnitHandle>,
        template: super::AreaTemplate,
        sim_world: &mut crate::World,
    ) {
        let effect =
            self.record(Trace::CreateAreaEffect, unit, 0, i64::from(template.index), 0, &mut [0.0; 4], sim_world)
                as u64;
        self.record(Trace::AddGeneratedEffect, unit, effect, 0, 0, &mut [0.; 4], sim_world);
        self.record(Trace::EffectDereference, unit, effect, 0, 0, &mut [0.0; 4], sim_world);
    }
    fn unit_model_parts(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> usize {
        self.record(Trace::UnitModelParts, unit, UnitHandle::opt_u64(other), 0, 0, &mut [0.0; 4], sim_world) as usize
    }
    fn graphic_num_parts(
        &mut self,
        unit: Option<UnitHandle>,
        other: &super::AnimationModel,
        sim_world: &mut crate::World,
    ) -> usize {
        self.record(
            Trace::GraphicNumParts,
            unit,
            GraphicObjectHandle::opt_u64(other.handle),
            0,
            0,
            &mut [0.0; 4],
            sim_world,
        ) as usize
    }
}
