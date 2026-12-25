//! The computer player's block of a saved game (`EEComputerPlayer::Load` 0x2fd50 and `Save` 0x3d677) as one
//! sequence each over the record ([`EeCpFields`]) and its stream ([`SaveFile`]), including
//! the placement's blocks, the resource centres, the favourite types' history).
//!
//! Load and Save share their field order: the `seg_*` lists below are used by both. Between them sit the parts the
//! two do differently: the enable-time flag (saved as false: a loaded game schedules its next manager-enable check
//! afresh), the next attack and expansion times (saved relative to the game clock; `RestoreManagers` rebases them),
//! the centres and the history. A retail file (to 0.250) holds the deleted C++ managers' blocks, stepped over
//! ([`legacy_load`]); a port save of 0.251-0.280 holds them with the port's additions and does not load. The
//! original's 0.229-0.231 block (its seventh) lacks the four fields `lf14`.. (read from 0.232), the space dock pair
//! is read from 0.236 and the favourite space type from 0.237.
//!
//! Kept quirks: a field read leaves what the file left when it fails (the host's read-into-the-old-value); the
//! history's first value of each entry is read even after a failed read (its second is not); the running state
//! (0.256 on) is read into temporaries the caller applies at the first tick (`EEAfterLoad`), and `favorites_ok`
//! tells the caller whether the original would have registered the favourite types' restore before those reads.
//!
//! The record is read and written through its raw pointer field by field, never by a reference held across a host
//! call.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts to and from the 32-bit file words are
// needed there
#![allow(clippy::unnecessary_cast)]

use super::ffi::EE_CP_LEGACY_LAST_VERSION;
use super::fields::EeCpFields;
use super::file::{SaveFile, FAILED, OK};
use super::legacy_load;
use crate::ids::{ClassId, PlayerHandle};
/// The file transfers x before y, stopping on error. Keep a partially
/// loaded town, including the value returned by the failing transfer.
pub(crate) fn town_section(file: &mut SaveFile, tile: &mut [i32; 2], load: bool) -> i32 {
    for axis in tile {
        let result = if load {
            let (result, value) = file.read_long(*axis);
            *axis = value;
            result
        } else {
            file.write_long(*axis)
        };
        if result != OK {
            return result;
        }
    }
    OK
}

/// The live placement and resource centres are stored separately from the
/// player's copied fields. Keep the shared stream position across sections.
pub trait Sections {
    fn load_placement(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32;
    fn save_placement(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32;
    fn town_tile(&self) -> [i32; 2];
    fn set_town_tile(&mut self, tile: [i32; 2], sim_world: &mut crate::World);
    fn load_center(&mut self, file: &mut SaveFile, sim_world: &mut crate::World) -> i32;
    fn save_center(&mut self, file: &mut SaveFile, index: usize, sim_world: &mut crate::World) -> i32;
}

/// What a load read past the fields: the running state of a 0.256-or-later save (the caller puts it back at the
/// first tick) and whether the fields read without an error before it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCpLoaded {
    /// the result was kErrorOK after the favourite space type (the original registered the favourites' restore
    /// there, for a 0.254-or-later save)
    pub favorites_ok: bool,
    /// the running state below was read
    pub running: bool,
    pub population_cap: i32,
    pub enable_time_set: bool,
    pub regroup_pending: bool,
    pub next_population_time: i32,
    pub last_damaged_time: i32,
}

/// Apply the stream snapshot after file callbacks and capture the post-load
/// slot, history and queue together. A partially read block still changes
/// the live fields but need not register both first-tick edits.
pub(super) struct LoadedPlayer {
    pub player: PlayerHandle,
    pub snapshot: EeCpFields,
    pub loaded: EeCpLoaded,
    pub live: bool,
}

pub(crate) struct Favorites {
    types: [ClassId; 4],
    history: Vec<(ClassId, i32)>,
}

impl crate::units::player::PlayerMutation for LoadedPlayer {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        use crate::world::game_hooks::WorldFixup;

        let Self { player, snapshot, loaded, live } = self;
        let target = world.player_by_handle_mut(player).expect("registered player");
        let slot = target.player_id();
        let f = &mut target.computer_mut().expect("computer player").fields;
        f.apply_load(snapshot);
        if live && loaded.favorites_ok {
            let saved = Favorites {
                types: [f.favorite_land_type, f.favorite_sea_type, f.favorite_air_type, f.favorite_space_type],
                history: f.lists().history.clone(),
            };
            world.fixups.queue(WorldFixup::Player(PlayerRestore::Favorites { slot, player, saved }));
        }
        if loaded.running {
            world.fixups.queue(WorldFixup::Player(PlayerRestore::Running { slot, player, loaded }));
        }
    }
}

