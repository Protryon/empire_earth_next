//! A player's civilization and the wonder victory (game core lane, round 10, lane D; was EECivilization.cpp's and
//! EEVCWonder.cpp's bodies): the civilization's defaults, its
//! purchases and the order a loaded civilization's upgrades apply in (ee_sim tech civilization.rs's), and the team's
//! wonder count and countdown. Each C++ call or member is a one-statement case of EECivilization.cpp's
//! `EECore10OpD5` or EEVCWonder.cpp's `EECore10OpD6` ([`crate::gamecpp::EeGameCpp`]'s `Dv`, `Dw` ops). Its own
//! module since the player/tech lane's round 1: ee/EECivilization.h, which every includer of ee/EEPlayer.h reads,
//! includes its small header (rust/game/civilization.h), not gamecpp.h.
//!
//! Simulation and save code (RUST_PLAN 2.1): the reads and writes are the C++'s overloads in its order; the points
//! are `unsigned long` and wrap as the C++'s did; the countdown is the C++'s unsigned arithmetic.
#![allow(clippy::not_unsafe_ptr_arg_deref, clippy::missing_safety_doc)]

use ee_sim::tech::civ_session::{Replay, ReplayKind};
use ee_sim::tech::civilization::UpgradeBudget;

use crate::gamecpp::persistent::Pf;

/// `kErrorOK`; Reapply's and ApplyDeferred's failure.
const OK: i64 = 0;
const CIV_FAILED: i32 = 0xd;

pub use ee_sim::units::player_civ::EeGameCivFields;

pub(crate) mod profile;
use profile::Change;

/// The simulation runs the effect sequence. Only premade civilization
/// file capture needs the game and can interrupt the replay.
fn replay(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64, kind: ReplayKind) -> bool {
    use std::ops::ControlFlow::{Break, Continue};
    let mut replay = Replay::new(kind, player);
    loop {
        match replay.advance(owner) {
            Break(success) => return success,
            #[cfg(not(test))]
            Continue(files) => crate::screens::civ_capture::manager(&mut crate::screens::game_cpp::Ffi, &files),
            #[cfg(test)]
            Continue(_) => {}
        }
    }
}

/// `EECivilization()`: unnamed, no points or upgrades, unchanged.
pub fn ee_gamecpp_civ_init(f: &mut EeGameCivFields) {
    if f.mName.is_null() {
        f.mName = ee_sim::wide_text::WideText::new();
    }
    f.mName.assign_str("");
    f.mAvailablePoints = 0;
    f.mMaxPoints = 0;
    f.mNoPointsAdded = true;
    f.mUnchanged = true;
    f.mDeferredUpgrades.clear();
}

/// `AddPoints`: to both the available and the maximum points.
pub fn ee_gamecpp_civ_add_points(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64, amount: i32) {
    Change::AddPoints(amount as u32).apply(owner, player);
}

/// `gGameOptions.mAllowCustomCivs` (the lobby's options: off, every upgrade is affordable).
pub(crate) fn allow_custom() -> bool {
    crate::gamecpp::global_objects::with_lobby_options(|options| options.fields_mut().mAllowCustomCivs)
}

/// Read the buyer and the rules from the same session. During editor setup
/// there may be a staged buyer before the game publishes its world records.
fn current_budget(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64) -> Option<(UpgradeBudget, bool)> {
    if player == 0 {
        return None;
    }
    let (budget, published) = ee_sim::tech::store::with_in(owner, |_, world| {
        let budget = UpgradeBudget::snapshot_in(world, player)?;
        let published =
            ee_sim::world::WorldView::from_world(world).map(|view| view.lobby_options().get().mAllowCustomCivs);
        Some((budget, published))
    })?;
    Some((budget, published.unwrap_or_else(allow_custom)))
}

pub fn ee_gamecpp_civ_can_afford_all(
    owner: &dyn ee_sim::world::game_hooks::GameWorld,
    player: u64,
    items: &[u32],
) -> bool {
    let Some((budget, allow)) = current_budget(owner, player) else { return false };
    budget.affords_all(items, allow)
}

#[cfg(not(test))]
pub(crate) fn refresh_purchased(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64) {
    replay(owner, player, ReplayKind::Refresh);
}

pub fn ee_gamecpp_civ_apply_level21(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64) {
    replay(owner, player, ReplayKind::Level21);
}

