//! effect_reads.rs' tests: fake graphic objects, graphic effects and units at a layout this test registers (the
//! world's is the fill replay's, the test binary's one), read as the effect hosts read them. The tag points'
//! geometry over real lists is tags_tests.rs'; here the models have no points of the kinds asked for, so every reader
//! takes its "no list" path (the unit's own location or position), as the C++ did for a model without such points.

use std::mem::offset_of;
use std::sync::Once;

use super::*;

/// The fixtures' loaded model `n` (its index the fixture's number).
fn ge(n: u32) -> EeGfxModel {
    EeGfxModel::test_loaded(n)
}

/// The handle of the fixtures' loaded model `n`.
fn h(n: u32) -> Option<ee_sim::geom::model_handle::ModelHandle> {
    match ge(n) {
        EeGfxModel::Loaded(h) => Some(h),
        _ => None,
    }
}
use crate::gfx::effect_obj::EeGfxEffectHead;
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::golden_fill_replay::{FClass, FStats};
use ee_sim::world::unit::Unit;
use ee_sim::world::unit_fields::EeUnitsComplexUnitFields;

use crate::gfx::gobj_media::EeTurretPart;
use ee_sim::geom::graphic_store::GraphicDefinition;
use ee_sim::geom::tags::EeGfxTagList;

use crate::gfx::geffect_table::TestEffect;

pub(crate) fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        set_test_layout(EeGfxObjectLayout {
            size: std::mem::size_of::<EeGfxObjectLayout>() as u64,
            complex_turret_angles: (offset_of!(Unit, complex) + offset_of!(EeUnitsComplexUnitFields, mTurretAngles))
                as u64,
            stats_model: (offset_of!(FStats, links)
                + offset_of!(ee_sim::world::stats_fields::EeUnitsUnitClassUpgradeLinks, mModel))
                as u64,
        });
    });
}

thread_local! {
    static GRAPHIC: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

pub(crate) fn unit_graphic(_: &dyn ee_sim::world::game_hooks::GameWorld, _unit: u64, _: &ee_sim::World) -> u64 {
    GRAPHIC.with(|g| g.get())
}

/// Independent unit arena for an effect scope. The graphics fixtures
/// install their test objects in the shared session before opening the scope.
pub(crate) struct TestArena(std::sync::Mutex<ee_sim::World>);

impl TestArena {
    pub(crate) fn new() -> Self {
        let mut world = ee_sim::World::new();
        world.shared = ee_sim::world::game_hooks::test_shared();
        Self(std::sync::Mutex::new(world))
    }
}

impl ee_sim::world::game_hooks::GameWorld for TestArena {
    fn read(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&ee_sim::World)) {
        f(&self.0.try_lock().expect("effect test arena already borrowed"));
    }
    fn write(&self, _: &'static std::panic::Location<'static>, f: &mut dyn FnMut(&mut ee_sim::World)) {
        f(&mut self.0.try_lock().expect("effect test arena already borrowed"));
    }
}

struct World<'a> {
    graphics: std::sync::Arc<crate::gfx::raster::Graphics>,
    owner: &'a dyn ee_sim::world::game_hooks::GameWorld,
    session: std::sync::Arc<ee_sim::world::game_hooks::EffectResources>,
    token: ee_sim::world::WorldRead<'a>,
    unit_ids: Vec<ee_sim::ids::UnitId>,
    unit_handles: Vec<u64>,
    stats: Option<ee_sim::ids::StatsHandle>,
    graphic: usize,
    effect: TestEffect,
    kept: u64,
    unit_model: u64,
    target: u64,
    none: u64,
    volcano: EeGfxModel,
    plane: u64,
}

impl Drop for World<'_> {
    fn drop(&mut self) {
        self.owner.update(|w| {
            for &id in &self.unit_ids {
                w.units_mut().remove(id);
            }
        });
    }
}

fn moved(x: f32, y: f32, z: f32) -> [[f32; 4]; 4] {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = x;
    t.m[1][3] = y;
    t.m[2][3] = z;
    t.m
}

