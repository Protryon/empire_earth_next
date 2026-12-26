//! TEST ONLY: the scenario manager's capture records (ee/EEScenarioCapture.h; tools/sim_capture.py --profile
//! scenario), built from typed snapshots and the manager's scenario store. The record order and widths
//! follow EEScenarioCapture.cpp (golden_cpp_scenario.txt).
//!
//! The records: SMCE (a condition's Evaluate), SMTE (a trigger's), SMOB (an object's), SMCP (a player choice), SMAR
//! (an area query), SMEX and SMEW (an effect's run and its world after), SMSV (the manager's saved bytes), SMUP (a
//! trigger round), SMPA (Set Player Attribute), SMTK (a message's tokens), SMFP (a placement), SMCU (a unit's or a
//! class's change). Reads only: nothing here changes the game (the out-of-synch sum's last value is restored as the
//! C++ did).

use super::condition::PlayerCapture;
use super::effect_types::AttributeChange;
use super::player::SetAttribute;
use super::store::{self, ScenarioLists, ScenarioManager};
use crate::app::capture_record::{fnv, Record, FNV_BASIS};
use crate::ids::ClassId;
use crate::ids::PlayerId;
use crate::ids::SavedUnitId;
use crate::ids::{ScenarioElementId, ScenarioManagerId, UnitHandle};
use crate::save_versions::SaveVersion;
use crate::world::stats_fields::EeUnitsUnitClassUpgradeFields;
use ee_base::fs::{spec::MemoryFile, MemoryBuffer};

use super::world_views::{capture_player, capture_unit};

use super::lists::ScenarioElementKind;
use super::unit_change::UnitIdentity;

#[derive(Clone, Copy, Default)]
pub struct CaptureClock {
    pub time: f32,
    pub speed: f32,
    pub running: bool,
    pub cinematic: bool,
    pub weather: bool,
}

pub(super) fn capture_area(
    lists: &ScenarioLists<'_>,
    area: ScenarioElementId,
) -> Option<super::area_fields::EeScenarioAreaFields> {
    Some(lists.by_id(area)?.as_area()?.fields)
}

/// A typed save target keeps manager, element and player IDs distinct.
#[derive(Clone, Copy)]
pub enum CaptureSave {
    Element(ScenarioElementKind, ScenarioElementId),
    Manager(ScenarioManagerId),
    Groups(crate::ids::PlayerHandle),
}

/// One detached sample of scene fields used together by capture records.
pub struct CaptureScene {
    pub manager: Option<ScenarioManagerId>,
    pub cinematic: bool,
}

/// In-memory stream operations run on the borrowed world. No host callbacks
/// are needed until the complete record is delivered.
pub trait CaptureFiles {
    /// The default capture file starts with one 1000-byte block and doubles.
    fn new_file(&mut self) -> MemoryFile {
        MemoryFile::new(MemoryBuffer::new(1000, true, 1))
    }

    fn save_file(
        &mut self,
        world: &mut crate::World,
        target: CaptureSave,
        file: &mut MemoryFile,
        version: SaveVersion,
    ) -> i64;

    fn finish_file(&mut self, file: MemoryFile) {
        drop(file);
    }
}

/// The world as the records read it.
pub(super) trait CaptureWorld {
    type Files: CaptureFiles;
    /// Snapshots and saved bytes always use the same world and serializer.
    fn source(&mut self) -> (super::world_views::ScenarioContext<'_>, &mut Self::Files);

    /// Deliver the complete record to this world's capture stream.
    fn commit(&mut self, record: Record);

    /// A standalone trace has no active camera path.
    fn commit_effect(&mut self, mut record: Record, _sim_world: &mut crate::World) {
        record.u32(0);
        record.u32(0);
        self.commit(record);
    }

    fn seed(&mut self, sim_world: &crate::World) -> u32;
    fn scene(&mut self, sim_world: &crate::World) -> CaptureScene;
    fn player_count(&mut self, sim_world: &crate::World) -> usize;
}

/// SMOB's units before (`EESMCaptureObjectState`): their count and FNV-1a, the seed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioCapObjectBefore {
    pub count: u32,
    pub hash: u64,
    pub seed: u32,
}

/// SMTE's trigger state before (`EESMCaptureTriggerState`): on, fired, the condition start time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeScenarioCapTriggerBefore {
    pub is_on: bool,
    pub has_fired: bool,
    pub start: u32,
}

/// Choices and area queries inside an object evaluation are covered by
/// SMOB. Nested evaluations inherit this scope from the scenario call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum CaptureScope {
    #[default]
    Scenario,
    Object,
}

const fn tag(name: &[u8; 4]) -> u32 {
    u32::from_le_bytes(*name)
}

