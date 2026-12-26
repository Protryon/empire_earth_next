//! The finders: a site for each kind of building.

use super::*;
use crate::tech_consts::EEAreaEffectKind;

// ---- the finders

/// `FindAirportSite`: room for 4 (else 3) runway pieces facing away from the town centre, rings 5..99 round it,
/// reachable and with no enemies near.
pub fn find_airport_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let Some(center) = h.layout().town else { return false };
    let size = h.building(known::unit::B_AIRPORT).size.unwrap_or_default();
    let wall = h.building(known::unit::B_AIRPORT_RUNWAY).size.unwrap_or_default();
    let mut length = size + wall * 4 + 2;
    for _ in 0..2 {
        let block = Block::Runway { center, length };
        for radius in 5..100 {
            let ring = h.square_ring_tiles(center, radius);
            let mut tiles = ring.iter();
            while let Some(tile) = h.next_open_block(known::unit::B_AIRPORT, size, block, &mut tiles) {
                if !has_enemy_near(h, tile) {
                    *out = tile;
                    return true;
                }
            }
        }
        length -= wall;
    }
    false
}

/// `FindAntiAirSiteNear`: round a building (its tile and size).
pub fn find_anti_air_site_near<H: PlaceHost + ?Sized>(h: &mut H, unit: UnitHandle, out: &mut Tile) -> bool {
    let i = h.unit(unit);
    find_anti_air_site_around(h, i.tile, i.tile_size, out)
}

/// `FindAntiAirSiteAround`: square rings growing out from a tile up to the anti-air range, on the tile's continent.
pub fn find_anti_air_site_around<H: PlaceHost + ?Sized>(h: &mut H, tile: Tile, size: i32, out: &mut Tile) -> bool {
    let continent = h.tile_continent(tile);
    let era = h.layout().era;
    let class = anti_air_class(era);
    let mut result = false;
    let building = h.building(class);
    let range = float_to_long(building.range);
    let (mut x, mut y) = (tile[0], tile[1]);
    let class_size = building.size.unwrap_or_default();
    let mut ring = size;
    let mut tiles: Vec<Tile> = Vec::new();
    let mut i = 0;
    while i < range && !result {
        h.square_block_ring([x, y], ring, &mut tiles);
        ring += 2;
        x -= 1;
        y -= 1;
        for &t in &tiles {
            if result {
                break;
            }
            result = can_build_at(h, continent, class, t, class_size + 1, false, true, tile);
            if result {
                *out = t;
            }
        }
        i += 1;
    }
    result
}

/// `FindAntiAirSite`: by a capitol not yet covered, then by a wonder, then in the biggest clusters of buildings.
pub fn find_anti_air_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let era = h.layout().era;
    let class = anti_air_class(era);
    let mut result = false;
    let units = of_type(h, known::unit::B_CAPITOL);
    for &u in &units {
        if result {
            break;
        }
        let t = h.unit(u).tile;
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_near(h, u, out);
        }
    }
    if result {
        return true;
    }
    let wonders = h.wonders();
    for &u in &wonders {
        if result {
            break;
        }
        let t = h.unit(u).tile;
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_near(h, u, out);
        }
    }
    if result {
        return true;
    }
    let radius = float_to_long(h.building(class).range * 0.5);
    let mut clusters: Vec<(Rect, u32)> = Vec::new();
    for i in h.owned_placements() {
        if !i.land_building
            || i.unit_type == known::unit::B_AA10_GUN_88MM
            || i.unit_type == known::unit::B_AA13_MISSILE_TOWER
            || i.wall
        {
            continue;
        }
        if let Some(c) = clusters.iter_mut().find(|c| c.0.contains(i.tile)) {
            c.1 += 1;
        } else {
            let mut bounds = Rect::point(i.tile);
            bounds.grow(radius, true);
            clusters.push((bounds, 1));
        }
    }
    // EECPBMClusterGreater: the bigger first
    sort_by_key(h, &mut clusters, |c| -(c.1 as i64));
    for c in &clusters {
        if result {
            break;
        }
        let t = [c.0.left + radius, c.0.top + radius];
        result = !has_anti_air_near(h, t);
        if result {
            result = find_anti_air_site_around(h, t, 1, out);
        }
    }
    result
}

