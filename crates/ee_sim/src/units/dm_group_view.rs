//! The doppelganger manager's, the active groups' and the groups' hosts' plain statements over the world views (the
//! units' lane, round 13, second leg): each statement of `ee_units_dm_host` (EEDoppelgangerManager.cpp),
//! `ee_units_ag_host` (EEActiveGroup.cpp) and `ee_units_group_host` (EEGroup.cpp) that reads or stores one member
//! of a Rust record (a unit's, its class's, a player's, a tile's, a tile node's, the world's) or that called a unit
//! or class member whose inline body is one call of a Rust entry point, answered here before the C++ host is asked
//! (dm_body.rs `Game`, ag_host.rs `AgGame`, group_host.rs `GameGroups`); their cases left the C++.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::world::view::{ClassView, PlayerView, TileView, UnitView, WorldRead, WorldView};
use std::os::raw::c_void;

fn p(h: u64) -> *mut c_void {
    h as usize as *mut c_void
}

/// `kResourceAny`
const RESOURCE_ANY: u64 = 1;

/// `EEComplexUnit::CanTake(cargo, kind)`: the unit takes any resource or this one.
fn can_take(u: &UnitView<'_>, kind: i64) -> i64 {
    let r = u.resource_type();
    i64::from(r == RESOURCE_ANY || r == kind as u32 as u64)
}

fn cu_body(what: i32, unit: u64, a: i64, b: i64, c: i64) -> i64 {
    // SAFETY: the member's call on the live unit
    unsafe { crate::units::cu_body::game::ee_units_cu_body(what, p(unit), a, b, c) }
}

fn set_hit_points(unit: u64, value: i64) {
    let w = crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
    // SAFETY: the member's call on the live unit
    unsafe { crate::units::eu_body::game::ee_units_eu_body(w, p(unit), value, 0, 0) };
}

/// The doppelganger `a`'s record statements (units round 15: `EeUnitsDopFields`) and its unit's record reads.
fn dop_plain(op: i32, a: u64, b: i64) -> Option<i64> {
    use crate::units::dm_body::*;
    use crate::units::dm_dop::*;
    use crate::units::obj_fields::EeUnitsDopFields;
    use crate::units::rec;
    let d = EeUnitsDopFields::of(a);
    // SAFETY: the manager's live doppelganger `a` and its live (referenced) unit
    unsafe {
        let unit = || (*d).mUnit as usize as u64;
        Some(match op {
            EE_UNITS_DM_DOPPELGANGER_PLAYER => (*d).mPlayer as usize as i64,
            EE_UNITS_DM_DOPPELGANGER_UNIT => unit() as i64,
            // `GetTile()` (no class overrides it)
            EE_UNITS_DM_DOPPELGANGER_TILE => (*d).mTile as usize as i64,
            EE_UNITS_DM_COMPLEX_TILE => {
                let r = crate::units::obj_fields::EeUnitsComplexDopFields::of(a);
                (if b == 0 { (*r).mTileX } else { (*r).mTileY }) as i64
            }
            EE_UNITS_DM_DG_SET_UNIT => {
                (*d).mUnit = b as usize as *mut _;
                0
            }
            EE_UNITS_DM_DG_SET_PLAYER => {
                (*d).mPlayer = b as usize as *mut _;
                0
            }
            EE_UNITS_DM_DG_SET_TILE => {
                (*d).mTile = b as usize as *mut _;
                0
            }
            EE_UNITS_DM_DOPPELGANGER_TILE_SIZE => (*rec::class(unit())).mTileSize as i64,
            EE_UNITS_DM_DOPPELGANGER_UNIT_TYPE => (*rec::class(unit())).mUnitType as i64,
            EE_UNITS_DM_DOPPELGANGER_FACING => crate::world::game_hooks::with_world(|w| {
                let units = w.units();
                let cx = units.get_by_handle(unit())?.unit.mComplexUnit as u64;
                units.get_by_handle(cx).map(|u| u.complex.mFacing as i64)
            })
            .unwrap_or(0),
            EE_UNITS_DM_DG_UNIT_ID => crate::world::game_hooks::with_world(|w| {
                w.units().get_by_handle(unit()).map_or(0, |u| u.rts.mUnitID as i64)
            }),
            EE_UNITS_DM_DG_IS_VALID => crate::world::game_hooks::with_world(|w| {
                i64::from(w.units().get_by_handle(unit()).is_some_and(|u| u.rts.mIsValid))
            }),
            // `GetPlayer()`: the unit's owner
            EE_UNITS_DM_DOPPELGANGER_GET_PLAYER => crate::world::game_hooks::with_world(|w| {
                w.units().get_by_handle(unit()).map_or(0, |u| u.rts.mPlayer as usize as i64)
            }),
            _ => return None,
        })
    }
}

