//! Action side effects. Capture tags are only serialized to the USST
//! digest, and never select which operation runs.
use super::{ActionNote, ActionReads};
use crate::ids::UnitClassHandle;
use crate::units::step::UnitStep;
#[cfg(not(test))]
use crate::units::{uca_air, ucb_release};

impl UnitStep<'_> {
    pub(super) fn note_action(&mut self, tag: ActionNote) {
        if self.capture {
            self.world.unit_notes().action(tag as i32, 0, 0);
        }
    }

    fn prepare_goal_action(
        mut self,
        tag: ActionNote,
        op: crate::units::rust_goal::GoalAction,
    ) -> crate::units::goal_obj::GoalCall {
        self.note_action(tag);
        self.current_goal_call(op)
    }

    fn start_action_goal(mut self) {
        self.note_action(ActionNote::GoalStartTime);
        if let Some(unit) = self.handle {
            crate::units::goal_obj::start_current(self.world, unit);
        }
    }

    // Fetch both inputs before releasing the world for graphics and the RNG.
    fn animation_source(mut self) -> (u64, usize) {
        self.note_action(ActionNote::PauseAnimation);
        crate::units::update_views::UnitStore::Pause.apply_in(self.world, self.handle);
        self.note_action(ActionNote::RandomAnimationTime);
        let Some(unit) = self.key.and_then(|key| crate::world::UnitView::from_world_id(self.world, key)) else {
            return (0, 0);
        };
        let model = unit.stats().map_or(0, |s| s.links().mModel.raw() as u64);
        (model, unit.complex_fields().mAnimation as usize)
    }

    fn begin_space_fade(mut self) {
        use crate::units::player_rest::CloakChange;
        // Each chain stops at its own first unchanged part.
        self.note_action(ActionNote::CloakChain);
        CloakChange::Cloaked(true).apply_in(self.world.units_mut(), crate::ids::UnitHandle::opt_u64(self.handle));
        self.note_action(ActionNote::OpaqueChain);
        CloakChange::Opacity(1.0).apply_in(self.world.units_mut(), crate::ids::UnitHandle::opt_u64(self.handle));
    }

    pub(super) fn finish_path(&mut self, hold: Option<u32>) {
        if let Some(time) = hold {
            if let Some(u) = self.key.and_then(|id| self.world.units_mut().get_mut(id)) {
                u.complex.mAnimationTime = time;
            }
        }
        self.note_action(ActionNote::DropPath);
        self.drop_path();
    }
}
/// A notice emitted before the idle transition may change the active class.
/// Continue from the first uncommitted decision after delivery.
enum IdleTail {
    Path(Option<u32>),
    Water,
    Goal,
    Computer,
}

impl IdleTail {
    fn prepare(
        &mut self,
        step: &mut UnitStep<'_>,
        class: Option<UnitClassHandle>,
        mut note: impl FnMut(ActionNote, &crate::World),
    ) -> bool {
        if let Self::Path(hold) = *self {
            step.finish_path(hold);
            *self = Self::Water;
            if step.world.has_outputs() {
                return false;
            }
        }
        if let Self::Water = self {
            *self = Self::Goal;
            let actor = crate::units::unit_queries::UnitQueries { unit: step.handle, class }.resolve(step.world);
            let input = super::ActionInput { host: actor };
            if input.domains() & super::MOVEMENT_SEA_OR_SPACE != 0 {
                note(ActionNote::UpdateWaterState, step.world);
                step.update_water_state(false);
                if step.world.has_outputs() {
                    return false;
                }
            }
        }
        if let Self::Goal = self {
            note(ActionNote::UnitGoalDone, step.world);
            *self = Self::Computer;
        }
        true
    }
}

