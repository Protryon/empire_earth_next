//! The player's body operations the Rust does itself (the player/tech lane, round 2): the ones of
//! `ee_units_player_body_host` (EEPlayer.cpp) that only read or wrote a pointer member of the player, a field of its
//! Rust records (`EeUnitsPlayerSaved`, `EeUnitsPlayerFields`) or called another Rust export. The game's
//! [`PlayerBodyHost`](crate::units::player_body::PlayerBodyHost) asks [`body`] before calling the C++; the bodies'
//! unit tests' hosts answer every operation themselves, so the bodies and their tests are unchanged.

#![allow(clippy::unnecessary_cast)] // c_long is i32 on Windows, i64 on LP64

use crate::units::player_body::*;
use crate::units::player_rest::{
    EE_UNITS_PLAYER_BODY_ADD_CHECKSUM, EE_UNITS_PLAYER_BODY_ATC_UPDATE, EE_UNITS_PLAYER_BODY_CLOAKED,
    EE_UNITS_PLAYER_BODY_DETACHED, EE_UNITS_PLAYER_BODY_GAME_TIME, EE_UNITS_PLAYER_BODY_NO_DEFEAT_HIT,
    EE_UNITS_PLAYER_BODY_NO_HUMAN_DEFEAT, EE_UNITS_PLAYER_BODY_SET_CLOAKED, EE_UNITS_PLAYER_BODY_SET_DETACHED,
    EE_UNITS_PLAYER_BODY_TECH_APPLY_SAVED, EE_UNITS_PLAYER_BODY_TECH_LOAD, EE_UNITS_PLAYER_BODY_TECH_RESET_RANGE,
    EE_UNITS_PLAYER_BODY_TECH_SAVE, EE_UNITS_PLAYER_BODY_TOWN_CONTINENT,
};
use crate::units::town_split::{
    EE_UNITS_PLAYER_BODY_TOWN_COUNTER, EE_UNITS_PLAYER_BODY_TOWN_ID, EE_UNITS_PLAYER_BODY_TOWN_NEAR_EDGE,
    EE_UNITS_PLAYER_BODY_TOWN_NEAR_WATER, EE_UNITS_PLAYER_BODY_TOWN_SET_CONTINENT,
    EE_UNITS_PLAYER_BODY_TOWN_SET_COUNTER, EE_UNITS_PLAYER_BODY_TOWN_SET_ID, EE_UNITS_PLAYER_BODY_TOWN_SET_NEAR_EDGE,
    EE_UNITS_PLAYER_BODY_TOWN_SET_NEAR_WATER,
};
use crate::world::layout::layout;
use std::ffi::c_void;
use std::os::raw::{c_long, c_ulong};

/// Herd `h`'s record (an `EEHerd*`).
fn herd(h: u64) -> *mut crate::cp::herd::EeHerdFields {
    (h as usize + layout().herd_fields as usize) as *mut _
}

/// The world table's row `row`: `GetLongValue` (`unsigned long`), `GetLongValue2`, `GetFloatValue`.
fn world_long(row: i64) -> i64 {
    ee_data::tables::ee_data_world_entry(row as u32).mLongValue as c_ulong as i64
}
fn world_long2(row: i64) -> c_ulong {
    ee_data::tables::ee_data_world_entry(row as u32).mLongValue2 as c_ulong
}
fn world_float(row: i64) -> f32 {
    ee_data::tables::ee_data_world_entry(row as u32).mFloatValue
}
use ee_data::world_constants::EEWorldConstant as W;

/// Area `x`'s (a town or herd: both Rust objects, their area first) continent manager operation
/// (EEAIContinentManager.h, `gContinentManager`'s record): 0 `SetSerial(NewSerial())`, 1 `AddArea`, 2 `RemoveArea`.
///
/// # Safety
/// `x` a live town or herd; the manager's record registered.
unsafe fn area_op(x: u64, what: u8) {
    let area = x as usize;
    let r = crate::astar::world_view::cm_ptr();
    // SAFETY: the caller's contract; an EEAIArea is its record (it has no vtable)
    unsafe {
        match what {
            0 => {
                (*r).last_serial += 1;
                (*(area as *mut crate::astar::area::EeAStarAreaRecord)).serial = (*r).last_serial;
            }
            1 => crate::astar::cm_queries::ee_astar_cm_add_object_area(r, area as u64),
            _ => {
                crate::astar::cm_queries::ee_astar_cm_remove_object_area(r, area as u64);
            }
        }
    }
}

/// Town `t`'s three addresses as ee_cp's town bodies take them (EETown.h: the object, its `EEAIArea`, its record).
fn town_parts(t: u64) -> (*mut c_void, *mut c_void, *mut crate::cp::town::EeTownFields) {
    let area = t as usize as *mut c_void;
    (t as usize as *mut c_void, area, town(t))
}

/// `EEPlayer::RestartTowns` of player `p`: every town's `UpdateNearWater`, the last first.
///
/// # Safety
/// `p` is a live player.
pub unsafe fn restart_towns(p: u64) {
    use crate::units::player_lists::{player_op, ListOp, EE_UNITS_LISTS_TOWNS};
    let n = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::Len) as usize;
    for i in (0..n).rev() {
        let t = player_op(p, EE_UNITS_LISTS_TOWNS, ListOp::At(i));
        if t != 0 {
            let (town, area, f) = town_parts(t);
            // SAFETY: the player's live town
            unsafe { crate::cp::town_game::ee_cp_town_update_near_water(town, area, f) };
        }
    }
}

/// Area `a`'s tile set (a town or herd: its `EEAIArea` first).
///
/// # Safety
/// `a` a live area.
unsafe fn area_tiles(a: u64) -> *const ee_base::sparse::EeSparseArray {
    // SAFETY: the caller's contract
    unsafe { (*(a as usize as *const crate::astar::objects::EeAStarAreaObj)).tiles }
}

/// A handle as a typed pointer member's value.
fn ptr<T>(v: u64) -> *mut T {
    v as usize as *mut T
}

/// Player `p`'s records.
use crate::world::player_fields::{fields_of as fields, objects_of as objects, saved_of as saved};

/// Complex unit `u`'s record (`u` an `RTSUnit*` address: the complex unit's own).
fn complex(u: u64) -> *mut crate::world::unit_fields::EeUnitsComplexUnitFields {
    (u as usize + crate::world::heads::COMPLEX_UNIT_FIELDS) as *mut _
}

/// Town `t`'s record (an `EETown*`).
fn town(t: u64) -> *mut crate::cp::town::EeTownFields {
    (t as usize + layout().town_fields as usize) as *mut _
}

/// Town `t`'s counter `i` (the towns' save's order: the value (a `long`), the walls, the buildings, the wonders, the
/// docks, the airports, the units, the reach; the original `EETownCounter`).
///
/// # Safety
/// `t` is a live town; `i` is 0..8.
unsafe fn town_counter(t: u64, i: i64) -> *mut c_long {
    // SAFETY: the caller's contract
    let f = unsafe { &mut *town(t) };
    match i {
        0 => &mut f.mValue as *mut _ as *mut c_long,
        1 => &mut f.mNumWalls,
        2 => &mut f.mL80,
        3 => &mut f.mNumWonders,
        4 => &mut f.mNumDocks,
        5 => &mut f.mNumAirports,
        6 => &mut f.mNumUnits,
        _ => &mut f.mReach,
    }
}

/// Tech tree node `n`'s record (an `EETechTreeNode*`).
fn node(n: u64) -> *mut crate::tech::nodes::EeTechNodeFields {
    (n as usize + std::mem::offset_of!(crate::world::heads::TechNodeHead, fields)) as *mut _
}

/// `mTechnologies->SetPlayerIndex(mPlayerID)` of player `p`, with `SetPlayer(this)` when `with_player` (None: no
/// such player).
///
/// # Safety
/// `p` is a live player with a tree.
unsafe fn set_tree_player(p: u64, with_player: bool) -> Option<()> {
    // SAFETY: the contract: the player's tree's record
    unsafe {
        let t = (*objects(p)).mTechnologies as *mut crate::tech::nodes::EeTechTreeFields;
        if with_player {
            (*t).mPlayer = p as usize as *mut _;
        }
        let w = crate::world::WorldRead::begin();
        (*t).mPlayerIndex = crate::world::PlayerView::of(&w, p)?.id() as c_long;
    }
    Some(())
}

