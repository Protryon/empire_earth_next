//! Portable match sections at a drained turn boundary. EEMA v2 contains
//! six little-endian length-prefixed blocks in order. Roster and units precede the
//! server turn, scenario, AI and terrain. An empty optional block means the caller
//! owns that part of the match. Version 3 adds a seventh block for match
//! options and population rules, with an empty sixth block for mapless saves.
//! A failed capture is never silently omitted.
//!
//! Install fixed definitions, roster and upgrade tables, then call
//! [MatchArchive::install_terrain_and_units] to rebuild the occupied map on
//! fresh seats. For prebuilt identities, take the terrain and use
//! [TerrainArchive::restore_with_units]. Only then restore the server turn, scenario
//! and AI state after their prerequisites. The input and reply
//! tapes remain separate. Discard a partially restored destination on error.
use super::{
    checkpoint,
    sections::{put_bytes, Reader},
    AiCheckpoint, Roster, Server, TerrainArchive, UnitArchive,
};
use crate::{ids::PlayerId, scenario::round::OfflineRound, world::game_hooks::WorldStore, World};

#[path = "offline_rules.rs"]
mod rules;
use rules::Rules;

const MAGIC: &[u8] = b"EEMA\x01";
const WITH_TERRAIN: &[u8] = b"EEMA\x02";
const WITH_RULES: &[u8] = b"EEMA\x03";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MatchUnits {
    /// Require every unit to be supported by the ordinary unit archive.
    All,
    /// Save all player lists. The caller supplies detached objects separately.
    Roster,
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
    /// Occupied maps require [MatchUnits::All] or [MatchUnits::Roster] to bind all placement lists.
    pub terrain: bool,
}

pub struct MatchArchive<'a> {
    pub roster: Roster,
    pub terrain: Option<TerrainArchive<'a>>,
    pub units: Option<UnitArchive>,
    pub ai: Option<AiCheckpoint<'a>>,
    rules: Option<Rules>,
    turn: &'a [u8],
    round: Option<&'a [u8]>,
}

fn check_improvements(world: &World) -> Result<(), &'static str> {
    for (_, player) in world.players() {
        player.fields.mQueued.check_classes(world, player)?;
    }
    Ok(())
}

