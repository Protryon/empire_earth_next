//! `EEPlayer`'s bodies over its C++ members (the groups lane, round 2; were EEPlayer.cpp): the destructor, `Reset`,
//! `Clear`, `RepairPointers`, `ExecuteSelectionMessage`, `SetSelectedViewedUnit`, `UnitsSwapped`,
//! `UnselectAllUnits`, `ClearSavedGroup`, `RestorePatrols`, `KillStrandedUnits`, the player effects' and the loaded
//! media's loads and unloads. Group and selection operations share their original sequencing with
//! the other player actions exposed by [`PlayerBodyHost`].

use crate::units::group_obj::{self as go, EE_UNITS_GROUP_KIND_SAVED, EE_UNITS_GROUP_KIND_SELECTED, G};
use crate::units::player_lists::{
    ListOp, EE_UNITS_LISTS_HERDS, EE_UNITS_LISTS_LOADED_IDS, EE_UNITS_LISTS_MEDIA, EE_UNITS_LISTS_PATROLS,
    EE_UNITS_LISTS_REPATROL, EE_UNITS_LISTS_SITES, EE_UNITS_LISTS_SITE_IDS, EE_UNITS_LISTS_STRANDED,
    EE_UNITS_LISTS_TOWNS, EE_UNITS_LISTS_WONDERS, EE_UNITS_LISTS_WONDER_IDS,
};
use crate::units::selection::{self as sel, SelectionHost};

/// `kActionMoveToNextPatrolPoint`
const ACTION_MOVE_TO_NEXT_PATROL_POINT: i32 = 8013;
/// `kWorldStartingCitizensDefault`, `kWorldGatherersPerResourceMax` (the world table's rows)
const WORLD_STARTING_CITIZENS: i64 = 48;
const WORLD_GATHERERS_MAX: i64 = 22;
/// the effects every player loads (`sPlayerEffects`, 0x4429c0)
const PLAYER_EFFECTS: [i64; 3] = [271, 274, 275];
/// `kTechTownCenter`, `kTechSettlement`, `kTechCapitol`
const TECH_TOWN_CENTER: i64 = 1025;
const TECH_SETTLEMENT: i64 = 1028;
const TECH_CAPITOL: i64 = 1053;
/// `kUnitTypeFarm`
const TYPE_FARM: i64 = 0x2a;
const OK: i32 = 0;
#[cfg(not(test))]
const OFF_MAP: i32 = -10000;

/// Player lifecycle and gameplay operations beyond groups and selection.
pub trait PlayerBodyHost: SelectionHost {
    fn delete_town(&mut self, town: u64);
    fn delete_herd(&mut self, herd: u64);
    fn retain_view(&mut self, unit: u64);
    fn release_held_unit(&mut self, unit: u64);
    fn set_viewed(&mut self, player: u64, unit: u64);
    fn set_active(&mut self, player: u64, group: u64);
    fn set_selected(&mut self, player: u64, group: u64);
    fn set_hot_key(&mut self, player: u64, group: u64, slot: usize);
    fn set_executing_local(&mut self, local: bool);
    fn selected_viewed(&mut self, player: u64) -> u64;
    fn set_selected_viewed(&mut self, player: u64, unit: u64);
    fn next_complex(&mut self, player: u64, previous: u64) -> u64;
    fn unbuilt_wall(&mut self, unit: u64) -> bool;
    fn unregister_doppelgangers(&mut self, player: u64);
    fn clear_events(&mut self, player: u64, owned: bool);
    fn clear_statistics(&mut self, player: u64);
    fn copy_statistics_name(&mut self, player: u64);
    fn store_player_table(&mut self, player: u64);
    fn unit_class_count(&mut self) -> usize;
    fn upgrades_resize(&mut self, player: u64, size: usize);
    fn create_upgrade(&mut self, player: u64, index: usize);
    fn destroy_upgrade(&mut self, player: u64, index: usize);
    fn upgrades_clear(&mut self, player: u64);
    fn create_tech_tree(&mut self, player: u64);
    fn tech_copy(&mut self, player: u64);
    fn tech_delete(&mut self, player: u64);
    fn tech_null(&mut self, player: u64);
    fn atc_new(&mut self) -> u64;
    fn atc_set(&mut self, player: u64, control: u64, index: usize);
    fn atc_delete(&mut self, player: u64, index: usize);
    fn atc_repair(&mut self, player: u64, index: usize) -> i32;
    fn world_long(&mut self, row: i64) -> i64;
    fn healed_clear(&mut self, player: u64);
    fn graphic_effect(&mut self, id: i64) -> u64;
    fn media_load(&mut self, media: u64);
    fn media_unload(&mut self, media: u64);
    fn rts_repair(&mut self, player: u64, version: (u32, u32));
    fn make_saved_towns(&mut self, player: u64) -> bool;
    fn apply_saved_towns(&mut self, player: u64);
    fn next_player_unit(&mut self, player: u64, previous: u64) -> u64;
    fn has_live_state(&mut self, version: (u32, u32)) -> bool;
    fn add_to_town(&mut self, player: u64, unit: u64);
    fn has_civ_points(&mut self, player: u64) -> bool;
    fn recount_population(&mut self, player: u64);
    fn recount_heroes(&mut self, player: u64);
    fn herd_repair(&mut self, herd: u64, version: (u32, u32));
    fn register_herds(&mut self, player: u64);
    fn events_repair(&mut self, player: u64, version: (u32, u32)) -> i32;
    fn requeue(&mut self, player: u64);
    fn capitols(&mut self, player: u64) -> i64;
    fn tech_obsolete(&mut self, player: u64, tech: i64) -> bool;
    fn allow_tech(&mut self, player: u64, tech: i64, allowed: bool);
    fn town_refresh(&mut self, town: u64);
    fn release_player_media(&mut self, player: u64);
    fn disabled(&mut self, unit: u64) -> bool;
    fn nearest_town(&mut self, unit: u64) -> u64;
    fn patrol_nearest(&mut self, patrol: u64, tile: (i32, i32)) -> u64;
    fn patrol_of(&mut self, unit: u64) -> u64;
    fn new_patrol_goal(&mut self, point: u64, patrol: u64) -> u64;
    fn keep_mobile(&mut self, group: u64);
    fn plan_patrol(&mut self, group: u64);
    fn kill_stranded(&mut self, unit: u64);
    fn kill_unit(&mut self, player: u64, unit: u64);
    fn town_patrol(&mut self, town: u64) -> u64;
    fn restore_off_map(&mut self, player: u64, unit: u64);
    fn line_of_sight(&mut self, unit: u64) -> f32;
    fn complex_sight_off(&mut self, unit: u64);
    fn set_sight(&mut self, unit: u64, value: f32);
    fn sight_zero(&mut self, unit: u64);
    fn sight_on(&mut self, unit: u64);
    fn is_local(&mut self, player: u64) -> bool;
    fn waterless(&mut self, player: u64) -> bool;
    fn excludes_space_docks(&mut self, player: u64) -> bool;
    fn has_camouflage(&mut self, player: u64) -> bool;
    fn camouflage_set(&mut self, player: u64) -> u64;
    fn camouflage_target(&mut self, player: u64, set: u64, unit: u64, on: bool) -> Option<u64>;
    fn set_camouflage_timer(&mut self, unit: u64, timer: i64);
    fn cloakable_off(&mut self, unit: u64);
    fn cloaked_off(&mut self, unit: u64);
    fn clear_u32c(&mut self, unit: u64);
    fn unit_tile(&mut self, unit: u64) -> (i32, i32);
    fn class_stats(&mut self, player: u64, class: i64) -> u64;
    fn terrain_mask(&mut self, stats: u64) -> i64;
    fn team_of(&mut self, player: u64, id: i64) -> i64;
    fn button_loads(&mut self, stats: u64) -> i32;
    fn is_human(&mut self, player: u64) -> bool;
    fn button_release(&mut self, button: u64);
    fn button_acquire(&mut self, button: u64);
    fn refresh_visibility(&mut self, player: u64);
    fn record_damage(&mut self, player: u64, damage: (usize, i32));
    fn is_enemy_attacker(&mut self, player: u64, from: usize) -> bool;
    fn set_combat(&mut self, player: u64, state: i64);
    fn tech_set_index(&mut self, player: u64, id: i64);
    fn tech_set_player(&mut self, player: u64);
    fn reset_economy(&mut self, player: u64);
    fn last_unit(&mut self, player: u64) -> u64;
    fn complex_of(&mut self, unit: u64) -> u64;
    fn initialize_lists(&mut self, player: u64);
    fn destroy_lists(&mut self, player: u64);
    fn clear_controllers(&mut self, player: u64);
    fn replace_complex(&mut self, unit: u64, swaps: &[(u64, u64)]);
    fn replace_air_traffic(&mut self, player: u64, swaps: &[(u64, u64)]);
    fn reset_record(&mut self, player: u64);
    fn reset_trade_and_buildings(&mut self, player: u64);
    /// `ee_units_player_fields_reset(fields, citizens, mining)` (player.rs)
    fn reset_fields(&mut self, player: u64, starting_citizens: i32, mining_limit: i32);
    /// the player's lists (player_lists.rs): one operation; length, entry, cleared (released)
    fn list_op(&mut self, player: u64, list: u32, op: ListOp) -> u64;
    fn list_len(&mut self, player: u64, list: u32) -> usize {
        self.list_op(player, list, ListOp::Len) as usize
    }
    fn list_at(&mut self, player: u64, list: u32, i: usize) -> u64 {
        self.list_op(player, list, ListOp::At(i))
    }
    fn list_clear(&mut self, player: u64, list: u32, release: bool) {
        self.list_op(player, list, ListOp::Clear(release));
    }
    /// `ee_units_pg_id(group)`, `ee_units_pg_repair(group)` (patrol_group.rs)
    fn patrol_id(&mut self, group: u64) -> u64;
    fn patrol_repair(&mut self, group: u64);
    fn clear_off_map(&mut self, player: u64);
    fn repair_off_map(&mut self, player: u64);
    /// `AdoptTownPatrol(town)` (player_rest.rs): whether it took a patrol
    fn adopt_town_patrol(&mut self, player: u64, town: u64) -> bool;
}

