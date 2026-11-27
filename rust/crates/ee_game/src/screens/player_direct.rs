//! The interface's player calls Rust answers itself (player/tech lane, round 5): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= player_direct::name` in game_cpp.rs. Each was a one-statement C++
//! shim (EEUIFMGMainGroup.cpp, EEUserInterface.cpp, EECivilizationBuilder.cpp) reading or writing a plain member of
//! a player, whose records are Rust's (ee_sim world player_fields.rs): read and written here in place.

use ee_sim::world::player_fields::{fields_of, rts_of, saved_of};

/// `gWorld.GetCurrentPlayer()` (0: none).
fn current_player() -> u64 {
    // SAFETY: the interface's calls come from the game's thread inside a C++ host, which holds the world
    let t = unsafe { ee_sim::world::WorldRead::begin() };
    ee_sim::world::WorldView::global(&t).and_then(|w| w.current_player()).map_or(0, |p| p.handle())
}

/// `player->mObserverMode`.
pub(crate) fn mg_player_observer(player: usize) -> bool {
    // SAFETY: the main group's live player (the C++ shim dereferenced it)
    unsafe { (*rts_of(player as u64)).mObserverMode }
}

/// `player->mJITManufacturing`.
pub(crate) fn mg_player_jit_on(player: usize) -> bool {
    // SAFETY: as above
    unsafe { (*fields_of(player as u64)).mJITManufacturing }
}

/// `gWorld.mPlayers[gWorld.mCurrentPlayer]->mCivilizationChosen = true`.
pub(crate) fn player_civilization_chosen() {
    let p = saved_of(current_player());
    // SAFETY: the world's live current player (the C++ shim dereferenced it)
    unsafe { (*p).mCivilizationChosen = true };
}

/// `gWorld.mPlayers[gWorld.mCurrentPlayer]->mCivilizationLocked = true`.
pub(crate) fn player_civilization_locked() {
    let p = saved_of(current_player());
    // SAFETY: as above
    unsafe { (*p).mCivilizationLocked = true };
}

/// `ctx->mPlayer->mCivUpgradesPurchased` (`ctx` the `EECivFileContext*`: its file pointer, then its player pointer,
/// EECivilizationBuilder.cpp).
pub(crate) fn civf_purchased(ctx: usize) -> bool {
    // SAFETY: the civilization file host's live context, its second word the player pointer
    let player = unsafe { *(ctx as *const usize).add(1) };
    // SAFETY: the context's live player
    unsafe { (*saved_of(player as u64)).mCivUpgradesPurchased }
}
