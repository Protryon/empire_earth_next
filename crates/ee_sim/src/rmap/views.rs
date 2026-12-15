//! The random map's reads of the map it makes, its tiles, the unit classes, the players and the units it places,
//! answered by the world views (game core lane, round 17: the single-statement reads of `ee_rmap_cpp`,
//! EERandomMap.cpp, gone). Each is the C++'s expression: `GetTile`'s unsigned compare, a NULL member 0.

// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use crate::units::rec;
use crate::units::rec::MapSource;

/// The installed map can be distinct from the most recently created one when
/// the editor tests a scenario. Resolve the requested handle on every pass.
pub fn dimensions(map: usize) -> (i64, i64, i64) {
    MapSource::Installed(map as u64)
        .read(|_, m| (m.rts.mL195610 as i64, m.rts.mL195614 as i64, m.size()))
        .unwrap_or_default()
}

#[derive(Debug, PartialEq)]
pub(super) struct TileSample {
    pub terrain_type: i32,
    pub height: f32,
    /// Preserve an occupied tile even if its first unit has gone stale.
    /// The wall pass resolves the unit before using any of its fields.
    pub first: Option<usize>,
}

pub(super) fn tile(map: usize, x: i64, y: i64) -> Option<TileSample> {
    MapSource::Installed(map as u64).read(|_, m| {
        let tile = m.tile(x, y)?;
        Some(TileSample {
            terrain_type: tile.terrain_type(),
            height: tile.height(),
            first: tile.units().first().map(|&unit| unit as usize),
        })
    })?
}

/// A specific player's tile centre, or the map centre for player zero.
/// The centre is rounded differently when looking up its elevation.
pub(super) fn start_location(map: usize, position: Option<[f32; 2]>, characteristics: Option<u32>) -> [f32; 3] {
    let point = |size: i32| match position {
        Some([x, y]) => {
            let (x, y) = (x + 0.5, y + 0.5);
            (x, y, super::math::floor_unsigned(x) as i64, super::math::floor_unsigned(y) as i64)
        }
        None => {
            let middle = (size as f32 + 1.0) * 0.5;
            (middle, middle, (size / 2) as i64, (size / 2) as i64)
        }
    };
    let locate = |m: &crate::world::Map| {
        let (x, y, i, j) = point(m.size() as i32);
        [x, y, m.tile(i, j).map_or(0.0, |tile| tile.height())]
    };
    // Publish only a completed attempt. In the editor the active map
    // receiving the flags may differ from the map used for elevation.
    if let Some(flags) = characteristics {
        let active = MapSource::Active(0).edit(|m| {
            m.fields.mMapCharacteristics = flags;
            (m.as_handle() == map as u64).then(|| locate(m))
        });
        if let Some(location) = active.flatten() {
            return location;
        }
    }
    MapSource::Installed(map as u64).read(|_, m| locate(m)).unwrap_or_else(|| {
        let (x, y, _, _) = point(0);
        [x, y, 0.0]
    })
}

/// The generator uses the table size, including empty slots. Keep script
/// names separate so no class or name handle survives a game callback.
pub(super) fn class_names(table: &crate::world::UnitClassTable, names: &mut Vec<(Vec<u8>, i32, u32)>) -> u32 {
    for i in 0..table.len() {
        let Some(class) = table.at(i).filter(|c| c.fields.mIsEnabled) else { continue };
        let Some(name) = super::rmv::script_name(class.name_ustring().text_bytes()) else { continue };
        names.push((name, i as i32, (class.fields.mTileSize as i32).max(1) as u32));
    }
    table.len() as u32
}

#[derive(Clone, Copy)]
pub(super) struct Class {
    pub handle: usize,
    pub placement: super::game::EeRmapGameClass,
    pub terrain_types: [bool; 17],
}

