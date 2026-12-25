//! The units, classes and players that an effect names, and the walks over them.

use super::*;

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
    pub(in crate::scenario) fn read(w: &crate::World, handle: impl crate::ids::UnitHandleKey) -> Self {
        let Some(unit) = crate::world::UnitView::from_world_handle(w, handle) else { return Self::default() };
        let class = unit.class_in(w);
        let complex = unit.complex_key_in(w);
        let body = unit.complex_unit_in(w).filter(|cx| complex.is_some() && cx.is_complex());
        Self {
            id: unit.id(),
            class: class.as_ref().map(|c| c.handle()),
            complex,
            next: unit.next_id().and_then(|id| w.units().key_of(id)),
            view: EeTechUnitView {
                unit_type: class.map(|c| c.unit_type()).unwrap_or_default(),
                hit_points: unit.hit_points() as i32,
                flight_time: body.as_ref().map_or(0, |cx| cx.complex_fields().flight_time),
                complex: complex.is_some(),
                built: body.as_ref().is_some_and(|cx| cx.is_built()),
                on_tile: unit.has_tile_node(),
                carried: body.as_ref().is_some_and(|cx| cx.previous_part_id().is_some_and(|id| w.units().contains(id))),
            },
        }
    }
}

/// Class metadata needed by media and attribute changes. Keep only values,
/// so subsequent effects can freely mutate the world.
#[derive(Clone, Copy)]
pub struct EventClass {
    pub handle: UnitClassHandle,
    pub unit_type: ClassId,
}

impl From<&crate::world::UnitClass> for EventClass {
    fn from(class: &crate::world::UnitClass) -> Self {
        Self { handle: class.as_handle(), unit_type: class.fields.unit_type }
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
    pub(in crate::scenario) fn read(world: &crate::World, player: PlayerHandle, class: EventClass) -> Self {
        let active = ClassTarget { player, unit_type: class.unit_type }
            .upgrade_in(world)
            .filter(|&handle| world.upgrade(handle).is_some());
        Self { class, active }
    }
}

pub struct EventMedia {
    pub target: ClassMedia,
    pub upgrade: StatsHandle,
    pub old_model: Option<GraphicObjectHandle>,
    pub model: Option<GraphicObjectHandle>,
    /// The size its units are drawn at from now on (`None`: as before).
    pub scale: Option<f32>,
}

/// Resolve the class, its latest applicable media effect, and the player's
/// upgrade slot together. Release the world before loading a model or sound.
pub(in crate::scenario) struct MediaTarget<'a> {
    pub effect: &'a EeScenarioEvEffect,
    pub id: TechnologyId,
}

impl crate::units::player::PlayerQuery for MediaTarget<'_> {
    type Output = Option<EventMedia>;

    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let player = player?;
        let class = EventClass::from(world.class(self.effect.unit_class?)?);
        let latest =
            crate::tech::nodes::LatestEffect { id: self.id, unit_type: class.unit_type, kind: self.effect.kind() };
        if !latest.read(world, Some(player)) {
            return None;
        }
        let model = GraphicObjectHandle::from_media_index(world.data(), self.effect.media_index as u32);
        let epoch = world.tech().epoch_of(self.id);
        EventMedia::of(
            world,
            player,
            class,
            model,
            (self.effect.kind() == Some(EETechEffectKind::kTechEffectUnitModel)).then_some(epoch),
        )
    }
}

impl EventMedia {
    /// `epoch`: when a trait of the player's civilization may draw the unit as another.
    pub(super) fn of(
        world: &crate::World,
        player: PlayerHandle,
        class: EventClass,
        model: Option<GraphicObjectHandle>,
        epoch: Option<i32>,
    ) -> Option<Self> {
        let upgrade = (*world.player_by_handle(player)?.objects.upgrades.get(class.unit_type.index())?)?;
        let old_model = world.upgrade(upgrade).and_then(|u| u.links.model);
        let owner = world.player_by_handle(player)?;
        let drawn = epoch.and_then(|epoch| world.drawn_as(owner, class.unit_type, epoch));
        let model = drawn.and_then(|drawn| drawn.model).or(model);
        let target = ClassMedia::read(world, player, class);
        Some(Self { target, upgrade, old_model, model, scale: drawn.map(|drawn| drawn.scale) })
    }
}

/// A repeatable technology's event can select the source class from the supplied
/// unit instead of the event row. Membership must use that same source.
pub struct ConversionSource {
    pub technology: TechnologyId,
    pub unit: Option<UnitHandle>,
    pub set: u32,
}