/// The answer of body operation `op` of player `p` (None: the C++ does it).
///
/// # Safety
/// `p` is a live `EEPlayer` and `a`, `b`, `c` the operation's live objects and values, as the C++ host takes them.
pub unsafe fn body(op: i32, p: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    crate::world::layout::get()?; // (none before the C++ registered it)
                                  // SAFETY (every block below): the caller's contract; the offsets are the build's (EEWorldLayout.cpp), the records
                                  // the player's own
    unsafe {
        let o = objects(p);
        let atc = |i: i64| &mut (*o).mAirTraffic[i as usize];
        match op {
            EE_UNITS_PLAYER_BODY_SET_ACTIVE => (*o).mActiveGroup = ptr(a),
            EE_UNITS_PLAYER_BODY_SET_SELECTED => (*o).mSelectedGroup = ptr(a),
            EE_UNITS_PLAYER_BODY_SET_HOT_KEY => (*o).mGroups[b as usize] = ptr(a),
            EE_UNITS_PLAYER_BODY_SELECTED_VIEWED => return Some((*o).mSelectedViewedUnit as i64),
            EE_UNITS_PLAYER_BODY_SET_SELECTED_VIEWED => (*o).mSelectedViewedUnit = ptr(a),
            EE_UNITS_PLAYER_BODY_SET_VIEWED => (*o).mViewedUnit = ptr(a),
            EE_UNITS_PLAYER_BODY_LAST_UNIT => return Some((*o).mLastUnit as i64),
            EE_UNITS_PLAYER_BODY_ATC_SET => *atc(b) = ptr(a),
            EE_UNITS_PLAYER_BODY_ATC_DELETE => crate::units::atc::ee_units_atc_delete(*atc(b)),
            EE_UNITS_PLAYER_BODY_ATC_REPAIR => {
                return Some(crate::units::atc::ee_units_atc_repair_pointers(*atc(b)) as i64)
            }
            EE_UNITS_PLAYER_BODY_ATC_UPDATE => crate::units::atc::ee_units_atc_update(*atc(b)),
            EE_UNITS_PLAYER_BODY_STORE_TABLE => crate::units::us_fill::game::ee_units_store_player_table(p),
            EE_UNITS_PLAYER_BODY_HEALED_CLEAR => (*o).mHealedUnitSet = ptr(0),
            EE_UNITS_PLAYER_BODY_TECH_NULL => (*o).mTechnologies = ptr(0),
            EE_UNITS_PLAYER_BODY_TECH_NEW
            | EE_UNITS_PLAYER_BODY_TECH_COPY
            | EE_UNITS_PLAYER_BODY_TECH_DELETE
            | EE_UNITS_PLAYER_BODY_TECH_OBSOLETE
            | EE_UNITS_PLAYER_BODY_TECH_ALLOW
            | EE_UNITS_PLAYER_BODY_TECH_SET_INDEX
            | EE_UNITS_PLAYER_BODY_TECH_SET_PLAYER
            | EE_UNITS_PLAYER_BODY_TECH_SAVE
            | EE_UNITS_PLAYER_BODY_TECH_LOAD
            | EE_UNITS_PLAYER_BODY_TECH_RESET_RANGE
            | EE_UNITS_PLAYER_BODY_TECH_APPLY_SAVED => return body_tech(op, p, a, b, c),
            // TEST ONLY: the headless simulation's idle local human (platform/PlatSim.h; player/tech round 12: were
            // EEPlayer.cpp's cases)
            EE_UNITS_PLAYER_BODY_NO_HUMAN_DEFEAT => {
                return Some(ee_base::plat_core::sim::gPlatSimNoHumanDefeat.get() as i64)
            }
            EE_UNITS_PLAYER_BODY_NO_DEFEAT_HIT => {
                let hits = &ee_base::plat_core::sim::gPlatSimNoHumanDefeatHits;
                hits.set(hits.get().wrapping_add(1))
            }
            // `gWorld.mExecutingLocalSelection = b != 0` (player/tech round 12: was EEPlayer.cpp's case)
            EE_UNITS_PLAYER_BODY_EXECUTING_LOCAL => {
                let l = layout();
                let w = (l.world_address as usize + l.world_fields as usize) as *mut crate::records::EeWorldFields;
                (*w).mExecutingLocalSelection = b != 0
            }
            // `((ESChecksum*)a)->AddChecksum("EEPlayer", b)` (lle/LowLevelEngine.h: one pointer to its record;
            // player/tech round 12: was EEPlayer.cpp's case)
            EE_UNITS_PLAYER_BODY_ADD_CHECKSUM => ee_base::error::checksum::ee_error_checksum_add(
                *(a as usize as *const *mut ee_base::error::checksum::EeErrorChecksum),
                c"EEPlayer".as_ptr(),
                b as c_ulong,
            ),
            EE_UNITS_PLAYER_BODY_COMPUTER_CLEAR => (*o).mComputerPlayer = ptr(0),
            EE_UNITS_PLAYER_BODY_HUMAN_CLEAR => (*o).mHumanPlayer = ptr(0),
            EE_UNITS_PLAYER_BODY_QUEUED_NEW => (*fields(p)).mQueued = crate::units::player::ee_units_queued_new(),
            EE_UNITS_PLAYER_BODY_QUEUED_FREE => crate::units::player::ee_units_queued_free((*fields(p)).mQueued),
            EE_UNITS_PLAYER_BODY_WONDER_STATE_NEW => {
                (*fields(p)).mWonderState = crate::units::player_units::ee_units_wonders_new()
            }
            EE_UNITS_PLAYER_BODY_WONDER_STATE_FREE => {
                crate::units::player_units::ee_units_wonders_free((*fields(p)).mWonderState)
            }
            EE_UNITS_PLAYER_BODY_LISTS_NEW => (*o).mLists = crate::units::player_lists::ee_units_lists_new(),
            EE_UNITS_PLAYER_BODY_LISTS_FREE => crate::units::player_lists::ee_units_lists_free((*o).mLists),
            EE_UNITS_PLAYER_BODY_GROUP_LISTS_NEW => {
                (*o).mGroupLists = crate::units::group_obj::ee_units_player_groups_new()
            }
            EE_UNITS_PLAYER_BODY_GROUP_LISTS_FREE => {
                crate::units::group_obj::ee_units_player_groups_free((*o).mGroupLists)
            }
            EE_UNITS_PLAYER_BODY_BB44_CLEAR => (*fields(p)).mBB44 = false,
            EE_UNITS_PLAYER_BODY_POPULATION_BONUS_CLEAR => (*fields(p)).mPopulationLimitBonus = 0,
            EE_UNITS_PLAYER_BODY_TRIBUTE_RESET => {
                (*fields(p)).mTributeFee = crate::units::player::EE_UNITS_PLAYER_TRIBUTE_FEE
            }
            EE_UNITS_PLAYER_BODY_DAMAGE_ADD => (*fields(p)).mDamageFrom[b as usize] += c as c_long,
            EE_UNITS_PLAYER_BODY_SET_COMBAT => (*saved(p)).mCombatState = b as _,
            EE_UNITS_PLAYER_BODY_CAPITOLS => return Some((*saved(p)).mNumCapitols as i64),
            EE_UNITS_PLAYER_BODY_TOWN_ID => return Some((*town(a)).mTownID as i64),
            EE_UNITS_PLAYER_BODY_TOWN_SET_ID => (*town(a)).mTownID = b as _,
            EE_UNITS_PLAYER_BODY_TOWN_COUNTER => return Some(*town_counter(a, b) as i64),
            EE_UNITS_PLAYER_BODY_TOWN_SET_COUNTER => *town_counter(a, b) = c as _,
            EE_UNITS_PLAYER_BODY_TOWN_NEAR_WATER => return Some(i64::from((*town(a)).mNearWater)),
            EE_UNITS_PLAYER_BODY_TOWN_SET_NEAR_WATER => (*town(a)).mNearWater = b != 0,
            EE_UNITS_PLAYER_BODY_TOWN_NEAR_EDGE => return Some(i64::from((*town(a)).mNearMapEdge)),
            EE_UNITS_PLAYER_BODY_TOWN_SET_NEAR_EDGE => (*town(a)).mNearMapEdge = b != 0,
            EE_UNITS_PLAYER_BODY_TOWN_CONTINENT => return Some(i64::from((*town(a)).mContinent)),
            EE_UNITS_PLAYER_BODY_TOWN_SET_CONTINENT => (*town(a)).mContinent = b as u16,
            EE_UNITS_PLAYER_BODY_DETACHED => return Some(i64::from((*complex(a)).mIsDetachedFromAI)),
            EE_UNITS_PLAYER_BODY_SET_DETACHED => (*complex(a)).mIsDetachedFromAI = b != 0,
            EE_UNITS_PLAYER_BODY_DISABLED => return Some(i64::from((*complex(a)).mIsDisabled)),
            EE_UNITS_PLAYER_BODY_CLOAKED => return Some((*complex(a)).mCloaked as i64),
            EE_UNITS_PLAYER_BODY_SET_CLOAKED => (*complex(a)).mCloaked = b as _,
            EE_UNITS_PLAYER_BODY_SET_CAMOUFLAGE_TIMER => (*complex(a)).mCamouflageTimer = b as _,
            EE_UNITS_PLAYER_BODY_CLEAR_U32C => (*complex(a)).mU32C = 0,
            EE_UNITS_PLAYER_BODY_NEXT_UNIT
            | EE_UNITS_PLAYER_BODY_COMPLEX_OF
            | EE_UNITS_PLAYER_BODY_TILE_X
            | EE_UNITS_PLAYER_BODY_TILE_Y
            | EE_UNITS_PLAYER_BODY_SIGHT_ZERO
            | EE_UNITS_PLAYER_BODY_IS_LOCAL
            | EE_UNITS_PLAYER_BODY_GAME_TIME
            | EE_UNITS_PLAYER_BODY_PATROL_OF
            | EE_UNITS_PLAYER_BODY_COMMAND_TYPE
            | EE_UNITS_PLAYER_BODY_UNBUILT_WALL
            | EE_UNITS_PLAYER_BODY_MAP_SIZE
            | EE_UNITS_PLAYER_BODY_CLASS_COUNT => {
                let t = crate::world::WorldRead::begin();
                let unit = || crate::world::UnitView::of(&t, a);
                return Some(match op {
                    EE_UNITS_PLAYER_BODY_NEXT_UNIT => {
                        let next =
                            if a == 0 { crate::world::PlayerView::of(&t, p)?.first_unit() } else { unit()?.next() };
                        next.map_or(0, |u| u.handle() as i64)
                    }
                    EE_UNITS_PLAYER_BODY_COMPLEX_OF => unit()?.complex_unit_handle() as i64,
                    EE_UNITS_PLAYER_BODY_TILE_X => unit()?.tile_xy().0,
                    EE_UNITS_PLAYER_BODY_TILE_Y => unit()?.tile_xy().1,
                    EE_UNITS_PLAYER_BODY_SIGHT_ZERO => {
                        (*complex(unit()?.complex_unit_handle())).mSight = 0.0;
                        0
                    }
                    EE_UNITS_PLAYER_BODY_GAME_TIME => crate::world::WorldView::global(&t)?.game_time(),
                    // a complex unit's mPatrolGroup, `mCommand ? mCommand->mType : 0`, an unbuilt wall
                    EE_UNITS_PLAYER_BODY_PATROL_OF => unit()?.patrol_group_handle() as i64,
                    EE_UNITS_PLAYER_BODY_COMMAND_TYPE => unit()?.command_type() as i64,
                    EE_UNITS_PLAYER_BODY_UNBUILT_WALL => {
                        let u = unit()?;
                        i64::from(u.class()?.wall() && !u.is_built())
                    }
                    EE_UNITS_PLAYER_BODY_MAP_SIZE => crate::world::WorldView::global(&t)?.map()?.size(),
                    EE_UNITS_PLAYER_BODY_IS_LOCAL => {
                        let w = crate::world::WorldView::global(&t)?;
                        i64::from(w.current_player().is_some_and(|c| c.handle() == p))
                    }
                    _ => crate::world::ClassView::count(&t) as i64,
                });
            }
            // a herd's animal, a town's patrol group, the world table, the teams, a patrol group's nearest point
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_HERD_ANIMAL => return Some((*herd(a)).mAnimalID as i64),
            EE_UNITS_PLAYER_BODY_TOWN_PATROL => return Some((*town(a)).mPatrolGroup as usize as i64),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_TOWN_SET_PATROL => (*town(a)).mPatrolGroup = ptr(b as u64),
            EE_UNITS_PLAYER_BODY_WORLD_LONG => return Some(world_long(b)),
            EE_UNITS_PLAYER_BODY_TEAM_COUNT => {
                return Some(crate::app::teams_ffi::ee_app_teams_get(usize::MAX, std::ptr::null_mut(), 0) as i64)
            }
            EE_UNITS_PLAYER_BODY_TEAM_HAS => {
                return Some(i64::from(crate::app::teams_ffi::ee_app_teams_contains(b as usize, c as u32)))
            }
            EE_UNITS_PLAYER_BODY_PATROL_NEAREST => {
                return Some(crate::units::patrol_group::ee_units_pg_nearest(a as usize as *mut _, b as i32, c as i32)
                    as usize as i64)
            }
            // an upgrade's (EEUnitStats') terrain mask, button loads, class's unit type
            EE_UNITS_PLAYER_BODY_TERRAIN_MASK
            | EE_UNITS_PLAYER_BODY_BUTTON_LOADS
            | crate::units::player_rest::EE_UNITS_PLAYER_BODY_STATS_TYPE => {
                let t = crate::world::WorldRead::begin();
                let s = crate::world::StatsView::of(&t, a)?;
                return Some(match op {
                    EE_UNITS_PLAYER_BODY_TERRAIN_MASK => (*s.fields().ptr()).mTerrainMask as i64,
                    EE_UNITS_PLAYER_BODY_BUTTON_LOADS => (*s.fields().ptr()).mButtonLoadCount as i64,
                    _ => s.class()?.unit_type() as i64,
                });
            }
            // the saved game's live state (save_versions.rs); town `a`'s hull (its EEAIArea's record: the point
            // count, point b packed); unit `a`'s line of sight (its stats', the float's bits)
            EE_UNITS_PLAYER_BODY_LIVE_STATE => {
                return Some(i64::from(crate::save_versions::EESaveHasLiveState(b as c_ulong, c as c_ulong)))
            }
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_HULL_COUNT
            | crate::units::player_rest::EE_UNITS_PLAYER_BODY_HULL_POINT => {
                let area = a as usize as *const crate::astar::area::EeAStarAreaRecord;
                let mut n = 0usize;
                let points = crate::astar::area::ee_astar_area_hull_points(area, &mut n);
                return Some(if op == crate::units::player_rest::EE_UNITS_PLAYER_BODY_HULL_COUNT {
                    n as c_ulong as i64
                } else {
                    let pt = *points.add(b as c_long as usize);
                    ((u64::from(pt.x as u32) << 32) | u64::from(pt.y as u32)) as i64
                });
            }
            // complex unit `a`'s mActiveGroup (an EEActiveGroup is its EeUnitsGroup: no vtable before it)
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_ACTIVE_GROUP => {
                let t = crate::world::WorldRead::begin();
                return Some(crate::world::UnitView::of(&t, a)?.active_group_handle() as i64);
            }
            EE_UNITS_PLAYER_BODY_LINE_OF_SIGHT => {
                let t = crate::world::WorldRead::begin();
                let s = crate::world::UnitView::of(&t, a)?.stats()?;
                return Some((*s.fields().ptr()).mLineOfSight.to_bits() as i32 as i64);
            }
            // the unit sets (ee_sim app unit_sets.rs; EEUnitSetManager.h): set `a` holds type b, set c holds type b
            EE_UNITS_PLAYER_BODY_SET_HAS => {
                return Some(i64::from(crate::app::unit_sets::ee_unit_set_contains(a as usize as *const _, b as u32)))
            }
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_SET_MANAGER_CONTAINS => {
                return Some(i64::from(crate::app::unit_sets::ee_unit_sets_contains(c as c_ulong as usize, b as u32)))
            }
            // the continent manager's: a town's or herd's serial and area, the continent of tile (b, c)
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_TOWN_SERIAL => area_op(a, 0),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_TOWN_ADD_AREA => area_op(a, 1),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_HERD_SERIAL => area_op(a, 0),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_HERD_ADD_AREA => area_op(a, 1),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_CONTINENT_ID => {
                let r = crate::astar::world_view::cm_ptr();
                return Some(i64::from(crate::astar::cm_inline::ee_astar_cm_continent_id_at(
                    r,
                    b as c_long,
                    c as c_long,
                )));
            }
            // unit `a` out of the world's influence table at tile (b, c) (ee_cp's table)
            #[cfg(not(test))]
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_INFLUENCE_REMOVE => {
                let mut region = 0;
                let table = crate::astar::modifier_obj::ee_astar_mod_host_influence(&mut region)
                    as *mut crate::cp::influence::EeCpInfluence;
                if !table.is_null() {
                    crate::cp::ffi::ee_cp_influence_unit(table, false, a, b as i32, c as i32);
                }
            }
            // a town made with id b, town `a` deleted (player/tech round 12: a Rust object, cp town_game.rs), town
            // `a`'s tile closest to (b, c) (packed: x high, y low)
            #[cfg(not(test))]
            crate::units::town_split::EE_UNITS_PLAYER_BODY_TOWN_NEW => {
                return Some(crate::cp::town_game::new_town(p, b as c_long) as i64)
            }
            #[cfg(not(test))]
            crate::units::town_split::EE_UNITS_PLAYER_BODY_TOWN_DELETE => crate::cp::town_game::delete_town(a),
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_TOWN_CLOSEST => {
                let q = ee_base::sparse::ee_sparse_closest_point(area_tiles(a), b as i32, c as i32);
                return Some(((q.x as u32 as u64) << 32 | q.y as u32 as u64) as i64);
            }
            // town `a`'s RefreshPatrolGroup, herd `a`'s RepairPointers(b, c) (ee_cp's bodies)
            EE_UNITS_PLAYER_BODY_TOWN_REFRESH => {
                let (t, area, f) = town_parts(a);
                crate::cp::town_game::ee_cp_town_refresh_patrol_group(t, area, f);
            }
            // `delete` of herd `a` (player/tech round 11: a Rust object, cp herd_game.rs)
            #[cfg(not(test))]
            crate::units::player_rest::EE_UNITS_PLAYER_BODY_HERD_DELETE => crate::cp::herd_game::delete_herd(a),
            EE_UNITS_PLAYER_BODY_HERD_REPAIR => {
                crate::cp::herd_game::ee_cp_herd_repair_pointers(
                    a as usize as *mut c_void,
                    herd(a),
                    b as u32,
                    c as u32,
                );
            }
            // the map's waterless flag, its tile (b, c) (`GetTile`: none off the map)
            EE_UNITS_PLAYER_BODY_WATERLESS | EE_UNITS_PLAYER_BODY_TILE_PRESENT => {
                let t = crate::world::WorldRead::begin();
                let map = crate::world::WorldView::global(&t)?.map()?;
                return Some(if op == EE_UNITS_PLAYER_BODY_WATERLESS {
                    i64::from((*map.fields().ptr()).mMapCharacteristics & 2 == 2)
                } else {
                    i64::from(map.tile(b as c_ulong as i64, c as c_ulong as i64).is_some())
                });
            }
            EE_UNITS_PLAYER_BODY_IS_SELF | EE_UNITS_PLAYER_BODY_ENEMY_OF => {
                let t = crate::world::WorldRead::begin();
                let other = crate::world::WorldView::global(&t)?.player(b as usize);
                return Some(if op == EE_UNITS_PLAYER_BODY_IS_SELF {
                    i64::from(other.is_some_and(|o| o.handle() == p))
                } else {
                    (*saved(p)).mEnemies[other.map_or(0, |o| o.id()) as usize] as i64
                });
            }
            EE_UNITS_PLAYER_BODY_NEXT_COMPLEX => {
                return Some(game::ee_units_player_body(
                    p as *mut c_void,
                    EE_UNITS_PLAYER_DO_NEXT_COMPLEX,
                    a,
                    0,
                    0,
                    0.0,
                ))
            }
            EE_UNITS_PLAYER_BODY_UNLOAD_ALL_MEDIA => {
                game::ee_units_player_body(p as *mut c_void, EE_UNITS_PLAYER_DO_UNLOAD_ALL_MEDIA, 0, 0, 0, 0.0);
            }
            // player/tech round 10 (fork C): the C++ host's statements that called a Rust body, one each
            _ if let Some(r) = body_calls(op, p, a, b, c) => return Some(r),
            // were EEPlayer's RecountPopulation (`EEPlayerUnits(this, 4)`) and AddOffMapUnit(unit a)
            EE_UNITS_PLAYER_BODY_RECOUNT_POPULATION => {
                let refs = crate::units::player::refs_of(p)?;
                crate::units::player_units::ee_units_player_units(&refs, 4, std::ptr::null_mut(), false, false);
            }
            EE_UNITS_PLAYER_BODY_ADD_OFF_MAP => {
                if a != 0 {
                    let t = crate::world::WorldRead::begin();
                    let (x, y) = crate::world::UnitView::of(&t, a)?.tile_xy();
                    let time = crate::world::WorldView::global(&t)?.game_time();
                    drop(t);
                    crate::units::player_lists::ee_units_off_map(
                        (*o).mLists,
                        0,
                        a,
                        x as c_long,
                        y as c_long,
                        time as c_ulong,
                    );
                }
            }
            _ => return None,
        }
    }
    Some(0)
}

