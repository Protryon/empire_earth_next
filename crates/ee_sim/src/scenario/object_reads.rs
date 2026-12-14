//! Resolve scenario object queries for units, selection, areas, terrain,
//! chat and player unit lists. Tile queries keep their geometry order.

// c_long/c_ulong are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::scenario::attribute::{EE_SCENARIO_OF_STATS, EE_SCENARIO_READ_UNIT_FIELD, EE_SCENARIO_UNIT_VARIABLE};
use crate::scenario::host::*;
use crate::scenario::objeval::{
    EE_SCENARIO_READ_AREA_CONTAINS_UNIT, EE_SCENARIO_READ_PLAYER_UNIT, EE_SCENARIO_READ_UNIT_FLAGS,
    EE_SCENARIO_READ_UNIT_SELECTED_BY,
};
use crate::scenario::placement::{
    EE_SCENARIO_READ_FOOTPRINT_DISTANCE, EE_SCENARIO_READ_MAP_TILE_DRY, EE_SCENARIO_READ_UNIT_NEAREST_TILE,
};
use crate::scenario::world_route::WorldOp;

/// `kTerrainDeepWater`, `kTerrainShallowWater`.
pub(crate) const TERRAIN_DEEP_WATER: i64 = 1;
pub(crate) const TERRAIN_SHALLOW_WATER: i64 = 10;

/// Two longs as one read: x low, y high (`SMPack`).
pub(crate) fn pack(x: i32, y: i32) -> i64 {
    (x as u32 as i64) | ((y as u32 as u64) << 32) as i64
}

