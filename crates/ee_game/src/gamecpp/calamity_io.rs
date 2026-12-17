//! Calamity serialization, updates, and the game implementation of the
//! simulation's typed contagion operations.

use std::ffi::c_void;

use ee_sim::tech::calamity_record::*;
use ee_sim::tech::calamity_update::{EeCalamityCall, EeCalamityParams, EeCalamityState};
use ee_sim::tech::contagion_functor::{Cast, ContagionFunctor};
use ee_sim::tech::contagion_save::*;
use ee_sim::tech::contagion_store::*;
use ee_sim::tech::{calamity_start, calamity_update, calamity_views};

use super::calamity::{calamity_call, ee_gamecpp_calamity_set_state, ee_gamecpp_calamity_state};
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
    fn target_id(&mut self) -> u32 {
        unit_id_or_none(crate::gamecpp::records::cal_links(self.calamity).mTargetUnit as P)
    }
    fn caster_id(&mut self) -> u32 {
        unit_id_or_none(crate::gamecpp::records::cal_links(self.calamity).mCasterUnit as P)
    }

    fn rectangle(&mut self) -> i32 {
        let r = &mut crate::gamecpp::records::cal_links(self.calamity).mRectangle;
        let mut file = self.file.0;
        if self.loading {
            rect_load(r, &mut file).code()
        } else {
            rect_save(r, &mut file).code()
        }
    }
    fn target_location(&mut self) -> i32 {
        point_io(&mut crate::gamecpp::records::cal_links(self.calamity).mTargetLocation, self.file.0, self.loading)
    }
    fn shake_location(&mut self) -> i32 {
        point_io(&mut crate::gamecpp::records::cal_links(self.calamity).mShakeLocation, self.file.0, self.loading)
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
        let handle = &mut crate::gamecpp::records::cal_links(self.calamity).mEffectHandle;
        if self.loading {
            let mut value = handle.mValue;
            let result = self.file.read_ulong(&mut value) as i32;
            handle.mValue = value;
            result
        } else {
            self.file.write_ulong(handle.mValue) as i32
        }
    }
}

/// A location's `Load` or `Save` (GE3DPoint: three floats).
fn point_io(p: &mut ee_base::math::types::Ge3DPoint, mut file: FileHandle, loading: bool) -> i32 {
    if loading {
        point_3d_load(p, &mut file).code()
    } else {
        point_3d_save(p, &mut file).code()
    }
}

/// `unit != NULL ? unit->GetUnitID() : -1` (an id as unsigned long).
fn unit_id_or_none(unit: P) -> u32 {
    if unit == 0 {
        u32::MAX
    } else {
        crate::gamecpp::records::rts(unit).mUnitID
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
            super::records::cal_tail(c).mEffectGeneration.push(element);
        }
        return result;
    }
    let values = super::records::cal_tail(c).mEffectGeneration.clone();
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
) -> i32 {
    let c = calamity as P;
    let mut io = CalamityIoCtx { db, calamity: c, file: Pf(file), loading };
    let fields = super::records::ref_mut(crate::gamecpp::records::cal_fields(c));
    if loading {
        let mut f = *fields;
        let result = ee_sim::tech::calamity_record::load(&mut io, &mut f);
        *fields = f;
        result
    } else {
        let f = *fields;
        ee_sim::tech::calamity_record::save(&mut io, &f)
    }
}

/// A class's run's host (game core round 25: Rust's; was ee/EECalamityUpdate.h's C++ `EECalamityUpdateHost`, made
/// and deleted around each run): the class, the calamity, its class's sound and secondary sound (UpdateSound's), the
/// last units-near search, a class step's object for its next step (the cloak's area effect), the steps' tile
/// searches and their own unit searches.
pub struct CalHost {
    pub class: P,
    pub calamity: P,
    pub sounds: [P; 2],
    pub units: Vec<u64>,
    pub pending: P,
    pub tiles: Vec<ee_sim::units::uu_tiles::Tile>,
    pub scratch: Vec<u64>,
}

struct ClassRun<'a> {
    owner: &'a crate::sim_world::WorldCell,
    env: &'a ee_sim::world::environment::Environment,
    host: CalHost,
}