pub(crate) enum PlayerRestore {
    Favorites { slot: Option<crate::ids::PlayerId>, player: PlayerHandle, saved: Favorites },
    Running { slot: Option<crate::ids::PlayerId>, player: PlayerHandle, loaded: EeCpLoaded },
}

impl PlayerRestore {
    pub(crate) fn apply(self, w: &mut crate::World) {
        match self {
            Self::Favorites { slot, player, saved } => {
                let Some(f) = restored_fields(w, slot, player) else { return };
                [f.favorite_land_type, f.favorite_sea_type, f.favorite_air_type, f.favorite_space_type] = saved.types;
                f.lists_mut().history = saved.history;
            }
            Self::Running { slot, player, loaded } => {
                let Some(f) = restored_fields(w, slot, player) else { return };
                f.population_cap = loaded.population_cap as _;
                f.is_enable_time_set = loaded.enable_time_set;
                f.regroup_pending = loaded.regroup_pending;
                f.next_population_time = loaded.next_population_time as _;
                f.last_damaged_time = loaded.last_damaged_time as _;
            }
        }
    }
}

fn restored_fields(
    world: &mut crate::World,
    slot: Option<crate::ids::PlayerId>,
    player: PlayerHandle,
) -> Option<&mut EeCpFields> {
    let p = world.player_mut(slot?)?;
    if p.handle() != player {
        return None;
    }
    Some(&mut p.computer_mut()?.fields)
}

/// The save versions' predicates (ee/EESaveGameFiles.h).
pub fn has_live_state(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 254
}
pub fn has_running_state(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 256
}
pub fn has_lua_only_computers(major: u32, minor: u32) -> bool {
    major > 0 || minor >= 281
}

/// A field's `FSFile` overload: 4-byte `long`/`unsigned long`, `float`, `bool`.
pub trait Prim: Copy {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self);
    fn save(f: &mut SaveFile, v: Self) -> i32;
}
impl Prim for i32 {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self) {
        let (r, v) = f.read_long(old as i32);
        (r, v as i32)
    }
    fn save(f: &mut SaveFile, v: Self) -> i32 {
        f.write_long(v as i32)
    }
}
impl Prim for u32 {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self) {
        let (r, v) = f.read_ulong(old as u32);
        (r, v as u32)
    }
    fn save(f: &mut SaveFile, v: Self) -> i32 {
        f.write_ulong(v as u32)
    }
}
impl Prim for ClassId {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self) {
        let (r, number) = f.read_ulong(old.raw().into());
        (r, Self::from_saved(number.cast_signed()))
    }
    fn save(f: &mut SaveFile, v: Self) -> i32 {
        f.write_ulong(v.raw().into())
    }
}
impl Prim for f32 {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self) {
        f.read_float(old)
    }
    fn save(f: &mut SaveFile, v: Self) -> i32 {
        f.write_float(v)
    }
}
impl Prim for bool {
    fn load(f: &mut SaveFile, old: Self) -> (i32, Self) {
        f.read_bool(old)
    }
    fn save(f: &mut SaveFile, v: Self) -> i32 {
        f.write_bool(v)
    }
}

/// `if (theResult == kErrorOK) theResult = inFile.Read(field)` per field: the value read (or left) stored back.
macro_rules! load_fields {
    ($f:expr, $r:expr, $p:expr; $($n:ident),* $(,)?) => {
        $(
            if $r == OK {
                let (res, v) = Prim::load($f, $p.$n);
                $p.$n = v;
                $r = res;
            }
        )*
    };
}

/// `if (theResult == kErrorOK) theResult = outFile.Write(field)` per field.
macro_rules! save_fields {
    ($f:expr, $r:expr, $p:expr; $($n:ident),* $(,)?) => {
        $(
            if $r == OK {
                $r = Prim::save($f, $p.$n);
            }
        )*
    };
}

