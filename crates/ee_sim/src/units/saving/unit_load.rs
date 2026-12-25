//! Stream a unit into its arena records, preserving the original error labels.
//! Reacquire the record after each gameplay callback. Saved IDs remain in
//! pending_load_refs until pointer repair runs after the load.
//!
//! Kept quirks: the original's locals carried from one read to the next (`theValue`, `theFraction`, `theFlag`,
//! `theState`), the fractions copied into the `long`s whatever their read returned (`FinishLoad` turns them back),
//! the results it ignored (the first collision tile word, the times updated, the holder's id) or overwrote (the build
//! queue's, the citizen queue's and the cargo's sections; a held unit read failing on the last one), its four error
//! labels (`LoadFlags`, `LoadLegacy`, `LoadLateVersions`, `LoadFinalVersions`) and its version tests. A bool crosses
//! the callback as 0 or 1 (a hand-edited byte other than 0 or 1 becomes true, as in player_save.rs).

use crate::game_ids::ResourceType;
use crate::ids::TechnologyId;
use crate::ids::UnitHandle;
use crate::save_versions::LoadSource;
use crate::save_versions::{SaveFeature, SaveVersion};
use crate::unit_ids::EEUnitActionID;
use crate::units::dop_load::Restore;
use crate::units::dop_records::{RecordEdit, RecordUpdate, UnitEdit};
use crate::units::goals::EeUnitsGoalQueue;
use crate::units::save_prim::SaveIo;
use crate::units::unit_fields::{EeUnitsComplexUnitFields, EeUnitsRtsUnitFields, EeUnitsUnitFields};
use crate::units::unit_save::EeUnitsUnitSaveIn;
use crate::world::unit_fields::TurnOrder;
use crate::world::Unit;
use ee_base::fs::ResultCode as _;
use ee_base::math::types::{Ge3DPoint, GeColor, GeOrientation, U2DPointFloat};

/// Safe scoped access to a unit record field block so no `&mut` borrow is held across host callbacks.
pub trait RecordAccess<T> {
    fn get_with<R>(&mut self, f: impl FnOnce(&T) -> R, sim_world: &mut crate::World) -> R;
    fn set_with<R>(&mut self, f: impl FnOnce(&mut T) -> R, sim_world: &mut crate::World) -> R;
}

impl RecordAccess<EeUnitsComplexUnitFields> for EeUnitsComplexUnitFields {
    fn get_with<R>(&mut self, f: impl FnOnce(&EeUnitsComplexUnitFields) -> R, _sim_world: &mut crate::World) -> R {
        f(self)
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut EeUnitsComplexUnitFields) -> R, _sim_world: &mut crate::World) -> R {
        f(self)
    }
}

impl<T, A: RecordAccess<T> + ?Sized> RecordAccess<T> for &mut A {
    fn get_with<R>(&mut self, f: impl FnOnce(&T) -> R, sim_world: &mut crate::World) -> R {
        (**self).get_with(f, sim_world)
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut T) -> R, sim_world: &mut crate::World) -> R {
        (**self).set_with(f, sim_world)
    }
}

/// Only complex units suspend for goals, paths and reference releases.
/// The header and base unit are read directly in the opening edit.
struct ArenaUnit<'a, O> {
    records: &'a mut O,
    handle: UnitHandle,
}

impl<O: super::eu_more::UnitRecords> RecordAccess<EeUnitsComplexUnitFields> for ArenaUnit<'_, O> {
    fn get_with<R>(&mut self, f: impl FnOnce(&EeUnitsComplexUnitFields) -> R, sim_world: &mut crate::World) -> R {
        self.records.records(
            |world| {
                let unit = super::rec::unit_in(world, self.handle).expect("live unit");
                f(&unit.complex)
            },
            sim_world,
        )
    }
    fn set_with<R>(&mut self, f: impl FnOnce(&mut EeUnitsComplexUnitFields) -> R, sim_world: &mut crate::World) -> R {
        self.records.records(
            |world| {
                let unit = super::rec::unit_mut_in(world, self.handle).expect("live unit");
                f(&mut unit.complex)
            },
            sim_world,
        )
    }
}

/// A pending link to be resolved after all units are available.
#[derive(Clone, Copy)]
pub(super) enum Link {
    PatrolGroup,
    PreviousPart,
    NextPart,
    HomeBase,
    Container,
    GatheredResource,
    LastAttacker,
    BlockingUnit,
    Owner,
    Mine,
    Holder,
    Behavior,
    LastResource,
}
impl Link {
    pub(super) fn save_id(self, u: &mut Unit, id: u32) {
        match self {
            Self::PatrolGroup => {
                u.complex.patrol_group = None;
                u.pending_load_refs_mut().patrol_group = id;
            }
            Self::PreviousPart => {
                u.complex.previous_part = None;
                u.pending_load_refs_mut().previous_part = id;
            }
            Self::NextPart => {
                u.complex.next_part = None;
                u.pending_load_refs_mut().next_part = id;
            }
            Self::HomeBase => {
                u.complex.home_base = None;
                u.pending_load_refs_mut().home_base = id;
            }
            Self::Container => {
                u.complex.container = None;
                u.pending_load_refs_mut().container = id;
            }
            Self::GatheredResource => {
                u.complex.gathered_resource = None;
                u.pending_load_refs_mut().gathered_resource = id;
            }
            Self::LastAttacker => {
                u.complex.last_attacker = None;
                u.pending_load_refs_mut().last_attacker = id;
            }
            Self::BlockingUnit => {
                u.complex.blocking_unit = None;
                u.pending_load_refs_mut().blocking_unit = (id != u32::MAX).then(|| crate::ids::SavedUnitId::new(id));
            }
            Self::Owner => {
                u.complex.owner = None;
                u.pending_load_refs_mut().owner = id;
            }
            Self::Mine => {
                u.complex.mine = None;
                u.pending_load_refs_mut().mine = id;
            }
            Self::Holder => {
                u.complex.holder = None;
                u.pending_load_refs_mut().holder = id;
            }
            Self::Behavior => {
                u.complex.behavior = None;
                u.pending_load_refs_mut().behavior = id;
            }
            Self::LastResource => {
                u.complex.last_resource = None;
                u.pending_load_refs_mut().last_resource = id;
            }
        }
    }
}

