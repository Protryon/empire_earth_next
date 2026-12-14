//! Execute trigger effects in statement order. Units are identified by
//! their IDs and players by index. The active run owns temporary objects,
//! including groups, goals, calamity targets and placement results.

#![allow(clippy::unnecessary_cast, clippy::collapsible_match)]

use crate::scenario::aivar::{ai_variable, EeScenarioAiWrite};
use crate::scenario::class_attribute::modify_unit_attribute;
use crate::scenario::condition::{choose_player_recorded, shuffle};
use crate::scenario::fields::EeScenarioEffectFields;
use crate::scenario::host::*;
use crate::scenario::placement::{
    EE_SCENARIO_READ_MAP_TILE_EXISTS, EE_SCENARIO_READ_OBJECT_UNIT_AT, EE_SCENARIO_READ_OBJECT_UNIT_COUNT,
    EE_SCENARIO_TILES_AREA,
};
use crate::scenario::player::EE_SCENARIO_WRITE_SET_ATTRIBUTE;
use crate::scenario::world_route::WorldOp;

// ---- the world's reads ----

// ---- the object effects ----

// ---- the player effects ----

// ---- the media effects ----

// ---- the game effects ----

// ---- the AI effects ----

// ---- the camera ----

/// The unit values of [`WorldOp::Unit`].
pub const EE_SCENARIO_UV_EXISTS: i64 = 0;
/// `mComplexUnit != NULL`.
pub const EE_SCENARIO_UV_COMPLEX: i64 = 1;
pub const EE_SCENARIO_UV_HIT_POINTS: i64 = 2;
/// `GetHitPoints() < GetStats()->mMaxHitPoints`.
pub const EE_SCENARIO_UV_DAMAGED: i64 = 3;
pub const EE_SCENARIO_UV_TILE_X: i64 = 4;
pub const EE_SCENARIO_UV_TILE_Y: i64 = 5;
/// `mTile != NULL`.
pub const EE_SCENARIO_UV_ON_TILE: i64 = 6;
/// `mPlayer->mPlayerID`.
pub const EE_SCENARIO_UV_PLAYER: i64 = 7;
/// `gWorld.GetPlayerIndex(GetPlayer())`.
pub const EE_SCENARIO_UV_PLAYER_INDEX: i64 = 8;
/// The class's unit type.
pub const EE_SCENARIO_UV_TYPE: i64 = 9;
/// The class's category.
pub const EE_SCENARIO_UV_CATEGORY: i64 = 10;
/// The complex unit's `GetCommandType()`.
pub const EE_SCENARIO_UV_COMMAND: i64 = 11;
pub const EE_SCENARIO_UV_DISABLED: i64 = 12;
pub const EE_SCENARIO_UV_COMMANDABLE: i64 = 13;
/// The class's `mIsDeletable`.
pub const EE_SCENARIO_UV_CLASS_DELETABLE: i64 = 14;
/// The class's `mIsWall`.
pub const EE_SCENARIO_UV_WALL: i64 = 15;
/// `GetGoal() != NULL`.
pub const EE_SCENARIO_UV_HAS_GOAL: i64 = 16;
/// The complex unit's `GetMaxAngularVelocity() > 0`.
pub const EE_SCENARIO_UV_TURNS: i64 = 17;
/// The class's `GetIsTree()`.
pub const EE_SCENARIO_UV_TREE: i64 = 18;
/// `GetUnitID()`.
pub const EE_SCENARIO_UV_ID: i64 = 19;
/// The container's id, -1 for none.
pub const EE_SCENARIO_UV_CONTAINER: i64 = 20;
/// The container's unit type.
pub const EE_SCENARIO_UV_CONTAINER_TYPE: i64 = 21;
/// The class's `mDomains & kMovementAir`.
pub const EE_SCENARIO_UV_AIR: i64 = 22;
/// The class's `IsLandBuilding()`.
pub const EE_SCENARIO_UV_LAND_BUILDING: i64 = 23;
/// The class's `IsTransport()`.
pub const EE_SCENARIO_UV_TRANSPORT: i64 = 24;
/// The class's `IsDropSite()`.
pub const EE_SCENARIO_UV_DROP_SITE: i64 = 25;
/// The class's `mGarrisonCapacity`.
pub const EE_SCENARIO_UV_GARRISON: i64 = 26;
/// `mIsDetachedFromAI`.
pub const EE_SCENARIO_UV_DETACHED: i64 = 27;
/// `GetNumCargoUnits()`.
pub const EE_SCENARIO_UV_CARGO: i64 = 28;

/// [`WorldOp::Class`]'s bits.
pub const EE_SCENARIO_CLASS_EXISTS: i64 = 1;
/// `GetDomains() & kMovementAir`.
pub const EE_SCENARIO_CLASS_AIR: i64 = 2;
/// `GetDomains() & kMovementSea`.
pub const EE_SCENARIO_CLASS_SEA: i64 = 4;
pub const EE_SCENARIO_CLASS_PROJECTILE: i64 = 8;
pub const EE_SCENARIO_CLASS_LAND_BUILDING: i64 = 16;
/// `GetAttack() > 0`.
pub const EE_SCENARIO_CLASS_ATTACKS: i64 = 32;
/// `GetMaxVelocity() > 0`.
pub const EE_SCENARIO_CLASS_MOVES: i64 = 64;
pub const EE_SCENARIO_CLASS_FLIES_OVER: i64 = 128;
/// A category Set Favorite Units never takes as the land unit (the buildings, ships, aircraft, missiles...).
pub const EE_SCENARIO_CLASS_NOT_LAND: i64 = 256;