// The field order the two share (the original's `Load` and `Save`, in their order)
macro_rules! seg_a {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            lbd4, favorite_land_type, next_enable_time,
        )
    };
}
macro_rules! seg_b {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            building_damaged, citizen_damaged, is_started,
        )
    };
}
macro_rules! seg_c {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            active,
        )
    };
}
macro_rules! seg_d {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            uses_fishing, unit_cost_medium, carrier_max_per_group, carrier_pop_percentage, carrier_chance,
            num_air_explorers, computer_aggression, attack_enemy_chance, attack_to_claim_resource_chance,
            attack_for_revenge_chance, attack_group_size_max, attack_group_size_min, attack_frequency_per_epoch,
            attack_frequency_ceiling, attack_frequency_floor, attack_frequency_max, attack_frequency_min,
            initial_attack_delay_per_epoch, attack_delay_ceiling, attack_delay_floor, initial_attack_delay_max,
            initial_attack_delay_min, specialized_unit_percentage, town_guard_percentage, ld78, ld7c,
            citizen_percentage, defense_group_size_max, defense_group_size_min, epoch_frequency_max,
            epoch_frequency_min, guard_continent_percentage, guard_chokepoint_air_percentage,
            guard_chokepoint_percentage, guard_high_ground_percentage, fc38, fc3c, fc40, fc44, fc48, fc4c,
            fc50, fc54, fc58, guard_town_percentage, guard_town_land_percentage, guard_waterway_percentage,
            hero_max_per_group, hero_pop_percentage, hero_chance, num_improved_unit_types, num_improved_attributes,
            replenish_delay_max, replenish_delay_min, num_land_explorers, num_choke_points_to_guard, airport_max,
            archery_range_max, barracks_max, dock_max, granary_max, hospital_max, cyber_factory_max, cyber_lab_max,
            naval_yard_max, university_max, siege_factory_max, stable_max, temple_max, defensive_unit_cap,
            max_attack_response_range, military_pop_percentage, aid_threat_threshold, priest_max_per_group,
            priest_pop_percentage, priest_chance, prophet_max_per_group, prophet_pop_percentage, prophet_chance,
            research_frequency, drop_off_distance, num_sea_explorers, max_enabled_managers, manager_attack_wait,
            manager_epoch_advance_wait, enable_stock_production, enable_stock_resource, enable_stock_civilization,
            enable_stock_exploration, enable_stock_defense, enable_stock_build, le80, enable_stock_research,
            enable_stock_combat, enable_interval, military_count_weight, worker_count_weight, units_per_airport,
            units_per_archery_range, units_per_barracks, units_per_dock, units_per_granary, units_per_hospital,
            units_per_cyber_factory, units_per_cyber_lab, units_per_naval_yard, units_per_university,
            units_per_siege_factory, units_per_stable, units_per_temple, can_build, is_cheating, can_defend, bf4e,
            can_explore, can_gather, is_citizen_percentage_set, can_attack, ignore_others, difficulty,
            attack_frequency_modifier_easy, attack_frequency_modifier_hard, attack_delay_modifier_easy,
            attack_delay_modifier_hard, attack_group_modifier_easy, attack_group_modifier_hard,
            unit_cost_reduction_easy, unit_cost_reduction_hard, epoch_frequency_modifier_easy,
            epoch_frequency_modifier_hard, pop_limit_adjustment_easy, pop_limit_adjustment_hard,
            research_frequency_modifier_easy, research_frequency_modifier_hard,
        )
    };
}
macro_rules! seg_e {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            units_per_tank_factory, tank_factory_max, min_military_buildings_easy, min_military_buildings_easy_dm,
            min_military_buildings_medium, min_military_buildings_medium_dm, min_military_buildings_hard,
            min_military_buildings_hard_dm, rps_selection_non_islands, rps_selection_islands, specialized_unit_chance,
            dm_early_attack_time, dm_early_attack_scale, naval_unit_weight, air_unit_weight,
        )
    };
}
macro_rules! seg_f {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            max_flame_throwers, attack_started, defensive_unit_update_easy, defensive_unit_update_medium,
            defensive_unit_update_hard, dm_defensive_unit_update_easy, dm_defensive_unit_update_medium,
            dm_defensive_unit_update_hard, town_guard_update_easy, town_guard_update_medium, town_guard_update_hard,
            dm_town_guard_update_easy, dm_town_guard_update_medium, dm_town_guard_update_hard, pop_limit_adjustment_medium,
            attack_group_modifier_medium, assist_allies_delay_easy, assist_allies_delay_medium,
            assist_allies_delay_hard, ships_to_maintain_dm_easy, ships_to_maintain_dm_medium, ships_to_maintain_dm_hard,
            ships_to_maintain_easy, ships_to_maintain_medium, ships_to_maintain_hard, ship_maintenance_timer,
            siege_weapon_percentage, bonzai_attack_level, favorite_sea_type, favorite_air_type,
            next_island_expansion_time, expansion_timer_easy, expansion_timer_medium, expansion_timer_hard,
        )
    };
}
macro_rules! seg_g {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            lf14, lf1c, lf18, lf20,
        )
    };
}
macro_rules! seg_h {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            units_per_space_dock, space_dock_max,
        )
    };
}
macro_rules! seg_i {
    ($m:ident, $($a:tt)*) => {
        $m!($($a)*;
            favorite_space_type,
        )
    };
}