fn set_viewed<H: PlayerBodyHost>(h: &mut H, p: u64, unit: u64) {
    h.set_viewed(p, unit);
}

/// `this->mViewedUnit` dereferenced and cleared (the destructor's, `Reset`'s, `Clear`'s).
fn drop_viewed<H: PlayerBodyHost>(h: &mut H, p: u64) {
    let v = h.viewed_unit(p);
    if v != 0 {
        h.release_held_unit(v);
        set_viewed(h, p, 0);
    }
}

/// `SetSelectedViewedUnit(unit)`: the reference moves.
pub fn set_selected_viewed_unit<H: PlayerBodyHost>(h: &mut H, p: u64, unit: u64) {
    let old = h.selected_viewed(p);
    if old != 0 {
        h.release_held_unit(old);
    }
    h.set_selected_viewed(p, unit);
    if unit != 0 {
        h.retain_view(unit);
    }
}

/// `ExecuteSelectionMessage(message)`: the message runs on the network selection (swapped in as the active one,
/// the local selection flag up); the viewed unit is kept across it.
pub fn execute_selection_message<H: PlayerBodyHost>(h: &mut H, p: u64, execute: impl FnOnce(&mut H)) {
    let unit = h.viewed_unit(p);
    let group = h.player_selection(p, 0);
    if unit != 0 {
        h.retain_view(unit);
    }
    let selected = h.player_selection(p, 1);
    h.set_active(p, selected);
    h.set_executing_local(true);
    execute(h);
    h.set_executing_local(false);
    let active = h.player_selection(p, 0);
    h.set_selected(p, active);
    h.set_active(p, group);
    let viewed = h.viewed_unit(p);
    set_selected_viewed_unit(h, p, viewed);
    sel::update_selection(h, p, unit, false);
    if unit != 0 {
        h.release_held_unit(unit);
    }
}

/// `UnitsSwapped(swaps)`: every complex unit and air traffic controller replaces the old units by the new ones; each
/// (old, new) pair (both there) moves out of the selection and the hot-key groups (the new unit in when it is of
/// the old one's player), the interface is told for the local player, an unbuilt wall becomes a construction site
/// and a wonder is replaced.
pub fn units_swapped<H: PlayerBodyHost>(h: &mut H, p: u64, swaps: &[(u64, u64)]) {
    let group = h.player_selection(p, 0) as G;
    let mut u = h.next_complex(p, 0);
    while u != 0 {
        h.replace_complex(u, swaps);
        u = h.next_complex(p, u);
    }
    h.replace_air_traffic(p, swaps);
    for &(old, new) in swaps {
        if old == 0 || new == 0 {
            continue;
        }
        let same_player = h.unit(old).player == h.unit(new).player;
        if go::contains(group, old) {
            go::remove_unit(h, group, old);
            if same_player {
                go::add(h, group, new);
            }
            let (selected, active) = (h.player_selection(p, 1) as G, h.player_selection(p, 0) as G);
            go::copy_selection(h, selected, active);
        }
        for i in 0..20 {
            let g = h.player_group(p, i) as G;
            if !go::contains(g, old) {
                continue;
            }
            go::remove_unit(h, g, old);
            if same_player {
                go::add(h, g, new);
            }
        }
        if p == h.current_player() {
            h.post_selection();
        }
        if h.unbuilt_wall(new) {
            add_construction_site(h, p, new);
        }
        h.list_op(p, EE_UNITS_LISTS_WONDERS, ListOp::Replace(old, new));
    }
}

/// `AddConstructionSite(unit)`: into the construction sites (referenced) unless they hold it.
pub fn add_construction_site<H: PlayerBodyHost>(h: &mut H, p: u64, unit: u64) {
    if h.list_op(p, EE_UNITS_LISTS_SITES, ListOp::Has(unit)) == 0 {
        h.list_op(p, EE_UNITS_LISTS_SITES, ListOp::Add(unit));
    }
}

/// `UnselectAllUnits()`: no viewed unit, the selection emptied.
pub fn unselect_all_units<H: PlayerBodyHost>(h: &mut H, p: u64) {
    sel::update_selection(h, p, 0, true);
    let g = h.player_selection(p, 0) as G;
    go::clear(h, g);
}

/// `ClearSavedGroup(index)`: the hot-key group emptied, the interface told (index + 1).
pub fn clear_saved_group<H: PlayerBodyHost>(h: &mut H, p: u64, index: i32) {
    let g = h.player_group(p, index as i64) as G;
    go::clear(h, g);
    h.post_saved_group(index + 1);
}

/// `LoadPlayerEffects()`: the three effects loaded and recorded as the player's media.
pub fn load_player_effects<H: PlayerBodyHost>(h: &mut H, p: u64) {
    for id in PLAYER_EFFECTS {
        let media = h.graphic_effect(id);
        if media == 0 {
            continue;
        }
        h.media_load(media);
        h.list_op(p, EE_UNITS_LISTS_MEDIA, ListOp::Add(media));
    }
}

/// `UnloadPlayerEffects()`: the effects the player's media holds, unloaded.
pub fn unload_player_effects<H: PlayerBodyHost>(h: &mut H, p: u64) {
    for id in PLAYER_EFFECTS {
        let media = h.graphic_effect(id);
        if media == 0 {
            continue;
        }
        if h.list_op(p, EE_UNITS_LISTS_MEDIA, ListOp::Remove(media)) != 0 {
            h.media_unload(media);
        }
    }
}

