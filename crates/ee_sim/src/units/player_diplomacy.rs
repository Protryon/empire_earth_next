//! The player's diplomacy and shared sight (`EEPlayer`, EEPlayer.cpp; the player lane, round 2): the C++ bodies in
//! their order over the player's host ([`PlayerHost`], the C++ `EEPlayerHost`'s operations 71 on):
//!
//! - `SetDiplomaticStance`: an alliance formed (both players' units and events out of sight, the allies' lists,
//!   the stance, back in sight; the wonder timers restarted; the enemy sight power's sharing ended) or broken (the
//!   mirror, the selection of the other's unit dropped), the local terrain's visibility, the store's diplomacy
//!   table, the world's share bonus and the mini-map;
//! - `AddSightSharer`, `RemoveSightSharer` (the land buildings' sight around the change), `SetSharedLOS`.
//!
//! Players are host arguments by address, 0 for this player. The stances are the records' (`mEnemies`), read
//! fresh at each test (a stance toward itself aliases as the original's reference did).

#![allow(clippy::unnecessary_cast)]

use std::ffi::c_void;

use crate::app::teams_ffi::TeamChange;
use crate::units::player::{with_ref, EeUnitsPlayerRefs, Player, PlayerHost};

/// `mWonders`' count of power `i[0]` (the Rust list: player_units.rs)
const POWER_ENEMY_SIGHT: i64 = 5;

/// A player as the stance sees it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct View {
    id: usize,
    save_vis: bool,
    stance: u32,
}

/// Sight changes can issue unit actions, so each link is read only after the
/// previous action finishes. Ally lists and the stance are updated separately.
pub trait Diplomacy {
    fn view(&self, player: i64, toward: usize) -> View;
    fn ally(&mut self, player: i64, other: i64, add: bool);
    fn events(&mut self, player: i64, show: bool);
    fn sight(&mut self, player: i64, on: bool, land_only: bool);
    fn set_sharer(&mut self, other: i64, add: bool);
    fn reset_wonders(&mut self, other: i64);
    fn store_stance(&mut self);
    fn viewing(&self, other: i64) -> bool;
    fn clear_view(&mut self);
    fn refresh_local(&mut self, other: i64);
}

#[cfg(not(test))]
struct Stance {
    player: i64,
    toward: usize,
}
#[cfg(not(test))]
impl super::player::PlayerQuery for Stance {
    type Output = View;
    fn read(self, w: &crate::World, p: u64) -> View {
        let other = if self.player == 0 { p } else { self.player as u64 };
        let Some(o) = w.player_by_handle(other) else { return View::default() };
        View {
            id: o.raw_id() as usize,
            save_vis: o.rts.mSaveVisMap,
            stance: o.saved.mEnemies.get(self.toward).copied().unwrap_or(0),
        }
    }
}

#[cfg(not(test))]
struct ViewedOwner;
#[cfg(not(test))]
impl super::player::PlayerQuery for ViewedOwner {
    type Output = Option<u64>;
    fn read(self, w: &crate::World, p: u64) -> Self::Output {
        let h = w.player_by_handle(p)?.objects.mViewedUnit.raw() as u64;
        let u = super::rec::unit_in(w, h)?;
        Some(w.player_handle(u.rts.mPlayer?))
    }
}

#[cfg(not(test))]
struct SightStep {
    owner: u64,
    previous: u64,
    land_only: bool,
}
#[cfg(not(test))]
impl super::player::PlayerQuery for SightStep {
    type Output = Option<(u64, bool)>;
    fn read(self, w: &crate::World, _: u64) -> Self::Output {
        let next = super::player_units::next_unit_in(w, self.owner, self.previous)? as u64;
        if next == 0 {
            return None;
        }
        let affects = !self.land_only
            || crate::world::UnitView::from_world_handle(w, next)
                .and_then(|u| u.class_in(w))
                .is_some_and(|c| c.land_building());
        Some((next, affects))
    }
}

fn walk_sight(mut step: impl FnMut(u64) -> Option<(u64, bool)>, mut apply: impl FnMut(u64)) {
    let mut previous = 0;
    while let Some((unit, affects)) = step(previous) {
        if affects {
            apply(unit);
        }
        previous = unit;
    }
}