/// [`WorldOp::GfxBegin`]'s bits: rain or snow (weather over the tiles).
pub const EE_SCENARIO_GFX_WEATHER: i64 = 1;
/// Tracers, shells, winter breath or a muzzle blast (between a complex unit and the next unit).
pub const EE_SCENARIO_GFX_PAIR: i64 = 2;
/// A marching line (between any unit and the next).
pub const EE_SCENARIO_GFX_MARCHING: i64 = 4;

// the actions, categories and unit types the effects test (ee/EEUnitAction.h, ee/EEUnitCategory.h,
// ee/EEUnitTypes.h)
pub(crate) const EE_SCENARIO_K_ACTION_IDLE: i64 = 5000;
pub(crate) const EE_SCENARIO_K_ACTION_CIRCLE: i64 = 1008;
pub(crate) const EE_SCENARIO_K_ACTION_CLOSING: i64 = 15003;
pub(crate) const EE_SCENARIO_K_ACTION_PREPARE_TO_MOVE: i64 = 8000;
pub(crate) const EE_SCENARIO_K_ACTION_RESOURCES_ROTTING: i64 = 6001;
pub(crate) const EE_SCENARIO_K_ACTION_UNIT_ROTTING: i64 = 6002;
pub(crate) const EE_SCENARIO_K_ACTION_DEAD: i64 = 6003;
pub(crate) const EE_SCENARIO_K_ACTION_RESOURCES_DEPLETING: i64 = 6004;
pub(crate) const EE_SCENARIO_K_CATEGORY_AIRPLANE: i64 = 3;
pub(crate) const EE_SCENARIO_K_CATEGORY_GATE: i64 = 0x19;
pub(crate) const EE_SCENARIO_K_CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
pub(crate) const EE_SCENARIO_K_CATEGORY_PLANET_SPACESHIP: i64 = 0x22;
pub(crate) const EE_SCENARIO_K_TYPE_FARM: i64 = 0x2a;
pub(crate) const EE_SCENARIO_K_TYPE_CAMERA_OBJECT: i64 = 0x167;
pub(crate) const EE_SCENARIO_K_TYPE_AIRPORT: i64 = 0x42;
pub(crate) const EE_SCENARIO_K_TYPE_DOCK: i64 = 0x24;
pub(crate) const EE_SCENARIO_K_TYPE_NAVY_YARD: i64 = 0x41;
pub(crate) const EE_SCENARIO_K_TYPE_PATH_POINT: i64 = 0xdf;

/// `kSMUnitAttributeShockArmorPlus`: the first class attribute.
const ATTRIBUTE_CLASS_FIRST: u32 = 20;
/// `(unsigned long)-1`.
const NONE: u32 = u32::MAX;

/// A world call of up to six arguments.
pub(crate) fn w<H: Host>(h: &mut H, op: WorldOp, args: &[i64]) -> i64 {
    let mut a = [0i64; 6];
    a[..args.len()].copy_from_slice(args);
    h.world(op, a)
}

/// Unit `id`'s value `field`.
pub(crate) fn unit<H: Host>(h: &mut H, id: i64, field: i64) -> i64 {
    w(h, WorldOp::Unit, &[id, field])
}

/// Whether unit `id` exists (`gWorld.GetUnit(id) != NULL`).
pub(crate) fn exists<H: Host>(h: &mut H, id: i64) -> bool {
    unit(h, id, EE_SCENARIO_UV_EXISTS) != 0
}

/// Whether unit `id` exists with a complex unit and hit points above 0 (the effects' "living unit").
pub(crate) fn alive_complex<H: Host>(h: &mut H, id: i64) -> bool {
    exists(h, id) && unit(h, id, EE_SCENARIO_UV_COMPLEX) != 0 && unit(h, id, EE_SCENARIO_UV_HIT_POINTS) > 0
}

/// Unit `id`'s tile as (x, y).
pub(crate) fn tile<H: Host>(h: &mut H, id: i64) -> (i64, i64) {
    (unit(h, id, EE_SCENARIO_UV_TILE_X), unit(h, id, EE_SCENARIO_UV_TILE_Y))
}

/// An aircraft's category (an airplane or a planet spaceship).
pub(crate) fn flies(category: i64) -> bool {
    category == EE_SCENARIO_K_CATEGORY_AIRPLANE || category == EE_SCENARIO_K_CATEGORY_PLANET_SPACESHIP
}

/// The object's unit count (`mUnits.size()`).
pub(crate) fn count<H: Host>(h: &mut H, object: u32) -> u32 {
    h.read(EE_SCENARIO_READ_OBJECT_UNIT_COUNT, object as i32, 0) as u32
}

/// The object's unit `i` (`mUnits[i]`).
pub(crate) fn unit_at<H: Host>(h: &mut H, object: u32, i: u32) -> i64 {
    h.read(EE_SCENARIO_READ_OBJECT_UNIT_AT, object as i32, i as i32)
}

/// `GetScenarioObject(object)->Evaluate(false)` (-1 for no object).
pub(crate) fn evaluate<H: Host>(h: &mut H, object: u32) -> i64 {
    w(h, WorldOp::ObjectEvaluate, &[object as i64])
}

/// `GetArea(area)`: `None` for no area, else (unset, off the map).
pub(crate) fn area_state<H: Host>(h: &mut H, area: u32) -> Option<(bool, bool)> {
    let s = w(h, WorldOp::AreaState, &[area as i64]);
    (s >= 0).then_some((s & 1 != 0, s & 2 != 0))
}

/// Whether area `area` exists, is set and is on the map.
pub(crate) fn area_usable<H: Host>(h: &mut H, area: u32) -> bool {
    area_state(h, area) == Some((false, false))
}

pub(crate) fn unpack(v: i64) -> (i64, i64) {
    (v as u32 as i32 as i64, (v >> 32) as u32 as i32 as i64)
}