/// `UnloadAllMedia()`: the player's media unloaded, the last first; the list emptied.
pub fn unload_all_media<H: PlayerBodyHost>(h: &mut H, p: u64) {
    for i in (0..h.list_len(p, EE_UNITS_LISTS_MEDIA)).rev() {
        let media = h.list_at(p, EE_UNITS_LISTS_MEDIA, i);
        if media != 0 {
            h.media_unload(media);
        }
    }
    h.list_clear(p, EE_UNITS_LISTS_MEDIA, false);
}

/// `KillStrandedUnits()`: each stranded unit (the last first) killed, taken from the player and released; the list
/// emptied.
pub fn kill_stranded_units<H: PlayerBodyHost>(h: &mut H, p: u64) {
    for i in (0..h.list_len(p, EE_UNITS_LISTS_STRANDED)).rev() {
        let unit = h.list_at(p, EE_UNITS_LISTS_STRANDED, i);
        if unit == 0 {
            continue;
        }
        h.kill_stranded(unit);
        h.kill_unit(p, unit);
        h.release_held_unit(unit);
    }
    h.list_clear(p, EE_UNITS_LISTS_STRANDED, false);
}

/// `RestorePatrols()`: each enabled unit waiting to repatrol (the last first) goes to the nearest point of its
/// nearest town's patrol in a new group; the list emptied (released).
pub fn restore_patrols<H: PlayerBodyHost>(h: &mut H, p: u64) {
    for i in (0..h.list_len(p, EE_UNITS_LISTS_REPATROL)).rev() {
        let unit = h.list_at(p, EE_UNITS_LISTS_REPATROL, i);
        if h.disabled(unit) {
            continue;
        }
        let town = h.nearest_town(unit);
        if town == 0 {
            continue;
        }
        let patrol = h.town_patrol(town);
        if patrol == 0 {
            continue;
        }
        let u = h.unit(unit);
        let point = h.patrol_nearest(patrol, (u.tile_x as i32, u.tile_y as i32));
        if point == 0 {
            continue;
        }
        let point_patrol = h.patrol_of(point);
        if point_patrol == 0 {
            continue;
        }
        let g = go::new(h, crate::units::group_obj::EE_UNITS_GROUP_KIND_ACTIVE, p, 0);
        // SAFETY (below): the new live group
        go::add(h, g, unit);
        h.player_groups_push(p, crate::units::group_obj::EE_UNITS_PLAYER_GROUPS_PENDING, g as u64);
        h.keep_mobile(g as u64);
        let goal = h.new_patrol_goal(point, point_patrol);
        go::clear_goal(h, g);
        go::set_goal(h, g, goal, false);
        go::with_fields_mut(g as usize as u64, |f| f.mAction = ACTION_MOVE_TO_NEXT_PATROL_POINT);
        h.plan_patrol(g as u64);
    }
    h.list_clear(p, EE_UNITS_LISTS_REPATROL, true);
}

/// `Reset()`: new selections and hot-key groups, the running groups released, the record reset, the statistics
/// cleared, an upgrade per unit class, the tech tree copied from the game's, the air traffic, the fields and the
/// events reset, the player effects loaded.
pub fn reset<H: PlayerBodyHost>(h: &mut H, p: u64) {
    let active = go::new(h, EE_UNITS_GROUP_KIND_SELECTED, p, 0);
    h.set_active(p, active as u64);
    let selected = go::new(h, EE_UNITS_GROUP_KIND_SELECTED, p, 0);
    h.set_selected(p, selected as u64);
    for i in 0..20 {
        let g = go::new(h, EE_UNITS_GROUP_KIND_SAVED, p, i + 1);
        h.set_hot_key(p, g as u64, i as usize);
    }
    go::release_running(h, p);
    go::clear_selections(h, p);
    drop_viewed(h, p);
    h.reset_record(p);
    h.clear_statistics(p);
    h.copy_statistics_name(p);
    h.store_player_table(p);
    let classes = h.unit_class_count();
    h.upgrades_resize(p, classes);
    for c in 0..h.unit_class_count() {
        h.create_upgrade(p, c);
    }
    h.create_tech_tree(p);
    h.tech_copy(p);
    for a in 0..4 {
        let atc = h.atc_new();
        h.atc_set(p, atc, a);
    }
    let citizens = h.world_long(WORLD_STARTING_CITIZENS) as i32;
    let mining = h.world_long(WORLD_GATHERERS_MAX) as i32;
    h.reset_fields(p, citizens, mining);
    h.healed_clear(p);
    h.clear_events(p, true);
    h.reset_trade_and_buildings(p);
    load_player_effects(h, p);
}

/// The towns' (`towns`) or the herds' `EEDeletePointers`: each area deleted in order, then the list cleared.
fn delete_areas<H: PlayerBodyHost>(h: &mut H, p: u64, towns: bool) {
    let list = if towns { EE_UNITS_LISTS_TOWNS } else { EE_UNITS_LISTS_HERDS };
    for i in 0..h.list_len(p, list) {
        let area = h.list_at(p, list, i);
        if towns {
            h.delete_town(area);
        } else {
            h.delete_herd(area);
        }
    }
    h.list_clear(p, list, false);
}

/// The private lists, the towns, the herds, the off-map records and the patrols dropped (the destructor's and
/// `Clear`'s middle; `destroying`: the destructor's order, the repatrol list after the towns).
fn drop_areas<H: PlayerBodyHost>(h: &mut H, p: u64, destroying: bool) {
    delete_areas(h, p, true);
    if destroying {
        h.list_clear(p, EE_UNITS_LISTS_REPATROL, true);
        delete_areas(h, p, false);
    } else {
        delete_areas(h, p, false);
        h.list_clear(p, EE_UNITS_LISTS_REPATROL, true);
    }
    h.clear_off_map(p);
    h.list_clear(p, EE_UNITS_LISTS_PATROLS, true);
}

/// `~EEPlayer()`: the groups, the construction sites, the viewed units, the doppelgangers, the media, the tech tree,
/// the air traffic, the upgrades, the areas, the containers, the effects and the Rust objects released.
pub fn destroy<H: PlayerBodyHost>(h: &mut H, p: u64) {
    go::release_running(h, p);
    h.clear_events(p, false);
    go::release_others(h, p);
    h.list_clear(p, EE_UNITS_LISTS_SITES, true);
    drop_viewed(h, p);
    let sv = h.selected_viewed(p);
    if sv != 0 {
        h.release_held_unit(sv);
        h.set_selected_viewed(p, 0);
    }
    h.unregister_doppelgangers(p);
    h.release_player_media(p);
    h.tech_delete(p);
    h.tech_null(p);
    for a in 0..4 {
        h.atc_delete(p, a);
        h.atc_set(p, 0, a);
    }
    for c in 0..h.unit_class_count() {
        h.destroy_upgrade(p, c);
    }
    h.upgrades_clear(p);
    drop_areas(h, p, true);
    h.list_clear(p, EE_UNITS_LISTS_WONDERS, true);
    h.list_clear(p, EE_UNITS_LISTS_SITES, true);
    unload_player_effects(h, p);
    h.destroy_lists(p);
}

/// `Clear()`: the doppelgangers, the running groups, the selection and hot-key groups, the viewed unit, the events,
/// the areas and the patrols, then `RTSPlayer::Clear`.
pub fn clear<H: PlayerBodyHost>(h: &mut H, p: u64) {
    h.unregister_doppelgangers(p);
    go::release_running(h, p);
    go::clear_selections(h, p);
    drop_viewed(h, p);
    h.clear_events(p, true);
    drop_areas(h, p, false);
}

/// The player's units from `mFirstUnit` by `mNext`, each `mNext` read after `f` ran on the unit.
fn each_unit<H: PlayerBodyHost>(h: &mut H, p: u64, mut f: impl FnMut(&mut H, u64)) {
    let mut u = h.next_player_unit(p, 0);
    while u != 0 {
        f(h, u);
        u = h.next_player_unit(p, u);
    }
}