impl ActionReads<'_> {
    pub(super) fn note(&mut self, tag: ActionNote, a: i64, b: i64, world: &crate::World) {
        #[cfg(test)]
        {
            let _ = world;
            self.host.log.push((tag, a, b));
        }
        #[cfg(not(test))]
        if self.capture {
            world.unit_notes().action(tag as i32, a, b);
        }
    }
    pub(super) fn unit_died(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::UnitDied, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::uc_create::unit_died(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn find_safe_location(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::FindSafeLocation, 0, 0, sim_world);
        #[cfg(not(test))]
        crate::units::cls_move_host::RoutePlan::Escape.apply(
            self.owner,
            crate::ids::UnitHandle::opt_u64(self.host.unit),
            sim_world,
        );
    }
    pub(super) fn release_unit(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ReleaseUnit, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            ucb_release::release_unit(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn attacked(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::Attacked, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            crate::combat::world::attacked(self.owner, self.host.unit, sim_world);
        }
    }
    pub(super) fn flee_attacker(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::FleeAttacker, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::cls_move_host::ee_units_mv_flee_attacker(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn path_to_goal(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::PathToGoal, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::cls_move_host::ee_units_mv_path_to_goal(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn call_paratroop_plane(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::CallParatroopPlane, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::uck_dispatch::game::call_paratroop_plane(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn return_to_airport(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ReturnToAirport, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            uca_air::air_animal_return(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn air_animal_path(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::AirAnimalPath, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            uca_air::air_animal_path(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn fly_off_map(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::FlyOffMap, 0, 0, sim_world);
        #[cfg(not(test))]
        uca_air::game::depart(self.host, sim_world);
    }
    pub(super) fn circle_side(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::CircleSide, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cls_carrier_host::ee_units_cr_circle_side(
                self.owner,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn finish_idle(&mut self, hold: Option<u32>, sim_world: &mut crate::World) {
        #[cfg(test)]
        {
            self.drop_path_after(hold, sim_world);
            if self.domains() & super::MOVEMENT_SEA_OR_SPACE != 0 {
                self.note(ActionNote::UpdateWaterState, 0, 0, sim_world);
            }
            self.note(ActionNote::UnitGoalDone, 0, 0, sim_world);
        }
        #[cfg(not(test))]
        {
            use std::ops::ControlFlow::{Break, Continue};
            let actor = self.host;
            let mut phase = IdleTail::Path(hold);
            let mut computer = None;
            loop {
                let callback = actor.step(
                    |mut step| {
                        if !phase.prepare(&mut step, actor.class, |tag, world| self.note(tag, 0, 0, world)) {
                            return Continue(());
                        }
                        Break(step.advance_goal(&mut computer))
                    },
                    sim_world,
                );
                let Break(callback) = callback else { continue };
                let Some(callback) = callback else { break };
                if let Some(unit) = actor.unit {
                    callback.run(self.owner, unit, computer.as_mut(), sim_world);
                }
                if computer.is_none() {
                    break;
                }
            }
        }
    }
    pub(super) fn deselect(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::Deselect, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let player =
                self.host.inspect_link(|w, u| u.and_then(|u| u.rts.mPlayer).and_then(|id| w.player_key(id)), sim_world);
            let Some(player) = player else { return };
            crate::units::selection::deselect_unit(
                &mut crate::units::group_host::GameGroups::for_owner(self.owner),
                player,
                unit,
                sim_world,
            );
        }
    }
    pub(super) fn kill(&mut self, visible: bool, sim_world: &mut crate::World) {
        self.note(ActionNote::Kill, i64::from(visible), 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::unit_calls::game::kill_for(
                self.owner,
                crate::ids::UnitHandle::opt_u64(unit),
                visible,
                false,
                false,
                sim_world,
            );
        }
    }
    pub(super) fn place_track_decal(&mut self, sim_world: &mut crate::World) {
        #[cfg(test)]
        if self.host.blood_stain() {
            self.note(ActionNote::PlaceTrackDecal, 0, 0, sim_world);
        }
        #[cfg(not(test))]
        {
            use crate::world::effects::{EffectPlace, EffectRequest};
            let host = self.host;
            host.step(
                |step| {
                    let world = step.world;
                    let u = world.units().get(step.key?)?;
                    let c = world.class(u.unit.mUnitClass?)?;
                    let t = &u.physical_model.location;
                    let request = EffectRequest {
                        graphic_effect: c.links.mBloodStainEffect.raw() as u64,
                        place: EffectPlace::TrackDecal {
                            at: ee_base::math::types::Ge3DPoint { x: t.x(), y: t.y(), z: t.z() },
                            unit_type: c.fields.mUnitType,
                            heading: [t.m[0][0], t.m[1][0]],
                        },
                    };
                    if request.graphic_effect != 0 {
                        self.note(ActionNote::PlaceTrackDecal, 0, 0, world);
                        world.emit_effect(request);
                    }
                    Some(())
                },
                sim_world,
            );
        }
    }
    pub(super) fn random_animation_time(&mut self, sim_world: &mut crate::World) -> Option<u32> {
        #[cfg(test)]
        {
            self.note(ActionNote::PauseAnimation, 0, 0, sim_world);
            self.note(ActionNote::RandomAnimationTime, 0, 0, sim_world);
            Some(0)
        }
        #[cfg(not(test))]
        {
            // A live store keeps one session through both the stance and
            // hold draws. Resolve the animation again after the stance callback.
            let (graphics, (model, anim)) =
                self.host.step(|step| (step.world.graphics().clone(), step.animation_source()), sim_world);
            let hold = graphics.fields(model).map_or(0, |g| g.mHoldTimes[anim] as i32);
            Some(ee_base::random::RandomStream::integer_from_draw(self.random(sim_world)?, 0, hold) as u32)
        }
    }
    pub(super) fn begin_space_fade(&mut self, sim_world: &mut crate::World) {
        #[cfg(test)]
        {
            self.note(ActionNote::CloakChain, 0, 0, sim_world);
            self.note(ActionNote::OpaqueChain, 0, 0, sim_world);
        }
        #[cfg(not(test))]
        self.host.step(|step| step.begin_space_fade(), sim_world);
    }
    pub(super) fn move_to_tile_centre(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::MoveToTileCentre, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::uc_create::move_to_tile_centre(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn flee(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::Flee, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::cls_move_host::ee_units_mv_flee(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn find_path(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::FindPath, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::cls_move_host::ee_units_mv_find_path(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn next_waypoint(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::NextWaypoint, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::cls_move_host::ee_units_mv_next_waypoint(
                self.owner,
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn heal(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::Heal, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::uc_body::heal(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn hide_conversion_effects(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::HideConversionEffects, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let class = self.host.class;
            crate::units::ucp_people::game::hide_effects(
                &mut crate::units::uc_body::game::Game::for_owner(self.owner),
                class,
                crate::ids::UnitHandle::opt_u64(unit),
                sim_world,
            );
        }
    }
    pub(super) fn class_action_changed(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ClassActionChanged, 0, 0, sim_world);
        #[cfg(not(test))]
        crate::units::uck_kinds::game::action_changed_in(
            self.owner,
            self.host.class,
            crate::ids::UnitHandle::opt_u64(self.host.unit),
            sim_world,
        );
    }
    #[cfg(not(test))]
    fn prepare_goal(
        &self,
        tag: ActionNote,
        action: crate::units::rust_goal::GoalAction,
        sim_world: &mut crate::World,
    ) -> crate::units::goal_obj::GoalCall {
        self.host.step(|step| step.prepare_goal_action(tag, action), sim_world)
    }
    pub(super) fn goal_step(&mut self, sim_world: &mut crate::World) {
        #[cfg(test)]
        self.note(ActionNote::GoalStep, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let call = self.prepare_goal(ActionNote::GoalStep, crate::units::rust_goal::GoalAction::Step, sim_world);
            call.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::Unit(unit), sim_world);
        }
    }
    pub(super) fn face_yaw(&mut self, sim_world: &mut crate::World) -> bool {
        #[cfg(test)]
        {
            self.note(ActionNote::FaceYaw, 0, 0, sim_world);
            self.host.face_yaw
        }
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            let call = self.prepare_goal(ActionNote::FaceYaw, crate::units::rust_goal::GoalAction::FaceYaw, sim_world);
            call.invoke_in(self.owner, crate::units::rust_goal::GoalArgs::Unit(unit), sim_world) != 0
        }
    }
    pub(super) fn goal_start_time(&mut self, sim_world: &mut crate::World) {
        #[cfg(test)]
        self.note(ActionNote::GoalStartTime, 0, 0, sim_world);
        #[cfg(not(test))]
        self.host.step(|step| step.start_action_goal(), sim_world);
    }
    pub(super) fn release_heal_effect(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ReleaseHealEffect, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_small::release_heal_effect(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                sim_world,
            );
        }
    }
    pub(super) fn animation(&mut self, animation: i32, flag: bool, sim_world: &mut crate::World) {
        self.note(ActionNote::SetAnimation, i64::from(animation), i64::from(flag), sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_body::set_animation(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                i64::from(animation),
                -1,
                flag,
                sim_world,
            );
        }
    }
    pub(super) fn clear_goals(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ClearGoals, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_life::clear_goals(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                0,
                sim_world,
            );
        }
    }
    pub(super) fn start_action(&mut self, command: u32, sim_world: &mut crate::World) {
        self.note(ActionNote::StartAction, i64::from(command), 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_body::start_action(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                i64::from(command as i32),
                sim_world,
            );
        }
    }
    pub(super) fn release_conversion_effect(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::ReleaseConversionEffect, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_world::release_conversion_effect(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                sim_world,
            );
        }
    }
    pub(super) fn flee_after_calamity(&mut self, sim_world: &mut crate::World) {
        self.note(ActionNote::FleeAfterCalamity, 0, 0, sim_world);
        #[cfg(not(test))]
        {
            let unit = self.host.unit;
            crate::units::cu_misc::flee_after_calamity(
                &mut crate::units::cu_body::game::Game::for_owner(self.owner),
                unit,
                0,
                sim_world,
            );
        }
    }
}

#[cfg(test)]
#[test]
fn local_actions_record_even_when_the_unit_is_gone() {
    use crate::units::goal_obj;
    let mut world = crate::World::new();
    let goal = goal_obj::goal_new_in(&mut world, crate::units::gather::GOAL_GATHER, false, 0);
    goal_obj::goal_set_start_time_in(&mut world, goal, 55);
    let mut unit = Box::new(crate::world::Unit::new(true));
    unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    unit.complex.mGoalState = Some(goal);
    unit.complex.mAnimation = 3;
    unit.complex.mCollisionResolutionCount = 3.;
    let mut path = crate::units::waypoints::EeUnitsWaypoints::default();
    path.add([3.; 3], [0.; 3]);
    unit.waypoints = Some(Box::new(path));
    unit.complex.mInitialContactLocation.x = 123.;
    let (key, handle) = world.units_mut().insert(unit, true);
    let mut expected = crate::units::notes::Notes::default();
    expected.action_begin(42);
    world.unit_notes().action_begin(42);
    UnitStep::new(&mut world, handle, true)
        .prepare_goal_action(ActionNote::GoalStep, crate::units::rust_goal::GoalAction::Step);
    UnitStep::new(&mut world, handle, true).start_action_goal();
    assert_eq!(goal_obj::goal_start_time_in(&world, goal), 0);
    assert_eq!(UnitStep::new(&mut world, handle, true).animation_source(), (0, 3));
    assert!(world.units().get(key).unwrap().complex.mIsAnimationPaused);
    UnitStep::new(&mut world, handle, true).finish_path(Some(19));
    UnitStep::new(&mut world, handle, false).finish_path(None);
    let u = world.units().get(key).unwrap();
    assert_eq!(u.complex.mAnimationTime, 19);
    assert_eq!(u.complex.mCollisionResolutionCount, 0.);
    assert!(u.waypoints.as_ref().unwrap().is_empty());
    UnitStep::new(&mut world, handle, true).capture_contact(ActionNote::ContactFollow);
    let u = world.units().get(key).unwrap();
    assert_eq!(u.complex.mInitialContactLocation.x, u.physical_model.location.x());
    let (part, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    let head = &mut world.units_mut().get_mut(key).unwrap().complex;
    head.mNextPart = Some(part);
    head.mIsCloaked = true;
    head.mOpacity = 0.5;
    let tail = &mut world.units_mut().get_mut(part).unwrap().complex;
    tail.mIsCloaked = false;
    tail.mOpacity = 0.0;
    UnitStep::new(&mut world, handle, true).begin_space_fade();
    let tail = &world.units().get(part).unwrap().complex;
    assert!(!tail.mIsCloaked);
    assert_eq!(tail.mOpacity, 1.0);
    world.units_mut().remove(key);
    UnitStep::new(&mut world, handle, true)
        .prepare_goal_action(ActionNote::FaceYaw, crate::units::rust_goal::GoalAction::FaceYaw);
    UnitStep::new(&mut world, handle, true).capture_contact(ActionNote::ContactCheckRange);
    UnitStep::new(&mut world, handle, false).start_action_goal();
    for tag in [
        ActionNote::GoalStep,
        ActionNote::GoalStartTime,
        ActionNote::PauseAnimation,
        ActionNote::RandomAnimationTime,
        ActionNote::DropPath,
        ActionNote::ContactFollow,
        ActionNote::CloakChain,
        ActionNote::OpaqueChain,
        ActionNote::FaceYaw,
        ActionNote::ContactCheckRange,
    ] {
        expected.action(tag as i32, 0, 0);
    }
    expected.action_end();
    world.unit_notes().action_end();
    assert_eq!(world.unit_notes().commit(99), expected.commit(99));
}

#[test]
fn idle_rechecks_domains_after_delivery_without_repeating_the_hold() {
    use crate::units::store::{stage, EeUnitRecord};
    let mut world = crate::World::new();
    let record = EeUnitRecord {
        id: 7,
        object_kind: crate::units::kinds::EE_OBJECT_COMPLEX_UNIT,
        domains: 2,
        ..Default::default()
    };
    let handle = stage(&mut world, record);
    let key = world.units().id_of_handle(handle).unwrap();
    world.announce_result(false, vec![]);
    let mut phase = IdleTail::Path(Some(41));
    let mut notes = Vec::new();
    assert!(!phase.prepare(&mut UnitStep::for_tick(&mut world, handle), None, |tag, _| notes.push(tag)));
    assert_eq!(world.units().get(key).unwrap().complex.mAnimationTime, 41);
    assert!(notes.is_empty());
    assert_eq!(world.take_outputs().unwrap().len(), 1);
    world.units_mut().get_mut(key).unwrap().complex.mAnimationTime = 9;
    stage(&mut world, EeUnitRecord { domains: 4, ..record });
    for _ in 0..2 {
        assert!(phase.prepare(&mut UnitStep::for_tick(&mut world, handle), None, |tag, _| notes.push(tag)));
    }
    assert_eq!(world.units().get(key).unwrap().complex.mAnimationTime, 9);
    assert_eq!(notes, [ActionNote::UpdateWaterState, ActionNote::UnitGoalDone]);
}
