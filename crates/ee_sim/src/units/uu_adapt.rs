//! The unit utilities' C++ adapters' bodies (EEFOFindNewTargetNearOldTarget.cpp): each turned the C++ call's
//! `long`s, `long*`s, `EEUnit**`s and `bool&`s into the uu entry point's 32-bit tiles and handles and back; here they
//! take the C++ types (`c_long`, pointers) and call the same entry point (uu_ffi.rs, with its UUTL note), so each
//! C++ function is one call.
#![allow(clippy::unnecessary_cast)] // c_long is 32 bits on Windows, 64 elsewhere

use crate::ids::{ClassId, PlayerHandle, UnitHandle};

/// The uu entry points the adapters call (uu_ffi.rs's, each with its note).
#[cfg(test)]
pub trait UuCalls {
    fn path_length_to(&mut self, unit: Option<UnitHandle>, tile: &mut [i32; 2], limit: u32, walls: bool) -> f32;
}

/// Placement involves the current world even when the free camera chooses the editor path.
pub trait PlacementQueries {
    fn line_blocked(
        &mut self,
        from: [i32; 2],
        to: [i32; 2],
        wall: &mut Option<UnitHandle>,
        written: &mut u8,
        last: &mut [i32; 2],
    ) -> bool;
    #[cfg(test)]
    fn nearest_footprint_tile(&mut self, unit: Option<UnitHandle>, point: [f32; 3], out: &mut [i32; 2]) -> f32;
    /// `flag` 2 until the tile's blockers were asked
    #[allow(clippy::too_many_arguments)]
    fn can_place_unit_on_tile(
        &mut self,
        player: Option<PlayerHandle>,
        unit: Option<UnitHandle>,
        unit_type: ClassId,
        x: i32,
        y: i32,
        skip: bool,
        ignore: i32,
        flag: &mut u8,
    ) -> bool;
    fn editor_can_place(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: ClassId,
        at: [f32; 3],
        x: i32,
        y: i32,
    ) -> bool;
}

pub(super) fn tile_center((x, y): (i32, i32)) -> [f32; 3] {
    [x as f32 + 0.5, y as f32 + 0.5, 0.0]
}

/// `EEGetFootprintDistance(unit, x, y, outX, outY)`: from the tile's centre.
#[cfg(test)]
pub fn footprint_distance<U: PlacementQueries + ?Sized>(
    u: &mut U,
    unit: Option<UnitHandle>,
    x: i32,
    y: i32,
    out: (&mut i32, &mut i32),
) -> f32 {
    let mut tile = [0i32; 2];
    let d = u.nearest_footprint_tile(unit, tile_center((x, y)), &mut tile);
    *out.0 = tile[0] as i32;
    *out.1 = tile[1] as i32;
    d
}

/// `EEGetPathLengthTo(unit, ioTile, limit, walls)`: the tile in and out.
#[cfg(test)]
pub fn path_length<U: UuCalls + ?Sized>(
    u: &mut U,
    unit: Option<UnitHandle>,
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
    wall: &mut Option<UnitHandle>,
    out: (&mut i32, &mut i32),
) -> bool {
    let (mut found, mut written, mut last) = (None, 0u8, [0i32; 2]);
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
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    unit_type: ClassId,
    tile: [i32; 2],
    skip: bool,
    ignore: i32,
    flag: &mut bool,
) -> bool {
    let mut f = 2u8;
    let r =
        u.can_place_unit_on_tile(player, unit, unit_type, tile[0] as i32, tile[1] as i32, skip, ignore as i32, &mut f);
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
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    at: [f32; 3],
    tile: [i32; 2],
    skip: bool,
    ignore: i32,
) -> bool {
    if free_camera {
        return u.editor_can_place(player, unit_type, at, tile[0] as i32, tile[1] as i32);
    }
    let mut flag = false;
    can_place_on_tile(u, player, None, unit_type, tile, skip, ignore, &mut flag)
}