/// `EECPBMHomeDistance2`: a centre's squared tile distance from the town centre (1 << 40 with none or no unit).
pub fn home_distance2<H: PlaceHost + ?Sized>(h: &mut H, center: CenterHandle) -> i64 {
    let main = h.center_unit(center);
    let mut unit = h.resolve(main);
    if unit.is_none() {
        let units = h.center_units(center);
        unit = units.first().and_then(|&id| h.resolve(id));
    }
    let (Some(town), Some(unit)) = (h.layout().town, unit) else { return 1 << 40 };
    let t = h.unit(unit).tile;
    let dx = t[0].wrapping_sub(town[0]) as i64;
    let dy = t[1].wrapping_sub(town[1]) as i64;
    dx * dx + dy * dy
}

/// `EECPBMNearestHomeFirst`: the centres by their distance from the town centre (stable; none: unchanged).
pub fn nearest_home_first<H: PlaceHost + ?Sized>(h: &mut H, centers: &mut Vec<CenterHandle>) {
    if h.layout().town.is_none() {
        return;
    }
    let mut order: Vec<(i64, usize)> = Vec::with_capacity(centers.len());
    for (i, &c) in centers.iter().enumerate() {
        order.push((home_distance2(h, c), i));
    }
    order.sort();
    *centers = order.iter().map(|&(_, i)| centers[i]).collect();
}

/// `EECPBMCenterLess`'s count: the centre's units standing in an area effect of the kind for the player.
fn center_effect_count<H: PlaceHost + ?Sized>(
    h: &mut H,
    center: CenterHandle,
    kind: EEAreaEffectKind,
    player: PlayerId,
) -> u32 {
    let mut n = 0;
    for id in h.center_units(center) {
        let u = h.resolve(id);
        if h.has_area_effect(kind, super::super::place_host::AreaSite::Unit(u), player) {
            n += 1;
        }
    }
    n
}

/// `FindCenterSite`: a settlement at an unclaimed centre, else a temple, university or hospital at a claimed one
/// (those within `kHomeSiteRange` of the town centre first, then the rest, each by fewer units in matching area
/// effects and nearest first among equals).
pub fn find_center_site<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, out: &mut Tile) -> bool {
    let mut tile: Tile = [0, 0];
    let mut result = false;
    let all = h.centers();
    if class == known::unit::B_SETTLEMENT {
        let mut centers = Vec::new();
        for &c in &all {
            let main = h.center_unit(c);
            if h.resolve(main).is_none() {
                centers.push(c);
            }
        }
        for &c in &centers {
            if result {
                break;
            }
            result = rc::find_build_site(h, c, known::unit::B_SETTLEMENT, &mut tile);
            if result {
                *out = tile;
            }
        }
        return result;
    }
    let effects = rc::CenterEffects::for_class(class);
    let mut centers = Vec::new();
    for &c in &all {
        let main = h.center_unit(c);
        if h.resolve(main).is_some() {
            centers.push(c);
        }
    }
    if centers.is_empty() {
        return false;
    }
    nearest_home_first(h, &mut centers);
    let mut near = Vec::new();
    let mut far = Vec::new();
    for &c in &centers {
        if home_distance2(h, c) <= CP_HOME_SITE_RANGE * CP_HOME_SITE_RANGE {
            near.push(c);
        } else {
            far.push(c);
        }
    }
    let player = h.player_id();
    let keyed = |h: &mut H, list: Vec<CenterHandle>| {
        let Some(effects) = effects else { return list };
        let mut k: Vec<(u32, CenterHandle)> =
            list.into_iter().map(|c| (center_effect_count(h, c, effects.primary, player), c)).collect();
        k.sort_by_key(|&(n, _)| n);
        k.into_iter().map(|(_, c)| c).collect::<Vec<_>>()
    };
    let mut ordered = keyed(h, near);
    ordered.extend(keyed(h, far));
    for &c in &ordered {
        if result {
            break;
        }
        result = rc::find_build_site(h, c, class, &mut tile);
        if result {
            *out = tile;
        }
    }
    result
}

