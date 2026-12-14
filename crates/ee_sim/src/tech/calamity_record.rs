//! One active calamity's numbers and their saved form (`src/Empire Earth/Calamities/EECalamity.cpp`).
//!
//! [`EeCalamityFields`] is the record `EECalamity` derives from: its plain members with their C++ names and types.
//! The rest stays C++ members (the rectangle, the target and shake locations, the effect generations' vector, the
//! remembered tile, the effect handle, the units, the class and the sound nodes). `Reset`'s numbers, the out-of-sync
//! checksum and `Load`/`Save` are here; `Load`/`Save` run over one I/O callback (`EE_CALAMITY_IO_*`): the numbers
//! through the `FSFile` overload the original called (`long`/`unsigned long` through their 4-byte adapters, `float`,
//! `bool`), the C++ members' parts by operation.
//!
//! The record is copied in, worked on, and copied out by the C++ around the call: no reference into C++ memory lives
//! across a call back into it.

// the record keeps the C++ member names; c_long/c_ulong are 32 bits on Windows: the casts are needed elsewhere
#![allow(non_snake_case, clippy::unnecessary_cast)]

/// An active calamity's plain members (`EECalamity` derives from it).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityFields {
    /// 1.0 after `Reset`.
    pub mEpicenterFactor: f32,
    pub mFloatPlaceHolder1: f32,
    pub mFloatPlaceHolder2: f32,
    pub mHeight: f32,
    pub mTimeAlive: f32,
    pub mDiscreteUpdateTime: f32,
    pub mTimeElapsedSinceLastUpdate: f32,
    /// The area effect classes keep their contagion helper id here.
    pub mIntPlaceHolder1: i32,
    pub mIntPlaceHolder2: i32,
    pub mTargetUnitID: u32,
    /// The caster unit's id.
    pub mOriginatingUnitID: u32,
    pub mPlayerNumber: u32,
    pub mBoolPlaceHolder1: bool,
    pub mBoolPlaceHolder2: bool,
    pub mInitialized: bool,
    pub mHasTargetLocation: bool,
    pub mHasTargetUnit: bool,
}

/// `class EECalamityClass` (the calamity's class; C++ only).
pub struct EeCxxCalamityClass {
    _opaque: [u8; 0],
}

/// An active calamity's pointer members and effect handle (`EECalamity`'s second record base, after
/// [`EeCalamityFields`]): the units it holds a reference to, its class, its sound nodes.
#[derive(Clone, Copy, Debug)]
pub struct EeCalamityLinks {
    /// referenced (`GetTargetUnit`)
    pub mTargetUnit: *mut crate::world::unit_fields::EeCxxUnit,
    /// referenced (EEEffectManager::CreateEffect's unit)
    pub mCasterUnit: *mut crate::world::unit_fields::EeCxxUnit,
    pub mClass: *mut EeCxxCalamityClass,
    /// `SetSound`/`StopSound`
    pub mSound: *mut crate::world::unit_fields::EeCxxSoundInstance,
    pub mSecondarySound: *mut crate::world::unit_fields::EeCxxSoundInstance,
    /// the effect manager's handle (`kNoEffectHandle` when reset)
    pub mEffectHandle: crate::world::unit_fields::EeUnitsEffectHandle,
    /// saved first, no key (provisional name)
    pub mRectangle: ee_base::math::types::GeRectangle,
    pub mTargetLocation: ee_base::math::types::Ge3DPoint,
    /// saved after the target location (provisional name)
    pub mShakeLocation: ee_base::math::types::Ge3DPoint,
}

/// The tile a calamity remembers (`U2DPoint<unsigned long>`; Load reads a long into a temporary, Save writes a
/// (long) copy).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeCalamityTile {
    pub mX: u32,
    pub mY: u32,
}