#[cfg(not(test))]
impl Diplomacy for super::player::EeUnitsPlayerRefs {
    fn view(&self, player: i64, toward: usize) -> View {
        self.read(Stance { player, toward })
    }
    fn sight(&mut self, player: i64, on: bool, land_only: bool) {
        let owner = self.resolve(player);
        walk_sight(|previous| self.read(SightStep { owner, previous, land_only }), |unit| set_sight(unit, on));
    }
    fn events(&mut self, player: i64, show: bool) {
        use super::player_events::{player_call, EE_UNITS_EVENTS_HIDE_ALL, EE_UNITS_EVENTS_SHOW_ALL};
        let p = self.resolve(player);
        let what = if show { EE_UNITS_EVENTS_SHOW_ALL } else { EE_UNITS_EVENTS_HIDE_ALL };
        player_call(p, p, what, 0.);
    }
    fn ally(&mut self, player: i64, other: i64, add: bool) {
        use super::player_lists::{player_op, ListOp, EE_UNITS_LISTS_ALLIES};
        let a = self.resolve(player);
        let b = self.resolve(other);
        player_op(a, EE_UNITS_LISTS_ALLIES, if add { ListOp::Add(b) } else { ListOp::Remove(b) });
    }
    fn set_sharer(&mut self, other: i64, add: bool) {
        use super::player_lists::{player_op, ListOp, EE_UNITS_LISTS_SIGHT_SHARERS as SHARERS};
        let me = self.resolve(0);
        let other = self.resolve(other);
        if add {
            player_op(me, SHARERS, ListOp::Add(other));
        } else if player_op(me, SHARERS, ListOp::Has(other)) != 0 {
            player_op(me, SHARERS, ListOp::Remove(other));
        }
    }
    fn reset_wonders(&mut self, other: i64) {
        super::player_rest::reset_wonder_timers(
            &mut super::player_rest::game::Game,
            self.resolve(0),
            self.resolve(other),
        );
    }
    fn store_stance(&mut self) {
        super::us_fill::game::ee_units_store_player_table(self.resolve(0));
    }
    fn viewing(&self, other: i64) -> bool {
        self.read(ViewedOwner) == Some(self.resolve(other))
    }
    fn clear_view(&mut self) {
        super::group_host::selection_call(self.resolve(0), 0, (0, 0), &[], (true, false));
    }
    fn refresh_local(&mut self, other: i64) {
        if let Some(p) = super::cu_view::current_player() {
            if p == self.resolve(0) || p == self.resolve(other) {
                super::player_body::refresh_terrain_visibility(&mut super::group_host::GameGroups, p);
            }
        }
    }
}

#[cfg(not(test))]
pub(super) fn set_sight(unit: u64, on: bool) {
    if on {
        super::unit_calls::shims::sight_on_here(unit as usize);
    } else {
        super::unit_calls::shims::sight_off_here(unit as usize);
    }
}

impl<'a, H: PlayerHost + ?Sized> Player<'a, H> {
    fn stance(&mut self, id: usize) -> u32 {
        self.saved_ref(|s| s.mEnemies.get(id).copied().unwrap_or(0))
    }
    fn set_stance(&mut self, id: usize, stance: u32) {
        self.saved_mut(|s| {
            if let Some(slot) = s.mEnemies.get_mut(id) {
                *slot = stance;
            }
        });
        self.h.diplomacy().store_stance();
    }
    fn enemy_sight_powers(&mut self) -> u32 {
        self.wonders(|w| w.powers.iter().filter(|&&p| p == POWER_ENEMY_SIGHT as _).count() as u32)
    }

    /// Recheck the reciprocal stance after sight and selection notifications.
    fn change_stance(&mut self, ids: [u32; 2], other: i64, stance: u32, map: bool) -> Option<TeamChange> {
        let [a, b] = ids;
        let allied = self.stance(b as usize) == 0;
        self.set_diplomatic_stance(other, stance, map);
        if allied == (stance == 0) || self.h.diplomacy().view(other, a as usize).stance != 0 {
            return None;
        }
        Some(if stance == 0 { TeamChange::Ally(a, b) } else { TeamChange::Break(a, b) })
    }

