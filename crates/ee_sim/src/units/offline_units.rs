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
//! the full match turn, as do generated and affecting area links. Live
//! healing, conversion and fire graphic handles remain unsupported.
//! Full archives retain pooled slot ownership and the free lists used by later creations.
//! Aircraft and airports require the matching controller slots on
//! their destination seat. Their weight is charged once during installation.
#[path = "offline_units/airports.rs"]
mod airports;
use airports::Airports;
#[path = "offline_units/flight.rs"]
mod flight;
#[path = "offline_units/group_lists.rs"]
mod group_lists;
#[path = "offline_units/group_order.rs"]
mod group_order;

#[path = "offline_units/attacks.rs"]
mod attacks;
#[path = "offline_units/selections.rs"]
mod selections;
use selections::Selections;
#[path = "offline_units/cargo.rs"]
mod cargo;
use cargo::Cargo;
#[path = "offline_units/patrol_goal.rs"]
mod patrol_goal;
#[path = "offline_units/patrols.rs"]
mod patrols;
use patrol_goal::PatrolGoal;
use patrols::Patrols;
#[path = "offline_units/construction.rs"]
mod construction;
#[path = "offline_units/gather.rs"]
mod gather;
#[path = "offline_units/manifest.rs"]
mod manifest;
#[path = "offline_units/queued.rs"]
mod queued;
use queued::QueuedGoals;
#[path = "offline_units/resources.rs"]
mod resources;
use resources::Resources;

#[path = "offline_units/active.rs"]
mod active;
#[path = "offline_units/launches.rs"]
mod launches;
use launches::Launches;
#[path = "offline_units/citizens.rs"]
mod citizens;
use citizens::Citizens;
#[path = "offline_units/held.rs"]
mod held;
use held::Held;
#[path = "offline_units/parts.rs"]
mod parts;
use parts::Parts;
#[path = "offline_units/herds.rs"]
mod herds;
use herds::Herds;
#[path = "offline_units/contacts.rs"]
mod contacts;
#[path = "offline_units/models.rs"]
mod models;
use active::Activity;
use contacts::Contacts;

#[path = "offline_units/install.rs"]
mod install;
#[path = "offline_units/roster.rs"]
mod roster;

#[path = "offline_units/ambient.rs"]
mod ambient;

#[path = "offline_units/worker.rs"]
mod worker;

#[path = "offline_units/orders.rs"]
mod orders;

#[path = "offline_units/production.rs"]
mod production;

#[path = "offline_idle.rs"]
mod idle;
use idle::Idle;

#[path = "offline_units/placement.rs"]
mod placement;
use placement::Placement;