/// A row whose media is loaded.
pub(crate) fn push_loaded(table: &mut GraphicTable, mut row: GraphicDefinition, loaded: LoadedGraphic) -> usize {
    row.fields.mMediaIndex = 1;
    table.push_with_media(row, Default::default(), Some(GraphicMedia::with_loaded(loaded)))
}

/// The default point of the shown graphic.
const DEFAULT_POINT: Ge3DPoint = Ge3DPoint { x: 0.0, y: 0.0, z: 2.0 };

/// The shown graphic's model: an attack point and two turrets.
fn turret_body() -> ee_sim::geom::model_store::CemModel {
    use ee_sim::geom::model_store::{CemFrame, CemModel, Counts};
    let frame = |tag_points| CemFrame { tag_points, transform: GeTransformation::IDENTITY, ..Default::default() };
    let part = |name: &str| CemModel {
        name: name.into(),
        counts: Some(Counts { frame: 1, ..Default::default() }),
        frames: vec![frame(Vec::new())],
        ..Default::default()
    };
    CemModel {
        name: b"body".to_vec(),
        counts: Some(Counts { frame: 1, tag_point: 1, sub_model: 3, ..Default::default() }),
        tag_point_names: vec![b"attack".to_vec()],
        frames: vec![frame(vec![DEFAULT_POINT])],
        sub_models: vec![part("turret_a"), part("turret_b"), part("orbital_ccw_90_a")],
        ..Default::default()
    }
}

/// [`turret_body`] as the catalog's row 0.
fn turret_models(fields: &EeDataGraphicObjectFields) -> std::sync::Arc<ee_sim::geom::catalog::ModelCatalog> {
    use ee_sim::geom::{catalog::CatalogBuilder, graphic::ModelKey, model_tree::ModelTree};
    let mut models = CatalogBuilder::default();
    models.add_model(ModelKey::unshared(b"body"), ModelTree::from_cem(&turret_body(), &[]));
    models.add_row(0, b"body", [b""; 14], fields);
    std::sync::Arc::new(models.finish())
}