impl crate::units::player::PlayerQuery for ConversionSource {
    type Output = Option<(ClassId, bool)>;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let node = crate::tech::nodes::PlayerTechnology(self.technology).read(world, player)?;
        if world.tech().node_data(node).expect("live node data").fields.kind() != Some(EETechKind::kTechKindRepeatable)
        {
            return None;
        }
        let from = EventUnit::read(world, self.unit).view.unit_type;
        Some((from, crate::app::unit_sets::contains_in(world, self.set as usize, from)))
    }
}

/// A unit class in one player's upgrade table.
#[derive(Clone, Copy)]
pub struct ClassTarget {
    pub player: PlayerHandle,
    pub unit_type: ClassId,
}

/// Resolves the replacement class only after the player walk found candidates.
/// The queue still moves when the destination class is absent in an older save.
pub(in crate::scenario) fn prepare_conversion(
    world: &mut crate::World,
    (player, from): (Option<PlayerHandle>, ClassId),
    to: ClassId,
    mode: effects::EeTechConversion,
) -> Option<UnitClassHandle> {
    let class = world.class(to);
    let target = class.map(|class| (class.as_handle(), world.technology_of(world.player_by_handle(player), class)));
    if mode.delay_new_class {
        if let Some((_, tech)) = target {
            let tree = world.player_by_handle(player).and_then(|p| p.objects.technologies);
            if let Some(node) = tree.zip(tech).and_then(|(tree, tech)| world.tech().tree_get(tree, tech)) {
                let delay = &mut world.tech_mut().fields_mut(node).research_delay;
                *delay = delay.wrapping_add(1);
            }
        }
    }
    if mode.move_queued {
        if let Some(player) = world.player_by_handle_mut(player) {
            player.fields.queued.move_improvements(from, to);
        }
    }
    target.map(|t| t.0)
}

pub(in crate::scenario) fn change_max_hp(
    upgrade: Option<&mut EeUnitsUnitClassUpgradeFields>,
    base: i32,
    factor: f32,
    values: &EeTechEffectValues,
) -> (u32, i32) {
    let old = upgrade.as_ref().map_or(0, |f| f.max_hit_points as u32);
    let new = effects::max_hit_points(base, factor, old, values) as i32;
    if let Some(fields) = upgrade {
        fields.max_hit_points = new;
    }
    (old, new)
}

/// Conversion snapshots the candidate handles, never their state. Keep the
/// pending writes here so each callback completes before sampling the next unit.
pub struct ConversionWalk {
    /// The player and the class converted from, the class converted to, and how.
    pub(super) start: Option<((Option<PlayerHandle>, ClassId), ClassId, effects::EeTechConversion)>,
    pub(super) class: Option<UnitClassHandle>,
    pub(super) restore: Option<UnitHandle>,
    pub(super) units: std::vec::IntoIter<UnitHandle>,
}

