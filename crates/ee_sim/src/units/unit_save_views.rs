//! The units' saves' reads over the world views (the units' state lane, round 1, branch rust-unitstate1): the
//! queries of [`EEUnitSaveOperation`](unit_save.rs) that are a member of the unit, its stats, its class or an object
//! its pointer members name (the maxima, the floats, the collision tile, every id the original computed from a
//! pointer) and the sections whose containers are vectors or the contact list are answered here from the unit in
//! place; the sections write through the host's file primitives with the original's overloads and loop shapes.
//! [`ViewSaveHost`] wraps the C++ callback: everything else (the deques, the goal queues, the composite members'
//! `Save`, the path manager, the file's primitives) is still the C++ host's.
//!
//! The ids are the original's `unsigned long` (`(unsigned long)-1` for none) widened to the io's i64; the effect
//! handles its `(long)` of the `uint32_t` value.

// `c_ulong` and `c_long` are 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::units::unit_load::*;
use crate::units::unit_save::*;
use crate::world::view::{herd_id, UnitView, WorldRead};

/// `(unsigned long)-1`, the original's "no unit" id
const NONE: u32 = u32::MAX;

/// A section's values gathered under the read token, then written through the host (no view across its calls).
enum Section {
    /// `long` count, then the `unsigned long` ids (the cargo, the held units)
    Ids(Vec<u32>),
    /// `long` count, then `long`s (the unit variables)
    Longs(Vec<i64>),
    /// `long` count, then (`long` technology, `unsigned long` flag) (the build queue)
    BuildQueue(Vec<(i64, i64)>),
    /// `unsigned long` count, then (`long` x, `long` y) (the bounded path tiles)
    Tiles(Vec<(i64, i64)>),
    /// `unsigned long` count (the list's own), then the `unsigned long` ids (the contacts)
    Contacts(u64, Vec<u32>),
}

/// A unit's `GetUnitID()` (`mUnitID`).
fn id_of(u: &UnitView<'_>) -> u32 {
    u.id()
}

/// Resolves a live or dying unit handle to a [`UnitView`] in `world` (or the global `Units` arena when `None`).
fn unit_view_at<'t>(t: &'t WorldRead, world: Option<&crate::World>, handle: u64) -> Option<UnitView<'t>> {
    match world {
        Some(w) => UnitView::of_handle_in(t, w, handle),
        None => crate::units::rec::unit_view(t, handle),
    }
}

/// The id of the unit a pointer member names (`(unsigned long)-1` when none).
fn unit_id_or_none(t: &WorldRead, world: Option<&crate::World>, handle: u64) -> u32 {
    unit_view_at(t, world, handle).map_or(NONE, |o| id_of(&o))
}

/// `EEUnitBehavior::sTable[i]`'s handle (the db list's entry; 0: none).
fn behavior(i: usize) -> u64 {
    ee_data::tables::ee_data_list_get(ee_data::tables::EeDataList::UnitBehaviors, i) as usize as u64
}

