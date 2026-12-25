//! Walls: how they are extended, their pieces and their junctions.

use super::*;

// ---- the walls ----

/// `EEExtendWall` (0x24b6db): from `to`, the line's next tiles away from `from` while they hold the player's live
/// unit of the type, each inserted at the front of `tiles`.
pub fn extend_wall<H: UuHost + ?Sized>(
    h: &mut H,
    from: Tile,
    to: Tile,
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    tiles: &mut Vec<Tile>,
    sim_world: &crate::World,
) {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let mut t = [to[0] + dx, to[1] + dy];
    while tile_unit_of_type(h, t, unit_type, Some(player), sim_world).is_some() {
        tiles.insert(0, t);
        t = [t[0] + dx, t[1] + dy];
    }
}

/// `EEGetWallLine` (0x24b794): the tile line between two tiles (ends included, thin), its diagonal corners and
/// repeats dropped; the tile itself when both are one.
pub fn wall_line<H: UuHost + ?Sized>(
    h: &mut H,
    capture: &crate::units::uu_line::CombatCapture,
    from: Tile,
    to: Tile,
) -> Vec<Tile> {
    if from == to {
        return vec![from];
    }
    let mut out = h.tile_line(capture, from, to, true, true);
    crate::units::uu_tiles::drop_diagonal_corners(&mut out);
    crate::units::uu_tiles::drop_repeated_tiles(&mut out);
    out
}

/// `EEExtendWallLine` (0x247bef): the wall line through `tiles` joined to the player's walls of the type at its ends
/// (a single tile: to the one or two such walls around it), into `out`; the number of tiles extended before it.
pub fn extend_wall_line<H: UuHost + ?Sized>(
    h: &mut H,
    tiles: &[Tile],
    player: Option<PlayerHandle>,
    unit_type: ClassId,
    out: &mut Vec<Tile>,
    sim_world: &crate::World,
) -> i32 {
    let n = tiles.len();
    if n == 0 {
        // (the C++ reads the first tile of an empty list)
        return 0;
    }
    if n >= 2 {
        extend_wall(h, tiles[1], tiles[0], player, unit_type, out, sim_world);
        let result = out.len() as i32;
        out.extend_from_slice(tiles);
        let mut line = Vec::new();
        extend_wall(h, tiles[n - 2], tiles[n - 1], player, unit_type, &mut line, sim_world);
        out.extend(line.iter().rev());
        return result;
    }
    let [x, y] = tiles[0];
    let footprint = TileFootprint::square([x, y], 1);
    let mut around = ring_corners(h, 0, footprint, sim_world);
    around.extend(square_ring(footprint));
    let mut units = Vec::new();
    units_of_type_on_tiles(h, &around, Some(player), unit_type, &mut units, sim_world);
    let tile_of = |h: &mut H, u: Option<UnitHandle>| {
        let unit = UuView(h.unit(u, sim_world));
        unit.tile()
    };
    if units.len() == 2 {
        let to = tile_of(h, Some(units[0]));
        extend_wall(h, tiles[0], to, player, unit_type, out, sim_world);
        out.push(to);
        out.push(tiles[0]);
        let other = tile_of(h, Some(units[1]));
        out.push(other);
        let mut line = Vec::new();
        extend_wall(h, tiles[0], other, player, unit_type, &mut line, sim_world);
        out.extend(line.iter().rev());
    } else if units.len() == 1 {
        let to = tile_of(h, Some(units[0]));
        extend_wall(h, tiles[0], to, player, unit_type, out, sim_world);
        out.push(to);
        out.push(tiles[0]);
    } else {
        out.extend_from_slice(tiles);
    }
    0
}

/// `EEPickWallPieces` (0x24cca5): each wall tile's piece (0: flat) from the step to the next tile and the heights
/// (the tile's, its raised corners, the terrain corners), as the C++'s run states pick them.
pub fn pick_wall_pieces<H: UuHost + ?Sized>(
    h: &mut H,
    map: Option<MapHandle>,
    tiles: &[Tile],
    sim_world: &crate::World,
) -> Vec<i32> {
    h.read_placement(|reader| wall_pieces_in(reader, map, tiles), sim_world)
}

