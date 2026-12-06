//! The class host's plain statements over the world views (the units' lane, round 13): each `EE_UNITS_UC_*`
//! statement that reads or stores one member of a Rust record (the class's `EeUnitsUnitClassFields` and
//! `EeUnitsUnitClassLinks`, the db row's `DbUnitClass`, the unit's records, its stats', its player's, its tile's,
//! the world's and the physics'), or that calls a Rust function, answered here before the C++ host is asked. Their
//! cases left EEUnitClass.cpp's `ee_units_uc_host`. Every `UcHost` of the game (the class host's and the kinds'
//! hosts', whose own cases never take an `EE_UNITS_UC_*` value) asks [`uc_view`] first.
//!
//! The conversions are the C++ returns': a `long` sign-extends, an `unsigned long` zero-extends, a bool is 0 or 1,
//! a pointer is its address, a float goes out in `f`.

#![cfg(not(test))]
// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::uc_anim::*;
use crate::units::uc_body::*;
use crate::units::uc_class::*;
use crate::units::uc_create::*;
use crate::units::uc_media::*;
use crate::units::uc_produce::*;
use crate::units::uc_rest::*;
use crate::world::layout::layout;
use crate::world::unit_class_fields::{EeUnitsUnitClassFields, EeUnitsUnitClassLinks};
use crate::world::unit_fields::EeUnitsComplexUnitFields;
use crate::world::view::{ClassView, PlayerView, Record, TileView, UnitView, WorldRead, WorldView};
use ee_data::tables::DbUnitClass;

/// `EEUnitClass`'s links record.
pub(crate) fn links<'t>(class: &ClassView<'t>) -> Record<'t, EeUnitsUnitClassLinks> {
    Record::from_ref(class.links())
}

/// The pointer member at `object + offset` (0 for no object).
///
/// # Safety
/// `object` is 0 or a live object with a pointer member there.
pub(crate) unsafe fn word(object: u64, offset: u64) -> u64 {
    if object == 0 {
        return 0;
    }
    // SAFETY: the caller's contract
    unsafe { std::ptr::read(std::ptr::with_exposed_provenance::<usize>(object as usize + offset as usize)) as u64 }
}

/// A complex unit's record, for a store.
pub(crate) fn complex_mut(u: &UnitView<'_>) -> *mut EeUnitsComplexUnitFields {
    u.complex().ptr().cast_mut()
}

/// A class's record, for a store.
pub(crate) fn class_mut(c: &ClassView<'_>) -> *mut EeUnitsUnitClassFields {
    c.fields().ptr().cast_mut()
}

/// A class's pointer members, for a store.
pub(crate) fn links_mut(c: &ClassView<'_>) -> *mut EeUnitsUnitClassLinks {
    links(c).ptr().cast_mut()
}

/// Mutates a class's `EeUnitsUnitClassLinks` record in place.
fn with_links_mut<R>(c: &ClassView<'_>, f: impl FnOnce(&mut EeUnitsUnitClassLinks) -> R) -> R {
    // SAFETY: live class under simulation thread ownership
    f(unsafe { &mut *links_mut(c) })
}

/// Mutates a class's `EeUnitsUnitClassFields` record in place.
fn with_class_mut<R>(c: &ClassView<'_>, f: impl FnOnce(&mut EeUnitsUnitClassFields) -> R) -> R {
    // SAFETY: live class under simulation thread ownership
    f(unsafe { &mut *class_mut(c) })
}

/// `gPhysics->mRandom.Generate()` (units round 14: the generator's registered place in the physics).
pub(crate) fn physics_generate() -> f32 {
    let l = layout();
    // SAFETY: the registered address of the `gPhysics` pointer variable; the live physics' generator
    unsafe {
        let physics = word(l.physics_pointer, 0);
        let random = std::ptr::with_exposed_provenance_mut::<ee_base::random::EeURandom>(
            physics as usize + l.physics_random as usize,
        );
        ee_base::random::ee_urandom_generate(random)
    }
}

/// Reads `gPhysics`'s saved block (`EeUnitsPhysicsSaved`), if `gPhysics` is live.
pub(crate) fn physics_saved(world: &WorldView<'_>) -> Option<crate::units::physics_save::EeUnitsPhysicsSaved> {
    crate::units::rec::physics_saved(world)
}