/// A complex unit (index 0) of class tile size 2 and a plain unit (index 1), the graphic object they show, the
/// effect's graphic effect and its own object.
fn world(owner: &dyn ee_sim::world::game_hooks::GameWorld, _kind: EffectKind) -> World<'_> {
    register();
    let mut class = FClass::new();
    class.fields.mTileSize = 2;
    class.fields.mIsLandBuildingClass = true;
    let mut stats = FStats::new(None);
    stats.fields.mScale = 1.5;
    stats.fields.mMaxHitPoints = 80;
    let mut loaded = LoadedGraphic::default();
    let mut graphic = GraphicDefinition::default();
    graphic.fields.mStartFrames[13] = 4;
    graphic.fields.mFrameTimes[13] = 50;
    graphic.fields.mFrameCounts[13] = 6;
    graphic.fields.mLastFrames[2] = 9;
    graphic.fields.mLoops[3] = true;
    loaded.mTextures[1] = crate::renderer::textures::AnimatedTextureId::from_raw(0x7100);
    loaded.mModels[2] = h(0x7200);
    loaded.mModel = h(0x7300);
    loaded.parts = GraphicParts {
        turrets: [0x8100, 0x8200]
            .map(|id| EeTurretPart {
                mModel: h(id),
                mPosition: Default::default(),
                mTransformation: Default::default(),
            })
            .into(),
        orbitals: vec![h(0x9100).unwrap()],
        ..Default::default()
    };
    let mut table = ee_sim::world::game_hooks::test_shared().graphics.next_table();
    graphic.fields.mMediaIndex = 1;
    let graphic_fields = graphic.fields;
    let geometry = ee_sim::geom::graphic::GraphicGeometry::from_model(&ee_sim::geom::model_info::ModelInfo::from_cem(
        &turret_body(),
        &[],
    ));
    let media: Box<dyn ee_sim::geom::graphic_store::RowMedia> = GraphicMedia::with_loaded(loaded);
    let graphic = table.push_with_media(graphic, geometry, Some(media));
    let plane = LoadedGraphic { mModel: h(0x7400), ..Default::default() };
    let effect_object = push_loaded(&mut table, Default::default(), plane);
    table.install_models(turret_models(&graphic_fields));
    owner.update(|w| w.install_graphics(table));
    stats.links.mModel = ee_sim::world::unit_class_fields::GraphicObjectHandle::from_raw(graphic);
    let effect = TestEffect::new(
        &ee_sim::world::game_hooks::test_shared().graphic_effects,
        EeDataGraphicEffectFields { mSize: 3.0, mFlag1: true, mDuration: 1500, ..Default::default() },
        effect_object,
    );
    let class_id = ee_sim::ids::ClassId::new(500);
    let player_id = ee_sim::ids::PlayerId::new(3).unwrap();
    let mut sim_player = Box::new(ee_sim::world::Player::new());
    sim_player.rts.mPlayerID = 3;
    let mut u0 = Box::new(Unit::new(true));
    let mut u1 = Box::new(Unit::new(false));
    for u in [&mut u0, &mut u1] {
        u.unit.mUnitClass = Some(class_id);

        u.rts.mPlayer = Some(player_id);
        u.unit.mHitPoints = 40;
        u.rts.mObjectKind.mValue = 1;
    }
    u0.rts.mObjectKind.mValue = 2;
    u0.physical_model.location.m = moved(10.0, 20.0, 1.0);
    u0.physical_model.scale = 0.5;
    u0.physical_model.frame = 7;
    u0.complex.mAnimation = 2;

    u1.rts.mTileX = 4;
    u1.rts.mTileY = 6;
    let (id0, h0, id1, h1, stats) = owner.update(|w| {
        w.set_player(player_id, sim_player);
        w.unit_classes_mut().insert(class_id, class);
        let stats = ee_sim::ids::StatsHandle::from_raw(w.register_upgrade(stats) as usize);
        u0.unit.mStats = stats;
        u1.unit.mStats = stats;
        u0.complex.mCommand = Some(ee_sim::units::script::fixture_command(w, 6003));
        let (id0, h0) = w.units_mut().insert(u0, true);
        w.units_mut().get_mut(id0).unwrap().unit.mComplexUnit = Some(id0);
        let (id1, h1) = w.units_mut().insert(u1, true);
        (id0, h0, id1, h1, stats)
    });
    let unit_ids = vec![id0, id1];
    let unit_handles = vec![h0, h1];
    GRAPHIC.with(|g| g.set(graphic as u64));
    let kept = graphic as u64;
    World {
        graphics: Default::default(),
        session: ee_sim::world::game_hooks::test_shared().effect_resources().clone(),
        owner,
        token: ee_sim::world::WorldRead::unpublished_for(owner),
        unit_ids,
        unit_handles,
        stats,
        graphic,
        effect,
        kept,
        unit_model: kept,
        target: 0,
        none: 0,
        volcano: EeGfxModel::NULL,
        plane: 0x7500,
    }
}

fn refs(w: &World) -> std::cell::RefCell<EeGfxEffectHead> {
    std::cell::RefCell::new(EeGfxEffectHead {
        graphic_effect: w.effect.id(),
        graphic_object: w.kept,
        unit_model: w.unit_model,
        target: crate::gfx::effect_obj::EffectUnitSlot::held(w.target, None),
        from_unit: crate::gfx::effect_obj::EffectUnitSlot::held(w.none, None),
        to_unit: crate::gfx::effect_obj::EffectUnitSlot::held(w.none, None),
        model: ge(w.plane as u32),
        volcano_model: w.volcano,
        ..EeGfxEffectHead::default()
    })
}

fn ask<'a>(w: &'a World, r: &'a std::cell::RefCell<EeGfxEffectHead>, unit: usize) -> Ask<'a> {
    Ask {
        owner: w.owner,
        refs: EeGfxEffectRefs { head: r, unit_graphic },
        unit: EffectUnit {
            token: EffectScope { graphics: &w.graphics, world: &w.token, session: &w.session },
            handle: w.unit_handles[unit],
            id: Some(w.unit_ids[unit]),
        },
    }
}

