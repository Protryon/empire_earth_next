//! Plain doppelganger and active-group operations over the world and unit records.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::world::view::WorldView;
use std::os::raw::c_void;

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// `kResourceAny`
const RESOURCE_ANY: u64 = 1;

/// `EEComplexUnit::CanTake(cargo, kind)`: the unit takes any resource or this one.
fn can_take(resource_type: u64, kind: i64) -> i64 {
    i64::from(resource_type == RESOURCE_ANY || resource_type == kind as u32 as u64)
}

/// Read a doppelganger, its linked unit or a tile from the same world snapshot.
fn dm_read(w: &crate::World, op: i32, a: u64, (b, c): (i64, i64)) -> Option<i64> {
    use crate::units::dm_body::*;
    use crate::units::dm_dop::*;
    use crate::units::obj_fields::doppelganger_id;
    use crate::units::rec;

    let u = || crate::world::UnitView::from_world_handle(w, a);
    let world = || WorldView::from_world(w);
    Some(match op {
        // The doppelganger can outlive its unit. Its own fields still resolve
        // then, while missing unit fields read as zero and unknown classes
        // fall through to the host.
        EE_UNITS_DM_IS_COMPLEX
        | EE_UNITS_DM_COMPLEX_OF
        | EE_UNITS_DM_DG_SAVED_PLAYER
        | EE_UNITS_DM_DOPPELGANGER_PLAYER
        | EE_UNITS_DM_DOPPELGANGER_UNIT
        | EE_UNITS_DM_DOPPELGANGER_TILE
        | EE_UNITS_DM_COMPLEX_TILE
        | EE_UNITS_DM_DOPPELGANGER_TILE_SIZE
        | EE_UNITS_DM_DOPPELGANGER_UNIT_TYPE
        | EE_UNITS_DM_DOPPELGANGER_FACING
        | EE_UNITS_DM_DOPPELGANGER_GET_PLAYER
        | EE_UNITS_DM_DG_UNIT_ID
        | EE_UNITS_DM_DG_IS_VALID => {
            let dop = doppelganger_id(a).and_then(|id| w.doppelganger(id));
            let unit = || rec::unit_in(w, dop?.base.mUnit.raw() as u64);
            match op {
                EE_UNITS_DM_IS_COMPLEX => i64::from(dop?.base.mIsComplex),
                EE_UNITS_DM_COMPLEX_OF => {
                    if dop?.base.mIsComplex {
                        a as i64
                    } else {
                        0
                    }
                }
                EE_UNITS_DM_DG_SAVED_PLAYER => i64::from(dop?.base.mPlayer.raw() as u32 as i32),
                EE_UNITS_DM_DOPPELGANGER_PLAYER => dop?.base.mPlayer.raw() as i64,
                EE_UNITS_DM_DOPPELGANGER_UNIT => dop?.base.mUnit.raw() as i64,
                EE_UNITS_DM_DOPPELGANGER_TILE => {
                    let tile = dop?.base.mTile.and_then(|i| w.map()?.tile_by_array_index(i as usize));
                    tile.map_or(0, |t| t.as_handle() as i64)
                }
                EE_UNITS_DM_COMPLEX_TILE => (if b == 0 { dop?.complex.mTileX } else { dop?.complex.mTileY }) as i64,
                EE_UNITS_DM_DOPPELGANGER_TILE_SIZE => w.class(unit()?.unit.mUnitClass?)?.fields.mTileSize as i64,
                EE_UNITS_DM_DOPPELGANGER_UNIT_TYPE => w.class(unit()?.unit.mUnitClass?)?.fields.mUnitType as i64,
                EE_UNITS_DM_DOPPELGANGER_FACING => {
                    unit().and_then(|u| w.units().get(u.unit.mComplexUnit?)).map_or(0, |c| c.complex.mFacing as i64)
                }
                EE_UNITS_DM_DOPPELGANGER_GET_PLAYER => {
                    unit().and_then(|u| u.rts.mPlayer).map_or(0, |pid| w.player_handle(pid) as i64)
                }
                EE_UNITS_DM_DG_UNIT_ID => unit().map_or(0, |u| u.rts.mUnitID as i64),
                _ => i64::from(unit().is_some_and(|u| u.rts.mIsValid)),
            }
        }

        EE_UNITS_DM_PLAYER_ID => i64::from(w.player(w.player_id_of_addr(a as usize)?)?.raw_id()),
        EE_UNITS_DM_SAVES_VIS_MAP => i64::from(w.player(w.player_id_of_addr(a as usize)?)?.rts.mSaveVisMap),
        EE_UNITS_DM_TILE_VISIBILITY | EE_UNITS_DM_NUM_DOPPELGANGERS | EE_UNITS_DM_DOPPELGANGER_AT => {
            let m = w.map()?;
            let idx = m.array_index_of_handle(a)?;
            let tl = m.tile_by_array_index(idx as usize)?;
            match op {
                EE_UNITS_DM_NUM_DOPPELGANGERS => tl.doppelgangers().len() as i64,
                EE_UNITS_DM_DOPPELGANGER_AT => tl.doppelgangers().get(b as usize)?.to_raw() as i64,
                _ => i64::from(tl.visibility(b as u32 as usize)),
            }
        }
        EE_UNITS_DM_PLAYER_AT => world()?.player(b as usize).map_or(0, |q| q.handle() as i64),
        EE_UNITS_DM_IS_CURRENT => {
            let w = world()?;
            i64::from(w.player(w.current_player_index() as usize).map_or(0, |q| q.handle()) == a)
        }
        EE_UNITS_DM_UNIT_TYPE => u()?.class_in(w)?.unit_type() as i64,
        EE_UNITS_DM_CLASS_FLAG => {
            let k = &u()?.class_in(w)?.unit_class().fields;
            i64::from(if b == 0 { k.mIsFlare } else { k.mIsBoobyTrap })
        }
        EE_UNITS_DM_CATEGORY => u()?.class_in(w)?.category() as i64,
        EE_UNITS_DM_FAMILY => u()?.class_in(w)?.family() as i64,
        EE_UNITS_DM_HIT_POINTS => u()?.hit_points(),
        EE_UNITS_DM_UNIT_PLAYER | EE_UNITS_DM_GET_PLAYER => u()?.player_in(w).map_or(0, |q| q.handle() as i64),
        EE_UNITS_DM_UNIT_TILE => u()?.tile_in(w).map_or(0, |k| k.handle() as i64),
        EE_UNITS_DM_UNIT_COMPLEX => u()?.complex_unit_handle_in(w) as i64,
        EE_UNITS_DM_PREVIOUS_PART => w.units().handle_of_opt(u()?.previous_part_id()) as i64,
        EE_UNITS_DM_NEXT_PART => w.units().handle_of_opt(u()?.next_part_id()) as i64,
        EE_UNITS_DM_HAS_SCALE => i64::from(u()?.class_in(w)?.unit_class().fields.mScale != 0.0),
        EE_UNITS_DM_UNIT_TILE_SIZE => u()?.class_in(w)?.tile_size(),
        EE_UNITS_DM_UNIT_TILE_XY => {
            let (x, y) = u()?.tile_xy();
            if b == 0 {
                x
            } else {
                y
            }
        }
        EE_UNITS_DM_IS_CLOAKED => {
            let u = u()?;
            i64::from(u.cloakable() && u.cloaked())
        }
        EE_UNITS_DM_IS_CLOAKABLE => i64::from(u()?.complex_unit_in(w)?.cloakable()),
        EE_UNITS_DM_HAS_MAP => i64::from(world()?.map().is_some()),
        EE_UNITS_DM_MAP_SIZE => world()?.map()?.size(),
        EE_UNITS_DM_MAP_TILE => world()?.map()?.tile(b as i32 as i64, c as i32 as i64).map_or(0, |k| k.handle() as i64),
        _ => return None,
    })
}

