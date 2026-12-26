//! Portable scripted computers for a standalone match at a drained turn
//! boundary. EEAI stores one cursor and one shared reply checkpoint.
//! Version 7 records changes to individual difficulty levels and the
//! interval after a new AI is assigned but before its first unit update.
//! Version 6 permits an empty unit block for a dormant, never-started computer.
//! Version 5 appends absolute manager deadlines, live tuning and favorite history.
//! Version 4 preserves CP resource center order, activity and live unit links.
//! Version 3 appends per-seat placement history and defense alerts when present.
//! Version 2 appends the map seed used to initialize each Lua module.
//! Version 1 relied on the destination supplying it before restoration.
//! Each ordered player record carries a manifest ID (distinct from the
//! selected script), a strategy save and the per-unit knowledge layers.
//! The destination supplies its own modules, client settings and reply tape.
use super::{
    sections::{put_bytes, Reader},
    OfflineRound,
};
use crate::ids::ClassId;
use crate::{
    ai::{
        llm::{ClientConfig, ReplyCheckpoint},
        lua_value::{self, Value},
        manifest,
        next_game::{self, schedule},
        next_save, next_value, units_bind, CpHandle,
    },
    cp::{
        fields::EeCpFields, lists::EeCpDangerZone, place_host::CP_NO_TILE, placement::EeCpPlacement,
        save::checkpoint as manager,
    },
    ids::PlayerId,
    units::world_save::SavedSchedule,
    world::{game_hooks::WorldStore, WorldView},
    World,
};

#[path = "offline_ai_centers.rs"]
mod centers;
use centers::Centers;

// Between retiring an AI and its next unit update the seat can be
// active with no unit layer. Record its expected roster flags alongside
// the empty block. Older archives only allow missing layers on idle seats.
const CHANGED: &[u8] = b"EEAI\x07";
fn activity(fields: &EeCpFields) -> u8 {
    u8::from(fields.active) | (u8::from(fields.is_started) << 1)
}

const DORMANT: &[u8] = b"EEAI\x06";
const MANAGERS: &[u8] = b"EEAI\x05";
const CENTERS: &[u8] = b"EEAI\x04";
const DEFENSES: &[u8] = b"EEAI\x03";
const MAGIC: &[u8] = b"EEAI\x02";
const LEGACY: &[u8] = b"EEAI\x01";

// The town may have moved since the first worker was registered. Replaying
// unit additions cannot recover the original town or the first-seen types.
// Danger entries keep insertion order, including repeated hits on one tile.
struct Defense {
    town: [i32; 2],
    placement: EeCpPlacement,
    zones: Vec<EeCpDangerZone>,
    centers: Centers,
}

impl Defense {
    fn capture(cp: &crate::world::player::ComputerPlayer) -> Self {
        let place = cp.objects.placement.as_deref();
        Self {
            town: place.map_or([CP_NO_TILE; 2], |p| p.town_or_far()),
            placement: place.map_or_else(Default::default, |p| p.rust.clone()),
            centers: Centers::capture(cp),
            zones: cp.fields.lists.as_ref().map_or_else(Vec::new, |l| l.zones.clone()),
        }
    }

    fn empty(&self) -> bool {
        self.town == [CP_NO_TILE; 2]
            && self.zones.is_empty()
            && self.centers.empty()
            && self.placement.types_seen.is_empty()
            && !self.placement.site_tiles_collected
            && self.placement.water_sites.is_empty()
            && self.placement.space_sites.is_empty()
    }

