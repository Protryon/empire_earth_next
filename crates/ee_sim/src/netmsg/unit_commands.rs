//! Unit commands are executed synchronously between selection reads. Creation,
//! placement, effects and death may re-enter simulation, so each sees fresh state.
#[cfg(not(test))]
use super::Replacement;
#[cfg(not(test))]
use super::{DeleteRefund, UnitCommand};
#[cfg(test)]
use crate::ids::ClassId;
#[cfg(not(test))]
use crate::ids::PlayerHandle;
use crate::ids::UnitHandle;
use crate::unit_ids::Domains;
#[cfg(not(test))]
use crate::units::{cu_body::game::Game, cu_cargo, cu_life, cu_small, cu_world, goals, unit_calls};
#[cfg(not(test))]
use crate::world::game_hooks::GameWorld;

#[cfg(not(test))]
impl DeleteRefund {
    pub(in crate::netmsg) fn credit(self, world: &mut crate::World) {
        crate::units::player_econ::game::refund_in(
            world,
            Some(self.player),
            Some(self.node),
            Some(ee_data::known::unit::CITIZEN),
            self.factor,
        );
    }
}

pub(in crate::netmsg) struct Replaced {
    unit: Option<UnitHandle>,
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
        Self { unit, packed }
    }
    pub(in crate::netmsg) fn finish(self, world: &mut crate::World) {
        world.units_mut().get_by_handle_mut(self.unit).expect("replacement unit").complex.is_packed = self.packed;
    }
}

