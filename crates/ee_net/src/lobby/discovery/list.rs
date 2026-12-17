//! [`GameList`]: the browser's games, keyed by where their pocket lobby listens (the sender's IP and the advertised
//! port), dropped after [`super::EXPIRY`] unseen. Time is passed in, so tests drive the clock.

use std::collections::BTreeMap;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

use super::wire::{Announce, Message};

/// A game on the LAN.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundGame {
    /// The pocket lobby: the announcing host's IP and its advertised TCP port.
    pub lobby: SocketAddr,
    pub announce: Announce,
    /// When it was last announced.
    pub last_seen: Instant,
}

/// The games heard, with a generation that moves on every visible change.
#[derive(Debug)]
pub struct GameList {
    games: BTreeMap<SocketAddr, FoundGame>,
    expiry: Duration,
    generation: u64,
}

impl GameList {
    /// An empty list dropping games unseen for `expiry`.
    pub fn new(expiry: Duration) -> Self {
        Self { games: BTreeMap::new(), expiry, generation: 0 }
    }

    /// Applies a datagram from `from`. `true` when the list changed (a new game, a changed announcement, a removal);
    /// a repeated announcement only refreshes the game's last sighting.
    pub fn apply(&mut self, from: IpAddr, message: Message, now: Instant) -> bool {
        let changed = match message {
            Message::Announce(announce) => {
                let lobby = SocketAddr::new(from, announce.lobby_port);
                match self.games.get_mut(&lobby) {
                    Some(game) if game.announce == *announce => {
                        game.last_seen = now;
                        false
                    }
                    _ => {
                        self.games.insert(lobby, FoundGame { lobby, announce: *announce, last_seen: now });
                        true
                    }
                }
            }
            Message::Removed { lobby_port } => self.games.remove(&SocketAddr::new(from, lobby_port)).is_some(),
            Message::Query => false,
        };
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// Drops the games unseen for the expiry at `now`; `true` when any went.
    pub fn expire(&mut self, now: Instant) -> bool {
        let before = self.games.len();
        let expiry = self.expiry;
        self.games.retain(|_, g| now.saturating_duration_since(g.last_seen) < expiry);
        let changed = self.games.len() != before;
        if changed {
            self.generation += 1;
        }
        changed
    }

    /// Counts the visible changes so far.
    pub fn generation(&self) -> u64 {
        self.generation
    }

    /// The games, ordered by name, then by lobby address.
    pub fn snapshot(&self) -> Vec<FoundGame> {
        let mut games: Vec<FoundGame> = self.games.values().cloned().collect();
        games.sort_by(|a, b| a.announce.game.name.cmp(&b.announce.game.name).then(a.lobby.cmp(&b.lobby)));
        games
    }

    pub fn len(&self) -> usize {
        self.games.len()
    }

    pub fn is_empty(&self) -> bool {
        self.games.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::super::wire::tests::announce;
    use super::*;

    const A: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 10));
    const B: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 1, 11));

    fn ann(id: &str, name: &str, port: u16) -> Message {
        Message::Announce(Box::new(announce(id, name, port)))
    }

    #[test]
    fn keyed_by_sender_and_port() {
        let t0 = Instant::now();
        let mut list = GameList::new(Duration::from_secs(30));
        assert!(list.apply(A, ann("game0001", "b", 8888), t0));
        assert!(list.apply(A, ann("game0002", "a", 8889), t0));
        assert!(list.apply(B, ann("game0003", "a", 8888), t0));
        assert!(!list.apply(A, Message::Query, t0));
        assert_eq!(list.len(), 3);
        let names: Vec<_> = list.snapshot().iter().map(|g| (g.announce.game.name.clone(), g.lobby)).collect();
        assert_eq!(
            names,
            [
                ("a".to_owned(), SocketAddr::new(A, 8889)),
                ("a".to_owned(), SocketAddr::new(B, 8888)),
                ("b".to_owned(), SocketAddr::new(A, 8888)),
            ]
        );
        // a repeat is no change; a changed summary is
        let g = list.generation();
        assert!(!list.apply(A, ann("game0001", "b", 8888), t0));
        assert_eq!(list.generation(), g);
        let mut changed = announce("game0001", "b", 8888);
        changed.game.players = 2;
        assert!(list.apply(A, Message::Announce(Box::new(changed)), t0));
        assert_eq!(list.generation(), g + 1);
        assert_eq!(list.len(), 3);
        // removal names the sender's port only
        assert!(!list.apply(B, Message::Removed { lobby_port: 8889 }, t0));
        assert!(list.apply(A, Message::Removed { lobby_port: 8889 }, t0));
        assert_eq!(list.len(), 2);
    }

    #[test]
    fn expires_after_thirty_seconds_unseen() {
        let t0 = Instant::now();
        let s = Duration::from_secs;
        let mut list = GameList::new(s(30));
        list.apply(A, ann("game0001", "one", 8888), t0);
        list.apply(B, ann("game0002", "two", 8888), t0 + s(10));
        assert!(!list.expire(t0 + s(29)));
        // a repeat keeps it alive
        list.apply(A, ann("game0001", "one", 8888), t0 + s(25));
        assert!(!list.expire(t0 + s(39)));
        assert_eq!(list.len(), 2);
        assert!(list.expire(t0 + s(40)));
        assert_eq!(list.snapshot().iter().map(|g| g.lobby.ip()).collect::<Vec<_>>(), [A]);
        assert!(!list.expire(t0 + s(54)));
        assert!(list.expire(t0 + s(55)));
        assert!(list.is_empty());
        // a clock behind the sighting never expires it
        list.apply(A, ann("game0001", "one", 8888), t0 + s(60));
        assert!(!list.expire(t0));
    }
}
