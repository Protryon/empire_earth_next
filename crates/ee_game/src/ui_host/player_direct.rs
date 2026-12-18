//! The interface's player calls Rust answers itself (player/tech lane, round 5): the calls of
//! [`Cpp`](crate::ui_host::game_cpp::Cpp) marked `= player_direct::name` in game_cpp.rs. Each was a one-statement C++
//! shim (EEUIFMGMainGroup.cpp, EEUserInterface.cpp, EECivilizationBuilder.cpp) reading or writing a plain member of
//! a player, whose records are Rust's (ee_sim world player_fields.rs): read and written here in place.

/// `static_cast<EEUnit*>(rec->mPicked)->mPlayer->mEnemies[gWorld.GetCurrentPlayer()->mPlayerID] != 0` (`rec` the
/// main game form's call record, EEUIFMainGame.cpp).
pub(crate) fn picked_owner_hostile(rec: &crate::hud::hud_direct::FormCallHead, sim_world: &ee_sim::World) -> bool {
    let Some(id) = rec.o.mPicked else { return false };
    crate::hud::hud_views::unit_owner(
        crate::gamecpp::records::UnitKey::Id(id),
        |world, _, owner| {
            let me = ee_sim::world::WorldView::from_world(world)
                .and_then(|view| view.current_player())
                .map_or(0, |player| player.id() as usize);
            Some(owner.enemy(me) != 0)
        },
        sim_world,
    )
    .unwrap_or(false)
}