fn b(v: bool) -> u32 {
    v as u32
}

/// A record over a world: the reads' shorthands.
struct R<'w, W: CaptureWorld> {
    w: &'w mut W,
    r: Record,
}

impl<'w, W: CaptureWorld> R<'w, W> {
    fn new(w: &'w mut W, name: &[u8; 4]) -> Self {
        R { w, r: Record::payload(tag(name)) }
    }
    fn seed(&mut self, sim_world: &crate::World) -> u32 {
        self.w.seed(sim_world)
    }
    fn u32(&mut self, v: u32) {
        self.r.u32(v);
    }
    fn i32(&mut self, v: i32) {
        self.r.i32(v);
    }
    fn f32(&mut self, v: f32) {
        self.r.f32(v);
    }
    fn u64(&mut self, v: u64) {
        self.r.u64(v);
    }
    fn commit(self) {
        self.w.commit(self.r);
    }
    fn manager(&mut self, sim_world: &crate::World) -> Option<ScenarioManagerId> {
        self.w.scene(sim_world).manager
    }
    fn serialize<T>(
        &mut self,
        version: SaveVersion,
        write: impl FnOnce(&mut Archive<'_, W::Files>) -> T,
        sim_world: &mut crate::World,
    ) -> T {
        let (scene, files) = self.w.source();
        scene.edit(|mut edit| write(&mut edit.archive(files, version, &mut self.r)), sim_world)
    }
}

pub(super) struct Archive<'a, F> {
    world: &'a mut crate::World,
    files: &'a mut F,
    version: SaveVersion,
    record: &'a mut Record,
}

impl<'a, F: CaptureFiles> Archive<'a, F> {
    pub(super) fn new(
        world: &'a mut crate::World,
        files: &'a mut F,
        version: SaveVersion,
        record: &'a mut Record,
    ) -> Self {
        Self { world, files, version, record }
    }

    fn effect(&mut self, effect: ScenarioElementId) -> super::fields::EeScenarioEffectFields {
        let fields =
            self.world.scenario().element(effect).and_then(|e| e.as_effect()).map(|e| e.fields).unwrap_or_default();
        self.record.u32(fields.id);
        self.save(CaptureSave::Element(ScenarioElementKind::Effects, effect));
        fields
    }

    fn finish(&mut self, result: i64, file: MemoryFile) {
        let hash = fnv(FNV_BASIS, file.state().contents());
        self.files.finish_file(file);
        self.record.i32(result as i32);
        self.record.u64(hash);
    }

    fn save(&mut self, target: CaptureSave) {
        let mut file = self.files.new_file();
        let result = self.files.save_file(self.world, target, &mut file, self.version);
        self.finish(result, file);
    }

    fn saved_list(&mut self, manager: ScenarioManagerId, list: ScenarioElementKind) {
        // Freeze only the bound. Each save may change the remaining slots.
        let n = self.world.scenario().manager(manager).map_or(0, |m| m.lists.list(list).len());
        self.record.u32(n as u32);
        let kind = if list == ScenarioElementKind::Pending { ScenarioElementKind::Effects } else { list };
        let mut file = self.files.new_file();
        let mut result = 0;
        for i in 0..n {
            let slot = self.world.scenario().manager(manager).and_then(|m| m.lists.list(list).get(i).copied());
            if let Some(id) = slot {
                result = self.files.save_file(self.world, CaptureSave::Element(kind, id), &mut file, self.version);
                if result != 0 {
                    break;
                }
            }
        }
        self.finish(result, file);
    }

    fn manager(&mut self, manager: ScenarioManagerId) {
        for list in ScenarioElementKind::EDITABLE {
            self.saved_list(manager, list);
        }
        self.saved_list(manager, ScenarioElementKind::Pending);
        self.save(CaptureSave::Manager(manager));
    }

    fn player(&mut self, player: crate::ids::PlayerHandle) {
        let state = capture_player(self.world, Some(player), 0);
        for v in state.resources {
            self.record.i32(v);
        }
        self.record.i32(state.share);
        self.record.i32(state.difficulty);
        for v in state.variables.into_iter().chain(state.tributes) {
            self.record.u32(v);
        }
        self.record.i32(state.mining);
        self.save(CaptureSave::Groups(player));
    }
}

