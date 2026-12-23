//! `EEComputerPlayer`'s own bodies (EEComputerPlayer.cpp; AI lane B, round 2): `WorkOutPopulation`, the resource
//! centres' grouping (`GetObjectRegion`, `GetObjectsToGroup`, `Regroup`, `UpdateGroups`), the favourite types'
//! choice (the four `ChooseFavorite*Type` and `GetScreenedTypesByLine`), the missing favourites of a load,
//! `ChooseCivilization`'s pick, `EECPRetireObsoleteUnits`, `EECPPendingEpoch` and `AvoidsEnemies`.
//!
//! The world is the placement's ([`PlaceHost`]) and the player's ([`PlayerHost`]). The centres' own methods are the C++
//! forwarders (`EECPResourceCenter::IsWithinRadius` and the rest, with their TEST ONLY PLCE scopes), so a call here
//! makes the same placement records as the original; the centres' sort runs the original's `std::sort` with its
//! comparator (it asks each centre's `GetCenter` per comparison).

// `c_ulong` is 32 bits on Windows and 64 elsewhere: the casts of the favourites are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{CenterHandle, PlayerHandle, UnitHandle};
use std::collections::BTreeMap;

use ee_base::random::float_to_long;
use ee_data::era::Era;

use super::fields::EeCpFields;
use super::place_host::{distance_squared, CitizenTarget, EeCpUnitInfo, Layout, PlaceHost, Tile, CP_NO_TILE};
use super::placement::{CP_MAP_ISLANDS, CP_MAP_PLANETS, CP_RESOURCE_GOLD, CP_RESOURCE_IRON, CP_TYPE_CAPITOL};

/// cbindgen:ignore
pub(crate) mod names {
    pub(crate) const CP_RESOURCE_STONE: i32 = 4;
    pub(crate) const CP_TYPE_FORAGE: i32 = ee_data::known::unit::RES_FORAGE_BUSH;
    pub(crate) const CP_TYPE_FISH: i32 = ee_data::known::unit::RES_FISH;
    pub(crate) const CP_AI_KIND_NONE: i32 = 0;
    pub(crate) const CP_TECH_NONE: i32 = 100000;
    pub(crate) const CP_CATEGORY_LAND_CITIZEN: i32 = 6;
    pub(crate) const CP_CATEGORY_NAVAL_CITIZEN: i32 = 0x16;
    pub(crate) const CP_CHEAT_POP_BAND: i32 = 16;
    pub(crate) const CP_CHEAT_RETIRE: i32 = 64;
    /// gCPBehaviors' population cap weights (`kCPBehaviorPopulationCapOtherWeight`, `..OwnWeight`)
    #[cfg(not(test))]
    pub(crate) const CP_BEHAVIOR_POP_OTHER: i32 = 92;
    #[cfg(not(test))]
    pub(crate) const CP_BEHAVIOR_POP_OWN: i32 = 93;
    /// the obsolete unit types the retire cheat kills
    pub(crate) const CP_RETIRED_TYPES: [i32; 17] = [
        ee_data::known::unit::ARCH06_CAVALRY_ARCHER,
        ee_data::known::unit::GUN_SPEAR04_STONE_THROWER,
        ee_data::known::unit::ARCH05_CROSS_BOW,
        ee_data::known::unit::ARCH06_LONG_BOW,
        ee_data::known::unit::INF04_PHALANX,
        ee_data::known::unit::B_ARCHERY_RANGE,
        ee_data::known::unit::B_STABLE,
        ee_data::known::unit::INF05_PILUM,
        ee_data::known::unit::GUN_SIEGE06_TREBUCHET,
        ee_data::known::unit::GUN_SIEGE09_SERPENTINE_CANNON,
        ee_data::known::unit::CAV06_KNIGHT,
        ee_data::known::unit::GUN_CANNON09_BRONZE_CANNON,
        ee_data::known::unit::GUN_SPEAR06_BALISTAE,
        ee_data::known::unit::S09_ROYAL_GALLEON,
        ee_data::known::unit::CAV07_CARABINEERS_GUN,
        ee_data::known::unit::CAV09_IMPERIAL_CUIRASSIER_SWORD,
        ee_data::known::unit::INF08_HALBERDIER,
    ];
}
pub(crate) use names::*;