/// Detach the owned queue before any goal destructor or file callback.
/// An in-range borrowed slot uses an empty stand-in for this section. An
/// out-of-range index uses the load's shared spare queue instead.
struct TakeSavedQueue(usize);
impl RecordUpdate for TakeSavedQueue {
    type Output = Option<crate::units::goals::EeUnitsGoalQueue>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        let u = crate::units::rec::unit_mut_in(world, unit)?;
        if self.0 >= u.goal_queue_count() {
            return None;
        }
        let empty = crate::units::goals::EeUnitsGoalQueue { unit: Some(unit), ..Default::default() };
        Some(match u.owned_goal_queue_mut(self.0) {
            Some(slot) => std::mem::replace(slot, empty),
            None => empty,
        })
    }
}

pub(super) trait Loader: Restore {
    /// Slice-backed imports can reject an impossible length before resizing.
    fn check_turret_count(&mut self, _count: i64) -> bool {
        true
    }
    fn link(&mut self, link: Link, id: u32, sim_world: &mut crate::World) {
        self.edit(UnitEdit::SavedLink(link, id), sim_world);
    }
    fn restore_pose(&mut self, pose: SavedPose, sim_world: &mut crate::World);
    fn release_attacker(&mut self, sim_world: &mut crate::World);
    fn release_owner(&mut self, sim_world: &mut crate::World);
    fn waypoints(&mut self, points: &mut super::waypoints::EeUnitsWaypoints) -> i32;
    fn goal_queues(&mut self, sim_world: &mut crate::World) -> i32;
    fn projectile_start(&mut self, value: &mut Ge3DPoint) -> ee_base::fs::Result<()>;
    fn location(&mut self, sim_world: &mut crate::World) -> i32;
    fn orientation(&mut self, value: &mut GeOrientation) -> i32;
    fn pair(&mut self, value: &mut U2DPointFloat) -> i32;
    fn color(&mut self, value: &mut GeColor) -> i32;
    fn path(&mut self, sim_world: &mut crate::World) -> i32;
    fn last_map_position(&mut self, value: &mut Ge3DPoint) -> ee_base::fs::Result<()>;
}
/// `kUnsetHeading` (0x446db0): `initial_contact_heading` before its read.
pub const EE_UNITS_UNSET_HEADING: f32 = -10000.0;

/// The reader: the host, the primitives, and the original's locals carried between reads.
struct R<'a, H: SaveIo> {
    host: &'a mut H,
    /// `theValue` (an `unsigned long`)
    value: i64,
    /// `theFraction`
    fraction: f32,
    /// `theFlag`
    flag: u8,
    /// `theState` (a `long`)
    state: i64,
    /// the file's minor version (the build queue's entries)
    minor: u32,
}

impl<H: SaveIo> R<'_, H> {
    fn long(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as i32;
        (self.host.read_long(&mut v).code(), i64::from(v))
    }
    fn ulong(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as u32;
        (self.host.read_ulong(&mut v).code(), i64::from(v))
    }
    fn ushort(&mut self, old: i64) -> (i32, i64) {
        let mut v = old as u16;
        (self.host.read_ushort(&mut v).code(), i64::from(v))
    }
    fn read_f(&mut self, mut v: f32) -> (i32, f32) {
        (self.host.read_float(&mut v).code(), v)
    }
    fn read_b(&mut self, old: u8) -> (i32, u8) {
        let mut v = old != 0;
        (self.host.read_bool(&mut v).code(), u8::from(v))
    }
    /// `inFile.Read(theValue)`
    fn value(&mut self) -> i32 {
        let (r, v) = self.ulong(self.value);
        self.value = v;
        r
    }
    /// `inFile.Read(theFraction)`
    fn fraction(&mut self) -> i32 {
        let (r, v) = self.read_f(self.fraction);
        self.fraction = v;
        r
    }
}

