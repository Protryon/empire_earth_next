//! Temporary values belong to one placement, or preview.
//! A nested call gets fresh scratch even when it runs on the same thread.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use std::os::raw::c_void;

use crate::units::ghost_body::*;
use crate::units::ghost_make::*;
use crate::units::ghost_more::*;
use crate::units::obj_fields::{ghost_id, with_ghost, with_ghost_mut};
use ee_base::math::types::GeTransformation;

#[derive(Default)]
pub(crate) struct Scratch {
    fill: [f32; 3],
    pub(crate) position: [f32; 3],
    pub(crate) xy: [i32; 2],
    piece: bool,
    transform: GeTransformation,
    points: Vec<[i32; 2]>,
}

/// Values copied before calling into placement or media code.
#[derive(Default)]
struct Placement {
    free_camera: bool,
    class: u64,
    unit_type: i32,
    player: u64,
    x: i32,
    y: i32,
}

impl Placement {
    fn read(world: &crate::World, ghost: u64) -> Option<Self> {
        let f = &world.ghost(ghost_id(ghost)?)?.fields;
        let class = f.mUnitClass.and_then(|id| world.class(id));
        Some(Self {
            free_camera: world.shared.camera.free(),
            class: class.map_or(0, |c| c.as_handle()),
            unit_type: class.map_or(0, |c| c.fields.mUnitType as i32),
            player: f.mPlayer.raw() as u64,
            x: f.mTileX,
            y: f.mTileY,
        })
    }
}

