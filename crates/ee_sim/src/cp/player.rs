//! `EEComputerPlayer`'s plain bodies over its record: the per-difficulty scales (`difficulty` 0 easy, 1 medium,
//! 2 hard), their scenario setters, `ScaleCost`, `SetNextAttackTime` and the field part of `RestoreManagers`.
//!
//! The arithmetic is the C++'s in f32 (`long * 0.01f`), the roundings `UMFloatToLong` (`lrintf`), the times and the
//! minutes wrapping 32-bit words.

#![allow(clippy::unnecessary_cast)]

use ee_base::random::float_to_long;

use super::fields::EeCpFields;

pub const EASY: u32 = 0;
pub const MEDIUM: u32 = 1;
pub const HARD: u32 = 2;

/// Copy just the difficulty input needed after the game's cost capture.
#[derive(Clone, Copy)]
pub(crate) struct CostScale(Option<f32>);

impl CostScale {
    pub(crate) fn apply(self, cost: i32) -> i32 {
        self.0.map_or(cost, |factor| float_to_long(factor * cost as f32) as i32).max(0)
    }
}

impl EeCpFields {
    /// `GetAttackDelayModifier` 0x2eafc: easy or hard's percent / 100, else 1.
    pub fn attack_delay_modifier(&self) -> f32 {
        match self.difficulty {
            EASY => self.attack_delay_modifier_easy as f32 * 0.01,
            HARD => self.attack_delay_modifier_hard as f32 * 0.01,
            _ => 1.0,
        }
    }
    /// `GetAttackFrequencyModifier` 0x2eb26.
    pub fn attack_frequency_modifier(&self) -> f32 {
        match self.difficulty {
            EASY => self.attack_frequency_modifier_easy as f32 * 0.01,
            HARD => self.attack_frequency_modifier_hard as f32 * 0.01,
            _ => 1.0,
        }
    }
    /// `GetUnitCostModifier` 0x2eb7c: the difficulty's percent / 100 (medium's a float).
    pub fn unit_cost_modifier(&self) -> f32 {
        match self.difficulty {
            EASY => self.unit_cost_reduction_easy as f32 * 0.01,
            HARD => self.unit_cost_reduction_hard as f32 * 0.01,
            _ => self.unit_cost_medium * 0.01,
        }
    }
    /// `GetDMAttackFrequencyModifier` 0x2eba8: the difficulty's, else 1.
    pub fn dm_attack_frequency_modifier(&self) -> f32 {
        match self.difficulty {
            EASY => self.dm_attack_frequency_modifier_easy,
            MEDIUM => self.dm_attack_frequency_modifier_medium,
            HARD => self.dm_attack_frequency_modifier_hard,
            _ => 1.0,
        }
    }
    /// `GetDMInitialAttackModifier` 0x2ebd9.
    pub fn dm_initial_attack_modifier(&self) -> f32 {
        match self.difficulty {
            EASY => self.dm_initial_attack_modifier_easy,
            MEDIUM => self.dm_initial_attack_modifier_medium,
            HARD => self.dm_initial_attack_modifier_hard,
            _ => 1.0,
        }
    }
    /// `GetPopLimitAdjustment` 0x2ec74: the difficulty's percent / 100 (medium's for any other).
    pub fn pop_limit_adjustment(&self) -> f32 {
        match self.difficulty {
            EASY => self.pop_limit_adjustment_easy as f32 * 0.01,
            HARD => self.pop_limit_adjustment_hard as f32 * 0.01,
            _ => self.pop_limit_adjustment_medium as f32 * 0.01,
        }
    }
    pub(super) fn begin_island_expansion(&mut self, now: u32) -> bool {
        self.next_island_expansion_time = self.island_expansion_timer().wrapping_mul(60_000).wrapping_add(now);
        self.lists().centers.is_empty()
    }

    pub(super) fn finish_center_restore(&mut self, now: u32, ok: bool) {
        if ok {
            self.rebase_expansion_time(now);
        }
        self.after_restore(ok);
    }

    /// `GetIslandExpansionTimer` uses the current difficulty and falls back to 60 s.
    pub fn island_expansion_timer(&self) -> u32 {
        match self.difficulty {
            EASY => self.island_expansion_timer_easy as u32,
            MEDIUM => self.island_expansion_timer_medium as u32,
            HARD => self.island_expansion_timer_hard as u32,
            _ => 60000,
        }
    }
    /// `ScaleCost` 0x2eace: scaled by the unit cost modifier while cheating, never below 0.
    pub fn scale_cost(&self, cost: i32) -> i32 {
        self.cost_scale().apply(cost)
    }

    pub(crate) fn cost_scale(&self) -> CostScale {
        CostScale(self.is_cheating.then(|| self.unit_cost_modifier()))
    }