/// The kinds of favourite (`ChooseFavoriteLandType` .. `ChooseFavoriteSpaceType`).
pub const EE_CP_FAVORITE_LAND: i32 = 0;
pub const EE_CP_FAVORITE_SEA: i32 = 1;
pub const EE_CP_FAVORITE_AIR: i32 = 2;
pub const EE_CP_FAVORITE_SPACE: i32 = 3;

/// Population scaling skips the human roster when a rival has enough
/// wonders or the game is a deathmatch. Retirement still needs every seat.
#[derive(Debug, PartialEq, Eq)]
pub enum PopulationPolicy {
    KeepCap,
    OwnLimit(i32),
    Humans { own: i32, players: Vec<PlayerHandle> },
}

impl PopulationPolicy {
    pub(super) fn resolve(
        fields: &EeCpFields,
        own: i32,
        deathmatch: bool,
        rival_has_wonders: impl FnOnce() -> bool,
        humans: impl FnOnce() -> Vec<PlayerHandle>,
    ) -> Self {
        if fields.mIgnoreOthers {
            Self::KeepCap
        } else if rival_has_wonders() || deathmatch {
            Self::OwnLimit(own)
        } else {
            Self::Humans { own, players: humans() }
        }
    }
}

/// The player's world beyond the placement's.
pub trait PlayerHost: PlaceHost {
    /// the computer player's record
    fn with_fields<R>(&mut self, f: impl FnOnce(&mut EeCpFields) -> R) -> R;
    /// a new centre (`new EECPResourceCenter(player, unit)`, not listed yet); listed at the end or the front
    fn center_create(&mut self, unit: Option<UnitHandle>) -> CenterHandle;
    fn center_list(&mut self, center: CenterHandle, front: bool);
    /// the C++ forwarders of a centre (their PLCE scopes)
    fn center_is_within(&mut self, center: CenterHandle, unit: UnitHandle) -> bool;
    fn center_add(&mut self, center: CenterHandle, unit: UnitHandle);
    fn center_contains(&mut self, center: CenterHandle, unit: UnitHandle) -> bool;
    fn center_adopt(&mut self, center: CenterHandle, unit: UnitHandle);
    fn center_set_main(&mut self, center: CenterHandle, unit: UnitHandle);
    fn center_get_center(&mut self, center: CenterHandle, tile: &mut Tile);
    fn center_set_active(&mut self, center: CenterHandle, active: bool);
    /// `std::sort(mResourceCenters, EECPCenterDistanceLess(tile))`
    fn centers_sort(&mut self, from: Tile);
}

fn rec_mut<H: PlayerHost + ?Sized>(h: &mut H, f: impl FnOnce(&mut EeCpFields)) {
    h.with_fields(f)
}

/// `WorkOutPopulation`: the cap is the own limit when another team wins by wonders or in a deathmatch, else the
/// weighted mean of the own limit and the largest human population (capped by the own limit), scaled by difficulty.
pub(super) fn population_cap(
    policy: PopulationPolicy,
    fields: &EeCpFields,
    [other_weight, own_weight]: [f32; 2],
    mut population: impl FnMut(PlayerHandle) -> i32,
    band: impl FnOnce() -> bool,
) -> Option<i32> {
    let (own, players) = match policy {
        PopulationPolicy::KeepCap => return None,
        PopulationPolicy::OwnLimit(limit) => return Some(limit),
        PopulationPolicy::Humans { own, players } => (own, players),
    };
    let mut max = 0;
    for player in players {
        max = max.max(population(player).min(own));
    }
    if !band() {
        max = own;
    }
    let cap = float_to_long((own as f32 * own_weight + max as f32 * other_weight) / (own_weight + other_weight));
    Some(float_to_long(fields.pop_limit_adjustment() * cap as f32).min(own))
}

