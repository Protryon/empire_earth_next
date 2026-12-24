//! `EEComputerPlayer`'s rules that need no game (AI Thread cluster round 7; were EEComputerPlayer.cpp and
//! EEAIFunctionObjects.cpp): the favourite unit screener's tests (`EEAIFOFavoriteUnitScreener::Screen` and the four
//! `EECPUSFavoriteUnitsScreen::IsFavorite*`), the hero count (`EECPUGatherHeroesCount` over `EECPGatherUnits`), the
//! kind of a payment (`Pay`'s TEST ONLY spending trace), the stranded unit test (`RestoreManagers`), the civilization
//! note's hash (`ChooseCivilization`'s CPEV word) and the CPEV method ids. The game glue is [`super::player_game`].

// `c_long` is 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast)]
// the constants the game glue (player_game.rs, absent from a test binary) reads
#![cfg_attr(test, allow(dead_code))]

use super::place_capture;
use crate::app::capture::Recording;
use crate::ids::{CenterHandle, PlayerHandle, UnitHandle};
use crate::unit_ids::{Domains, EEUnitCategory};
use std::sync::Arc;

/// After path cancellation, the event's unit ID and the retained kill-list
/// entry must refer to the same owner and unit generation.
pub(crate) fn unit_stranded(world: &mut crate::World, unit: UnitHandle) {
    use super::Selection;
    use crate::units::{
        player::PlayerMutation,
        player_kind::{Recipient, Stranded},
    };
    let Some((_, Some(controller))) = Recipient::Unit(unit).select_in(world) else { return };
    let player = controller.handle();
    let mut scope = place_capture::event_in(world, &controller.ai_session().recording, player, cpev::UNIT_STRANDED);
    if let Some(note) = scope.as_mut() {
        note.word(super::LiveUnit(unit.into()).select_in(world).map_or(0xffff_fffe, |u| u.id()));
    }
    Stranded { player, unit: Some(unit) }.apply_in(world);
    if let Some(note) = scope {
        note.finish_event(world);
    }
}

/// UnitAdded has no gameplay callbacks. Capture the input and the updated
/// placement from the same borrow, even for an absent placement or unit.
pub(super) fn unit_added(world: &mut crate::World, player: PlayerHandle, unit: UnitHandle, recording: &Arc<Recording>) {
    use super::Selection;
    let mut scope = place_capture::placement_in(world, recording, player, plce::UNIT_ADDED);
    let view = super::LiveUnit(unit.into()).select_in(world);
    if let Some(note) = scope.as_mut() {
        note.word(view.as_ref().map_or(0xffff_fffe, |u| u.id()));
    }
    let facts = view.map(|u| {
        let info = super::place_world::unit_info_in(world, u);
        let terrain = super::place_world::Terrain::from_world(world).terrain(info.tile);
        (info, terrain)
    });
    let placement =
        world.player_by_handle_mut(player).and_then(|p| p.computer_mut()).and_then(|c| c.objects.placement.as_mut());
    let placement = placement.map(|p| {
        if let Some((info, terrain)) = facts {
            Arc::make_mut(p).unit_added(info, terrain);
        }
        &**p
    });
    if let Some(mut note) = scope {
        note.record_state(placement);
        note.finish_placement(world);
    }
}

/// Snapshot only a single building's recipients. A centre callback can
/// change the order and contents of the lists before the next building.
pub(super) fn building_centers(world: &crate::World, player: PlayerHandle) -> Vec<CenterHandle> {
    let p = world.player_by_handle(player).expect("registered player");
    p.computer().expect("computer player").fields.lists().handles().collect()
}

/// Resolve only through the next adoption. A centre callback may replace
/// or reclassify a later unit in the original swap list.
pub(super) fn next_drop_site(
    world: &crate::World,
    player: PlayerHandle,
    pairs: &[(UnitHandle, UnitHandle)],
    remaining: &mut std::ops::Range<usize>,
) -> Option<(UnitHandle, Vec<CenterHandle>)> {
    remaining.find_map(|i| {
        let new = pairs[i].1;
        super::read_unit_in(world, new, |w, u| u.class_in(w).is_some_and(|c| c.unit_class().fields.is_drop_site()))
            .unwrap_or(false)
            .then(|| (new, building_centers(world, player)))
    })
}

/// The replay only edits placement, so the roster cannot change between
/// units. Keep its order and publish mActive after the last PLCE record.
pub fn set_active_in(world: &mut crate::World, player: PlayerHandle, active: bool) {
    let owner = world.player_by_handle(player).expect("registered player");
    let recording = &owner.ai_session().recording;
    let mut scope = place_capture::event_in(world, recording, player, cpev::SET_ACTIVE);
    if let Some(note) = scope.as_mut() {
        note.word(u32::from(active));
    }
    if active && !owner.computer().expect("computer player").fields.mActive {
        let recording = recording.clone();
        let units: Vec<_> = crate::world::PlayerView::from_player(owner)
            .units_in(world)
            .filter_map(|u| u.complex_unit_in(world).map(|c| c.key()))
            .collect();
        for unit in units {
            unit_added(world, player, unit, &recording);
        }
    }
    let p = world.player_by_handle_mut(player).expect("registered player");
    p.computer_mut().expect("computer player").fields.mActive = active;
    if let Some(scope) = scope {
        scope.finish_event(world);
    }
}

pub(super) struct ClearAfterCenters<'a> {
    pub player: PlayerHandle,
    pub recording: &'a Arc<Recording>,
}

impl crate::units::player::PlayerMutation for ClearAfterCenters<'_> {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        let p = world.player_by_handle_mut(self.player).expect("registered player");
        p.computer_mut().expect("computer player").fields.mIsStarted = false;
        let mut scope = place_capture::placement_in(world, self.recording, self.player, plce::RESET);
        let p = world.player_by_handle_mut(self.player).expect("registered player");
        let cp = p.computer_mut().expect("computer player");
        if let Some(placement) = cp.objects.placement.as_mut() {
            Arc::make_mut(placement).reset();
        }
        if let Some(note) = scope.as_mut() {
            note.record_state(cp.objects.placement.as_deref());
        }
        cp.fields.lists_mut().zones.clear();
        if let Some(note) = scope {
            note.finish_placement(world);
        }
    }
}

/// Tick deadlines share the same player snapshot. A regroup can run
/// callbacks, so finish reads the current fields again after regrouping.
pub(super) struct TickTimers {
    pub decay: bool,
    pub population: bool,
}

impl TickTimers {
    pub fn read(player: &crate::world::Player, time: u32) -> Self {
        let f = &player.computer().expect("computer player").fields;
        Self {
            decay: player.saved.mCombatState == 2
                && player.fields.mNumAttacks == 0
                && time.wrapping_sub(f.mLastDamagedTime as u32) > 60_000,
            population: time >= f.mNextPopulationTime as u32,
        }
    }

