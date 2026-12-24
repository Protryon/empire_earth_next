//! gather_spot.rs: the spot search over a made-up world, the terrain flags over a made-up class host.

use super::*;
use crate::game_ids::TerrainType;

/// A world of sub sectors by tile: `subs[(x, y)]`, the ones with room for the gatherer, the heights.
#[derive(Default)]
struct World {
    reads: usize,
    change_after_try: Option<([i32; 2], u64)>,
    tiles: Vec<[i32; 2]>,
    unit: ([f32; 2], [i32; 2]),
    start: u64,
    subs: Vec<([i32; 2], u64)>,
    neighbors: Vec<(u64, u64)>,
    kinds: Vec<(u64, TileKind)>,
    flags: [bool; 17],
    room: Vec<[i32; 2]>,
    no_tile: Vec<[i32; 2]>,
    flag_reads: u32,
    placed: Vec<[i32; 2]>,
}

impl SpotMap for World {
    fn unit_place(&mut self, _unit: UnitHandle) -> ([f32; 2], [i32; 2]) {
        self.unit
    }
    fn resource_sub_sector(&mut self, _resource: Option<UnitHandle>) -> Option<AreaHandle> {
        AreaHandle::from_u64(self.start)
    }
    fn sub_sector_at(&mut self, x: i32, y: i32) -> Option<AreaHandle> {
        self.subs.iter().find(|(t, _)| *t == [x, y]).and_then(|s| AreaHandle::from_u64(s.1))
    }
    fn is_neighbor(&mut self, start: Option<AreaHandle>, other: Option<AreaHandle>) -> bool {
        self.neighbors.contains(&(AreaHandle::opt_u64(start), AreaHandle::opt_u64(other)))
    }
    fn kind(&mut self, sub: Option<AreaHandle>) -> Option<TileKind> {
        self.kinds.iter().find(|k| k.0 == AreaHandle::opt_u64(sub)).map(|k| k.1)
    }
    fn terrain_flags(&mut self, _unit: UnitHandle) -> [bool; 17] {
        self.flag_reads += 1;
        self.flags
    }
    fn placement(&mut self, unit: UnitHandle, tile: [i32; 2]) -> Option<Placement> {
        (!self.no_tile.contains(&tile)).then_some(Placement {
            tile,
            class: UnitClassHandle::from_u64(unit.raw_u64()),
            height: tile[0] as f32 * 0.25,
        })
    }
}

impl SpotWorld for World {
    type Map<'w> = Self;
    fn read<R>(&mut self, f: impl FnOnce(&mut Self::Map<'_>) -> R) -> R {
        self.reads += 1;
        f(self)
    }
    fn resource_tiles(&mut self, _resource: Option<UnitHandle>) -> Vec<[i32; 2]> {
        self.tiles.clone()
    }
    fn place_on_tile(&mut self, unit: UnitHandle, site: &Placement, io: &mut [f32; 3]) -> bool {
        assert_eq!(UnitClassHandle::from_u64(unit.raw_u64()), site.class);
        let [x, y] = site.tile;
        self.placed.push(site.tile);
        if let Some((at, next)) = self.change_after_try.take() {
            self.subs.iter_mut().find(|(tile, _)| *tile == at).unwrap().1 = next;
        }
        if self.room.contains(&site.tile) {
            io[0] = x as f32 + 0.5;
            io[1] = y as f32 + 0.5;
            true
        } else {
            false
        }
    }
}

#[test]
fn a_failed_placement_can_change_the_next_subsector() {
    let mut w = World {
        tiles: vec![[1, 1], [2, 2], [3, 3], [4, 4]],
        start: 7,
        subs: vec![([1, 1], 8), ([2, 2], 7), ([3, 3], 8), ([4, 4], 7)],
        room: vec![[3, 3], [4, 4]],
        change_after_try: Some(([3, 3], 7)),
        ..Default::default()
    };
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), Some([3.5, 3.5, 0.75]));
    assert_eq!(w.placed, [[2, 2], [3, 3]]);
    assert_eq!(w.reads, 2); // sort in the first scan, reread only after failed placement
}

#[test]
fn the_nearest_tile_in_the_resources_sub_sector_wins() {
    let mut w = World {
        tiles: vec![[10, 10], [2, 2], [5, 5]],
        unit: ([0.0, 0.0], [0, 0]),
        start: 7,
        subs: vec![([10, 10], 7), ([2, 2], 7), ([5, 5], 7)],
        room: vec![[2, 2], [5, 5], [10, 10]],
        ..Default::default()
    };
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), Some([2.5, 2.5, 0.5]));
    assert_eq!(w.placed, vec![[2, 2]]);
}

