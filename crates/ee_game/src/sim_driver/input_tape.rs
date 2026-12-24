//! Optional EE-SIM trace of the batches actually admitted by DrainInput.
//! EEIT v1 is a sequence of (completed PT, byte length, EEIB section).
//! Both numbers are little-endian u32. A zero length marks a successful
//! save after earlier commands at that PT, including zero-tick batches.
//! Record the admitted data even for host operations. Lobby changes,
//! save/load I/O and engine packets other than removal are not executed
//! by standalone replay. A local civilization request without an admitted
//! grant does not reconstruct its live host's approval or refusal.
use crate::{
    gamecpp::{mrecord, msg_direct},
    lle::{
        nemsg::{self, NetMessage},
        netrecord,
    },
};
use ee_sim::{
    ids::{NetSlot, PlayerId},
    message_ids::EEMessageID as Kind,
    netmsg::{
        batch::TickHeader,
        bodies::replay::{Message, Supplement},
    },
    scenario::round::DialogCompletion,
    units::tick_driver::offline::{Batch, Turn},
    world::view::WorldView,
};
use std::{
    fs::File,
    io::{self, BufWriter, Write},
    sync::Mutex,
};

pub(crate) fn current() -> Option<&'static Tape> {
    super::driver::driver()?.input_tape.as_ref()
}

pub(crate) struct Tape(Mutex<State>);

struct State {
    // Do not let a partial trace pass when the final flush succeeds.
    writer: io::Result<BufWriter<File>>,
    dialog: Option<DialogCompletion>,
}

fn write_record(out: &mut impl Write, pt: u32, bytes: &[u8]) -> io::Result<()> {
    let len = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    out.write_all(&pt.to_le_bytes())?;
    out.write_all(&len.to_le_bytes())?;
    out.write_all(bytes)
}

impl Tape {
    pub(super) fn create(path: &str) -> io::Result<Self> {
        let mut writer = BufWriter::new(File::create(path)?);
        writer.write_all(b"EEIT\x01")?;
        Ok(Self(Mutex::new(State { writer: Ok(writer), dialog: None })))
    }

    pub(super) fn flush(&self) -> io::Result<()> {
        match &mut self.0.lock().unwrap().writer {
            Ok(writer) => writer.flush(),
            Err(error) => Err(io::Error::new(error.kind(), error.to_string())),
        }
    }

    fn emit(&self, pt: u32, bytes: Result<&[u8], &'static str>) {
        let mut state = self.0.lock().unwrap();
        if let Ok(out) = &mut state.writer {
            if let Err(error) = bytes.map_err(io::Error::other).and_then(|section| write_record(out, pt, section)) {
                state.writer = Err(error);
            }
        }
    }

    pub(crate) fn saved(&self, pt: u32) {
        self.emit(pt, Ok(&[]));
    }

    #[cfg(not(test))]
    pub(crate) fn completed(&self, dialog: DialogCompletion) {
        let mut state = self.0.lock().unwrap();
        if state.dialog.replace(dialog).is_some() {
            state.writer = Err(io::Error::other("multiple dialog completions in one batch"));
        }
    }

    pub(crate) fn begin(&self, pt: u32, header: TickHeader, rate: u32, world: WorldView<'_>) -> Capture<'_> {
        let local = PlayerId::from_index(world.current_player_index() as usize);
        let cheats = world.cheats_enabled();
        let scenario = world.game_options().get().is_scenario_game;
        let dialog = self.0.lock().unwrap().dialog.take();
        Capture {
            tape: self,
            pt,
            batch: Recorded { header, rate, local, cheats, scenario, dialog, inputs: Vec::new() },
        }
    }
}

// The physics loop can reenter other game code between messages. Hold only
// owned records, with no file lock, world borrow or live queue reference.
pub(crate) struct Capture<'a> {
    tape: &'a Tape,
    pt: u32,
    batch: Recorded,
}

impl Capture<'_> {
    pub(crate) fn push(&mut self, input: &NetMessage, target: u8, kind: u8, sim_world: &ee_sim::World) {
        self.batch.inputs.push(Input::snapshot(input, target, kind, sim_world));
    }

    pub(crate) fn finish(self) {
        match self.batch.encode() {
            Ok(bytes) => self.tape.emit(self.pt, Ok(&bytes)),
            Err(error) => self.tape.emit(self.pt, Err(error)),
        }
    }
}

struct Recorded {
    header: TickHeader,
    rate: u32,
    local: Option<PlayerId>,
    cheats: bool,
    scenario: bool,
    dialog: Option<DialogCompletion>,
    inputs: Vec<Input>,
}