/// The read `op` composed of the world channel's statements `w`, or `None` for the C++'s.
pub fn compose(w: &mut dyn FnMut(WorldOp, [i64; 6]) -> i64, op: u32, a: i32, b: i32, c: i32) -> Option<i64> {
    let mut x = |op: WorldOp, args: &[i64]| -> i64 {
        let mut v = [0i64; 6];
        v[..args.len()].copy_from_slice(args);
        w(op, v)
    };
    let (a, b, c) = (a as i64, b as i64, c as i64);
    Some(match op {
        EE_SCENARIO_READ_UNIT_FLAGS => {
            let unit = x(WorldOp::ObjectUnit, &[a]);
            if unit == 0 {
                return Some(0);
            }
            let alive = x(WorldOp::UnitHitPoints, &[unit]) as i32 > 0;
            let tree = x(WorldOp::UnitIsTree, &[unit]) != 0;
            let complex = x(WorldOp::ObjectUnitComplex, &[unit]) != 0;
            let carried = complex && x(WorldOp::UnitCarried, &[unit]) != 0;
            1 | (alive as i64) << 1 | (tree as i64) << 2 | (complex as i64) << 3 | (carried as i64) << 4
        }
        EE_SCENARIO_READ_UNIT_SELECTED_BY => {
            let player = x(WorldOp::PlayerSlot, &[a]);
            let unit = x(WorldOp::ObjectUnit, &[b]);
            (x(WorldOp::GroupContains, &[player, unit]) != 0 || x(WorldOp::ViewedUnit, &[player, unit]) != 0) as i64
        }
        EE_SCENARIO_READ_AREA_CONTAINS_UNIT => {
            let area = x(WorldOp::Area, &[a]);
            if area == 0 {
                -1
            } else {
                let unit = x(WorldOp::ObjectUnit, &[b]);
                x(WorldOp::AreaContainsUnit, &[area, unit])
            }
        }
        EE_SCENARIO_READ_PLAYER_UNIT => {
            let next = if b == 0 {
                let player = x(WorldOp::PlayerSlot, &[a]);
                if player != 0 {
                    x(WorldOp::FirstPlayerUnit, &[player])
                } else {
                    0
                }
            } else {
                let cursor = x(WorldOp::Cursor, &[]);
                x(WorldOp::ObjectNextUnit, &[cursor])
            };
            x(WorldOp::SetCursor, &[next]);
            let cursor = x(WorldOp::Cursor, &[]);
            x(WorldOp::ChainUnit, &[cursor])
        }
        EE_SCENARIO_READ_MAP_TILE_DRY => {
            let tile = x(WorldOp::Tile, &[a, b]);
            (tile != 0 && {
                let t = x(WorldOp::TileTerrain, &[tile]);
                t != TERRAIN_DEEP_WATER && t != TERRAIN_SHALLOW_WATER
            }) as i64
        }
        EE_SCENARIO_READ_FOOTPRINT_DISTANCE => {
            let unit = x(WorldOp::ObjectUnit, &[a]);
            x(WorldOp::FootprintDistance, &[unit, b, c])
        }
        EE_SCENARIO_READ_UNIT_NEAREST_TILE => {
            let unit = x(WorldOp::ObjectUnit, &[a]);
            let other = x(WorldOp::ObjectUnit, &[b]);
            x(WorldOp::NearestTile, &[unit, other])
        }
        EE_SCENARIO_READ_UNIT_FIELD => {
            // the members no record holds (unit_views.rs answers the rest): the unit variables, else the scale
            let field = if a >= EE_SCENARIO_OF_STATS as i64 { a - EE_SCENARIO_OF_STATS as i64 } else { a };
            let variable = EE_SCENARIO_UNIT_VARIABLE as i64;
            if (variable..variable + 3).contains(&field) {
                x(WorldOp::UnitVariable, &[field - variable])
            } else {
                x(WorldOp::UnitScale, &[])
            }
        }
        EE_SCENARIO_READ_UNIT_PREVIOUS_TILE => {
            pack(x(WorldOp::PreviousX, &[]) as i32, x(WorldOp::PreviousY, &[]) as i32)
        }
        _ => return None,
    })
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
pub(super) fn tiles(op: u32, [a, b, c]: [i32; 3]) -> Vec<(i32, i32)> {
    use crate::scenario::placement::*;
    let list = match op {
        EE_SCENARIO_TILES_SIDE => crate::units::uu_direct::square_ring(a, b, c, c, true),
        EE_SCENARIO_TILES_CORNER => crate::units::uu_direct::ring_corners(0, a, b, c, c, true),
        EE_SCENARIO_TILES_NEAR_POINT => {
            let mut list = Vec::new();
            // The live entry adds the capture note before invoking the geometry query.
            let distance = f32::from_bits(c as u32);
            #[cfg(not(test))]
            crate::units::uu_ffi::tiles_near_point([a as f32, b as f32, 0.0], distance, &mut list);
            #[cfg(test)]
            crate::units::uu_tiles::tiles_near_point(a as f32, b as f32, distance, &mut list);
            list
        }
        EE_SCENARIO_TILES_TOWN => {
            let Some(player) = crate::scenario::world_views::player_handle(a as i64) else { return Vec::new() };
            let points = crate::units::player_lists::with_player_town(player, b as u32 as usize, |town| {
                crate::astar::area_ops::area_get_tiles(town, 0)
            })
            .unwrap_or_default();
            return points.into_iter().map(|p| (p.x, p.y)).collect();
        }
        EE_SCENARIO_TILES_CONTINENT => {
            let points = crate::astar::world_view::registered().continent_tiles(a as u16, &[]).unwrap_or_default();
            return points.into_iter().map(|p| (p.x, p.y)).collect();
        }
        _ => return Vec::new(),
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

    #[test]
    fn tile_queries_keep_geometry_order_without_sharing_a_scratch_list() {
        use crate::scenario::placement::*;
        let mut expected = Vec::new();
        crate::units::uu_tiles::tiles_near_point(3., 4., 2.5, &mut expected);
        assert!(!expected.is_empty());
        let near = tiles(EE_SCENARIO_TILES_NEAR_POINT, [3, 4, 2.5f32.to_bits() as i32]);
        assert_eq!(near, expected.into_iter().map(|[x, y]| (x, y)).collect::<Vec<_>>());
        assert!(tiles(EE_SCENARIO_TILES_TOWN, [-1, 2, 0]).is_empty());
        assert!(tiles(99, [0; 3]).is_empty());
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

    /// Units 1.. are handles 100 + id; player slot a is 50 + a.
    fn run(
        op: u32,
        a: i32,
        b: i32,
        answer: &dyn Fn(WorldOp, &[i64; 6]) -> Option<i64>,
    ) -> (Option<i64>, Vec<(WorldOp, [i64; 6])>) {
        let mut ops = Vec::new();
        let r = {
            let mut w = |op: WorldOp, v: [i64; 6]| -> i64 {
                ops.push((op, v));
                answer(op, &v).unwrap_or(match op {
                    WorldOp::ObjectUnit => 100 + v[0],
                    WorldOp::PlayerSlot => 50 + v[0],
                    _ => 0,
                })
            };
            compose(&mut w, op, a, b, 0)
        };
        (r, ops)
    }

    fn none(_: WorldOp, _: &[i64; 6]) -> Option<i64> {
        None
    }

    #[test]
    fn unit_flags() {
        let all = |op: WorldOp, _: &[i64; 6]| match op {
            WorldOp::UnitHitPoints => Some(5),
            WorldOp::UnitIsTree | WorldOp::ObjectUnitComplex | WorldOp::UnitCarried => Some(1),
            _ => None,
        };
        assert_eq!(run(EE_SCENARIO_READ_UNIT_FLAGS, 3, 0, &all).0, Some(31));
        // not complex: the carried test is not read
        let (r, ops) = run(EE_SCENARIO_READ_UNIT_FLAGS, 3, 0, &none);
        assert_eq!(r, Some(1));
        assert!(!ops.iter().any(|o| o.0 == WorldOp::UnitCarried));
        assert_eq!(
            run(EE_SCENARIO_READ_UNIT_FLAGS, 3, 0, &|op, _| (op == WorldOp::ObjectUnit).then_some(0)).0,
            Some(0)
        );
    }

    #[test]
    fn selection_area_and_tiles() {
        assert_eq!(run(EE_SCENARIO_READ_UNIT_SELECTED_BY, 2, 7, &none).0, Some(0));
        let viewed = |op: WorldOp, v: &[i64; 6]| (op == WorldOp::ViewedUnit).then_some((v[1] == 107) as i64);
        assert_eq!(run(EE_SCENARIO_READ_UNIT_SELECTED_BY, 2, 7, &viewed).0, Some(1));
        let (r, ops) =
            run(EE_SCENARIO_READ_UNIT_SELECTED_BY, 2, 7, &|op, _| (op == WorldOp::GroupContains).then_some(1));
        assert_eq!(r, Some(1));
        assert!(!ops.iter().any(|o| o.0 == WorldOp::ViewedUnit));
        assert_eq!(run(EE_SCENARIO_READ_AREA_CONTAINS_UNIT, 2, 7, &none).0, Some(-1));
        let (r, ops) = run(EE_SCENARIO_READ_AREA_CONTAINS_UNIT, 2, 7, &|op, _| match op {
            WorldOp::Area => Some(9),
            WorldOp::AreaContainsUnit => Some(1),
            _ => None,
        });
        assert_eq!(r, Some(1));
        assert_eq!(ops.last().unwrap().1[..2], [9, 107]);
        let dry = |t: i64| {
            move |op: WorldOp, _: &[i64; 6]| match op {
                WorldOp::Tile => Some(1),
                WorldOp::TileTerrain => Some(t),
                _ => None,
            }
        };
        assert_eq!(run(EE_SCENARIO_READ_MAP_TILE_DRY, 1, 1, &dry(4)).0, Some(1));
        assert_eq!(run(EE_SCENARIO_READ_MAP_TILE_DRY, 1, 1, &dry(TERRAIN_DEEP_WATER)).0, Some(0));
        assert_eq!(run(EE_SCENARIO_READ_MAP_TILE_DRY, 1, 1, &dry(TERRAIN_SHALLOW_WATER)).0, Some(0));
        assert_eq!(run(EE_SCENARIO_READ_MAP_TILE_DRY, 1, 1, &none).0, Some(0));
    }

    #[test]
    fn the_player_unit_chain_moves_the_cursor() {
        let (r, ops) = run(EE_SCENARIO_READ_PLAYER_UNIT, 2, 0, &|op, v| match op {
            WorldOp::FirstPlayerUnit => Some(v[0] * 2),
            WorldOp::Cursor => Some(104),
            WorldOp::ChainUnit => Some(v[0] + 1),
            _ => None,
        });
        assert_eq!(r, Some(105));
        assert!(ops.contains(&(WorldOp::SetCursor, [104, 0, 0, 0, 0, 0])));
        let (_, ops) = run(EE_SCENARIO_READ_PLAYER_UNIT, 2, 1, &|op, _| match op {
            WorldOp::Cursor => Some(104),
            WorldOp::ObjectNextUnit => Some(106),
            _ => None,
        });
        assert!(ops.contains(&(WorldOp::SetCursor, [106, 0, 0, 0, 0, 0])));
        let (_, ops) = run(EE_SCENARIO_READ_PLAYER_UNIT, 2, 0, &|op, _| (op == WorldOp::PlayerSlot).then_some(0));
        assert!(ops.contains(&(WorldOp::SetCursor, [0; 6])));
    }

    #[test]
    fn points_and_the_chat_test() {
        let at = |op: WorldOp, _v: &[i64; 6]| match op {
            WorldOp::PreviousX => Some(-3),
            WorldOp::PreviousY => Some(4),
            WorldOp::NearestTile => Some(pack(6, 7)),
            _ => None,
        };
        assert_eq!(run(EE_SCENARIO_READ_UNIT_PREVIOUS_TILE, 0, 0, &at).0, Some(pack(-3, 4)));
        assert_eq!(run(EE_SCENARIO_READ_UNIT_NEAREST_TILE, 1, 2, &at).0, Some(pack(6, 7)));
        assert!(chat_contains(b"CaStLe".to_vec(), b"Near the CASTLE".to_vec()));
        assert!(!chat_contains(b"missing".to_vec(), b"word".to_vec()));
        assert!(chat_contains(Vec::new(), b"word".to_vec()));
        assert!(!chat_contains(Vec::new(), Vec::new()));
        assert_eq!(run(EE_SCENARIO_READ_CHAT_CONTAINS + 1000, 0, 0, &none).0, None);
        let field = |op: WorldOp, v: &[i64; 6]| match op {
            WorldOp::UnitVariable => Some(10 + v[0]),
            WorldOp::UnitScale => Some(99),
            _ => None,
        };
        assert_eq!(run(EE_SCENARIO_READ_UNIT_FIELD, 17, 0, &field).0, Some(11));
        assert_eq!(run(EE_SCENARIO_READ_UNIT_FIELD, 118, 0, &field).0, Some(12));
        assert_eq!(run(EE_SCENARIO_READ_UNIT_FIELD, 19, 0, &field).0, Some(99));
    }
}
