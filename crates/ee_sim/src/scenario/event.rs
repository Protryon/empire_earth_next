//! The data-driven events and their effects (`src/Empire Earth/Scenario Manager/EEEvent.cpp`; the scenario editor
//! lane's round 4): `EEEvent::LoadEvents`, `Trigger`, `RunEffect` with its EVRN record, the handlers (the button,
//! the tech tree's media, the unit model and sounds, the conversions, the attributes with their EVAT records and
//! the rescale walks, the sound, research, obsolescence and prerequisites, the gather rates) and the pathfinding
//! functor's step. Unit views are copied before effects run. List links are refreshed
//! after mutations to preserve the original order of iteration.
//!
//! The capture records (EVRN, EVAT, EVUN's unit steps and walks, EVHP) are built here with the C++'s bytes: the
//! player's and the upgrade's blocks are the records `EETechCapturePlayer` and `EETechCaptureUpgrade` wrote.

// the C++ member names; c_long/c_ulong are 32 bits on Windows
#![allow(non_snake_case, clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, StatsHandle, TechNodeId, UnitClassHandle, UnitHandle};
use std::num::NonZeroUsize;
use std::os::raw::c_uchar;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::app::capture_record::Record;
use crate::tech::effects::{
    self, EeTechAttributeOp, EeTechEffectHandler, EeTechEffectValues, EeTechUnitView, EeTechUnitWalk,
    EE_TECH_UNIT_BUILT, EE_TECH_UNIT_CARRIED, EE_TECH_UNIT_COMPLEX, EE_TECH_UNIT_ON_TILE,
};
use crate::tech::nodes::{ActiveTree, BoundTree, PlayerTechnology};
use crate::tech::tree_objects::{ButtonSwap, ClassButtons};
use crate::units::cu_life::AnimationProgress;
use crate::units::player::PlayerQuery;
use crate::units::upgrade_media::MediaSlot;
use crate::world::player_fields::EeUnitsPlayerFields;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;

/// The kind of effect that sets a unit's model.
const UNIT_MODEL: i32 = 6;

/// One effect of an event (`EEEventEffect`, ee/EEEvent.h's typedef of this record: a dbeffects row of 88 bytes on
/// every target; provisional names from the tech tree's readers).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioEvEffect {
    pub mUnused1: i32,
    pub mUnusedID: i32,
    /// +0x08 the absolute value (0x1ca591/0x1ca5df: used when +0x0c/+0x10 are 0)
    pub mValue: f32,
    /// +0x0c the offset added to the base
    pub mOffset: f32,
    /// +0x10 the factor of the value
    pub mFactor: f32,
    /// +0x14 a gUnitClassTable index (< EEUnitClassCount())
    pub mUnitClass: i32,
    /// +0x18 a unit class (kind 0x13: its media)
    pub mNewUnitClass: i32,
    pub mUnitSet: i32,
    /// +0x20
    pub mKind: i32,
    /// +0x24 an EEMedia index (kind 6)
    pub mMediaIndex: i32,
    /// +0x28 a tech tree id (kind 9)
    pub mTechnology: i32,
    /// +0x2c (kind 2: 0x28 = an area effect)
    pub mAttribute: i32,
    /// +0x30 an EESoundObject index (kinds 0xf..0x12, 0x14, 0x15)
    pub mSoundID: i32,
    /// +0x34 an EEButtonObject index (kind 1)
    pub mButton: i32,
    /// +0x38 an EEAEManager index (kind 2)
    pub mAreaEffect: i32,
    pub mTerrainType: i32,
    pub mUnused2: i32,
    /// +0x44 (RunEffect 0x1ca7cf: while loading (gLoadingSavedGame) only effects with 1 run)
    pub mRunOnLoad: c_uchar,
    pub mUnused3: c_uchar,
    pub mUnused4: u16,
    pub mUnused5: i32,
    pub mUnused6: i32,
    pub mUnused7: i32,
    /// (sizeof 0x58)
    pub mUnused8: i32,
}

// the dbeffects record's size (tools/eedata specgen reads this assert)
const _: () = assert!(std::mem::size_of::<EeScenarioEvEffect>() == 88);

impl EeScenarioEvEffect {
    /// Decodes one 88-byte little-endian `dbeffects` row (`EEEventEffect`).
    pub fn from_le_bytes(b: &[u8; 88]) -> Self {
        let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let f32_at = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        Self {
            mUnused1: i32_at(0),
            mUnusedID: i32_at(4),
            mValue: f32_at(8),
            mOffset: f32_at(12),
            mFactor: f32_at(16),
            mUnitClass: i32_at(20),
            mNewUnitClass: i32_at(24),
            mUnitSet: i32_at(28),
            mKind: i32_at(32),
            mMediaIndex: i32_at(36),
            mTechnology: i32_at(40),
            mAttribute: i32_at(44),
            mSoundID: i32_at(48),
            mButton: i32_at(52),
            mAreaEffect: i32_at(56),
            mTerrainType: i32_at(60),
            mUnused2: i32_at(64),
            mRunOnLoad: b[68],
            mUnused3: b[69],
            mUnused4: u16::from_le_bytes([b[70], b[71]]),
            mUnused5: i32_at(72),
            mUnused6: i32_at(76),
            mUnused7: i32_at(80),
            mUnused8: i32_at(84),
        }
    }
}

/// Unit and linked complex-unit data used by a single effect or capture step.
#[derive(Default)]
pub struct EventUnit {
    pub id: u32,
    pub class: Option<UnitClassHandle>,
    pub complex: Option<UnitHandle>,
    pub next: Option<UnitHandle>,
    pub view: EeTechUnitView,
}

impl EventUnit {
    pub(super) fn read(w: &crate::World, handle: impl crate::ids::UnitHandleKey) -> Self {
        let Some(unit) = crate::world::UnitView::from_world_handle(w, handle) else { return Self::default() };
        let class = unit.class_in(w);
        let complex = unit.complex_key_in(w);
        let mut flags = 0;
        let mut flight_time = 0;
        if unit.has_tile_node() {
            flags |= EE_TECH_UNIT_ON_TILE;
        }
        if complex.is_some() {
            flags |= EE_TECH_UNIT_COMPLEX;
            if let Some(cx) = unit.complex_unit_in(w).filter(crate::world::UnitView::is_complex) {
                flight_time = cx.complex_fields().mFlightTime;
                if cx.is_built() {
                    flags |= EE_TECH_UNIT_BUILT;
                }
                if cx.previous_part_id().is_some_and(|id| w.units().contains(id)) {
                    flags |= EE_TECH_UNIT_CARRIED;
                }
            }
        }
        Self {
            id: unit.id(),
            class: class.as_ref().map(|c| c.handle()),
            complex,
            next: unit.next_id().and_then(|id| w.units().key_of(id)),
            view: EeTechUnitView {
                unit_type: class.map_or(0, |c| c.unit_type() as i32),
                hit_points: unit.hit_points() as i32,
                flight_time,
                flags,
            },
        }
    }
}

/// Class metadata needed by media and attribute changes. Keep only values,
/// so subsequent effects can freely mutate the world.
#[derive(Clone, Copy)]
pub struct EventClass {
    pub handle: UnitClassHandle,
    pub unit_type: u32,
}

impl From<&crate::world::UnitClass> for EventClass {
    fn from(class: &crate::world::UnitClass) -> Self {
        Self { handle: class.as_handle(), unit_type: class.fields.mUnitType }
    }
}

/// Resolve only the media slot that can actually be updated. Older games
/// can contain a player upgrade even when its class no longer exists.
#[derive(Clone, Copy)]
pub struct ClassMedia {
    pub class: EventClass,
    pub active: Option<StatsHandle>,
}

impl ClassMedia {
    pub(super) fn read(world: &crate::World, player: PlayerHandle, class: EventClass) -> Self {
        let active = ClassTarget { player, unit_type: class.unit_type }
            .upgrade_in(world)
            .filter(|handle| world.upgrade(handle.raw_u64()).is_some());
        Self { class, active }
    }
}

/// Class texture changes may invoke the game. Finish the node edit after
/// the last change and resolve its current upgrade in that same borrow.
pub struct EventButton {
    node: TechNodeId,
    player: PlayerHandle,
    index: u32,
    classes: ClassButtons,
}

pub enum ButtonStep {
    Swap(ButtonSwap),
    Complete(Option<ClassMedia>),
}

pub struct EventMedia {
    pub target: ClassMedia,
    pub upgrade: StatsHandle,
    pub old_model: u64,
    pub model: Option<NonZeroUsize>,
    /// The size its units are drawn at from now on (`None`: as before).
    pub scale: Option<f32>,
}

/// Resolve the class, its latest applicable media effect, and the player's
/// upgrade slot together. Release the world before loading a model or sound.
pub(super) struct MediaTarget<'a> {
    pub effect: &'a EeScenarioEvEffect,
    pub id: i32,
}

impl crate::units::player::PlayerQuery for MediaTarget<'_> {
    type Output = Option<EventMedia>;

    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let player = player?;
        let class = EventClass::from(world.unit_classes().at(self.effect.mUnitClass as u32 as usize)?);
        let latest = crate::tech::nodes::LatestEffect {
            id: self.id,
            unit_type: class.unit_type as i32,
            kind: self.effect.mKind,
        };
        if !latest.read(world, Some(player)) {
            return None;
        }
        let model = NonZeroUsize::new(world.data().media_handle(self.effect.mMediaIndex as u32 as usize));
        let epoch = world.tech().epoch_of(self.id);
        EventMedia::of(world, player, class, model, (self.effect.mKind == UNIT_MODEL).then_some(epoch))
    }
}

impl EventMedia {
    /// `epoch`: when a trait of the player's civilization may draw the unit as another.
    fn of(
        world: &crate::World,
        player: PlayerHandle,
        class: EventClass,
        model: Option<NonZeroUsize>,
        epoch: Option<i32>,
    ) -> Option<Self> {
        let upgrade = *world.player_by_handle(player)?.objects.upgrades.get(class.unit_type as usize)?;
        let upgrade = StatsHandle::from_u64(upgrade)?;
        let old_model = world.upgrade(upgrade.raw_u64()).map_or(0, |u| u.model_handle());
        let owner = world.player_by_handle(player)?;
        let drawn = epoch.and_then(|epoch| world.drawn_as(owner, class.unit_type as i32, epoch));
        let model = drawn.and_then(|drawn| drawn.model).or(model);
        let target = ClassMedia::read(world, player, class);
        Some(Self { target, upgrade, old_model, model, scale: drawn.map(|drawn| drawn.scale) })
    }
}

/// A kind-3 research event can select the source class from the supplied
/// unit instead of the event row. Membership must use that same source.
pub struct ConversionSource {
    pub technology: i32,
    pub unit: Option<UnitHandle>,
    pub set: u32,
}