/// The answer to a query (`EE_UNITS_UNIT_SAVE_MAX`, `_FLOAT`, `_COLLISION_TILE`, `_ID`) of the unit `unit`; None
/// for one the C++ host answers.
pub(crate) fn query(
    t: &WorldRead,
    world: Option<&crate::World>,
    unit: u64,
    op: i32,
    index: u32,
) -> Option<EeUnitsUnitSaveIo> {
    let u = unit_view_at(t, world, unit)?;
    let mut io = EeUnitsUnitSaveIo::default();
    match op {
        EE_UNITS_UNIT_SAVE_MAX if u.is_unit() => {
            io.i = match index {
                EE_UNITS_UNIT_SAVE_MAX_HIT_POINTS => u.stats()?.upgrade().fields.mMaxHitPoints as i64,
                EE_UNITS_UNIT_SAVE_MAX_FLIGHT_TIME => u.stats()?.upgrade().fields.mFlightTime as i64,
                EE_UNITS_UNIT_SAVE_MAX_POWER => u.stats()?.upgrade().fields.mPower as i64,
                _ => u.class()?.unit_class().fields.mGarrisonCapacity as i64,
            }
        }
        EE_UNITS_UNIT_SAVE_FLOAT if u.is_complex() => {
            let c = u.contact_location();
            io.f = match index {
                EE_UNITS_UNIT_SAVE_FLOAT_SCALE => match world {
                    Some(w) => u.model_scale_in(w),
                    None => u.model_scale(),
                },
                EE_UNITS_UNIT_SAVE_FLOAT_CONTACT_X => c[0],
                EE_UNITS_UNIT_SAVE_FLOAT_CONTACT_Y => c[1],
                _ => c[2],
            }
        }
        EE_UNITS_UNIT_SAVE_COLLISION_TILE if u.is_complex() => {
            let (x, y) = u.collision_tile();
            io.i = if index == 0 { x } else { y };
        }
        EE_UNITS_UNIT_SAVE_ID if u.is_complex() => {
            let id: u32 = match index {
                EE_UNITS_UNIT_SAVE_ID_FRAME => u.model_frame() as u32,
                EE_UNITS_UNIT_SAVE_ID_LAUNCHER_CLASS => {
                    // SAFETY: a live unit's class pointer names a live class
                    match unsafe { crate::world::view::ClassView::of(t, u.launcher_class_handle()) } {
                        None => 0,
                        Some(c) => c.unit_type() as u32,
                    }
                }
                EE_UNITS_UNIT_SAVE_ID_PATROL_GROUP => match u.patrol_group_handle() {
                    0 => NONE,
                    // a live unit's patrol group is live while it points to it (patrol_group.rs' object)
                    g => crate::units::patrol_group::group_fields(g).id as u32,
                },
                EE_UNITS_UNIT_SAVE_ID_PREVIOUS_PART => unit_id_or_none(t, world, u.previous_part_handle()),
                EE_UNITS_UNIT_SAVE_ID_NEXT_PART => unit_id_or_none(t, world, u.next_part_handle()),
                EE_UNITS_UNIT_SAVE_ID_HOME_BASE => unit_id_or_none(t, world, u.home_base_handle()),
                EE_UNITS_UNIT_SAVE_ID_CONTAINER => match unit_view_at(t, world, u.container_handle()) {
                    Some(c) if c.class()?.unit_class().fields.mTransportCapacity != 0 => id_of(&c),
                    _ => NONE,
                },
                EE_UNITS_UNIT_SAVE_ID_COMMAND => u.command_type() as u32,
                EE_UNITS_UNIT_SAVE_ID_GATHERED_RESOURCE => unit_id_or_none(t, world, u.gathered_resource_handle()),
                EE_UNITS_UNIT_SAVE_ID_LAST_ATTACKER => unit_id_or_none(t, world, u.last_attacker_handle()),
                EE_UNITS_UNIT_SAVE_ID_OWNER => unit_id_or_none(t, world, u.owner_handle()),
                EE_UNITS_UNIT_SAVE_ID_MINE => unit_id_or_none(t, world, u.mine_handle()),
                EE_UNITS_UNIT_SAVE_ID_HERD => match u.herd_handle() {
                    0 => 0,
                    // SAFETY: a live unit's herd is live while it points to it
                    h => u32::from(unsafe { herd_id(h) }),
                },
                EE_UNITS_UNIT_SAVE_ID_HOLDER => unit_id_or_none(t, world, u.holder_handle()),
                EE_UNITS_UNIT_SAVE_ID_BEHAVIOR => {
                    let b = u.behavior_handle();
                    (0..8).find(|&i| behavior(i) == b).unwrap_or(8) as u32
                }
                EE_UNITS_UNIT_SAVE_ID_LAST_RESOURCE => unit_id_or_none(t, world, u.last_resource_handle()),
                EE_UNITS_UNIT_SAVE_ID_CONVERSION_EFFECT => {
                    io.i = u.conversion_effect() as i32 as i64;
                    return Some(io);
                }
                EE_UNITS_UNIT_SAVE_ID_HEAL_EFFECT => {
                    io.i = u.heal_effect() as i32 as i64;
                    return Some(io);
                }
                _ => NONE,
            };
            io.i = id as i64;
        }
        _ => return None,
    }
    Some(io)
}

/// The values of a section the views answer (None: the C++ host's section).
fn section(t: &WorldRead, world: Option<&crate::World>, unit: u64, index: u32) -> Option<Section> {
    let u = unit_view_at(t, world, unit)?;
    if !u.is_complex() {
        return None;
    }
    let ids = |handles: Vec<u64>| -> Option<Vec<u32>> {
        handles.into_iter().map(|h| unit_view_at(t, world, h).map(|o| id_of(&o))).collect()
    };
    Some(match index {
        EE_UNITS_UNIT_SAVE_SECTION_BUILD_QUEUE => Section::BuildQueue(u.build_queue()),
        EE_UNITS_UNIT_SAVE_SECTION_CARGO => Section::Ids(ids((0..u.cargo_len()).map(|i| u.cargo_handle(i)).collect())?),
        EE_UNITS_UNIT_SAVE_SECTION_HELD_UNITS => Section::Ids(ids(u.held_unit_handles())?),
        EE_UNITS_UNIT_SAVE_SECTION_UNIT_VARIABLES => Section::Longs(u.unit_variables()),
        EE_UNITS_UNIT_SAVE_SECTION_BOUNDED_PATH_TILES => Section::Tiles(u.bounded_path_tiles()),
        EE_UNITS_UNIT_SAVE_SECTION_CONTACTS => {
            let (count, handles) = match world {
                Some(w) => w
                    .units()
                    .get_by_handle(unit)
                    .map_or((0, Vec::new()), |e| (e.contacts().len() as u64, e.contacts().to_vec())),
                None => u.contacts(),
            };
            Section::Contacts(count, ids(handles)?)
        }
        _ => return None,
    })
}

