//! `EECPResourceCenter`'s bodies (EECPResourceCenter.cpp): `FindBuildSite`, `GetCenter`, `GetMoraleFill`,
//! `IsInAreaEffect`, `GetMinEffectRadius`, `FindResourceUnit`, `IsWithinRadius`, `AdoptDropSite`'s test, `Contains`
//! and the saved game's `Load`, `Save` and `Restore`.
//!
//! Loaded centres keep their handles. Restore resolves saved IDs and
//! retains the surviving units in the same world as the placement record.

use crate::game_ids::ResourceType;
use crate::ids::{CenterHandle, ClassId, PlayerHandle, UnitHandle};
use crate::save_versions::SaveVersion;
use crate::tech_consts::EEAreaEffectKind;
use ee_base::random::float_to_long;
use ee_data::known;

use super::file::{SaveFile, OK};
use super::place_host::{distance_squared, distance_to, shuffle, sort_by_key, PlaceHost, Rect, RectFilter, Tile};
use super::placement::{can_build_at, has_tower_near, tower_class};

/// The same effect orders candidate centers and tests the building footprint.
/// A temple and a university also exclude one another's influence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct CenterEffects {
    pub(super) primary: EEAreaEffectKind,
    pub(super) paired: Option<(ClassId, EEAreaEffectKind)>,
}

impl CenterEffects {
    pub(super) fn for_class(class: ClassId) -> Option<Self> {
        use EEAreaEffectKind::{kAreaEffectCalamityImmunity, kAreaEffectConversionImmunity, kAreaEffectHealing};
        Some(match class {
            known::unit::B_HOSPITAL => Self { primary: kAreaEffectHealing, paired: None },
            known::unit::B_TEMPLE => Self {
                primary: kAreaEffectCalamityImmunity,
                paired: Some((known::unit::B_UNIVERSITY, kAreaEffectConversionImmunity)),
            },
            known::unit::B_UNIVERSITY => Self {
                primary: kAreaEffectConversionImmunity,
                paired: Some((known::unit::B_TEMPLE, kAreaEffectCalamityImmunity)),
            },
            _ => return None,
        })
    }
}

/// The save version (minor) from which a centre saves its active flag.
pub const CP_ACTIVE_FLAG_VERSION: u32 = 0x8d;

// ---- the centre operations of a saved game's file host (beyond the primitives; `index` 0)

/// The centre's resource units' handles (`units`, resolved in order).
fn units<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle) -> Vec<Option<UnitHandle>> {
    let ids = h.center_units(c);
    ids.into_iter().map(|id| h.resolve(id)).collect()
}

/// `unit` resolved.
fn main_unit<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle) -> Option<UnitHandle> {
    let id = h.center_unit(c);
    h.resolve(id)
}

/// `Contains`: the centre holds the unit.
pub fn contains<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) -> bool {
    units(h, c).contains(&Some(unit))
}

/// `AdoptDropSite`'s test: the player's drop site (not a granary) becomes the main building of a centre with none when
/// it lies within the drop-off distance of one of its units (the C++ then takes the reference).
pub fn adopt_drop_site<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) -> bool {
    let radius = h.layout().drop_off_distance;
    let area = radius.wrapping_mul(radius);
    let i = h.unit(unit);
    if main_unit(h, c).is_some()
        || i.player != Some(h.player_handle())
        || i.drop_site == 0
        || i.unit_type == known::unit::B_GRANARY
    {
        return false;
    }
    let ids = h.center_units(c);
    h.within_drop_distance(unit, &ids, area as f32)
}

/// `GetMinEffectRadius`: the smallest area effect template radius of the class's upgrade (0: none).
pub fn min_effect_radius<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId) -> i32 {
    let mut radius = 0;
    for r in h.effect_radii(class).into_iter().flatten() {
        if radius == 0 || r < radius as f32 {
            radius = float_to_long(r);
        }
    }
    radius
}

/// `GetMoraleFill`: the main building's morale effect level plus the unfinished houses in its range, over its
/// maximum level (1 without a main building or effect).
pub fn morale_fill<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle) -> f32 {
    main_unit(h, c).map_or(1.0, |unit| h.housing(unit, None).fill)
}

/// The placement radius is sampled before the recount. Unfinished houses
/// contribute to the new level using the radius after the recount.
pub struct Housing {
    fill: f32,
    site: Option<HouseSite>,
}