fn bits(v: f32) -> i64 {
    v.to_bits() as i64
}

/// The chosen players of a choice that takes them (`ChoosePlayer(kind, &players, true)`).
pub(crate) fn players<H: Host>(h: &mut H, kind: u32) -> Vec<i32> {
    choose_player_recorded(h, kind as i32 as i32, true, true).1
}

/// `EESMEffect::Execute`'s body: the effect `e` (its numbers as on entry; `cinematic` whether it runs in a
/// cinematic).
pub fn execute<H: Host>(h: &mut H, e: &EeScenarioEffectFields, cinematic: bool) {
    match e.mType {
        1 => match e.mObjectAction {
            0 => {
                w(h, WorldOp::CreateUnits, &[]);
            }
            1 => freeze_units(h, e, true),
            2 => freeze_units(h, e, false),
            3 => kill_units(h, e, true),
            4 => kill_units(h, e, false),
            5 => crate::scenario::task::task_units_to_object(h, e),
            6 => crate::scenario::task::task_units_to_area(h, e),
            7 => set_units_stance(h, e),
            9 => set_units_owner(h, e),
            8 | 12 => change_attribute(h, e),
            10 => set_class_name(h, e),
            11 => face_object(h, e),
            _ => {}
        },
        2 => player_effect(h, e),
        3 => {
            let t = e.mTrigger as i64;
            let set = |h: &mut H, which: i64, value: i64| {
                w(h, WorldOp::TriggerSet, &[t, which, value]);
            };
            match e.mTriggerState {
                0 => {
                    set(h, 0, 0);
                    set(h, 1, 1);
                }
                1 => set(h, 1, 0),
                2 => set(h, 2, 1),
                3 => set(h, 2, 0),
                _ => {}
            }
        }
        4 => media_effect(h, e, cinematic),
        5 => game_effect(h, e),
        6 => match e.mAIAction {
            0 => crate::scenario::effect_ai::modify_ai_military_target(h, e),
            1 => crate::scenario::effect_ai::create_ai_military_group(h, e),
            2 => crate::scenario::effect_ai::build_object(h, e),
            4 => set_ai_toggle(h, e),
            5 => set_ai_variable(h, e),
            6 => set_favorite_units(h, e),
            _ => {} // 3: MaintainObject does nothing
        },
        _ => {}
    }
}

fn player_effect<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let list = players(h, e.mPlayer);
    for &p in &list {
        let p64 = p as i64;
        let exists = |h: &mut H| h.read(EE_SCENARIO_READ_PLAYER_EXISTS, p, 0) != 0;
        match e.mPlayerAction {
            1 => {
                if w(h, WorldOp::CurrentPlayer, &[]) == p64 {
                    script_camera(h, e);
                }
            }
            0 | 2 => {
                if p != 0 && exists(h) {
                    if w(h, WorldOp::PlayerObserver, &[p64]) == 0 {
                        w(h, WorldOp::PlayerResult, &[p64, (e.mPlayerAction == 0) as i64]);
                    }
                    if h.read(EE_SCENARIO_READ_PLAYER_COMPUTER, p, 0) != 0 {
                        w(h, WorldOp::ComputerSetActive, &[p64, 0]);
                    }
                }
            }
            3 => {
                if exists(h) {
                    let others = players(h, e.mDiplomacyPlayer);
                    for &o in &others {
                        if o == p {
                            continue;
                        }
                        let id = h.read(EE_SCENARIO_READ_PLAYER_ID, p, 0);
                        w(h, WorldOp::SetStance, &[id, o as i64, e.mDiplomacy as i64]);
                        if e.mDiplomacy != 1 {
                            w(h, WorldOp::NoticeTarget, &[p64, o as i64]);
                        }
                    }
                }
            }
            7 => {
                if p64 == w(h, WorldOp::CurrentPlayer, &[]) {
                    w(h, WorldOp::Fade, &[1]);
                }
            }
            8 => {
                if w(h, WorldOp::InCinematic, &[]) != 0 && p64 == w(h, WorldOp::CurrentPlayer, &[]) {
                    w(h, WorldOp::Fade, &[0]);
                }
            }
            4 => h.write(
                EE_SCENARIO_WRITE_SET_ATTRIBUTE,
                p as i32,
                e.mPlayerAttribute as i64,
                e.mPlayerAttributeMode as i64,
                e.mPlayerAttributeAmount as i64,
            ),
            5 => {
                if exists(h) {
                    let op = if e.mIsAddTechnology { WorldOp::TechAdd } else { WorldOp::TechRemove };
                    w(h, op, &[p64]);
                    w(h, WorldOp::AddPending, &[]);
                }
            }
            9 | 10 => {
                if exists(h) {
                    w(h, WorldOp::SeesAll, &[p64, (e.mPlayerAction == 9) as i64]);
                }
            }
            6 => {
                if exists(h) {
                    w(h, WorldOp::CivPoints, &[p64, e.mCivPoints as i64]);
                }
            }
            11 => {
                if exists(h) {
                    if let Some((x, y)) = flare_tile(h, e) {
                        w(h, WorldOp::Flare, &[p64, x, y]);
                    }
                }
            }
            _ => {}
        }
    }
}

