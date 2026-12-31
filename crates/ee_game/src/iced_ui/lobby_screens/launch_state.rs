//! Where the launch of a lobby game is, apart from what its steps do to the game (`lobby_launch`).
#![cfg_attr(test, allow(dead_code))]

use std::cell::Cell;
use std::net::IpAddr;
use std::sync::mpsc;
use std::time::Instant;

use ee_lobby_api::Id;
use ee_net::net::relay_host::{HeldPeers, OpenRelay};

use crate::lobby::launch::Plan;

/// The lobby a game was launched from (where the player leaves it after the game).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Origin {
    /// The Internet page's lobby service (the relay).
    Internet,
    /// The LAN page's (a pocket lobby: LAN or Direct Connect).
    Lan,
}

/// What the session is made over.
#[derive(Debug)]
pub(super) enum Sockets {
    /// The relay chosen for the next session, whose clients wait for the host's.
    Relay(HeldPeers),
    /// `tokio_host`'s LAN sockets: a client connects to the host at this address.
    Direct(IpAddr),
}

impl Sockets {
    /// The address a client's connect names (any name reaches the host over the relay).
    pub(super) fn address(&self) -> String {
        match self {
            Self::Relay(_) => "relay-host".to_owned(),
            Self::Direct(host) => host.to_string(),
        }
    }

    /// How often a client asks for its seat on one connection: after 10 s without an answer, then every 5 s. A LAN
    /// client makes a new connection instead (`lobby_launch::DIRECT_JOIN_TRIES`); over the relay this one is all it has.
    pub(super) fn requests(&self) -> u32 {
        match self {
            Self::Relay(_) => 3,
            Self::Direct(_) => 1,
        }
    }
}

/// A launch being made.
#[derive(Clone)]
pub(super) struct Making {
    pub(super) game: Id,
    pub(super) host: bool,
    pub(super) plan: Plan,
    pub(super) origin: Origin,
    /// The connects made so far (a LAN client's, `lobby_launch::DIRECT_JOIN_TRIES`).
    pub(super) tries: u8,
}

/// Where the launch is.
#[derive(Default)]
pub(super) enum Phase {
    #[default]
    Idle,
    /// A desktop player is using the shared crossplay session in this same window.
    #[cfg(not(test))]
    Crossplay(std::sync::Arc<super::super::crossplay::Session>),
    /// The relay is being opened, on a thread that sends how it went.
    Opening {
        making: Making,
        opened: mpsc::Receiver<Result<OpenRelay, String>>,
    },
    /// The sockets are ready: the session is made once `at` has passed.
    Ready {
        making: Making,
        sockets: Sockets,
        at: Instant,
    },
    Failed(String),
    /// The session is made; waiting for the connections.
    Connecting {
        game: Id,
        host: bool,
        origin: Origin,
        until: Instant,
        /// A LAN client's launch and its host, to connect again if the host refuses or drops it.
        again: Option<(Making, IpAddr)>,
    },
}

/// The launch being made and the game launched, the user interface thread's. A step takes the phase out, works without
/// holding anything (it makes and deletes network sessions) and puts the next phase back.
pub(super) struct LaunchState {
    pub(super) phase: Cell<Phase>,
    /// The lobby game being played (launched into the game), until the player is back in the lobby.
    pub(super) playing: Cell<Option<(Id, Origin)>>,
}

impl LaunchState {
    pub(super) const fn new() -> Self {
        Self { phase: Cell::new(Phase::Idle), playing: Cell::new(None) }
    }

    /// A launch is being made or its game is being played.
    pub(super) fn busy(&self) -> bool {
        let phase = self.phase.take();
        let making = !matches!(phase, Phase::Idle);
        self.phase.set(phase);
        let playing = self.playing.take();
        let busy = making || playing.is_some();
        self.playing.set(playing);
        busy
    }

    /// Forgets the launch being made -> whether it may have made a session or chosen a relay. A relay still being
    /// opened closes when it is open: nobody takes it.
    pub(super) fn give_up(&self) -> bool {
        !matches!(self.phase.take(), Phase::Idle | Phase::Failed(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::launch::options;

    fn game() -> Id {
        "game0001".parse().expect("an id")
    }

    fn making(host: bool) -> Making {
        let plan = Plan {
            options: options(&ee_lobby_api::GameSettings::default()),
            players: Vec::new(),
            name: "Max".to_owned(),
            humans: 2,
        };
        Making { game: game(), host, plan, origin: Origin::Internet, tries: 0 }
    }

    #[test]
    fn leaving_the_lobby_gives_up_the_launch_being_made() {
        let (sender, opened) = mpsc::channel();
        let host = IpAddr::from([127, 0, 0, 1]);
        let launch = LaunchState::new();
        for phase in [
            Phase::Opening { making: making(true), opened },
            Phase::Ready { making: making(false), sockets: Sockets::Direct(host), at: Instant::now() },
            Phase::Connecting {
                game: game(),
                host: false,
                origin: Origin::Lan,
                until: Instant::now(),
                again: Some((making(false), host)),
            },
        ] {
            launch.phase.set(phase);
            assert!(launch.busy());
            assert!(launch.give_up());
            assert!(!launch.busy(), "the next visit goes on with nothing");
        }
        // the relay's thread hears that nobody waits for it, and drops what it opened
        assert!(sender.send(Err("late".to_owned())).is_err());
        assert!(!launch.give_up(), "no launch");
        launch.phase.set(Phase::Failed("the relay is closed".to_owned()));
        assert!(!launch.give_up(), "a failed launch has undone what it made");
        assert!(!launch.busy());
    }

    #[test]
    fn a_game_being_played_is_no_launch_to_give_up() {
        let launch = LaunchState::new();
        launch.playing.set(Some((game(), Origin::Lan)));
        assert!(!launch.give_up());
        assert!(launch.busy());
    }
}