/// `ee_units_dm_host`'s statement `op` (`a` a tile, a unit, a player or a tile node; `b`, `c` values).
pub(crate) fn dm_plain(op: i32, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::dm_body::*;
    if let Some(v) = dop_plain(op, a, b) {
        return Some(v);
    }
    // SAFETY: the manager's bodies run inside the C++ caller's hold of the world; the handles are live
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let u = || crate::units::rec::unit_view(&t, a);
    // SAFETY: as above
    let pl = || unsafe { PlayerView::of(&t, a) };
    let w = || WorldView::global(&t);
    Some(match op {
        EE_UNITS_DM_PLAYER_AT => w()?.player(b as usize).map_or(0, |q| q.handle() as i64),
        EE_UNITS_DM_IS_CURRENT => {
            let w = w()?;
            i64::from(w.player(w.current_player_index() as usize).map_or(0, |q| q.handle()) == a)
        }
        EE_UNITS_DM_PLAYER_ID => i64::from(pl()?.id()),
        EE_UNITS_DM_SAVES_VIS_MAP => i64::from(pl()?.save_vis_map()),
        // SAFETY: a live tile
        EE_UNITS_DM_TILE_FIRST_NODE => unsafe {
            TileView::of(&t, a).map_or(0, |tl| crate::world::map::tile_cursor::first(tl.as_tile()) as i64)
        },
        // SAFETY: a live tile
        EE_UNITS_DM_TILE_VISIBILITY => i64::from(unsafe { TileView::of(&t, a) }?.visibility(b as u32 as usize)),
        EE_UNITS_DM_NODE_UNIT => crate::world::map::tile_cursor::unit(a) as i64,
        EE_UNITS_DM_NODE_NEXT => crate::world::map::tile_cursor::next(a) as i64,
        EE_UNITS_DM_UNIT_TYPE => u()?.class()?.unit_type() as i64,
        EE_UNITS_DM_CLASS_FLAG => {
            let k = &u()?.class()?.unit_class().fields;
            i64::from(if b == 0 { k.mIsFlare } else { k.mIsBoobyTrap })
        }
        EE_UNITS_DM_CATEGORY => u()?.class()?.category() as i64,
        EE_UNITS_DM_FAMILY => u()?.class()?.family() as i64,
        EE_UNITS_DM_HIT_POINTS => u()?.hit_points(),
        EE_UNITS_DM_UNIT_PLAYER | EE_UNITS_DM_GET_PLAYER => u()?.player().map_or(0, |q| q.handle() as i64),
        EE_UNITS_DM_UNIT_TILE => u()?.tile().map_or(0, |k| k.handle() as i64),
        EE_UNITS_DM_UNIT_COMPLEX => u()?.complex_unit_handle() as i64,
        EE_UNITS_DM_PREVIOUS_PART => u()?.previous_part_handle() as i64,
        EE_UNITS_DM_NEXT_PART => u()?.next_part_handle() as i64,
        EE_UNITS_DM_HAS_SCALE => i64::from(u()?.class()?.unit_class().fields.mScale != 0.0),
        EE_UNITS_DM_UNIT_TILE_SIZE => u()?.class()?.tile_size(),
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
        EE_UNITS_DM_IS_CLOAKABLE => i64::from(u()?.complex_unit()?.cloakable()),
        EE_UNITS_DM_HAS_MAP => i64::from(w()?.map().is_some()),
        EE_UNITS_DM_MAP_SIZE => w()?.map()?.size(),
        EE_UNITS_DM_MAP_TILE => w()?.map()?.tile(b as i32 as i64, c as i32 as i64).map_or(0, |k| k.handle() as i64),
        _ => return None,
    })
}

