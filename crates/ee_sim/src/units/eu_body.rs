//! `EEUnit`'s bodies over its C++ statements (the units' lane, round 7; were EEUnit.cpp): `MoveTo`, `Kill`,
//! `CanGather`, `FindAreaTile`, `GetNearestFootprintTile`, `SetHitPoints`, `DepleteResource`.
//! [`EuHost::eu`] runs the original statements in order. `unit` is the unit handle,
//! `a` an object (0 denotes the unit itself where noted), and `b`, `c` are values.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::eu_hit::*;

// ---- the statements (`op`; the answer), after eu_hit.rs's
/// `mTile`
pub const EE_UNITS_EU_TILE: i32 = 101;
/// `mPlayer->RemoveOffMapUnit(this)`
pub const EE_UNITS_EU_REMOVE_OFF_MAP: i32 = 103;
/// `ee_units_uu_cloaked_enemy(this, gWorld.GetCurrentPlayer())`
pub const EE_UNITS_EU_CLOAKED_ENEMY: i32 = 106;
/// `IsFoundation()`
pub const EE_UNITS_EU_IS_FOUNDATION: i32 = 107;
/// `gMiniMap->MoveUnit(this, mTileX, mTileY, b, c)`
pub const EE_UNITS_EU_MINIMAP_MOVE: i32 = 108;
/// `mUnitClass->mIsInactive`
pub const EE_UNITS_EU_CLASS_INACTIVE: i32 = 127;
/// `gWorld.ActivateUnit(mComplexUnit)`
pub const EE_UNITS_EU_ACTIVATE_COMPLEX: i32 = 128;
/// `SightOff(mTileX, mTileY)`
pub const EE_UNITS_EU_SIGHT_OFF_HERE: i32 = 130;
/// `gDoppelgangerManager.GetDoppelganger((EETile*)a, this, mPlayer->mPlayerID) != NULL`
pub const EE_UNITS_EU_HAS_DOPPELGANGER: i32 = 131;
/// `gDoppelgangerManager.TileShown((EETile*)a, mTileX, mTileY, mPlayer)`
pub const EE_UNITS_EU_DOPPELGANGER_TILE_SHOWN: i32 = 132;
/// `mUnitClass->mDeathEffect != NULL`
pub const EE_UNITS_EU_HAS_DEATH_EFFECT: i32 = 133;
/// `gEffectManager->CreateUnitEffect(this, mUnitClass->mDeathEffect, NULL, 0, 0, 0)`
pub const EE_UNITS_EU_DEATH_EFFECT: i32 = 134;
/// `mStats->mDeathSound != NULL`
pub const EE_UNITS_EU_HAS_DEATH_SOUND: i32 = 135;
/// `mUnitClass->GetSoundParameters(this, mStats->mDeathSound, the floats a: volume, pan, pitch)`
pub const EE_UNITS_EU_DEATH_SOUND_PARAMETERS: i32 = 136;
/// `gSoundManager->Play(the death sound's mSampleID, the floats a, its mLooping, NULL)`
pub const EE_UNITS_EU_DEATH_SOUND_PLAY: i32 = 137;
/// `mResourceAmount = b`
pub const EE_UNITS_EU_SET_RESOURCE_AMOUNT: i32 = 138;
/// `SightOn(mTileX, mTileY)`
pub const EE_UNITS_EU_SIGHT_ON_HERE: i32 = 139;
/// `gWorld.mCameraControl.mUnitA == this` (b 0) / `mUnitB` (b 1)
pub const EE_UNITS_EU_CAMERA_UNIT_IS_THIS: i32 = 140;
/// `gWorld.mCameraControl.ClearUnitA()`
pub const EE_UNITS_EU_CLEAR_CAMERA_UNIT: i32 = 141;
/// `gWorld.mCameraControl.ClearUnitB()`
pub const EE_UNITS_EU_CLEAR_CAMERA_UNIT_B: i32 = 167;
/// `mPlayer->UnitTaken(this, b != 0)`
pub const EE_UNITS_EU_UNIT_TAKEN: i32 = 142;
/// `mTileNode != NULL`
pub const EE_UNITS_EU_HAS_TILE_NODE: i32 = 162;
/// `mPlayer->KillUnit(this, false)`
pub const EE_UNITS_EU_KILL_UNIT: i32 = 163;
/// `mResourceAmount -= b`
pub const EE_UNITS_EU_TAKE_RESOURCE: i32 = 164;
/// `mResourceAmount`
pub const EE_UNITS_EU_RESOURCE_AMOUNT: i32 = 165;