    pub fn finish(player: &mut crate::world::Player, time: u32, regrouped: bool) -> bool {
        let due = Self::read(player, time);
        if due.decay {
            player.saved.mCombatState = 1;
        }
        let f = &mut player.computer_mut().expect("computer player").fields;
        if regrouped {
            f.mRegroupPending = false;
        }
        if due.decay {
            f.mNextEnableTime = 0;
            f.mBuildingDamaged = false;
            f.mCitizenDamaged = false;
        }
        due.population
    }
}

/// Resume only after the previous operation has returned. The regroup
/// callback may replace the player records or change either deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tick {
    Begin,
    Regroup,
    Population,
    Engine,
    Skip,
}

impl Tick {
    pub(super) fn resume(self, player: &mut crate::world::Player, time: u32) -> Self {
        match self {
            Self::Begin => {
                let computer = player.computer().expect("computer player");
                if computer.objects.placement.is_none() || player.objects.mTechnologies.is_none() {
                    return Self::Skip;
                }
                if computer.fields.mRegroupPending {
                    return Self::Regroup;
                }
            }
            Self::Regroup => {}
            Self::Population | Self::Engine | Self::Skip => unreachable!("completed strategy tick"),
        }
        if TickTimers::finish(player, time, self == Self::Regroup) {
            Self::Population
        } else {
            Self::Engine
        }
    }
}

/// The CPEV captures the old deadline. Advance it immediately after the
/// population record closes, before the engine's first strategy scan.
pub(super) fn finish_population(player: &mut crate::world::Player, time: u32) {
    player.computer_mut().expect("computer player").fields.mNextPopulationTime = time.wrapping_add(60000) as i32;
}

/// The defender samples its class before applying damage. Each stage
/// rechecks the live player after the preceding reaction has returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DamageStep {
    Naval,
    Citizen,
    Danger,
}

pub(super) type DamageSteps = std::iter::Flatten<std::array::IntoIter<Option<DamageStep>, 3>>;
pub(super) fn damage_steps(category: Option<EEUnitCategory>, attacker: i32) -> DamageSteps {
    let citizen =
        matches!(category, Some(EEUnitCategory::kUnitCategoryNavalCitizen | EEUnitCategory::kUnitCategoryLandCitizen));
    [
        (attacker > 0).then_some(DamageStep::Naval),
        citizen.then_some(DamageStep::Citizen),
        (attacker > 0 && category == Some(EEUnitCategory::kUnitCategoryLandCitizen)).then_some(DamageStep::Danger),
    ]
    .into_iter()
    .flatten()
}

/// Grant the lobby bonus exactly once before the first activity check.
pub(super) fn start_player(player: &mut crate::world::Player, extra: bool) {
    let bonus = if extra { player.computer().expect("computer player").fields.mExtraResources as i32 } else { 0 };
    let caps = &mut player.saved.mResourceCaps;
    for resource in [RESOURCE_GOLD, RESOURCE_IRON] {
        caps[resource] = caps[resource].wrapping_add(bonus);
    }
    player.computer_mut().expect("computer player").fields.mIsStarted = true;
}

/// Resume a seat after each callback. Retain only the index: killing a
/// unit can change both the list's contents and the live ID mapping.
#[derive(Default)]
pub(super) enum TurnCursor {
    #[default]
    Start,
    Strategy(Tick),
    Engine,
    Kills,
    AfterKill(usize),
    AfterRelease(usize),
}

/// First-turn decisions sample the map only after any initial regroup
/// callback. Bonus eligibility remains pending through the file request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Start {
    Islands,
    Select,
    Bonus,
    Running,
}

impl Start {
    pub fn new(starting: bool) -> Self {
        if starting {
            Self::Islands
        } else {
            Self::Running
        }
    }

    pub fn islands(&mut self, fields: &mut super::fields::EeCpFields, time: u32) -> bool {
        debug_assert_eq!(*self, Self::Islands);
        *self = Self::Select;
        fields.begin_island_expansion(time)
    }