pub(crate) fn reapply_purchased(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64) {
    replay(owner, player, ReplayKind::Reapply);
}

pub fn ee_gamecpp_civ_apply_deferred(owner: &dyn ee_sim::world::game_hooks::GameWorld, player: u64) -> i32 {
    if replay(owner, player, ReplayKind::Deferred) {
        0
    } else {
        CIV_FAILED
    }
}

// ---- the wonder victory of the world's team `team` (were EEVCWonder's and EEVictoryCondition's, each team's
// condition object: its state was the team; the teams are ee_sim app teams_ffi.rs's)

/// Ordered HUD rows. Team eligibility and countdown arithmetic are shared
/// with the simulation's result phase.
#[cfg(not(test))]
pub(crate) fn wonder_countdowns(owner: &crate::sim_world::WorldCell) -> Vec<(i64, u32)> {
    let needed = crate::gamecpp::records::g_fields().mNumberOfWondersToWin;
    if needed == 0 {
        return Vec::new();
    }
    let time_ms = crate::gamecpp::records::g_physics_saved().mGameTime as u32;
    owner.inspect(std::panic::Location::caller(), |world| {
        ee_sim::units::game_over::wonder_countdowns(world, needed, time_ms)
            .into_iter()
            .filter_map(|(_, slot, seconds)| {
                let player = crate::gamecpp::records::g_player(slot as usize);
                (player != 0).then_some((player as i64, seconds))
            })
            .collect()
    })
}

/// `EEVCWonder::Load`: the wonder list of saves before 0.225, read and dropped; the first read error.
pub fn wonder_load(major: u32, minor: u32, f: Pf) -> i64 {
    let mut r = OK;
    if major == 0 && minor < 0xe1 {
        let mut count: u32 = 0;
        r = f.read_ulong(&mut count);
        for _ in 0..count {
            if r == OK {
                let mut old: u32 = 0;
                r = f.read_ulong(&mut old);
            }
        }
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn staged_player_prices_use_the_captured_tables_and_reject_stale_purchases() {
        let cell = crate::sim_world::WorldCell::isolated();
        let owner: &dyn ee_sim::world::game_hooks::GameWorld = &cell;
        let mut staged = Box::new(ee_sim::world::player::Player::default());
        staged.civilization.mAvailablePoints = 50;
        staged.civilization.mUnchanged = true;
        let player = owner.update(|world| world.register_unplaced_player(staged));
        let budget = owner.inspect(|world| UpgradeBudget::snapshot_in(world, player)).unwrap();
        // A second World lookup while the player is borrowed would panic.
        owner.inspect(|world| {
            world.player_by_handle(player).unwrap();
            assert_eq!(budget.quote(1, true), (true, 0));
            assert!(budget.affords_all(&[1, 2], true));
        });
        owner.update(|world| {
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            assert!(budget.commit(civ, 1, 0));
        });
        assert!(replay(owner, player, ReplayKind::Refresh));
        owner.update(|world| {
            let civ = &mut world.player_by_handle_mut(player).unwrap().civilization;
            assert_eq!(civ.mPurchasedUpgrades.as_slice(), &[1]);
            assert!(!civ.mUnchanged);
            assert!(!budget.commit(civ, 2, 7), "stale purchase list");
            assert_eq!(civ.mAvailablePoints, 50);
        });
        let budget = owner.inspect(|world| UpgradeBudget::snapshot_in(world, player)).unwrap();
        let mut player = owner.update(|world| world.take_player_by_addr(player as usize)).unwrap();
        player.civilization.mAvailablePoints = 49;
        assert!(!budget.commit(&mut player.civilization, 2, 7), "stale balance");
        assert_eq!(player.civilization.mPurchasedUpgrades.as_slice(), &[1]);
    }

    #[test]
    fn player_and_editor_start_with_an_allocated_empty_civilization() {
        let mut civ = EeGameCivFields::default();
        civ.mDeferredUpgrades.push(12);
        civ.mAvailablePoints = 50;
        ee_gamecpp_civ_init(&mut civ);
        assert!(!civ.mName.is_null());
        assert!(civ.mName.bytes().is_empty());
        assert!(civ.mDeferredUpgrades.as_slice().is_empty());
        assert_eq!((civ.mMaxPoints, civ.mAvailablePoints), (0, 0));
        assert!(civ.mNoPointsAdded && civ.mUnchanged);
    }
}