#[cfg(not(test))]
mod game {
    use super::*;
    use crate::units::uu_ffi as f;

    pub struct Placement<'a>(pub &'a crate::World);
    impl PlacementQueries for Placement<'_> {
        fn line_blocked(
            &mut self,
            from: [i32; 2],
            to: [i32; 2],
            wall: &mut Option<UnitHandle>,
            written: &mut u8,
            last: &mut [i32; 2],
        ) -> bool {
            let (blocked, found, last_tile) = f::line_blocked_in(self.0, from, to);
            *written = u8::from(found.is_some());
            *wall = found.unwrap_or(None);
            *last = last_tile;
            blocked
        }
        fn can_place_unit_on_tile(
            &mut self,
            player: Option<PlayerHandle>,
            unit: Option<UnitHandle>,
            unit_type: ClassId,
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
        fn editor_can_place(
            &mut self,
            player: Option<PlayerHandle>,
            unit_type: ClassId,
            at: [f32; 3],
            x: i32,
            y: i32,
        ) -> bool {
            f::editor_can_place_in(self.0, player, unit_type, at, [x, y])
        }
    }
}

// The entry points (each the C++ adapter's whole body; every handle live or 0, every pointer writable).

#[cfg(not(test))]
pub(super) enum LineOrigin {
    Unit(Option<UnitHandle>),
    Tile([i32; 2]),
}

/// Keep a moving unit's start tile with the blockers it sees.
#[cfg(not(test))]
pub(super) fn line_blocked_in(
    owner: &dyn crate::world::game_hooks::GameWorld,
    from: LineOrigin,
    to: [i32; 2],
    sim_world: &crate::World,
) -> bool {
    super::uu_cases::read_records_in(
        owner,
        |reader| {
            let start = match from {
                LineOrigin::Unit(unit) => {
                    super::rec::unit_in(reader.0, unit).map_or([0, 0], |u| [u.rts.tile_x, u.rts.tile_y])
                }
                LineOrigin::Tile(tile) => tile,
            };
            blocked_in(reader.0, start, to)
        },
        sim_world,
    )
}

#[cfg(not(test))]
pub(super) fn blocked_in(world: &crate::World, start: [i32; 2], to: [i32; 2]) -> bool {
    let (mut wall, mut x, mut y) = (None, 0, 0);
    line_blocked(&mut game::Placement(world), start, to, &mut wall, (&mut x, &mut y))
}