/// The mini map flare's tile: the location area's centre (a map tile) or the location object's first existing unit's
/// (or its container's); `None` for no flare. (The original read through a missing area; none is skipped.)
fn flare_tile<H: Host>(h: &mut H, e: &EeScenarioEffectFields) -> Option<(i64, i64)> {
    if e.mUsesLocationArea {
        let (unset, off) = area_state(h, e.mLocationArea)?;
        if off || unset {
            return None;
        }
        let (x, y) = unpack(w(h, WorldOp::AreaCenter, &[e.mLocationArea as i64]));
        return (h.read(EE_SCENARIO_READ_MAP_TILE_EXISTS, x as i32, y as i32) != 0).then_some((x, y));
    }
    evaluate(h, e.mLocationObject);
    let mut found = None;
    let mut i = 0;
    while found.is_none() && i < count(h, e.mLocationObject) {
        let id = unit_at(h, e.mLocationObject, i);
        if exists(h, id) {
            found = Some(id);
        }
        i += 1;
    }
    let packed = w(h, WorldOp::FlareUnitTile, &[found?]);
    (packed != -1).then(|| unpack(packed))
}

fn media_effect<H: Host>(h: &mut H, e: &EeScenarioEffectFields, cinematic: bool) {
    match e.mMediaAction {
        0 => {
            w(h, WorldOp::PlaySound, &[]);
        }
        1 => {
            w(h, WorldOp::ChangeText, &[e.mTextObject as i64, e.mIsClearText as i64]);
        }
        2 => {
            w(h, WorldOp::ExpandMessage, &[]);
            let list = players(h, e.mMessagePlayer);
            for &p in &list {
                if p as i64 == w(h, WorldOp::CurrentPlayer, &[]) {
                    w(h, WorldOp::Dialogue, &[cinematic as i64]);
                } else {
                    w(h, WorldOp::DisplayEmpty, &[]);
                }
            }
        }
        3 => {
            w(h, WorldOp::ExpandMessage, &[]);
            let list = players(h, e.mMessagePlayer);
            for &p in &list {
                if p as i64 != w(h, WorldOp::CurrentPlayer, &[]) {
                    continue;
                }
                let op = if e.mDuration > 0 { WorldOp::ChatLog } else { WorldOp::ChatBox };
                w(h, op, &[]);
            }
        }
        _ => {}
    }
}

/// `1.0f / 24.0f` (the original's .rdata float).
const HOUR_FRACTION: f32 = 1.0 / 24.0;

fn game_effect<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    match e.mGameAction {
        0 => {
            let hour = (e.mDaylightHour.wrapping_add(18) % 24) as f32;
            w(h, WorldOp::SetTimeOfDay, &[bits(hour * HOUR_FRACTION)]);
        }
        1 => {
            w(h, WorldOp::TimeOfDayRuns, &[(e.mCycleTime > 0) as i64]);
        }
        2 => calamity(h, e),
        3 => graphic_effect(h, e),
        4 => {
            w(h, WorldOp::StartCinematic, &[]);
            // the original rounds x * 0.1f, then adds 0.1f
            let mut speed = e.mDaylightHour as f32 * 0.1f32;
            speed += 0.1f32;
            w(h, WorldOp::SetGameSpeed, &[bits(speed)]);
        }
        5 => {
            if w(h, WorldOp::DialogIdle, &[]) != 0 {
                w(h, WorldOp::EndCinematic, &[]);
            } else {
                w(h, WorldOp::TimedNotRun, &[]);
            }
        }
        6 => {
            w(h, WorldOp::Weather, &[e.mIsOn as i64]);
        }
        _ => {}
    }
}

/// The Calamity game action: a global calamity, one at a random tile of the place area or at the place object's
/// units (location kinds), or on the place object's units or every unit in the place area (unit kinds).
fn calamity<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let mut kind = e.mPlacedEffect as i64;
    if kind == 0 {
        kind = h.read(EE_SCENARIO_READ_RANDOM, 1, 0x21) as u32 as i64;
    }
    if w(h, WorldOp::CalClass, &[kind]) == 0 {
        return;
    }
    let ty = w(h, WorldOp::CalType, &[kind]);
    let can_cast = |h: &mut H, x: i64, y: i64, u: i64| w(h, WorldOp::CalCanCast, &[x, y, u]) != 0;
    let object = e.mPlaceObject;
    let object_exists =
        |h: &mut H| h.read(crate::scenario::host::EE_SCENARIO_READ_OBJECT_EXISTS, object as i32, 0) != 0;
    match ty {
        1 => {
            if can_cast(h, 0, 0, -1) {
                w(h, WorldOp::CalGlobal, &[kind]);
            }
        }
        2 => {
            let area = area_state(h, e.mPlaceArea);
            if e.mUsesPlaceArea && area.is_some() {
                if area == Some((false, false)) {
                    let mut tiles = h.tiles(EE_SCENARIO_TILES_AREA, e.mPlaceArea as i32, 0, 0);
                    shuffle(h, &mut tiles);
                    if let Some(&(x, y)) = tiles.first() {
                        if can_cast(h, x as i64, y as i64, -1) {
                            w(h, WorldOp::CalLocation, &[kind, x as i64, y as i64]);
                        }
                    }
                }
            } else if !e.mUsesPlaceArea && object_exists(h) && evaluate(h, object) == 1 {
                let mut i = 0;
                while i < count(h, object) {
                    let id = unit_at(h, object, i);
                    if exists(h, id) {
                        let (x, y) = tile(h, id);
                        if can_cast(h, x, y, id) {
                            w(h, WorldOp::CalLocation, &[kind, x, y]);
                        }
                    }
                    i += 1;
                }
            }
        }
        3 => {
            if object_exists(h) && !e.mUsesPlaceArea && evaluate(h, object) == 1 {
                let mut i = 0;
                while i < count(h, object) {
                    let id = unit_at(h, object, i);
                    if exists(h, id) {
                        let (x, y) = tile(h, id);
                        if can_cast(h, x, y, id) {
                            let target = unit_at(h, object, i);
                            w(h, WorldOp::CalUnit, &[kind, target]);
                        }
                    }
                    i += 1;
                }
            }
            if e.mUsesPlaceArea && area_usable(h, e.mPlaceArea) {
                let tiles = h.tiles(EE_SCENARIO_TILES_AREA, e.mPlaceArea as i32, 0, 0);
                let mut seen = std::collections::BTreeSet::new();
                for (x, y) in tiles {
                    for unit in h.tile_units(x, y) {
                        if unit != 0 && !seen.contains(&unit) && w(h, WorldOp::CalTryUnit, &[kind, unit as i64]) != 0 {
                            seen.insert(unit);
                        }
                    }
                }
            }
        }
        _ => {}
    }
}

