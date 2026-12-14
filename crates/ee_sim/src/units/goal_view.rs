//! The goals' host's plain statements over the world views (the units' lane, round 13, second leg): each
//! `EE_UNITS_GOAL_HOST_*` statement of EEUGRust.cpp's `GoalOp` that reads or stores one member of a Rust record
//! (the unit's, its class's, its stats', its player's, the world's) or that called a unit or class member whose
//! inline body is one call of a Rust entry point, answered here before the C++ table is asked (the three places
//! that call it: rust_goal.rs `OpHost`, goal_split.rs `FfiSplit`, combat goal_objects.rs `TableHost`); their cases
//! left `GoalOp`. `a` and `b` are the operation's handles, `io` its block; the conversions are the C++ returns'.
#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::goal_more::EE_UNITS_GOAL_HOST_X_SET_FIRE_EFFECT;
use crate::units::goal_split::*;
use crate::units::rust_goal::*;
fn edit_unit(unit: u64, f: impl FnOnce(&mut crate::world::unit::Unit)) -> Option<i64> {
    crate::units::rec::with_unit_mut(unit, |u| {
        f(u);
        0
    })
}
use crate::world::{UnitView, WorldView};
use std::os::raw::c_void;

/// `kResourceAny`
const RESOURCE_ANY: u64 = 1;