impl crate::units::player::PlayerQuery for ConversionSource {
    type Output = Option<(u32, bool)>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.technology).read(world, player)?;
        if world.tech().node_data(node).expect("live node data").fields.mKind != 3 {
            return None;
        }
        let from = EventUnit::read(world, self.unit).view.unit_type as u32;
        Some((from, crate::app::unit_sets::contains_in(world, self.set as usize, from)))
    }
}

/// A unit class in one player's upgrade table.
#[derive(Clone, Copy)]
pub struct ClassTarget {
    pub player: PlayerHandle,
    pub unit_type: u32,
}

/// Resolves the replacement class only after the player walk found candidates.
/// The queue still moves when the destination class is absent in an older save.
pub(super) fn prepare_conversion(
    world: &mut crate::World,
    (player, from): (Option<PlayerHandle>, u32),
    to: u32,
    mode: effects::EeTechConversion,
) -> Option<UnitClassHandle> {
    let class = world.unit_classes().at(to as usize);
    let target = class.map(|class| (class.as_handle(), world.technology_of(world.player_by_handle(player), class)));
    if mode.delay_new_class {
        if let Some((_, tech)) = target {
            let tree = world.player_by_handle(player).and_then(|p| p.objects.mTechnologies);
            if let Some(node) = tree.and_then(|tree| world.tech().tree_get(tree, tech)) {
                let delay = &mut world.tech_mut().fields_mut(node).mResearchDelay;
                *delay = delay.wrapping_add(1);
            }
        }
    }
    if mode.move_queued {
        if let Some(player) = world.player_by_handle_mut(player) {
            player.fields.mQueued.move_improvements(from, to);
        }
    }
    target.map(|t| t.0)
}

pub(super) fn change_max_hp(
    upgrade: Option<&mut EeUnitsUnitClassUpgradeFields>,
    base: i32,
    factor: f32,
    values: &EeTechEffectValues,
) -> (u32, i32) {
    let old = upgrade.as_ref().map_or(0, |f| f.mMaxHitPoints as u32);
    let new = effects::max_hit_points(base, factor, old, values) as i32;
    if let Some(fields) = upgrade {
        fields.mMaxHitPoints = new;
    }
    (old, new)
}

/// Conversion snapshots the candidate handles, never their state. Keep the
/// pending writes here so each callback completes before sampling the next unit.
pub struct ConversionWalk {
    /// The player and the class converted from, the class converted to, and how.
    pub(super) start: Option<((Option<PlayerHandle>, u32), u32, effects::EeTechConversion)>,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) restore: Option<UnitHandle>,
    pub(super) units: std::vec::IntoIter<UnitHandle>,
}

impl ConversionWalk {
    fn next<H: EvHost + ?Sized>(&mut self, h: &mut H, sim_world: &mut crate::World) -> Option<(UnitHandle, EventUnit)> {
        if self.start.is_none() && self.restore.is_none() {
            return self.units.next().map(|unit| (unit, h.read_targets(|targets| targets.state(unit), sim_world)));
        }
        h.edit_event(|edit| edit.0.advance_conversion(self), sim_world)
    }
}

/// A read-only borrow of the roster, including its class and upgrade links.
/// The cursor keeps handles and indices across calls, never borrowed records.
pub trait EventRoster {
    fn attribute_classes(&self, player: PlayerHandle, e: &EeScenarioEvEffect) -> Vec<Option<UnitClassHandle>>;
    fn event_context(&self, player: Option<PlayerHandle>, index: i32) -> EventContext;
    fn conversion_owner(
        &self,
        index: i32,
        attached: Option<PlayerHandle>,
        published: Option<Option<PlayerHandle>>,
    ) -> Option<Option<PlayerHandle>>;
    fn button_asset(&self, index: u32) -> Option<NonZeroUsize>;
    fn tree_node(&self, player: PlayerHandle, technology: i32) -> Option<TechNodeId>;
    /// The button that a trait of the player's civilization gives a technology, at an event of technology `id`.
    fn trait_button(&self, _player: PlayerHandle, _node: TechNodeId, _id: i32) -> Option<i32> {
        None
    }
    /// The unit type that the player has in the place of this one.
    fn replacement(&self, _player: Option<PlayerHandle>, _unit_type: i32) -> Option<i32> {
        None
    }
    fn research_target(&self, player: PlayerHandle, technology: i32) -> Option<TreeTarget<TechNodeId>>;
    fn active_target(&self, player: PlayerHandle, technology: i32) -> Option<TreeTarget<i32>>;
    fn media_target(&self, player: PlayerHandle, effect: &EeScenarioEvEffect, id: i32) -> Option<EventMedia>;
    fn event_slot(&self, event: i32, index: usize) -> (usize, Option<EventStep>);
    fn unit_number(&self, unit: UnitHandle) -> u32;
    fn unit_state(&self, unit: UnitHandle) -> EventUnit;
    fn first_unit(&self, player: PlayerHandle) -> Option<UnitHandle>;
    fn unit_handles(&self, player: PlayerHandle) -> Vec<UnitHandle>;
    fn pending(&self, player: PlayerHandle, index: usize) -> Option<UnitHandle>;
    fn model_progress(
        &self,
        unit: UnitHandle,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress>;
    fn group_starts_with(&self, target: GroupClass, index: usize) -> bool;
}

#[derive(Clone, Copy)]
pub struct GroupClass {
    pub player: PlayerHandle,
    pub class: UnitClassHandle,
}

impl EventRoster for crate::World {
    fn button_asset(&self, index: u32) -> Option<NonZeroUsize> {
        if self.native_restore {
            return None;
        }
        NonZeroUsize::new(self.data.button_handle(index as usize))
    }
    fn attribute_classes(&self, player: PlayerHandle, e: &EeScenarioEvEffect) -> Vec<Option<UnitClassHandle>> {
        // An absent explicit class still has a null entry unless a set replaces it.
        let class =
            (e.mUnitClass != -1).then(|| self.unit_classes().at(e.mUnitClass as u32 as usize).map(|c| c.as_handle()));
        let mut classes: Vec<_> = if class.flatten().is_none() && e.mUnitSet != -1 {
            self.unit_classes()
                .iter()
                .filter(|(_, c)| {
                    crate::app::unit_sets::contains_in(self, e.mUnitSet as u32 as usize, c.fields.mUnitType)
                })
                .map(|(_, c)| Some(c.as_handle()))
                .collect()
        } else {
            class.into_iter().collect()
        };
        // What improves a unit improves the one that the player has in its place.
        for replaced in self.replaced_units(player) {
            let at = |unit_type: i32| self.unit_classes().at(unit_type as u32 as usize).map(|c| c.as_handle());
            let (old, new) = (at(replaced.old), at(replaced.new));
            if old.is_some() && new.is_some() && classes.contains(&old) && !classes.contains(&new) {
                classes.push(new);
            }
        }
        classes
    }
    fn conversion_owner(
        &self,
        index: i32,
        attached: Option<PlayerHandle>,
        published: Option<Option<PlayerHandle>>,
    ) -> Option<Option<PlayerHandle>> {
        // Even an empty slot in a retained publication is authoritative.
        // Only a standalone match may use the tree's original attachment.
        if published.is_some() || !self.standalone_match() {
            return Some(published.flatten());
        }
        let slot = crate::ids::PlayerId::from_index(usize::try_from(index).ok()?)?;
        (Some(self.player(slot)?.handle()) == attached).then_some(attached)
    }
    fn event_context(&self, player: Option<PlayerHandle>, index: i32) -> EventContext {
        let view = crate::world::WorldView::header_of(self);
        let player = player.or_else(|| view.and_then(|w| w.player_key(index as usize)));
        EventContext { player, loading: view.map_or(self.native_restore, |w| w.loading_saved_game()) }
    }
    fn tree_node(&self, player: PlayerHandle, technology: i32) -> Option<TechNodeId> {
        PlayerTechnology(technology).read(self, Some(player))
    }
    fn trait_button(&self, player: PlayerHandle, node: TechNodeId, id: i32) -> Option<i32> {
        if self.data.civilizations.traits.is_empty() {
            return None;
        }
        let unit_type = self.tech().node_data(node)?.fields.mUnitClass;
        self.shown_button(self.player_by_handle(player)?, unit_type, self.tech().epoch_of(id))
    }
    fn replacement(&self, player: Option<PlayerHandle>, unit_type: i32) -> Option<i32> {
        self.replaced_units(player).iter().find(|r| r.old == unit_type).map(|r| r.new)
    }
    fn research_target(&self, player: PlayerHandle, technology: i32) -> Option<TreeTarget<TechNodeId>> {
        let target = self.tree_node(player, technology)?;
        Some(TreeTarget { tree: BoundTree::of_node(self, target)?, technology: target })
    }
    fn active_target(&self, player: PlayerHandle, technology: i32) -> Option<TreeTarget<i32>> {
        Some(TreeTarget { tree: ActiveTree.read(self, Some(player))?, technology })
    }
    fn media_target(&self, player: PlayerHandle, effect: &EeScenarioEvEffect, id: i32) -> Option<EventMedia> {
        // Model choices determine attack frames and animation durations during
        // native continuation. Sound and button lookups have separate guards.
        MediaTarget { effect, id }.read(self, Some(player))
    }
    fn event_slot(&self, event: i32, index: usize) -> (usize, Option<EventStep>) {
        self.tech().events.event_step(event, Some(index), None)
    }
    fn unit_number(&self, unit: UnitHandle) -> u32 {
        self.units().get_by_handle(unit).map_or(0, |u| u.rts.mUnitID)
    }
    fn unit_state(&self, unit: UnitHandle) -> EventUnit {
        EventUnit::read(self, unit)
    }
    fn first_unit(&self, player: PlayerHandle) -> Option<UnitHandle> {
        self.player_by_handle(player)
            .and_then(|p| crate::world::PlayerView::from_player(p).first_unit_in(self))
            .map(|u| u.key())
    }
    fn unit_handles(&self, player: PlayerHandle) -> Vec<UnitHandle> {
        let Some(p) = self.player_by_handle(player) else { return Vec::new() };
        crate::world::PlayerView::from_player(p).units_in(self).map(|u| u.key()).collect()
    }
    fn pending(&self, player: PlayerHandle, index: usize) -> Option<UnitHandle> {
        let p = crate::world::PlayerView::from_player(self.player_by_handle(player)?);
        (index < p.pending_units_len()).then(|| p.pending_unit_handle(index)).and_then(UnitHandle::from_u64)
    }
    fn model_progress(
        &self,
        unit: UnitHandle,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        let progress = AnimationProgress::read(self, Some(unit), Some(class))?;
        (self.upgrade(upgrade.raw_u64())?.fields.mMediaCount as u32 > 0).then_some(progress)
    }
    fn group_starts_with(&self, target: GroupClass, index: usize) -> bool {
        self.player_by_handle(target.player)
            .and_then(|p| p.objects.mGroups.get(index))
            .and_then(|handle| self.groups().get((*handle)?))
            .and_then(|group| group.units.first())
            .is_some_and(|&first| {
                crate::world::UnitView::from_world_handle(self, first)
                    .and_then(|u| u.class_in(self))
                    .is_some_and(|class| class.handle() == target.class)
            })
    }
}

struct TargetUnit {
    handle: UnitHandle,
    state: EventUnit,
}

/// Models and rescaling follow live links after each mutation. Pending units
/// use live positions. Sight and area effects fix only the order up front.
enum RosterWalk {
    Linked { player: PlayerHandle, previous: Option<UnitHandle> },
    Pending { player: PlayerHandle, index: usize },
    Snapshot { player: Option<PlayerHandle>, handles: Option<std::vec::IntoIter<UnitHandle>> },
}

impl RosterWalk {
    fn next(&mut self, records: &impl EventRoster) -> Option<TargetUnit> {
        let handle = match self {
            Self::Linked { player, previous } => {
                let unit = match *previous {
                    None => records.first_unit(*player),
                    Some(handle) => records.unit_state(handle).next,
                }?;
                *previous = Some(unit);
                unit
            }
            Self::Pending { player, index } => {
                let unit = records.pending(*player, *index)?;
                *index += 1;
                unit
            }
            Self::Snapshot { player, handles } => handles
                .get_or_insert_with(|| player.map_or_else(Vec::new, |p| records.unit_handles(p)).into_iter())
                .next()?,
        };
        Some(TargetUnit { handle, state: records.unit_state(handle) })
    }