    pub fn take_bonus(&mut self) -> bool {
        if *self != Self::Bonus {
            return false;
        }
        *self = Self::Running;
        true
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CivilizationMap {
    pub epoch: i32,
    pub waterless: bool,
    pub space: bool,
}

impl CivilizationMap {
    pub fn for_new_game(world: &crate::World, player: PlayerHandle) -> Option<Self> {
        let map = match crate::world::WorldView::from_world(world) {
            Some(header) => {
                if header.lobby_options().get().mLoadType != 0 {
                    return None;
                }
                header.map()
            }
            None => {
                if world.standalone_options.as_ref().is_some_and(|options| options.mLoadType != 0) {
                    return None;
                }
                crate::world::MapView::from_world(world)
            }
        };
        let player = world.player_by_handle(player).expect("registered player");
        // A preselected civilization has already paid for its upgrades. Do
        // not replace it with a random premade on the first computer turn.
        if player.saved.mCivUpgradesPurchased && player.saved.mCivilizationLocked {
            return None;
        }
        let epoch = player
            .objects
            .mTechnologies
            .map_or(super::events::CP_TECH_NONE, |id| world.tech().tree_fields(id).mCurrentEpoch);
        let (waterless, space) = map
            .map(|view| {
                let map = view.as_map();
                let flags = i64::from(map.fields.mMapCharacteristics);
                (flags & MAP_WATERLESS == MAP_WATERLESS, map.terrain.is_space_map())
            })
            .unwrap_or_default();
        Some(Self { epoch, waterless, space })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum TurnAction {
    Civilization(super::events::CivilizationFile),
    Regroup,
    Engine { population: bool },
    Kill(Option<UnitHandle>),
    Release(Option<UnitHandle>),
}

impl TurnCursor {
    /// Initialize the strategy state only for an active non-observer.
    /// Once a callback has run, never repeat the initial activity check.
    pub fn begin_in<'w>(
        &mut self,
        world: &'w mut crate::World,
        player: PlayerHandle,
        bonus: Option<bool>,
    ) -> Option<&'w mut crate::world::Player> {
        if !matches!(self, Self::Start) {
            return None;
        }
        if let Some(extra) = bonus {
            start_player(world.player_by_handle_mut(player).expect("registered player"), extra);
        }
        let p = world.player_by_handle(player).expect("registered player");
        if p.rts.mObserverMode || crate::world::PlayerView::from_player(p).first_unit_in(world).is_none() {
            *self = Self::Kills;
            return None;
        }
        *self = Self::Strategy(Tick::Begin);
        world.player_by_handle_mut(player)
    }

    /// Flee orders, centre lookups and price capture can each pause a
    /// strategy step. Its kill list becomes visible only after Lua returns.
    pub fn finish_engine(&mut self) {
        debug_assert!(matches!(self, Self::Engine));
        *self = Self::Kills;
    }

    pub fn next_in(&mut self, world: &mut crate::World, player: PlayerHandle, time: u32) -> Option<TurnAction> {
        if matches!(self, Self::Engine) {
            return Some(TurnAction::Engine { population: false });
        }
        if matches!(self, Self::AfterRelease(0)) {
            return None;
        }
        if let Self::Strategy(phase) = *self {
            let p = world.player_by_handle_mut(player).expect("registered player");
            match phase.resume(p, time) {
                Tick::Regroup => {
                    *self = Self::Strategy(Tick::Regroup);
                    return Some(TurnAction::Regroup);
                }
                next @ (Tick::Population | Tick::Engine) => {
                    *self = Self::Engine;
                    return Some(TurnAction::Engine { population: next == Tick::Population });
                }
                Tick::Skip => *self = Self::Kills,
                Tick::Begin => unreachable!("strategy did not advance"),
            }
        }
        let p = world.player_by_handle(player).expect("registered player");
        let kills = &p.computer().expect("computer player").fields.lists().kill;
        let resolve = |index: usize| crate::units::ffi::UnitLookup::Live.resolve_in(world, kills[index]);
        let remaining = match *self {
            Self::Start | Self::Strategy(_) | Self::Engine => unreachable!(),
            Self::Kills => kills.len(),
            Self::AfterKill(i) => {
                *self = Self::AfterRelease(i);
                return Some(TurnAction::Release(resolve(i)));
            }
            Self::AfterRelease(i) => i,
        };
        let i = remaining.checked_sub(1)?;
        *self = Self::AfterKill(i);
        Some(TurnAction::Kill(resolve(i)))
    }
}

/// Commit the completed seat and release its deferred kill list together.
/// A profile observer must see an empty kill list and the original seat.
/// After it returns, advance with no player to avoid clearing new entries.
pub(crate) fn finish_turn(
    active: Option<&mut super::fields::EeCpFields>,
    profiling: bool,
    mut cursor: crate::units::world_save::SavedSchedule,
    seats: usize,
    interval: u32,
    time: u32,
) -> crate::units::world_save::SavedSchedule {
    if let Some(fields) = active {
        fields.lists_mut().kill.clear();
        if profiling {
            return cursor;
        }
    }
    cursor.next_player += 1;
    if cursor.next_player as usize == seats {
        cursor.next_player = 0;
    }
    cursor.next_time = interval.wrapping_add(time);
    cursor
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BaseTile {
    pub handle: UnitHandle,
    pub id: u32,
    pub tile: (i32, i32),
}

/// Bases eligible for SendToNearestBase, in the roster order used for
/// both the capture and the tie-breaking input to MSVC sort.
pub(super) fn base_tiles(world: &crate::World, slot: usize, base: i32) -> Vec<BaseTile> {
    // Use an installed player only in standalone simulation. In the game,
    // loading can stage a replacement before publishing it in the roster.
    let Some(owner) = crate::ai::MatchRoster::current(world).and_then(|roster| roster.player(slot)) else {
        return Vec::new();
    };
    owner
        .units_in(world)
        .filter(|u| u.class_in(world).is_some_and(|c| c.unit_type() as u32 == base as u32))
        .map(|u| BaseTile { handle: u.key(), id: u.id(), tile: (u.rts_fields().mTileX, u.rts_fields().mTileY) })
        .collect()
}

/// The transport is detached even if the queue was missing. Relink only
/// after a successful insertion and its goal owner callback.
pub(super) struct ReturnToBase {
    pub unit: UnitHandle,
    pub queued: bool,
}
impl crate::units::player::PlayerMutation for ReturnToBase {
    type Output = ();
    fn apply_in(self, world: &mut crate::World) {
        if self.queued {
            crate::units::goals::refresh_both_in(world, self.unit);
        }
        let Some(id) = super::unit_id_in(world, self.unit) else { return };
        let Some(unit) = world.units_mut().get_mut(id) else { return };
        if unit.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
            detach_unit(&mut unit.complex);
        }
    }
}

/// Load callbacks may change the manifest or remove units from the initial roster.
pub(super) fn next_idle_passenger(
    world: &crate::World,
    roster: &mut impl Iterator<Item = crate::ids::UnitId>,
    passengers: &[UnitHandle],
) -> Option<UnitHandle> {
    roster.find_map(|id| {
        let u = crate::world::UnitView::from_world_id(world, id)?;
        let complex = u.complex_key_in(world)?;
        let ty = u.class_in(world)?.unit_type();
        (matches!(ty, 0x20 | 0x1e0) && passengers.contains(&complex)).then_some(complex)
    })
}

/// Read the live goal, but only count cargo from the original transport
/// generation. A callback may have replaced the unit at this handle.
pub(super) fn empty_load_goal(world: &crate::World, unit: UnitHandle, original: Option<crate::ids::UnitId>) -> bool {
    crate::world::UnitView::from_world_handle(world, unit).is_some_and(|u| {
        u.goal_in(world).is_some_and(|g| g.0 == GOAL_LOAD_TRANSPORT) && (u.unit_id() != original || u.cargo_len() == 0)
    })
}

/// A held unit keeps its AI detachment. Both kinds leave their active group
/// after the borrow ends. The generation here predates transport callbacks.
pub(super) fn finish_idle(world: &mut crate::World, id: crate::ids::UnitId, held: bool) -> Option<crate::ids::GroupId> {
    let unit = world.units_mut().get_mut(id)?;
    if !held && unit.rts.mObjectKind.mValue == crate::units::kinds::EE_OBJECT_COMPLEX_UNIT {
        unit.complex.mIsDetachedFromAI = false;
    }
    crate::world::UnitView::from_world_id(world, id)?.active_group_id()
}

/// `DetachUnitFromAI` on an already resolved complex unit.
pub(crate) fn detach_unit(unit: &mut crate::world::unit_fields::EeUnitsComplexUnitFields) {
    unit.mIsDetachedFromAI = true;
    unit.mAIState = 290008;
}

/// CPEV's method ids (TEST ONLY; ee/EECPPlaceCapture.h had them as `kCpev*`).
pub(crate) mod cpev {
    pub(crate) const WORK_OUT_POPULATION: u32 = 1;
    pub(crate) const REGROUP: u32 = 2;
    pub(crate) const UPDATE_GROUPS: u32 = 3;
    pub(crate) const ENTER_EPOCH: u32 = 10;
    pub(crate) const CHOOSE_CIVILIZATION: u32 = 11;
    pub(crate) const PENDING_EPOCH: u32 = 12;
    pub(crate) const AVOIDS_ENEMIES: u32 = 13;
    pub(crate) const CAN_PRODUCE: u32 = 14;
    pub(crate) const RESTORE_MANAGERS: u32 = 15;
    pub(crate) const DAMAGE_TAKEN: u32 = 16;
    pub(crate) const UNIT_PLACED: u32 = 17;
    pub(crate) const UNIT_TAKEN: u32 = 18;
    pub(crate) const UNIT_COMPLETED: u32 = 19;
    pub(crate) const UNIT_GOAL_DONE: u32 = 20;
    pub(crate) const SET_ACTIVE: u32 = 21;
    pub(crate) const EPOCH_REACHED: u32 = 22;
    pub(crate) const UNIT_STRANDED: u32 = 23;
    pub(crate) const PAY_IMPROVEMENT: u32 = 24;
    pub(crate) const UNITS_SWAPPED: u32 = 25;
}

/// PLCE's method ids the glue opens (ee/EECPPlaceCapture.h `kPlce*`).
pub(crate) mod plce {
    pub(crate) const UNIT_ADDED: u32 = 24;
    pub(crate) const RESET: u32 = 25;
    pub(crate) const RESTORE: u32 = 26;
    pub(crate) const LOAD: u32 = 27;
    pub(crate) const SAVE: u32 = 28;
    pub(crate) const COUNT_OWN: u32 = 46;
}

// the unit classes' values the rules test (ee/EEUnitClassIDs.h, ee/EEUnit.h)
pub(crate) const AI_KIND_ANTI_TANK: u32 = 1;
pub(crate) const AI_KIND_SPECIAL: u32 = 3;
pub(crate) const AI_KIND_ANTI_AIR: u32 = 0xd;
pub(crate) const AI_KIND_ARTILLERY: u32 = 0x10;
pub(crate) const AI_KIND_SIEGE: u32 = 0x14;
pub(crate) const AI_KIND_HERO: u32 = 0x1b;
pub(crate) const AI_KIND_ANTI_SUB_HELICOPTER: u32 = 0x1c;
pub(crate) const AI_KIND_MECH_ZEUS: u32 = 0x1e;
pub(crate) const FAMILY_MINES: u32 = 0x16;
pub(crate) const TYPE_DOCK: i32 = ee_data::known::unit::B_DOCK;
pub(crate) const TYPE_AIRPORT: i32 = ee_data::known::unit::B_AIRPORT;
pub(crate) const PL_TYPE_PATH_POINT: u32 = ee_data::known::unit::PATHPOINT as u32;
pub(crate) const TYPE_SPACE_DOCK: i32 = ee_data::known::unit::B_SPACE_DOCK;
pub(crate) const TERRAIN_CLIFF: i64 = 9;
pub(crate) const TECH_NONE: i32 = 100000;
pub(crate) const GOAL_LOAD_TRANSPORT: u8 = 7;
pub(crate) const GOAL_UNLOAD_TRANSPORT: u8 = 8;
pub(crate) const ACTION_IDLE: i64 = 5000;
pub(crate) const TRIGGER_AT_RENDEZVOUS: i64 = 12011;
pub(crate) const RESOURCE_FOOD: i32 = 2;
pub(crate) const RESOURCE_GOLD: usize = 5;
pub(crate) const RESOURCE_IRON: usize = 6;
pub(crate) const CHEAT_COST: i64 = 1;
pub(crate) const CHEAT_REVEAL: i64 = 2;
pub(crate) const CHEAT_EPOCHS: i64 = 4;
pub(crate) const CHEAT_EXTRA: i64 = 8;
pub(crate) const NEXT_EVENT_UNIT_LOST: i32 = 0;
pub(crate) const MAP_WATERLESS: i64 = 2;
/// The unit sets the favourites leave out (gUnitSetManager's): air, sea, land, space.
pub(crate) const SET_AIR: i64 = 0x75;
pub(crate) const SET_SEA: i64 = 0x74;
pub(crate) const SET_LAND: i64 = 0x73;
pub(crate) const SET_SPACE: i64 = 0x98;

/// What the favourite screener reads of a class.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct FavoriteClass {
    pub epoch: i32,
    pub max_velocity: f32,
    pub attack: i32,
    pub category: EEUnitCategory,
    pub domains: Domains,
    pub ai_kind: u32,
    pub calamity_powers: bool,
    pub conversion_rate: f32,
    pub priest: bool,
    pub ammo_type: i32,
    pub medic: bool,
    pub transport: bool,
    pub family: u32,
    pub flies_over: bool,
    pub unit_type: u32,
}

/// The domain a class's favourite test is (`mDomains`: air before sea before space, else land).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Domain {
    Air,
    Sea,
    Space,
    Land,
}

