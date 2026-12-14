//! The player's tick and reset over its saved record: `EEPlayer::UpdatePlayer` (0x56be3f) and the record's part of
//! `EEPlayer::Reset` (0x565813).
//!
//! The player tick validates the selections, then processes the herds and
//! the end of a herd in state 0xb, the air traffic and the events (one operation), the queued improvements' timers
//! (each entry's count down, the instant build's cap, the improvement applied when it runs out, the next one
//! started or the entry erased) and the wonders' healing (the timer in the record, the heal amount from the world
//! table and the epoch, each healed unit's hit points capped at its maximum). The queued improvements are the
//! record's Rust queue (player.rs), walked here in key order; the improvement applied and `AdvanceImprovement` are
//! host calls.
//!
//! [`reset`] sets the record's fields as `Reset` did, in two parts around the events' clear (the trade, refunds and
//! vital buildings were zeroed after it).
//!
//! Determinism: the original's `float` operations in order (the timers less the tick as `float`, the heal product
//! `(epoch / step) * factor * amount` in `float`, truncated as `cvttss2si`), its `long` sums wrapping, no random
//! draw.

#![allow(non_snake_case)]
// `c_ulong` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast)]

use crate::units::player_save::EeUnitsPlayerSaved;
#[cfg(not(test))]
use std::ops::Bound::{Excluded, Unbounded};

/// `kPlayerHealInterval` (ms)
pub const EE_UNITS_PLAYER_HEAL_INTERVAL: f32 = 10000.0;

/// Snapshot only one phase at a time. Events and improvements may change
/// the queue, the active unit list, or the next operation's inputs.
pub trait PlayerTickHost {
    fn viewed_alone(&self, selected: bool) -> bool;
    fn unview(&mut self);
    fn unselect_viewed(&mut self);
    fn validate_groups(&mut self);
    fn herd_count(&self) -> i32;
    fn game_time(&self) -> u32;
    fn herd_due(&self, index: usize, time: u32) -> bool;
    fn update_herd(&mut self, index: usize, time: u32);
    fn herd_ended(&self, index: usize) -> bool;
    fn kill_herd(&mut self, index: usize);
    fn update_air_traffic(&mut self);
    fn tick_events(&mut self);
    fn tick_time(&self) -> f32;
    fn apply_improvement(&mut self, key: u32, improvement: u32);
    fn advance_improvement(&mut self, key: u32) -> bool;
    fn tick_ms(&self) -> i32;
    fn heal_amount(&self) -> i32;
    fn next_unit(&self, previous: u64) -> Option<(u64, bool)>;
    fn hit_points(&self, unit: u64) -> (i32, i32);
    fn set_hit_points(&mut self, unit: u64, value: i32);
    fn heal_timer(&self) -> f32;
    fn set_heal_timer(&mut self, value: f32);
    fn instant_build(&self) -> bool;
    fn heals_units(&self) -> bool;
    fn queued_next(&self, after: Option<u32>) -> Option<(u32, f32)>;
    fn queued_set_timer(&mut self, key: u32, timer: f32) -> Option<u32>;
    fn queued_finish(&mut self, key: u32, pop: bool);
    fn queued_remove(&mut self, key: u32);
}

/// x86's `cvttss2si`: the truncation, the integer indefinite (`i32::MIN`) for NaN and out of range.
fn truncate(value: f32) -> i32 {
    if value.is_nan() || !(-2_147_483_648.0..2_147_483_648.0).contains(&value) {
        i32::MIN
    } else {
        value as i32
    }
}

/// The wonders' heal amount: `amount + (long)((epoch / step) * factor * amount)`.
pub fn heal_amount(amount: i32, epoch: i32, step: i32, factor: f32) -> i32 {
    let product = epoch.wrapping_div(step) as f32 * factor * amount as f32;
    amount.wrapping_add(truncate(product))
}

/// The herds from the last: each one due and active updated at the game time, each one in state 0xb ended.
fn tick_herds<H: PlayerTickHost + ?Sized>(h: &mut H) {
    for herd in (0..h.herd_count()).rev() {
        let herd = herd as usize;
        let time = h.game_time();
        if h.herd_due(herd, time) {
            h.update_herd(herd, time);
        }
        if h.herd_ended(herd) {
            h.kill_herd(herd);
        }
    }
}