/// The Graphic Effect game action: at a random tile of the place area (weather over all of it), or on (or between)
/// the place object's units.
fn graphic_effect<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let kind = w(h, WorldOp::GfxBegin, &[e.mPlacedEffect as i64]);
    if kind < 0 {
        return;
    }
    if e.mUsesPlaceArea {
        if area_usable(h, e.mPlaceArea) {
            let mut tiles = h.tiles(EE_SCENARIO_TILES_AREA, e.mPlaceArea as i32, 0, 0);
            if kind & EE_SCENARIO_GFX_WEATHER != 0 {
                w(h, WorldOp::GfxWeather, &[0, 0, 0]);
                for &(x, y) in &tiles {
                    w(h, WorldOp::GfxWeather, &[1, x as i64, y as i64]);
                }
                w(h, WorldOp::GfxWeather, &[2, 0, 0]);
            } else {
                shuffle(h, &mut tiles);
                if let Some(&(x, y)) = tiles.first() {
                    if h.read(EE_SCENARIO_READ_MAP_TILE_EXISTS, x, y) != 0 {
                        w(h, WorldOp::GfxPlaced, &[x as i64, y as i64]);
                    }
                }
            }
        }
    } else {
        let object = e.mPlaceObject;
        if h.read(crate::scenario::host::EE_SCENARIO_READ_OBJECT_EXISTS, object as i32, 0) != 0
            && evaluate(h, object) == 1
        {
            let mut i = 0;
            while i < count(h, object) {
                let id = unit_at(h, object, i);
                if !exists(h, id) {
                    i += 1;
                    continue;
                }
                let next = if i + 1 < count(h, object) {
                    let n = unit_at(h, object, i + 1);
                    exists(h, n).then_some(n)
                } else {
                    None
                };
                let pair = kind & EE_SCENARIO_GFX_PAIR != 0 && unit(h, id, EE_SCENARIO_UV_COMPLEX) != 0;
                match next {
                    Some(n) if pair || kind & EE_SCENARIO_GFX_MARCHING != 0 => {
                        w(h, WorldOp::GfxBetween, &[id, n]);
                    }
                    _ => {
                        w(h, WorldOp::GfxUnit, &[id]);
                    }
                }
                i += 1;
            }
        }
    }
    w(h, WorldOp::GfxEnd, &[]);
}

/// Evaluates the object when the original did (a pick-on-map object only when dynamic or empty).
fn evaluate_for_units<H: Host>(h: &mut H, object: u32) -> bool {
    let Some(f) = h.object(object as i32) else { return false };
    if !f.mIsSelectOnMap && (f.mIsDynamic || count(h, object) == 0) {
        evaluate(h, object);
    }
    true
}

/// Freeze (stopped, aircraft circle, gates close; disabled, not commandable or deletable) or Unfreeze the object's
/// living units.
fn freeze_units<H: Host>(h: &mut H, e: &EeScenarioEffectFields, freeze: bool) {
    if !evaluate_for_units(h, e.mObject) {
        return;
    }
    let n = count(h, e.mObject);
    for i in 0..n {
        let id = unit_at(h, e.mObject, i);
        if !alive_complex(h, id) {
            continue;
        }
        if freeze {
            w(h, WorldOp::ClearGoals, &[id, 0]);
            let category = unit(h, id, EE_SCENARIO_UV_CATEGORY);
            if flies(category) && unit(h, id, EE_SCENARIO_UV_COMMAND) != EE_SCENARIO_K_ACTION_IDLE {
                w(h, WorldOp::Action, &[id, EE_SCENARIO_K_ACTION_CIRCLE]);
            } else if category == EE_SCENARIO_K_CATEGORY_GATE {
                w(h, WorldOp::Action, &[id, EE_SCENARIO_K_ACTION_CLOSING]);
            } else if unit(h, id, EE_SCENARIO_UV_WALL) == 0 {
                w(h, WorldOp::Action, &[id, EE_SCENARIO_K_ACTION_IDLE]);
            }
            w(h, WorldOp::SetDeletable, &[id, 0]);
        } else {
            let deletable = unit(h, id, EE_SCENARIO_UV_CLASS_DELETABLE);
            w(h, WorldOp::SetDeletable, &[id, deletable]);
        }
        w(h, WorldOp::SetDisabled, &[id, freeze as i64]);
        w(h, WorldOp::SetCommandable, &[id, !freeze as i64]);
    }
}

/// Kill (or Remove) the object's living units.
fn kill_units<H: Host>(h: &mut H, e: &EeScenarioEffectFields, kill: bool) {
    if !evaluate_for_units(h, e.mObject) {
        return;
    }
    let n = count(h, e.mObject);
    for i in 0..n {
        let id = unit_at(h, e.mObject, i);
        if exists(h, id) && unit(h, id, EE_SCENARIO_UV_HIT_POINTS) > 0 {
            w(h, WorldOp::Kill, &[id, kill as i64]);
        }
    }
}

