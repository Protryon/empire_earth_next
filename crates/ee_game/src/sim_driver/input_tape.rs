//! Optional EE-SIM trace of the batches actually admitted by DrainInput.
//! EEIT v1 is a sequence of (completed PT, byte length, EEIB section).
//! Both numbers are little-endian u32. A zero length marks a successful
//! save after earlier commands at that PT, including zero-tick batches.
use crate::{
    gamecpp::{mrecord, msg_direct},
    lle::{nemsg, netrecord},
};
use ee_sim::{
    ids::PlayerId,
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
    sync::{Arc, Mutex},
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
        let scenario = world.game_options().get().mIsScenarioGame;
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
    pub(crate) fn push(&mut self, input: usize, target: u8, kind: u8) {
        let slot = nemsg::originating_slot(input);
        let (fast, fields, list, extra) = if nemsg::is_game(input) {
            let (fast, fields, list) = mrecord::tape_fields(input);
            (fast, fields, list, Extra::read(input, kind))
        } else {
            let mut fields = [0; mrecord::MR_RECORD_BYTES];
            if kind == 0x2b {
                for (i, field) in fields[..4].iter_mut().enumerate() {
                    *field = netrecord::integer(input, i as u32, 1) as u8;
                }
            }
            // Retain the original engine packet for diagnostics, including
            // unsupported kinds. Only player removal has a simulation body.
            (0, fields, Arc::from(nemsg::export_msg_bytes(input)), Extra::None)
        };
        let message = Message { slot, target, kind, fast, fields, list: &[] };
        self.batch.inputs.push(Input { message, list, extra });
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
    list: Arc<[u8]>,
    extra: Extra,
}

enum Extra {
    None,
    Chat(Arc<[u8]>),
    Collision(i32),
    Civilization { name: Arc<[u8]>, resource: i32, can_buy: bool, allow_custom: bool },
}

impl Extra {
    fn read(input: usize, kind: u8) -> Self {
        if kind == Kind::kMessageChat as u8 || kind == Kind::kMessageInGameChat as u8 {
            Self::Chat(mrecord::string(input))
        } else if kind == Kind::kMessageChangeSelectedUnitCollisionSphere as u8 {
            Self::Collision(crate::gamecpp::globals::get!(gCollisionSphereMode))
        } else if kind == Kind::kMessageCivUpgradesPurchased as u8 {
            let resource = mrecord::word(input, 2) as i32;
            // Match WStr::resource's fallback without posting an extra native error.
            let name = (resource != 0)
                .then(|| ee_base::util::strings::resource_string_for_get(resource as u16))
                .flatten()
                .map(|bytes| Arc::from(bytes.strip_suffix(b"\0").unwrap_or(&bytes)))
                .unwrap_or_else(|| mrecord::string(input));
            Self::Civilization {
                name,
                resource,
                can_buy: msg_direct::can_buy_civilization(),
                allow_custom: crate::civilization::allow_custom(),
            }
        } else {
            Self::None
        }
    }

    fn borrowed(&self) -> Supplement<'_> {
        match self {
            Self::None => Supplement::None,
            Self::Chat(text) => Supplement::Chat(text),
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
    use ee_sim::units::tick_driver::offline::RestoredBatch;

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
                Input { message: first, list: Arc::from([1, 2, 3, 4]), extra: Extra::None },
                Input { message: second, list: Arc::default(), extra: Extra::Chat(Arc::from(&b"hello\n"[..])) },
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