/// Reads an integer member (`long`, `unsigned long`, `unsigned short`) through scoped record access.
macro_rules! rd_int {
    (local, $r:expr, $p:expr, $f:ident, $op:ident) => {{
        let (res, v) = $r.$op($p.$f as i64);
        $p.$f = v as _;
        res
    }};
    ($arena:ident, $r:expr, $p:expr, $f:ident, $op:ident) => {{
        let old = $p.get_with(|rec| rec.$f, $arena) as i64;
        let (res, v) = $r.$op(old);
        $p.set_with(|rec| rec.$f = v as _, $arena);
        res
    }};
}
macro_rules! rd_long {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, long)
    };
}
macro_rules! rd_ulong {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, ulong)
    };
}
macro_rules! rd_ushort {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_int!($arena, $r, $p, $f, ushort)
    };
}
macro_rules! rd_part {
    (local, $rd:expr, $cx:expr, $codec:ident, $($field:ident).+) => {{
        let mut value = $cx.$($field).+;
        let status = $rd.host.$codec(&mut value).code();
        $cx.$($field).+ = value;
        status
    }};
    ($arena:ident, $rd:expr, $cx:expr, $codec:ident, $($field:ident).+) => {{
        let mut value = $cx.get_with(|x| x.$($field).+, $arena);
        let status = $rd.host.$codec(&mut value).code();
        $cx.set_with(|x| x.$($field).+ = value, $arena);
        status
    }};
}
macro_rules! rd_float {
    ($arena:ident, $r:expr, $p:expr, $($f:ident).+) => {
        rd_part!($arena, $r,$p,read_float,$($f).+)
    };
}
macro_rules! rd_bool {
    ($arena:ident, $r:expr, $p:expr, $f:ident) => {
        rd_part!($arena, $r, $p, read_bool, $f)
    };
}
/// Stores a value into a member (no read).
macro_rules! put {
    (local, $p:expr, $f:ident, $v:expr) => {
        $p.$f = $v
    };
    ($arena:ident, $p:expr, $f:ident, $v:expr) => {
        $p.set_with(|rec| rec.$f = $v, $arena)
    };
}
/// The original's `memcpy(&this->m, &theFraction, 4)`: the float's bits into the `long`'s low 32 bits.
macro_rules! put_bits {
    (local, $p:expr, $f:ident, $v:expr) => {
        $p.$f = ($v as f32).to_bits() as i32
    };
    ($arena:ident, $p:expr, $f:ident, $v:expr) => {
        $p.set_with(|rec| rec.$f = ($v as f32).to_bits() as i32, $arena)
    };
}

/// Runs the reads in order while each returns 0; the first non-zero result (0 when all read).
macro_rules! chain {
    ($($e:expr),+ $(,)?) => {{
        let mut r = 0;
        $( if r == 0 { r = $e; } )+
        r
    }};
}

/// `RTSUnit::Load`: the tile, the id, the flags (the editor selection cleared). The first read error.
pub fn rts_load(host: &mut impl SaveIo, rts: &mut EeUnitsRtsUnitFields) -> i32 {
    let [mut x, mut y] = rts.tile_or_far();
    let status = chain!(
        host.read_long(&mut x).code(),
        host.read_long(&mut y).code(),
        host.read_ulong(&mut rts.unit_id).code(),
        host.read_bool(&mut rts.is_queued_for_delete).code(),
    );
    rts.tile_xy = EeUnitsRtsUnitFields::tile_from_numbers(x, y);
    if status != 0 {
        return status;
    }
    // The editor selection is cleared even on a short read of its own byte.
    let status = host.read_bool(&mut rts.is_editor_selected).code();
    rts.is_editor_selected = false;
    chain!(status, host.read_bool(&mut rts.is_valid).code())
}

/// The saved fraction occupies the hit-point word until FinishLoad. A
/// truncated float still replaces that word with the bytes read so far.
pub fn unit_load(host: &mut impl SaveIo, rts: &mut EeUnitsRtsUnitFields, unit: &mut EeUnitsUnitFields) -> i32 {
    chain!(rts_load(host, rts), unit_load_rest(host, unit))
}

fn unit_load_rest(host: &mut impl SaveIo, unit: &mut EeUnitsUnitFields) -> i32 {
    let mut kind = unit.resource_type.saved();
    let status = host.read_ulong(&mut kind).code();
    unit.resource_type = ResourceType::from_saved(kind);
    if status != 0 {
        return status;
    }
    let mut fraction = 0.0;
    let status = host.read_float(&mut fraction).code();
    unit.hit_points = fraction.to_bits() as i32;
    let mut unused = 0;
    chain!(status, host.read_long(&mut unit.resource_amount).code(), host.read_long(&mut unused).code())
}

