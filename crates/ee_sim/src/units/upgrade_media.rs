//! A player's unit class copy's media (`EEUnitClassUpgrade`, EEUnitClassUpgrade.cpp 0x23b61a..0x23c332; the groups
//! lane, round 1): the media and button load counts, the loads and unloads of its sounds, model, button and
//! area-effect templates and of its class's media and buttons, the media setters, and the two sounds' round robins.
//! The game resolves the owning upgrade again after host callbacks. No
//! world borrow crosses a database lock, loader wait, or call into another host.

use crate::ids::UnitClassHandle;
use crate::world::environment::Environment;
use crate::world::game_hooks::GameWorld;
use crate::world::unit_class_fields::{ButtonHandle, GraphicObjectHandle};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

#[cfg(not(test))]
impl crate::tech::area_records::AreaRecords {
    pub(crate) fn object_media(&self, owner: &dyn GameWorld, handle: usize, load: bool, sim_world: &mut crate::World) {
        load_object(owner, &self.graphics, &self.graphic_effects, &self.sounds, handle, load, sim_world)
    }
}

/// Resolve graphics, sound samples and graphic effects in the owning
/// catalogs. Release each library lock before I/O.
pub(crate) fn load_object(
    owner: &dyn GameWorld,
    graphics: &crate::geom::graphic_store::GraphicLibrary,
    effects: &crate::world::graphic_effects::GraphicEffects,
    sounds: &crate::units::audio::Sounds,
    handle: usize,
    load: bool,
    sim_world: &mut crate::World,
) {
    if handle == 0 {
        return;
    }
    if let Some(graphic) = graphics.lookup(handle) {
        graphic.load_media(owner, load, sim_world);
    } else if !sounds.try_load_media(owner, handle, load, sim_world) {
        effects.load(owner, graphics, handle, load, false, sim_world);
    }
}

/// Resolve one button in the same catalog as its handle. An outstanding
/// request cannot keep the device object alive after database teardown.
#[derive(Debug)]
pub struct ButtonAsset {
    pub(crate) handle: ButtonHandle,
    row: Option<std::sync::Weak<dyn ee_data::db_tables::Button>>,
}

impl PartialEq for ButtonAsset {
    fn eq(&self, other: &Self) -> bool {
        self.handle == other.handle
            && match (&self.row, &other.row) {
                (Some(a), Some(b)) => a.ptr_eq(b),
                (None, None) => true,
                _ => false,
            }
    }
}

impl ButtonAsset {
    pub(crate) fn read(data: &ee_data::tables::SimulationData, handle: ButtonHandle) -> Self {
        Self { handle, row: data.button_ref(handle.raw()).cloned() }
    }

    pub fn apply(self, load: bool) -> i32 {
        self.row.and_then(|button| button.upgrade()).map_or(0, |button| button.load_media(load))
    }
}

impl ButtonHandle {
    /// Missing button numbers in object records and commands are negative.
    pub fn from_index(data: &ee_data::tables::SimulationData, index: i32) -> Self {
        usize::try_from(index).map_or(Self::NONE, |i| Self::from_raw(data.button_handle(i)))
    }

    /// Keep the button alive across texture I/O.
    pub fn load_media(self, data: &ee_data::tables::SimulationData, load: bool) -> i32 {
        data.button(self.raw()).map_or(0, |button| button.load_media(load))
    }
}

impl GraphicObjectHandle {
    pub fn from_media_index(data: &ee_data::tables::SimulationData, index: u32) -> Self {
        Self::from_raw(data.media_handle(index as usize))
    }
}

/// Named fields of the upgrade. The declaration order follows the original media layout.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaSlot {
    Button,
    Model,
    Creation,
    Death,
    AcknowledgeFirst,
    AcknowledgeSecond,
    SelectionFirst,
    SelectionSecond,
}

impl MediaSlot {
    const ACKNOWLEDGE: [Self; 2] = [Self::AcknowledgeFirst, Self::AcknowledgeSecond];
    const SELECTION: [Self; 2] = [Self::SelectionFirst, Self::SelectionSecond];

    pub(crate) fn sound(selection: bool, index: usize) -> Option<Self> {
        let pair = if selection { Self::SELECTION } else { Self::ACKNOWLEDGE };
        pair.get(index).copied()
    }
}

enum Media {
    Sound(u64),
    Model(u64),
    Button(ButtonAsset),
}

/// The two locks (`sDatabaseLock`, the unit's own `sUnitClassUpgradeLock`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lock {
    Database,
    Upgrade,
}

/// One recursive section per lock domain. Allocate on first use, after
/// releasing the world borrow. Outstanding guards own their section.
type UpgradeGuard = parking_lot::ArcReentrantMutexGuard<parking_lot::RawMutex, parking_lot::RawThreadId, ()>;

