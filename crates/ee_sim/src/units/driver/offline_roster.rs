//! Portable starting seats for an unpublished match. The roster covers
//! controller inputs, the player's scalar ledger and team ordering. Units,
//! technology trees, script state, schedules and the turn are separate.
//! EERS stores little-endian fields, never group, AI or player addresses.
//! Version 8 adds player alerts, including attack sight expiry.
//! Version 7 adds per-seat names, colors, visibility and statistics.
//! Version 6 adds the ordered class improvement queues and active timers.
//! Version 5 allows Gaia and a reserved server slot with the version 4 layout.
//! Version 4 preserves command mode, damage history and production counts.
//! Version 3 adds player modifiers for scenarios, civilizations and commands.
//! Version 2 adds the next unit number. Version 1 starts every seat at zero.
#[path = "offline_alerts.rs"]
mod alerts;
#[path = "offline_identity.rs"]
mod identity;
use super::sections::Reader;
use crate::{
    app::teams_ffi,
    cp::placement::EeCpPlacementObj,
    game_ids::EEImprovementKind,
    ids::{ClassId, NetSlot, PlayerId},
    units::player_kind::EeUnitsPlayerKindTag as Kind,
    world::{
        player_fields::{EeUnitsPlayerSaved, EeUnitsQueued},
        Player, WorldView,
    },
    World,
};
pub use alerts::SeatAlerts;
pub use identity::SeatIdentity;
use std::sync::Arc;

const MAGIC: &[u8] = b"EERS\x01";
const WITH_ALERTS: &[u8] = b"EERS\x08";
const WITH_IDENTITY: &[u8] = b"EERS\x07";
/// The server's slot in a saved seat.
const SLOT_SERVER: u8 = NetSlot::Host.raw();

const WITH_IMPROVEMENTS: &[u8] = b"EERS\x06";
const WITH_NATIVE_SEATS: &[u8] = b"EERS\x05";
const WITH_ACTIVITY: &[u8] = b"EERS\x04";
const WITH_MODIFIERS: &[u8] = b"EERS\x03";
const WITH_CURSORS: &[u8] = b"EERS\x02";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ComputerSeat {
    pub difficulty: u32,
    pub started: bool,
    pub active: bool,
    pub population_cap: i32,
    pub next_population_time: i32,
}

/// Mutable player rules outside the stock ledger. Technology definitions
/// are installed separately, without applying their effects a second time.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerModifiers {
    pub conversion_factor: f32,
    pub tribute_fee: f32,
    pub population_bonus: i32,
    pub share_bonus: i32,
    pub hero_limit: i32,
    pub mining_limit: i32,
    pub area_conversion: bool,
    pub player_flag: bool,
    pub instant_build: bool,
    pub jit_manufacturing: bool,
}

/// Per-seat gameplay state that cannot be inferred from a list of surviving
/// units. The order codec separately rebuilds live attack reference counts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SeatActivity {
    pub shift_mode: bool,
    pub heroes: i32,
    pub heroes_in_production: i32,
    pub teleporters: i32,
    pub damage_from: [i32; 17],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    pub id: PlayerId,
    /// Transport slot, independent of the player ID. 0xfe is the server and 0xff means unassigned.
    pub slot: u8,
    /// The low 24 bits of the next unit ID, independent of surviving units.
    pub next_unit: u32,
    pub computer: Option<ComputerSeat>,
    pub observer: bool,
    pub sees_all: bool,
    pub heals_units: bool,
    pub modifiers: PlayerModifiers,
    pub activity: SeatActivity,
    pub saved: EeUnitsPlayerSaved,
    pub improvements: EeUnitsQueued,
    pub identity: SeatIdentity,
    /// Older rosters inherit the destination's initial alert list.
    pub alerts: Option<SeatAlerts>,
}

impl Seat {
    pub fn human(id: PlayerId) -> Self {
        Self {
            id,
            slot: id.raw(),
            next_unit: 0,
            computer: None,
            observer: false,
            sees_all: false,
            heals_units: false,
            modifiers: PlayerModifiers::default(),
            activity: SeatActivity::default(),
            saved: Default::default(),
            improvements: Default::default(),
            identity: SeatIdentity::default(),
            alerts: None,
        }
    }