/// Overlay a current (0.283+) computer block on a controller initialized
/// from the destination rules. Only transfer fields listed in the stream.
/// In particular, the seed and list storage belong to the receiving player.
pub(crate) fn overlay_current(snapshot: &mut EeCpFields, saved: &EeCpFields) {
    macro_rules! copy_fields {
        ($to:ident, $from:ident; $($field:ident,)*) => {
            $( $to.$field = $from.$field; )*
        };
    }
    seg_a!(copy_fields, snapshot, saved);
    snapshot.is_enable_time_set = saved.is_enable_time_set;
    seg_b!(copy_fields, snapshot, saved);
    snapshot.next_attack_time = saved.next_attack_time;
    seg_c!(copy_fields, snapshot, saved);
    seg_d!(copy_fields, snapshot, saved);
    snapshot.next_expansion_time = saved.next_expansion_time;
    seg_e!(copy_fields, snapshot, saved);
    snapshot.lists_mut().history.clone_from(&saved.lists().history);
    seg_f!(copy_fields, snapshot, saved);
    seg_g!(copy_fields, snapshot, saved);
    seg_h!(copy_fields, snapshot, saved);
    seg_i!(copy_fields, snapshot, saved);
}

/// `EEComputerPlayer::Load` after `EEPlayer::Load` (whose result is `r`): the refusals, the managers' blocks (or a
/// retail file's legacy blocks), the fields, the centres, the history; `out` gets the running state.
#[allow(clippy::too_many_arguments)]
pub fn load(
    sections: &mut impl Sections,
    f: &mut SaveFile<'_>,
    p: &mut EeCpFields,
    major: u32,
    minor: u32,
    r: i32,
    out: &mut EeCpLoaded,
    sim_world: &mut crate::World,
) -> i32 {
    let mut r = r;
    *out = EeCpLoaded::default();
    // only the original's last two blocks load (from 0.229: the Learning Campaign's scenarios are 0.231 files)
    if r == OK && major == 0 && minor < 0xe5 {
        return FAILED;
    }
    let legacy = major == 0 && minor <= EE_CP_LEGACY_LAST_VERSION;
    if r == OK && !legacy && !has_lua_only_computers(major, minor) {
        return FAILED;
    }
    // the combat manager's block: a retail file's (skipped); none since stage 6 (the empty EECPCombatManager wrote
    // nothing; deleted in the AI Thread cluster's round 2)
    if r == OK && legacy {
        r = legacy_load::skip_combat_manager(f, major, minor);
    }
    if r == OK && legacy {
        let mut tile = sections.town_tile();
        r = legacy_load::skip_civilization_manager(f, major, minor, &mut tile);
        sections.set_town_tile(tile, sim_world);
        if r == OK {
            r = legacy_load::skip_exploration_manager(f, major, minor);
        }
    } else if r == OK {
        r = sections.load_placement(f, sim_world); // (stage 6: the managers' block is the town centre tile)
    }
    seg_a!(load_fields, f, r, p);
    load_fields!(f, r, p; is_enable_time_set);
    seg_b!(load_fields, f, r, p);
    load_fields!(f, r, p; next_attack_time);
    seg_c!(load_fields, f, r, p);
    let mut count = 0u32;
    if r == OK {
        (r, count) = f.read_ulong(count);
        if r == OK {
            // a resource center's read error is reported (it used to be discarded)
            let mut i = 0;
            while i < count && r == OK {
                r = sections.load_center(f, sim_world);
                i += 1;
            }
        }
    }
    seg_d!(load_fields, f, r, p);
    load_fields!(f, r, p; next_expansion_time);
    seg_e!(load_fields, f, r, p);
    if r == OK {
        (r, count) = f.read_ulong(count);
        if r == OK {
            if f.remaining_bytes().is_some_and(|remaining| count as usize > remaining / 8) {
                return FAILED;
            }
            let history = &mut p.lists_mut().history;
            history.resize(count as usize, Default::default());
            for entry in history.iter_mut() {
                (r, entry.0) = Prim::load(f, entry.0);
                if r == OK {
                    let (rs, second) = f.read_long(entry.1 as i32);
                    entry.1 = second as i32;
                    r = rs;
                }
            }
        }
    }
    seg_f!(load_fields, f, r, p);
    // (0.229-0.231, the original's seventh block: the same fields up to here, without these four)
    if major > 0 || minor >= 0xe8 {
        seg_g!(load_fields, f, r, p);
    }
    if major > 0 || minor >= 0xec {
        seg_h!(load_fields, f, r, p);
    }
    if major > 0 || minor >= 0xed {
        seg_i!(load_fields, f, r, p);
    }
    out.favorites_ok = r == OK;
    // port (0.256): the running values the original saved otherwise or not at all, put back at the first tick
    if r == OK && has_running_state(major, minor) {
        let mut v = EeCpLoaded { favorites_ok: true, ..Default::default() };
        let mut word = 0i32;
        (r, word) = f.read_long(word);
        v.population_cap = word as i32;
        if r == OK {
            (r, v.enable_time_set) = f.read_bool(false);
        }
        if r == OK {
            (r, v.regroup_pending) = f.read_bool(false);
        }
        if r == OK {
            (r, word) = f.read_long(0);
            v.next_population_time = word as i32;
        }
        if r == OK {
            (r, word) = f.read_long(0);
            v.last_damaged_time = word as i32;
        }
        if r == OK {
            v.running = true;
            *out = v;
        }
    }
    r
}

