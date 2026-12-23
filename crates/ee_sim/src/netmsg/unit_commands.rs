//! Unit commands are executed synchronously between selection reads. Creation,
//! placement, effects and death may re-enter simulation, so each sees fresh state.
#[cfg(not(test))]
use super::Replacement;
use super::MOVEMENT_SEA;
#[cfg(not(test))]
use super::{DeleteRefund, UnitCommand};
#[cfg(not(test))]
use crate::ids::PlayerHandle;
#[cfg(not(test))]
use crate::units::{cu_body::game::Game, cu_cargo, cu_life, cu_small, cu_world, goals, unit_calls};
#[cfg(not(test))]
use crate::world::game_hooks::GameWorld;

#[cfg(not(test))]
impl DeleteRefund {
    pub(in crate::netmsg) fn credit(self, world: &mut crate::World) {
        crate::units::player_econ::game::refund_in(world, Some(self.player), Some(self.node), 0x20, self.factor);
    }
}

pub(in crate::netmsg) struct Replaced {
    unit: u64,
    packed: bool,
}

impl Replaced {
    /// Clearance runs with the successor already installed. Only publish
    /// the packed flag after movement has finished, before the next member.
    #[cfg(not(test))]
    pub(in crate::netmsg) fn replace(
        owner: &dyn GameWorld,
        request: Replacement,
        player: Option<PlayerHandle>,
        packed: bool,
        sim_world: &mut crate::World,
    ) -> Self {
        let source = request.unit;
        let unit = crate::units::uu_body::game::replace_for_owner(owner, request, sim_world);
        if !packed {
            let site = crate::units::uu_world::ClearanceSite::Unpack { source, replacement: unit, player };
            crate::units::uu_ffi::step_aside_in(owner, site, sim_world);
        }
        Self { unit: crate::ids::UnitHandle::opt_u64(unit), packed }
    }
    pub(in crate::netmsg) fn finish(self, world: &mut crate::World) {
        world.units_mut().get_by_handle_mut(self.unit).expect("replacement unit").complex.mIsPacked = self.packed;
    }
}