/// The C++ host with the view answers in front of it.
pub(crate) struct ViewSaveHost<'a, H: SaveHost> {
    pub(crate) inner: &'a mut H,
    /// the unit's handle (its `RTSUnit*`)
    pub(crate) unit: u64,
}

impl<H: SaveHost> ViewSaveHost<'_, H> {
    fn write(&mut self, op: i32, v: i64) -> i32 {
        self.inner.op(op, 0, &mut EeUnitsUnitSaveIo { i: v, ..Default::default() })
    }
    fn long(&mut self, v: i64) -> i32 {
        self.write(EE_UNITS_UNIT_SAVE_WRITE_LONG, v)
    }
    fn ulong(&mut self, v: i64) -> i32 {
        self.write(EE_UNITS_UNIT_SAVE_WRITE_ULONG, v)
    }

    /// A section with the original's loop: the count's result, then the elements while each result is 0.
    fn write_section(&mut self, s: Section) -> i32 {
        match s {
            Section::Ids(v) => {
                let mut r = self.long(v.len() as i64);
                for id in v {
                    if r != 0 {
                        break;
                    }
                    r = self.ulong(id as i64);
                }
                r
            }
            Section::Longs(v) => {
                let mut r = self.long(v.len() as i64);
                for x in v {
                    if r != 0 {
                        break;
                    }
                    r = self.long(x);
                }
                r
            }
            Section::BuildQueue(v) => {
                let mut r = self.long(v.len() as i64);
                for (tech, flag) in v {
                    if r != 0 {
                        break;
                    }
                    r = self.long(tech);
                    if r == 0 {
                        // `unsigned long theSecond = mFlag` (a long)
                        r = self.ulong(flag as i32 as u32 as i64);
                    }
                }
                r
            }
            Section::Tiles(v) => {
                let mut r = self.ulong(v.len() as u32 as i64);
                for (x, y) in v {
                    if r != 0 {
                        break;
                    }
                    r = self.long(x);
                    if r == 0 {
                        r = self.long(y);
                    }
                }
                r
            }
            Section::Contacts(count, v) => {
                let mut r = self.ulong(count as u32 as i64);
                for id in v {
                    if r != 0 {
                        break;
                    }
                    r = self.ulong(id as i64);
                }
                r
            }
        }
    }
    pub(crate) fn run_section(&mut self, world: Option<&crate::World>, index: u32) -> Option<i32> {
        // SAFETY: the save runs on the thread that holds the world (the saved game's writer);
        // the token ends before the writes
        let s = section(&unsafe { WorldRead::begin() }, world, self.unit, index)?;
        Some(self.write_section(s))
    }
    pub(crate) fn run_op(
        &mut self,
        world: Option<&crate::World>,
        action: i32,
        index: u32,
        io: &mut EeUnitsUnitSaveIo,
    ) -> i32 {
        match action {
            EE_UNITS_UNIT_SAVE_MAX
            | EE_UNITS_UNIT_SAVE_FLOAT
            | EE_UNITS_UNIT_SAVE_COLLISION_TILE
            | EE_UNITS_UNIT_SAVE_ID => {
                // SAFETY: the save runs on the thread that holds the world (the saved game's writer)
                let answer = query(&unsafe { WorldRead::begin() }, world, self.unit, action, index);
                if let Some(a) = answer {
                    *io = a;
                    return 0;
                }
            }
            EE_UNITS_UNIT_SAVE_SECTION => {
                if let Some(r) = self.run_section(world, index) {
                    return r;
                }
            }
            _ => {}
        }
        self.inner.op(action, index, io)
    }
}

impl<H: SaveHost> SaveHost for ViewSaveHost<'_, H> {
    fn op(&mut self, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
        self.run_op(None, op, index, io)
    }
}

// ---- the loads' plain stores (unit_load.rs `EE_UNITS_UNIT_LOAD_SET`)

/// A pointer member's value from a saved id as `reinterpret_cast<T*>(theValue)` (the `unsigned long` zero-extended).
fn as_pointer<T>(v: u32) -> *mut T {
    std::ptr::with_exposed_provenance_mut(v as usize)
}

/// `USavedPointer<T>(theValue)`: the id's low 32 bits, signed, sign-extended (the none id is `(T*)-1`).
fn saved_pointer<T>(v: u32) -> *mut T {
    std::ptr::with_exposed_provenance_mut(v as i32 as isize as usize)
}

