//! Farms: their spots, their drop sites, and the next one that is free.

use super::*;

/// `EEGetResourceSpots` (0x24c6fc): appends the tiles around the unit (the ring's corners first, then its sides) that
/// are empty or hold only citizens and units the unit's complex unit may pass that are not foundations.
pub fn resource_spots(h: &mut dyn PlacementReader, unit: UuView, map: Option<MapHandle>, out: &mut Vec<Tile>) {
    if map.is_none() {
        return;
    }
    let size = unit.class().tile_size() + 2;
    let (x, y) = (unit.tile_x() - 1, unit.tile_y() - 1);
    let footprint = TileFootprint::square([x, y], size);
    let mut tiles = ring_corners_in(h, 0, footprint);
    tiles.extend(square_ring(footprint));
    for t in tiles {
        if h.tile_handle(map, t).is_none() {
            continue;
        }
        let free = h.occupants(map, t).into_iter().flatten().all(|u| {
            let other = h.record(Some(u));
            matches!(
                other.class().category(),
                EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
            ) || (h.passable(Some(u), unit.0.complex) && !other.0.own_foundation)
        });
        if free {
            out.push(t);
        }
    }
}

/// `EEGetFarmDropSites` (0x245903): appends the unit's player's granaries on the corners and sides of its footprint
/// (and on it, for a granary); whether `out` holds any.
pub fn farm_drop_sites(h: &mut dyn PlacementReader, unit: UuView, out: &mut Vec<UnitHandle>) -> bool {
    let cls = unit.class();
    let size = cls.tile_size();
    // The steps below are one footprint wide. Without a farm, or for a class without a size, they would never end.
    if size <= 0 {
        return false;
    }
    let (x, y) = (unit.tile_x(), unit.tile_y());
    let mut tiles = Vec::new();
    let mut dx = -size;
    while dx <= size {
        let mut dy = -size;
        while dy <= size {
            let t = cls.unit_type();
            if t == known::unit::B_GRANARY_IMPROVED || t == known::unit::B_GRANARY || dx != 0 || dy != 0 {
                tiles.push([x + dx, dy + y]);
            }
            dy += size;
        }
        dx += size;
    }
    let mut units = Vec::new();
    units_on_in(h, &tiles, &mut units);
    for u in units {
        let other = h.record(Some(u));
        let t = other.class().unit_type();
        if (t == known::unit::B_GRANARY_IMPROVED || t == known::unit::B_GRANARY) && other.0.player == unit.0.player {
            out.push(u);
        }
    }
    !out.is_empty()
}

/// Gather goals resolve targets by saved ID and sample height at their
/// tile centres. An installed grid can extend beyond the playable mesh.
pub(crate) fn installed_harvest_target(world: &crate::World, id: u32, target: UnitView<'_>) -> bool {
    let (x, y) = target.tile_or_far();
    world.unit_store.object_of(id) == Some(target.key())
        && target.class_in(world).is_some()
        && target.tile_in(world).is_some()
        && world.map().is_some_and(|map| map.terrain.is_valid_tile(x as u32, y as u32))
}

/// A field can be reached via a tile occupant or a retained gather
/// goal. Verify the complex owner before converting back to an order ID.
pub(in crate::units) fn installed_farm(world: &crate::World, farm: Option<UnitHandle>) -> bool {
    UnitView::from_world_handle(world, farm).is_some_and(|u| {
        u.valid() && u.class_in(world).is_some_and(|c| c.tile_size() > 0) && installed_harvest_target(world, u.id(), u)
    })
}

/// The full ring search holds one mutable borrow because checking a farm's
/// worker count can materialize an entry in the resource users table.
pub(in crate::units) trait FarmScan {
    fn placement<R>(&mut self, f: impl FnOnce(&mut dyn PlacementReader) -> R) -> R;
    fn farm_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        free_only: bool,
    ) -> Option<UnitHandle>;
}

impl FarmScan for crate::World {
    fn placement<R>(&mut self, f: impl FnOnce(&mut dyn PlacementReader) -> R) -> R {
        f(&mut super::super::uu_cases::View(self))
    }
    fn farm_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        free_only: bool,
    ) -> Option<UnitHandle> {
        super::super::step::UnitStep::for_tick(self, unit).farm_candidate(player, free_only)
    }
}

/// `EEGetTownCenterLastRing`: max(granary size, 3)^2 - 1.
fn town_center_last_ring(h: &mut dyn PlacementReader) -> i32 {
    let size = UuClassView(h.class_at(known::unit::B_GRANARY).unwrap_or_default().fields, None).tile_size();
    let m = size.max(3);
    m * m - 1
}

/// Reading the users map creates an entry. Only a built ordinary farm
/// needs this query, and only in a free-farm search.
pub(in crate::units) fn available_farm(
    complex: UuView,
    player: Option<PlayerHandle>,
    free_only: bool,
    users: impl FnOnce(Option<UnitHandle>) -> u32,
) -> Option<UnitHandle> {
    let ty = complex.class().unit_type();
    if !complex.class().fields().has_role(Role::Farm) || complex.hit_points() <= 0 || complex.0.player != player {
        return None;
    }
    let free = !free_only
        || (ty == known::unit::B_FARM && complex.is_built() && users(complex.obj()) == 0)
        || (!complex.is_built() && complex.num_builders() == 0);
    // Only a unit's record has a farm's class, so the record names one.
    complex.obj().filter(|_| free)
}

impl super::super::step::UnitStep<'_> {
    pub(in crate::units) fn farm_candidate(self, player: Option<PlayerHandle>, free_only: bool) -> Option<UnitHandle> {
        let unit = self.world.units().get(self.key?)?;
        unit.rts.tile_node?;
        let farm = self.world.units().key_of_opt(unit.unit.complex_unit);
        if super::super::rec::standalone_orders(self.world) && !installed_farm(self.world, farm) {
            return None;
        }
        let candidate = UuView(unit_record(self.world, farm));
        available_farm(candidate, player, free_only, |handle| self.world.units_mut().resource_users(handle))
    }
}

/// `EEFindFreeFarm` (0x245a19): the unit's player's first farm (or robotic farm) on the slot tiles ring by ring from
/// `ring` (free: a built farm nobody works or an unbuilt one nobody builds, with `free_only`); the units of every
/// ring so far are read again each ring, as the C++'s list grows. The ring reached goes back.
pub(in crate::units) fn find_free_farm<H: FarmScan + ?Sized>(
    h: &mut H,
    unit: UuView,
    free_only: bool,
    ring: &mut i32,
) -> Option<UnitHandle> {
    let mut r = *ring;
    let last = h.placement(town_center_last_ring);
    let from = unit.tile();
    let mut units = Vec::new();
    let mut result = None;
    let mut found = false;
    loop {
        if r > last {
            break;
        }
        let tiles = [crate::units::uu_tiles::slot_tile(from, r)];
        h.placement(|reader| units_on_in(reader, &tiles, &mut units));
        let mut i = 0;
        while !found && !units.is_empty() && i < units.len() {
            let other = units[i];
            i += 1;
            if let Some(farm) = h.farm_candidate(Some(other), unit.0.player, free_only) {
                found = true;
                result = Some(farm);
            }
        }
        r += 1;
        if found {
            break;
        }
    }
    *ring = r;
    result
}