impl<'a> MatchArchive<'a> {
    /// Freeze the roster, unit identity bindings and manager under the
    /// same borrow as the turn and weather. Lua checkpoints run after release.
    pub fn save(store: &WorldStore, server: &Server, sections: MatchSections<'_>) -> Result<Vec<u8>, &'static str> {
        let (roster, units, round, terrain, turn, controllers, rules) = store.update(|world| {
            if world.has_outputs() {
                return Err("drain match outputs before saving");
            }
            let roster = Roster::capture(world)?;
            check_improvements(world)?;
            let rules = Rules::capture(world)?;
            if sections.round.and_then(|r| r.victory.local).is_some_and(|id| world.player(id).is_none()) {
                return Err("missing local player");
            }
            let effects = checkpoint::TurnEffects::capture(world)?;
            let controllers = sections.ai.then(|| AiCheckpoint::prepare(world)).transpose()?;
            let images = if sections.terrain { TerrainArchive::image_holders(world)? } else { Vec::new() };
            let external = controllers.iter().flat_map(|ai| ai.holders()).chain(images);
            let units = UnitArchive::capture_for_match(world, sections.units, &effects, external)?;
            // No mutable access between roster and grid capture. A separate
            // call to save_with_units would have to walk every unit again.
            let terrain = sections.terrain.then(|| TerrainArchive::save_grid(world, units.as_ref())).transpose()?;
            let round = sections.round.map(|round| round.checkpoint(world)).transpose()?;
            let turn = server.checkpoint_turn_in(world, units.as_ref(), &effects)?;
            Ok((roster, units, round, terrain, turn, controllers, rules))
        })?;
        let mut bytes = if rules.is_some() {
            WITH_RULES
        } else if terrain.is_some() {
            WITH_TERRAIN
        } else {
            MAGIC
        }
        .to_vec();
        put_bytes(&mut bytes, &roster.encode()?)?;
        put_bytes(&mut bytes, &units.map(|rows| rows.encode()).transpose()?.unwrap_or_default())?;
        put_bytes(&mut bytes, &turn)?;
        put_bytes(&mut bytes, round.as_deref().unwrap_or_default())?;
        let ai = controllers.map(|ai| ai.finish(store)).transpose()?.unwrap_or_default();
        put_bytes(&mut bytes, &ai)?;
        if terrain.is_some() || rules.is_some() {
            put_bytes(&mut bytes, terrain.as_deref().unwrap_or_default())?;
        }
        if let Some(saved) = rules {
            put_bytes(&mut bytes, &saved.encode())?;
        }
        Ok(bytes)
    }

    /// Validate the envelope and portable identities before allocating a
    /// destination. Turn and scenario payloads bind to destination records
    /// and receive their full validation in the respective restore calls.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let has_rules = bytes.starts_with(WITH_RULES);
        let (payload, has_map_block) =
            if let Some(bytes) = bytes.strip_prefix(WITH_RULES).or_else(|| bytes.strip_prefix(WITH_TERRAIN)) {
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
        let map = if has_map_block {
            let map = input.bytes()?;
            (!has_rules || !map.is_empty()).then_some(map)
        } else {
            None
        };
        let rules = if has_rules { Some(Rules::decode(input.bytes()?)?) } else { None };
        if !input.0.is_empty() {
            return Err("trailing match data");
        }
        if !checkpoint::has_turn_header(turn) || (!round.is_empty() && !checkpoint::has_round_header(round)) {
            return Err("invalid match section");
        }
        let roster = Roster::decode(roster)?;
        let units = if units.is_empty() {
            None
        } else {
            let archive = UnitArchive::decode(units)?;
            archive.check_roster(&roster)?;
            Some(archive)
        };
        let terrain = match (map, &units) {
            (Some(bytes), Some(units)) => Some(TerrainArchive::decode_with_units(bytes, units)?),
            (Some(bytes), None) => Some(TerrainArchive::decode(bytes)?),
            (None, _) => None,
        };
        if let Some(grid) = &terrain {
            grid.check_viewers(&roster)?;
        }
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
        Ok(Self { roster, terrain, units, ai, rules, turn, round: (!round.is_empty()).then_some(round) })
    }

    /// Install match inputs early when building class tables or restoring
    /// units manually. Turn restoration also applies these inputs. Older
    /// archives leave them to the destination.
    pub fn install_rules(&self, world: &mut World) {
        if let Some(rules) = self.rules {
            rules.install(world);
        }
    }

    /// Install the terrain and routing grid before allocating any units.
    /// The destination must already have its roster, definitions and player
    /// upgrades. Discard the destination on error after taking the terrain.
    pub fn install_terrain_and_units(&mut self, world: &mut World) -> Result<(), &'static str> {
        let units = self.units.as_ref().ok_or("missing unit archive")?;
        if self.roster.seats.iter().any(|seat| world.player(seat.id).is_none()) {
            return Err("install the roster before terrain and units");
        }
        let terrain = self.terrain.take().ok_or("missing terrain archive")?;
        self.install_rules(world);
        if let Some(ai) = &self.ai {
            ai.install_rules(world)?;
        }
        terrain.install_with_units(world, units)
    }

    /// Resume all supplied gameplay sections after installing the roster,
    /// definitions, terrain, units and script modules. Rebind weather to
    /// the destination manager. No client settings are read from the save.
    /// Discard the destination on failure, as earlier sections can commit.
    pub fn resume(
        self,
        store: &WorldStore,
        weather: Option<(usize, i32)>,
        client: Option<crate::ai::llm::ClientConfig>,
    ) -> Result<(Server, Option<OfflineRound>), &'static str> {
        let server = self.restore_turn(store, weather)?;
        let round = super::ai_checkpoint::restore_controllers(store, self.round, self.ai, client)?;
        Ok((server, round))
    }

    pub fn restore_turn(&self, store: &WorldStore, weather: Option<(usize, i32)>) -> Result<Server, &'static str> {
        if self.terrain.is_some() {
            return Err("install terrain before restoring the server turn");
        }
        Server::restore_turn_for_match(store, self.turn, weather, Some(self))
    }

    /// A matching map alone cannot identify a match. Check the ledger,
    /// seat order and all saved units before changing the clock or RNG.
    /// A seat-only archive leaves other seats' units to the caller.
    pub(super) fn check_installed(&self, world: &World) -> Result<(), &'static str> {
        check_improvements(world)?;
        if Roster::capture(world)? != self.roster {
            return Err("restore the roster before the server turn");
        }
        if let Some(units) = &self.units {
            // AI centers bind later, when the controllers are installed.
            if &units.recapture_with_holders(world, TerrainArchive::image_holders(world)?)? != units {
                return Err("restore the unit archive before the server turn");
            }
        }
        Ok(())
    }

    pub fn restore_round(&self, world: &mut World) -> Result<Option<OfflineRound>, &'static str> {
        self.round.map(|bytes| OfflineRound::restore(world, bytes)).transpose()
    }
}