impl Recorded {
    fn encode(&self) -> Result<Vec<u8>, &'static str> {
        let mut messages: Vec<_> = self.inputs.iter().map(|i| Message { list: &i.list, ..i.message }).collect();
        let fields: Vec<_> = self.inputs.iter().map(|i| i.extra.borrowed()).collect();
        let turn = Turn {
            local: self.local,
            scenario_game: self.scenario,
            dialog: self.dialog,
            message_fields: &fields,
            ..Default::default()
        };
        Batch { header: self.header, ticks_per_second: self.rate, messages: &mut messages, cheats_enabled: self.cheats }
            .checkpoint(&turn)
    }
}

struct Input {
    message: Message<'static>,
    list: Vec<u8>,
    extra: Extra,
}

impl Input {
    fn snapshot(input: &NetMessage, target: u8, kind: u8, sim_world: &ee_sim::World) -> Self {
        let (slot, fast, fields, list, extra) = if nemsg::is_game(input) {
            let mrecord::TapeFields { slot, fast, fields, list, text } = mrecord::tape_fields(input);
            let mut fields = *fields;
            let extra = Extra::read(kind, &mut fields, text, sim_world);
            (slot, fast, fields, list.to_vec(), extra)
        } else {
            let mut fields = [0; mrecord::MR_RECORD_BYTES];
            if kind == 0x2b {
                for (i, field) in fields[..4].iter_mut().enumerate() {
                    *field = netrecord::integer(input, i as u32, 1) as u8;
                }
            }
            // Retain the original engine packet for diagnostics, including
            // unsupported kinds. Only player removal has a simulation body.
            (NetSlot::to_wire(nemsg::originating_slot(input)), 0, fields, nemsg::export_msg_bytes(input), Extra::None)
        };
        let message = Message { slot, target, kind, fast, fields, list: &[] };
        Self { message, list, extra }
    }
}

enum Extra {
    None,
    Chat(Vec<u8>),
    Text(Vec<u8>),
    Collision(i32),
    Civilization { name: Vec<u8>, resource: i32, can_buy: bool, allow_custom: bool },
}

impl Extra {
    fn read(kind: u8, fields: &mut [u8], text: Option<&[u8]>, sim_world: &ee_sim::World) -> Self {
        if kind == Kind::kMessageChat as u8 || kind == Kind::kMessageInGameChat as u8 {
            Self::Chat(text.expect("chat string").to_vec())
        } else if kind == Kind::kMessageChangeSelectedUnitCollisionSphere as u8 {
            Self::Collision(crate::gamecpp::message::COLLISION_SPHERE_MODE)
        } else if kind == Kind::kMessageCivUpgradesPurchased as u8 {
            let resource = ee_sim::netmsg::bodies::Record::new(kind, fields).i32(2);
            // Match WStr::resource's fallback without posting an extra native error.
            let name = (resource != 0)
                .then(|| ee_base::util::strings::resource_string_for_get(resource as u16))
                .flatten()
                .map(|bytes| bytes.strip_suffix(b"\0").unwrap_or(&bytes).to_vec())
                .unwrap_or_else(|| text.expect("civilization name").to_vec());
            Self::Civilization {
                name,
                resource,
                can_buy: msg_direct::can_buy_civilization(sim_world),
                allow_custom: crate::civilization::allow_custom(sim_world),
            }
        } else {
            text.map_or(Self::None, |text| Self::Text(text.to_vec()))
        }
    }