#[test]
fn the_kept_objects_members_and_records() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x1a));
    let r = refs(&w);
    let a = ask(&w, &r, 0);
    assert_eq!(a.texture_at(1), EeGfxTexture::loaded(crate::renderer::textures::AnimatedTextureId::from_raw(0x7100)));
    assert_eq!(a.model_at(2), ge(0x7200));
    assert_eq!(a.model(), ge(0x7300));
    assert_eq!(a.unit_model_at(2), ge(0x7200));
    assert_eq!(a.animation13(), EeGfxAnimation { start: 4, frame_time: 50, frame_count: 6 });
    assert_eq!(a.frames(2).last, 9);
    assert!(a.loops(3) && !a.loops(2));
    assert_eq!(a.orbital_count(), 1);
    assert_eq!(a.orbital(0), EeGfxOrbital { speed: std::f32::consts::FRAC_PI_2, angle: 0.0 });
    assert_eq!(a.orbital_model(0), ge(0x9100));
    // An effect copies the orbiting parts when it is made, which can be before the graphic is loaded.
    let graphics = w.session.graphics.active();
    let media = GraphicMedia::of(graphics.lookup(w.graphic).unwrap()).unwrap();
    let loaded = media.loaded().take();
    assert_eq!((a.orbital_count(), a.orbital_model(0)), (1, EeGfxModel::NULL));
    *media.loaded() = loaded;
    let graphic = Gobj::of(graphics, w.graphic).unwrap();
    let (catalog, models) = (graphic.row().catalog(), graphic.row().models().unwrap());
    let on = |model| {
        let mut list = EeGfxTagList::default();
        list.push(model, 0);
        TagPoints::new(catalog, &list)
    };
    assert_eq!(graphic.turret_part(&on(models.turrets[1]), 0), Some(Some(1)));
    assert_eq!(graphic.turret_part(&on(models.shared.unwrap()), 0), Some(None));
    assert!(Gobj::of(graphics, 0).is_none());
    let sim_world = &mut *owner.0.lock().unwrap();
    assert_eq!(a.default_point(sim_world), Ge3DPoint { x: 0.0, y: 0.0, z: 2.0 });
}

#[test]
fn retained_ids_and_address_only_effects_resolve_the_same_live_unit() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x40));
    let handle = w.unit_handles[0];
    let stale = ee_sim::ids::UnitId::from_parts(u32::MAX - 1, 9);
    for id in [Some(w.unit_ids[0]), None, Some(stale), Some(w.unit_ids[1])] {
        let unit = EffectUnit {
            token: EffectScope { graphics: &w.graphics, world: &w.token, session: &w.session },
            handle,
            id,
        };
        assert_eq!(w.owner.inspect(|world| unit.read(world, |_, u| u.unit_id())), Some(w.unit_ids[0]));
    }
    let missing = EffectUnit {
        token: EffectScope { graphics: &w.graphics, world: &w.token, session: &w.session },
        handle: 0,
        id: Some(w.unit_ids[0]),
    };
    assert!(w.owner.inspect(|world| missing.with_views(world, |v| v.source().is_none())));
}

#[test]
fn retained_unit_rechecks_live_state_after_a_callback_on_the_same_token() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x40));
    let id = w.unit_ids[0];
    let unit = EffectUnit {
        token: EffectScope { graphics: &w.graphics, world: &w.token, session: &w.session },
        handle: w.unit_handles[0],
        id: Some(id),
    };
    let before = w.owner.inspect(|world| unit.read(world, |_, u| u.hit_points()));
    w.owner.update(|world| {
        world.units_mut().get_mut(id).unwrap().unit.mHitPoints += 1;
    });
    assert_eq!(w.owner.inspect(|world| unit.read(world, |_, u| u.hit_points())), before + 1);
    w.owner.update(|world| {
        world.units_mut().remove(id).unwrap();
    });
    assert!(w.owner.inspect(|world| unit.with_views(world, |v| v.source().is_none())));
}

#[test]
fn swept_endpoints_resolve_physical_positions_and_defer_missing_tiles() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x1a));
    w.owner.inspect(|sim| {
        let [placed, orphan] = [0, 1].map(|i| UnitView::from_world_id(sim, w.unit_ids[i]).unwrap());
        assert_eq!(try_unit_position_in(sim, &placed), Some(Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 }));
        assert_eq!(try_unit_position_in(sim, &orphan), None);
    });
}

