//! TEST ONLY: the capture's PLST record, a player's state after its tick (was EEPlayer.cpp's `EEPlayerCaptureState`;
//! tools/sim_capture.py): the player's id and the game time, FNV-1a digests of its statistics, events, queued
//! improvements and plain members, then its resources and counts. Read through the world views and the Rust objects
//! the player holds (the statistics, the events, the queue).
#![allow(clippy::unnecessary_cast)] // c_long and c_ulong are 32 bits on Windows, 64 on LP64

use crate::units::player::queued_digest;
use crate::units::player_events::events_digest;
use crate::units::player_stats::{EeUnitsPlayerStats, Statistic};
use crate::world::player::Player;

/// The FNV-1a of the C++ digest (`EEPlayerDigest`).
pub struct Digest(pub u64);

impl Default for Digest {
    fn default() -> Self {
        Digest(0xcbf29ce484222325)
    }
}

impl Digest {
    pub fn u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.0 = (self.0 ^ b as u64).wrapping_mul(0x100000001b3);
        }
    }
    pub fn f32(&mut self, v: f32) {
        self.u32(v.to_bits());
    }
}

/// The statistics' digest: the end time, then every series but the local player's reports (0x14, 0x15, kept by the
/// wall clock): its maximum, history flag, point count and points.
pub fn statistics_digest(stats: &EeUnitsPlayerStats, end_time: u32) -> u64 {
    let mut d = Digest::default();
    d.u32(end_time as u32);
    for (s, series) in Statistic::ALL.into_iter().zip(&stats.series) {
        if matches!(s, Statistic::HotKeys | Statistic::MouseClicks) {
            continue;
        }
        d.u32(series.max as u32);
        d.u32(series.keep as u32);
        d.u32(series.points.len() as u32);
        for p in &series.points {
            d.u32(p.value as u32);
            d.u32(p.time as u32);
        }
    }
    d.0
}

fn put(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn put_hash(out: &mut Vec<u8>, h: u64) {
    put(out, h as u32);
    put(out, (h >> 32) as u32);
}

/// The plain members' digest (the C++'s order).
fn fields_digest(p: &Player) -> u64 {
    let f = &p.fields;
    let mut d = Digest::default();
    d.u32(f.hack_unit_class.map_or(u32::MAX, |class| class.raw().into()));
    d.f32(f.conversion_factor);
    d.f32(f.tribute_fee);
    d.u32(f.max_starting_citizens as u32);
    for v in f.damage_from {
        d.u32(v as u32);
    }
    let longs = [
        f.num_attacks,
        f.hero_limit,
        f.mining_limit,
        f.laf0,
        f.share_bonus,
        f.population_limit_bonus,
        f.num_heroes,
        f.num_heroes_in_production,
        f.num_teleporters,
    ];
    for v in longs {
        d.u32(v as u32);
    }
    let bools = [
        f.area_conversion,
        f.bb42,
        f.bb44,
        f.instant_build,
        f.heals_units,
        f.behind_firewall,
        f.earthquake_shaken,
        f.shift_mode,
        f.jit_manufacturing,
    ];
    for v in bools {
        d.u32(v as u32);
    }
    d.0
}

/// Record the player, statistics and events from a single world snapshot.
/// The economy records (PLEC) come from this same tick thread.
pub(crate) fn capture_player_state(world: &crate::World, player: Option<&Player>, game_time: u32) {
    let owner = &world.shared.recording;
    if !owner.active() {
        return;
    }
    world.capture_scopes.economy.borrow_mut().note_tick();
    let Some(pl) = player else { return };
    let Some(events) = pl.events.events.as_deref() else { return };
    let mut r = Vec::new();
    put(&mut r, pl.raw_id());
    put(&mut r, game_time);
    put_hash(&mut r, statistics_digest(&pl.stats_store, pl.statistics.end_time));
    put_hash(&mut r, events_digest(events));
    put_hash(&mut r, queued_digest(&pl.fields.queued));
    put_hash(&mut r, fields_digest(pl));
    let s = &pl.saved;
    for v in &s.resource_caps[2..7] {
        put(&mut r, *v as u32);
    }
    let counts = [s.population_count, s.end_of_game_count, s.num_vital_buildings, s.num_capitols, s.pop_limit];
    for v in counts {
        put(&mut r, v as u32);
    }
    owner.commit(u32::from_le_bytes(*b"PLST"), &r);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digests() {
        let mut d = Digest::default();
        d.u32(0);
        let mut e = Digest(0xcbf29ce484222325);
        for _ in 0..4 {
            e.0 = e.0.wrapping_mul(0x100000001b3);
        }
        assert_eq!(d.0, e.0);
        let stats = EeUnitsPlayerStats::default();
        let a = statistics_digest(&stats, 0);
        assert_ne!(a, statistics_digest(&stats, 1));
        let mut other = stats.clone();
        other.series[0x14].max = 99;
        assert_eq!(a, statistics_digest(&other, 0));
        other.series[0].max = 99;
        assert_ne!(a, statistics_digest(&other, 0));
    }
}