    fn write(self, out: &mut Vec<u8>, centers: bool) -> Result<(), &'static str> {
        out.extend(self.town.into_iter().flat_map(i32::to_le_bytes));
        out.push(self.placement.site_tiles_collected.into());
        for sites in [self.placement.water_sites, self.placement.space_sites] {
            put_bytes(out, &sites.into_iter().flatten().flat_map(i32::to_le_bytes).collect::<Vec<_>>())?;
        }
        put_bytes(
            out,
            &self.placement.types_seen.into_iter().flat_map(|id| i32::from(id.raw()).to_le_bytes()).collect::<Vec<_>>(),
        )?;
        let mut zones = Vec::new();
        for z in self.zones {
            zones.extend(z.x.to_le_bytes());
            zones.extend(z.y.to_le_bytes());
            zones.extend(z.time.to_le_bytes());
        }
        put_bytes(out, &zones)?;
        if centers {
            self.centers.write(out)?;
        }
        Ok(())
    }

    fn read(input: &mut Reader<'_>, centers: bool) -> Result<Self, &'static str> {
        fn tile(input: &mut Reader<'_>) -> Result<[i32; 2], &'static str> {
            let pos = [i32::from_le_bytes(input.read()?), i32::from_le_bytes(input.read()?)];
            if pos != [CP_NO_TILE; 2] && pos.iter().any(|&n| u16::try_from(n).is_err()) {
                return Err("invalid AI tile");
            }
            Ok(pos)
        }
        fn sites(bytes: &[u8]) -> Result<Vec<[i32; 2]>, &'static str> {
            let mut input = Reader(bytes);
            let mut out = Vec::new();
            while !input.0.is_empty() {
                out.push(tile(&mut input)?);
            }
            Ok(out)
        }
        let town = tile(input)?;
        let site_tiles_collected = match input.read()? {
            [0] => false,
            [1] => true,
            _ => return Err("invalid AI site flag"),
        };
        let mut placement = EeCpPlacement {
            site_tiles_collected,
            water_sites: sites(input.bytes()?)?,
            space_sites: sites(input.bytes()?)?,
            ..Default::default()
        };
        let mut types = Reader(input.bytes()?);
        while !types.0.is_empty() {
            let id = ClassId::from_record(i32::from_le_bytes(types.read()?)).ok_or("invalid AI unit type")?;
            if placement.types_seen.last().is_some_and(|&prior| prior >= id) {
                return Err("unordered AI unit types");
            }
            placement.types_seen.insert(id);
        }
        let mut alerts = Reader(input.bytes()?);
        let mut zones = Vec::new();
        while !alerts.0.is_empty() {
            let [x, y] = tile(&mut alerts)?;
            zones.push(EeCpDangerZone { x, y, time: u32::from_le_bytes(alerts.read()?) });
        }
        let centers = if centers { Centers::read(input)? } else { Centers::default() };
        Ok(Self { town, placement, zones, centers })
    }

    fn restore(self, world: &mut World, id: PlayerId) -> Result<(), &'static str> {
        let cp = world.computer_player_mut(id).ok_or("missing AI controller")?;
        if let Some(p) = cp.objects.placement.as_mut() {
            let place = std::sync::Arc::make_mut(p);
            place.town = crate::cp::placement::named_tile(self.town);
            place.rust = self.placement;
        } else if !self.empty() {
            return Err("missing AI placement");
        }
        if let Some(lists) = cp.fields.lists.as_mut() {
            lists.zones = self.zones;
            self.centers.install(lists);
        } else if !self.zones.is_empty() {
            return Err("missing AI danger lists");
        }
        Ok(())
    }
}

#[derive(Default)]
struct Changes {
    // Nonzero only when the unit layer has been retired.
    missing_activity: u8,
    // AI level and per-seat difficulty differ, e.g. with custom game rules.
    difficulty: Option<(u8, bool)>,
}

impl Changes {
    fn any(&self) -> bool {
        self.missing_activity != 0 || self.difficulty.is_some()
    }
    fn write(&self, out: &mut Vec<u8>) {
        match self.difficulty {
            Some((id, cheat)) => out.extend([self.missing_activity | 4 | (u8::from(cheat) << 3), id]),
            None => out.push(self.missing_activity),
        }
    }
    fn read(input: &mut Reader<'_>, empty: bool) -> Result<Self, &'static str> {
        let [flags] = input.read()?;
        let missing_activity = flags & 3;
        if (missing_activity != 0 && (!empty || missing_activity == 1)) || !matches!(flags & !3, 0 | 4 | 12) {
            return Err("invalid AI seat changes");
        }
        let difficulty = if flags & 4 != 0 {
            let [id] = input.read()?;
            Some((id, flags & 8 != 0))
        } else {
            None
        };
        Ok(Self { missing_activity, difficulty })
    }
}

struct Computer<'a> {
    id: PlayerId,
    engine: &'a [u8],
    strategy: next_save::NextSave,
    strategy_len: usize,
    units: &'a [u8],
    changes: Changes,
    defense: Option<Defense>,
    manager: Option<Box<EeCpFields>>,
}

pub struct AiCheckpoint<'a> {
    seed: Option<u32>,
    cursor: SavedSchedule,
    players: Vec<Computer<'a>>,
    replies: ReplyCheckpoint,
}

fn fresh_controllers(world: &World) -> Result<Vec<(PlayerId, CpHandle)>, &'static str> {
    if WorldView::from_world(world).is_some() {
        return Err("AI checkpoint needs an unpublished match");
    }
    let mut players = Vec::new();
    for (id, seat) in world.players() {
        if let Some(cp) = seat.computer() {
            if cp.objects.has_strategy() || cp.objects.units_state.is_some() {
                return Err("AI checkpoint requires fresh controllers");
            }
            if id.raw() == 0 || seat.player_id() != id {
                return Err("invalid AI player ID");
            }
            players.push((id, CpHandle::from(seat.handle())));
        }
    }
    Ok(players)
}