    pub fn computer(id: PlayerId, ai: ComputerSeat) -> Self {
        Self { computer: Some(ai), ..Self::human(id) }
    }

    fn configure(&self, player: &mut Player) {
        let handle = player.key();
        player.rts.player_id = self.id;
        player.rts.slot = self.slot;
        player.rts.next_unique_id = self.next_unit;
        player.rts.sees_all = self.sees_all;
        player.rts.observer_mode = self.observer;
        player.saved = self.saved;
        self.identity.install(player);
        if let Some(alerts) = &self.alerts {
            alerts.install(player);
        }
        player.fields.queued.clone_from(&self.improvements);
        player.fields.heals_units = self.heals_units;
        player.fields.conversion_factor = self.modifiers.conversion_factor;
        player.fields.tribute_fee = self.modifiers.tribute_fee;
        player.fields.population_limit_bonus = self.modifiers.population_bonus;
        player.fields.share_bonus = self.modifiers.share_bonus;
        player.fields.hero_limit = self.modifiers.hero_limit;
        player.fields.mining_limit = self.modifiers.mining_limit;
        player.fields.area_conversion = self.modifiers.area_conversion;
        player.fields.bb44 = self.modifiers.player_flag;
        player.fields.instant_build = self.modifiers.instant_build;
        player.fields.jit_manufacturing = self.modifiers.jit_manufacturing;
        player.fields.shift_mode = self.activity.shift_mode;
        player.fields.num_heroes = self.activity.heroes;
        player.fields.num_heroes_in_production = self.activity.heroes_in_production;
        player.fields.num_teleporters = self.activity.teleporters;
        player.fields.damage_from = self.activity.damage_from;
        player.lists.get_or_insert_with(Default::default);
        if let Some(ai) = self.computer {
            player.kind.kind = Kind::Computer;
            player.objects.computer_player = handle;
            let cp = player.computer_mut().expect("new computer");
            cp.fields.difficulty = ai.difficulty;
            cp.fields.is_started = ai.started;
            cp.fields.active = ai.active;
            cp.fields.lists = Some(Box::default());
            cp.fields.population_cap = ai.population_cap;
            cp.fields.next_population_time = ai.next_population_time;
            cp.objects.placement = Some(Arc::new(EeCpPlacementObj::new(handle.expect("registered player"))));
        } else {
            player.kind.kind = Kind::Human;
            player.objects.human_player = handle;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Roster {
    /// Ascending player IDs determine group allocation order. Native matches
    /// include Gaia at ID zero before the playable seats.
    pub seats: Vec<Seat>,
    /// Preserve both team and member order. One player can belong to
    /// multiple alliances, but cannot appear twice in a single team.
    pub teams: Vec<Vec<PlayerId>>,
}

impl Roster {
    fn validate(&self) -> Result<(), &'static str> {
        if self.seats.is_empty() || self.teams.len() > u8::MAX as usize {
            return Err("invalid roster size");
        }
        let mut previous = None;
        let mut server = false;
        let mut slots = [false; PlayerId::MAX_SLOTS];
        for seat in &self.seats {
            if previous.is_some_and(|id| seat.id.raw() <= id) {
                return Err("expected increasing player IDs");
            }
            previous = Some(seat.id.raw());
            seat.improvements.validate_saved()?;
            seat.identity.validate()?;
            if let Some(alerts) = &seat.alerts {
                alerts.validate()?;
            }
            if seat.next_unit > 0xff_ffff {
                return Err("invalid next unit number");
            }
            if seat.slot == SLOT_SERVER {
                if std::mem::replace(&mut server, true) {
                    return Err("duplicate server slot");
                }
            } else if seat.slot != u8::MAX {
                let used = slots.get_mut(usize::from(seat.slot)).ok_or("invalid lobby slot")?;
                if std::mem::replace(used, true) {
                    return Err("duplicate lobby slot");
                }
            }
            if !seat.modifiers.tribute_fee.is_finite()
                || !seat.modifiers.conversion_factor.is_finite()
                || !seat.saved.heal_timer.is_finite()
                || !seat.saved.high_ground_bonus.is_finite()
            {
                return Err("nonfinite player input");
            }
        }
        for team in &self.teams {
            let mut seen = [false; PlayerId::MAX_SLOTS];
            for &id in team {
                if seen[id.index()] || !self.seats.iter().any(|s| s.id == id) {
                    return Err("invalid team membership");
                }
                seen[id.index()] = true;
            }
        }
        Ok(())
    }

    /// Install on an empty player table before restoring other subsystems.
    pub fn install(&self, world: &mut World) -> Result<(), &'static str> {
        self.install_in(world, None, None)
    }

    /// A unit loader may already own one human player. Keep that allocation,
    /// its unit links, groups and technology tree. Replace its roster fields
    /// (including the ledger) with the supplied data.
    pub fn install_with_human(&self, world: &mut World, id: PlayerId) -> Result<(), &'static str> {
        self.install_in(world, Some(id), None)
    }