// ee_game's bodies the player's statements call (resolved in the game's library: ee_game is above ee_sim)
/// cbindgen:ignore
mod game_calls {
    use std::ffi::c_void;
    use std::os::raw::{c_long, c_ulong};
    extern "C" {
        #[link_name = "ee_gamecpp_civ_reapply"]
        pub(super) fn g_gamecpp_civ_reapply(civilization: *mut c_void, player: *mut c_void) -> c_long;
        #[link_name = "ee_rts_player_repair_pointers"]
        pub(super) fn g_rts_player_repair_pointers(player: *mut c_void, first: c_ulong, second: c_ulong) -> c_long;
        #[link_name = "ee_screens_cb_set_blinking"]
        pub(super) fn g_screens_cb_set_blinking(blinking: bool) -> c_long;
        #[link_name = "ee_rts_player_kill_unit"]
        pub(super) fn g_rts_player_kill_unit(player: *mut c_void, unit: *mut c_void, force: bool);
        #[link_name = "ee_screens_civm_has_power"]
        pub(super) fn g_screens_civm_has_power(player: usize, id: c_long) -> bool;
        #[link_name = "ee_gamecpp_db_button_release"]
        pub(super) fn g_gamecpp_db_button_release(button: *mut c_void) -> c_long;
        #[link_name = "ee_gamecpp_db_button_acquire"]
        pub(super) fn g_gamecpp_db_button_acquire(button: *mut c_void) -> c_long;
        #[link_name = "ee_rts_player_checksum"]
        pub(super) fn g_rts_player_checksum(player: *mut c_void, checksum: *mut c_void);
        #[link_name = "ee_gamecpp_tech_obj_cost"]
        pub(super) fn g_gamecpp_tech_obj_cost(
            node: *mut c_void,
            resource: c_long,
            unit_class: c_long,
            scale: f32,
        ) -> c_long;
        #[link_name = "ee_rts_player_add_unit"]
        pub(super) fn g_rts_player_add_unit(player: *mut c_void, unit: *mut c_void, keep_id: bool);
        #[link_name = "ee_gamecpp_world_activate"]
        pub(super) fn g_gamecpp_world_activate(cx: *mut c_void);
        #[link_name = "ee_game_log_unit_lost"]
        pub(super) fn g_game_log_unit_lost(player: u64, unit: u64);
        #[link_name = "ee_cp_town_is_town_unit"]
        pub(super) fn g_cp_town_is_town_unit(unit: u64) -> bool;
        #[link_name = "ee_physics_unit_swap_kind"]
        pub(super) fn g_physics_unit_swap_kind(physics: *mut c_void, unit: *mut c_void) -> c_long;
        #[link_name = "ee_rts_physics_random_range"]
        pub(super) fn g_rts_physics_random_range(physics: *mut c_void, min: c_long, max: c_long) -> c_long;
    }
}
use game_calls::*;

/// `unit->call(...)` through the unit chain's calls (unit_calls.rs `EE_UNITS_VC_*`).
///
/// # Safety
/// `unit` is a live unit.
unsafe fn unit_call(what: i32, unit: u64, a: i64, b: i64) -> i64 {
    // SAFETY: the caller's contract
    unsafe { crate::units::unit_calls::game::ee_units_unit_call(what, unit as usize as *mut c_void, a, b, 0, 0) }
}

/// Unit `u`'s `mComplexUnit` (an `EEUnit*`'s).
///
/// # Safety
/// `u` is a live unit.
unsafe fn complex_of(u: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*crate::units::rec::unit(u)).mComplexUnit as usize as u64 }
}

/// `NULL` as the Rust exports' pointer arguments.
fn null() -> *mut c_void {
    std::ptr::null_mut()
}