pub(crate) fn domain(c: &FavoriteClass) -> Domain {
    if c.domains.has(Domains::AIR) {
        Domain::Air
    } else if c.domains.has(Domains::SEA) {
        Domain::Sea
    } else if c.domains.has(Domains::SPACE) {
        Domain::Space
    } else {
        Domain::Land
    }
}

/// `Screen`'s first test: a moving, attacking non-citizen within the epoch span.
pub(crate) fn screen_class(c: &FavoriteClass, epoch: i32, span: i32) -> bool {
    c.epoch <= epoch
        && epoch.wrapping_sub(c.epoch) <= span
        && c.max_velocity != 0.0
        && c.attack > 0
        && c.category != EEUnitCategory::kUnitCategoryLandCitizen
        && c.category != EEUnitCategory::kUnitCategoryNavalCitizen
}

/// One of the four `IsFavorite*` tests; `in_set(set)` answers `!GetSet(set)->IsEmpty()` and `Contains(type)` as
/// `Some(contains)` (None: the set is empty).
pub(crate) fn is_favorite(c: &FavoriteClass, d: Domain, mut in_set: impl FnMut(i64) -> Option<bool>) -> bool {
    if !(c.max_velocity != 0.0 && c.attack > 0) {
        return false;
    }
    let k = c.ai_kind;
    let excluded = match d {
        Domain::Air => {
            k == AI_KIND_HERO
                || c.calamity_powers
                || c.conversion_rate != 0.0
                || c.priest
                || c.ammo_type == 7
                || c.medic
                || k == AI_KIND_SPECIAL
                || c.transport
                || c.family == FAMILY_MINES
        }
        Domain::Sea | Domain::Space => {
            k == AI_KIND_HERO
                || c.medic
                || c.calamity_powers
                || c.conversion_rate != 0.0
                || c.priest
                || k == AI_KIND_SPECIAL
                || c.transport
                || c.family == FAMILY_MINES
        }
        Domain::Land => {
            k == AI_KIND_HERO
                || c.medic
                || c.calamity_powers
                || c.conversion_rate != 0.0
                || k == AI_KIND_ANTI_TANK
                || k == AI_KIND_SPECIAL
                || k == AI_KIND_SIEGE
                || k == AI_KIND_ANTI_AIR
                || k == AI_KIND_ARTILLERY
                || c.transport
                || c.family == FAMILY_MINES
        }
    };
    if excluded {
        return false;
    }
    let refused = match k {
        AI_KIND_SPECIAL | AI_KIND_ARTILLERY | AI_KIND_SIEGE | AI_KIND_ANTI_SUB_HELICOPTER | AI_KIND_MECH_ZEUS => true,
        AI_KIND_ANTI_AIR => d != Domain::Air,
        _ => false,
    };
    if refused {
        return false;
    }
    let set = match d {
        Domain::Air => SET_AIR,
        Domain::Sea => SET_SEA,
        Domain::Space => SET_SPACE,
        Domain::Land => SET_LAND,
    };
    let mut result = in_set(set).is_none_or(|has| !has);
    if d == Domain::Land && result && c.flies_over {
        result = in_set(SET_AIR).is_none_or(|has| !has);
    }
    result
}

/// A unit `GetHeroCount`'s class walk counts: complex, alive, no projectile, bomb, missile or path point.
pub(crate) fn hero_walk_counts(complex: bool, hit_points: i32, category: EEUnitCategory, unit_type: u32) -> bool {
    complex
        && hit_points > 0
        && category != EEUnitCategory::kUnitCategoryProjectile
        && category != EEUnitCategory::kUnitCategoryBomb
        && category != EEUnitCategory::kUnitCategoryMissile
        && unit_type != PL_TYPE_PATH_POINT
}

