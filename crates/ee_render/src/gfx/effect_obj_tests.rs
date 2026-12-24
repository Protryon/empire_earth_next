//! effect_obj.rs' tests: effects as Rust objects over a fake world (every C++ call logged, in order): their
//! references and lifetime, the map's regions and the marching line's tiles, the base queues, the unit swaps, a
//! repair, a save and load round trip of a kind with no state of its own (the explosion's 2D parts), the render
//! queues. The log is one per test binary, so the tests share it behind a lock.

use crate::gfx::effect_state::Stop;
use ee_base::fs::MemoryBuffer;
use ee_sim::ids::PlayerId;
use std::sync::{Mutex, MutexGuard};

use super::*;
use crate::gfx::effect_reads::tests::push_loaded;
use crate::gfx::geffect_table::TestEffect;
use crate::gfx::gobj_media::LoadedGraphic;

static LOCK: Mutex<()> = Mutex::new(());
static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());
static TILES: Mutex<bool> = Mutex::new(true);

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
fn sound_release(n: SoundNode) {
    log(format!("sound- {:x}", n.0));
}
fn sound(n: usize) -> Option<SoundNode> {
    std::num::NonZeroUsize::new(n).map(SoundNode)
}

/// A World whose header names an empty map: a particle asks its terrain for the ground.
fn world_with_a_map() -> ee_sim::World {
    use ee_sim::world::game_hooks::GameSession;
    use ee_sim::world::view::PublishedWorld;
    let mut world = ee_sim::World::new();
    let map = world.install_map(Box::new(ee_sim::world::Map::new(1.0)));
    let rts = ee_sim::records::EeRtsWorldFields { map: Some(map), ..Default::default() };
    let records = PublishedWorld::standalone(rts, Default::default(), Default::default(), Default::default());
    GameSession::publish(&mut world, records);
    world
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
pub(crate) fn stage() -> Arc<crate::gfx::raster::Graphics> {
    let effects = LiveEffects::new(game(), crate::gfx::manager_obj::tests::game());
    let graphics = Arc::new(crate::gfx::raster::Graphics::new(crate::media::GameMedia::new(effects)));
    let id = graphics.media().effects.create_regions(4, 10);
    assert_eq!(Some(id), regions());
    graphics
}

fn effects(graphics: &crate::gfx::raster::Graphics) -> &LiveEffects {
    &graphics.media().effects
}
fn tile_seen([x, y]: [i64; 2], _: &ee_sim::World) -> Option<bool> {
    (x >= 0 && y >= 0).then(|| *TILES.lock().unwrap())
}

fn doppelganger(_: [i64; 2], _: Silhouette, _: &ee_sim::World) -> bool {
    false
}

fn in_view(_: EffectScope<'_>, _: &Ge3DPoint, radius: f32) -> bool {
    radius < 100.0
}
fn tick(_: EffectScope<'_>, _: &ee_sim::World) -> EeGfxEffectTick {
    EeGfxEffectTick { viewer: Some(PlayerId::GAIA), ..Default::default() }
}
fn screen(_: bool) -> u32 {
    0
}

fn game() -> EeGfxEffectWorld {
    EeGfxEffectWorld {
        sound_release,
        regions: |_| regions(),
        tile_seen,
        doppelganger,
        in_view,
        tick,
        screen,
        // a raster table of answers never called (the tests draw nothing)
        raster: Box::leak(Box::new(EeGfxRaster {
            lighting: |_, _| never(),
            model_draw: |_, _, _| never(),
            depth_range: |_, _, _| never(),
            frame_view: |_| never(),
            draw_text: |_, _, _, _, _| never(),
            load_texture: |_, _, _| never(),
            screen_line: |_, _, _, _, _, _, _| never(),
            texture_32bit: || never(),
            bar_set: |_, _, _, _| never(),
            bar_draw: |_, _| never(),
            screen_lines: |_, _, _, _| never(),
            label: |_, _| never(),
            camera_inverse: |_| never(),
            batch_draw: |_, _, _, _| never(),
            can_modulate_alpha: || never(),
            lighting_inputs: |_| never(),
        })),
        unit_graphic: crate::gfx::effect_reads::tests::unit_graphic,
        storm: crate::gfx::effect_common::EeGfxStormHost { is_water: |_, _, _| never(), ground_z: |_, _, _| never() },
        answers3d: EeGfxEffectAnswers3D {
            animation_sound: |_, _, _, _| never(),
            wall_gate_posts: |_, _| never(),
            wall_piece: |_, _, _, _| never(),
            volcano_build: |_, _, _, _, _| never(),
            farm_drop_site: |_, _| never(),
            farm_set_variant: |_, _, _| never(),
            farm_doppelganger_any: |_, _| never(),
            farm_doppelganger: |_, _| never(),
            farm_opacity: |_, _, _, _| never(),
            ground_point: |_, _| never(),
            rain_sounds: |_, _, _, _, _| never(),
            emitter_sound: |_, _, _, _, _| never(),
        },
        answers2d: EeGfxEffectAnswers2D {
            confirm_goal: |_, _, _, _| never(),
            animation_sound: |_, _, _, _, _, _| never(),
            effect_visibility: || never(),
            tile_blocked: |_, x, _| x < 9,
            ground_point: |_, _| never(),
            glow_area: |_, _| never(),
        },
    }
}

/// The lock, a fresh log, one graphic effect (id 42) and its graphic object.
pub(crate) fn setup() -> (MutexGuard<'static, ()>, TestEffect, Box<LoadedGraphic>) {
    let guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    take();
    *TILES.lock().unwrap() = true;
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
    with_ask(e, EeGfxEffect3DOp::Queue, |ask, r| r.base_queue(token, ask, in_view, sim_world))
}

/// The effect's facts for an operation.
fn facts(
    token: EffectScope<'_>,
    e: EffectRef<'_>,
    op: EeGfxEffect3DOp,
    sim_world: &ee_sim::World,
) -> EeGfxGraphicFacts {
    let tick = (token.effects().world().tick)(token, sim_world);
    fx(e, |o| facts_at(token, o.head.graphic_effect, attached_unit(token, &o.head), o.record.kind, op, tick, sim_world))
}

/// The effect queued on queue `index` under `texture` (as its queue operation would).
fn queue_push(
    token: EffectScope<'_>,
    index: u32,
    texture: Option<AnimatedTextureId>,
    e: EffectRef<'_>,
    sim_world: &ee_sim::World,
) {
    let g = facts(token, e, EeGfxEffect3DOp::Queue, sim_world);
    fx(e, |o| queue_snapshot(token, e, o, g, vec![(index, texture)], sim_world));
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

fn region(graphics: &crate::gfx::raster::Graphics, x: i64, y: i64) -> Vec<EffectId> {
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
        (fx(e, |o| o.head.references), fx(e, |o| o.record.kind), fx(e, |o| o.record.tile_x)),
        (1, EffectKind(0), -1)
    );
    e.attach(token, unit(0x77), g.id(), EffectKind(0x24), true, sim_world);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x77, 3)));
    let handle = g.0;
    drop(session);
    assert_eq!(take(), ["unit+ 77"]);
    assert!(table.read(handle, |_| ()).is_some());
    assert_eq!(
        (fx(e, |o| o.record.kind), fx(e, |o| o.record.keeps_unit), fx(e, |o| o.head.is_2d)),
        (EffectKind(0x24), true, false)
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
    e.begin(kind::RAIN);
    fx(e, |o| o.head.sound = sound(0x51));
    fx(e, |o| o.head.rumble = sound(0x52));
    fx(e, |o| o.record.storm.model = crate::gfx::raster::EeGfxModel::Built(storm));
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
    e.begin(kind::VOLCANO);
    fx(e, |o| o.record.volcano.model = crate::gfx::raster::EeGfxModel::Built(model));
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
    e.begin(EffectKind(0x24));
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 15.0;
    t.m[1][3] = 27.0;
    e.set_transformation(t);
    assert_eq!((fx(e, |o| o.record.tile_x), fx(e, |o| o.record.tile_y)), (1, 2));
    assert_eq!(region(graphics, 1, 2), vec![e.id()]);
    t.m[0][3] = 39.9;
    e.set_transformation(t);
    assert!(region(graphics, 1, 2).is_empty());
    assert_eq!(region(graphics, 3, 2), vec![e.id()]);
    // off the grid: the region changes, no list holds it
    t.m[0][3] = 55.0;
    e.set_transformation(t);
    assert_eq!((fx(e, |o| o.record.tile_x), region(graphics, 3, 2).len()), (5, 0));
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
    e.begin(kind::MARCHING_LINE);
    fx(e, |o| o.record.march.to = Ge3DPoint { x: 35.0, y: 5.0, z: 0.0 });
    e.move_to_point(Ge3DPoint { x: 5.0, y: 5.0, z: 0.0 });
    assert_eq!((fx(e, |o| o.record.tile_x), fx(e, |o| o.record.tile_y)), (0, 0));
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
    use crate::gfx::{effect_follow::EE_GFX_EFFECT_KIND_SHIELD, effect_parts::EE_GFX_EFFECT_KIND_FIRE};
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    let (id, handle) = owner.update(|w| {
        let mut unit = Box::new(ee_sim::world::unit::Unit::new(true));
        unit.unit.hit_points = 37;
        unit.rts.object_kind.value = 2;
        w.units_mut().insert(unit, true)
    });
    fx(e, |o| o.head.unit = EffectUnitSlot::held(unit(handle.raw_u64()), Some(id)));
    owner.update(|sim_world| {
        for (k, setup_hp, queue_hp) in [
            (EE_GFX_EFFECT_KIND_SHIELD, 37, 0),
            (EE_GFX_EFFECT_KIND_FIRE, 0, 37),
            (kind::FARM, 0, 37),
            (kind::TRACER_BEAM, 0, 0),
        ] {
            fx(e, |o| o.record.kind = k);
            assert_eq!(facts(token, e, EeGfxEffect3DOp::SetUp, sim_world).unit_hit_points, setup_hp);
            assert_eq!(facts(token, e, EeGfxEffect3DOp::Queue, sim_world).unit_hit_points, queue_hp);
            assert_eq!(facts(token, e, EeGfxEffect3DOp::Step, sim_world).unit_hit_points, 37);
        }
        fx(e, |o| o.head.unit = EffectUnitSlot::Empty);
        sim_world.units_mut().remove(id);
        // SAFETY: the fixture owns the only reference.
        e.release(sim_world);
    });
}