/// `EEComputerPlayer::Save` after `EEPlayer::Save` (whose result is `r`): the managers' blocks, the fields (the
/// enable-time flag as false, the next attack and expansion times relative to `game_time`), the centres, the
/// history and the running state.
#[allow(clippy::too_many_arguments)]
pub fn save(
    sections: &mut impl Sections,
    f: &mut SaveFile<'_>,
    p: &EeCpFields,
    major: u32,
    minor: u32,
    game_time: u32,
    r: i32,
    sim_world: &mut crate::World,
) -> i32 {
    let mut r = r;
    if r == OK {
        r = sections.save_placement(f, sim_world);
    }
    seg_a!(save_fields, f, r, p);
    if r == OK {
        r = f.write_bool(false);
    }
    seg_b!(save_fields, f, r, p);
    if r == OK {
        r = f.write_ulong((p.next_attack_time as u32).wrapping_sub(game_time));
    }
    seg_c!(save_fields, f, r, p);
    if r == OK {
        let count = p.lists().centers.len() as u32;
        r = f.write_ulong(count);
        // a resource center's write error is reported (it used to be discarded)
        let mut i = 0;
        while i < count && r == OK {
            r = sections.save_center(f, i as usize, sim_world);
            i += 1;
        }
    }
    seg_d!(save_fields, f, r, p);
    if r == OK {
        r = f.write_ulong((p.next_expansion_time as u32).wrapping_sub(game_time));
    }
    seg_e!(save_fields, f, r, p);
    if r == OK {
        let history = p.lists().history.clone();
        r = f.write_ulong(history.len() as u32);
        for (unit_type, epoch) in history {
            if r == OK {
                r = Prim::save(f, unit_type);
            }
            if r == OK {
                r = f.write_long(epoch);
            }
        }
    }
    seg_f!(save_fields, f, r, p);
    seg_g!(save_fields, f, r, p);
    seg_h!(save_fields, f, r, p);
    seg_i!(save_fields, f, r, p);
    // port (0.256): the running values, without changing the running game
    if r == OK && has_running_state(major, minor) {
        save_fields!(f, r, p; population_cap, is_enable_time_set, regroup_pending, next_population_time, last_damaged_time);
    }
    r
}

#[cfg(test)]
#[path = "save_tests.rs"]
mod tests;

#[cfg(not(test))]
#[path = "checkpoint.rs"]
pub(crate) mod checkpoint;