    /// Skip entries without observable work in this borrow. A captured
    /// walk must stop even on a miss to preserve every EVUN record.
    fn next_work<T>(
        &mut self,
        records: &impl EventRoster,
        mut select: impl FnMut(&TargetUnit) -> Option<T>,
    ) -> Option<(TargetUnit, T)> {
        while let Some(unit) = self.next(records) {
            if let Some(work) = select(&unit) {
                return Some((unit, work));
            }
        }
        None
    }

    /// A graphic callback can change the current unit's next link, the
    /// class of another unit, or the upgrade's media count.
    fn next_model(
        &mut self,
        records: &impl EventRoster,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        self.next_work(records, |unit| records.model_progress(unit.state.complex?, class, upgrade))
            .map(|(_, progress)| progress)
    }
}

#[derive(Clone, Copy)]
struct Rescale {
    flight: bool,
    unit_type: i32,
    old: u32,
    new: i32,
}

/// The read side of an event can inspect its current targets without
/// receiving an owner or mutable access to the roster. Only the cursor
/// and owned values survive a media, capture or gameplay callback.
pub struct EventTargets<'a, R>(&'a R);

impl<'a, R: EventRoster> EventTargets<'a, R> {
    pub(super) fn new(records: &'a R) -> Self {
        Self(records)
    }

    fn state(self, unit: UnitHandle) -> EventUnit {
        self.0.unit_state(unit)
    }

    fn next_group(self, groups: &mut std::ops::Range<usize>, target: GroupClass) -> Option<usize> {
        groups.find(|&i| self.0.group_starts_with(target, i))
    }

    fn next_model(
        self,
        walk: &mut RosterWalk,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        walk.next_model(self.0, class, upgrade)
    }

    fn next_rescale(
        self,
        roster: &mut RosterWalk,
        walk: EeTechUnitWalk,
        change: Rescale,
        record_steps: bool,
        capture: bool,
    ) -> Option<(TargetUnit, effects::EeTechUnitStep)> {
        roster.next_work(self.0, |unit| {
            let step = effects::unit_step(walk, &unit.state.view, change.unit_type, change.old, change.new);
            (record_steps || step.applies || (capture && step.rescaled)).then_some(step)
        })
    }

    fn next_refresh(
        self,
        walk: &mut RosterWalk,
        refresh: Refresh,
        unit_type: i32,
        record_steps: bool,
    ) -> Option<(TargetUnit, bool)> {
        walk.next_work(self.0, |unit| {
            let applies = match refresh {
                Refresh::Sight(_) => effects::sight_applies(&unit.state.view, unit_type),
                Refresh::Area => effects::area_effect_applies(&unit.state.view, unit_type),
            };
            (applies || record_steps).then_some(applies)
        })
    }
}

/// Effects read live records, post UI updates and mutate game objects through this host.
pub trait EventEffects {
    fn loading(&mut self, world: &crate::World) -> bool;
    fn published_player(&self, index: i32, world: &crate::World) -> Option<Option<PlayerHandle>>;
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerHandle>;
    fn research(&mut self, target: TreeTarget<TechNodeId>, sim_world: &mut crate::World) -> i32;
    fn make_area_effects(&mut self, complex: UnitHandle, sim_world: &mut crate::World);
    fn sight(&mut self, unit: UnitHandle, on: bool, sim_world: &mut crate::World);
    fn set_flight(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World);
    fn set_hit_points(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World);
    fn class_media(&mut self, upgrade: StatsHandle, slot: MediaSlot, value: NonZeroUsize, sim_world: &mut crate::World);
    fn refresh_group(&mut self, group: usize, sim_world: &mut crate::World);
    fn background(&mut self, sim_world: &mut crate::World);
    fn swap_graphic(
        &mut self,
        progress: AnimationProgress,
        old: u64,
        model: NonZeroUsize,
        sim_world: &mut crate::World,
    );
    fn obsolete(&mut self, target: TreeTarget<i32>, sim_world: &mut crate::World);
    fn prerequisite(&mut self, target: TreeTarget<i32>, id: i32, sim_world: &mut crate::World);
    fn replace_queued(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
        technology: i32,
        sim_world: &mut crate::World,
    );
    fn replace_unit(
        &mut self,
        request: crate::units::uu_body::Replacement,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
}

/// EVUN headers distinguish before/after sight walks, rescaling,
/// area-effect updates, and conversions with their flags.
pub enum WalkRecord {
    Sight { effect: i32, unit_type: i32, enabled: bool },
    Rescale { effect: i32, unit_type: i32, flight: bool, pending: bool, old: u32, new: i32 },
    Area { effect: i32, unit_type: i32 },
    Conversion { effect: i32, from: u32, flags: i32, to: u32 },
}
impl WalkRecord {
    fn fields(self) -> [i32; 5] {
        match self {
            Self::Sight { effect, unit_type, enabled } => [i32::from(enabled), effect, unit_type, 0, 0],
            Self::Rescale { effect, unit_type, flight, pending, old, new } => {
                [2 + i32::from(flight) * 2 + i32::from(pending), effect, unit_type, old as i32, new]
            }
            Self::Area { effect, unit_type } => [6, effect, unit_type, 0, 0],
            Self::Conversion { effect, from, flags, to } => [7, effect, from as i32, flags, to as i32],
        }
    }
}

/// One event slot, detached before dispatch so a callback can change later slots.
#[derive(Clone, Copy)]
pub struct EventStep {
    pub key: u32,
    pub effect: Option<EeScenarioEvEffect>,
    pub enabled: bool,
}

/// Retain the tree generation selected with the event slot. A walk can
/// trigger another event, so no world references cross into the walk.
pub struct TreeTarget<T> {
    pub(super) tree: BoundTree,
    pub(super) technology: T,
}

pub struct EventContext {
    pub player: Option<PlayerHandle>,
    pub loading: bool,
}

enum AttributeTargets {
    Player(PlayerHandle, EeTechAttributeOp),
    Classes(Vec<Option<UnitClassHandle>>),
}

enum EventAction {
    Return(i32),
    Attribute(AttributeTargets),
    Prerequisite(TreeTarget<i32>),
    Obsolete(TreeTarget<i32>),
    UnitModel(PlayerHandle, EventMedia),
    RefreshBackground,
    Research(TreeTarget<TechNodeId>),
    Button { change: EventButton, asset: NonZeroUsize, step: ButtonStep },
    UnitSound(EventMedia, NonZeroUsize),
    Convert,
}

struct PreparedStep {
    step: EventStep,
    context: EventContext,
    action: EventAction,
}

impl EventStep {
    fn prepare(self, records: &mut (impl EventRoster + EventEdits), context: EventContext, id: i32) -> PreparedStep {
        use EeTechEffectHandler as Handler;
        use EventAction as Action;
        let e = self.effect.unwrap_or_default();
        let player = context.player;
        let handler =
            effects::effect_handler(self.effect.is_some(), e.mKind, context.loading, e.mRunOnLoad, self.enabled);
        let action = match handler {
            Handler::Refused => Action::Return(9),
            Handler::UnknownKind => Action::Return(3),
            Handler::Nothing | Handler::Kind7 => Action::Return(0),
            Handler::Attribute => Action::Attribute(match player {
                None => AttributeTargets::Classes(Vec::new()),
                Some(player) => match effects::attribute(e.mAttribute).op {
                    op @ (EeTechAttributeOp::PopulationBonus
                    | EeTechAttributeOp::TributeFee
                    | EeTechAttributeOp::PlayerFlag) => AttributeTargets::Player(player, op),
                    _ => AttributeTargets::Classes(records.attribute_classes(player, &e)),
                },
            }),
            Handler::Prerequisite => player.map_or(Action::Return(9), |player| {
                records.active_target(player, e.mTechnology).map_or(Action::Return(0), Action::Prerequisite)
            }),
            Handler::Obsolete => player.map_or(Action::Return(9), |player| {
                records.active_target(player, e.mTechnology).map_or(Action::Return(0), Action::Obsolete)
            }),
            Handler::Research => player.map_or(Action::Return(9), |player| {
                records.research_target(player, e.mTechnology).map_or(Action::Return(0), Action::Research)
            }),
            Handler::TechTreeMedia => match player {
                None => Action::Return(0),
                Some(player) => {
                    records.set_tree_media(player, e.mMediaIndex);
                    Action::RefreshBackground
                }
            },
            Handler::Button => {
                let node = player.and_then(|p| Some((p, records.tree_node(p, e.mTechnology)?)));
                let index =
                    node.and_then(|(player, node)| records.trait_button(player, node, id)).unwrap_or(e.mButton) as u32;
                match (node, records.button_asset(index)) {
                    (Some((player, node)), Some(asset)) => {
                        let mut change = EventButton { node, player, index, classes: ClassButtons::default() };
                        let step = records.advance_button(&mut change);
                        Action::Button { change, asset, step }
                    }
                    _ => Action::Return(9),
                }
            }
            Handler::Sound => {
                // Commit the command with this slot. The output sink runs
                // after the borrow and before resolving the next effect.
                if let Some(sound) = records.sound_handle(e.mSoundID) {
                    records.queue_sound(sound);
                    Action::Return(0)
                } else {
                    Action::Return(9)
                }
            }
            Handler::UnitModel => player
                .and_then(|player| Some((player, records.media_target(player, &e, id)?)))
                .map_or(Action::Return(9), |(player, media)| Action::UnitModel(player, media)),
            Handler::UnitSound => player
                .and_then(|player| records.media_target(player, &e, id))
                .and_then(|media| records.sound_handle(e.mSoundID).map(|sound| Action::UnitSound(media, sound)))
                .unwrap_or(Action::Return(9)),
            Handler::ConvertUnits => Action::Convert,
        };
        PreparedStep { step: self, context, action }
    }
}

#[derive(Clone, Copy)]
struct EventKey {
    event: i32,
    id: i32,
}

struct ConversionPlan {
    player: Option<PlayerHandle>,
    from: u32,
    in_set: bool,
    conversion: effects::EeTechConversion,
    queued: Option<(Option<UnitClassHandle>, i32)>,
}

/// One event operation on borrowed tables. Only owned results and capture
/// bytes leave the operation. Later slots must resolve their targets again.
pub struct EventMutation<'a, R>(&'a mut R);

