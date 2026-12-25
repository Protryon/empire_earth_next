//! The next site beside one that is there: rings, gaps, rows and docks.

use super::*;

// ---- the Lua verbs' searches (EECPNextPlaceSearch)

/// `EECPNextRingSite`: the first tile in the rings `first..=last` round a tile where the class can be built.
pub(super) fn next_ring_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
) -> bool {
    let SiteRequest { class, at, first, last, .. } = request;
    let (size, continent) = (area.size, area.continent);
    for ring in first..=last {
        if ring == 0 {
            if can_build_at(h, continent, class, at, size, true, true, at) {
                *out = at;
                return true;
            }
            continue;
        }
        let tiles = h.square_ring_tiles(at, ring);
        for &t in &tiles {
            if can_build_at(h, continent, class, t, size, true, true, at) {
                *out = t;
                return true;
            }
        }
    }
    false
}

/// `EECPNextTowerRingSite`: a tower's tile in the rings with none of the player's towers within its range.
pub(super) fn next_tower_ring_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
) -> bool {
    let SiteRequest { class, at, first, last, .. } = request;
    let (size, continent, spacing) = (area.size, area.continent, area.range);
    for ring in first..=last {
        let tiles = h.square_ring_tiles(at, ring);
        for &t in &tiles {
            if !has_tower_near(h, t, spacing * spacing) && can_build_at(h, continent, class, t, size, true, true, at) {
                *out = t;
                return true;
            }
        }
    }
    false
}

/// `EECPNextGap`: the tiles between a building of `size` at a tile (its corner) and a unit's footprint (0: touching).
fn next_gap(t: Tile, size: i32, unit: Tile, unit_size: i32) -> i32 {
    let unit_size = if unit_size > 0 { unit_size } else { 1 };
    let dx = (unit[0] - (t[0] + size)).max(t[0] - (unit[0] + unit_size)).max(0);
    let dy = (unit[1] - (t[1] + size)).max(t[1] - (unit[1] + unit_size)).max(0);
    dx.max(dy)
}

/// `EECPNextAdjacentSite`: of the tiles in the rings `1..=last` round a tile where the class can be built, the one
/// nearest the resource units (the tile itself when none), then nearest the town centre, then the first in the
/// rings' order.
pub(super) fn next_adjacent_site<H: PlaceHost + ?Sized>(
    h: &mut H,
    request: SiteRequest<'_>,
    area: &SearchArea,
    out: &mut Tile,
    out_gap: &mut i32,
) -> bool {
    let SiteRequest { class, at, last, .. } = request;
    let size = area.size.max(1);
    let (town, continent, units) = (area.town, area.continent, &area.adjacent);
    let (x, y) = (at[0], at[1]);
    let mut found = false;
    let mut best_gap = 0;
    let mut best_home: i64 = 0;
    for ring in 1..=last {
        let tiles = h.square_ring_tiles([x - size / 2, y - size / 2], ring);
        for &t in &tiles {
            let mut gap = 1000;
            if units.is_empty() {
                let dx = (x - (t[0] + size - 1)).max(t[0] - x).max(0);
                let dy = (y - (t[1] + size - 1)).max(t[1] - y).max(0);
                gap = dx.max(dy);
            }
            for &(ut, us) in units {
                gap = gap.min(next_gap(t, size, ut, us));
            }
            if found && gap > best_gap {
                continue;
            }
            let dx = (t[0] - town[0]) as i64;
            let dy = (t[1] - town[1]) as i64;
            let home = dx * dx + dy * dy;
            if found && gap == best_gap && home >= best_home {
                continue;
            }
            if !can_build_at(h, continent, class, t, size, true, true, at) {
                continue;
            }
            found = true;
            best_gap = gap;
            best_home = home;
            *out = t;
            *out_gap = gap;
        }
        if found && best_gap <= 1 && ring >= best_gap + 2 {
            break;
        }
    }
    found
}

/// `EECPNextDockFishSite`: the dock's tile by the nearest fish within `kNextDockReach` of the town centre with none of
/// the player's docks within `kNextDockSpacing` of it; the fish's tile out.
pub(super) fn next_dock_fish_site<H: PlaceHost + ?Sized>(h: &mut H, out: &mut Tile, fish: &mut Tile) -> bool {
    let Some(town) = h.layout().town else { return false };
    let Some(super::super::place_host::DockInputs { nature, docks, size }) = h.dock_inputs(known::unit::B_DOCK) else {
        return false;
    };
    let size = size.max(1);
    let continent = h.tile_continent(town);
    let mut best: Option<Tile> = None;
    let mut best_d2: i64 = 0;
    for f in nature {
        let i = h.unit(f);
        if i.family != known::family::FISH
            || i.resource_type != ResourceType::FOOD
            || i.resource_amount <= 0
            || i.has_tile == 0
        {
            continue;
        }
        let ft = i.tile;
        let dx = (ft[0] - town[0]) as i64;
        let dy = (ft[1] - town[1]) as i64;
        let d2 = dx * dx + dy * dy;
        if d2 > CP_NEXT_DOCK_REACH * CP_NEXT_DOCK_REACH || (best.is_some() && d2 >= best_d2) {
            continue;
        }
        let served = docks.iter().any(|d| {
            let (x, y) = ((d[0] - ft[0]) as i64, (d[1] - ft[1]) as i64);
            x * x + y * y <= CP_NEXT_DOCK_SPACING * CP_NEXT_DOCK_SPACING
        });
        if served {
            continue;
        }
        let mut shore = false;
        let mut ring = 1;
        while ring <= 6 && !shore {
            let tiles = h.square_ring_tiles(ft, ring);
            let mut k = 0;
            while k < tiles.len() && !shore {
                shore = can_build_at(h, continent, known::unit::B_DOCK, tiles[k], size, false, true, town);
                k += 1;
            }
            ring += 1;
        }
        if shore {
            best = Some(ft);
            best_d2 = d2;
        }
    }
    let Some(ft) = best else {
        return false;
    };
    let mut found = false;
    let mut best_home: i64 = 0;
    let mut ring = 1;
    while ring <= 6 && !found {
        let tiles = h.square_ring_tiles(ft, ring);
        for &t in &tiles {
            if !can_build_at(h, continent, known::unit::B_DOCK, t, size, false, true, town) {
                continue;
            }
            let dx = (t[0] - town[0]) as i64;
            let dy = (t[1] - town[1]) as i64;
            if !found || dx * dx + dy * dy < best_home {
                found = true;
                best_home = dx * dx + dy * dy;
                *out = t;
            }
        }
        ring += 1;
    }
    *fish = ft;
    found
}