    /// Construct per-seat research trees and class tables on an unpublished
    /// world built from the native catalogs. Discard the world on failure.
    pub(super) fn install_catalog(&self, world: &mut World, difficulty: u32) -> Result<(), &'static str> {
        use crate::world::outputs::{Output, PlayerAlert};
        if world.has_outputs() || world.tech().existing_global_tree().is_none() || world.unit_classes().is_empty() {
            return Err("missing or busy player catalog");
        }
        if self.seats.iter().any(|s| s.computer.is_some())
            && (world.data().cp_behaviors[4].index != 4
                || world.data().rules.game_options.difficulties.get(difficulty as usize).is_none())
        {
            return Err("missing controller definitions");
        }
        self.install_in(world, None, Some(difficulty))?;
        if world
            .take_outputs()
            .unwrap_or_default()
            .iter()
            .any(|event| !matches!(event, Output::PlayerAlert(PlayerAlert::Open(_))))
        {
            return Err("unexpected player setup output");
        }
        let seats: Vec<_> = self.seats.iter().filter_map(|s| world.player_key(s.id)).collect();
        crate::units::player_diplomacy::restore_shared_sight(world, &seats);
        Ok(())
    }

    fn install_in(
        &self,
        world: &mut World,
        existing: Option<PlayerId>,
        catalog: Option<u32>,
    ) -> Result<(), &'static str> {
        self.validate()?;
        if WorldView::from_world(world).is_some() || teams_ffi::count_in(world) != 0 {
            return Err("expected unpublished world without teams");
        }
        for i in 0..PlayerId::MAX_SLOTS {
            let id = PlayerId::from_index(i).unwrap();
            if Some(id) == existing {
                let p = world.player(id).ok_or("missing existing human")?;
                if p.player_id() != id
                    || p.events.deferred.is_some()
                    || p.is_computer()
                    || p.computer().is_some()
                    || p.objects.computer_player.is_some()
                    || !self.seats.iter().any(|s| s.id == id && s.computer.is_none())
                {
                    return Err("incompatible existing human");
                }
            } else if world.player_key(id).is_some() {
                return Err("occupied player slot");
            }
        }
        for seat in &self.seats {
            if let Some(difficulty) = catalog {
                use crate::units::player_body::{game::Construction, InstallPlayer, NewKind, TreeBinding};
                let mut player = Box::new(Player::new());
                player.rts.player_id = seat.id;
                player.rts.slot = u8::MAX;
                let kind = if seat.computer.is_some() { NewKind::Computer } else { NewKind::Human };
                let handle = Construction::new(player, kind, false).stage_native(world, difficulty)?;
                let (old, _) = InstallPlayer { slot: Some(seat.id), handle: Some(handle), binding: TreeBinding::Bind }
                    .install(world);
                if old.is_some() {
                    return Err("duplicate catalog player");
                }
            } else if Some(seat.id) != existing {
                let player = if seat.computer.is_some() { Player::new_computer() } else { Player::new() };
                world.set_player(seat.id, Box::new(player));
            }
            seat.configure(world.player_mut(seat.id).unwrap());
            if catalog.is_none() {
                world.initialize_player_groups(seat.id);
            } else {
                if let Some(player) = world.player_key(seat.id) {
                    crate::units::players::load_stances(
                        world,
                        player,
                        seat.saved.enemies,
                        seat.saved.send_chat_message,
                    );
                }
            }
        }
        for (index, team) in self.teams.iter().enumerate() {
            teams_ffi::set_team_in(world, index, team);
        }
        Ok(())
    }

    /// Project just the portable roster fields from the active session.
    pub fn capture(world: &World) -> Result<Self, &'static str> {
        if WorldView::from_world(world).is_some() {
            return Err("expected unpublished world");
        }
        let mut seats = Vec::new();
        for (id, p) in world.players() {
            if p.player_id() != id {
                return Err("mismatched player ID");
            }
            let computer = match (p.kind.kind, p.computer()) {
                (Kind::Human, None) => None,
                (Kind::Computer, Some(cp)) => Some(ComputerSeat {
                    difficulty: cp.fields.difficulty,
                    started: cp.fields.is_started,
                    active: cp.fields.active,
                    population_cap: cp.fields.population_cap,
                    next_population_time: cp.fields.next_population_time,
                }),
                _ => return Err("missing player controller"),
            };
            seats.push(Seat {
                id,
                slot: p.rts.slot,
                next_unit: p.rts.next_unique_id,
                computer,
                observer: p.rts.observer_mode,
                sees_all: p.rts.sees_all,
                heals_units: p.fields.heals_units,
                modifiers: PlayerModifiers {
                    conversion_factor: p.fields.conversion_factor,
                    tribute_fee: p.fields.tribute_fee,
                    population_bonus: p.fields.population_limit_bonus,
                    share_bonus: p.fields.share_bonus,
                    hero_limit: p.fields.hero_limit,
                    mining_limit: p.fields.mining_limit,
                    area_conversion: p.fields.area_conversion,
                    player_flag: p.fields.bb44,
                    instant_build: p.fields.instant_build,
                    jit_manufacturing: p.fields.jit_manufacturing,
                },
                activity: SeatActivity {
                    shift_mode: p.fields.shift_mode,
                    heroes: p.fields.num_heroes,
                    heroes_in_production: p.fields.num_heroes_in_production,
                    teleporters: p.fields.num_teleporters,
                    damage_from: p.fields.damage_from,
                },
                saved: p.saved,
                improvements: p.fields.queued.clone(),
                identity: SeatIdentity::capture(p),
                alerts: SeatAlerts::capture(p)?,
            });
        }
        let teams = teams_ffi::all_in(world).clone();
        let roster = Self { seats, teams };
        roster.validate()?;
        Ok(roster)
    }

    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        self.validate()?;
        // Preserve negative zero even when all other modifiers are zero.
        let initial = SeatIdentity::default();
        let alerts = self.seats.iter().any(|seat| seat.alerts.is_some());
        let identity = alerts || self.seats.iter().any(|seat| seat.identity != initial);
        let improvements = identity || self.seats.iter().any(|seat| !seat.improvements.map.is_empty());
        let native = improvements || self.seats.iter().any(|seat| seat.id.raw() == 0 || seat.slot == SLOT_SERVER);
        let activity = native || self.seats.iter().any(|seat| seat.activity != SeatActivity::default());
        let modifiers = activity
            || self.seats.iter().any(|seat| {
                seat.modifiers != PlayerModifiers::default()
                    || seat.modifiers.tribute_fee.is_sign_negative()
                    || seat.modifiers.conversion_factor.is_sign_negative()
            });
        let cursors = modifiers || self.seats.iter().any(|seat| seat.next_unit != 0);
        let mut out = if alerts {
            WITH_ALERTS
        } else if identity {
            WITH_IDENTITY
        } else if improvements {
            WITH_IMPROVEMENTS
        } else if native {
            WITH_NATIVE_SEATS
        } else if activity {
            WITH_ACTIVITY
        } else if modifiers {
            WITH_MODIFIERS
        } else if cursors {
            WITH_CURSORS
        } else {
            MAGIC
        }
        .to_vec();
        out.push(self.seats.len() as u8);
        for seat in &self.seats {
            out.extend([
                seat.id.raw(),
                seat.slot,
                seat.observer.into(),
                seat.sees_all.into(),
                seat.heals_units.into(),
                seat.computer.is_some().into(),
            ]);
            if let Some(ai) = seat.computer {
                out.extend(ai.difficulty.to_le_bytes());
                out.extend([u8::from(ai.started), u8::from(ai.active)]);
                out.extend(ai.population_cap.to_le_bytes());
                out.extend(ai.next_population_time.to_le_bytes());
            }
            if cursors {
                out.extend(seat.next_unit.to_le_bytes());
            }
            if modifiers {
                out.extend(seat.modifiers.conversion_factor.to_le_bytes());
                out.extend(seat.modifiers.tribute_fee.to_le_bytes());
                out.extend(seat.modifiers.population_bonus.to_le_bytes());
                out.extend(seat.modifiers.share_bonus.to_le_bytes());
                out.extend(seat.modifiers.hero_limit.to_le_bytes());
                out.extend(seat.modifiers.mining_limit.to_le_bytes());
                out.push(seat.modifiers.area_conversion.into());
                out.push(seat.modifiers.player_flag.into());
                out.push(seat.modifiers.instant_build.into());
                out.push(seat.modifiers.jit_manufacturing.into());
            }
            if activity {
                let a = seat.activity;
                out.push(a.shift_mode.into());
                for word in [a.heroes, a.heroes_in_production, a.teleporters].into_iter().chain(a.damage_from) {
                    out.extend(word.to_le_bytes());
                }
            }
            write_ledger(&mut out, &seat.saved);
            if improvements {
                out.extend((seat.improvements.map.len() as u32).to_le_bytes());
                for (&class, (timer, orders)) in &seat.improvements.map {
                    out.extend(class.raw().to_le_bytes());
                    out.extend(timer.to_le_bytes());
                    let count = u32::try_from(orders.len()).map_err(|_| "oversized improvement queue")?;
                    out.extend(count.to_le_bytes());
                    out.extend(orders.iter().map(|&kind| kind as u8));
                }
            }
            if identity {
                seat.identity.write(&mut out, &initial)?;
            }
            if alerts {
                out.push(seat.alerts.is_some().into());
                if let Some(list) = &seat.alerts {
                    list.write(&mut out);
                }
            }
        }
        out.push(self.teams.len() as u8);
        for team in &self.teams {
            out.push(team.len() as u8);
            out.extend(team.iter().map(|id| id.raw()));
        }
        Ok(out)
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let alerts = bytes.starts_with(WITH_ALERTS);
        let identity = alerts || bytes.starts_with(WITH_IDENTITY);
        let improvements = identity || bytes.starts_with(WITH_IMPROVEMENTS);
        let native = improvements || bytes.starts_with(WITH_NATIVE_SEATS);
        let activity = native || bytes.starts_with(WITH_ACTIVITY);
        let modifiers = activity || bytes.starts_with(WITH_MODIFIERS);
        let cursors = modifiers || bytes.starts_with(WITH_CURSORS);
        let magic = if alerts {
            WITH_ALERTS
        } else if identity {
            WITH_IDENTITY
        } else if improvements {
            WITH_IMPROVEMENTS
        } else if native {
            WITH_NATIVE_SEATS
        } else if activity {
            WITH_ACTIVITY
        } else if modifiers {
            WITH_MODIFIERS
        } else if cursors {
            WITH_CURSORS
        } else {
            MAGIC
        };
        let mut input = Reader(bytes.strip_prefix(magic).ok_or("unknown roster")?);
        let [count] = input.read()?;
        if usize::from(count) > PlayerId::MAX_SLOTS {
            return Err("invalid seat count");
        }
        let mut seats = Vec::new();
        for _ in 0..count {
            let [id, slot] = input.read()?;
            if !native && (id == 0 || slot == SLOT_SERVER) {
                return Err("unexpected native seat in legacy roster");
            }
            let id = PlayerId::new(id).ok_or("invalid player ID")?;
            let observer = flag(&mut input)?;
            let sees_all = flag(&mut input)?;
            let heals_units = flag(&mut input)?;
            let computer = if flag(&mut input)? {
                Some(ComputerSeat {
                    difficulty: u32::from_le_bytes(input.read()?),
                    started: flag(&mut input)?,
                    active: flag(&mut input)?,
                    population_cap: i32::from_le_bytes(input.read()?),
                    next_population_time: i32::from_le_bytes(input.read()?),
                })
            } else {
                None
            };
            let next_unit = if cursors { u32::from_le_bytes(input.read()?) } else { 0 };
            seats.push(Seat {
                id,
                slot,
                next_unit,
                computer,
                observer,
                sees_all,
                heals_units,
                modifiers: if modifiers {
                    PlayerModifiers {
                        conversion_factor: f32::from_le_bytes(input.read()?),
                        tribute_fee: f32::from_le_bytes(input.read()?),
                        population_bonus: i32::from_le_bytes(input.read()?),
                        share_bonus: i32::from_le_bytes(input.read()?),
                        hero_limit: i32::from_le_bytes(input.read()?),
                        mining_limit: i32::from_le_bytes(input.read()?),
                        area_conversion: flag(&mut input)?,
                        player_flag: flag(&mut input)?,
                        instant_build: flag(&mut input)?,
                        jit_manufacturing: flag(&mut input)?,
                    }
                } else {
                    PlayerModifiers::default()
                },
                activity: if activity {
                    let mut a = SeatActivity {
                        shift_mode: flag(&mut input)?,
                        heroes: i32::from_le_bytes(input.read()?),
                        heroes_in_production: i32::from_le_bytes(input.read()?),
                        teleporters: i32::from_le_bytes(input.read()?),
                        ..Default::default()
                    };
                    for damage in &mut a.damage_from {
                        *damage = i32::from_le_bytes(input.read()?);
                    }
                    a
                } else {
                    SeatActivity::default()
                },
                saved: read_ledger(&mut input)?,
                improvements: if improvements { read_improvements(&mut input)? } else { Default::default() },
                identity: if identity { SeatIdentity::read(&mut input)? } else { SeatIdentity::default() },
                alerts: if alerts && flag(&mut input)? { Some(SeatAlerts::read(&mut input)?) } else { None },
            });
        }
        let [count] = input.read()?;
        let mut teams = Vec::new();
        for _ in 0..count {
            let [len] = input.read()?;
            if usize::from(len) > seats.len() {
                return Err("invalid team size");
            }
            let mut members = Vec::new();
            for _ in 0..len {
                members.push(PlayerId::new(input.read::<1>()?[0]).ok_or("invalid team member")?);
            }
            teams.push(members);
        }
        if !input.0.is_empty() {
            return Err("trailing roster bytes");
        }
        let roster = Self { seats, teams };
        roster.validate()?;
        Ok(roster)
    }
}

