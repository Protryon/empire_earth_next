//! effect_obj.rs' tests: effects as Rust objects over a fake world (every call logged, in order): their references and
//! lifetime, the map's regions and the marching line's tiles, the base queues, the unit swaps, a repair, a save and
//! load round trip of a kind with no state of its own (the explosion's 2D parts), the render queues. The log is one per
//! test binary, so the tests share it behind a lock.

use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_state::Stop;
use ee_base::fs::MemoryBuffer;
use ee_sim::ids::PlayerId;
use std::sync::{Mutex, MutexGuard};

use super::*;
use crate::gfx::effect_game::{EffectVisibility, NoMedia};
use crate::gfx::effect_host::EffectHost;
use crate::gfx::effect_icon::IconHost;
use crate::gfx::effect_op::EffectStart;
use crate::gfx::effect_reads::tests::push_loaded;
use crate::gfx::effect_record::{own_mut, EffectState};
use crate::gfx::effects::EeGfxColor;
use crate::gfx::geffect_table::TestEffect;
use crate::gfx::gobj_media::LoadedGraphic;
use crate::renderer::model_store::ModelDrawState;

static LOCK: Mutex<()> = Mutex::new(());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn log(s: String) {
    LOG.lock().unwrap().push(s);
}

pub(crate) fn take() -> Vec<String> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

pub(crate) fn never() -> ! {
    panic!("an answer the tests do not reach");
}

pub trait MockEffectOwner: ee_sim::world::game_hooks::GameWorld {
    fn retain_effect_unit(&self, unit: Option<UnitHandle>, sim_world: &mut ee_sim::World) -> Option<UnitId>;
    fn release_effect_unit(&self, unit: Option<UnitHandle>, generation: Option<UnitId>, sim_world: &mut ee_sim::World);
    fn effect_unit_by_id(&self, id: u32) -> u64;
    fn restore_effect_unit(&self, id: u32, sim_world: &mut ee_sim::World) -> (Option<UnitHandle>, Option<UnitId>) {
        let unit = UnitHandle::from_u64(self.effect_unit_by_id(id));
        (unit, if unit.is_none() { None } else { self.retain_effect_unit(unit, sim_world) })
    }
}

pub(crate) struct MockUnits;
impl ee_sim::world::game_hooks::GameWorld for MockUnits {
    fn read(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&ee_sim::World)) {
        never()
    }
    fn write(&self, _: &'static std::panic::Location<'static>, _: &mut dyn FnMut(&mut ee_sim::World)) {
        never()
    }
}

impl MockEffectOwner for MockUnits {
    fn retain_effect_unit(&self, u: Option<UnitHandle>, _sim_world: &mut ee_sim::World) -> Option<UnitId> {
        let u = UnitHandle::opt_u64(u);
        log(format!("unit+ {u:x}"));
        Some(UnitId::from_parts(u as u32, 3))
    }
    fn release_effect_unit(&self, u: Option<UnitHandle>, _: Option<UnitId>, _sim_world: &mut ee_sim::World) {
        log(format!("unit- {:x}", UnitHandle::opt_u64(u)));
    }
    fn effect_unit_by_id(&self, id: u32) -> u64 {
        log(format!("unit? {id}"));
        if id == 7 {
            0
        } else {
            0x1000 + u64::from(id)
        }
    }
}
fn sound(n: usize) -> Option<SoundNode> {
    std::num::NonZeroUsize::new(n).map(SoundNode)
}

/// The side of [`world_with_a_map`]'s map.
const MAP_SIZE: i64 = 40;

/// A World whose current player 0 sees all of a map of 40 x 40 tiles in the regions of [`stage`]: water under x 9,
/// then dry land.
pub(crate) fn world_with_a_map() -> ee_sim::World {
    use ee_sim::world::game_hooks::GameSession;
    use ee_sim::world::view::PublishedWorld;
    let mut world = ee_sim::World::new();
    let mut map = Box::new(ee_sim::world::Map::new(1.0));
    map.rts.size = MAP_SIZE as _;
    let side = MAP_SIZE as usize;
    map.reserve_tiles(side * side);
    map.reset_grid(side * side);
    for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (x, y))) {
        let (index, _) = map.take_next_tile(if x < 9 { -1.0 } else { 1.0 }).unwrap();
        map.set_grid_slot(x, y, Some(index));
    }
    map.set_effect_regions(regions());
    let map = world.install_map(map);
    let mut player = Box::new(ee_sim::world::Player::new());
    player.rts.sees_all = true;
    let player = world.register_unplaced_player(player);
    let mut rts = ee_sim::records::EeRtsWorldFields { map: Some(map), num_players: 1, ..Default::default() };
    rts.players[0] = Some(player);
    let records = PublishedWorld::standalone(rts, Default::default(), Default::default(), Default::default());
    GameSession::publish(&mut world, records);
    world
}

/// Whether the current player sees the tiles of [`world_with_a_map`].
fn see_all(world: &mut ee_sim::World, sees: bool) {
    let player = world.rts_record.players[0].unwrap();
    world.player_by_handle_mut(player).unwrap().rts.sees_all = sees;
}

/// The unit a test's own number stands for.
fn unit(n: u64) -> Option<UnitHandle> {
    UnitHandle::from_u64(n)
}
/// The first regions of any owner: those of [`stage`].
fn regions() -> Option<EffectRegionsId> {
    Some(EffectRegionsId(std::num::NonZeroU32::MIN))
}

/// A graphics owner with regions of 4 x 4 regions of 10 tiles ([`regions`]).
pub(crate) fn stage() -> Arc<crate::renderer::system::Graphics> {
    let effects = LiveEffects::new(Box::new(LoggedGame));
    let graphics = Arc::new(crate::renderer::system::Graphics::new(crate::media::GameMedia {
        effects: Arc::new(effects),
        ..Default::default()
    }));
    let id = graphics.media().effects.create_regions(4, 10);
    assert_eq!(Some(id), regions());
    graphics
}

fn effects(graphics: &crate::renderer::system::Graphics) -> &LiveEffects {
    &graphics.media().effects
}
/// A game that logs the sounds it stops, and plays none.
pub(crate) struct LoggedGame;

impl EffectGame for LoggedGame {
    fn play_animation(
        &self,
        _: &Ge3DPoint,
        _: Option<GraphicObjectHandle>,
        _: Option<SoundNode>,
        _: u32,
        _: bool,
        _: &ee_sim::World,
    ) -> Option<SoundNode> {
        never()
    }
    fn play_sound(&self, _: u32) -> std::result::Result<Option<SoundNode>, NoMedia> {
        never()
    }
    fn set_sound_level(&self, _: SoundNode, _: f32, _: f32, _: f32) {
        never()
    }
    fn reference_sound(&self, _: SoundNode) {
        never()
    }
    fn dereference_sound(&self, _: SoundNode) {
        never()
    }
    fn stop_sound(&self, sound: SoundNode) {
        log(format!("sound- {:x}", sound.0));
    }
    fn visibility(&self) -> EffectVisibility {
        EffectVisibility { blood: true, battlefield: true }
    }
    fn screen(&self) -> usize {
        0
    }
    fn volcano_picture(&self, _: usize) -> std::result::Result<Vec<u32>, i32> {
        never()
    }
    fn terrain_color(&self, _: u32) -> EeGfxColor {
        never()
    }
    fn terrain_light(&self, _: u32) -> EeGfxColor {
        never()
    }
}

