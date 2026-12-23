//! Calamity serialization and the game implementation of the
//! simulation's typed contagion operations.

use ee_sim::ids::{CalamityClassHandle, CastHandle, ContagionFunctorHandle, UnitHandle};
use ee_sim::world::heads::CalamityHead;

use ee_sim::tech::calamity_record::*;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor};
use ee_sim::tech::contagion_save::*;
use ee_sim::tech::contagion_store::*;

use super::calamity_hosts::*;
use super::persistent::Pf;
use ee_base::fs::FileHandle;
use ee_data::value_codecs::{point_3d_load, point_3d_save, rect_load, rect_save};

use ee_base::fs::ResultCode as _;

/// `kErrorOK` (lle_enums.h).
const ERROR_OK: i32 = 0;

/// The I/O context of one calamity's Load or Save.
struct CalamityIoCtx<'a> {
    sim_world: &'a ee_sim::World,
    calamity: &'a mut CalamityHead,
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
        unit_id_or_none(self.calamity.links.mTargetUnit, sim_world)
    }
    fn caster_id(&mut self, sim_world: &ee_sim::World) -> u32 {
        unit_id_or_none(self.calamity.links.mCasterUnit, sim_world)
    }

    fn rectangle(&mut self) -> i32 {
        let mut r = self.calamity.links.mRectangle;
        let mut file = self.file.0;
        if self.loading {
            let code = rect_load(&mut file).map(|v| r = v).code();
            self.calamity.links.mRectangle = r;
            code
        } else {
            rect_save(&r, &mut file).code()
        }
    }
    fn target_location(&mut self) -> i32 {
        let mut at = self.calamity.links.mTargetLocation;
        let code = point_io(&mut at, self.file.0, self.loading);
        self.calamity.links.mTargetLocation = at;
        code
    }
    fn shake_location(&mut self) -> i32 {
        let mut at = self.calamity.links.mShakeLocation;
        let code = point_io(&mut at, self.file.0, self.loading);
        self.calamity.links.mShakeLocation = at;
        code
    }
    fn effect_generation(&mut self) -> i32 {
        effect_generations(self.calamity, self.file, self.loading)
    }
    fn class(&mut self) -> i32 {
        ee_gamecpp_calamity_io_class(self.sim_world, self.calamity, self.file.0, self.loading)
    }
    fn tile_x(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity, self.file.0, self.loading, false)
    }
    fn tile_y(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity, self.file.0, self.loading, true)
    }
    fn effect_handle(&mut self) -> i32 {
        let mut value = self.calamity.links.mEffectHandle.mValue;
        if self.loading {
            let result = self.file.read_ulong(&mut value) as i32;
            self.calamity.links.mEffectHandle.mValue = value;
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
fn unit_id_or_none(unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> u32 {
    unit.map_or(u32::MAX, |unit| crate::gamecpp::records::with_unit(unit.raw(), |rec| rec.rts.mUnitID, sim_world))
}

/// The effect generations as `FSLoadVector` / `FSSaveVector` (ee/EEVectorIO.h) read and wrote them: the count, then
/// each `long`; a load appends to the six the construction made; the last read's result, the first write error.
fn effect_generations(c: &mut CalamityHead, f: Pf, loading: bool) -> i32 {
    if loading {
        let mut size: u32 = 0;
        let mut result = f.read_ulong(&mut size) as i32;
        let mut element: i32 = 0;
        for _ in 0..size {
            result = f.read_long(&mut element) as i32;
            c.tail.mEffectGeneration.push(element);
        }
        return result;
    }
    let values = &c.tail.mEffectGeneration;
    let mut result = f.write_ulong(values.len() as u32) as i32;
    for &v in values {
        if result != ERROR_OK {
            break;
        }
        result = f.write_long(v) as i32;
    }
    result
}

/// EECalamity::Load (`loading`) or Save: the calamity's record read from or written to the saved game (the class by
/// id; target and caster as ids, -1 if none); the first error.
pub fn ee_gamecpp_calamity_io(
    calamity: &mut CalamityHead,
    file: ee_base::fs::FileHandle,
    loading: bool,
    sim_world: &ee_sim::World,
) -> i32 {
    let fields = calamity.fields;
    let mut io = CalamityIoCtx { sim_world, calamity, file: Pf(file), loading };
    if loading {
        let mut f = fields;
        let result = ee_sim::tech::calamity_record::load(&mut io, &mut f);
        io.calamity.fields = f;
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

/// The class whose contagions a functor's handle names: a class's functor goes by the number of the class.
fn class_of(functor: Option<ContagionFunctorHandle>) -> Option<CalamityClassHandle> {
    functor.and_then(|functor| CalamityClassHandle::from_raw(functor.raw()))
}

/// A helper with no cast ends before any of these callbacks.
const HELPED: &str = "a contagion helper's cast";

impl ContagionRuntime for GameContagion {
    fn functor(&self, id: Option<ContagionFunctorHandle>, sim_world: &ee_sim::World) -> ContagionFunctor {
        let class = class_of(id).and_then(|class| sim_world.calamity_class_records.get(class));
        class.and_then(|class| class.functor).expect("a class with contagions")
    }
    fn cast(&self, calamity: Option<CastHandle>, sim_world: &ee_sim::World) -> Cast {
        super::calamity_objects::cast(calamity, sim_world)
    }
    fn update_timers(
        &mut self,
        functor: Option<ContagionFunctorHandle>,
        calamity: Option<CastHandle>,
        elapsed: f32,
        sim_world: &mut ee_sim::World,
    ) {
        let class = class_of(functor).and_then(|class| sim_world.calamity_class_records.get_mut(class));
        let functor = class.and_then(|class| class.functor.as_mut()).expect("a class with contagions");
        functor.update(elapsed, &mut sim_world.active_casts.head_mut(calamity.expect(HELPED)).fields);
    }
}

impl ContagionIo for GameContagion {
    fn calamity_checksum(&mut self, calamity: Option<CastHandle>, sim_world: &ee_sim::World) -> i32 {
        super::calamity_objects::ee_gamecpp_calamity_checksum(super::records::calamity(
            calamity.expect(HELPED),
            sim_world,
        ))
    }
    fn calamity_dump(&mut self, calamity: Option<CastHandle>, file: FileHandle, sim_world: &mut ee_sim::World) {
        super::calamity_objects::calamity_dump(calamity.expect(HELPED), file, sim_world);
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