struct HouseSite {
    continent: u16,
    unit_tile: Tile,
    center: Tile,
    unit_size: i32,
    effect_radius: i32,
    houses: Vec<Tile>,
}

impl Housing {
    pub fn collect(
        main: super::place_host::EeCpUnitInfo,
        anchor: Option<(u16, Tile)>,
        placement_radius: f32,
        morale: Option<(i32, i32, f32)>,
        mut houses: impl FnMut(Rect, RectFilter) -> Vec<UnitHandle>,
        tile: impl FnMut(UnitHandle) -> Tile,
    ) -> Self {
        let unit_size = main.tile_size;
        let [x, y] = main.tile.map(|v| v + unit_size / 2);
        let bounds = |r| Rect { top: y - r, left: x - r, bottom: y + r - 1, right: x + r - 1 };
        let fill = morale.map_or(1.0, |(level, max, radius)| {
            let unfinished = houses(bounds(float_to_long(radius)), RectFilter::UnfinishedHouse);
            if max == 0 {
                1.0
            } else {
                (unfinished.len() as u64).wrapping_add(level as i64 as u64) as f32 / max as f32
            }
        });
        let site = anchor.map(|(continent, unit_tile)| {
            let effect_radius = float_to_long(placement_radius);
            let houses = if fill > 0.0 {
                houses(bounds(effect_radius), RectFilter::LiveHouse).into_iter().map(tile).collect()
            } else {
                Vec::new()
            };
            HouseSite { continent, unit_tile, center: [x, y], unit_size, effect_radius, houses }
        });
        Self { fill, site }
    }
}

#[test]
fn house_search_uses_the_original_radius_after_recounting_morale() {
    use super::place_host::EeCpUnitInfo;
    let main = EeCpUnitInfo { tile: [10, 20], tile_size: 4, ..Default::default() };
    let mut scans = Vec::new();
    let housing = Housing::collect(
        main,
        Some((7, [2, 3])),
        5.,
        Some((1, 4, 3.)),
        |rect, filter| {
            scans.push((filter, rect));
            match filter {
                RectFilter::UnfinishedHouse => vec![UnitHandle::fixture(2)],
                RectFilter::LiveHouse => vec![UnitHandle::fixture(3), UnitHandle::fixture(2)],
            }
        },
        |handle| [handle.raw() as i32, 1],
    );
    assert_eq!(
        scans,
        [
            (RectFilter::UnfinishedHouse, Rect { left: 9, top: 19, right: 14, bottom: 24 }),
            (RectFilter::LiveHouse, Rect { left: 7, top: 17, right: 16, bottom: 26 }),
        ]
    );
    assert_eq!(housing.fill, 0.5);
    let site = housing.site.unwrap();
    assert_eq!((site.continent, site.unit_tile, site.center), (7, [2, 3], [12, 22]));
    assert_eq!(site.houses, [[3, 1], [2, 1]]);
}

/// `GetCenter`: the free tile nearest the middle of the resource units (or round the single unit or main building),
/// else the first candidate tile; `out` unchanged when there is nothing to measure.
pub fn get_center<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, out: &mut Tile) {
    if let Some(tile) = h.center_tile(c) {
        *out = tile;
    }
}

/// Read the whole centre against one tile grid. Stale members of a multi-unit
/// centre contribute their default tile. A stale singleton has no ring, even
/// when a live main building exists.
pub(super) fn center_tile(
    units: &[u32],
    main: u32,
    resolve: impl Fn(u32) -> Option<(Tile, i32)>,
    free: impl Fn(Tile) -> bool,
    noted: Option<&crate::World>,
) -> Option<Tile> {
    let mut tiles = Vec::new();
    if units.len() > 1 {
        let mut points = units.iter().map(|&id| resolve(id).unwrap_or_default().0);
        let mut bounds = Rect::point(points.next().expect("multiple units"));
        for tile in points {
            bounds.extend(tile);
        }
        let center = bounds.center();
        let radius = ((bounds.right - bounds.left) / 2).max(5) as u32;
        center_radius(noted, center, radius, true, &mut tiles);
        let keys = tiles.iter().map(|&t| distance_squared(t, center)).collect::<Vec<_>>();
        let order = super::place_world::sort_order(&keys);
        tiles = order.into_iter().map(|k| tiles[k as usize]).collect();
    } else {
        let (tile, size) = resolve(units.first().copied().unwrap_or(main))?;
        block_ring(noted, tile, size, &mut tiles);
    }
    tiles.iter().copied().find(|&t| free(t)).or_else(|| tiles.first().copied())
}