#[test]
fn queued_effect_and_group_color_hold_retired_rows_until_last_replay() {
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
    e.begin(EffectKind(0x24));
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
    let command = crate::gfx::draw_list::DrawItem::GroupColor {
        object: Gobj::of(session.graphics.active(), handle).unwrap(),
        color: Default::default(),
        part: 0,
    };
    owner.update(|w| w.install_graphics(Default::default()));
    assert!(Gobj::of(session.graphics.active(), handle).is_none());
    assert_eq!(session.graphics.unreachable_rows().count(), 0);
    fx(e, |o| {
        o.head.graphic_object = handle;
        queue_snapshot(token, e, o, Default::default(), vec![(4, AnimatedTextureId::from_raw(0x7100))], sim_world);
        assert_eq!(o.queued_draws, 0, "a stale lookup cannot enqueue another draw");
        o.head.graphic_object = None;
    });
    let snapshot = &queue.groups[0].1[0];
    for pin in [&snapshot.graphic_object, &snapshot.unit_model, &snapshot.parts[0].1] {
        assert_eq!(pin.as_ref().unwrap().texture(0), AnimatedTextureId::from_raw(0x7100));
    }
    effects(graphics).queues.lock()[4] = queue;
    effects(graphics).reset_queues();
    assert_eq!(effects(graphics).queues.lock()[4].effects().count(), 0);
    assert_eq!(session.graphics.unreachable_rows().count(), 0);
    drop(command);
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
    e.begin(EffectKind(0x24));
    with_ask(e, EeGfxEffect3DOp::SetUp, |ask, _| {
        ask.edit_head(|head| head.graphic_effect = Some(fallback));
        assert_eq!(a_media(token, ask, sim_world), Ok(()));
        assert_eq!(ask.head().graphic_object, handle);
    });
    let seed = sim_world.gameplay_seed();
    for op in [EeGfxEffect3DOp::Step, EeGfxEffect3DOp::Save, EeGfxEffect3DOp::Queue, EeGfxEffect3DOp::DrawPass6] {
        with_ask(e, op, |ask, _| {
            assert!(ask.media_setup(token).is_none());
            assert_eq!(a_media(token, ask, sim_world), Err(Error::BeyondEnd));
            assert_eq!(ask.head().graphic_object, handle);
        });
    }
    table.file_media(&[]);
    for _ in 0..3 {
        with_ask(e, EeGfxEffect3DOp::Queue, |ask, _| {
            a_queue_screen(token, ask, 4);
            assert_eq!(ask.pending_queues.take(), [(4, AnimatedTextureId::from_raw(0x7100))]);
        });
        assert_eq!(sim_world.gameplay_seed(), seed);
    }
    e.release(sim_world);
}