    /// `EEPlayer::SetDiplomaticStance(other, stance, map)`.
    pub fn set_diplomatic_stance(&mut self, other: i64, stance: u32, map: bool) {
        let me = self.h.diplomacy().view(0, 0);
        let o = self.h.diplomacy().view(other, me.id);
        if self.stance(o.id) == stance {
            return;
        }
        if me.save_vis && o.save_vis {
            if stance == 0 {
                if map {
                    for _ in 0..self.enemy_sight_powers() {
                        self.h.request_sharing(other, false);
                    }
                    if self.h.diplomacy().view(other, me.id).stance == 0 {
                        self.h.diplomacy().reset_wonders(other);
                        self.h.diplomacy().sight(0, false, false);
                        self.h.diplomacy().events(0, false);
                        self.h.diplomacy().sight(other, false, false);
                        self.h.diplomacy().events(other, false);
                        self.h.diplomacy().ally(0, other, true);
                        self.h.diplomacy().ally(other, 0, true);
                        self.set_stance(o.id, 0);
                        self.h.diplomacy().sight(0, true, false);
                        self.h.diplomacy().events(0, true);
                        self.h.diplomacy().sight(other, true, false);
                        self.h.diplomacy().events(other, true);
                    }
                } else {
                    self.h.diplomacy().ally(0, other, true);
                }
            } else if self.stance(o.id) == 0 {
                for _ in 0..self.enemy_sight_powers() {
                    self.h.request_sharing(other, true);
                }
                if self.h.diplomacy().view(other, me.id).stance == 0 {
                    self.h.diplomacy().sight(0, false, false);
                    self.h.diplomacy().sight(other, false, false);
                    self.h.diplomacy().ally(0, other, false);
                    self.h.diplomacy().ally(other, 0, false);
                    self.set_stance(o.id, stance);
                    self.h.diplomacy().sight(0, true, false);
                    self.h.diplomacy().sight(other, true, false);
                    if self.h.diplomacy().viewing(other) {
                        self.h.diplomacy().clear_view();
                    }
                }
            }
        }
        self.h.diplomacy().refresh_local(other);
        self.set_stance(o.id, stance);
        self.h.share_bonus(true);
        self.h.share_bonus(false);
        self.h.redraw_minimap();
    }

    /// `AddSightSharer` (`add`) / `RemoveSightSharer`: player `other` in or out of the sharers, the land
    /// buildings' sight off before and on after.
    pub fn sight_sharer(&mut self, other: i64, add: bool) {
        self.h.diplomacy().sight(0, false, true);
        self.h.diplomacy().set_sharer(other, add);
        self.h.diplomacy().sight(0, true, true);
    }

    /// `SetSharedLOS`: on a change, every unit's sight and the events off, the flag, then on again.
    pub fn set_shared_los(&mut self, flag: bool) {
        if self.saved_ref(|s| s.mSharedLOS) == flag {
            return;
        }
        self.h.diplomacy().sight(0, false, false);
        self.h.diplomacy().events(0, false);
        self.saved_mut(|s| s.mSharedLOS = flag);
        self.h.diplomacy().sight(0, true, false);
        self.h.diplomacy().events(0, true);
    }
}

/// World diplomacy updates teams only after the player's sight and stance changes finish.
pub fn set_world_stance(ids: [u32; 2], players: [u64; 2], stance: u32, map: bool) {
    let refs = crate::units::player::refs_of(players[0]).expect("live player");
    if let Some(change) = with_ref(&refs, |player| player.change_stance(ids, players[1] as i64, stance, map)) {
        crate::app::teams_ffi::change(change);
    }
}

// ---- the C ABI
/// The diplomacy on player `other` (an `EEPlayer*`): `what` 0 `SetDiplomaticStance(other, stance, map)` (`flag`:
/// a map), 1 `AddSightSharer(other)`, 2 `RemoveSightSharer(other)`, 3 `SetSharedLOS(flag)`.
pub fn ee_units_player_diplomacy(refs: &EeUnitsPlayerRefs, what: u32, other: *mut c_void, stance: u32, flag: bool) {
    let other = other as i64;
    with_ref(refs, |p| match what {
        0 => p.set_diplomatic_stance(other, stance, flag),
        1 => p.sight_sharer(other, true),
        2 => p.sight_sharer(other, false),
        _ => p.set_shared_los(flag),
    })
}

#[cfg(test)]
#[path = "player_diplomacy_tests.rs"]
mod tests;