pub(super) fn dominant_region(ids: impl IntoIterator<Item = u16>) -> u16 {
    let mut counts: BTreeMap<u16, u32> = BTreeMap::new();
    for id in ids {
        if id != 0 {
            *counts.entry(id).or_insert(0) += 1;
        }
    }
    let mut best: Option<(u16, u32)> = None;
    for (&id, &n) in &counts {
        match best {
            Some((_, m)) if n <= m => {}
            _ => best = Some((id, n)),
        }
    }
    best.map_or(0, |b| b.0)
}

fn water_map(flags: u32) -> bool {
    flags & CP_MAP_ISLANDS == CP_MAP_ISLANDS || flags & CP_MAP_PLANETS == CP_MAP_PLANETS
}

/// Only the selected handles and layout cross the centre callbacks.
pub struct Resources {
    pub layout: Layout,
    pub units: Vec<UnitHandle>,
    pub fish: i32,
}

/// `GetObjectsToGroup`: count fish and select productive deposits in list
/// order. Water maps skip the path tests and their capture records entirely.
pub(super) fn resources_near_town(
    layout: Layout,
    resources: impl IntoIterator<Item = (UnitHandle, EeCpUnitInfo)>,
    mut reachable: impl FnMut(Tile, UnitHandle, Tile) -> bool,
) -> Option<Resources> {
    let town = layout.town();
    if town.contains(&CP_NO_TILE) {
        return None;
    }
    let any = water_map(layout.map_flags.unwrap_or_default());
    let mut out = Vec::new();
    let mut count = 0;
    for (u, i) in resources {
        if i.resource_amount <= 0 {
            continue;
        }
        if matches!(i.resource_type, CP_RESOURCE_STONE | CP_RESOURCE_GOLD | CP_RESOURCE_IRON)
            || i.unit_type == CP_TYPE_FORAGE
        {
            if any || reachable(town, u, i.tile) {
                out.push(u);
            }
        } else if i.unit_type == CP_TYPE_FISH {
            count += 1;
        }
    }
    Some(Resources { layout, units: out, fish: count })
}

/// `Regroup`: the resource centres rebuilt round the nature resources, sorted by distance from the town centre, the
/// first capitol's centre first, those in range (and connected on island and planet maps) active; whether the player
/// fishes.
pub fn regroup<H: PlayerHost + ?Sized>(h: &mut H, resources: Resources) {
    let Resources { layout, units, fish: count } = resources;
    if !layout.has_gaia {
        return;
    }
    let range = layout.drop_off_distance;
    let flags = layout.map_flags.unwrap_or_default();
    let water = water_map(flags);
    let town = layout.town();
    for u in units {
        let mut found = false;
        for c in h.centers() {
            if found {
                break;
            }
            if h.center_is_within(c, u) {
                h.center_add(c, u);
                found = true;
            }
        }
        if !found {
            let c = h.center_create(Some(u));
            h.center_list(c, false);
        }
    }
    h.centers_sort(town);
    let mut placements = h.owned_placements().into_iter();
    let capitol = placements.find_map(|i| i.complex.filter(|_| i.unit_type == CP_TYPE_CAPITOL && i.hit_points > 0));
    if let Some(capitol) = capitol {
        let centers = h.centers();
        let mut new = centers.is_empty();
        if !new {
            h.center_adopt(centers[0], capitol);
            let main = h.center_unit(centers[0]);
            new = h.resolve(main) != Some(capitol);
        }
        if new {
            let c = h.center_create(None);
            h.center_set_main(c, capitol);
            h.center_list(c, true);
        }
    }
    let squared = range.wrapping_mul(range) as i64;
    let mut center: Tile = [0, 0];
    for c in h.centers() {
        h.center_get_center(c, &mut center);
        let active = distance_squared(town, center) < squared.wrapping_mul(36)
            && (!water || h.citizen_connected(center, CitizenTarget::Tile(town)));
        h.center_set_active(c, active);
    }
    let fishing = count >= 10 && flags & CP_MAP_ISLANDS == CP_MAP_ISLANDS;
    rec_mut(h, |f| f.mUsesFishing = fishing);
}