/// Dispatch only record operations here. Calls involving the host must run outside a world borrow.
pub(crate) fn dm_plain(op: i32, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::dm_body::*;
    use crate::units::dm_dop::*;
    use crate::units::obj_fields::doppelganger_id;
    match op {
        EE_UNITS_DM_DG_SET_UNIT | EE_UNITS_DM_DG_SET_PLAYER | EE_UNITS_DM_DG_SET_TILE => {
            let id = doppelganger_id(a)?;
            crate::world::game_hooks::with_world_mut(|w| {
                match op {
                    EE_UNITS_DM_DG_SET_UNIT => {
                        w.doppelganger_mut(id)?.base.mUnit =
                            crate::units::player_objects::UnitPtrHandle::from_raw(b as usize);
                    }
                    EE_UNITS_DM_DG_SET_PLAYER => {
                        w.doppelganger_mut(id)?.base.mPlayer =
                            crate::units::player_objects::HumanPlayerHandle::from_raw(b as usize);
                    }
                    _ => {
                        let index = if b == 0 { None } else { w.map().and_then(|m| m.array_index_of_handle(b as u64)) };
                        w.doppelganger_mut(id)?.base.mTile = index;
                    }
                }
                Some(0)
            })
        }
        EE_UNITS_DM_IS_COMPLEX
        | EE_UNITS_DM_COMPLEX_OF
        | EE_UNITS_DM_DG_SAVED_PLAYER
        | EE_UNITS_DM_DOPPELGANGER_PLAYER
        | EE_UNITS_DM_DOPPELGANGER_UNIT
        | EE_UNITS_DM_DOPPELGANGER_TILE
        | EE_UNITS_DM_COMPLEX_TILE
        | EE_UNITS_DM_DOPPELGANGER_TILE_SIZE
        | EE_UNITS_DM_DOPPELGANGER_UNIT_TYPE
        | EE_UNITS_DM_DOPPELGANGER_FACING
        | EE_UNITS_DM_DOPPELGANGER_GET_PLAYER
        | EE_UNITS_DM_DG_UNIT_ID
        | EE_UNITS_DM_DG_IS_VALID
        | EE_UNITS_DM_PLAYER_ID
        | EE_UNITS_DM_SAVES_VIS_MAP
        | EE_UNITS_DM_TILE_VISIBILITY
        | EE_UNITS_DM_NUM_DOPPELGANGERS
        | EE_UNITS_DM_DOPPELGANGER_AT
        | EE_UNITS_DM_PLAYER_AT
        | EE_UNITS_DM_IS_CURRENT
        | EE_UNITS_DM_UNIT_TYPE
        | EE_UNITS_DM_CLASS_FLAG
        | EE_UNITS_DM_CATEGORY
        | EE_UNITS_DM_FAMILY
        | EE_UNITS_DM_HIT_POINTS
        | EE_UNITS_DM_UNIT_PLAYER
        | EE_UNITS_DM_GET_PLAYER
        | EE_UNITS_DM_UNIT_TILE
        | EE_UNITS_DM_UNIT_COMPLEX
        | EE_UNITS_DM_PREVIOUS_PART
        | EE_UNITS_DM_NEXT_PART
        | EE_UNITS_DM_HAS_SCALE
        | EE_UNITS_DM_UNIT_TILE_SIZE
        | EE_UNITS_DM_UNIT_TILE_XY
        | EE_UNITS_DM_IS_CLOAKED
        | EE_UNITS_DM_IS_CLOAKABLE
        | EE_UNITS_DM_HAS_MAP
        | EE_UNITS_DM_MAP_SIZE
        | EE_UNITS_DM_MAP_TILE => crate::world::game_hooks::with_world(|w| dm_read(w, op, a, (b, c))),
        _ => None,
    }
}