/// Build a complete record from one generation of the scenario. The sink
/// runs only after releasing the lists. Saves and checksums can re-enter
/// the simulation, so their records have separate phases below.
fn emit(
    w: &mut impl CaptureWorld,
    name: &[u8; 4],
    manager: Option<ScenarioManagerId>,
    write: impl FnOnce(&mut Record, &ScenarioLists<'_>),
    sim_world: &crate::World,
) {
    let mut record = R::new(w, name);
    let (scene, _) = record.w.source();
    scene.records(|records| write(&mut record.r, &records.capture_lists(manager)), sim_world);
    record.commit();
}

fn index_of(lists: &ScenarioLists<'_>, kind: ScenarioElementKind, id: Option<ScenarioElementId>) -> i32 {
    id.and_then(|id| lists.index_of(kind, id)).map_or(-1, |i| i as i32)
}

fn timed(r: &mut Record, m: Option<&ScenarioManager>) {
    let entries = m.map_or(&[][..], |m| m.timed.entries.as_slice());
    r.u32(entries.len() as u32);
    for e in entries {
        r.u32(e.effect_index);
        r.u32(e.time);
        r.u32(b(e.is_in_cinematic) | (b(e.has_run) << 1));
    }
}

/// SMCE: a condition's Evaluate.
pub(super) fn condition<W: CaptureWorld>(
    w: &mut W,
    condition: ScenarioElementId,
    result: bool,
    seed: u32,
    sim_world: &crate::World,
) {
    let m = w.scene(sim_world).manager;
    let now = w.seed(sim_world);
    emit(
        w,
        b"SMCE",
        m,
        |r, lists| {
            let condition = lists.by_id(condition).and_then(|element| element.as_condition());
            let c = condition.map(|c| c.fields).unwrap_or_default();
            for v in [c.id, c.kind, c.operator, c.difficulty, c.diplomacy, c.attribute, c.other_attribute] {
                r.u32(v);
            }
            r.i32(c.technology);
            for v in [c.amount, c.object_index, c.player, c.other_player, c.min_time, c.max_time, c.hour, c.trigger] {
                r.u32(v);
            }
            r.u32(
                b(c.is_trigger_on)
                    | (b(c.has_trigger_fired) << 1)
                    | (b(c.uses_difficulty) << 2)
                    | (b(c.uses_elapsed_time) << 3)
                    | (b(c.uses_hour) << 4)
                    | (b(c.uses_player_attribute) << 5),
            );
            r.u64(condition.map_or(FNV_BASIS, |c| fnv(FNV_BASIS, c.chat_text.bytes())));
            let manager = lists.manager();
            r.u64(if m.is_none() {
                0
            } else {
                manager.map_or(FNV_BASIS, |m| fnv(FNV_BASIS, m.data.last_chat_text.bytes()))
            });
            r.f32(manager.map_or(0., |m| m.fields.time));
            r.u32(seed);
            r.u32(now);
            r.u32(b(result));
        },
        sim_world,
    );
}

/// The trigger's state before its Evaluate.
pub(crate) fn trigger_before_in(
    store: &store::ScenarioStore,
    trigger: ScenarioElementId,
) -> EeScenarioCapTriggerBefore {
    let t = store.element(trigger).and_then(|e| e.as_trigger()).map(|t| t.fields).unwrap_or_default();
    EeScenarioCapTriggerBefore { is_on: t.is_on, has_fired: t.has_fired, start: t.condition_start_time }
}

/// Only pre-evaluation inputs cross the condition callbacks.
pub(super) struct TriggerCapture {
    pub id: ScenarioElementId,
    pub before: EeScenarioCapTriggerBefore,
    pub time: f32,
    pub seed: u32,
}

impl TriggerCapture {
    pub(super) fn record(
        self,
        store: &store::ScenarioStore,
        manager: Option<ScenarioManagerId>,
        cinematic: bool,
        now: u32,
    ) -> Record {
        let Self { id, before, time, seed } = self;
        let lists = ScenarioLists::new(store, manager);
        let mut r = Record::payload(tag(b"SMTE"));
        let trigger = lists.by_id(id).and_then(|e| e.as_trigger());
        let t = trigger.map(|t| t.fields).unwrap_or_default();
        r.u32(t.id);
        r.u32(b(before.is_on) | (b(before.has_fired) << 1));
        r.u32(before.start);
        r.f32(time);
        r.u32(t.condition_duration);
        r.u32(b(t.is_looping) | (b(t.is_in_cinematic) << 1) | (b(cinematic) << 2));

        let (conditions, effects) =
            trigger.map(|t| (t.conditions.items.len(), t.effects.items.len())).unwrap_or_default();
        r.u32(conditions as u32);
        r.u32(effects as u32);
        r.u32(b(t.is_on) | (b(t.has_fired) << 1));
        r.u32(t.condition_start_time);
        r.u32(seed);
        r.u32(now);
        if manager.is_some() {
            timed(&mut r, lists.manager());
        }
        r
    }
}

/// Hash IDs in place before releasing the object.
fn object_units(ids: &[u32]) -> (u32, u64) {
    (ids.len() as u32, ids.iter().fold(FNV_BASIS, |hash, id| fnv(hash, &id.to_le_bytes())))
}

/// SMOB's state before an object's Evaluate.
pub(super) fn object_before(units: &[u32], seed: u32) -> EeScenarioCapObjectBefore {
    let (count, hash) = object_units(units);
    EeScenarioCapObjectBefore { count, hash, seed }
}

/// SMOB: an object's Evaluate.
pub(super) fn object_end<W: CaptureWorld>(
    w: &mut W,
    object: ScenarioElementId,
    include_dead: bool,
    result: bool,
    before: &EeScenarioCapObjectBefore,
    sim_world: &crate::World,
) {
    let manager = w.scene(sim_world).manager;
    let now = w.seed(sim_world);
    emit(
        w,
        b"SMOB",
        manager,
        |r, lists| {
            r.i32(index_of(lists, ScenarioElementKind::Objects, Some(object)));
            let object = lists.object_by_id(object);
            let o = object.map(|o| o.fields).unwrap_or_default();
            for v in [
                o.l64,
                o.owner,
                o.family,
                o.class,
                o.min_count,
                o.max_count,
                o.area,
                o.near_mode,
                o.near_object,
                o.parent,
                o.attribute,
                o.attribute_min,
                o.attribute_max,
                o.visible_by_player,
                o.state,
                o.selected_by_player,
                o.in_area_check,
                o.near_check,
                o.has_attribute_check,
                o.visible_by_check,
                o.has_state_check,
                o.selected_by_check,
            ] {
                r.u32(v);
            }
            r.u32(b(o.is_attribute_percent) | (b(include_dead) << 1));
            r.u32(before.count);
            r.u64(before.hash);
            r.u32(before.seed);
            r.u32(b(result));
            let (count, hash) = object.map_or((0, FNV_BASIS), |o| object_units(&o.units.items));
            r.u32(count);
            r.u64(hash);
            r.u32(b(o.is_select_on_map) | (b(o.is_dynamic) << 1));
            r.u32(now);
        },
        sim_world,
    );
}

/// SMCP distinguishes no player list from an explicitly empty list.
pub(super) fn players<W: CaptureWorld>(
    w: &mut W,
    scope: CaptureScope,
    record: PlayerCapture<'_>,
    sim_world: &crate::World,
) {
    let PlayerCapture { reference, single, chosen, players, seed } = record;
    if scope == CaptureScope::Object {
        return;
    }
    let mut r = R::new(w, b"SMCP");
    r.u32(reference.0);
    r.u32(b(single));
    r.i32(chosen.map_or(-1, |player| player.raw().into()));
    if let Some(players) = players {
        r.u32(players.len() as u32);
        for &player in players {
            r.i32(player.raw().into());
        }
    } else {
        r.u32(0xffff_ffff);
    }
    let n = r.w.player_count(sim_world);
    r.u32(n as u32);
    r.u32(seed);
    let now = r.seed(sim_world);
    r.u32(now);
    r.commit();
}

pub(super) enum AreaResult {
    Unit { id: i32, hit: bool },
    Tile { x: i32, y: i32, hit: bool },
    Center(i32, i32),
    Tiles { time: i32, count: usize, hash: u64 },
}

/// SMAR belongs to the same world generation as the query. Return its
/// bytes to the caller for delivery after releasing the terrain and area.
pub(super) fn area(
    scope: CaptureScope,
    lists: &ScenarioLists<'_>,
    id: ScenarioElementId,
    result: AreaResult,
) -> Option<Record> {
    if scope == CaptureScope::Object {
        return None;
    }
    let (kind, values, hash) = match result {
        AreaResult::Unit { id, hit } => (0, [id, 0, i32::from(hit), 0], 0),
        AreaResult::Tile { x, y, hit } => (1, [x, y, i32::from(hit), 0], 0),
        AreaResult::Center(x, y) => (2, [0, 0, x, y], 0),
        AreaResult::Tiles { time, count, hash } => (3, [time, 0, count as i32, 0], hash),
    };
    let mut r = Record::payload(tag(b"SMAR"));
    r.i32(kind);
    r.i32(lists.index_of(ScenarioElementKind::Areas, id).map_or(-1, |i| i as i32));
    let f = capture_area(lists, id).unwrap_or_default();
    r.u32(f.id);
    r.u32(f.select_mode);
    r.i32(f.anchor.x);
    r.i32(f.anchor.y);
    for v in [f.rect.left, f.rect.top, f.rect.right, f.rect.bottom] {
        r.f32(v);
    }
    for v in values {
        r.i32(v);
    }
    r.u64(hash);
    Some(r)
}

/// SMEX: an effect's run, then SMEW (its world after).
pub(super) fn effect<W: CaptureWorld>(
    w: &mut W,
    effect: ScenarioElementId,
    cinematic: bool,
    seed: u32,
    version: SaveVersion,
    sim_world: &mut crate::World,
) {
    let scene = w.scene(sim_world);
    let now = w.seed(sim_world);
    emit(
        w,
        b"SMEX",
        scene.manager,
        |r, lists| {
            let e = lists.by_id(effect).and_then(|element| element.as_effect()).map(|e| e.fields).unwrap_or_default();
            for v in [
                e.id,
                e.kind,
                e.ai_action,
                e.media_action,
                e.player_action,
                e.object_action,
                e.game_action,
                e.object,
                e.player,
            ] {
                r.u32(v);
            }
            r.u32(b(cinematic));
            r.u32(seed);
            r.u32(now);
            r.i32(lists.manager().map_or(0, |m| m.fields.game_result));
            r.u32(b(scene.cinematic));
            if scene.manager.is_some() {
                timed(r, lists.manager());
            }
        },
        sim_world,
    );
    effect_world(w, effect, version, sim_world);
}

/// A unit of an effect's objects as SMEW reads it: its checksum and the state the effects write.
fn effect_unit(r: &mut Record, world: &crate::World, id: u32) {
    let unit = crate::units::uu_cases::world_unit_in(world, id);
    r.u32(id);
    r.u32(b(unit.is_some()));
    let Some(unit) = unit else { return };
    let state = checked_unit(r, world, Some(unit));
    let index = state
        .complex
        .as_ref()
        .and_then(|c| world.data.behavior_index(c.behavior as usize))
        .map_or(-1, |index| index as i32);
    r.i32(state.player);
    r.i32(state.hp);
    r.i32(state.x);
    r.i32(state.y);
    r.u32(b(state.tile));
    r.u64(fnv(FNV_BASIS, &state.name));
    r.u32(b(state.complex.is_some()));
    let Some(c) = state.complex else { return };
    r.u32(c.command as u32);
    r.i32(c.goal_kind);
    r.u32(c.queues.len() as u32);
    for q in c.queues {
        r.u32(q.len() as u32);
        for goal in q {
            r.i32(goal);
        }
    }
    r.u32(c.flags);
    r.i32(index);
    r.i32(c.container);
    r.i32(c.flight as i32);
    r.i32(c.ammunition as i32);
    r.u32(c.cargo);
    for v in c.location.into_iter().flatten() {
        r.f32(v);
    }
}

fn checked_unit(r: &mut Record, world: &crate::World, unit: Option<UnitHandle>) -> super::world_views::CaptureUnit {
    r.u32(crate::units::cu_life::tile_physics_checksum(world, unit));
    capture_unit(world, unit)
}

/// The full physics checksum callback has returned. SMEW requests only the
/// tile and physics sums for individual units, so this walk has no callbacks.
fn effect_units(
    r: &mut Record,
    world: &crate::World,
    lists: &ScenarioLists<'_>,
    e: &super::fields::EeScenarioEffectFields,
) {
    use std::ops::ControlFlow;
    let (mut units, mut count) = (0u32, 0u32);
    let mut previous = None;
    let cp = loop {
        match super::world_views::capture_placed_after(world, previous) {
            ControlFlow::Continue(unit) => {
                units = units.wrapping_add(crate::units::cu_life::tile_physics_checksum(world, Some(unit)));
                count = count.wrapping_add(1);
                previous = Some(unit);
            }
            ControlFlow::Break(sum) => break sum,
        }
    };
    r.u32(count);
    r.u32(units);
    r.u32(cp);
    let objects = lists.list(ScenarioElementKind::Objects);
    for index in [e.object, e.task_object, e.place_object, e.target_object, e.location_object] {
        let Some(&id) = objects.get(index as usize) else {
            r.u32(u32::MAX);
            continue;
        };
        let ids = lists.object_by_id(id).map(|o| o.units.items.as_slice()).unwrap_or_default();
        r.u32(ids.len() as u32);
        for &id in ids {
            effect_unit(r, world, id);
        }
    }
}

/// SMEW: an effect's world after its run.
pub(super) fn effect_world<W: CaptureWorld>(
    w: &mut W,
    effect: ScenarioElementId,
    version: SaveVersion,
    sim_world: &mut crate::World,
) {
    let m = w.scene(sim_world).manager;
    if m.is_none() {
        return;
    }
    let mut r = R::new(w, b"SMEW");
    let (scene, files) = r.w.source();
    let mut saved = None;
    let clock = loop {
        let result = scene.edit(
            |mut edit| {
                let fields = match saved.take() {
                    Some(fields) => fields,
                    None => {
                        let archive = &mut edit.archive(files, version, &mut r.r);
                        let fields = archive.effect(effect);
                        // A queued output may change the world before the checksum.
                        if archive.world.has_outputs() {
                            saved = Some(fields);
                            return None;
                        }
                        fields
                    }
                };
                Some(edit.snapshot().capture_effect(m, &mut r.r, &fields, scene))
            },
            sim_world,
        );
        if let Some(clock) = result {
            break clock;
        }
    };
    r.f32(clock.time);
    r.f32(clock.speed);
    r.u32(b(clock.running) | (b(clock.cinematic) << 1) | (b(clock.weather) << 2));
    r.w.commit_effect(r.r, sim_world);
}

/// SMEW always serializes these sections in one generation of the world.
pub(super) fn effect_tail(
    record: &mut Record,
    world: &crate::World,
    lists: &ScenarioLists<'_>,
    effect: &super::fields::EeScenarioEffectFields,
    players: &[Option<crate::ids::PlayerHandle>],
) {
    effect_units(record, world, lists, effect);
    effect_players(record, world, players);
    effect_manager(record, lists);
}

/// The roster and groups belong to the same generation as the manager tail.
fn effect_players(r: &mut Record, world: &crate::World, players: &[Option<crate::ids::PlayerHandle>]) {
    r.u32(players.len() as u32);
    for &player in players {
        r.u32(b(player.is_some()));
        if player.is_none() {
            continue;
        }

        let state = capture_player(world, player, players.len());
        r.u32(state.result);
        r.u32(b(state.sees_all) | (b(state.observer) << 1));
        for enemy in state.enemies {
            r.i32(enemy);
        }
        let groups =
            world.player_by_handle(player).and_then(|p| p.group_lists.as_ref()).expect("live player for group lists");
        r.u32(groups.pending.len() as u32);
        r.u32(groups.running.len() as u32);
        r.u32(state.patrols);
        r.u32(state.available);
        r.u32(state.maximum);
        r.u32(b(state.favorites.is_some()));
        if let Some(types) = state.favorites {
            for value in types {
                r.u32(value);
            }
        }
    }
}

/// The three media sections are written in hints, instructions, history order.
fn effect_manager(r: &mut Record, lists: &ScenarioLists<'_>) {
    if let Some(manager) = lists.manager() {
        let media = &manager.media_strings;
        for text in [&media.hints, &media.instructions, &media.history] {
            r.u64(fnv(FNV_BASIS, text.bytes()));
        }
        r.u32(manager.messages.items.len() as u32);
    } else {
        for _ in 0..3 {
            r.u64(FNV_BASIS);
        }
        r.u32(0);
    }
    r.u32(lists.list(ScenarioElementKind::Pending).len() as u32);
    triggers_state(r, lists, true);
}

fn triggers_state(r: &mut Record, lists: &ScenarioLists<'_>, start: bool) {
    let triggers = lists.list(ScenarioElementKind::Triggers);
    r.u32(triggers.len() as u32);
    for &id in triggers {
        let f = lists.by_id(id).and_then(|e| e.as_trigger()).map(|t| t.fields).unwrap_or_default();
        let mut v = b(f.is_on) | (b(f.has_fired) << 1);
        if start {
            v |= f.condition_start_time << 2;
        }
        r.u32(v);
    }
}

/// SMSV after loading. Serialize with the world that decoded the manager,
/// then deliver the detached record after the loader releases that world.
pub(super) fn loaded_in(
    world: &mut crate::World,
    files: &mut impl CaptureFiles,
    manager: ScenarioManagerId,
    result: i32,
    version: SaveVersion,
) -> Record {
    let mut record = Record::for_recording(tag(b"SMSV"), world.shared.recording.clone());
    record.i32(0);
    record.i32(result);
    Archive { world, files, version, record: &mut record }.manager(manager);
    record
}

/// A final trigger record precedes the optional manager save and round record.
#[derive(Default)]
pub struct RoundRecords {
    pub(super) trigger: Option<Record>,
    save: Option<Record>,
    round: Option<Record>,
}

impl RoundRecords {
    #[cfg(not(test))]
    pub(super) fn is_empty(&self) -> bool {
        self.trigger.is_none() && self.save.is_none() && self.round.is_none()
    }

    pub fn publish(self, recording: &crate::app::capture::Recording) {
        for record in self.into_records() {
            recording.commit(record.tag, &record.data);
        }
    }

    fn into_records(self) -> impl Iterator<Item = Record> {
        self.trigger.into_iter().chain(self.save).chain(self.round)
    }
}

fn round_save_in(
    world: &mut crate::World,
    files: &mut impl CaptureFiles,
    manager: ScenarioManagerId,
    version: SaveVersion,
) -> Record {
    let mut record = Record::payload(tag(b"SMSV"));
    record.i32(1);
    record.i32(0);
    Archive { world, files, version, record: &mut record }.manager(manager);
    record
}

/// The last scheduler step has already removed completed effects and
/// cleared chat. Format both records before releasing that manager.
pub(super) fn round_in(
    world: &mut crate::World,
    files: &mut impl CaptureFiles,
    manager: ScenarioManagerId,
    header: Option<crate::world::view::Header>,
    version: SaveVersion,
) -> RoundRecords {
    let rounds = world.scenario_mut().next_capture_round();
    let save = rounds.is_multiple_of(120).then(|| round_save_in(world, files, manager, version));
    let cinematic = header.is_some_and(|header| header.of(world).in_cinematic());
    let now = world.gameplay_seed();
    let mut round = Record::payload(tag(b"SMUP"));
    let lists = ScenarioLists::new(world.scenario(), Some(manager));
    let manager = lists.manager();
    let f = manager.map(|m| m.fields).unwrap_or_default();
    round.f32(f.time);
    round.f32(f.trigger_timer);
    // Only a human-playing tick can finish a trigger round.
    round.u32(
        1 | (b(cinematic) << 1)
            | (b(f.is_moving_camera) << 2)
            | (b(f.showing_dialog.is_some()) << 3)
            | (b(f.is_ending_cinematic) << 4),
    );
    triggers_state(&mut round, &lists, false);
    timed(&mut round, manager);
    round.u32(manager.map_or(0, |m| m.messages.items.len() as u32));
    round.i32(f.game_result);
    round.u32(now);
    RoundRecords { trigger: None, save, round: Some(round) }
}

/// SMPA: a Set Player Attribute (`player` an index into `players`).
pub(super) fn player_attribute<W: CaptureWorld>(
    w: &mut W,
    player: PlayerId,
    request: SetAttribute,
    seed: u32,
    version: SaveVersion,
    sim_world: &mut crate::World,
) {
    let mut r = R::new(w, b"SMPA");
    r.i32(player.raw().into());
    r.u32(request.attribute);
    r.i32(request.mode);
    r.i32(request.amount);
    r.u32(seed);
    let now = r.seed(sim_world);
    r.u32(now);
    let slot = r.w.source().0.roster_slot(player, sim_world);
    if let Some(slot) = slot {
        r.serialize(
            version,
            |archive| {
                let p = slot.resolve(archive.world);
                archive.record.u32(u32::from(p.is_some()));
                if let Some(p) = p {
                    archive.player(p);
                }
            },
            sim_world,
        );
    } else {
        r.u32(0);
    }
    // Group serialization can reenter. Sample the current pending list afterwards.
    if let Some(manager) = r.manager(sim_world) {
        r.serialize(version, |archive| archive.saved_list(manager, ScenarioElementKind::Pending), sim_world);
    }
    r.commit();
}

/// SMTK: a message's tokens expanded.
pub(super) fn tokens<W: CaptureWorld>(w: &mut W, text: &[u8], result: &[u8], seed: u32, sim_world: &crate::World) {
    let mut r = R::new(w, b"SMTK");
    r.u64(fnv(FNV_BASIS, text));
    r.u64(fnv(FNV_BASIS, result));
    r.u32(seed);
    let now = r.seed(sim_world);
    r.u32(now);
    r.commit();
}

/// SMFP: a placement.
#[allow(clippy::too_many_arguments)]
pub(super) fn placement<W: CaptureWorld>(
    w: &mut W,
    object: ScenarioElementId,
    unit_type: ClassId,
    random: bool,
    result: bool,
    [x, y]: [f32; 2],
    seed: u32,
    sim_world: &crate::World,
) {
    let manager = w.scene(sim_world).manager;
    let now = w.seed(sim_world);
    emit(
        w,
        b"SMFP",
        manager,
        |r, lists| {
            r.i32(index_of(lists, ScenarioElementKind::Objects, Some(object)));
            r.u32(unit_type.raw().into());
            r.u32(b(random) | (b(result) << 1));
            r.f32(x);
            r.f32(y);
            r.u32(seed);
            r.u32(now);
        },
        sim_world,
    );
}

/// SMCU stores either the surviving unit or the affected player's class.
/// Class fields are resolved alongside the player and class ID.
#[derive(Clone, Copy)]
pub(super) enum ChangeTarget<'a> {
    Unit { saved: Option<SavedUnitId>, maximum: u32, random: bool },
    Class { player: Option<PlayerId>, unit_type: Option<ClassId>, upgrade: Option<&'a EeUnitsUnitClassUpgradeFields> },
}

impl ChangeTarget<'_> {
    /// SMCU has a common two-word prefix after the selector. The
    /// remaining five words have different meanings for units and classes.
    fn write_arguments(self, r: &mut Record, change: AttributeChange) {
        r.i32(i32::from(matches!(self, Self::Class { .. })));
        r.u32(change.attribute);
        r.i32(i32::from(change.percent));
        match self {
            Self::Unit { saved, maximum, random } => {
                r.i32(SavedUnitId::to_record(saved));
                r.i32(change.amount);
                r.u32(maximum);
                r.i32(i32::from(random));
                r.i32(change.mode);
            }
            Self::Class { player, unit_type, .. } => {
                r.i32(player.map_or(-1, |player| player.raw().into()));
                r.i32(unit_type.map_or(-1, |ty| ty.raw() as i32));
                r.i32(change.amount);
                r.i32(change.mode);
                r.i32(0);
            }
        }
    }
}