#[test]
fn the_unit_reads_its_physical_model() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x1a));
    let r = refs(&w);
    let a = ask(&w, &r, 0);
    let sim_world = &mut *owner.0.lock().unwrap();
    assert_eq!(a.unit_frame(sim_world), EeGfxUnitFrame { frame: 7, animation: 2 });
    assert_eq!(a.beam_unit(sim_world), EeGfxBeamUnit { complex: true, animation: 2, frame: 7 });
    assert_eq!(ask(&w, &r, 1).beam_unit(sim_world), EeGfxBeamUnit::default());
    let s = a.smoke_unit(EffectKind(0x2c), sim_world);
    assert!(s.has_unit && !s.has_tag_points);
    assert_eq!(s.position, Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 });
    assert_eq!(s.command, 6003);
}

#[test]
fn without_tag_points_the_readers_take_the_units_own_place() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x1a));
    let r = refs(&w);
    let a = ask(&w, &r, 0);
    let mut moved_to = false;
    let mut rec = EeGfxEffectRecord::new(EffectKind(0x1a));
    let sim_world = &mut *owner.0.lock().unwrap();
    a.follow(&mut rec, |_, _| moved_to = true, sim_world);
    assert!(moved_to);
    assert_eq!(rec.transformation.m, moved(10.0, 20.0, 1.0));
    let seed = w.session.effect_random.random_seed();
    assert_eq!(a.spawn_point(TagKind::VENT, sim_world), Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 });
    assert_eq!(w.session.effect_random.random_seed(), seed, "no random draw without points");
    assert_eq!(a.tag_count(TagKind::VENT, sim_world), 0);
    assert_eq!(ask(&w, &r, 1).tag_count(TagKind::VENT, sim_world), -1);
    assert_eq!(a.vent_count(sim_world), 0);
    assert_eq!(a.spawn_count(), 0);
    // the emitter follows its unit (flag 1) without a list: its position in its unscaled location
    let e = a.emitter_unit(0, sim_world);
    assert!(e.has_unit && e.complex && e.dead);
    assert_eq!(e.location, Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 });
    assert_eq!(e.transformation.m, moved(10.0, 20.0, 1.0));
    assert_eq!(e.hit_points, 40);
    let plain = ask(&w, &r, 1).emitter_unit(0, sim_world);
    assert!(plain.has_unit && !plain.complex);
    assert_eq!(plain.hit_points, 40);
}

#[test]
fn the_tracer_without_a_list_starts_at_the_stats_default_point() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x40));
    let r = refs(&w);
    let a = ask(&w, &r, 0);
    let sim_world = &mut *owner.0.lock().unwrap();
    let (ends, impact_at) = a.tracer_ends(0, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, None, sim_world);
    assert!(impact_at.is_none());
    assert_eq!(ends.start, Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 });
    assert_eq!(ends.end, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 });
    assert!(!ends.has_target);
}

#[test]
fn the_icons_and_glows_read_the_owner_and_the_tile() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x2d));
    let r = refs(&w);
    let sim_world = &mut *owner.0.lock().unwrap();
    let icon = ask(&w, &r, 0).icon_unit(sim_world);
    assert!(icon.has_unit && icon.land_building && icon.has_player);
    assert_eq!((icon.tile_size, icon.player, icon.x, icon.y), (2, 3, 10.0, 20.0));
    let z = |x: f32, y: f32| x + y;
    let set_up = ask(&w, &r, 1).glow_set_up(&z, sim_world);
    // the plain unit's tile centre (4 + 1, 6 + 1) on the "terrain"
    assert_eq!(set_up, EeGfxGlowSetUp { count: 0, position: Ge3DPoint { x: 5.0, y: 7.0, z: 12.0 } });
    let (place, kept) = ask(&w, &r, 0).glow_place(&z, sim_world);
    // an unfinished land building's glows are hidden
    assert!(!place.show && !place.has_tags);
    assert_eq!(kept.frame, 7);
    assert_eq!(kept.location.m, moved(10.0, 20.0, 1.0), "no list: the location unscaled");
}

