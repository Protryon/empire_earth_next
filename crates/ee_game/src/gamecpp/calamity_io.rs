//! Calamity serialization and the game implementation of the
//! simulation's typed contagion operations.

use std::ffi::c_void;

use ee_sim::tech::calamity_record::*;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor};
use ee_sim::tech::contagion_save::*;
use ee_sim::tech::contagion_store::*;

use super::calamity_hosts::*;
use super::persistent::Pf;
use ee_base::fs::FileHandle;
use ee_data::value_codecs::{point_3d_load, point_3d_save, rect_load, rect_save};

use super::P;
use ee_base::fs::ResultCode as _;

/// `kErrorOK` (lle_enums.h).
const ERROR_OK: i32 = 0;

/// The I/O context of one calamity's Load or Save.
struct CalamityIoCtx<'a> {
    db: &'a ee_sim::tech::calamity_record::Calamities,
    calamity: P,
    file: Pf,
    loading: bool,
}

impl ee_sim::tech::calamity_record::CalamityIo for CalamityIoCtx<'_> {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        self.file.read_ulong(out) as i32
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        self.file.read_long(out) as i32
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        self.file.read_f32(out) as i32
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        self.file.read_bool(out) as i32
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.file.write_ulong(value) as i32
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.file.write_long(value) as i32
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file.write_f32(value) as i32
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file.write_bool(value) as i32
    }
}
impl CalamityFile for CalamityIoCtx<'_> {
    fn target_id(&mut self, sim_world: &ee_sim::World) -> u32 {
        unit_id_or_none(crate::gamecpp::records::calamity_links(self.calamity).mTargetUnit, sim_world)
    }
    fn caster_id(&mut self, sim_world: &ee_sim::World) -> u32 {
        unit_id_or_none(crate::gamecpp::records::calamity_links(self.calamity).mCasterUnit, sim_world)
    }

    fn rectangle(&mut self) -> i32 {
        let mut r = crate::gamecpp::records::calamity_links(self.calamity).mRectangle;
        let mut file = self.file.0;
        if self.loading {
            let code = rect_load(&mut file).map(|v| r = v).code();
            crate::gamecpp::records::edit_calamity(self.calamity, |h| h.links.mRectangle = r);
            code
        } else {
            rect_save(&r, &mut file).code()
        }
    }
    fn target_location(&mut self) -> i32 {
        let mut at = crate::gamecpp::records::calamity_links(self.calamity).mTargetLocation;
        let code = point_io(&mut at, self.file.0, self.loading);
        crate::gamecpp::records::edit_calamity(self.calamity, |h| h.links.mTargetLocation = at);
        code
    }
    fn shake_location(&mut self) -> i32 {
        let mut at = crate::gamecpp::records::calamity_links(self.calamity).mShakeLocation;
        let code = point_io(&mut at, self.file.0, self.loading);
        crate::gamecpp::records::edit_calamity(self.calamity, |h| h.links.mShakeLocation = at);
        code
    }
    fn effect_generation(&mut self) -> i32 {
        effect_generations(self.calamity, self.file, self.loading)
    }
    fn class(&mut self) -> i32 {
        ee_gamecpp_calamity_io_class(self.db, self.calamity as *mut c_void, self.file.0, self.loading)
    }
    fn tile_x(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity as *mut c_void, self.file.0, self.loading, false)
    }
    fn tile_y(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity as *mut c_void, self.file.0, self.loading, true)
    }
    fn effect_handle(&mut self) -> i32 {
        let mut value = crate::gamecpp::records::calamity_links(self.calamity).mEffectHandle.mValue;
        if self.loading {
            let result = self.file.read_ulong(&mut value) as i32;
            crate::gamecpp::records::edit_calamity(self.calamity, |h| h.links.mEffectHandle.mValue = value);
            result
        } else {
            self.file.write_ulong(value) as i32
        }
    }
}

/// A location's `Load` or `Save` (GE3DPoint: three floats).
fn point_io(p: &mut ee_base::math::types::Ge3DPoint, mut file: FileHandle, loading: bool) -> i32 {
    if loading {
        point_3d_load(&mut file).map(|v| *p = v).code()
    } else {
        point_3d_save(p, &mut file).code()
    }
}

/// `unit != NULL ? unit->GetUnitID() : -1` (an id as unsigned long).
fn unit_id_or_none(unit: P, sim_world: &ee_sim::World) -> u32 {
    if unit == 0 {
        u32::MAX
    } else {
        crate::gamecpp::records::with_unit(unit, |rec| rec.rts.mUnitID, sim_world)
    }
}