/// the off-map tile
pub(super) const OFF_MAP: i64 = -10000;
/// `kUnitTypeFarm`, `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`, `kUnitCategoryNaval`,
/// `kUnitCategoryResource`
const UNIT_TYPE_FARM: i64 = 0x2a;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
const CATEGORY_NAVAL: i64 = 4;
const CATEGORY_RESOURCE: i64 = 1;
/// `kResourceAny`, the resources' end
const RESOURCE_ANY: i64 = 1;
const RESOURCES_END: i64 = 7;
/// `kTerrainDeepWater`
const TERRAIN_DEEP_WATER: i64 = 1;

struct S<'h, H: EuHost + ?Sized> {
    h: &'h mut H,
    unit: u64,
}

impl<H: EuHost + ?Sized> S<'_, H> {
    fn q(&mut self, op: i32) -> i64 {
        self.h.eu(op, self.unit, 0, 0, 0)
    }
    fn qa(&mut self, op: i32, a: u64) -> i64 {
        self.h.eu(op, self.unit, a, 0, 0)
    }
    fn qb(&mut self, op: i32, b: i64) -> i64 {
        self.h.eu(op, self.unit, 0, b, 0)
    }
    fn qbc(&mut self, op: i32, b: i64, c: i64) -> i64 {
        self.h.eu(op, self.unit, 0, b, c)
    }
    fn yes(&mut self, op: i32) -> bool {
        self.q(op) != 0
    }
}

/// Read together before any off-map, visibility or movement callback.
#[derive(Default, Debug, PartialEq)]
pub struct MoveOrigin {
    pub coords: (i64, i64),
    pub regions: u64,
    pub on_tile: bool,
    pub complex: bool,
}

impl MoveOrigin {
    pub(super) fn read(world: &crate::World, unit: &crate::world::Unit) -> Self {
        let map = world.map();
        Self {
            coords: (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY)),
            regions: map.map_or(0, |m| m.unit_regions_handle() as u64),
            on_tile: unit.rts.mTile.and_then(|pos| map?.tile_at_pos(pos)).is_some(),
            complex: world.units().handle_of_opt(unit.unit.mComplexUnit) != 0,
        }
    }
}

/// Marking and coordinate writes are consecutive. The map tile itself is
/// resolved later, after the original hidden-unit check.
pub(super) fn set_moved_coordinates(unit: &mut crate::world::Unit, (x, y): (i64, i64)) {
    const HIDDEN_FLAG_MOVED: u8 = 16;
    unit.hidden_flags.fetch_or(HIDDEN_FLAG_MOVED, std::sync::atomic::Ordering::Relaxed);
    unit.rts.mTileY = y as i32;
    unit.rts.mTileX = x as i32;
}

/// Each phase releases its world borrow before a callback can reenter movement.
pub(super) trait Relocation {
    fn prepare(&mut self, origin: &MoveOrigin, to: (i64, i64));
    fn leave(&mut self, origin: &MoveOrigin, to: (i64, i64)) -> bool;
    fn relocate(&mut self, to: (i64, i64)) -> Option<bool>;
    fn enter(&mut self, origin: &MoveOrigin, to: (i64, i64), same_region: bool);
    fn resort(&mut self);
}

pub(super) fn within_region((ox, oy): (i64, i64), (x, y): (i64, i64), size: i32) -> bool {
    (ox as i32).wrapping_div(size) == (x as i32).wrapping_div(size)
        && (oy as i32).wrapping_div(size) == (y as i32).wrapping_div(size)
}

fn move_to(h: &mut impl Relocation, origin: MoveOrigin, to: (i64, i64), update: bool) {
    if origin.coords == to {
        return;
    }
    let same_region = if update {
        h.prepare(&origin, to);
        h.leave(&origin, to)
    } else {
        false
    };
    let Some(on_tile) = h.relocate(to) else { return };
    if !update {
        return;
    }
    if on_tile {
        h.enter(&origin, to, same_region)
    }
    if (origin.on_tile || origin.coords.0 == OFF_MAP) && origin.coords.0 != to.0 {
        h.resort()
    }
}