#[test]
fn the_members_positions_and_ids() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x2d));
    let r = refs(&w);
    let a = ask(&w, &r, 0);
    assert_eq!(a.plane_model(), ge(0x7500));
    assert!(a.volcano_model().is_null());
    assert_eq!(a.effect_duration(), 1500);
    let sim_world = &mut *owner.0.lock().unwrap();
    assert_eq!(a.tracer_target_id(sim_world), 0xffff_ffff);
    assert_eq!(a.march_unit_id(crate::gfx::effect_rising::LineEnd::From, sim_world), -1);
    let (from, to) = (Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 }, Ge3DPoint { x: 2.0, y: 0.0, z: 0.0 });
    assert_eq!(a.march_ends(&from, &to, sim_world), [from, to]);
    let here = Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 };
    assert_eq!(a.unit_position(sim_world), here);
    assert_eq!(a.complex_position(sim_world), here);
    assert_eq!(a.unit_point(sim_world), here);
    // the plain unit off a tile: its tile's centre at 0
    assert_eq!(ask(&w, &r, 1).unit_point(sim_world), Ge3DPoint { x: 4.5, y: 6.5, z: 0.0 });
    assert_eq!(a.gate_open(sim_world), None, "not a gate");
    let c = a.confirm_unit(sim_world);
    assert_eq!(c.position, here);
    assert!(!c.tree && !c.dead_top, "alive");
}

#[test]
fn marching_lines_resolve_each_unit_endpoint_and_keep_the_fixed_point() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x2d));
    let fixed = Ge3DPoint { x: 7.0, y: 8.0, z: 9.0 };
    let here = Ge3DPoint { x: 10.0, y: 20.0, z: 1.0 };
    let sim_world = &mut *owner.0.lock().unwrap();
    for (from, to, expected) in [
        (&w.none, &w.unit_handles[0], [fixed, here]),
        (&w.unit_handles[0], &w.none, [here, fixed]),
        (&w.unit_handles[0], &w.unit_handles[0], [here, here]),
    ] {
        let r = refs(&w);
        (r.borrow_mut().from_unit, r.borrow_mut().to_unit) = (
            crate::gfx::effect_obj::EffectUnitSlot::held(*from, None),
            crate::gfx::effect_obj::EffectUnitSlot::held(*to, None),
        );
        assert_eq!(ask(&w, &r, 0).march_ends(&fixed, &fixed, sim_world), expected);
    }
}

#[test]
fn tracer_resolves_both_complex_endpoints_and_transforms_the_target_offset() {
    let owner = TestArena::new();
    let w = world(&owner, EffectKind(0x40));
    let r = refs(&w);
    r.borrow_mut().target = crate::gfx::effect_obj::EffectUnitSlot::held(w.unit_handles[0], None);
    use ee_sim::world::effect_store::tracer::{BeamClock, ProjectileClock, Tracer, TracerTick};
    use ee_sim::world::effect_store::{EffectAction, EffectStore, EffectTick, EffectUpdate};

    let beam = ProjectileClock::Beam(BeamClock::new(
        &Tracer { timed: true, ..Default::default() },
        &TracerTick { duration: 4, impact_age: 0.25, has_impact: true, hit_age: 0.9, ..Default::default() },
    ))
    .bind(None, Some(w.unit_ids[0]))
    .with_impact(
        GraphicEffectId::from_handle(22),
        Default::default(),
        Default::default(),
        Ge3DPoint::new(4., 5., 6.),
    );
    let mut store = EffectStore::new();
    store.admit(1, true, 0, Some(beam));
    let mut update = EffectUpdate::new(EffectTick { tick_time: 2., ..Default::default() });
    assert_eq!(update.advance(&mut store), Some(EffectAction::UpdateGoals));
    let Some(EffectAction::Step(1, tick)) = update.advance(&mut store) else { panic!("beam") };
    assert!(tick.linked_impact.unwrap().fixed_position().is_none());
    let sim_world = &mut *owner.0.lock().unwrap();
    let (ends, impact_at) =
        ask(&w, &r, 0).tracer_ends(0, Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 }, tick.linked_impact, sim_world);
    assert_eq!(impact_at, Some(Ge3DPoint::new(14., 25., 7.)));
    assert!(ends.has_target);
    assert_eq!(ends.end, Ge3DPoint { x: 11.0, y: 22.0, z: 4.0 });
}