/// The lock, a fresh log, one graphic effect (id 42) and its graphic object.
pub(crate) fn setup() -> (MutexGuard<'static, ()>, TestEffect, Box<LoadedGraphic>) {
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    take();
    let o = Box::<LoadedGraphic>::default();
    let g = TestEffect::new(
        &ee_sim::world::game_hooks::test_shared().graphic_effects,
        ee_data::tables::EeDataGraphicEffectFields { id: 42, kind: 4, ..Default::default() },
        GraphicObjectHandle::from_raw(addr(&*o) as usize),
    );
    (guard, g, o)
}

/// `f` over the live effect.
fn fx<R>(e: EffectRef<'_>, f: impl FnOnce(&mut Effect) -> R) -> R {
    e.with(f)
}

/// The base queue of the effect (`in_view`: the 3D kinds' tests too).
fn base_queue(token: EffectScope<'_>, e: EffectRef<'_>, in_view: bool, sim_world: &ee_sim::World) -> OpResult {
    with_ask(e, EffectTask::Op(EffectOp::Queue), |ask, r| r.base.base_queue(token, ask, in_view, sim_world))
}

/// The effect's facts for an operation.
fn facts(token: EffectScope<'_>, e: EffectRef<'_>, op: EffectOp, sim_world: &ee_sim::World) -> EeGfxGraphicFacts {
    let tick = effect_world::tick(token, sim_world);
    fx(e, |o| {
        facts_at(token, o.head.graphic_effect, attached_unit(token, &o.head), o.record.base.kind, op, tick, sim_world)
    })
}

/// The effect queued on `queue` under `texture` (as its queue operation would).
fn queue_push(
    token: EffectScope<'_>,
    queue: EffectQueue,
    texture: Option<AnimatedTextureId>,
    e: EffectRef<'_>,
    sim_world: &ee_sim::World,
) {
    let g = facts(token, e, EffectOp::Queue, sim_world);
    fx(e, |o| queue_snapshot(token, e, o, g, vec![(queue, texture)], sim_world));
}

pub(crate) fn addr<T>(b: &T) -> u64 {
    std::ptr::from_ref(b).addr() as u64
}

#[test]
fn retired_effect_regions_cannot_address_the_next_map() {
    let effects = LiveEffects::default();
    let first = effects.create_regions(1, 10);
    effects.free_regions(Some(first));
    let next = effects.create_regions(1, 20);
    assert_ne!(first, next);
    assert_eq!(effects.with_regions(Some(first), |t| t.size), None);
    effects.free_regions(Some(first));
    assert_eq!(effects.with_regions(Some(next), |t| t.size), Some(20));
}

fn region(graphics: &crate::renderer::system::Graphics, x: i64, y: i64) -> Vec<EffectId> {
    effects(graphics).with_regions(regions(), |t| t.region(x, y).cloned().unwrap_or_default()).unwrap()
}

#[test]
fn an_effect_is_made_attached_and_destroyed_on_its_last_reference() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    use ee_sim::geom::graphic_store::{GraphicDefinition, GraphicTable};
    let (_l, _g, _o) = setup();
    let mut loading = ee_sim::World::new();
    let session = loading.shared.clone();
    let table = session.graphic_effects.clone();
    let session_graphics = std::sync::Arc::downgrade(&session.graphics);
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let mut rows = GraphicTable::default();
    let mut row = GraphicDefinition::default();
    row.fields.media_index = 1;
    let object = rows.push(row);
    loading.install_graphics(rows);
    drop(loading);
    let g = TestEffect::new(&table, Default::default(), object);
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    assert_eq!(
        (fx(e, |o| o.head.references), fx(e, |o| o.record.base.kind), fx(e, |o| o.record.base.tile_x)),
        (1, GraphicKind(0), -1)
    );
    e.attach(token, unit(0x77), g.id(), GraphicKind::HURRICANE, true, sim_world);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x77, 3)));
    let handle = g.0;
    drop(session);
    assert_eq!(take(), ["unit+ 77"]);
    assert!(table.read(handle, |_| ()).is_some());
    assert_eq!(
        (fx(e, |o| o.record.base.kind), fx(e, |o| o.record.base.keeps_unit), fx(e, |o| o.head.is_2d)),
        (GraphicKind::HURRICANE, true, false)
    );
    e.reference();
    // SAFETY: a live effect, two references
    e.release(sim_world);
    assert!(take().is_empty(), "one reference left");
    // SAFETY: the last reference
    e.release(sim_world);
    assert_eq!(take(), ["unit- 77"]);
    assert!(session_graphics.upgrade().is_none());
}

#[test]
fn the_rain_releases_its_sounds_and_storm_model_in_the_original_order() {
    use crate::renderer::built_models::{BuiltModels, ModelCounts};
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_l, _g, _o) = setup();
    let mut built = BuiltModels::default();
    let storm = built.create(ModelCounts { polygons: 1, vertices: 3 }, "drop", true);
    built.reference(storm);
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::RAIN);
    fx(e, |o| o.head.sound = sound(0x51));
    fx(e, |o| o.head.rumble = sound(0x52));
    fx(e, |o| own_mut!(o.record, Storm).model = crate::gfx::raster::EeGfxModel::Built(storm));
    // SAFETY: the last reference
    e.release(sim_world);
    let _ = graphics.media().built_counts.apply(&mut built);
    assert!(!built.contains(storm), "the storm's model released");
    assert_eq!(take(), ["sound- 51", "sound- 52"]);
}

/// The stand-in graphics owner panics when it is locked, as the simulation would wait for the frame being drawn.
#[test]
fn releasing_a_built_model_queues_its_count_without_locking_the_graphics_system() {
    let graphics = &stage();
    use crate::renderer::built_models::{BuiltModels, ModelCounts};
    let sim_world = &mut ee_sim::World::new();
    let (_l, _g, _o) = setup();
    let mut built = BuiltModels::default();
    let model = built.create(ModelCounts { polygons: 2, vertices: 4 }, "volcano model", true);
    built.reference(model);
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::VOLCANO);
    fx(e, |o| own_mut!(o.record, Volcano).model = crate::gfx::raster::EeGfxModel::Built(model));
    e.release(sim_world);
    assert!(built.contains(model), "the renderer has not run yet");
    let _ = graphics.media().built_counts.apply(&mut built);
    assert!(!built.contains(model));
    take();
}

#[test]
fn an_effect_joins_and_leaves_the_region_under_it() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::HURRICANE);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 15.0;
    t.m[1][3] = 27.0;
    e.set_transformation(t);
    assert_eq!((fx(e, |o| o.record.base.tile_x), fx(e, |o| o.record.base.tile_y)), (1, 2));
    assert_eq!(region(graphics, 1, 2), vec![e.id()]);
    t.m[0][3] = 39.9;
    e.set_transformation(t);
    assert!(region(graphics, 1, 2).is_empty());
    assert_eq!(region(graphics, 3, 2), vec![e.id()]);
    // off the grid: the region changes, no list holds it
    t.m[0][3] = 55.0;
    e.set_transformation(t);
    assert_eq!((fx(e, |o| o.record.base.tile_x), region(graphics, 3, 2).len()), (5, 0));
    // SAFETY: the last reference
    e.release(sim_world);
}

#[test]
fn line_tiles_follow_the_original_walk() {
    assert_eq!(line_tiles((0, 0), (2, 0), 1.0), vec![(0, 0), (1, 0), (2, 0)]);
    assert_eq!(line_tiles((3, 3), (3, 3), 1.0), vec![(3, 3)]);
    assert_eq!(line_tiles((0, 0), (0, 2), 1.0), vec![(0, 0), (0, 1), (0, 2)]);
    // a diagonal: steps of one along the normalized direction, then the end
    assert_eq!(line_tiles((0, 0), (2, 2), 1.0), vec![(0, 0), (1, 1), (2, 2)]);
    assert_eq!(line_tiles((0, 0), (3, 1), 1.0), vec![(0, 0), (1, 0), (2, 0), (3, 1)]);
}