    /// `SetDMAttackFrequencyModifier` 0x3ec9d: the difficulty's slot.
    pub fn set_dm_attack_frequency_modifier(&mut self, v: f32) {
        match self.difficulty {
            EASY => self.dm_attack_frequency_modifier_easy = v,
            MEDIUM => self.dm_attack_frequency_modifier_medium = v,
            HARD => self.dm_attack_frequency_modifier_hard = v,
            _ => {}
        }
    }
    /// `SetDMInitialAttackModifier` 0x3ecd6.
    pub fn set_dm_initial_attack_modifier(&mut self, v: f32) {
        match self.difficulty {
            EASY => self.dm_initial_attack_modifier_easy = v,
            MEDIUM => self.dm_initial_attack_modifier_medium = v,
            HARD => self.dm_initial_attack_modifier_hard = v,
            _ => {}
        }
    }
    /// `SetIslandExpansionTimer` 0x3ed0f.
    pub fn set_island_expansion_timer(&mut self, v: u32) {
        match self.difficulty {
            EASY => self.island_expansion_timer_easy = v as i32,
            MEDIUM => self.island_expansion_timer_medium = v as i32,
            HARD => self.island_expansion_timer_hard = v as i32,
            _ => {}
        }
    }

    /// `SetNextAttackTime` 0x3d4cd draws a number of minutes from this range (the initial delay before the first
    /// attack, the frequency after). [`Self::apply_attack_time`] takes the draw.
    pub(crate) fn attack_interval(&self) -> (i32, i32) {
        if self.is_started {
            (self.attack_frequency_min, self.attack_frequency_max)
        } else {
            (self.initial_attack_delay_min, self.initial_attack_delay_max)
        }
    }

    /// The drawn `minutes` plus the epoch span's share, scaled by the deathmatch or difficulty modifier, clamped to the
    /// bounds and added to `time`. The later ones mark the attack started.
    pub(crate) fn apply_attack_time(&mut self, time: u32, epochs: i32, deathmatch: bool, mut minutes: i32) {
        let (low, high);
        if !self.is_started {
            minutes = minutes.wrapping_add((self.initial_attack_delay_per_epoch as i32).wrapping_mul(epochs as i32));
            let scale = if deathmatch { self.dm_initial_attack_modifier() } else { self.attack_delay_modifier() };
            minutes = float_to_long(scale * minutes as f32);
            low = self.attack_delay_floor as i32;
            high = self.attack_delay_ceiling as i32;
        } else {
            minutes = minutes.wrapping_add(float_to_long(self.attack_frequency_per_epoch * epochs as f32));
            let scale = if deathmatch { self.dm_attack_frequency_modifier() } else { self.attack_frequency_modifier() };
            minutes = float_to_long(scale * minutes as f32);
            low = self.attack_frequency_floor as i32;
            high = self.attack_frequency_ceiling as i32;
        }
        if minutes < low {
            minutes = low;
        }
        if minutes > high {
            minutes = high;
        }
        self.next_attack_time = (minutes.wrapping_mul(60000) as u32).wrapping_add(time as u32) as u32;
        if self.is_started {
            self.attack_started = true;
        }
    }

    /// `RestoreManagers`' rebase of the saved relative times to the game clock (after the placement's restore,
    /// `rebase_expansion` once the centres' restores succeeded too).
    pub fn rebase_attack_time(&mut self, game_time: u32) {
        self.next_attack_time = (self.next_attack_time as u32).wrapping_add(game_time as u32) as u32;
    }
    pub fn rebase_expansion_time(&mut self, game_time: u32) {
        self.next_expansion_time = (self.next_expansion_time as u32).wrapping_add(game_time as u32) as u32;
    }

    /// `RestoreManagers`' fixes after the restores (`ok`: they succeeded): the attack bounds in order, an old
    /// save's squared drop-off distance (above 25) to its root, a regroup asked for.
    pub fn after_restore(&mut self, ok: bool) {
        self.attack_frequency_min = self.attack_frequency_min.min(self.attack_frequency_max);
        self.attack_frequency_max = self.attack_frequency_min.max(self.attack_frequency_max);
        self.attack_frequency_floor = self.attack_frequency_floor.min(self.attack_frequency_ceiling);
        self.attack_frequency_ceiling = self.attack_frequency_floor.max(self.attack_frequency_ceiling);
        if ok && self.drop_off_distance > 25 {
            self.drop_off_distance = float_to_long((self.drop_off_distance as f64).sqrt() as f32) as i32;
        }
        self.regroup_pending = true;
    }

    /// `RestoreManagers`' last step: a save before 0.229 had one expansion timer (never reached: `Load` refuses it).
    pub fn old_expansion_timers(&mut self, major: u32, minor: u32) {
        if major == 0 && minor < 0xe5 {
            self.expansion_timer_medium = self.expansion_timer_easy;
            self.expansion_timer_hard = self.expansion_timer_easy;
        }
    }
}

#[cfg(test)]
#[path = "player_tests.rs"]
mod tests;
