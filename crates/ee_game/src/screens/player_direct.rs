//! The interface's player calls Rust answers itself (player/tech lane, round 5): the calls of
//! [`Cpp`](crate::screens::game_cpp::Cpp) marked `= player_direct::name` in game_cpp.rs. Each was a one-statement C++
//! shim (EEUIFMGMainGroup.cpp, EEUserInterface.cpp, EECivilizationBuilder.cpp) reading or writing a plain member of
//! a player, whose records are Rust's (ee_sim world player_fields.rs): read and written here in place.

use super::civ_file_calls::CivFileContext;
use ee_sim::units::player_civ::EeGameCivFields;

impl CivFileContext {
    /// The host applies the file to a live player. Only borrow the civilization
    /// for one operation, releasing it before calls that can re-enter game code.
    fn civilization(&mut self) -> &mut EeGameCivFields {
        assert_ne!(self.player, 0, "civilization file requires a player");
        let civ = ee_sim::units::player_objects::civilization_of(self.player as u64);
        // SAFETY: the application owns the player's civilization for this host
        // operation. The borrow cannot outlive the exclusive context borrow.
        unsafe { &mut *civ }
    }
}

pub(crate) fn civf_civ_set_name(ctx: &mut CivFileContext) {
    let name = crate::gamecpp::wstr::bytes(ctx.name.0);
    let civ = ctx.civilization();
    civ.mName.assign_bytes(&name);
    civ.mUnchanged = false;
}

pub(crate) fn civf_civ_clear(ctx: &mut CivFileContext) {
    ctx.civilization().mPurchasedUpgrades.clear();
}

pub(crate) fn civf_civ_points_to_max(ctx: &mut CivFileContext) {
    let civ = ctx.civilization();
    civ.mAvailablePoints = civ.mMaxPoints;
}

pub(crate) fn civf_civ_set_points_and_max(ctx: &mut CivFileContext, points: u64) {
    let civ = ctx.civilization();
    civ.mMaxPoints = points as u32;
    civ.mAvailablePoints = points as u32;
}

pub(crate) fn civf_civ_set_points(ctx: &mut CivFileContext) {
    ctx.civilization().mAvailablePoints = 0;
}

pub(crate) fn civf_civ_max_points(ctx: &mut CivFileContext) -> u64 {
    u64::from(ctx.civilization().mMaxPoints)
}

/// CanAfford always writes the cost, even for a free buy that exceeds the budget.
pub(crate) fn civf_civ_cost(ctx: &mut CivFileContext, upgrade: u32) -> u32 {
    let mut cost = 0;
    let civ = core::ptr::from_mut(ctx.civilization());
    crate::civilization::ee_gamecpp_civ_can_afford(civ.cast(), upgrade, &mut cost);
    cost
}

pub(crate) fn civf_civ_buy(ctx: &mut CivFileContext, upgrade: u32) {
    let player = ctx.player as u64;
    let civ = core::ptr::from_mut(ctx.civilization());
    // SAFETY: the same live player's distinct RTS record. Copy the ID before buying.
    let id = unsafe { (*ee_sim::world::player_fields::rts_of(player)).mPlayerID };
    crate::civilization::ee_gamecpp_civ_buy(civ.cast(), upgrade, id as i32, true);
}

/// `static_cast<EEUnit*>(rec->mPicked)->mPlayer->mEnemies[gWorld.GetCurrentPlayer()->mPlayerID] != 0` (`rec` the
/// main game form's call record, EEUIFMainGame.cpp).
pub(crate) fn picked_owner_hostile(rec: usize) -> bool {
    // SAFETY: the host's live call record
    let (picked, _) = unsafe { crate::screens::hud_direct::picked_and_first(rec as *const _) };
    // Resolve both players using the same world read held by the UI host.
    let token = crate::gamecpp::records::world_read();
    let me = ee_sim::world::WorldView::global(&token)
        .and_then(|world| world.current_player())
        .map_or(0, |player| player.id() as usize);
    crate::gamecpp::records::arena_unit_view(&token, picked)
        .and_then(|unit| unit.player())
        .is_some_and(|owner| owner.enemy(me) != 0)
}