/// `ee_units_ag_host`'s statement `op` (`a` the unit, `b` a goal or a unit, `c` a value).
pub(crate) fn ag_plain(op: i32, a: u64, b: u64, c: i64) -> Option<i64> {
    use crate::units::ag_host::*;
    Some(match op {
        // units round 15 (fork D): the squadron goals' bodies (a the unit, b the goal)
        EE_UNITS_AG_QUEUE_SQUADRON | EE_UNITS_AG_SET_SQUADRON => {
            if op == EE_UNITS_AG_QUEUE_SQUADRON {
                crate::units::cu_world::queue_squadron_goals(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b,
                    c != 0,
                );
            } else {
                crate::units::cu_world::set_squadron_goals(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b,
                    c != 0,
                );
            }
            0
        }
        EE_UNITS_AG_CLEAR_QUEUE => {
            crate::units::cu_misc::clear_goal_queue(
                &mut crate::units::cu_body::game::Game::default(),
                a,
                c as u32 as i64,
            );
            0
        }
        EE_UNITS_AG_CLEAR_GOALS => {
            crate::units::cu_life::clear_goals(&mut crate::units::cu_body::game::Game::default(), a, c as i32 as i64);
            0
        }
        EE_UNITS_AG_SET_GOAL => {
            crate::units::goals::ee_units_unit_set_goal(a, b, false, c as i32 as i32);
            0
        }
        EE_UNITS_AG_CLEAR_GATHERED => {
            crate::units::cu_misc::set_gathered_resource(&mut crate::units::cu_body::game::Game::default(), a, 0);
            0
        }
        // `CanTake` asks the unit's own resource type (the cargo is not read)
        EE_UNITS_AG_CAN_TAKE => {
            let r = crate::units::rec::with_unit(a, |u| u.unit.mResourceType as u64)?;
            can_take(r, c)
        }
        EE_UNITS_AG_REFRESH_GOALS => {
            crate::units::goals::ee_units_unit_refresh_goals(a);
            0
        }
        EE_UNITS_AG_REFRESH_ACTIVE_GOAL => {
            crate::units::goals::ee_units_unit_refresh_active_goal(a);
            0
        }
        EE_UNITS_AG_START_ACTION => {
            crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), a, c as i32 as i64);
            0
        }
        EE_UNITS_AG_ACTION_CHANGED => {
            let class = crate::units::rec::unit_class_handle(a);
            if class == 0 {
                return None;
            }
            let w = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
            // SAFETY: the member's call on the live unit and its class
            crate::units::uck_kinds::game::ee_units_uck_call(w, p(class), p(a), 0, 0, 0, 0.0);
            0
        }
        EE_UNITS_AG_POWER => crate::units::rec::with_unit(a, |u| u.complex.mPower as i64)?,
        _ => return None,
    })
}