pub(super) fn block_ring(noted: Option<&crate::World>, tile: Tile, size: i32, tiles: &mut Vec<Tile>) {
    let ring = super::place_host::square_block_ring_all(tile, size);
    if let Some(world) = noted {
        let [x, y] = tile;
        let n = crate::units::uu_note::Note::begin(world, 22);
        n.i(1).i(x.into()).i(y.into()).i(size.into()).b(false).t(tiles).t(&ring);
    }
    *tiles = ring;
}

pub(super) fn center_radius(
    noted: Option<&crate::World>,
    center: Tile,
    radius: u32,
    inclusive: bool,
    tiles: &mut Vec<Tile>,
) {
    #[cfg(not(test))]
    if let Some(world) = noted {
        return crate::units::uu_ffi::tiles_in_radius(world, center, radius, inclusive, tiles);
    }
    #[cfg(test)]
    assert!(noted.is_none());
    crate::units::uu_tiles::tiles_in_radius(center, radius, inclusive, tiles);
}

/// `FindResourceUnit`: the first unit of the resource type with some left.
pub fn find_resource_unit<H: PlaceHost + ?Sized>(
    h: &mut H,
    c: CenterHandle,
    resource: ResourceType,
) -> Option<UnitHandle> {
    for u in units(h, c) {
        let i = h.unit(u);
        if i.resource_type == resource && i.resource_amount > 0 {
            return u;
        }
    }
    None
}

/// `IsInAreaEffect`: a tile under the class's footprint at (x, y) has an area effect of the kind for the player.
pub fn is_in_area_effect<H: PlaceHost + ?Sized>(
    h: &mut H,
    t: Tile,
    class: ClassId,
    kind: Option<EEAreaEffectKind>,
) -> bool {
    let player = h.player_id();
    kind.is_some_and(|kind| h.has_area_effect(kind, super::place_host::AreaSite::Footprint(class, t), player))
}

/// `IsWithinRadius`: the unit's tile lies within the drop-off distance of the centre.
pub fn is_within_radius<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, unit: UnitHandle) -> bool {
    let radius = h.layout().drop_off_distance;
    let mut center: Tile = [0, 0];
    get_center(h, c, &mut center);
    let t = h.unit(unit).tile;
    distance_squared(center, t) < radius.wrapping_mul(radius) as i64
}

/// The house's distance test of FindBuildSite: the site's centre at least the unit's size + 2 from every unit's.
fn clear_of_units<H: PlaceHost + ?Sized>(h: &mut H, list: &[Option<UnitHandle>], t: Tile, size: i32) -> bool {
    let mut found = true;
    let mut j = 0;
    while j < list.len() && found {
        let other = h.unit(list[j]);
        j += 1;
        let other_size = other.tile_size;
        let half = other_size as f32 * 0.5;
        let unit_center = [float_to_long(other.tile[0] as f32 + half), float_to_long(other.tile[1] as f32 + half)];
        let half = size as f32 * 0.5;
        let site = [float_to_long(t[0] as f32 + half), float_to_long(t[1] as f32 + half)];
        found = distance_to(site, unit_center) >= other_size + 2;
    }
    found
}

fn is_production(class: ClassId) -> bool {
    matches!(
        class,
        known::unit::B_BARRACKS
            | known::unit::B_ARCHERY_RANGE
            | known::unit::B_SIEGE_FACTORY
            | known::unit::B_STABLE
            | known::unit::X_MISSILE_BASE
            | known::unit::B_TANK_FACTORY
            | known::unit::B_CYBER_FACTORY
            | known::unit::B_CYBER_LABORATORY
            | known::unit::CP_MISSILE_BASE
    )
}

