//! Mutable state at a standalone turn boundary. The caller owns the match
//! definition, roster, unit archive, terrain, scenario, AI and input tape.
//! Store no object addresses or runtime manager keys in this section.
use super::{
    group_routes::GroupRoutes,
    sections::{put_bytes, Reader},
    MatchArchive, Server, WeatherManager, WorldStore,
};
use crate::{
    app::storm::StormSchedule,
    astar::pm,
    netmsg::bodies::replay::Cursor,
    tech::{area_records::AreaCheckpoint, calamity_record::CalamityCheckpoint},
};

const V1: &[u8] = b"EETR\x01";
const V2: &[u8] = b"EETR\x02";

// Full match turns with graph owners precede the ordinary turn fields
// with a stable group map and include the graph continuation with routes.
const V3: &[u8] = b"EETR\x03";

/// Read through the effect records once. A cast may be the last owner
/// of a removed unit, so the match needs these IDs before installing units.
/// Routes and weather still need the destination's manager to interpret them.
pub(super) struct TurnHeader<'a> {
    groups: Option<&'a [u8]>,
    collision: Option<(crate::units::tick::CollisionSettings, std::num::NonZeroU32)>,
    time_of_day: f32,
    yaw: f32,
    cursor: &'a [u8],
    clock: &'a [u8],
    shots: &'a [u8],
    pub(super) effects: TurnEffects,
    tail: &'a [u8],
}

impl<'a> TurnHeader<'a> {
    pub(super) fn decode(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let (mut input, version) = if let Some(payload) = bytes.strip_prefix(V3) {
            (Reader(payload), 3)
        } else if let Some(payload) = bytes.strip_prefix(V2) {
            (Reader(payload), 2)
        } else {
            (Reader(bytes.strip_prefix(V1).ok_or("unknown turn checkpoint")?), 1)
        };
        let groups = (version == 3).then(|| input.bytes()).transpose()?;
        // V1 callers supplied settings separately. The sampled period can
        // differ from the current budget after a command.
        let collision = if version >= 2 {
            let unit = u32::from_le_bytes(input.read()?);
            let flags = u32::from_le_bytes(input.read()?);
            let settings =
                crate::units::tick::CollisionSettings::from_saved(unit, flags).ok_or("invalid collision flags")?;
            let period =
                std::num::NonZeroU32::new(u32::from_le_bytes(input.read()?)).ok_or("invalid collision period")?;
            Some((settings, period))
        } else {
            None
        };
        let time_of_day = f32::from_le_bytes(input.read()?);
        let yaw = f32::from_le_bytes(input.read()?);
        if !time_of_day.is_finite() || !yaw.is_finite() {
            return Err("nonfinite daylight or wind");
        }
        let cursor = input.bytes()?;
        let clock = input.bytes()?;
        let shots = input.bytes()?;
        let casts = CalamityCheckpoint::decode(input.bytes()?).map_err(|_| "invalid cast archive")?;
        let areas = AreaCheckpoint::decode(input.bytes()?).map_err(|_| "invalid area archive")?;
        Ok(Self {
            groups,
            collision,
            time_of_day,
            yaw,
            cursor,
            clock,
            shots,
            effects: TurnEffects { casts, areas },
            tail: input.0,
        })
    }
}

/// Capture the turn-owned graphs once. Their unit references count against
/// the roster before saving and are acquired by the turn after restoring it.
pub(super) struct TurnEffects {
    areas: AreaCheckpoint,
    casts: CalamityCheckpoint,
}

impl TurnEffects {
    pub(super) fn capture(world: &crate::World) -> Result<Self, &'static str> {
        Ok(Self {
            areas: AreaCheckpoint::capture(world).map_err(|_| "unsettled area store")?,
            casts: CalamityCheckpoint::capture(world).map_err(|_| "unsettled cast store")?,
        })
    }

    /// A self-cast owns two references. Each helper member owns another,
    /// even when it is also the caster or target.
    pub(super) fn holders(&self) -> impl Iterator<Item = crate::ids::SavedUnitId> + '_ {
        self.areas
            .held_sources()
            .chain(self.casts.orders.iter().flat_map(|order| order.target.into_iter().chain(order.caster)))
            .chain(self.casts.helpers.iter().flat_map(|helper| helper.units.iter().copied()))
    }
}