/// Set Units Owner: the object's living units (farms last, the newest first) converted, each to a player picked from
/// the new-owner setting (nature never).
fn set_units_owner<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    if h.object(e.mObject as i32).is_none() {
        return; // (the original read through a missing object)
    }
    evaluate(h, e.mObject);
    let n = count(h, e.mObject);
    let mut units = Vec::new();
    for i in 0..n {
        let id = unit_at(h, e.mObject, i);
        if exists(h, id) && unit(h, id, EE_SCENARIO_UV_HIT_POINTS) > 0 {
            let farm = unit(h, id, EE_SCENARIO_UV_TYPE) == EE_SCENARIO_K_TYPE_FARM;
            units.push((farm, unit(h, id, EE_SCENARIO_UV_ID) as u32, id));
        }
    }
    // EESMUnitPriorityLess: non-farms first, then the higher id first (a total order: ids are unique)
    units.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    for &(_, _, id) in &units {
        if !exists(h, id) || unit(h, id, EE_SCENARIO_UV_HIT_POINTS) <= 0 {
            continue;
        }
        let player = choose_player_recorded(h, e.mNewOwner as i32 as i32, true, false).0;
        if player != -1 && player != 0 {
            w(h, WorldOp::Convert, &[id, player as i64]);
        }
    }
}

/// `0.017453292f`: a degree in radians.
const DEGREE: f32 = 0.017_453_292;

/// Face Object: the object's idle living units turned to `mAttributeAmount` degrees.
fn face_object<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    if h.object(e.mObject as i32).is_none() {
        return; // (the original read through a missing object)
    }
    evaluate(h, e.mObject);
    let n = count(h, e.mObject);
    for i in 0..n {
        let id = unit_at(h, e.mObject, i);
        if !alive_complex(h, id)
            || (unit(h, id, EE_SCENARIO_UV_HAS_GOAL) != 0
                && unit(h, id, EE_SCENARIO_UV_COMMAND) != EE_SCENARIO_K_ACTION_IDLE)
            || unit(h, id, EE_SCENARIO_UV_TURNS) == 0
        {
            continue;
        }
        let yaw = bits(e.mAttributeAmount as f32 * DEGREE);
        if w(h, WorldOp::FaceTest, &[id, yaw]) == 0 {
            continue;
        }
        let op = if e.mUsesPercent { WorldOp::FaceSet } else { WorldOp::FaceGoal };
        w(h, op, &[id, yaw]);
    }
}

/// Whether the object selects its units beyond its class and owner (any check or a parent): then it is evaluated.
fn selects(f: &crate::scenario::fields::EeScenarioObjectFields) -> bool {
    f.mIsSelectOnMap
        || f.mInAreaCheck != 0
        || f.mHasAttributeCheck != 0
        || f.mNearCheck != 0
        || f.mSelectedByCheck != 0
        || f.mHasStateCheck != 0
        || f.mVisibleByCheck != 0
        || f.mParent != 0
}

/// Class-Name: the object's living units take the new name, or with no units each owner's upgrade of a picked type.
fn set_class_name<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let Some(f) = h.object(e.mObject as i32) else { return };
    if selects(&f) {
        evaluate(h, e.mObject);
    }
    let n = count(h, e.mObject);
    if n > 0 {
        for i in 0..n {
            let id = unit_at(h, e.mObject, i);
            if exists(h, id) && unit(h, id, EE_SCENARIO_UV_HIT_POINTS) > 0 {
                w(h, WorldOp::RenameUnit, &[id]);
            }
        }
    } else {
        let list = players(h, f.mOwner);
        for &p in &list {
            let class = w(h, WorldOp::ObjectPick, &[e.mObject as i64]);
            if class >= 0 {
                w(h, WorldOp::RenameClass, &[p as i64, class]);
            }
        }
    }
    w(h, WorldOp::RefreshPanel, &[]);
}

/// Stance: explore, stop, lock or unlock (gates), patrol the town, or a behaviour.
fn set_units_stance<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    if h.object(e.mObject as i32).is_none() {
        return;
    }
    evaluate(h, e.mObject);
    let n = count(h, e.mObject);
    for i in 0..n {
        let id = unit_at(h, e.mObject, i);
        if !alive_complex(h, id) {
            continue;
        }
        match e.mStance {
            0 => {
                w(h, WorldOp::StanceExplore, &[id]);
            }
            1 => {
                w(h, WorldOp::ClearQueue, &[id, 0]);
                let action = if flies(unit(h, id, EE_SCENARIO_UV_CATEGORY)) { 0x3f0 } else { 0x1388 };
                w(h, WorldOp::Action, &[id, action]);
            }
            2 | 3 => {
                w(h, WorldOp::Lock, &[id, (e.mStance == 2) as i64]);
            }
            4 => {
                w(h, WorldOp::StanceTownPatrol, &[id]);
            }
            5..=10 => {
                w(h, WorldOp::Behavior, &[id, e.mStance as i64 - 5]);
            }
            _ => {}
        }
    }
}

