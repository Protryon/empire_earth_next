//! Mutable properties of ordinary, ambient and idle complex units in an installed match.
//! Empty seats can rebuild rosters on matching terrain. The destination supplies classes and upgrades. Validate
//! them by saved IDs before changing any unit. Complex units must be self-linked,
//! classed and idle or running a supported ambient, land citizen or land transport action.
//! Completed routes and owned queue timers are portable.
//! Full archives support movement, attack-ground, attack-unit, healing, gathering,
//! build/repair, boarding and transport unload orders.
//! Complete rosters also preserve acyclic nested cargo and off-map passenger records.
//! Local, network and hot-key groups preserve selection order and formation sharing.
//! Group checkpoints preserve running and pending orders, reservations and
//! the finished list through the removal pass. Group path requests require
//! the full match turn, as do generated and affecting area links and heal
//! emitters. Conversion and fire graphic handles remain unsupported.
//! Full archives retain pooled slot ownership and the free lists used by later creations.
//! Aircraft and airports require the matching controller slots on
//! their destination seat. Their weight is charged once during installation.
mod airports;
use crate::game_ids::ResourceType;
use crate::unit_ids::EEUnitCategory;
use airports::Airports;
use ee_data::known;
mod flight;
mod group_lists;
mod group_order;

mod attack_history;
mod attacks;
mod selections;
use selections::Selections;
mod cargo;
use cargo::Cargo;
mod patrol_goal;
mod patrols;
use patrol_goal::PatrolGoal;
use patrols::Patrols;
mod construction;
mod gather;
mod manifest;
mod queued;
use queued::{CountScope, QueuedGoals};
mod resources;
use resources::Resources;

mod active;
mod launches;
use launches::Launches;
mod sites;
use sites::Sites;
mod citizens;
use citizens::Citizens;
mod held;
use held::Held;
mod parts;
use parts::Parts;
mod herds;
use herds::Herds;
mod contacts;
mod models;
mod moving_parts;
use active::Activity;
use contacts::Contacts;

mod codec;
mod install;
mod lifetime;
mod roster;

mod ambient;

mod worker;

mod orders;

mod production;

#[path = "offline_idle.rs"]
mod idle;
use idle::Idle;

mod placement;
use placement::Placement;

use crate::{
    ids::{ClassId, PlayerId, SavedUnitId, UnitId},
    units::kinds::ObjectKind,
    world::{
        unit::{pool_checkpoint::PoolCheckpoint, UnitLife, UnitsById},
        WorldView,
    },
    World,
};
use ee_base::{
    fs::{FsFile, FsWrite, MemoryBuffer},
    math::types::GeTransformation,
};
use std::collections::{BTreeMap, BTreeSet};