/// `Kill(killed, keep_research, other)`: sight and doppelgangers updated, a simple unit's death effect and sound,
/// farms and citizens emptied, off the minimap and the camera, a simple unit reported lost.
pub fn kill<H: EuHost + ?Sized>(h: &mut H, unit: u64, killed: bool, keep_research: bool, other: bool) {
    let s = &mut S { h, unit };
    let tile = s.q(EE_UNITS_EU_TILE) as u64;
    if s.q(EE_UNITS_EU_HIT_POINTS) == 0 {
        return;
    }
    if s.qa(EE_UNITS_EU_TILE_X, 0) == OFF_MAP {
        s.q(EE_UNITS_EU_REMOVE_OFF_MAP);
    }
    s.q(EE_UNITS_EU_SIGHT_OFF_HERE);
    if s.yes(EE_UNITS_EU_IS_FOUNDATION) && s.qa(EE_UNITS_EU_HAS_DOPPELGANGER, tile) != 0 {
        s.qa(EE_UNITS_EU_DOPPELGANGER_TILE_SHOWN, tile);
    }
    s.qb(EE_UNITS_EU_SET_HIT_POINTS, 0);
    let complex = s.q(EE_UNITS_EU_COMPLEX);
    if complex == 0 && killed {
        if s.yes(EE_UNITS_EU_HAS_DEATH_EFFECT) {
            s.q(EE_UNITS_EU_DEATH_EFFECT);
        }
        if s.yes(EE_UNITS_EU_HAS_DEATH_SOUND) {
            // volume, pan, pitch (units round 14: the body's, was a C++ scratch static)
            let mut sound = [0.0f32; 3];
            s.h.death_sound_parameters(s.unit, &mut sound);
            s.h.eu(
                EE_UNITS_EU_DEATH_SOUND_PLAY,
                s.unit,
                u64::from(sound[0].to_bits()),
                i64::from(sound[1].to_bits()),
                i64::from(sound[2].to_bits()),
            );
        }
    }
    let category = s.q(EE_UNITS_EU_CATEGORY);
    if s.q(EE_UNITS_EU_UNIT_TYPE) == UNIT_TYPE_FARM
        || category == CATEGORY_LAND_CITIZEN
        || category == CATEGORY_NAVAL_CITIZEN
    {
        s.qb(EE_UNITS_EU_SET_RESOURCE_AMOUNT, 0);
    }
    s.q(EE_UNITS_EU_SIGHT_ON_HERE);
    if !s.yes(EE_UNITS_EU_CLOAKED_ENEMY) {
        s.qbc(EE_UNITS_EU_MINIMAP_MOVE, OFF_MAP, OFF_MAP);
    }
    for camera in 0..2 {
        if s.qb(EE_UNITS_EU_CAMERA_UNIT_IS_THIS, camera) != 0 {
            s.q(if camera == 0 { EE_UNITS_EU_CLEAR_CAMERA_UNIT } else { EE_UNITS_EU_CLEAR_CAMERA_UNIT_B });
        }
    }
    if complex == 0 {
        s.qb(EE_UNITS_EU_UNIT_TAKEN, i64::from(keep_research | other));
    }
}

/// All gather decisions are reads. Keep the source, target, classes and
/// players in the same world borrow, including the staged owner handles.
fn can_gather(
    world: &crate::World,
    unit: &crate::world::Unit,
    category: i64,
    target: &crate::world::Unit,
    (x, y): (i64, i64),
    (visible, ignore_amount): (bool, bool),
) -> bool {
    use crate::units::rec::player_handle_in;
    let player = unit.rts.mPlayer.and_then(|id| world.player(id));
    if !visible {
        if crate::world::WorldView::from_world(world).is_none_or(|w| w.rts().get().mMap.is_null()) {
            return false;
        }
        let tile = world.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32)));
        if !tile.zip(player).is_some_and(|(t, p)| t.visibility(p.raw_id() as usize) > 0 || p.rts.mSeesAll) {
            return false;
        }
    }
    let stats = |u: &crate::world::Unit| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    let kind = i64::from(target.unit.mResourceType);
    if stats(unit).is_none_or(|s| s.fields.mCarryAmount <= 0)
        || (!ignore_amount && target.unit.mResourceAmount <= 0)
        || kind <= RESOURCE_ANY
        || kind >= RESOURCES_END
    {
        return false;
    }

    let class = target.unit.mUnitClass.and_then(|id| world.class(id));
    let target_category = class.map_or(0, |c| i64::from(c.fields.mCategory));
    let same_player = player_handle_in(world, unit.rts.mPlayer) == player_handle_in(world, target.rts.mPlayer);
    let enemy = || {
        !same_player
            && player
                .zip(target.rts.mPlayer.and_then(|id| world.player(id)))
                .is_some_and(|(mine, theirs)| mine.saved.mEnemies[theirs.raw_id() as usize] != 0)
    };
    match category {
        CATEGORY_LAND_CITIZEN if class.is_some_and(|c| i64::from(c.fields.mUnitType) == UNIT_TYPE_FARM) => {
            same_player
                && target.unit.mComplexUnit.and_then(|id| world.units().get(id)).is_some_and(|cx| cx.complex.mIsBuilt)
                && stats(target).is_some_and(|s| target.unit.mHitPoints == s.fields.mMaxHitPoints)
        }
        CATEGORY_LAND_CITIZEN => {
            let tile = target.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos));
            !tile.is_some_and(|t| i64::from(t.terrain_type()) == TERRAIN_DEEP_WATER)
                && !matches!(target_category, CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
                && (enemy() || target.unit.mHitPoints == 0)
        }
        CATEGORY_NAVAL_CITIZEN => target_category == CATEGORY_NAVAL && enemy(),
        _ => false,
    }
}