#[test]
fn the_marching_line_joins_the_regions_along_it_but_its_ends_and_its_own() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::MARCHING_LINE);
    fx(e, |o| own_mut!(o.record, March).to = Ge3DPoint { x: 35.0, y: 5.0, z: 0.0 });
    e.move_to_point(Ge3DPoint { x: 5.0, y: 5.0, z: 0.0 });
    assert_eq!((fx(e, |o| o.record.base.tile_x), fx(e, |o| o.record.base.tile_y)), (0, 0));
    assert_eq!(fx(e, |o| o.regions.clone()), vec![(2, 0), (1, 0)]);
    assert_eq!(
        (region(graphics, 0, 0), region(graphics, 1, 0), region(graphics, 2, 0), region(graphics, 3, 0).len()),
        (vec![e.id()], vec![e.id()], vec![e.id()], 0)
    );
    // SAFETY: the last reference: its regions left
    e.release(sim_world);
    assert!(
        region(graphics, 1, 0).is_empty() && region(graphics, 2, 0).is_empty() && region(graphics, 0, 0).is_empty()
    );
}

#[test]
fn health_is_resolved_only_for_phases_that_consume_it() {
    let graphics = &stage();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    let (id, handle) = owner.update(|w| {
        let mut unit = Box::new(ee_sim::world::unit::Unit::new(true));
        unit.unit.hit_points = 37;
        unit.rts.object_kind = ee_sim::units::kinds::ObjectKind::ComplexUnit;
        w.units_mut().insert(unit, true)
    });
    fx(e, |o| o.head.unit = EffectUnitSlot::held(unit(handle.raw_u64()), Some(id)));
    owner.update(|sim_world| {
        for (k, setup_hp, queue_hp) in [
            (GraphicKind::SHIELD, 37, 0),
            (GraphicKind::FIRE, 0, 37),
            (GraphicKind::FARM, 0, 37),
            (GraphicKind::TRACER_BEAM, 0, 0),
        ] {
            fx(e, |o| o.record.set_kind(k));
            assert_eq!(facts(token, e, EffectOp::SetUp, sim_world).unit_hit_points, setup_hp);
            assert_eq!(facts(token, e, EffectOp::Queue, sim_world).unit_hit_points, queue_hp);
            assert_eq!(facts(token, e, EffectOp::Step, sim_world).unit_hit_points, 37);
        }
        fx(e, |o| o.head.unit = EffectUnitSlot::Empty);
        sim_world.units_mut().remove(id);
        // SAFETY: the fixture owns the only reference.
        e.release(sim_world);
    });
}

#[test]
fn queued_effect_and_a_held_object_keep_retired_rows_until_the_last_goes() {
    let graphics = &stage();
    let sim_world = &ee_sim::World::new();
    let (_lock, _graphic, mut loaded) = setup();
    let owner = ee_sim::world::game_hooks::WorldStore::default();
    let session = owner.shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(&owner),
        session: session.effect_resources(),
    };
    loaded.textures[0] = AnimatedTextureId::from_raw(0x7100);
    let mut rows = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = push_loaded(&mut rows, Default::default(), *loaded);
    owner.update(|w| w.install_graphics(rows));
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::HURRICANE);
    let mut queue = RenderQueue::default();
    fx(e, |o| {
        o.head.graphic_object = handle;
        o.head.unit_model = handle;
        o.parts.push(Part { object: handle, ..Default::default() });
        queue.push(
            AnimatedTextureId::from_raw(0x7100),
            Arc::new(QueuedEffect::snapshot(token, e, o, Default::default(), sim_world)),
        );
        o.head.graphic_object = None;
        o.head.unit_model = None;
        o.parts.clear();
    });
    let held = Gobj::of(session.graphics.active(), handle).unwrap();
    owner.update(|w| w.install_graphics(Default::default()));
    assert!(Gobj::of(session.graphics.active(), handle).is_none());
    assert_eq!(session.graphics.unreachable_rows().count(), 0);
    fx(e, |o| {
        o.head.graphic_object = handle;
        queue_snapshot(
            token,
            e,
            o,
            Default::default(),
            vec![(EffectQueue::Water, AnimatedTextureId::from_raw(0x7100))],
            sim_world,
        );
        assert_eq!(o.queued_draws, 0, "a stale lookup cannot enqueue another draw");
        o.head.graphic_object = None;
    });
    let snapshot = &queue.groups[0].1[0];
    for pin in [&snapshot.graphic_object, &snapshot.unit_model, &snapshot.parts[0].1] {
        assert_eq!(pin.as_ref().unwrap().texture(0), AnimatedTextureId::from_raw(0x7100));
    }
    effects(graphics).queues.lock()[EffectQueue::Water as usize] = queue;
    effects(graphics).reset_queues();
    assert_eq!(effects(graphics).queues.lock()[EffectQueue::Water as usize].effects().count(), 0);
    assert_eq!(session.graphics.unreachable_rows().count(), 0);
    drop(held);
    assert_eq!(session.graphics.unreachable_rows().count(), 1);
    e.release(&mut ee_sim::World::new());
}

#[test]
fn repeated_icon_frames_keep_the_loaded_texture_and_physics_seed() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_lock, _graphic, mut loaded) = setup();
    let owner = ee_sim::world::game_hooks::WorldStore::default();
    let session = owner.shared();
    sim_world.shared = session.clone();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(&owner),
        session: session.effect_resources(),
    };
    loaded.textures[0] = AnimatedTextureId::from_raw(0x7100);
    let mut rows = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = push_loaded(&mut rows, Default::default(), *loaded);
    owner.update(|w| w.install_graphics(rows));
    let table = &session.graphic_effects;
    let fallback = table.fixture(ee_data::tables::EeDataGraphicEffectFields { kind: 4, ..Default::default() }, None);
    table.file_media(&[(handle.unwrap(), Some(4))]);
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::HURRICANE);
    with_ask(e, EffectTask::Op(EffectOp::SetUp), |ask, _| {
        ask.edit_head(|head| head.graphic_effect = Some(fallback));
        assert_eq!(answers(token, ask, sim_world).load_media(), Ok(()));
        assert_eq!(ask.head().graphic_object, handle);
    });
    let seed = sim_world.gameplay_seed();
    for task in [EffectTask::Op(EffectOp::Step), EffectTask::Save, EffectTask::Op(EffectOp::Queue)] {
        with_ask(e, task, |ask, _| {
            assert!(ask.media_setup(token).is_none());
            assert_eq!(answers(token, ask, sim_world).load_media(), Err(Error::BeyondEnd));
            assert_eq!(ask.head().graphic_object, handle);
        });
    }
    table.file_media(&[]);
    for _ in 0..3 {
        with_ask(e, EffectTask::Op(EffectOp::Queue), |ask, _| {
            answers(token, ask, sim_world).queue_screen(EffectQueue::Water);
            assert_eq!(ask.pending_queues.take(), [(EffectQueue::Water, AnimatedTextureId::from_raw(0x7100))]);
        });
        assert_eq!(sim_world.gameplay_seed(), seed);
    }
    e.release(sim_world);
}

/// The game's answers during `ask`.
fn answers<'a>(token: EffectScope<'a>, call: &'a EeGfxEffectAsk<'a>, world: &'a mut ee_sim::World) -> LiveHost<'a> {
    LiveHost { world, call, unit: attached_unit(token, &call.head()) }
}