/// Captured at the same boundary as the roster. The Lua calls that
/// complete the archive run only after releasing the world.
pub(super) struct PendingAi {
    seed: u32,
    cursor: SavedSchedule,
    players: Vec<(PlayerId, CpHandle, Vec<u8>, Changes)>,
    defenses: Vec<Defense>,
    managers: Vec<Vec<u8>>,
    replies: ReplyCheckpoint,
}

impl PendingAi {
    pub(super) fn holders(&self) -> impl Iterator<Item = crate::ids::SavedUnitId> + '_ {
        self.defenses.iter().flat_map(|d| d.centers.holders())
    }

    pub(super) fn finish(self, store: &WorldStore) -> Result<Vec<u8>, &'static str> {
        let Self { seed, cursor, players, replies, defenses, managers } = self;
        let dormant = players.iter().any(|(_, _, units, _)| units.is_empty());
        let changed = players.iter().any(|(_, _, _, settings)| settings.any());
        let mut out = MAGIC.to_vec();
        out.extend(cursor.next_player.to_le_bytes());
        out.extend(cursor.next_time.to_le_bytes());
        out.push(players.len() as u8);
        let mut engines = Vec::with_capacity(players.len());
        for (id, cp, units, settings) in players {
            let mut strategy = Vec::new();
            let mut engine = Vec::new();
            if !store.inspect(|world| next_game::save_strategy(store, cp, &mut strategy, Some(&mut engine), world))
                || strategy.is_empty()
            {
                return Err("AI strategy save failed");
            }
            out.push(id.raw());
            put_bytes(&mut out, &engine)?;
            engines.push((id, engine));
            put_bytes(&mut out, &strategy)?;
            put_bytes(&mut out, &units)?;
            if changed {
                settings.write(&mut out);
            }
        }
        replies.validate_players(engines.iter().map(|(id, name)| (*id, name.as_slice())))?;
        put_bytes(&mut out, &replies.encode()?)?;
        let live = changed || dormant || managers.iter().any(|bytes| !bytes.is_empty());
        if live || defenses.iter().any(|d| !d.empty()) {
            let centers = live || defenses.iter().any(|d| !d.centers.empty());
            let version = if changed {
                CHANGED
            } else if dormant {
                DORMANT
            } else if live {
                MANAGERS
            } else if centers {
                CENTERS
            } else {
                DEFENSES
            };
            out[..version.len()].copy_from_slice(version);
            for d in defenses {
                d.write(&mut out, centers)?;
            }
        }
        if live {
            for bytes in managers {
                put_bytes(&mut out, &bytes)?;
            }
        }
        out.extend(seed.to_le_bytes());
        Ok(out)
    }
}