/// What a payment buys (`Pay`'s spending trace): 4 an epoch, 0 a citizen, 5 a fishing boat, 2 a building, 1 an
/// attack or defense unit, 7 another unit, 3 none (no class).
pub(crate) fn pay_kind(epoch: bool, class: Option<(EEUnitCategory, bool, bool)>) -> i32 {
    if epoch {
        return 4;
    }
    match class {
        None => 3,
        Some((EEUnitCategory::kUnitCategoryLandCitizen, _, _)) => 0,
        Some((EEUnitCategory::kUnitCategoryNavalCitizen, _, _)) => 5,
        Some((_, true, _)) => 2,
        Some((_, false, military)) => {
            if military {
                1
            } else {
                7
            }
        }
    }
}

/// `RestoreManagers`' stranded unit: placed, complex, on a cliff tile, no path point, no flier or ship, no projectile
/// and unable to move on cliffs (`can_move` asked last, as the original's `&&` chain). A load used to change tiles to
/// cliffs under the units. A save with the tiles' types does not, and what stands on a cliff there, such as a volcano,
/// stood on it in the saved game.
#[allow(clippy::too_many_arguments)]
pub(crate) fn stranded(
    version: (u32, u32),
    tile_x: i32,
    complex: bool,
    terrain: Option<i64>,
    unit_type: u32,
    domains: Domains,
    projectile: bool,
    can_move: impl FnOnce() -> bool,
) -> bool {
    !crate::save_versions::EESaveHasTileTypes(version.0, version.1)
        && tile_x != -10000
        && complex
        && terrain == Some(TERRAIN_CLIFF)
        && unit_type != PL_TYPE_PATH_POINT
        && !domains.has(Domains::AIR | Domains::SEA)
        && !projectile
        && !can_move()
}

/// Commit even when the requested file was unavailable. A map with no
/// eligible choice instead records the existing civilization unchanged.
pub(super) fn commit_civilization(player: &mut crate::world::Player, file: Option<&[u8]>) -> u32 {
    if let Some(name) = file {
        player.names.mCivilizationFile.assign_bytes(name);
    }
    civ_hash(&player.names.mCivilizationFile.bytes_vec())
}

/// `ChooseCivilization`'s CPEV note: the civilization file's name hashed `h * 31 + c` in an `unsigned long`.
pub(crate) fn civ_hash(name: &[u8]) -> u32 {
    name.iter().fold(0 as u32, |h, &c| h.wrapping_mul(31).wrapping_add(c as u32))
}