/// What a camera ten tiles before the edge `y = 0` of the map sees of it, looking at the edge's tile `x`.
fn view_of_the_edge(x: f32) -> ee_sim::geom::viewport::GeViewport {
    use ee_base::math::types::GeRectangle;
    let window = GeRectangle { left: 0.0, top: 0.0, right: 800.0, bottom: 600.0 };
    let flat = GeRectangle { left: -40.0, top: -30.0, right: 40.0, bottom: 30.0 };
    let mut camera = GeTransformation::IDENTITY;
    (camera.m[0][3], camera.m[1][3]) = (x, -10.0);
    let mut view = ee_sim::geom::viewport::GeViewport::new(window, flat, camera, 1.0, 50.0, 1.0);
    view.camera_inverse = camera.inverse();
    view
}

#[test]
fn the_base_queue_skips_unseen_off_map_and_out_of_view_effects() {
    let graphics = &stage();
    graphics.media().camera.edit_viewport(|viewport| *viewport = view_of_the_edge(5.0));
    let sim_world = &mut world_with_a_map();
    // the World's own session, whose clock names its current player (0) as the viewer
    let session = sim_world.shared.clone();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::HURRICANE);
    fx(e, |o| o.record.base.local_to = PlayerId::new(1));
    assert_eq!(base_queue(token, e, false, sim_world), Err(Stop::Unseen), "a different viewer");
    fx(e, |effect| {
        let frame = EeGfxEffectTick { viewer: PlayerId::new(1), ..Default::default() };
        let ask = lend(e, effect, EffectTask::Op(EffectOp::Queue), Some(frame));
        assert_eq!(
            effect.record.base.base_queue(token, &ask, false, sim_world),
            Ok(()),
            "the frame viewer wins over a later sample"
        );
        restore(effect, ask);
    });
    fx(e, |o| o.record.base.local_to = Some(PlayerId::GAIA));
    assert_eq!(base_queue(token, e, false, sim_world), Ok(()));
    fx(e, |o| o.record.base.local_to = None);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 5.0;
    fx(e, |o| o.record.base.transformation = t);
    assert_eq!(base_queue(token, e, true, sim_world), Ok(()));
    see_all(sim_world, false);
    assert_eq!(base_queue(token, e, true, sim_world), Err(Stop::Unseen), "an unseen tile without a free camera");
    token.session.camera.set_free(true);
    assert_eq!(base_queue(token, e, true, sim_world), Ok(()), "the session's free camera can see unseen tiles");
    token.session.camera.set_free(false);
    see_all(sim_world, true);
    fx(e, |o| o.record.base.transformation.m[0][3] = 25.0);
    fx(e, |o| o.record.base.bounding_radius = 1.0);
    assert_eq!(base_queue(token, e, true, sim_world), Err(Stop::Unseen), "beside the picture");
    fx(e, |o| o.record.base.bounding_radius = 30.0);
    assert_eq!(base_queue(token, e, true, sim_world), Ok(()), "its sphere reaches into the picture");
    fx(e, |o| o.record.base.transformation.m[0][3] = -3.0);
    assert_eq!(base_queue(token, e, true, sim_world), Err(Stop::Unseen), "off the map");
    // SAFETY: the last reference
    e.release(sim_world);
}

#[test]
fn unit_swaps_move_the_unit_and_the_beams_target_unless_kept() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::TRACER_BEAM);
    fx(e, |o| o.head.unit = EffectUnitSlot::held(unit(0x10), None));
    fx(e, |o| o.head.target = EffectUnitSlot::held(unit(0x10), None));
    e.replace_unit(unit(0x10).unwrap(), unit(0x20).unwrap(), sim_world);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x20, 3)));
    assert_eq!(fx(e, |o| o.head.target.id()), fx(e, |o| o.head.unit.id()));
    assert_eq!(take(), vec!["unit- 10", "unit+ 20", "unit- 10", "unit+ 20"]);
    assert_eq!((fx(e, |o| o.head.unit.handle()), fx(e, |o| o.head.target.handle())), (unit(0x20), unit(0x20)));
    fx(e, |o| o.record.base.keeps_unit = true);
    e.replace_unit(unit(0x20).unwrap(), unit(0x30).unwrap(), sim_world);
    assert!(take().is_empty());
    fx(e, |o| o.head.unit = EffectUnitSlot::Empty);
    fx(e, |o| o.head.target = EffectUnitSlot::Empty);
    // SAFETY: the last reference
    e.release(sim_world);
}

impl MockEffectOwner for crate::gfx::effect_reads::tests::TestArena {
    fn retain_effect_unit(&self, unit: Option<UnitHandle>, _sim_world: &mut ee_sim::World) -> Option<UnitId> {
        Some(UnitId::from_parts(UnitHandle::opt_u64(unit) as u32, 9))
    }
    fn release_effect_unit(&self, unit: Option<UnitHandle>, _: Option<UnitId>, _sim_world: &mut ee_sim::World) {
        log(format!("released {}", UnitHandle::opt_u64(unit)));
    }
    fn effect_unit_by_id(&self, id: u32) -> u64 {
        u64::from(id) + 100
    }
}

#[test]
fn repair_replacement_and_teardown_use_the_effects_original_units() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_lock, _graphic, _object) = setup();
    let arena: &'static _ = Box::leak(Box::new(crate::gfx::effect_reads::tests::TestArena::new()));
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(arena),
        session: session.effect_resources(),
    };
    let effect = EffectRef::new(regions(), arena, graphics);
    effect.begin(GraphicKind::TRACER_BEAM);
    fx(effect, |o| o.head.unit = EffectUnitSlot::Saved(Some(3)));
    fx(effect, |o| o.head.target = EffectUnitSlot::Saved(Some(5)));
    assert_eq!(effect.repair(token, sim_world), Ok(()));
    assert_eq!(fx(effect, |o| o.head.unit.id()), Some(UnitId::from_parts(103, 9)));
    assert_eq!(fx(effect, |o| o.head.target.id()), Some(UnitId::from_parts(105, 9)));
    effect.replace_unit(unit(105).unwrap(), unit(108).unwrap(), sim_world);
    assert_eq!(fx(effect, |o| o.head.target.id()), Some(UnitId::from_parts(108, 9)));
    // SAFETY: the effect owns its initial and only reference.
    effect.release(sim_world);
    assert_eq!(take(), ["released 105", "released 108", "released 103"]);
    token.session.graphic_effects.replace(Vec::new());
}

#[test]
fn marching_line_repair_looks_up_saved_ends_only() {
    let held = |handle| EffectUnitSlot::held(unit(handle), None);
    let live = held(1_u64 << 32 | 5);
    for kept in [live, EffectUnitSlot::Empty, EffectUnitSlot::Saved(Some(0))] {
        assert_eq!(
            repair_line([kept, EffectUnitSlot::Saved(Some(3))], |id| {
                assert_eq!(id, 3);
                unit(47)
            }),
            [kept, held(47)]
        );
    }
    assert_eq!(
        repair_line([EffectUnitSlot::Saved(Some(7)), EffectUnitSlot::Saved(Some(8))], |id| unit(if id == 7 {
            0
        } else {
            91
        })),
        [EffectUnitSlot::Empty, held(91)]
    );
}

#[test]
fn a_repair_resolves_the_saved_ids_or_drops_the_effect() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(GraphicKind::TRACER_BEAM);
    fx(e, |o| o.head.unit = EffectUnitSlot::Saved(Some(3)));
    fx(e, |o| o.head.target = EffectUnitSlot::Saved(Some(5)));
    assert_eq!(e.repair(token, sim_world), Ok(()));
    assert_eq!(take(), vec!["unit? 3", "unit+ 1003", "unit? 5", "unit+ 1005"]);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x1003, 3)));
    assert_eq!(fx(e, |o| o.head.target.id()), Some(UnitId::from_parts(0x1005, 3)));
    assert_eq!((fx(e, |o| o.head.unit.handle()), fx(e, |o| o.head.target.handle())), (unit(0x1003), unit(0x1005)));
    let f = EffectRef::new(regions(), &MockUnits, graphics);
    f.begin(GraphicKind::TRACER_BEAM);
    fx(f, |o| o.head.unit = EffectUnitSlot::Saved(Some(7)));
    fx(f, |o| o.head.target = EffectUnitSlot::Saved(None));
    assert_eq!(f.repair(token, sim_world), Err(Stop::Ended), "its unit is gone");
    assert_eq!(fx(f, |o| o.head.target), EffectUnitSlot::Empty);
    for x in [e, f] {
        // SAFETY: the last reference
        x.release(sim_world);
    }
    token.session.graphic_effects.replace(Vec::new());
}