/// `FindGranarySite`: just beyond a centre's drop-off distance with room for farms round it (with the claim range,
/// only round the centres within it, nearest home first, and only sites within it).
pub fn find_granary_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile) -> bool {
    let mut result = false;
    let mut center: Tile = [0, 0];
    let layout = h.layout();
    let radius = layout.drop_off_distance;
    let size = h.building(known::unit::B_GRANARY).size.unwrap_or_default();
    let claim = h.claim_range_on() && layout.town.is_some();
    let mut centers = Vec::new();
    for c in h.centers() {
        if !claim || {
            let d = home_distance2(h, c);
            let range = h.claim_range() as i64;
            d <= range * h.claim_range() as i64
        } {
            centers.push(c);
        }
    }
    if claim {
        nearest_home_first(h, &mut centers);
    }
    for &c in &centers {
        if result {
            break;
        }
        rc::get_center(h, c, &mut center);
        let continent = h.tile_continent(center);
        let mut r = radius + 1;
        while r < radius + 0x1e && !result {
            let tiles = h.square_ring_tiles(center, r);
            for &t in &tiles {
                if result {
                    break;
                }
                result = can_build_at(h, continent, known::unit::B_FARM, t, size * 3, false, true, center);
                if !result {
                    continue;
                }
                let site = [t[0] + size, t[1] + size];
                if claim {
                    let town = h.layout().town_or_far();
                    let (dx, dy) = (site[0] - town[0], site[1] - town[1]);
                    let range = h.claim_range();
                    if dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) > range.wrapping_mul(h.claim_range()) {
                        result = false;
                        continue;
                    }
                }
                result = can_build_at(h, continent, known::unit::B_GRANARY, site, size, false, true, center);
                if result {
                    *out = site;
                }
            }
            r += 1;
        }
    }
    result
}

/// `FindProductionSite`: at the active centres, nearest the town centre first.
pub fn find_production_site<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, out: &mut Tile) -> bool {
    let mut centers = Vec::new();
    for c in h.centers() {
        if h.center_active(c) {
            centers.push(c);
        }
    }
    nearest_home_first(h, &mut centers);
    for &c in &centers {
        if rc::find_build_site(h, c, class, out) {
            return true;
        }
    }
    false
}

/// `FindShoreSite`: a dock or navy yard among the water site tiles away from existing ones, with a builder.
pub fn find_shore_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    s: &EeCpPlacement,
    class: ClassId,
    size: i32,
    out: &mut Tile,
) -> bool {
    let town = h.layout().town_or_far();
    let continent = h.tile_continent(town);
    let mut result = false;
    let sites = s.water_sites.clone();
    if sites.is_empty() {
        return false;
    }
    let mut units = of_type(h, known::unit::B_DOCK);
    units.extend(of_type(h, known::unit::B_NAVY_YARD));
    let mut i = 0;
    while i < sites.len() && !result {
        let site = sites[i];
        i += 1;
        if any_within(h, &units, site, 75.0) {
            continue;
        }
        result = can_build_at(h, continent, class, site, size, false, true, town);
        if result && h.has_builder_for(site, class) {
            *out = site;
        } else {
            result = false;
        }
    }
    result
}