/// Unit-Attribute / Class-Attribute: the object's units' attribute, or a class attribute of each (type, player) the
/// object covers; without an object, the effect's own unit or the player's class upgrade.
fn change_attribute<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let attr = e.mAttribute as i64;
    let percent = e.mUsesPercent as i64;
    let amount = e.mAttributeAmount as i64;
    let mode = e.mAttributeMode as i64;
    let object = h.object(e.mObject as i32);
    match object {
        Some(f) if e.mAttributeUnit == NONE && e.mAttributeUnitType == 0 => {
            if e.mAttribute < ATTRIBUTE_CLASS_FIRST {
                evaluate(h, e.mObject);
                let n = count(h, e.mObject);
                for i in 0..n {
                    let id = unit_at(h, e.mObject, i);
                    if exists(h, id)
                        && (!f.mIsSelectOnMap
                            || unit(h, id, EE_SCENARIO_UV_HIT_POINTS) > 0
                            || unit(h, id, EE_SCENARIO_UV_TREE) != 0)
                    {
                        w(h, WorldOp::ChangeUnit, &[id, attr, percent, amount, mode]);
                    }
                }
                return;
            }
            let mut targets: Vec<(i64, i64)> = Vec::new();
            if !selects(&f) {
                let list = players(h, f.mOwner);
                for &p in &list {
                    let class = w(h, WorldOp::ObjectPick, &[e.mObject as i64]);
                    if class < 0 {
                        continue;
                    }
                    if !targets.contains(&(class, p as i64)) {
                        targets.push((class, p as i64));
                    }
                }
            } else {
                evaluate(h, e.mObject);
                let n = count(h, e.mObject);
                for i in 0..n {
                    let id = unit_at(h, e.mObject, i);
                    if !exists(h, id) || unit(h, id, EE_SCENARIO_UV_HIT_POINTS) <= 0 {
                        continue;
                    }
                    let target = (unit(h, id, EE_SCENARIO_UV_TYPE), unit(h, id, EE_SCENARIO_UV_PLAYER));
                    if !targets.contains(&target) {
                        targets.push(target);
                    }
                }
            }
            for &(class, p) in &targets {
                modify_unit_attribute(
                    h,
                    p,
                    class,
                    e.mAttribute,
                    e.mUsesPercent,
                    e.mAttributeAmount as i32,
                    e.mAttributeMode as i32,
                );
            }
        }
        _ => {
            if e.mAttribute >= ATTRIBUTE_CLASS_FIRST {
                // the effect's own player (none below 0) and its upgrade of the unit type (none for type 0)
                let p = e.mAttributePlayer as i64;
                let class = if p >= 0 && e.mAttributeUnitType != 0 { e.mAttributeUnitType as i64 } else { -1 };
                modify_unit_attribute(
                    h,
                    p,
                    class,
                    e.mAttribute,
                    e.mUsesPercent,
                    e.mAttributeAmount as i32,
                    e.mAttributeMode as i32,
                );
            } else {
                let id = if e.mAttributeUnit != NONE { e.mAttributeUnit as i64 } else { -1 };
                w(h, WorldOp::ChangeUnit, &[id, attr, percent, amount, mode]);
            }
        }
    }
}

/// The chosen players that are computer players (`!IsHuman()`), in the choice's order.
fn computer_players<H: Host>(h: &mut H, kind: u32) -> Vec<i32> {
    let list = players(h, kind);
    let mut out = Vec::new();
    for &p in &list {
        if h.read(EE_SCENARIO_READ_PLAYER_EXISTS, p, 0) != 0 && w(h, WorldOp::PlayerIsHuman, &[p as i64]) == 0 {
            out.push(p);
        }
    }
    out
}

fn set_ai_toggle<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let list = players(h, e.mPlayer);
    for &p in &list {
        if h.read(EE_SCENARIO_READ_PLAYER_EXISTS, p, 0) == 0 || w(h, WorldOp::PlayerIsHuman, &[p as i64]) != 0 {
            continue;
        }
        if e.mAIToggle < 8 {
            w(h, WorldOp::AiToggle, &[p as i64, e.mAIToggle as i64, e.mIsOn as i64]);
        }
    }
}

/// Set AI Variable: the stores of [`crate::aivar`] on each chosen computer player; a deferred behaviour also queues a
/// copy of the effect for that player (player value id + 6).
fn set_ai_variable<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let mut writes: Vec<EeScenarioAiWrite> = Vec::new();
    let deferred = ai_variable(e, &mut writes);
    let list = players(h, e.mPlayer);
    for &p in &list {
        if h.read(EE_SCENARIO_READ_PLAYER_EXISTS, p, 0) == 0 || w(h, WorldOp::PlayerIsHuman, &[p as i64]) != 0 {
            continue;
        }
        for write in &writes {
            w(
                h,
                WorldOp::AiStore,
                &[
                    p as i64,
                    write.kind as i64,
                    write.field as i64,
                    write.long_value as i64,
                    write.float_value.to_bits() as i64,
                ],
            );
        }
        if deferred {
            let id = h.read(EE_SCENARIO_READ_PLAYER_ID, p, 0);
            w(h, WorldOp::AddPendingPlayer, &[id + 6]);
        }
    }
}

/// Set Favorite Units: the air (`mObject`), land (`mIntValue1`) and sea (`mIntValue2`) unit types, each only when the
/// class is a moving unit of that kind (air and sea ones must attack).
fn set_favorite_units<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    for p in computer_players_lazy(h, e) {
        let air = w(h, WorldOp::Class, &[e.mObject as i64]);
        if air & EE_SCENARIO_CLASS_EXISTS != 0
            && air & EE_SCENARIO_CLASS_AIR != 0
            && air & (EE_SCENARIO_CLASS_PROJECTILE | EE_SCENARIO_CLASS_LAND_BUILDING) == 0
            && air & EE_SCENARIO_CLASS_ATTACKS != 0
            && air & EE_SCENARIO_CLASS_MOVES != 0
        {
            w(h, WorldOp::AiFavorite, &[p, 0, e.mObject as i64]);
        }
        let land = w(h, WorldOp::Class, &[e.mIntValue1 as i64]);
        if land & EE_SCENARIO_CLASS_EXISTS != 0
            && land & EE_SCENARIO_CLASS_SEA == 0
            && (land & EE_SCENARIO_CLASS_AIR == 0 || land & EE_SCENARIO_CLASS_FLIES_OVER != 0)
            && land & (EE_SCENARIO_CLASS_PROJECTILE | EE_SCENARIO_CLASS_LAND_BUILDING) == 0
            && land & EE_SCENARIO_CLASS_MOVES != 0
            && land & EE_SCENARIO_CLASS_NOT_LAND == 0
        {
            w(h, WorldOp::AiFavorite, &[p, 1, e.mIntValue1 as i64]);
        }
        let sea = w(h, WorldOp::Class, &[e.mIntValue2 as i64]);
        if sea & EE_SCENARIO_CLASS_EXISTS != 0
            && sea & EE_SCENARIO_CLASS_SEA != 0
            && sea & EE_SCENARIO_CLASS_PROJECTILE == 0
            && sea & EE_SCENARIO_CLASS_MOVES != 0
            && sea & EE_SCENARIO_CLASS_ATTACKS != 0
        {
            w(h, WorldOp::AiFavorite, &[p, 2, e.mIntValue2 as i64]);
        }
    }
}