/// `UpdateGroups`: the ungrouped resources into the centres in whose radius they lie, new inactive centres for the
/// rest; with a new centre the centres sorted again, those before the first active one and the gaps between active
/// ones activated.
pub fn update_groups<H: PlayerHost + ?Sized>(h: &mut H, resources: Resources) {
    let Resources { layout, mut units, .. } = resources;
    let town = layout.town();
    let mut kept = Vec::with_capacity(units.len());
    for u in units {
        let mut found = false;
        for c in h.centers() {
            if found {
                break;
            }
            found = h.center_contains(c, u);
        }
        if !found {
            kept.push(u);
        }
    }
    units = kept;
    let mut kept = Vec::with_capacity(units.len());
    for u in units {
        let mut found = false;
        for c in h.centers() {
            if found {
                break;
            }
            if h.center_is_within(c, u) {
                h.center_add(c, u);
                found = true;
            }
        }
        if !found {
            kept.push(u);
        }
    }
    units = kept;
    let mut created = false;
    while let Some(first) = units.pop() {
        let c = h.center_create(Some(first));
        created = true;
        let n = h.centers().len();
        let mut kept = Vec::with_capacity(units.len());
        for u in units {
            // (the original tested the new centre once per listed centre, so never with no centre listed)
            let mut found = false;
            let mut i = 0;
            while i < n && !found {
                if h.center_is_within(c, u) {
                    h.center_add(c, u);
                    found = true;
                }
                i += 1;
            }
            if !found {
                kept.push(u);
            }
        }
        units = kept;
        h.center_set_active(c, false);
        h.center_list(c, false);
    }
    if !created {
        return;
    }
    h.centers_sort(town);
    let centers = h.centers();
    let first_active = centers.iter().position(|&c| h.center_active(c));
    if let Some(found) = first_active {
        if found != 0 {
            for &c in &centers[..found] {
                h.center_set_active(c, true);
            }
        }
    }
    if centers.len() >= 2 {
        for k in 1..centers.len() - 1 {
            if !h.center_active(centers[k]) && h.center_active(centers[k - 1]) && h.center_active(centers[k + 1]) {
                h.center_set_active(centers[k], true);
            }
        }
    }
}

pub(super) fn apply_favorite(fields: &mut EeCpFields, domain: i32, selected: Option<u32>) -> u32 {
    let slot = match domain {
        EE_CP_FAVORITE_LAND => &mut fields.mFavoriteLandType,
        EE_CP_FAVORITE_SEA => &mut fields.mFavoriteSeaType,
        EE_CP_FAVORITE_AIR => &mut fields.mFavoriteAirType,
        _ => &mut fields.mFavoriteSpaceType,
    };
    if let Some(value) = selected {
        *slot = value;
    }
    *slot
}

/// Random draws precede this commit. Sample the current epoch for history,
/// even if the screener found no replacement for the existing favourite.
pub(super) struct FavoriteChoice {
    pub player: PlayerHandle,
    pub domain: i32,
    pub selected: Option<u32>,
}

impl crate::units::player::PlayerMutation for FavoriteChoice {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let player = world.player_by_handle(self.player).expect("registered player");
        let epoch = player.objects.mTechnologies.and_then(|id| world.tech().tree(id)).map_or(0, |t| t.mCurrentEpoch);
        let player = world.player_by_handle_mut(self.player).expect("registered player");
        let fields = &mut player.computer_mut().expect("computer player").fields;
        let favorite = apply_favorite(fields, self.domain, self.selected);
        fields.lists_mut().history.push((favorite, epoch));
    }
}

/// The premade civilizations `ChooseCivilization` picks from (NUL-terminated for the C++).
pub(crate) const CP_CIVILIZATIONS: [&str; 23] = [
    "Babylon\0",
    "Classical Greece\0",
    "Carthage\0",
    "Kingdom of Israel\0",
    "Assyrian Empire\0",
    "Byzantine Rome\0",
    "England\0",
    "Franks\0",
    "Spain\0",
    "Kingdom of Italy\0",
    "Austria\0",
    "Ottoman Empire\0",
    "United States\0",
    "Germany\0",
    "Russia\0",
    "Great Britain\0",
    "Italy\0",
    "France\0",
    "Rebel Forces\0",
    "China\0",
    "Novaya Russia\0",
    "Japan\0",
    "Korea\0",
];