/// `FindSpaceSite`: a space dock, turret or station site among space tiles away from units of its class, with a
/// builder (the turret: the town continents' shore tiles on planet maps, else the town continent's shore near own
/// units; the dock keeps 75 from its kind and asks `EEIsSpaceDockSiteOpen`, its tile moved by -1, -1).
pub fn find_space_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    s: &EeCpPlacement,
    class: ClassId,
    size: i32,
    out: &mut Tile,
) -> bool {
    let mut result = false;
    if s.space_sites.is_empty() {
        return false;
    }
    let layout = h.layout();
    let town = layout.town_or_far();
    let mut sites: Vec<Tile> = Vec::new();
    if class == known::unit::B_SPACE_TURRET {
        if layout.map_flags.is_some_and(|f| f.has_any(MapCharacteristics::PLANETS)) {
            let mut towns = CandidateAreas::new(town);
            while let Some((center, mut tiles)) = h.next_town_shore(&mut towns) {
                sort_by_key(h, &mut tiles, |t| distance_squared(center, *t));
                sites.extend(tiles);
            }
        } else {
            let mut tiles = h.shore_at(town);
            sort_by_key(h, &mut tiles, |t| distance_squared(town, *t));
            let mut own = Vec::new();
            for i in h.owned_placements() {
                if i.unit_type != known::unit::B_SPACE_TURRET {
                    own.push(i.tile);
                }
            }
            for &center in &tiles {
                // (the original sorted the own tiles by their distance and took the first: the smallest distance)
                if let Some(nearest) = own.iter().map(|&t| distance_squared(center, t)).min() {
                    if (nearest as u32) < 25 {
                        sites.push(center);
                    }
                }
            }
        }
    } else {
        sites = s.space_sites.clone();
    }
    if sites.is_empty() {
        return false;
    }
    let continent = h.tile_continent(town);
    let distance = if class == known::unit::B_SPACE_DOCK {
        75.0
    } else {
        let range = h.building(class).range;
        range * range
    };
    let units = of_type(h, class);
    let mut i = 0;
    while i < sites.len() && !result {
        let site = sites[i];
        i += 1;
        if any_within(h, &units, site, distance) {
            continue;
        }
        result = (class == known::unit::B_SPACE_DOCK
            || can_build_at(h, continent, class, site, size, false, true, town))
            && h.has_builder_for(site, class);
        if !result {
            continue;
        }
        *out = site;
        if class == known::unit::B_SPACE_DOCK {
            out[0] -= 1;
            out[1] -= 1;
        }
    }
    result
}

fn near_tower_or_priest<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, t: Tile, range: f32) -> bool {
    if h.has_role(Role::SpacedFromOwnKind, class) {
        has_unit_near(h, class, t, range)
    } else {
        has_tower_near(h, t, range)
    }
}