/// Choose pieces in the map borrow that filtered the wall line.
pub(crate) fn pick_wall_pieces_in(world: &crate::World, map: Option<MapHandle>, tiles: &[Tile]) -> Vec<i32> {
    wall_pieces_in(&mut super::super::uu_cases::View(world), map, tiles)
}

pub(in crate::units) fn wall_pieces_in(
    h: &mut dyn PlacementReader,
    map: Option<MapHandle>,
    tiles: &[Tile],
) -> Vec<i32> {
    let count = tiles.len();
    let mut out = vec![0; count];
    let mut prev_height = 0.0f32;
    let mut prev_raised = 0;
    let mut run = 0;
    let mut prev_x = 0;
    let mut prev_y = 0;
    for i in 1..count {
        let [x, y] = tiles[i];
        let mut dx = tiles[i - 1][0] - x;
        let x_up = dx >= 0;
        if !x_up {
            dx = -dx;
        }
        let mut dy = tiles[i - 1][1] - y;
        let y_up = dy >= 0;
        if !y_up {
            dy = -dy;
        }
        let t = h.tile_handle(map, [x, y]);
        let raised = h.wall_corners(map, [x, y]);
        let height = h.height(t);
        let z = |h: &mut dyn PlacementReader, zx: i32, zy: i32| h.mesh_elevation(map, [zx, zy]);
        let o = i - 1;
        if dx == 0 && dy == 1 {
            if run == 2 {
                out[o] = if prev_height - height >= 0.4 {
                    if prev_raised == 2 {
                        if y_up {
                            5
                        } else {
                            7
                        }
                    } else {
                        0
                    }
                } else if height - prev_height >= 0.4 {
                    if prev_raised == 2 {
                        if y_up {
                            7
                        } else {
                            5
                        }
                    } else {
                        0
                    }
                } else if prev_raised == 2 {
                    let flat = (z(h, prev_x, prev_y) - z(h, x, y)).abs() < 0.4
                        && (z(h, prev_x + 1, prev_y) - z(h, x + 1, y)).abs() < 0.4
                        && (z(h, prev_x, prev_y + 1) - z(h, x, y + 1)).abs() < 0.4
                        && (z(h, prev_x + 1, prev_y + 1) - z(h, x + 1, y + 1)).abs() < 0.4;
                    if flat {
                        2
                    } else if raised != 1
                        || (z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y)
                            && z(h, prev_x + 1, prev_y) <= z(h, prev_x, prev_y))
                    {
                        if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                            7
                        } else {
                            5
                        }
                    } else {
                        2
                    }
                } else if prev_raised == 1 {
                    0
                } else {
                    2
                };
            } else {
                run = 2;
            }
        } else if dy == 0 {
            if dx == 1 {
                if run == 4 {
                    out[o] = if prev_height - height >= 0.4 {
                        if prev_raised == 2 {
                            if x_up {
                                8
                            } else {
                                6
                            }
                        } else {
                            0
                        }
                    } else if height - prev_height >= 0.4 {
                        if prev_raised == 2 {
                            if x_up {
                                6
                            } else {
                                8
                            }
                        } else {
                            0
                        }
                    } else if prev_raised == 2 {
                        let flat = (z(h, prev_x, prev_y) - z(h, x, y)).abs() < 0.4
                            && (z(h, prev_x + 1, prev_y) - z(h, x + 1, y)).abs() < 0.4
                            && (z(h, prev_x, prev_y + 1) - z(h, x, y + 1)).abs() < 0.4
                            && (z(h, prev_x + 1, prev_y + 1) - z(h, x + 1, y + 1)).abs() < 0.4;
                        if flat {
                            1
                        } else if raised != 1
                            || (z(h, prev_x, prev_y) <= z(h, prev_x, prev_y + 1)
                                && z(h, prev_x, prev_y + 1) <= z(h, prev_x, prev_y))
                        {
                            if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                                6
                            } else {
                                8
                            }
                        } else {
                            1
                        }
                    } else if prev_raised == 1 {
                        0
                    } else {
                        1
                    };
                }
                run = 4;
            }
        } else if dx == 1 && dy == 1 {
            if y_up == x_up {
                if run == 3 {
                    out[o] = if (prev_height - height).abs() < 0.4 {
                        if prev_raised == 2 {
                            if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                                12
                            } else {
                                10
                            }
                        } else {
                            4
                        }
                    } else if prev_raised != 2 {
                        0
                    } else if z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y + 1) {
                        10
                    } else {
                        12
                    };
                }
                run = 3;
            } else if run == 1 {
                out[o] = if (prev_height - height).abs() < 0.4 {
                    if prev_raised == 2 {
                        if z(h, prev_x + 1, prev_y + 1) < z(h, prev_x, prev_y) {
                            9
                        } else {
                            11
                        }
                    } else {
                        3
                    }
                } else if prev_raised != 2 {
                    0
                } else if z(h, prev_x, prev_y) <= z(h, prev_x + 1, prev_y + 1) {
                    11
                } else {
                    9
                };
            } else {
                run = 1;
            }
        }
        prev_raised = raised;
        prev_height = height;
        prev_y = y;
        prev_x = x;
    }
    out
}