/// Resolve a live slot and copy the placement facts before any host call.
pub(super) fn class(index: u32) -> Option<Class> {
    rec::with_class_ref(rec::ClassRef::at(index as usize)?, |c, _| {
        let kinds = crate::units::kinds::class_kinds_of(c.fields.mCategory as u32);
        Class {
            handle: c.as_handle() as usize,
            placement: super::game::EeRmapGameClass {
                tile_size: c.fields.mTileSize as i32,
                is_wall: c.fields.mIsWall as u8,
                is_land_citizen: u8::from(kinds & crate::units::kinds::EE_CLASS_KIND_LAND_CITIZEN != 0),
            },
            terrain_types: c.fields.mTerrainTypes,
        }
    })
}

/// A unit's members the random map reads.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RmapUnitReads {
    /// `mComplexUnit` (0: none)
    pub complex: usize,
    pub player: usize,
    pub ai_kind: i32,
    pub resource_type: i32,
    pub resource_amount: i64,
}

/// The unit `unit`'s members.
pub fn unit(unit: usize) -> RmapUnitReads {
    rec::with_world_unit(unit as u64, |world, _, u| RmapUnitReads {
        complex: world.units().handle_of_opt(u.unit.mComplexUnit) as usize,
        player: rec::player_handle_in(world, u.rts.mPlayer) as usize,
        ai_kind: u.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.fields.mAIKind as i32),
        resource_type: u.unit.mResourceType as i32,
        resource_amount: u.unit.mResourceAmount as i64,
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::view_tests::fixture;

    #[test]
    fn the_map_tiles_classes_units_and_players_from_the_views() {
        let f = fixture();
        let map = f.map_addr;
        assert_eq!(dimensions(map), (7, 8, 2));
        assert_eq!(tile(map, 1, 0), None);
        assert_eq!(tile(map, -1, 0), None);
        assert_eq!(tile(map, 0, 0), Some(TileSample { terrain_type: 1, height: 0.0, first: Some(f.tree_addr) }));
        assert_eq!(tile(map, 1, 1), Some(TileSample { terrain_type: 3, height: 1.0, first: None }));
        assert_eq!(start_location(map, None, None), [1.5, 1.5, 1.0]);
        assert_eq!(start_location(map, Some([0.6, 0.6]), Some(3)), [1.1, 1.1, 1.0]);
        assert_eq!(start_location(map, Some([1.0, 0.0]), None), [1.5, 0.5, 0.0]);
        assert_eq!(tile(usize::MAX, 0, 0), None);
        assert_eq!(dimensions(usize::MAX), (0, 0, 0));
        let k = f.class_addr;
        let c = class(0).unwrap();
        assert_eq!((c.handle, c.placement.is_wall, c.placement.tile_size), (k, 1, 0));
        let soldier = unit(f.soldier_addr);
        assert_eq!((soldier.complex, soldier.player), (f.soldier_addr, f.player_addr));
        let tree = unit(f.tree_addr);
        assert_eq!((tree.complex, tree.resource_type, tree.resource_amount), (0, 2, 300));
        let mut names = Vec::new();
        assert_eq!(crate::world::unit_class::with_class_table(|table| class_names(table, &mut names)), 1);
        assert!(names.is_empty()); // disabled class
        assert!(class(1).is_none());
        assert!(class(u32::MAX).is_none());
    }

    #[test]
    fn script_names_keep_sparse_indices_and_clamp_small_tiles() {
        let mut w = crate::World::new();
        let mut unit_class = crate::world::UnitClass::new();
        unit_class.fields.mIsEnabled = true;
        unit_class.fields.mTileSize = 0;
        unit_class.set_name_bytes(b"Animal Herd");
        w.unit_classes_mut().insert(crate::ids::ClassId::new(4), unit_class);
        let mut names = Vec::new();
        assert_eq!(class_names(w.unit_classes(), &mut names), 5);
        assert_eq!(names, [(b"AnimalHerd".to_vec(), 4, 1)]);
    }
}
