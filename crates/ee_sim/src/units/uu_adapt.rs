//! The unit utilities' C++ adapters' bodies (EEFOFindNewTargetNearOldTarget.cpp): each turned the C++ call's
//! `long`s, `long*`s, `EEUnit**`s and `bool&`s into the uu entry point's 32-bit tiles and handles and back; here they
//! take the C++ types (`c_long`, pointers) and call the same entry point (uu_ffi.rs, with its UUTL note), so each
//! C++ function is one call.

#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 elsewhere

/// The uu entry points the adapters call (uu_ffi.rs's, each with its note).
pub trait UuCalls {
    fn tile_in_direction(&mut self, x: i32, y: i32, direction: i32, distance: i32, out: &mut [i32; 2]);
    fn slot_tile(&mut self, x: i32, y: i32, direction: i32, out: &mut [i32; 2]);
    #[cfg(test)]
    fn path_length_to(&mut self, unit: u64, tile: &mut [i32; 2], limit: u32, walls: bool) -> f32;
}

/// Placement involves the current world even when the free camera chooses the editor path.
pub trait PlacementQueries {
    fn find_free_farm(&mut self, unit: u64, free_only: bool, ring: &mut i32) -> u64;
    fn line_blocked(
        &mut self,
        from: [i32; 2],
        to: [i32; 2],
        wall: &mut u64,
        written: &mut u8,
        last: &mut [i32; 2],
    ) -> bool;
    fn nearest_footprint_tile(&mut self, unit: u64, point: [f32; 3], out: &mut [i32; 2]) -> f32;
    /// `flag` 2 until the tile's blockers were asked
    #[allow(clippy::too_many_arguments)]
    fn can_place_unit_on_tile(
        &mut self,
        player: u64,
        unit: u64,
        unit_type: i32,
        x: i32,
        y: i32,
        skip: bool,
        ignore: i32,
        flag: &mut u8,
    ) -> bool;
    fn editor_can_place(&mut self, player: u64, unit_type: i32, at: [f32; 3], x: i32, y: i32) -> bool;
}

/// `EEFindFreeFarm(unit, freeOnly, ioRing)`: the ring through an `int32_t` both ways.
pub fn find_free_farm<U: PlacementQueries + ?Sized>(u: &mut U, unit: u64, free_only: bool, ring: &mut i32) -> u64 {
    let mut r = *ring as i32;
    let farm = u.find_free_farm(unit, free_only, &mut r);
    *ring = r as i32;
    farm
}

/// `EEGetFootprintDistance(unit, x, y, outX, outY)`: from the tile's centre.
pub fn footprint_distance<U: PlacementQueries + ?Sized>(
    u: &mut U,
    unit: u64,
    x: i32,
    y: i32,
    out: (&mut i32, &mut i32),
) -> f32 {
    let mut tile = [0i32; 2];
    let d = u.nearest_footprint_tile(unit, [x as f32 + 0.5, y as f32 + 0.5, 0.0], &mut tile);
    *out.0 = tile[0] as i32;
    *out.1 = tile[1] as i32;
    d
}

/// `EEGetPathLengthTo(unit, ioTile, limit, walls)`: the tile in and out.
#[cfg(test)]
pub fn path_length<U: UuCalls + ?Sized>(
    u: &mut U,
    unit: u64,
    io: (&mut i32, &mut i32),
    limit: u32,
    walls: bool,
) -> f32 {
    let mut t = [*io.0 as i32, *io.1 as i32];
    let r = u.path_length_to(unit, &mut t, limit, walls);
    *io.0 = t[0] as i32;
    *io.1 = t[1] as i32;
    r
}

/// `EEIsLineBlocked(x1, y1, x2, y2, outWall, outX, outY)`: the wall written when a tile was asked, the last free tile
/// always.
pub fn line_blocked<U: PlacementQueries + ?Sized>(
    u: &mut U,
    from: [i32; 2],
    to: [i32; 2],
    wall: &mut u64,
    out: (&mut i32, &mut i32),
) -> bool {
    let (mut found, mut written, mut last) = (0u64, 0u8, [0i32; 2]);
    let r = u.line_blocked(
        [from[0] as i32, from[1] as i32],
        [to[0] as i32, to[1] as i32],
        &mut found,
        &mut written,
        &mut last,
    );
    if written != 0 {
        *wall = found;
    }
    *out.0 = last[0] as i32;
    *out.1 = last[1] as i32;
    r
}

/// `EECanPlaceUnitOnTile(player, unit, type, x, y, skip, ignoreOwner, outFlag)`: the flag written only when the
/// tile's blockers were asked (as the C++ wrote it).
#[allow(clippy::too_many_arguments)]
pub fn can_place_on_tile<U: PlacementQueries + ?Sized>(
    u: &mut U,
    player: u64,
    unit: u64,
    unit_type: i32,
    tile: [i32; 2],
    skip: bool,
    ignore: i32,
    flag: &mut bool,
) -> bool {
    let mut f = 2u8;
    let r = u.can_place_unit_on_tile(
        player,
        unit,
        unit_type as i32,
        tile[0] as i32,
        tile[1] as i32,
        skip,
        ignore as i32,
        &mut f,
    );
    if f != 2 {
        *flag = f != 0;
    }
    r
}

