//! Relay tickets: one-use, short-lived, kept only as their SHA-256 in memory, each bound to a game, an account and a
//! peer number.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use ee_lobby_api::Id;

use super::TicketGrant;
use crate::ids;

/// Why a ticket does not open the relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TicketRefusal {
    /// Never issued, already used, or for another game (401).
    Unknown,
    /// Issued but too late: it expired, or its game's relay was closed (410).
    Gone,
}

struct Entry {
    grant: TicketGrant,
    expires: Instant,
    /// The game's relay was closed after the ticket was issued.
    closed: bool,
}

/// The outstanding tickets, by hash.
pub(super) struct TicketBook {
    ttl: Duration,
    entries: HashMap<Vec<u8>, Entry>,
}

impl TicketBook {
    pub(super) fn new(ttl: Duration) -> Self {
        Self { ttl, entries: HashMap::new() }
    }

    /// A new ticket for `grant`. Forgets tickets long past their expiry on the way (a late one is answered `Gone`
    /// for one more lifetime, then `Unknown`).
    pub(super) fn issue(&mut self, grant: TicketGrant, now: Instant) -> String {
        let ttl = self.ttl;
        self.entries.retain(|_, entry| entry.expires + ttl > now);
        let ticket = ids::new_secret();
        self.entries.insert(ids::secret_hash(&ticket), Entry { grant, expires: now + ttl, closed: false });
        ticket
    }

    /// Whether `ticket` would open `game`'s relay now, without using it.
    pub(super) fn check(&self, game: &Id, ticket: &str, now: Instant) -> Result<&TicketGrant, TicketRefusal> {
        let entry = self.entries.get(&ids::secret_hash(ticket)).ok_or(TicketRefusal::Unknown)?;
        if entry.grant.game != *game {
            return Err(TicketRefusal::Unknown);
        }
        if entry.closed || now >= entry.expires {
            return Err(TicketRefusal::Gone);
        }
        Ok(&entry.grant)
    }

    /// Uses `ticket`: its grant, once. A refused ticket is kept (a wrong game does not burn another's ticket).
    pub(super) fn redeem(&mut self, game: &Id, ticket: &str, now: Instant) -> Result<TicketGrant, TicketRefusal> {
        self.check(game, ticket, now)?;
        let entry = self.entries.remove(&ids::secret_hash(ticket)).ok_or(TicketRefusal::Unknown)?;
        Ok(entry.grant)
    }

    /// Marks `game`'s outstanding tickets as closed.
    pub(super) fn close_game(&mut self, game: &Id) {
        for entry in self.entries.values_mut().filter(|entry| entry.grant.game == *game) {
            entry.closed = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grant(game: &str, peer: u16) -> TicketGrant {
        TicketGrant { game: game.parse().unwrap(), account: "account1".parse().unwrap(), peer }
    }

    #[test]
    fn tickets_are_one_use_and_bound_to_their_game() {
        let now = Instant::now();
        let mut book = TicketBook::new(Duration::from_secs(60));
        let ticket = book.issue(grant("gameAAAA", 2), now);
        let other: Id = "gameBBBB".parse().unwrap();
        assert_eq!(book.redeem(&other, &ticket, now), Err(TicketRefusal::Unknown));
        let game: Id = "gameAAAA".parse().unwrap();
        assert_eq!(book.redeem(&game, &ticket, now), Ok(grant("gameAAAA", 2)));
        assert_eq!(book.redeem(&game, &ticket, now), Err(TicketRefusal::Unknown));
        assert_eq!(book.redeem(&game, "nonsense", now), Err(TicketRefusal::Unknown));
    }

    #[test]
    fn tickets_expire_and_close() {
        let now = Instant::now();
        let ttl = Duration::from_secs(60);
        let mut book = TicketBook::new(ttl);
        let game: Id = "gameAAAA".parse().unwrap();
        let late = book.issue(grant("gameAAAA", 1), now);
        assert_eq!(book.check(&game, &late, now + ttl), Err(TicketRefusal::Gone));
        // Long past expiry it is forgotten at the next issue.
        let closed = book.issue(grant("gameAAAA", 2), now + 2 * ttl);
        assert_eq!(book.check(&game, &late, now + 2 * ttl), Err(TicketRefusal::Unknown));
        book.close_game(&game);
        assert_eq!(book.redeem(&game, &closed, now + 2 * ttl), Err(TicketRefusal::Gone));
    }
}
