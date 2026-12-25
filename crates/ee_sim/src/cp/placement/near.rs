//! What stands near a tile.

use super::*;

/// `EECPIsSiteClass`: the dock, navy yard, space dock and the two space classes are built on a shore or space site.
pub fn is_site_class<H: PlaceHost + ?Sized>(h: &mut H, class: ClassId) -> bool {
    h.has_role(Role::ShoreSite, class)
}

pub(super) fn is_anti_air(class: ClassId) -> bool {
    class == known::unit::B_AA10_GUN_88MM
        || class == known::unit::B_AA13_MISSILE_TOWER
        || class == known::unit::B_AA15_MISSILE_TOWER
}

/// `EECPCountOwn`: the player's living units of a class.
pub fn count_own<H: PlaceHost + ?Sized>(h: &mut H, unit_type: ClassId) -> i32 {
    count_living(&h.owned_placements(), unit_type)
}

pub(in crate::cp) fn count_living(placements: &[super::super::place_host::OwnedPlacement], unit_type: ClassId) -> i32 {
    let mut n = 0;
    for i in placements {
        if i.unit_type == unit_type && i.complex.is_some() && i.hit_points > 0 {
            n += 1;
        }
    }
    n
}

// ---- the "unit near" tests

pub(super) fn any_within<H: PlaceHost + ?Sized>(h: &mut H, units: &[UnitHandle], center: Tile, squared: f32) -> bool {
    for &u in units {
        if within(h.unit(u).tile, center, squared) {
            return true;
        }
    }
    false
}

pub(super) fn of_type<H: PlaceHost + ?Sized>(h: &mut H, unit_type: ClassId) -> Vec<UnitHandle> {
    let mut units = Vec::new();
    let id = h.player_id();
    h.units_of_type(unit_type, id, &mut units);
    units
}

/// `HasUnitNear`: a unit of the type within the squared distance of the tile.
pub fn has_unit_near<H: PlaceHost + ?Sized>(h: &mut H, unit_type: ClassId, t: Tile, squared: f32) -> bool {
    let units = of_type(h, unit_type);
    any_within(h, &units, t, squared)
}

/// `HasAntiAirNear`: an anti-air building covers the tile (within its range).
pub fn has_anti_air_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile) -> bool {
    let era = h.layout().era;
    let class = anti_air_class(era);
    let range = h.building(class).range;
    let units = of_type(h, class);
    any_within(h, &units, t, range * range)
}

/// `HasTownCenterNear`: a settlement, town centre or capitol within the distance.
pub fn has_town_center_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, distance: f32) -> bool {
    let mut units = of_type(h, known::unit::B_SETTLEMENT);
    units.extend(of_type(h, known::unit::B_TOWN_CENTER));
    units.extend(of_type(h, known::unit::B_CAPITOL));
    any_within(h, &units, t, distance * distance)
}

/// `HasGateNear`: a gate within the radius.
pub fn has_gate_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, radius: f32) -> bool {
    let squared = radius * radius;
    let era = h.layout().era;
    let units = of_type(h, gate_class(era));
    any_within(h, &units, t, squared)
}

/// `HasTowerNear`: a tower within the squared distance (the argument is already squared).
pub fn has_tower_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, squared: f32) -> bool {
    let era = h.layout().era;
    let units = of_type(h, tower_class(era));
    any_within(h, &units, t, squared)
}

/// `HasWallNear`: a wall within the squared distance.
pub fn has_wall_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile, squared: f32) -> bool {
    let era = h.layout().era;
    let units = of_type(h, wall_class(era));
    any_within(h, &units, t, squared)
}

/// `HasEnemyNear`: a real threat the player sees or remembers (`EECPNextSiteThreat`).
pub fn has_enemy_near<H: PlaceHost + ?Sized>(h: &mut H, t: Tile) -> bool {
    h.site_safety(t, None, SiteAccess::Unrestricted) == SiteSafety::Blocked
}
