//! Queries for placement and resource centres. Collect ordered handles and
//! coordinates in the source arena before performing operations that can
//! change the map or re-enter the simulation.

// `c_long` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

/// `kAreaEffectMoraleFromBuildings` (ee/EEAreaEffectKindIDs.h)
#[cfg(not(test))]
const AREA_EFFECT_MORALE_FROM_BUILDINGS: i64 = 5;

/// `EEComplexUnit::DistanceSquaredToUnit` (0x...: EECPResourceCenter.cpp's): from this unit's location to the other's
/// (its complex unit's location, else its tile), `dx * dx + dy * dy` in f32 as the original.
pub fn distance_squared_to(from: [f32; 3], to: Result<[f32; 3], (i32, i32)>) -> f32 {
    let (dy, dx) = match to {
        Ok(p) => (from[1] - p[1], from[0] - p[0]),
        Err((x, y)) => (from[1] - y as f32, from[0] - x as f32),
    };
    dx * dx + dy * dy
}

/// The original's `std::sort` of (key, index) pairs by the key (MSVC's, the same order of ties);
/// the indices in their sorted order.
pub fn sort_order(keys: &[i64]) -> Vec<u32> {
    let mut pairs: Vec<(i64, u32)> = keys.iter().enumerate().map(|(i, &k)| (k, i as u32)).collect();
    crate::units::msvc_sort::sort_by(&mut pairs, |a, b| a.0 < b.0);
    pairs.into_iter().map(|p| p.1).collect()
}

/// Snapshot only handles. Population and visibility queries can enter the world again.
pub(super) fn human_players_in(world: &crate::World, count: u32) -> Vec<u64> {
    world
        .players()
        .filter(|(id, p)| id.index() > 0 && id.index() < count as usize && p.is_human())
        .map(|(_, p)| p.as_handle())
        .collect()
}

/// Null slots must stay distinguishable from live slots with an
/// unresolvable town record. The latter use the original zero defaults.
pub(super) fn towns_in(w: &crate::World, owner: &crate::world::Player) -> Vec<Option<(u16, [i32; 2])>> {
    let player = crate::world::PlayerView::from_player(owner);
    (0..player.towns_len())
        .map(|i| {
            let handle = player.town_handle(i);
            if handle == 0 {
                return None;
            }
            let Some(row) = w.towns().get(handle) else { return Some((0, [0, 0])) };
            let center = row.area.area.hull_center;
            Some((row.town.mContinent, [center.x, center.y]))
        })
        .collect()
}

/// Unlike the choke point query, adjacent shore tiles are appended to
/// the existing walk. The last point in the contour is visited first.
pub(super) fn append_shore(
    out: &mut Vec<[i32; 2]>,
    shore: Vec<[i32; 2]>,
    id: u16,
    mut adjacent: impl FnMut([i32; 2], u16) -> bool,
) {
    out.extend(shore.into_iter().rev().filter(|&tile| id == 0 || adjacent(tile, id)));
}

pub(super) fn tile_in(map: &crate::world::Map, [x, y]: [i32; 2]) -> Option<&crate::world::Tile> {
    map.tile(i64::from(x), i64::from(y))
}

/// Resolve every link against the owner of the unit list. The search
/// consumes the resulting values after the World borrow ends.
pub(super) fn owned_placements_in(
    w: &crate::World,
    owner: &crate::world::Player,
) -> Vec<super::place_host::OwnedPlacement> {
    crate::world::PlayerView::from_player(owner)
        .units_in(w)
        .map(|u| {
            let class = u.class_in(w);
            let (x, y) = u.tile_xy();
            super::place_host::OwnedPlacement {
                unit_type: class.map_or(0, |c| c.unit_type() as i32),
                tile: [x as i32, y as i32],
                hit_points: u.hit_points() as i32,
                complex: u.complex_unit_in(w).is_some(),
                land_building: class.is_some_and(|c| c.unit_class().fields.mIsLandBuildingClass),
                wall: class.is_some_and(|c| c.unit_class().fields.mIsWall),
            }
        })
        .collect()
}