/// Safe `EECanPlace` entry point for Rust callers.
#[cfg(not(test))]
pub fn can_place_at(
    world: &crate::World,
    free_camera: bool,
    target: (Option<PlayerHandle>, ClassId),
    at: [f32; 3],
    tile: [i32; 2],
    skip_player_checks: bool,
    ignore_owner: i32,
) -> bool {
    can_place(&mut game::Placement(world), free_camera, target.0, target.1, at, tile, skip_player_checks, ignore_owner)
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
        fn path_length_to(&mut self, unit: Option<UnitHandle>, tile: &mut [i32; 2], limit: u32, walls: bool) -> f32 {
            self.log.push(format!("path {} {tile:?} {limit} {walls}", UnitHandle::opt_u64(unit)));
            *tile = [tile[0] + 1, tile[1] + 1];
            4.0
        }
    }

    impl PlacementQueries for Mock {
        fn line_blocked(
            &mut self,
            from: [i32; 2],
            to: [i32; 2],
            wall: &mut Option<UnitHandle>,
            written: &mut u8,
            last: &mut [i32; 2],
        ) -> bool {
            self.log.push(format!("line {from:?} {to:?}"));
            *wall = Some(UnitHandle::fixture(0x99));
            *written = self.written;
            *last = [3, 4];
            true
        }
        fn nearest_footprint_tile(&mut self, unit: Option<UnitHandle>, point: [f32; 3], out: &mut [i32; 2]) -> f32 {
            self.log.push(format!("footprint {} {point:?}", UnitHandle::opt_u64(unit)));
            *out = [7, 8];
            2.5
        }
        fn can_place_unit_on_tile(
            &mut self,
            player: Option<PlayerHandle>,
            unit: Option<UnitHandle>,
            t: ClassId,
            x: i32,
            y: i32,
            skip: bool,
            ignore: i32,
            flag: &mut u8,
        ) -> bool {
            let (player, unit) = (PlayerHandle::opt_u64(player), UnitHandle::opt_u64(unit));
            self.log.push(format!("place {player} {unit} {} {x} {y} {skip} {ignore}", t.raw()));
            *flag = self.flag;
            true
        }
        fn editor_can_place(&mut self, player: Option<PlayerHandle>, t: ClassId, at: [f32; 3], x: i32, y: i32) -> bool {
            self.log.push(format!("editor {} {} {at:?} {x} {y}", PlayerHandle::opt_u64(player), t.raw()));
            false
        }
    }

    #[test]
    fn tiles_go_through_32_bits_both_ways() {
        let mut m = Mock::default();
        let (mut x, mut y): (i32, i32) = (0, 0);
        assert_eq!(footprint_distance(&mut m, Some(UnitHandle::fixture(5)), 10, 11, (&mut x, &mut y)), 2.5);
        assert_eq!((x, y), (7, 8));
        let (mut x, mut y): (i32, i32) = (20, 21);
        assert_eq!(path_length(&mut m, Some(UnitHandle::fixture(5)), (&mut x, &mut y), 9, true), 4.0);
        assert_eq!((x, y), (21, 22));
        assert_eq!(m.log, ["footprint 5 [10.5, 11.5, 0.0]", "path 5 [20, 21] 9 true"]);
    }

    #[test]
    fn the_line_writes_its_wall_only_when_a_tile_was_asked() {
        let mut m = Mock::default();
        let (mut wall, mut x, mut y) = (Some(UnitHandle::fixture(1)), 0, 0);
        assert!(line_blocked(&mut m, [1, 2], [3, 4], &mut wall, (&mut x, &mut y)));
        assert_eq!((wall, x, y), (Some(UnitHandle::fixture(1)), 3, 4));
        m.written = 1;
        assert!(line_blocked(&mut m, [1, 2], [3, 4], &mut wall, (&mut x, &mut y)));
        assert_eq!(wall, Some(UnitHandle::fixture(0x99)));
    }

    #[test]
    fn the_place_flag_is_written_only_when_asked_and_the_free_camera_asks_the_editor() {
        let mut m = Mock { flag: 2, ..Default::default() };
        let mut flag = true;
        assert!(can_place_on_tile(
            &mut m,
            Some(PlayerHandle::fixture(1)),
            Some(UnitHandle::fixture(2)),
            ClassId::new(3),
            [4, 5],
            true,
            6,
            &mut flag
        ));
        assert!(flag);
        m.flag = 0;
        assert!(can_place_on_tile(
            &mut m,
            Some(PlayerHandle::fixture(1)),
            Some(UnitHandle::fixture(2)),
            ClassId::new(3),
            [4, 5],
            true,
            6,
            &mut flag
        ));
        assert!(!flag);
        let mut m = Mock::default();
        assert!(!can_place(
            &mut m,
            true,
            Some(PlayerHandle::fixture(1)),
            ClassId::new(3),
            [0.5, 1.5, 0.0],
            [4, 5],
            false,
            0
        ));
        assert!(can_place(
            &mut m,
            false,
            Some(PlayerHandle::fixture(1)),
            ClassId::new(3),
            [0.5, 1.5, 0.0],
            [4, 5],
            false,
            0
        ));
        assert_eq!(m.log, ["editor 1 3 [0.5, 1.5, 0.0] 4 5", "place 1 0 3 4 5 false 0"]);
    }
}
