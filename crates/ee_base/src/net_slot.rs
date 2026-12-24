//! A machine in a network game, as the network engine and the simulation's messages name it.

/// A machine of a network game: the host, or a client by the number of its connection. "None" is no machine: a seat or
/// a player without a connection, and as a message's destination every machine.
///
/// The host comes after every client, as its number does: the lists by machine keep that order.
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Debug)]
pub enum NetSlot {
    Client(u8),
    /// The machine that runs the server.
    Host,
}

/// The host's number in messages and records (`kSlotServer`).
const HOST: u8 = 0xfe;
/// How messages and records write "none" (`kSlotNone`).
const NO_SLOT: u8 = 0xff;

impl NetSlot {
    /// Reads the number of a message or a record.
    pub const fn from_wire(number: u8) -> Option<Self> {
        match number {
            NO_SLOT => None,
            HOST => Some(Self::Host),
            connection => Some(Self::Client(connection)),
        }
    }

    /// The number that a message or a record holds for `slot`.
    pub const fn to_wire(slot: Option<Self>) -> u8 {
        match slot {
            Some(slot) => slot.raw(),
            None => NO_SLOT,
        }
    }

    pub const fn raw(self) -> u8 {
        match self {
            Self::Client(connection) => connection,
            Self::Host => HOST,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_number_names_the_machine_that_has_it() {
        for number in 0..=u8::MAX {
            assert_eq!(NetSlot::to_wire(NetSlot::from_wire(number)), number);
        }
        assert_eq!((NetSlot::from_wire(0xfe), NetSlot::from_wire(0xff)), (Some(NetSlot::Host), None));
    }

    #[test]
    fn the_host_comes_last() {
        assert!(NetSlot::Client(0) < NetSlot::Client(1) && NetSlot::Client(0xfd) < NetSlot::Host);
    }
}
