//! The power that gives a player units for nothing.

use super::*;

/// The draw observer, production and audio may all reenter. Only carry the
/// attempted producer's handle between callbacks, never a borrowed class.
pub(super) enum FreeUnitPower {
    Tick,
    Search(NextProducer),
    Drawn(NextProducer, f32),
    Created,
    Extend,
}

pub(super) enum FreeUnitAction {
    Produce(NextProducer, super::super::player_upgrades::Production),
    Announce(std::sync::Arc<super::super::audio::Sounds>),
}

impl FreeUnitPower {
    pub(super) fn advance(
        mut self,
        world: &mut crate::World,
        player: PlayerHandle,
    ) -> Option<std::ops::ControlFlow<FreeUnitAction, NextProducer>> {
        use super::super::player::{CurrentPlayer, PlayerQuery, PlayerSounds};
        use std::ops::ControlFlow::{Break, Continue};
        loop {
            self = match self {
                Self::Tick => {
                    if !super::super::player_civ::has_power_in(world, player, known::civ_power::SLAVERY) {
                        return None;
                    }
                    let saved = &mut world.player_by_handle_mut(player).expect("free unit owner").saved;
                    saved.free_unit_counter = saved.free_unit_counter.wrapping_add(1);
                    if saved.free_unit_counter < saved.free_unit_interval {
                        return None;
                    }
                    Self::Search(NextProducer { previous: None, producer: known::unit::B_CAPITOL })
                }
                Self::Search(mut cursor) => {
                    if let Some(unit) = cursor.read(world, Some(player)) {
                        cursor.previous = Some(unit);
                        return Some(Continue(cursor));
                    }
                    if cursor.producer == known::unit::B_TOWN_CENTER {
                        return None;
                    }
                    Self::Search(NextProducer { previous: None, producer: known::unit::B_TOWN_CENTER })
                }
                Self::Drawn(cursor, draw) => {
                    let made = if draw >= 0.5 { known::unit::CITIZEN } else { known::unit::FEMALE_CITIZEN };
                    let source = super::super::unit_queries::UnitQueries { unit: cursor.previous, class: None };
                    if let Some(order) = source.resolve(world).production(made.index()) {
                        return Some(Break(FreeUnitAction::Produce(cursor, order)));
                    }
                    Self::Search(cursor)
                }
                Self::Created => {
                    world.player_by_handle_mut(player).expect("free unit owner").saved.free_unit_counter = 0;
                    if CurrentPlayer.read(world, Some(player)) == Some(player) {
                        return Some(Break(FreeUnitAction::Announce(PlayerSounds.read(world, Some(player)))));
                    }
                    Self::Extend
                }
                Self::Extend => {
                    let saved = &mut world.player_by_handle_mut(player).expect("free unit owner").saved;
                    saved.free_unit_interval = saved.free_unit_interval.wrapping_add(1);
                    return None;
                }
            }
        }
    }
}

#[cfg(not(test))]
pub(in crate::units) fn update_free_unit_power(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    let mut phase = FreeUnitPower::Tick;
    use std::ops::ControlFlow::{Break, Continue};
    while let Some(action) = super::super::player::PlayerEdit::run(
        owner,
        player,
        |edit| {
            let mut current = phase;
            loop {
                let cursor = match current.advance(edit.world, edit.player)? {
                    Break(action) => return Some(Break(action)),
                    Continue(cursor) => cursor,
                };
                match edit.world.try_gameplay_draw() {
                    Ok(draw) => current = FreeUnitPower::Drawn(cursor, draw),
                    Err(wait) => return Some(Continue((cursor, wait))),
                }
            }
        },
        sim_world,
    ) {
        phase = match action {
            Continue((cursor, wait)) => {
                let Some(draw) = wait.finish(owner, sim_world) else { return };
                FreeUnitPower::Drawn(cursor, draw)
            }
            Break(FreeUnitAction::Produce(cursor, order)) => {
                if super::super::uc_produce::produce_unit(
                    &mut super::super::uc_body::game::Game::for_owner(owner),
                    Some(order.producer_class),
                    order.producer,
                    order.product_class,
                    false,
                    sim_world,
                ) {
                    FreeUnitPower::Created
                } else {
                    FreeUnitPower::Search(cursor)
                }
            }
            Break(FreeUnitAction::Announce(sounds)) => {
                if let Some(sound) = sounds.handle(crate::game_ids::EESoundID::kSoundSlavery as u32) {
                    sounds.play(owner, sound, super::super::audio::Playback::Once([1., 0., 1.]), sim_world);
                }
                FreeUnitPower::Extend
            }
        };
    }
}