/// The load pass performs the HUD operation between restoring towns and sites.
/// No player or world borrow crosses that boundary.
#[must_use = "finish restoring the player's sites, groups, events and technologies"]
pub struct PlayerRepair {
    player: u64,
    version: (u32, u32),
    air_traffic: i32,
    blink: bool,
}

/// Rebuild the base player, patrols, air traffic and towns after applying civilization effects.
pub fn begin_repair<H: PlayerBodyHost>(h: &mut H, p: u64, version: (u32, u32)) -> PlayerRepair {
    let mut result: i32 = OK;
    h.rts_repair(p, version);
    let mut i = 0;
    while i < h.list_len(p, EE_UNITS_LISTS_PATROLS) {
        let g = h.list_at(p, EE_UNITS_LISTS_PATROLS, i);
        h.patrol_repair(g);
        i += 1;
    }
    for a in 0..4 {
        result = h.atc_repair(p, a);
    }
    h.list_clear(p, EE_UNITS_LISTS_LOADED_IDS, false);
    if h.player_id(p) >= 1 && !h.make_saved_towns(p) {
        let live = h.has_live_state(version);
        each_unit(h, p, |h, u| {
            let v = h.unit(u);
            if v.complex != 0 && !(live && v.land_building && !v.built && v.unit_type != TYPE_FARM) {
                h.add_to_town(p, v.complex);
            }
        });
    }
    PlayerRepair { player: p, version, air_traffic: result, blink: h.has_civ_points(p) }
}

impl PlayerRepair {
    pub fn needs_blink(&self) -> bool {
        self.blink
    }

    /// The blink result replaces the last air traffic result when present.
    /// That status gates active selection repair. The event result is returned.
    pub fn finish<H: PlayerBodyHost>(self, h: &mut H, blink_result: Option<i32>) -> i32 {
        debug_assert_eq!(self.blink, blink_result.is_some());
        let p = self.player;
        let version = self.version;
        let (first, second) = version;
        let mut result = blink_result.unwrap_or(self.air_traffic);
        for (list, container) in
            [(EE_UNITS_LISTS_SITE_IDS, EE_UNITS_LISTS_SITES), (EE_UNITS_LISTS_WONDER_IDS, EE_UNITS_LISTS_WONDERS)]
        {
            let mut j = 0;
            while j < h.list_len(p, list) {
                let id = h.list_at(p, list, j);
                let unit = h.world_unit(id as i32 as i64);
                if unit != 0 && h.unit(unit).has_tile_node {
                    let complex = h.unit(unit).complex;
                    h.list_op(p, container, ListOp::Add(complex));
                }
                j += 1;
            }
            h.list_clear(p, list, false);
        }
        h.recount_population(p);
        if result == OK {
            let g = h.player_selection(p, 0) as G;
            go::repair_pointers(h, g);
        }
        for i in 0..20 {
            let g = h.player_group(p, i) as G;
            go::repair_pointers(h, g);
        }
        let mut i = 0;
        while i < h.list_len(p, EE_UNITS_LISTS_HERDS) {
            let herd = h.list_at(p, EE_UNITS_LISTS_HERDS, i);
            h.herd_repair(herd, version);
            i += 1;
        }
        h.register_herds(p);
        result = h.events_repair(p, version);
        h.requeue(p);
        let (selected, active) = (h.player_selection(p, 1) as G, h.player_selection(p, 0) as G);
        go::copy_selection(h, selected, active);
        let capitols = h.capitols(p);
        h.allow_tech(p, TECH_CAPITOL, capitols == 0);
        if h.tech_obsolete(p, TECH_SETTLEMENT) {
            let capitols = h.capitols(p);
            h.allow_tech(p, TECH_TOWN_CENTER, capitols > 0);
        } else {
            let capitols = h.capitols(p);
            h.allow_tech(p, TECH_SETTLEMENT, capitols > 0);
            h.allow_tech(p, TECH_TOWN_CENTER, false);
        }
        h.apply_saved_towns(p);
        let live = h.has_live_state(version);
        for t in (0..h.list_len(p, EE_UNITS_LISTS_TOWNS)).rev() {
            let town = h.list_at(p, EE_UNITS_LISTS_TOWNS, t);
            if town != 0 && h.town_patrol(town) == 0 && !(live && h.adopt_town_patrol(p, town)) {
                h.town_refresh(town);
            }
        }
        if first == 0 && second < 0xd7 {
            each_unit(h, p, |h, u| {
                h.restore_off_map(p, u);
            });
        } else {
            h.repair_off_map(p);
        }
        h.recount_heroes(p);
        result
    }
}

// ---- the second batch (the groups lane, round 2): the sight pulse, the map restrictions, the camouflage power, the
// construction site and team searches, the citizens' passability, the class button swap, the terrain's visibility,
// the patrol search, the damage, the tech tree's reset, the complex-unit walk and the constructors

/// `kTechDock`, `kTechNavyYard`, `kTechLighthouseOfAlexandria`, `kTechHurricane` (off on a waterless map)
const WATER_TECHS: [i64; 4] = [2023, 10007, 3047, 1022];
/// `kTechSpaceDock`, `kTechSpaceTurret`, `kTechMeteorStorm`, `kTechOrbitalSpaceStation` (off off a space map)
const SPACE_TECHS: [i64; 4] = [15000, 15009, 1089, 15029];
/// `kUnitTypeDock`, `kUnitTypeSpaceDock` (the Ctrl+D selection's unit type)
const TYPE_DOCK: i32 = 0x24;
const TYPE_SPACE_DOCK: i32 = 0x2d8;
/// `kUnitTypeCitizen`
const TYPE_CITIZEN: i64 = 0x20;
/// `kActionIdle`
#[cfg(not(test))]
const ACTION_IDLE: i64 = 5000;
/// `kWorldCamouflageTiming`
const WORLD_CAMOUFLAGE_TIMING: i64 = 85;

/// `PulseSight(by id, sight, id)`: the unit of the id (or every placed unit of type `id`) shows `sight` around it
/// for a moment (its sight raised by the difference to its line of sight, on, then back to 0, on).
pub fn pulse_sight<H: PlayerBodyHost>(h: &mut H, p: u64, by_id: bool, sight: f32, id: i32) {
    let mut units = Vec::new();
    if by_id {
        if h.world_unit(id as i64) != 0 {
            units.push(h.world_unit(id as i64));
        }
    } else {
        each_unit(h, p, |h, u| {
            let v = h.unit(u);
            if v.has_tile_node && v.unit_type == id as i64 {
                units.push(u);
            }
        });
    }
    for u in units {
        let los = h.line_of_sight(u);
        let s = sight - los;
        h.complex_sight_off(u);
        h.set_sight(u, s);
        h.sight_on(u);
        h.complex_sight_off(u);
        h.sight_zero(u);
        h.sight_on(u);
    }
}

/// `ApplyMapRestrictions()`: the local player loses the Ctrl+D hot key; a waterless map forbids the water
/// technologies (else the local player's Ctrl+D selects its docks), a map off space the space ones (else its space
/// docks).
/// Consume in order. Yield the local shortcut removal before any tech changes,
/// then each permitted binding before checking the next map restriction.
pub fn apply_map_restrictions<H: PlayerBodyHost>(h: &mut H, p: u64) -> impl Iterator<Item = Option<i32>> + '_ {
    let local = h.is_local(p);
    let restrictions = [
        (H::waterless as fn(&mut H, u64) -> bool, WATER_TECHS, TYPE_DOCK),
        (H::excludes_space_docks, SPACE_TECHS, TYPE_SPACE_DOCK),
    ];
    local.then_some(None).into_iter().chain(restrictions.into_iter().filter_map(move |(forbid, techs, dock)| {
        if forbid(h, p) {
            for t in techs {
                h.allow_tech(p, t, false);
            }
            None
        } else {
            h.is_local(p).then_some(Some(dock))
        }
    }))
}

/// The camouflage power's unit set (0 without the power or its set).
fn camouflage_set<H: PlayerBodyHost>(h: &mut H, p: u64) -> u64 {
    if !h.has_camouflage(p) {
        return 0;
    }
    h.camouflage_set(p)
}