/// A new empty file.
fn file() -> MemoryBuffer {
    MemoryBuffer::new(1000, true, 1)
}

#[test]
fn particle_draws_follow_visible_motion_without_moving_the_save_or_expiration() {
    let graphics = &stage();
    let sim_world = &mut world_with_a_map();
    let (_lock, _g, _o) = setup();
    let store = ee_sim::world::game_hooks::WorldStore::default();
    let session = store.shared();
    let read = ee_sim::world::WorldRead::unpublished_for(&store);
    let token = EffectScope { graphics, world: &read, session: session.effect_resources() };
    for k in [GraphicKind::PARTICLE_2D, GraphicKind::PARTICLE_3D] {
        let graphic = session.graphic_effects.fixture(
            ee_data::tables::EeDataGraphicEffectFields { kind: k.0, duration: 1000, ..Default::default() },
            None,
        );
        let e = EffectRef::new(regions(), &MockUnits, graphics);
        e.attach(token, None, Some(graphic), k, false, sim_world);
        let origin = Ge3DPoint { x: 2.0, y: 5.0, z: 1.0 };
        if k == GraphicKind::PARTICLE_2D {
            e.set_position(origin);
        } else {
            let mut t = GeTransformation::IDENTITY;
            t.m[0][3] = origin.x;
            t.m[1][3] = origin.y;
            t.m[2][3] = origin.z;
            e.set_transformation(t);
        }
        fx(e, |fx| {
            let (EffectState::Particle2d(own) | EffectState::Particle3d(own)) = &mut fx.record.own else {
                panic!("not a particle")
            };
            own.particle.draw_position = origin;
            own.particle.velocity.x = 40.0;
            own.particle.duration = 1000.0;
        });
        let save = |sim_world: &mut ee_sim::World| {
            let mut f = file();
            assert_eq!(e.save(token, &mut f, SaveVersion::minor(0x100), sim_world), Ok(()));
            f.contents().to_vec()
        };
        let hidden = save(sim_world);
        for i in 1..=2 {
            let tick = EeGfxEffectTick { game_clock: i as f32 * 250.0, ..Default::default() };
            for _ in 0..2 {
                // the queue pass's way: in the held system, which nothing may lock again
                let queued = crate::renderer::system::Graphics::new(Default::default())
                    .access(|g| call_at(token, e, EffectOp::Queue, tick, Some(g), sim_world).0);
                assert_eq!(queued, Ok(()));
                let snapshot = Arc::clone(&effects(graphics).queues.lock()[EffectQueue::Water as usize].groups[0].1[0]);
                let (EffectState::Particle2d(own) | EffectState::Particle3d(own)) = &snapshot.record.own else {
                    panic!("not a particle")
                };
                assert_eq!(own.particle.draw_position.x, 2.0 + 10.0 * i as f32);
                assert_eq!(save(sim_world), hidden);
                effects(graphics).clear_queues(None, sim_world);
            }
            assert_eq!(step_at(token, e, tick, sim_world).ok().unwrap().0, Ok(()));
            assert!(region(graphics, i - 1, 0).is_empty());
            assert_eq!(region(graphics, i, 0), [e.id()]);
            assert_eq!(save(sim_world), hidden);
        }
        assert_eq!(
            step_at(token, e, EeGfxEffectTick { game_clock: 1001.0, ..Default::default() }, sim_world).ok().unwrap().0,
            Err(Stop::Ended)
        );
        e.release(sim_world);
        assert!(region(graphics, 2, 0).is_empty());
    }
}

/// The short way of the effects that only age gives the same results and saves as the whole operation.
#[test]
fn a_plain_step_matches_the_whole_operation() {
    let graphics = &stage();
    let sim_world = &mut world_with_a_map();
    let (_lock, _g, _o) = setup();
    let store = ee_sim::world::game_hooks::WorldStore::default();
    let session = store.shared();
    let read = ee_sim::world::WorldRead::unpublished_for(&store);
    let token = EffectScope { graphics, world: &read, session: session.effect_resources() };
    let plume = GraphicKind::SMOKE_PLUME;
    // (the ripple at x 9 stands on dry land)
    for (k, x) in [
        (GraphicKind::PARTICLE_2D, 2.0),
        (GraphicKind::PARTICLE_3D, 2.0),
        (GraphicKind::DECAL, 2.0),
        (GraphicKind::WATER_RIPPLE, 2.0),
    ]
    .into_iter()
    .chain([(GraphicKind::WATER_RIPPLE, 9.0), (plume, 2.0)])
    {
        let graphic = session.graphic_effects.fixture(
            ee_data::tables::EeDataGraphicEffectFields { kind: k.0, duration: 1000, param3: 0.5, ..Default::default() },
            None,
        );
        let [plain, whole] = [(); 2].map(|()| {
            let e = EffectRef::new(regions(), &MockUnits, graphics);
            e.attach(token, None, Some(graphic), k, false, sim_world);
            fx(e, |fx| match &mut fx.record.own {
                EffectState::Particle2d(own) | EffectState::Particle3d(own) => own.particle.duration = 1000.0,
                EffectState::Ripple(own) => {
                    own.transformation = GeTransformation::IDENTITY;
                    own.transformation.m[0][3] = x;
                }
                EffectState::Decal(_) | EffectState::Plume(_) => {}
                other => panic!("not a plain kind: {other:?}"),
            });
            e
        });
        let save = |e: EffectRef<'_>, sim_world: &mut ee_sim::World| {
            let mut f = file();
            assert_eq!(e.save(token, &mut f, SaveVersion::minor(0x100), sim_world), Ok(()));
            f.contents().to_vec()
        };
        let mut steps = 0;
        loop {
            steps += 1;
            let tick = EeGfxEffectTick {
                game_clock: steps as f32 * 300.0,
                tick_seconds: 0.3,
                tick_time: 300.0,
                wind: Ge3DPoint { x: 0.25, y: -0.5, z: 0.125 },
                ..Default::default()
            };
            let short = fx(plain, |fx| plain_step(token, fx, &tick, sim_world)).expect("a plain kind");
            let long = call_at(token, whole, EffectOp::Step, tick, None, sim_world);
            assert_eq!((short, None), long, "{k:?} step {steps}");
            assert_eq!(save(plain, sim_world), save(whole, sim_world), "{k:?} step {steps}");
            if short.is_err() {
                break;
            }
        }
        assert_eq!(steps, if x == 9.0 { 1 } else { 4 }, "{k:?}");
        plain.release(sim_world);
        whole.release(sim_world);
    }
}