/// The body operations whose C++ statement called a Rust body (player/tech round 10: were
/// `ee_units_player_body_host`'s cases); None: not one of them.
///
/// # Safety
/// As [`body`].
unsafe fn body_calls(op: i32, p: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::units::player_rest as pr;
    use crate::units::unit_calls as vc;
    let pv = p as usize as *mut c_void;
    let av = a as usize as *mut c_void;
    // SAFETY (every arm): the caller's contract: the statement's objects are live, as the C++ had them
    unsafe {
        match op {
            EE_UNITS_PLAYER_BODY_EVENTS_CLEAR => {
                let player = if b != 0 { p } else { 0 };
                crate::units::player_events::player_call(
                    p,
                    player,
                    crate::units::player_events::EE_UNITS_EVENTS_CLEAR,
                    0.0,
                )?
            }
            EE_UNITS_PLAYER_BODY_EVENTS_REPAIR => crate::units::player_events::player_call(
                p,
                p,
                crate::units::player_events::EE_UNITS_EVENTS_REPAIR,
                0.0,
            )?,
            // (player/tech round 12: were EEPlayer.cpp's EEMakeSavedTowns, EEApplySavedTowns)
            // the statistics' `Clear()` and `SetName(GetName())` (player/tech round 12: were EEPlayerStatistics')
            EE_UNITS_PLAYER_BODY_STATS_CLEAR => {
                let st = crate::units::player_objects::statistics_of(p);
                ee_base::ustring::ee_uwstring_assign_text((*st).mName.rec, c"".as_ptr());
                (*st).mEndTime = 0;
                crate::units::player_stats::ee_units_stats_clear((*st).mStats);
            }
            EE_UNITS_PLAYER_BODY_STATS_NAME => {
                let st = crate::units::player_objects::statistics_of(p);
                ee_base::ustring::ee_uwstring_assign(
                    (*st).mName.rec,
                    (*crate::units::player_objects::names_of(p)).mName.rec,
                );
            }
            // a unit class's media (by type `b`, or upgrade `a`'s class) and a unit's removals (player/tech round 12)
            #[cfg(not(test))]
            pr::EE_UNITS_PLAYER_BODY_CLASS_UNLOAD_MEDIA | pr::EE_UNITS_PLAYER_BODY_STATS_LOAD_MEDIA => {
                let (what, class) = if op == pr::EE_UNITS_PLAYER_BODY_CLASS_UNLOAD_MEDIA {
                    let t = crate::world::WorldRead::begin();
                    let class = crate::world::ClassView::by_index(&t, b as usize).map_or(0, |k| k.handle());
                    (crate::units::uc_media::EE_UNITS_UC_DO_UNLOAD_CLASS_MEDIA, class)
                } else {
                    // the upgrade's mUnitClass
                    let class = *((a as usize + layout().stats_unit_class as usize) as *const usize);
                    (crate::units::uc_media::EE_UNITS_UC_DO_LOAD_CLASS_MEDIA, class as u64)
                };
                let class = class as usize as *mut c_void;
                crate::units::uc_create::game::ee_units_uc_call(
                    what,
                    class,
                    null(),
                    0,
                    0,
                    0,
                    std::ptr::null(),
                    std::ptr::null(),
                );
            }
            // complex unit `a`'s `mWaypoints.size()` and `GetNextWaypointPoint(b, c)` (its Rust list; player/tech round 12)
            pr::EE_UNITS_PLAYER_BODY_WAYPOINTS | pr::EE_UNITS_PLAYER_BODY_PATH_START => {
                let list = crate::units::uc_view::word(a, layout().complex_waypoints);
                let list = list as usize as *const crate::units::waypoints::EeUnitsWaypoints;
                return Some(if op == pr::EE_UNITS_PLAYER_BODY_WAYPOINTS {
                    crate::units::waypoints::ee_units_waypoints_len(list) as i64
                } else {
                    crate::units::waypoints::ee_units_waypoints_start(
                        list,
                        b as usize as *mut f32,
                        c as usize as *mut f32,
                    ) as c_long as i64
                });
            }
            pr::EE_UNITS_PLAYER_BODY_STATS_MEDIA_COUNT => {
                let at = a as usize + layout().stats_fields as usize;
                return Some(
                    (*(at as *const crate::world::stats_fields::EeUnitsUnitClassUpgradeFields)).mMediaCount as i64,
                );
            }
            #[cfg(not(test))]
            pr::EE_UNITS_PLAYER_BODY_REMOVE_FROM_TILE | pr::EE_UNITS_PLAYER_BODY_REMOVE_FROM_REGION => {
                let row = if op == pr::EE_UNITS_PLAYER_BODY_REMOVE_FROM_TILE {
                    crate::units::cls_dispatch::EE_UNITS_BODY_REMOVE_FROM_TILE
                } else {
                    crate::units::cls_dispatch::EE_UNITS_BODY_REMOVE_FROM_REGION
                };
                let class = *((a as usize + layout().unit_class as usize) as *const usize) as *mut c_void;
                crate::units::uck_dispatch::game::ee_units_uck_dispatch(
                    row,
                    class,
                    null(),
                    a,
                    0,
                    0,
                    std::ptr::null_mut(),
                );
            }
            #[cfg(not(test))]
            EE_UNITS_PLAYER_BODY_MAKE_SAVED_TOWNS | EE_UNITS_PLAYER_BODY_APPLY_SAVED_TOWNS => {
                let id = (*crate::world::player_fields::rts_of(p)).mPlayerID as u32;
                let apply = op == EE_UNITS_PLAYER_BODY_APPLY_SAVED_TOWNS;
                return Some(i64::from(crate::units::town_save::repair(p, id, apply)));
            }
            EE_UNITS_PLAYER_BODY_CIV_POINTS => {
                // `!mCivilization.GetNoPointsAdded() && mCivilization.GetAvailablePoints() != 0`
                let civ = &*crate::units::player_objects::civilization_of(p);
                return Some(i64::from(!civ.mNoPointsAdded && civ.mAvailablePoints != 0));
            }
            EE_UNITS_PLAYER_BODY_UNIT_REFERENCE => crate::units::cu_fwd_view::unit_reference(a),
            EE_UNITS_PLAYER_BODY_UNIT_DEREFERENCE => crate::units::cu_fwd_view::unit_dereference(a),
            EE_UNITS_PLAYER_BODY_DOPPELGANGERS => {
                let what = crate::units::dm_body::EE_UNITS_DM_DO_UNREGISTER_PLAYER;
                crate::units::dm_body::game::ee_units_dm_body(what, pv, 0, 0, 0);
            }
            EE_UNITS_PLAYER_BODY_CIV_REAPPLY => {
                g_gamecpp_civ_reapply(crate::units::player_objects::civilization_of(p).cast(), pv);
            }
            EE_UNITS_PLAYER_BODY_RTS_REPAIR => {
                g_rts_player_repair_pointers(pv, b as c_ulong, c as c_ulong);
            }
            EE_UNITS_PLAYER_BODY_ADD_TO_TOWN => {
                let refs = crate::units::player::refs_of(p)?;
                return Some(i64::from(crate::units::player_areas::ee_units_player_areas(&refs, 0, av)));
            }
            EE_UNITS_PLAYER_BODY_CIV_BLINK => return Some(g_screens_cb_set_blinking(true) as i64),
            EE_UNITS_PLAYER_BODY_REGISTER_HERDS => {
                pr::game::ee_units_player_rest(pv, pr::EE_UNITS_PLAYER_REST_REGISTER, 0, 1, 0);
            }
            EE_UNITS_PLAYER_BODY_REQUEUE => {
                let refs = crate::units::player::refs_of(p)?;
                crate::units::player::ee_units_player_improvement(&refs, 10, 0, 0, false, false, 0.0, null());
            }
            EE_UNITS_PLAYER_BODY_RECOUNT_HEROES => {
                let refs = crate::units::player::refs_of(p)?;
                crate::units::player_units::ee_units_player_units(&refs, 5, null(), false, false);
            }
            EE_UNITS_PLAYER_BODY_KEEP_MOBILE => crate::units::ag_host::ee_units_ag_keep_mobile(a),
            EE_UNITS_PLAYER_BODY_PLAN => crate::units::ag_host::ee_units_ag_plan(a),
            EE_UNITS_PLAYER_BODY_KILL => {
                unit_call(vc::EE_UNITS_VC_KILL, a, 0, 0);
            }
            pr::EE_UNITS_PLAYER_BODY_KILL_KILLED => {
                unit_call(vc::EE_UNITS_VC_KILL, a, i64::from(b != 0), 0);
            }
            EE_UNITS_PLAYER_BODY_KILL_UNIT => g_rts_player_kill_unit(pv, av, false),
            EE_UNITS_PLAYER_BODY_COMPLEX_SIGHT_OFF => {
                unit_call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, complex_of(a), 0, 0);
            }
            EE_UNITS_PLAYER_BODY_SET_SIGHT => (*complex(complex_of(a))).mSight = f32::from_bits(b as i32 as u32),
            EE_UNITS_PLAYER_BODY_SIGHT_ON => {
                unit_call(vc::EE_UNITS_VC_SIGHT_ON_HERE, a, 0, 0);
            }
            EE_UNITS_PLAYER_BODY_HAS_CAMOUFLAGE => {
                let id = crate::tech_consts::EECivPowerID::kCivPowerCamouflage as c_long;
                return Some(i64::from(g_screens_civm_has_power(p as usize, id)));
            }
            EE_UNITS_PLAYER_BODY_CLOAKABLE_OFF => pr::game::ee_units_cloak_chain(a, 0, false),
            EE_UNITS_PLAYER_BODY_CLOAKED_OFF => pr::game::ee_units_cloak_chain(a, 1, false),
            EE_UNITS_PLAYER_BODY_IS_HUMAN => {
                use crate::units::player_kind::{kind_of, EeUnitsPlayerKindTag};
                return Some(i64::from(kind_of(p) == EeUnitsPlayerKindTag::Human));
            }
            EE_UNITS_PLAYER_BODY_BUTTON_RELEASE => {
                g_gamecpp_db_button_release(av);
            }
            EE_UNITS_PLAYER_BODY_BUTTON_ACQUIRE => {
                g_gamecpp_db_button_acquire(av);
            }
            pr::EE_UNITS_PLAYER_BODY_RTS_CHECKSUM => g_rts_player_checksum(pv, av),
            pr::EE_UNITS_PLAYER_BODY_CLEAR_GOAL_QUEUE => {
                let what = crate::units::cu_misc::EE_UNITS_CU_DO_CLEAR_GOAL_QUEUE;
                crate::units::cu_body::game::ee_units_cu_body(what, av, b as c_ulong as i64, 0, 0);
            }
            pr::EE_UNITS_PLAYER_BODY_FINISH_LOAD => {
                unit_call(vc::EE_UNITS_VC_FINISH_LOAD, a, b as c_long as i64, c as c_long as i64);
            }
            pr::EE_UNITS_PLAYER_BODY_BUILD_QUEUE_SIZE => return Some((*complex(a)).mCitizenBuildQueue.mCount as i64),
            pr::EE_UNITS_PLAYER_BODY_GROUP_REMOVE => {
                crate::units::group_host::ee_units_group_do(a as usize as *mut _, 1, b as usize as *mut c_void)
            }
            pr::EE_UNITS_PLAYER_BODY_NEXT_WAYPOINT => {
                return Some(crate::units::waypoints::ee_units_waypoints_next(a) as c_long as i64)
            }
            EE_UNITS_PLAYER_BODY_NEAREST_TOWN => {
                let what = crate::units::cu_world::EE_UNITS_CU_DO_FIND_NEAREST_TOWN;
                return Some(crate::units::cu_body::game::ee_units_cu_body(what, av, 0, 0, 0));
            }
            pr::EE_UNITS_PLAYER_BODY_DROP_PATH => crate::units::waypoints::ee_units_waypoints_drop(a),
            pr::EE_UNITS_PLAYER_BODY_START_IDLE => {
                // (kActionIdle)
                crate::units::cu_body::game::ee_units_cu_body(
                    crate::units::cu_body::EE_UNITS_CU_DO_START_ACTION,
                    av,
                    5000,
                    0,
                    0,
                );
            }
            pr::EE_UNITS_PLAYER_BODY_ACTION_CHANGED => {
                let class = (*crate::units::rec::unit(a)).mUnitClass as *mut c_void;
                let what = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
                crate::units::uck_kinds::game::ee_units_uck_call(what, class, av, 0, 0, 0, 0.0);
            }
            crate::units::town_split::EE_UNITS_PLAYER_BODY_TOWN_READ_AREA => {
                let area = a;
                let data = if c == 0 { std::ptr::null() } else { b as usize as *const u8 };
                return Some(i64::from(crate::astar::cm_io::ee_astar_cm_read_area(area, data, c as usize)));
            }
            _ => return None,
        }
    }
    Some(0)
}

/// `gPhysics`.
fn physics() -> *mut c_void {
    // SAFETY: the registered address of the `gPhysics` pointer variable
    unsafe { crate::units::uc_view::word(layout().physics_pointer, 0) as usize as *mut c_void }
}

/// Unit `u`'s owner (`mPlayer`).
///
/// # Safety
/// `u` is a live unit.
unsafe fn owner_of(u: u64) -> u64 {
    // SAFETY: the caller's contract
    unsafe { (*crate::units::rec::rts(u)).mPlayer as usize as u64 }
}

