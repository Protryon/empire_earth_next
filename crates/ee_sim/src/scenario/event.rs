//! The data-driven events and their effects (`src/Empire Earth/Scenario Manager/EEEvent.cpp`; the scenario editor
//! lane's round 4): `EEEvent::LoadEvents`, `Trigger`, `RunEffect` with its EVRN record, the handlers (the button,
//! the tech tree's media, the unit model and sounds, the conversions, the attributes with their EVAT records and
//! the rescale walks, the sound, research, obsolescence and prerequisites, the gather rates) and the pathfinding
//! functor's step. Unit views are copied before effects run. List links are refreshed
//! after mutations to preserve the original order of iteration.
//!
//! The capture records (EVRN, EVAT, EVUN's unit steps and walks, EVHP) are built here with the C++'s bytes: the
//! player's and the upgrade's blocks are the records `EETechCapturePlayer` and `EETechCaptureUpgrade` wrote.

mod edits;
mod roster;
mod run;
mod table;

use crate::game_ids::TerrainType;
use crate::ids::{
    AreaEffectId, ClassId, PlayerHandle, SoundObjectHandle, StatsHandle, TechNodeId, TechnologyId, UnitClassHandle,
    UnitHandle,
};
use std::os::raw::c_uchar;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

use crate::app::capture_record::Record;
use crate::ids::{ButtonHandle, GraphicObjectHandle, SavedUnitId};
use crate::tech::effects::{
    self, ClassAttributeOp, EeTechEffectHandler, EeTechEffectValues, EeTechUnitView, EffectAttribute, MaximumChange,
    PlayerAttribute, Rescale, RescaledValue, ScaledStat,
};
use crate::tech::nodes::{ActiveTree, BoundTree, PlayerTechnology};
use crate::tech::tree::ResearchResult;
use crate::tech_tree_ids::{EETechEffectKind, EETechKind};
use crate::units::cu_life::AnimationProgress;
use crate::units::player::PlayerQuery;
use crate::units::upgrade_media::{MediaLink, SoundSlot};
use crate::world::player_fields::EeUnitsPlayerFields;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use crate::world::unit_class_fields::EeUnitsUnitClassFields;

use edits::{ConversionPlan, EventKey};
pub use edits::{EvHost, EventEdits, EventMutation};
#[cfg(test)]
use roster::MediaTarget;
pub(super) use roster::{change_max_hp, prepare_conversion};
pub use roster::{
    ClassMedia, ClassTarget, ConversionSource, ConversionWalk, EventClass, EventMedia, EventRoster, EventTargets,
    EventUnit, GroupClass,
};
use roster::{RosterWalk, TargetUnit};
#[cfg(test)]
use run::{apply_class, tag, ClassTargetInput};
use run::{Ev, Refresh};
#[cfg(test)]
use table::EventFile;
pub(crate) use table::EventSuppression;
pub use table::{EeScenarioEvent, EvTable};

/// One effect of an event (`EEEventEffect`, ee/EEEvent.h's typedef of this record: a dbeffects row of 88 bytes on
/// every target; provisional names from the tech tree's readers).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeScenarioEvEffect {
    pub unused1: i32,
    pub unused_id: i32,
    /// +0x08 the absolute value (0x1ca591/0x1ca5df: used when +0x0c/+0x10 are 0)
    pub value: f32,
    /// +0x0c the offset added to the base
    pub offset: f32,
    /// +0x10 the factor of the value
    pub factor: f32,
    /// The unit type it changes.
    pub unit_class: Option<ClassId>,
    /// The unit type that a conversion makes.
    pub new_unit_class: Option<ClassId>,
    pub unit_set: i32,
    /// +0x20 an EETechEffectKind's number (`kind()`)
    pub kind: i32,
    /// +0x24 an EEMedia index (kind 6)
    pub media_index: i32,
    /// +0x28 a tech tree id (kind 9)
    pub technology: i32,
    /// +0x2c (kind 2: 0x28 = an area effect)
    pub attribute: i32,
    /// +0x30 an EESoundObject index (kinds 0xf..0x12, 0x14, 0x15)
    pub sound_id: i32,
    /// +0x34 an EEButtonObject index (kind 1)
    pub button: i32,
    /// +0x38 an EEAEManager index (kind 2)
    pub area_effect: AreaEffectId,
    pub terrain_type: i32,
    pub unused2: i32,
    /// +0x44 (RunEffect 0x1ca7cf: while loading (gLoadingSavedGame) only effects with 1 run)
    pub run_on_load: c_uchar,
    pub unused3: c_uchar,
    pub unused4: u16,
    pub unused5: i32,
    pub unused6: i32,
    pub unused7: i32,
    /// (sizeof 0x58)
    pub unused8: i32,
}