impl Server {
    /// Save between steps, after delivering outputs. A batch can still owe ticks.
    /// External graph requests require the keyed weather API and are rejected here.
    pub fn checkpoint_turn(&self, store: &WorldStore) -> Result<Vec<u8>, &'static str> {
        store.inspect(|world| self.checkpoint_turn_in(world, None, &TurnEffects::capture(world)?))
    }

    pub(super) fn checkpoint_turn_in(
        &self,
        world: &crate::World,
        units: Option<&super::UnitArchive>,
        effects: &TurnEffects,
    ) -> Result<Vec<u8>, &'static str> {
        if !self.time_of_day.is_finite() || !self.yaw.is_finite() {
            return Err("nonfinite daylight or wind");
        }
        let pending = units.and_then(super::UnitArchive::pending_walkers);
        let (groups, requests) = if pending.is_some() { GroupRoutes::capture(world)? } else { Default::default() };
        let mut out = if requests.is_empty() {
            V2.to_vec()
        } else {
            let mut out = V3.to_vec();
            put_bytes(&mut out, &groups.encode())?;
            out
        };
        out.extend(world.collision_settings.unit().to_le_bytes());
        out.extend(world.collision_settings.flags().to_le_bytes());
        out.extend(world.collision_period().to_le_bytes());
        out.extend(self.time_of_day.to_le_bytes());
        out.extend(self.yaw.to_le_bytes());
        put_bytes(&mut out, &self.cursor.checkpoint()?)?;
        put_bytes(&mut out, &world.checkpoint_clock()?)?;
        let shots = world.checkpoint_projectiles().map_err(|_| "unsettled projectile store")?;
        put_bytes(&mut out, &shots)?;
        let casts = effects.casts.encode(world).map_err(|_| "unsettled cast store")?;
        put_bytes(&mut out, &casts)?;
        let areas = effects.areas.encode().map_err(|_| "unsettled area store")?;
        put_bytes(&mut out, &areas)?;
        if !matches!(self.weather, Some(WeatherManager::Installed { .. })) {
            let routes = if world.path_manager.is_some() {
                pm::land::capture(world, !requests.is_empty(), pending).map_err(|_| "unsupported land queue")?
            } else {
                None
            };
            put_bytes(&mut out, routes.as_deref().unwrap_or_default())?;
            if !requests.is_empty() {
                let graph = StormSchedule::save_group_queue(world, &requests, routes.is_some())
                    .map_err(|_| "unsupported group path queue")?;
                put_bytes(&mut out, &graph)?;
            }
        }
        match self.weather {
            None => out.push(0),
            Some(WeatherManager::ClockOnly { deadline }) => {
                out.push(1);
                out.extend(deadline.to_le_bytes());
            }
            Some(WeatherManager::Installed { manager, schedule }) => {
                let weather = schedule
                    .save_routes_in(world, manager, &requests, true, pending, None)
                    .map_err(|_| "unsupported weather queue")?;
                put_bytes(&mut out, &weather)?;
                // The cap controls whether the rain probe draws from the
                // gameplay RNG. Tag 2 left it to the destination map.
                out.push(3);
                out.extend(schedule.max_storms.to_le_bytes());
            }
        }
        Ok(out)
    }

    /// Restore into a fresh, unpublished destination after installing its
    /// roster, units and terrain, before queueing first-tick repairs. For
    /// installed weather pass the destination manager key and map storm cap.
    /// The cap must match the saved setting. Legacy tag 2 uses the supplied cap.
    /// Discard the destination if any subsystem rejects its saved state.
    pub fn restore_turn(
        store: &WorldStore,
        bytes: &[u8],
        weather: Option<(crate::ids::EnvironmentHandle, i32)>,
    ) -> Result<Self, &'static str> {
        Self::restore_turn_for_match(store, &TurnHeader::decode(bytes)?, weather, None)
    }

    pub(super) fn restore_turn_for_match(
        store: &WorldStore,
        turn: &TurnHeader<'_>,
        weather: Option<(crate::ids::EnvironmentHandle, i32)>,
        saved: Option<&MatchArchive<'_>>,
    ) -> Result<Self, &'static str> {
        let groups = if let Some(bytes) = turn.groups {
            if saved.and_then(|m| m.units.as_ref()).is_none_or(|units| units.player().is_some()) {
                return Err("group paths require a complete match roster");
            }
            Some(GroupRoutes::decode(bytes)?)
        } else {
            None
        };
        let time_of_day = turn.time_of_day;
        let yaw = turn.yaw;
        let cursor = Cursor::restore(turn.cursor)?;
        let TurnEffects { casts, areas } = &turn.effects;
        let mut input = Reader(turn.tail);
        let routes = input.bytes()?;
        let graph = if groups.is_some() && weather.is_none() { Some(input.bytes()?) } else { None };
        let [kind] = input.read()?;
        let deadline = match (kind, weather) {
            (0, None) => None,
            (1, None) => Some(u32::from_le_bytes(input.read()?)),
            (2 | 3, Some((_, limit))) if limit >= 0 => {
                if kind == 3 && i32::from_le_bytes(input.read()?) != limit {
                    return Err("mismatched storm cap");
                }
                None
            }
            _ => return Err("invalid weather configuration"),
        };
        if !input.0.is_empty() {
            return Err("invalid weather configuration");
        }
        store.update(|world| -> Result<_, &'static str> {
            if let Some(archive) = saved {
                archive.check_installed(world)?;
            }
            world.restore_turn_clock(turn.clock, Some(areas.elapsed_ms()))?;
            if let Some(archive) = saved {
                archive.install_rules(world);
            }
            if let Some((settings, period)) = turn.collision {
                world.restore_collision(settings, period);
            }
            if weather.is_none() && graph.is_none() && !routes.is_empty() {
                pm::land::restore(world, routes).map_err(|_| "invalid land queue")?;
            }
            world.restore_projectiles(turn.shots).map_err(|_| "invalid projectile archive")?;
            casts.restore(world).map_err(|_| "invalid cast links")?;
            areas.restore(world).map_err(|_| "invalid area links")
        })?;
        store.update(|sim_world| {
            let weather = if let Some((manager, limit)) = weather {
                let schedule = if let Some(groups) = groups {
                    StormSchedule::restore_with_groups(store, manager, limit, routes, groups, sim_world)
                        .map_err(|_| "invalid mixed group queue")?
                } else {
                    StormSchedule::restore_checkpoint(store, manager, limit, routes, sim_world)
                        .map_err(|_| "invalid weather archive")?
                };
                Some(WeatherManager::Installed { manager, schedule })
            } else {
                if let Some(groups) = groups {
                    StormSchedule::restore_group_queue(
                        store,
                        graph.expect("group continuation"),
                        routes,
                        groups,
                        sim_world,
                    )
                    .map_err(|_| "invalid group path queue")?;
                }
                deadline.map(|deadline| WeatherManager::ClockOnly { deadline })
            };
            if let Some(units) = saved.and_then(|archive| archive.units.as_ref()) {
                units.check_walkers(sim_world)?;
            }
            Ok(Self { cursor, time_of_day, yaw, weather })
        })
    }
}