/// `EnableCamouflagePower()` (`on`) / `DisableCamouflagePower()`: with the power, each complex unit of its set gets
/// the cloak timer when idle (on), or is uncloaked and made uncloakable with its timers cleared (off).
pub fn camouflage<H: PlayerBodyHost>(h: &mut H, p: u64, on: bool) {
    let set = camouflage_set(h, p);
    if set == 0 {
        return;
    }
    each_unit(h, p, |h, u| {
        let Some(c) = h.camouflage_target(p, set, u, on) else { return };
        if on {
            let timing = h.world_long(WORLD_CAMOUFLAGE_TIMING);
            h.set_camouflage_timer(c, timing);
        } else {
            h.cloakable_off(c);
            h.cloaked_off(c);
            h.set_camouflage_timer(c, 0);
            h.clear_u32c(c);
        }
    });
}

fn distance_squared(a: (i32, i32), b: (i32, i32)) -> i32 {
    let (dx, dy) = (a.0.wrapping_sub(b.0), a.1.wrapping_sub(b.1));
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// `GetNearestConstructionSite(unit)`: the first nearest site within a squared distance below 100 (0 none).
pub fn nearest_construction_site<H: PlayerBodyHost>(h: &mut H, p: u64, unit: u64) -> u64 {
    let mut result = 0;
    let mut best: i32 = 100;
    let center = h.unit_tile(unit);
    for i in 0..h.list_len(p, EE_UNITS_LISTS_SITES) {
        let site = h.list_at(p, EE_UNITS_LISTS_SITES, i);
        let d = distance_squared(center, h.unit_tile(site));
        if d < best {
            result = site;
            best = d;
        }
    }
    result
}

/// `GetCitizenPassability()`: the citizens' terrain mask as passability flags (1 land 4, 0x200 1, 2 2, 0x1000 8).
pub fn citizen_passability<H: PlayerBodyHost>(h: &mut H, p: u64) -> i32 {
    let stats = h.class_stats(p, TYPE_CITIZEN);
    let mut result = 0;
    if stats != 0 {
        let flags = h.terrain_mask(stats);
        if flags & 1 != 0 {
            result = 4;
        }
        if flags & 0x200 != 0 {
            result |= 1;
        }
        if flags & 2 != 0 {
            result |= 2;
        }
        if flags & 0x1000 != 0 {
            result |= 8;
        }
    }
    result
}

/// `GetTeamIndex()`: the first team holding the player's id (0 none).
pub fn team_index<H: PlayerBodyHost>(h: &mut H, p: u64) -> i64 {
    let id = h.player_id(p);
    h.team_of(p, id)
}

/// `SwapClassButtonMedia(class, first, second)`: a human player whose class's buttons are loaded releases the
/// first button and acquires the second.
pub fn swap_class_button_media<H: PlayerBodyHost>(h: &mut H, p: u64, class: i64, first: u64, second: u64) {
    let stats = h.class_stats(p, class);
    if stats == 0 || h.button_loads(stats) <= 0 || !h.is_human(p) {
        return;
    }
    if first != 0 {
        h.button_release(first);
    }
    if second != 0 {
        h.button_acquire(second);
    }
}

pub(super) fn copy_visibility(map: &mut crate::world::Map, index: usize) {
    let size = map.size() as u32;
    for x in 0..size {
        for y in 0..size {
            if let Some(tile) = map.tile(i64::from(x), i64::from(y)) {
                let count = tile.visibility(index) as u16;
                map.terrain.set_tile_reference_count(x, y, count);
            }
        }
    }
}

#[test]
fn visibility_copies_the_selected_players_byte_and_skips_grid_holes() {
    let mut map = crate::world::Map::new(1.0);
    map.rts.mSize = 4;
    map.rts.mU19561C = 4;
    map.reserve_tiles(16);
    map.reset_grid(16);
    let (index, _) = map.take_next_tile(2.5).unwrap();
    map.set_grid_slot(1, 2, Some(index));
    map.tile_mut(1, 2).unwrap().set_visibility_word(1, 0x1234_abcd);
    map.terrain.create_flat_mesh(4, 4);
    map.terrain.set_tile_reference_count(2, 1, 91);
    copy_visibility(&mut map, 3);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0x34);
    assert_eq!(map.terrain.tile(2, 1).reference_count, 91);
    copy_visibility(&mut map, 2);
    assert_eq!(map.terrain.tile(1, 2).reference_count, 0xcd);
}

/// Copy visibility to the published terrain in column order under a single map borrow.
pub fn refresh_terrain_visibility<H: PlayerBodyHost>(h: &mut H, p: u64) {
    h.refresh_visibility(p);
}

/// `GetPatrolGroup(id)`: the first patrol group of the id (0 none).
pub fn patrol_group<H: PlayerBodyHost>(h: &mut H, p: u64, id: u64) -> u64 {
    let mut i = 0;
    while i < h.list_len(p, EE_UNITS_LISTS_PATROLS) {
        let g = h.list_at(p, EE_UNITS_LISTS_PATROLS, i);
        if h.patrol_id(g) == id {
            return g;
        }
        i += 1;
    }
    0
}

/// `DamageTaken(from, amount, unit)`: the damage counted against its player; an enemy's puts the player in combat.
pub fn damage_taken<H: PlayerBodyHost>(h: &mut H, p: u64, from: i64, amount: i64) {
    h.record_damage(p, (from as usize, amount as i32));
    if from == 0 {
        return;
    }
    if h.is_enemy_attacker(p, from as usize) {
        h.set_combat(p, 2);
    }
}

/// `ResetTechTree()`: the game's tree copied in and bound to the player, the population bonus and tribute fee reset.
pub fn reset_tech_tree<H: PlayerBodyHost>(h: &mut H, p: u64) {
    h.tech_copy(p);
    let id = h.player_id(p);
    h.tech_set_index(p, id);
    h.tech_set_player(p);
    h.reset_economy(p);
}

/// `GetNextComplexUnit(unit)`: the next unit after `unit` (the first for 0) with a complex unit, its complex unit (0
/// at the end, or for a player whose last unit is none).
pub fn next_complex_unit<H: PlayerBodyHost>(h: &mut H, p: u64, unit: u64) -> u64 {
    let mut result = 0;
    let mut u = unit;
    if h.last_unit(p) != 0 {
        if u == 0 {
            u = h.next_player_unit(p, 0);
            result = h.complex_of(u);
        }
        while u != 0 && result == 0 {
            u = h.next_player_unit(p, u);
            if u != 0 {
                result = h.complex_of(u);
            }
        }
    }
    result
}