use crate::{
    ids::{ClassId, PlayerId, SavedUnitId, TileNodeHandle, UnitId},
    units::kinds::{EE_OBJECT_COMPLEX_UNIT, EE_OBJECT_UNIT},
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
use ee_data::value_codecs::{transform_load, transform_save};
use std::collections::{BTreeMap, BTreeSet};

const DYING: u32 = u32::from_le_bytes(*b"EUDY");
// Deletion has already run. These lookup-only rows retain their last
// terrain coordinate until the final activity or gather reference releases.
const RETIRED: u32 = u32::from_le_bytes(*b"EEUX");
const AIRPORTS: u32 = u32::from_le_bytes(*b"EEUV");
// Pending tile search identities only. The turn owns both walker
// references and the complete search frontier, even under installed weather.
const WALKERS: u32 = u32::from_le_bytes(*b"EEUW");
const LAUNCHES: u32 = u32::from_le_bytes(*b"EEUP");
const HELD: u32 = u32::from_le_bytes(*b"EEUR");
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
    kind: u32,
    category: u32,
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
    resources: Resources,
    idle: Option<Idle>,
    binding: Binding,
    tile: [i32; 2],
    valid: bool,
    node_freed: bool,
    dying: bool,
    retired: bool,
    hit_points: i32,
    resource: u32,
    amount: i32,
    location: GeTransformation,
    scale: f32,
    frame: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UnitArchive {
    airports: Airports,
    walkers: BTreeSet<SavedUnitId>,
    launches: Launches,
    held: Held,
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
    class.mUnitType != crate::units::select::EE_UNIT_TYPE_PATH_POINT as u32
        && idle.is_some_and(|cx| cx.ambient.is_none())
}

impl UnitArchive {
    /// Every arena entry must be supported. Use capture_player for a complete
    /// supported seat in a match with other kinds of units.
    pub fn capture(world: &World) -> Result<Self, &'static str> {
        Self::capture_scope(world, None, &UnitsById::read(world), false, &BTreeMap::new(), TurnLinks::Standalone)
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

    pub(super) fn check_roster(&self, roster: &super::Roster) -> Result<(), &'static str> {
        let mut seats = [false; PlayerId::MAX_SLOTS];
        for seat in &roster.seats {
            seats[seat.id.index()] = true;
        }
        if self.player.is_some_and(|id| !seats[id.index()])
            || self.rows.values().any(|r| !seats[r.binding.owner.index()])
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
        scope: super::MatchUnits,
        effects: &super::checkpoint::TurnEffects,
        external: impl IntoIterator<Item = SavedUnitId>,
    ) -> Result<Option<Self>, &'static str> {
        use super::MatchUnits;
        let (player, roster_only) = match scope {
            MatchUnits::All => (None, false),
            MatchUnits::Roster => (None, true),
            MatchUnits::Player(player) => (Some(player), false),
            MatchUnits::External => return Ok(None),
        };
        let ids = UnitsById::read(world);
        let mut turn_holds = Self::external_holders(&ids, external)?;
        for key in world.projectile_holders() {
            let count = turn_holds.entry(key).or_insert(0u32);
            *count = count.checked_add(1).ok_or("too many projectile holders")?;
        }
        if player.is_none() {
            for source in effects.holders() {
                let key = ids.resolve(source).map_err(|_| "invalid effect owner")?;
                let count = turn_holds.entry(key).or_default();
                *count = count.checked_add(1).ok_or("too many effect holders")?;
            }
        }
        let links = if player.is_none() { TurnLinks::Capture } else { TurnLinks::Standalone };
        Self::capture_scope(world, player, &ids, roster_only, &turn_holds, links).map(Some)
    }

    fn capture_scope(
        world: &World,
        player: Option<PlayerId>,
        ids: &UnitsById,
        roster_only: bool,
        turn_holds: &BTreeMap<UnitId, u32>,
        links: TurnLinks<'_>,
    ) -> Result<Self, &'static str> {
        if WorldView::from_world(world).is_some() || !world.fixups.is_empty() {
            return Err("expected an unpublished world without pending repairs");
        }
        if player.is_some_and(|id| world.player(id).is_none_or(|p| p.raw_id() != u32::from(id.raw()))) {
            return Err("missing unit seat");
        }
        let complete_turn = matches!(links, TurnLinks::Capture);
        let walkers = match links {
            TurnLinks::Standalone => BTreeSet::new(),
            TurnLinks::Capture => {
                crate::astar::pm::land::pending_walkers(world).map_err(|_| "invalid pending tile search")?
            }
            TurnLinks::BeforeRestore(archive) => archive.walkers.clone(),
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
        let mut placed = std::collections::BTreeSet::new();
        let mut tile_only = Vec::new();
        for (key, entry) in world.units().entries() {
            if roster_only && Self::detached(world, entry) {
                continue;
            }
            let u = &entry.unit;
            let r = &u.rts;
            let id = SavedUnitId::new(r.mUnitID);
            if player.is_some_and(|slot| r.mPlayer != Some(slot) && id.player() != Some(slot)) {
                continue;
            }
            let owner = r.mPlayer.ok_or("unowned unit")?;
            let seat = world.player(owner).ok_or("missing unit owner")?;
            if id.player() != Some(owner)
                || seat.raw_id() != u32::from(owner.raw())
                || ids.resolve(id) != Ok(key)
                || entry.saved_id.is_some_and(|s| s != id)
                || world.units().id_by_saved(id) != entry.saved_id.map(|_| key)
            {
                return Err("inconsistent unit ID");
            }
            let handle = u.as_handle();
            let live = crate::units::ffi::UnitLookup::Live.resolve_in(world, id.raw());
            // A retained native ghost has only the lookup registration.
            // Its detached tile node is allocated, never in the x chain.
            let ghost = !r.mIsValid && !r.mInUnitStore && live == handle as usize;
            let retired = ghost && r.mIsQueuedForDelete;
            if retired {
                let detached_node = if u.is_complex_alloc() {
                    u.tile_node == Some(Default::default()) && r.mTileNode == TileNodeHandle::from_u64(key.to_raw())
                } else {
                    u.tile_node.is_none() && r.mTileNode.is_none()
                };
                if !detached_node
                    || r.mTile.is_none()
                    || seat
                        .lists
                        .as_deref()
                        .is_some_and(|lists| lists[crate::units::player_lists::PlayerList::Killed].contains(&handle))
                {
                    return Err("invalid retired unit");
                }
            } else if ghost {
                if !u.is_complex_alloc()
                    || u.tile_node != Some(Default::default())
                    || r.mTileNode != TileNodeHandle::from_u64(key.to_raw())
                    || r.mTile.is_some()
                {
                    return Err("invalid retained ghost node");
                }
            } else if u.tile_node.is_some() {
                if r.mTileNode != TileNodeHandle::from_u64(key.to_raw()) {
                    return Err("inconsistent unit node");
                }
                placed.insert(id);
            } else if r.mTileNode.is_some() {
                return Err("unattached unit node");
            } else if r.mTile.is_some() {
                tile_only.push(id);
            }
            if let Some(pos) = r.mTile {
                if i32::from(pos.x) != r.mTileX || i32::from(pos.y) != r.mTileY {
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
                || (r.mIsQueuedForDelete && !retired)
                || r.mIsEditorSelected
                || u.pending_load_refs.is_some()
            {
                return Err("unsupported unit state");
            }
            if player.is_some() && (u.complex.mPreviousPart.is_some() || u.complex.mNextPart.is_some()) {
                return Err("parts require a full unit archive");
            }
            launches.capture(world, ids, id, u)?;
            held.capture(world, ids, id, &u.complex)?;
            citizens.capture(world, ids, id, &u.complex.mCitizenBuildQueue)?;
            parts.capture(world, ids, id, key, &u.complex)?;
            contacts.capture(world, ids, id, u.contacts())?;
            if entry.holders > holders || u.complex.mNumAttackers != 0 {
                extra.insert(id, (entry.holders - holders, u.complex.mNumAttackers));
            }
            let linked = |key: UnitId| {
                let other = world.units().get(key).ok_or("stale unit link")?;
                ids.saved(world, other.as_handle()).map_err(|_| "unregistered unit link")
            };
            let idle = match (r.mObjectKind.mValue, u.is_complex_alloc(), u.unit.mComplexUnit) {
                (EE_OBJECT_UNIT, false, None)
                    if u.complex == Default::default()
                        && u.waypoints.is_none()
                        && u.goal_queue_count() == 0
                        && u.owned_goal_queue(0).is_none() =>
                {
                    None
                }
                (EE_OBJECT_COMPLEX_UNIT, true, Some(root)) if root == key => {
                    let mut idle =
                        Idle::capture(world, u, u.complex.mLastAttacker.map(linked).transpose()?, complete_turn)?;
                    idle.status.ghost = ghost && !retired;
                    if u.hidden_flags.load(std::sync::atomic::Ordering::Relaxed)
                        != idle.worker.as_deref().map_or(0, worker::Worker::hidden_flags)
                    {
                        return Err("unsupported unit visibility flags");
                    }
                    Some(idle)
                }
                _ => return Err("unsupported unit allocation or links"),
            };
            let model = &u.physical_model;
            let class = match u.unit.mUnitClass {
                Some(id) => {
                    let data = &world.class(id).ok_or("missing unit class")?.fields;
                    if requires_complex_class(idle.as_ref(), data) && data.mIsComplex == 0 {
                        return Err("wrong class for complex unit");
                    }
                    let max_hp = if let Some(stats) = u.unit.mStats {
                        let upgrade = world.upgrade(stats.raw_u64()).ok_or("unknown unit stats")?;
                        if upgrade.links.mUnitClass != Some(id) {
                            return Err("wrong unit stats class");
                        }
                        Some(upgrade.fields.mMaxHitPoints)
                    } else {
                        None
                    };
                    Some(Class { id, kind: data.mUnitType, category: data.mCategory, max_hp })
                }
                None if u.unit.mStats.is_none() => None,
                None => return Err("unit stats without a class"),
            };
            if live != if r.mInUnitStore || ghost { handle as usize } else { 0 }
                || world.unit_store.object_of(id.raw()) != r.mInUnitStore.then(|| u.key()).flatten()
            {
                return Err("inconsistent live unit registration");
            }
            let binding = Binding {
                stored: r.mInUnitStore,
                owner,
                class,
                previous: r.mPrevious.map(linked).transpose()?,
                next: r.mNext.map(linked).transpose()?,
                first: seat.objects.mFirstUnit.is_some_and(|u| u.raw_u64() == handle),
                last: seat.objects.mLastUnit.is_some_and(|u| u.raw_u64() == handle),
                registered: entry.saved_id.is_some(),
                indexed: crate::units::player_units::player_unit_in(world, seat.handle(), id.raw())
                    .is_some_and(|found| found.as_handle() == handle),
            };
            rows.insert(
                id,
                Row {
                    model: models.capture(world, model)?,
                    idle,
                    resources: Resources {
                        current: u.complex.mGatheredResource.map(linked).transpose()?,
                        last: u.complex.mLastResource.map(linked).transpose()?,
                    },
                    binding,
                    tile: [r.mTileX, r.mTileY],
                    valid: r.mIsValid,
                    node_freed: r.mIsNodeFreed,
                    dying: entry.life == UnitLife::Dying,
                    retired,
                    hit_points: u.unit.mHitPoints,
                    resource: u.unit.mResourceType,
                    amount: u.unit.mResourceAmount,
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
        if complete_turn {
            for walker in &walkers {
                let (count, _) = extra.get_mut(walker).ok_or("unretained pending walker")?;
                *count = count.checked_sub(2).ok_or("missing tile search holders")?;
            }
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
        queued.check_counts(world, ids, &selections, extra, &mut rows, player.is_none())?;
        let pool = if player.is_none() { PoolCheckpoint::capture(world.units())? } else { PoolCheckpoint::default() };
        let archive = Self {
            airports,
            walkers,
            launches,
            held,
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
        if let Some(order) = &archive.placement {
            order.check_footprints(world, &archive.rows)?;
        }
        archive.check_retired_tiles(world)?;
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
        self.cargo.validate(self)?;
        self.selections.validate(self)?;
        self.patrols.validate(self)?;
        if let Some(order) = &self.placement {
            order.validate(&self.rows)?;
        }
        self.validate_ghosts()?;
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
            if row.dying && (!row.valid || row.idle.is_none() || !b.registered || row.is_ghost()) {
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
                    .is_none_or(|class| class.category != crate::unit_ids::EEUnitCategory::kUnitCategoryAmbient as u32)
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
            if row.idle.as_ref().and_then(|cx| cx.worker.as_deref()).is_some_and(|movement| {
                b.class.as_ref().is_none_or(|class| !movement.accepts_class(class.kind, class.category))
            }) {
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

    fn check_retired_tiles(&self, world: &World) -> Result<(), &'static str> {
        for row in self.rows.values().filter(|row| row.retired) {
            let [x, y] = row.tile;
            world.map().and_then(|m| m.tile(x.into(), y.into())).ok_or("missing retired unit tile")?;
        }
        Ok(())
    }

    fn validate_ghosts(&self) -> Result<(), &'static str> {
        let mut ghosts = std::collections::BTreeSet::new();
        for (&id, row) in self.rows.iter().filter(|(_, row)| row.is_ghost()) {
            let b = &row.binding;
            if self.player.is_some()
                || row.valid
                || row.node_freed
                || b.indexed
                || b.stored
                || b.registered
                || b.first
                || b.last
                || b.next.is_some()
                || b.previous.is_some()
                || row.last_attacker().is_some()
            {
                return Err("invalid retained ghost");
            }
            if row.retired {
                use crate::unit_ids::EEUnitCategory::{kUnitCategoryProjectile, kUnitCategoryResource};
                let category = b.class.as_ref().ok_or("classless retired unit")?.category;
                if row.tile.iter().any(|&v| u16::try_from(v).is_err()) {
                    return Err("invalid retired coordinates");
                }
                if let Some(idle) = &row.idle {
                    if idle.status.ghost
                        || category != kUnitCategoryProjectile as u32
                        || !self.activity.deactivating(id)
                    {
                        return Err("invalid retired projectile");
                    }
                    // Deactivation owns a reference until the next list transfer.
                    continue;
                }
                if category != kUnitCategoryResource as u32 {
                    return Err("invalid retired resource");
                }
            }
            ghosts.insert(id);
        }
        if ghosts.is_empty() {
            return Ok(());
        }
        // An ID lookup is not a holder. Every ghost needs at least one
        // incoming link that the unit archive itself can reconstruct.
        // Native gather repair can retain a depleted source until the
        // next order. It owns the same reference as a live resource.
        for (owner, target) in self.queued.gather_targets() {
            if !self.rows[&owner].is_ghost() {
                ghosts.remove(&target);
            }
        }
        for owner in self.rows.values().filter(|r| !r.is_ghost()) {
            for id in [owner.resources.current, owner.resources.last].into_iter().flatten() {
                ghosts.remove(&id);
            }
        }
        for target in self.launches.targets() {
            ghosts.remove(&target);
        }
        for target in self.rows.values().filter_map(Row::last_attacker) {
            ghosts.remove(&target);
        }
        for (owner, attack) in self.queued.attacks().chain(self.selections.attacks()) {
            if !self.rows[&owner].is_ghost() {
                ghosts.remove(&attack.target);
            }
        }
        if !ghosts.is_empty() {
            return Err("unretained ghost");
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
        if installed != self.walkers {
            return Err("pending tile search roster mismatch");
        }
        let ids = UnitsById::read(world);
        for &id in &installed {
            let key = ids.resolve(id).map_err(|_| "missing restored walker")?;
            let current = &world.units().get(key).ok_or("missing restored walker")?.complex;
            let saved = self.rows[&id].idle.as_ref().ok_or("missing saved walker")?;
            if current.mIsPathDone != saved.orders.path_done
                || saved.worker.as_ref().is_none_or(|w| w.path_requests != current.mNumPathRequests)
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
        let ids = UnitsById::read(world);
        let current =
            Self::capture_scope(world, self.player, &ids, self.roster_only, &BTreeMap::new(), TurnLinks::Standalone)?;
        if self.player.is_none() {
            self.herds.preflight(world, self, Some(&current.herds))?;
        }
        if !self.airports.accepts(&current.airports)
            || !self.launches.accepts(&current.launches)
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
        self.queued.check_content(world, self, Some(&current))?;
        self.cargo.check_content(world, self)?;
        self.selections.check_content(world, self)?;
        self.flight_controls(world, false)?;
        let locks = self.production_locks(world)?;
        let placement = self.new_placement(world, &current)?;
        let commands = self.rows.values().map(|row| row.command(world)).collect::<Result<Vec<_>, _>>()?;
        let models = models::Plan::resolve(world, &self.rows)?;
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
            world.tech_mut().fields_mut(node).mIsAllowed = false;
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
            world.units_mut().get_mut(victim).unwrap().complex.mLastAttacker = Some(attacker);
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
        [u.rts.mTileX, u.rts.mTileY] = self.tile;
        u.rts.mIsValid = self.valid;
        u.rts.mIsNodeFreed = self.node_freed;
        u.rts.mIsQueuedForDelete = self.retired;
        if self.retired {
            u.rts.mTile = Some(crate::ids::TilePos::new(self.tile[0] as u16, self.tile[1] as u16));
        }
        u.unit.mHitPoints = self.hit_points;
        u.unit.mResourceType = self.resource;
        u.unit.mResourceAmount = self.amount;
        u.physical_model.location = self.location;
        u.physical_model.scale = self.scale;
        u.physical_model.frame = self.frame;
        if let Some(idle) = &self.idle {
            u.hidden_flags.store(
                idle.worker.as_deref().map_or(0, worker::Worker::hidden_flags),
                std::sync::atomic::Ordering::Relaxed,
            );
            let patrol = u.complex.mPatrolGroup;
            let group = u.complex.mActiveGroup;
            u.complex = idle.fields(command);
            u.complex.mActiveGroup = group;
            u.complex.mPatrolGroup = patrol;
            idle.orders.apply(u);
        }
    }

    fn write(&self, id: SavedUnitId, file: &mut MemoryBuffer) -> ee_base::fs::Result<()> {
        let b = &self.binding;
        file.write_u32(id.raw())?;
        file.write_u32(b.previous.map_or(u32::MAX, SavedUnitId::raw))?;
        file.write_u32(b.next.map_or(u32::MAX, SavedUnitId::raw))?;
        file.write_u8(
            u8::from(b.first)
                | u8::from(b.last) << 1
                | u8::from(b.registered) << 2
                | u8::from(b.indexed) << 3
                | u8::from(self.valid) << 4
                | u8::from(self.node_freed) << 5
                | u8::from(b.class.is_some()) << 6
                | u8::from(b.class.as_ref().is_some_and(|c| c.max_hp.is_some())) << 7,
        )?;
        if let Some(class) = &b.class {
            file.write_u16(class.id.raw())?;
            file.write_u32(class.kind)?;
            file.write_u32(class.category)?;
            if let Some(max) = class.max_hp {
                file.write_i32(max)?;
            }
        }
        file.write_i32(self.tile[0])?;
        file.write_i32(self.tile[1])?;
        file.write_i32(self.hit_points)?;
        file.write_u32(self.resource)?;
        file.write_i32(self.amount)?;
        transform_save(&self.location, file)?;
        file.write_f32(self.scale)?;
        file.write_u32(self.frame)
    }

    fn read(file: &mut MemoryBuffer) -> ee_base::fs::Result<(SavedUnitId, Self)> {
        let id = SavedUnitId::new(file.read_u32()?);
        let owner = id.player().ok_or(ee_base::fs::Error::Failed)?;
        let link = |id| (id != u32::MAX).then_some(SavedUnitId::new(id));
        let previous = link(file.read_u32()?);
        let next = link(file.read_u32()?);
        let bits = file.read_u8()?;
        let class = if bits & 64 != 0 {
            Some(Class {
                id: ClassId::new(file.read_u16()?),
                kind: file.read_u32()?,
                category: file.read_u32()?,
                max_hp: if bits & 128 != 0 { Some(file.read_i32()?) } else { None },
            })
        } else if bits & 128 != 0 {
            return Err(ee_base::fs::Error::Failed);
        } else {
            None
        };
        let binding = Binding {
            owner,
            class,
            previous,
            next,
            first: bits & 1 != 0,
            last: bits & 2 != 0,
            stored: false,
            registered: bits & 4 != 0,
            indexed: bits & 8 != 0,
        };
        Ok((
            id,
            Self {
                model: None,
                binding,
                idle: None,
                resources: Resources::default(),
                tile: [file.read_i32()?, file.read_i32()?],
                valid: bits & 16 != 0,
                node_freed: bits & 32 != 0,
                dying: false,
                retired: false,
                hit_points: file.read_i32()?,
                resource: file.read_u32()?,
                amount: file.read_i32()?,
                location: transform_load(file)?,
                scale: file.read_f32()?,
                frame: file.read_u32()?,
            },
        ))
    }
}

impl UnitArchive {
    pub fn encode(&self) -> Result<Vec<u8>, &'static str> {
        let mut file = MemoryBuffer::new(256, true, 1);
        let count = u32::try_from(self.rows.len()).map_err(|_| "too many units")?;
        let statuses = self.rows.iter().filter_map(|(&id, row)| {
            let status = row.idle.as_ref()?.status;
            (status != idle::Status::default()).then_some((id, status))
        });
        let status_count = statuses.clone().count() as u32; // bounded by the checked row count
        let model_count = self.rows.values().filter(|row| row.model.is_some()).count() as u32;
        let dying = self.rows.iter().filter_map(|(id, row)| row.dying.then_some(id));
        let dying_count = dying.clone().count() as u32;
        if dying_count != 0 {
            file.write_u32(DYING).map_err(|_| "cannot write dying header")?;
        }
        let retired = self.rows.iter().filter_map(|(id, row)| row.retired.then_some(id));
        let retired_count = retired.clone().count() as u32;
        if retired_count != 0 {
            file.write_u32(RETIRED).map_err(|_| "cannot write retired unit header")?;
        }
        if self.airports.present() {
            file.write_u32(AIRPORTS).map_err(|_| "cannot write airport header")?;
        }
        if !self.walkers.is_empty() {
            file.write_u32(WALKERS).map_err(|_| "cannot write walker header")?;
        }
        if self.launches.present() {
            file.write_u32(LAUNCHES).map_err(|_| "cannot write launch header")?;
        }
        if self.held.present() {
            file.write_u32(HELD).map_err(|_| "cannot write growth header")?;
        }
        if self.citizens.present() {
            file.write_u32(CITIZENS).map_err(|_| "cannot write citizen queue header")?;
        }
        if self.parts.present() {
            file.write_u32(PARTS).map_err(|_| "cannot write unit parts header")?;
        }
        if self.herds.present() {
            file.write_u32(HERDS).map_err(|_| "cannot write herd header")?;
        }
        if model_count != 0 {
            file.write_u32(MODELS).map_err(|_| "cannot write model header")?;
        }
        if self.contacts.present() {
            file.write_u32(CONTACTS).map_err(|_| "cannot write contacts header")?;
        }
        if status_count != 0 {
            file.write_u32(STATUS).map_err(|_| "cannot write unit status header")?;
        }
        if self.patrols.present() {
            file.write_u32(PATROLS).map_err(|_| "cannot write patrol header")?;
        }
        let with_pool = self.pool != PoolCheckpoint::default();
        if with_pool {
            file.write_u32(POOL).map_err(|_| "cannot write pool header")?;
        }
        if !self.selections.is_empty() {
            file.write_u32(if self.selections.has_orders() { GROUPS } else { SELECTIONS })
                .map_err(|_| "cannot write selection header")?;
        }
        if !self.cargo.is_empty() {
            file.write_u32(CARGO).map_err(|_| "cannot write cargo header")?;
        }
        if self.queued.present() {
            file.write_u32(if self.queued.tagged() { TAGGED_GOALS } else { LOCATIONS })
                .map_err(|_| "cannot write goal header")?;
        }
        if !self.activity.is_empty() {
            file.write_u32(ACTIVE).map_err(|_| "cannot write active header")?;
        }
        // Preserve the original format byte for byte on ordinary rosters.
        let mixed = self.placement.is_some() || self.rows.values().any(|row| row.idle.is_some() || row.binding.stored);
        file.write_u32(if self.placement.as_ref().is_some_and(Placement::has_region_footprints) {
            REGION_FOOTPRINTS
        } else if self.placement.as_ref().is_some_and(Placement::needs_footprints) {
            FOOTPRINTS
        } else if self.placement.as_ref().is_some_and(Placement::has_untiled) {
            CHAIN
        } else if self.placement.is_some() {
            PLACED
        } else if mixed {
            MIXED
        } else {
            MAGIC
        })
        .and_then(|_| file.write_u8(if self.roster_only { ROSTER } else { self.player.map_or(ALL, PlayerId::raw) }))
        .and_then(|_| file.write_u32(count))
        .map_err(|_| "cannot write unit header")?;
        for (&id, row) in &self.rows {
            row.write(id, &mut file).map_err(|_| "cannot write unit")?;
            if mixed {
                let extension = if row.idle.as_ref().is_some_and(Idle::has_extension) { WITH_EXTENSION } else { 0 };
                let roll = if row.idle.as_ref().is_some_and(|idle| idle.roll_bits != 0) { WITH_ROLL } else { 0 };
                file.write_u8(
                    u8::from(row.idle.is_some())
                        | u8::from(row.binding.stored) << 1
                        | roll
                        | extension
                        | if row.idle.as_ref().is_some_and(|idle| idle.detached) { DETACHED_FROM_AI } else { 0 }
                        | if row.idle.as_ref().is_some_and(|idle| idle.flight.is_some()) { WITH_FLIGHT } else { 0 }
                        | row.resources.flags(),
                )
                .map_err(|_| "cannot write unit kind")?;
                if let Some(idle) = &row.idle {
                    idle.write(&mut file).map_err(|_| "cannot write idle unit")?;
                    row.resources.write(&mut file).map_err(|_| "cannot write resource links")?;
                }
            }
        }
        if let Some(order) = &self.placement {
            order.write(&mut file).map_err(|_| "cannot write unit placement")?;
        }
        if !self.activity.is_empty() {
            self.activity.write(&mut file)?;
        }
        if self.queued.present() {
            self.queued.write(&mut file).map_err(|_| "cannot write queued goals")?;
        }
        if !self.cargo.is_empty() {
            self.cargo.write(&mut file).map_err(|_| "cannot write cargo")?;
        }
        if !self.selections.is_empty() {
            self.selections.write(&mut file).map_err(|_| "cannot write selections")?;
        }
        if with_pool {
            self.pool.write(&mut file).map_err(|_| "cannot write unit pool")?;
        }
        if self.patrols.present() {
            self.patrols.write(&mut file)?;
        }
        if status_count != 0 {
            file.write_u32(status_count).map_err(|_| "cannot write status count")?;
            for (id, status) in statuses {
                file.write_u32(id.raw())
                    .and_then(|_| status.write(&mut file))
                    .map_err(|_| "cannot write unit status")?;
            }
        }
        if self.contacts.present() {
            self.contacts.write(&mut file)?;
        }
        if model_count != 0 {
            models::write(&self.rows, model_count, &mut file).map_err(|_| "cannot write unit models")?;
        }
        if self.herds.present() {
            self.herds.write(&mut file).map_err(|_| "cannot write herd section")?;
        }
        if self.parts.present() {
            self.parts.write(&mut file).map_err(|_| "cannot write unit parts")?;
        }
        if self.citizens.present() {
            self.citizens.write(&mut file).map_err(|_| "cannot write citizen queues")?;
        }
        if self.held.present() {
            self.held.write(&mut file).map_err(|_| "cannot write growth links")?;
        }
        if self.launches.present() {
            self.launches.write(&mut file).map_err(|_| "cannot write launches")?;
        }
        if !self.walkers.is_empty() {
            file.write_u32(self.walkers.len() as u32).map_err(|_| "cannot write walker count")?;
            for id in &self.walkers {
                file.write_u32(id.raw()).map_err(|_| "cannot write walker")?;
            }
        }
        if self.airports.present() {
            self.airports.write(&mut file).map_err(|_| "cannot write airports")?;
        }
        if retired_count != 0 {
            file.write_u32(retired_count).map_err(|_| "cannot write retired count")?;
            for id in retired {
                file.write_u32(id.raw()).map_err(|_| "cannot write retired unit")?;
            }
        }
        if dying_count != 0 {
            file.write_u32(dying_count).map_err(|_| "cannot write dying count")?;
            for id in dying {
                file.write_u32(id.raw()).map_err(|_| "cannot write dying unit")?;
            }
        }
        Ok(file.contents().to_vec())
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, &'static str> {
        let mut file = MemoryBuffer::over(bytes.into(), 256, true);
        let first = file.read_u32().map_err(|_| "missing unit archive header")?;
        let has_dying = first == DYING;
        let first = if has_dying { file.read_u32().map_err(|_| "missing dying payload")? } else { first };
        let has_retired = first == RETIRED;
        let first = if has_retired { file.read_u32().map_err(|_| "missing retired unit payload")? } else { first };
        let has_airports = first == AIRPORTS;
        let first = if has_airports { file.read_u32().map_err(|_| "missing airport payload")? } else { first };
        let has_walkers = first == WALKERS;
        let first = if has_walkers { file.read_u32().map_err(|_| "missing walker payload")? } else { first };
        let has_launches = first == LAUNCHES;
        let first = if has_launches { file.read_u32().map_err(|_| "missing launch payload")? } else { first };
        let has_held = first == HELD;
        let first = if has_held { file.read_u32().map_err(|_| "missing growth payload")? } else { first };
        let has_citizens = first == CITIZENS;
        let first = if has_citizens { file.read_u32().map_err(|_| "missing citizen queue payload")? } else { first };
        let has_parts = first == PARTS;
        let first = if has_parts { file.read_u32().map_err(|_| "missing unit parts payload")? } else { first };
        let has_herds = first == HERDS;
        let first = if has_herds { file.read_u32().map_err(|_| "missing herd payload")? } else { first };
        let has_models = first == MODELS;
        let first = if has_models { file.read_u32().map_err(|_| "missing model payload")? } else { first };
        let has_contacts = first == CONTACTS;
        let first = if has_contacts { file.read_u32().map_err(|_| "missing contact payload")? } else { first };
        let has_status = first == STATUS;
        let first = if has_status { file.read_u32().map_err(|_| "missing status payload")? } else { first };
        let has_patrols = first == PATROLS;
        let first = if has_patrols { file.read_u32().map_err(|_| "missing patrol payload")? } else { first };
        let has_pool = first == POOL;
        let first = if has_pool { file.read_u32().map_err(|_| "missing pool payload")? } else { first };
        let has_orders = first == GROUPS;
        let has_selections = first == SELECTIONS || has_orders;
        let first = if has_selections { file.read_u32().map_err(|_| "missing selection payload")? } else { first };
        let has_cargo = first == CARGO;
        let first = if has_cargo { file.read_u32().map_err(|_| "missing cargo payload")? } else { first };
        let header = if matches!(first, LOCATIONS | TAGGED_GOALS) {
            file.read_u32().map_err(|_| "missing goal payload")?
        } else {
            first
        };
        let version =
            if header == ACTIVE { file.read_u32().map_err(|_| "missing active unit payload")? } else { header };
        let (mixed, placed) = match version {
            MAGIC => (false, false),
            MIXED => (true, false),
            PLACED | CHAIN | FOOTPRINTS | REGION_FOOTPRINTS => (true, true),
            _ => return Err("unknown unit archive"),
        };
        let scope = file.read_u8().map_err(|_| "missing unit scope")?;
        let roster_only = scope == ROSTER;
        let player = match scope {
            ALL | ROSTER => None,
            slot => Some(PlayerId::new(slot).ok_or("invalid unit seat")?),
        };
        let mut rows = BTreeMap::new();
        for _ in 0..file.read_u32().map_err(|_| "missing unit count")? {
            let (id, mut row) = Row::read(&mut file).map_err(|_| "invalid unit record")?;
            if mixed {
                let flags = file.read_u8().map_err(|_| "missing unit kind")?;
                if flags & 1 == 0
                    && flags & (WITH_ROLL | WITH_EXTENSION | DETACHED_FROM_AI | WITH_FLIGHT | resources::FLAGS) != 0
                {
                    return Err("invalid unit kind");
                }
                row.binding.stored = flags & 2 != 0;
                if flags & 1 != 0 {
                    row.idle = Some(Idle::read(&mut file, flags).map_err(|_| "invalid idle unit")?);
                    row.resources = Resources::read(flags, &mut file).map_err(|_| "invalid resource links")?;
                }
            }
            if rows.last_key_value().is_some_and(|(&previous, _)| previous >= id) {
                return Err("unordered unit IDs");
            }
            rows.insert(id, row);
        }
        let placement = if placed {
            Some(Placement::read(&mut file, rows.len(), version).map_err(|_| "invalid placement")?)
        } else {
            None
        };
        if mixed && !placed && !rows.values().any(|row| row.idle.is_some() || row.binding.stored) {
            return Err("missing extended unit in mixed archive");
        }
        let activity = if header == ACTIVE { Activity::read(&mut file, rows.len())? } else { Activity::default() };
        let queued = if matches!(first, LOCATIONS | TAGGED_GOALS) {
            QueuedGoals::read(&mut file, first == TAGGED_GOALS).map_err(|_| "invalid queued goals")?
        } else {
            QueuedGoals::default()
        };
        let cargo = if has_cargo {
            Cargo::read(&mut file, rows.len()).map_err(|_| "invalid cargo section")?
        } else {
            Cargo::default()
        };
        let selections = if has_selections {
            Selections::read(&mut file, rows.len(), has_orders).map_err(|_| "invalid selection section")?
        } else {
            Selections::default()
        };
        let pool = if has_pool {
            if player.is_some() {
                return Err("partial unit pool");
            }
            PoolCheckpoint::read(&mut file, rows.len()).map_err(|_| "invalid unit pool")?
        } else {
            PoolCheckpoint::default()
        };
        let patrols = if has_patrols {
            let routes = Patrols::read(&mut file, rows.len())?;
            if player.is_some() || !routes.present() {
                return Err("invalid patrol section");
            }
            routes
        } else {
            Patrols::default()
        };
        if has_status {
            let count = file.read_u32().map_err(|_| "missing status count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid status count");
            }
            let mut previous = None;
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing status ID")?);
                let unit =
                    rows.get_mut(&id).and_then(|row| row.idle.as_mut()).ok_or("missing complex unit for status")?;
                unit.status = idle::Status::read(&mut file, unit).map_err(|_| "invalid unit status")?;
                if previous.is_some_and(|last| last >= id) || unit.status == idle::Status::default() {
                    return Err("noncanonical unit status");
                }
                previous = Some(id);
            }
        }
        let contacts = if has_contacts { Contacts::read(&mut file, rows.len())? } else { Contacts::default() };
        if has_models {
            models::read(&mut rows, &mut file).map_err(|_| "invalid unit models")?;
        }
        let herds = if has_herds {
            Herds::read(&mut file, rows.len()).map_err(|_| "invalid herd section")?
        } else {
            Herds::default()
        };
        let parts = if has_parts {
            Parts::read(&mut file, rows.len()).map_err(|_| "invalid unit parts")?
        } else {
            Parts::default()
        };
        let citizens = if has_citizens {
            Citizens::read(&mut file, rows.len()).map_err(|_| "invalid citizen queues")?
        } else {
            Citizens::default()
        };
        let held = if has_held {
            Held::read(&mut file, rows.len()).map_err(|_| "invalid growth links")?
        } else {
            Held::default()
        };
        let launches = if has_launches {
            Launches::read(&mut file, rows.len()).map_err(|_| "invalid launches")?
        } else {
            Launches::default()
        };
        let mut walkers = BTreeSet::new();
        if has_walkers {
            let count = file.read_u32().map_err(|_| "missing walker count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid walker count");
            }
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing walker")?);
                if walkers.last().is_some_and(|&prior| prior >= id) {
                    return Err("invalid walker order");
                }
                walkers.insert(id);
            }
        }
        let airports = if has_airports {
            Airports::read(&mut file, rows.len()).map_err(|_| "invalid airports")?
        } else {
            Airports::default()
        };
        if has_retired {
            let count = file.read_u32().map_err(|_| "missing retired count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid retired count");
            }
            let mut last = None;
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing retired ID")?);
                if last.is_some_and(|prev| prev >= id) {
                    return Err("invalid retired order");
                }
                rows.get_mut(&id).ok_or("unknown retired unit")?.retired = true;
                last = Some(id);
            }
        }
        if has_dying {
            let count = file.read_u32().map_err(|_| "missing dying count")? as usize;
            if count == 0 || count > rows.len() {
                return Err("invalid dying count");
            }
            let mut last = None;
            for _ in 0..count {
                let id = SavedUnitId::new(file.read_u32().map_err(|_| "missing dying unit")?);
                if last.is_some_and(|prior| prior >= id) {
                    return Err("unordered dying units");
                }
                rows.get_mut(&id).ok_or("unknown dying unit")?.dying = true;
                last = Some(id);
            }
        }
        if file.position() as usize != bytes.len() {
            return Err("trailing unit bytes");
        }
        let archive = Self {
            airports,
            walkers,
            launches,
            held,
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
        archive.validate()?;
        Ok(archive)
    }
}