// Rows with orbitals or wheels add angles in the shared model's traversal order.
const MOVING_PARTS: u32 = u32::from_le_bytes(*b"EUMV");
const AIRPORTS: u32 = u32::from_le_bytes(*b"EEUV");
// Pending tile search identities only. The turn owns both walker
// references and the complete search frontier, even under installed weather.
const WALKERS: u32 = u32::from_le_bytes(*b"EEUW");
const LAUNCHES: u32 = u32::from_le_bytes(*b"EEUP");
const HELD: u32 = u32::from_le_bytes(*b"EEUR");
const SITES: u32 = u32::from_le_bytes(*b"EUSI");
const CITIZENS: u32 = u32::from_le_bytes(*b"EEUM");
const PARTS: u32 = u32::from_le_bytes(*b"EEUL");
const HERDS: u32 = u32::from_le_bytes(*b"EEUK");
const MODELS: u32 = u32::from_le_bytes(*b"EEUG");
const CONTACTS: u32 = u32::from_le_bytes(*b"EEUF");
const MAGIC: u32 = u32::from_le_bytes(*b"EEU1");
const MIXED: u32 = u32::from_le_bytes(*b"EEU2");
const PLACED: u32 = u32::from_le_bytes(*b"EEU3");
// EEU4 marks tile membership independently on each x-chain node.
// EEU3 still requires every chain node to be present on its tile.
const CHAIN: u32 = u32::from_le_bytes(*b"EEU4");
// EEU5 prefixes the unchanged unit payload and appends the three active lists.
const ACTIVE: u32 = u32::from_le_bytes(*b"EEU5");
// EEU6 appends the logical goal counter and queue contents without arena keys.
const LOCATIONS: u32 = u32::from_le_bytes(*b"EEU6");
// EEU7 adds per-order kind tags for queues containing more than location orders.
const TAGGED_GOALS: u32 = u32::from_le_bytes(*b"EEU7");
// EEU8 preserves the inner version and appends cargo after all goal records.
const CARGO: u32 = u32::from_le_bytes(*b"EEU8");
// EEU9 prefixes the existing payload when the fixed selection slots have changed.
const SELECTIONS: u32 = u32::from_le_bytes(*b"EEU9");
// EEUA extends the selection section with running and pending orders.
const GROUPS: u32 = u32::from_le_bytes(*b"EEUA");
// EEUB carries the complex-unit allocation mode and contact-location pool.
const POOL: u32 = u32::from_le_bytes(*b"EEUB");
// EEUC stores the shared routes once, after the nested unit payload.
const PATROLS: u32 = u32::from_le_bytes(*b"EEUC");
// EEUD adds sparse status rows including optional morale and calamity fields.
const STATUS: u32 = u32::from_le_bytes(*b"EEUD");
// EEUE separates tile-only actors from the x chain and permits multi-tile footprints.
const FOOTPRINTS: u32 = u32::from_le_bytes(*b"EEUE");
// EEUH retains building widths for region validation without a class table.
const REGION_FOOTPRINTS: u32 = u32::from_le_bytes(*b"EEUH");
const ALL: u8 = u8::MAX;
const ROSTER: u8 = ALL - 1;
const WITH_FLIGHT: u8 = 128;
const DETACHED_FROM_AI: u8 = 64;
// Optional tail of a complex record. Space units accumulate recoil after
// each eligible shot. Preserve all existing zero-roll encodings.
const WITH_ROLL: u8 = 4;
const WITH_EXTENSION: u8 = 32;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Class {
    id: ClassId,
    kind: ClassId,
    category: EEUnitCategory,
    max_hp: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding {
    owner: PlayerId,
    class: Option<Class>,
    previous: Option<SavedUnitId>,
    next: Option<SavedUnitId>,
    first: bool,
    last: bool,
    registered: bool,
    stored: bool,
    indexed: bool,
}

#[derive(Clone, Debug, PartialEq)]
struct Row {
    model: Option<models::Key>,
    angles: Option<Box<moving_parts::Angles>>,
    resources: Resources,
    idle: Option<Idle>,
    binding: Binding,
    tile: [i32; 2],
    valid: bool,
    node_freed: bool,
    dying: bool,
    retired: bool,
    ghost_tile: bool,
    hit_points: i32,
    resource: u32,
    amount: i32,
    location: GeTransformation,
    scale: f32,
    frame: u32,
}

/// Which units a match's archive holds.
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

#[derive(Clone, Debug, PartialEq)]
pub struct UnitArchive {
    past_attacks: attack_history::History,
    airports: Airports,
    walkers: BTreeSet<SavedUnitId>,
    launches: Launches,
    held: Held,
    sites: Sites,
    citizens: Citizens,
    parts: Parts,
    herds: Herds,
    contacts: Contacts,
    patrols: Patrols,
    pool: PoolCheckpoint,
    activity: Activity,
    queued: QueuedGoals,
    cargo: Cargo,
    selections: Selections,
    placement: Option<Placement>,
    player: Option<PlayerId>,
    roster_only: bool,
    rows: BTreeMap<SavedUnitId, Row>,
}

enum TurnLinks<'a> {
    Standalone,
    Capture,
    // Identity check between installing the units and installing the turn.
    BeforeRestore(&'a UnitArchive),
}

// Creation always allocates path points as complex units, even if the
// content describes their class as ambient. Match uc_create on both legs.
fn requires_complex_class(
    idle: Option<&Idle>,
    class: &crate::world::unit_class_fields::EeUnitsUnitClassFields,
) -> bool {
    class.unit_type != known::unit::PATHPOINT && idle.is_some_and(|cx| cx.ambient.is_none())
}

impl UnitArchive {
    /// Every arena entry must be supported. Use capture_player for a complete
    /// supported seat in a match with other kinds of units.
    pub fn capture(world: &World) -> Result<Self, &'static str> {
        Self::capture_scope(world, None, &UnitsById::read(world), false, &BTreeMap::new(), &[], TurnLinks::Standalone)
    }

    /// A placed seat must cover the entire placement chain. Independent
    /// seats can only be saved separately when their units are off the map.
    /// Update order and pending step queues require a full archive if they
    /// contain a unit owned by this seat.
    pub fn capture_player(world: &World, player: PlayerId) -> Result<Self, &'static str> {
        Self::capture_scope(
            world,
            Some(player),
            &UnitsById::read(world),
            false,
            &BTreeMap::new(),
            &[],
            TurnLinks::Standalone,
        )
    }

    pub(super) fn includes_image_source(&self, id: SavedUnitId) -> bool {
        self.player.is_none() && self.rows.contains_key(&id)
    }

    pub(super) fn pending_walkers(&self) -> Option<&BTreeSet<SavedUnitId>> {
        self.player.is_none().then_some(&self.walkers)
    }

    pub(super) fn covers_all_units(&self) -> bool {
        self.player.is_none() && !self.roster_only
    }

    pub fn player(&self) -> Option<PlayerId> {
        self.player
    }

    pub(super) fn check_roster(&self, roster: impl IntoIterator<Item = PlayerId>) -> Result<(), &'static str> {
        let mut seats = [false; PlayerId::MAX_SLOTS];
        for id in roster {
            seats[id.index()] = true;
        }
        if self.player.is_some_and(|id| !seats[id.index()])
            || self.rows.values().any(|r| !seats[r.binding.owner.index()])
            || self.past_attacks.seats().any(|id| !seats[id.index()])
            || self.herds.seats().any(|id| !seats[id.index()])
            || self.patrols.seats().any(|id| !seats[id.index()])
            || self.selections.seats().any(|id| !seats[id.index()])
        {
            return Err("ordinary unit seat missing from roster");
        }
        Ok(())
    }

    fn external_holders(
        ids: &UnitsById,
        sources: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<BTreeMap<UnitId, u32>, &'static str> {
        let mut holds = BTreeMap::new();
        for source in sources {
            let key = ids.resolve(source).map_err(|_| "missing match holder target")?;
            let count = holds.entry(key).or_insert(0u32);
            *count = count.checked_add(1).ok_or("too many match holders")?;
        }
        Ok(holds)
    }

    /// Count the other match sections' holds without duplicating their
    /// ownership in the unit payload.
    pub(super) fn capture_for_match(
        world: &World,
        scope: MatchUnits,
        projectiles: impl IntoIterator<Item = UnitId>,
        effects: impl IntoIterator<Item = SavedUnitId>,
        controllers: impl IntoIterator<Item = SavedUnitId>,
        mut images: Option<Vec<SavedUnitId>>,
    ) -> Result<Option<Self>, &'static str> {
        let (player, roster_only) = match scope {
            MatchUnits::All => (None, false),
            MatchUnits::Roster => (None, true),
            MatchUnits::Player(player) => (Some(player), false),
            MatchUnits::External => return Ok(None),
        };
        let ids = UnitsById::read(world);
        // A match installing terrain and units together can also defer
        // the last reference to a pending spell until turn restoration.
        let controllers = controllers.into_iter();
        let mut turn_holds = Self::external_holders(&ids, controllers.chain(images.iter().flatten().copied()))?;
        for key in projectiles {
            let count = turn_holds.entry(key).or_insert(0u32);
            *count = count.checked_add(1).ok_or("too many projectile holders")?;
        }
        if player.is_none() {
            for source in effects {
                if let Some(sources) = &mut images {
                    sources.push(source);
                }
                let key = ids.resolve(source).map_err(|_| "invalid effect owner")?;
                let count = turn_holds.entry(key).or_default();
                *count = count.checked_add(1).ok_or("too many effect holders")?;
            }
        }
        let links = if player.is_none() { TurnLinks::Capture } else { TurnLinks::Standalone };
        Self::capture_scope(world, player, &ids, roster_only, &turn_holds, images.as_deref().unwrap_or_default(), links)
            .map(Some)
    }

    fn capture_scope(
        world: &World,
        player: Option<PlayerId>,
        ids: &UnitsById,
        roster_only: bool,
        turn_holds: &BTreeMap<UnitId, u32>,
        sources: &[SavedUnitId],
        links: TurnLinks<'_>,
    ) -> Result<Self, &'static str> {
        if WorldView::from_world(world).is_some() || !world.fixups.is_empty() {
            return Err("expected an unpublished world without pending repairs");
        }
        if player.is_some_and(|id| world.player(id).is_none_or(|p| p.player_id() != id)) {
            return Err("missing unit seat");
        }
        let complete_turn = matches!(links, TurnLinks::Capture);
        let pending = if complete_turn {
            crate::astar::pm::land::pending_walkers(world).map_err(|_| "invalid pending search")?
        } else {
            BTreeMap::new()
        };
        let walkers = match links {
            TurnLinks::BeforeRestore(archive) => archive.walkers.clone(),
            _ => pending.keys().copied().collect(),
        };
        let activity = Activity::capture(world, player)?;
        let retained = activity.holders();
        let mut extra = BTreeMap::new();
        let mut rows = BTreeMap::new();
        let mut launches = Launches::default();
        let mut held = Held::default();
        let mut citizens = Citizens::default();
        let mut parts = Parts::default();
        let mut contacts = Contacts::default();
        let mut models = models::Catalog::default();
        // A partial archive has no effect section to rebuild the field.
        #[cfg(not(test))]
        let farms = if complete_turn { world.farm_models() } else { BTreeSet::new() };
        #[cfg(test)]
        let farms = BTreeSet::<UnitId>::new();
        let mut placed = std::collections::BTreeSet::new();
        let mut tile_only = Vec::new();
        for (key, entry) in world.units().entries() {
            if roster_only && Self::detached(world, entry) {
                continue;
            }
            let u = &entry.unit;
            let r = &u.rts;
            let id = SavedUnitId::new(r.unit_id);
            if player.is_some_and(|slot| r.player != Some(slot) && id.player() != Some(slot)) {
                continue;
            }
            let owner = r.player.ok_or("unowned unit")?;
            let seat = world.player(owner).ok_or("missing unit owner")?;
            if id.player() != Some(owner)
                || seat.player_id() != owner
                || ids.resolve(id) != Ok(key)
                || entry.saved_id.is_some_and(|s| s != id)
                || world.units().id_by_saved(id) != entry.saved_id.map(|_| key)
            {
                return Err("inconsistent unit ID");
            }
            let unit = u.key();
            let live = crate::units::ffi::UnitLookup::Live.resolve_in(world, id.raw());
            // A retained native ghost has only the lookup registration.
            // Its detached tile node is allocated, never in the x chain.
            let ghost = !r.is_valid && !r.in_unit_store && live == unit;
            let retired = ghost && r.is_queued_for_delete;
            if retired {
                let detached_node = if u.is_complex_alloc() {
                    u.tile_node == Some(Default::default()) && r.tile_node == Some(key)
                } else {
                    u.tile_node.is_none() && r.tile_node.is_none()
                };
                if !detached_node
                    || r.tile.is_none()
                    || seat.lists.as_deref().is_some_and(|lists| unit.is_some_and(|unit| lists.killed.contains(&unit)))
                {
                    return Err("invalid retired unit");
                }
            } else if ghost {
                if !u.is_complex_alloc() || u.tile_node != Some(Default::default()) || r.tile_node != Some(key) {
                    return Err("invalid retained ghost node");
                }
            } else if u.tile_node.is_some() {
                if r.tile_node != Some(key) {
                    return Err("inconsistent unit node");
                }
                placed.insert(id);
            } else if r.tile_node.is_some() {
                return Err("unattached unit node");
            } else if r.tile.is_some() {
                tile_only.push(id);
            }
            if let Some(pos) = r.tile {
                if r.tile_xy != Some([pos.x.into(), pos.y.into()]) {
                    return Err("inconsistent unit tile");
                }
            }
            // The x chain borrows the unit. Every occupied tile retains it.
            let holders = (u32::from(!ghost) + retained.get(&id).copied().unwrap_or_default())
                .checked_add(turn_holds.get(&key).copied().unwrap_or_default())
                .ok_or("too many unit holders")?;
            if entry.pooled && player.is_some()
                || entry.holders < holders
                || u.reference_count != entry.holders
                || (r.is_queued_for_delete && !retired)
                || r.is_editor_selected
                || u.pending_load_refs.is_some()
            {
                return Err("unsupported unit state");
            }
            if player.is_some() && (u.complex.previous_part.is_some() || u.complex.next_part.is_some()) {
                return Err("parts require a full unit archive");
            }
            launches.capture(world, ids, id, u)?;
            held.capture(world, ids, id, &u.complex)?;
            citizens.capture(world, ids, id, &u.complex.citizen_build_queue)?;
            parts.capture(world, ids, id, key, &u.complex)?;
            contacts.capture(world, ids, id, u)?;
            if entry.holders > holders || u.complex.num_attackers != 0 {
                extra.insert(id, (entry.holders - holders, u.complex.num_attackers));
            }
            let linked = |key: UnitId| {
                let other = world.units().get(key).ok_or("stale unit link")?;
                ids.saved(world, other.key()).map_err(|_| "unregistered unit link")
            };
            let idle = match (r.object_kind, u.is_complex_alloc(), u.unit.complex_unit) {
                (ObjectKind::Unit, false, None)
                    if u.complex == Default::default()
                        && u.waypoints.is_none()
                        && u.goal_queue_count() == 0
                        && u.owned_goal_queue(0).is_none() =>
                {
                    None
                }
                (ObjectKind::ComplexUnit, true, Some(root)) if root == key => {
                    let mut idle =
                        Idle::capture(world, u, u.complex.last_attacker.map(linked).transpose()?, complete_turn)?;
                    idle.status.ghost = ghost && !retired;
                    if u.hidden_flags.get()
                        != idle.worker.as_deref().map_or_else(Default::default, worker::Worker::hidden_flags)
                    {
                        return Err("unsupported unit visibility flags");
                    }
                    Some(idle)
                }
                _ => return Err("unsupported unit allocation or links"),
            };
            let model = &u.physical_model;
            let class = match u.unit.unit_class {
                Some(id) => {
                    let data = &world.class(id).ok_or("missing unit class")?.fields;
                    if requires_complex_class(idle.as_ref(), data) && data.is_complex == 0 {
                        return Err("wrong class for complex unit");
                    }
                    let max_hp = if let Some(stats) = u.unit.stats {
                        let upgrade = world.upgrade(stats).ok_or("unknown unit stats")?;
                        if upgrade.links.unit_class != Some(id) {
                            return Err("wrong unit stats class");
                        }
                        Some(upgrade.fields.max_hit_points)
                    } else {
                        None
                    };
                    Some(Class { id, kind: data.unit_type, category: data.category, max_hp })
                }
                None if u.unit.stats.is_none() => None,
                None => return Err("unit stats without a class"),
            };
            if live != u.key().filter(|_| r.in_unit_store || ghost)
                || world.unit_store.object_of(id.raw()) != r.in_unit_store.then(|| u.key()).flatten()
            {
                return Err("inconsistent live unit registration");
            }
            let binding = Binding {
                stored: r.in_unit_store,
                owner,
                class,
                previous: r.previous.map(linked).transpose()?,
                next: r.next.map(linked).transpose()?,
                first: seat.objects.first_unit == unit,
                last: seat.objects.last_unit == unit,
                registered: entry.saved_id.is_some(),
                indexed: crate::units::player_units::player_unit_in(world, seat.handle(), id.raw())
                    .and_then(|found| found.key())
                    == unit,
            };
            rows.insert(
                id,
                Row {
                    model: if model.built.is_some() && farms.contains(&key) {
                        None
                    } else {
                        models.capture(world, model)?
                    },
                    angles: moving_parts::Angles::capture(&mut models, world, u)?,
                    idle,
                    resources: Resources {
                        current: u.complex.gathered_resource.map(linked).transpose()?,
                        last: u.complex.last_resource.map(linked).transpose()?,
                    },
                    binding,
                    tile: r.tile_or_far(),
                    valid: r.is_valid,
                    node_freed: r.is_node_freed,
                    dying: entry.life == UnitLife::Dying,
                    retired,
                    ghost_tile: ghost && !retired && r.tile.is_some(),
                    hit_points: u.unit.hit_points,
                    resource: u.unit.resource_type.saved(),
                    amount: u.unit.resource_amount,
                    location: model.location,
                    scale: model.scale,
                    frame: model.frame,
                },
            );
        }
        // Last-attacker links retain an independent reference even when the
        // same unit is targeted by a current or queued attack.
        for target in rows.values().filter_map(Row::last_attacker) {
            let (count, _) = extra.get_mut(&target).ok_or("missing last attacker reference")?;
            *count = count.checked_sub(1).ok_or("missing last attacker reference")?;
        }
        for (walker, holds) in pending {
            let (count, _) = extra.get_mut(&walker).ok_or("unretained pending walker")?;
            *count = count.checked_sub(holds).ok_or("missing search holders")?;
        }
        let airports = Airports::capture(world, ids, player)?;
        for target in airports.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing airport reference")?;
            *count = count.checked_sub(1).ok_or("missing airport reference")?;
        }
        for target in launches.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing projectile owner holder")?;
            *count = count.checked_sub(1).ok_or("missing projectile owner holder")?;
        }
        for target in held.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing growth reference")?;
            *count = count.checked_sub(1).ok_or("missing growth reference")?;
        }
        let sites = Sites::capture(world, ids, player)?;
        for target in sites.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing construction site reference")?;
            *count = count.checked_sub(1).ok_or("missing construction site reference")?;
        }
        for target in citizens.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing citizen queue holder")?;
            *count = count.checked_sub(1).ok_or("missing citizen queue holder")?;
        }
        for target in parts.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing unit part holder")?;
            *count = count.checked_sub(1).ok_or("missing unit part holder")?;
        }
        let herds = Herds::capture(world, player)?;
        for target in herds.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing herd holder")?;
            *count = count.checked_sub(1).ok_or("missing herd holder")?;
        }
        for target in contacts.targets() {
            let (count, _) = extra.get_mut(&target).ok_or("missing contact reference")?;
            *count = count.checked_sub(1).ok_or("missing contact reference")?;
        }
        resources::verify(world, &rows, &mut extra, player.is_none())?;
        let cargo = Cargo::capture(world, ids, &rows, player, &mut extra)?;
        let selections = Selections::capture(world, ids, player, &mut extra, complete_turn)?;
        let queued = QueuedGoals::capture(world, ids, &rows, player.is_none(), selections.goal_ids().count())?;
        let patrols = Patrols::capture(world, ids, player)?;
        for (_, goal) in queued.patrol_goals().chain(selections.patrol_goals()) {
            if let Some(target) = goal.target {
                let (count, _) = extra.get_mut(&target).ok_or("missing patrol target")?;
                *count = count.checked_sub(1).ok_or("missing patrol target reference")?;
            }
        }
        let placement = Placement::capture(world, ids, placed, tile_only, player.is_none())?;
        if let Some(order) = &placement {
            for id in order.tile_holders() {
                let (count, _) = extra.get_mut(&id).ok_or("missing tile reference")?;
                *count = count.checked_sub(1).ok_or("missing tile reference")?;
            }
        }
        let scope = match (player, links) {
            (Some(_), _) => CountScope::Player,
            (None, TurnLinks::Standalone) => CountScope::Units,
            (None, _) => CountScope::Turn,
        };
        queued.check_counts(world, ids, &selections, extra, &mut rows, scope)?;
        let past_attacks = attack_history::History::capture(
            world,
            queued.attacks().chain(selections.attacks()),
            scope == CountScope::Turn,
        )?;
        let pool = if player.is_none() { PoolCheckpoint::capture(world.units())? } else { PoolCheckpoint::default() };
        let archive = Self {
            past_attacks,
            airports,
            walkers,
            launches,
            held,
            sites,
            citizens,
            parts,
            herds,
            contacts,
            patrols,
            pool,
            player,
            roster_only,
            rows,
            placement,
            activity,
            queued,
            cargo,
            selections,
        };
        if roster_only {
            archive.check_counts(world)?;
        }
        archive.validate()?;
        archive.sites.check_content(world, &archive)?;
        archive.validate_ghosts(sources.iter().copied())?;
        if let Some(order) = &archive.placement {
            order.check_footprints(world, &archive.rows)?;
        }
        archive.check_detached_tiles(world)?;
        archive.flight_controls(world, false)?;
        Ok(archive)
    }

    fn patrol_goals(&self) -> impl Iterator<Item = (SavedUnitId, PatrolGoal)> + '_ {
        self.queued.patrol_goals().chain(self.selections.patrol_goals())
    }

    fn validate(&self) -> Result<(), &'static str> {
        self.pool.validate(|id| self.rows.get(&id).is_some_and(|row| row.idle.is_some()))?;
        self.activity.validate(self)?;
        self.queued.validate(self)?;
        self.past_attacks.validate(self)?;
        self.cargo.validate(self)?;
        self.selections.validate(self)?;
        self.patrols.validate(self)?;
        if let Some(order) = &self.placement {
            order.validate(&self.rows, &self.cargo)?;
        }
        for id in &self.walkers {
            let row = self.rows.get(id).ok_or("missing pending walker")?;
            if self.player.is_some()
                || row.is_ghost()
                || row.idle.as_ref().and_then(|cx| cx.worker.as_deref()).is_none_or(|worker| worker.path_requests == 0)
            {
                return Err("invalid pending walker");
            }
        }
        self.airports.validate(self)?;
        self.launches.validate(self)?;
        self.held.validate(self)?;
        self.sites.validate(self)?;
        self.citizens.validate(self)?;
        self.parts.validate(self)?;
        self.herds.validate(self)?;
        self.contacts.validate(self)?;
        let mut research_locks = std::collections::BTreeSet::new();
        for (&id, row) in &self.rows {
            if let Some(other) = row.last_attacker() {
                if self.player.is_some() || other == id || self.rows.get(&other).is_none_or(|u| u.idle.is_none()) {
                    return Err("invalid last attacker");
                }
            }
            row.resources.validate(self, id)?;
            let b = &row.binding;
            if row.dying && !row.can_be_dying() {
                return Err("invalid dying unit");
            }
            if b.stored && (!b.registered || !b.indexed) {
                return Err("incomplete live unit registration");
            }
            if let Some(cx) = &row.idle {
                if let Some(jobs) = &cx.jobs {
                    if b.class.as_ref().is_none_or(|c| !jobs.accepts_producer(c.category)) {
                        return Err("invalid production owner category");
                    }
                    jobs.collect_locks(b.owner, &mut research_locks)?;
                }
                if let Some(flight) = &cx.flight {
                    if cx.ambient.is_some() || b.class.as_ref().is_none_or(|c| !flight.valid(c.category)) {
                        return Err("invalid aircraft record");
                    }
                } else if cx.worker.is_some() && b.class.as_ref().is_some_and(|c| flight::domain(c.category).is_some())
                {
                    return Err("missing aircraft state");
                }
            }
            if row.idle.as_ref().is_some_and(|cx| cx.ambient.is_some())
                && b.class
                    .as_ref()
                    .is_none_or(|class| class.category != crate::unit_ids::EEUnitCategory::kUnitCategoryAmbient)
            {
                return Err("ambient action on wrong unit class");
            }
            // A lifetime request counter is not proof of an active search.
            if !self.walkers.contains(&id)
                && row.idle.as_ref().is_some_and(|cx| {
                    !cx.orders.path_done && cx.worker.as_ref().is_some_and(|worker| worker.path_requests != 0)
                })
            {
                return Err("unfinished worker path request");
            }
            if !row.valid_movement_class() {
                return Err("wrong movement class");
            }
            if row.idle.is_some() && b.class.is_none() {
                return Err("missing complex unit class");
            }
            if id.player() != Some(b.owner) || self.player.is_some_and(|p| p != b.owner) {
                return Err("wrong unit owner");
            }
            if (b.first && b.previous.is_some()) || (b.last && b.next.is_some()) {
                return Err("invalid unit endpoint");
            }
            for (link, forward) in [(b.previous, false), (b.next, true)] {
                if let Some(other) = link {
                    let peer = &self.rows.get(&other).ok_or("missing unit link")?.binding;
                    let back = if forward { peer.previous } else { peer.next };
                    if other == id || peer.owner != b.owner || back != Some(id) {
                        return Err("inconsistent unit list");
                    }
                }
            }
            if !row.scale.is_finite() || !row.location.m.as_flattened().iter().all(|f| f.is_finite()) {
                return Err("nonfinite unit transform");
            }
        }
        // Reciprocal links give each row at most one predecessor. A cycle
        // has no head, so every supported row must be reachable from a head.
        let mut visited = 0;
        for head in self.rows.values().filter(|row| row.binding.previous.is_none()) {
            visited +=
                std::iter::successors(Some(head), |row| row.binding.next.and_then(|id| self.rows.get(&id))).count();
        }
        if visited != self.rows.len() {
            return Err("cycle in unit list");
        }
        Ok(())
    }

    /// Once the manager and weather graph are installed, verify the
    /// turn restored the exact pending set and matching lifetime counters.
    pub(super) fn check_walkers(&self, world: &World) -> Result<(), &'static str> {
        if self.player.is_some() {
            return Ok(());
        }
        let installed = crate::astar::pm::land::pending_walkers(world).map_err(|_| "invalid restored tile search")?;
        if !installed.keys().eq(&self.walkers) {
            return Err("pending tile search roster mismatch");
        }
        let ids = UnitsById::read(world);
        for &id in installed.keys() {
            let key = ids.resolve(id).map_err(|_| "missing restored walker")?;
            let current = &world.units().get(key).ok_or("missing restored walker")?.complex;
            let saved = self.rows[&id].idle.as_ref().ok_or("missing saved walker")?;
            if current.is_path_done != saved.orders.path_done
                || saved.worker.as_ref().is_none_or(|w| w.path_requests != current.num_path_requests)
            {
                return Err("restored tile search counter mismatch");
            }
        }
        Ok(())
    }

    /// Restore onto the matching roster, preserving its arena keys and handles.
    /// Placed archives require preinstalled terrain with empty unit lists or
    /// exactly the saved placement. Terrain content belongs to the caller.
    pub fn restore(&self, world: &mut World) -> Result<(), &'static str> {
        self.restore_with_images(world, &[])
    }

    pub(super) fn restore_with_images(&self, world: &mut World, images: &[SavedUnitId]) -> Result<(), &'static str> {
        self.validate_ghosts(images.iter().copied())?;
        let ids = UnitsById::read(world);
        // A repeated restore sees both the orders and their historical
        // counters, even when no player has any past attacks.
        let links = if self.past_attacks.seats().next().is_some()
            || self.rows.values().filter_map(|row| row.idle.as_ref()).any(|cx| cx.status.has_prior_attackers())
        {
            TurnLinks::BeforeRestore(self)
        } else {
            TurnLinks::Standalone
        };
        let current = Self::capture_scope(world, self.player, &ids, self.roster_only, &BTreeMap::new(), images, links)?;
        if self.player.is_none() {
            self.herds.preflight(world, self, Some(&current.herds))?;
        }
        if self.past_attacks != current.past_attacks
            || !self.airports.accepts(&current.airports)
            || !self.launches.accepts(&current.launches)
            || !self.sites.accepts(&current.sites)
            || !self.citizens.accepts(&current.citizens)
            || !self.parts.accepts(&current.parts)
            || !self.contacts.accepts(&current.contacts)
            || !self.cargo.accepts(&current.cargo)
            || !self.queued.accepts(&current.queued)
            || !self.selections.accepts(&current.selections)
            || current.rows.len() != self.rows.len()
            || self.rows.iter().any(|(id, row)| {
                current.rows.get(id).is_none_or(|other| {
                    row.dying != other.dying
                        || row.is_ghost() != other.is_ghost()
                        || row.ghost_tile != other.ghost_tile
                        || (row.ghost_tile && row.tile != other.tile)
                        || row.retired != other.retired
                        || (row.retired
                            && (row.tile != other.tile || (row.idle.is_some() && self.activity != current.activity)))
                        || !row.resources.accepts(other.resources)
                        || other.binding != row.binding
                        || match (&row.idle, &other.idle) {
                            (Some(saved), Some(current)) => {
                                !saved.orders.accepts(&current.orders)
                                    || (current.last_attacker.is_some() && current.last_attacker != saved.last_attacker)
                                    || (current.jobs.is_some() && current.jobs != saved.jobs)
                            }
                            (None, None) => false,
                            _ => true,
                        }
                })
            })
        {
            return Err("unit roster mismatch");
        }
        if self.patrols != current.patrols {
            self.patrols.preflight(world)?;
        }
        self.launches.check_content(world, self)?;
        self.sites.check_content(world, self)?;
        self.queued.check_content(world, self, Some(&current))?;
        self.cargo.check_content(world, self)?;
        self.selections.check_content(world, self)?;
        self.flight_controls(world, false)?;
        let locks = self.production_locks(world)?;
        let placement = self.new_placement(world, &current)?;
        let commands = self.rows.values().map(|row| row.command(world)).collect::<Result<Vec<_>, _>>()?;
        let mut models = models::Plan::resolve(world, &self.rows)?;
        for ((&id, row), command) in self.rows.iter().zip(commands) {
            let key = ids.resolve(id).expect("validated unit identity");
            let u = world.units_mut().get_mut(key).expect("validated unit");
            row.apply(u, command);
            models.apply(id, u);
        }
        if let Some(order) = placement {
            order.attach(world, &ids);
        }
        if self.player.is_none() {
            if self.patrols != current.patrols {
                self.patrols.apply(world, &ids);
            }
            self.selections.restore(world, &ids, &current.selections);
            self.cargo.restore(world, &ids, Some(&current.cargo));
            self.restore_unit_links(world, &ids, Some(&current));
            self.restore_resources(world, &ids, Some(&current));
            self.queued.apply(world, &ids);
            self.pool.restore(world.units_mut());
        }
        for node in locks {
            world.tech_mut().fields_mut(node).is_allowed = false;
        }
        self.publish_units(world);
        if self.activity != current.activity {
            self.activity.restore(world);
        }
        Ok(())
    }

    fn restore_unit_links(&self, world: &mut World, ids: &UnitsById, prior: Option<&Self>) {
        self.airports.restore(world, ids, prior.map(|a| &a.airports));
        self.launches.restore(world, ids, prior.map(|a| &a.launches));
        self.held.restore(world, ids, prior.map(|a| &a.held));
        self.sites.restore(world, ids, prior.map(|a| &a.sites));
        self.citizens.restore(world, ids, prior.map(|a| &a.citizens));
        self.parts.restore(world, ids, prior.map(|a| &a.parts));
        self.herds.restore(world, ids, prior.map(|a| &a.herds));
        self.contacts.restore(world, ids, prior.map(|a| &a.contacts));
        for (&id, row) in &self.rows {
            let Some(saved) = row.last_attacker() else { continue };
            let victim = ids.resolve(id).expect("installed defender");
            let attacker = ids.resolve(saved).expect("installed last attacker");
            // In-place restoration already holds the validated prior link.
            if prior.is_none_or(|old| old.rows[&id].last_attacker().is_none()) {
                world.units_mut().add_holder(attacker).expect("retained attacker");
            }
            world.units_mut().get_mut(victim).unwrap().complex.last_attacker = Some(attacker);
        }
    }
}

