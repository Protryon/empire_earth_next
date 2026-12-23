//! Resolve scenario object queries for units, selection, areas, terrain,
//! chat and player unit lists. Tile queries keep their geometry order.

// c_long/c_ulong are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::UnitHandle;
use crate::scenario::placement::TileQuery;

/// `kTerrainDeepWater`, `kTerrainShallowWater`.
pub(crate) const TERRAIN_DEEP_WATER: i64 = 1;
pub(crate) const TERRAIN_SHALLOW_WATER: i64 = 10;

/// Selection uses the complex unit in an active group but the original
/// unit for the viewed-unit comparison.
pub(super) fn selected_by(
    world: &crate::World,
    player: Option<crate::ids::PlayerHandle>,
    unit: Option<UnitHandle>,
) -> bool {
    let Some(p) = world.player_by_handle(player) else {
        return false;
    };
    let complex = world
        .units()
        .id_of_handle(unit)
        .and_then(|id| world.units().get(id))
        .and_then(|u| world.units().key_of(u.unit.mComplexUnit?));
    world
        .groups()
        .get_raw(p.objects.mActiveGroup.map_or(0, crate::ids::GroupId::to_raw))
        .zip(complex)
        .is_some_and(|(group, complex)| group.units.contains(&complex))
        || p.objects.mViewedUnit.raw() as u64 == UnitHandle::opt_u64(unit)
}

pub(super) fn dry_tile(terrain: Option<i32>) -> bool {
    terrain.is_some_and(|t| !matches!(i64::from(t), TERRAIN_DEEP_WATER | TERRAIN_SHALLOW_WATER))
}

pub(super) fn area_result(result: Option<bool>) -> i64 {
    result.map_or(-1, i64::from)
}

/// The condition and last chat are copied together, then folded outside the world borrow.
pub(super) fn chat_contains(mut needle: Vec<u8>, mut haystack: Vec<u8>) -> bool {
    for text in [&mut needle, &mut haystack] {
        let end = text.iter().position(|&byte| byte == 0).unwrap_or(text.len());
        ee_base::plat_core::utf8::map_in_place(&mut text[..end], ee_base::plat_core::utf8::fold);
    }
    if needle.is_empty() {
        !haystack.is_empty()
    } else {
        haystack.windows(needle.len()).any(|window| window == needle)
    }
}

/// Produce a fresh list in the order emitted by each geometry query.
pub(super) fn tiles(
    scene: super::world_views::ScenarioContext<'_>,
    op: TileQuery,
    sim_world: &crate::World,
) -> Vec<(i32, i32)> {
    let list = match op {
        TileQuery::Side(a, b, c) => crate::units::uu_direct::square_ring(sim_world, a, b, c, c, true),
        TileQuery::Corner(a, b, c) => {
            crate::units::uu_direct::ring_corners(scene.owner(), 0, a, b, c, c, true, sim_world)
        }
        TileQuery::NearPoint(a, b, distance) => {
            let mut list = Vec::new();
            // The live entry adds the capture note before invoking the geometry query.

            #[cfg(not(test))]
            crate::units::uu_ffi::tiles_near_point_recorded(sim_world, [a as f32, b as f32, 0.0], distance, &mut list);
            #[cfg(test)]
            crate::units::uu_tiles::tiles_near_point(a as f32, b as f32, distance, &mut list);
            list
        }
        TileQuery::Area(_) => return Vec::new(),
    };
    list.into_iter().map(|t| (t[0], t[1])).collect()
}

/// TEST ONLY: the SMAR record's hash of an area's tiles (`EESMArea::GetTiles`): FNV-1a 64 over each tile's x and y as
/// 32-bit little-endian ints.
pub fn tiles_hash(tiles: impl IntoIterator<Item = (i32, i32)>) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for (x, y) in tiles {
        for byte in x.to_le_bytes().into_iter().chain(y.to_le_bytes()) {
            h = (h ^ byte as u64).wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// [`tiles_hash`] of `tiles`.
pub fn ee_scenario_tiles_hash(tiles: &[(i32, i32)]) -> u64 {
    tiles_hash(tiles.iter().copied())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;

    #[test]
    fn tile_queries_keep_geometry_order_without_sharing_a_scratch_list() {
        let sim_world = &mut crate::World::new();
        let mut expected = Vec::new();
        crate::units::uu_tiles::tiles_near_point(3., 4., 2.5, &mut expected);
        assert!(!expected.is_empty());
        let near = tiles(Default::default(), TileQuery::NearPoint(3, 4, 2.5), sim_world);
        assert_eq!(near, expected.into_iter().map(|[x, y]| (x, y)).collect::<Vec<_>>());
        assert!(tiles(Default::default(), TileQuery::Area(0), sim_world).is_empty());
    }

    #[test]
    fn the_tiles_hash_is_fnv_over_the_ints() {
        assert_eq!(tiles_hash(std::iter::empty()), 0xcbf2_9ce4_8422_2325);
        let xy = [(1, -2), (300, 4)];
        let h = ee_scenario_tiles_hash(&xy);
        let mut want: u64 = 0xcbf2_9ce4_8422_2325;
        for v in [1i32, -2, 300, 4] {
            for byte in v.to_le_bytes() {
                want = (want ^ byte as u64).wrapping_mul(0x100000001b3);
            }
        }
        assert_eq!(h, want);
    }

    #[test]
    fn selection_checks_the_active_group_and_viewed_unit() {
        let sim_world = &mut crate::World::new();
        use crate::world::group::Group;
        let f = crate::world::view_tests::fixture(sim_world);
        let player = crate::ids::PlayerHandle::from_raw(f.player_addr);
        let unit = f.soldier_addr as u64;
        super::super::world_views::write_world(|world| {
            assert!(!selected_by(world, player, UnitHandle::from_u64(unit)));
            assert!(selected_by(world, player, UnitHandle::from_u64(0x55)));
            let id = world
                .groups_mut()
                .alloc(Group { units: vec![UnitHandle::from_u64(unit).unwrap()], ..Default::default() });
            world.player_by_handle_mut(player).unwrap().objects.mActiveGroup = Some(id);
            assert!(selected_by(world, player, UnitHandle::from_u64(unit)));
            world.groups_mut().remove(id);
            assert!(!selected_by(world, player, UnitHandle::from_u64(unit)));
        });
    }

    #[test]
    fn missing_area_and_water_tiles_are_distinct() {
        assert_eq!(area_result(None), -1);
        assert_eq!(area_result(Some(true)), 1);
        assert_eq!(area_result(Some(false)), 0);
        assert!(dry_tile(Some(4)));
        assert!(!dry_tile(Some(TERRAIN_DEEP_WATER as i32)));
        assert!(!dry_tile(Some(TERRAIN_SHALLOW_WATER as i32)));
        assert!(!dry_tile(None));
    }

    #[test]
    fn chat_and_unit_fields() {
        assert!(chat_contains(b"CaStLe".to_vec(), b"Near the CASTLE".to_vec()));
        assert!(!chat_contains(b"missing".to_vec(), b"word".to_vec()));
        assert!(chat_contains(Vec::new(), b"word".to_vec()));
        assert!(!chat_contains(Vec::new(), Vec::new()));
    }
}
