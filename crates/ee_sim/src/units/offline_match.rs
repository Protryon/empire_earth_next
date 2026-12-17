//! Portable match sections at a drained turn boundary. EEMA v2 contains
//! six little-endian length-prefixed blocks in order. Roster and units precede the
//! server turn, scenario, AI and terrain. An empty optional block means the caller
//! owns that part of the match. A failed capture is never silently omitted.
//!
//! Install fixed definitions, roster and upgrade tables, then call
//! [UnitArchive::install] for an empty seat or [UnitArchive::restore]
//! for prebuilt identities. Install terrain before the server turn. Install
//! scenario and AI state after their prerequisites. The input and reply
//! tapes remain separate. Discard a partially restored destination on error.
use super::{
    checkpoint,
    sections::{put_bytes, Reader},
    AiCheckpoint, Roster, Server, TerrainArchive, UnitArchive,
};
use crate::{ids::PlayerId, scenario::round::OfflineRound, world::game_hooks::WorldStore, World};

const MAGIC: &[u8] = b"EEMA\x01";
const WITH_TERRAIN: &[u8] = b"EEMA\x02";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchUnits {
    /// Require every unit to be supported by the ordinary unit archive.
    All,
    /// Save one complete seat. The caller supplies all other unit state.
    Player(PlayerId),
    /// All units are supplied separately.
    External,
}

pub struct MatchSections<'a> {
    pub units: MatchUnits,
    pub round: Option<&'a OfflineRound>,
    pub ai: bool,
    /// Include a complete generated weather map with its routing grid.
    pub terrain: bool,
}

pub struct MatchArchive<'a> {
    pub roster: Roster,
    pub terrain: Option<TerrainArchive<'a>>,
    pub units: Option<UnitArchive>,
    pub ai: Option<AiCheckpoint<'a>>,
    turn: &'a [u8],
    round: Option<&'a [u8]>,
}

impl<'a> MatchArchive<'a> {
    /// Freeze the roster, unit identity bindings and manager under the
    /// same borrow. Server and Lua checkpoints run outside that borrow.
    pub fn save(store: &WorldStore, server: &Server, sections: MatchSections<'_>) -> Result<Vec<u8>, &'static str> {
        let (roster, units, round, terrain) = store.update(|world| {
            if world.has_outputs() {
                return Err("drain match outputs before saving");
            }
            let roster = Roster::capture(world)?;
            if sections.round.and_then(|r| r.victory.local).is_some_and(|id| world.player(id).is_none()) {
                return Err("missing local player");
            }
            let units = match sections.units {
                MatchUnits::All => Some(UnitArchive::capture(world)?),
                MatchUnits::Player(id) => Some(UnitArchive::capture_player(world, id)?),
                MatchUnits::External => None,
            };
            let round = sections.round.map(|round| round.checkpoint(world)).transpose()?;
            let terrain = sections.terrain.then(|| TerrainArchive::save(world)).transpose()?;
            Ok((roster, units, round, terrain))
        })?;
        let mut bytes = if terrain.is_some() { WITH_TERRAIN } else { MAGIC }.to_vec();
        put_bytes(&mut bytes, &roster.encode()?)?;
        put_bytes(&mut bytes, &units.map(|rows| rows.encode()).transpose()?.unwrap_or_default())?;
        put_bytes(&mut bytes, &server.checkpoint_turn(store)?)?;
        put_bytes(&mut bytes, round.as_deref().unwrap_or_default())?;
        let ai = if sections.ai { AiCheckpoint::save(store)? } else { Vec::new() };
        put_bytes(&mut bytes, &ai)?;
        if let Some(map) = terrain {
            put_bytes(&mut bytes, &map)?;
        }
        Ok(bytes)
    }

    /// Validate the envelope and portable identities before allocating a
    /// destination. Turn and scenario payloads bind to destination records
    /// and receive their full validation in the respective restore calls.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let (payload, has_terrain) = if let Some(bytes) = bytes.strip_prefix(WITH_TERRAIN) {
            (bytes, true)
        } else {
            (bytes.strip_prefix(MAGIC).ok_or("unknown match archive")?, false)
        };
        let mut input = Reader(payload);
        let roster = input.bytes()?;
        let units = input.bytes()?;
        let turn = input.bytes()?;
        let round = input.bytes()?;
        let ai = input.bytes()?;
        let terrain = if has_terrain { Some(TerrainArchive::decode(input.bytes()?)?) } else { None };
        if !input.0.is_empty() {
            return Err("trailing match data");
        }
        if !turn.starts_with(checkpoint::MAGIC) || (!round.is_empty() && !round.starts_with(checkpoint::ROUND)) {
            return Err("invalid match section");
        }
        let roster = Roster::decode(roster)?;
        let units = if units.is_empty() {
            None
        } else {
            let archive = UnitArchive::decode(units)?;
            if archive.player().is_some_and(|id| !roster.seats.iter().any(|s| s.id == id)) {
                return Err("ordinary unit seat missing from roster");
            }
            Some(archive)
        };
        let ai = if ai.is_empty() {
            None
        } else {
            let saved = AiCheckpoint::decode(ai)?;
            let expected = roster.seats.iter().filter(|seat| seat.computer.is_some()).map(|seat| seat.id);
            if !saved.matches_players(expected) {
                return Err("AI roster mismatch");
            }
            Some(saved)
        };
        Ok(Self { roster, terrain, units, ai, turn, round: (!round.is_empty()).then_some(round) })
    }

    pub fn restore_turn(&self, store: &WorldStore, weather: Option<(usize, i32)>) -> Result<Server, &'static str> {
        Server::restore_turn(store, self.turn, weather)
    }

    pub fn restore_round(&self, world: &mut World) -> Result<Option<OfflineRound>, &'static str> {
        self.round.map(|bytes| OfflineRound::restore(world, bytes)).transpose()
    }
}