/// `FindTowerSite`: along the town continents' shores on island maps, then at a resource centre (the worked ones
/// first, nearest the town centre first), then near an open gate, then at a choke point near a town not yet guarded
/// by that class.
pub fn find_tower_site<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, size: i32, out: &mut Tile) -> bool {
    let layout = h.layout();
    let flags = layout.map_flags;
    let building = h.building(class);
    let class_exists = building.size.is_some();
    let gate_type = gate_class(layout.era);
    let player = h.player_id();
    let mut result = false;
    let Some(town) = layout.town else { return false };
    let radius = building.range * 1.5;
    let range = radius * radius;
    if flags.is_some_and(|f| f.has_any(MapCharacteristics::ISLANDS)) {
        let mut towns = CandidateAreas::new(town);
        while !result {
            let Some((hull, mut tiles)) = h.next_town_shore(&mut towns) else { break };
            sort_by_key(h, &mut tiles, |t| distance_squared(hull, *t));
            let mut i = 0;
            while i < tiles.len() && !result {
                let center = tiles[i];
                i += 1;
                if near_tower_or_priest(h, class, center, range) {
                    continue;
                }
                let mut ring_r = 1;
                while ring_r <= 2 && !result {
                    let ring = h.square_ring_tiles(center, ring_r);
                    if class_exists {
                        if let Some(tile) = h.next_open_block(class, size, Block::Walkable, &mut ring.iter()) {
                            *out = tile;
                            result = true;
                        }
                    }
                    ring_r += 1;
                }
            }
        }
    }
    if !result {
        let mut order: Vec<(i64, usize)> = Vec::new();
        let centers = h.centers();
        for (i, &c) in centers.iter().enumerate() {
            let main = h.center_unit(c);
            let Some(unit) = h.resolve(main) else { continue };
            let t = h.unit(unit).tile;
            let dx = t[0].wrapping_sub(town[0]) as i64;
            let dy = t[1].wrapping_sub(town[1]) as i64;
            let active = h.center_active(c);
            order.push(((if active { 0 } else { 1i64 << 40 }) + dx * dx + dy * dy, i));
        }
        order.sort();
        let mut site: Tile = [0, 0];
        let mut j = 0;
        while j < order.len() && !result {
            let c = centers[order[j].1];
            j += 1;
            result = rc::find_build_site(h, c, class, &mut site);
            if result {
                *out = site;
            }
        }
    }
    if !result {
        let mut gates = Vec::new();
        h.units_of_type(gate_type, player, &mut gates);
        let mut open = Vec::with_capacity(gates.len());
        for g in gates {
            let complex = h.unit(g).complex;
            let c = h.unit(complex);
            if c.previous_part.is_none() && c.next_part.is_some() {
                open.push(g);
            }
        }
        let mut keyed: Vec<(UnitHandle, Tile)> = Vec::with_capacity(open.len());
        for g in open {
            let t = h.unit(g).tile;
            keyed.push((g, t));
        }
        sort_by_key(h, &mut keyed, |e| distance_squared(town, e.1));
        let mut radius_tiles: Vec<Tile> = Vec::new();
        for &(_, gt) in &keyed {
            if result {
                break;
            }
            if near_tower_or_priest(h, class, gt, range) {
                continue;
            }
            h.tiles_in_radius(gt, 5, true, &mut radius_tiles);
            let mut kept = Vec::with_capacity(radius_tiles.len());
            for t in std::mem::take(&mut radius_tiles) {
                let drop =
                    has_gate_near(h, t, 2.0) || has_wall_near(h, t, 4.0) || near_tower_or_priest(h, class, t, range);
                if !drop {
                    kept.push(t);
                }
            }
            radius_tiles = kept;
            shuffle(h, &mut radius_tiles);
            if let Some(tile) = h.next_open_block(class, size, Block::Square, &mut radius_tiles.iter()) {
                *out = tile;
                result = true;
            }
        }
    }
    if !result {
        let mut units = Vec::new();
        let mut chokes = CandidateAreas::new(town);
        while let Some(mut ring) = h.next_open_choke(&mut chokes, class, &mut units) {
            sort_by_key(h, &mut ring, |t| distance_squared(town, *t));
            if let Some(tile) = h.next_open_block(class, size, Block::Square, &mut ring.iter()) {
                *out = tile;
                return true;
            }
        }
    }
    result
}

/// `FindWonderSite`: a site with a margin of `size` in rings round the town centre (every ring is listed, as the
/// original's loop did after a find).
pub fn find_wonder_site<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId, size: u32, out: &mut Tile) -> bool {
    let class_size = h.building(class).size.unwrap_or_default();
    let mut result = false;
    let Some(center) = h.layout().town else { return false };
    let continent = h.tile_continent(center);
    for r in 1..200 {
        let tiles = h.square_ring_tiles(center, r);
        if tiles.is_empty() {
            break;
        }
        let mut i = 0;
        while i < tiles.len() && !result {
            let t = tiles[i];
            i += 1;
            result = can_build_at(h, continent, class, t, class_size.wrapping_add(size as i32), false, true, center);
            if result {
                *out = [t[0] + (size >> 1) as i32, (size >> 1) as i32 + t[1]];
            }
        }
    }
    result
}