impl<'a, R: EventRoster + EventEdits> EventMutation<'a, R> {
    pub(super) fn new(records: &'a mut R) -> Self {
        Self(records)
    }

    fn slot(self, actor: &mut EventActor, key: EventKey, index: usize) -> (usize, Option<PreparedStep>) {
        actor.begin_slot(self.0, key, index)
    }

    fn conversion(
        self,
        e: &EeScenarioEvEffect,
        actor: &EventActor,
        published: Option<Option<PlayerHandle>>,
        id: i32,
    ) -> Option<ConversionPlan> {
        let records = self.0;
        let p = records.conversion_owner(actor.player_index, actor.player, published)?;
        let unit = actor.unit;
        let to = e.mNewUnitClass as u32;

        let source = p.filter(|_| unit.is_some()).and_then(|p| {
            records.conversion_source(p, ConversionSource { technology: id, unit, set: e.mUnitSet as u32 })
        });
        let (from, in_set) = source.unwrap_or((e.mUnitClass as u32, false));
        let conversion = effects::conversion(unit.is_some(), in_set, true, id);
        // Without a player there are no levels to copy, but the units still convert.
        let queued = (!conversion.single)
            .then(|| p.map_or((None, 0), |player| records.convert_levels(ClassTarget { player, unit_type: from }, to)));

        Some(ConversionPlan { player: p, from, in_set, conversion, queued })
    }

    fn sight(self, upgrade: Option<StatsHandle>, base: f32, values: &EeTechEffectValues) {
        if let Some(u) = self.0.fields(upgrade) {
            u.mLineOfSight = effects::apply_f32(base, u.mLineOfSight, values);
        }
    }

    /// `EETechCapturePlayer`.
    fn capture_player(self, r: &mut Record, p: PlayerHandle) {
        let records = self.0;
        let id = records.player_number(p);
        Self::player_block(r, id, records.player_fields(p).as_deref());
    }

    /// Writes only to this local record. The host receives it after all borrows end.
    fn player_block(r: &mut Record, id: u32, fields: Option<&EeUnitsPlayerFields>) {
        r.i32(id as i32);
        r.i32(fields.map_or(0, |f| f.mPopulationLimitBonus));
        r.f32(fields.map_or(0., |f| f.mTributeFee));
        r.u32(fields.map_or(0, |f| f.mBB44 as u32));
    }

    /// The player-only attributes run no callbacks, so both EVAT snapshots
    /// describe exactly one edit to a single player record.
    fn player_attribute(
        self,
        player: PlayerHandle,
        op: EeTechAttributeOp,
        values: &EeTechEffectValues,
        mut capture: Option<&mut Record>,
    ) {
        let records = self.0;
        let id = if capture.is_some() { records.player_number(player) } else { 0 };
        let mut fields = records.player_fields(player);
        if let Some(call) = capture.as_deref_mut() {
            Self::player_block(call, id, fields.as_deref());
        }
        if let Some(pf) = fields.as_deref_mut() {
            match op {
                EeTechAttributeOp::PopulationBonus => {
                    pf.mPopulationLimitBonus = effects::population_bonus(pf.mPopulationLimitBonus, values);
                }
                EeTechAttributeOp::TributeFee => pf.mTributeFee = values.factor,
                EeTechAttributeOp::PlayerFlag => pf.mBB44 = true,
                _ => unreachable!("player attribute"),
            }
        }
        if let Some(call) = capture {
            call.u32(0);
            call.i32(0);
            Self::player_block(call, id, fields.as_deref());
        }
    }
}

/// Playback and capture share the same effect ordering.
pub trait EvHost: EventEffects {
    type Records: EventEdits + EventRoster;
    fn read_targets<R>(
        &mut self,
        read: impl FnOnce(EventTargets<'_, Self::Records>) -> R,
        sim_world: &crate::World,
    ) -> R;
    fn edit_event<R>(
        &mut self,
        edit: impl FnOnce(EventMutation<'_, Self::Records>) -> R,
        sim_world: &mut crate::World,
    ) -> R;
    /// `EESimCaptureRecord::Active()`.
    fn capturing(&mut self) -> bool;
    fn record(&self, tag: u32) -> Record;
    /// A record committed.
    fn commit(&mut self, record: &Record);
    /// EVUN: one unit of a walk (`UnitSteps::push`: dropped when not capturing).
    fn unit_step(&mut self, unit: EventUnit, applies: bool, value: i32);
    /// EVUN: the walk's record (`UnitSteps::commit`).
    fn unit_walk(&mut self, record: WalkRecord);
    /// EVHP (`ee_tech_capture_rescale`).
    fn rescale(&mut self, what: i32, unit: u32, value: i32, old: u32, new: i32, amount: f32);
    /// `ee_units_uu_player_units_of_type(unit_type, index)` into an empty list.
    fn units_of_type(&mut self, unit_type: i32, index: i32, sim_world: &crate::World) -> Vec<UnitHandle>;
}

/// Scenario edits share one borrow of the upgrade, player, class and
/// unit-set tables. Effects that invoke gameplay code finish this borrow first.
pub trait EventEdits {
    fn sound_handle(&self, index: i32) -> Option<NonZeroUsize>;
    fn queue_sound(&mut self, sound: NonZeroUsize);
    fn advance_button(&mut self, change: &mut EventButton) -> ButtonStep;
    fn set_tree_media(&mut self, player: PlayerHandle, media: i32);
    fn conversion_source(&self, player: PlayerHandle, source: ConversionSource) -> Option<(u32, bool)>;
    fn player_number(&self, player: PlayerHandle) -> u32;
    fn class_data(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
    ) -> (EeUnitsUnitClassFields, Option<StatsHandle>);
    fn change_max_hp(&mut self, upgrade: Option<StatsHandle>, base: i32, values: &EeTechEffectValues) -> (u32, i32);
    fn player_fields(&mut self, player: PlayerHandle) -> Option<&mut EeUnitsPlayerFields>;
    fn convert_levels(&mut self, source: ClassTarget, to: u32) -> (Option<UnitClassHandle>, i32);
    fn advance_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(UnitHandle, EventUnit)>;
    fn fields(&mut self, upgrade: Option<StatsHandle>) -> Option<&mut EeUnitsUnitClassUpgradeFields>;
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<StatsHandle>;
    fn unit_types_in_set(&mut self, set: u32) -> Vec<u32>;
    fn set_name(&mut self, upgrade: Option<StatsHandle>, resource: f32);
    fn set_range(&mut self, upgrade: Option<StatsHandle>, value: f32);
    fn set_velocity(&mut self, upgrade: Option<StatsHandle>, value: f32);
    /// The size a player's units of a class are drawn at.
    fn set_scale(&mut self, _player: PlayerHandle, _upgrade: StatsHandle, _class: UnitClassHandle, _scale: f32) {}
}

impl ClassTarget {
    pub(super) fn upgrade_in(self, world: &crate::World) -> Option<StatsHandle> {
        let index = self.unit_type as usize;
        if index >= world.unit_classes().len() {
            return None;
        }
        StatsHandle::from_u64(*world.player_by_handle(self.player)?.objects.upgrades.get(index)?)
    }
}

impl EventEdits for crate::World {
    fn sound_handle(&self, index: i32) -> Option<NonZeroUsize> {
        if self.native_restore {
            return None;
        }
        NonZeroUsize::new(self.shared.sounds.handle(index as u32))
    }
    fn queue_sound(&mut self, sound: NonZeroUsize) {
        self.scenario_sound(sound);
    }
    fn advance_button(&mut self, change: &mut EventButton) -> ButtonStep {
        if let Some(swap) = change.classes.next(self, change.node, Some(change.index)) {
            return ButtonStep::Swap(swap);
        }
        let new = self.data.button_handle(change.index as usize);
        self.tech_mut().fields_mut(change.node).mButton = crate::world::unit_class_fields::ButtonHandle::from_raw(new);
        let id = self.tech().node_data(change.node).expect("live node data").fields.mUnitClass as u32;
        let target =
            self.unit_classes().at(id as usize).map(|class| ClassMedia::read(self, change.player, class.into()));
        ButtonStep::Complete(target)
    }
    fn set_tree_media(&mut self, player: PlayerHandle, media: i32) {
        let tree = self
            .player_id_of_addr(player)
            .and_then(|slot| self.player(slot))
            .and_then(|p| p.objects.mTechnologies)
            .expect("live tech tree");
        self.tech_mut().tree_fields_mut(tree).mMediaID = media;
    }
    fn conversion_source(&self, player: PlayerHandle, source: ConversionSource) -> Option<(u32, bool)> {
        source.read(self, Some(player))
    }
    fn player_number(&self, player: PlayerHandle) -> u32 {
        self.player_by_handle(player).map_or(0, |p| p.raw_id())
    }
    fn class_data(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
    ) -> (EeUnitsUnitClassFields, Option<StatsHandle>) {
        let fields = self.unit_classes().by_handle(class).map(|c| c.fields).unwrap_or_default();
        let slot =
            self.player_by_handle(player).and_then(|p| p.objects.upgrades.get(fields.mUnitType as usize)).copied();
        (fields, slot.and_then(StatsHandle::from_u64))
    }
    fn change_max_hp(&mut self, upgrade: Option<StatsHandle>, base: i32, values: &EeTechEffectValues) -> (u32, i32) {
        let handle = StatsHandle::opt_u64(upgrade);
        let unit_type = self
            .upgrade(handle)
            .and_then(|u| u.class_id())
            .and_then(|id| self.class(id))
            .map_or(0, |c| c.fields.mUnitType);
        let factor = crate::units::player_civ::variant_factor(self, unit_type);
        change_max_hp(self.upgrade_mut(handle).map(|u| &mut u.fields), base, factor, values)
    }

    fn player_fields(&mut self, player: PlayerHandle) -> Option<&mut EeUnitsPlayerFields> {
        let id = self.player_id_of_addr(player)?;
        Some(&mut self.player_mut(id)?.fields)
    }

    /// Snapshot the source levels before touching the destination. Both slots may
    /// reference the same upgrade, and either class may be missing from an old save.
    /// The caller replaces queued technology only after releasing the world borrow.
    fn convert_levels(&mut self, source: ClassTarget, to: u32) -> (Option<UnitClassHandle>, i32) {
        let Some(player) = self.player_by_handle(source.player) else { return (None, 0) };
        let slot = |i: u32| player.objects.upgrades.get(i as usize).copied().unwrap_or_default();
        let target = slot(to);
        let origin = slot(source.unit_type);
        if let Some(levels) = self.upgrade(origin).map(|upgrade| upgrade.levels) {
            if let Some((upgrade, classes, data)) = self.upgrade_with_data_mut(target) {
                let (own, projectile) = upgrade.linked_classes(classes);
                let mut record =
                    crate::units::improvement::Record { upgrade, data, classes: (own, projectile), file: () };
                crate::units::improvement::copy_levels_to(&mut record, &levels);
            }
        }
        let class = |handle| self.upgrade(handle)?.class_id().and_then(|id| self.class(id));
        let player = self.player_by_handle(source.player);
        let technology = class(target).map_or(0, |class| self.technology_of(player, class));
        (class(origin).map(crate::world::UnitClass::as_handle), technology)
    }

    fn advance_conversion(&mut self, walk: &mut ConversionWalk) -> Option<(UnitHandle, EventUnit)> {
        if let Some((source, to, mode)) = walk.start.take() {
            walk.class = prepare_conversion(self, source, to, mode);
        }
        // Restore the last replacement even if there is no next unit.
        if let Some(unit) = walk.restore.take() {
            crate::units::uc_body::UnitEdit::RestoreBehavior.apply_in(self, unit.raw_u64());
        }
        walk.units.next().map(|u| (u, EventUnit::read(self, u)))
    }

    fn fields(&mut self, upgrade: Option<StatsHandle>) -> Option<&mut EeUnitsUnitClassUpgradeFields> {
        Some(&mut self.upgrade_mut(upgrade?.raw_u64())?.fields)
    }
    fn class_upgrade(&mut self, target: ClassTarget) -> Option<StatsHandle> {
        let handle = target.upgrade_in(self)?;
        self.upgrade(handle.raw_u64())?;
        Some(handle)
    }
    fn unit_types_in_set(&mut self, set: u32) -> Vec<u32> {
        crate::app::unit_sets::unit_types_in(self, set as usize)
    }
    fn set_name(&mut self, upgrade: Option<StatsHandle>, resource: f32) {
        let id = ee_base::random::float_to_long(resource) as u16;
        // The immutable string table is local. A missing resource reuses
        // the last successful lookup, including one for a missing upgrade.
        if let Some(text) = ee_base::util::strings::resource_string_for_get(id) {
            self.scenario_ev_text = text;
        }
        let name = self.scenario_ev_text.clone();
        if let Some(upgrade) = self.upgrade_mut(StatsHandle::opt_u64(upgrade)) {
            upgrade.name_mut().assign_bytes(&name);
        }
    }
    fn set_range(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        let Some((u, classes)) = self.upgrade_and_class_table_mut(StatsHandle::opt_u64(upgrade)) else { return };
        let Some(own) = u.class_id().and_then(|id| classes.get(id)) else { return };
        let projectile = own.links.mProjectileClass.and_then(|id| classes.get(id));
        crate::units::improve::ee_units_upgrade_set_range(
            &mut u.fields,
            &own.fields,
            projectile.map(|p| &p.fields),
            value,
        );
    }
    fn set_velocity(&mut self, upgrade: Option<StatsHandle>, value: f32) {
        let Some((u, classes)) = self.upgrade_and_class_table_mut(StatsHandle::opt_u64(upgrade)) else { return };
        let Some(own) = u.class_id().and_then(|id| classes.get(id)) else { return };
        crate::units::stats::ee_units_upgrade_set_max_velocity(&mut u.fields, &own.fields, value);
    }
    fn set_scale(&mut self, player: PlayerHandle, upgrade: StatsHandle, class: UnitClassHandle, scale: f32) {
        if let Some(u) = self.upgrade_mut(upgrade.raw_u64()) {
            u.fields.mScale = scale;
        }
        for unit in self.unit_handles(player) {
            let state = EventUnit::read(self, unit);
            if state.class != Some(class) {
                continue;
            }
            // (as `UnitStep::grow` draws a unit that is not full grown)
            let complex = self.units().id_of_handle(state.complex);
            if let Some(u) = complex.and_then(|id| self.units_mut().get_mut(id)) {
                let growth = u.complex.mGrowth;
                u.physical_model.scale = if growth < 1. { scale * growth } else { scale };
            }
        }
    }
}

fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

struct Ev<'a, H: EvHost + ?Sized> {
    h: &'a mut H,
}

impl<'a, H: EvHost + ?Sized> Ev<'a, H> {
    /// EVUN observes the same unit state as the walk until a callback can mutate it.
    fn step(&mut self, state: EventUnit, applies: bool, value: i32) {
        if self.h.capturing() {
            self.h.unit_step(state, applies, value);
        }
    }

