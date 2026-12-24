//! The random map's reads of the map it makes, its tiles, the unit classes, the players and the units it places,
//! answered by the world views (game core lane, round 17: the single-statement reads of `ee_rmap_cpp`,
//! EERandomMap.cpp, gone). Each is the C++'s expression: `GetTile`'s unsigned compare, a NULL member 0.

// c_long/c_ulong are 32 bits on Windows
#![allow(clippy::unnecessary_cast)]

use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::{PlayerHandle, UnitHandle};
use crate::unit_ids::AiKind;
#[cfg(test)]
use crate::units::rec;
#[cfg(test)]
use crate::units::rec::MapSource;

/// The installed map can be distinct from the most recently created one when
/// the editor tests a scenario. Resolve the requested handle on every pass.
pub(super) fn dimensions(m: &crate::world::Map) -> crate::app::map::EeAppMapDims {
    crate::app::map::EeAppMapDims {
        size: m.rts.size,
        l195610: m.rts.l195610,
        l195614: m.rts.l195614,
        ..Default::default()
    }
}

pub(super) fn tile(map: &crate::world::Map, x: i64, y: i64) -> Option<super::game::EeRmapGameTile> {
    let tile = map.tile(x, y)?;
    Some(super::game::EeRmapGameTile { terrain_type: tile.terrain_type(), height: tile.height() })
}

/// A specific player's tile centre, or the map centre for player zero.
/// The centre is rounded differently when looking up its elevation.
pub(super) fn start_location(map: Option<&crate::world::Map>, position: Option<[f32; 2]>) -> [f32; 3] {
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
    map.map(locate).unwrap_or_else(|| {
        let (x, y, _, _) = point(0);
        [x, y, 0.0]
    })
}