/// `ee_units_ag_host`'s statement `op` (`a` the unit, `b` a goal or a unit, `c` a value).
pub(crate) fn ag_plain(op: i32, a: u64, b: u64, c: i64) -> Option<i64> {
    use crate::units::ag_host::*;
    use crate::units::cu_body::*;
    use crate::units::cu_life::*;
    use crate::units::cu_misc::*;
    // SAFETY: the active group's bodies run inside the C++ caller's hold of the world; the handles are live
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let u = || crate::units::rec::unit_view(&t, a);
    Some(match op {
        // units round 15 (fork D): the squadron goals' bodies (a the unit, b the goal)
        EE_UNITS_AG_QUEUE_SQUADRON | EE_UNITS_AG_SET_SQUADRON => {
            use crate::units::cu_world::{EE_UNITS_CU_DO_QUEUE_SQUADRON_GOALS, EE_UNITS_CU_DO_SET_SQUADRON_GOALS};
            let what = if op == EE_UNITS_AG_QUEUE_SQUADRON {
                EE_UNITS_CU_DO_QUEUE_SQUADRON_GOALS
            } else {
                EE_UNITS_CU_DO_SET_SQUADRON_GOALS
            };
            // SAFETY: as above
            unsafe {
                crate::units::cu_body::game::ee_units_cu_body(
                    what,
                    a as usize as *mut _,
                    b as i64,
                    i64::from(c != 0),
                    0,
                )
            };
            0
        }
        EE_UNITS_AG_CLEAR_QUEUE => {
            cu_body(EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE, a, c as u32 as i64, 0, 0);
            0
        }
        EE_UNITS_AG_CLEAR_GOALS => {
            cu_body(EE_UNITS_CU_DO_CLEAR_GOALS, a, c as i32 as i64, 0, 0);
            0
        }
        EE_UNITS_AG_SET_GOAL => {
            crate::units::goals::ee_units_unit_set_goal(a, b, false, c as i32 as i32);
            0
        }
        EE_UNITS_AG_CLEAR_GATHERED => {
            cu_body(EE_UNITS_CU_DO_SET_GATHERED_RESOURCE, a, 0, 0, 0);
            0
        }
        // `CanTake` asks the unit's own resource type (the cargo is not read)
        EE_UNITS_AG_CAN_TAKE => can_take(&u()?, c),
        EE_UNITS_AG_REFRESH_GOALS => {
            crate::units::goals::ee_units_unit_refresh_goals(a);
            0
        }
        EE_UNITS_AG_REFRESH_ACTIVE_GOAL => {
            crate::units::goals::ee_units_unit_refresh_active_goal(a);
            0
        }
        EE_UNITS_AG_START_ACTION => {
            cu_body(EE_UNITS_CU_DO_START_ACTION, a, c as i32 as i64, 0, 0);
            0
        }
        EE_UNITS_AG_ACTION_CHANGED => {
            let class = u()?.class()?.handle();
            let w = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
            // SAFETY: the member's call on the live unit and its class
            unsafe { crate::units::uck_kinds::game::ee_units_uck_call(w, p(class), p(a), 0, 0, 0, 0.0) };
            0
        }
        EE_UNITS_AG_POWER => u()?.power(),
        _ => return None,
    })
}

/// `ee_units_group_host`'s statement `op` (`a` a unit or a player, `c` a value).
pub(crate) fn group_plain(op: i32, a: u64, c: i64) -> Option<i64> {
    use crate::units::group_host::*;
    // SAFETY: the groups' bodies run inside the C++ caller's hold of the world; the handles are live
    let t = unsafe { WorldRead::begin() };
    // SAFETY: as above
    let pl = || unsafe { PlayerView::of(&t, a) };
    Some(match op {
        EE_UNITS_GROUP_OP_SET_HIT_POINTS => {
            set_hit_points(a, c as i32 as i64);
            0
        }
        EE_UNITS_GROUP_OP_SET_FLIGHT_TIME => {
            // SAFETY: the live unit
            let u = crate::units::rec::unit_view(&t, a)?;
            let cx = crate::units::uc_view::complex_mut(&u);
            // SAFETY: the unit's member
            unsafe { (*cx).mFlightTime = c as i32 };
            0
        }
        EE_UNITS_GROUP_OP_CLASS_COUNT => ClassView::count(&t) as u32 as i64,
        EE_UNITS_GROUP_OP_PLAYER_GROUP => {
            if !(0..20).contains(&c) {
                return Some(0);
            }
            pl()?.hot_key_group_handle(c as usize) as i64
        }
        EE_UNITS_GROUP_OP_PLAYER_SELECTION => {
            let p = pl()?;
            (if c == 0 { p.active_group_handle() } else { p.selected_group_handle() }) as i64
        }
        _ => return None,
    })
}