    /// `EEEvent::Trigger`.
    fn trigger(
        &mut self,
        key: EventKey,
        mut actor: EventActor,
        first: (usize, Option<PreparedStep>),
        sim_world: &mut crate::World,
    ) -> i32 {
        let mut result = 0;
        // Fix the loop bound once but resolve subsequent slots after each callback.
        let (count, mut step) = first;
        for i in 0..count {
            if i != 0 {
                step = self.h.edit_event(|edit| edit.slot(&mut actor, key, i), sim_world).1;
            }
            if let Some(slot) = step.take() {
                result = self.run_effect(slot, key.id, &actor, sim_world);
            }
        }
        result
    }

    /// `EEEvent::RunEffect`: the EVRN record around the run.
    fn run_effect(&mut self, slot: PreparedStep, id: i32, actor: &EventActor, sim_world: &mut crate::World) -> i32 {
        if !self.h.capturing() {
            return self.run_uncaptured(slot, id, actor, sim_world);
        }
        let mut r = self.h.record(tag(b"EVRN"));
        let EventStep { key, effect: e, enabled } = slot.step;
        r.u32(key);
        r.i32(e.map_or(-1, |e| e.mKind));
        r.i32(e.map_or(-1, |e| e.mAttribute));
        r.i32(actor.player_index);
        r.i32(id);
        r.i32(actor.unit_number);
        r.u32((if slot.context.loading { 1 } else { 0 }) | (if enabled { 2 } else { 0 }));
        let result = self.run_uncaptured(slot, id, actor, sim_world);
        r.i32(result as i32);
        self.h.commit(&r);
        result
    }

    fn run_uncaptured(&mut self, slot: PreparedStep, id: i32, actor: &EventActor, sim_world: &mut crate::World) -> i32 {
        let e = slot.step.effect.unwrap_or_default();
        let k = slot.step.key as i32;
        let p = slot.context.player;
        match slot.action {
            EventAction::Return(result) => result,
            EventAction::Attribute(targets) => self.attribute(k, &e, actor, p, targets, sim_world),
            EventAction::Prerequisite(target) => {
                self.h.prerequisite(target, id, sim_world);
                0
            }
            EventAction::Obsolete(target) => {
                self.h.obsolete(target, sim_world);
                0
            }
            EventAction::UnitModel(player, media) => self.unit_model(player, media, sim_world),
            EventAction::RefreshBackground => {
                self.h.background(sim_world);
                if p == self.h.current_player(sim_world) {
                    self.h.background(sim_world);
                }
                0
            }
            EventAction::Research(target) => self.h.research(target, sim_world),
            EventAction::Button { change, asset, step } => self.button(change, asset, step, sim_world),
            EventAction::UnitSound(media, sound) => self.unit_sound(&e, media, sound, sim_world),
            EventAction::Convert => self.convert_replaced(k, &e, id, actor, sim_world),
        }
    }

    /// `SetEventButton`.
    fn button(
        &mut self,
        mut change: EventButton,
        button: NonZeroUsize,
        mut step: ButtonStep,
        sim_world: &mut crate::World,
    ) -> i32 {
        let p = change.player;
        let target = loop {
            match step {
                ButtonStep::Swap(swap) => swap.apply(),
                ButtonStep::Complete(target) => break target,
            }
            step = self.h.edit_event(|edit| edit.0.advance_button(&mut change), sim_world);
        };
        if let Some(target) = target {
            let class = target.class.handle;
            if let Some(slot) = target.active {
                self.h.class_media(slot, MediaSlot::Button, button, sim_world);
            }
            if !self.h.loading(sim_world) && Some(p) == self.h.current_player(sim_world) {
                let target = GroupClass { player: p, class };
                let mut groups = 0..20;
                while let Some(index) =
                    self.h.read_targets(|targets| targets.next_group(&mut groups, target), sim_world)
                {
                    self.h.refresh_group(index + 1, sim_world);
                }
            }
        }
        0
    }

    /// `SetEventUnitModel`.
    fn unit_model(&mut self, p: PlayerHandle, media: EventMedia, sim_world: &mut crate::World) -> i32 {
        let EventMedia { target, upgrade, old_model: old, model: Some(model), scale } = media else { return 9 };
        let class = target.class.handle;
        if let Some(slot) = target.active {
            self.h.class_media(slot, MediaSlot::Model, model, sim_world);
        }
        let mut walk = RosterWalk::Linked { player: p, previous: None };
        while let Some(progress) =
            self.h.read_targets(|targets| targets.next_model(&mut walk, class, upgrade), sim_world)
        {
            self.h.swap_graphic(progress, old, model, sim_world);
        }
        if let Some(scale) = scale {
            self.h.edit_event(|edit| edit.0.set_scale(p, upgrade, class, scale), sim_world);
        }
        0
    }

    /// `SetEventUnitSound`.
    fn unit_sound(
        &mut self,
        e: &EeScenarioEvEffect,
        media: EventMedia,
        sound: NonZeroUsize,
        sim_world: &mut crate::World,
    ) -> i32 {
        let EventMedia { target, .. } = media;
        let slot = match e.mKind {
            0xf => MediaSlot::AcknowledgeFirst,
            0x10 => MediaSlot::Creation,
            0x11 => MediaSlot::Death,
            0x12 => MediaSlot::SelectionFirst,
            0x14 => MediaSlot::AcknowledgeSecond,
            0x15 => MediaSlot::SelectionSecond,
            _ => return 0,
        };
        if let Some(upgrade) = target.active {
            self.h.class_media(upgrade, slot, sound, sim_world);
        }
        0
    }