/// `EEComplexUnit::Load` after `EEUnit::Load` (its result `base`): the sections, the members, the version-dependent
/// tail in the original order. The caller reads the live state after a successful tail.
pub(super) fn complex_load_rest<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    host: &mut H,
    mut cx: C,
    inp: &EeUnitsUnitSaveIn,
    base: i32,
    initial_behavior: Option<crate::ids::BehaviorId>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut rd = R { host, value: 0, fraction: 0.0, flag: 0, state: 0, minor: inp.minor };
    let (major, minor) = (inp.major, inp.minor);
    let mut r = base;
    if r == 0 {
        // (a failed read goes on at LoadFlags, whose first read starts a new result)
        load_to_flags(&mut rd, &mut cx, initial_behavior, sim_world);
        r = cx.set_with(|fields| load_flags(&mut rd, fields, minor), sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::GatheredResource, rd.value as u32, sim_world);
            if r == 0 {
                r = rd_ulong!(sim_world, rd, cx, num_area_effects);
                if r == 0 {
                    r = rd_ulong!(sim_world, rd, cx, u2fc);
                }
            }
        }
        rd.host.release_attacker(sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::LastAttacker, rd.value as u32, sim_world);
        }
        rd.host.release_owner(sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::Owner, rd.value as u32, sim_world);
            if r == 0 {
                r = rd.fraction();
                put_bits!(sim_world, cx, garrison_count, rd.fraction);
                if r == 0 {
                    r = chain!(
                        rd_long!(sim_world, rd, cx, garrison_population),
                        rd_bool!(sim_world, rd, cx, is_paid_for),
                        rd_long!(sim_world, rd, cx, num_builders)
                    );
                }
            }
        }
        rd.value = 0xffff_ffff;
        rd.host.link(Link::Mine, u32::MAX, sim_world);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::Mine, rd.value as u32, sim_world);
            if r == 0 {
                r = chain!(
                    load_tint(rd.host, &mut cx, sim_world),
                    rd_bool!(sim_world, rd, cx, is_tinted),
                    rd_bool!(sim_world, rd, cx, is_locked),
                    rd_ulong!(sim_world, rd, cx, gate_direction),
                    rd_float!(sim_world, rd, cx, open_fraction),
                );
                if r == 0 {
                    r = chain!(rd.host.goal_queues(sim_world), load_effects(rd.host, &mut cx, sim_world));
                }
            }
        }
        rd.value = 0;
        if r == 0 {
            r = rd.value();
            rd.host.edit(UnitEdit::Herd(crate::ids::HerdHandle::from_raw(rd.value as u32 as usize)), sim_world);
        }
        rd.value = 0xffff_ffff;
        if r == 0 {
            // (its result not kept)
            rd.value();
            rd.host.link(Link::Holder, rd.value as u32, sim_world);
        }
        let (res, jumped) = crate::units::dop_load::held_units(rd.host, &mut rd.value, sim_world);
        r = res;
        if !jumped {
            r = load_to_late(&mut rd, &mut cx, sim_world);
        }
        // LoadLateVersions:
        if minor >= 0xc9 && r == 0 {
            r = rd_bool!(sim_world, rd, cx, is_foundation);
            if r == 0 && (major != 0 || minor >= 0xcd) {
                // (its loop reads into the original's `theState`)
                r = crate::units::dop_load::unit_variables(rd.host, &mut rd.state, sim_world);
            }
        }
    }
    // If there are no legacy defaults to install, a failed section must
    // not ask for the unit again after a callback.
    if r != 0 && minor >= 0xf3 && (major != 0 || minor >= 0xf4) {
        return r;
    }
    r = cx.set_with(|fields| load_versions(&mut rd, fields, major, minor, r), sim_world);
    if r == 0 && SaveVersion::new(major, minor).has(SaveFeature::BlockingUnit) {
        r = rd.value();
        if r == 0 {
            rd.host.link(Link::BlockingUnit, rd.value as u32, sim_world);
        }
    }
    if r == 0 && SaveVersion::new(major, minor).has(SaveFeature::UnitRoll) {
        r = chain!(
            rd_float!(sim_world, rd, cx, roll),
            rd_bool!(sim_world, rd, cx, is_packed),
            rd_bool!(sim_world, rd, cx, has_shift_queued_build),
        );
    }
    r
}

fn load_versions(
    rd: &mut R<'_, impl Loader>,
    cx: &mut EeUnitsComplexUnitFields,
    major: u32,
    minor: u32,
    mut r: i32,
) -> i32 {
    if minor >= 0xd3 && r == 0 {
        r = rd_long!(local, rd, cx, formation_rank);
        if r == 0 {
            r = rd_long!(local, rd, cx, water_state);
        }
    }
    if minor >= 0xd5 && r == 0 {
        r = rd_part!(local, rd, cx, last_map_position, last_map_position);
    }
    if minor >= 0xe2 && r == 0 {
        r = rd_ulong!(local, rd, cx, cloaked);
    }
    if minor >= 0xe8 && r == 0 {
        r = rd_ulong!(local, rd, cx, camouflage_timer);
    }
    // LoadFinalVersions:
    if major == 0 && minor <= 0xea {
        put!(local, cx, is_special_attack, false);
        put!(local, cx, disabled_reason, None);
    } else if r == 0 {
        r = rd_bool!(local, rd, cx, is_special_attack);
        if r == 0 {
            let (status, number) = rd.ulong(crate::ids::CalamityId::to_record(cx.disabled_reason).into());
            r = status;
            cx.disabled_reason = crate::ids::CalamityId::from_record(number as i32);
        }
    }
    if minor < 0xf3 {
        put!(local, cx, planet_id, 0);
    } else if r == 0 {
        r = rd_ushort!(local, rd, cx, planet_id);
    }
    if major == 0 && minor < 0xf4 {
        put!(local, cx, sight, 0.0);
    } else if r == 0 {
        r = rd_float!(local, rd, cx, sight);
    }
    if (major != 0 || minor >= 0xf5) && r == 0 {
        r = rd_ulong!(local, rd, cx, u32c);
    }
    if !SaveVersion::new(major, minor).has(SaveFeature::PushImmunity) {
        put!(local, cx, push_immune_until, 0);
    } else if r == 0 {
        r = rd_ulong!(local, rd, cx, push_immune_until);
    }
    r
}