/// The constructors' members (`named`: `EEPlayer(name, id)`, which binds the tech tree to player id `id` after
/// `Reset`).
pub fn construct<H: PlayerBodyHost>(h: &mut H, p: u64, named: bool, id: i64) {
    h.set_viewed(p, 0);
    h.set_selected_viewed(p, 0);
    h.initialize_lists(p);
    reset(h, p);
    if named {
        h.tech_set_index(p, id);
        h.tech_set_player(p);
    }
    h.clear_controllers(p);
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::tech::tree_objects as to;
    use crate::units::{group_host::GameGroups, group_obj::GroupHost};
    use crate::units::{
        player::{self, with_player, with_player_mut, PlayerQuery},
        player_events, player_lists, player_native as native, player_objects as po, player_rest, player_units,
        player_upgrades, rec, unit_calls as vc, upgrade_media,
    };

    fn reset_queues(p: &mut crate::world::Player) {
        p.fields.mQueued.map.clear();
        p.fields.mWonderState.counts.clear();
        p.fields.mWonderState.powers.clear();
    }

    // Return only stable IDs to tree operations, which may call back into the player.
    fn tech_tree(player: u64) -> Option<(&'static to::TreeBodies, usize, i32)> {
        let tb = to::tree_bodies()?;
        let (tree, index) = with_player(player, |p| (to::tree_raw(p.objects.mTechnologies), p.raw_id() as i32))?;
        Some((tb, tree, index))
    }
    #[derive(Default)]
    struct Restrictions {
        waterless: bool,
        not_space: bool,
    }
    struct MapTraits;
    impl PlayerQuery for MapTraits {
        type Output = Restrictions;
        fn read(self, w: &crate::World, _: u64) -> Self::Output {
            let Some(map) = crate::world::WorldView::from_world(w).and_then(|v| v.map()) else {
                return Restrictions::default();
            };
            Restrictions {
                waterless: map.fields().get().mMapCharacteristics & 2 == 2,
                not_space: !map.as_map().terrain.is_space_map(),
            }
        }
    }
    struct TeamIndex(u32);
    impl PlayerQuery for TeamIndex {
        type Output = i64;
        fn read(self, w: &crate::World, _: u64) -> i64 {
            use crate::app::teams_ffi::{contains_in, count_in};
            (0..count_in(w)).find(|&index| contains_in(w, index, self.0)).unwrap_or(0) as i64
        }
    }
    struct Attacker(usize);
    impl PlayerQuery for Attacker {
        type Output = bool;
        fn read(self, w: &crate::World, player: u64) -> bool {
            let Some(world) = crate::world::WorldView::from_world(w) else { return false };
            let attacker = world.player_in(w, self.0);
            if attacker.as_ref().is_some_and(|other| other.handle() == player) {
                return false;
            }
            let index = attacker.map_or(0, |other| other.id()) as usize;
            w.player_by_handle(player).is_some_and(|p| p.saved.mEnemies[index] as i64 != 0)
        }
    }
    struct CamouflageUnits;
    impl PlayerQuery for CamouflageUnits {
        type Output = u64;
        fn read(self, w: &crate::World, _: u64) -> u64 {
            // The power table also has entries for unloaded slots.
            let id = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32;
            let index = (id - crate::tech::civ::POWER_FIRST) as usize;
            w.civ_tables
                .powers
                .get(index)
                .map_or(0, |power| crate::app::unit_sets::set_handle_in(w, power.mUnitSet as u32 as usize))
        }
    }
    struct CamouflageMember {
        unit: u64,
        set: u64,
        on: bool,
    }
    impl PlayerQuery for CamouflageMember {
        type Output = Option<u64>;
        fn read(self, w: &crate::World, _: u64) -> Self::Output {
            let unit = crate::world::UnitView::from_world_handle(w, self.unit)?;
            let complex = unit.complex_unit_handle_in(w);
            if complex == 0 {
                return None;
            }
            let kind = unit.class_in(w).map_or(0, |c| c.unit_type() as u32);
            if !crate::app::unit_sets::contains_handle_in(w, self.set, kind) {
                return None;
            }
            if self.on && crate::world::UnitView::from_world_handle(w, complex)?.command_type() as i64 != ACTION_IDLE {
                return None;
            }
            Some(complex)
        }
    }
    struct OldSaveOffMap(u64);
    impl PlayerQuery for OldSaveOffMap {
        type Output = Option<player_lists::OffMapOp>;
        fn read(self, w: &crate::World, _: u64) -> Self::Output {
            let u = rec::unit_in(w, self.0)?;
            let x = u.rts.mTileX as i32;
            if x != OFF_MAP {
                return None;
            }
            let time = crate::world::WorldView::from_world(w)?.game_time() as u32;
            Some(player_lists::OffMapOp::Add { unit: self.0, x, y: u.rts.mTileY as i32, time })
        }
    }
    impl PlayerBodyHost for GameGroups {
        fn delete_town(&mut self, town: u64) {
            crate::cp::town_game::delete_town(town);
        }
        fn delete_herd(&mut self, herd: u64) {
            crate::cp::herd_game::delete_herd(herd);
        }
        fn retain_view(&mut self, unit: u64) {
            self.reference_unit(unit);
        }
        fn release_held_unit(&mut self, unit: u64) {
            self.dereference_unit(unit);
        }
        fn set_viewed(&mut self, player: u64, unit: u64) {
            self.set_viewed_unit(player, unit);
        }
        fn set_active(&mut self, player: u64, group: u64) {
            with_player_mut(player, |p| p.objects.mActiveGroup = po::SelectedGroupHandle::from_raw(group as usize));
        }
        fn set_selected(&mut self, player: u64, group: u64) {
            with_player_mut(player, |p| p.objects.mSelectedGroup = po::SelectedGroupHandle::from_raw(group as usize));
        }
        fn set_hot_key(&mut self, player: u64, group: u64, slot: usize) {
            with_player_mut(player, |p| p.objects.mGroups[slot] = po::GroupHandle::from_raw(group as usize));
        }
        fn set_executing_local(&mut self, local: bool) {
            rec::with_world_fields_mut(|w| w.mExecutingLocalSelection = local);
        }
        fn selected_viewed(&mut self, player: u64) -> u64 {
            with_player(player, |p| p.objects.mSelectedViewedUnit.raw() as u64).unwrap_or_default()
        }
        fn set_selected_viewed(&mut self, player: u64, unit: u64) {
            with_player_mut(player, |p| p.objects.mSelectedViewedUnit = po::RtsUnitHandle::from_raw(unit as usize));
        }
        fn next_complex(&mut self, player: u64, previous: u64) -> u64 {
            next_complex_unit(self, player, previous)
        }
        fn unbuilt_wall(&mut self, unit: u64) -> bool {
            rec::with_unit_class(unit, |u, c| c.fields.mIsWall && !u.complex.mIsBuilt).unwrap_or(false)
        }
        fn unregister_doppelgangers(&mut self, player: u64) {
            use crate::units::dm_body;
            dm_body::game::ee_units_dm_body(dm_body::EE_UNITS_DM_DO_UNREGISTER_PLAYER, native::ptr(player), 0, 0, 0);
        }
        fn clear_events(&mut self, player: u64, owned: bool) {
            player_events::player_call(
                player,
                if owned { player } else { 0 },
                player_events::EE_UNITS_EVENTS_CLEAR,
                0.0,
            );
        }
        fn clear_statistics(&mut self, player: u64) {
            with_player_mut(player, po::clear_statistics);
        }
        fn copy_statistics_name(&mut self, player: u64) {
            with_player_mut(player, |pl| {
                pl.statistics.mName.assign(&pl.names.mName);
            });
        }
        fn store_player_table(&mut self, player: u64) {
            crate::units::us_fill::game::ee_units_store_player_table(player);
        }
        fn unit_class_count(&mut self) -> usize {
            player_upgrades::class_slot(0, 0).count
        }
        fn upgrades_resize(&mut self, player: u64, size: usize) {
            player_upgrades::resize(player, size);
        }
        fn create_upgrade(&mut self, player: u64, index: usize) {
            let class = player_upgrades::class_slot(index, 0).handle;
            let upgrade = if class == 0 { 0 } else { upgrade_media::game::create_upgrade(class) };
            with_player_mut(player, |pl| pl.objects.upgrades[index] = upgrade).expect("live player");
        }
        fn destroy_upgrade(&mut self, player: u64, index: usize) {
            let upgrade = player_upgrades::at(player, index);
            if upgrade != 0 {
                upgrade_media::game::destroy_upgrade(upgrade);
            }
        }
        fn upgrades_clear(&mut self, player: u64) {
            player_upgrades::clear(player);
        }
        fn create_tech_tree(&mut self, player: u64) {
            if let Some(tb) = to::tree_bodies() {
                let tree = (tb.new)();
                with_player_mut(player, |pl| pl.objects.mTechnologies = crate::ids::TechTreeId::from_raw(tree as u64));
            }
        }
        fn tech_copy(&mut self, player: u64) {
            if let Some((tb, tree, _)) = tech_tree(player) {
                (tb.copy_global)(tree);
            }
        }
        fn tech_delete(&mut self, player: u64) {
            if let Some((tb, tree, _)) = tech_tree(player) {
                (tb.delete)(tree);
            }
        }
        fn tech_null(&mut self, player: u64) {
            with_player_mut(player, |pl| {
                pl.objects.mTechnologies = None;
            });
        }
        fn atc_new(&mut self) -> u64 {
            crate::units::atc::ee_units_atc_new_game().to_raw()
        }
        fn atc_set(&mut self, player: u64, control: u64, index: usize) {
            with_player_mut(player, |pl| {
                pl.objects.mAirTraffic[index] = crate::ids::AtcId::from_raw(control);
            });
        }
        fn atc_delete(&mut self, player: u64, index: usize) {
            if let Some(id) = with_player(player, |p| p.objects.mAirTraffic[index]).flatten() {
                crate::units::atc::delete(id);
            }
        }
        fn atc_repair(&mut self, player: u64, index: usize) -> i32 {
            with_player(player, |p| p.objects.mAirTraffic[index])
                .flatten()
                .map_or(0, |id| crate::units::atc::host_repair_pointers(id) as i32)
        }
        fn world_long(&mut self, row: i64) -> i64 {
            ee_data::tables::ee_data_world_entry(row as u32).mLongValue as u32 as i64
        }
        fn healed_clear(&mut self, player: u64) {
            with_player_mut(player, |pl| {
                pl.objects.mHealedUnitSet = po::UnitSetHandle::NONE;
            });
        }
        fn graphic_effect(&mut self, id: i64) -> u64 {
            crate::units::host_fwd::graphic_effect(id as u32) as u64
        }
        fn media_load(&mut self, media: u64) {
            upgrade_media::object_media(media as usize, true);
        }
        fn media_unload(&mut self, media: u64) {
            upgrade_media::object_media(media as usize, false);
        }
        fn rts_repair(&mut self, player: u64, version: (u32, u32)) {
            player_units::repair_pointers(player, version);
        }
        fn make_saved_towns(&mut self, player: u64) -> bool {
            with_player(player, crate::world::Player::raw_id)
                .is_some_and(|id| crate::units::town_save::repair(player, id, false))
        }
        fn apply_saved_towns(&mut self, player: u64) {
            if let Some(id) = with_player(player, crate::world::Player::raw_id) {
                crate::units::town_save::repair(player, id, true);
            }
        }
        fn next_player_unit(&mut self, player: u64, previous: u64) -> u64 {
            player_units::next(player, previous)
        }
        fn has_live_state(&mut self, version: (u32, u32)) -> bool {
            crate::save_versions::EESaveHasLiveState(version.0, version.1)
        }
        fn add_to_town(&mut self, player: u64, unit: u64) {
            if let Some(refs) = player::refs_of(player) {
                crate::units::player_areas::run_areas(&refs, 0, unit as i64);
            }
        }
        fn has_civ_points(&mut self, player: u64) -> bool {
            po::with_player_civ(player, |_, civ| !civ.mNoPointsAdded && civ.mAvailablePoints != 0).unwrap_or(false)
        }
        fn recount_population(&mut self, player: u64) {
            if let Some(refs) = player::refs_of(player) {
                player_units::run_units(&refs, 4, 0, (false, false));
            }
        }
        fn recount_heroes(&mut self, player: u64) {
            if let Some(refs) = player::refs_of(player) {
                player_units::run_units(&refs, 5, 0, (false, false));
            }
        }
        fn herd_repair(&mut self, herd: u64, version: (u32, u32)) {
            crate::cp::herd_game::repair_pointers(herd, version.0, version.1);
        }
        fn register_herds(&mut self, player: u64) {
            player_rest::register(&mut player_rest::game::Game, player, 1);
        }
        fn events_repair(&mut self, player: u64, version: (u32, u32)) -> i32 {
            let _ = version;
            player_events::player_call(player, player, player_events::EE_UNITS_EVENTS_REPAIR, 0.0);
            0
        }
        fn requeue(&mut self, player: u64) {
            if let Some(refs) = player::refs_of(player) {
                player::requeue(&refs);
            }
        }
        fn capitols(&mut self, player: u64) -> i64 {
            with_player(player, |pl| pl.saved.mNumCapitols as i64).unwrap_or_default()
        }
        fn tech_obsolete(&mut self, player: u64, tech: i64) -> bool {
            tech_tree(player).is_some_and(|(_, tree, _)| {
                to::is_obsolete(to::tree_get(tree, tech as i32).expect("the tree's tech node"))
            })
        }
        fn allow_tech(&mut self, player: u64, tech: i64, allowed: bool) {
            if let Some((_, tree, _)) = tech_tree(player) {
                let node = to::tree_get(tree, tech as i32).expect("the tree's tech node");
                to::with_node_mut(node, |n| n.mIsAllowed = allowed);
            }
        }
        fn town_refresh(&mut self, town: u64) {
            native::refresh_town(town);
        }
        fn release_player_media(&mut self, player: u64) {
            unload_all_media(self, player);
        }
        fn disabled(&mut self, unit: u64) -> bool {
            rec::with_unit(unit, |u| u.complex.mIsDisabled).unwrap_or(false)
        }
        fn nearest_town(&mut self, unit: u64) -> u64 {
            crate::units::cu_body::game::run_body(
                crate::units::cu_world::EE_UNITS_CU_DO_FIND_NEAREST_TOWN,
                unit,
                (0, 0, 0),
            ) as u64
        }
        fn patrol_nearest(&mut self, patrol: u64, tile: (i32, i32)) -> u64 {
            crate::units::patrol_group::ee_units_pg_nearest(patrol, tile) as u64
        }
        fn patrol_of(&mut self, unit: u64) -> u64 {
            rec::with_unit(unit, |u| u.complex.mPatrolGroup.map_or(0, crate::ids::PatrolGroupId::to_raw))
                .unwrap_or_default()
        }
        fn new_patrol_goal(&mut self, point: u64, patrol: u64) -> u64 {
            crate::units::goal_calls::ee_units_goal_new_io(
                9,
                true,
                crate::units::rust_goal::EE_UNITS_GOAL_NEW_PATROL,
                patrol,
                point,
                None,
            ) as u64
        }
        fn keep_mobile(&mut self, group: u64) {
            crate::units::ag_host::ee_units_ag_keep_mobile(group);
        }
        fn plan_patrol(&mut self, group: u64) {
            crate::units::ag_host::ee_units_ag_plan(group);
        }
        fn kill_stranded(&mut self, unit: u64) {
            vc::game::call(vc::EE_UNITS_VC_KILL, unit, [0; 4]);
        }
        fn kill_unit(&mut self, player: u64, unit: u64) {
            player_units::kill_unit(player, unit, false);
        }
        fn town_patrol(&mut self, town: u64) -> u64 {
            crate::astar::objects::town_fields_get(town)
                .and_then(|t| t.mPatrolGroup)
                .map_or(0, crate::ids::PatrolGroupId::to_raw)
        }
        fn restore_off_map(&mut self, player: u64, unit: u64) {
            if let Some(entry) = OldSaveOffMap(unit).query(player) {
                player_lists::player_off_map(player, entry);
            }
        }
        fn line_of_sight(&mut self, unit: u64) -> f32 {
            rec::with_unit_upgrade(unit, |u| u.fields.mLineOfSight).unwrap_or_default()
        }
        fn complex_sight_off(&mut self, unit: u64) {
            vc::game::call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, rec::complex_handle(unit), [0; 4]);
        }
        fn set_sight(&mut self, unit: u64, value: f32) {
            native::PlayerEdit::Sight { unit, value: Some(value) }.apply();
        }
        fn sight_zero(&mut self, unit: u64) {
            native::PlayerEdit::Sight { unit, value: None }.apply();
        }
        fn sight_on(&mut self, unit: u64) {
            vc::game::call(vc::EE_UNITS_VC_SIGHT_ON_HERE, unit, [0; 4]);
        }
        fn is_local(&mut self, player: u64) -> bool {
            crate::units::cu_view::current_player() == Some(player)
        }
        fn waterless(&mut self, player: u64) -> bool {
            MapTraits.query(player).waterless
        }
        fn excludes_space_docks(&mut self, player: u64) -> bool {
            MapTraits.query(player).not_space
        }
        fn has_camouflage(&mut self, player: u64) -> bool {
            crate::units::player_civ::has_power(
                player as usize,
                crate::tech_consts::EECivPowerID::kCivPowerCamouflage as i32,
            )
        }
        fn camouflage_set(&mut self, player: u64) -> u64 {
            CamouflageUnits.query(player)
        }
        fn camouflage_target(&mut self, player: u64, set: u64, unit: u64, on: bool) -> Option<u64> {
            CamouflageMember { unit, set, on }.query(player)
        }
        fn set_camouflage_timer(&mut self, unit: u64, timer: i64) {
            native::edit_unit(unit, |u| u.complex.mCamouflageTimer = timer as _);
        }
        fn cloakable_off(&mut self, unit: u64) {
            player_rest::game::ee_units_cloak_chain(unit, 0, false);
        }
        fn cloaked_off(&mut self, unit: u64) {
            player_rest::game::ee_units_cloak_chain(unit, 1, false);
        }
        fn clear_u32c(&mut self, unit: u64) {
            native::edit_unit(unit, |u| u.complex.mU32C = 0);
        }
        fn unit_tile(&mut self, unit: u64) -> (i32, i32) {
            rec::with_unit(unit, |u| (u.rts.mTileX as i32, u.rts.mTileY as i32)).unwrap_or_default()
        }
        fn class_stats(&mut self, player: u64, class: i64) -> u64 {
            player_upgrades::class_slot(class as u32 as usize, player).upgrade
        }
        fn terrain_mask(&mut self, stats: u64) -> i64 {
            rec::with_stats(stats, |s| s.fields().get().mTerrainMask as i64).unwrap_or_default()
        }
        fn team_of(&mut self, player: u64, id: i64) -> i64 {
            TeamIndex(id as u32).query(player)
        }
        fn button_loads(&mut self, stats: u64) -> i32 {
            rec::with_stats(stats, |s| s.fields().get().mButtonLoadCount as i32).unwrap_or_default()
        }
        fn is_human(&mut self, player: u64) -> bool {
            use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
            kind_of(player) == EeUnitsPlayerKindTag::Human
        }
        fn button_release(&mut self, button: u64) {
            crate::world::unit_class_fields::ButtonHandle::from_raw(button as usize).load_media(false);
        }
        fn button_acquire(&mut self, button: u64) {
            crate::world::unit_class_fields::ButtonHandle::from_raw(button as usize).load_media(true);
        }
        fn refresh_visibility(&mut self, player: u64) {
            native::PlayerEdit::TerrainVisibility { player }.apply();
        }
        fn record_damage(&mut self, player: u64, (attacker, amount): (usize, i32)) {
            with_player_mut(player, |pl| pl.fields.mDamageFrom[attacker] += amount);
        }
        fn is_enemy_attacker(&mut self, player: u64, from: usize) -> bool {
            Attacker(from).query(player)
        }
        fn set_combat(&mut self, player: u64, state: i64) {
            with_player_mut(player, |pl| {
                pl.saved.mCombatState = state as _;
            });
        }
        fn tech_set_index(&mut self, player: u64, id: i64) {
            if let Some((_, tree, _)) = tech_tree(player) {
                to::with_tree_mut(tree, |t| t.mPlayerIndex = id as i32);
            }
        }
        fn tech_set_player(&mut self, player: u64) {
            if let Some((_, tree, id)) = tech_tree(player) {
                let handle = po::HumanPlayerHandle::from_raw(player as usize);
                to::with_tree_mut(tree, |t| {
                    t.mPlayer = handle;
                    t.mPlayerIndex = id;
                });
            }
        }
        fn reset_economy(&mut self, player: u64) {
            with_player_mut(player, |pl| {
                pl.fields.mBB44 = false;
                pl.fields.mPopulationLimitBonus = 0;
                pl.fields.mTributeFee = player::EE_UNITS_PLAYER_TRIBUTE_FEE;
            });
        }
        fn last_unit(&mut self, player: u64) -> u64 {
            with_player(player, |pl| pl.objects.mLastUnit.raw() as u64).unwrap_or_default()
        }
        fn complex_of(&mut self, unit: u64) -> u64 {
            rec::complex_handle(unit)
        }
        fn initialize_lists(&mut self, player: u64) {
            let displaced = with_player_mut(player, |pl| {
                reset_queues(pl);
                player_lists::alloc_for_player_in(pl)
            })
            .expect("constructing lists requires a registered player");
            drop(displaced);
            let groups = with_player_mut(player, go::alloc_player_groups_for_in)
                .expect("constructing groups requires a registered player");
            drop(groups);
        }
        fn destroy_lists(&mut self, player: u64) {
            // Release detached lists after the World borrow. Group destructors can re-enter.
            let displaced = with_player_mut(player, |pl| {
                reset_queues(pl);
                player_lists::free_for_player_in(pl)
            });
            drop(displaced);
            let groups = with_player_mut(player, go::free_player_groups_for_in);
            drop(groups);
        }
        fn clear_controllers(&mut self, player: u64) {
            with_player_mut(player, |pl| {
                pl.objects.mComputerPlayer = po::ComputerPlayerHandle::NONE;
                pl.objects.mHumanPlayer = po::HumanPlayerHandle::NONE;
            });
        }
        fn replace_complex(&mut self, unit: u64, swaps: &[(u64, u64)]) {
            crate::units::cu_world::replace_units(&mut crate::units::cu_body::game::Game::default(), unit, swaps);
        }
        fn replace_air_traffic(&mut self, player: u64, swaps: &[(u64, u64)]) {
            for i in 0..4 {
                let id = crate::units::player::with_player(player, |p| p.objects.mAirTraffic[i]).flatten();
                if let Some(id) = id {
                    crate::units::atc::ee_units_atc_replace(id, swaps);
                }
            }
        }
        fn reset_record(&mut self, player: u64) {
            with_player_mut(player, |p| {
                let id = p.raw_id();
                crate::units::player_tick::reset(&mut p.saved, id);
            });
        }
        fn reset_trade_and_buildings(&mut self, player: u64) {
            with_player_mut(player, |p| crate::units::player_tick::reset_trade_and_buildings(&mut p.saved));
        }
        fn reset_fields(&mut self, player: u64, starting_citizens: i32, mining_limit: i32) {
            crate::units::player::with_player_mut(player, |pl| {
                crate::units::player::reset_fields(&mut pl.fields, starting_citizens, mining_limit);
            });
        }
        fn list_op(&mut self, player: u64, list: u32, op: ListOp) -> u64 {
            crate::units::player_lists::player_op(player, list, op)
        }
        fn patrol_id(&mut self, group: u64) -> u64 {
            // SAFETY: the player's live patrol group
            u64::from(crate::units::patrol_group::group_id(group))
        }
        fn clear_off_map(&mut self, player: u64) {
            player_lists::player_off_map(player, player_lists::OffMapOp::Clear);
        }
        fn repair_off_map(&mut self, player: u64) {
            player_lists::player_off_map(player, player_lists::OffMapOp::Repair);
        }
        fn patrol_repair(&mut self, group: u64) {
            crate::units::patrol_group::game_repair(group);
        }
        fn adopt_town_patrol(&mut self, player: u64, town: u64) -> bool {
            crate::units::player_rest::adopt_town_patrol(&mut crate::units::player_rest::game::Game, player, town)
        }
    }

    /// `UnitsSwapped(swaps)`.
    pub(crate) fn ee_units_player_units_swapped(player: u64, swaps: &[(u64, u64)]) {
        units_swapped(&mut GameGroups, player, swaps)
    }
}
