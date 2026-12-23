//! A player's unit class copy's media (`EEUnitClassUpgrade`, EEUnitClassUpgrade.cpp 0x23b61a..0x23c332; the groups
//! lane, round 1): the media and button load counts, the loads and unloads of its sounds, model, button and
//! area-effect templates and of its class's media and buttons, the media setters, and the two sounds' round robins.
//! The game resolves the owning upgrade again after host callbacks. A request holds
//! the World until it is done, so no other thread can be inside a load: a second
//! request can only come from a callback of the first.

use crate::ids::{GroupId, HandleKey, PlayerHandle, StatsHandle, UnitClassHandle, UnitHandle};
use crate::world::environment::Environment;
use crate::world::game_hooks::GameWorld;
use crate::world::unit_class_fields::{ButtonHandle, GraphicObjectHandle};
use std::sync::Arc;

#[cfg(not(test))]
impl crate::tech::area_records::AreaRecords {
    pub(crate) fn object_media(&self, owner: &dyn GameWorld, handle: usize, load: bool, sim_world: &mut crate::World) {
        load_object(owner, &self.graphic_effects, &self.sounds, handle, load, sim_world)
    }
}

/// Resolve graphics, sound samples and graphic effects in the owning catalogs.
pub(crate) fn load_object(
    owner: &dyn GameWorld,
    effects: &crate::world::graphic_effects::GraphicEffects,
    sounds: &crate::units::audio::Sounds,
    handle: usize,
    load: bool,
    sim_world: &mut crate::World,
) {
    if handle == 0 {
        return;
    }
    if let Some(graphic) = sim_world.graphics().lookup(handle).cloned() {
        graphic.load_media(owner, load, sim_world);
    } else if !sounds.try_load_media(owner, handle, load, sim_world) {
        effects.load(owner, handle, load, false, sim_world);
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LoadKind {
    Media,
    Buttons,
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

/// Media and buttons count and load independently.
struct ChangeRef {
    upgrade: StatsHandle,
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
            LoadKind::Media => (&mut u.fields.mMediaCount, &mut u.loading_media),
            LoadKind::Buttons => (&mut u.fields.mButtonLoadCount, &mut u.loading_buttons),
        };
        self.change.update(self.kind, count, |value| *loading = value)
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

/// A loader resumes by handle. Only the driver calls the presentation layer.
/// No record borrow crosses that boundary.
struct MediaCursor {
    upgrade: StatsHandle,
    player: Option<PlayerHandle>,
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
                        return Work::Done;
                    }
                    self.stage = match kind {
                        LoadKind::Media => {
                            let flags = if let Request::Load(flags) = request { flags } else { !0 };
                            Stage::Members { scan: Members { next: 0, flags, button: true }, load, destroying: false }
                        }
                        LoadKind::Buttons => Stage::Class { kind, load },
                    };
                }
                Stage::Members { mut scan, load, destroying } => {
                    let current = world.upgrade(key);
                    let next = scan.advance(|slot| current.map_or(0, |u| u.links.media_slot(slot)));
                    if let Some((slot, object)) = next {
                        self.stage = Stage::Members { scan, load, destroying };
                        let asset = member(world, slot, object);
                        if let Media::Sound(object) = asset {
                            if load && current.is_none_or(|upgrade| !upgrade.loading_media) {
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
                        self.stage = Stage::Finish(kind);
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
                        self.stage = Stage::Finish(LoadKind::Media);
                    }
                    if let Some(assets) = (ClassAssets::AfterPriest { class }).read(world, self.player) {
                        return Work::Class { assets, load };
                    }
                }
                Stage::Research { mut buttons, load } => {
                    if load {
                        self.stage = Stage::Finish(LoadKind::Buttons);
                    }
                    if let Some(asset) = buttons.next(world) {
                        let data = buttons.data.clone();
                        if matches!(asset, super::uc_media::ResearchAsset::Node { .. }) {
                            self.stage = Stage::Research { buttons, load };
                        }
                        return Work::Research { asset, data, load };
                    }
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
    pub fn upgrade_sound(&mut self, handle: impl HandleKey<StatsHandle>, selection: bool, index: i32) -> u64 {
        let Some(links) = self.upgrade(handle).map(|u| u.links) else {
            return 0;
        };
        self.sound_turns.slot(selection, index).map_or(0, |slot| links.media_slot(slot))
    }
}

/// The source determines when a turn is consumed, including a silent or remote command.
pub enum GroupCue {
    Command { unit: Option<UnitHandle>, cue: super::selection::Sound },
    SavedSelection(Option<UnitHandle>),
    ScenarioOrder(GroupId),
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
                let stats = unit.unit.mStats;
                let sound = world.upgrade(stats)?.links.media_slot(slot);
                return Some(sound);
            }
            Self::SavedSelection(unit) => {
                if !world.executing_local_selection {
                    return None;
                }
                (unit, true)
            }
            Self::ScenarioOrder(group) => (Some(*world.groups().get(group)?.units.first()?), false),
        };
        // Missing upgrades in saved groups and scenario orders do not consume a turn.
        let stats = world.units().get_by_handle(unit)?.unit.mStats;
        Some(world.upgrade_sound(stats, selection, -1))
    }
}

struct LocalCue {
    source: GroupCue,
    player: super::player_units::Roster,
}

impl LocalCue {
    /// `local` is the published view's player. Without a view it is `None`, without a player `Some(None)`.
    fn select(self, world: &mut crate::World, local: Option<Option<PlayerHandle>>) -> Option<super::audio::Cue> {
        // Selection commands require a published local roster even to take
        // a turn. Other commands advance before checking who hears them.
        if local.is_none() && matches!(self.source, GroupCue::Command { cue: super::selection::Sound::Selection, .. }) {
            return None;
        }
        let sound = self.source.resolve(world)?;
        let local = local?;
        (sound != 0 && PlayerHandle::from_u64(self.player.resolve(world)) == local)
            .then(|| super::audio::Cue::new(world, sound))
    }
}

impl GroupCue {
    pub fn queue_in(self, world: &mut crate::World, player: impl Into<super::player_units::Roster>) {
        let local =
            crate::world::WorldView::from_world(world).map(|view| view.current_player().map(|p| p.player().handle()));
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

/// Open the player's upgrade from a single world.
/// After a callback, continue with the same upgrade even if the slot changed.
#[derive(Debug, PartialEq)]
enum MediaSource {
    Handle(StatsHandle),
    Slot(usize),
    Unit(Option<UnitHandle>),
    Class(crate::ids::ClassId),
}

/// Keep the upgrade selected at entry, even when a callback replaces
/// the player's slot during an unload.
#[derive(Debug)]
pub(super) struct MediaSession {
    upgrade: StatsHandle,
    player: Option<PlayerHandle>,
    assets: Arc<Environment>,
}

impl PartialEq for MediaSession {
    fn eq(&self, other: &Self) -> bool {
        self.upgrade == other.upgrade && self.player == other.player && Arc::ptr_eq(&self.assets, &other.assets)
    }
}

impl MediaSession {
    fn new(world: &crate::World, player: Option<PlayerHandle>, upgrade: StatsHandle) -> Self {
        Self { upgrade, player, assets: world.shared.environment.clone() }
    }

    /// Class count is frozen at the start. Slot contents are read after
    /// each callback. Empty and unloaded upgrades require no callback.
    pub(super) fn next_release(
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        slots: &mut std::ops::Range<usize>,
    ) -> Option<Self> {
        for index in slots {
            let Some(upgrade) = upgrade_at(world, player, index) else { continue };
            if world.upgrade(upgrade).is_some_and(|u| u.fields.mMediaCount > 0) {
                return Some(Self::new(world, None, upgrade));
            }
            // Its fields are plain owned data with no media or game callbacks.
            drop(world.remove_upgrade(upgrade.raw_u64()));
        }
        None
    }
}

fn upgrade_at(world: &crate::World, player: Option<PlayerHandle>, index: usize) -> Option<StatsHandle> {
    let raw = *world.player_by_handle(player)?.objects.upgrades.get(index)?;
    StatsHandle::from_u64(raw)
}

/// The loader keeps the unit type for the button pass, even if the
/// upgrade slot was empty or the class is replaced during media I/O.
#[derive(Default)]
struct OpenedMedia {
    session: Option<MediaSession>,
    class_slot: Option<usize>,
}

impl MediaSource {
    fn bind(self, world: &crate::World, player: Option<PlayerHandle>) -> OpenedMedia {
        let mut class_slot = None;
        let (player, upgrade) = match self {
            Self::Handle(handle) => (player, Some(handle)),
            Self::Slot(index) => (player, upgrade_at(world, player, index)),
            Self::Unit(handle) => {
                let Some((_, unit)) = super::rec::UnitKey::Handle(UnitHandle::opt_u64(handle)).resolve(world) else {
                    return OpenedMedia::default();
                };
                let owner = unit.rts.mPlayer.and_then(|id| world.player(id)).map(|player| player.handle());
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
            .filter(|handle| world.upgrade(*handle).is_some())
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
    CastUnit { player: Option<PlayerHandle>, index: i32 },
    UnloadCast { caster: Option<UnitHandle>, index: usize, buttons: bool },
    Begin { source: MediaSource, player: Option<PlayerHandle>, request: Request, preload: bool },
    Destroy(StatsHandle),
    Replace(StatsHandle, MediaSlot, u64),
    Release(MediaSession),
}

impl UpgradeRequest {
    fn begin(source: MediaSource, player: Option<PlayerHandle>, request: Request) -> Self {
        Self(Order::Begin { source, player, request, preload: false })
    }

    pub(crate) fn cast_unit(player: Option<PlayerHandle>, index: i32) -> Self {
        Self(Order::CastUnit { player, index })
    }

    /// No sound or graphic preceded this unload, so the first unit slot
    /// selects the caster’s player. A button pass retains the player, not
    /// the current upgrade.
    pub(crate) fn unload_cast(caster: Option<UnitHandle>, index: usize, buttons: bool) -> Self {
        Self(Order::UnloadCast { caster, index, buttons })
    }

    pub fn slot(player: Option<PlayerHandle>, index: usize, request: Request) -> Self {
        Self::begin(MediaSource::Slot(index), player, request)
    }

    pub fn class(player: Option<PlayerHandle>, class: crate::ids::ClassId, load: bool, preload: bool) -> Self {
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
            // delivers its sound before advancing to the next slot.
            owner.flush_before_transaction(sim_world);
            let mut driver = UpgradeDriver::new(self);
            while let Some(work) = owner.update_in(sim_world, |world| driver.advance(world)) {
                driver.deliver(owner, work, sim_world);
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
                // I/O, even when no player warning log is installed.
                #[cfg(not(test))]
                if let Some(player) = world.player_by_handle(player).filter(|p| p.lists.is_some()).map(|p| p.handle()) {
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
            Order::Destroy(handle) => (MediaSource::Handle(handle).bind(world, None).session, Stage::Destroy),
            Order::Replace(handle, slot, value) => {
                (MediaSource::Handle(handle).bind(world, None).session, Stage::Replace(slot, value))
            }
            Order::Release(session) => (Some(session), Stage::unloading()),
        };
        (session.map(|s| MediaJob::new(s, stage)), buttons)
    }
}

struct MediaJob {
    cursor: MediaCursor,
    assets: Arc<Environment>,
}

impl MediaJob {
    fn new(MediaSession { upgrade, player, assets }: MediaSession, stage: Stage) -> Self {
        Self { cursor: MediaCursor { upgrade, player, stage }, assets }
    }
}

/// Both connected and standalone sessions execute the same cursor.
/// Only the owner knows how to commit an edit and deliver its outputs.
struct UpgradeDriver {
    next: Option<UpgradeRequest>,
    job: Option<MediaJob>,
}

impl UpgradeDriver {
    fn new(request: UpgradeRequest) -> Self {
        Self { next: Some(request), job: None }
    }

    /// The next work to deliver. A request whose slot is empty does nothing. The
    /// button pass binds its upgrade only after the first pass is done.
    fn advance(&mut self, world: &mut crate::World) -> Option<Work> {
        while self.job.is_none() {
            (self.job, self.next) = self.next.take()?.prepare(world);
        }
        self.job.as_mut().map(|job| job.cursor.advance(world))
    }

    fn finish(&mut self) {
        self.job = None;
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

    impl UpgradeDriver {
        /// Called only after the world edit and its sound outputs have returned.
        pub(super) fn deliver(&mut self, owner: &dyn GameWorld, delivery: Work, sim_world: &mut crate::World) {
            let job = self.job.as_mut().expect("active upgrade");
            let assets = &job.assets;
            let cursor = &mut job.cursor;
            match delivery {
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

    pub fn destroy_upgrade(owner: &dyn GameWorld, upgrade: Option<StatsHandle>, sim_world: &mut crate::World) {
        if let Some(handle) = upgrade {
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
        upgrade: Option<StatsHandle>,
        player: Option<PlayerHandle>,
        request: Request,
        sim_world: &mut crate::World,
    ) {
        if let Some(handle) = upgrade {
            UpgradeRequest::begin(MediaSource::Handle(handle), player, request).submit(owner, sim_world);
        }
    }

    pub(crate) fn unit_class_media(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        request: Request,
        sim_world: &mut crate::World,
    ) {
        UpgradeRequest::begin(MediaSource::Unit(unit), None, request).submit(owner, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use std::sync::Mutex;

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
        assert!(matches!(job.cursor.advance(&mut world), Work::Done));
        drop(job);
        assert_eq!(world.upgrade(key).unwrap().links.media_slot(MediaSlot::Model), 55);
        let release = UpgradeRequest(Order::Release(MediaSession::new(&world, None, cursor.upgrade)));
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
        p.objects.upgrades = vec![old.raw_u64()];
        let player = w.register_unplaced_player(p);
        let session = MediaSession::next_release(&mut w, Some(player), &mut (0..1)).unwrap();
        assert_eq!(w.upgrade(old).unwrap().fields.mMediaCount, 2);
        w.player_by_handle_mut(player).unwrap().objects.upgrades[0] = new.raw_u64();
        let mut cursor = MediaCursor { upgrade: session.upgrade, player: session.player, stage: Stage::unloading() };
        assert!(Arc::ptr_eq(&session.assets, &w.shared.environment));
        let Work::Removed(Some(owner)) = cursor.advance(&mut w) else { panic!("expected original upgrade") };
        assert_eq!(owner.fields.mMediaCount, 2);
        assert!(!w.is_live_upgrade(old));
        assert!(w.is_live_upgrade(new));
        cursor.stage = Stage::Destroy;
        assert!(matches!(cursor.advance(&mut w), Work::Removed(None)));
        assert!(MediaSession::next_release(&mut w, Some(player), &mut (0..1)).is_none());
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
        p.objects.upgrades = vec![0, loaded.raw_u64(), original.raw_u64()];
        let player = w.register_unplaced_player(p);
        let mut slots = 0..3;
        let session = MediaSession::next_release(&mut w, Some(player), &mut slots).unwrap();
        assert_eq!(session.upgrade, loaded);
        let replacement = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let appended = w.register_upgrade(crate::world::UnitClassUpgrade::new(None));
        let upgrades = &mut w.player_by_handle_mut(player).unwrap().objects.upgrades;
        upgrades[2] = replacement.raw_u64();
        upgrades.push(appended.raw_u64());
        drop(w.remove_upgrade(loaded));
        assert!(MediaSession::next_release(&mut w, Some(player), &mut slots).is_none());
        assert!(w.is_live_upgrade(original));
        assert!(w.is_live_upgrade(appended));
        assert!(!w.is_live_upgrade(replacement));
    }

    #[test]
    fn a_request_from_a_load_callback_runs_instead_of_waiting_for_that_load() {
        let (mut world, mut outer) = fixture(Stage::Begin(Request::Load(!0)));
        let key = outer.upgrade.raw_u64();
        assert!(matches!(outer.advance(&mut world), Work::Member { load: true, .. }));
        assert!(world.upgrade(key).unwrap().loading_media);
        let request = UpgradeRequest::begin(MediaSource::Handle(outer.upgrade), None, Request::Unload);
        let mut nested = UpgradeDriver::new(request);
        assert!(matches!(nested.advance(&mut world), Some(Work::Member { load: false, .. })));
        assert_eq!(world.upgrade(key).unwrap().fields.mMediaCount, 0);
        nested.finish();
        assert!(nested.advance(&mut world).is_none());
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
        let upgrade = handle;
        let update = |kind, change| ChangeRef { upgrade, kind, change };
        assert!(update(Media, Begin).apply_in(&mut world));
        assert!(update(Buttons, Begin).apply_in(&mut world));
        assert!(!update(Media, Begin).apply_in(&mut world));
        update(Buttons, Finish).apply_in(&mut world);
        let u = world.upgrade(handle).unwrap();
        assert!(u.loading_media);
        assert!(!u.loading_buttons);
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
        player.objects.upgrades = vec![old.raw_u64()];
        let owner = w.name_player(&mut player);
        let id = crate::ids::PlayerId::new(2).unwrap();
        w.set_player(id, player);
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mPlayer = Some(id);
        let (_, handle) = w.units_mut().insert(unit, true);
        let running = MediaSource::Unit(UnitHandle::from_u64(handle)).bind(&w, None).session.unwrap();
        assert_eq!((running.player, running.upgrade), (Some(owner), old));
        w.player_by_handle_mut(owner).unwrap().objects.upgrades[0] = new.raw_u64();
        assert_eq!(MediaSource::Slot(0).bind(&w, Some(owner)).session.unwrap().upgrade, new);
        assert_eq!(MediaSource::Handle(running.upgrade).bind(&w, Some(owner)).session.unwrap().upgrade, old);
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
        let player = world.player(first).unwrap().handle();
        let (key, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(first);
        let before = world.register_upgrade(UnitClassUpgrade::new(None));
        let after = world.register_upgrade(UnitClassUpgrade::new(None));
        world.player_by_handle_mut(player).unwrap().objects.upgrades = vec![before.raw_u64()];
        let (job, buttons) = UpgradeRequest::unload_cast(UnitHandle::from_u64(caster), 0, true).prepare(&mut world);
        assert_eq!(job.unwrap().cursor.upgrade, before);
        world.units_mut().get_mut(key).unwrap().rts.mPlayer = Some(second);
        world.player_by_handle_mut(player).unwrap().objects.upgrades[0] = after.raw_u64();
        let (button_job, more) = buttons.unwrap().prepare(&mut world);
        let button = button_job.unwrap().cursor;
        assert_eq!((button.player, button.upgrade), (Some(player), after));
        assert!(more.is_none());
        assert!(UpgradeRequest::unload_cast(UnitHandle::from_u64(caster), 0, false).prepare(&mut world).1.is_none());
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
        let empty = MediaSource::Class(id).bind(&w, Some(player));
        assert!(empty.session.is_none());
        assert_eq!(empty.class_slot, Some(1));
        let first = w.register_upgrade(UnitClassUpgrade::new(None));
        let second = w.register_upgrade(UnitClassUpgrade::new(None));
        w.player_by_handle_mut(player).unwrap().objects.upgrades = vec![first.raw_u64(), first.raw_u64()];
        let media = MediaSource::Class(id).bind(&w, Some(player));
        w.unit_classes_mut().by_handle_mut(class).unwrap().fields.mUnitType = 0;
        w.player_by_handle_mut(player).unwrap().objects.upgrades[1] = second.raw_u64();
        let buttons = MediaSource::Slot(media.class_slot.unwrap()).bind(&w, Some(player));
        assert_eq!(media.session.unwrap().upgrade, first);
        assert_eq!(buttons.session.unwrap().upgrade, second);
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
        let upgrade = handle;
        (world, MediaCursor { upgrade, player: None, stage })
    }

    #[test]
    fn human_research_delivers_commands_once_before_finishing_buttons() {
        use super::super::uc_media::{ResearchAsset, ResearchButtons};
        let (mut world, mut cursor) = fixture(Stage::Done);
        let catalog = world.data().clone();
        let buttons = ResearchButtons::new(catalog.clone(), true, None, vec![], [7; 9]);
        cursor.stage = Stage::Research { buttons, load: true };
        let Work::Research { asset, data, load } = cursor.advance(&mut world) else { panic!("commands") };
        assert_eq!(asset, ResearchAsset::Commands([7; 9]));
        assert!(Arc::ptr_eq(&catalog, &data));
        assert!(load);
        assert!(matches!(cursor.advance(&mut world), Work::Done));
    }

    #[test]
    fn priest_reload_checks_class_replacement_before_finishing() {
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
        assert!(matches!(cursor.advance(&mut world), Work::Done));
    }

    #[test]
    fn joining_an_in_progress_load_keeps_media_and_buttons_independent() {
        let (mut world, mut cursor) = fixture(Stage::Begin(Request::Load(!0)));
        assert!(matches!(cursor.advance(&mut world), Work::Member { load: true, .. }));
        let mut second = MediaCursor { upgrade: cursor.upgrade, player: None, stage: Stage::Begin(Request::Load(!0)) };
        assert!(matches!(second.advance(&mut world), Work::Done));
        second.stage = Stage::Begin(Request::LoadButtons);
        assert!(matches!(
            second.advance(&mut world),
            Work::Class { assets: super::super::uc_media::ClassMedia::Buttons(_), load: true }
        ));
        let u = world.upgrade(cursor.upgrade.raw_u64()).unwrap();
        assert_eq!((u.fields.mMediaCount, u.fields.mButtonLoadCount), (2, 1));
        assert!(u.loading_media && u.loading_buttons);
        assert!(matches!(second.advance(&mut world), Work::Done));
        let u = world.upgrade(cursor.upgrade.raw_u64()).unwrap();
        assert!(u.loading_media && !u.loading_buttons);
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
        assert!(matches!(cursor.advance(&mut world), Work::Done));
        assert!(!world.upgrade(key).unwrap().loading_media);
        cursor.stage = Stage::Begin(Request::Load(!0));
        assert!(matches!(cursor.advance(&mut world), Work::Done));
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
        let (id, unit) = world.units_mut().insert_unit(Box::new(Unit::new(true)), true);
        let group = world.groups_mut().alloc(Group { units: vec![unit], ..Default::default() });
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(0));
        let upgrade = world.register_upgrade(UnitClassUpgrade::new(None));
        let links = &mut world.upgrade_mut(upgrade).unwrap().links;
        links.set_media_slot(MediaSlot::AcknowledgeFirst, 101);
        links.set_media_slot(MediaSlot::AcknowledgeSecond, 102);
        links.set_media_slot(MediaSlot::SelectionFirst, 103);
        world.units_mut().get_mut(id).unwrap().unit.mStats = Some(upgrade);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(101));
        let remote = LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Acknowledgement },
            player: 77_u64.into(),
        };
        assert!(remote.select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), Some(101));
        world.executing_local_selection = false;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), None);
        world.executing_local_selection = true;
        assert_eq!(GroupCue::SavedSelection(Some(unit)).resolve(&mut world), Some(103));
        let order = || LocalCue { source: GroupCue::ScenarioOrder(group), player: 11u64.into() };
        assert!(order().select(&mut world, Some(Some(PlayerHandle::fixture(77)))).is_none());
        let cue = order().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap();
        assert!(std::sync::Arc::ptr_eq(&cue.catalog, &world.shared.sounds));
        assert_eq!(cue.handle, 101);
        let selection = || LocalCue {
            source: GroupCue::Command { unit: Some(unit), cue: crate::units::selection::Sound::Selection },
            player: 11u64.into(),
        };
        // No published world means no selection turn. The second slot
        // is silent, but still advances the next local command to the first.
        assert!(selection().select(&mut world, None).is_none());
        assert!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).is_none());
        assert_eq!(selection().select(&mut world, Some(Some(PlayerHandle::fixture(11)))).unwrap().handle, 103);
        world.groups_mut().remove(group);
        assert_eq!(GroupCue::ScenarioOrder(group).resolve(&mut world), None);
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