/// `FindBuildSite`: towers by gold or iron (and a worked centre's food), houses in the main building's morale area,
/// temples, universities and hospitals clear of their effects, settlements and production buildings in rings round
/// the centre.
pub fn find_build_site<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle, class: ClassId, out: &mut Tile) -> bool {
    let layout = h.layout();
    let building = h.building(class);
    let range = layout.drop_off_distance;
    let size = building.size.unwrap_or_default();
    let mut found = false;
    let mut center: Tile = [0, 0];
    let era = layout.era;
    let main = main_unit(h, c);
    if let Some(main) = main.filter(|_| class == tower_class(era) || class == known::unit::B_PRIEST_TOWER) {
        let radius = layout.tower_spacing * building.range;
        let squared = radius * radius;
        let main_info = h.unit(main);
        let continent = h.tile_continent(main_info.tile);
        let list = units(h, c);
        let active = h.center_active(c);
        let mut i = 0;
        while i < list.len() && !found {
            let u = h.unit(list[i]);
            i += 1;
            let rt = u.resource_type;
            if rt != ResourceType::GOLD && rt != ResourceType::IRON && !(rt == ResourceType::FOOD && active) {
                continue;
            }
            let mut ring = 2;
            while ring < float_to_long(building.range) && !found {
                let mut tiles = h.square_ring_tiles(u.tile, ring);
                center = [main_info.tile[0] + main_info.tile_size / 2, main_info.tile[1] + main_info.tile_size / 2];
                let at = center;
                sort_by_key(h, &mut tiles, |t| distance_squared(*t, at));
                let start = if tiles.len() > 3 { 3 } else { 0 };
                for &t in &tiles[start..] {
                    if found {
                        break;
                    }
                    if has_tower_near(h, t, squared) {
                        continue;
                    }
                    found = can_build_at(h, continent, class, t, size, true, true, main_info.tile);
                    if found {
                        *out = t;
                    }
                }
                ring += 1;
            }
        }
        return found;
    }
    match class {
        known::unit::B_SETTLEMENT => {
            get_center(h, c, &mut center);
            let continent = h.tile_continent(center);
            let mut ring = 2;
            while ring < range && !found {
                let tiles = h.square_ring_tiles(center, ring);
                for &t in &tiles {
                    if found {
                        break;
                    }
                    found = can_build_at(h, continent, known::unit::B_SETTLEMENT, t, size, true, true, center);
                    if found {
                        *out = t;
                    }
                }
                ring += 1;
            }
        }
        // Without a main building there is no area to search.
        known::unit::B_HOUSE => found = main.is_some_and(|main| find_house_site(h, c, main, size, out)),
        _ if is_production(class) => {
            if main.is_some() {
                if h.center_units(c).is_empty() {
                    center = h.layout().town_or_far();
                } else {
                    get_center(h, c, &mut center);
                }
                let continent = h.tile_continent(center);
                if super::placement::named_tile(center).is_some() {
                    let mut ring = range + 5;
                    while ring > 1 && !found {
                        let tiles = h.square_ring_tiles(center, ring);
                        for &t in &tiles {
                            if found {
                                break;
                            }
                            found = can_build_at(h, continent, class, t, size, true, true, center);
                            if found {
                                *out = t;
                            }
                        }
                        ring -= 1;
                    }
                }
            }
        }
        _ => {
            if let Some(effects) = CenterEffects::for_class(class) {
                found = find_effect_site(h, c, class, size, effects, out);
            }
        }
    }
    found
}

/// FindBuildSite's houses: next to the player's houses in the main building's morale area (shuffled), else in the
/// rings inside that area.
fn find_house_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    c: CenterHandle,
    main: UnitHandle,
    size: i32,
    out: &mut Tile,
) -> bool {
    let mut found = false;
    let list = units(h, c);
    let anchor = list.first().copied().unwrap_or(Some(main));
    let HouseSite { continent, unit_tile, center: [x, y], unit_size, effect_radius, houses } =
        h.housing(main, Some(anchor)).site.expect("house search with anchor");
    let mut tiles: Vec<Tile> = Vec::new();
    for bt in houses {
        for site in [[bt[0] - size, bt[1]], [bt[0] + size, bt[1]], [bt[0], bt[1] - size], [bt[0], bt[1] + size]] {
            if is_in_area_effect(h, site, known::unit::B_HOUSE, Some(EEAreaEffectKind::kAreaEffectMoraleFromBuildings))
            {
                tiles.push(site);
            }
        }
    }
    if !tiles.is_empty() {
        shuffle(h, &mut tiles);
    }
    for &t in &tiles {
        if found {
            break;
        }
        found = can_build_at(h, continent, known::unit::B_HOUSE, t, size, false, true, [-1, -1]);
        if !found {
            continue;
        }
        found = clear_of_units(h, &list, t, size);
        if found {
            *out = t;
        }
    }
    if !found {
        let mut ring = effect_radius - 2;
        while ring > unit_size && !found {
            let tiles = h.square_ring_tiles([x, y], ring);
            for &t in &tiles {
                if found {
                    break;
                }
                found = can_build_at(h, continent, known::unit::B_HOUSE, t, size, false, true, unit_tile);
                if !found {
                    continue;
                }
                found = clear_of_units(h, &list, t, size);
                if found {
                    *out = t;
                }
            }
            ring -= 1;
        }
    }
    found
}