/// The civilizations that fit an epoch (indices into [`CP_CIVILIZATIONS`], in the original's order).
pub fn civilizations(era: Option<Era>, waterless: bool, space: bool) -> Vec<usize> {
    use Era::{AtomicModern, Bronze, Dark, Digital, Industrial, Middle, Prehistoric, Space};
    let within = |a: Era, b: Era| era.is_some_and(|e| e >= a && e <= b);
    let rules: [(bool, usize); 21] = [
        (within(Prehistoric, Bronze), 0),
        (within(Prehistoric, Dark) && !waterless, 1),
        (within(Prehistoric, Dark) && !waterless, 2),
        (within(Prehistoric, Dark), 3),
        (within(Prehistoric, Dark), 4),
        (within(Prehistoric, Middle), 5),
        (within(Dark, Industrial) && !waterless, 6),
        (within(Dark, Industrial), 7),
        (within(Dark, Industrial) && !waterless, 8),
        (within(Dark, Industrial), 9),
        (within(Dark, Industrial), 10),
        (within(Dark, Industrial), 11),
        (within(Industrial, Space) && !waterless, 12),
        (within(Industrial, Space), 13),
        (within(Industrial, Space), 14),
        (within(Industrial, Space) && !waterless, 15),
        (within(Industrial, Space), 16),
        (within(Industrial, Space), 17),
        (within(AtomicModern, Space), 18),
        (within(AtomicModern, Space), 19),
        (within(Digital, Space), 20),
    ];
    let mut out: Vec<usize> = rules.iter().filter(|r| r.0).map(|r| r.1).collect();
    if within(Digital, Space) && space {
        out.push(21);
        out.push(22);
    }
    out
}

/// The file name of a civilization that a computer player takes: one of the game's, or one a mod added.
pub type CivilizationFile = std::borrow::Cow<'static, [u8]>;

/// Resolve only built-in and added computer choices, never an arbitrary file name.
pub fn named_civilization(name: &str, mods: &ee_data::traits::CivilizationMods) -> Option<CivilizationFile> {
    let own = CP_CIVILIZATIONS.iter().map(|file| file.trim_end_matches('\0'));
    let added = || mods.declared.iter().find(|c| c.file.eq_ignore_ascii_case(name));
    let mut own = own.filter(|file| file.eq_ignore_ascii_case(name)).map(|file| file.as_bytes().into());
    own.next().or_else(|| Some(added()?.file.clone().into_bytes().into()))
}

/// `ChooseCivilization`'s pick: a random fitting civilization (None: none, or no epoch).
pub fn choose_civilization(
    world: &mut crate::World,
    epoch: i32,
    waterless: bool,
    space: bool,
) -> Option<CivilizationFile> {
    let mut list = civilizations(world.tech().era(epoch), waterless, space);
    // (a mod may have taken one out; with no table at all, as in tests, they are all there)
    let there = world.tech().civ_tables().premade_civilizations();
    list.retain(|&own| {
        let file = CP_CIVILIZATIONS[own].trim_end_matches('\0').as_bytes();
        there.is_empty() || there.iter().any(|c| crate::tech::civ::c_bytes(&c.mFileName).eq_ignore_ascii_case(file))
    });
    let mods = world.data().civilizations.clone();
    let count = list.len() + mods.for_computers(epoch).count();
    if count == 0 {
        return None;
    }
    let index = world.draw_int(0, count as i32 - 1) as usize;
    if let Some(&own) = list.get(index) {
        return Some(CP_CIVILIZATIONS[own].trim_end_matches('\0').as_bytes().into());
    }
    let added = mods.for_computers(epoch).nth(index - list.len());
    added.map(|file| file.as_bytes().to_vec().into())
}