/// The player host's operations whose C++ statement called a Rust body or wrote a record (player/tech round 10:
/// were `EEPlayerHost`'s cases, EEPlayer.cpp); None: not one of them.
///
/// # Safety
/// As [`player`].
unsafe fn player_calls(op: i32, p: u64, io: &mut crate::units::player::EeUnitsPlayerIo) -> Option<i64> {
    use crate::units::player::{EE_UNITS_PLAYER_ADD, EE_UNITS_PLAYER_METALLURGY, EE_UNITS_PLAYER_NODE_COST};
    use crate::units::player_split::*;
    use crate::units::player_split_more::*;
    use crate::units::player_units as pu;
    use crate::units::unit_calls as vc;
    let a = io.i;
    let (a0, a1) = (a[0] as u64, a[1]);
    let pv = p as usize as *mut c_void;
    let uv = a0 as usize as *mut c_void;
    // SAFETY (every arm): the caller's contract: the C++ host read `a[0]` as the same unit, class or player
    unsafe {
        match op {
            EE_UNITS_PLAYER_NODE_COST => {
                return Some(g_gamecpp_tech_obj_cost(uv, a1 as c_long, a[2] as c_long, 1.0) as i64)
            }
            EE_UNITS_PLAYER_METALLURGY | pu::EE_UNITS_PLAYER_CIV_POWER => {
                let id = if op == EE_UNITS_PLAYER_METALLURGY {
                    crate::tech_consts::EECivPowerID::kCivPowerMetallurgy as c_long
                } else {
                    a0 as c_long
                };
                return Some(i64::from(g_screens_civm_has_power(p as usize, id)));
            }
            EE_UNITS_PLAYER_ADD => {
                crate::units::player_kind::ee_units_player_add_resource(pv, a0 as c_long, a1 as c_long)
            }
            pu::EE_UNITS_PLAYER_RTS_ADD_UNIT => g_rts_player_add_unit(pv, uv, a1 != 0),
            pu::EE_UNITS_PLAYER_ACTIVATE => g_gamecpp_world_activate(uv),
            pu::EE_UNITS_PLAYER_UNIT_PLACED => crate::units::player_kind::ee_units_player_unit_placed(pv, uv),
            pu::EE_UNITS_PLAYER_LOG_LOST => g_game_log_unit_lost(p, a0),
            pu::EE_UNITS_PLAYER_OWNER_ADD_WONDER => {
                let refs = crate::units::player::refs_of(owner_of(a0))?;
                crate::units::player_units::ee_units_player_units(&refs, 7, uv, false, false);
            }
            crate::units::player_diplomacy::EE_UNITS_PLAYER_REFRESH_TERRAIN => {
                let current = {
                    let t = crate::world::WorldRead::begin();
                    crate::world::WorldView::global(&t)?.current_player().map_or(0, |c| c.handle())
                };
                let what = EE_UNITS_PLAYER_DO_REFRESH_TERRAIN;
                game::ee_units_player_body(current as usize as *mut c_void, what, 0, 0, 0, 0.0);
            }
            EE_UNITS_PLAYER_X_SHARER_ADD | EE_UNITS_PLAYER_X_SHARER_REMOVE => {
                let other = if a0 != 0 { a0 } else { p };
                let refs = crate::units::player::refs_of(other)?;
                let what = if op == EE_UNITS_PLAYER_X_SHARER_ADD { 1 } else { 2 };
                crate::units::player_diplomacy::ee_units_player_diplomacy(&refs, what, pv, 0, false);
            }
            // `gPhysics`'s: the unit's swap kind, a draw in a[0]..=a[1], a draw into f[0]
            pu::EE_UNITS_PLAYER_SWAP_KIND => return Some(g_physics_unit_swap_kind(physics(), uv) as i64),
            crate::units::player_areas::EE_UNITS_PLAYER_RANDOM => {
                return Some(g_rts_physics_random_range(physics(), a0 as c_long, a1 as c_long) as i64)
            }
            pu::EE_UNITS_PLAYER_GENERATE => io.f[0] = crate::units::uc_view::physics_generate(),
            EE_UNITS_PLAYER_X_EVENTS_SHOW | EE_UNITS_PLAYER_X_EVENTS_HIDE => {
                use crate::units::player_events::{player_call, EE_UNITS_EVENTS_HIDE_ALL, EE_UNITS_EVENTS_SHOW_ALL};
                let other = if a0 != 0 { a0 } else { p };
                let what = if op == EE_UNITS_PLAYER_X_EVENTS_SHOW {
                    EE_UNITS_EVENTS_SHOW_ALL
                } else {
                    EE_UNITS_EVENTS_HIDE_ALL
                };
                player_call(other, other, what, 0.0)?
            }
            EE_UNITS_PLAYER_X_COMPLEX_SIGHT_ON => {
                unit_call(vc::EE_UNITS_VC_SIGHT_ON_HERE, complex_of(a0), 0, 0);
            }
            EE_UNITS_PLAYER_X_COMPLEX_SIGHT_OFF => {
                unit_call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, complex_of(a0), 0, 0);
            }
            EE_UNITS_PLAYER_X_SIGHT_ON => {
                unit_call(vc::EE_UNITS_VC_SIGHT_ON_HERE, a0, 0, 0);
            }
            EE_UNITS_PLAYER_X_SIGHT_OFF => {
                unit_call(vc::EE_UNITS_VC_SIGHT_OFF_HERE, a0, 0, 0);
            }
            EE_UNITS_PLAYER_X_SET_FLIGHT_TIME => (*complex(a0)).mFlightTime = a1 as c_long,
            EE_UNITS_PLAYER_X_SET_POWER => (*complex(a0)).mPower = a1 as c_long,
            EE_UNITS_PLAYER_X_SET_HIT_POINTS => {
                let what = crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
                crate::units::eu_body::game::ee_units_eu_body(what, uv, a1 as c_long as i64, 0, 0);
            }
            EE_UNITS_PLAYER_X_FOREST_REMOVE => {
                crate::astar::cm_queries::ee_astar_cmq_remove_forest_tile(crate::astar::world_view::cm_ptr(), a0)
            }
            crate::units::player_areas::EE_UNITS_PLAYER_TOWN_UNIT => {
                return Some(i64::from(g_cp_town_is_town_unit(a0)))
            }
            EE_UNITS_PLAYER_X_CLASS_POPULATION => {
                let class = (a0 as usize + layout().unit_class_fields as usize)
                    as *const crate::world::unit_class_fields::EeUnitsUnitClassFields;
                return Some((*class).mWeight as i64);
            }
            EE_UNITS_PLAYER_X_PAY_IMPROVEMENT => {
                crate::units::player_kind::ee_units_player_pay_improvement(pv, uv, a1 as c_long)
            }
            EE_UNITS_PLAYER_X_PULSE_SIGHT => {
                let id = (*crate::units::rec::rts(a0)).mUnitID as c_long as i64 as u64;
                game::ee_units_player_body(pv, EE_UNITS_PLAYER_DO_PULSE_SIGHT, id, 1, 0, io.f[0]);
            }
            EE_UNITS_PLAYER_X_POINT_UNPATROL => {
                let what = crate::units::cu_world::EE_UNITS_CU_DO_SET_PATROL_GROUP;
                crate::units::cu_body::game::ee_units_cu_body(what, uv, 0, 0, 0);
            }
            EE_UNITS_PLAYER_X_POINT_KILL => {
                unit_call(vc::EE_UNITS_VC_KILL, a0, 1, 0);
            }
            EE_UNITS_PLAYER_X_POINT_KILL_UNIT => {
                g_rts_player_kill_unit(owner_of(a0) as usize as *mut c_void, uv, false)
            }
            EE_UNITS_PLAYER_X_FIND_AREA_TILE => {
                // the unit chain's tile (x low, y high) as the host's point (x high, y low)
                let t = unit_call(vc::EE_UNITS_VC_FIND_AREA_TILE, a0, 1, 1) as u64;
                return Some(t.rotate_left(32) as i64);
            }
            // player/tech round 11: the statistics' Lower (2) and Reset (1: raised) through their gate
            #[cfg(not(test))]
            crate::units::player::EE_UNITS_PLAYER_STATS_LOWER
            | EE_UNITS_PLAYER_X_STATS_LOWER
            | pu::EE_UNITS_PLAYER_STATS_RESET => {
                let what = if op == pu::EE_UNITS_PLAYER_STATS_RESET { 1 } else { 2 };
                crate::units::player_stats::player_record(p, what, a0 as i64, a1);
            }
            EE_UNITS_PLAYER_X_LAST_FLOOR_X | EE_UNITS_PLAYER_X_LAST_FLOOR_Y => {
                let at = (*complex(a0)).mLastMapPosition;
                let v = if op == EE_UNITS_PLAYER_X_LAST_FLOOR_X { at.x } else { at.y };
                return Some(ee_base::math::um::floor(v) as c_long as i64);
            }
            _ => return None,
        }
    }
    Some(0)
}

/// The body operations on player `p`'s tech tree (`mTechnologies`): made, copied from gTechTree and freed by ee_game's
/// bodies (ee_sim tech tree_objects.rs `TreeBodies`), its nodes' flags, its player, its walks and its save to and
/// load from a memory file `a` in the current saved game version.
///
/// # Safety
/// As [`body`]; the player's tree is live (but for TECH_NEW).
unsafe fn body_tech(op: i32, p: u64, a: u64, b: i64, c: i64) -> Option<i64> {
    use crate::tech::nodes::EeTechTreeOp;
    use crate::tech::tree_objects as to;
    let tb = to::tree_bodies()?;
    let slot = std::ptr::addr_of_mut!((*objects(p)).mTechnologies).cast::<u64>();
    // SAFETY (every block): the caller's contract
    unsafe {
        let tree = *slot as usize;
        let node = |id: i64| to::tree_get(tree as *mut _, id as c_long) as usize;
        match op {
            EE_UNITS_PLAYER_BODY_TECH_NEW => *slot = (tb.new)() as u64,
            EE_UNITS_PLAYER_BODY_TECH_COPY => (tb.copy_global)(tree),
            EE_UNITS_PLAYER_BODY_TECH_DELETE => (tb.delete)(tree),
            EE_UNITS_PLAYER_BODY_TECH_OBSOLETE => return Some(i64::from(to::is_obsolete(node(b)))),
            EE_UNITS_PLAYER_BODY_TECH_ALLOW => (*to::node(node(b))).mIsAllowed = c != 0,
            EE_UNITS_PLAYER_BODY_TECH_SET_INDEX => {
                (*(tree as *mut crate::tech::nodes::EeTechTreeFields)).mPlayerIndex = b as c_long
            }
            EE_UNITS_PLAYER_BODY_TECH_SET_PLAYER => set_tree_player(p, true)?,
            EE_UNITS_PLAYER_BODY_TECH_RESET_RANGE => {
                to::walk_tree(tree, EeTechTreeOp::ResetEpochRange, b as i32, c as i32, 0);
            }
            EE_UNITS_PLAYER_BODY_TECH_APPLY_SAVED => {
                to::walk_tree(tree, EeTechTreeOp::ApplySavedState, 1, i32::from(b != 0), 0);
            }
            _ => {
                // TECH_SAVE, TECH_LOAD: the memory file (an FSFile) in the current version
                let load = op == EE_UNITS_PLAYER_BODY_TECH_LOAD;
                let (major, minor) = (tb.save_version)();
                let r = (tb.file)(tree, a as usize, load, major, minor);
                return Some(if load { r as i64 } else { 0 });
            }
        }
    }
    Some(0)
}

/// `UWideString::operator=(const char*)` on a live C++ string (lle/UWideString.h: one pointer to its Rust record).
unsafe extern "C" fn assign_wide(target: *mut c_void, text: *const std::ffi::c_char) {
    // SAFETY: the caller's live string, a C string
    unsafe { ee_base::ustring::ee_uwstring_assign_text(*(target as *const *mut ee_base::ustring::EeUWideString), text) }
}

