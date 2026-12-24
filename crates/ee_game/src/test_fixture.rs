//! What the integration tests and the live drivers do to a game without its UI (TEST ONLY).

use crate::gamecpp as gc;
use ee_sim::ids::{PlayerHandle, UnitHandle};

/// Seat a test's players, the first in slot 0, as the start of a game does.
#[cfg(not(test))]
pub fn seat_players(
    owner: &crate::sim_world::WorldCell,
    players: impl IntoIterator<Item = Box<ee_sim::world::Player>>,
    sim_world: &mut ee_sim::World,
) {
    use crate::rts::world::ffi::{set_num_players_direct, set_player_direct};
    use ee_sim::units::player_body::TreeBinding;
    let mut count = 0;
    for (slot, player) in players.into_iter().enumerate() {
        let player = sim_world.register_unplaced_player(player);
        set_player_direct(owner, slot, Some(player), TreeBinding::Keep, sim_world);
        count += 1;
    }
    set_num_players_direct(owner, count, sim_world);
}

/// Where a test's right click goes.
#[cfg(not(test))]
#[derive(Clone, Copy, Debug)]
pub enum OrderAt {
    /// The map, with this unit under the pointer.
    Map(Option<UnitHandle>),
    MiniMap,
}

/// The order in the message a right click at a map point gives the simulation, read as the simulation reads it.
/// Everything between the click and the message is the game's own.
#[cfg(not(test))]
pub fn right_click(
    owner: &'static crate::sim_world::WorldCell,
    to: OrderAt,
    point: ee_base::math::types::Ge2DPoint,
    modifiers: u32,
    sim_world: &mut ee_sim::World,
) -> Option<ee_sim::netmsg::bodies::Order> {
    use crate::commands::game_actions::{ActionKind, Click, Ga};
    use crate::commands::game_actions_ffi::{CommandContext, GivenOrder};
    use ee_sim::netmsg::bodies::{decode_order, Record};
    let mut given = GivenOrder { tile: [point.x as i32, point.y as i32], ..Default::default() };
    if let OrderAt::Map(unit) = to {
        given.under_pointer = unit;
    }
    let mut host = CommandContext::with_given(owner, &mut given);
    match to {
        OrderAt::Map(_) => {
            let mut action = gc::game_actions_cpp_host::GameAction::new(ActionKind::MouseClick);
            let click = Click { at: [point.x, point.y], moves: true, modifiers, ..Default::default() };
            Ga::new(&mut action, &mut host).click_execute(click, sim_world);
        }
        OrderAt::MiniMap => {
            let order = crate::commands::queue::MinimapAction::Order { point, modifiers };
            Ga::hud_minimap(&mut host, order, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0], sim_world);
        }
    }
    assert!(given.messages.len() <= 1, "one click, one order");
    let message = given.messages.pop()?;
    let kind = crate::lle::nemsg::message_type(&message).game()?;
    let mut fields = gc::mrecord::fixed_fields(&message);
    let order = decode_order(&Record::new(kind, &mut fields), kind);
    Some(order.expect("a right click gives an order to units"))
}

pub(super) fn ally(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: PlayerHandle,
    other: PlayerHandle,
    sim_world: &mut ee_sim::World,
) {
    let Some(refs) = ee_sim::units::player::refs_of(owner, Some(player)) else { return };
    let has_map = sim_world.rts_record.map.is_some();
    ee_sim::units::player_diplomacy::set_stance(
        owner,
        &refs,
        other,
        0,
        has_map,
        gc::minimap::minimap_redraw,
        sim_world,
    );
}
pub(super) fn class_step(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    class: ee_sim::ids::UnitClassHandle,
    unit: UnitHandle,
    sim_world: &mut ee_sim::World,
) {
    let kind = gc::records::with_class(class, |rec| rec.links.physics_model, sim_world);
    if let Some((kind, unit)) = kind.zip(sim_world.units().id_of_handle(unit)) {
        ee_sim::units::pm::missile_step0(owner, kind, unit, sim_world);
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn constants_match_cpp_headers() {
        assert_eq!(ee_sim::unit_ids::EEUnitActionID::kActionGetNextPatrolPoint as u32, 8020);
    }

    #[test]
    fn scripted_placements_share_the_live_tools_of_their_own_tab() {
        use crate::input::mouse_modes::UnitTools;
        let active = UnitTools::new();
        assert!(active.wall.get(|w| w.editor) && active.gate.get(|g| g.editor));
        let call = active.clone();
        active.wall.set(|w| w.start.x = 17.5);
        call.gate.set(|g| g.direction = 3);
        assert_eq!(active.gate.snapshot().direction, 3);
        assert!(call.wall.is(&active.wall) && call.gate.is(&active.gate));
        // the tab is replaced while the call goes on
        drop(active);
        let next = UnitTools::new();
        assert_eq!(call.wall.snapshot().start.x, 17.5);
        assert!(!call.wall.is(&next.wall) && !call.gate.is(&next.gate));
        assert_eq!(next.wall.snapshot().start.x, -99.0);
    }
}