#[cfg(not(test))]
impl UnitCommand {
    pub(in crate::netmsg) fn apply(
        self,
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> Option<Replaced> {
        let mut game = Game::for_owner(owner);
        match self {
            Self::Kill => unit_calls::game::kill_for(owner, unit, true, false, false, sim_world),
            Self::Disband { .. } => unit_calls::game::kill_for(owner, unit, false, false, false, sim_world),
            Self::Halt => {
                cu_life::clear_goals(&mut game, unit, 0, sim_world);
                crate::units::cu_body::start_action(
                    &mut game,
                    unit,
                    crate::unit_ids::EEUnitActionID::kActionIdle,
                    sim_world,
                );
                crate::units::uck_kinds::game::current_action(owner, unit, false, sim_world);
            }
            Self::Jit => {
                cu_cargo::toggle_jit(&mut game, unit, sim_world);
                cu_cargo::update_jit(&mut game, unit, sim_world);
            }
            Self::JitToggle => cu_cargo::toggle_jit(&mut game, unit, sim_world),
            Self::RemoveResearch { technology } => cu_cargo::remove_research(&mut game, unit, technology, 0, sim_world),
            Self::HomeBase { base, keep } => {
                // Shift orders survive a landing, but not an order to return.
                if !keep {
                    goals::drop_waiting_orders(owner, unit, sim_world);
                }
                cu_world::return_to_base(&mut game, unit, Some(base), keep, sim_world);
            }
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
                cu_small::clear_all_goal_queues(&mut game, unit, sim_world);
                unit_queue_goal_in(owner, unit, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                let copy = crate::units::goal_obj::clone_goal_in(owner, goal, sim_world);
                unit_queue_goal_in(owner, unit, QueueEntry { goal: copy, index: 1 }, sim_world);
                assert!(
                    goals::change_timer_in(owner, unit, 1, TimerUpdate::Extend { delay: 1000 }, sim_world),
                    "live goal queue"
                );
            }
            Self::Pack { class, player_id } => {
                let request = Replacement { unit, class, player: player_id };
                return Some(Replaced::replace(owner, request, None, true, sim_world));
            }
            Self::Unpack { class, player_id, owner: player } => {
                let request = Replacement { unit, class, player: player_id };
                return Some(Replaced::replace(owner, request, player, false, sim_world));
            }
        }
        None
    }
}

pub(super) fn change_sphere(world: &mut crate::World, unit: UnitHandle, mode: i32, grow: bool) {
    let Some(id) = world.units().get_by_handle(unit).and_then(|u| u.unit.unit_class) else { return };
    let Some(class) = world.class_mut(id) else { return };
    let step = if grow { 0.05 } else { -0.05 };
    match mode {
        9 => class.fields.inner_collision_sphere += step,
        10 => class.fields.outer_collision_sphere += step,
        _ => return,
    }
    // The radius always follows the inner sphere, including outer edits.
    let radius = class.fields.inner_collision_sphere;
    let kind = class.fields.unit_type;
    let sea = class.fields.domains.has(Domains::SEA);
    world.units_mut().get_by_handle_mut(unit).unwrap().complex.collision_radius = radius;
    if !sea {
        return;
    }
    let mut related = Vec::new();
    let mut collect = |owner: &crate::world::Player| {
        let mut handle = owner.objects.first_unit;
        while let Some(other) = world.units().get_by_handle(handle) {
            if other.unit.unit_class.and_then(|c| world.class(c)).is_some_and(|c| c.fields.unit_type == kind) {
                related.extend(other.unit.complex_unit);
            }
            handle = world.units().key_of_opt(other.rts.next);
        }
    };
    if let Some(roster) = crate::world::WorldView::from_world(world) {
        for i in 1..roster.num_players() {
            if let Some(owner) = roster.player(i as usize).and_then(|player| world.player_by_handle(player.key())) {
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
            other.complex.collision_radius = radius;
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
            Replaced { unit: Some(unit), packed }.finish(&mut world);
            assert_eq!(View(&world).packed(Some(unit)), packed);
        }
    }

    #[test]
    fn sea_edit_updates_matching_types_even_when_another_player_uses_a_different_class() {
        use crate::world::{game_hooks::GameSession, view_tests::FakeWorld, WorldView};
        let mut world = crate::World::new();
        let mut insert = |id, kind| {
            let mut class = crate::world::UnitClass::new();
            class.fields.domains = Domains::SEA;
            class.fields.inner_collision_sphere = 1.0;
            class.fields.unit_type = kind;
            world.unit_classes_mut().insert(id, class);
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.unit_class = Some(id);
            unit.complex.collision_radius = 42.0;
            let (key, handle) = world.units_mut().insert(unit, false);
            world.units_mut().get_mut(key).unwrap().unit.complex_unit = Some(key);
            (key, handle)
        };
        let (_, selected) = insert(crate::ids::ClassId::new(1), ClassId::new(71));
        let (other, head) = insert(crate::ids::ClassId::new(2), ClassId::new(72));
        let (same, _) = insert(crate::ids::ClassId::new(3), ClassId::new(71));
        world.units_mut().get_mut(other).unwrap().rts.next = Some(same);
        let mut player = Box::new(crate::world::Player::new());
        player.objects.first_unit = Some(head);
        let mut header = FakeWorld::default();
        header.rts.num_players = 2;
        header.rts.players[1] = Some(world.name_player(&mut player));
        world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        change_sphere(&mut world, selected, 9, true);
        assert_eq!(world.units().get(same).unwrap().complex.collision_radius, 1.05);
        assert_eq!(world.units().get(other).unwrap().complex.collision_radius, 42.0);
    }

    #[test]
    fn outer_sphere_changes_refresh_the_inner_radius_and_leave_other_units_alone() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut class = crate::world::unit_class::UnitClass::new();
        class.fields.inner_collision_sphere = 1.0;
        class.fields.outer_collision_sphere = 2.0;
        class.fields.domains = Domains::NONE;
        class.fields.unit_type = ClassId::new(71);
        world.unit_classes_mut().insert(id, class);
        let mut insert = || {
            let mut unit = Box::new(crate::world::Unit::new(true));
            unit.unit.unit_class = Some(id);
            unit.complex.collision_radius = 42.0;
            world.units_mut().insert(unit, false).1
        };
        let selected = insert();
        let other = insert();
        change_sphere(&mut world, selected, 10, false);
        assert_eq!(world.class(id).unwrap().fields.outer_collision_sphere, 1.95);
        assert_eq!(world.units().get_by_handle(selected).unwrap().complex.collision_radius, 1.0);
        change_sphere(&mut world, selected, 9, true);
        assert_eq!(world.units().get_by_handle(selected).unwrap().complex.collision_radius, 1.05);
        assert_eq!(world.units().get_by_handle(other).unwrap().complex.collision_radius, 42.0);
        use super::super::{DisbandSource, Simulation, View};
        world.class_mut(id).unwrap().fields.can_disband = false;
        assert_eq!(View(&world).disband_source(None, Some(selected)), None);
        world.class_mut(id).unwrap().fields.can_disband = true;
        assert_eq!(
            View(&world).disband_source(None, Some(selected)),
            Some(DisbandSource { technology: None, class: Some(crate::ids::ClassId::new(71)) })
        );
    }
}