// the dbeffects record's size (tools/eedata specgen reads this assert)
const _: () = assert!(std::mem::size_of::<EeScenarioEvEffect>() == 88);

impl EeScenarioEvEffect {
    /// What the effect does; `None` for a number that names no kind.
    pub fn kind(&self) -> Option<EETechEffectKind> {
        EETechEffectKind::from_id(self.kind as u32)
    }

    /// Decodes one 88-byte little-endian `dbeffects` row (`EEEventEffect`).
    pub fn from_le_bytes(b: &[u8; 88]) -> Self {
        let i32_at = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        let f32_at = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        Self {
            unused1: i32_at(0),
            unused_id: i32_at(4),
            value: f32_at(8),
            offset: f32_at(12),
            factor: f32_at(16),
            unit_class: ClassId::from_record(i32_at(20)),
            new_unit_class: ClassId::from_record(i32_at(24)),
            unit_set: i32_at(28),
            kind: i32_at(32),
            media_index: i32_at(36),
            technology: i32_at(40),
            attribute: i32_at(44),
            sound_id: i32_at(48),
            button: i32_at(52),
            area_effect: AreaEffectId::new(i32_at(56)),
            terrain_type: i32_at(60),
            unused2: i32_at(64),
            run_on_load: b[68],
            unused3: b[69],
            unused4: u16::from_le_bytes([b[70], b[71]]),
            unused5: i32_at(72),
            unused6: i32_at(76),
            unused7: i32_at(80),
            unused8: i32_at(84),
        }
    }
}