#[test]
fn tracer_constructor_picks_the_live_targets_point_before_editing_the_beam() {
    use crate::gfx::effect_ctor::{construct, Geometry};
    use crate::gfx::effect_obj::{self, tests::MockUnits};
    use crate::gfx::effect_tracer::EE_GFX_EFFECT_KIND_TRACER_BEAM;
    use crate::gfx::manager_obj::EeGfxEffectArgs;
    use ee_sim::world::effect_store::EffectEntry;

    let (_guard, _effect, _object) = effect_obj::tests::setup();
    let owner = TestArena::new();
    let mut w = world(&owner, EE_GFX_EFFECT_KIND_TRACER_BEAM);
    let (id, target) = w.owner.update(|world| {
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = 2;
        unit.unit.mStats = w.stats;
        unit.physical_model.location.m = moved(13.0, 24.0, 1.0);
        let (id, handle) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        (id, handle)
    });
    w.unit_ids.push(id);

    // Picking a point on a nonzero target consults the effect's unit owner.
    // Doing that inside the record edit would borrow the same arena slot twice.
    let token = EffectScope { graphics: &w.graphics, world: &w.token, session: &w.session };
    let args = EeGfxEffectArgs {
        entry: EffectEntry::BetweenUnits,
        graphic_effect: w.effect.id(),
        unit: w.unit_handles[0],
        to_unit: target,
        ..Default::default()
    };
    let fields = EeDataGraphicEffectFields { mKind: EE_GFX_EFFECT_KIND_TRACER_BEAM.0 as _, ..Default::default() };
    let sim_world = &mut *owner.0.lock().unwrap();
    let (beam, projectile) = construct(
        &MockUnits,
        token,
        &args,
        &fields,
        Geometry::Launch(ee_sim::world::effect_store::tracer::ProjectileLaunch::Beam { tag: 7 }),
        sim_world,
    );
    assert!(projectile.is_some());
    let tracer = effect_obj::with_record(beam, |r| r.tracer).unwrap();
    beam.release(sim_world);

    assert_eq!(tracer.weapon_tag_point, 7);
    assert_eq!(tracer.target_point, Ge3DPoint { x: 0.0, y: 0.0, z: 2.0 });
    // Both graphics use their default point, from (10,20,3) to (13,24,3).
    assert!((tracer.length - 5.0).abs() < 0.001);
}

#[test]
fn the_first_drawing_of_an_unloaded_graphic_asks_for_its_media_once_and_does_not_wait() {
    use crate::gfx::gobj_media::GraphicMediaLoader;
    #[derive(Default)]
    struct Asked(std::sync::Mutex<Vec<std::sync::Arc<GraphicRow>>>);
    impl GraphicMediaLoader for Asked {
        fn want(&self, row: std::sync::Arc<GraphicRow>) {
            self.0.lock().unwrap().push(row);
        }
        fn load(&self, _: &GraphicRow) -> LoadedGraphic {
            LoadedGraphic { mModel: h(0x7300), ..Default::default() }
        }
        fn unload(&self, _: &GraphicRow, _: LoadedGraphic) {
            panic!("a drawing does not unload")
        }
    }
    let loader = std::sync::Arc::new(Asked::default());
    let mut table = GraphicTable::default();
    let mut row = GraphicDefinition::default();
    row.fields.mMediaIndex = 1;
    let handle = table.push_with_media(row, Default::default(), Some(Box::new(GraphicMedia::new(loader.clone()))));
    let graphic = Gobj::of(&table, handle).unwrap();
    assert!(!graphic.is_loaded());
    assert_eq!(graphic.shared_model(), None);
    assert_eq!(graphic.texture(0), None);
    let asked = std::mem::take(&mut *loader.0.lock().unwrap());
    assert_eq!(asked.len(), 1);
    // What the loading thread does with the row.
    GraphicMedia::of(&asked[0]).unwrap().load(&asked[0]);
    assert!(graphic.is_loaded());
    assert_eq!(graphic.shared_model(), h(0x7300));
    assert!(loader.0.lock().unwrap().is_empty());
}