/// Resolves the launcher class pointer for `EE_UNITS_UNIT_LOAD_SET_LAUNCHER_CLASS` before borrowing `Units`.
fn resolve_launcher_class(v: u32) -> usize {
    if v == 0 || v == u32::MAX {
        0
    } else {
        // SAFETY: the load runs on the thread that holds the world
        let t = unsafe { WorldRead::begin() };
        crate::world::view::ClassView::by_index(&t, v as usize).map_or(0, |c| c.handle() as usize)
    }
}

/// Applies one plain load store to `u`; false for cases handled by the C++ host.
fn load_set_unit(u: &mut crate::world::unit::Unit, index: u32, io: &EeUnitsUnitSaveIo, launcher_class: usize) -> bool {
    if u.rts.mObjectKind.mValue != crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
        return false;
    }
    let v = io.i as u32;
    match index {
        EE_UNITS_UNIT_LOAD_SET_DEFAULT_BEHAVIOR => {
            u.complex.mBehavior = std::ptr::with_exposed_provenance_mut(behavior(5) as usize);
        }
        EE_UNITS_UNIT_LOAD_SET_FRAME => {
            u.physical_model.frame = v;
        }
        EE_UNITS_UNIT_LOAD_SET_COLLISION_TILE_X => {
            u.complex.mCollisionTile.mX = io.i as i32;
        }
        EE_UNITS_UNIT_LOAD_SET_COLLISION_TILE_Y => {
            u.complex.mCollisionTile.mY = io.i as i32;
        }
        EE_UNITS_UNIT_LOAD_SET_LAUNCHER_CLASS => {
            u.complex.mLauncherClass = std::ptr::with_exposed_provenance_mut(launcher_class);
        }
        EE_UNITS_UNIT_LOAD_SET_PATROL_GROUP => {
            u.complex.mPatrolGroup = saved_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_PREVIOUS_PART => {
            u.complex.mPreviousPart = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_NEXT_PART => {
            u.complex.mNextPart = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_HOME_BASE => {
            u.complex.mHomeBase = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_CONTAINER => {
            u.complex.mContainer = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_GATHERED_RESOURCE => {
            u.complex.mGatheredResource = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_LAST_ATTACKER => {
            u.complex.mLastAttacker = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_OWNER => {
            u.complex.mOwner = saved_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_MINE => {
            u.complex.mMine = saved_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_MINE_UNSET => {
            u.complex.mMine = std::ptr::with_exposed_provenance_mut(usize::MAX);
        }
        EE_UNITS_UNIT_LOAD_SET_HERD => {
            u.complex.mHerd = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_HOLDER => {
            u.complex.mHolder = saved_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_BEHAVIOR => {
            u.complex.mBehavior = as_pointer(v);
        }
        EE_UNITS_UNIT_LOAD_SET_LAST_RESOURCE => {
            u.complex.mLastResource = as_pointer(v);
        }
        _ => return false,
    }
    true
}

/// Applies one plain load store to `id` in `world`.
#[cfg(test)]
pub(crate) fn load_set_in(
    world: &mut crate::World,
    id: crate::ids::UnitId,
    index: u32,
    io: &EeUnitsUnitSaveIo,
) -> bool {
    let launcher_class =
        if index == EE_UNITS_UNIT_LOAD_SET_LAUNCHER_CLASS { resolve_launcher_class(io.i as u32) } else { 0 };
    world.units_mut().get_mut(id).is_some_and(|u| load_set_unit(u, index, io, launcher_class))
}

/// The load's plain member stores into the unit being loaded (`EEComplexUnitLoad`'s set cases that are one store);
/// false for one the C++ host does (a method, a reference count, the class's action, the scale's rule).
fn load_set(unit: u64, index: u32, io: &EeUnitsUnitSaveIo) -> bool {
    let launcher_class =
        if index == EE_UNITS_UNIT_LOAD_SET_LAUNCHER_CLASS { resolve_launcher_class(io.i as u32) } else { 0 };
    crate::units::rec::with_unit_mut(unit, |u| load_set_unit(u, index, io, launcher_class)).unwrap_or(false)
}

/// The C++ host with the load's plain stores in front of it.
pub(crate) struct ViewLoadHost<'a, H: SaveHost> {
    pub(crate) inner: &'a mut H,
    /// the unit's handle (its `RTSUnit*`)
    pub(crate) unit: u64,
}

impl<H: SaveHost> SaveHost for ViewLoadHost<'_, H> {
    fn op(&mut self, op: i32, index: u32, io: &mut EeUnitsUnitSaveIo) -> i32 {
        if op == EE_UNITS_UNIT_LOAD_SET && load_set(self.unit, index, io) {
            return 0;
        }
        self.inner.op(op, index, io)
    }
}

#[cfg(test)]
#[path = "unit_save_views_tests.rs"]
mod tests;