fn load_flags(rd: &mut R<'_, impl SaveIo>, cx: &mut EeUnitsComplexUnitFields, minor: u32) -> i32 {
    // LoadFlags:
    let mut r = chain!(
        rd_ulong!(local, rd, cx, conversion_start_time),
        rd_ushort!(local, rd, cx, collision_state),
        rd_bool!(local, rd, cx, is_disabled),
        rd_bool!(local, rd, cx, is_deletable),
        rd_bool!(local, rd, cx, is_commandable),
        rd_bool!(local, rd, cx, is_animation_paused),
        rd_bool!(local, rd, cx, has_arrived),
        rd_bool!(local, rd, cx, is_path_done),
        rd_bool!(local, rd, cx, is_clearance_granted),
    );
    if r == 0 {
        r = rd_bool!(local, rd, cx, is_built);
    }
    // LoadLegacy:
    if minor <= 0x1b {
        for _ in 0..2 {
            if r == 0 {
                let (res, v) = rd.read_b(rd.flag);
                rd.flag = v;
                r = res;
            }
        }
    } else {
        if r == 0 {
            r = rd_float!(local, rd, cx, opacity);
        }
        if r == 0 {
            r = rd_bool!(local, rd, cx, is_cloaked);
        }
    }
    r
}

/// From the build queue to the times updated: the part a failed read leaves for `LoadFlags` (whose first read
/// starts a new result).
fn load_to_flags<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    rd: &mut R<'_, H>,
    cx: &mut C,
    initial_behavior: Option<crate::ids::BehaviorId>,
    sim_world: &mut crate::World,
) -> i32 {
    put!(sim_world, cx, initial_contact_heading, EE_UNITS_UNSET_HEADING);
    // Each count starts a fresh result, including after a short section.
    use crate::units::dop_load as dl;
    let (_, build) = dl::build_queue(rd.host, rd.minor);
    let (_, citizens) = dl::ids(rd.host, &mut rd.value);
    let (_, cargo) = dl::ids(rd.host, &mut rd.value);
    let mut waypoints = super::waypoints::EeUnitsWaypoints::default();
    let mut r = rd.host.waypoints(&mut waypoints);
    rd.host.edit(
        UnitEdit::Orders(super::dop_records::SavedOrders {
            behavior: initial_behavior,
            build,
            citizens,
            cargo,
            waypoints,
        }),
        sim_world,
    );
    if r != 0 {
        return r;
    }
    r = chain!(rd_part!(sim_world, rd, cx, projectile_start, projectile_start), rd.host.location(sim_world));
    if r != 0 {
        return r;
    }
    let (res, flag) = rd.read_b(rd.flag);
    rd.flag = flag;
    put!(sim_world, cx, is_firing_high, flag != 0);
    if res != 0 {
        return res;
    }
    // theScale
    let (res, scale) = rd.read_f(0.0);
    if res != 0 {
        return res;
    }
    let (status, pose) = read_pose(rd, cx, scale, sim_world);
    rd.host.restore_pose(pose, sim_world);
    if status != 0 {
        return status;
    }
    cx.set_with(|fields| load_motion(rd, fields), sim_world)
}

/// The action callback has finished. Turret angles, movement and timers
/// now come from one uninterrupted section of the primitive stream.
fn load_motion(rd: &mut R<'_, impl Loader>, cx: &mut EeUnitsComplexUnitFields) -> i32 {
    // thePartsResult and theCount
    let (parts, count) = rd.long(0);
    if parts == 0 && !rd.host.check_turret_count(count) {
        return 1;
    }
    let parts = chain!(parts, load_turrets(rd.host, cx, count));
    if parts != 0 {
        return parts;
    }
    let mut r = chain!(
        rd_float!(local, rd, cx, height),
        rd_float!(local, rd, cx, velocity),
        rd_float!(local, rd, cx, f220),
        rd_float!(local, rd, cx, f21c),
        {
            let (r, id) = rd.long(i64::from(TechnologyId::to_record(cx.current_research)));
            cx.current_research = TechnologyId::from_record(id as i32);
            r
        },
        rd_ulong!(local, rd, cx, animation),
        rd_ulong!(local, rd, cx, current_physics_action),
        {
            let (r, order) = rd.ulong(i64::from(cx.current_physics_order.raw()));
            match TurnOrder::from_raw(order as u32) {
                Some(order) => {
                    cx.current_physics_order = order;
                    r
                }
                None => 1,
            }
        },
        rd_ulong!(local, rd, cx, facing),
        rd_float!(local, rd, cx, launch_yaw),
    );
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, last_hit_points, rd.fraction);
    if r != 0 {
        return r;
    }
    r = chain!(
        rd_long!(local, rd, cx, exiting_unit_id),
        rd_long!(local, rd, cx, crew_hit_points),
        rd_long!(local, rd, cx, production_time)
    );
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, flight_time, rd.fraction);
    if r != 0 {
        return r;
    }
    r = chain!(
        rd_long!(local, rd, cx, reload_timer),
        rd_long!(local, rd, cx, cargo_room),
        rd_long!(local, rd, cx, rotting_away_time),
        rd_long!(local, rd, cx, target_search_timer),
        rd_long!(local, rd, cx, work_timer),
        rd_long!(local, rd, cx, regeneration_timer),
        rd_float!(local, rd, cx, heal_search_timer),
        rd_float!(local, rd, cx, collision_resolution_count),
        rd_long!(local, rd, cx, wake_timer),
        rd_long!(local, rd, cx, trail_effect_timer),
        rd_ulong!(local, rd, cx, ammunition),
        rd_ulong!(local, rd, cx, animation_time),
        rd.value(),
        rd_ulong!(local, rd, cx, weapon_tag_point),
    );
    if r != 0 {
        return r;
    }
    // (its result not kept)
    rd_ulong!(local, rd, cx, times_updated);
    0
}