/// Find the first matching continent tile in column-major order. The original
/// tile is also the fallback when the footprint lies outside the map.
fn find_area_tile(
    origin: (i64, i64),
    size: i64,
    range: i64,
    bounds: (u32, u32),
    mut matches: impl FnMut(i32, i32) -> bool,
) -> (i64, i64) {
    let (tx, ty) = origin;
    if size > 1 && !matches(tx as i32, ty as i32) {
        for x in tx - range..tx + size + range {
            if x as u32 >= bounds.0 {
                continue;
            }
            for y in ty - range..ty + size + range {
                if (y as u32) < bounds.1 && matches(x as i32, y as i32) {
                    return (x, y);
                }
            }
        }
    }
    origin
}

/// GetNearestFootprintTile compares only edge tiles, keeping the first on ties.
fn nearest_footprint_tile((mx, my): (i32, i32), (tx, ty): (i32, i32), size: i32) -> (f32, i64, i64) {
    let squared = |x, y| {
        let dx = mx.wrapping_sub(x);
        let dy = my.wrapping_sub(y);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
    };
    let mut best = squared(tx, ty);
    let mut out = (i64::from(tx), i64::from(ty));
    if size <= 1 {
        return (best, out.0, out.1);
    }
    let mut x = tx;
    while x < tx + size {
        let mut y = ty;
        while y < ty + size {
            let distance = squared(x, y);
            if distance < best {
                best = distance;
                out = (i64::from(x), i64::from(y));
            }
            if x > tx && x < tx + size - 1 {
                y += size - 2;
            }
            y += 1;
        }
        x += 1;
    }
    (best, out.0, out.1)
}

/// `SetHitPoints(hit_points)`: the hit points; a dead unit of an inactive class activated; the icon bar refreshed
/// if the unit is selected.
pub fn set_hit_points<H: EuHost + ?Sized>(h: &mut H, unit: u64, hit_points: i64) {
    let s = &mut S { h, unit };
    if s.q(EE_UNITS_EU_HIT_POINTS) != hit_points {
        s.qb(EE_UNITS_EU_SET_HIT_POINTS, hit_points);
    }
    if s.yes(EE_UNITS_EU_CLASS_INACTIVE) && s.q(EE_UNITS_EU_HIT_POINTS) <= 0 && s.q(EE_UNITS_EU_COMPLEX) != 0 {
        s.q(EE_UNITS_EU_ACTIVATE_COMPLEX);
    }
    if s.yes(EE_UNITS_EU_HAS_TILE_NODE) && s.yes(EE_UNITS_EU_IS_CURRENT_PLAYER) && s.yes(EE_UNITS_EU_SELECTED) {
        s.q(EE_UNITS_EU_POST_424);
    }
}

