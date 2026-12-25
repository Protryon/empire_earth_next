#[path = "calamity_record_tests/launches.rs"]
mod launches;
#[path = "calamity_record_tests/saves.rs"]
mod saves;
#[path = "calamity_record_tests/ticks.rs"]
mod ticks;

use super::*;
use crate::ids::CalamityId;
use crate::world::graphic_effects::GraphicEffectId;

/// A sound the game gave the record.
fn node(number: usize) -> Option<SoundNode> {
    std::num::NonZeroUsize::new(number).map(SoundNode)
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Field {
    ReadUlong,
    ReadLong,
    ReadFloat,
    ReadBool,
    WriteUlong,
    WriteLong,
    WriteFloat,
    WriteBool,
    Rectangle,
    TargetLocation,
    ShakeLocation,
    EffectGeneration,
    Class,
    TargetId,
    CasterId,
    TileX,
    TileY,
    EffectHandle,
}

/// A file of 4-byte words with the C++ parts as tagged words; `fail_at` makes the n-th operation fail.
#[derive(Default)]
struct MockIo {
    words: Vec<(Field, u32)>,
    at: usize,
    ops: Vec<Field>,
    fail_at: Option<usize>,
    loading: bool,
    target_id: u32,
    caster_id: u32,
}

impl MockIo {
    fn record(&mut self, op: Field) -> i32 {
        self.ops.push(op);
        if self.fail_at == Some(self.ops.len() - 1) {
            9
        } else {
            0
        }
    }
}

impl CalamityIo for MockIo {
    fn read_ulong(&mut self, out: &mut u32) -> i32 {
        let r = self.record(Field::ReadUlong);
        if r == 0 {
            *out = self.next();
        }
        r
    }
    fn read_long(&mut self, out: &mut i32) -> i32 {
        let r = self.record(Field::ReadLong);
        if r == 0 {
            *out = self.next() as i32;
        }
        r
    }
    fn read_f32(&mut self, out: &mut f32) -> i32 {
        let r = self.record(Field::ReadFloat);
        if r == 0 {
            *out = f32::from_bits(self.next());
        }
        r
    }
    fn read_bool(&mut self, out: &mut bool) -> i32 {
        let r = self.record(Field::ReadBool);
        if r == 0 {
            *out = self.next() != 0;
        }
        r
    }
    fn write_ulong(&mut self, value: u32) -> i32 {
        let r = self.record(Field::WriteUlong);
        if r == 0 {
            self.words.push((Field::WriteUlong, value));
        }
        r
    }
    fn write_long(&mut self, value: i32) -> i32 {
        let r = self.record(Field::WriteLong);
        if r == 0 {
            self.words.push((Field::WriteLong, value as u32));
        }
        r
    }
    fn write_f32(&mut self, value: f32) -> i32 {
        let r = self.record(Field::WriteFloat);
        if r == 0 {
            self.words.push((Field::WriteFloat, value.to_bits()));
        }
        r
    }
    fn write_bool(&mut self, value: bool) -> i32 {
        let r = self.record(Field::WriteBool);
        if r == 0 {
            self.words.push((Field::WriteBool, value as u32));
        }
        r
    }
}
impl MockIo {
    fn linked_field(&mut self, op: Field) -> i32 {
        let r = self.record(op);
        if r == 0 {
            if self.loading {
                self.next();
            } else {
                self.words.push((op, 0));
            }
        }
        r
    }
}
impl CalamityFile for MockIo {
    fn rectangle(&mut self) -> i32 {
        self.linked_field(Field::Rectangle)
    }
    fn target_location(&mut self) -> i32 {
        self.linked_field(Field::TargetLocation)
    }
    fn shake_location(&mut self) -> i32 {
        self.linked_field(Field::ShakeLocation)
    }
    fn effect_generation(&mut self) -> i32 {
        self.linked_field(Field::EffectGeneration)
    }
    fn class(&mut self) -> i32 {
        self.linked_field(Field::Class)
    }
    fn tile_x(&mut self) -> i32 {
        self.linked_field(Field::TileX)
    }
    fn tile_y(&mut self) -> i32 {
        self.linked_field(Field::TileY)
    }
    fn effect_handle(&mut self) -> i32 {
        self.linked_field(Field::EffectHandle)
    }
    fn target_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.record(Field::TargetId);
        self.target_id
    }
    fn caster_id(&mut self, _sim_world: &crate::World) -> u32 {
        self.record(Field::CasterId);
        self.caster_id
    }
}

impl MockIo {
    fn next(&mut self) -> u32 {
        let w = self.words[self.at].1;
        self.at += 1;
        w
    }
}

fn sample() -> EeCalamityFields {
    EeCalamityFields {
        epicenter_factor: 0.75,
        float_place_holder1: 1.5,
        float_place_holder2: -2.0,
        height: 3.25,
        time_alive: 1200.0,
        discrete_update_time: 100.0,
        time_elapsed_since_last_update: 12.5,
        int_place_holder1: 7,
        int_place_holder2: -1,
        target_unit_id: 4321,
        originating_unit_id: 99,
        player_number: 3,
        bool_place_holder1: true,
        bool_place_holder2: false,
        initialized: true,
        has_target_location: false,
        has_target_unit: true,
    }
}

fn activate_fixture(db: &mut ActiveCasts, kind: Calamity, class: usize) -> CastHandle {
    let handle = CalamityClassHandle::from_raw(class);
    let class = ClassSnapshot { kind: Some(kind), handle, ..Default::default() };
    let mut head = Box::new(CalamityHead::empty());
    head.links.class = handle;
    db.activate_order(head, &class).0
}

struct CountEdits(std::sync::Mutex<(crate::World, usize)>);
impl GameWorld for CountEdits {
    fn read(&self, _: &'static std::panic::Location<'static>, read: &mut dyn FnMut(&crate::World)) {
        let state = self.0.try_lock().expect("read outside an edit");
        read(&state.0);
    }
    fn write(&self, _: &'static std::panic::Location<'static>, edit: &mut dyn FnMut(&mut crate::World)) {
        let mut state = self.0.lock().unwrap();
        state.1 += 1;
        edit(&mut state.0);
    }
}