// Commit even a partially decoded field. Seed its successor from the same
// live record after the read, so a file callback can change the next value.
fn load_tint(
    host: &mut impl Loader,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut pair = cx.get_with(|x| x.u0dc, sim_world);
    let status = host.pair(&mut pair);
    let mut detached = cx.set_with(
        |x| {
            x.u0dc = pair;
            x.is_detached_from_ai
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.read_bool(&mut detached).code();
    let mut color = cx.set_with(
        |x| {
            x.is_detached_from_ai = detached;
            x.color
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.color(&mut color);
    cx.set_with(|x| x.color = color, sim_world);
    status
}

fn load_effects(
    host: &mut impl SaveIo,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut conversion = cx.get_with(|x| x.conversion_effect.value, sim_world);
    let status = host.read_ulong(&mut conversion).code();
    let mut heal = cx.set_with(
        |x| {
            x.conversion_effect.value = conversion;
            x.heal_effect.value
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.read_ulong(&mut heal).code();
    cx.set_with(|x| x.heal_effect.value = heal, sim_world);
    status
}

/// The primitive stream from the model scale through the saved action.
/// A failed read still installs each field the decoder attempted. The first
/// operation that can reenter the simulation is starting the resolved action.
pub(super) struct SavedPose {
    pub(super) scale: f32,
    frame: u32,
    collision: Option<[i32; 2]>,
    pub(super) launcher: Option<u32>,
    links: [Option<u32>; 5],
    pub(super) action: Option<u32>,
}

impl SavedPose {
    pub(super) fn install(&self, unit: &mut Unit) {
        unit.physical_model.frame = self.frame;
        if let Some([x, y]) = self.collision {
            unit.complex.collision_tile.x = x;
            unit.complex.collision_tile.y = y;
        }
        let links = [Link::PatrolGroup, Link::PreviousPart, Link::NextPart, Link::HomeBase, Link::Container];
        for (link, saved) in links.into_iter().zip(self.links) {
            if let Some(id) = saved {
                link.save_id(unit, id);
            }
        }
    }
}

pub(super) struct PoseTarget {
    pub unit: UnitHandle,
    pub source: LoadSource,
    pub version: (u32, u32),
}

impl RecordUpdate<PoseTarget> for SavedPose {
    type Output = Option<EEUnitActionID>;
    fn apply(self, world: &mut crate::World, target: PoseTarget) -> Self::Output {
        let PoseTarget { unit, source, version: (major, minor) } = target;
        RecordEdit::Scale { saved: self.scale, source }.apply(world, unit);
        if let Some(index) = self.launcher {
            RecordEdit::LauncherClass(index).apply(world, unit);
        }
        let record = crate::units::rec::unit_mut_in(world, unit)?;
        self.install(record);
        let action = self.action?;
        // SavedId::Command writes zero for a unit between commands. A running game can
        // resume there. Scenarios and older saves still initialize such a unit to idle.
        if action == EEUnitActionID::kActionInvalid as u32
            && source == LoadSource::SavedGame
            && SaveVersion::new(major, minor).has(SaveFeature::RunningState)
        {
            record.complex.command = None;
            record.pending_load_refs_mut().no_command = true;
            return None;
        }
        let view = crate::world::view::UnitView::from_world_handle(world, unit)?;
        let class = view.class_in(world)?;
        saved_action(action, |action| crate::units::script::class_action(world, class.unit_class(), action).is_some())
    }
}

fn read_pose(
    rd: &mut R<'_, impl Loader>,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    scale: f32,
    sim_world: &mut crate::World,
) -> (i32, SavedPose) {
    let mut status = rd.value();
    let mut pose =
        SavedPose { scale, frame: rd.value as u32, collision: None, launcher: None, links: [None; 5], action: None };
    status = chain!(status, load_rotation(rd.host, cx, sim_world));
    if status != 0 {
        return (status, pose);
    }
    // The first collision word's result is ignored. Both words use theState.
    let (_, x) = rd.long(rd.state);
    let (res, y) = rd.long(x);
    rd.state = y;
    pose.collision = Some([x as i32, y as i32]);
    status = chain!(res, rd.value());
    if status != 0 {
        return (status, pose);
    }
    pose.launcher = Some(rd.value as u32);
    for link in &mut pose.links {
        status = rd.value();
        *link = Some(rd.value as u32);
        if status != 0 {
            return (status, pose);
        }
    }
    // The action has its own local, initialized to zero even on a short read.
    let (status, action) = rd.ulong(0);
    pose.action = Some(action as u32);
    (status, pose)
}

fn load_rotation(
    host: &mut impl Loader,
    cx: &mut impl RecordAccess<EeUnitsComplexUnitFields>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut velocity = cx.get_with(|x| x.angular_velocity, sim_world);
    let status = host.orientation(&mut velocity);
    let mut orientation = cx.set_with(
        |x| {
            x.angular_velocity = velocity;
            x.orientation
        },
        sim_world,
    );
    if status != 0 {
        return status;
    }
    let status = host.orientation(&mut orientation);
    cx.set_with(|x| x.orientation = orientation, sim_world);
    status
}

fn load_turrets(host: &mut impl SaveIo, cx: &mut EeUnitsComplexUnitFields, count: i64) -> i32 {
    if host.remaining_bytes().is_some_and(|remaining| count as u32 as usize > remaining / 4) {
        return 1;
    }
    cx.turret_angles = vec![0.; count as u32 as usize];
    cx.num_turret_angles = count as _;
    for angle in &mut cx.turret_angles {
        let status = host.read_float(angle).code();
        if status != 0 {
            return status;
        }
    }
    0
}

/// From the growth to the last resource: the part after the held units (a failed read goes on at
/// `LoadLateVersions`). The result.
fn load_to_late<H: Loader, C: RecordAccess<EeUnitsComplexUnitFields>>(
    rd: &mut R<'_, H>,
    cx: &mut C,
    sim_world: &mut crate::World,
) -> i32 {
    let mut r = cx.set_with(
        |cx| {
            chain!(
                rd_float!(local, rd, cx, growth),
                rd_bool!(local, rd, cx, b34f),
                rd_bool!(local, rd, cx, is_regrowing),
                rd_ulong!(local, rd, cx, num_attackers),
                rd_ulong!(local, rd, cx, grow_time),
                rd_ulong!(local, rd, cx, graze_time),
                rd_part!(local, rd, cx, read_ulong, fire_effect.value),
            )
        },
        sim_world,
    );
    if r != 0 {
        return r;
    }
    // the path's result is overwritten by the morale's first read
    rd.host.path(sim_world);
    r = cx.set_with(|cx| load_morale(rd, cx), sim_world);
    if r != 0 {
        return r;
    }
    r = rd.value();
    rd.host.link(Link::Behavior, rd.value as u32, sim_world);
    if r == 0 {
        r = rd_ushort!(sim_world, rd, cx, experience);
        if r == 0 {
            r = rd.value();
            rd.host.link(Link::LastResource, rd.value as u32, sim_world);
        }
    }
    r
}

fn load_morale(rd: &mut R<'_, impl SaveIo>, cx: &mut EeUnitsComplexUnitFields) -> i32 {
    let mut r = chain!(rd_long!(local, rd, cx, positive_morale), rd_long!(local, rd, cx, negative_morale));
    if r != 0 {
        return r;
    }
    r = rd.fraction();
    put_bits!(local, cx, power, rd.fraction);
    if r != 0 {
        return r;
    }
    chain!(
        rd_long!(local, rd, cx, power_regen_timer),
        rd_bool!(local, rd, cx, is_cloakable),
        rd_float!(local, rd, cx, initial_contact_location.x),
        rd_float!(local, rd, cx, initial_contact_location.y),
        rd_float!(local, rd, cx, initial_contact_location.z),
        rd_float!(local, rd, cx, initial_contact_heading),
    )
}

/// Load the depth's record types against the live unit.
pub(super) fn load_with<H: Loader>(
    host: &mut H,
    records: &mut impl super::eu_more::UnitRecords,
    handle: UnitHandle,
    inp: &EeUnitsUnitSaveIn,
    sim_world: &mut crate::World,
) -> i32 {
    let (status, depth, behavior) = records.records(
        |world| {
            let unit = super::rec::unit_mut_in(world, handle).expect("live unit");
            let depth = unit.rts.object_kind;
            let mut status = rts_load(host, &mut unit.rts);
            if status == 0 && depth.is_unit() {
                status = unit_load_rest(host, &mut unit.unit);
            }
            let behavior =
                if depth.is_complex() { crate::world::unit_fields::behavior_id_from_index(world, 5) } else { None };
            (status, depth, behavior)
        },
        sim_world,
    );
    if !depth.is_complex() {
        return status;
    }
    let status = complex_load_rest(host, ArenaUnit { records, handle }, inp, status, behavior, sim_world);
    if status != 0 || inp.live_state == 0 {
        return status;
    }
    // No callback occurs between the turret snapshot and the final live ID.
    // Queue only complete records, while the same world still owns the unit.
    records.records(
        |world| {
            let angles = super::rec::unit_in(world, handle).map_or_else(Vec::new, |unit| {
                let x = &unit.complex;
                x.turret_angles.iter().take(x.num_turret_angles.max(0) as usize).copied().collect()
            });
            match super::dop_load::live_state(host, inp.running_state != 0, angles) {
                Err(code) => code,
                Ok(state) => {
                    super::step::UnitStep::for_tick(world, handle).stage_live_state(state);
                    0
                }
            }
        },
        sim_world,
    )
}

/// The maxima `EEComplexUnit::FinishLoad` turns the saved fractions back into amounts with (the unit's stats' and
/// class's).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsFinishLoadIn {
    /// `mStats->mMaxHitPoints` (the last hit points' fraction)
    pub max_hit_points: i32,
    /// `mStats->mFlightTime`
    pub flight_time: i32,
    /// `GetUnitClass()->mGarrisonCapacity`
    pub garrison_capacity: i32,
    /// `mStats->mPower`
    pub power: i32,
}

/// The float a load left in a `long`'s first four bytes (`memcpy(&theFraction, &this->m, 4)`; little-endian).
fn bits_of(value: i32) -> f32 {
    f32::from_bits(value as u32)
}

/// One fraction back into an amount: `(long)(fraction * maximum + 0.00001f)`, at least 1 when the fraction is not 0.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
fn amount(fraction: f32, product: f32) -> i32 {
    let v = (product + 0.00001) as i32;
    if fraction != 0.0 && v == 0 {
        1
    } else {
        v
    }
}

/// `EEComplexUnit::FinishLoad`'s four fractions (0x5f3395), in its order and with its operand order.
pub fn finish_fractions(cx: &mut EeUnitsComplexUnitFields, input: &EeUnitsFinishLoadIn) {
    let f = bits_of(cx.last_hit_points);
    cx.last_hit_points = amount(f, input.max_hit_points as f32 * f);
    let f = bits_of(cx.flight_time);
    cx.flight_time = amount(f, f * input.flight_time as f32);
    let f = bits_of(cx.garrison_count);
    cx.garrison_count = amount(f, f * input.garrison_capacity as f32);
    let f = bits_of(cx.power);
    cx.power = amount(f, f * input.power as f32);
}

impl super::step::UnitStep<'_> {
    /// Finish the base unit after complex load callbacks. The saved fraction
    /// is untouched until both class and per-player stats can be resolved.
    pub(super) fn finish_load(self) {
        let Some(id) = self.key else { return };
        let Some(unit) = self.world.units().get(id) else { return };
        if unit.unit.unit_class.and_then(|class| self.world.class(class)).is_none() {
            return;
        }
        let Some(stats) = self.world.upgrade(unit.unit.stats) else { return };
        let max_hp = stats.fields.max_hit_points;
        let unit = self.world.units_mut().get_mut(id).expect("resolved unit");
        finish_hit_points(&mut unit.unit, max_hp);
    }
}

/// `EEUnit::FinishLoad`'s hit points (0x629973): rounded by `UMFloatToLong` (the UCRT's `lrintf`), unlike the four.
pub fn finish_hit_points(unit: &mut EeUnitsUnitFields, max_hit_points: i32) {
    let f = bits_of(unit.hit_points);
    let v = ee_base::math::um::lrintf(max_hit_points as f32 * f + 0.00001) as i32;
    unit.hit_points = if f != 0.0 && v == 0 { 1 } else { v };
}

#[cfg(test)]
#[path = "unit_load_tests.rs"]
mod tests;

#[cfg(test)]
pub(crate) use tests::loaded_built_flag;

/// Resolve the launcher before borrowing the unit vector from the same World.
pub(super) fn restore_launcher_class(w: &mut crate::World, id: crate::ids::UnitId, index: u32) {
    let class = if index == 0 || index == u32::MAX {
        None
    } else {
        w.unit_classes().handle_at(index as usize).map(|_| crate::ids::ClassId::new(index as u16))
    };
    if let Some(u) = w.units_mut().get_mut(id) {
        u.complex.launcher_class = class;
    }
}
pub(super) fn saved_scale(saved: f32, scenario: bool, class: impl FnOnce() -> Option<f32>) -> f32 {
    if scenario || saved == 0. {
        class().unwrap_or(if saved == 0. { 1. } else { saved })
    } else {
        saved
    }
}
/// Resolve an action to start. A legacy invalid action falls back to idle if the class offers it.
pub(super) fn saved_action(saved: u32, find: impl FnOnce(EEUnitActionID) -> bool) -> Option<EEUnitActionID> {
    match EEUnitActionID::from_id(saved).filter(|&action| find(action))? {
        EEUnitActionID::kActionInvalid => Some(EEUnitActionID::kActionIdle),
        action => Some(action),
    }
}

/// A closed path flag means the tile belongs to the pending list. The original
/// appended the tile even when a failed read left it only partially updated.
pub(super) fn pending_path<F: SaveIo>(
    file: &mut F,
    load: impl FnOnce(&mut F) -> (i32, [i32; 2]),
) -> (i32, Option<[i32; 2]>) {
    let mut closed = false;
    let r = file.read_bool(&mut closed).code();
    let (r, tile) = if r == 0 { load(file) } else { (r, [0, 0]) };
    (r, (!closed).then_some(tile))
}
/// Reinstall even a partially read queue before detaching its successor.
/// Goal loading may change the slot count, so both use the live record.
pub(super) struct QueueStep {
    finished: Option<(usize, EeUnitsGoalQueue)>,
    next: Option<usize>,
}

impl RecordUpdate for QueueStep {
    type Output = Option<EeUnitsGoalQueue>;
    fn apply(self, world: &mut crate::World, unit: UnitHandle) -> Self::Output {
        if let Some((index, queue)) = self.finished {
            crate::units::goals::QueueChange::Restore(index, queue).apply(world, unit);
        }
        TakeSavedQueue(self.next?).apply(world, unit)
    }
}

pub(super) fn load_queues<H: SaveIo>(
    file: &mut H,
    sim_world: &mut crate::World,
    mut step: impl FnMut(&mut H, QueueStep, &mut crate::World) -> Option<EeUnitsGoalQueue>,
    mut read: impl FnMut(&mut H, Option<&mut EeUnitsGoalQueue>, &mut crate::World) -> i32,
) -> i32 {
    let mut count = 0;
    let mut status = file.read_ulong(&mut count).code();
    let mut finished = None;
    for index in 0..=count {
        let next = (status == 0 && index < count).then_some(index as usize);
        if finished.is_none() && next.is_none() {
            break;
        }
        let mut queue = step(file, QueueStep { finished: finished.take(), next }, sim_world);
        let Some(slot) = next else { break };
        status = read(file, queue.as_mut(), sim_world);
        finished = queue.map(|q| (slot, q));
    }
    status
}