#[cfg(not(test))]
impl UnitCommand {
    pub(in crate::netmsg) fn apply(
        self,
        owner: &dyn GameWorld,
        unit: u64,
        sim_world: &mut crate::World,
    ) -> Option<Replaced> {
        let mut game = Game::for_owner(owner);
        match self {
            Self::Kill => {
                unit_calls::game::kill_for(owner, crate::ids::UnitHandle::from_u64(unit), true, false, false, sim_world)
            }
            Self::Disband { .. } => unit_calls::game::kill_for(
                owner,
                crate::ids::UnitHandle::from_u64(unit),
                false,
                false,
                false,
                sim_world,
            ),
            Self::Halt => {
                cu_life::clear_goals(&mut game, crate::ids::UnitHandle::from_u64(unit), 0, sim_world);
                crate::units::cu_body::start_action(
                    &mut game,
                    crate::ids::UnitHandle::from_u64(unit),
                    crate::unit_ids::EEUnitActionID::kActionIdle as i64,
                    sim_world,
                );
                crate::units::uck_kinds::game::current_action(owner, unit, false, sim_world);
            }
            Self::Jit => {
                cu_cargo::toggle_jit(&mut game, crate::ids::UnitHandle::from_u64(unit), sim_world);
                cu_cargo::update_jit(&mut game, crate::ids::UnitHandle::from_u64(unit), sim_world);
            }
            Self::JitToggle => cu_cargo::toggle_jit(&mut game, crate::ids::UnitHandle::from_u64(unit), sim_world),
            Self::RemoveResearch { technology } => cu_cargo::remove_research(
                &mut game,
                crate::ids::UnitHandle::from_u64(unit),
                i64::from(technology as i32),
                0,
                sim_world,
            ),
            Self::HomeBase { base, keep } => cu_world::return_to_base(
                &mut game,
                crate::ids::UnitHandle::from_u64(unit),
                crate::ids::UnitHandle::from_u64(base),
                keep,
                sim_world,
            ),
            Self::Scramble { x, y } => {
                use goals::{unit_queue_goal_in, QueueEntry, TimerUpdate};
                let goal = crate::units::goal_calls::goal_new_location_in(
                    owner,
                    false,
                    crate::units::location::EeUnitsLocationGoal {
                        location: [x as i32 as f32, y as i32 as f32, 0.0],
                        ..Default::default()
                    },
                    sim_world,
                );
                cu_small::clear_all_goal_queues(&mut game, crate::ids::UnitHandle::from_u64(unit), sim_world);
                unit_queue_goal_in(owner, unit, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                let copy = crate::units::goal_obj::clone_goal_in(owner, goal, sim_world);
                unit_queue_goal_in(owner, unit, QueueEntry { goal: copy, index: 1 }, sim_world);
                assert!(
                    goals::change_timer_in(owner, unit, 1, TimerUpdate::Extend { delay: 1000 }, sim_world),
                    "live goal queue"
                );
            }
            Self::Pack { class, player_id } => {
                let request = Replacement {
                    unit: crate::ids::UnitHandle::from_u64(unit),
                    class,
                    player: i64::from(player_id as u32),
                };
                return Some(Replaced::replace(owner, request, None, true, sim_world));
            }
            Self::Unpack { class, player_id, owner: player } => {
                let request = Replacement {
                    unit: crate::ids::UnitHandle::from_u64(unit),
                    class,
                    player: i64::from(player_id as u32),
                };
                return Some(Replaced::replace(owner, request, player, false, sim_world));
            }
        }
        None
    }
}

pub(super) fn change_sphere(world: &mut crate::World, unit: u64, mode: i32, grow: bool) {
    let Some(id) = world.units().get_by_handle(unit).and_then(|u| u.unit.mUnitClass) else { return };
    let Some(class) = world.class_mut(id) else { return };
    let step = if grow { 0.05 } else { -0.05 };
    match mode {
        9 => class.fields.mInnerCollisionSphere += step,
        10 => class.fields.mOuterCollisionSphere += step,
        _ => return,
    }
    // The radius always follows the inner sphere, including outer edits.
    let radius = class.fields.mInnerCollisionSphere;
    let kind = class.fields.mUnitType;
    let sea = class.fields.mDomains & MOVEMENT_SEA != 0;
    world.units_mut().get_by_handle_mut(unit).unwrap().complex.mCollisionRadius = radius;
    if !sea {
        return;
    }
    let mut related = Vec::new();
    let mut collect = |owner: &crate::world::Player| {
        let mut handle = owner.objects.mFirstUnit.raw() as u64;
        while let Some(other) = world.units().get_by_handle(handle) {
            if other.unit.mUnitClass.and_then(|c| world.class(c)).is_some_and(|c| c.fields.mUnitType == kind) {
                related.extend(other.unit.mComplexUnit);
            }
            handle = world.units().handle_of_opt(other.rts.mNext);
        }
    };
    if let Some(roster) = crate::world::WorldView::from_world(world) {
        for i in 1..roster.num_players() {
            if let Some(owner) = roster.player(i as usize).and_then(|player| world.player_by_handle(player.handle())) {
                collect(owner);
            }
        }
    } else {
        for (id, player) in world.players() {
            if id.raw() != 0 {
                collect(player);
            }
        }
    }
    for id in related {
        if let Some(other) = world.units_mut().get_mut(id) {
            other.complex.mCollisionRadius = radius;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacement_flag_is_visible_to_the_following_selection_read() {
        use super::super::{Simulation, View};
        let mut world = crate::World::new();
        let (_, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        for packed in [true, false] {
            Replaced { unit, packed }.finish(&mut world);
            assert_eq!(View(&world).packed(unit), packed);
        }
    }

    #[test]
    fn sea_edit_updates_matching_types_even_when_another_player_uses_a_different_class() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut world = crate::World::new();
        let mut insert = |id, kind| {
            let mut class = crate::world::UnitClass::new();
            class.fields.mDomains = MOVEMENT_SEA;
            class.fields.mInnerCollisionSphere = 1.0;
            class.fields.mUnitType = kind;
            world.unit_classes_mut().insert(id, class);
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.mUnitClass = Some(id);
            unit.complex.mCollisionRadius = 42.0;
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.mComplexUnit = Some(key);
            (key, handle)
        };
        let (_, selected) = insert(crate::ids::ClassId::new(1), 71);
        let (other, head) = insert(crate::ids::ClassId::new(2), 72);
        let (same, _) = insert(crate::ids::ClassId::new(3), 71);
        world.units_mut().get_mut(other).unwrap().rts.mNext = Some(same);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(head as usize);
        let mut header = FakeWorld::default();
        header.rts.mNumPlayers = 2;
        header.rts.mPlayers[1] = world.name_player(&mut player).raw();
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        change_sphere(&mut world, selected, 9, true);
        assert_eq!(world.units().get(same).unwrap().complex.mCollisionRadius, 1.05);
        assert_eq!(world.units().get(other).unwrap().complex.mCollisionRadius, 42.0);
    }

    #[test]
    fn outer_sphere_changes_refresh_the_inner_radius_and_leave_other_units_alone() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.mInnerCollisionSphere = 1.0;
        class.fields.mOuterCollisionSphere = 2.0;
        class.fields.mDomains = 0;
        class.fields.mUnitType = 71;
        world.unit_classes_mut().insert(id, class);
        let mut insert = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.mUnitClass = Some(id);
            unit.complex.mCollisionRadius = 42.0;
            world.units_mut().insert(unit, false).1
        };
        let selected = insert();
        let other = insert();
        change_sphere(&mut world, selected, 10, false);
        assert_eq!(world.class(id).unwrap().fields.mOuterCollisionSphere, 1.95);
        assert_eq!(world.units().get_by_handle(selected).unwrap().complex.mCollisionRadius, 1.0);
        change_sphere(&mut world, selected, 9, true);
        assert_eq!(world.units().get_by_handle(selected).unwrap().complex.mCollisionRadius, 1.05);
        assert_eq!(world.units().get_by_handle(other).unwrap().complex.mCollisionRadius, 42.0);
        use super::super::{DisbandSource, Simulation, View};
        world.class_mut(id).unwrap().fields.mCanDisband = false;
        assert_eq!(View(&world).disband_source(None, selected), None);
        world.class_mut(id).unwrap().fields.mCanDisband = true;
        assert_eq!(View(&world).disband_source(None, selected), Some(DisbandSource { technology: None, kind: 71 }));
    }
}