/// The effect generations as `FSLoadVector` / `FSSaveVector` (ee/EEVectorIO.h) read and wrote them: the count, then
/// each `long`; a load appends to the six the construction made; the last read's result, the first write error.
fn effect_generations(c: P, f: Pf, loading: bool) -> i32 {
    if loading {
        let mut size: u32 = 0;
        let mut result = f.read_ulong(&mut size) as i32;
        let mut element: i32 = 0;
        for _ in 0..size {
            result = f.read_long(&mut element) as i32;
            super::records::edit_calamity(c, |h| h.tail.mEffectGeneration.push(element));
        }
        return result;
    }
    let values = super::records::with_calamity(c, |h| h.tail.mEffectGeneration.clone());
    let mut result = f.write_ulong(values.len() as u32) as i32;
    for v in values {
        if result != ERROR_OK {
            break;
        }
        result = f.write_long(v) as i32;
    }
    result
}

/// EECalamity::Load (`loading`) or Save: the calamity's record read from or written to the saved game (the class by
/// id; target and caster as ids, -1 if none); the first error.
///
/// # Safety
/// `calamity` and `file` are live.
pub fn ee_gamecpp_calamity_io(
    db: &ee_sim::tech::calamity_record::Calamities,
    calamity: *mut c_void,
    file: ee_base::fs::FileHandle,
    loading: bool,
    sim_world: &ee_sim::World,
) -> i32 {
    let c = calamity as P;
    let mut io = CalamityIoCtx { db, calamity: c, file: Pf(file), loading };
    let fields = super::records::calamity_fields(c);
    if loading {
        let mut f = fields;
        let result = ee_sim::tech::calamity_record::load(&mut io, &mut f);
        super::records::edit_calamity(c, |h| h.fields = f);
        result
    } else {
        let f = fields;
        ee_sim::tech::calamity_record::save(&mut io, &f, sim_world)
    }
}

/// Simulation owns the helpers and runs the spread algorithm. Game operations
/// run synchronously so capture events and unit reference changes stay ordered.
pub(crate) struct GameContagion;

pub(crate) fn contagion(owner: &dyn ee_sim::world::game_hooks::GameWorld) -> ContagionSession<'_, GameContagion> {
    ContagionSession::new(owner, GameContagion)
}

impl ContagionRuntime for GameContagion {
    fn class_flags(&mut self, calamity: u64) -> u32 {
        let class = crate::gamecpp::records::calamity_links(calamity as P).mClass;
        crate::gamecpp::records::calamity_class(class).mClassFlags
    }

    fn functor(&self, id: u64) -> ContagionFunctor {
        super::records::contagion_functor(id as P)
    }
    fn cast(&self, calamity: u64) -> Cast {
        super::calamity_objects::cast(calamity as P)
    }
    fn update_timers(&mut self, functor: u64, calamity: u64, elapsed: f32) {
        // One lock covers both records: update a copy of the functor, then store it.
        let mut class = super::records::contagion_functor(functor as P);
        super::records::edit_calamity(calamity as P, |h| class.update(elapsed, &mut h.fields));
        super::records::edit_contagion_functor(functor as P, |f| *f = class);
    }
}

impl ContagionIo for GameContagion {
    fn calamity_checksum(&mut self, calamity: u64) -> i32 {
        super::calamity_objects::ee_gamecpp_calamity_checksum(calamity as *mut c_void)
    }
    fn calamity_functor(&mut self, calamity: u64) -> u64 {
        let class = crate::gamecpp::records::calamity_links(calamity as P).mClass;
        crate::gamecpp::records::calamity_class(class).mFunctor as P as u64
    }
    fn calamity_dump(&mut self, calamity: u64, file: FileHandle, sim_world: &mut ee_sim::World) {
        super::calamity_objects::calamity_dump(calamity as P, file, sim_world);
    }
    fn text(&mut self, file: FileHandle, text: &str, sim_world: &mut ee_sim::World) {
        super::write_dump_text(file, text, sim_world);
    }
    fn number(&mut self, file: FileHandle, number: ContagionNumber<'_>) -> i32 {
        let f = Pf(file);
        (match number {
            ContagionNumber::ReadUlong(v) => f.read_ulong(v),
            ContagionNumber::ReadLong(v) => f.read_long(v),
            ContagionNumber::ReadFloat(v) => f.read_f32(v),
            ContagionNumber::WriteUlong(v) => f.write_ulong(v),
            ContagionNumber::WriteLong(v) => f.write_long(v),
            ContagionNumber::WriteFloat(v) => f.write_f32(v),
        }) as i32
    }
}