/// FindBuildSite's temples, universities and hospitals: when none of the class (or the paired one) is being built
/// in the effect's radius of the centre, square rings round its units (those in fewer effects of the kind first;
/// the centre's units stay in that order), shuffled, clear of the kinds' effects.
fn find_effect_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    c: CenterHandle,
    class: ClassId,
    size: i32,
    effects: CenterEffects,
    out: &mut Tile,
) -> bool {
    let mut found = false;
    let mut center: Tile = [0, 0];
    get_center(h, c, &mut center);
    let continent = h.tile_continent(center);
    // Both queries append to the same list. The hospital still makes
    // the second query with class zero, as in the original search.
    let other_class = effects.paired.map_or_else(ClassId::default, |(class, _)| class);
    let player = h.player_id();
    let mut building = Vec::new();
    h.units_of_type(class, player, &mut building);
    h.units_of_type(other_class, player, &mut building);
    let mut kept = Vec::with_capacity(building.len());
    for u in building {
        let i = h.unit(u);
        if i.has_tile_node == 0 || h.unit(i.complex).complex_built != 0 {
            continue;
        }
        kept.push(i.tile);
    }
    let mut radius = min_effect_radius(h, class);
    if class == known::unit::B_HOSPITAL {
        radius *= 3;
    }
    let mut tiles: Vec<Tile> = Vec::new();
    h.tiles_in_radius(center, radius as u32, true, &mut tiles);
    if kept.iter().any(|t| tiles.contains(t)) {
        return false;
    }
    // EECPRCAreaEffectLess: the units without an area effect of the kind on their tile first (the C++ std::sort of
    // units, which keeps the order it leaves)
    let ids = h.center_units(c);
    let mut keyed: Vec<(u32, i64)> = Vec::with_capacity(ids.len());
    for &id in &ids {
        let u = h.resolve(id);
        keyed.push((id, i64::from(h.has_area_effect(effects.primary, super::place_host::AreaSite::Unit(u), player))));
    }
    sort_by_key(h, &mut keyed, |e| e.1);
    let sorted: Vec<u32> = keyed.iter().map(|e| e.0).collect();
    if sorted != ids {
        h.center_set_order(c, &sorted);
    }
    let list: Vec<_> = sorted.iter().map(|&id| h.resolve(id)).collect();
    let mut i = 0;
    while i < list.len() && !found {
        let other = h.unit(list[i]);
        i += 1;
        let (x, y) = (other.tile[0], other.tile[1]);
        let other_size = other.tile_size;
        let mut blocked = false;
        let mut blocked2 = false;
        let mut k = 0;
        while k < radius && !found && !blocked && !blocked2 {
            let side = other_size + size + 2 * k;
            let mut ring = h.square_ring([x - k - size, y - k - size], side, side);
            shuffle(h, &mut ring);
            let mut m = 0;
            while m < ring.len() && !found && !blocked && !blocked2 {
                let t = ring[m];
                m += 1;
                blocked = is_in_area_effect(h, t, class, Some(effects.primary));
                blocked2 = is_in_area_effect(h, t, class, effects.paired.map(|(_, kind)| kind));
                if !blocked && !blocked2 && can_build_at(h, continent, class, t, size, true, true, center) {
                    *out = t;
                    found = true;
                } else {
                    found = false;
                }
            }
            k += 1;
        }
    }
    found
}

// ---- the saved game