/// The statement `op` of the goals' host when it is a plain one (None for the C++ table's).
pub(crate) fn goal_view(op: i32, a: u64, b: u64, io: &mut EeUnitsGoalIo) -> Option<i64> {
    // SAFETY: a goal body runs inside the C++ call that handed out the host, which holds the world; the handles are
    // the live objects the C++ dereferenced as such
    {
        if let Some(v) = crate::units::goal_fwd_view::goal_fwd(op, a, b, io) {
            return Some(v);
        }
        match op {
            EE_UNITS_GOAL_HOST_LINE_TO_UNIT_BLOCKED => {
                return Some(i64::from(crate::units::uu_line::line_blocked_in_game(a, b)));
            }
            // units round 16 (fork C): the one-call statements
            EE_UNITS_GOAL_HOST_REGROW => {
                let w = crate::units::eu_more::EE_UNITS_EUM_DO_REGROW_FOREST;
                crate::units::eu_more::game::ee_units_eu_more(w, a as usize as _, b as usize as _, 0, 0);
                return Some(0);
            }
            crate::combat::goal_heal::EE_COMBAT_G_RELEASE_HEAL_EFFECT => {
                let w = crate::units::cu_small::EE_UNITS_CU_S_DO_RELEASE_HEAL_EFFECT;
                crate::units::cu_small::game::ee_units_cu_small(w, a as usize as _, std::ptr::null_mut(), 0);
                return Some(0);
            }
            _ => {}
        }
        let p = |h: u64| h as usize as *mut c_void;
        let i0 = io.i[0];
        Some(match op {
            EE_UNITS_GOAL_HOST_X_CLASS_TECHNOLOGY => crate::units::rec::with_class(a, |c| c.technology())?,
            EE_UNITS_GOAL_HOST_X_PLAYER_HAS_TECH => {
                crate::units::rec::with_player(a, |p| i64::from(p.tech_tree().is_some()))?
            }
            EE_UNITS_GOAL_HOST_X_SET_WORK_TIMER => edit_unit(a, |u| u.complex.mWorkTimer = i0 as i32)?,
            EE_UNITS_GOAL_HOST_X_SET_FIRE_EFFECT => edit_unit(a, |u| u.complex.mFireEffect.mValue = b as u32)?,
            EE_UNITS_GOAL_HOST_X_ADD_RESOURCE_AMOUNT => edit_unit(a, |u| u.unit.mResourceAmount += 1)?,
            EE_UNITS_GOAL_HOST_X_CAN_MOVE_ON_TERRAIN => Query::CanMoveOnTerrain(i0 as i32).read(a).unwrap_or(0),
            EE_UNITS_GOAL_HOST_X_UNIT_PLAYER_ID => Query::PlayerId.read(a)?,
            EE_UNITS_GOAL_HOST_X_CLASS_DOMAINS => Query::Domains.read(a)?,
            EE_UNITS_GOAL_HOST_X_CLASS_UNIT_TYPE => Query::UnitType.read(a)?,
            EE_UNITS_GOAL_HOST_X_CLASS_TABLE => Query::ClassAt(i0 as i32 as usize).read(a)?,
            EE_UNITS_GOAL_HOST_X_UNIT_PLAYER => Query::Player.read(a)?,
            EE_UNITS_GOAL_HOST_X_CURRENT_PLAYER => Query::CurrentPlayer.read(a)?,
            EE_UNITS_GOAL_HOST_X_CREATION_SOUND => Query::CreationSound.read(a)?,
            EE_UNITS_GOAL_HOST_X_NEXT_PART => Query::NextPart.read(a)?,
            EE_UNITS_GOAL_HOST_X_COMPUTER_PLAYER => Query::ComputerPlayer.read(a)?,
            EE_UNITS_GOAL_HOST_X_GATHER_TIME => Query::GatherTime(i0 as usize).read(a)?,
            EE_UNITS_GOAL_HOST_HAS_CARGO => Query::HasCargo(b).read(a)?,
            EE_UNITS_GOAL_HOST_X_CAN_TAKE => Query::CanTake(i0 as u32 as u64).read(b)?,
            EE_UNITS_GOAL_HOST_FIRE_CARGO => {
                let class = Query::Class.read(a)? as u64;
                crate::units::ucn_noted::ee_units_ucn_fire_shot(class, a);
                0
            }
            EE_UNITS_GOAL_HOST_ACTION_CHANGED => {
                let class = Query::Class.read(a)? as u64;
                let w = crate::units::uck_kinds::EE_UNITS_UCK_DO_ACTION_CHANGED;
                crate::units::uck_kinds::game::ee_units_uck_call(w, p(class), p(a), 0, 0, 0, 0.0);
                0
            }
            EE_UNITS_GOAL_HOST_X_FULL_HIT_POINTS => set_hit_points(a, Query::MaxHitPoints.read(a)?),
            // the one-call members
            EE_UNITS_GOAL_HOST_X_START_ACTION => {
                let action = i0 as u32 as i32 as i64;
                crate::units::cu_body::start_action(&mut crate::units::cu_body::game::Game::default(), a, action);
                0
            }
            EE_UNITS_GOAL_HOST_DROP_PATH => {
                crate::units::waypoints::ee_units_waypoints_drop(a);
                0
            }
            EE_UNITS_GOAL_HOST_CLEAR_GOALS => {
                crate::units::cu_life::clear_goals(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    long(b as i64),
                );
                0
            }
            EE_UNITS_GOAL_HOST_LOAD_CARGO => long(crate::units::cu_cargo::load_cargo(
                &mut crate::units::cu_body::game::Game::default(),
                a,
                b as u64,
                false,
                false,
            )),
            EE_UNITS_GOAL_HOST_GARRISON_UNIT => i64::from(crate::units::cu_cargo::garrison_unit(
                &mut crate::units::cu_body::game::Game::default(),
                a,
                b as u64,
            )),
            EE_UNITS_GOAL_HOST_PLAY_EFFECT => {
                crate::units::cu_misc::play_effect(&mut crate::units::cu_body::game::Game::default(), a, long(i0));
                0
            }
            EE_UNITS_GOAL_HOST_X_KILL => {
                crate::units::cu_body::kill(&mut crate::units::cu_body::game::Game::default(), a, false, false, false);
                0
            }
            EE_UNITS_GOAL_HOST_SET_HIT_POINTS => set_hit_points(a, long(i0)),
            EE_UNITS_GOAL_HOST_FACE_TARGET => {
                let w = crate::units::cu_more::EE_UNITS_CUM_DO_FACE_TARGET;
                crate::units::cu_more::game::ee_units_cu_more(w, a, b as i64, 0, 0, 0.0, 0.0, 0.0, None, None);
                0
            }
            EE_UNITS_GOAL_HOST_X_PART_FINISHED => {
                let w = crate::units::cu_small::EE_UNITS_CU_S_DO_PART_FINISHED;
                crate::units::cu_small::game::ee_units_cu_small(w, p(a), std::ptr::null_mut(), 0);
                0
            }
            EE_UNITS_GOAL_HOST_SET_GATHERED => {
                crate::units::cu_misc::set_gathered_resource(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b as u64,
                );
                0
            }
            EE_UNITS_GOAL_HOST_RELEASE_FIRE => {
                crate::units::cu_misc::release_fire_effect(&mut crate::units::cu_body::game::Game::default(), a);
                0
            }
            EE_UNITS_GOAL_HOST_X_SET_LAST_RESOURCE => {
                crate::units::cu_world::set_last_resource(
                    &mut crate::units::cu_body::game::Game::default(),
                    a,
                    b as u64,
                );
                0
            }
            EE_UNITS_GOAL_HOST_X_DEPLETE_ONE => {
                crate::units::eu_body::game::deplete_resource(a, 1);
                0
            }
            _ => return None,
        })
    }
}

fn long(v: i64) -> i64 {
    v as i32 as i64
}

/// `SetHitPoints(value)` of the unit `unit`.
fn set_hit_points(unit: u64, value: i64) -> i64 {
    crate::units::eu_body::game::set_hit_points(unit, value);
    0
}