// The normal unit save converts health to a fraction of the upgrade maximum.
// Keep the exact integer here, including for classless units without stats.
// The physical transform uses the same ordered 16 floats as EEUnit::Save.
impl Row {
    fn is_ghost(&self) -> bool {
        self.retired || self.idle.as_ref().is_some_and(|idle| idle.status.ghost)
    }

    fn last_attacker(&self) -> Option<SavedUnitId> {
        self.idle.as_ref()?.last_attacker
    }

    fn apply(&self, u: &mut crate::world::Unit, command: Option<crate::ids::ActionHandle>) {
        u.rts.tile_xy = crate::world::unit_fields::EeUnitsRtsUnitFields::tile_from_numbers(self.tile[0], self.tile[1]);
        u.rts.is_valid = self.valid;
        u.rts.is_node_freed = self.node_freed;
        u.rts.is_queued_for_delete = self.retired;
        if self.retired || self.ghost_tile {
            u.rts.tile = Some(crate::ids::TilePos::new(self.tile[0] as u16, self.tile[1] as u16));
        }
        u.unit.hit_points = self.hit_points;
        u.unit.resource_type = ResourceType::from_saved(self.resource);
        u.unit.resource_amount = self.amount;
        u.physical_model.location = self.location;
        u.physical_model.scale = self.scale;
        u.physical_model.frame = self.frame;
        if let Some(idle) = &self.idle {
            u.hidden_flags.set(idle.worker.as_deref().map_or_else(Default::default, worker::Worker::hidden_flags));
            let patrol = u.complex.patrol_group;
            let group = u.complex.active_group;
            u.complex = idle.fields(command);
            u.complex.active_group = group;
            u.complex.patrol_group = patrol;
            idle.orders.apply(u);
        }
    }
}