/// `EEMakeWallJunctions` (0x243ae1): each wall piece with three or more neighbours (the player's live wall pieces on
/// the eight tiles around it, and the placed tiles within one tile, the C++'s `unsigned long` differences) becomes the
/// plain junction piece (frame set 11) facing south.
pub fn make_wall_junctions<H: UnitEdits + ?Sized>(
    h: &mut H,
    units: &[UnitHandle],
    placed: &[Tile],
    player: Option<PlayerHandle>,
    map: Option<MapHandle>,
    sim_world: &mut crate::World,
) {
    for &u in units {
        if h.read_placement(|reader| wall_junction(reader, Some(u), placed, player, map), sim_world) {
            install_junction(h, Some(u), sim_world);
        }
    }
}

pub(in crate::units) fn wall_junction(
    reader: &mut dyn PlacementReader,
    u: Option<UnitHandle>,
    placed: &[Tile],
    player: Option<PlayerHandle>,
    map: Option<MapHandle>,
) -> bool {
    let unit = reader.record(u);
    let x = unit.tile_x() as u32;
    let y = unit.tile_y() as u32;
    let mut count = 0u32;
    let mut nx = x.wrapping_sub(1);
    while nx <= x.wrapping_add(1) {
        let mut ny = y.wrapping_sub(1);
        while ny <= y.wrapping_add(1) {
            if !(nx == x && ny == y) {
                for other in reader.occupants(map, [nx as i32, ny as i32]).into_iter().flatten() {
                    let o = reader.record(Some(other));
                    if o.0.player == player && o.hit_points() > 0 && o.class().is_wall() {
                        count += 1;
                    }
                }
            }
            ny = ny.wrapping_add(1);
        }
        nx = nx.wrapping_add(1);
    }
    for t in placed.iter().rev() {
        let dx = (t[0] as u32).wrapping_sub(x) as f32;
        let dy = (t[1] as u32).wrapping_sub(y) as f32;
        if dx.abs() <= 1.0 && dy.abs() <= 1.0 {
            count += 1;
        }
    }
    count >= 3
}

pub(in crate::units) fn install_junction(
    h: &mut (impl UnitEdits + ?Sized),
    u: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.set_animation(u, 0xb, sim_world);
    let mut m = h.read_placement(|reader| reader.transform(u), sim_world);
    m.set_orientation(RotationOrder::Ypr, 0.0, 0.0, 0.0);
    h.set_transformation(u, &m, sim_world);
}