/// `EECanPlace(player, type, location, x, y, skip, ignoreOwner)`: the editor's test under the free camera
/// (`gFreeCamera`), else the tile's (its flag dropped).
#[allow(clippy::too_many_arguments)]
pub fn can_place<U: PlacementQueries + ?Sized>(
    u: &mut U,
    free_camera: bool,
    player: u64,
    unit_type: i32,
    at: [f32; 3],
    tile: [i32; 2],
    skip: bool,
    ignore: i32,
) -> bool {
    if free_camera {
        return u.editor_can_place(player, unit_type as i32, at, tile[0] as i32, tile[1] as i32);
    }
    let mut flag = false;
    can_place_on_tile(u, player, 0, unit_type, tile, skip, ignore, &mut flag)
}

/// cbindgen:ignore
#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::uu_ffi as f;

    pub struct Game;

    impl UuCalls for Game {
        fn tile_in_direction(&mut self, x: i32, y: i32, direction: i32, distance: i32, out: &mut [i32; 2]) {
            *out = f::tile_in_direction(x, y, direction, distance);
        }
        fn slot_tile(&mut self, x: i32, y: i32, direction: i32, out: &mut [i32; 2]) {
            *out = f::slot_tile(x, y, direction);
        }
    }

    pub struct Placement<'a>(pub &'a dyn crate::world::game_hooks::GameWorld);
    impl PlacementQueries for Placement<'_> {
        fn find_free_farm(&mut self, unit: u64, free_only: bool, ring: &mut i32) -> u64 {
            f::find_free_farm_in(self.0, unit, free_only, ring)
        }
        fn line_blocked(
            &mut self,
            from: [i32; 2],
            to: [i32; 2],
            wall: &mut u64,
            written: &mut u8,
            last: &mut [i32; 2],
        ) -> bool {
            let (blocked, found, last_tile) = f::line_blocked_in(self.0, from, to);
            *written = u8::from(found.is_some());
            *wall = found.unwrap_or(0);
            *last = last_tile;
            blocked
        }
        fn nearest_footprint_tile(&mut self, unit: u64, point: [f32; 3], out: &mut [i32; 2]) -> f32 {
            let (d, at) = f::nearest_footprint_tile_in(self.0, unit, point);
            *out = at;
            d
        }
        fn can_place_unit_on_tile(
            &mut self,
            player: u64,
            unit: u64,
            unit_type: i32,
            x: i32,
            y: i32,
            skip: bool,
            ignore: i32,
            flag: &mut u8,
        ) -> bool {
            let (ok, f) = f::can_place_unit_on_tile_in(
                self.0,
                f::PlaceTileCheck {
                    player,
                    unit,
                    unit_type,
                    tile: [x, y],
                    skip_player_checks: skip,
                    ignore_owner: ignore != 0,
                },
            );
            if let Some(f) = f {
                *flag = u8::from(f);
            }
            ok
        }
        fn editor_can_place(&mut self, player: u64, unit_type: i32, at: [f32; 3], x: i32, y: i32) -> bool {
            f::editor_can_place_in(self.0, player, unit_type, at, [x, y])
        }
    }
}

// The entry points (each the C++ adapter's whole body; every handle live or 0, every pointer writable).

/// `EEFindFreeFarm`
#[cfg(not(test))]
pub(super) fn find_free_farm_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: u64,
    free_only: bool,
    ring: &mut i32,
) -> u64 {
    find_free_farm(&mut game::Placement(owner), unit, free_only, ring)
}

/// `EEGetFootprintDistance`
#[cfg(not(test))]
pub(crate) fn footprint_distance_in(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, x: i32, y: i32) -> f32 {
    let (mut tx, mut ty) = (0, 0);
    footprint_distance(&mut game::Placement(owner), unit, x, y, (&mut tx, &mut ty))
}

/// `EEGetNextTile(inTile, outTile, direction, distance)`
#[cfg(not(test))]
pub fn ee_units_uu_next_tile(x: i32, y: i32, direction: i32, distance: i32) -> [i32; 2] {
    let mut t = [0i32; 2];
    game::Game.tile_in_direction(x, y, direction, distance, &mut t);
    t
}

/// Test a line for a unit without requesting its wall or final tile.
#[cfg(not(test))]
pub(super) fn line_blocked_in(owner: &dyn crate::world::game_hooks::GameWorld, from: [i32; 2], to: [i32; 2]) -> bool {
    let (mut wall, mut x, mut y) = (0, 0, 0);
    line_blocked(&mut game::Placement(owner), from, to, &mut wall, (&mut x, &mut y))
}