pub(super) fn unit_change<W: CaptureWorld>(
    w: &mut W,
    target: ChangeTarget<'_>,
    change: AttributeChange,
    seed: u32,
    version: SaveVersion,
    sim_world: &mut crate::World,
) {
    let mut r = R::new(w, b"SMCU");
    target.write_arguments(&mut r.r, change);
    r.u32(seed);
    let now = r.seed(sim_world);
    r.u32(now);
    let unit = match target {
        ChangeTarget::Unit { saved: None, .. } => {
            r.u32(0);
            None
        }
        ChangeTarget::Unit { saved: Some(id), .. } => Some(crate::world::unit::UnitKey::PlayerBucket(id.raw())),
        ChangeTarget::Class { player, upgrade, .. } => {
            class_change(&mut r.r, player, upgrade);
            None
        }
    };
    let manager = r.manager(sim_world);
    if manager.is_some() || unit.is_some() {
        r.serialize(
            version,
            |archive| {
                if let Some(key) = unit {
                    // A kill or a callback may have removed or replaced the
                    // bucket entry. Resolve it with the fields being serialized.
                    let target = key.resolve(archive.world);
                    archive.record.u32(u32::from(target.is_some()));
                    if let Some((_, part)) = target {
                        let identity = UnitIdentity {
                            handle: part.key(),
                            saved: SavedUnitId::from_record(part.rts.unit_id as i32),
                        };
                        change_fields(archive.record, archive.world, identity);
                    }
                }
                if let Some(manager) = manager {
                    archive.saved_list(manager, ScenarioElementKind::Pending);
                }
            },
            sim_world,
        );
    }
    r.commit();
}