/// `DepleteResource(amount)`: the amount taken from the resource; an exhausted resource unit leaves the minimap and
/// the game.
pub fn deplete_resource<H: EuHost + ?Sized>(h: &mut H, unit: u64, amount: i64) {
    let s = &mut S { h, unit };
    s.qb(EE_UNITS_EU_TAKE_RESOURCE, amount);
    if s.q(EE_UNITS_EU_RESOURCE_AMOUNT) > 0 {
        return;
    }
    s.qb(EE_UNITS_EU_SET_RESOURCE_AMOUNT, 0);
    if s.q(EE_UNITS_EU_CATEGORY) != CATEGORY_RESOURCE {
        return;
    }
    if !s.yes(EE_UNITS_EU_CLOAKED_ENEMY) {
        s.qbc(EE_UNITS_EU_MINIMAP_MOVE, OFF_MAP, OFF_MAP);
    }
    s.qb(EE_UNITS_EU_UNIT_TAKEN, 0);
    s.q(EE_UNITS_EU_KILL_UNIT);
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::eu_hit::game::Game;
    use std::os::raw::c_void;

    pub fn move_to(unit: u64, (x, y): (i64, i64), update: bool) {
        let origin = crate::units::host_fwd::with_world_unit(unit, MoveOrigin::read).unwrap_or_default();
        super::move_to(&mut crate::units::cu_fwd_view::MovingUnit(unit), origin, (x, y), update)
    }
    pub fn set_hit_points(unit: u64, points: i64) {
        super::set_hit_points(&mut Game::default(), unit, points)
    }
    pub(crate) fn kill(unit: u64, killed: bool, keep_research: bool, other: bool) {
        super::kill(&mut Game::default(), unit, killed, keep_research, other)
    }
    pub(crate) fn deplete_resource(unit: u64, amount: i64) {
        super::deplete_resource(&mut Game::default(), unit, amount)
    }

    /// Safe internal entry for `EEUnit::CanGather`.
    pub(crate) fn run_can_gather(units: (u64, u64), tile: (i64, i64), flags: (bool, bool)) -> bool {
        crate::units::rec::with_unit_and_class(units.0, |world, unit, class| {
            let target = if units.1 == 0 { Some(unit) } else { crate::units::rec::unit_in(world, units.1) };
            target.is_some_and(|target| {
                can_gather(world, unit, class.map_or(0, |c| i64::from(c.fields.mCategory)), target, tile, flags)
            })
        })
        .unwrap_or(false)
    }

    /// `EEUnit::CanGather(other, x, y, visible, ignore_amount)` on `unit`.
    ///
    /// # Safety
    /// `unit` and `other` are live `EEUnit`s, on the simulation thread.
    pub fn ee_units_eu_can_gather(
        unit: *mut c_void,
        other: *mut c_void,
        x: i64,
        y: i64,
        visible: u8,
        ignore: u8,
    ) -> u8 {
        u8::from(run_can_gather((unit as usize as u64, other as usize as u64), (x, y), (visible != 0, ignore != 0)))
    }

    pub(crate) fn area_tile(unit: u64, land: bool, range: i64) -> (i64, i64) {
        let (origin, size) = crate::units::rec::with_unit_and_class(unit, |_, u, class| {
            ((i64::from(u.rts.mTileX), i64::from(u.rts.mTileY)), class.map_or(0, |c| c.fields.mTileSize as i64))
        })
        .unwrap_or_default();
        let cm = crate::units::host_fwd::cm();
        find_area_tile(origin, size, range, (cm.width as u32, cm.height as u32), |x, y| {
            let continent = cm.continent_at(x, y);
            continent != 0
                && i64::from(crate::astar::objects::with_continent(continent, |c| c.category).unwrap_or(0))
                    == i64::from(land)
        })
    }

    fn nearest_tile(unit: u64, other: u64) -> (f32, i64, i64) {
        let coords = |u: &crate::world::Unit| (i32::from(u.rts.mTileX), i32::from(u.rts.mTileY));
        let source = crate::units::rec::with_unit(unit, coords).unwrap_or_default();
        let (target, size) =
            crate::units::rec::with_unit_and_class(if other == 0 { unit } else { other }, |_, u, class| {
                (coords(u), class.map_or(0, |c| c.fields.mTileSize as i32))
            })
            .unwrap_or_default();
        nearest_footprint_tile(source, target, size)
    }

    /// Safe internal entry for `ee_units_eu_nearest_footprint_tile`.
    pub(crate) fn run_nearest_footprint_tile(unit: u64, other: u64) -> (i32, i32) {
        let (_, x, y) = nearest_tile(unit, other);
        (x as i32, y as i32)
    }

    /// `EEUnit::GetNearestFootprintTile(other, out_x, out_y)` on `unit`: the squared distance, the tile written.
    pub fn ee_units_eu_nearest_footprint_tile(unit: u64, other: u64, out_x: &mut i32, out_y: &mut i32) -> f32 {
        let (d, x, y) = nearest_tile(unit, other);
        *out_x = x as i32;
        *out_y = y as i32;
        d
    }
}

#[cfg(test)]
#[path = "eu_body_tests.rs"]
mod tests;