/// Safe `EECanPlace` entry point for Rust callers.
#[cfg(not(test))]
pub fn can_place_at(
    owner: &dyn crate::world::game_hooks::GameWorld,
    free_camera: bool,
    target: (u64, i32),
    at: [f32; 3],
    tile: [i32; 2],
    skip_player_checks: bool,
    ignore_owner: i32,
) -> bool {
    can_place(&mut game::Placement(owner), free_camera, target.0, target.1, at, tile, skip_player_checks, ignore_owner)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mock {
        log: Vec<String>,
        flag: u8,
        written: u8,
    }

    impl UuCalls for Mock {
        fn tile_in_direction(&mut self, _: i32, _: i32, _: i32, _: i32, _: &mut [i32; 2]) {}
        fn slot_tile(&mut self, _: i32, _: i32, _: i32, _: &mut [i32; 2]) {}
        fn path_length_to(&mut self, unit: u64, tile: &mut [i32; 2], limit: u32, walls: bool) -> f32 {
            self.log.push(format!("path {unit} {tile:?} {limit} {walls}"));
            *tile = [tile[0] + 1, tile[1] + 1];
            4.0
        }
    }

    impl PlacementQueries for Mock {
        fn find_free_farm(&mut self, unit: u64, free_only: bool, ring: &mut i32) -> u64 {
            self.log.push(format!("farm {unit} {free_only} {ring}"));
            *ring += 1;
            0x40
        }
        fn line_blocked(
            &mut self,
            from: [i32; 2],
            to: [i32; 2],
            wall: &mut u64,
            written: &mut u8,
            last: &mut [i32; 2],
        ) -> bool {
            self.log.push(format!("line {from:?} {to:?}"));
            *wall = 0x99;
            *written = self.written;
            *last = [3, 4];
            true
        }
        fn nearest_footprint_tile(&mut self, unit: u64, point: [f32; 3], out: &mut [i32; 2]) -> f32 {
            self.log.push(format!("footprint {unit} {point:?}"));
            *out = [7, 8];
            2.5
        }
        fn can_place_unit_on_tile(
            &mut self,
            player: u64,
            unit: u64,
            t: i32,
            x: i32,
            y: i32,
            skip: bool,
            ignore: i32,
            flag: &mut u8,
        ) -> bool {
            self.log.push(format!("place {player} {unit} {t} {x} {y} {skip} {ignore}"));
            *flag = self.flag;
            true
        }
        fn editor_can_place(&mut self, player: u64, t: i32, at: [f32; 3], x: i32, y: i32) -> bool {
            self.log.push(format!("editor {player} {t} {at:?} {x} {y}"));
            false
        }
    }

    #[test]
    fn the_ring_and_tiles_go_through_32_bits_both_ways() {
        let mut m = Mock::default();
        let mut ring: i32 = 3;
        assert_eq!(find_free_farm(&mut m, 5, true, &mut ring), 0x40);
        assert_eq!(ring, 4);
        let (mut x, mut y): (i32, i32) = (0, 0);
        assert_eq!(footprint_distance(&mut m, 5, 10, 11, (&mut x, &mut y)), 2.5);
        assert_eq!((x, y), (7, 8));
        let (mut x, mut y): (i32, i32) = (20, 21);
        assert_eq!(path_length(&mut m, 5, (&mut x, &mut y), 9, true), 4.0);
        assert_eq!((x, y), (21, 22));
        assert_eq!(m.log, ["farm 5 true 3", "footprint 5 [10.5, 11.5, 0.0]", "path 5 [20, 21] 9 true"]);
    }

    #[test]
    fn the_line_writes_its_wall_only_when_a_tile_was_asked() {
        let mut m = Mock::default();
        let (mut wall, mut x, mut y): (u64, i32, i32) = (1, 0, 0);
        assert!(line_blocked(&mut m, [1, 2], [3, 4], &mut wall, (&mut x, &mut y)));
        assert_eq!((wall, x, y), (1, 3, 4));
        m.written = 1;
        assert!(line_blocked(&mut m, [1, 2], [3, 4], &mut wall, (&mut x, &mut y)));
        assert_eq!(wall, 0x99);
    }

    #[test]
    fn the_place_flag_is_written_only_when_asked_and_the_free_camera_asks_the_editor() {
        let mut m = Mock { flag: 2, ..Default::default() };
        let mut flag = true;
        assert!(can_place_on_tile(&mut m, 1, 2, 3, [4, 5], true, 6, &mut flag));
        assert!(flag);
        m.flag = 0;
        assert!(can_place_on_tile(&mut m, 1, 2, 3, [4, 5], true, 6, &mut flag));
        assert!(!flag);
        let mut m = Mock::default();
        assert!(!can_place(&mut m, true, 1, 3, [0.5, 1.5, 0.0], [4, 5], false, 0));
        assert!(can_place(&mut m, false, 1, 3, [0.5, 1.5, 0.0], [4, 5], false, 0));
        assert_eq!(m.log, ["editor 1 3 [0.5, 1.5, 0.0] 4 5", "place 1 0 3 4 5 false 0"]);
    }
}
