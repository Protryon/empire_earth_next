//! The lobby protocol's game list and staging rooms (docs/progress/lan-on-lobby-protocol-plan.md, L1): the model and
//! every rule a host applies to games, with no HTTP, database or async runtime.
//!
//! Two hosts use it: the lobby server (`ee_lobby_server`, accounts and PostgreSQL) and the LAN host's pocket lobby (in
//! memory, LAN names). Neither's identity is assumed: a [`Member`] is an id and a name, whoever issued them.
//!
//! - [`model`]: a [`Game`] (slots, settings, bans, phase, revision) and how it renders as the API's
//!   [`ee_lobby_api::Staging`] and [`ee_lobby_api::GameSummary`].
//! - [`rules`]: the operations on [`Games`] (host, join, leave, kick, dissolve, settings, slots, ready, chat, launch,
//!   files), each returning a [`RoomError`] the host answers with as a problem.
//! - [`outbox`]: what a change produces: events for an [`Audience`] and presence changes ([`PlaceChange`]). The host
//!   publishes the events while it still holds the games' lock, so every stream sees a game's revisions in order
//!   ([`SharedGames`] does this).

pub mod error;
pub mod model;
pub mod outbox;
pub mod rules;
pub mod shared;

pub use error::{RoomError, RoomResult};
pub use model::{announce, Game, Games, Member, Occupant, Phase, SlotState};
pub use outbox::{Audience, GamePlace, Outbox, PlaceChange};
pub use rules::{slot_index, Joined};
pub use shared::SharedGames;