fn read_improvements(input: &mut Reader<'_>) -> Result<EeUnitsQueued, &'static str> {
    let count = u32::from_le_bytes(input.read()?);
    if count > u32::from(u16::MAX) + 1 || count as usize > input.0.len() / 10 {
        return Err("invalid improvement class count");
    }
    let mut queued = EeUnitsQueued::default();
    for _ in 0..count {
        let class = ClassId::new(u16::from_le_bytes(input.read()?));
        if queued.map.last_key_value().is_some_and(|(&last, _)| class <= last) {
            return Err("unordered improvement classes");
        }
        let timer = f32::from_le_bytes(input.read()?);
        let orders: Option<_> = input.bytes()?.iter().map(|&kind| EEImprovementKind::from_id(kind.into())).collect();
        queued.map.insert(class, (timer, orders.ok_or("invalid improvement queue")?));
    }
    Ok(queued)
}

fn flag(input: &mut Reader<'_>) -> Result<bool, &'static str> {
    match input.read()? {
        [0] => Ok(false),
        [1] => Ok(true),
        _ => Err("invalid roster flag"),
    }
}
fn write_ledger(out: &mut Vec<u8>, saved: &EeUnitsPlayerSaved) {
    out.extend(saved.scenario_variables.into_iter().flat_map(u32::to_le_bytes));
    out.extend(saved.enemies.into_iter().flat_map(u32::to_le_bytes));
    out.extend(saved.tributes.into_iter().flat_map(u32::to_le_bytes));
    out.extend(saved.chat_type.to_le_bytes());
    out.extend(saved.combat_state.to_le_bytes());
    out.extend(saved.game_result.to_le_bytes());
    out.extend(saved.free_unit_counter.to_le_bytes());
    out.extend(saved.free_unit_interval.to_le_bytes());
    out.extend(saved.resource_caps.into_iter().flat_map(i32::to_le_bytes));
    out.extend(saved.pop_limit.to_le_bytes());
    out.extend(saved.population_count.to_le_bytes());
    out.extend(saved.end_of_game_count.to_le_bytes());
    out.extend(saved.num_capitols.to_le_bytes());
    out.extend(saved.resource_trade.into_iter().flat_map(i32::to_le_bytes));
    out.extend(saved.insurance_refunds.into_iter().flat_map(i32::to_le_bytes));
    out.extend(saved.num_vital_buildings.to_le_bytes());
    out.extend(saved.high_ground_bonus.to_le_bytes());
    out.extend(saved.heal_timer.to_le_bytes());
    out.extend(saved.send_chat_message.map(u8::from));
    out.push(u8::from(saved.shared_los));
    out.push(u8::from(saved.disconnected));
    out.push(u8::from(saved.civilization_locked));
    out.push(u8::from(saved.civilization_chosen));
    out.push(u8::from(saved.civ_upgrades_purchased));
}

fn read_ledger(input: &mut Reader<'_>) -> Result<EeUnitsPlayerSaved, &'static str> {
    fn array<T: Default + Copy, const N: usize>(
        mut read: impl FnMut() -> Result<T, &'static str>,
    ) -> Result<[T; N], &'static str> {
        let mut values = [T::default(); N];
        for value in &mut values {
            *value = read()?;
        }
        Ok(values)
    }
    Ok(EeUnitsPlayerSaved {
        scenario_variables: array(|| input.read().map(u32::from_le_bytes))?,
        enemies: array(|| input.read().map(u32::from_le_bytes))?,
        tributes: array(|| input.read().map(u32::from_le_bytes))?,
        chat_type: input.read().map(u32::from_le_bytes)?,
        combat_state: input.read().map(u32::from_le_bytes)?,
        game_result: input.read().map(u32::from_le_bytes)?,
        free_unit_counter: input.read().map(u32::from_le_bytes)?,
        free_unit_interval: input.read().map(u32::from_le_bytes)?,
        resource_caps: array(|| input.read().map(i32::from_le_bytes))?,
        pop_limit: input.read().map(i32::from_le_bytes)?,
        population_count: input.read().map(i32::from_le_bytes)?,
        end_of_game_count: input.read().map(i32::from_le_bytes)?,
        num_capitols: input.read().map(i32::from_le_bytes)?,
        resource_trade: array(|| input.read().map(i32::from_le_bytes))?,
        insurance_refunds: array(|| input.read().map(i32::from_le_bytes))?,
        num_vital_buildings: input.read().map(i32::from_le_bytes)?,
        high_ground_bonus: input.read().map(f32::from_le_bytes)?,
        heal_timer: input.read().map(f32::from_le_bytes)?,
        send_chat_message: array(|| flag(input))?,
        shared_los: flag(input)?,
        disconnected: flag(input)?,
        civilization_locked: flag(input)?,
        civilization_chosen: flag(input)?,
        civ_upgrades_purchased: flag(input)?,
    })
}