/// The queued improvements in key order (the record's Rust queue): a running timer counts down by the tick (capped
/// at 1 with instant build) and when it runs out the list's first improvement is applied (dropped, the timer 0);
/// then an entry whose queue `AdvanceImprovement` finds empty is erased. The walk goes on to the next key after each
/// host call, so the C++ (`ApplyImprovement`, the virtual `AdvanceImprovement`: player.rs) may use the queue.
fn tick_queued<H: PlayerTickHost + ?Sized>(h: &mut H) {
    let mut cursor: Option<u32> = None;
    while let Some((key, timer)) = h.queued_next(cursor) {
        cursor = Some(key);
        if timer != 0.0 {
            let mut timer = timer - h.tick_time();
            if h.instant_build() && timer > 1.0 {
                timer = 1.0;
            }
            let front = h.queued_set_timer(key, timer);
            if timer > 0.0 {
                continue;
            }
            if let Some(front) = front {
                h.apply_improvement(key, front);
            }
            h.queued_finish(key, front.is_some());
        }
        if h.advance_improvement(key) {
            h.queued_remove(key);
        }
    }
}

/// The wonders' healing: when the heal timer runs out, every living unit of a healed type gains the heal amount up
/// to its maximum, and the timer restarts.
fn tick_heal<H: PlayerTickHost + ?Sized>(h: &mut H) {
    let ticks = h.tick_ms().max(0);
    if !h.heals_units() {
        return;
    }
    let mut time = h.heal_timer() - ticks as f32;
    if time <= 0.0 {
        let heal = h.heal_amount();
        let mut previous = 0;
        while let Some((unit, healed)) = h.next_unit(previous) {
            previous = unit;
            if !healed {
                continue;
            }
            let (hit_points, max) = h.hit_points(unit);
            let mut value = hit_points.wrapping_add(heal);
            if value > max {
                value = max;
            }
            if hit_points > 0 {
                h.set_hit_points(unit, value);
            }
        }
        time = EE_UNITS_PLAYER_HEAL_INTERVAL;
    }
    h.set_heal_timer(time);
}

/// `UpdatePlayer` over the host.
pub fn update_player<H: PlayerTickHost + ?Sized>(h: &mut H) {
    if h.viewed_alone(false) {
        h.unview();
    }
    if h.viewed_alone(true) {
        h.unselect_viewed();
    }
    h.validate_groups();
    tick_herds(h);
    h.update_air_traffic();
    h.tick_events();
    tick_queued(h);
    tick_heal(h);
}

/// `Reset`'s fields of the record: part 0 those set before the events' clear (`player_id` makes `mEnemies`: every
/// other player an enemy), part 1 those zeroed after it.
pub fn reset(r: &mut EeUnitsPlayerSaved, player_id: u32, part: u32) {
    if part == 1 {
        r.mResourceTrade = [0; 5];
        r.mInsuranceRefunds = [0; 5];
        r.mNumVitalBuildings = 0;
        return;
    }
    // port (the player lane, round 2; a deliberate change): all seven words, where the original set 2..6 and left 0
    // and 1 (never written) holding the memory the player was made in, which `EEPlayer::GetChecksum` sums
    r.mResourceCaps = [0; 7];
    for (player, enemy) in r.mEnemies.iter_mut().enumerate() {
        *enemy = u32::from(player_id != player as u32);
    }
    r.mHighGroundBonus = 0.0;
    r.mPopulationCount = 0;
    r.mEndOfGameCount = 0;
    r.mPopLimit = 0;
    r.mNumCapitols = 0;
    r.mSharedLOS = true;
    r.mChatType = 1;
    r.mGameResult = 0;
    r.mHealTimer = 0.0;
    r.mDisconnected = false;
    r.mCivilizationLocked = false;
    r.mCivilizationChosen = false;
    r.mCivUpgradesPurchased = false;
    r.mFreeUnitCounter = 0;
    r.mFreeUnitInterval = 1;
    r.mTributes = [0; 10];
    r.mSendChatMessage = [true; 17];
    r.mCombatState = 0;
    r.mScenarioVariables = [0; 10];
}

