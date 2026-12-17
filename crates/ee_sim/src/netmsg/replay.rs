//! Authoritative remote inputs after packet validation. There is no local
//! preview or competing queue writer. Run pending restore work before play.
//! Keep the cursor with the save and start each new session with its own.
use super::{accepted_edit, command_sender, AcceptedCommand, AcceptedEdit, Record};
use crate::netmsg::{
    batch::{FastSelection, Framing, Removal, SelectionStep, Step, TickHeader},
    records::EE_NETMSG_RECORD_BYTES,
};
use crate::world::game_hooks::WorldStore;

#[derive(Clone, Copy)]
pub struct Message<'a> {
    pub slot: u8,
    pub target: u8,
    pub kind: u8,
    pub fast: u8,
    pub fields: [u8; EE_NETMSG_RECORD_BYTES],
    pub list: &'a [u8],
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Cursor {
    pub processed: i32,
    pub selection: [u8; 16],
}

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    Count,
    InvalidPlayer { index: u32, slot: u8 },
    Unsupported { index: u32, kind: u8 },
}

impl Cursor {
    /// Install the tick debt once, including for empty batches. A rejected
    /// body stops at its input position. Restore before retrying since
    /// preceding inputs and the broadcast counter have already committed.
    pub fn play(
        &mut self,
        store: &WorldStore,
        ticks_per_second: u32,
        header: TickHeader,
        messages: &[Message<'_>],
    ) -> Result<(), Error> {
        if header.inputs as usize != messages.len() {
            return Err(Error::Count);
        }
        let clock = &store.shared().clock;
        let batch = header.begin(clock.saved().mCurrentTick);
        clock.update(|p| batch.install(p));
        clock.set_standalone_rate(ticks_per_second, batch.speed);
        for (input, &message) in batch.zip(messages) {
            input.record(message.target, &mut self.processed);
            for step in input.steps(message.kind) {
                match step {
                    Step::Log(_) => {} // Packet logging belongs to the transport.
                    Step::Execute(frame) => self.execute(store, ticks_per_second, input.index, frame, message)?,
                    Step::RemovePlayer => {
                        let removal = Removal::from(*message.fields.first_chunk::<4>().unwrap());
                        store.update(|world| removal.apply_in(world));
                    }
                }
            }
        }
        Ok(())
    }

    pub fn execute(
        &mut self,
        store: &WorldStore,
        ticks_per_second: u32,
        index: u32,
        frame: Framing,
        message: Message<'_>,
    ) -> Result<(), Error> {
        use SelectionStep::*;
        let Message { slot, kind, fast, .. } = message;
        if frame == Framing::Raw {
            return message.apply(store, ticks_per_second).then_some(()).ok_or(Error::Unsupported { index, kind });
        }
        // Match the live queue. Departed slots no longer execute a command.
        let Some((sender, id)) =
            store.inspect(|world| command_sender(world, slot).map(|p| (p.as_handle(), p.rts.mPlayerID as u8)))
        else {
            return Ok(());
        };
        let last = self.selection.get_mut(usize::from(id)).ok_or(Error::InvalidPlayer { index, slot })?;
        let mut sequence = FastSelection::new(frame, kind, fast, true, false);
        while let Some(step) = sequence.next_step() {
            match step {
                Lock | Unlock => {}
                CurrentId => sequence.provide_id(0),
                LastId => sequence.provide_id(*last),
                Decision(d) => d.record(&store.shared().recording),
                Run { mark_local } => {
                    debug_assert!(!mark_local);
                    if !message.apply(store, ticks_per_second) {
                        return Err(Error::Unsupported { index, kind });
                    }
                }
                Remember(id) => *last = id,
                Copy => unreachable!("remote selection has no local preview"),
                Reset => FastSelection::reset(store, sender),
                DisableJit => {
                    let _ = store.update(|world| FastSelection::disable_jit(world, sender));
                }
            }
        }
        Ok(())
    }
}

impl Message<'_> {
    fn apply(mut self, store: &WorldStore, ticks_per_second: u32) -> bool {
        let slot = self.slot;
        let record = Record::new(self.kind, &mut self.fields);
        match accepted_edit(slot, &record, self.list, || false) {
            Some(AcceptedEdit::Speed(speed)) => speed.apply(&store.shared().clock, ticks_per_second, None),
            Some(AcceptedEdit::Epoch(order)) => order.apply(store),
            Some(AcceptedEdit::Stance(order)) => order.apply(store),
            Some(AcceptedEdit::Replant(order)) => order.apply(store),
            Some(AcceptedEdit::Unload(order)) => order.apply(store),
            Some(AcceptedEdit::Selection(order)) => order.apply(store),
            Some(AcceptedEdit::Improve(order)) => order.apply(store),
            Some(AcceptedEdit::Player(order)) => {
                let _ = store.update(|world| order.apply_in(world));
            }
            Some(AcceptedEdit::Cheat(_) | AcceptedEdit::Resign(_)) => return false, // requires explicit match rules
            None => {
                let Some(input) = AcceptedCommand::from_record(slot, &record) else { return false };
                store.update(|world| input.apply_in(world));
            }
        }
        true
    }
}