/// The generator uses the table size, including empty slots. Keep script
/// names separate so no class or name handle survives a game callback.
pub(super) fn classes(
    table: &crate::world::UnitClassTable,
    names: &mut Vec<(Vec<u8>, i32, u32)>,
) -> Vec<Option<Class>> {
    (0..table.len())
        .map(|i| {
            let c = table.at(i)?;
            if c.fields.is_enabled {
                if let Some(name) = super::rmv::script_name(c.name_bytes()) {
                    names.push((name, i as i32, c.fields.tile_size.max(1) as u32));
                }
            }
            let kinds = crate::units::kinds::class_kinds_of(c.fields.category);
            Some(Class {
                placement: super::game::EeRmapGameClass {
                    tile_size: c.fields.tile_size,
                    is_wall: c.fields.is_wall as u8,
                    is_land_citizen: u8::from(kinds.is(crate::units::kinds::ClassKinds::LAND_CITIZEN)),
                },
                terrain_types: c.fields.terrain_types,
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Class {
    pub placement: super::game::EeRmapGameClass,
    pub terrain_types: [bool; 17],
}

/// Created units report only the fields the placement pass consumes.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Placement {
    pub complex: Option<UnitHandle>,
    pub resource_type: ResourceType,
    pub resource_amount: i64,
}

impl Placement {
    pub(super) fn read(units: &crate::world::unit::Units, u: &crate::world::unit::Unit) -> Self {
        Self {
            complex: u.unit.complex_unit.and_then(|id| units.key_of(id)),
            resource_type: u.unit.resource_type,
            resource_amount: u.unit.resource_amount as i64,
        }
    }
}

#[derive(Debug, Default, PartialEq)]
pub(super) struct Occupant {
    pub complex: Option<UnitHandle>,
    pub player: Option<PlayerHandle>,
    pub ai_kind: AiKind,
    pub animation: i32,
}

/// An occupied tile is never a free wall site, even if the first unit has
/// gone stale. Resolve owner and class without releasing the tile's world.
pub(super) fn wall_site(
    world: &crate::World,
    map: &crate::world::Map,
    x: i64,
    y: i64,
) -> Option<(TerrainType, Option<Occupant>)> {
    let tile = map.tile(x, y)?;
    let occupied = tile.units().first().map(|&handle| {
        let Some(u) = world.units().get_by_handle(handle) else { return Occupant::default() };
        Occupant {
            animation: u
                .unit
                .complex_unit
                .and_then(|id| world.units().get(id))
                .map_or(0, |u| u.complex.animation as i32),
            complex: u.unit.complex_unit.and_then(|id| world.units().key_of(id)),
            player: u.rts.player.and_then(|id| world.player_key(id)),
            ai_kind: u.unit.unit_class.and_then(|id| world.class(id)).map_or(AiKind::NONE, |c| c.fields.ai_kind),
        }
    });
    Some((tile.terrain_type(), occupied))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::view_tests::fixture;

    #[test]
    fn the_map_tiles_classes_units_and_players_from_the_views() {
        let sim_world = &mut crate::World::new();
        let f = fixture(sim_world);
        let map = f.map_addr;
        let mut names = Vec::new();
        let slots = crate::world::game_hooks::with_world_mut(|world| {
            let installed = MapSource::Installed(crate::ids::MapHandle::from_raw(map)).select(world);
            let grid = installed.unwrap();
            let dims = dimensions(grid);
            assert_eq!((dims.l195610, dims.l195614, dims.size), (7, 8, 2));
            assert_eq!(tile(grid, 1, 0), None);
            assert_eq!(tile(grid, -1, 0), None);
            assert_eq!(
                tile(grid, 0, 0),
                Some(crate::rmap::game::EeRmapGameTile { terrain_type: TerrainType::DEEP_WATER, height: 0.0 })
            );
            assert_eq!(
                tile(grid, 1, 1),
                Some(crate::rmap::game::EeRmapGameTile { terrain_type: TerrainType::new(3), height: 1.0 })
            );
            assert_eq!(start_location(installed, None), [1.5, 1.5, 1.0]);
            assert_eq!(start_location(installed, Some([0.6, 0.6])), [1.1, 1.1, 1.0]);
            assert_eq!(start_location(installed, Some([1.0, 0.0])), [1.5, 0.5, 0.0]);
            assert!(MapSource::Installed(Some(crate::ids::MapHandle::fixture(usize::MAX)))
                .select(world)
                .map(dimensions)
                .is_none());
            assert_eq!(
                crate::units::uc_create::ClassProfile::in_world(world, rec::ClassRef::at(0).unwrap()).unwrap().handle,
                crate::ids::UnitClassHandle::from_u64(f.class_addr as u64)
            );
            let (_, tree_site) = wall_site(world, grid, 0, 0).unwrap();
            assert!(tree_site.is_some());
            assert_eq!(wall_site(world, grid, 1, 1), Some((TerrainType::new(3), None)));
            let units = world.units();
            let soldier = units.get_by_handle(f.soldier_addr).unwrap();
            assert_eq!(Placement::read(units, soldier).complex, Some(f.soldier_addr));
            assert_eq!(PlayerHandle::opt_raw(rec::player_key_in(world, soldier.rts.player)), f.player_addr);
            let tree = Placement::read(units, units.get_by_handle(f.tree_addr).unwrap());
            assert_eq!((tree.complex, tree.resource_type, tree.resource_amount), (None, ResourceType::FOOD, 300));
            classes(world.unit_classes(), &mut names)
        });
        let c = slots[0].unwrap();
        assert_eq!((c.placement.is_wall, c.placement.tile_size), (1, 0));
        assert!(names.is_empty()); // disabled class
        assert!(slots.get(1).is_none());
        assert!(slots.get(u32::MAX as usize).is_none());
    }

    #[test]
    fn script_names_keep_sparse_indices_and_clamp_small_tiles() {
        let mut w = crate::World::new();
        let mut unit_class = crate::world::UnitClass::new();
        unit_class.fields.is_enabled = true;
        unit_class.fields.tile_size = 0;
        unit_class.set_name_bytes(b"Animal Herd");
        w.unit_classes_mut().insert(crate::ids::ClassId::new(4), unit_class);
        let mut names = Vec::new();
        let slots = classes(w.unit_classes(), &mut names);
        assert_eq!(slots.len(), 5);
        assert!(slots[3].is_none());
        assert_eq!(slots[4].unwrap().placement.tile_size, 0);
        assert_eq!(names, [(b"AnimalHerd".to_vec(), 4, 1)]);
    }
}