/// Effects read live records, post UI updates and mutate game objects through this host.
pub trait EventEffects {
    fn loading(&mut self, world: &crate::World) -> bool;
    fn published_player(&self, index: i32, world: &crate::World) -> Option<Option<PlayerHandle>>;
    fn current_player(&mut self, world: &crate::World) -> Option<PlayerHandle>;
    fn research(&mut self, target: TreeTarget<TechNodeId>, sim_world: &mut crate::World) -> ResearchResult;
    fn make_area_effects(&mut self, complex: UnitHandle, sim_world: &mut crate::World);
    fn sight(&mut self, unit: UnitHandle, on: bool, sim_world: &mut crate::World);
    fn set_flight(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World);
    fn set_hit_points(&mut self, unit: UnitHandle, value: i32, sim_world: &mut crate::World);
    fn class_media(&mut self, upgrade: StatsHandle, link: MediaLink, sim_world: &mut crate::World);
    fn refresh_group(&mut self, group: usize, sim_world: &mut crate::World);
    fn swap_graphic(
        &mut self,
        progress: AnimationProgress,
        old: Option<GraphicObjectHandle>,
        model: GraphicObjectHandle,
        sim_world: &mut crate::World,
    );
    fn obsolete(&mut self, target: TreeTarget<TechnologyId>, sim_world: &mut crate::World);
    fn prerequisite(&mut self, target: TreeTarget<TechnologyId>, id: TechnologyId, sim_world: &mut crate::World);
    fn replace_queued(
        &mut self,
        player: PlayerHandle,
        class: Option<UnitClassHandle>,
        technology: Option<TechnologyId>,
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
    Sight { effect: i32, unit_type: ClassId, enabled: bool },
    Rescale { effect: i32, change: Rescale, pending: bool },
    Area { effect: i32, unit_type: ClassId },
    Conversion { effect: i32, from: ClassId, flags: i32, to: ClassId },
}
impl WalkRecord {
    fn fields(self) -> [i32; 5] {
        match self {
            Self::Sight { effect, unit_type, enabled } => [i32::from(enabled), effect, unit_type.raw().into(), 0, 0],
            Self::Rescale { effect, change, pending } => {
                let walk = match change.stat {
                    ScaledStat::HitPoints => 2,
                    ScaledStat::FlightTime => 4,
                };
                [
                    walk + i32::from(pending),
                    effect,
                    change.unit_type.raw().into(),
                    change.maximum.old as i32,
                    change.maximum.new,
                ]
            }
            Self::Area { effect, unit_type } => [6, effect, unit_type.raw().into(), 0, 0],
            Self::Conversion { effect, from, flags, to } => [7, effect, from.raw().into(), flags, to.raw().into()],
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
    MissingPlayer,
    Player(PlayerHandle, PlayerAttribute),
    Classes { player: PlayerHandle, op: ClassAttributeOp, classes: Vec<Option<UnitClassHandle>> },
}

enum EventAction {
    Return(i32),
    Attribute(AttributeTargets),
    Prerequisite(TreeTarget<TechnologyId>),
    Obsolete(TreeTarget<TechnologyId>),
    UnitModel(PlayerHandle, EventMedia),
    Research(TreeTarget<TechNodeId>),
    Button { player: PlayerHandle, asset: ButtonHandle, target: Option<ClassMedia> },
    UnitSound(EventMedia, SoundObjectHandle),
    Convert,
}

struct PreparedStep {
    step: EventStep,
    context: EventContext,
    action: EventAction,
}

impl EventStep {
    fn prepare(
        self,
        records: &mut (impl EventRoster + EventEdits),
        context: EventContext,
        id: TechnologyId,
    ) -> PreparedStep {
        use EeTechEffectHandler as Handler;
        use EventAction as Action;
        let e = self.effect.unwrap_or_default();
        let player = context.player;
        let handler =
            effects::effect_handler(self.effect.is_some(), e.kind(), context.loading, e.run_on_load, self.enabled);
        let action = match handler {
            Handler::Refused => Action::Return(9),
            Handler::UnknownKind => Action::Return(3),
            Handler::Nothing | Handler::Kind7 => Action::Return(0),
            Handler::Attribute => Action::Attribute(match player {
                None => AttributeTargets::MissingPlayer,
                Some(player) => match effects::attribute(e.attribute) {
                    EffectAttribute::Player(op) => AttributeTargets::Player(player, op),
                    EffectAttribute::Class(op) => {
                        AttributeTargets::Classes { player, op, classes: records.attribute_classes(player, &e) }
                    }
                },
            }),
            Handler::Prerequisite => player.map_or(Action::Return(9), |player| {
                records
                    .active_target(player, TechnologyId::new(e.technology))
                    .map_or(Action::Return(0), Action::Prerequisite)
            }),
            Handler::Obsolete => player.map_or(Action::Return(9), |player| {
                records
                    .active_target(player, TechnologyId::new(e.technology))
                    .map_or(Action::Return(0), Action::Obsolete)
            }),
            Handler::Research => player.map_or(Action::Return(9), |player| {
                records
                    .research_target(player, TechnologyId::new(e.technology))
                    .map_or(Action::Return(0), Action::Research)
            }),
            Handler::TechTreeMedia => match player {
                None => Action::Return(0),
                Some(player) => {
                    records.set_tree_media(player, e.media_index);
                    Action::Return(0)
                }
            },
            Handler::Button => {
                let node = player.and_then(|p| Some((p, records.tree_node(p, TechnologyId::new(e.technology))?)));
                let index =
                    node.and_then(|(player, node)| records.trait_button(player, node, id)).unwrap_or(e.button) as u32;
                match (node, records.button_asset(index)) {
                    (Some((player, node)), Some(asset)) => {
                        let target = records.set_button(node, player, index);
                        Action::Button { player, asset, target }
                    }
                    _ => Action::Return(9),
                }
            }
            Handler::Sound => {
                // Commit the command with this slot. The output sink runs
                // after the borrow and before resolving the next effect.
                if let Some(sound) = records.sound_handle(e.sound_id) {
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
                .and_then(|media| records.sound_handle(e.sound_id).map(|sound| Action::UnitSound(media, sound)))
                .unwrap_or(Action::Return(9)),
            Handler::ConvertUnits => Action::Convert,
        };
        PreparedStep { step: self, context, action }
    }
}

/// `EETechCaptureUpgrade`'s block: its size, then the record's bytes before `is_initialized`, with zeroes for the
/// two media counts it had.
pub fn upgrade_bytes(f: &EeUnitsUnitClassUpgradeFields) -> Vec<u8> {
    // Serialize EeUnitsUnitClassUpgradeFields up to is_initialized in the original's layout (32-bit long,
    // little-endian, 0xE4 = 228 bytes) layout expected by golden_cpp.txt.
    let mut out = Vec::with_capacity(4 + 228);
    out.extend_from_slice(&228u32.to_le_bytes());
    for v in [
        f.area_effect_scale,
        f.conversion_resistance,
        f.conversion_rate,
        f.cost_scale,
        f.build_time_scale,
        f.scale,
        f.range,
        f.area_effect,
        f.line_of_sight,
        f.acceleration,
        f.max_velocity,
        f.angular_acceleration,
        f.max_angular_velocity,
        f.turret_max_angular_velocity,
        f.bc,
        f.launch_speed,
        f.inverse_acceleration,
        f.inverse_angular_acceleration,
        f.inverse_max_angular_velocity,
        f.inverse_max_velocity,
        f.inverse_turret_max_angular_velocity,
        f.attack,
        f.leadership,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in f.armor {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.camera_focus.to_le_bytes());
    for v in f.area_effect_templates {
        out.extend_from_slice(&v.raw().to_le_bytes());
    }
    out.extend_from_slice(&f.wonder_unit_set.to_le_bytes());
    for v in f.gather_times {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for v in [
        f.power_regeneration,
        f.flight_time,
        f.work_rate,
        f.reload_time,
        f.max_object_carry,
        f.repair_rate,
        f.max_hit_points,
        f.power,
        f.carry_amount,
        f.healing_points,
        0, // the media count
        0, // the button count
        f.regeneration,
    ] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(&f.terrain_mask.to_le_bytes());
    out.extend_from_slice(&[
        u8::from(f.can_fire_over_walls),
        u8::from(f.builds_on_elevation),
        u8::from(f.converts_buildings),
        u8::from(f.converts_priests),
    ]);
    debug_assert_eq!(out.len(), 4 + 228);
    out
}

/// `EEEvent::Trigger` over a host.
pub fn trigger<H: EvHost + ?Sized>(
    h: &mut H,
    event: i32,
    index: i32,
    id: TechnologyId,
    player: Option<PlayerHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> i32 {
    let mut actor = EventActor { player_index: index, player, unit, unit_number: -1 };
    let key = EventKey { event, id };
    let first = h.edit_event(|edit| edit.slot(&mut actor, key, 0), sim_world);
    Ev { h }.trigger(key, actor, first, sim_world)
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
            None => world.tech().tree_fields(tree).player_index,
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
            v.unit_type.raw().into(),
            v.hit_points,
            // the record keeps the four facts as bits
            i32::from(v.complex) | i32::from(v.built) << 1 | i32::from(v.on_tile) << 2 | i32::from(v.carried) << 3,
            v.flight_time,
            i32::from(applies),
            value,
        ]);
    }
    fn unit_walk(&mut self, record: WalkRecord) {
        self.unit_steps.commit(&self.recording, record.fields());
    }
    fn rescale(&mut self, unit: SavedUnitId, value: RescaledValue) {
        crate::tech::capture_rec::capture_rescale(&self.recording, unit, value);
    }
    fn units_of_type(&mut self, unit_type: ClassId, index: i32, sim_world: &crate::World) -> Vec<UnitHandle> {
        crate::units::uu_direct::player_units_of_type(self.scene.owner(), unit_type, index, sim_world)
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
        id: TechnologyId,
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
    id: TechnologyId,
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
    unit_type: ClassId,
    epoch: i32,
    sim_world: &mut crate::World,
) {
    let class = sim_world.class(unit_type).map(EventClass::from);
    let media = class.and_then(|class| EventMedia::of(sim_world, player, class, None, Some(epoch)));
    if let Some(media) = media.filter(|m| m.model.is_some() && m.model != m.old_model) {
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
