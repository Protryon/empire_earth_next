//! Scenario queries and unit changes backed by the live simulation.
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::ids::UnitHandle;
use crate::scenario::host::ScenarioRead;
use crate::scenario::unit_change::*;
use crate::units::goal_calls as gc;
use crate::units::player_kind::resource_taken;

/// Remaining reads after scenario composition and world queries.
pub(crate) fn read(
    scene: super::world_views::ScenarioContext<'_>,
    op: ScenarioRead,
    sim_world: &mut crate::World,
) -> i64 {
    use crate::scenario::entry::evaluate_indexed;
    use crate::scenario::host::*;

    match op {
        ScenarioRead::Random(a, b) => scene.draw(a, b, sim_world) as i64,
        ScenarioRead::PopulationLimit(slot) => {
            i64::from(scene.edit(|edit| edit.population_limit(slot, scene.inputs.population), sim_world))
        }
        ScenarioRead::EvaluateObject(a, b) => {
            i64::from(evaluate_indexed(scene, a as u32, b != 0, sim_world).expect("live scenario element id"))
        }
        ScenarioRead::CaptureSeed => {
            if scene.capturing() {
                scene.seed(sim_world) as i64
            } else {
                -1
            }
        }
        _ => 0,
    }
}

/// The unit handle is resolved anew after each callback. No world borrow
/// outlives a single read or direct field update.
pub(super) struct LiveChange<'w> {
    scene: super::world_views::ScenarioContext<'w>,
    unit: u64,
}
impl<'w> LiveChange<'w> {
    pub(super) fn new(scene: super::world_views::ScenarioContext<'w>, unit: u64) -> Self {
        Self { scene, unit }
    }
}
impl ChangeHost for LiveChange<'_> {
    fn advance(&mut self, phase: ChangePhase, sim_world: &mut crate::World) -> Option<FollowUp> {
        self.scene.edit_unit(self.unit, phase, sim_world)
    }
    fn random(&mut self, low: i32, high: i32, sim_world: &mut crate::World) -> i32 {
        self.scene.draw(low, high, sim_world)
    }
    fn hit_points(&mut self, hp: i32, sim_world: &mut crate::World) {
        crate::units::eu_body::game::set_hit_points_in(self.scene.owner(), self.unit, i64::from(hp), sim_world);
    }
    fn kill(&mut self, sim_world: &mut crate::World) {
        crate::units::unit_calls::game::kill_for(
            self.scene.owner(),
            crate::ids::UnitHandle::from_u64(self.unit),
            false,
            false,
            false,
            sim_world,
        );
    }
    fn resource_taken(&mut self, owner: Option<crate::ids::PlayerHandle>, sim_world: &mut crate::World) {
        if let Some(unit) = crate::ids::UnitHandle::from_u64(self.unit) {
            resource_taken(self.scene.owner(), owner, unit, sim_world);
        }
    }
    fn kill_resource(&mut self, sim_world: &mut crate::World) {
        let Some(unit) = crate::ids::UnitHandle::from_u64(self.unit) else { return };
        let player = crate::units::player_units::Roster::OwnerOf(Some(unit));
        crate::units::player_units::kill_unit(self.scene.owner(), player, unit, false, sim_world);
    }
    fn add_garrison(&mut self, change: GarrisonChange, sim_world: &mut crate::World) {
        crate::units::cu_cargo::add_garrison(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            crate::ids::UnitHandle::from_u64(change.complex),
            i64::from(change.delta),
            change.population,
            sim_world,
        );
    }
    fn queue_load(&mut self, cx: u64, sim_world: &mut crate::World) {
        let goal = gc::new_load_in(
            self.scene.owner(),
            crate::unit_ids::EEUnitGoalKind::kGoalLoadGarrison as u8,
            false,
            UnitHandle::from_u64(cx),
            &mut Vec::new(),
            sim_world,
        );
        crate::units::goals::unit_queue_goal_in(
            self.scene.owner(),
            cx,
            crate::units::goals::QueueEntry { goal: Some(goal), index: 0 },
            sim_world,
        );
    }
    fn wait_for_cost(&mut self, c: u64, sim_world: &mut crate::World) {
        crate::units::cu_body::start_action(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            crate::ids::UnitHandle::from_u64(c),
            ACTION_WAIT_FOR_GARRISON_COST,
            sim_world,
        );
    }
    fn action_changed(&mut self, notification: crate::units::uck_kinds::ActionChange, sim_world: &mut crate::World) {
        notification.deliver(self.scene.owner(), sim_world);
    }
    fn pause(&mut self, animation: Animation, paused: bool, sim_world: &mut crate::World) {
        crate::units::cu_body::set_animation(
            &mut crate::units::cu_body::game::Game::for_owner(self.scene.owner()),
            crate::ids::UnitHandle::from_u64(animation.complex),
            animation.animation,
            animation.frame,
            paused,
            sim_world,
        );
    }
    fn built(&mut self, complex: u64, built: bool, sim_world: &mut crate::World) {
        crate::units::cu_body::game::set_built(
            self.scene.owner(),
            crate::ids::UnitHandle::from_u64(complex),
            built,
            true,
            true,
            sim_world,
        );
    }
}