impl ConversionWalk {
    pub(super) fn next<H: EvHost + ?Sized>(
        &mut self,
        h: &mut H,
        sim_world: &mut crate::World,
    ) -> Option<(UnitHandle, EventUnit)> {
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
    fn button_asset(&self, index: u32) -> Option<ButtonHandle>;
    fn tree_node(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TechNodeId>;
    /// The button that a trait of the player's civilization gives a technology, at an event of technology `id`.
    fn trait_button(&self, _player: PlayerHandle, _node: TechNodeId, _id: TechnologyId) -> Option<i32> {
        None
    }
    /// The unit type that the player has in the place of this one.
    fn replacement(&self, _player: Option<PlayerHandle>, _unit_type: Option<ClassId>) -> Option<ClassId> {
        None
    }
    fn research_target(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TreeTarget<TechNodeId>>;
    fn active_target(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TreeTarget<TechnologyId>>;
    fn media_target(&self, player: PlayerHandle, effect: &EeScenarioEvEffect, id: TechnologyId) -> Option<EventMedia>;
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
    fn button_asset(&self, index: u32) -> Option<ButtonHandle> {
        if self.native_restore {
            return None;
        }
        ButtonHandle::from_index(&self.data, i32::try_from(index).ok()?)
    }
    fn attribute_classes(&self, player: PlayerHandle, e: &EeScenarioEvEffect) -> Vec<Option<UnitClassHandle>> {
        // An absent explicit class still has a null entry unless a set replaces it.
        let class = e.unit_class.map(|class| self.class(class).map(|c| c.as_handle()));
        let mut classes: Vec<_> = if class.flatten().is_none() && e.unit_set != -1 {
            self.unit_classes()
                .iter()
                .filter(|(_, c)| {
                    crate::app::unit_sets::contains_in(self, e.unit_set as u32 as usize, c.fields.unit_type)
                })
                .map(|(_, c)| Some(c.as_handle()))
                .collect()
        } else {
            class.into_iter().collect()
        };
        // What improves a unit improves the one that the player has in its place.
        for replaced in self.replaced_units(player) {
            let at = |unit_type| self.class(unit_type).map(|c| c.as_handle());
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
    fn tree_node(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TechNodeId> {
        PlayerTechnology(technology).read(self, Some(player))
    }
    fn trait_button(&self, player: PlayerHandle, node: TechNodeId, id: TechnologyId) -> Option<i32> {
        if self.data.civilizations.traits.is_empty() {
            return None;
        }
        let unit_type = self.tech().node_data(node)?.fields.unit_class?;
        self.shown_button(self.player_by_handle(player)?, unit_type, self.tech().epoch_of(id))
    }
    fn replacement(&self, player: Option<PlayerHandle>, unit_type: Option<ClassId>) -> Option<ClassId> {
        self.replaced_units(player).iter().find(|r| Some(r.old) == unit_type).map(|r| r.new)
    }
    fn research_target(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TreeTarget<TechNodeId>> {
        let target = self.tree_node(player, technology)?;
        Some(TreeTarget { tree: BoundTree::of_node(self, target)?, technology: target })
    }
    fn active_target(&self, player: PlayerHandle, technology: TechnologyId) -> Option<TreeTarget<TechnologyId>> {
        Some(TreeTarget { tree: ActiveTree.read(self, Some(player))?, technology })
    }
    fn media_target(&self, player: PlayerHandle, effect: &EeScenarioEvEffect, id: TechnologyId) -> Option<EventMedia> {
        // Model choices determine attack frames and animation durations during
        // native continuation. Sound and button lookups have separate guards.
        MediaTarget { effect, id }.read(self, Some(player))
    }
    fn event_slot(&self, event: i32, index: usize) -> (usize, Option<EventStep>) {
        self.tech().events.event_step(event, Some(index), None)
    }
    fn unit_number(&self, unit: UnitHandle) -> u32 {
        self.units().get_by_handle(unit).map_or(0, |u| u.rts.unit_id)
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
        (index < p.pending_units_len()).then(|| p.pending_unit_key(index)).flatten()
    }
    fn model_progress(
        &self,
        unit: UnitHandle,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        self.upgrade(upgrade)?;
        AnimationProgress::read(self, Some(unit), Some(class))
    }
    fn group_starts_with(&self, target: GroupClass, index: usize) -> bool {
        self.player_by_handle(target.player)
            .and_then(|p| p.objects.groups.get(index))
            .and_then(|handle| self.groups().get((*handle)?))
            .and_then(|group| group.units.first())
            .is_some_and(|&first| {
                crate::world::UnitView::from_world_handle(self, first)
                    .and_then(|u| u.class_in(self))
                    .is_some_and(|class| class.handle() == target.class)
            })
    }
}

pub(super) struct TargetUnit {
    pub(super) handle: UnitHandle,
    pub(super) state: EventUnit,
}

/// Models and rescaling follow live links after each mutation. Pending units
/// use live positions. Sight and area effects fix only the order up front.
pub(super) enum RosterWalk {
    Linked { player: PlayerHandle, previous: Option<UnitHandle> },
    Pending { player: PlayerHandle, index: usize },
    Snapshot { player: Option<PlayerHandle>, handles: Option<std::vec::IntoIter<UnitHandle>> },
}

impl RosterWalk {
    pub(super) fn next(&mut self, records: &impl EventRoster) -> Option<TargetUnit> {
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
    /// class of another unit, or retire the upgrade.
    pub(super) fn next_model(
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
pub(super) struct Rescale {
    pub(super) flight: bool,
    pub(super) unit_type: ClassId,
    pub(super) old: u32,
    pub(super) new: i32,
}

/// The read side of an event can inspect its current targets without
/// receiving an owner or mutable access to the roster. Only the cursor
/// and owned values survive a media, capture or gameplay callback.
pub struct EventTargets<'a, R>(&'a R);

impl<'a, R: EventRoster> EventTargets<'a, R> {
    pub(in crate::scenario) fn new(records: &'a R) -> Self {
        Self(records)
    }

    pub(super) fn state(self, unit: UnitHandle) -> EventUnit {
        self.0.unit_state(unit)
    }

    pub(super) fn next_group(self, groups: &mut std::ops::Range<usize>, target: GroupClass) -> Option<usize> {
        groups.find(|&i| self.0.group_starts_with(target, i))
    }

    pub(super) fn next_model(
        self,
        walk: &mut RosterWalk,
        class: UnitClassHandle,
        upgrade: StatsHandle,
    ) -> Option<AnimationProgress> {
        walk.next_model(self.0, class, upgrade)
    }

    pub(super) fn next_rescale(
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

    pub(super) fn next_refresh(
        self,
        walk: &mut RosterWalk,
        refresh: Refresh,
        unit_type: ClassId,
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