    /// The conversion with the units that the player has in the place of others: into them, and from them too.
    fn convert_replaced(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        id: i32,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        let published = self.h.published_player(actor.player_index, sim_world);
        let (to, from) = self.h.edit_event(
            |edit| {
                let player = edit.0.conversion_owner(actor.player_index, actor.player, published).flatten();
                (edit.0.replacement(player, e.mNewUnitClass), edit.0.replacement(player, e.mUnitClass))
            },
            sim_world,
        );
        // (a trait's own conversion names both)
        let to = to.unwrap_or(e.mNewUnitClass);
        let result = self.convert(k, &EeScenarioEvEffect { mNewUnitClass: to, ..*e }, id, actor, sim_world);
        // (an effect of a single unit converts that unit, whatever its class)
        let Some(from) = from.filter(|&from| actor.unit.is_none() && from != to) else { return result };
        let also = EeScenarioEvEffect { mUnitClass: from, mNewUnitClass: to, ..*e };
        if self.convert(k, &also, id, actor, sim_world) == 0 {
            0
        } else {
            result
        }
    }

    /// `ConvertEventUnits`.
    fn convert(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        id: i32,
        actor: &EventActor,
        sim_world: &mut crate::World,
    ) -> i32 {
        let EventActor { player_index: index, unit, .. } = *actor;
        let published = self.h.published_player(index, sim_world);
        let to = e.mNewUnitClass as u32;
        let mut result = 0;
        // Source resolution and level copying form one edit. The queued
        // replacement may re-enter the event engine, so dispatch it afterwards.
        let Some(ConversionPlan { player: p, from, in_set, conversion, queued }) =
            self.h.edit_event(|edit| edit.conversion(e, actor, published, id), sim_world)
        else {
            return 3;
        };
        let units = if let Some((from_class, technology)) = queued {
            if let Some(player) = p {
                self.h.replace_queued(player, from_class, technology, sim_world);
            }
            self.h.units_of_type(from as i32, index, sim_world)
        } else {
            unit.into_iter().collect()
        };
        if !units.is_empty() {
            let mut walk = ConversionWalk {
                start: Some(((p, from), to, conversion)),
                class: None,
                restore: None,
                units: units.into_iter(),
            };
            let mut new = None;
            while let Some((u, state)) = walk.next(self.h, sim_world) {
                let step = effects::conversion_unit(&state.view);
                if step == 0 {
                    self.step(state, false, 0);
                    continue;
                }
                let replace = step == 2;
                self.step(state, replace, new.is_some() as i32);
                if replace {
                    new = self.h.replace_unit(
                        crate::units::uu_body::Replacement {
                            unit: Some(u),
                            player: i64::from(index as u32),
                            class: walk.class,
                        },
                        sim_world,
                    );
                }
                if conversion.set_behavior && new.is_some() {
                    walk.restore = new;
                }
            }
        } else {
            result = 3;
        }
        let flags = (if unit.is_some() { 1 } else { 0 })
            | (if in_set { 2 } else { 0 })
            | (if result == 3 { 4 } else { 0 })
            | (if id == 0x413 || id == 0x138d { 8 } else { 0 });
        self.h.unit_walk(WalkRecord::Conversion { effect: k, from, flags, to });
        result
    }

    /// Follow current links, then pending slots. The EVHP callback precedes
    /// EVUN, which samples fresh state before the actual unit mutation.
    fn rescale_units(
        &mut self,
        player: PlayerHandle,
        change: Rescale,
        capture: bool,
        effect: i32,
        sim_world: &mut crate::World,
    ) {
        let Rescale { flight, unit_type, old, new } = change;
        for pending in [false, true] {
            let mut roster = if pending {
                RosterWalk::Pending { player, index: 0 }
            } else {
                RosterWalk::Linked { player, previous: None }
            };
            let walk = if flight {
                EeTechUnitWalk::FlightTime
            } else if pending {
                EeTechUnitWalk::PendingHitPoints
            } else {
                EeTechUnitWalk::HitPoints
            };
            loop {
                let record_steps = self.h.capturing();
                let next = self.h.read_targets(
                    |targets| targets.next_rescale(&mut roster, walk, change, record_steps, capture),
                    sim_world,
                );
                let Some((TargetUnit { handle, mut state }, step)) = next else { break };
                if !step.rescaled {
                    self.step(state, false, 0);
                    continue;
                }
                if capture {
                    let value = if flight { state.view.flight_time } else { state.view.hit_points };
                    self.h.rescale(i32::from(flight), state.id, value, old, new, step.amount);
                    state = self.h.read_targets(|targets| targets.state(handle), sim_world);
                }
                self.step(state, step.applies, step.value);
                if step.applies && flight {
                    self.h.set_flight(handle, step.value, sim_world);
                } else if step.applies {
                    self.h.set_hit_points(handle, step.value, sim_world);
                }
            }
            self.h.unit_walk(WalkRecord::Rescale { effect, flight, pending, unit_type, old, new });
        }
    }

    fn capture_player(&mut self, call: &mut Record, player: Option<PlayerHandle>, sim_world: &mut crate::World) {
        match player {
            None => call.i32(-1),
            Some(player) => self.h.edit_event(|edit| edit.capture_player(call, player), sim_world),
        }
    }

    /// `ApplyEventAttribute` with its EVAT records.
    fn attribute(
        &mut self,
        k: i32,
        e: &EeScenarioEvEffect,
        actor: &EventActor,
        p: Option<PlayerHandle>,
        targets: AttributeTargets,
        sim_world: &mut crate::World,
    ) -> i32 {
        let index = actor.player_index;
        let mut result: i32 = 0;
        let capture = self.h.capturing();
        let mut call = self.h.record(tag(b"EVAT"));
        if capture {
            call.u32(0);
            call.i32(k as i32);
            call.i32(e.mAttribute);
            call.i32(index as i32);
        }
        let values = EeTechEffectValues { value: e.mValue, offset: e.mOffset, factor: e.mFactor };
        let classes = match targets {
            AttributeTargets::Player(player, op) => {
                self.h.edit_event(
                    |edit| edit.player_attribute(player, op, &values, capture.then_some(&mut call)),
                    sim_world,
                );
                if capture {
                    self.h.commit(&call);
                }
                return 0;
            }
            AttributeTargets::Classes(classes) => classes,
        };
        if capture {
            self.capture_player(&mut call, p, sim_world);
        }
        if let Some(p) = p {
            for &class in &classes {
                let mut rec = self.h.record(tag(b"EVAT"));
                let follow = self.h.edit_event(
                    |edit| {
                        apply_class(
                            edit.0,
                            ClassTargetInput { class, player: p, effect: e, key: k },
                            &values,
                            &mut result,
                            capture.then_some(&mut rec),
                        )
                    },
                    sim_world,
                );
                if let Some((upgrade, unit_type, work)) = follow {
                    match work {
                        UnitWork::Sight(base) => {
                            self.refresh_units(Some(p), unit_type, k, Refresh::Sight(false), sim_world);
                            self.h.edit_event(|edit| edit.sight(upgrade, base, &values), sim_world);
                            self.refresh_units(Some(p), unit_type, k, Refresh::Sight(true), sim_world);
                        }
                        UnitWork::Rescale { flight, old, new } => {
                            if !self.h.loading(sim_world) {
                                let change = Rescale { flight, unit_type: unit_type as i32, old, new };
                                self.rescale_units(p, change, capture, k, sim_world);
                            }
                        }
                        UnitWork::Area => {
                            if !self.h.loading(sim_world) {
                                let player =
                                    actor.player.or_else(|| self.h.published_player(index, sim_world).flatten());
                                self.refresh_units(player, unit_type, k, Refresh::Area, sim_world);
                            }
                        }
                    }
                    if capture {
                        rec.i32(result);
                        self.h.edit_event(|edit| capture_upgrade(edit.0, &mut rec, upgrade), sim_world);
                    }
                }
                if capture {
                    self.h.commit(&rec);
                }
            }
        } else {
            result = 9;
        }
        if capture {
            call.u32(classes.len() as u32);
            call.i32(result as i32);
            self.capture_player(&mut call, p, sim_world);
            self.h.commit(&call);
        }
        result
    }

    fn refresh_units(
        &mut self,
        player: Option<PlayerHandle>,
        unit_type: u32,
        effect: i32,
        refresh: Refresh,
        sim_world: &mut crate::World,
    ) {
        let unit_type = unit_type as i32;
        let mut walk = RosterWalk::Snapshot { player, handles: None };
        loop {
            let record_steps = self.h.capturing();
            let next = self
                .h
                .read_targets(|targets| targets.next_refresh(&mut walk, refresh, unit_type, record_steps), sim_world);
            let Some((TargetUnit { handle, state }, applies)) = next else { break };
            let complex = state.complex;
            self.step(state, applies, 0);
            if applies {
                match refresh {
                    Refresh::Sight(enabled) => self.h.sight(handle, enabled, sim_world),
                    Refresh::Area => {
                        if let Some(complex) = complex {
                            self.h.make_area_effects(complex, sim_world);
                        }
                    }
                }
            }
        }
        self.h.unit_walk(match refresh {
            Refresh::Sight(enabled) => WalkRecord::Sight { effect, unit_type, enabled },
            Refresh::Area => WalkRecord::Area { effect, unit_type },
        });
    }
}

#[derive(Clone, Copy)]
enum Refresh {
    Sight(bool),
    Area,
}

/// Work that can re-enter the simulation. Release all record borrows first.
enum UnitWork {
    Sight(f32),
    Rescale { flight: bool, old: u32, new: i32 },
    Area,
}

struct ClassTargetInput<'a> {
    class: Option<UnitClassHandle>,
    player: PlayerHandle,
    effect: &'a EeScenarioEvEffect,
    key: i32,
}

fn capture_upgrade(records: &mut impl EventEdits, r: &mut Record, upgrade: Option<StatsHandle>) {
    if upgrade.is_none() {
        r.u32(0);
    } else if let Some(u) = records.fields(upgrade) {
        r.bytes(&upgrade_bytes(u));
    }
}