fn change_fields(r: &mut Record, world: &crate::World, identity: UnitIdentity) {
    r.i32(SavedUnitId::to_record(identity.saved));
    let state = checked_unit(r, world, identity.handle);
    r.i32(state.hp);
    r.i32(state.amount);
    r.i32(state.resource);
    r.u32(b(state.tile));
    r.u32(b(state.complex.is_some()));
    if let Some(c) = state.complex {
        r.u32(c.flight);
        r.u32(c.garrison);
        r.u32(c.ammunition);
        r.f32(c.scale);
        r.i32(c.reload);
        r.i32(c.power);
        r.i32(c.rotting);
        r.u32(b(c.built) | (b(c.paused) << 1));
        for v in c.variables {
            r.i32(v);
        }
        r.u32(c.command as u32);
        r.u32(c.queues.len() as u32);
        for queue in c.queues {
            r.u32(queue.len() as u32);
        }
    }
}

fn class_change(r: &mut Record, player: Option<PlayerId>, upgrade: Option<&EeUnitsUnitClassUpgradeFields>) {
    r.i32(player.map_or(-1, |player| player.raw().into()));
    r.u32(u32::from(upgrade.is_some()));
    if let Some(u) = upgrade {
        for a in u.armor {
            r.f32(a);
        }
        r.i32(u.reload_time);
        r.f32(u.attack);
        r.i32(u.work_rate);
        r.i32(u.flight_time);
        r.f32(u.leadership);
        r.i32(u.max_object_carry);
        r.i32(u.repair_rate);
        r.i32(u.max_hit_points);
        r.i32(u.carry_amount);
        r.i32(u.healing_points);
        r.f32(u.range);
        r.f32(u.line_of_sight);
        r.f32(u.max_velocity);
        r.i32(u.power);
        r.u32(b(u.is_initialized));
        r.f32(u.camera_focus);
    }
}

#[cfg(test)]
#[path = "sm_capture_tests.rs"]
mod tests;