impl Scratch {
    pub(crate) fn apply(&mut self, op: i32, ghost: u64, a: u64, b: i64, c: i64) -> Option<i64> {
        let fl = |v: i64| f32::from_bits(v as u32);
        Some(match op {
            // `UMCeil(b)` (round to nearest, then up when below), as a float
            EE_UNITS_GHOST_UM_CEIL => {
                let v = fl(b);
                let mut r = ee_base::math::um::lrintf(v) as i32;
                if (r as f32) < v {
                    r += 1;
                }
                i64::from((r as f32).to_bits())
            }
            // `EEIsLandTerrain(b)`: not deep or shallow water, cliff or space
            EE_UNITS_GHOST_IS_LAND_TERRAIN => i64::from(!matches!(b as i32, 1 | 10 | 9 | 12)),
            EE_UNITS_GHOST_NUM_GHOSTS => crate::app::ghosts::ee_app_ghost_count() as u32 as i64,
            EE_UNITS_GHOST_NEW => {
                let unit_type = crate::units::host_fwd::class_fields_opt(a)?.mUnitType;
                let handle = crate::units::obj_fields::new_ghost();
                construct(
                    &mut super::ghost_body::game::Game::default(),
                    handle,
                    i64::from(unit_type),
                    b as u64,
                    c != 0,
                );
                handle as i64
            }
            EE_UNITS_GHOST_ADD => {
                if let Some(g) = crate::units::obj_fields::ghost_id(ghost) {
                    crate::app::ghosts::push(g);
                }
                0
            }
            // Rust's answer directly with the scratch position by value (no raw cell pointer).
            EE_UNITS_GHOST_CAN_PLACE_AT | EE_UNITS_GHOST_LOCATION_TO_TILE => {
                let data = crate::world::game_hooks::with_world(|w| Placement::read(w, ghost)).unwrap_or_default();
                if op == EE_UNITS_GHOST_LOCATION_TO_TILE {
                    let (mut x, mut y) = (data.x, data.y);
                    crate::units::uck_dispatch::game::location_to_tile(data.class, self.position, &mut x, &mut y);
                    with_ghost_mut(ghost, |g| GhostUpdate::Tile(x, y).apply(g));
                    return Some(0);
                }
                i64::from(crate::units::uu_adapt::ee_units_uu_can_place_at(
                    data.free_camera,
                    data.player,
                    data.unit_type,
                    self.fill,
                    b as i32,
                    c as i32,
                    false,
                    0,
                ))
            }
            EE_UNITS_GHOST_POSITION_RESET => {
                self.position = [0.0; 3];
                0
            }
            EE_UNITS_GHOST_POSITION => i64::from(self.position[b as usize].to_bits()),
            EE_UNITS_GHOST_SET_POSITION_PART => {
                self.position[b as usize] = f32::from_bits(c as u32);
                0
            }
            EE_UNITS_GHOST_SCRATCH_XY => self.xy[b as usize] as i64,
            EE_UNITS_GHOST_PIECE_FLAG => i64::from(self.piece),
            EE_UNITS_GHOST_TURN_GATE_PART => {
                let animation = crate::units::ucn_noted::turn_gate_part(&mut self.transform, b as i32, c as i32);
                set_animation(&mut super::ghost_body::game::Game::default(), ghost, animation as i64);
                0
            }
            // units round 16: the C++ statements that were one Rust call
            EE_UNITS_GHOST_SET_FARM_SLOT => {
                move_to_farm_slot(ghost, b as i32);
                0
            }
            EE_UNITS_GHOST_SET_ANIMATION => {
                set_animation(&mut super::ghost_body::game::Game::default(), ghost, b);
                0
            }
            EE_UNITS_GHOST_SCRATCH_POINTS_CLEAR => {
                self.points.clear();
                0
            }
            EE_UNITS_GHOST_GATE_TILES => {
                crate::units::ucn_noted::wall_gate_tiles_into(b as i32, c as i32, a as i32, &mut self.points);
                0
            }
            EE_UNITS_GHOST_SCRATCH_POINT => i64::from(self.points[b as usize][usize::from(c != 0)]),
            EE_UNITS_GHOST_POSITION_FROM_TRANSFORM | EE_UNITS_GHOST_SCRATCH_TRANSFORM_GET => {
                let tr = with_ghost(ghost, |g| g.transformation)?;
                if op == EE_UNITS_GHOST_POSITION_FROM_TRANSFORM {
                    self.fill = [tr.m[0][3], tr.m[1][3], tr.m[2][3]];
                } else {
                    self.transform = tr;
                }
                0
            }
            EE_UNITS_GHOST_SET_YAW
            | EE_UNITS_GHOST_SET_POSITION
            | EE_UNITS_GHOST_SET_POSITION_XYZ
            | EE_UNITS_GHOST_SCRATCH_TRANSFORM_SET
            | EE_UNITS_GHOST_ORIENT_WALL => {
                let animation = with_ghost_mut(ghost, |g| {
                    match op {
                        EE_UNITS_GHOST_SET_YAW => g.transformation.set_orientation(
                            ee_base::math::transform::RotationOrder::Ypr,
                            fl(b),
                            0.0,
                            0.0,
                        ),
                        EE_UNITS_GHOST_SET_POSITION => GhostUpdate::Position(self.position).apply(g),
                        EE_UNITS_GHOST_SET_POSITION_XYZ => GhostUpdate::Position([fl(b), fl(c), fl(a as i64)]).apply(g),
                        EE_UNITS_GHOST_SCRATCH_TRANSFORM_SET => g.transformation = self.transform,
                        _ => return Some(crate::units::uu_ffi::orient_wall_piece(&mut g.transformation, b as i32)),
                    }
                    None
                })?;
                if let Some(set) = animation {
                    set_animation(&mut super::ghost_body::game::Game::default(), ghost, i64::from(set));
                }
                0
            }
            EE_UNITS_GHOST_M_LOAD_CLASS_MEDIA => {
                crate::units::player_rest::game::ee_units_player_rest(
                    a as usize as *mut c_void,
                    crate::units::player_rest::EE_UNITS_PLAYER_REST_MEDIA_CHECK,
                    b as i32 as i64 as u64,
                    0,
                    0,
                );
                0
            }
            EE_UNITS_GHOST_WALL_PIECE_PART => {
                let part = crate::units::ucb_release::game::ee_units_ucb_wall_piece_part(b as i32, &mut self.piece);
                i64::from(part)
            }
            _ => return None,
        })
    }
}