/// Class fields, upgrade slot and before/after snapshots belong to one
/// generation. Only a gameplay walk defers the final snapshot.
fn apply_class(
    records: &mut impl EventEdits,
    input: ClassTargetInput<'_>,
    v: &EeTechEffectValues,
    result: &mut i32,
    mut capture: Option<&mut Record>,
) -> Option<(Option<StatsHandle>, u32, UnitWork)> {
    let ClassTargetInput { class, player, effect: e, key } = input;
    let (cf, upgrade) = records.class_data(player, class);
    if let Some(r) = capture.as_deref_mut() {
        r.u32(1);
        r.i32(key);
        r.i32(cf.mUnitType as i32);
        capture_upgrade(records, r, upgrade);
    }
    let op = effects::attribute(e.mAttribute);
    let i = op.index as usize;
    let follow = |work| Some((upgrade, cf.mUnitType, work));
    use EeTechAttributeOp::*;
    match op.op {
        LineOfSight => return follow(UnitWork::Sight(cf.mLineOfSight)),
        MaxHitPoints => {
            let (old, new) = records.change_max_hp(upgrade, cf.mHitPoints, v);
            if old != 0 {
                return follow(UnitWork::Rescale { flight: false, old, new });
            }
        }
        AreaEffectTemplate => {
            *result = 0;
            if class.is_some() {
                if let Some(u) = records.fields(upgrade) {
                    u.mAreaEffectTemplates[0] = e.mAreaEffect as i32;
                }
                return follow(UnitWork::Area);
            }
        }
        Terrain => {
            if effects::terrain_type_valid(e.mTerrainType) {
                if let Some(u) = records.fields(upgrade) {
                    u.mTerrainMask = effects::terrain_mask(u.mTerrainMask, e.mTerrainType, e.mValue != 0.);
                }
                // The set may alias the direct target. Its stricter comparison runs last.
                for unit_type in records.unit_types_in_set(e.mUnitSet as u32) {
                    let slot = records.class_upgrade(ClassTarget { player, unit_type });
                    if let Some(u) = records.fields(slot) {
                        u.mTerrainMask = effects::terrain_mask(u.mTerrainMask, e.mTerrainType, e.mValue == 1.);
                    }
                }
            }
        }
        Name => records.set_name(upgrade, e.mValue),
        Unknown | PopulationBonus | TributeFee | PlayerFlag => *result = 9,
        Nothing => {}
        op => {
            if let Some(u) = records.fields(upgrade) {
                match op {
                    Attack => u.mAttack = effects::apply_f32(cf.mAttack as f32, u.mAttack, v),
                    ReloadTime => {
                        u.mReloadTime = effects::apply_i32(cf.mReloadTime as i32, u.mReloadTime as i32, v) as i32
                    }
                    Range => {
                        let range = effects::apply_f32(cf.mRange, u.mRange, v);
                        records.set_range(upgrade, range);
                    }
                    AreaEffect => u.mAreaEffect = effects::apply_f32(cf.mAreaEffect, u.mAreaEffect, v),
                    MaxVelocity => {
                        let velocity = effects::apply_f32(cf.mMaxVelocity, u.mMaxVelocity, v);
                        records.set_velocity(upgrade, velocity);
                    }
                    FlightTime => {
                        let old = u.mFlightTime as u32;
                        let new = effects::apply_i32(cf.mFlightTime as i32, u.mFlightTime as i32, v);
                        u.mFlightTime = new;
                        if old != 0 {
                            return follow(UnitWork::Rescale { flight: true, old, new });
                        }
                    }
                    Leadership => u.mLeadership = effects::apply_f32(cf.mLeadership as f32, u.mLeadership, v),
                    Armor => u.mArmor[i] = effects::apply_f32(cf.mArmor[i] as f32, u.mArmor[i], v),
                    GatherTime => {
                        u.mGatherTimes[i] = effects::gather_time(u.mGatherTimes[i] as i32, cf.mGatherTimes[i] as i32, v)
                    }
                    ConvertsPriests => u.mConvertsPriests = true,
                    ConvertsBuildings => u.mConvertsBuildings = true,
                    PowerRegeneration => {
                        u.mPowerRegeneration =
                            effects::apply_i32(cf.mPowerRegeneration as i32, u.mPowerRegeneration as i32, v)
                    }
                    Regeneration => {
                        u.mRegeneration = effects::apply_i32(cf.mRegeneration as i32, u.mRegeneration as i32, v)
                    }
                    Power => u.mPower = effects::apply_i32(cf.mPower as i32, u.mPower as i32, v),
                    _ => unreachable!("handled before borrowing upgrade"),
                }
            }
        }
    }
    if let Some(r) = capture {
        r.i32(*result);
        capture_upgrade(records, r, upgrade);
    }
    None
}

/// `EETechCaptureUpgrade`'s block: its size, then the record's bytes before `mIsInitialized` with `mMediaCount` and
/// `mButtonLoadCount` written as 0.
pub fn upgrade_bytes(f: &EeUnitsUnitClassUpgradeFields) -> Vec<u8> {
    // Serialize EeUnitsUnitClassUpgradeFields up to mIsInitialized in the exact C ABI
    // (32-bit long, little-endian, 0xE4 = 228 bytes) layout expected by golden_cpp.txt.
    // mMediaCount and mButtonLoadCount are written as 0 (presentation-only counters).
    let mut out = Vec::with_capacity(4 + 228);
    out.extend_from_slice(&228u32.to_le_bytes());
    for v in [
        f.mAreaEffectScale,
        f.mConversionResistance,
        f.mConversionRate,
        f.mCostScale,
        f.mBuildTimeScale,
        f.mScale,
        f.mRange,
        f.mAreaEffect,
        f.mLineOfSight,
        f.mAcceleration,
        f.mMaxVelocity,
        f.mAngularAcceleration,
        f.mMaxAngularVelocity,
        f.mTurretMaxAngularVelocity,
        f.mBC,
        f.mLaunchSpeed,
        f.mInverseAcceleration,
        f.mInverseAngularAcceleration,
        f.mInverseMaxAngularVelocity,
        f.mInverseMaxVelocity,
        f.mInverseTurretMaxAngularVelocity,
        f.mAttack,
        f.mLeadership,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in f.mArmor {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.mCameraFocus.to_le_bytes());
    for v in f.mAreaEffectTemplates {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.mWonderUnitSet.to_le_bytes());
    for v in f.mGatherTimes {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [
        f.mPowerRegeneration,
        f.mFlightTime,
        f.mWorkRate,
        f.mReloadTime,
        f.mMaxObjectCarry,
        f.mRepairRate,
        f.mMaxHitPoints,
        f.mPower,
        f.mCarryAmount,
        f.mHealingPoints,
        0, // mMediaCount
        0, // mButtonLoadCount
        f.mRegeneration,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.mTerrainMask.to_le_bytes());
    out.extend_from_slice(&[
        u8::from(f.mCanFireOverWalls),
        u8::from(f.mBuildsOnElevation),
        u8::from(f.mConvertsBuildings),
        u8::from(f.mConvertsPriests),
    ]);
    debug_assert_eq!(out.len(), 4 + 228);
    out
}

/// `EEEvent::Trigger` over a host.
pub fn trigger<H: EvHost + ?Sized>(
    h: &mut H,
    event: i32,
    index: i32,
    id: i32,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut actor = EventActor { player_index: index, player, unit, unit_number: -1 };
    let key = EventKey { event, id };
    let first = h.edit_event(|edit| edit.slot(&mut actor, key, 0), sim_world);
    Ev { h }.trigger(key, actor, first, sim_world)
}

// ---- the tables (were EEEvent.cpp's `gEventEffects` and `EEEvent::sEvents`)

/// An event (`EEEvent`): its owned effect indices (4 bytes each in the file), count, and id.
#[derive(Debug, Default)]
pub struct EeScenarioEvent {
    /// The effect indices (empty when none).
    pub effects: Vec<i32>,
    /// Count read from the file (`mNumEffects`).
    pub mNumEffects: u32,
    pub mID: u32,
}

/// Every dbeffects record and every dbevents row with its owned effect list.
#[derive(Debug, Default)]
pub struct EvTable {
    /// EETechTree temporarily suppresses events while applying changes.
    suppressed: Arc<AtomicBool>,
    effects: Vec<EeScenarioEvEffect>,
    events: Vec<EeScenarioEvent>,
}

/// The database files distinguish scalar reads from record blocks.
trait EventFile {
    fn open_read(&mut self);
    fn length_or(&self, fallback: u32) -> u32;
    fn number(&mut self) -> ee_base::fs::Result<u32>;
    fn block(&mut self, out: &mut [u8]) -> ee_base::fs::Result<()>;
}

impl EventFile for ee_base::fs::GameFile {
    fn open_read(&mut self) {
        let _ = self.as_file_mut().open(1);
    }
    fn length_or(&self, fallback: u32) -> u32 {
        self.as_file().length().unwrap_or(fallback)
    }
    fn number(&mut self) -> ee_base::fs::Result<u32> {
        ee_base::fs::FsFile::read_i32(self).map(|n| n as u32)
    }
    fn block(&mut self, out: &mut [u8]) -> ee_base::fs::Result<()> {
        self.read_text(out).map(drop)
    }
}

/// Research can trigger other technology operations. Keep only the gate
/// alive across callbacks and restore its prior state on every exit.
#[must_use]
pub(crate) struct EventSuppression {
    gate: Arc<AtomicBool>,
    previous: bool,
}

impl Drop for EventSuppression {
    fn drop(&mut self) {
        self.gate.store(self.previous, Ordering::Relaxed);
    }
}

impl EvTable {
    /// Decode the compiler's count-free event and effect tables before
    /// installing either in a World. Empty slots are significant: callers
    /// address events by row, independently of the stored `mID`.
    pub fn from_compiled(mut events: &[u8], effects: &[u8]) -> Result<Self, &'static str> {
        let (records, tail) = effects.as_chunks::<88>();
        if records.is_empty() || !tail.is_empty() {
            return Err("invalid compiled effect table length");
        }
        let mut table = Self::default();
        for record in records {
            let effect = EeScenarioEvEffect::from_le_bytes(record);
            if effect.mRunOnLoad > 1 || ![effect.mValue, effect.mOffset, effect.mFactor].into_iter().all(f32::is_finite)
            {
                return Err("invalid compiled effect values");
            }
            table.effects.push(effect);
        }
        if events.is_empty() {
            return Err("empty compiled event table");
        }
        while !events.is_empty() {
            // A 100-byte name and two little-endian words, then exactly
            // mNumEffects signed indices. Bound the list before allocating.
            let (header, rest) = events.split_first_chunk::<108>().ok_or("truncated compiled event header")?;
            let id = u32::from_le_bytes(header[100..104].try_into().unwrap());
            let count = u32::from_le_bytes(header[104..].try_into().unwrap());
            let bytes = (count as usize).checked_mul(4).ok_or("compiled event length overflow")?;
            let (list, next) = rest.split_at_checked(bytes).ok_or("truncated compiled event effects")?;
            let mut links = Vec::with_capacity(count as usize);
            for &index in list.as_chunks::<4>().0 {
                let index = i32::from_le_bytes(index);
                if index < 0 || index as usize >= table.effects.len() {
                    return Err("invalid compiled event effect index");
                }
                links.push(index);
            }
            table.events.push(EeScenarioEvent { effects: links, mNumEffects: count, mID: id });
            events = next;
        }
        Ok(table)
    }

    #[cfg(test)]
    pub(crate) fn from_records(events: Vec<EeScenarioEvent>, effects: Vec<EeScenarioEvEffect>) -> Self {
        Self { events, effects, ..Default::default() }
    }

    pub(crate) fn suppress(&self) -> EventSuppression {
        // The simulation serializes research. This flag carries no other data.
        EventSuppression { gate: self.suppressed.clone(), previous: self.suppressed.swap(true, Ordering::Relaxed) }
    }

    fn enabled(&self) -> bool {
        !self.suppressed.load(Ordering::Relaxed)
    }

    fn install(&mut self, table: Self) {
        self.effects = table.effects;
        self.events = table.events;
    }

    /// Read complete effect records, then event headers and their index lists.
    /// The original returns the last count or index read status and reuses the
    /// effect file length when the event length query fails.
    fn load(events: &mut impl EventFile, effects: &mut impl EventFile) -> (Self, ee_base::fs::Result<()>) {
        events.open_read();
        effects.open_read();
        let effect_length = effects.length_or(0);
        let mut data = vec![0; effect_length as usize / 88 * 88];
        if !data.is_empty() {
            let _ = effects.block(&mut data);
        }
        let mut table = Self {
            effects: data.as_chunks::<88>().0.iter().map(EeScenarioEvEffect::from_le_bytes).collect(),
            ..Default::default()
        };
        let length = events.length_or(effect_length);
        let mut position = 0u32;
        let mut result = Ok(());
        while position.wrapping_add(108) <= length {
            let _ = events.block(&mut [0; 100]);
            let id = events.number().unwrap_or(0);
            let count = events.number();
            result = count.map(drop);
            let count = count.unwrap_or(0);
            position = position.wrapping_add(108).wrapping_add(count.wrapping_mul(4));
            let mut row = EeScenarioEvent { mID: id, mNumEffects: count, ..Default::default() };
            if count != 0 {
                let mut bytes = vec![0; (count as usize).wrapping_mul(4)];
                result = events.block(&mut bytes);
                row.effects = bytes.as_chunks::<4>().0.iter().copied().map(i32::from_le_bytes).collect();
            }
            table.events.push(row);
        }
        (table, result)
    }

    /// `EEEvent::GetEventEffect(index)` (None past the table).
    pub fn effect_by_index(&self, index: u32) -> Option<EeScenarioEvEffect> {
        self.effects.get(index as usize).copied()
    }

    /// `EEEvent::Get(id)` (None for an id off the table).
    pub fn event_by_id(&self, id: i32) -> Option<&EeScenarioEvent> {
        usize::try_from(id).ok().and_then(|i| self.events.get(i))
    }

    pub(crate) fn event_step(
        &self,
        id: i32,
        index: Option<usize>,
        missing_key: Option<u32>,
    ) -> (usize, Option<EventStep>) {
        let row = self.event_by_id(id);
        let count = row.map_or(0, |event| event.mNumEffects as usize);
        let Some(index) = index else { return (count, None) };
        let key = row
            .filter(|_| index < count)
            .and_then(|event| event.effects.get(index))
            .map(|&id| id as u32)
            .or(missing_key);
        (count, key.map(|key| EventStep { key, effect: self.effect_by_index(key), enabled: self.enabled() }))
    }
}

/// A tree without a player uses its saved index. A bound player uses its
/// own gameplay ID, even while staged outside the active roster.
struct EventActor {
    player_index: i32,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    unit_number: i32,
}

impl EventActor {
    /// Refresh capture identities with the slot after every callback. The
    /// original handles stay fixed, including an actor removed by an effect.
    fn begin_slot(
        &mut self,
        records: &mut (impl EventRoster + EventEdits),
        key: EventKey,
        index: usize,
    ) -> (usize, Option<PreparedStep>) {
        if let Some(player) = self.player {
            self.player_index = records.player_number(player) as i32;
        }
        self.unit_number = self.unit.map_or(-1, |unit| records.unit_number(unit) as i32);
        self.prepare_slot(records, key, index)
    }

    /// Resolve only this slot and apply local tree and button edits up to the
    /// first callback. That callback can replace the next slot's targets.
    fn prepare_slot(
        &self,
        records: &mut (impl EventRoster + EventEdits),
        key: EventKey,
        index: usize,
    ) -> (usize, Option<PreparedStep>) {
        let (count, step) = records.event_slot(key.event, index);
        let prepared = step.map(|step| {
            let context = records.event_context(self.player, self.player_index);
            step.prepare(records, context, key.id)
        });
        (count, prepared)
    }
    fn from_tree(world: &crate::World, tree: crate::ids::TechTreeId, unit: Option<crate::ids::UnitId>) -> Self {
        let player = crate::tech::tree_objects::attached_player_in(world, tree);
        let player_index = match player {
            None => world.tech().tree_fields(tree).mPlayerIndex,
            Some(player) => world.player_by_handle(player).map_or(0, |p| p.raw_id() as i32),
        };
        let unit = unit.and_then(|id| world.units().key_of(id));
        Self { player_index, player, unit, unit_number: unit.map_or(-1, |unit| world.unit_number(unit) as i32) }
    }
}

/// Apply live effects and collect capture records for one event.
#[cfg(not(test))]
pub struct EeScenarioEvGame<'a> {
    pub(super) native_restore: bool,
    pub(super) scene: super::world_views::ScenarioContext<'a>,
    // Keep the original world's registration alive, but look up the active
    // UI for each dispatch: earlier effects can replace it.
    recording: std::sync::Arc<crate::app::capture::Recording>,
    unit_steps: crate::tech::capture_rec::UnitSteps,
}

