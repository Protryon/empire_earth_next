//! A machine's seat in a network game: who a message comes from and whom it is for.

/// The host, or a client by the number of its connection. In a message's header it is a byte ([`Seat::byte`]); a message
/// for everybody, and a player without a machine, have none.
///
/// The host comes after every client, as its byte does: the lists by seat keep that order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Seat {
    Client(u8),
    Host,
}

const HOST: u8 = 0xfe;
const NONE: u8 = 0xff;

impl Seat {
    /// The seat a message's or a player's byte names.
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            NONE => None,
            HOST => Some(Self::Host),
            connection => Some(Self::Client(connection)),
        }
    }

    pub const fn byte(self) -> u8 {
        match self {
            Self::Client(connection) => connection,
            Self::Host => HOST,
        }
    }

    /// The byte for a seat that may be missing.
    pub const fn byte_of(seat: Option<Self>) -> u8 {
        match seat {
            Some(seat) => seat.byte(),
            None => NONE,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_byte_names_the_seat_that_has_it() {
        for byte in 0..=u8::MAX {
            assert_eq!(Seat::byte_of(Seat::from_byte(byte)), byte);
        }
        assert_eq!((Seat::from_byte(0), Seat::from_byte(0xfe)), (Some(Seat::Client(0)), Some(Seat::Host)));
        assert_eq!(Seat::from_byte(0xff), None);
    }

    #[test]
    fn the_host_comes_last() {
        assert!(Seat::Client(0) < Seat::Client(1) && Seat::Client(0xfd) < Seat::Host);
    }
}