/// `ee_units_gt_host`'s plain statements (the tree gathering's: `a` a unit or a tile node, `b` a unit; EEUGRust.cpp).
pub(crate) fn gt_view(op: i32, a: u64, b: u64, c: i64, d: i64) -> Option<i64> {
    use crate::units::uu_gather_tree::*;
    Some(match op {
        EE_UNITS_GT_RESOURCE_AMOUNT => Query::ResourceAmount.read(a)?,
        EE_UNITS_GT_RESOURCE_TYPE => Query::ResourceType.read(a)?,
        EE_UNITS_GT_CLEAR_RESOURCE_AMOUNT => edit_unit(a, |u| u.unit.mResourceAmount = 0)?,
        EE_UNITS_GT_TILE_X => Query::TileX.read(a)?,
        EE_UNITS_GT_TILE_Y => Query::TileY.read(a)?,
        EE_UNITS_GT_LINE_OF_SIGHT => Query::LineOfSight.read(a)?,
        EE_UNITS_GT_PLAYER => Query::Player.read(a)?,
        // CanTake(b, kResourceWood) asks the unit's own resource type.
        EE_UNITS_GT_CAN_TAKE => Query::CanTake(3).read(a)?,
        EE_UNITS_GT_MAP_TILE => Query::MapTile(c as i32 as i64, d as i32 as i64).read(a)?,
        EE_UNITS_GT_SET_GATHERED => {
            crate::units::cu_misc::set_gathered_resource(
                &mut crate::units::cu_body::game::Game::default(),
                a,
                b as u64,
            );
            0
        }
        EE_UNITS_GT_FAMILY => Query::Family.read(a)?,
        _ => return None,
    })
}

/// Read-only questions shared by the goal and tree-gathering hosts.
enum Query {
    CanMoveOnTerrain(i32),
    PlayerId,
    Domains,
    UnitType,
    ClassAt(usize),
    Player,
    CurrentPlayer,
    CreationSound,
    NextPart,
    ComputerPlayer,
    GatherTime(usize),
    HasCargo(u64),
    CanTake(u64),
    Class,
    MaxHitPoints,
    ResourceAmount,
    ResourceType,
    TileX,
    TileY,
    LineOfSight,
    MapTile(i64, i64),
    Family,
}

impl Query {
    /// Resolve linked records in the unit's world. Only scalar answers cross the
    /// borrow boundary, so the caller can safely dispatch a follow-up action.
    fn read(self, unit: u64) -> Option<i64> {
        crate::world::game_hooks::with_world(|world| {
            let u = || UnitView::from_world_handle(world, unit);
            Some(match self {
                Self::CanMoveOnTerrain(terrain) => {
                    let u = u()?;
                    let class = u.class_in(world)?;
                    i64::from(crate::units::cls_answers::can_move_on_terrain(
                        &class.unit_class().fields,
                        u.stats().map(|s| &s.upgrade().fields),
                        terrain,
                    ))
                }
                Self::PlayerId => i64::from(u()?.player_in(world)?.id()),
                Self::Domains => i64::from(u()?.class_in(world)?.domains()),
                Self::UnitType => u()?.class_in(world)?.unit_type() as i64,
                Self::ClassAt(index) => world.unit_classes().handle_at(index).unwrap_or(0) as i64,
                Self::Player => u()?.player_in(world).map_or(0, |q| q.handle() as i64),
                Self::CurrentPlayer => WorldView::from_world(world)?.current_player().map_or(0, |q| q.handle() as i64),
                Self::CreationSound => u()?.stats()?.links().mCreationSound.raw() as i64,
                Self::NextPart => world.units().handle_of_opt(u()?.next_part_id()) as i64,
                Self::ComputerPlayer => u()?.player_in(world)?.computer_player_handle() as i64,
                Self::GatherTime(index) => *u()?.stats()?.upgrade().fields.mGatherTimes.get(index)? as i64,
                Self::HasCargo(handle) => {
                    let u = u()?;
                    i64::from((0..u.cargo_len()).any(|i| world.units().handle_of_opt(u.cargo_id(i)) == handle))
                }
                Self::CanTake(resource) => {
                    let kind = u()?.resource_type();
                    i64::from(kind == RESOURCE_ANY || kind == resource)
                }
                Self::Class => u()?.class_in(world)?.handle() as i64,
                Self::MaxHitPoints => u()?.stats()?.max_hit_points(),
                Self::ResourceAmount => u()?.resource_amount(),
                Self::ResourceType => u()?.resource_type() as i64,
                Self::TileX => u()?.tile_xy().0,
                Self::TileY => u()?.tile_xy().1,
                Self::LineOfSight => {
                    let u = u()?;
                    let sight: f32 = u.stats()?.upgrade().fields.mLineOfSight;
                    i64::from((sight + u.sight()).to_bits())
                }
                Self::MapTile(x, y) => world.map()?.tile(x, y).map_or(0, |k| k.as_handle() as i64),
                Self::Family => u()?.class_in(world)?.family() as i64,
            })
        })
    }
}
