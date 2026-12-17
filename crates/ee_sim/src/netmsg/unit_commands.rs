//! Unit commands are executed synchronously between selection reads. Creation,
//! placement, effects and death may re-enter simulation, so each sees fresh state.
#[cfg(not(test))]
use super::Replacement;
use super::{DeleteRefund, UnitCommand, MOVEMENT_SEA};
#[cfg(not(test))]
use crate::units::{cu_body::game::Game, cu_cargo, cu_life, cu_small, cu_world, goals, unit_calls};
#[cfg(not(test))]
use crate::world::game_hooks::GameWorld;

impl UnitCommand {
    /// Selection can change on death. Pay a quoted refund first, while the
    /// building and its technology are still available.
    pub(in crate::netmsg) fn deletion(quote: Option<DeleteRefund>) -> impl Iterator<Item = Self> {
        quote.map(Self::Refund).into_iter().chain([Self::Kill])
    }

    #[cfg(not(test))]
    pub(in crate::netmsg) fn apply(self, owner: &dyn GameWorld, unit: u64) {
        let mut game = Game::for_owner(owner);
        match self {
            Self::Refund(DeleteRefund { player, node, factor }) => {
                if let Some(refs) = crate::units::player::refs_of(owner, player) {
                    refs.economy(|e| e.refund(owner, node.to_raw(), 0x20, factor));
                }
            }
            Self::Kill => unit_calls::game::kill_for(owner, unit, true, false, false),
            Self::Disband { player, fraction } => {
                let (technology, kind) = owner.inspect(|world| refund_source(world, player, unit));
                if let Some(refs) = crate::units::player::refs_of(owner, player) {
                    refs.economy(|economy| economy.refund(owner, technology, kind, fraction));
                }
                const DISBAND_EMITTER: u32 = 0xbc;
                let effect = owner.inspect(|world| world.shared.graphic_effects.get(DISBAND_EMITTER));
                crate::units::host_fwd::emit_unit_effect(owner, unit, effect as u64, true);
                unit_calls::game::kill_for(owner, unit, false, false, false);
            }
            Self::Halt => {
                cu_life::clear_goals(&mut game, unit, 0);
                crate::units::cu_body::start_action(
                    &mut game,
                    unit,
                    crate::unit_ids::EEUnitActionID::kActionIdle as i64,
                );
                crate::units::uck_kinds::game::current_action(owner, unit, false);
            }
            Self::GoFanatic => cu_world::go_fanatic(&mut game, unit),
            Self::Jit => {
                cu_cargo::toggle_jit(&mut game, unit);
                cu_cargo::update_jit(&mut game, unit);
            }
            Self::JitToggle => cu_cargo::toggle_jit(&mut game, unit),
            Self::RemoveResearch { technology } => {
                cu_cargo::remove_research(&mut game, unit, i64::from(technology as i32), 0)
            }
            Self::HomeBase { base } => cu_world::set_home_base(&mut game, unit, base),
            Self::Land => owner.update(|world| {
                world.units_mut().get_by_handle_mut(unit).expect("landing aircraft").complex.mFlightTime = 0;
            }),
            Self::Scramble { x, y } => {
                use goals::{unit_queue_goal_in, QueueEntry, TimerUpdate};
                let goal = crate::units::goal_calls::goal_new_location_in(
                    owner,
                    false,
                    crate::units::location::EeUnitsLocationGoal {
                        location: [x as i32 as f32, y as i32 as f32, 0.0],
                        ..Default::default()
                    },
                );
                cu_small::clear_all_goal_queues(&mut game, unit);
                unit_queue_goal_in(owner, unit, QueueEntry { goal, index: 0 });
                let copy = crate::units::goal_obj::clone_goal_in(owner, goal);
                unit_queue_goal_in(owner, unit, QueueEntry { goal: copy, index: 1 });
                assert!(goals::change_timer_in(owner, unit, 1, TimerUpdate::Extend { delay: 1000 }), "live goal queue");
            }
            Self::Pack { class, player_id } | Self::Unpack { class, player_id, .. } => {
                let request = Replacement { unit, class, player: i64::from(player_id as u32) };
                let new = crate::units::uu_body::game::replace_for_owner(owner, request);
                if let Self::Unpack { owner: player, .. } = self {
                    let (class, tile) = owner.inspect(|world| {
                        let old = world.units().get_by_handle(unit).expect("source retained during replacement");
                        (crate::units::rec::unit_class_handle_in(world, new), [old.rts.mTileX, old.rts.mTileY])
                    });
                    crate::units::uu_ffi::step_aside_in(owner, new, class, player, tile, true);
                }
                owner.update(|world| {
                    world.units_mut().get_by_handle_mut(new).expect("replacement unit").complex.mIsPacked =
                        matches!(self, Self::Pack { .. });
                });
            }
            Self::Sphere { mode, grow } => owner.update(|world| change_sphere(world, unit, mode, grow)),
        }
    }
}

fn refund_source(world: &crate::World, player: u64, unit: u64) -> (u64, i32) {
    use crate::units::player::PlayerQuery;
    let class = world.units().get_by_handle(unit).and_then(|u| world.class(u.unit.mUnitClass?)).expect("disband class");
    let technology = crate::tech::nodes::PlayerTechnology(class.fields.mTechnology).read(world, player);
    (technology.map_or(0, |node| node.to_raw()), class.fields.mUnitType as i32)
}

fn change_sphere(world: &mut crate::World, unit: u64, mode: i32, grow: bool) {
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
    let Some(roster) = crate::world::WorldView::from_world(world) else { return };
    let mut related = Vec::new();
    for i in 1..roster.num_players() {
        let Some(player) = roster.player(i as usize) else { continue };
        let Some(owner) = world.player_by_handle(player.handle()) else { continue };
        let mut handle = owner.objects.mFirstUnit.raw() as u64;
        while let Some(other) = world.units().get_by_handle(handle) {
            if other.unit.mUnitClass.and_then(|c| world.class(c)).is_some_and(|c| c.fields.mUnitType == kind) {
                related.extend(other.unit.mComplexUnit);
            }
            handle = world.units().handle_of_opt(other.rts.mNext);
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
        header.rts.mPlayers[1] = std::ptr::with_exposed_provenance_mut(player.as_handle() as usize);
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
        assert_eq!(refund_source(&world, 0, selected), (0, 71));
    }
}