/// The computer players of the effect's player choice (each tested when the loop reaches it, as the original did:
/// the tests only read).
fn computer_players_lazy<H: Host>(h: &mut H, e: &EeScenarioEffectFields) -> Vec<i64> {
    computer_players(h, e.mPlayer).into_iter().map(|p| p as i64).collect()
}

/// `0.02f`: a zoom step.
const ZOOM_STEP: f32 = 0.02;
/// No point yet (`GE3DPoint(-10000, 0, 0)`).
const NO_POINT: (f32, f32, f32) = (-10000.0, 0.0, 0.0);

/// Script-Camera: along an object's camera-object units, else from the start area or unit to the end area or unit
/// over `mIntValue1`, at zoom level `mIntValue2`.
pub fn script_camera<H: Host>(h: &mut H, e: &EeScenarioEffectFields) {
    let exists_object =
        |h: &mut H, o: u32| h.read(crate::scenario::host::EE_SCENARIO_READ_OBJECT_EXISTS, o as i32, 0) != 0;
    let start_object = exists_object(h, e.mTargetObject);
    let end_object = exists_object(h, e.mLocationObject);
    let duration = e.mIntValue1 as i64;
    let mut zoom = e.mIntValue2 as i64 as i32;
    let start_is_area = e.mUsesTargetArea;
    let flags = e.mIsAttack as i64 | (e.mUsesFavorites as i64) << 1;
    w(h, WorldOp::CameraReset, &[]);
    if !start_is_area
        && start_object
        && e.mTargetObject != 0
        && !e.mUsesLocationArea
        && end_object
        && e.mLocationObject != 0
        && e.mLocationObject == e.mTargetObject
    {
        evaluate(h, e.mLocationObject);
        let n = count(h, e.mLocationObject);
        let units: Vec<i64> = (0..n).map(|i| unit_at(h, e.mLocationObject, i)).collect();
        let mut all = true;
        for &id in &units {
            if !exists(h, id) || unit(h, id, EE_SCENARIO_UV_TYPE) != EE_SCENARIO_K_TYPE_CAMERA_OBJECT {
                all = false;
            }
        }
        if all {
            w(h, WorldOp::CameraTurnReset, &[]);
            if zoom != 0 {
                let level = zoom.wrapping_sub(1) as f32 * ZOOM_STEP - 1.0;
                w(h, WorldOp::CameraZoom, &[bits(if level > 0.0 { level } else { 0.0 })]);
            }
            for (j, &id) in units.iter().enumerate() {
                let step = if units.len() == 1 || j != 0 { duration } else { 0 };
                w(h, WorldOp::CameraKey, &[id, step]);
            }
            w(h, WorldOp::CameraStart, &[]);
            return;
        }
    }
    let mut end_unit = -1;
    let mut start_unit = -1;
    let mut end = NO_POINT;
    let mut start = NO_POINT;
    let first_unit = |h: &mut H, o: u32| -> i64 {
        evaluate(h, o);
        if count(h, o) != 0 {
            let id = unit_at(h, o, 0);
            if exists(h, id) {
                return id;
            }
        }
        -1
    };
    if e.mUsesLocationArea {
        if let Some(p) = area_point(h, e.mLocationArea) {
            end = p;
        }
    } else if end_object && e.mLocationObject != 0 {
        end_unit = first_unit(h, e.mLocationObject);
    }
    if !start_is_area {
        if start_object && e.mTargetObject != 0 {
            start_unit = first_unit(h, e.mTargetObject);
        }
    } else if let Some(p) = area_point(h, e.mTargetArea) {
        start = p;
    }
    let level = if zoom == 0 {
        -1.1f32
    } else {
        zoom = zoom.wrapping_sub(1);
        let level = zoom as f32 * ZOOM_STEP - 1.0;
        w(h, WorldOp::CameraMode, &[]);
        level
    };
    for (which, p) in [(0, end), (1, start)] {
        w(h, WorldOp::CameraPoint, &[which, bits(p.0), bits(p.1), bits(p.2)]);
    }
    w(h, WorldOp::CameraMove, &[end_unit, start_unit, flags, duration, bits(level)]);
}

/// A set, on-map area's centre tile as a camera point (its middle, at the tile's height), `None` for no map tile.
/// (The original read through a missing area; none gives no point.)
fn area_point<H: Host>(h: &mut H, area: u32) -> Option<(f32, f32, f32)> {
    if !area_usable(h, area) {
        return None;
    }
    let (x, y) = unpack(w(h, WorldOp::AreaCenter, &[area as i64]));
    let height = w(h, WorldOp::TileHeight, &[x, y]);
    (height >= 0).then(|| (x as i32 as f32 + 0.5, y as i32 as f32 + 0.5, f32::from_bits(height as u32)))
}

#[cfg(test)]
#[path = "effect_tests.rs"]
mod tests;