    fn borrowed(&self) -> Supplement<'_> {
        match self {
            Self::None => Supplement::None,
            Self::Chat(text) => Supplement::Chat(text),
            Self::Text(text) => Supplement::Text(text),
            Self::Collision(mode) => Supplement::CollisionMode(*mode),
            Self::Civilization { name, resource, can_buy, allow_custom } => {
                Supplement::Civilization { name, resource: *resource, can_buy: *can_buy, allow_custom: *allow_custom }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ee_sim::ids::{CivUpgrade, NetSlot};
    use ee_sim::units::tick_driver::offline::RestoredBatch;

    #[test]
    fn local_record_supplements_and_ids_survive_packet_release() {
        let sim_world = &ee_sim::World::new();
        use mrecord::{EeGamecppMrValue as V, Ids};
        let snapshot = |kind: Kind, values: &[V<'_>]| {
            let mut m = mrecord::new_record(kind as u8, values);
            nemsg::set_originating_slot(&mut m, NetSlot::from_wire(8));
            nemsg::set_for_specific_slot(&mut m, Some(NetSlot::Client(4)));
            mrecord::set_fast_id(&mut m, 0xf1);
            let target = NetSlot::to_wire(nemsg::for_specific_slot(&m));
            Input::snapshot(&m, target, nemsg::message_type(&m), sim_world)
        };
        let request = snapshot(
            Kind::kMessageCivUpgradesRequested,
            &[
                V::integer(2),
                V::integer(-19),
                V::ids(Ids::Upgrades(&[0x8000_002a, 7].map(CivUpgrade::from_record))),
                V::string(b"R\xffme\0extra"),
            ],
        );
        let save = snapshot(
            Kind::kMessageLoadOrSaveGame,
            &[
                V::integer(0),
                V::integer(1),
                V::integer(3),
                V::integer(6),
                V::integer(0),
                V::integer(12),
                V::string(b""),
            ],
        );
        let farm = snapshot(Kind::kMessageReplantFarms, &[V::integer(0x8000_0002)]);
        let chat = snapshot(Kind::kMessageInGameChat, &[V::string(b"hey")]);
        let batch = Recorded {
            header: TickHeader { inputs: 4, ticks: 1, speed_divisor: 40 },
            rate: 40,
            local: None,
            cheats: false,
            scenario: false,
            dialog: None,
            inputs: vec![request, save, farm, chat],
        };
        let bytes = batch.encode().unwrap();
        let mut restored = RestoredBatch::restore(&bytes).unwrap();
        let (decoded, turn) = restored.resume(Turn::default());
        let [request, save, farm, _] = decoded.messages else { panic!("missing commands") };
        assert_eq!((request.slot, request.target, request.fast), (8, 4, 0xf1));
        assert_eq!(request.list, &[42, 0, 0, 128, 7, 0, 0, 0]);
        use ee_sim::netmsg::bodies::Record;
        assert_eq!(Record::new(request.kind, &mut request.fields).i32(2), -19);
        assert_eq!(Record::new(save.kind, &mut save.fields).u32(6), 12);
        assert_eq!(Record::new(farm.kind, &mut farm.fields).u32(1), 0x8000_0002);
        assert!(matches!(
            turn.message_fields,
            [Supplement::Text(name), Supplement::Text(file), Supplement::None, Supplement::Chat(chat)]
                if *name == b"R\xffme" && file.is_empty() && *chat == b"hey"
        ));
    }

    #[test]
    fn preserves_directed_and_broadcast_inputs_at_the_same_pt_as_a_save() {
        let first = Message { slot: 3, target: 1, kind: 0x48, fast: 7, fields: [0x81; 64], list: &[] };
        let second = Message { target: 255, kind: Kind::kMessageChat as u8, ..first };
        let mut batch = Recorded {
            header: TickHeader { inputs: 2, ticks: 0, speed_divisor: 40 },
            rate: 40,
            local: PlayerId::new(1),
            cheats: true,
            scenario: false,
            dialog: None,
            inputs: vec![
                Input { message: first, list: vec![1, 2, 3, 4], extra: Extra::None },
                Input { message: second, list: Vec::new(), extra: Extra::Chat(b"hello\n".to_vec()) },
            ],
        };
        let encoded = batch.encode().unwrap();
        let mut tape = Vec::new();
        write_record(&mut tape, 21770, &encoded).unwrap();
        write_record(&mut tape, 21770, &[]).unwrap();
        assert_eq!(&tape[..4], &21770u32.to_le_bytes());
        assert_eq!(&tape[4..8], &(encoded.len() as u32).to_le_bytes());
        assert_eq!(&tape[8 + encoded.len()..], &[10, 85, 0, 0, 0, 0, 0, 0]);
        let mut restored = RestoredBatch::restore(&tape[8..8 + encoded.len()]).unwrap();
        let (decoded, turn) = restored.resume(Turn::default());
        assert_eq!(decoded.header, batch.header);
        assert_eq!(decoded.ticks_per_second, 40);
        assert!(decoded.cheats_enabled);
        assert_eq!(turn.local, batch.local);
        let [a, b] = &*decoded.messages else { panic!("missing frame") };
        assert_eq!((a.slot, a.target, a.fast, a.kind), (3, 1, 7, 0x48));
        assert_eq!(a.fields, first.fields);
        assert_eq!(a.list, [1, 2, 3, 4]);
        assert_eq!(b.target, 255);
        assert!(matches!(turn.message_fields,[Supplement::None,Supplement::Chat(text)] if *text == b"hello\n"));
        batch.inputs.clear();
        assert!(batch.encode().is_err());
        batch.header.inputs = 0;
        batch.header.ticks = 14;
        assert!(RestoredBatch::restore(&batch.encode().unwrap()).is_ok());
    }
}
