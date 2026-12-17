//! What a change produces: events addressed to an [`Audience`], and presence changes.

use ee_lobby_api::{Event, Id};

use crate::model::Member;

/// Who an event is for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Audience {
    /// Every signed-in stream.
    Everyone,
    /// The streams of these members.
    Accounts(Vec<Id>),
}

impl Audience {
    /// One member.
    pub fn account(id: &Id) -> Self {
        Self::Accounts(vec![id.clone()])
    }

    pub fn includes(&self, account: &Id) -> bool {
        match self {
            Self::Everyone => true,
            Self::Accounts(accounts) => accounts.contains(account),
        }
    }
}

/// A member's place in a game, for its presence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GamePlace {
    /// In the game's staging room.
    Staging(Id),
    /// Playing (launched).
    Playing(Id),
}

/// A member's place changed (`None`: in no game any more).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaceChange {
    pub account: Id,
    pub name: String,
    pub place: Option<GamePlace>,
}

/// What a change produces: events, published by the caller under the games' lock, and presence changes, applied
/// after it.
#[derive(Debug, Default)]
pub struct Outbox {
    pub events: Vec<(Audience, Event)>,
    pub places: Vec<PlaceChange>,
}

impl Outbox {
    pub fn push(&mut self, event: (Audience, Event)) {
        self.events.push(event);
    }

    /// `member` is now at `place`.
    pub fn place(&mut self, member: &Member, place: Option<GamePlace>) {
        self.places.push(PlaceChange { account: member.id.clone(), name: member.name.clone(), place });
    }
}