use crate::{
    ids::PlayerId,
    scenario::{round::OfflineRound, shared_messages::SavedMessages, stream::manager_save_bytes},
    units::game_over::OfflineVictory,
    World,
};

const ROUND: &[u8] = b"EERN\x01";
const ROUND_DIALOG: &[u8] = b"EERN\x02";
const ROUND_CINEMATIC: &[u8] = b"EERN\x03";

// The game archive omits has_run. Only checkpoints between cancellation
// (or partial trigger execution) and queue cleanup need this supplement.
const ROUND_TIMERS: &[u8] = b"EERN\x04";
// Only multiplayer rounds carry a clock and audience for the current line.
const ROUND_SHARED: &[u8] = b"EERN\x05";

pub(super) fn has_round_header(bytes: &[u8]) -> bool {
    bytes.starts_with(ROUND)
        || bytes.starts_with(ROUND_DIALOG)
        || bytes.starts_with(ROUND_CINEMATIC)
        || bytes.starts_with(ROUND_TIMERS)
        || bytes.starts_with(ROUND_SHARED)
}

impl OfflineRound {
    /// Preserve the victory rules and trigger timing alongside the game's
    /// manager payload. The destination assigns a fresh manager ID.
    pub fn checkpoint(&self, world: &mut World) -> Result<Vec<u8>, &'static str> {
        let speed = self.current_speed(world);
        if !self.time_of_day.is_finite() || !speed.is_finite() {
            return Err("nonfinite round timing");
        }
        let victory = self.victory;
        let dialog = world.scenario().dialog_checkpoint(victory.manager).ok_or("invalid round manager")?;
        // The manager's game codec omits the cinematic start time and
        // pending exit. Save them with the header's original speed.
        let state = world.scenario().manager(victory.manager).ok_or("invalid round manager")?;
        let timing = state
            .speed_before_cinematic
            .map(|previous| (previous, state.fields.cinematic_start_time, state.fields.is_ending_cinematic));
        let messages = SavedMessages::capture(world).checkpoint();
        let header = if messages.is_some() {
            ROUND_SHARED
        } else if state.timed.entries.iter().any(|entry| entry.has_run) {
            ROUND_TIMERS
        } else if timing.is_some() {
            ROUND_CINEMATIC
        } else if dialog != [0, 0] {
            ROUND_DIALOG
        } else {
            ROUND
        };
        let mut out = header.to_vec();
        if let Some(messages) = messages {
            put_bytes(&mut out, &messages)?;
        }
        if header == ROUND_TIMERS || header == ROUND_SHARED {
            out.push(timing.is_some() as u8);
            let count = u32::try_from(state.timed.entries.len()).map_err(|_| "too many round timers")?;
            out.extend(count.to_le_bytes());
            out.extend(state.timed.entries.iter().map(|entry| entry.has_run as u8));
        }
        out.extend([
            victory.enabled as u8,
            victory.cinematic as u8,
            victory.scenario as u8,
            victory.local.map_or(u8::MAX, PlayerId::raw),
        ]);
        out.extend(victory.wonders.to_le_bytes());
        out.extend(self.difficulty.to_le_bytes());
        out.extend(self.time_of_day.to_le_bytes());
        out.extend(speed.to_le_bytes());
        if header != ROUND {
            for word in dialog {
                out.extend(word.to_le_bytes());
            }
        }
        if let Some((previous, start, ending)) = timing {
            if !victory.cinematic || speed <= 0. || !previous.is_finite() || previous <= 0. || !start.is_finite() {
                return Err("invalid cinematic timing");
            }
            out.extend(previous.to_le_bytes());
            out.extend(start.to_le_bytes());
            out.push(ending as u8);
        }
        let manager = manager_save_bytes(world.scenario_mut(), victory.manager).map_err(|_| "invalid round manager")?;
        put_bytes(&mut out, &manager)?;
        Ok(out)
    }

    /// Install into a world with its roster already restored. Validate the
    /// complete header before allocating a new manager or any child entries.
    pub fn restore(world: &mut World, bytes: &[u8]) -> Result<Self, &'static str> {
        let mut timer_flags = None;
        let mut messages = None;
        let (mut input, has_dialog, has_timing) =
            if let Some(body) = bytes.strip_prefix(ROUND_TIMERS).or_else(|| bytes.strip_prefix(ROUND_SHARED)) {
                let mut input = Reader(body);
                if bytes.starts_with(ROUND_SHARED) {
                    messages = Some(SavedMessages::from_checkpoint(input.bytes()?)?);
                }
                let [timing] = input.read()?;
                let flags = input.bytes()?;
                if timing > 1 || (messages.is_none() && !flags.contains(&1)) || flags.iter().any(|&flag| flag > 1) {
                    return Err("invalid round timer flags");
                }
                timer_flags = Some(flags);
                (input, true, timing == 1)
            } else if let Some(body) = bytes.strip_prefix(ROUND_CINEMATIC) {
                (Reader(body), true, true)
            } else if let Some(body) = bytes.strip_prefix(ROUND_DIALOG) {
                (Reader(body), true, false)
            } else {
                (Reader(bytes.strip_prefix(ROUND).ok_or("unknown round checkpoint")?), false, false)
            };
        let [enabled, cinematic, scenario, slot] = input.read()?;
        let local = if slot == u8::MAX {
            None
        } else {
            Some(PlayerId::new(slot).filter(|&id| world.player(id).is_some()).ok_or("missing local player")?)
        };
        let wonders = u32::from_le_bytes(input.read()?);
        let difficulty = i32::from_le_bytes(input.read()?);
        let time_of_day = f32::from_le_bytes(input.read()?);
        let speed = f32::from_le_bytes(input.read()?);
        let dialog =
            if has_dialog { [u64::from_le_bytes(input.read()?), u64::from_le_bytes(input.read()?)] } else { [0, 0] };
        let timing = if has_timing {
            let previous = f32::from_le_bytes(input.read()?);
            let start = f32::from_le_bytes(input.read()?);
            let [ending] = input.read()?;
            if cinematic != 1
                || speed <= 0.
                || !previous.is_finite()
                || previous <= 0.
                || !start.is_finite()
                || ending > 1
            {
                return Err("invalid cinematic timing");
            }
            Some((previous, start, ending != 0))
        } else {
            None
        };
        let payload = input.bytes()?;
        if !input.0.is_empty() || (enabled | cinematic | scenario) > 1 || !time_of_day.is_finite() || !speed.is_finite()
        {
            return Err("invalid round checkpoint");
        }
        let manager = world.scenario_mut().restore_round_manager(payload, dialog, timer_flags, messages)?;
        if let Some((previous, start, ending)) = timing {
            let state = world.scenario_mut().manager_mut(manager).expect("restored manager");
            state.speed_before_cinematic = Some(previous);
            state.fields.cinematic_start_time = start;
            state.fields.is_ending_cinematic = ending;
            if ending && timer_flags.is_none() {
                // Older cinematic checkpoints already shifted ordinary timers.
                state.timed.end_cinematic(0);
            }
        }
        let victory = OfflineVictory {
            manager,
            enabled: enabled != 0,
            cinematic: cinematic != 0,
            scenario: scenario != 0,
            local,
            wonders,
        };
        world.bind_offline_round(Some(victory));
        Ok(Self { victory, difficulty, time_of_day, speed })
    }
}