/// `gPhysics->GetRandom(min, max)` (`long`s; ee_game rts/physics.rs `random_range` over the same generator; units
/// round 20: were EEGroup.cpp's `ee_units_host_random` and the active group host's `RANDOM`).
pub(crate) fn physics_random_range(min: i32, max: i32) -> i32 {
    let limit = max.wrapping_add(1);
    let value = physics_generate() * limit.wrapping_sub(min) as f32 + min as f32;
    let result = ee_base::math::um::lrintf(value) as i32;
    if result == limit {
        max
    } else {
        result
    }
}

/// `effect->mDetailLevel <= gEffectDetail` (a `long` with an `unsigned long`: unsigned) for a live effect.
pub(crate) fn effect_detailed(effect: u64) -> bool {
    let l = layout();
    let at = effect as usize
        + l.graphic_effect_fields as usize
        + std::mem::offset_of!(ee_data::tables::EeDataGraphicEffectFields, mDetailLevel);
    // SAFETY: a live effect's record member; the registered preference
    unsafe {
        let level = std::ptr::read(std::ptr::with_exposed_provenance::<i32>(at));
        level as u32 <= std::ptr::read(std::ptr::with_exposed_provenance::<u32>(l.effect_detail as usize))
    }
}

pub(crate) fn long(v: i32) -> i64 {
    v as i64
}

pub(crate) fn ulong(v: u32) -> i64 {
    v as u64 as i64
}

pub(crate) fn obj<T>(p: *mut T) -> i64 {
    p as usize as i64
}

/// The host a body's statements go to: the class host's, or a kind's (whose own statements are tried first).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Kind {
    Class,
    Air,
    Buildings,
    Ground,
    Kinds,
    People,
    Shots,
    Transports,
}

/// A statement's objects over one world read: the class, its unit and the object `a`.
pub(crate) struct Ctx<'t> {
    pub(crate) t: &'t WorldRead,
    pub(crate) class: u64,
    pub(crate) unit: u64,
    pub(crate) a: u64,
}

impl<'t> Ctx<'t> {
    pub(crate) fn cls(&self) -> Option<ClassView<'t>> {
        // SAFETY: the live class the C++ member handed over (the world held)
        unsafe { ClassView::of(self.t, self.class) }
    }
    pub(crate) fn u(&self) -> Option<UnitView<'t>> {
        crate::units::rec::unit_view(self.t, self.unit)
    }
    /// `a` as a unit
    pub(crate) fn o(&self) -> Option<UnitView<'t>> {
        crate::units::rec::unit_view(self.t, self.a)
    }
    /// `a` as a class
    pub(crate) fn oc(&self) -> Option<ClassView<'t>> {
        // SAFETY: the live class the body handed over
        unsafe { ClassView::of(self.t, self.a) }
    }
    /// `a` as a player
    pub(crate) fn op(&self) -> Option<PlayerView<'t>> {
        // SAFETY: the live player the body handed over
        unsafe { PlayerView::of(self.t, self.a) }
    }
    /// `a` as a tile
    pub(crate) fn ot(&self) -> Option<TileView<'t>> {
        // SAFETY: the live tile the body handed over
        unsafe { TileView::of(self.t, self.a) }
    }
    pub(crate) fn world(&self) -> Option<WorldView<'t>> {
        WorldView::global(self.t)
    }
    /// `gWorld.GetCurrentPlayer()`'s handle (`mPlayers[mCurrentPlayer]`)
    pub(crate) fn current_player(&self) -> Option<u64> {
        let w = self.world()?;
        Some(w.player(w.current_player_index() as usize).map_or(0, |p| p.handle()))
    }
}

/// `u->mPlayer->mAirTraffic[u->mUnitClass->mAirTrafficType - 1]` (an `EeUnitsAtc*`).
pub(crate) fn air_traffic(u: &UnitView<'_>) -> Option<u64> {
    let kind: i32 = u.class()?.unit_class().fields.mAirTrafficType;
    let atc = u.player()?.player().objects.mAirTraffic;
    Some(usize::try_from(kind as i64 - 1).ok().and_then(|i| atc.get(i).copied()).map_or(0, |p| p as u64))
}

/// `player->mAirTraffic[kind - 1]` (an `EeUnitsAtc*`) of a live player (its objects record).
pub(crate) fn player_atc(player: u64, kind: i64) -> u64 {
    // SAFETY: the live player's objects record: its air traffic pointer for the kind (1..4: an airport class's)
    let atc = unsafe { (*crate::world::player_fields::objects_of(player)).mAirTraffic };
    usize::try_from(kind - 1).ok().and_then(|i| atc.get(i).copied()).map_or(0, |p| p as u64)
}