/// `EECPUnitTileDistanceLess`: the squared tile distance from `from` (`long` arithmetic).
pub(crate) fn tile_distance(from: (i32, i32), to: (i32, i32)) -> i32 {
    let dx = from.0.wrapping_sub(to.0);
    let dy = from.1.wrapping_sub(to.1);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_turn_grants_the_bonus_before_strategy_and_handles_wraparound() {
        let mut player = crate::world::Player::new_computer();
        player.computer_mut().unwrap().fields.mExtraResources = 5;
        player.saved.mResourceCaps[RESOURCE_GOLD] = i32::MAX;
        start_player(&mut player, true);
        assert!(player.computer().unwrap().fields.mIsStarted);
        assert_eq!(player.saved.mResourceCaps[RESOURCE_GOLD], i32::MIN + 4);
        assert_eq!(player.saved.mResourceCaps[RESOURCE_IRON], 5);
        assert_eq!(Tick::Begin.resume(&mut player, 7), Tick::Skip);
    }

    #[test]
    fn damage_rechecks_land_danger_only_after_naval_and_citizen_steps() {
        use DamageStep::*;
        assert_eq!(
            damage_steps(Some(EEUnitCategory::kUnitCategoryLandCitizen), 1).collect::<Vec<_>>(),
            [Naval, Citizen, Danger]
        );
        assert_eq!(
            damage_steps(Some(EEUnitCategory::kUnitCategoryNavalCitizen), 1).collect::<Vec<_>>(),
            [Naval, Citizen]
        );
        assert_eq!(damage_steps(Some(EEUnitCategory::kUnitCategoryLandCitizen), 0).collect::<Vec<_>>(), [Citizen]);
        assert_eq!(damage_steps(Some(EEUnitCategory::kUnitCategoryNavalTransport), 1).collect::<Vec<_>>(), [Naval]);
        assert!(damage_steps(Some(EEUnitCategory::kUnitCategoryNavalTransport), 0).next().is_none());
    }

    #[test]
    fn a_paid_and_locked_civilization_survives_the_first_computer_turn() {
        let mut world = crate::World::new();
        let id = crate::ids::PlayerId::new(1).unwrap();
        world.set_player(id, Box::new(crate::world::Player::new_computer()));
        let p = world.player_key(id).unwrap();
        world.player_by_handle_mut(p).unwrap().saved.mCivilizationLocked = true;
        assert!(CivilizationMap::for_new_game(&world, p).is_some());
        world.player_by_handle_mut(p).unwrap().saved.mCivUpgradesPurchased = true;
        assert!(CivilizationMap::for_new_game(&world, p).is_none());
    }

    #[test]
    fn civilization_capture_uses_the_committed_file_even_after_a_failed_load() {
        let mut p = crate::world::Player::new_computer();
        p.names.mCivilizationFile.ensure_allocated();
        p.names.mCivilizationFile.assign_bytes(b"Original");
        assert_eq!(commit_civilization(&mut p, None), civ_hash(b"Original"));
        assert_eq!(commit_civilization(&mut p, Some(b"Japan")), civ_hash(b"Japan"));
        assert_eq!(p.names.mCivilizationFile.bytes_vec(), b"Japan");
    }

    #[test]
    fn first_turn_consumes_the_bonus_once_after_selection() {
        let mut start = Start::new(true);
        assert!(!start.take_bonus());
        let mut fields = crate::cp::fields::EeCpFields { mLists: Some(Box::default()), ..Default::default() };
        assert!(start.islands(&mut fields, 30));
        assert_eq!(start, Start::Select);
        assert!(!start.take_bonus());
        start = Start::Bonus;
        assert!(start.take_bonus());
        assert!(!start.take_bonus());
        assert_eq!(start, Start::Running);
        assert!(!Start::new(false).take_bonus());
    }

    #[test]
    fn regroup_resumes_population_and_rebases_only_after_the_callback() {
        let mut player = crate::world::Player::new_computer();
        let fields = &mut player.computer_mut().unwrap().fields;
        fields.mRegroupPending = true;
        fields.mNextPopulationTime = 7;
        assert_eq!(Tick::Regroup.resume(&mut player, 7), Tick::Population);
        let fields = &player.computer().unwrap().fields;
        assert!(!fields.mRegroupPending);
        assert_eq!(fields.mNextPopulationTime, 7);
        finish_population(&mut player, u32::MAX);
        assert_eq!(player.computer().unwrap().fields.mNextPopulationTime, 59_999);
    }

    #[test]
    fn turn_resumes_on_the_live_player_and_visits_kills_only_after_the_engine() {
        let mut w = crate::World::new();
        let mut p = Box::new(crate::world::Player::new_computer());
        let computer = p.computer_mut().unwrap();
        computer.fields.mLists = Some(Box::default());
        computer.fields.mRegroupPending = true;
        computer.fields.mNextPopulationTime = 25;
        computer.objects.placement =
            Some(std::sync::Arc::new(super::super::placement::EeCpPlacementObj::new(PlayerHandle::fixture(1))));
        p.objects.mTechnologies = Some(crate::ids::TechTreeId::from_parts(0, 1));
        let (_, unit) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        p.objects.mFirstUnit = Some(unit);
        let player = w.register_unplaced_player(p);
        let mut cursor = TurnCursor::default();
        assert!(cursor.begin_in(&mut w, player, Some(false)).unwrap().computer().unwrap().fields.mIsStarted);
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Regroup));
        let fields = &mut w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields;
        fields.mNextPopulationTime = 7;
        fields.lists_mut().kill.push(2);
        w.unit_ids.register(2, UnitHandle::from_raw(202));
        assert!(cursor.begin_in(&mut w, player, None).is_none());
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Engine { population: true }));
        // Movement and capture can resume the engine multiple times. A
        // later callback may append a kill before Lua completes.
        for _ in 0..3 {
            assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Engine { population: false }));
            assert!(cursor.begin_in(&mut w, player, None).is_none());
        }
        w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().kill.push(3);
        w.unit_ids.register(3, UnitHandle::from_raw(303));
        cursor.finish_engine();
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Kill(Some(UnitHandle::fixture(303)))));
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Release(Some(UnitHandle::fixture(303)))));
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Kill(Some(UnitHandle::fixture(202)))));
    }

    #[test]
    fn skipped_strategy_still_drains_kills_and_resolves_each_release_again() {
        let mut w = crate::World::new();
        let mut p = Box::new(crate::world::Player::new_computer());
        p.computer_mut().unwrap().fields.mLists = Some(Box::default());
        let (_, unit) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        p.objects.mFirstUnit = Some(unit);
        let player = w.register_unplaced_player(p);
        let mut cursor = TurnCursor::default();
        assert!(cursor.begin_in(&mut w, player, None).is_some());
        w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().kill.extend([1, 2]);
        w.unit_ids.register(1, UnitHandle::from_raw(101));
        w.unit_ids.register(2, UnitHandle::from_raw(202));
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Kill(Some(UnitHandle::fixture(202)))));
        w.unit_ids.unregister(2, UnitHandle::from_raw(202));
        w.unit_ids.register(2, UnitHandle::from_raw(222));
        w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().kill.push(3);
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Release(Some(UnitHandle::fixture(222)))));
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Kill(Some(UnitHandle::fixture(101)))));
        w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().kill[0] = 2;
        assert_eq!(cursor.next_in(&mut w, player, 7), Some(TurnAction::Release(Some(UnitHandle::fixture(222)))));
        assert_eq!(cursor.next_in(&mut w, player, 7), None);
    }

    #[test]
    fn combat_decay_is_strict_across_clock_wrap_and_population_is_inclusive() {
        let mut p = crate::world::Player::new_computer();
        p.saved.mCombatState = 2;
        p.fields.mNumAttacks = 0;
        let f = &mut p.computer_mut().unwrap().fields;
        f.mLastDamagedTime = -100;
        f.mNextPopulationTime = 59_900;
        f.mNextEnableTime = 12;
        f.mBuildingDamaged = true;
        f.mCitizenDamaged = true;
        assert!(!TickTimers::read(&p, 59_899).population);
        assert!(TickTimers::finish(&mut p, 59_900, false));
        assert_eq!(p.saved.mCombatState, 2);
        assert_eq!(p.computer().unwrap().fields.mNextEnableTime, 12);
        assert!(TickTimers::finish(&mut p, 59_901, false));
        assert_eq!(p.saved.mCombatState, 1);
        let f = &p.computer().unwrap().fields;
        assert_eq!(f.mNextEnableTime, 0);
        assert!(!f.mBuildingDamaged && !f.mCitizenDamaged);
    }

    #[test]
    fn regroup_rechecks_attack_and_population_before_clearing_pending() {
        let mut p = crate::world::Player::new_computer();
        p.saved.mCombatState = 2;
        p.fields.mNumAttacks = 0;
        let f = &mut p.computer_mut().unwrap().fields;
        f.mRegroupPending = true;
        f.mLastDamagedTime = 1;
        f.mNextPopulationTime = 2;
        f.mCitizenDamaged = true;
        let due = TickTimers::read(&p, 70_000);
        assert!(due.decay && due.population);
        p.fields.mNumAttacks = 1;
        p.computer_mut().unwrap().fields.mNextPopulationTime = 80_000;
        assert!(!TickTimers::finish(&mut p, 70_000, true));
        assert_eq!(p.saved.mCombatState, 2);
        let f = &p.computer().unwrap().fields;
        assert!(!f.mRegroupPending && f.mCitizenDamaged);
    }

    #[test]
    fn idle_passengers_use_the_live_manifest_and_original_roster_generations() {
        let mut w = crate::World::new();
        let class = crate::ids::ClassId::new(3);
        let mut passenger = crate::world::UnitClass::new();
        passenger.fields.mUnitType = 0x20;
        w.unit_classes_mut().insert(class, passenger);
        let insert = |world: &mut crate::World| {
            let (id, handle) = world.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
            let u = world.units_mut().get_mut(id).unwrap();
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.unit.mComplexUnit = Some(id);
            u.unit.mUnitClass = Some(class);
            (id, handle)
        };
        let (first, a) = insert(&mut w);
        let (removed, _) = insert(&mut w);
        let (miss, b) = insert(&mut w);
        let (last, c) = insert(&mut w);
        let mut roster = [first, removed, miss, last].into_iter();
        assert_eq!(next_idle_passenger(&w, &mut roster, &[a, b]), Some(a));
        w.units_mut().remove(removed);
        let (_, replacement) = insert(&mut w);
        assert_eq!(next_idle_passenger(&w, &mut roster, &[replacement, c]), Some(c));
        assert_eq!(next_idle_passenger(&w, &mut roster, &[b]), None);
    }

    #[test]
    fn swap_adoptions_resume_with_live_classes_and_keep_duplicate_pairs() {
        let mut w = crate::World::new();
        let class = crate::ids::ClassId::new(2);
        let mut site = crate::world::UnitClass::new();
        site.fields.mUnitType = crate::unit_ids::EEUnitTypeID::kUnitTypeMechZeusPrototype as _;
        w.unit_classes_mut().insert(class, site);
        let (id, a) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        w.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        w.units_mut().get_mut(id).unwrap().unit.mUnitClass = Some(class);
        let (other, b) = w.units_mut().insert_unit(Box::new(crate::world::Unit::new(true)), false);
        w.units_mut().get_mut(other).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
        let gone = UnitHandle::fixture(usize::MAX);
        let pairs = [(gone, gone), (gone, a), (gone, a), (gone, b), (gone, b)];
        let mut cp = Box::new(crate::world::Player::new_computer());
        let mut lists = Box::<crate::cp::lists::EeCpLists>::default();
        lists.list_center(crate::cp::lists::new_center(), false);
        let first = lists.handle_at(0);
        cp.computer_mut().unwrap().fields.mLists = Some(lists);
        let player = w.register_unplaced_player(cp);
        let mut remaining = 0..pairs.len();
        assert_eq!(next_drop_site(&w, player, &pairs, &mut remaining), Some((a, vec![first])));
        w.units_mut().get_mut(id).unwrap().unit.mUnitClass = None;
        w.units_mut().get_mut(other).unwrap().unit.mUnitClass = Some(class);
        let lists = w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut();
        lists.list_center(crate::cp::lists::new_center(), true);
        let front = lists.handle_at(0);
        assert_eq!(next_drop_site(&w, player, &pairs, &mut remaining), Some((b, vec![front, first])));
        w.player_by_handle_mut(player).unwrap().computer_mut().unwrap().fields.lists_mut().centers.take();
        assert_eq!(next_drop_site(&w, player, &pairs, &mut remaining), Some((b, vec![])));
        assert_eq!(next_drop_site(&w, player, &pairs, &mut remaining), None);
    }

    #[test]
    fn activation_records_each_complex_once_in_roster_order_until_cleared() {
        let mut world = crate::World::new();
        let insert_complex = |w: &mut crate::World| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (id, handle) = w.units_mut().insert_unit(u, false);
            w.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            (id, handle)
        };
        let (first, handle) = insert_complex(&mut world);
        let (second, _) = insert_complex(&mut world);
        world.units_mut().get_mut(first).unwrap().rts.mNext = Some(second);
        let mut p = Box::new(crate::world::Player::new_computer());
        p.computer_mut().unwrap().fields.mActive = false;
        p.objects.mFirstUnit = Some(handle);
        let player = world.register_unplaced_player(p);
        let active = |w: &crate::World| w.player_by_handle(player).unwrap().computer().unwrap().fields.mActive;
        #[derive(Clone, Default)]
        struct Sink(Arc<std::sync::Mutex<Vec<u8>>>);
        impl std::io::Write for Sink {
            fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
                self.0.lock().unwrap().extend_from_slice(bytes);
                Ok(bytes.len())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        let recording = world.player_by_handle(player).unwrap().ai_session().recording.clone();
        let sink = Sink::default();
        recording.attach(sink.clone(), &[]).unwrap();
        world.units_mut().get_mut(first).unwrap().rts.mUnitID = 42;
        world.units_mut().get_mut(second).unwrap().rts.mUnitID = 39;
        assert!(!active(&world));
        set_active_in(&mut world, player, true);
        assert!(active(&world));
        set_active_in(&mut world, player, true);
        set_active_in(&mut world, player, false);
        assert!(!active(&world));
        recording.flush().unwrap();
        let bytes = sink.0.lock().unwrap();
        let (words, remainder) = bytes.as_chunks::<4>();
        assert!(remainder.is_empty());
        let words: Vec<_> = words.iter().copied().map(u32::from_le_bytes).collect();
        let tag = u32::from_le_bytes(*b"PLCE");
        assert_eq!(words, [tag, 16, plce::UNIT_ADDED, u32::MAX, 1, 42, tag, 16, plce::UNIT_ADDED, u32::MAX, 1, 39]);
    }

    #[test]
    fn clearing_resets_placement_without_mutating_a_retained_snapshot() {
        use crate::units::player::PlayerMutation;
        let mut world = crate::World::new();
        let mut p = Box::new(crate::world::Player::new_computer());
        let cp = p.computer_mut().unwrap();
        cp.fields.mLists = Some(Box::default());
        cp.fields.mIsStarted = true;
        let mut placement = super::super::placement::EeCpPlacementObj::new(PlayerHandle::fixture(1));
        placement.town = [1, 2];
        let snapshot = Arc::new(placement);
        cp.objects.placement = Some(snapshot.clone());
        let player = world.register_unplaced_player(p);
        ClearAfterCenters { player, recording: &Arc::default() }.apply_in(&mut world);
        let cp = world.player_by_handle(player).unwrap().computer().unwrap();
        assert!(!cp.fields.mIsStarted);
        assert_eq!(cp.objects.placement.as_ref().unwrap().town, [crate::cp::place_host::CP_NO_TILE; 2]);
        assert_eq!(snapshot.town, [1, 2]);
    }

    #[test]
    fn transport_without_a_queue_is_detached_until_unheld_and_idle() {
        use crate::units::player::PlayerMutation;
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let (id, handle) = world.units_mut().insert_unit(unit, false);
        ReturnToBase { unit: handle, queued: false }.apply_in(&mut world);
        assert!(!empty_load_goal(&world, handle, Some(id)));
        assert_eq!(world.units().get(id).unwrap().complex.mAIState, 290008);
        assert!(world.units().get(id).unwrap().complex.mIsDetachedFromAI);
        assert!(finish_idle(&mut world, id, true).is_none());
        assert!(world.units().get(id).unwrap().complex.mIsDetachedFromAI);
        assert!(finish_idle(&mut world, id, false).is_none());
        assert!(!world.units().get(id).unwrap().complex.mIsDetachedFromAI);
        world.units_mut().remove(id);
        assert!(finish_idle(&mut world, id, false).is_none());
    }

    #[test]
    fn profiling_keeps_the_current_seat_until_the_clock_sample() {
        let mut fields = crate::cp::fields::EeCpFields { mLists: Some(Box::default()), ..Default::default() };
        fields.lists_mut().kill.push(31);
        let cursor = finish_turn(None, false, Default::default(), 2, 500, 42);
        let mut without_trace = crate::cp::fields::EeCpFields { mLists: Some(Box::default()), ..Default::default() };
        without_trace.lists_mut().kill.push(31);
        let expected = finish_turn(Some(&mut without_trace), false, cursor, 2, 500, 542);
        let paused = finish_turn(Some(&mut fields), true, cursor, 2, 500, 542);
        assert_eq!((paused.next_player, paused.next_time), (1, 542));
        assert!(fields.lists().kill.is_empty());
        fields.lists_mut().kill.push(43);
        let committed = finish_turn(None, false, paused, 2, 500, 542);
        assert_eq!((committed.next_player, committed.next_time), (0, 1042));
        assert_eq!((committed.next_player, committed.next_time), (expected.next_player, expected.next_time));
        assert_eq!(fields.lists().kill, [43]);
    }

    #[test]
    fn active_and_skipped_turns_advance_exactly_one_seat() {
        let mut fields = crate::cp::fields::EeCpFields { mLists: Some(Box::default()), ..Default::default() };
        fields.lists_mut().kill.push(9);
        let cursor = finish_turn(None, false, Default::default(), 2, 500, 42);
        assert_eq!((cursor.next_player, cursor.next_time), (1, 542));
        assert_eq!(fields.lists().kill, [9]);
        let cursor = finish_turn(Some(&mut fields), false, cursor, 2, 500, u32::MAX);
        assert_eq!((cursor.next_player, cursor.next_time), (0, 499));
        assert!(fields.lists().kill.is_empty());
    }

    fn soldier() -> FavoriteClass {
        FavoriteClass {
            epoch: 3,
            max_velocity: 1.5,
            attack: 4,
            category: EEUnitCategory::kUnitCategoryResource,
            ai_kind: 5,
            ..Default::default()
        }
    }

    #[test]
    fn the_screener_takes_moving_attackers_of_the_span() {
        let c = soldier();
        assert!(screen_class(&c, 3, 0));
        assert!(screen_class(&c, 5, 2));
        assert!(!screen_class(&c, 5, 1));
        assert!(!screen_class(&c, 2, 9));
        assert!(!screen_class(&FavoriteClass { category: EEUnitCategory::kUnitCategoryLandCitizen, ..c }, 3, 0));
        assert!(!screen_class(&FavoriteClass { max_velocity: 0.0, ..c }, 3, 0));
    }

    #[test]
    fn the_domains_go_air_sea_space_land() {
        assert_eq!(domain(&FavoriteClass { domains: Domains::AIR | Domains::SEA, ..soldier() }), Domain::Air);
        assert_eq!(domain(&FavoriteClass { domains: Domains::SEA | Domains::SPACE, ..soldier() }), Domain::Sea);
        assert_eq!(domain(&FavoriteClass { domains: Domains::SPACE, ..soldier() }), Domain::Space);
        assert_eq!(domain(&soldier()), Domain::Land);
    }

    #[test]
    fn the_favourite_tests_leave_out_their_kinds_and_sets() {
        let c = soldier();
        assert!(is_favorite(&c, Domain::Land, |_| None));
        assert!(!is_favorite(&c, Domain::Land, |s| Some(s == SET_LAND)));
        assert!(is_favorite(&c, Domain::Land, |s| Some(s == SET_AIR)));
        // a flier on land also tests the air set
        let flier = FavoriteClass { flies_over: true, ..c };
        assert!(!is_favorite(&flier, Domain::Land, |s| Some(s == SET_AIR)));
        // anti-air: refused at sea, kept in the air
        let aa = FavoriteClass { ai_kind: AI_KIND_ANTI_AIR, ..c };
        assert!(!is_favorite(&aa, Domain::Sea, |_| None));
        assert!(is_favorite(&aa, Domain::Air, |_| None));
        assert!(!is_favorite(&aa, Domain::Land, |_| None));
        // anti-tank only on land; ammo 7 only in the air
        let at = FavoriteClass { ai_kind: AI_KIND_ANTI_TANK, ..c };
        assert!(!is_favorite(&at, Domain::Land, |_| None));
        assert!(is_favorite(&at, Domain::Sea, |_| None));
        let ammo = FavoriteClass { ammo_type: 7, ..c };
        assert!(!is_favorite(&ammo, Domain::Air, |_| None));
        assert!(is_favorite(&ammo, Domain::Space, |_| None));
        assert!(!is_favorite(&FavoriteClass { ai_kind: AI_KIND_HERO, ..c }, Domain::Sea, |_| None));
    }

    #[test]
    fn the_hero_walk_and_the_pay_kinds() {
        assert!(hero_walk_counts(true, 1, EEUnitCategory::kUnitCategoryResource, 2));
        assert!(!hero_walk_counts(true, 0, EEUnitCategory::kUnitCategoryResource, 2));
        assert!(!hero_walk_counts(true, 1, EEUnitCategory::kUnitCategoryMissile, 2));
        assert!(!hero_walk_counts(true, 1, EEUnitCategory::kUnitCategoryResource, PL_TYPE_PATH_POINT));
        assert_eq!(pay_kind(true, None), 4);
        assert_eq!(pay_kind(false, None), 3);
        assert_eq!(pay_kind(false, Some((EEUnitCategory::kUnitCategoryNavalCitizen, true, true))), 5);
        assert_eq!(pay_kind(false, Some((EEUnitCategory::kUnitCategoryResource, true, false))), 2);
        assert_eq!(pay_kind(false, Some((EEUnitCategory::kUnitCategoryResource, false, true))), 1);
        assert_eq!(pay_kind(false, Some((EEUnitCategory::kUnitCategoryResource, false, false))), 7);
    }

    #[test]
    fn the_stranded_test_asks_the_terrain_last() {
        let mut asked = false;
        let old = (0, 282);
        assert!(stranded(old, 3, true, Some(9), 1, Domains::NONE, false, || {
            asked = true;
            false
        }));
        assert!(asked);
        assert!(!stranded(old, -10000, true, Some(9), 1, Domains::NONE, false, || unreachable!()));
        assert!(!stranded(old, 3, true, Some(9), 1, Domains::SEA, false, || unreachable!()));
        assert!(!stranded(old, 3, true, Some(2), 1, Domains::NONE, false, || unreachable!()));
    }

    /// A volcano that broke out on a cliff was killed by the load of its game.
    #[test]
    fn a_unit_on_a_saved_cliff_tile_is_not_stranded() {
        assert!(!stranded((0, 283), 3, true, Some(9), 1, Domains::NONE, false, || unreachable!()));
    }

    #[test]
    fn the_civ_hash_and_the_tile_distance() {
        assert_eq!(civ_hash(b""), 0);
        assert_eq!(civ_hash(b"ab"), 97 * 31 + 98);
        assert_eq!(tile_distance((1, 2), (4, 6)), 25);
    }

    #[test]
    fn base_scan_keeps_roster_order_and_signed_tiles() {
        let mut w = crate::World::new();
        let mut dock = crate::world::UnitClass::new();
        dock.fields.mUnitType = TYPE_DOCK as _;
        let class = crate::ids::ClassId::new(2);
        w.unit_classes_mut().insert(class, dock);
        let mut owner = crate::world::Player::new();
        let mut insert = |x, ty| {
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            u.unit.mUnitClass = ty;
            u.rts.mTileX = x;
            u.rts.mTileY = 4;
            u.rts.mUnitID = x as u32;
            w.units_mut().insert_unit(u, false)
        };
        let (first, a) = insert(33, Some(class));
        let (missing, _) = insert(8, None);
        let (last, b) = insert(-7, Some(class));
        owner.objects.mFirstUnit = Some(a);
        w.units_mut().get_mut(first).unwrap().rts.mNext = Some(missing);
        w.units_mut().get_mut(missing).unwrap().rts.mNext = Some(last);
        w.set_player(crate::ids::PlayerId::new(2).unwrap(), Box::new(owner));
        assert!(base_tiles(&w, 2, TYPE_DOCK).is_empty());
        w.set_standalone_rate(2, 1.);
        assert!(base_tiles(&w, 1, TYPE_DOCK).is_empty());
        assert_eq!(
            base_tiles(&w, 2, TYPE_DOCK),
            [BaseTile { handle: a, id: 33, tile: (33, 4) }, BaseTile { handle: b, id: (-7i32) as u32, tile: (-7, 4) }]
        );
        assert!(base_tiles(&w, 2, TYPE_AIRPORT).is_empty());
    }
}