#[derive(Default)]
pub(crate) struct UpgradeLocks {
    database: OnceLock<Arc<parking_lot::ReentrantMutex<()>>>,
    buttons: OnceLock<Arc<parking_lot::ReentrantMutex<()>>>,
}
impl std::fmt::Debug for UpgradeLocks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpgradeLocks")
            .field("database_initialized", &self.database.get().is_some())
            .field("buttons_initialized", &self.buttons.get().is_some())
            .finish()
    }
}
impl UpgradeLocks {
    fn enter(&self, lock: Lock) -> UpgradeGuard {
        match lock {
            Lock::Database => &self.database,
            Lock::Upgrade => &self.buttons,
        }
        .get_or_init(Default::default)
        .lock_arc()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadKind {
    Media,
    Buttons,
}

/// One load of one upgrade. Allocate a signal only when another caller
/// joins the load or the sound manager needs to identify this load.
/// Finishing or removing the upgrade drops this token.
#[derive(Debug, Default)]
pub(crate) struct PendingLoad {
    signal: OnceLock<Arc<Completion>>,
}

#[derive(Debug, Default)]
struct Completion {
    done: Mutex<bool>,
    ready: Condvar,
}

impl Drop for PendingLoad {
    fn drop(&mut self) {
        if let Some(signal) = self.signal.get() {
            *signal.done.lock().unwrap_or_else(|e| e.into_inner()) = true;
            signal.ready.notify_all();
        }
    }
}

impl Completion {
    fn wait(&self) {
        let mut done = self.done.lock().unwrap_or_else(|e| e.into_inner());
        while !*done {
            done = self.ready.wait(done).unwrap_or_else(|e| e.into_inner());
        }
    }
}

impl LoadKind {
    fn completion(self, world: &crate::World, upgrade: crate::ids::StatsHandle) -> Option<Arc<Completion>> {
        let u = world.upgrade(upgrade.raw_u64())?;
        let pending = match self {
            Self::Media => u.pending_media.as_ref(),
            Self::Buttons => u.pending_buttons.as_ref(),
        }?;
        Some(pending.signal.get_or_init(Default::default).clone())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadChange {
    Begin,
    Finish,
    Release,
}

impl LoadChange {
    fn update(self, kind: LoadKind, count: &mut i32, set_loading: impl FnOnce(bool)) -> bool {
        match self {
            Self::Begin => {
                let first = *count == 0;
                *count += 1;
                if first {
                    set_loading(true);
                }
                first
            }
            Self::Finish => {
                set_loading(false);
                false
            }
            // UnloadMedia ignores zero, but UnloadButtons always decrements.
            Self::Release if kind == LoadKind::Media && *count == 0 => false,
            Self::Release => {
                *count -= 1;
                *count == 0
            }
        }
    }
}

/// Media and buttons use different locks. Never write back the other
/// loader's count from a snapshot taken before acquiring the world.
struct ChangeRef {
    upgrade: crate::ids::StatsHandle,
    kind: LoadKind,
    change: LoadChange,
}
impl super::player::PlayerMutation for ChangeRef {
    type Output = bool;
    fn apply_in(self, world: &mut crate::World) -> bool {
        let Some(u) = world.upgrade_mut(self.upgrade.raw_u64()) else {
            // A missing upgrade read as zero counts, with stores ignored.
            return self.change == LoadChange::Begin;
        };
        let (count, loading) = match self.kind {
            LoadKind::Media => (&mut u.fields.mMediaCount, &mut u.pending_media),
            LoadKind::Buttons => (&mut u.fields.mButtonLoadCount, &mut u.pending_buttons),
        };
        self.change.update(self.kind, count, |value| *loading = value.then(PendingLoad::default))
    }
}

/// `kMedia*` (ee/EEUnitClassIDs.h)
const ACKNOWLEDGE_1: i32 = 1;
const ACKNOWLEDGE_2: i32 = 2;
const CREATION: i32 = 4;
const DEATH: i32 = 8;
const SELECTION_1: i32 = 0x10;
const SELECTION_2: i32 = 0x20;
const MODEL: i32 = 0x40;

/// The original load and destruction order. A missing sound or model
/// consumes its slot, but the button is visited even when its handle is zero.
pub struct Members {
    next: usize,
    flags: i32,
    button: bool,
}
impl Members {
    const ORDER: [(i32, MediaSlot); 7] = [
        (ACKNOWLEDGE_1, MediaSlot::AcknowledgeFirst),
        (ACKNOWLEDGE_2, MediaSlot::AcknowledgeSecond),
        (SELECTION_1, MediaSlot::SelectionFirst),
        (SELECTION_2, MediaSlot::SelectionSecond),
        (DEATH, MediaSlot::Death),
        (CREATION, MediaSlot::Creation),
        (MODEL, MediaSlot::Model),
    ];
    #[cfg(test)]
    fn pending(&self) -> bool {
        self.next < Self::ORDER.len() || self.button
    }
    pub fn advance(&mut self, read: impl Fn(MediaSlot) -> u64) -> Option<(MediaSlot, u64)> {
        while let Some(&(flag, slot)) = Self::ORDER.get(self.next) {
            self.next += 1;
            if self.flags & flag != 0 {
                let value = read(slot);
                if value != 0 {
                    return Some((slot, value));
                }
            }
        }
        if std::mem::take(&mut self.button) {
            return Some((MediaSlot::Button, read(MediaSlot::Button)));
        }
        None
    }
}

fn member(world: &crate::World, slot: MediaSlot, object: u64) -> Media {
    match slot {
        MediaSlot::Button => Media::Button(ButtonAsset::read(world.data(), ButtonHandle::from_raw(object as usize))),
        MediaSlot::Model => Media::Model(object),
        _ => Media::Sound(object),
    }
}

/// A loader resumes by handle. Only the driver holds a database lock or
/// calls the presentation layer. No record borrow crosses either boundary.
struct MediaCursor {
    upgrade: crate::ids::StatsHandle,
    player: u64,
    stage: Stage,
}

enum Stage {
    Destroy,
    Begin(Request),
    Members { scan: Members, load: bool, destroying: bool },
    Templates { indices: std::array::IntoIter<i32, 4>, load: bool },
    Class { kind: LoadKind, load: bool },
    AfterPriest { class: UnitClassHandle, load: bool },
    Research { buttons: super::uc_media::ResearchButtons, load: bool },
    Remove,
    Replace(MediaSlot, u64),
    Install(MediaSlot, u64),
    Relock(LoadKind),
    Finish(LoadKind),
    Done,
}

impl Stage {
    fn unloading() -> Self {
        Self::Members { scan: Members { next: 0, flags: !0, button: false }, load: false, destroying: true }
    }
}

enum Work {
    SoundQueued,
    Unlock,
    Join(LoadKind),
    Relock,
    Member { asset: Media, load: bool },
    Template { template: crate::tech::area_effect::EeAreaEffectTemplateLinks, load: bool },
    Class { assets: super::uc_media::ClassMedia, load: bool },
    Research { asset: super::uc_media::ResearchAsset, data: Arc<ee_data::tables::SimulationData>, load: bool },
    Removed(Option<Box<crate::world::UnitClassUpgrade>>),
    Done,
}

impl Request {
    fn kind(self) -> LoadKind {
        match self {
            Self::Load(_) | Self::Unload => LoadKind::Media,
            Self::LoadButtons | Self::UnloadButtons => LoadKind::Buttons,
        }
    }

    fn loading(self) -> bool {
        matches!(self, Self::Load(_) | Self::LoadButtons)
    }
}

impl MediaCursor {
    fn change(&self, world: &mut crate::World, kind: LoadKind, change: LoadChange) -> bool {
        use super::player::PlayerMutation;
        ChangeRef { upgrade: self.upgrade, kind, change }.apply_in(world)
    }

    fn advance(&mut self, world: &mut crate::World) -> Work {
        use super::player::PlayerQuery;
        use super::uc_media::ClassAssets;
        let key = self.upgrade.raw_u64();
        loop {
            match std::mem::replace(&mut self.stage, Stage::Done) {
                Stage::Destroy => {
                    self.stage = if world.upgrade(key).is_some_and(|u| u.fields.mMediaCount > 0) {
                        Stage::unloading()
                    } else {
                        Stage::Remove
                    };
                }
                Stage::Begin(request) => {
                    let kind = request.kind();
                    let load = request.loading();
                    let change = if load { LoadChange::Begin } else { LoadChange::Release };
                    if !self.change(world, kind, change) {
                        return if load { Work::Join(kind) } else { Work::Done };
                    }
                    self.stage = match kind {
                        LoadKind::Media => {
                            let flags = if let Request::Load(flags) = request { flags } else { !0 };
                            Stage::Members { scan: Members { next: 0, flags, button: true }, load, destroying: false }
                        }
                        LoadKind::Buttons => Stage::Class { kind, load },
                    };
                    if load {
                        return Work::Unlock;
                    }
                }
                Stage::Members { mut scan, load, destroying } => {
                    let current = world.upgrade(key);
                    let next = scan.advance(|slot| current.map_or(0, |u| u.links.media_slot(slot)));
                    if let Some((slot, object)) = next {
                        self.stage = Stage::Members { scan, load, destroying };
                        let asset = member(world, slot, object);
                        if let Media::Sound(object) = asset {
                            if load && current.is_none_or(|upgrade| upgrade.pending_media.is_none()) {
                                continue;
                            }
                            // Only installed content determines the link. A missing
                            // device sample still needs its matching unload.
                            if world.shared.sounds.record(object as usize).is_none() {
                                if load {
                                    if let Some(upgrade) = world.upgrade_mut(key) {
                                        upgrade.links.set_media_slot(slot, 0);
                                    }
                                }
                                continue;
                            }
                            world.sound_media(object as usize, load);
                            return Work::SoundQueued;
                        }
                        return Work::Member { asset, load };
                    }
                    // Destruction omits the button, templates and class dependencies.
                    if destroying {
                        self.stage = Stage::Remove;
                        continue;
                    }
                    self.stage = match current {
                        Some(upgrade) => {
                            Stage::Templates { indices: upgrade.fields.mAreaEffectTemplates.into_iter(), load }
                        }
                        None => Stage::Class { kind: LoadKind::Media, load },
                    };
                }
                Stage::Templates { mut indices, load } => {
                    // The slot numbers are fixed for this upgrade, but a media
                    // callback can change the catalog before the next lookup.
                    if let Some(template) = indices.find_map(|index| world.area_template(index as u32)) {
                        self.stage = Stage::Templates { indices, load };
                        return Work::Template { template: template.links, load };
                    }
                    self.stage = Stage::Class { kind: LoadKind::Media, load };
                }
                Stage::Class { kind, load } => {
                    if load {
                        self.stage = Stage::Relock(kind);
                    }
                    let request = ClassAssets::Upgrade { handle: self.upgrade, buttons: kind == LoadKind::Buttons };
                    if let Some(assets) = request.read(world, self.player) {
                        if let super::uc_media::ClassMedia::Priest { class } = &assets {
                            self.stage = Stage::AfterPriest { class: *class, load };
                        }
                        return Work::Class { assets, load };
                    }
                }
                Stage::AfterPriest { class, load } => {
                    if load {
                        self.stage = Stage::Relock(LoadKind::Media);
                    }
                    if let Some(assets) = (ClassAssets::AfterPriest { class }).read(world, self.player) {
                        return Work::Class { assets, load };
                    }
                }
                Stage::Research { mut buttons, load } => {
                    if load {
                        self.stage = Stage::Relock(LoadKind::Buttons);
                    }
                    if let Some(asset) = buttons.next(world) {
                        let data = buttons.data.clone();
                        if matches!(asset, super::uc_media::ResearchAsset::Node { .. }) {
                            self.stage = Stage::Research { buttons, load };
                        }
                        return Work::Research { asset, data, load };
                    }
                }
                Stage::Relock(kind) => {
                    self.stage = Stage::Finish(kind);
                    return Work::Relock;
                }
                Stage::Finish(kind) => {
                    self.change(world, kind, LoadChange::Finish);
                    return Work::Done;
                }
                Stage::Replace(slot, value) => {
                    self.stage = Stage::Install(slot, value);
                    let Some(u) = world.upgrade(key) else { return Work::Done };
                    let old = u.links.media_slot(slot);
                    if u.fields.mMediaCount > 0 && old != 0 {
                        return Work::Member { asset: member(world, slot, old), load: false };
                    }
                }
                Stage::Install(slot, value) => {
                    let Some(u) = world.upgrade_mut(key) else { return Work::Done };
                    u.links.set_media_slot(slot, value);
                    if u.fields.mMediaCount > 0 && value != 0 {
                        return Work::Member { asset: member(world, slot, value), load: true };
                    }
                }
                Stage::Remove => return Work::Removed(world.remove_upgrade(key)),
                Stage::Done => return Work::Done,
            }
        }
    }
}

/// One turn per sound kind shared by all classes for this world's media lifetime.
#[derive(Debug, Default)]
pub(crate) struct SoundTurns {
    selection: usize,
    acknowledge: usize,
}

impl SoundTurns {
    pub(crate) fn next(&mut self, selection: bool) -> MediaSlot {
        let (turn, pair) = if selection {
            (&mut self.selection, MediaSlot::SELECTION)
        } else {
            (&mut self.acknowledge, MediaSlot::ACKNOWLEDGE)
        };
        let sound = pair[*turn];
        *turn ^= 1;
        sound
    }
    fn slot(&mut self, selection: bool, index: i32) -> Option<MediaSlot> {
        if index == -1 {
            Some(self.next(selection))
        } else {
            MediaSlot::sound(selection, index as usize)
        }
    }
}

impl crate::World {
    /// Resolve the sound while the upgrade is live, before invoking the audio host.
    pub fn upgrade_sound(&mut self, handle: u64, selection: bool, index: i32) -> u64 {
        let Some(links) = self.upgrade(handle).map(|u| u.links) else {
            return 0;
        };
        self.sound_turns.slot(selection, index).map_or(0, |slot| links.media_slot(slot))
    }
}

/// The source determines when a turn is consumed, including a silent or remote command.
pub enum GroupCue {
    Command { unit: u64, cue: super::selection::Sound },
    SavedSelection(u64),
    ScenarioOrder(u64),
}

impl GroupCue {
    /// Resolve and queue the sound in one edit. The audio sink runs after release.
    fn resolve(self, world: &mut crate::World) -> Option<u64> {
        use super::selection::Sound;
        let (unit, selection) = match self {
            Self::Command { unit, cue } => {
                let selection = cue == Sound::Selection;
                if selection && !world.executing_local_selection {
                    return None;
                }
                // A command consumes its turn even for remote players or missing media.
                let slot = world.sound_turns.next(selection);
                let unit = world.units().get_by_handle(unit)?;
                let stats = crate::ids::StatsHandle::opt_u64(unit.unit.mStats);
                let sound = world.upgrade(stats)?.links.media_slot(slot);
                return Some(sound);
            }
            Self::SavedSelection(unit) => {
                if !world.executing_local_selection {
                    return None;
                }
                (unit, true)
            }
            Self::ScenarioOrder(group) => (*world.groups().get_raw(group)?.units.first()?, false),
        };
        // Missing upgrades in saved groups and scenario orders do not consume a turn.
        let stats = world.units().get_by_handle(unit)?.unit.mStats;
        Some(world.upgrade_sound(crate::ids::StatsHandle::opt_u64(stats), selection, -1))
    }
}

struct LocalCue {
    source: GroupCue,
    player: super::player_units::Roster,
}

impl LocalCue {
    fn select(self, world: &mut crate::World, local: Option<u64>) -> Option<super::audio::Cue> {
        // Selection commands require a published local roster even to take
        // a turn. Other commands advance before checking who hears them.
        if local.is_none() && matches!(self.source, GroupCue::Command { cue: super::selection::Sound::Selection, .. }) {
            return None;
        }
        let sound = self.source.resolve(world)?;
        let local = local?;
        (sound != 0 && self.player.resolve(world) == local).then(|| super::audio::Cue::new(world, sound))
    }
}

impl GroupCue {
    pub fn queue_in(self, world: &mut crate::World, player: impl Into<super::player_units::Roster>) {
        let local =
            crate::world::WorldView::from_world(world).map(|view| view.current_player().map_or(0, |p| p.handle()));
        let request = LocalCue { source: self, player: player.into() };
        if let Some(cue) = request.select(world, local) {
            cue.queue(world, super::audio::Playback::DefaultVolume);
        }
    }
}

// ---- the game's host (EEUnitClassUpgrade.cpp)

/// A full class load includes all six sounds and the model. On-demand
/// requests carry the player's chosen subset instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    Load(i32),
    Unload,
    LoadButtons,
    UnloadButtons,
}

pub const EE_UNITS_UPGRADE_MEDIA_LOAD: Request = Request::Load(0x7f);
pub const EE_UNITS_UPGRADE_MEDIA_UNLOAD: Request = Request::Unload;
pub const EE_UNITS_UPGRADE_MEDIA_LOAD_BUTTONS: Request = Request::LoadButtons;
pub const EE_UNITS_UPGRADE_MEDIA_UNLOAD_BUTTONS: Request = Request::UnloadButtons;

/// Open the player's upgrade and its lock owner from a single world.
/// After a callback, continue with the same upgrade even if the slot changed.
#[derive(Debug, PartialEq)]
enum MediaSource {
    Handle(crate::ids::StatsHandle),
    Slot(usize),
    Unit(u64),
    Class(crate::ids::ClassId),
}

/// Keep the upgrade and lock domain selected at entry, even when a
/// callback replaces the player's slot during an unload or wait.
#[derive(Debug)]
pub(super) struct MediaSession {
    upgrade: crate::ids::StatsHandle,
    player: u64,
    assets: Arc<Environment>,
    locks: Arc<UpgradeLocks>,
}

impl PartialEq for MediaSession {
    fn eq(&self, other: &Self) -> bool {
        self.upgrade == other.upgrade
            && self.player == other.player
            && Arc::ptr_eq(&self.assets, &other.assets)
            && Arc::ptr_eq(&self.locks, &other.locks)
    }
}

impl MediaSession {
    fn new(world: &crate::World, player: u64, upgrade: crate::ids::StatsHandle) -> Self {
        Self { upgrade, player, assets: world.shared.environment.clone(), locks: world.upgrade_locks.clone() }
    }

    /// Class count is frozen at the start. Slot contents are read after
    /// each callback. Empty and unloaded upgrades require no callback.
    pub(super) fn next_release(
        world: &mut crate::World,
        player: u64,
        slots: &mut std::ops::Range<usize>,
    ) -> Option<Self> {
        for index in slots {
            let Some(upgrade) = upgrade_at(world, player, index) else { continue };
            let key = upgrade.raw_u64();
            if world.upgrade(key).is_some_and(|u| u.fields.mMediaCount > 0) {
                return Some(Self::new(world, 0, upgrade));
            }
            // Removal completes pending loads. The remaining fields are
            // plain owned data with no media or game callbacks.
            drop(world.remove_upgrade(key));
        }
        None
    }
}

fn upgrade_at(world: &crate::World, player: u64, index: usize) -> Option<crate::ids::StatsHandle> {
    let raw = *world.player_by_handle(player)?.objects.upgrades.get(index)?;
    crate::ids::StatsHandle::from_u64(raw)
}

/// The loader keeps the unit type for the button pass, even if the
/// upgrade slot was empty or the class is replaced during media I/O.
#[derive(Default)]
struct OpenedMedia {
    session: Option<MediaSession>,
    class_slot: Option<usize>,
}

impl MediaSource {
    fn bind(self, world: &crate::World, player: u64) -> OpenedMedia {
        let mut class_slot = None;
        let (player, upgrade) = match self {
            Self::Handle(handle) => (player, Some(handle)),
            Self::Slot(index) => (player, upgrade_at(world, player, index)),
            Self::Unit(handle) => {
                let Some((_, unit)) = super::rec::UnitKey::Handle(handle).resolve(world) else {
                    return OpenedMedia::default();
                };
                let owner = super::rec::player_handle_in(world, unit.rts.mPlayer);
                let index = unit
                    .unit
                    .mUnitClass
                    .and_then(|id| world.class(id))
                    .map_or(0, |class| class.fields.mUnitType as usize);
                (owner, upgrade_at(world, owner, index))
            }
            Self::Class(id) => {
                class_slot = world.class(id).map(|class| class.fields.mUnitType as usize);
                (player, class_slot.and_then(|index| upgrade_at(world, player, index)))
            }
        };
        let session = upgrade
            .filter(|handle| world.upgrade(handle.raw_u64()).is_some())
            .map(|handle| MediaSession::new(world, player, handle));
        OpenedMedia { session, class_slot }
    }
}

/// Ordered, synchronous work for the media driver. The only pre-bound
/// request is teardown, which retains the already selected upgrade.
#[derive(Debug, PartialEq)]
pub struct UpgradeRequest(Order);

#[derive(Debug, PartialEq)]
enum Order {
    CastUnit { player: u64, index: i32 },
    UnloadCast { caster: u64, index: usize, buttons: bool },
    Begin { source: MediaSource, player: u64, request: Request, preload: bool },
    Destroy(crate::ids::StatsHandle),
    Replace(crate::ids::StatsHandle, MediaSlot, u64),
    Release(MediaSession),
}

impl UpgradeRequest {
    fn begin(source: MediaSource, player: u64, request: Request) -> Self {
        Self(Order::Begin { source, player, request, preload: false })
    }

    pub(crate) fn cast_unit(player: u64, index: i32) -> Self {
        Self(Order::CastUnit { player, index })
    }

    /// No sound or graphic preceded this unload, so the first unit slot
    /// selects the caster’s player. A button pass retains the player, not
    /// the current upgrade.
    pub(crate) fn unload_cast(caster: u64, index: usize, buttons: bool) -> Self {
        Self(Order::UnloadCast { caster, index, buttons })
    }

    pub fn slot(player: u64, index: usize, request: Request) -> Self {
        Self::begin(MediaSource::Slot(index), player, request)
    }

    pub fn class(player: u64, class: crate::ids::ClassId, load: bool, preload: bool) -> Self {
        let request = if load { EE_UNITS_UPGRADE_MEDIA_LOAD } else { Request::Unload };
        Self(Order::Begin { source: MediaSource::Class(class), player, request, preload })
    }

    #[track_caller]
    pub fn submit(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        #[cfg(test)]
        crate::world::outputs::MediaRequest::upgrade(self).submit(owner, sim_world);
        #[cfg(not(test))]
        {
            // Resolve the live slot after earlier notifications. Each edit
            // delivers its sound before advancing to the next slot. Neither
            // loader waits nor callbacks may hold the arena borrow.
            owner.flush_before_transaction(sim_world);
            let mut driver = UpgradeDriver::new(self);
            while driver.phase().is_some() {
                match driver.advance(sim_world) {
                    Some(work) => driver.deliver(owner, work, sim_world),
                    None => driver.resume(),
                }
            }
        }
    }

    /// Resolve the original handle once. The button pass remembers the
    /// class slot, but must resolve its upgrade only after the first pass.
    fn prepare(self, world: &mut crate::World) -> (Option<MediaJob>, Option<Self>) {
        let mut buttons = None;
        let (session, stage) = match self.0 {
            Order::UnloadCast { caster, index, buttons: has_buttons } => {
                let player = crate::tech::calamity_record::media_player(world, caster);
                if has_buttons {
                    buttons = Some(Self::slot(player, index, Request::UnloadButtons));
                }
                let opened = MediaSource::Slot(index).bind(world, player);
                (opened.session, Stage::Begin(Request::Unload))
            }
            Order::CastUnit { player, index } => {
                // Only a live cast warns. Resolve the same slot before any
                // wait or I/O, even when no player warning log is installed.
                #[cfg(not(test))]
                if world.player_by_handle(player).is_some_and(|p| p.lists.is_some()) {
                    super::player_rest::media_check(world, player, index, false);
                }
                let opened = MediaSource::Slot(index as u32 as usize).bind(world, player);
                (opened.session, Stage::Begin(EE_UNITS_UPGRADE_MEDIA_LOAD))
            }
            Order::Begin { source, player, request, preload } => {
                let opened = source.bind(world, player);
                if preload {
                    buttons = opened.class_slot.map(|index| {
                        Self::slot(
                            player,
                            index,
                            if request.loading() { Request::LoadButtons } else { Request::UnloadButtons },
                        )
                    });
                }
                (opened.session, Stage::Begin(request))
            }
            Order::Destroy(handle) => (MediaSource::Handle(handle).bind(world, 0).session, Stage::Destroy),
            Order::Replace(handle, slot, value) => {
                (MediaSource::Handle(handle).bind(world, 0).session, Stage::Replace(slot, value))
            }
            Order::Release(session) => (Some(session), Stage::unloading()),
        };
        (session.map(|s| MediaJob::new(s, stage, world)), buttons)
    }
}

/// No store reference is kept while waiting, acquiring the recursive
/// loader section or dispatching assets. The signal belongs to one load.
struct MediaJob {
    cursor: MediaCursor,
    assets: Arc<Environment>,
    locks: Arc<UpgradeLocks>,
    domain: Option<LoadKind>,
    signal: Option<Arc<Completion>>,
    guard: Option<UpgradeGuard>,
}

impl MediaJob {
    fn new(session: MediaSession, stage: Stage, world: &crate::World) -> Self {
        let MediaSession { upgrade, player, assets, locks } = session;
        let (domain, wait) = match stage {
            Stage::Begin(request) => (Some(request.kind()), !request.loading()),
            Stage::Replace(..) => (Some(LoadKind::Media), true),
            Stage::Destroy | Stage::Members { destroying: true, .. } => (None, false),
            _ => unreachable!("invalid first media stage"),
        };
        let signal = domain.filter(|_| wait).and_then(|k| k.completion(world, upgrade));
        Self { cursor: MediaCursor { upgrade, player, stage }, assets, locks, domain, signal, guard: None }
    }

    fn take_signal(&mut self) -> Option<Arc<Completion>> {
        self.signal.take()
    }
    fn pending(&self, world: &crate::World) -> Option<Arc<Completion>> {
        self.domain?.completion(world, self.cursor.upgrade)
    }
    fn enter(&mut self) {
        self.guard = self
            .domain
            .map(|kind| self.locks.enter(if kind == LoadKind::Media { Lock::Database } else { Lock::Upgrade }));
    }
}

/// Both connected and standalone sessions execute the same cursor.
/// Only the owner knows how to commit an edit and deliver its outputs.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MediaPhase {
    Prepare,
    Wait,
    Advance,
}

struct UpgradeDriver {
    next: Option<UpgradeRequest>,
    job: Option<MediaJob>,
    phase: Option<MediaPhase>,
    joining: bool,
}

impl UpgradeDriver {
    fn new(request: UpgradeRequest) -> Self {
        Self { next: Some(request), job: None, phase: Some(MediaPhase::Prepare), joining: false }
    }

    fn phase(&self) -> Option<MediaPhase> {
        self.phase
    }

    /// Return work for delivery, or yield to resume outside the world
    /// for a completion wait, loader lock or an empty slot. Destruction
    /// and release need neither lock, so start them in the binding edit.
    fn advance(&mut self, world: &mut crate::World) -> Option<Work> {
        match self.phase.expect("active media driver") {
            MediaPhase::Prepare => {
                (self.job, self.next) = self.next.take().expect("pending upgrade").prepare(world);
                if self.job.as_ref()?.domain.is_some() {
                    return None;
                }
                self.phase = Some(MediaPhase::Advance);
            }
            MediaPhase::Wait => {
                // Only refresh the signal. Never rebind a slot replaced
                // while another thread was finishing its load.
                let job = self.job.as_mut().expect("pending load");
                job.signal = job.pending(world);
                return None;
            }
            MediaPhase::Advance => {}
        }
        Some(self.job.as_mut().expect("active upgrade").cursor.advance(world))
    }

    /// Called after releasing the world borrow. A joining load has already
    /// acquired its reference and only needs the final lock round trip.
    fn resume(&mut self) {
        let Some(job) = self.job.as_mut() else {
            self.finish();
            return;
        };
        if let Some(signal) = job.take_signal() {
            signal.wait();
            self.phase = Some(MediaPhase::Wait);
            return;
        }
        job.enter();
        if self.joining {
            self.finish();
        } else {
            self.phase = Some(MediaPhase::Advance);
        }
    }

    fn finish(&mut self) {
        self.job = None;
        self.joining = false;
        self.phase = self.next.as_ref().map(|_| MediaPhase::Prepare);
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    impl Media {
        fn apply(
            self,
            owner: &dyn GameWorld,
            assets: &crate::tech::area_records::AreaRecords,
            load: bool,
            sim_world: &mut crate::World,
        ) {
            match self {
                Self::Model(object) => assets.object_media(owner, object as usize, load, sim_world),
                Self::Sound(object) => assets.sounds.load_media(owner, object as usize, load, sim_world),
                Self::Button(button) => {
                    button.apply(load);
                }
            }
        }
    }

    use crate::ids::StatsHandle;

    impl UpgradeDriver {
        /// Called only after the world edit and its sound outputs have returned.
        pub(super) fn deliver(&mut self, owner: &dyn GameWorld, delivery: Work, sim_world: &mut crate::World) {
            let job = self.job.as_mut().expect("active upgrade");
            let assets = &job.assets;
            let cursor = &mut job.cursor;
            match delivery {
                Work::Unlock => drop(job.guard.take()),
                Work::Join(kind) => {
                    debug_assert_eq!(job.domain, Some(kind));
                    drop(job.guard.take());
                    self.joining = true;
                    self.phase = Some(MediaPhase::Wait);
                }
                Work::Relock => job.enter(),
                Work::SoundQueued => {}
                Work::Member { asset, load } => asset.apply(owner, &assets.areas, load, sim_world),
                Work::Template { template, load } => assets.areas.template_media(owner, template, load, sim_world),
                Work::Class { assets: class, load } => {
                    if let Some(buttons) = class.apply(owner, &assets.areas, cursor.player, load, sim_world) {
                        cursor.stage = Stage::Research { buttons, load };
                    }
                }
                Work::Research { asset, data, load } => {
                    asset.apply(owner, assets, cursor.player, &data, load, sim_world)
                }
                Work::Removed(removed) => {
                    drop(removed);
                    self.finish();
                }
                Work::Done => self.finish(),
            }
        }
    }

    pub(in crate::units) fn unload_player_upgrade(
        owner: &dyn GameWorld,
        session: MediaSession,
        sim_world: &mut crate::World,
    ) {
        UpgradeRequest(Order::Release(session)).submit(owner, sim_world);
    }

    pub fn destroy_upgrade(owner: &dyn GameWorld, upgrade: u64, sim_world: &mut crate::World) {
        if let Some(handle) = StatsHandle::from_u64(upgrade) {
            UpgradeRequest(Order::Destroy(handle)).submit(owner, sim_world);
        }
    }

    pub(crate) fn set_slot(
        owner: &dyn crate::world::game_hooks::GameWorld,
        upgrade: StatsHandle,
        slot: MediaSlot,
        value: u64,
        sim_world: &mut crate::World,
    ) {
        UpgradeRequest(Order::Replace(upgrade, slot, value)).submit(owner, sim_world);
    }

    pub fn player_media(
        owner: &dyn crate::world::game_hooks::GameWorld,
        upgrade: u64,
        player: u64,
        request: Request,
        sim_world: &mut crate::World,
    ) {
        if let Some(handle) = StatsHandle::from_u64(upgrade) {
            UpgradeRequest::begin(MediaSource::Handle(handle), player, request).submit(owner, sim_world);
        }
    }

    pub(crate) fn unit_class_media(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: u64,
        request: Request,
        sim_world: &mut crate::World,
    ) {
        UpgradeRequest::begin(MediaSource::Unit(unit), 0, request).submit(owner, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn submitted_replacements_and_teardown_retain_the_selected_handle() {
        let (world, cursor) = fixture(Stage::Done);
        let key = cursor.upgrade.raw_u64();
        let owner = crate::world::game_hooks::TestOwner(Mutex::new(world));
        let request = UpgradeRequest(Order::Replace(cursor.upgrade, MediaSlot::Model, 55));
        (&owner as &dyn crate::world::game_hooks::GameWorld).update(|sim_world| request.submit(&owner, sim_world));
        let mut world = owner.0.lock().unwrap();
        let mut outputs = world.take_outputs().unwrap();
        let Some(crate::world::outputs::Output::UpgradeMedia(request)) = outputs.pop() else {
            panic!("missing upgrade")
        };
        assert!(outputs.is_empty());
        let (job, buttons) = request.prepare(&mut world);
        assert!(buttons.is_none());
        let mut job = job.unwrap();
        assert!(Arc::ptr_eq(&job.assets, &world.shared.environment));
        assert!(job.take_signal().is_none());
        job.enter();
        assert!(matches!(job.cursor.advance(&mut world), Work::Done));
        drop(job);
        assert_eq!(world.upgrade(key).unwrap().links.media_slot(MediaSlot::Model), 55);
        let release = UpgradeRequest(Order::Release(MediaSession::new(&world, 0, cursor.upgrade)));
        let mut driver = UpgradeDriver::new(release);
        assert!(matches!(driver.advance(&mut world), Some(Work::Member { asset: Media::Model(55), load: false })));
        assert!(world.is_live_upgrade(key));
        assert!(matches!(driver.advance(&mut world), Some(Work::Removed(Some(_)))));
        assert!(UpgradeRequest(Order::Destroy(cursor.upgrade)).prepare(&mut world).0.is_none());
    }

    #[test]
    fn missing_catalog_entry_clears_only_the_requested_link() {
        let (mut world, mut cursor) = fixture(Stage::Begin(Request::Load(ACKNOWLEDGE_1)));
        let key = cursor.upgrade.raw_u64();
        let links = &mut world.upgrade_mut(key).unwrap().links;
        links.set_media_slot(MediaSlot::AcknowledgeFirst, 7);
        links.set_media_slot(MediaSlot::SelectionFirst, 7);
        assert!(matches!(cursor.advance(&mut world), Work::Unlock));
        let _ = cursor.advance(&mut world);
        let links = &world.upgrade(key).unwrap().links;
        assert_eq!(links.media_slot(MediaSlot::AcknowledgeFirst), 0);
        assert_eq!(links.media_slot(MediaSlot::SelectionFirst), 7);
        assert!(world.take_outputs().is_none());
    }

    #[test]
    fn releasing_a_loaded_slot_keeps_the_owner_through_callbacks_and_follows_the_original_handle() {
        let mut w = crate::World::new();
        let old = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        w.upgrade_mut(old).unwrap().fields.mMediaCount = 2;
        let new = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let mut p = Box::new(crate::world::Player::new());
        p.objects.upgrades = vec![old];
        let player = w.register_unplaced_player(p);
        let session = MediaSession::next_release(&mut w, player, &mut (0..1)).unwrap();
        assert_eq!(w.upgrade(old).unwrap().fields.mMediaCount, 2);
        w.player_by_handle_mut(player).unwrap().objects.upgrades[0] = new;
        let mut cursor = MediaCursor { upgrade: session.upgrade, player: session.player, stage: Stage::unloading() };
        assert!(Arc::ptr_eq(&session.assets, &w.shared.environment));
        assert!(Arc::ptr_eq(&session.locks, &w.upgrade_locks));
        let Work::Removed(Some(owner)) = cursor.advance(&mut w) else { panic!("expected original upgrade") };
        assert_eq!(owner.fields.mMediaCount, 2);
        assert!(!w.is_live_upgrade(old));
        assert!(w.is_live_upgrade(new));
        cursor.stage = Stage::Destroy;
        assert!(matches!(cursor.advance(&mut w), Work::Removed(None)));
        assert!(MediaSession::next_release(&mut w, player, &mut (0..1)).is_none());
        assert!(!w.is_live_upgrade(new));
        let shared = Arc::downgrade(&w.shared);
        drop(w);
        assert!(shared.upgrade().is_none());
        drop(session);
    }

    #[test]
    fn retiring_slots_reads_replacements_after_callbacks_but_keeps_the_original_end() {
        let mut w = crate::World::new();
        let loaded = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        w.upgrade_mut(loaded).unwrap().fields.mMediaCount = 1;
        let original = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let mut p = Box::new(crate::world::Player::new());
        p.objects.upgrades = vec![0, loaded, original];
        let player = w.register_unplaced_player(p);
        let mut slots = 0..3;
        let session = MediaSession::next_release(&mut w, player, &mut slots).unwrap();
        assert_eq!(session.upgrade.raw_u64(), loaded);
        let replacement = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let appended = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let upgrades = &mut w.player_by_handle_mut(player).unwrap().objects.upgrades;
        upgrades[2] = replacement;
        upgrades.push(appended);
        drop(w.remove_upgrade(loaded));
        assert!(MediaSession::next_release(&mut w, player, &mut slots).is_none());
        assert!(w.is_live_upgrade(original));
        assert!(w.is_live_upgrade(appended));
        assert!(!w.is_live_upgrade(replacement));
    }

    #[test]
    fn upgrade_sections_are_recursive_and_survive_world_reset() {
        let mut world = crate::World::new();
        let locks = world.upgrade_locks.clone();
        let outer = locks.enter(Lock::Database);
        world.clear();
        assert!(std::sync::Arc::ptr_eq(&locks, &world.upgrade_locks));
        let inner = world.upgrade_locks.enter(Lock::Database);
        assert!(locks.buttons.get().is_none());
        let buttons = locks.enter(Lock::Upgrade);
        assert!(!std::sync::Arc::ptr_eq(locks.buttons.get().unwrap(), locks.database.get().unwrap()));
        drop(world);
        drop(locks);
        drop((buttons, inner, outer));
    }

    #[test]
    fn finishing_media_releases_all_joiners_without_holding_the_world() {
        use crate::units::player::PlayerMutation;
        use crate::world::game_hooks::GameWorld;
        use std::sync::mpsc;
        use std::time::Duration;

        // Each edit signals after releasing the borrow so the test can
        // finish the load as soon as both threads have observed it.
        struct Owner(Mutex<crate::World>, mpsc::Sender<()>);
        impl GameWorld for Owner {
            fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                f(&self.0.lock().unwrap());
            }
            fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                f(&mut self.0.lock().unwrap());
                self.1.send(()).unwrap();
            }
        }

        let mut world = crate::World::new();
        let handle = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let upgrade = crate::ids::StatsHandle::from_u64(handle).unwrap();
        let change = |kind, change| ChangeRef { upgrade, kind, change };
        assert!(change(LoadKind::Media, LoadChange::Begin).apply_in(&mut world));
        assert!(change(LoadKind::Buttons, LoadChange::Begin).apply_in(&mut world));
        let (read, observed) = mpsc::channel();
        let (done, completed) = mpsc::channel();
        let owner = Arc::new(Owner(Mutex::new(world), read));
        let joiners = [0, 1].map(|_| {
            let owner = owner.clone();
            let done = done.clone();
            std::thread::spawn(move || {
                let owner: &dyn GameWorld = &*owner;
                let request = UpgradeRequest::begin(MediaSource::Handle(upgrade), 0, Request::Unload);
                let mut driver = UpgradeDriver::new(request);
                for phase in [MediaPhase::Prepare, MediaPhase::Wait] {
                    assert_eq!(driver.phase(), Some(phase));
                    assert!(owner.update(|world| driver.advance(world)).is_none());
                    driver.resume();
                }
                assert_eq!(driver.phase(), Some(MediaPhase::Advance));
                done.send(()).unwrap();
            })
        });
        let timeout = Duration::from_secs(5);
        for _ in &joiners {
            observed.recv_timeout(timeout).unwrap();
        }
        let session: &dyn GameWorld = &*owner;
        session.update(|w| {
            change(LoadKind::Buttons, LoadChange::Finish).apply_in(w);
            let pending = LoadKind::Media.completion(w, upgrade).unwrap();
            assert!(!*pending.done.lock().unwrap());
            change(LoadKind::Media, LoadChange::Finish).apply_in(w);
        });
        for _ in &joiners {
            completed.recv_timeout(timeout).unwrap();
        }
        for joiner in joiners {
            joiner.join().unwrap();
        }
    }

    #[test]
    fn a_waiting_driver_follows_a_restarted_load_on_the_original_upgrade() {
        let (mut world, cursor) = fixture(Stage::Done);
        let key = cursor.upgrade.raw_u64();
        let other = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let mut p = Box::new(crate::world::Player::new());
        p.objects.upgrades = vec![key];
        let player = world.register_unplaced_player(p);
        world.upgrade_mut(key).unwrap().pending_media = Some(PendingLoad::default());
        let mut driver = UpgradeDriver::new(UpgradeRequest::slot(player, 0, Request::Unload));
        assert!(driver.advance(&mut world).is_none());
        world.player_by_handle_mut(player).unwrap().objects.upgrades[0] = other;
        // Replacing the token completes the old load but starts a new one.
        world.upgrade_mut(key).unwrap().pending_media = Some(PendingLoad::default());
        driver.resume();
        assert_eq!(driver.phase(), Some(MediaPhase::Wait));
        assert!(driver.advance(&mut world).is_none());
        world.upgrade_mut(key).unwrap().pending_media = None;
        driver.resume();
        assert_eq!(driver.phase(), Some(MediaPhase::Wait));
        assert!(driver.advance(&mut world).is_none());
        driver.resume();
        assert_eq!(driver.phase(), Some(MediaPhase::Advance));
        assert_eq!(driver.job.as_ref().unwrap().cursor.upgrade.raw_u64(), key);
    }

    #[test]
    fn removal_signals_pending_buttons_even_before_the_wait_starts() {
        use crate::units::player::PlayerMutation;
        let mut world = crate::World::new();
        let handle = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let upgrade = crate::ids::StatsHandle::from_u64(handle).unwrap();
        let begin = ChangeRef { upgrade, kind: LoadKind::Buttons, change: LoadChange::Begin };
        assert!(begin.apply_in(&mut world));
        let signal = LoadKind::Buttons.completion(&world, upgrade).unwrap();
        assert!(!*signal.done.lock().unwrap());
        let removed = world.remove_upgrade(handle).unwrap();
        assert!(*signal.done.lock().unwrap());
        signal.wait();
        assert!(removed.pending_buttons.is_none());
    }

    #[test]
    fn media_handles_and_loads_follow_the_owning_snapshot() {
        use ee_data::db_tables::Button;
        use ee_data::tables::SimulationData;

        struct TestButton;
        impl Button for TestButton {
            fn fields(&self) -> ee_data::tables::EeDataButtonFields {
                Default::default()
            }
            fn name(&self) -> &std::ffi::CStr {
                c"button"
            }
            fn count(&self) -> u32 {
                0
            }
            fn load_media(&self, load: bool) -> i32 {
                if load {
                    42
                } else {
                    -42
                }
            }
        }
        let button: Arc<dyn Button> = Arc::new(TestButton);
        let first = SimulationData {
            media: vec![17],
            buttons: vec![Some((34, Arc::downgrade(&button)))],
            ..Default::default()
        };
        let second = SimulationData { media: vec![19], ..Default::default() };
        assert_eq!(GraphicObjectHandle::from_media_index(&first, 0).raw(), 17);
        assert_eq!(GraphicObjectHandle::from_media_index(&second, 0).raw(), 19);
        let handle = ButtonHandle::from_index(&first, 0);
        assert_eq!(handle.raw(), 34);
        assert_eq!(handle.load_media(&first, true), 42);
        assert_eq!(handle.load_media(&second, true), 0);
        assert_eq!(handle.load_media(&first, false), -42);
        let pending = ButtonAsset::read(&first, handle);
        let expired = ButtonAsset::read(&first, handle);
        assert_eq!(pending.apply(false), -42);
        drop(button);
        assert_eq!(expired.apply(true), 0);
        assert_eq!(handle.load_media(&first, true), 0);
    }

    #[test]
    fn absent_database_records_are_null_handles() {
        let world = crate::World::new();
        assert_eq!(ButtonHandle::from_index(&world.data, -1), ButtonHandle::NONE);
        assert_eq!(GraphicObjectHandle::from_media_index(&world.data, u32::MAX), GraphicObjectHandle::NONE);
    }

    #[test]
    fn reference_changes_preserve_the_other_loaders_pending_work() {
        use crate::units::player::PlayerMutation;
        use LoadChange::*;
        use LoadKind::*;
        let mut world = crate::World::new();
        let handle = world.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let upgrade = crate::ids::StatsHandle::from_u64(handle).unwrap();
        let update = |kind, change| ChangeRef { upgrade, kind, change };
        assert!(update(Media, Begin).apply_in(&mut world));
        assert!(update(Buttons, Begin).apply_in(&mut world));
        assert!(!update(Media, Begin).apply_in(&mut world));
        update(Buttons, Finish).apply_in(&mut world);
        let u = world.upgrade(handle).unwrap();
        assert!(u.pending_media.is_some());
        assert!(u.pending_buttons.is_none());
        assert_eq!((u.fields.mMediaCount, u.fields.mButtonLoadCount), (2, 1));
        update(Media, Finish).apply_in(&mut world);
        assert!(!update(Media, Release).apply_in(&mut world));
        assert!(update(Buttons, Release).apply_in(&mut world));
        assert!(!update(Buttons, Release).apply_in(&mut world));
        assert!(update(Media, Release).apply_in(&mut world));
        assert!(!update(Media, Release).apply_in(&mut world));
        let u = world.upgrade(handle).unwrap();
        assert_eq!((u.fields.mMediaCount, u.fields.mButtonLoadCount), (0, -1));
    }

    #[test]
    fn a_slot_replacement_changes_new_loads_but_not_a_running_session() {
        use crate::world::{Player, Unit, UnitClassUpgrade};
        let mut w = crate::World::new();
        let old = w.register_upgrade(UnitClassUpgrade::new(None));
        let new = w.register_upgrade(UnitClassUpgrade::new(None));
        let mut player = Box::new(Player::new());
        player.objects.upgrades = vec![old];
        let owner = w.name_player(&mut player);
        let id = crate::ids::PlayerId::new(2).unwrap();
        w.set_player(id, player);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mPlayer = Some(id);
        let (_, handle) = w.units_mut().insert(unit, true);
        let running = MediaSource::Unit(handle).bind(&w, 0).session.unwrap();
        assert_eq!((running.player, running.upgrade.raw_u64()), (owner, old));
        w.player_by_handle_mut(owner).unwrap().objects.upgrades[0] = new;
        assert_eq!(MediaSource::Slot(0).bind(&w, owner).session.unwrap().upgrade.raw_u64(), new);
        assert_eq!(MediaSource::Handle(running.upgrade).bind(&w, owner).session.unwrap().upgrade.raw_u64(), old);
    }

    #[test]
    fn silent_cast_unload_preserves_the_player_but_rebinds_the_button_slot() {
        use crate::{
            ids::PlayerId,
            world::{Player, Unit, UnitClassUpgrade},
        };
        let mut world = crate::World::new();
        let first = PlayerId::new(1).unwrap();
        let second = PlayerId::new(2).unwrap();
        world.set_player(first, Box::new(Player::new()));
        world.set_player(second, Box::new(Player::new()));
        let player = world.player_handle(first);
        let (key, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(first);
        let before = world.register_upgrade(UnitClassUpgrade::new(None));
        let after = world.register_upgrade(UnitClassUpgrade::new(None));
        world.player_by_handle_mut(player).unwrap().objects.upgrades = vec![before];
        let (job, buttons) = UpgradeRequest::unload_cast(caster, 0, true).prepare(&mut world);
        assert_eq!(job.unwrap().cursor.upgrade.raw_u64(), before);
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(second);
        world.player_by_handle_mut(player).unwrap().objects.upgrades[0] = after;
        let (button_job, more) = buttons.unwrap().prepare(&mut world);
        let button = button_job.unwrap().cursor;
        assert_eq!((button.player, button.upgrade.raw_u64()), (player, after));
        assert!(more.is_none());
        assert!(UpgradeRequest::unload_cast(caster, 0, false).prepare(&mut world).1.is_none());
    }

    #[test]
    fn preload_buttons_follow_the_original_type_and_the_current_upgrade() {
        use crate::world::{Player, UnitClass, UnitClassUpgrade};
        let mut w = crate::World::new();
        let id = crate::ids::ClassId::new(8);
        let mut class = UnitClass::new();
        class.fields.mUnitType = 1;
        let class = w.unit_classes_mut().insert(id, class);
        let player = w.register_unplaced_player(Box::new(Player::new()));
        let empty = MediaSource::Class(id).bind(&w, player);
        assert!(empty.session.is_none());
        assert_eq!(empty.class_slot, Some(1));
        let first = w.register_upgrade(UnitClassUpgrade::new(None));
        let second = w.register_upgrade(UnitClassUpgrade::new(None));
        w.player_by_handle_mut(player).unwrap().objects.upgrades = vec![first, first];
        let media = MediaSource::Class(id).bind(&w, player);
        w.unit_classes_mut().by_handle_mut(class).unwrap().fields.mUnitType = 0;
        w.player_by_handle_mut(player).unwrap().objects.upgrades[1] = second;
        let buttons = MediaSource::Slot(media.class_slot.unwrap()).bind(&w, player);
        assert_eq!(media.session.unwrap().upgrade.raw_u64(), first);
        assert_eq!(buttons.session.unwrap().upgrade.raw_u64(), second);
    }

    #[test]
    fn member_scan_skips_holes_and_reads_new_links_after_a_callback() {
        let mut members = Members { next: 0, flags: MODEL | DEATH, button: true };
        assert_eq!(members.advance(|_| 42), Some((MediaSlot::Death, 42)));
        assert_eq!(members.advance(|_| 17), Some((MediaSlot::Model, 17)));
        assert_eq!(members.advance(|_| 0), Some((MediaSlot::Button, 0)));
        assert!(!members.pending());
        let mut destruction = Members { next: 0, flags: !0, button: false };
        assert_eq!(destruction.advance(|_| 0), None);
    }

    fn fixture(stage: Stage) -> (crate::World, MediaCursor) {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(2);
        world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
        let handle = world.register_upgrade(crate::world::UnitClassUpgrade::new(Some(id)));
        let upgrade = crate::ids::StatsHandle::from_u64(handle).unwrap();
        (world, MediaCursor { upgrade, player: 0, stage })
    }

    #[test]
    fn human_research_delivers_commands_once_before_relocking_buttons() {
        use super::super::uc_media::{ResearchAsset, ResearchButtons};
        let (mut world, mut cursor) = fixture(Stage::Done);
        let catalog = world.data().clone();
        let buttons = ResearchButtons::new(catalog.clone(), true, None, vec![], [7; 9]);
        cursor.stage = Stage::Research { buttons, load: true };
        let Work::Research { asset, data, load } = cursor.advance(&mut world) else { panic!("commands") };
        assert_eq!(asset, ResearchAsset::Commands([7; 9]));
        assert!(Arc::ptr_eq(&catalog, &data));
        assert!(load);
        assert!(matches!(cursor.advance(&mut world), Work::Relock));
    }

    #[test]
    fn priest_reload_checks_class_replacement_before_relocking() {
        let (mut world, mut cursor) = fixture(Stage::Class { kind: LoadKind::Media, load: true });
        let id = crate::ids::ClassId::new(2);
        let mut class = crate::world::UnitClass::new();
        class.fields.mCategory = 0xd;
        world.unit_classes_mut().insert(id, class);
        assert!(matches!(
            cursor.advance(&mut world),
            Work::Class { assets: super::super::uc_media::ClassMedia::Priest { .. }, load: true }
        ));
        world.unit_classes_mut().insert(id, crate::world::UnitClass::new());
        assert!(matches!(cursor.advance(&mut world), Work::Relock));
    }

    #[test]
    fn joining_an_in_progress_load_keeps_media_and_buttons_independent() {
        let (mut world, mut cursor) = fixture(Stage::Begin(Request::Load(!0)));
        assert!(matches!(cursor.advance(&mut world), Work::Unlock));
        let mut second = MediaCursor { upgrade: cursor.upgrade, player: 0, stage: Stage::Begin(Request::Load(!0)) };
        assert!(matches!(second.advance(&mut world), Work::Join(LoadKind::Media)));
        second.stage = Stage::Begin(Request::LoadButtons);
        assert!(matches!(second.advance(&mut world), Work::Unlock));
        let u = world.upgrade(cursor.upgrade.raw_u64()).unwrap();
        assert_eq!((u.fields.mMediaCount, u.fields.mButtonLoadCount), (2, 1));
        assert!(u.pending_media.is_some() && u.pending_buttons.is_some());
        assert!(matches!(
            second.advance(&mut world),
            Work::Class { assets: super::super::uc_media::ClassMedia::Buttons(_), load: true }
        ));
        assert!(matches!(second.advance(&mut world), Work::Relock));
        assert!(matches!(second.advance(&mut world), Work::Done));
        let u = world.upgrade(cursor.upgrade.raw_u64()).unwrap();
        assert!(u.pending_media.is_some() && u.pending_buttons.is_none());
        second.stage = Stage::Begin(Request::UnloadButtons);
        assert!(matches!(second.advance(&mut world), Work::Class { load: false, .. }));
        assert!(matches!(second.advance(&mut world), Work::Done));
    }

    #[test]
    fn media_scan_rechecks_links_and_balances_every_queued_sound() {
        use crate::world::outputs::Output;
        let (mut world, mut cursor) = fixture(Stage::Begin(Request::Load(0x7f)));
        let key = cursor.upgrade.raw_u64();
        let row = Arc::new(crate::units::audio::SoundRecord::new(Default::default()));
        world.shared.sounds.replace((3..=8).map(|k| (k, Arc::downgrade(&row), b"tone.wav".as_slice())));
        let links = &mut world.upgrade_mut(key).unwrap().links;
        for (_, slot) in Members::ORDER {
            links.set_media_slot(slot, slot as u64 + 1);
        }
        links.set_media_slot(MediaSlot::Button, 1);
        assert!(matches!(cursor.advance(&mut world), Work::Unlock));
        for expected in [5, 6, 7, 8, 4, 3] {
            assert!(matches!(cursor.advance(&mut world), Work::SoundQueued));
            let mut events = world.take_outputs().unwrap();
            let Output::SoundMedia { handle, load: true } = events.pop().unwrap() else { panic!() };
            assert!(events.is_empty());
            assert_eq!(handle, expected);
            if handle == 5 {
                world.upgrade_mut(key).unwrap().links.set_media_slot(MediaSlot::Model, 77);
            }
        }
        assert_eq!(world.upgrade(key).unwrap().links.media_slot(MediaSlot::AcknowledgeFirst), 5);
        assert!(matches!(cursor.advance(&mut world), Work::Member { asset: Media::Model(77), load: true }));
        assert!(
            matches!(cursor.advance(&mut world), Work::Member { asset: Media::Button(button), load: true } if button.handle.raw() == 1)
        );
        world.upgrade_mut(key).unwrap().fields.mAreaEffectTemplates = [4, 3, 2, 1];
        let areas = world.shared.areas.clone();
        let fixture_template = |id| {
            Some(areas.template_from_parts(
                Default::default(),
                crate::tech::area_effect::EeAreaEffectTemplateLinks {
                    mMedia: crate::ids::AreaMediaHandle::from_raw(id),
                    ..Default::default()
                },
            ))
        };
        world.area_templates = (0..5).map(fixture_template).collect();
        for expected in [4, 9, 2, 1] {
            assert!(
                matches!(cursor.advance(&mut world), Work::Template { template, load:true } if template.mMedia.unwrap().raw()==expected)
            );
            if expected == 4 {
                world.area_templates[3] = fixture_template(9);
            }
        }
        assert!(matches!(cursor.advance(&mut world), Work::Class { load: true, .. }));
        assert!(matches!(cursor.advance(&mut world), Work::Relock));
        assert!(matches!(cursor.advance(&mut world), Work::Done));
        assert!(world.upgrade(key).unwrap().pending_media.is_none());
        cursor.stage = Stage::Begin(Request::Load(!0));
        assert!(matches!(cursor.advance(&mut world), Work::Join(LoadKind::Media)));
        cursor.stage = Stage::Begin(Request::Unload);
        assert!(matches!(cursor.advance(&mut world), Work::Done));
        cursor.stage = Stage::Begin(Request::Unload);
        for expected in [5, 6, 7, 8, 4, 3] {
            assert!(matches!(cursor.advance(&mut world), Work::SoundQueued));
            let mut events = world.take_outputs().unwrap();
            assert!(matches!(events.pop(),Some(Output::SoundMedia{handle,load:false}) if handle==expected));
            assert!(events.is_empty());
        }
        assert!(matches!(cursor.advance(&mut world), Work::Member { asset: Media::Model(77), load: false }));
        assert!(
            matches!(cursor.advance(&mut world), Work::Member { asset: Media::Button(button), load: false } if button.handle.raw() == 1)
        );
        for expected in [4, 9, 2, 1] {
            assert!(
                matches!(cursor.advance(&mut world), Work::Template { template, load:false } if template.mMedia.unwrap().raw()==expected)
            );
        }
        assert!(matches!(cursor.advance(&mut world), Work::Class { load: false, .. }));
        assert!(matches!(cursor.advance(&mut world), Work::Done));
        assert_eq!(world.upgrade(key).unwrap().fields.mMediaCount, 0);
    }

    #[test]
    fn replacement_rechecks_the_load_count_after_unloading_the_old_media() {
        let (mut world, mut cursor) = fixture(Stage::Replace(MediaSlot::Model, 45));
        let key = cursor.upgrade.raw_u64();
        let u = world.upgrade_mut(key).unwrap();
        u.fields.mMediaCount = 1;
        u.links.set_media_slot(MediaSlot::Model, 44);
        assert!(matches!(cursor.advance(&mut world), Work::Member { asset: Media::Model(44), load: false }));
        world.upgrade_mut(key).unwrap().fields.mMediaCount = 0;
        assert!(matches!(cursor.advance(&mut world), Work::Done));
        assert_eq!(world.upgrade(key).unwrap().links.media_slot(MediaSlot::Model), 45);
    }

    #[test]
    fn group_cues_preserve_remote_and_missing_upgrade_turns() {
        use crate::world::{Group, Unit, UnitClassUpgrade};
        let mut world = crate::World::new();
        let (id, unit) = world.units_mut().insert(Box::new(Unit::new(true)), true);
        let group = world.groups_mut().alloc(Group { units: vec![unit], ..Default::default() });
        assert_eq!(GroupCue::ScenarioOrder(group.to_raw()).resolve(&mut world), Some(0));
        let upgrade = world.register_upgrade(UnitClassUpgrade::new(None));
        let links = &mut world.upgrade_mut(upgrade).unwrap().links;
        links.set_media_slot(MediaSlot::AcknowledgeFirst, 101);
        links.set_media_slot(MediaSlot::AcknowledgeSecond, 102);
        links.set_media_slot(MediaSlot::SelectionFirst, 103);
        world.units_mut().get_mut(id).unwrap().unit.mStats = crate::ids::StatsHandle::from_u64(upgrade);
        assert_eq!(GroupCue::ScenarioOrder(group.to_raw()).resolve(&mut world), Some(101));
        let remote = LocalCue {
            source: GroupCue::Command { unit, cue: crate::units::selection::Sound::Acknowledgement },
            player: 77_u64.into(),
        };
        assert!(remote.select(&mut world, Some(11)).is_none());
        assert_eq!(GroupCue::ScenarioOrder(group.to_raw()).resolve(&mut world), Some(101));
        world.executing_local_selection = false;
        assert_eq!(GroupCue::SavedSelection(unit).resolve(&mut world), None);
        world.executing_local_selection = true;
        assert_eq!(GroupCue::SavedSelection(unit).resolve(&mut world), Some(103));
        let order = || LocalCue { source: GroupCue::ScenarioOrder(group.to_raw()), player: 11u64.into() };
        assert!(order().select(&mut world, Some(77)).is_none());
        let cue = order().select(&mut world, Some(11)).unwrap();
        assert!(std::sync::Arc::ptr_eq(&cue.catalog, &world.shared.sounds));
        assert_eq!(cue.handle, 101);
        let selection = || LocalCue {
            source: GroupCue::Command { unit, cue: crate::units::selection::Sound::Selection },
            player: 11u64.into(),
        };
        // No published world means no selection turn. The second slot
        // is silent, but still advances the next local command to the first.
        assert!(selection().select(&mut world, None).is_none());
        assert!(selection().select(&mut world, Some(11)).is_none());
        assert_eq!(selection().select(&mut world, Some(11)).unwrap().handle, 103);
        world.groups_mut().remove(group);
        assert_eq!(GroupCue::ScenarioOrder(group.to_raw()).resolve(&mut world), None);
    }

    #[test]
    fn sounds_alternate() {
        let mut turns = SoundTurns::default();
        assert_eq!(turns.slot(false, 1), Some(MediaSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(false, -1), Some(MediaSlot::AcknowledgeFirst));
        assert_eq!(turns.slot(true, -1), Some(MediaSlot::SelectionFirst));
        assert_eq!(turns.slot(true, -1), Some(MediaSlot::SelectionSecond));
        assert_eq!(turns.slot(false, -1), Some(MediaSlot::AcknowledgeSecond));
        assert_eq!(turns.slot(true, 2), None);
    }
}