/// Select every living, obsolete target after the final favorite choice.
/// A kill can change the roster, so the caller receives an owned list and
/// executes the kills in reverse order after releasing the world.
pub(super) fn retirement_targets(world: &crate::World, player: PlayerHandle, seat: u32) -> Vec<UnitHandle> {
    let Some(player) = world.player_by_handle(player) else { return Vec::new() };
    let (count, difficulty) = match crate::world::WorldView::from_world(world) {
        None if world.native_restore => return Vec::new(),
        Some(view) if view.loading_saved_game() => return Vec::new(),
        Some(view) => (view.num_players() as u32, view.lobby_options().get().mDifficulty),
        None => {
            (crate::ids::PlayerId::MAX_SLOTS as u32, world.population_rules.map_or(0, |rules| rules.lobby_difficulty))
        }
    };
    let epoch = player.objects.mTechnologies.and_then(|id| world.tech().tree(id)).map_or(0, |t| t.mCurrentEpoch);
    if !player.ai_session().switches_for(world.data().clone()).cheat_on(u64::from(seat), difficulty, CP_CHEAT_RETIRE)
        || world.tech().era(epoch) < Some(Era::AtomicWw1)
    {
        return Vec::new();
    }
    let humans = super::place_world::human_players_in(world, count);
    let candidates = crate::world::PlayerView::from_player(player).units_in(world).filter_map(|u| {
        let complex = u.complex_unit_in(world)?;
        let owner = complex.player_in(world)?.player();
        let tree = owner.objects.mTechnologies?;
        let class = complex.class_in(world)?;
        let node = world.tech().tree_get(tree, world.technology_of(Some(owner), class.unit_class()))?;
        (world.tech().is_obsolete(node) && complex.hit_points() > 0).then(|| (complex.key(), class.unit_type() as i32))
    });
    unseen_retirements(&humans, candidates, |unit, viewer| {
        crate::combat::leaves::seen_by_in(world, Some(unit), Some(Some(viewer)), true)
    })
}

pub(super) fn unseen_retirements(
    humans: &[PlayerHandle],
    candidates: impl Iterator<Item = (UnitHandle, i32)>,
    mut seen: impl FnMut(UnitHandle, PlayerHandle) -> bool,
) -> Vec<UnitHandle> {
    if humans.is_empty() {
        return Vec::new();
    }
    let mut doomed = Vec::new();
    for (unit, ty) in candidates {
        if CP_RETIRED_TYPES.contains(&ty) && !humans.iter().any(|&player| seen(unit, player)) {
            doomed.push(unit);
        }
    }
    doomed
}

/// Walk the owner's roster in order. The outer unit supplies health, while
/// its complex link owns the research slot and production queue.
pub fn pending_epoch(world: &crate::World, player: &crate::world::Player) -> i32 {
    for unit in crate::world::PlayerView::from_player(player).units_in(world) {
        if unit.hit_points() <= 0 {
            continue;
        }
        let Some(complex) = unit.complex_unit_in(world) else { continue };
        let category = complex.class_in(world).map_or(0, |c| c.category() as usize);
        if !crate::units::cls_dispatch::is_building(category) {
            continue;
        }
        let fields = complex.complex_fields();
        let current = fields.mCurrentResearch;
        if current != CP_TECH_NONE && world.tech().is_epoch_id(current) {
            return current;
        }
        if let Some(entry) = fields.mBuildQueue.iter().find(|entry| world.tech().is_epoch_id(entry.mTechnology)) {
            return entry.mTechnology;
        }
    }
    CP_TECH_NONE
}

/// A citizen, or a loaded transport carrying only citizens. A stale or
/// empty cargo slot fails the same test as a missing class.
pub fn avoids_enemies(world: &crate::World, unit: UnitHandle) -> bool {
    let citizen = |category: i32| matches!(category, CP_CATEGORY_LAND_CITIZEN | CP_CATEGORY_NAVAL_CITIZEN);
    let Some(view) = crate::world::UnitView::from_world_handle(world, unit) else { return false };
    let Some(class) = view.class_in(world) else { return false };
    if citizen(class.category() as i32) {
        return true;
    }
    class.unit_class().fields.is_transport()
        && view.cargo_len() > 0
        && (0..view.cargo_len()).all(|index| {
            view.cargo_in(world, index)
                .and_then(|cargo| cargo.class_in(world))
                .is_some_and(|c| citizen(c.category() as i32))
        })
}
