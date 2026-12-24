//! Calamity serialization and the game implementation of the
//! simulation's typed contagion operations.

use ee_sim::ids::{CalamityClassHandle, CastHandle, ContagionFunctorHandle, UnitHandle};
use ee_sim::world::heads::CalamityHead;

use ee_sim::tech::calamity_record::*;
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor};
use ee_sim::tech::contagion_save::*;
use ee_sim::tech::contagion_store::*;

use super::calamity_hosts::*;
use ee_data::value_codecs::{point_3d_load, point_3d_save, rect_load, rect_save};

use ee_base::fs::{FsFile as _, FsWrite as _, GameFile, ResultCode as _};

/// The I/O context of one calamity's Load or Save.
struct CalamityIoCtx<'a> {
    sim_world: &'a ee_sim::World,
    calamity: &'a mut CalamityHead,
    file: &'a mut GameFile,
    loading: bool,
}

impl ee_sim::tech::calamity_record::CalamityIo for CalamityIoCtx<'_> {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        self.file.read_u32().store_in(out)
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        self.file.read_i32().store_in(out)
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        self.file.read_f32().store_in(out)
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        self.file.read_bool().store_in(out)
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        self.file.write_u32(value).code()
    }
    fn write_long(&mut self, value: i32) -> i32 {
        self.file.write_i32(value).code()
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        self.file.write_f32(value).code()
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        self.file.write_bool(value).code()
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
        let mut file = &mut *self.file;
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
        let code = point_io(&mut at, self.file, self.loading);
        self.calamity.links.mTargetLocation = at;
        code
    }
    fn shake_location(&mut self) -> i32 {
        let mut at = self.calamity.links.mShakeLocation;
        let code = point_io(&mut at, self.file, self.loading);
        self.calamity.links.mShakeLocation = at;
        code
    }
    fn effect_generation(&mut self) -> i32 {
        effect_generations(self.calamity, self.file, self.loading)
    }
    fn class(&mut self) -> i32 {
        ee_gamecpp_calamity_io_class(self.sim_world, self.calamity, self.file, self.loading)
    }
    fn tile_x(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity, self.file, self.loading, false)
    }
    fn tile_y(&mut self) -> i32 {
        ee_gamecpp_calamity_io_tile(self.calamity, self.file, self.loading, true)
    }
    fn effect_handle(&mut self) -> i32 {
        let mut value = self.calamity.links.mEffectHandle.mValue;
        if self.loading {
            let result = self.file.read_u32().store_in(&mut value);
            self.calamity.links.mEffectHandle.mValue = value;
            result
        } else {
            self.file.write_u32(value).code()
        }
    }
}

/// A location's `Load` or `Save` (GE3DPoint: three floats).
fn point_io(p: &mut ee_base::math::types::Ge3DPoint, file: &mut GameFile, loading: bool) -> i32 {
    if loading {
        point_3d_load(file).map(|v| *p = v).code()
    } else {
        point_3d_save(p, file).code()
    }
}

/// `unit != NULL ? unit->GetUnitID() : -1` (an id as unsigned long).
fn unit_id_or_none(unit: Option<UnitHandle>, sim_world: &ee_sim::World) -> u32 {
    unit.map_or(u32::MAX, |unit| crate::gamecpp::records::with_unit(unit, |rec| rec.rts.mUnitID, sim_world))
}

/// The effect generations as `FSLoadVector` / `FSSaveVector` (ee/EEVectorIO.h) read and wrote them: the count, then
/// each `long`; a load appends to the six the construction made; the last read's result, the first write error.
fn effect_generations(c: &mut CalamityHead, file: &mut GameFile, loading: bool) -> i32 {
    if loading {
        let mut size: u32 = 0;
        let mut result = file.read_u32().store_in(&mut size);
        let mut element: i32 = 0;
        for _ in 0..size {
            result = file.read_i32().store_in(&mut element);
            c.tail.mEffectGeneration.push(element);
        }
        return result;
    }
    let values = &c.tail.mEffectGeneration;
    let mut write = || {
        file.write_u32(values.len() as u32)?;
        values.iter().try_for_each(|&value| file.write_i32(value))
    };
    write().code()
}

/// EECalamity::Load (`loading`) or Save: the calamity's record read from or written to the saved game (the class by
/// id; target and caster as ids, -1 if none); the first error.
pub fn ee_gamecpp_calamity_io(
    calamity: &mut CalamityHead,
    file: &mut ee_base::fs::GameFile,
    loading: bool,
    sim_world: &ee_sim::World,
) -> i32 {
    let fields = calamity.fields;
    let mut io = CalamityIoCtx { sim_world, calamity, file, loading };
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
    fn calamity_dump(&mut self, calamity: Option<CastHandle>, sim_world: &ee_sim::World) -> String {
        super::calamity_objects::calamity_dump(calamity.expect(HELPED), sim_world)
    }
    fn number(&mut self, file: &mut GameFile, number: ContagionNumber<'_>) -> i32 {
        match number {
            ContagionNumber::ReadUlong(v) => file.read_u32().store_in(v),
            ContagionNumber::ReadLong(v) => file.read_i32().store_in(v),
            ContagionNumber::ReadFloat(v) => file.read_f32().store_in(v),
            ContagionNumber::WriteUlong(v) => file.write_u32(v).code(),
            ContagionNumber::WriteLong(v) => file.write_i32(v).code(),
            ContagionNumber::WriteFloat(v) => file.write_f32(v).code(),
        }
    }
}