#[test]
fn a_full_tile_falls_through_to_the_next_and_others_last() {
    let mut w = World {
        tiles: vec![[1, 1], [3, 3], [4, 4]],
        unit: ([0.0, 0.0], [9, 9]),
        start: 7,
        // (1,1) another, unreachable sub sector; (3,3) the start's but full; (4,4) a neighbour of a passable kind
        subs: vec![([1, 1], 8), ([3, 3], 7), ([4, 4], 9)],
        neighbors: vec![(7, 9)],
        kinds: vec![(9, TileKind::Water)],
        flags: {
            let mut f = [false; 17];
            f[2] = true;
            f
        },
        room: vec![[1, 1], [4, 4]],
        ..Default::default()
    };
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), Some([4.5, 4.5, 1.0]));
    assert_eq!(w.flag_reads, 1, "the flags are read for the neighbour only");
    // only the nearest tile of another sub sector: the second pass
    w.room = vec![[1, 1]];
    w.placed.clear();
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), Some([1.5, 1.5, 0.25]));
    assert_eq!(w.placed, vec![[3, 3], [4, 4], [1, 1]]);
    assert_eq!(w.flag_reads, 2, "once a search");
}

#[test]
fn the_gatherers_own_tile_is_taken_and_a_missing_map_tile_is_not() {
    let mut w = World {
        tiles: vec![[6, 6]],
        unit: ([6.0, 6.0], [6, 6]),
        start: 7,
        room: vec![[6, 6]],
        no_tile: vec![[6, 6]],
        ..Default::default()
    };
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), None);
    assert!(w.placed.is_empty());
    w.no_tile.clear();
    assert_eq!(find_spot(&mut w, UnitHandle::fixture(1), Some(UnitHandle::fixture(2))), Some([6.5, 6.5, 1.5]));
}

#[test]
fn accessibility_by_the_gatherers_category() {
    let mut yes = || true;
    let mut no = || false;
    assert!(accessible(Some(EEUnitCategory::kUnitCategoryLandCitizen), Some(TerrainType::LAND), &mut yes, &mut || {
        true
    }));
    assert!(!accessible(
        Some(EEUnitCategory::kUnitCategoryLandCitizen),
        Some(TerrainType::DEEP_WATER),
        &mut yes,
        &mut || true
    ));
    assert!(accessible(
        Some(EEUnitCategory::kUnitCategoryNavalCitizen),
        Some(TerrainType::DEEP_WATER),
        &mut || true,
        &mut || { true }
    ));
    assert!(!accessible(
        Some(EEUnitCategory::kUnitCategoryNavalCitizen),
        Some(TerrainType::LAND),
        &mut || true,
        &mut || true
    ));
    assert!(!accessible(Some(EEUnitCategory::kUnitCategoryLandCitizen), None, &mut || true, &mut || true));
    assert!(!accessible(
        Some(EEUnitCategory::kUnitCategoryProjectile),
        Some(TerrainType::LAND),
        &mut || true,
        &mut || true
    ));
    let mut asked = false;
    assert!(!accessible(Some(EEUnitCategory::kUnitCategoryLandCitizen), Some(TerrainType::LAND), &mut no, &mut || {
        asked = true;
        true
    }));
    assert!(!asked, "the gather point is asked only in the same continent");
}

#[test]
fn the_flags_of_a_land_unit_a_ship_and_an_aircraft() {
    let mut asked = Vec::new();
    let land =
        TerrainClass { domains: Domains::LAND, water_kind: 0, can_cross_forest: false, unit_type: ClassId::new(5) };
    let f = terrain_flags(
        land,
        Some(UnitHandle::fixture(1)),
        1 << 14,
        &mut |t| {
            asked.push(t);
            [TerrainType::LAND, TerrainType::CLIFF].contains(&t)
        },
        &mut |_| false,
    );
    assert!(
        f[TileKind::Land as usize]
            && f[TileKind::Cliff as usize]
            && f[TileKind::Forest as usize]
            && !f[TileKind::Water as usize]
            && !f[TileKind::Space as usize]
            && !f[TileKind::Gate as usize]
    );
    assert_eq!(
        asked.iter().map(|t: &TerrainType| t.raw()).collect::<Vec<_>>(),
        [0xa, 0, 9, 1, 1, 0xc],
        "the original's order, the water test twice"
    );
    let ship =
        TerrainClass { domains: Domains::SEA, water_kind: 1, can_cross_forest: true, unit_type: ClassId::new(5) };
    let f = terrain_flags(
        ship,
        None,
        0,
        &mut |t| [TerrainType::DEEP_WATER, TerrainType::SHALLOW_WATER].contains(&t),
        &mut |ty| ty == ClassId::new(5),
    );
    assert!(
        f[TileKind::Water as usize]
            && f[TileKind::Shallows as usize]
            && !f[TileKind::Shore as usize]
            && !f[TileKind::ShallowsShore as usize]
            && f[TileKind::NearShore as usize]
    );
    assert!(f[TileKind::ShallowsNearShore as usize] && f[TileKind::Forest as usize] && f[TileKind::Gate as usize]);
    let air = TerrainClass { domains: Domains::AIR, ..Default::default() };
    let f = terrain_flags(air, Some(UnitHandle::fixture(1)), 0, &mut |_| false, &mut |_| unreachable!());
    assert!(f[..TileKind::Space as usize].iter().all(|&b| b) && !f[TileKind::Space as usize]);
}