/// The answer of player host operation `op` (`EEPlayerHost`'s) of player `p` that is a call of another of the
/// player's Rust bodies, or a read of a unit or a unit class (None: the C++ does it).
///
/// # Safety
/// As [`body`]; `io` the operation's operands.
#[cfg_attr(test, allow(unused_variables))]
pub unsafe fn player(
    op: i32,
    p: u64,
    io: &mut crate::units::player::EeUnitsPlayerIo,
    host: (crate::units::player::EeUnitsPlayerFn, *const crate::units::player_stats::EeUnitsPlayerStats),
) -> Option<i64> {
    use crate::units::player_diplomacy::EE_UNITS_PLAYER_RESET_WONDER_TIMERS;
    use crate::units::player_rest::{
        game::ee_units_player_rest, EE_UNITS_PLAYER_REST_CLEAR_FOOTPRINT, EE_UNITS_PLAYER_REST_RESET_WONDER_TIMERS,
    };
    use crate::units::player_split::*;
    use crate::units::player_split_more::*;
    use crate::units::player_units::{EE_UNITS_PLAYER_CLEAR_FOOTPRINT, EE_UNITS_PLAYER_NEXT_COMPLEX};
    use crate::world::{ClassView, UnitView, WorldRead, WorldView};
    crate::world::layout::get()?;
    let a0 = io.i[0];
    let pv = p as *mut c_void;
    // SAFETY (every block below): the caller's contract; the C++ host read `a[0]` as the same unit, class or player
    unsafe {
        match op {
            // player/tech round 10 (fork C): the C++ host's statements that called a Rust body, one each
            _ if let Some(r) = player_calls(op, p, io) => return Some(r),
            EE_UNITS_PLAYER_NEXT_COMPLEX => {
                return Some(game::ee_units_player_body(pv, EE_UNITS_PLAYER_DO_NEXT_COMPLEX, a0 as u64, 0, 0, 0.0))
            }
            // `gResource->GetString(a[0], *(UWideString*)a[1])` (player/tech round 12: was EEPlayer.cpp's case)
            EE_UNITS_PLAYER_X_STRING => {
                ee_base::util::strings::ee_util_resource_string_get(
                    a0 as u16,
                    assign_wide,
                    io.i[1] as usize as *mut c_void,
                );
                return Some(0);
            }
            EE_UNITS_PLAYER_X_CAMOUFLAGE_ON | EE_UNITS_PLAYER_X_CAMOUFLAGE_OFF => {
                let on = i64::from(op == EE_UNITS_PLAYER_X_CAMOUFLAGE_ON);
                game::ee_units_player_body(pv, EE_UNITS_PLAYER_DO_CAMOUFLAGE, 0, on, 0, 0.0);
                return Some(0);
            }
            EE_UNITS_PLAYER_RESET_WONDER_TIMERS => {
                let other = if a0 != 0 { a0 as u64 } else { p };
                ee_units_player_rest(pv, EE_UNITS_PLAYER_REST_RESET_WONDER_TIMERS, other, 0, 0);
                return Some(0);
            }
            crate::units::player_diplomacy::EE_UNITS_PLAYER_UNVIEW => {
                unview(pv);
                return Some(0);
            }
            crate::units::player_diplomacy::EE_UNITS_PLAYER_STORE_TABLE => {
                crate::units::us_fill::game::ee_units_store_player_table(p);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_CLOAKED_CLEAR => {
                (*complex(a0 as u64)).mCloaked = 0;
                return Some(0);
            }
            crate::units::player_units::EE_UNITS_PLAYER_NODE_IS_AVAILABLE => {
                return Some(i64::from((*node(a0 as u64)).mIsAvailable))
            }
            EE_UNITS_PLAYER_X_NODE_ALLOW => {
                (*node(a0 as u64)).mIsAllowed = io.i[1] != 0;
                return Some(0);
            }
            EE_UNITS_PLAYER_X_RESOURCE_CLEAR => {
                (*((a0 as usize + crate::world::heads::UNIT_FIELDS)
                    as *mut crate::world::unit_fields::EeUnitsUnitFields))
                    .mResourceAmount = 0;
                return Some(0);
            }
            EE_UNITS_PLAYER_X_CLOAKED_NOW => {
                let t = WorldRead::begin();
                (*complex(a0 as u64)).mCloaked = WorldView::global(&t)?.game_time() as _;
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TABLE_STEP | EE_UNITS_PLAYER_X_TABLE_COST_FACTOR | EE_UNITS_PLAYER_X_TABLE_MAX_LEVEL => {
                let table = &*(a0 as usize as *const ee_data::tables::EeDataUpgradeFields);
                return Some(match op {
                    EE_UNITS_PLAYER_X_TABLE_MAX_LEVEL => table.mMaxLevel as i64,
                    _ => {
                        let f = table.mFactors[io.i[1] as usize];
                        io.f[0] = if op == EE_UNITS_PLAYER_X_TABLE_STEP { f.mOffset } else { f.mScale };
                        0
                    }
                });
            }
            // was EEPlayer::SuggestRecomputeAllAreaEffects
            crate::units::player_units::EE_UNITS_PLAYER_RECOMPUTE_AREAS => {
                crate::units::uu_body::game::ee_units_ub_body(
                    crate::units::uu_body::EE_UNITS_UB_DO_RECOMPUTE_AREA_EFFECTS,
                    p,
                    0,
                    0,
                    0,
                    0,
                );
                return Some(0);
            }
            EE_UNITS_PLAYER_CLEAR_FOOTPRINT => {
                ee_units_player_rest(pv, EE_UNITS_PLAYER_REST_CLEAR_FOOTPRINT, a0 as u64, 0, 0);
                return Some(0);
            }
            // the virtuals EEComputerPlayer overrides, dispatched here on the player's `mComputerPlayer`
            // (ee/EEComputerPlayer.h): ScaleCost, TakeResource; GetExtraPopulation is 1 and WonderStarted empty for
            // every player
            // EEPlayer's virtuals that EEComputerPlayer overrides, dispatched on `mComputerPlayer` (player_econ.rs)
            #[cfg(not(test))]
            crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT
            | crate::units::player::EE_UNITS_PLAYER_HERO_COUNT
            | crate::units::player::EE_UNITS_PLAYER_CAN_AFFORD => {
                let refs = crate::units::player::EeUnitsPlayerRefs {
                    player: pv,
                    host: host.0,
                    saved: saved(p),
                    fields: fields(p),
                    stats: host.1,
                };
                let (object, a, b) = match op {
                    crate::units::player::EE_UNITS_PLAYER_POPULATION_LIMIT => (0, 0, 0),
                    crate::units::player::EE_UNITS_PLAYER_HERO_COUNT => {
                        (0, i64::from(a0 != 0), i64::from(io.i[1] != 0))
                    }
                    _ => (a0, io.i[1] as c_long as i64, io.i[2] as c_long as i64),
                };
                return Some(crate::units::player_econ::ee_units_player_virtual(
                    &refs,
                    op,
                    object as usize as *mut c_void,
                    a,
                    b,
                    false,
                ));
            }
            crate::units::player::EE_UNITS_PLAYER_SCALE_COST => {
                return Some(if !(*objects(p)).mComputerPlayer.is_null() {
                    crate::cp::ffi::ee_cp_scale_cost(crate::cp::fields::fields_of(p as u64) as *const _, a0 as c_long)
                        as i64
                } else {
                    a0
                });
            }
            crate::units::player::EE_UNITS_PLAYER_TAKE => {
                if !(*objects(p)).mComputerPlayer.is_null() {
                    crate::cp::player_game::ee_cp_pl_take_resource(p, a0 as c_long, io.i[1] as c_long);
                } else {
                    (*saved(p)).mResourceCaps[a0 as usize] -= io.i[1] as c_long;
                }
                return Some(0);
            }
            crate::units::player::EE_UNITS_PLAYER_EXTRA_POPULATION => return Some(1),
            // a complex unit's mHolder
            crate::units::player_areas::EE_UNITS_PLAYER_HOLDER => {
                let t = WorldRead::begin();
                return Some(UnitView::of(&t, a0 as u64)?.holder_handle() as i64);
            }
            EE_UNITS_PLAYER_X_WONDER_STARTED => return Some(0),
            // the dead unit's statistic (player_rest.rs)
            #[cfg(not(test))]
            crate::units::player_units::EE_UNITS_PLAYER_DEAD_STATISTIC => {
                return Some(crate::units::player_rest::game::ee_units_dead_unit_statistic(a0 as u64) as i64)
            }
            // set a[0] holds type a[1]; the healed units' set (a[1]: set a[0], else none)
            crate::units::player_units::EE_UNITS_PLAYER_SET_CONTAINS => {
                let set = crate::app::unit_sets::ee_unit_sets_get(a0 as c_ulong as usize);
                return Some(i64::from(
                    !set.is_null() && crate::app::unit_sets::ee_unit_set_contains(set, io.i[1] as c_ulong as u32),
                ));
            }
            crate::units::player_units::EE_UNITS_PLAYER_HEALED_SET => {
                let set = if io.i[1] != 0 {
                    crate::app::unit_sets::ee_unit_sets_get(a0 as c_ulong as usize)
                } else {
                    std::ptr::null()
                };
                (*objects(p)).mHealedUnitSet = set as usize as *mut _;
                return Some(0);
            }
            // the unit added to or removed from its town or herd (player_areas.rs)
            #[cfg(not(test))]
            crate::units::player_units::EE_UNITS_PLAYER_ADD_TO_TOWN
            | crate::units::player_units::EE_UNITS_PLAYER_ADD_TO_HERD
            | crate::units::player_units::EE_UNITS_PLAYER_REMOVE_FROM_TOWN
            | crate::units::player_units::EE_UNITS_PLAYER_REMOVE_FROM_HERD => {
                use crate::units::player_units as pu;
                let refs = crate::units::player::EeUnitsPlayerRefs {
                    player: pv,
                    host: host.0,
                    saved: saved(p),
                    fields: fields(p),
                    stats: host.1,
                };
                let what = match op {
                    pu::EE_UNITS_PLAYER_ADD_TO_TOWN => 0,
                    pu::EE_UNITS_PLAYER_ADD_TO_HERD => 1,
                    pu::EE_UNITS_PLAYER_REMOVE_FROM_TOWN => 2,
                    _ => 3,
                };
                let r = crate::units::player_areas::ee_units_player_areas(&refs, what, a0 as usize as *mut c_void);
                return Some(if what < 2 { i64::from(r) } else { 0 });
            }
            // the towns' and herds' bodies (ee_cp town_game.rs, herd_game.rs; EETown.h, EEHerd.h): a[0] 0 a town, 1 a
            // herd (the list), the area, the unit
            crate::units::player_areas::EE_UNITS_PLAYER_AREA_CAN_TAKE
            | crate::units::player_areas::EE_UNITS_PLAYER_AREA_ADD => {
                let (area, unit) = (io.i[1] as u64, io.i[2] as u64);
                let add = op == crate::units::player_areas::EE_UNITS_PLAYER_AREA_ADD;
                let h = area as usize as *mut c_void;
                return Some(i64::from(match (a0 == 0, add) {
                    (true, false) => {
                        let (t, ar, f) = town_parts(area);
                        crate::cp::town_game::ee_cp_town_can_take(t, ar, f, unit)
                    }
                    (true, true) => {
                        let (t, ar, f) = town_parts(area);
                        crate::cp::town_game::ee_cp_town_add_unit(t, ar, f, unit)
                    }
                    (false, false) => crate::cp::herd_game::ee_cp_herd_can_take(h, herd(area), unit, true),
                    (false, true) => crate::cp::herd_game::ee_cp_herd_add_unit(h, herd(area), unit),
                }));
            }
            crate::units::player_areas::EE_UNITS_PLAYER_HERD_HAS => {
                let h = a0 as u64;
                return Some(i64::from(crate::cp::herd_game::ee_cp_herd_has_unit(
                    h as usize as *mut c_void,
                    herd(h),
                    io.i[1] as u64,
                )));
            }
            EE_UNITS_PLAYER_X_TOWN_SERIAL
            | EE_UNITS_PLAYER_X_TOWN_ADD_AREA
            | EE_UNITS_PLAYER_X_TOWN_REMOVE_AREA
            | EE_UNITS_PLAYER_X_HERD_SERIAL
            | EE_UNITS_PLAYER_X_HERD_ADD_AREA
            | EE_UNITS_PLAYER_X_HERD_REMOVE_AREA => {
                let what = match op {
                    EE_UNITS_PLAYER_X_TOWN_SERIAL | EE_UNITS_PLAYER_X_HERD_SERIAL => 0,
                    EE_UNITS_PLAYER_X_TOWN_ADD_AREA | EE_UNITS_PLAYER_X_HERD_ADD_AREA => 1,
                    _ => 2,
                };
                area_op(a0 as u64, what);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_REMOVE_UNIT => {
                let (t, ar, f) = town_parts(a0 as u64);
                crate::cp::town_game::ee_cp_town_remove_unit(t, ar, f, io.i[1] as u64);
                return Some(0);
            }
            // a new herd of the unit's animal (the world's next herd id), a herd deleted, an area's tile count (a[0] 0 a
            // town), whether a unit is a placed animal (player/tech round 11: the herd is a Rust object)
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_HERD_NEW => {
                let animal = (*crate::units::rec::class(a0 as u64)).mAnimalID;
                let l = layout();
                let w = (l.world_address as usize + l.world_fields as usize) as *mut crate::records::EeWorldFields;
                (*w).mHerdIDCounter = (*w).mHerdIDCounter.wrapping_add(1);
                return Some(crate::cp::herd_game::new_herd(pv as u64, animal, (*w).mHerdIDCounter) as i64);
            }
            // unit a[0]'s goal if it is a patrol (EEPatrolGoalCast), goal a[0]'s patrol group, and its set to group a[1]
            // (the goals are Rust objects: goal_obj.rs)
            crate::units::player_split_more::EE_UNITS_PLAYER_X_PATROL_GOAL => {
                let goal = (*complex(a0 as u64)).mGoalState as usize;
                let patrol = goal != 0 && crate::units::goal_obj::goal_kind_at(goal) == 9; // kGoalPatrol
                return Some(if patrol { goal as i64 } else { 0 });
            }
            crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_PATROL_GROUP
            | crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_SET_PATROL => {
                use crate::units::rust_goal::{EE_UNITS_GOAL_PATROL_GROUP, EE_UNITS_GOAL_PATROL_SET_GROUP};
                let set = op == crate::units::player_split_more::EE_UNITS_PLAYER_X_GOAL_SET_PATROL;
                let what = if set { EE_UNITS_GOAL_PATROL_SET_GROUP } else { EE_UNITS_GOAL_PATROL_GROUP };
                let goal = a0 as usize as *const _;
                let r = crate::units::goal_obj::ee_units_goal_call(what, goal, io.i[1] as u64, 0, std::ptr::null_mut());
                return Some(if set { 0 } else { r });
            }
            // a new town (the world's next town id), a town deleted, whether town a[0] holds tile (a[1], a[2]): its
            // hull, then its tiles (player/tech round 12: the town is a Rust object)
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_TOWN_NEW => {
                let l = layout();
                let w = (l.world_address as usize + l.world_fields as usize) as *mut crate::records::EeWorldFields;
                (*w).mTownIDCounter = (*w).mTownIDCounter.wrapping_add(1);
                return Some(crate::cp::town_game::new_town(pv as u64, (*w).mTownIDCounter) as i64);
            }
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_TOWN_DELETE => {
                crate::cp::town_game::delete_town(a0 as u64);
                return Some(0);
            }
            crate::units::player_areas::EE_UNITS_PLAYER_TOWN_CONTAINS => {
                let (x, y) = (io.i[1] as i32, io.i[2] as i32);
                let area = a0 as usize as *const crate::astar::area::EeAStarAreaRecord;
                let point = crate::astar::hull::EeHullPoint::new(x as _, y as _);
                return Some(i64::from(
                    crate::astar::area_ops::ee_astar_area_hull_contains(area, point)
                        && ee_base::sparse::ee_sparse_contains(area_tiles(a0 as u64), x, y),
                ));
            }
            #[cfg(not(test))]
            crate::units::player_split_more::EE_UNITS_PLAYER_X_HERD_DELETE => {
                crate::cp::herd_game::delete_herd(a0 as u64);
                return Some(0);
            }
            #[cfg(not(test))]
            crate::units::player_areas::EE_UNITS_PLAYER_AREA_TILES => {
                let area = io.i[1] as usize;
                let tiles = (*(area as *const crate::astar::objects::EeAStarAreaObj)).tiles;
                return Some(ee_base::sparse::ee_sparse_size(tiles) as c_long as i64);
            }
            #[cfg(not(test))]
            crate::units::player_areas::EE_UNITS_PLAYER_HERD_ANIMAL => {
                return Some(i64::from(crate::cp::herd_world::ee_cp_is_animal_on_map(a0 as u64)));
            }
            EE_UNITS_PLAYER_X_HERD_REMOVE_UNIT => {
                let h = a0 as u64;
                crate::cp::herd_game::ee_cp_herd_remove_unit(h as usize as *mut c_void, herd(h), io.i[1] as u64);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_MERGE => {
                let (t, ar, f) = town_parts(a0 as u64);
                let other = io.i[1] as u64;
                crate::cp::town_game::ee_cp_town_merge(t, ar, f, other, town(other));
                return Some(0);
            }
            EE_UNITS_PLAYER_X_TOWN_REFRESH_PATROL => {
                let (t, ar, f) = town_parts(a0 as u64);
                crate::cp::town_game::ee_cp_town_refresh_patrol_group(t, ar, f);
                return Some(0);
            }
            // a town's patrol group; the world table's rows
            EE_UNITS_PLAYER_X_TOWN_PATROL_OF => return Some((*town(a0 as u64)).mPatrolGroup as usize as i64),
            EE_UNITS_PLAYER_X_POINTS_MAX => return Some(world_long(W::kWorldUnitImprovementPointsMax as i64)),
            EE_UNITS_PLAYER_X_WONDER_HIT_POINT_BONUS => {
                io.f[0] = world_float(W::kWorldWonderHitPointBonus as i64);
                return Some(0);
            }
            EE_UNITS_PLAYER_X_IMPROVEMENT_TIME1 | EE_UNITS_PLAYER_X_IMPROVEMENT_TIME2 => {
                // `(long)` of GetLongValue(2)(EEWorldImprovementTime(a[0]))
                let row = W::kWorldImprovementTimeAreaEffect as i64 + a0 as c_long as i64;
                let v = if op == EE_UNITS_PLAYER_X_IMPROVEMENT_TIME1 {
                    world_long(row) as c_ulong
                } else {
                    world_long2(row)
                };
                return Some(v as c_long as i64);
            }
            _ => {}
        }
    }
    if let Some(v) = unsafe { tech(op, p, io) } {
        return Some(v);
    }
    // SAFETY: as above
    let t = unsafe { WorldRead::begin() };
    let unit = || unsafe { UnitView::of(&t, a0 as u64) };
    let class = || unsafe { ClassView::of(&t, a0 as u64) };
    let stats = || unsafe { crate::world::StatsView::of(&t, a0 as u64) };
    Some(match op {
        EE_UNITS_PLAYER_X_FIRST_UNIT => {
            let other = if a0 != 0 { a0 as u64 } else { p };
            // SAFETY: a live player (the C++ host's `theOther`)
            unsafe { crate::world::PlayerView::of(&t, other) }?.first_unit().map_or(0, |u| u.handle() as i64)
        }
        EE_UNITS_PLAYER_X_NEXT_UNIT => unit()?.next().map_or(0, |u| u.handle() as i64),
        EE_UNITS_PLAYER_X_IS_SELF => {
            i64::from(WorldView::global(&t)?.player(a0 as usize).is_some_and(|o| o.handle() == p))
        }
        EE_UNITS_PLAYER_X_TILE_X => unit()?.tile_xy().0,
        EE_UNITS_PLAYER_X_TILE_Y => unit()?.tile_xy().1,
        EE_UNITS_PLAYER_X_RESOURCE => unit()?.resource_amount(),
        EE_UNITS_PLAYER_X_LAND_BUILDING => i64::from(unit()?.class()?.land_building()),
        EE_UNITS_PLAYER_X_UPGRADE_UNIT_TYPE => stats()?.class()?.unit_type() as i64,
        EE_UNITS_PLAYER_X_UP_MAX_HIT_POINTS => stats()?.max_hit_points(),
        EE_UNITS_PLAYER_X_UP_FLIGHT_TIME => {
            let v: c_long = crate::world_field!(stats()?.fields(), mFlightTime);
            v as i64
        }
        EE_UNITS_PLAYER_X_UP_POWER => {
            let v: c_long = crate::world_field!(stats()?.fields(), mPower);
            v as i64
        }
        EE_UNITS_PLAYER_X_COMPLEX => unit()?.complex_unit_handle() as i64,
        EE_UNITS_PLAYER_X_CLASS_COUNT => ClassView::count(&t) as i64,
        EE_UNITS_PLAYER_X_CLASS_AT => ClassView::by_index(&t, a0 as usize).map_or(0, |c| c.handle() as i64),
        EE_UNITS_PLAYER_X_CLASS_TECH => class()?.technology(),
        EE_UNITS_PLAYER_X_CLASS_TYPE => class()?.unit_type() as i64,
        EE_UNITS_PLAYER_X_CLASS_AI_KIND => class()?.ai_kind() as i64,
        EE_UNITS_PLAYER_X_CLASS_WEIGHT => {
            let v: c_long = crate::world_field!(class()?.fields(), mWeight);
            v as i64
        }
        EE_UNITS_PLAYER_X_CLASS_FLIGHT_TIME => {
            let v: c_long = crate::world_field!(class()?.fields(), mFlightTime);
            v as i64
        }
        // player/tech round 12: were the C++ host's (`ee_plcpp_host`) statements over Rust bodies
        EE_UNITS_PLAYER_X_CLASS_IMPROVEMENTS => {
            crate::world_field!(crate::units::uc_view::links(&class()?), mImprovements) as usize as i64
        }
        EE_UNITS_PLAYER_X_UP_CAN_UPGRADE => {
            let fields = stats()?.class()?.handle() as usize + layout().unit_class_fields as usize;
            let class = fields as *const crate::world::unit_class_fields::EeUnitsUnitClassFields;
            // SAFETY: the upgrade's live class
            i64::from(unsafe {
                crate::units::improve::ee_units_improve_can_upgrade_class(class, io.i[1] as c_long as i32)
            })
        }
        EE_UNITS_PLAYER_X_UP_COST => crate::units::improve::ee_units_improve_cost(io.i[1] as c_long as i32) as i64,
        crate::units::player_units::EE_UNITS_PLAYER_PRODUCE => {
            let u = unit()?;
            let class = u.class()?.handle() as usize as *mut c_void;
            let made = ClassView::by_index(&t, io.i[1] as usize).map_or(0, |c| c.handle()) as usize as *mut c_void;
            let complex = u.complex_unit_handle() as usize as *mut c_void;
            // SAFETY: the unit's live class and complex unit, a live class of the table
            i64::from(unsafe { crate::units::uc_produce::game::ee_units_uc_produce(class, complex, made, false) })
        }
        _ => return None,
    })
}

/// The player host's tech tree operations (player/tech lane, round 3): the tree, its nodes and their walks are Rust's
/// (ee_sim tech tree_objects.rs) behind the player's `mTechnologies`.
///
/// # Safety
/// As [`player`].
unsafe fn tech(op: i32, p: u64, io: &mut crate::units::player::EeUnitsPlayerIo) -> Option<i64> {
    use crate::tech::nodes::{EeTechNodeOp, EeTechTreeOp};
    use crate::tech::tree_objects as to;
    use crate::units::player::{EE_UNITS_PLAYER_NODE, EE_UNITS_PLAYER_NODE_AVAILABLE, EE_UNITS_PLAYER_NODE_UNIT_CLASS};
    use crate::units::player_split::EE_UNITS_PLAYER_X_NODE;
    use crate::units::player_units::{
        EE_UNITS_PLAYER_CITIZEN_CONTAINS, EE_UNITS_PLAYER_RESEARCH, EE_UNITS_PLAYER_SET_NODE_AVAILABLE,
        EE_UNITS_PLAYER_TECH_OBSOLETE, EE_UNITS_PLAYER_UNIT_NODE,
    };
    crate::world::layout::get()?;
    let a = io.i;
    // SAFETY (every block): the caller's contract; the player's tree is live (the C++ host dereferenced it)
    unsafe {
        let tree = (*objects(p)).mTechnologies as usize;
        let get = |id: i64| to::tree_get(tree as *mut _, id as c_long) as usize;
        Some(match op {
            EE_UNITS_PLAYER_NODE | EE_UNITS_PLAYER_X_NODE => get(a[0]) as i64,
            EE_UNITS_PLAYER_NODE_AVAILABLE => {
                to::walk_node(a[0] as usize, EeTechNodeOp::IsAvailable, 0, false, 0) as i64
            }
            EE_UNITS_PLAYER_NODE_UNIT_CLASS => to::unit_class(a[0] as usize, a[1] as usize) as i64,
            EE_UNITS_PLAYER_SET_NODE_AVAILABLE => {
                to::walk_tree(tree, EeTechTreeOp::SetNodeAvailable, a[0] as i32, i32::from(a[1] != 0), 0);
                0
            }
            EE_UNITS_PLAYER_RESEARCH => {
                to::walk_tree(tree, EeTechTreeOp::Research, a[0] as i32, 0, 0);
                0
            }
            EE_UNITS_PLAYER_CITIZEN_CONTAINS => {
                let d = (*to::node(get(crate::tech_tree_ids::EETechTreeTechID::kTechCitizen as i64))).mData;
                i64::from(crate::tech::nodes::ee_tech_node_classes_contains(d, a[0] as c_long))
            }
            EE_UNITS_PLAYER_TECH_OBSOLETE => {
                let n = get(a[0]);
                i64::from(n != 0 && to::is_obsolete(n))
            }
            EE_UNITS_PLAYER_UNIT_NODE => {
                let t = crate::world::WorldRead::begin();
                let u = crate::world::UnitView::of(&t, a[0] as u64)?;
                let owner = (*objects(u.player()?.handle())).mTechnologies as usize;
                to::tree_get(owner as *mut _, u.class()?.technology() as c_long) as i64
            }
            _ => return None,
        })
    }
}

/// The answer of tick operation `op` (`EEPlayerTickOperation`'s) of player `p` that is a call of another Rust body
/// or a read of the player's units or tech tree (None: the C++ does it).
///
/// # Safety
/// As [`body`]; `io` the operation's operands (`io.i` a unit of the player, 0 for none).
pub unsafe fn tick(
    op: i32,
    p: u64,
    index: u32,
    io: &mut crate::units::player_save::EeUnitsPlayerSaveIo,
) -> Option<i32> {
    use crate::units::player_rest::{game::ee_units_player_rest, EE_UNITS_PLAYER_REST_UPDATE_AIR_TRAFFIC};
    use crate::units::player_tick::*;
    use crate::world::{PlayerView, UnitView, WorldRead};
    crate::world::layout::get()?;
    let pv = p as *mut c_void;
    // SAFETY (every block): the caller's contract
    unsafe {
        match op {
            EE_UNITS_PLAYER_TICK_X_VALIDATE_GROUPS => crate::units::group_host::ee_units_groups_player(pv, 4),
            EE_UNITS_PLAYER_TICK_X_EVENTS => {
                // `mEvents.TickEvents(gPhysics->mTickTime)`
                let elapsed = {
                    let t = WorldRead::begin();
                    (*crate::world::WorldView::global(&t)?.physics()?.ptr()).mTickTime
                };
                let what = crate::units::player_events::EE_UNITS_EVENTS_TICK;
                crate::units::player_events::player_call(p, p, what, elapsed)?
            }
            // the queued improvements' apply and advance, a unit's hit points, whether the viewed units are only the
            // player's (were EEPlayerTickOperation's cases, player/tech round 10)
            EE_UNITS_PLAYER_TICK_QUEUED_APPLY | EE_UNITS_PLAYER_TICK_QUEUED_ADVANCE => {
                use crate::units::player_econ::{
                    game::ee_units_player_econ, EE_UNITS_ECON_ADVANCE_IMPROVEMENT, EE_UNITS_ECON_APPLY_IMPROVEMENT,
                };
                let refs = crate::units::player::refs_of(p)?;
                let null = std::ptr::null_mut();
                return Some(if op == EE_UNITS_PLAYER_TICK_QUEUED_APPLY {
                    let (a, b) = (io.i as c_long as i64, index as c_long as i64);
                    ee_units_player_econ(&refs, EE_UNITS_ECON_APPLY_IMPROVEMENT, null, a, b, 0, 0, 0, 0.0, null);
                    0
                } else {
                    let a = io.i as c_ulong as i32 as i64;
                    i32::from(
                        ee_units_player_econ(&refs, EE_UNITS_ECON_ADVANCE_IMPROVEMENT, null, a, 0, 0, 0, 0, 0.0, null)
                            != 0,
                    )
                });
            }
            EE_UNITS_PLAYER_TICK_UNIT_SET_HIT_POINTS => {
                let what = crate::units::eu_body::EE_UNITS_EU_DO_SET_HIT_POINTS;
                let unit = io.i as usize as *mut c_void;
                crate::units::eu_body::game::ee_units_eu_body(what, unit, index as i32 as c_long as i64, 0, 0);
            }
            EE_UNITS_PLAYER_TICK_X_VIEWED_ALONE | EE_UNITS_PLAYER_TICK_X_SELECTED_VIEWED_ALONE => {
                let o = objects(p);
                let unit = if op == EE_UNITS_PLAYER_TICK_X_VIEWED_ALONE {
                    (*o).mViewedUnit as usize as u64
                } else {
                    (*o).mSelectedViewedUnit as usize as u64
                };
                return Some(i32::from(unit != 0 && crate::units::cu_fwd_view::reference_count(unit) == 1));
            }
            EE_UNITS_PLAYER_TICK_X_UNVIEW => unview(pv),
            EE_UNITS_PLAYER_TICK_X_SELECTED_UNVIEW => {
                game::ee_units_player_body(pv, EE_UNITS_PLAYER_DO_SET_SELECTED_VIEWED, 0, 0, 0, 0.0);
            }
            EE_UNITS_PLAYER_TICK_X_AIR => {
                ee_units_player_rest(pv, EE_UNITS_PLAYER_REST_UPDATE_AIR_TRAFFIC, 0, 0, 0);
            }
            // herd `index`'s due time and activity, its update, its state
            EE_UNITS_PLAYER_TICK_HERD_DUE | EE_UNITS_PLAYER_TICK_HERD_UPDATE | EE_UNITS_PLAYER_TICK_HERD_STATE => {
                let lists = crate::units::player_lists::player_lists(p);
                let h = crate::units::player_lists::ee_units_lists_at(
                    lists,
                    crate::units::player_lists::EE_UNITS_LISTS_HERDS,
                    index as usize,
                );
                let f = herd(h);
                match op {
                    EE_UNITS_PLAYER_TICK_HERD_DUE => {
                        io.i = (*f).mNextUpdateTime as i64;
                        io.b = u8::from((*f).mIsActive);
                    }
                    EE_UNITS_PLAYER_TICK_HERD_UPDATE => {
                        crate::cp::herd_game::ee_cp_herd_update(h as usize as *mut c_void, f, io.i as c_ulong)
                    }
                    _ => return Some((*f).mState as i32),
                }
            }
            // the wonders' heal: unit io.i's type in the healed units' set; the world table's
            EE_UNITS_PLAYER_TICK_X_HEALED => {
                let set = (*objects(p)).mHealedUnitSet as usize as *const _;
                let t = WorldRead::begin();
                let unit_type = UnitView::of(&t, io.i as u64)?.class()?.unit_type();
                return Some(i32::from(crate::app::unit_sets::ee_unit_set_contains(set, unit_type as u32)));
            }
            EE_UNITS_PLAYER_TICK_X_HEAL_AMOUNT => io.i = world_long(W::kWorldWonderHealAmount as i64),
            EE_UNITS_PLAYER_TICK_X_HEAL_STEP => io.i = world_long(W::kWorldWonderHealEpochStep as i64),
            EE_UNITS_PLAYER_TICK_X_HEAL_FACTOR => io.f = world_float(W::kWorldWonderHealEpochFactor as i64),
            // gPhysics->GetTickTime()
            EE_UNITS_PLAYER_TICK_TICK_TIME => {
                let t = WorldRead::begin();
                io.f = (*crate::world::WorldView::global(&t)?.physics()?.ptr()).mTickTime;
            }
            EE_UNITS_PLAYER_TICK_GAME_TIME | EE_UNITS_PLAYER_TICK_TICK_MS => {
                let t = WorldRead::begin();
                let w = crate::world::WorldView::global(&t)?;
                io.i = if op == EE_UNITS_PLAYER_TICK_GAME_TIME { w.game_time() } else { w.tick_ms() };
            }
            EE_UNITS_PLAYER_TICK_X_EPOCH | EE_UNITS_PLAYER_TICK_X_NEXT_UNIT => {
                let t = WorldRead::begin();
                let me = PlayerView::of(&t, p)?;
                io.i = if op == EE_UNITS_PLAYER_TICK_X_EPOCH {
                    me.tech_tree()?.current_epoch()
                } else if io.i == 0 {
                    me.first_unit().map_or(0, |u| u.handle() as i64)
                } else {
                    UnitView::of(&t, io.i as u64)?.next().map_or(0, |u| u.handle() as i64)
                };
            }
            _ => return None,
        }
    }
    Some(0)
}

/// `UpdateSelection(NULL, true)` of player `p` (the selection's op 0).
///
/// # Safety
/// `p` is a live player.
unsafe fn unview(p: *mut c_void) {
    // SAFETY: the caller's contract
    unsafe {
        crate::units::group_host::ee_units_selection(p, 0, std::ptr::null_mut(), 0, std::ptr::null(), 0, true, false)
    };
}

/// The answer of save operation `op` (`EEPlayerSaveOperation`'s) of player `p` that is a call of another Rust export
/// or a read of the player or the unit classes (None: the C++ does it).
///
/// # Safety
/// As [`body`]; `io` the operation's operands.
pub unsafe fn save(
    op: i32,
    p: u64,
    index: u32,
    io: &mut crate::units::player_save::EeUnitsPlayerSaveIo,
    file: crate::units::player_save::SaveFile,
) -> Option<i32> {
    use crate::units::player_save::{EE_UNITS_PLAYER_SAVE_STORE_PLAYER_TABLE, EE_UNITS_PLAYER_SAVE_TECH_PRESENT};
    use crate::units::player_save_split::*;
    use crate::world::{ClassView, WorldRead};
    crate::world::layout::get()?;
    // a unit's save or load (LoadUnit, SaveUnit: no player): the class table's and the unit's reads
    if matches!(
        op,
        EE_UNITS_PLAYER_SAVE_X_CLASS_THERE
            | EE_UNITS_PLAYER_SAVE_X_CLASS_TYPE
            | EE_UNITS_PLAYER_SAVE_X_CLASS_COMPLEX
            | EE_UNITS_PLAYER_SAVE_X_UNIT_QUEUED_DELETE
    ) {
        // SAFETY: the caller's contract (io.i the class index, or the loaded unit)
        let t = unsafe { WorldRead::begin() };
        let class = ClassView::by_index(&t, io.i as u64 as usize);
        return Some(match op {
            EE_UNITS_PLAYER_SAVE_X_CLASS_THERE => i32::from(class.is_some()),
            EE_UNITS_PLAYER_SAVE_X_CLASS_TYPE => class?.unit_type() as i32,
            EE_UNITS_PLAYER_SAVE_X_CLASS_COMPLEX => {
                let v: c_long = crate::world_field!(class?.fields(), mIsComplex);
                v as i32
            }
            // SAFETY: the unit the load holds
            _ => i32::from(unsafe { crate::world::UnitView::of(&t, io.i as u64) }?.queued_for_delete()),
        });
    }
    if p == 0 {
        return None;
    }
    // SAFETY (every block): the caller's contract
    unsafe {
        match op {
            EE_UNITS_PLAYER_SAVE_STORE_PLAYER_TABLE => crate::units::us_fill::game::ee_units_store_player_table(p),
            EE_UNITS_PLAYER_SAVE_X_TECH_NULL => (*objects(p)).mTechnologies = std::ptr::null_mut(),
            EE_UNITS_PLAYER_SAVE_X_TECH_INDEX | EE_UNITS_PLAYER_SAVE_X_TECH_PLAYER => {
                // SetPlayerIndex(mPlayerID), SetPlayer(this) (its index too)
                set_tree_player(p, op == EE_UNITS_PLAYER_SAVE_X_TECH_PLAYER)?;
            }
            // the player's tree made, copied from gTechTree, loaded, saved and freed (ee_game's bodies)
            EE_UNITS_PLAYER_SAVE_X_TECH_NEW
            | EE_UNITS_PLAYER_SAVE_X_TECH_COPY
            | EE_UNITS_PLAYER_SAVE_X_TECH_DELETE
            | EE_UNITS_PLAYER_SAVE_X_TECH_LOAD
            | EE_UNITS_PLAYER_SAVE_X_TECH_SAVE => {
                let tb = crate::tech::tree_objects::tree_bodies()?;
                let tree = std::ptr::addr_of_mut!((*objects(p)).mTechnologies).cast::<u64>();
                match op {
                    EE_UNITS_PLAYER_SAVE_X_TECH_NEW => *tree = (tb.new)() as u64,
                    EE_UNITS_PLAYER_SAVE_X_TECH_COPY => (tb.copy_global)(*tree as usize),
                    EE_UNITS_PLAYER_SAVE_X_TECH_DELETE => (tb.delete)(*tree as usize),
                    _ => {
                        let load = op == EE_UNITS_PLAYER_SAVE_X_TECH_LOAD;
                        let (major, minor) = (file.major as c_ulong, file.minor as c_ulong);
                        return Some((tb.file)(*tree as usize, file.file, load, major, minor) as i32);
                    }
                }
            }
            EE_UNITS_PLAYER_SAVE_TECH_PRESENT => return Some(i32::from(!(*objects(p)).mTechnologies.is_null())),
            EE_UNITS_PLAYER_SAVE_X_PATROL_NEW => io.i = crate::units::patrol_group::ee_units_pg_new() as i64,
            EE_UNITS_PLAYER_SAVE_X_PATROL_RELEASE => {
                crate::units::patrol_group::ee_units_pg_dereference(io.i as usize as *mut _)
            }
            EE_UNITS_PLAYER_SAVE_X_CLASS_COUNT | EE_UNITS_PLAYER_SAVE_X_CLASS_PRESENT => {
                let t = WorldRead::begin();
                return Some(if op == EE_UNITS_PLAYER_SAVE_X_CLASS_COUNT {
                    ClassView::count(&t) as i32
                } else {
                    i32::from(ClassView::by_index(&t, index as usize).is_some())
                });
            }
            _ => return None,
        }
    }
    Some(0)
}