#[test]
fn loading_fallback_parts_takes_one_draw_each_and_preserves_saved_bytes() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let (_lock, _g, object) = setup();
    let store = ee_sim::world::game_hooks::WorldStore::default();
    let session = store.shared();
    sim_world.shared = session.clone();
    let read = ee_sim::world::WorldRead::unpublished_for(&store);
    let token = EffectScope { graphics, world: &read, session: session.effect_resources() };
    let table = &session.graphic_effects;
    let mut rows: Vec<_> = (0..43).map(|_| None).collect();
    rows[42] = Some(ee_sim::world::graphic_effects::EffectRow {
        fields: ee_data::tables::EeDataGraphicEffectFields { id: 42, kind: 4, ..Default::default() },
        object: None,
        linked: [0; 3],
    });
    table.replace(rows);
    let handle = GraphicObjectHandle::from_raw(addr(&*object) as usize);
    table.file_media(&[(handle.unwrap(), Some(4))]);
    let original = EffectRef::new(regions(), &MockUnits, graphics);
    original.attach(token, None, table.id(42), GraphicKind::EXPLOSION, false, sim_world);
    fx(original, |fx| {
        fx.parts.push(Part { tag: 71, object: handle, ..Default::default() });
        fx.parts.push(Part { tag: 82, object: handle, ..Default::default() });
    });
    let mut saved = file();
    let mut expected = ee_base::random::LcgRandom::default();
    assert_eq!(original.save(token, &mut saved, SaveVersion::minor(0x100), sim_world), Ok(()));
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    let copy = EffectRef::new_loaded(regions(), &MockUnits, graphics, GraphicKind::EXPLOSION).unwrap();
    saved.rewind();
    assert_eq!(copy.load(token, &mut saved, SaveVersion::minor(0x100), sim_world), Ok(()));
    expected.next_in_series();
    expected.next_in_series();
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    fx(copy, |fx| {
        assert_eq!((fx.parts[0].object, fx.parts[1].object), (handle, handle));
        fx.head.unit = crate::gfx::effect_obj::EffectUnitSlot::Empty;
    });
    let mut restored = file();
    assert_eq!(copy.save(token, &mut restored, SaveVersion::minor(0x100), sim_world), Ok(()));
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    assert_eq!(saved.contents(), restored.contents());
    original.release(sim_world);
    copy.release(sim_world);
}

#[test]
fn a_2d_effect_saves_and_loads_its_parts() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    sim_world.shared = session.clone();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, g, o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.attach(token, None, g.id(), GraphicKind::EXPLOSION, false, sim_world);
    assert!(fx(e, |o| o.head.is_2d));
    fx(e, |x| {
        x.parts.push(Part {
            position: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            object: GraphicObjectHandle::from_raw(addr(&*o) as usize),
            tag: 10000,
            frame: 4,
            draw_frame: 9,
            time: 0.5,
            done: true,
        })
    });
    fx(e, |o| o.record.base.handle = 12);
    take();
    let mut f = file();
    assert_eq!(e.save(token, &mut f, SaveVersion::minor(0x100), sim_world), Ok(()));
    // Restore by the saved slot, not the prior live row's address.
    let mut rows: Vec<_> = (0..43).map(|_| None).collect();
    rows[42] = Some(ee_sim::world::graphic_effects::EffectRow {
        fields: token.graphic(g.id()).fields(),
        object: GraphicObjectHandle::from_raw(addr(&*o) as usize),
        linked: [0; 3],
    });
    token.session.graphic_effects.replace(rows);
    let restored = token.session.graphic_effects.id(42);
    assert!(restored.is_some());
    assert_ne!(restored, g.id());
    let copy = EffectRef::new_loaded(regions(), &MockUnits, graphics, GraphicKind::EXPLOSION).unwrap();
    f.rewind();
    assert_eq!(copy.load(token, &mut f, SaveVersion::minor(0x100), sim_world), Ok(()));
    let len = f.length();
    assert!(len != 0 && f.position() == len as i64, "every byte read back");
    assert_eq!(fx(copy, |o| o.record.base.handle), 12);
    assert!(matches!(fx(copy, |o| o.head.unit), EffectUnitSlot::Saved(_)));
    assert_eq!(fx(copy, |o| o.head.graphic_effect), restored);
    let p = fx(copy, |o| o.parts[0]);
    assert_eq!(
        (p.position, p.object, p.tag, p.frame, p.draw_frame, p.time, p.done),
        (
            Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            GraphicObjectHandle::from_raw(addr(&*o) as usize),
            10000,
            4,
            0,
            0.5,
            true
        )
    );
    take();
    for x in [e, copy] {
        fx(x, |o| o.head.unit = EffectUnitSlot::Empty);
        // SAFETY: the last reference
        x.release(sim_world);
    }
    token.session.graphic_effects.replace(Vec::new());
}

#[test]
fn the_render_queues_keep_queue_order_not_texture_address_order_and_release_their_references() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    let f = EffectRef::new(regions(), &MockUnits, graphics);
    for x in [e, f] {
        x.begin(GraphicKind::HURRICANE);
    }
    queue_push(token, EffectQueue::Terrain, AnimatedTextureId::from_raw(0x300), e, sim_world);
    queue_push(token, EffectQueue::Terrain, AnimatedTextureId::from_raw(0x100), f, sim_world);
    queue_push(token, EffectQueue::Terrain, AnimatedTextureId::from_raw(0x300), f, sim_world);
    assert_eq!((fx(e, |o| o.queued_draws), fx(f, |o| o.queued_draws)), (1, 2));
    let order: Vec<(Option<AnimatedTextureId>, Vec<EffectId>)> = effects(graphics).queues.lock()[1]
        .groups
        .iter()
        .map(|(t, d)| (*t, d.iter().map(|q| q.effect).collect()))
        .collect();
    // the first-queued texture's group first, though its address is the higher (address order lost the crater glow)
    assert_eq!(
        order,
        vec![
            (AnimatedTextureId::from_raw(0x300), vec![e.id(), f.id()]),
            (AnimatedTextureId::from_raw(0x100), vec![f.id()])
        ]
    );
    // SAFETY: the queued effects' references
    effects(graphics).clear_queues(None, sim_world);
    assert_eq!((fx(e, |o| o.head.references), fx(f, |o| o.head.references)), (1, 1));
    assert!(effects(graphics).queues.lock().iter().all(RenderQueue::is_empty));
    for x in [e, f] {
        // SAFETY: the last reference
        x.release(sim_world);
    }
    token.session.graphic_effects.replace(Vec::new());
}