/// `Load` into a centre: the resource units' ids and the main building's (resolved by [`restore`]) and, from version
/// 0.141, the active flag; the first read error.
pub fn load_into(f: &mut SaveFile, minor: u32, c: &mut super::lists::CpCenter) -> i32 {
    let (mut r, count) = f.read_ulong(0);
    if r != OK {
        return r;
    }
    if f.remaining_bytes().is_some_and(|remaining| count as usize > remaining / 4) {
        return super::file::FAILED;
    }
    c.units.clear();
    let mut id = 0u32;
    for _ in 0..count {
        let (read, value) = f.read_ulong(id);
        r = read;
        id = value;
        if r == OK {
            c.units.push(id);
        }
    }
    if r == OK {
        let (read, value) = f.read_ulong(id);
        r = read;
        if r == OK {
            c.main = value;
            if minor >= CP_ACTIVE_FLAG_VERSION {
                let (read, b) = f.read_bool(c.active);
                r = read;
                c.active = b;
            }
        }
    }
    r
}

/// Resolve live IDs before writing to the save stream, including a
/// potentially stale main building. The stream never holds a world borrow.
pub(super) fn save_record<H: PlaceHost + ?Sized>(h: &mut H, c: CenterHandle) -> super::lists::CpCenter {
    let members = units(h, c)
        .into_iter()
        .filter_map(|u| {
            let info = h.unit(u);
            (info.valid != 0).then_some(info.id)
        })
        .collect();
    let main = main_unit(h, c).map(|u| h.unit(u)).filter(|info| info.valid != 0).map_or(u32::MAX, |info| info.id);
    super::lists::CpCenter { units: members, main, active: h.center_active(c) }
}

pub(super) fn save(f: &mut SaveFile, record: &super::lists::CpCenter) -> i32 {
    for word in std::iter::once(record.units.len() as u32).chain(record.units.iter().copied()).chain([record.main]) {
        let status = f.write_ulong(word);
        if status != OK {
            return status;
        }
    }
    f.write_bool(record.active)
}

/// Restore each centre in order. Loading overwrites old IDs without
/// releasing them. Members follow the published player buckets, but
/// the main building's reference follows the live, shadow-aware registry.
pub(super) fn restore_all(world: &mut crate::World, player: PlayerHandle, version: SaveVersion) -> i32 {
    use super::{lists, place_capture, Selection};
    use crate::units::{ffi::UnitLookup, player_units::UnitQuery};
    let owner = world.player_by_handle(player).expect("registered player");
    let recording = owner.ai_session().recording.clone();
    let count = owner.computer().expect("computer player").fields.lists().centers.len();
    for index in 0..count {
        let mut scope =
            place_capture::placement_in(world, &recording, player, place_capture::PlacementCall::CenterRestore);
        let center = &world.player_by_handle(player).unwrap().computer().unwrap().fields.lists().centers[index];
        if let Some(note) = scope.as_mut() {
            note.word(version.major);
            note.word(version.minor);
            note.center_state(center);
        }
        let main = center.main;
        let mut members = Vec::new();
        if super::Owner::Slot(0).select_in(world).is_some() {
            for &id in &center.units {
                let handle = crate::units::uu_cases::world_unit_in(world, id);
                if handle.is_some() && !members.contains(&handle) {
                    members.push(handle);
                }
            }
        }
        // Nested AddUnit calls only append and retain. The outer Restore
        // scope owns the capture record for both the saved and repaired IDs.
        let mut ids = Vec::with_capacity(members.len());
        for handle in members {
            if let Some(key) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(key);
                ids.push(world.units().get(key).unwrap().rts.unit_id);
            }
        }
        let (main, result) = if main == lists::EE_CP_LISTS_NONE {
            (main, 0)
        } else {
            let id = UnitQuery::WorldComplex(main)
                .resolve(world)
                .and_then(|h| world.units().get_by_handle(h))
                .map_or(lists::EE_CP_LISTS_NONE, |u| u.rts.unit_id);
            let handle = UnitLookup::Live.resolve_in(world, id);
            if let Some(key) = world.units().id_of_handle(handle) {
                world.units_mut().add_holder(key);
            }
            (id, if handle.is_none() { 3 } else { 0 })
        };
        let owner = world.player_by_handle_mut(player).unwrap().computer_mut().unwrap();
        let center = &mut owner.fields.lists_mut().centers[index];
        center.units = ids;
        center.main = main;
        if let Some(mut note) = scope {
            note.word(result as u32);
            note.center_state(center);
            note.finish_placement(world);
        }
        if result != 0 {
            return result;
        }
    }
    0
}