/// An active calamity's last members (`EECalamity`'s third record base; game core round 25, were a `std::vector` and
/// a `U2DPoint`): the effect generations (six entries from its construction; a load appends what it reads, as
/// `FSLoadVector` did) and the remembered tile. The calamity itself is Rust-made (ee_game gamecpp calamity_objects.rs
/// `calamity_new`, `calamity_delete`).
#[derive(Debug)]
pub struct EeCalamityTail {
    pub mEffectGeneration: Vec<i32>,
    pub mTilePlaceHolder1: EeCalamityTile,
}

use super::calamity_class as cc;
use super::calamity_class::{ClassKey, ClassSnapshot};
use ee_base::math::types::Ge3DPoint;
use std::sync::{Arc, RwLock};

/// Database and unit IDs as received from a goal or scenario command.
#[derive(Clone, Copy, Debug)]
pub enum CastTarget {
    Global,
    Location(i32, i32),
    Unit(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct CastOrder {
    pub class: u32,
    pub caster: u32,
    pub player: u32,
    pub target: CastTarget,
}

/// The game only needs live handles and coordinates to start effects.
/// These are consumed synchronously, after releasing the World borrow.
pub enum Destination {
    Global,
    Location(Ge3DPoint),
    Unit(u64),
}

pub struct ResolvedCast {
    pub caster: u64,
    pub player: u32,
    pub target: Destination,
}

impl CastOrder {
    fn resolve(self, world: &crate::World, class: ClassSnapshot) -> Option<ResolvedCast> {
        use crate::units::uu_cases::world_unit_in;
        if class.handle == 0 {
            return None;
        }
        let target = match (self.target, cc::target_kind(class.kind)) {
            (CastTarget::Global, cc::EE_CALAMITY_TARGET_GLOBAL) => Destination::Global,
            (CastTarget::Location(x, y), cc::EE_CALAMITY_TARGET_LOCATION) => {
                let z = world.map()?.tile(x as u32 as i64, y as u32 as i64)?.height();
                Destination::Location(Ge3DPoint::new(x as f32 + 0.5, y as f32 + 0.5, z))
            }
            (CastTarget::Unit(id), cc::EE_CALAMITY_TARGET_UNIT) => {
                let unit = world_unit_in(world, id);
                if unit == 0 {
                    return None;
                }
                Destination::Unit(unit)
            }
            _ => return None,
        };
        let caster = world_unit_in(world, self.caster);
        // Scenario and projectile casts can omit the caster, except for global casts.
        if caster == 0 && (self.caster != u32::MAX || matches!(target, Destination::Global)) {
            return None;
        }
        Some(ResolvedCast { caster, player: self.player, target })
    }

    /// CALC records successful creation even if the subsequent Start failed.
    /// Start emits its own CALT and CALS records before CALC.
    pub fn execute(self) -> bool {
        Self::execute_from(|_| self)
    }

    /// Build projectile orders under the same borrow used to resolve IDs.
    pub(crate) fn execute_from(order: impl FnOnce(&crate::World) -> Self) -> bool {
        let Some(env) = crate::world::game_hooks::environment() else { return false };
        if !env.calamities.loaded() {
            return false;
        }
        let (order, cast) = crate::scenario::world_views::read_world(|world| {
            let order = order(world);
            let cast = env.calamities.prepare(world, order);
            (order, cast)
        });
        let ok = cast.is_some();
        if let Some((row, cast)) = cast {
            row.start(cast);
        }
        if crate::app::capture::ee_app_capture_active() {
            let (kind, id, x, y) = match order.target {
                CastTarget::Global => (0, 0, 0, 0),
                CastTarget::Location(x, y) => (1, 0, x, y),
                CastTarget::Unit(id) => (2, id, 0, 0),
            };
            super::capture_rec::ee_tech_capture_calamity(kind, order.class, order.caster, id, x, y, order.player, ok);
        }
        ok
    }
}

/// A live class owns the native class record, its sounds, effects and functor.
/// The record is released on the game's explicit database destruction pass.
pub trait CalamityClass: std::fmt::Debug + Send + Sync {
    fn snapshot(&self) -> ClassSnapshot;
    fn start(&self, request: ResolvedCast);
}

/// Only the simulation can borrow a class for a synchronous cast. All other
/// readers receive a numeric snapshot, never a reference to game resources.
#[derive(Debug)]
pub struct LoadedClass {
    snapshot: ClassSnapshot,
    owner: Arc<dyn CalamityClass>,
}

impl LoadedClass {
    pub fn new(class: impl CalamityClass + 'static) -> Self {
        Self { snapshot: class.snapshot(), owner: Arc::new(class) }
    }
}

/// World-owned class database and active instances. No game code runs under either lock.
#[derive(Debug, Default)]
pub struct Calamities {
    pub(super) cast_depth: std::sync::atomic::AtomicUsize,
    classes: RwLock<Option<Vec<Option<LoadedClass>>>>,
    active: RwLock<Vec<(usize, i32)>>,
}

impl Calamities {
    pub fn loaded(&self) -> bool {
        self.classes.read().unwrap().is_some()
    }

    /// Release in database order, outside the write lock. A cast holds its
    /// lease only through synchronous Start. Destruction runs after simulation
    /// shutdown and must never defer the final release to another thread.
    fn replace(&self, rows: Option<Vec<Option<LoadedClass>>>) -> u32 {
        let old = {
            let mut db = self.classes.write().unwrap();
            if let Some(previous) = db.as_ref() {
                assert!(
                    previous.iter().flatten().all(|row| Arc::strong_count(&row.owner) == 1),
                    "cannot unload during a cast"
                );
            }
            std::mem::replace(&mut *db, rows)
        };
        let Some(previous) = old else { return 0 };
        let count = previous.len() as u32;
        for row in previous {
            drop(row);
        }
        count
    }

    pub fn unload(&self) -> u32 {
        self.replace(None)
    }

    pub fn replace_classes(&self, rows: Vec<Option<LoadedClass>>) {
        self.replace(Some(rows));
    }

    fn prepare(&self, world: &crate::World, order: CastOrder) -> Option<(Arc<dyn CalamityClass>, ResolvedCast)> {
        let db = self.classes.read().unwrap();
        let row = db.as_ref()?.get(order.class as usize)?.as_ref()?;
        let cast = order.resolve(world, row.snapshot)?;
        Some((Arc::clone(&row.owner), cast))
    }

    pub fn class_count(&self) -> u32 {
        self.classes.read().unwrap().as_ref().map_or(0, |rows| rows.len() as u32)
    }

    pub fn class(&self, key: ClassKey) -> Option<ClassSnapshot> {
        let db = self.classes.read().unwrap();
        let rows = db.as_ref()?;
        match key {
            ClassKey::Index(i) => rows.get(i as usize)?.as_ref().map(|row| row.snapshot),
            ClassKey::Handle(h) => rows.iter().flatten().map(|row| row.snapshot).find(|row| h != 0 && h == row.handle),
        }
    }

    pub fn class_index(&self, handle: u64) -> Option<usize> {
        self.classes
            .read()
            .unwrap()
            .as_ref()?
            .iter()
            .position(|row| row.as_ref().map_or(0, |c| c.snapshot.handle) == handle)
    }

    pub fn active_index(&self, handle: usize) -> Option<usize> {
        self.active.read().unwrap().iter().position(|&(h, _)| h == handle)
    }

    pub fn active_count(&self) -> usize {
        self.active.read().unwrap().len()
    }

    pub fn active_handle(&self, index: usize) -> Option<usize> {
        self.active.read().unwrap().get(index).map(|&(handle, _)| handle)
    }

    pub fn active_handles(&self) -> Vec<usize> {
        self.active.read().unwrap().iter().map(|&(handle, _)| handle).collect()
    }

    pub fn is_active(&self, class_enum: i32) -> bool {
        self.active.read().unwrap().iter().any(|&(_, k)| class_enum == k)
    }

    pub fn add_active(&self, handle: usize, class_enum: i32) {
        self.active.write().unwrap().push((handle, class_enum));
    }

    pub fn remove_active(&self, index: usize) {
        self.active.write().unwrap().remove(index);
    }

    pub fn clear_active(&self) {
        self.active.write().unwrap().clear();
    }
}

#[cfg(not(test))]
pub(crate) fn class_snapshot(key: ClassKey) -> Option<ClassSnapshot> {
    crate::world::game_hooks::environment()?.calamities.class(key)
}

#[test]
fn calamities_keep_database_holes_and_restore_order_per_world() {
    let a = crate::World::new();
    let b = crate::World::new();
    let index = &a.shared.environment.calamities;
    let row = ClassSnapshot { handle: 17, kind: 23, ..Default::default() };
    impl CalamityClass for FakeClass {
        fn snapshot(&self) -> ClassSnapshot {
            self.0
        }
        fn start(&self, _: ResolvedCast) {
            unreachable!()
        }
    }
    #[derive(Debug)]
    struct FakeClass(ClassSnapshot);
    index.replace_classes(vec![None, Some(LoadedClass::new(FakeClass(row)))]);
    assert!(index.class(ClassKey::Index(0)).is_none());
    assert_eq!(index.class_index(0), Some(0));
    assert_eq!(index.class_index(17), Some(1));
    assert_eq!(index.class(ClassKey::Index(1)).unwrap().kind, 23);
    assert_eq!(index.class(ClassKey::Handle(17)).unwrap().handle, 17);
    assert!(b.shared.environment.calamities.class(ClassKey::Handle(17)).is_none());
    index.add_active(10, 23);
    index.add_active(5, 4);
    index.add_active(7, 23);
    index.remove_active(0);
    assert_eq!(index.active_handles(), [5, 7]);
    assert!(index.is_active(23));
    assert_eq!(index.active_index(7), Some(1));
    assert!(!b.shared.environment.calamities.is_active(23));
    index.remove_active(1);
    assert!(!index.is_active(23));
    index.clear_active();
    assert!(index.active_handle(0).is_none());
    index.unload();
    assert!(!index.loaded());
    assert!(index.class(ClassKey::Handle(17)).is_none());

    let owner = crate::world::game_hooks::WorldAccess::new(a);
    owner.update(|w| {
        w.shared.environment.calamities.replace_classes(vec![Some(LoadedClass::new(FakeClass(row)))]);
        assert_eq!(owner.shared().environment.calamities.class_count(), 1);
    });
}

/// `Reset`'s numbers (the C++ releases the units and sounds, clears the class, the effect generations and the effect
/// handle).
pub fn reset(f: &mut EeCalamityFields) {
    f.mEpicenterFactor = 1.0;
    f.mHasTargetLocation = false;
    f.mHasTargetUnit = false;
    f.mOriginatingUnitID = !0;
    f.mTimeAlive = 0.0;
    f.mTargetUnitID = !0;
    f.mDiscreteUpdateTime = 0.0;
    f.mInitialized = false;
    f.mIntPlaceHolder1 = 0;
    f.mTimeElapsedSinceLastUpdate = 0.0;
    f.mIntPlaceHolder2 = 0;
    f.mBoolPlaceHolder1 = false;
    f.mBoolPlaceHolder2 = false;
    f.mHeight = 0.0;
    f.mPlayerNumber = 0;
    f.mFloatPlaceHolder1 = 0.0;
    f.mFloatPlaceHolder2 = 0.0;
}

/// A float's bits as the C++'s `*reinterpret_cast<int32_t*>` read them, widened to `long`.
fn bits(value: f32) -> i32 {
    value.to_bits() as i32 as i32
}

/// `GetOutOfSynchChecksum`: the target location's and the float members' bit patterns, the tile, ids, placeholders,
/// player and flags, summed as the C++'s `long` (wrapping; the tile's `unsigned long`s converted).
pub fn checksum(f: &EeCalamityFields, target: [f32; 3], tile: [u32; 2]) -> i32 {
    let flags = [f.mBoolPlaceHolder1, f.mBoolPlaceHolder2, f.mInitialized, f.mHasTargetLocation, f.mHasTargetUnit];
    let mut sum = bits(target[0]).wrapping_add(bits(target[1]));
    let mut rest = bits(target[2])
        .wrapping_add(tile[0] as i32)
        .wrapping_add(tile[1] as i32)
        .wrapping_add(f.mIntPlaceHolder1)
        .wrapping_add(f.mIntPlaceHolder2)
        .wrapping_add(f.mTargetUnitID as i32)
        .wrapping_add(f.mOriginatingUnitID as i32)
        .wrapping_add(f.mPlayerNumber as i32);
    for flag in flags {
        rest = rest.wrapping_add(flag as i32);
    }
    sum = sum.wrapping_add(rest);
    for value in
        [f.mFloatPlaceHolder1, f.mFloatPlaceHolder2, f.mHeight, f.mDiscreteUpdateTime, f.mTimeElapsedSinceLastUpdate]
    {
        sum = sum.wrapping_add(bits(value));
    }
    sum
}

/// `FSFile::Read(unsigned long&)` into `*value` (a `c_ulong`; the old value in, the read value out).
pub const EE_CALAMITY_IO_READ_ULONG: u32 = 0;
/// `FSFile::Read(long&)` into `*value` (a `c_long`).
pub const EE_CALAMITY_IO_READ_LONG: u32 = 1;
/// `FSFile::Read(float&)` into `*value` (an `f32`).
pub const EE_CALAMITY_IO_READ_FLOAT: u32 = 2;
/// `FSFile::Read(bool&)` into `*value` (a `bool`).
pub const EE_CALAMITY_IO_READ_BOOL: u32 = 3;
/// `FSFile::Write(const unsigned long&)` of `*value`.
pub const EE_CALAMITY_IO_WRITE_ULONG: u32 = 4;
/// `FSFile::Write(const long&)` of `*value`.
pub const EE_CALAMITY_IO_WRITE_LONG: u32 = 5;
/// `FSFile::Write(const float&)` of `*value`.
pub const EE_CALAMITY_IO_WRITE_FLOAT: u32 = 6;
/// `FSFile::Write(const bool&)` of `*value`.
pub const EE_CALAMITY_IO_WRITE_BOOL: u32 = 7;
/// `mRectangle.Load` / `Save` (`value` unused).
pub const EE_CALAMITY_IO_RECTANGLE: u32 = 8;
/// `mTargetLocation.Load` / `Save`.
pub const EE_CALAMITY_IO_TARGET_LOCATION: u32 = 9;
/// `mShakeLocation.Load` / `Save`.
pub const EE_CALAMITY_IO_SHAKE_LOCATION: u32 = 10;
/// `FSLoadVector` / `FSSaveVector` of `mEffectGeneration`.
pub const EE_CALAMITY_IO_EFFECT_GENERATION: u32 = 11;
/// Load: a `long` class id read and the class it names set (`GetCalamityClass(unsigned long)`); save: the class's
/// `mID` written as an `unsigned long`.
pub const EE_CALAMITY_IO_CLASS: u32 = 12;
/// Save: the target unit's id (-1 without one) into `*value` (a `c_ulong`).
pub const EE_CALAMITY_IO_TARGET_ID: u32 = 13;
/// Save: the caster unit's id (-1 without one) into `*value` (a `c_ulong`).
pub const EE_CALAMITY_IO_CASTER_ID: u32 = 14;
/// Load: a `long` read into the remembered tile's x; save: the tile's x written as a `long`.
pub const EE_CALAMITY_IO_TILE_X: u32 = 15;
/// The same for its y.
pub const EE_CALAMITY_IO_TILE_Y: u32 = 16;
/// `mEffectHandle.mValue` read or written (a `uint32_t` through `FSFile`'s own overload).
pub const EE_CALAMITY_IO_EFFECT_HANDLE: u32 = 17;

/// The C++'s file and calamity: typed reads/writes and calamity-specific parts; returns the `FSFile` result
/// (0 is `kErrorOK`).
pub trait CalamityIo {
    fn read_ulong(&mut self, out: &mut u32) -> i32;
    fn read_long(&mut self, out: &mut i32) -> i32;
    fn read_f32(&mut self, out: &mut f32) -> i32;
    fn read_bool(&mut self, out: &mut bool) -> i32;
    fn write_ulong(&mut self, value: u32) -> i32;
    fn write_long(&mut self, value: i32) -> i32;
    fn write_f32(&mut self, value: f32) -> i32;
    fn write_bool(&mut self, value: bool) -> i32;
    fn part(&mut self, _op: u32) -> i32 {
        9
    }
    fn target_id(&mut self) -> u32 {
        u32::MAX
    }
    fn caster_id(&mut self) -> u32 {
        u32::MAX
    }
}

pub(crate) fn read_ulong<H: CalamityIo>(h: &mut H, field: &mut u32) -> i32 {
    h.read_ulong(field)
}
pub(crate) fn read_long<H: CalamityIo>(h: &mut H, field: &mut i32) -> i32 {
    h.read_long(field)
}
pub(crate) fn read_f32<H: CalamityIo>(h: &mut H, field: &mut f32) -> i32 {
    h.read_f32(field)
}
pub(crate) fn read_bool<H: CalamityIo>(h: &mut H, field: &mut bool) -> i32 {
    h.read_bool(field)
}
fn part<H: CalamityIo>(h: &mut H, op: u32) -> i32 {
    h.part(op)
}
pub(crate) fn write_ulong<H: CalamityIo>(h: &mut H, value: u32) -> i32 {
    h.write_ulong(value)
}
pub(crate) fn write_long<H: CalamityIo>(h: &mut H, value: i32) -> i32 {
    h.write_long(value)
}
pub(crate) fn write_f32<H: CalamityIo>(h: &mut H, value: f32) -> i32 {
    h.write_f32(value)
}
pub(crate) fn write_bool<H: CalamityIo>(h: &mut H, value: bool) -> i32 {
    h.write_bool(value)
}

/// One step of `Load`: each runs while the steps before it read without an error.
enum LoadStep {
    Part(u32),
    ULong(fn(&mut EeCalamityFields) -> &mut u32),
    Long(fn(&mut EeCalamityFields) -> &mut i32),
    Float(fn(&mut EeCalamityFields) -> &mut f32),
    Bool(fn(&mut EeCalamityFields) -> &mut bool),
}

/// `Load`: the rectangle, target and shake locations, effect generations, target id, class, the numbers, the tile,
/// the effect handle and the flags, in the original's order; each read only while the ones before it succeeded; the
/// first error (0 when every read succeeded).
pub fn load<H: CalamityIo>(h: &mut H, f: &mut EeCalamityFields) -> i32 {
    use LoadStep::*;
    let steps: [LoadStep; 25] = [
        Part(EE_CALAMITY_IO_RECTANGLE),
        Part(EE_CALAMITY_IO_TARGET_LOCATION),
        Part(EE_CALAMITY_IO_SHAKE_LOCATION),
        Part(EE_CALAMITY_IO_EFFECT_GENERATION),
        ULong(|f| &mut f.mTargetUnitID),
        Part(EE_CALAMITY_IO_CLASS),
        Float(|f| &mut f.mEpicenterFactor),
        Float(|f| &mut f.mFloatPlaceHolder1),
        Float(|f| &mut f.mFloatPlaceHolder2),
        Float(|f| &mut f.mHeight),
        Long(|f| &mut f.mIntPlaceHolder1),
        Long(|f| &mut f.mIntPlaceHolder2),
        Float(|f| &mut f.mTimeAlive),
        ULong(|f| &mut f.mOriginatingUnitID),
        ULong(|f| &mut f.mPlayerNumber),
        Float(|f| &mut f.mDiscreteUpdateTime),
        Float(|f| &mut f.mTimeElapsedSinceLastUpdate),
        Part(EE_CALAMITY_IO_TILE_X),
        Part(EE_CALAMITY_IO_TILE_Y),
        Part(EE_CALAMITY_IO_EFFECT_HANDLE),
        Bool(|f| &mut f.mBoolPlaceHolder1),
        Bool(|f| &mut f.mBoolPlaceHolder2),
        Bool(|f| &mut f.mInitialized),
        Bool(|f| &mut f.mHasTargetLocation),
        Bool(|f| &mut f.mHasTargetUnit),
    ];
    let mut result = 0;
    for step in steps {
        result = match step {
            Part(op) => part(h, op),
            ULong(field) => read_ulong(h, field(f)),
            Long(field) => read_long(h, field(f)),
            Float(field) => read_f32(h, field(f)),
            Bool(field) => read_bool(h, field(f)),
        };
        if result != 0 {
            break;
        }
    }
    result
}

/// `Save`: the same order, the target and caster as their ids (-1 without one), the class as its `mID`; stops at
/// the first error and returns it.
pub fn save<H: CalamityIo>(h: &mut H, f: &EeCalamityFields) -> i32 {
    let mut result = 0;
    for op in [
        EE_CALAMITY_IO_RECTANGLE,
        EE_CALAMITY_IO_TARGET_LOCATION,
        EE_CALAMITY_IO_SHAKE_LOCATION,
        EE_CALAMITY_IO_EFFECT_GENERATION,
    ] {
        result = part(h, op);
        if result != 0 {
            return result;
        }
    }
    let id = h.target_id();
    let steps: [&dyn Fn(&mut H) -> i32; 21] = [
        &|h| write_ulong(h, id),
        &|h| part(h, EE_CALAMITY_IO_CLASS),
        &|h| write_f32(h, f.mEpicenterFactor),
        &|h| write_f32(h, f.mFloatPlaceHolder1),
        &|h| write_f32(h, f.mFloatPlaceHolder2),
        &|h| write_f32(h, f.mHeight),
        &|h| write_long(h, f.mIntPlaceHolder1),
        &|h| write_long(h, f.mIntPlaceHolder2),
        &|h| write_f32(h, f.mTimeAlive),
        &|h| {
            let caster = h.caster_id();
            write_ulong(h, caster)
        },
        &|h| write_ulong(h, f.mPlayerNumber),
        &|h| write_f32(h, f.mDiscreteUpdateTime),
        &|h| write_f32(h, f.mTimeElapsedSinceLastUpdate),
        &|h| part(h, EE_CALAMITY_IO_TILE_X),
        &|h| part(h, EE_CALAMITY_IO_TILE_Y),
        &|h| part(h, EE_CALAMITY_IO_EFFECT_HANDLE),
        &|h| write_bool(h, f.mBoolPlaceHolder1),
        &|h| write_bool(h, f.mBoolPlaceHolder2),
        &|h| write_bool(h, f.mInitialized),
        &|h| write_bool(h, f.mHasTargetLocation),
        &|h| write_bool(h, f.mHasTargetUnit),
    ];
    for step in steps {
        result = step(h);
        if result != 0 {
            break;
        }
    }
    result
}

#[cfg(test)]
#[path = "calamity_record_tests.rs"]
mod tests;