/// The statement `op` of a body's host `kind` when it is a plain one (`class` the class, `unit` its unit, `a` an
/// object, `b` and `c` values, `f` floats in and out); None for the C++ host's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn uc_view(
    kind: Kind,
    op: i32,
    class: u64,
    unit: u64,
    a: u64,
    b: i64,
    c: i64,
    f: &mut [f32; 4],
) -> Option<i64> {
    if let Some(v) = shots(op, class, unit, b) {
        return Some(v);
    }
    // SAFETY: the class bodies run inside the C++ member that handed over its live class, unit and objects (the
    // world held); every handle below is one of those or a member of one
    let t = unsafe { WorldRead::begin() };
    let x = Ctx { t: &t, class, unit, a };
    if kind != Kind::Class {
        if let Some(v) = crate::units::uc_kind_view::kind_view(kind, &x, op, b, c, f) {
            return Some(v);
        }
    }
    if let Some(v) = crate::units::uc_fwd_view::fwd_view(kind, &x, op, b, c, f) {
        return Some(v);
    }
    if let Some(v) = crate::units::uc_scratch_view::scratch_view(&x, op, b, c, f) {
        return Some(v);
    }
    base(&x, op, b, c, f)
}

/// The shots' ActionChanged, Update and trigger tests of `class` on `unit` (`b` the event): their Rust bodies (units
/// round 21: were the class host's cases, EECombatShotStep and EECombatCondition).
fn shots(op: i32, class: u64, unit: u64, b: i64) -> Option<i64> {
    use crate::combat::cg_query::*;
    use crate::combat::goals::{EE_COMBAT_GOAL_MISSILE, EE_COMBAT_GOAL_PROJECTILE, EE_COMBAT_GOAL_TORPEDO};
    use crate::combat::shots::{
        shot_step_of, EE_COMBAT_SHOT_MISSILE, EE_COMBAT_SHOT_PROJECTILE, EE_COMBAT_SHOT_TORPEDO,
    };
    use crate::units::uck_kinds::*;
    let step = |kind: i32, update: bool, func: u32| {
        shot_step_of(kind, update, func, class, unit);
        Some(0)
    };
    let condition = |kind: i32| {
        let target = crate::combat::cg_query::cgq_shot_target(unit);
        Some(i64::from(crate::combat::cg_goal::ee_units_cg_condition(kind, unit, b as u32, target, 0, class)))
    };
    match op {
        EE_UNITS_UCK_MISSILE_ACTION_CHANGED => step(EE_COMBAT_SHOT_MISSILE, false, EE_COMBAT_SO_MISSILE_ACTION),
        EE_UNITS_UCK_PROJECTILE_ACTION_CHANGED => {
            step(EE_COMBAT_SHOT_PROJECTILE, false, EE_COMBAT_SO_PROJECTILE_ACTION)
        }
        EE_UNITS_UCK_TORPEDO_UPDATE => step(EE_COMBAT_SHOT_TORPEDO, true, EE_COMBAT_SO_TORPEDO_UPDATE),
        EE_UNITS_UCK_MISSILE_UPDATE => step(EE_COMBAT_SHOT_MISSILE, true, EE_COMBAT_SO_MISSILE_UPDATE),
        EE_UNITS_UCK_PROJECTILE_UPDATE | crate::units::ucs_shots::EE_UNITS_UCS_PROJECTILE_UPDATE => {
            step(EE_COMBAT_SHOT_PROJECTILE, true, EE_COMBAT_SO_PROJECTILE_UPDATE)
        }
        EE_UNITS_UCK_TORPEDO_CONDITION => condition(EE_COMBAT_GOAL_TORPEDO),
        EE_UNITS_UCK_MISSILE_CONDITION => condition(EE_COMBAT_GOAL_MISSILE),
        EE_UNITS_UCK_PROJECTILE_CONDITION => condition(EE_COMBAT_GOAL_PROJECTILE),
        _ => None,
    }
}