/// Read the unit, class and complex-unit links from one arena. The drop-site
/// rule dispatches by category, independently of the class's placement flag.
pub(super) fn unit_info_in(w: &crate::World, u: crate::world::UnitView<'_>) -> super::place_host::EeCpUnitInfo {
    let (x, y) = u.tile_xy();
    let mut i = super::place_host::EeCpUnitInfo {
        tile: [x as i32, y as i32],
        id: u.id(),
        hit_points: u.hit_points() as i32,
        resource_amount: u.resource_amount() as i32,
        resource_type: u.resource_type() as i32,
        valid: u8::from(u.valid()),
        has_tile: u8::from(u.tile_in(w).is_some()),
        has_tile_node: u8::from(u.has_tile_node()),
        player: u.player_in(w).map_or(0, |p| p.handle()),
        ..Default::default()
    };
    if let Some(c) = u.class_in(w) {
        let fields = &c.unit_class().fields;
        i.has_class = 1;
        i.unit_type = fields.mUnitType as i32;
        i.tile_size = fields.mTileSize;
        i.category = fields.mCategory as i32;
        i.family = fields.mFamily as i32;
        i.technology = fields.mTechnology;
        i.land_building = u8::from(fields.mIsLandBuildingClass);
        i.wall = u8::from(fields.mIsWall);
        i.drop_site = u8::from(fields.is_drop_site());
    }
    if let Some(c) = u.complex_unit_in(w) {
        i.complex = c.handle();
        let (x, y) = c.tile_xy();
        i.complex_tile = [x as i32, y as i32];
        i.complex_hit_points = c.hit_points() as i32;
        i.complex_built = u8::from(c.is_built());
        i.facing = c.facing() as u32;
        i.previous_part = w.units().handle_of_opt(c.previous_part_id());
        i.next_part = w.units().handle_of_opt(c.next_part_id());
    }
    i
}

/// The region walk, footprint reads, house predicate and final ID-based
/// duplicate removal must all observe the same map and unit arena.
pub(super) fn houses_in_rect(
    world: &crate::World,
    rect: crate::units::uu_reads::TileRect,
    player: u64,
    include_built: bool,
    units: &mut Vec<u64>,
) {
    let Some(regions) = world.map().and_then(|m| m.unit_regions_ref()) else { return };
    let footprint = |handle| {
        let Some(u) = world.units().get_by_handle(handle) else { return Default::default() };
        let size = u.unit.mUnitClass.and_then(|class| world.class(class)).map_or(0, |c| c.fields.mTileSize);
        ([u.rts.mTileX, u.rts.mTileY], u.rts.mUnitID, size)
    };
    let keep = |handle| {
        crate::world::UnitView::from_world_handle(world, handle).is_some_and(|u| {
            u.player_in(world).map_or(0, |p| p.handle()) == player
                && u.class_in(world).is_some_and(|c| c.unit_type() == 0x25)
                && (include_built || !u.is_built())
                && u.hit_points() > 0
        })
    };
    crate::units::uu_reads::units_in_rectangle(regions, rect, footprint, keep, units);
}

#[cfg(not(test))]
pub(crate) use game::*;

#[cfg(not(test))]
mod game {

    use super::*;

    /// The tile grid and the units whose footprints occupy it belong to
    /// the same World. A missing map contributes no houses or terrain.
    pub(crate) fn with_map<R>(read: impl FnOnce(&crate::World, &crate::world::Map) -> R) -> Option<R> {
        crate::cp::cp_world(|w| w.map().map(|map| read(w, map)))
    }

    pub(crate) fn classes<R>(read: impl FnOnce(&crate::world::UnitClassTable) -> R) -> R {
        crate::cp::cp_world(|w| read(w.unit_classes()))
    }

    pub(crate) fn class<R: Default>(index: i32, read: impl FnOnce(&crate::world::UnitClass) -> R) -> R {
        let Ok(index) = u16::try_from(index) else { return R::default() };
        classes(|table| table.get(crate::ids::ClassId::new(index)).map(read).unwrap_or_default())
    }

    /// Read the ordered list while the unit is live. Recounting can call
    /// back into the simulation, so return just the matching typed handle.
    pub(crate) fn morale_effect(
        unit: u64,
        records: &crate::tech::area_records::AreaRecords,
    ) -> Option<crate::ids::AreaEffectHandle> {
        crate::cp::read_unit(unit, |_, u| {
            if !u.is_complex() {
                return None;
            }
            u.complex_fields()
                .mAreaEffects
                .items()
                .iter()
                .copied()
                .find(|e| records.fields(e.raw()).mKind as i64 == AREA_EFFECT_MORALE_FROM_BUILDINGS)
        })
        .flatten()
    }