#[cfg(not(test))]
struct LivePlayer {
    player: u64,
}

#[cfg(not(test))]
impl LivePlayer {
    fn clock() -> Option<(u32, i32, f32)> {
        let token = crate::world::WorldRead::begin();
        let physics = crate::world::WorldView::global(&token)?.physics()?;
        let p = physics.get();
        Some((p.mGameTime as u32, p.mTickTimeMs as i32, p.mTickTime))
    }
    fn herd(&self, index: usize) -> u64 {
        use crate::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_HERDS};
        player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::At(index))
    }

    fn with_queued<R>(&self, f: impl FnOnce(&mut crate::units::player::EeUnitsQueued) -> R) -> Option<R> {
        crate::units::rec::with_player_mut(self.player, |p| f(&mut p.fields.mQueued))
    }
}

#[cfg(not(test))]
impl PlayerTickHost for LivePlayer {
    fn heal_timer(&self) -> f32 {
        crate::units::rec::with_player_ref(self.player, |p| p.saved.mHealTimer).unwrap_or(0.0)
    }
    fn set_heal_timer(&mut self, value: f32) {
        crate::units::rec::with_player_mut(self.player, |p| p.saved.mHealTimer = value);
    }
    fn instant_build(&self) -> bool {
        crate::units::rec::with_player_ref(self.player, |p| p.fields.mInstantBuild).unwrap_or(false)
    }
    fn heals_units(&self) -> bool {
        crate::units::rec::with_player_ref(self.player, |p| p.fields.mHealsUnits).unwrap_or(false)
    }
    fn queued_next(&self, after: Option<u32>) -> Option<(u32, f32)> {
        self.with_queued(|q| {
            match after {
                None => q.map.iter().next(),
                Some(k) => q.map.range((Excluded(k), Unbounded)).next(),
            }
            .map(|(k, e)| (*k, e.0))
        })
        .flatten()
    }
    fn queued_set_timer(&mut self, key: u32, timer: f32) -> Option<u32> {
        self.with_queued(|q| {
            q.entry(key).0 = timer;
            q.entry(key).1.first().copied()
        })
        .flatten()
    }
    fn queued_finish(&mut self, key: u32, pop: bool) {
        self.with_queued(|q| {
            if let Some(e) = q.map.get_mut(&key) {
                if pop && !e.1.is_empty() {
                    e.1.remove(0);
                }
                e.0 = 0.0;
            }
        });
    }
    fn queued_remove(&mut self, key: u32) {
        self.with_queued(|q| {
            q.map.remove(&key);
        });
    }
    fn viewed_alone(&self, selected: bool) -> bool {
        crate::world::game_hooks::with_world(|w| {
            let Some(p) = w.player_by_handle(self.player) else {
                return false;
            };
            let unit = if selected { p.objects.mSelectedViewedUnit.raw() } else { p.objects.mViewedUnit.raw() };
            crate::units::rec::unit_id_in(w, unit as u64).and_then(|id| w.units().holders(id)) == Some(1)
        })
    }
    fn unview(&mut self) {
        crate::units::group_host::selection_call(self.player, 0, (0, 0), &[], (true, false));
    }
    fn unselect_viewed(&mut self) {
        crate::units::player_body::set_selected_viewed_unit(&mut crate::units::group_host::GameGroups, self.player, 0);
    }
    fn validate_groups(&mut self) {
        crate::units::group_obj::validate_player(&mut crate::units::group_host::GameGroups, self.player);
    }
    fn herd_count(&self) -> i32 {
        use crate::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_HERDS};
        player_op(self.player, EE_UNITS_LISTS_HERDS, ListOp::Len) as i32
    }
    fn game_time(&self) -> u32 {
        Self::clock().map_or(0, |clock| clock.0)
    }
    fn herd_due(&self, index: usize, time: u32) -> bool {
        crate::astar::objects::with_herd_fields(self.herd(index), |h| h.mNextUpdateTime as u32 <= time && h.mIsActive)
            .unwrap_or(false)
    }
    fn update_herd(&mut self, index: usize, time: u32) {
        crate::cp::herd_game::update(self.herd(index), time);
    }
    fn herd_ended(&self, index: usize) -> bool {
        crate::astar::objects::with_herd_fields(self.herd(index), |h| h.mState as u32 == 0xb).unwrap_or(false)
    }
    fn kill_herd(&mut self, index: usize) {
        crate::units::player_rest::kill_herd_units(
            &mut crate::units::player_rest::game::Game,
            self.player,
            self.herd(index),
            false,
        );
    }
    fn update_air_traffic(&mut self) {
        crate::units::player_rest::update_air_traffic(&mut crate::units::player_rest::game::Game, self.player);
    }
    fn tick_events(&mut self) {
        if let Some((_, _, elapsed)) = Self::clock() {
            crate::units::player_events::player_call(
                self.player,
                self.player,
                crate::units::player_events::EE_UNITS_EVENTS_TICK,
                elapsed,
            );
        }
    }
    fn tick_time(&self) -> f32 {
        Self::clock().map_or(0., |clock| clock.2)
    }
    fn apply_improvement(&mut self, key: u32, improvement: u32) {
        use crate::units::player_econ::{game::run_econ, EconArgs, EE_UNITS_ECON_APPLY_IMPROVEMENT};
        if let Some(refs) = crate::units::player::refs_of(self.player) {
            let args = EconArgs { a: key as i32 as i64, b: improvement as i32 as i64, ..Default::default() };
            run_econ(&refs, EE_UNITS_ECON_APPLY_IMPROVEMENT, &args);
        }
    }
    fn advance_improvement(&mut self, key: u32) -> bool {
        use crate::units::player_econ::{game::run_econ, EconArgs, EE_UNITS_ECON_ADVANCE_IMPROVEMENT};
        crate::units::player::refs_of(self.player).is_some_and(|refs| {
            let args = EconArgs { a: key as i32 as i64, ..Default::default() };
            run_econ(&refs, EE_UNITS_ECON_ADVANCE_IMPROVEMENT, &args) != 0
        })
    }
    fn tick_ms(&self) -> i32 {
        Self::clock().map_or(0, |clock| clock.1)
    }
    fn heal_amount(&self) -> i32 {
        use ee_data::{tables::ee_data_world_entry as entry, world_constants::EEWorldConstant as W};
        let amount = entry(W::kWorldWonderHealAmount as u32).mLongValue as i32;
        let tree = crate::units::player::with_player(self.player, |p| p.objects.mTechnologies).flatten();
        let epoch = tree.map_or(0, |tree| crate::tech::store::with_tree(tree, |t| t.mCurrentEpoch as i32));
        let step = entry(W::kWorldWonderHealEpochStep as u32).mLongValue as i32;
        let factor = entry(W::kWorldWonderHealEpochFactor as u32).mFloatValue;
        heal_amount(amount, epoch, step, factor)
    }
    fn next_unit(&self, previous: u64) -> Option<(u64, bool)> {
        crate::units::player_units::UnitQuery::Next { player: self.player, previous }.read(|w, unit| {
            let p = w.player_by_handle(self.player)?;
            if unit == 0 {
                return None;
            }
            let ty = crate::units::rec::unit_in(w, unit)
                .and_then(|u| w.class(u.unit.mUnitClass?))
                .map(|c| c.fields.mUnitType as u32);
            let healed = ty.is_some_and(|ty| {
                crate::app::unit_sets::contains_handle_in(w, p.objects.mHealedUnitSet.raw() as u64, ty)
            });
            Some((unit, healed))
        })?
    }
    fn hit_points(&self, unit: u64) -> (i32, i32) {
        crate::units::rec::with_read(|t| {
            crate::units::rec::unit_view(t, unit)
                .map_or((0, 0), |u| (u.hit_points() as i32, u.stats().map_or(0, |s| s.max_hit_points() as i32)))
        })
    }
    fn set_hit_points(&mut self, unit: u64, value: i32) {
        crate::units::eu_body::game::ee_units_eu_body(
            crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS,
            unit as usize as *mut _,
            value as i64,
            0,
            0,
        );
    }
}

#[cfg(not(test))]
/// `EEPlayer::UpdatePlayer` resolves each member as needed during callbacks.
pub fn ee_units_player_update(player: u64) {
    update_player(&mut LivePlayer { player });
}

#[cfg(test)]
#[path = "player_tick_tests.rs"]
mod tests;