/// The simulation's view of a field ends with the farm: neither a draw still queued nor a mesh the picker keeps for
/// its frame prolongs it, so a shot does not depend on what the renderer has got to.
#[test]
fn a_farm_that_ends_leaves_a_shot_no_triangles_while_a_draw_and_the_picker_still_hold_it() {
    use ee_sim::geom::catalog::{ModelCatalog, ModelId};
    let graphics = &stage();
    use ee_sim::geom::collision::{units_scaled_walk, CollisionFrame, CollisionMaterial, CollisionModel};
    use ee_sim::geom::farm::{EeGfxFarmField, FarmGeometry, Surface};
    use ee_sim::world::Unit;
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let mut terrain = ee_sim::terrain::TerrainField::new(42);
    terrain.create_flat_mesh(32, 32);
    let mid = (terrain.tile_row_count() / 2) as f32;
    let area =
        EeGfxFarmField { left: mid, top: mid, right: mid + 1.0, bottom: mid + 1.0, row_length: 3, tile_size: 2.0 };
    for queued in [false, true] {
        let sim_world = &mut ee_sim::World::new();
        let corner = |x, y| Ge3DPoint { x, y, z: 0.0 };
        let shell = CollisionModel {
            has_parent: false,
            center: Ge3DPoint::default(),
            lod_count: 1,
            materials: vec![CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 1)] }].into(),
            lod_indices: vec![vec![0, 1, 2]].into(),
            vertex_arrays: vec![vec![corner(0.0, 0.0), corner(0.1, 0.0), corner(0.0, 0.1)]].into(),
            frames: vec![CollisionFrame {
                internal_transform: GeTransformation::IDENTITY,
                radius: 0.1,
                bbox: ee_base::math::types::GeBoundingBox::new(corner(0.0, 0.0), corner(0.1, 0.1)),
                vertex_slot: Some(0),
            }]
            .into(),
        };
        let models = ModelCatalog::of_nodes(vec![(None, shell)]);
        let mut shot = Unit::new(true);
        shot.physical_model.model = ModelId::from_raw(1);
        shot.physical_model.location.m[2][3] = 4.0;
        let (id, handle) = sim_world.units_mut().insert(Box::new(Unit::new(true)), true);
        let farm = FarmGeometry::new(Surface::ground(&area, &terrain, None).0);
        let field = sim_world.units_mut().get_mut(id).unwrap();
        field.unit.complex_unit = Some(id);
        field.physical_model.scale = area.tile_size;
        field.physical_model.built = Some(farm.model());
        let hits = |world: &ee_sim::World| {
            let path = [0.25, 0.25, 4.0, 0.0, 0.0, -8.0];
            units_scaled_walk(&models, &shot, world.units().get(id).unwrap(), Some(&path), 2, 1.0)
        };
        assert!(hits(sim_world));

        let e = EffectRef::new(regions(), &MockUnits, graphics);
        e.begin(GraphicKind::FARM);
        if queued {
            queue_push(token, EffectQueue::Terrain, AnimatedTextureId::from_raw(0x100), e, sim_world);
        }
        fx(e, |o| o.head.unit = EffectUnitSlot::held(unit(handle.raw_u64()), None));
        fx(e, |o| o.farm = Some(Box::new(farm)));
        let picked = sim_world.units().get(id).unwrap().physical_model.built.as_ref().unwrap().mesh.clone();
        e.release(sim_world);
        assert!(picked.is_some());
        assert!(!hits(sim_world), "a draw queued: {queued}");
        effects(graphics).clear_queues(None, sim_world);
        take();
    }
}

#[test]
fn queued_effects_snapshot_record_and_parts_so_post_queue_mutations_do_not_race_draw() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.attach(token, None, g.id(), GraphicKind::EXPLOSION, false, sim_world);
    fx(e, |o| o.record.base.position = Ge3DPoint { x: 10.0, y: 20.0, z: 30.0 });
    fx(e, |x| {
        x.parts.push(Part {
            position: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
            object: None,
            tag: 10000,
            frame: 2,
            draw_frame: 2,
            time: 0.25,
            done: false,
        })
    });
    queue_push(token, EffectQueue::Water, AnimatedTextureId::from_raw(0x500), e, sim_world);

    // Mutate live effect state as physics `Step` does concurrently with the draw.
    fx(e, |o| o.record.base.position = Ge3DPoint { x: 99.0, y: 99.0, z: 99.0 });
    fx(e, |o| o.parts.clear());

    let snap = Arc::clone(&effects(graphics).queues.lock()[EffectQueue::Water as usize].groups[0].1[0]);
    assert_eq!(snap.record.base.position, Ge3DPoint { x: 10.0, y: 20.0, z: 30.0 });
    assert_eq!(snap.parts.len(), 1);
    assert_eq!(snap.parts[0].0.draw_frame, 2);

    // SAFETY: releases the queued reference and the owner's last reference
    effects(graphics).clear_queues(None, sim_world);
    e.release(sim_world);
}

/// The pose that a drawing of a queued effect of kind `k`, turned to `angle`, gives its graphic's one orbiting part.
fn draw_of_orbiting_part(k: GraphicKind, angle: f32) -> ModelDrawState {
    use crate::gfx::draw_list::DrawItem;
    use crate::gfx::effect_orbit::{EeGfxOrbital, EeGfxOrbitals};
    let graphics = &stage();
    let sim_world = &ee_sim::World::new();
    let (_lock, _graphic, mut loaded) = setup();
    let owner = ee_sim::world::game_hooks::WorldStore::default();
    let session = owner.shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(&owner),
        session: session.effect_resources(),
    };
    let (body, part) = (EeGfxModel::test_loaded(0x7300), EeGfxModel::test_loaded(0x9100));
    let handle = |model| if let EeGfxModel::Loaded(h) = model { h } else { unreachable!("a loaded model") };
    // the icon draws one of its graphic's animations' models, the others the shared one
    loaded.model = Some(handle(body));
    loaded.models[0] = loaded.model;
    loaded.textures[0] = AnimatedTextureId::from_raw(0x7100);
    loaded.parts.orbitals.push(handle(part));
    let mut rows = ee_sim::geom::graphic_store::GraphicTable::default();
    let object = push_loaded(&mut rows, Default::default(), *loaded);
    owner.update(|w| w.install_graphics(rows));
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(k);
    let snapshot = fx(e, |o| {
        o.head.graphic_object = object;
        let orbit = match &mut o.record.own {
            EffectState::Icon(own) => &mut own.orbit,
            EffectState::Orbit(own) => &mut own.orbit,
            EffectState::Hurricane(own) => &mut own.orbit,
            EffectState::Vortex(own) => &mut own.orbit,
            _ => unreachable!("{k} has no orbiting parts"),
        };
        let list = vec![EeGfxOrbital { speed: 1.0, angle }];
        (orbit.count, orbit.orbitals) = (1, Some(Box::new(EeGfxOrbitals { list, angles: vec![angle] })));
        let snapshot = QueuedEffect::snapshot(token, e, o, Default::default(), sim_world);
        o.head.graphic_object = None;
        snapshot
    });
    let mut list = crate::gfx::raster::LogRaster::default().list(true);
    let pictures = QueuedPictures { queued: &snapshot, game: &LoggedGame };
    draw_effect(&snapshot.record, &snapshot.facts, &pictures, &mut list);
    let draws_body = |item: &DrawItem| matches!(item, DrawItem::Posed(draw) if draw.model == body);
    assert!(list.items().iter().any(draws_body), "{k} draws its model");
    let pose = list.pose_of(part);
    e.release(&mut ee_sim::World::new());
    pose
}

fn turned(angle: f32) -> ModelDrawState {
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, angle, 0.0, 0.0);
    let mut pose = ModelDrawState::default();
    pose.set_pre(&[], t.m);
    pose
}

/// The ring that turns on the ground under a rally flag is a part of the flag's model with its own material: drawn
/// without the texture it is an opaque square that hides the ground.
#[test]
fn a_drawn_icon_textures_and_turns_its_orbiting_part() {
    let texture = EeGfxTexture::loaded(AnimatedTextureId::from_raw(0x7100));
    let mut expected = turned(0.75);
    expected.set_material_texture(&[], 0, texture.material());
    let icon = GraphicKind::ICON;
    assert_eq!(draw_of_orbiting_part(icon, 0.75), expected);
}

/// The other kinds with orbiting parts turn them the same way; the texture they set covers the whole model.
#[test]
fn a_drawn_projectile_sickness_storm_or_vortex_turns_its_orbiting_part() {
    for k in [
        GraphicKind::LINEAR_PROJECTILE,
        GraphicKind::DISEASE,
        GraphicKind::VIRUS,
        GraphicKind::HURRICANE,
        GraphicKind::VORTEX,
    ] {
        assert_eq!(draw_of_orbiting_part(k, 0.75), turned(0.75), "{k}");
    }
}