    /// `EEComplexUnit::DistanceSquaredToUnit(other)` of the complex unit `unit`.
    pub(crate) fn distance_squared_to_unit(unit: u64, other: u64) -> f32 {
        let (from, to) = crate::cp::cp_world(|w| {
            let units = w.units();
            let from = crate::cp::unit_id_in(w, unit).and_then(|id| units.get(id)).map_or([0.0; 3], |u| {
                let m = u.physical_model.location.m;
                [m[0][3], m[1][3], m[2][3]]
            });
            let to = crate::cp::unit_id_in(w, other).and_then(|id| units.get(id)).map_or(Err((0, 0)), |o| {
                if let Some(c) = o.unit.mComplexUnit.and_then(|cid| units.get(cid)) {
                    let m = c.physical_model.location.m;
                    Ok([m[0][3], m[1][3], m[2][3]])
                } else {
                    Err((o.rts.mTileX, o.rts.mTileY))
                }
            });
            (from, to)
        });
        distance_squared_to(from, to)
    }

    /// `EEComplexUnit::DistanceSquaredToUnit`.
    pub fn ee_cp_distance_squared_to_unit(unit: u64, other: u64) -> f32 {
        distance_squared_to_unit(unit, other)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn human_roster_excludes_nature_computers_and_unloaded_slots() {
        use crate::ids::PlayerId;
        use crate::units::player_kind::EeUnitsPlayerKindTag;
        use crate::world::Player;

        let mut world = crate::World::new();
        for slot in [4, 2, 0, 6, 3] {
            let mut player = Box::new(Player::new());
            player.kind.mKind = if slot == 3 { EeUnitsPlayerKindTag::Computer } else { EeUnitsPlayerKindTag::Human };
            world.set_player(PlayerId::new(slot).unwrap(), player);
        }
        let handle = |slot| world.player_handle(PlayerId::new(slot).unwrap());
        assert_eq!(human_players_in(&world, 5), [handle(2), handle(4)]);
        assert_eq!(human_players_in(&world, 7), [handle(2), handle(4), handle(6)]);
        assert!(human_players_in(&world, 0).is_empty());
    }

    #[test]
    fn house_search_keeps_input_and_deduplicates_large_buildings_by_id() {
        use crate::ids::{ClassId, PlayerId};
        use crate::world::{Map, Player, Unit, UnitClass};

        let mut w = crate::World::new();
        let owner = PlayerId::new(1).unwrap();
        w.set_player(owner, Box::new(Player::new()));
        let player = w.player_handle(owner);
        let class_id = ClassId::new(1);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 0x25;
        class.fields.mTileSize = 2;
        w.unit_classes_mut().insert(class_id, class);
        let mut map = Box::new(Map::new(1.0));
        map.init_unit_regions(2, 4);
        let mut house = |id, x, built, health| {
            let mut u = Box::new(Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.rts.mPlayer = Some(owner);
            u.rts.mUnitID = id;
            u.rts.mTileX = x;
            u.rts.mTileY = 2;
            u.unit.mUnitClass = Some(class_id);
            u.unit.mHitPoints = health;
            u.complex.mIsBuilt = built;
            let h = w.units_mut().insert(u, false).1;
            map.unit_regions_mut().unwrap().footprint(x, 2, 2, h, true);
            h
        };
        let unfinished = house(2, 3, false, 1);
        let built = house(1, 4, true, 2);
        house(3, 3, false, 0);
        house(4, 5, false, 2);
        w.install_map(map);
        let rect = (3, 2, 4, 2);
        let mut found = Vec::new();
        houses_in_rect(&w, rect, player, false, &mut found);
        assert_eq!(found, [unfinished]);
        houses_in_rect(&w, rect, 0, true, &mut found);
        assert_eq!(found, [unfinished]);
        houses_in_rect(&w, rect, player, true, &mut found);
        assert_eq!(found, [built, unfinished]);
    }

    #[test]
    fn placement_resolves_class_and_complex_links_in_the_supplied_arena() {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(1);
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeMechZeusPrototype as u32;
        class.fields.mTechnology = 703;
        w.unit_classes_mut().insert(cid, class);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(cid);
        unit.rts.mTileX = 9;
        unit.unit.mHitPoints = 100;
        let (id, h) = w.units_mut().insert(unit, false);
        w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let info = |handle| {
            crate::world::UnitView::from_world_handle(&w, handle).map(|u| unit_info_in(&w, u)).unwrap_or_default()
        };
        let found = info(h);
        assert_eq!((found.tile[0], found.technology, found.drop_site), (9, 703, 1));
        assert_eq!((found.complex, found.complex_hit_points), (h, 100));
        assert_eq!(info(0), Default::default());
    }

    #[test]
    fn owner_scan_preserves_order_and_ignores_a_replaced_complex_link() {
        let mut world = crate::World::new();
        let mut class = crate::world::UnitClass::new();
        class.fields.mUnitType = 77;
        class.fields.mIsLandBuildingClass = true;
        class.fields.mIsWall = true;
        let class_id = crate::ids::ClassId::new(1);
        world.unit_classes_mut().insert(class_id, class);
        let mut owner = crate::world::Player::new();
        let mut insert = |x| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.unit.mUnitClass = Some(class_id);
            u.rts.mTileX = x;
            u.unit.mHitPoints = 40;
            world.units_mut().insert(u, false)
        };
        let (first, handle) = insert(21);
        let (next, _) = insert(9);
        let (stale, _) = insert(2);
        owner.objects.mFirstUnit = crate::units::player_objects::UnitPtrHandle::from_raw(handle as usize);
        world.units_mut().get_mut(first).unwrap().rts.mNext = Some(next);
        world.units_mut().get_mut(first).unwrap().unit.mComplexUnit = Some(first);
        world.units_mut().get_mut(next).unwrap().unit.mComplexUnit = Some(stale);
        world.units_mut().remove(stale);
        world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let scan = owned_placements_in(&world, &owner);
        assert_eq!(scan.len(), 2);
        assert_eq!((scan[0].tile[0], scan[1].tile[0]), (21, 9));
        assert_eq!((scan[0].unit_type, scan[0].hit_points), (77, 40));
        assert!(scan[0].complex && scan[0].land_building && scan[0].wall);
        assert!(!scan[1].complex);
    }

    #[test]
    fn placement_reads_only_the_supplied_map() {
        let mut w = crate::World::new();
        assert!(w.map().and_then(|m| tile_in(m, [0, 0])).is_none());
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        map.set_grid_slot(0, 0, Some(0));
        map.tile_mut(0, 0).unwrap().set_terrain_type(7);
        w.install_map(map);
        let map = w.map().unwrap();
        let tile = tile_in(map, [0, 0]).unwrap();
        assert_eq!(tile.terrain_type(), 7);
        assert!(tile.units().is_empty());
        assert!(tile_in(map, [-1, 0]).is_none());
    }

    #[test]
    fn shore_walk_preserves_existing_tiles_and_reverses_matching_points() {
        let mut path = vec![[9, 1]];
        append_shore(&mut path, vec![[1, 2], [3, 4], [5, 6]], 7, |[x, _], id| id == 7 && x != 3);
        assert_eq!(path, [[9, 1], [5, 6], [1, 2]]);
        append_shore(&mut path, vec![[3, 4], [7, 8]], 0, |_, _| panic!("unrestricted shore"));
        assert_eq!(path, [[9, 1], [5, 6], [1, 2], [7, 8], [3, 4]]);
    }

    #[test]
    fn town_slots_keep_missing_entries_and_signed_centers() {
        use crate::units::player_lists::PlayerList;
        let mut w = crate::World::new();
        let mut player = Box::new(crate::world::Player::new());
        let town = w.towns_mut().alloc_town(player.as_handle()).1;
        let stale = w.towns_mut().alloc_town(player.as_handle()).1;
        w.towns_mut().remove_town(stale).unwrap();
        let row = w.towns_mut().get_mut(town).unwrap();
        row.town.mContinent = 13;
        row.area.area.hull_center.x = -7;
        row.area.area.hull_center.y = -11;
        player.lists = Some(Box::default());
        player.lists.as_mut().unwrap()[PlayerList::Towns].extend([0, stale, town]);
        assert_eq!(towns_in(&w, &player), [None, Some((0, [0, 0])), Some((13, [-7, -11]))]);
    }

    #[test]
    fn the_distance_is_squared_in_the_ground_plane() {
        assert_eq!(distance_squared_to([1.0, 2.0, 9.0], Ok([4.0, 6.0, 0.0])), 25.0);
        assert_eq!(distance_squared_to([1.5, 2.0, 0.0], Err((1, 3))), 1.25);
    }

    #[test]
    fn the_sort_keeps_msvc_ties_and_orders_by_key() {
        assert_eq!(sort_order(&[3, 1, 2]), vec![1, 2, 0]);
        assert_eq!(sort_order(&[]), Vec::<u32>::new());
        let order = sort_order(&[5, 5, 1]);
        assert_eq!(order[0], 2);
    }
}