impl calamity_update::CalamityHost for ClassRun<'_> {
    fn call(&mut self, state: &mut EeCalamityState, call: &EeCalamityCall) -> calamity_update::EeCalamityReply {
        use calamity_update::EeCalamityOp;
        use calamity_views::Subject;
        if let Some(subject) = calamity_views::subject(call.op) {
            let op = match subject {
                Subject::Target => Some(EeCalamityOp::TargetHandle),
                Subject::Caster => Some(EeCalamityOp::CasterHandle),
                Subject::Tile => None,
            };
            // Handle discovery synchronizes the running state and can reenter
            // the game. No callback may run inside the world read.
            let handle = op.map_or(0, |op| {
                calamity_call(self.owner, self.env, &mut self.host, state, &EeCalamityCall::new(op)).key
            });
            if let Some(reply) =
                self.owner.inspect(std::panic::Location::caller(), |world| calamity_views::answer(world, handle, call))
            {
                return reply;
            }
        }
        calamity_call(self.owner, self.env, &mut self.host, state, call)
    }
}

/// The active phase owns its input, including the time step only for updates.
pub fn class_run(
    owner: &crate::sim_world::WorldCell,
    env: &ee_sim::world::environment::Environment,
    phase: ee_sim::tech::calamity_class::Phase,
    class: P,
    calamity: P,
    params: &EeCalamityParams,
    sounds: [P; 2],
) -> i32 {
    use ee_sim::tech::calamity_class::Phase;
    use ee_sim::tech::calamity_orders::OrderPhase;
    if let Some(order) = OrderPhase::select(params.class_enum, phase) {
        let links = *super::records::cal_links(calamity);
        let at = links.mTargetLocation;
        let units = [links.mCasterUnit as u64, links.mTargetUnit as u64];
        let prepared =
            owner.inspect(std::panic::Location::caller(), |world| order.prepare(world, units, [at.x, at.y, at.z]));
        if let Some(observation) = prepared.observation() {
            super::calamity::capture_order(observation);
        }
        return prepared.execute(owner);
    }
    let host =
        CalHost { class, calamity, sounds, units: Vec::new(), pending: 0, tiles: Vec::new(), scratch: Vec::new() };
    let mut state = ee_gamecpp_calamity_state(calamity as *mut c_void);
    let mut run = ClassRun { owner, env, host };
    let r = match phase {
        Phase::Start => calamity_start::start(&mut run, &mut state, params) as i32,
        Phase::Stop => {
            calamity_start::stop(&mut run, &mut state, params);
            0
        }
        Phase::Update { elapsed } => calamity_update::update(&mut run, &mut state, params, elapsed) as i32,
    };
    ee_gamecpp_calamity_set_state(&state, calamity as *mut c_void);
    r
}

/// Simulation owns the helpers and runs the spread algorithm. Game operations
/// run synchronously so capture events and unit reference changes stay ordered.
pub(crate) struct GameContagion;

pub(crate) fn contagion(owner: &dyn ee_sim::world::game_hooks::GameWorld) -> ContagionSession<'_, GameContagion> {
    ContagionSession::new(owner, GameContagion)
}

impl ContagionIo for GameContagion {
    fn class_flags(&mut self, calamity: u64) -> u32 {
        let class = super::records::cal_links(calamity as P).mClass as P;
        super::records::kl_mut(class).mClassFlags
    }

    fn functor(&self, id: u64) -> ContagionFunctor {
        *super::calamity_objects::fobj(id as P)
    }
    fn cast(&self, calamity: u64) -> Cast {
        super::calamity_objects::cast(calamity as P)
    }
    fn timers(&mut self, functor: u64, calamity: u64) -> (&mut ContagionFunctor, &mut EeCalamityFields) {
        (super::calamity_objects::fobj(functor as P), super::calamity_objects::cal(calamity as P))
    }
    fn calamity_checksum(&mut self, calamity: u64) -> i32 {
        super::calamity_objects::ee_gamecpp_calamity_checksum(calamity as *mut c_void)
    }
    fn calamity_functor(&mut self, calamity: u64) -> u64 {
        let class = super::records::cal_links(calamity as P).mClass as P;
        super::records::kl_mut(class).mFunctor as P as u64
    }
    fn calamity_dump(&mut self, calamity: u64, file: u64) {
        super::calamity_objects::calamity_dump(calamity as P, FileHandle::from_raw(file as P));
    }
    fn text(&mut self, file: u64, text: &str) {
        super::write_dump_text(FileHandle::from_raw(file as P), text);
    }
    fn number(&mut self, file: u64, number: ContagionNumber<'_>) -> i32 {
        let f = Pf(FileHandle::from_raw(file as P));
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