/// The class host's own statements.
fn base(x: &Ctx<'_>, op: i32, b: i64, c: i64, f: &mut [f32; 4]) -> Option<i64> {
    let (unit, a) = (x.unit, x.a);
    let t = x.t;
    let cls = || x.cls();
    let u = || x.u();
    let o = || x.o();
    let oc = || x.oc();
    let row = |p: u64| {
        // SAFETY: the dbobjects row the constructor / CreateUnitClasses handed over
        unsafe { &*std::ptr::with_exposed_provenance::<DbUnitClass>(p as usize) }
    };
    let world = || x.world();
    Some(match op {
        // the constructor's (the unit is the class's db row)
        // units round 17 (fork A): the math members are the record's
        EE_UNITS_UC_YAW_VELOCITY => {
            f[0] = crate::units::rec::with_unit(unit, |u| u.complex.mAngularVelocity.yaw)?;
            0
        }
        EE_UNITS_UC_SET_ORIENTATION => {
            crate::units::rec::with_unit_mut(a, |u| {
                u.complex.mOrientation = crate::units::uc_kind_view::orientation(f)
            })?;
            0
        }
        EE_UNITS_UC_SET_PHYSICS_MODEL => {
            with_links_mut(&cls()?, |l| l.mPhysicsModel = std::ptr::with_exposed_provenance_mut(a as usize));
            0
        }
        // `inPlayer->mPendingUnits.push_back(inUnit)`: the player's Rust list (player_lists.rs)
        EE_UNITS_UC_PENDING_PUSH => {
            let o = crate::world::player_fields::objects_of(a);
            // SAFETY: the live player the body was handed; its lists made by its constructors
            unsafe { (*(*o).mLists).lists[crate::units::player_lists::EE_UNITS_LISTS_PENDING as usize].push(b as u64) };
            0
        }
        EE_UNITS_UC_RECORD_ATTRIBUTES => i64::from(row(unit).mNumAttributes),
        EE_UNITS_UC_LOS_TOO_FAR => i64::from(row(unit).mLineOfSight > 32.0),
        EE_UNITS_UC_SET_EFFECT => {
            with_links_mut(&cls()?, |l| *l.effect_slot(b as usize) = std::ptr::with_exposed_provenance_mut(a as usize));
            0
        }
        EE_UNITS_UC_AI_SCRIPT => obj(cls()?.links().mAIScript),
        EE_UNITS_UC_CLASS_FILL => {
            // SAFETY: the class's record base, its db row and the fill's inputs (the constructor's)
            let filled = unsafe {
                let r = &*std::ptr::with_exposed_provenance::<ee_data::generated::specs_gen::records::EEUnitClassRecord>(
                    unit as usize,
                );
                let input = &*std::ptr::with_exposed_provenance::<
                    crate::units::unit_class_fields::EeUnitsUnitClassFillIn,
                >(a as usize);
                crate::units::unit_class_fields::fill(r, input)
            };
            with_class_mut(&cls()?, |f| *f = filled);
            0
        }
        // CreateUnitClasses' (a the row or the class)
        EE_UNITS_UC_RECORD_ENABLED => i64::from(row(a).mIsEnabled),
        EE_UNITS_UC_RECORD_TYPE => i64::from(row(a).mUnitType),
        EE_UNITS_UC_RECORD_CATEGORY => i64::from(row(a).mCategory),
        EE_UNITS_UC_RECORD_RELATED => i64::from(crate::world::unit_class_fields::record_related(row(a), b as usize)),
        EE_UNITS_UC_SET_RELATED => {
            let to = ClassView::by_index(t, c as usize).map_or(0, |k| k.handle());
            with_links_mut(&oc()?, |l| {
                *l.related_slot(b as usize) = std::ptr::with_exposed_provenance_mut(to as usize)
            });
            0
        }
        // Heal's
        EE_UNITS_UC_HEAL_EFFECT => obj(u()?.class()?.links().mHealEffect),
        EE_UNITS_UC_HEAL_HANDLE => i64::from(u()?.heal_effect()),
        EE_UNITS_UC_SET_HEAL_HANDLE => {
            crate::units::rec::with_unit_mut(unit, |u| u.complex.mHealEffect.mValue = b as u32)?;
            0
        }
        // ProduceUnit's (a a class or a unit)
        EE_UNITS_UC_CLASS_UNIT_TYPE => long(oc()?.unit_type() as u32 as i32),
        EE_UNITS_UC_CLASS_POPULATION_COST => long(oc()?.unit_class().fields.mWeight),
        EE_UNITS_UC_PRODUCER_TYPE => long(u()?.class()?.unit_type() as u32 as i32),
        EE_UNITS_UC_CLASS_CATEGORY | EE_UNITS_UC_CLASS_CATEGORY_FIELD => oc()?.category() as i64,
        EE_UNITS_UC_CLASS_AIR_TRAFFIC => long(oc()?.unit_class().fields.mAirTrafficType),
        EE_UNITS_UC_CLASS_WEIGHT => long(oc()?.unit_class().fields.mWeight),
        EE_UNITS_UC_TRANSPORT_CAPACITY => long(u()?.class()?.unit_class().fields.mTransportCapacity),
        EE_UNITS_UC_CARGO_ROOM => long(u()?.complex_fields().mCargoRoom),
        EE_UNITS_UC_PARATROOPER_BOMBER => i64::from(o()?.class()?.unit_class().fields.mIsParatrooperBomber),
        EE_UNITS_UC_CLASS_FAMILY => oc()?.family() as i64,
        EE_UNITS_UC_THIS_UNIT_TYPE => cls()?.unit_type() as i64,
        // round 9's bodies'
        EE_UNITS_UC_R_LINE_OF_SIGHT => {
            let u = u()?;
            let sight: f32 = u.stats()?.upgrade().fields.mLineOfSight;
            f[0] = sight + u.sight();
            0
        }
        EE_UNITS_UC_R_CRUISE_ALTITUDE => {
            f[0] = cls()?.unit_class().fields.mCruiseAltitude;
            0
        }
        EE_UNITS_UC_R_CATEGORY => cls()?.category() as i64,
        EE_UNITS_UC_R_CATEGORY_OF | EE_UNITS_UC_UNIT_CATEGORY => o()?.class()?.category() as i64,
        EE_UNITS_UC_R_LAUNCHER_CATEGORY => {
            // SAFETY: the unit's launcher class
            unsafe { ClassView::of(t, u()?.launcher_class_handle()) }?.category() as i64
        }
        EE_UNITS_UC_R_HEIGHT | EE_UNITS_UC_HEIGHT_FIELD => {
            f[0] = u()?.height();
            0
        }
        EE_UNITS_UC_R_HIGH_GROUND_BONUS => {
            f[0] = u()?.player()?.player().saved.mHighGroundBonus;
            0
        }
        EE_UNITS_UC_R_TILE_X_OF | EE_UNITS_UC_UNIT_TILE_X => o()?.tile_xy().0,
        EE_UNITS_UC_R_TILE_Y_OF | EE_UNITS_UC_UNIT_TILE_Y => o()?.tile_xy().1,
        EE_UNITS_UC_R_TILE_HEIGHT_OF => {
            f[0] = o()?.tile()?.height();
            0
        }
        EE_UNITS_UC_R_HAS_TILE_NODE => i64::from(o()?.has_tile_node()),
        EE_UNITS_UC_R_ORBITAL_COUNT => ulong(u()?.complex_fields().mNumOrbitals),
        EE_UNITS_UC_R_RTS_TILE_OF => o()?.tile().map_or(0, |k| k.handle() as i64),
        EE_UNITS_UC_R_TABLE_GET | EE_UNITS_UC_CLASS_AT => {
            ClassView::by_index(t, b as usize).map_or(0, |k| k.handle() as i64)
        }
        EE_UNITS_UC_R_CLASS_COUNT | EE_UNITS_UC_CLASS_COUNT => ClassView::count(t) as u32 as i64,
        EE_UNITS_UC_R_UNIT_REMOVED => with_class_mut(&cls()?, |p| {
            p.mNumUnits -= 1;
            long(p.mNumUnits)
        }),
        EE_UNITS_UC_NUM_UNITS_INC => {
            with_class_mut(&cls()?, |p| p.mNumUnits += 1);
            0
        }
        EE_UNITS_UC_R_ACTIVE_GROUP => u()?.active_group_handle() as i64,
        EE_UNITS_UC_R_STATS_INVERSE_VELOCITY => {
            f[0] = u()?.stats()?.upgrade().fields.mInverseMaxVelocity;
            0
        }
        EE_UNITS_UC_R_GROUP_INVERSE_VELOCITY => {
            // `EEActiveGroup::GetInverseMaxVelocity(unit)`: the group's when it moves together, else the unit's
            // stats' (units round 20: was EEGroup.cpp's)
            let g = crate::units::group_obj::fields_of(a);
            f[0] = if g.mMovesTogether { g.mInverseSpeed } else { u()?.stats()?.upgrade().fields.mInverseMaxVelocity };
            0
        }
        EE_UNITS_UC_R_CAMOUFLAGE_TIMER => ulong(u()?.complex_fields().mCamouflageTimer),
        EE_UNITS_UC_R_SET_CAMOUFLAGE_TIMER => {
            crate::units::rec::with_unit_mut(unit, |u| u.complex.mCamouflageTimer = b as u32)?;
            0
        }
        EE_UNITS_UC_R_NEXT_PART => o()?.next_part_handle() as i64,
        EE_UNITS_UC_R_PREVIOUS_PART => o()?.previous_part_handle() as i64,
        EE_UNITS_UC_R_TERRAIN_OF | EE_UNITS_UC_TILE_TERRAIN => x.ot()?.terrain_type(),
        EE_UNITS_UC_COMPLEX_OF => o()?.complex_unit_handle() as i64,
        EE_UNITS_UC_CONTAINER_OF => o()?.container_handle() as i64,
        EE_UNITS_UC_CLASS_DOMAINS => i64::from(oc()?.unit_class().fields.mDomains),
        EE_UNITS_UC_TILE_SIZE => cls()?.tile_size(),
        EE_UNITS_UC_CAN_GARRISON => i64::from(o()?.class()?.unit_class().fields.mCanGarrison),
        EE_UNITS_UC_ACTIVE_GOAL => o()?.active_goal_handle() as i64,
        EE_UNITS_UC_OUTER_SPHERE => {
            let r: f32 = o()?.class()?.unit_class().fields.mOuterCollisionSphere;
            i64::from(r.to_bits())
        }
        EE_UNITS_UC_GOAL_STATE => o()?.goal_handle() as i64,
        EE_UNITS_UC_CREATION_SOUND => obj(o()?.stats()?.links().mCreationSound),
        EE_UNITS_UC_PRODUCER_TILE_X | EE_UNITS_UC_TILE_X => u()?.tile_xy().0,
        EE_UNITS_UC_PRODUCER_TILE_Y => u()?.tile_xy().1,
        // UpdateBuilding's
        EE_UNITS_UC_DISABLED => i64::from(u()?.complex_fields().mIsDisabled),
        EE_UNITS_UC_HIT_POINTS | EE_UNITS_UC_GET_HIT_POINTS => u()?.hit_points(),
        EE_UNITS_UC_PRODUCTION_TIME => long(u()?.complex_fields().mProductionTime),
        EE_UNITS_UC_TICK_MS => world()?.tick_ms(),
        EE_UNITS_UC_INSTANT_BUILD => i64::from(u()?.player()?.player().fields.mInstantBuild),
        EE_UNITS_UC_COMMAND_KIND | EE_UNITS_UC_COMMAND_TYPE => i64::from(u()?.command_type()),
        EE_UNITS_UC_NEXT_PART => (if a != 0 { o() } else { u() })?.next_part_handle() as i64,
        // UpdateAnimal's
        EE_UNITS_UC_FRAME => u()?.model_frame() as i64,
        EE_UNITS_UC_HAS_PHYSICS_MODEL => i64::from(!cls()?.links().mPhysicsModel.is_null()),
        // RefreshSound's
        EE_UNITS_UC_HAS_SOUND => i64::from(!u()?.complex_fields().mSound.is_null()),
        EE_UNITS_UC_TICKS_DONE => ulong(physics_saved(&world()?)?.mNumTicksDone),
        EE_UNITS_UC_UNIT_ID => i64::from(u()?.id()),
        // CreateDeathUnit's
        EE_UNITS_UC_DEATH_SPAWN_CLASS => obj(cls()?.links().mDeathSpawnClass),
        EE_UNITS_UC_CONTAINER => u()?.container_handle() as i64,
        EE_UNITS_UC_LOCATION => {
            let p = o()?.location();
            f[..3].copy_from_slice(&p);
            0
        }
        EE_UNITS_UC_MUZZLE_FLASH => obj(o()?.class()?.links().mMuzzleFlashEffect),
        // the creations', launches' and deaths'
        EE_UNITS_UC_IS_COMPLEX => long(cls()?.unit_class().fields.mIsComplex),
        EE_UNITS_UC_PITCHES => i64::from(cls()?.unit_class().fields.mPitchesWithTerrain),
        EE_UNITS_UC_ROLLS => i64::from(cls()?.unit_class().fields.mRollsWithTerrain),
        EE_UNITS_UC_WORLD_MAP => world()?.map().map_or(0, |m| m.handle() as i64),
        EE_UNITS_UC_PLAYER_AT => world()?.player(b as usize).map_or(0, |p| p.handle() as i64),
        EE_UNITS_UC_ATTACHED_EFFECT => obj(cls()?.links().mAttachedEffect),
        EE_UNITS_UC_CLASS_TILE_SIZE => oc()?.tile_size(),
        EE_UNITS_UC_PLAYER_ID => i64::from(x.op()?.id()),
        EE_UNITS_UC_REMAINS_CLASS => obj(cls()?.links().mRemainsClass),
        EE_UNITS_UC_UNIT_PLAYER_ID => i64::from(u()?.player()?.id()),
        EE_UNITS_UC_PROJECTILE_CLASS => cls()?.projectile_class_handle() as i64,
        EE_UNITS_UC_CREATION_EFFECT => obj(cls()?.links().mCreationEffect),
        EE_UNITS_UC_VELOCITY_FIELD | EE_UNITS_UC_GET_VELOCITY => {
            f[0] = u()?.complex_fields().mVelocity;
            0
        }
        EE_UNITS_UC_SPECIAL_ATTACK => i64::from(u()?.complex_fields().mIsSpecialAttack),
        EE_UNITS_UC_HAS_SPECIAL_ATTACK => i64::from(cls()?.unit_class().fields.mHasSpecialAttack),
        EE_UNITS_UC_WEAPON_TAG => ulong(u()?.complex_fields().mWeaponTagPoint),
        EE_UNITS_UC_STATS_SCALE | EE_UNITS_UC_STATS_SCALE_FIELD => {
            f[0] = u()?.stats()?.scale();
            0
        }
        EE_UNITS_UC_CLEAR_SPECIAL => {
            crate::units::rec::with_unit_mut(unit, |u| u.complex.mIsSpecialAttack = false)?;
            0
        }
        EE_UNITS_UC_CLASS_OF => o()?.class().map_or(0, |k| k.handle() as i64),
        EE_UNITS_UC_TURRET_ANGLE => {
            let angles: *mut f32 = u()?.complex_fields().mTurretAngles;
            // SAFETY: the unit's turret angle b (one per turret part)
            f[0] = unsafe { *angles.add(b as usize) };
            0
        }
        EE_UNITS_UC_DEATH_CLASS => obj(cls()?.links().mDeathClass),
        EE_UNITS_UC_UNIT_TILE => u()?.tile().map_or(0, |k| k.handle() as i64),
        EE_UNITS_UC_DEATH_EFFECT => obj(cls()?.links().mDeathEffect),
        EE_UNITS_UC_DEATH_SOUND => obj(u()?.stats()?.links().mDeathSound),
        EE_UNITS_UC_UNIT_IS_WALL => i64::from(u()?.class()?.wall()),
        EE_UNITS_UC_COMPUTER_PLAYER => u()?.player()?.computer_player_handle() as i64,
        EE_UNITS_UC_GOAL_STATE_SELF => u()?.goal_handle() as i64,
        EE_UNITS_UC_CAN_FLY => i64::from(u()?.class()?.unit_class().fields.mCanFly),
        EE_UNITS_UC_TILE_HEIGHT => {
            f[0] = u()?.tile()?.height();
            0
        }
        // the per-tick bodies'
        EE_UNITS_UC_ANIMATION => ulong(u()?.complex_fields().mAnimation),
        EE_UNITS_UC_PAUSED => i64::from(u()?.complex_fields().mIsAnimationPaused),
        EE_UNITS_UC_CAN_FIRE_OVER_WALLS => i64::from(u()?.stats()?.upgrade().fields.mCanFireOverWalls),
        EE_UNITS_UC_ANIMATION_TIME => ulong(u()?.complex_fields().mAnimationTime),
        EE_UNITS_UC_MAX_VELOCITY => {
            f[0] = cls()?.unit_class().fields.mMaxVelocity;
            0
        }
        EE_UNITS_UC_MAX_ANGULAR_VELOCITY => {
            f[0] = cls()?.unit_class().fields.mMaxAngularVelocity;
            0
        }
        EE_UNITS_UC_SOUND_INSTANCE => obj(u()?.complex_fields().mSound),
        EE_UNITS_UC_IS_HORSE => i64::from(cls()?.unit_class().fields.mIsHorse),
        EE_UNITS_UC_FRACTION => {
            f[0] = u()?.complex_fields().mAnimationFraction;
            0
        }
        EE_UNITS_UC_SET_FRACTION => {
            crate::units::rec::with_unit_mut(unit, |u| u.complex.mAnimationFraction = f[0])?;
            0
        }
        EE_UNITS_UC_TURRET_RATE => {
            f[0] = u()?.stats()?.upgrade().fields.mTurretMaxAngularVelocity;
            0
        }
        EE_UNITS_UC_TICK_SECONDS => {
            f[0] = physics_saved(&world()?)?.mTickSeconds;
            0
        }
        EE_UNITS_UC_TRAIL_TIMER => long(u()?.complex_fields().mTrailEffectTimer),
        EE_UNITS_UC_WAKE_TIMER => long(u()?.complex_fields().mWakeTimer),
        EE_UNITS_UC_SET_WAKE_TIMER => {
            crate::units::rec::with_unit_mut(unit, |u| u.complex.mWakeTimer = b as i32)?;
            0
        }
        EE_UNITS_UC_HEALING_POINTS => long(u()?.stats()?.upgrade().fields.mHealingPoints),
        EE_UNITS_UC_CARGO_COUNT => u()?.cargo_len() as u32 as i64,
        EE_UNITS_UC_WORLD_IN_CINEMATIC => i64::from(world()?.in_cinematic()),
        EE_UNITS_UC_IS_CURRENT_PLAYER | EE_UNITS_UC_PLAYER_IS_CURRENT | EE_UNITS_UC_PRODUCER_IS_CURRENT => {
            let current = x.current_player()?;
            i64::from(u()?.player().map_or(0, |p| p.handle()) == current)
        }
        EE_UNITS_UC_TILE_NODE => crate::units::rec::with_unit(a, |u| u.rts.mTileNode as usize as i64)?,
        // `IsPathMarker()`: a waypoint or a path point (was EECPEngineHelpers.cpp's)
        EE_UNITS_UC_IS_PATH_MARKER => {
            let kind = o()?.class()?.unit_type();
            i64::from(kind == 0x104 || kind == 0xdf)
        }
        EE_UNITS_UC_UNIT_REGIONS => world()?.map()?.unit_regions() as usize as i64,
        EE_UNITS_UC_TILE_HEIGHT_OF => {
            f[0] = x.ot()?.height();
            0
        }
        // the media and lifetime bodies'
        EE_UNITS_UC_ACKNOWLEDGE_SOUND => obj(cls()?.links().mAcknowledgeSounds[b as usize]),
        EE_UNITS_UC_SELECTION_SOUND => obj(cls()?.links().mSelectionSounds[b as usize]),
        EE_UNITS_UC_CLASS_DEATH_SOUND => obj(cls()?.links().mDeathSound),
        EE_UNITS_UC_CLASS_CREATION_SOUND => obj(cls()?.links().mCreationSound),
        EE_UNITS_UC_CLASS_MODEL => obj(cls()?.links().mModel),
        EE_UNITS_UC_CLASS_BUTTON => obj(cls()?.links().mButton),
        EE_UNITS_UC_COMMAND => ulong(cls()?.unit_class().fields.mCommands[b as usize]),
        EE_UNITS_UC_RELATED_CLASS => obj(with_links_mut(&cls()?, |l| *l.related_slot(b as usize))),
        EE_UNITS_UC_CLASS_TYPE_FIELD => oc()?.unit_type() as i64,
        EE_UNITS_UC_EFFECT_AT => cls()?.effect_handle(b as usize) as i64,
        EE_UNITS_UC_CLEAR_AI_SCRIPT => {
            with_links_mut(&cls()?, |l| l.mAIScript = std::ptr::null_mut());
            0
        }
        // the constructor's tables (the unit is the class's db row; a negative index is past the end: NULL)
        EE_UNITS_UC_SET_IMPROVEMENTS => {
            let index = row(unit).mUpgradeTableIndex as usize;
            let p = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::Upgrades, index);
            with_links_mut(&cls()?, |l| l.mImprovements = p.cast());
            0
        }
        EE_UNITS_UC_SET_CLASS_BEHAVIOR => {
            let index = row(unit).mBehavior as usize;
            let p = ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, index);
            with_links_mut(&cls()?, |l| l.mBehavior = p.cast());
            0
        }
        EE_UNITS_UC_SET_TURRET_ANGLE => {
            let angles: *mut f32 = u()?.complex_fields().mTurretAngles;
            // SAFETY: the unit's turret angle b (one per turret part)
            unsafe { *angles.add(b as usize) = f[0] };
            0
        }
        EE_UNITS_UC_RIPPLE_TIME1 | EE_UNITS_UC_RIPPLE_TIME2 => {
            let effect = cls()?.links().mRippleEffect as usize;
            let at = std::ptr::with_exposed_provenance::<ee_data::tables::EeDataGraphicEffectFields>(
                effect + layout().graphic_effect_fields as usize,
            );
            // SAFETY: the class's live ripple effect's record
            let r = unsafe { &*at };
            if op == EE_UNITS_UC_RIPPLE_TIME1 {
                ulong(r.mTime1)
            } else {
                long(r.mTime2)
            }
        }
        EE_UNITS_UC_CLEAR_RELATED => {
            with_links_mut(&cls()?, |l| *l.related_slot(b as usize) = std::ptr::null_mut());
            0
        }
        _ => return None,
    })
}