#[test]
fn skipped_immediate_and_delayed_frames_retire_units_in_the_same_order() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let session = ee_sim::world::game_hooks::test_shared();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    for (queued, delayed) in [(false, false), (true, false), (true, true)] {
        let e = EffectRef::new(regions(), &MockUnits, graphics);
        e.reference();
        fx(e, |fx| {
            fx.record.set_kind(GraphicKind::TRACER_BEAM);
            fx.record.base.position.x = 12.0;
            fx.record.base.tile_x = 1;
            fx.record.base.tile_y = 1;
            fx.head.sound = sound(0x55);
            fx.head.unit = EffectUnitSlot::held(unit(0x10), Some(UnitId::from_parts(0x10, 3)));
            fx.head.target = EffectUnitSlot::held(unit(0x20), Some(UnitId::from_parts(0x20, 3)));
        });
        e.join_list(regions(), 1, 1);
        assert_eq!(region(graphics, 1, 1), [e.id()]);
        if queued {
            queue_push(token, EffectQueue::Terrain, AnimatedTextureId::from_raw(0x300), e, sim_world);
            queue_push(token, EffectQueue::Units, AnimatedTextureId::from_raw(0x300), e, sim_world);
            if !delayed {
                effects(graphics).clear_queues(None, sim_world);
            }
        }
        e.release(sim_world);
        assert!(take().is_empty());
        e.release(sim_world);
        let retired = take();
        assert_eq!(e.is_live(), delayed);
        assert!(region(graphics, 1, 1).is_empty());
        assert_eq!(call_op(token, e, EffectOp::Queue, sim_world), Err(Stop::Ended));
        if delayed {
            assert_eq!(retired, ["unit- 20", "unit- 10"]);
            assert_eq!(fx(e, |x| (x.head.target, x.head.unit)), (EffectUnitSlot::Empty, EffectUnitSlot::Empty));
            assert_eq!(
                effects(graphics).queues.lock()[EffectQueue::Units as usize].groups[0].1[0].record.base.position.x,
                12.0
            );
            effects(graphics).clear_queues(None, sim_world);
            assert_eq!(take(), ["sound- 55"]);
            assert!(!e.is_live());
        } else {
            assert_eq!(retired, ["sound- 55", "unit- 20", "unit- 10"]);
        }
    }
}

#[test]
fn low_detail_hides_surviving_icons_but_cannot_suppress_retirement() {
    let sim_world = &ee_sim::World::new();
    use ee_sim::world::effect_store::IconFrame;
    let session = ee_sim::world::game_hooks::SharedWorld::default();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let token = EffectScope {
        graphics: &Arc::new(crate::renderer::system::Graphics::new(Default::default())),
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let graphic = TestEffect::new(
        &session.graphic_effects,
        ee_data::tables::EeDataGraphicEffectFields { kind: 0xf, detail_level: 2, ..Default::default() },
        None,
    );
    let projection = |icon| {
        let unit = EffectUnit { token, handle: None, id: None };
        let tick = EeGfxEffectTick { icon, ..Default::default() };
        facts_at(token, graphic.id(), unit, GraphicKind::SQUARE_ICONS, EffectOp::Step, tick, sim_world).icon
    };
    session.graphic_effects.set_detail(0);
    assert_eq!(projection(IconFrame::Visible), IconFrame::Hidden);
    assert_eq!(projection(IconFrame::Retire), IconFrame::Retire);
    session.graphic_effects.set_detail(2);
    assert_eq!(projection(IconFrame::Visible), IconFrame::Visible);
    assert_eq!(projection(IconFrame::Hidden), IconFrame::Hidden);
}

#[test]
fn the_kinds_without_a_family_of_their_own() {
    let graphics = &stage();
    let owner = ee_sim::world::game_hooks::WorldStore::default();
    let session = owner.shared();
    let sim_world = &mut ee_sim::World::new();
    sim_world.shared = session.clone();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(&owner),
        session: session.effect_resources(),
    };
    let (_lock, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    fx(e, |fx| fx.record.set_kind(GraphicKind::DAMAGED));
    let g = EeGfxGraphicFacts::default();
    let run = |op, sim_world: &mut ee_sim::World| {
        with_ask(e, EffectTask::Op(op), |call, r| {
            let mut h = answers(token, call, sim_world);
            let result = effect_live::effect(op, r, &g, &mut h, None);
            assert!(call.pending_queues.borrow().is_empty());
            result
        })
    };
    assert_eq!(run(EffectOp::Start(EffectStart::OnUnit(None)), sim_world), Ok(()));
    assert_eq!(run(EffectOp::SetUp, sim_world), Ok(()));
    assert_eq!(run(EffectOp::Queue, sim_world), Err(Stop::Unseen));
    // the multi-effect has nothing of its own in a save: the base's result
    fx(e, |fx| fx.record.set_kind(GraphicKind::MULTI_EFFECT));
    for base in [Ok(()), Err(Error::AlreadyOpen)] {
        for (task, load) in [(EffectTask::Load, true), (EffectTask::Save, false)] {
            let result = with_ask(e, task, |call, r| {
                let mut h = answers(token, call, sim_world);
                let f = &mut crate::gfx::effect_file_mock::NoFile;
                effect_live::effect_file(load, base, r, f, SaveVersion::default(), &mut h)
            });
            assert_eq!(result, base);
        }
    }
    fx(e, |fx| fx.record.set_kind(GraphicKind::DAMAGED));
    let mut x = crate::gfx::raster::LogRaster::default();
    let pictures = crate::gfx::effect_draw::TestPictures::default();
    fx(e, |fx| crate::gfx::effect_draw::drawn_effect(&mut x, &fx.record, &g, &pictures));
    assert!(x.calls.is_empty());
    e.release(sim_world);
}

#[test]
fn selecting_a_moving_area_effect_changes_only_its_display_region() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    use crate::gfx::effect_2d_mock::Host;
    use crate::gfx::effect_file_mock::TypedFile;
    let (_lock, _g, _o) = setup();
    for selected in [false, true] {
        let e = EffectRef::new(regions(), &MockUnits, graphics);
        fx(e, |fx| fx.record.set_kind(GraphicKind::CIRCULAR_ICONS));
        e.set_position(Ge3DPoint { x: 11.0, y: 12.0, z: 0.0 });
        let mut h = Host::default();
        h.location.m[0][3] = 25.0;
        h.location.m[1][3] = 35.0;
        use ee_sim::world::effect_store::IconFrame;
        let icon = if selected { IconFrame::Visible } else { IconFrame::Hidden };
        let g = EeGfxGraphicFacts { icon, int_param2: 90, tick_time: 125.0, ..Default::default() };
        fx(e, |fx| {
            let r = &mut fx.record;
            let save = |r: &mut EeGfxEffectRecord, h: &mut Host| {
                let mut f = TypedFile::default();
                let mut parts = LoadParts { media: None, parts: &mut Vec::new() };
                assert_eq!(effect_state::save_base(&r.base, &mut f, 42, Some(2)), Ok(()));
                assert_eq!(effect_state::save_2d(&r.base, &mut f, &mut parts), Ok(()));
                let marching = crate::gfx::effect_record::of!(r, Marching);
                assert_eq!(crate::gfx::effect_icons::marching_file(false, marching, &mut f, h), Ok(()));
                f.items
            };
            let create = EffectOp::Start(EffectStart::OnUnit(None));
            let _ = crate::gfx::effect_icons::marching(create, crate::gfx::effect_record::of!(r, Marching), &g, &mut h);
            let before = save(r, &mut h);
            let step = EffectOp::Step;
            let _ = crate::gfx::effect_icons::marching(step, crate::gfx::effect_record::of!(r, Marching), &g, &mut h);
            if selected {
                let at = r.base.display_position(r.base.position);
                move_to_region(e, &mut r.base, at.x, at.y);
            }
            assert_eq!(save(r, &mut h), before);
        });
        assert_eq!(region(graphics, 1, 1).contains(&e.id()), !selected);
        assert_eq!(region(graphics, 2, 3).contains(&e.id()), selected);
        e.release(sim_world);
        assert!(region(graphics, 1, 1).is_empty() && region(graphics, 2, 3).is_empty());
    }
}