impl<'a> AiCheckpoint<'a> {
    /// Save admitted strategy seats. Saving Lua memory leaves the World
    /// borrow, so retain only the validated roster while calling the VMs.
    pub fn save(store: &WorldStore) -> Result<Vec<u8>, &'static str> {
        store.inspect(Self::prepare)?.finish(store)
    }

    pub(super) fn prepare(world: &World) -> Result<PendingAi, &'static str> {
        let cursor = schedule::installed_snapshot(world)?;
        let replies = ReplyCheckpoint::save(world)?;
        let mut players = Vec::new();
        let mut defenses = Vec::new();
        let mut managers = Vec::new();
        for (id, seat) in world.players() {
            let Some(cp) = seat.computer() else { continue };
            defenses.push(Defense::capture(cp));
            managers.push(manager::encode(&cp.fields)?);
            // Do not replace a missing layer with an empty UnitsState. Its
            // presence alone would admit a micro update on activation.
            let units = if cp.objects.units_state.is_none() {
                Vec::new()
            } else {
                units_bind::checkpoint::save(world, id).ok_or("AI unit state save failed")?
            };
            if cp.fields.active && !cp.fields.is_started && units.is_empty() {
                return Err("AI has not started");
            }
            let settings = Changes {
                missing_activity: if units.is_empty() { activity(&cp.fields) } else { 0 },
                difficulty: cp.objects.own_difficulty.map(|id| (id, cp.fields.is_cheating)),
            };
            players.push((id, CpHandle::from(seat.handle()), units, settings));
        }
        for (key, count) in Centers::plan(world, defenses.iter().map(|d| &d.centers))? {
            if world.units().holders(key).is_none_or(|n| n <= count) {
                return Err("missing AI center reference");
            }
        }
        Ok(PendingAi { seed: world.ai_game_seed, cursor, players, replies, defenses, managers })
    }

    pub fn decode(bytes: &'a [u8]) -> Result<Self, &'static str> {
        let changed = bytes.starts_with(CHANGED);
        let dormant = changed || bytes.starts_with(DORMANT);
        let (mut input, seed) = if let Some(payload) = bytes
            .strip_prefix(MAGIC)
            .or_else(|| bytes.strip_prefix(DEFENSES))
            .or_else(|| bytes.strip_prefix(CENTERS))
            .or_else(|| bytes.strip_prefix(MANAGERS))
            .or_else(|| bytes.strip_prefix(DORMANT))
            .or_else(|| bytes.strip_prefix(CHANGED))
        {
            let (records, seed) = payload.split_last_chunk::<4>().ok_or("missing AI map seed")?;
            (Reader(records), Some(u32::from_le_bytes(*seed)))
        } else {
            (Reader(bytes.strip_prefix(LEGACY).ok_or("unknown AI checkpoint")?), None)
        };
        let cursor = SavedSchedule {
            next_player: u32::from_le_bytes(input.read()?),
            next_time: u32::from_le_bytes(input.read()?),
        };
        let [count] = input.read()?;
        if usize::from(count) >= PlayerId::MAX_SLOTS || cursor.next_player >= u32::from(count) {
            return Err("invalid AI checkpoint cursor");
        }
        let mut players = Vec::with_capacity(usize::from(count));
        let mut previous = 0;
        for _ in 0..count {
            let [slot] = input.read()?;
            let id = PlayerId::new(slot).filter(|id| id.raw() > previous).ok_or("invalid AI checkpoint player")?;
            previous = slot;
            let engine = input.bytes()?;
            let strategy = input.bytes()?;
            let units = input.bytes()?;
            if (units.is_empty() && !dormant) || !manifest::id_ok(engine) {
                return Err("invalid AI checkpoint seat");
            }
            let changes = if changed { Changes::read(&mut input, units.is_empty())? } else { Changes::default() };
            let saved = next_save::decode(strategy, next_value::MAX_ORDERS).ok_or("invalid AI strategy block")?;
            if (!saved.script.is_empty() && !manifest::module_ok(&saved.script))
                || (saved.started && saved.script.is_empty())
            {
                return Err("invalid AI script");
            }
            // A later computer may not yet have had its first strategy turn.
            if saved.started && !saved.failed {
                let mut at = 13;
                if !saved.memory.starts_with(b"EELM\x01")
                    || saved.memory.len() <= at
                    || !matches!(lua_value::decode(&saved.memory, &mut at), Ok(Value::Map(_) | Value::Array(_)))
                    || at != saved.memory.len()
                {
                    return Err("invalid AI memory");
                }
            }
            players.push(Computer {
                id,
                engine,
                strategy: saved,
                strategy_len: strategy.len(),
                units,
                changes,
                defense: None,
                manager: None,
            });
        }
        let replies = ReplyCheckpoint::decode(input.bytes()?)?;
        let live = dormant || bytes.starts_with(MANAGERS);
        let centers = live || bytes.starts_with(CENTERS);
        if centers || bytes.starts_with(DEFENSES) {
            for player in &mut players {
                player.defense = Some(Defense::read(&mut input, centers)?);
            }
        }
        if live {
            for player in &mut players {
                let state = input.bytes()?;
                if !state.is_empty() {
                    player.manager = Some(manager::decode(state)?);
                }
            }
            if changed && players.iter().all(|p| !p.changes.any()) {
                return Err("missing AI seat changes");
            }
            if !changed && dormant && players.iter().all(|p| !p.units.is_empty()) {
                return Err("missing dormant AI seat");
            }
            if !dormant && players.iter().all(|p| p.manager.is_none()) {
                return Err("empty AI manager extension");
            }
        }
        if !input.0.is_empty() {
            return Err("trailing AI checkpoint bytes");
        }
        replies.validate_players(players.iter().map(|p| (p.id, p.engine)))?;
        Ok(Self { seed, cursor, players, replies })
    }

    pub(super) fn matches_players(&self, ids: impl Iterator<Item = PlayerId>) -> bool {
        self.players.iter().map(|p| p.id).eq(ids)
    }

    /// Check the assignment before installing this checkpoint in a match
    /// whose scenario fixes the controller for a particular seat.
    pub fn engine(&self, id: PlayerId) -> Option<&'a [u8]> {
        self.players.iter().find(|p| p.id == id).map(|p| p.engine)
    }

    /// Install after the roster, before checking production reservations.
    /// Reapplying these values when the controllers start is idempotent.
    pub fn install_rules(&self, world: &mut World) -> Result<(), &'static str> {
        for p in &self.players {
            if let Some((id, cheat)) = p.changes.difficulty {
                if world.data().rules.game_options.difficulties.get(usize::from(id)).is_none() {
                    return Err("invalid AI difficulty");
                }
                let cp = world.computer_player_mut(p.id).ok_or("missing AI player")?;
                cp.objects.own_difficulty = Some(id);
                cp.fields.is_cheating = cheat;
            }
            let Some(snapshot) = &p.manager else { continue };
            let cp = world.computer_player_mut(p.id).ok_or("missing AI manager owner")?;
            if cp.fields.lists.is_none() {
                return Err("missing AI manager lists");
            }
            manager::apply(&mut cp.fields, snapshot);
        }
        Ok(())
    }

    /// Install after loading the roster, technology trees, terrain and units.
    /// The destination must be discarded after errors because terrain-dependent
    /// unit state is validated during installation. None selects a disconnected client.
    pub fn restore(self, store: &WorldStore, config: Option<ClientConfig>) -> Result<(), &'static str> {
        restore_controllers(store, None, Some(self), config)?;
        Ok(())
    }

    fn install_in(
        self,
        world: &mut World,
        config: Option<ClientConfig>,
    ) -> Result<Vec<next_game::StrategyLoad>, &'static str> {
        let config = config.unwrap_or_else(|| ClientConfig {
            url: String::new(),
            key: String::new(),
            model: String::new(),
            enabled: false,
            timeout_s: 20,
            think: false,
            max_tokens: 300,
            temperature: 80,
            extra: String::new(),
        });
        let installed = fresh_controllers(world)?;
        if !self.matches_players(installed.iter().map(|(id, _)| *id)) {
            return Err("AI checkpoint roster mismatch");
        }
        let holds = Centers::plan(world, self.players.iter().filter_map(|p| p.defense.as_ref().map(|d| &d.centers)))?;
        for p in &self.players {
            let cp = world.computer_player(p.id).ok_or("missing AI controller")?;
            if p.units.is_empty() && activity(&cp.fields) != p.changes.missing_activity {
                return Err("missing AI unit state");
            }
            let lists = cp.fields.lists.as_ref();
            if lists.is_some_and(|l| !l.centers.is_empty())
                || (lists.is_none() && p.defense.as_ref().is_some_and(|d| !d.centers.empty()))
            {
                return Err("AI centers require fresh lists");
            }
        }
        for (&key, count) in &holds {
            world.units().holders(key).and_then(|n| n.checked_add(*count)).ok_or("AI center reference overflow")?;
        }
        self.install_rules(world)?;
        schedule::restore_installed_players(world, self.cursor)?;
        for p in &self.players {
            if !p.units.is_empty() && !units_bind::checkpoint::restore(world, p.id, p.units) {
                return Err("invalid AI unit state");
            }
        }
        self.replies.restore(world, config)?;
        // Opening a script runs its module before loading the saved RNG
        // stream. Never infer that initial seed from a later player draw.
        if let Some(seed) = self.seed {
            world.set_ai_seed(seed);
        }
        for (key, count) in holds {
            for _ in 0..count {
                world.units_mut().add_holder(key).expect("validated AI center target");
            }
        }
        let mut loads = Vec::with_capacity(installed.len());
        for ((_, cp), p) in installed.into_iter().zip(self.players) {
            if let Some(defense) = p.defense {
                defense.restore(world, p.id)?;
            }
            loads.push(next_game::install_strategy(world, cp, p.engine, p.strategy, p.strategy_len));
        }
        Ok(loads)
    }
}

/// Restore the manager before binding computer seats. Do not emit load
/// traces until all controllers have been installed and the world released.
pub(super) fn restore_controllers(
    store: &WorldStore,
    round: Option<&[u8]>,
    ai: Option<AiCheckpoint<'_>>,
    config: Option<ClientConfig>,
) -> Result<Option<OfflineRound>, &'static str> {
    if round.is_none() && ai.is_none() {
        return Ok(None);
    }
    let (round, loads) = store.update(|world| -> Result<_, &'static str> {
        let round = round.map(|bytes| OfflineRound::restore(world, bytes)).transpose()?;
        let loads = ai.map(|ai| ai.install_in(world, config)).transpose()?.unwrap_or_default();
        Ok((round, loads))
    })?;
    for load in loads {
        load.report(store);
    }
    Ok(round)
}