#[cfg(not(test))]
impl EvHost for EeScenarioEvGame<'_> {
    fn capturing(&mut self) -> bool {
        self.recording.active()
    }
    fn record(&self, tag: u32) -> Record {
        Record::for_recording(tag, self.recording.clone())
    }
    fn commit(&mut self, record: &Record) {
        record.commit();
    }
    fn unit_step(&mut self, unit: EventUnit, applies: bool, value: i32) {
        let v = unit.view;
        self.unit_steps.push([
            unit.id as i32,
            v.unit_type,
            v.hit_points,
            v.flags as i32,
            v.flight_time,
            i32::from(applies),
            value,
        ]);
    }
    fn unit_walk(&mut self, record: WalkRecord) {
        self.unit_steps.commit(&self.recording, record.fields());
    }
    fn rescale(&mut self, what: i32, unit: u32, value: i32, old: u32, new: i32, amount: f32) {
        crate::tech::capture_rec::ee_tech_capture_rescale(&self.recording, what, unit, value, old, new, amount);
    }
    fn units_of_type(&mut self, unit_type: i32, index: i32, sim_world: &crate::World) -> Vec<UnitHandle> {
        UnitHandle::list(crate::units::uu_direct::player_units_of_type(self.scene.owner(), unit_type, index, sim_world))
    }
    type Records = crate::World;
    fn read_targets<R>(
        &mut self,
        read: impl FnOnce(EventTargets<'_, Self::Records>) -> R,
        sim_world: &crate::World,
    ) -> R {
        self.scene.records(|records| read(records.event_targets()), sim_world)
    }
    fn edit_event<R>(
        &mut self,
        edit: impl FnOnce(EventMutation<'_, Self::Records>) -> R,
        sim_world: &mut crate::World,
    ) -> R {
        self.scene.edit(|phase| edit(phase.event()), sim_world)
    }
}

/// Snapshot the event actor and its first slot while the technology tree is
/// borrowed. Dispatch only after publication and sound outputs can be delivered.
pub(crate) struct PendingEvent {
    #[cfg(not(test))]
    native_restore: bool,
    key: EventKey,
    actor: EventActor,
    first: (usize, Option<PreparedStep>),
    recording: Arc<crate::app::capture::Recording>,
    publication: crate::world::view::WorldPublication,
}

impl PendingEvent {
    pub(crate) fn prepare(
        world: &mut crate::World,
        tree: crate::ids::TechTreeId,
        event: i32,
        id: i32,
        unit: Option<crate::ids::UnitId>,
    ) -> Self {
        let key = EventKey { event, id };
        let actor = EventActor::from_tree(world, tree, unit);
        let first = actor.prepare_slot(world, key, 0);
        Self {
            key,
            actor,
            first,
            recording: world.shared.recording.clone(),
            #[cfg(not(test))]
            native_restore: world.native_restore,
            publication: crate::world::view::WorldPublication::from_world(world),
        }
    }

    #[cfg(not(test))]
    pub(crate) fn dispatch(self, arena: &dyn crate::world::game_hooks::GameWorld, sim_world: &mut crate::World) -> i32 {
        let Self { key, actor, first, recording, publication, native_restore } = self;
        let read = publication.read_for(arena);
        let mut host = EeScenarioEvGame {
            native_restore,
            scene: super::world_views::ScenarioContext {
                owner: Some(arena),
                header: read.header(),
                ..Default::default()
            },
            recording,
            unit_steps: Default::default(),
        };
        Ev { h: &mut host }.trigger(key, actor, first, sim_world)
    }
}

/// The host of an effect that no event holds: one that a trait of a player's civilization has.
#[cfg(not(test))]
fn trait_host<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    sim_world: &mut crate::World,
    run: impl FnOnce(&mut Ev<'_, EeScenarioEvGame<'_>>, &mut crate::World) -> R,
) -> R {
    let publication = crate::world::view::WorldPublication::from_world(sim_world);
    let read = publication.read_for(owner);
    let mut host = EeScenarioEvGame {
        native_restore: sim_world.native_restore,
        scene: super::world_views::ScenarioContext { owner: Some(owner), header: read.header(), ..Default::default() },
        recording: sim_world.shared.recording.clone(),
        unit_steps: Default::default(),
    };
    run(&mut Ev { h: &mut host }, sim_world)
}

/// Runs an effect for a player as an event of technology `id` would.
#[cfg(not(test))]
pub(crate) fn run_trait_effect(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    effect: EeScenarioEvEffect,
    id: i32,
    sim_world: &mut crate::World,
) -> i32 {
    trait_host(owner, sim_world, |ev, world| {
        let player_index = world.player_number(player) as i32;
        let actor = EventActor { player_index, player: Some(player), unit: None, unit_number: -1 };
        let step = EventStep { key: u32::MAX, effect: Some(effect), enabled: true };
        let context = world.event_context(Some(player), player_index);
        let prepared = step.prepare(world, context, id);
        ev.run_effect(prepared, id, &actor, world)
    })
}

/// Gives a player's unit type the model that a look of the player's civilization has in an epoch, unless it has it.
#[cfg(not(test))]
pub(crate) fn set_model(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: PlayerHandle,
    unit_type: i32,
    epoch: i32,
    sim_world: &mut crate::World,
) {
    let class = sim_world.unit_classes().at(unit_type as u32 as usize).map(EventClass::from);
    let media = class.and_then(|class| EventMedia::of(sim_world, player, class, None, Some(epoch)));
    if let Some(media) = media.filter(|m| m.model.is_some_and(|model| model.get() as u64 != m.old_model)) {
        trait_host(owner, sim_world, |ev, world| ev.unit_model(player, media, world));
    }
}

impl EvTable {
    /// Finish all file callbacks before the caller borrows the destination world.
    pub fn read_files(
        events: &mut ee_base::fs::GameFile,
        effects: &mut ee_base::fs::GameFile,
    ) -> (Self, ee_base::fs::Result<()>) {
        Self::load(events, effects)
    }
    pub fn install_in(self, store: &mut crate::tech::store::TechStore) {
        store.events.install(self);
    }
}

#[cfg(test)]
#[path = "event_tests.rs"]
mod tests;