#[test]
fn the_base_queue_skips_unseen_off_map_and_out_of_view_effects() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    let session = ee_sim::world::game_hooks::SharedWorld::default();
    let owner: &dyn ee_sim::world::game_hooks::GameWorld = &crate::gfx::effect_reads::tests::TestArena::new();
    let token = EffectScope {
        graphics,
        world: &ee_sim::world::WorldRead::unpublished_for(owner),
        session: session.effect_resources(),
    };
    let (_l, _g, _o) = setup();
    let e = EffectRef::new(regions(), &MockUnits, graphics);
    e.begin(EffectKind(0x24));
    fx(e, |o| o.record.local_to = PlayerId::new(1));
    assert_eq!(base_queue(token, e, false, sim_world), Err(Stop::Unseen), "a different viewer");
    fx(e, |effect| {
        let frame = EeGfxEffectTick { viewer: PlayerId::new(1), ..Default::default() };
        let ask = lend(e, effect, EeGfxEffect3DOp::Queue, EffectArg::None, Some(frame));
        assert_eq!(
            effect.record.base_queue(token, &ask, false, sim_world),
            Ok(()),
            "the frame viewer wins over a later sample"
        );
        restore(effect, ask);
    });
    fx(e, |o| o.record.local_to = Some(PlayerId::GAIA));
    assert_eq!(base_queue(token, e, false, sim_world), Ok(()));
    fx(e, |o| o.record.local_to = None);
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 5.0;
    fx(e, |o| o.record.transformation = t);
    assert_eq!(base_queue(token, e, true, sim_world), Ok(()));
    *TILES.lock().unwrap() = false;
    assert_eq!(base_queue(token, e, true, sim_world), Err(Stop::Unseen), "an unseen tile without a free camera");
    token.session.camera.set_free(true);
    assert_eq!(base_queue(token, e, true, sim_world), Ok(()), "the session's free camera can see unseen tiles");
    token.session.camera.set_free(false);
    *TILES.lock().unwrap() = true;
    fx(e, |o| o.record.bounding_radius = 200.0);
    assert_eq!(base_queue(token, e, true, sim_world), Err(Stop::Unseen), "out of view");
    fx(e, |o| o.record.transformation.m[0][3] = -3.0);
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
    e.begin(kind::TRACER_BEAM);
    fx(e, |o| o.head.unit = EffectUnitSlot::held(unit(0x10), None));
    fx(e, |o| o.head.target = EffectUnitSlot::held(unit(0x10), None));
    e.replace_unit(unit(0x10).unwrap(), unit(0x20).unwrap(), sim_world);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x20, 3)));
    assert_eq!(fx(e, |o| o.head.target.id()), fx(e, |o| o.head.unit.id()));
    assert_eq!(take(), vec!["unit- 10", "unit+ 20", "unit- 10", "unit+ 20"]);
    assert_eq!((fx(e, |o| o.head.unit.handle()), fx(e, |o| o.head.target.handle())), (unit(0x20), unit(0x20)));
    fx(e, |o| o.record.keeps_unit = true);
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
    effect.begin(kind::TRACER_BEAM);
    fx(effect, |o| o.head.unit = EffectUnitSlot::Saved(3));
    fx(effect, |o| o.head.target = EffectUnitSlot::Saved(5));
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
fn marching_line_repair_preserves_empty_ends_and_uses_the_saved_id_width() {
    let held = |handle| EffectUnitSlot::held(unit(handle), None);
    let empty = 1_u64 << 32;
    assert_eq!(
        repair_line([held(empty), held(empty + 3)], |id| {
            assert_eq!(id, 3);
            unit(47)
        }),
        [held(empty), held(47)]
    );
    assert_eq!(
        repair_line([EffectUnitSlot::Saved(7), EffectUnitSlot::Saved(8)], |id| unit(if id == 7 { 0 } else { 91 })),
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
    e.begin(kind::TRACER_BEAM);
    fx(e, |o| o.head.unit = EffectUnitSlot::Saved(3));
    fx(e, |o| o.head.target = EffectUnitSlot::Saved(5));
    assert_eq!(e.repair(token, sim_world), Ok(()));
    assert_eq!(take(), vec!["unit? 3", "unit+ 1003", "unit? 5", "unit+ 1005"]);
    assert_eq!(fx(e, |o| o.head.unit.id()), Some(UnitId::from_parts(0x1003, 3)));
    assert_eq!(fx(e, |o| o.head.target.id()), Some(UnitId::from_parts(0x1005, 3)));
    assert_eq!((fx(e, |o| o.head.unit.handle()), fx(e, |o| o.head.target.handle())), (unit(0x1003), unit(0x1005)));
    let f = EffectRef::new(regions(), &MockUnits, graphics);
    f.begin(kind::TRACER_BEAM);
    fx(f, |o| o.head.unit = EffectUnitSlot::held(unit(7), None));
    fx(f, |o| o.head.target = EffectUnitSlot::Saved(NO_UNIT_SAVED));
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
    for k in [kind::PARTICLE_2D, kind::PARTICLE_3D] {
        let graphic = session.graphic_effects.fixture(
            ee_data::tables::EeDataGraphicEffectFields { kind: k.0, duration: 1000, ..Default::default() },
            None,
        );
        let e = EffectRef::new(regions(), &MockUnits, graphics);
        e.attach(token, None, Some(graphic), k, false, sim_world);
        let origin = Ge3DPoint { x: 2.0, y: 5.0, z: 1.0 };
        if k == kind::PARTICLE_2D {
            e.set_position(origin);
        } else {
            let mut t = GeTransformation::IDENTITY;
            t.m[0][3] = origin.x;
            t.m[1][3] = origin.y;
            t.m[2][3] = origin.z;
            e.set_transformation(t);
        }
        fx(e, |fx| {
            fx.record.particle.draw_position = origin;
            fx.record.particle.velocity.x = 40.0;
            fx.record.particle.duration = 1000.0;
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
                let queued = crate::gfx::raster::no_system::held(|g| {
                    call_at(token, e, EeGfxEffect3DOp::Queue, EffectArg::None, tick, Some(g), sim_world).0
                });
                assert_eq!(queued, Ok(()));
                let snapshot = Arc::clone(&effects(graphics).queues.lock()[4].groups[0].1[0]);
                assert_eq!(snapshot.record.particle.draw_position.x, 2.0 + 10.0 * i as f32);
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
    let plume = effect_state::EE_GFX_EFFECT_KIND_SMOKE_PLUME;
    // (the ripple at x 9 stands on dry land)
    for (k, x) in [(kind::PARTICLE_2D, 2.0), (kind::PARTICLE_3D, 2.0), (kind::DECAL, 2.0), (kind::WATER_RIPPLE, 2.0)]
        .into_iter()
        .chain([(kind::WATER_RIPPLE, 9.0), (plume, 2.0)])
    {
        let graphic = session.graphic_effects.fixture(
            ee_data::tables::EeDataGraphicEffectFields { kind: k.0, duration: 1000, param3: 0.5, ..Default::default() },
            None,
        );
        let [plain, whole] = [(); 2].map(|()| {
            let e = EffectRef::new(regions(), &MockUnits, graphics);
            e.attach(token, None, Some(graphic), k, false, sim_world);
            fx(e, |fx| {
                fx.record.particle.duration = 1000.0;
                fx.record.aged.transformation = GeTransformation::IDENTITY;
                fx.record.aged.transformation.m[0][3] = x;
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
            let short = fx(plain, |fx| plain_step(token, plain, fx, &tick, sim_world)).expect("a plain kind");
            let long = call_at(token, whole, EeGfxEffect3DOp::Step, EffectArg::None, tick, None, sim_world);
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
    original.attach(token, None, table.id(42), kind::EXPLOSION, false, sim_world);
    fx(original, |fx| {
        fx.parts.push(Part { tag: 71, object: handle, ..Default::default() });
        fx.parts.push(Part { tag: 82, object: handle, ..Default::default() });
    });
    let mut saved = file();
    let mut expected = ee_base::random::LcgRandom::default();
    assert_eq!(original.save(token, &mut saved, SaveVersion::minor(0x100), sim_world), Ok(()));
    assert_eq!(sim_world.gameplay_seed(), expected.seed);
    let copy = EffectRef::new_loaded(regions(), &MockUnits, graphics, kind::EXPLOSION).unwrap();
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
    e.attach(token, None, g.id(), kind::EXPLOSION, false, sim_world);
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
    fx(e, |o| o.record.handle = 12);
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
    let copy = EffectRef::new_loaded(regions(), &MockUnits, graphics, kind::EXPLOSION).unwrap();
    f.rewind();
    assert_eq!(copy.load(token, &mut f, SaveVersion::minor(0x100), sim_world), Ok(()));
    let len = f.length();
    assert!(len != 0 && f.position() == len as i64, "every byte read back");
    assert_eq!(fx(copy, |o| o.record.handle), 12);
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
        x.begin(EffectKind(0x24));
    }
    queue_push(token, 1, AnimatedTextureId::from_raw(0x300), e, sim_world);
    queue_push(token, 1, AnimatedTextureId::from_raw(0x100), f, sim_world);
    queue_push(token, 1, AnimatedTextureId::from_raw(0x300), f, sim_world);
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
        e.begin(kind::FARM);
        if queued {
            queue_push(token, 1, AnimatedTextureId::from_raw(0x100), e, sim_world);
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
    e.attach(token, None, g.id(), kind::EXPLOSION, false, sim_world);
    fx(e, |o| o.record.position = Ge3DPoint { x: 10.0, y: 20.0, z: 30.0 });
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
    queue_push(token, 4, AnimatedTextureId::from_raw(0x500), e, sim_world);

    // Mutate live effect state as physics `Step` does concurrently with Pass 2/3 draw.
    fx(e, |o| o.record.position = Ge3DPoint { x: 99.0, y: 99.0, z: 99.0 });
    fx(e, |o| o.parts.clear());

    let snap = Arc::clone(&effects(graphics).queues.lock()[4].groups[0].1[0]);
    assert_eq!(snap.record.position, Ge3DPoint { x: 10.0, y: 20.0, z: 30.0 });
    assert_eq!(snap.parts.len(), 1);
    assert_eq!(snap.parts[0].0.draw_frame, 2);

    // SAFETY: releases the queued reference and the owner's last reference
    effects(graphics).clear_queues(None, sim_world);
    e.release(sim_world);
}

/// What a drawing of a queued effect of kind `k`, turned to `angle`, does to its graphic's one orbiting part.
fn draw_of_orbiting_part(k: EffectKind, pass: EeGfxEffect3DOp, angle: f32) -> Vec<crate::gfx::draw_list::ModelOp> {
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
        o.record.orbit.count = 1;
        let list = vec![EeGfxOrbital { speed: 1.0, angle }];
        o.record.orbit.orbitals = Some(Box::new(EeGfxOrbitals { list, angles: vec![angle] }));
        let snapshot = QueuedEffect::snapshot(token, e, o, Default::default(), sim_world);
        o.head.graphic_object = None;
        snapshot
    });
    let (mut record, world) = (snapshot.record.clone(), game());
    let mut host = DrawQueuedHost { queued: &snapshot, world: &world, ground_cursor: 0 };
    let mut list = crate::gfx::raster::LogRaster::default().list(true);
    let drawn = if snapshot.is_2d {
        effect_2d::effect2d(pass, &mut record, &snapshot.facts, &mut host, &mut list)
    } else {
        effect_rising::effect3d(pass, &mut record, &snapshot.facts, &mut host, &mut list)
    };
    assert_eq!(drawn, Ok(()));
    let of = |model| {
        let op = move |item: &DrawItem| match item {
            DrawItem::Model(m, op) if *m == model => Some(*op),
            _ => None,
        };
        list.items().iter().filter_map(op).collect::<Vec<_>>()
    };
    assert!(of(body).iter().any(|op| matches!(op, crate::gfx::draw_list::ModelOp::Draw { .. })), "{k} draws its model");
    let ops = of(part);
    e.release(&mut ee_sim::World::new());
    ops
}

fn turned(angle: f32) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    t.set_orientation(ee_base::math::transform::RotationOrder::Ypr, angle, 0.0, 0.0);
    t
}

/// The ring that turns on the ground under a rally flag is a part of the flag's model with its own material: drawn
/// without the texture it is an opaque square that hides the ground.
#[test]
fn a_drawn_icon_textures_and_turns_its_orbiting_part() {
    use crate::gfx::draw_list::ModelOp;
    let texture = EeGfxTexture::loaded(AnimatedTextureId::from_raw(0x7100));
    assert_eq!(
        draw_of_orbiting_part(kind::ICON, EeGfxEffect3DOp::DrawPass6, 0.75),
        [ModelOp::Texture(texture), ModelOp::PreTransform(turned(0.75))]
    );
}

/// The other kinds with orbiting parts turn them the same way; the texture they set covers the whole model.
#[test]
fn a_drawn_projectile_sickness_storm_or_vortex_turns_its_orbiting_part() {
    use crate::gfx::draw_list::ModelOp;
    use crate::gfx::effect_orbit as orbit;
    let (pass5, pass6) = (EeGfxEffect3DOp::DrawPass5, EeGfxEffect3DOp::DrawPass6);
    for (k, pass) in [
        (orbit::EE_GFX_EFFECT_KIND_LINEAR_PROJECTILE, pass5),
        (orbit::EE_GFX_EFFECT_KIND_DISEASE, pass5),
        (orbit::EE_GFX_EFFECT_KIND_VIRUS, pass5),
        (EffectKind(0x24), pass6),
        (kind::VORTEX, pass5),
    ] {
        assert_eq!(draw_of_orbiting_part(k, pass, 0.75), [ModelOp::PreTransform(turned(0.75))], "{k}");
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
            fx.record.kind = kind::TRACER_BEAM;
            fx.record.position.x = 12.0;
            fx.record.tile_x = 1;
            fx.record.tile_y = 1;
            fx.head.sound = sound(0x55);
            fx.head.unit = EffectUnitSlot::held(unit(0x10), Some(UnitId::from_parts(0x10, 3)));
            fx.head.target = EffectUnitSlot::held(unit(0x20), Some(UnitId::from_parts(0x20, 3)));
        });
        e.join_list(regions(), 1, 1);
        assert_eq!(region(graphics, 1, 1), [e.id()]);
        if queued {
            queue_push(token, 1, AnimatedTextureId::from_raw(0x300), e, sim_world);
            queue_push(token, 2, AnimatedTextureId::from_raw(0x300), e, sim_world);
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
        assert_eq!(call_op(token, e, EeGfxEffect3DOp::Queue, EffectArg::None, sim_world), Err(Stop::Ended));
        if delayed {
            assert_eq!(retired, ["unit- 20", "unit- 10"]);
            assert_eq!(fx(e, |x| (x.head.target, x.head.unit)), (EffectUnitSlot::Empty, EffectUnitSlot::Empty));
            assert_eq!(effects(graphics).queues.lock()[2].groups[0].1[0].record.position.x, 12.0);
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
        graphics: &Default::default(),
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
        facts_at(
            token,
            graphic.id(),
            unit,
            crate::gfx::effect_kinds::EffectKind(0xf),
            EeGfxEffect3DOp::Step,
            tick,
            sim_world,
        )
        .icon
    };
    session.graphic_effects.set_detail(0);
    assert_eq!(projection(IconFrame::Visible), IconFrame::Hidden);
    assert_eq!(projection(IconFrame::Retire), IconFrame::Retire);
    session.graphic_effects.set_detail(2);
    assert_eq!(projection(IconFrame::Visible), IconFrame::Visible);
    assert_eq!(projection(IconFrame::Hidden), IconFrame::Hidden);
}

#[test]
fn selecting_a_moving_area_effect_changes_only_its_display_region() {
    let graphics = &stage();
    let sim_world = &mut ee_sim::World::new();
    use crate::gfx::effect_2d_mock::Host;
    use crate::gfx::effect_file_mock::TypedFile;
    use crate::gfx::raster::LogRaster;
    let (_lock, _g, _o) = setup();
    for selected in [false, true] {
        let e = EffectRef::new(regions(), &MockUnits, graphics);
        fx(e, |fx| fx.record.kind = effect_state::EE_GFX_EFFECT_KIND_CIRCULAR_ICONS);
        e.set_position(Ge3DPoint { x: 11.0, y: 12.0, z: 0.0 });
        let mut h = Host::default();
        h.location.m[0][3] = 25.0;
        h.location.m[1][3] = 35.0;
        let mut x = LogRaster::default();
        use ee_sim::world::effect_store::IconFrame;
        let icon = if selected { IconFrame::Visible } else { IconFrame::Hidden };
        let g = EeGfxGraphicFacts { icon, int_param2: 90, tick_time: 125.0, ..Default::default() };
        fx(e, |fx| {
            let r = &mut fx.record;
            let save = |r: &mut EeGfxEffectRecord, h: &mut Host| {
                let mut f = TypedFile::default();
                let mut parts = LoadParts { media: None, parts: &mut Vec::new() };
                assert_eq!(effect_state::save_base(r, &mut f, 42, 2), Ok(()));
                assert_eq!(effect_state::save_2d(r, &mut f, &mut parts), Ok(()));
                assert_eq!(
                    effect_2d::effect2d_file(EeGfxEffect3DOp::Save, r, &mut f, SaveVersion::default(), h),
                    Ok(())
                );
                f.items
            };
            let create = EeGfxEffect3DOp::Create;
            let _ = x.drawn(create.draws(), |l| effect_2d::effect2d(create, r, &g, &mut h, l));
            let before = save(r, &mut h);
            let step = EeGfxEffect3DOp::Step;
            let _ = x.drawn(step.draws(), |l| effect_2d::effect2d(step, r, &g, &mut h, l));
            if selected {
                let at = r.display_position(r.position);
                move_to_region(e, r, at.x, at.y);
            }
            assert_eq!(save(r, &mut h), before);
        });
        assert_eq!(region(graphics, 1, 1).contains(&e.id()), !selected);
        assert_eq!(region(graphics, 2, 3).contains(&e.id()), selected);
        e.release(sim_world);
        assert!(region(graphics, 1, 1).is_empty() && region(graphics, 2, 3).is_empty());
    }
}
