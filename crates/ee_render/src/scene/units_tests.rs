use super::*;
use crate::renderer::posed_models::PosedModel;
use crate::scene::draw_list::DrawItem;
use crate::scene::draw_names::{log_id, LogRaster};
use crate::scene::gobj_media::LoadedGraphic;

fn no_models(_: &mut System, _: bool) {}

fn no_effects(_: &mut System) {}

/// The graphic of the tests: the model 0x20 with the texture 0x30 in the animations 0 and 2, and as the one of all
/// animations 0x50 with 0x31.
fn test_graphic(drawn: bool) -> Gobj {
    let mut row = ee_sim::geom::graphic_store::GraphicDefinition::default();
    (row.fields.alpha_reference, row.fields.opacity, row.fields.is_drawn) = (0.5, 0.8, drawn);
    let model = |n| match EeGfxModel::test_loaded(n) {
        EeGfxModel::Loaded(model) => Some(model),
        _ => None,
    };
    let texture = |n| EeGfxTexture::for_test(n).material().map(|m| m.texture);
    let mut loaded = LoadedGraphic { model: model(0x50), texture: texture(0x31), ..Default::default() };
    for animation in [0, 2] {
        (loaded.models[animation], loaded.textures[animation]) = (model(0x20), texture(0x30));
    }
    let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = crate::effects::reads::tests::push_loaded(&mut table, row, loaded);
    Gobj::of(&table, handle).unwrap()
}

fn unit() -> RenderUnit {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 10.0;
    t.m[1][3] = 20.0;
    t.m[2][3] = 1.0;
    RenderUnit {
        transformation: t,
        player_color: [0.5, 0.25, 0.125],
        tint_color: [0.0, 0.5, 1.0],
        graphic: Some(test_graphic(true)),
        scale: 1.5,
        selection_size: 1.0,
        opacity: 1.0,
        fraction: 0.25,
        fog_scale: 0.6,
        category: EEUnitCategory::kUnitCategoryAirplane,
        animation: 2,
        current_frame: 4,
        next_frame: 5,
        ..Default::default()
    }
}

struct Frame {
    vp: crate::camera::FrameViewport,
    lists: FrameLists,
}

impl Frame {
    /// The units, each solid and selected.
    fn new(units: impl IntoIterator<Item = RenderUnit>) -> Frame {
        let mut lists = FrameLists::default();
        for unit in units {
            let slot = lists.add_unit(unit);
            lists.insert_unit(Layer::Solid, None, slot);
            lists.select_unit(slot);
        }
        Frame { vp: Default::default(), lists }
    }
    fn scene(&self) -> EeGfxUnitsScene<'_> {
        EeGfxUnitsScene {
            viewport: &self.vp,
            orthographic: false,
            cinematic: false,
            collision_spheres: false,
            interpolate_frames: true,
            model_detail: ModelDetail::Low,
            free_camera: false,
            panel_active: false,
            grid_phase: 0.5,
            camera_yaw: 0.0,
            window_width: 1024,
            window_height: 768,
            lists: &self.lists,
            draw_effects: &no_effects,
            models: no_models,
        }
    }
}

#[test]
fn the_media_are_loaded_and_released() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| {
        load_media(d, ModelDetail::High);
        0
    });
    let made = x.made_names();
    assert_eq!(made[..7], ["area effect"; 7]);
    assert_eq!(made[7..], ["unit selection"; 3]);
    let textures: Vec<_> = x.calls.iter().filter(|c| c.starts_with("texture ")).cloned().collect();
    assert_eq!(textures[0], "texture textures\\UnitCommandConfirmation 16 true true -1 Wrap Modulate Modulate");
    assert_eq!(textures.len(), 5);
    assert_eq!(x.model(area_ring(&x, 1)).triangles.len(), 10);
    assert_eq!(x.model(selection_ring_model(&x, 2)).opacities, vec![1.0; 20]);
    {
        let media = &x.tables.borrow().media;
        assert!(!command_texture_in(media, CommandPicture::Path).is_none() && !media.selection_texture.is_none());
    }
    x.drawn(false, |d| {
        release_media(d);
        0
    });
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("dereference")).count(), 10);
    assert!(command_texture_in(&x.tables.borrow().media, CommandPicture::Unit).is_none());
}

#[test]
fn air_units_get_the_small_ring_and_ground_units_one_by_size() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| load_media(d, ModelDetail::Low));
    let mut air = unit();
    air.air = true;
    let mut big = unit();
    big.selection_size = 2.0;
    let f = Frame::new([air, big]);
    let small = placed(&x, |d| draw_selection_rings(d, &f.lists));
    assert_eq!(small.iter().map(|d| (d.model, d.pose.scale)).collect::<Vec<_>>(), [(selection_ring_model(&x, 0), 1.0)]);
    let by_size = placed(&x, |d| draw_selection(d, &f.lists, false));
    // size 2 picks the third ring, grown by 0.3
    let [ring] = &by_size[..] else { panic!("{by_size:?}") };
    assert_eq!(ring.model, selection_ring_model(&x, 2));
    assert!((2.59..2.7).contains(&ring.pose.scale), "{}", ring.pose.scale);
    assert_eq!(ring.pose.world_transform, Some(unit().transformation.m));
    assert_eq!(texture_of(ring), x.tables.borrow().media.selection_texture);
}

#[test]
fn the_area_effect_ring_is_the_one_of_the_unit_s_strength() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| load_media(d, ModelDetail::Low));
    let with = |strength| RenderUnit { area_effect_strength: strength, ..unit() };
    let f = Frame::new([with(3), with(0), with(7), with(200)]);
    let rings = placed(&x, |d| draw_rings(d, &f.lists, 0.0));
    assert_eq!(rings.iter().map(|d| d.model).collect::<Vec<_>>(), [3, 7, 7].map(|strength| area_ring(&x, strength)));
    assert!(rings.iter().all(|d| texture_of(d) == x.tables.borrow().media.area_ring_texture));
    x.drawn(false, release_media);
    assert!(placed(&x, |d| draw_rings(d, &f.lists, 0.0)).is_empty(), "no ring without its media");
}

/// The models that `f` draws, over `x`'s media.
fn placed(x: &LogRaster, f: impl FnOnce(&mut DrawList)) -> Vec<PosedModel> {
    let mut list = x.list(true);
    f(&mut list);
    draws(&list)
}

fn draws(list: &DrawList) -> Vec<PosedModel> {
    let draws = list.items().iter().filter_map(|item| match item {
        DrawItem::Posed(draw) => Some((**draw).clone()),
        _ => None,
    });
    draws.collect()
}

fn texture_of(draw: &PosedModel) -> EeGfxTexture {
    EeGfxTexture::new(draw.pose.materials[0].texture.expect("a texture"))
}

/// The posed draws of a list that `f` records over a scene with an alpha test.
fn posed(f: impl FnOnce(&mut DrawList)) -> Vec<PosedModel> {
    let x = LogRaster { alpha_testing: true, ..LogRaster::default() };
    let mut list = x.list(true);
    f(&mut list);
    draws(&list)
}

#[test]
fn a_unit_model_takes_its_detail_opacity_and_second_model() {
    let mut u = unit();
    u.scaffolding = Some(test_graphic(true));
    u.second_full_opacity = true;
    u.opacity = 0.5;
    let f = Frame::new([]);
    let mut s = f.scene();
    s.model_detail = ModelDetail::Medium;
    let draw = |u: &RenderUnit| {
        posed(|d| {
            let state = d.scene().clone();
            draw_unit_model(d, &s, u, state);
        })
    };
    let draws = draw(&u);
    let [first, second] = &draws[..] else { panic!("{draws:?}") };
    assert_eq!((log_id(first.model), first.detail, first.pose.opacity, first.pose.scale), (0x20, 0.4, 0.5, 1.5));
    assert_eq!((first.pose.current_frame, first.pose.next_frame, first.pose.fraction), (4, 5, 0.25));
    assert_eq!(first.pose.world_transform, Some(u.transformation.m));
    // half seen through: it writes no depth, and its texels are tested against its graphic's reference
    assert!(!first.state.depth.write);
    assert_eq!(first.state.alpha_test.map(|t| t.1), Some(127.0));
    assert_eq!(first.state.blend, crate::renderer::models::Blend::Alpha);
    // the second model stands at the same place, solid
    assert_eq!((log_id(second.model), second.detail, second.pose.opacity, second.pose.scale), (0x50, 0.8, 1.0, 1.5));
    assert_eq!((second.pose.current_frame, second.pose.world_transform), (0, Some(u.transformation.m)));
    assert_eq!(second.pose.materials[0].texture, Some(EeGfxTexture::for_test(0x31).material()));
    assert_eq!(second.state, first.state);
    // fainter than the reference: tested against nearly nothing
    u.opacity = 0.25;
    assert_eq!(draw(&u)[0].state.alpha_test.map(|t| t.1), Some(7.0));
    // solid: it writes its depth
    u.opacity = 1.0;
    assert!(draw(&u)[0].state.depth.write);
    u.scaffolding = Some(test_graphic(false));
    assert_eq!(draw(&u).len(), 1);
    u.graphic = Some(test_graphic(false));
    assert!(draw(&u).is_empty());
}

#[test]
fn a_tinted_unit_is_drawn_in_its_fog_band_and_the_others_in_the_scenes_fog() {
    let mut tinted = unit();
    tinted.is_tinted = true;
    let f = Frame::new([tinted, unit()]);
    let s = f.scene();
    let mut scene = None;
    let draws = posed(|d| {
        d.set_fog(true);
        let before = d.scene().clone();
        f.lists.units_in(Layer::Solid).for_each(|u| draw_unit(d, &s, u));
        assert_eq!(*d.scene(), before, "the units leave the scene's states as they are");
        scene = Some(before);
    });
    let fogs: Vec<_> = draws.iter().map(|d| d.state.fog.expect("fog")).collect();
    // the band starts 0.6 fog depths before the unit's centre (20 from the camera) and is one deep
    assert_eq!((fogs[0].start, fogs[0].end, fogs[0].color), (-280.0, 220.0, [0, 127, 255]));
    assert_eq!(Some(fogs[1]), scene.unwrap().model_state().fog);
    assert!(draws.iter().all(|d| d.state.culling == CullMode::Cw));
}

#[test]
fn map_objects_face_the_camera_at_their_places() {
    let object = |x: f32, opacity: f32| RenderObject {
        location: [x, 2.0, 3.0],
        graphic: Some(test_graphic(true)),
        model_scale: 2.0,
        health: 1.0,
        opacity,
        fraction: 0.5,
        current_frame: 1,
        next_frame: 2,
        ..Default::default()
    };
    let objects = [object(5.0, 0.5), RenderObject { model_scale: 0.0, ..object(6.0, 1.0) }, object(4.0, 1.0)];
    let draws = posed(|d| objects.iter().for_each(|o| draw_object_model(d, o, 0.5, CullMode::None)));
    let places: Vec<_> = draws.iter().map(|d| d.pose.world_transform.unwrap().map(|row| row[3])).collect();
    assert_eq!(places, [[5.0, 2.0, 3.0, 1.0], [4.0, 2.0, 3.0, 1.0]]);
    let facing = turned(0.5 - OBJECT_TURN, 0.0);
    assert_eq!(draws[0].pose.world_transform.unwrap()[0][..3], facing.m[0][..3]);
    assert_eq!(
        draws.iter().map(|d| (d.state.depth.write, d.pose.opacity)).collect::<Vec<_>>(),
        [(false, 0.5), (true, 1.0)]
    );
    assert!(draws.iter().all(|d| d.detail == 0.8 && d.pose.scale == 2.0 && d.state.culling == CullMode::None));
}

/// Which way a unit and an object that are seen through stand to each other decides who is drawn first, not their kind
/// or their texture.
#[test]
fn what_is_seen_through_is_drawn_from_far_to_near() {
    let mut f = Frame::new([]);
    for (texture, y) in [(3, 20.0), (1, 50.0), (2, 30.0)] {
        let mut u = unit();
        u.transformation.m[1][3] = y;
        let slot = f.lists.add_unit(u);
        f.lists.insert_unit(Layer::SeeThrough, AnimatedTextureId::from_raw(texture), slot);
    }
    for y in [15.0, 40.0] {
        let slot = f.lists.add_object(RenderObject { location: [10.0, y, 1.0], ..Default::default() });
        f.lists.insert_object(Layer::SeeThrough, None, slot);
    }
    f.lists.finish();
    // the camera at the origin looks along y
    let depths: Vec<_> = far_first(&f.scene())
        .iter()
        .map(|model| match model {
            SeenThrough::Unit(u) => ("unit", u.transformation.m[1][3]),
            SeenThrough::Object(o) => ("object", o.location[1]),
        })
        .collect();
    assert_eq!(depths, [("unit", 50.0), ("object", 40.0), ("unit", 30.0), ("unit", 20.0), ("object", 15.0)]);
}

#[test]
fn the_scene_skips_the_rings_and_bars_in_cinematics() {
    let f = Frame::new([unit()]);
    let log = std::cell::RefCell::new(Vec::new());
    let effects = |_: &mut System| log.borrow_mut().push("effects");
    let mut s = f.scene();
    s.cinematic = true;
    s.draw_effects = &effects;
    let mut x = LogRaster::default();
    let mut passes = |s: &EeGfxUnitsScene<'_>| {
        let mut passes = Vec::new();
        // in a held system, which nothing in the scene may lock again
        crate::renderer::system::Graphics::new(Default::default()).access(|g| {
            render_scene(s, g, |_, pass, f| {
                passes.push(pass);
                x.drawn(true, f)
            })
        });
        passes
    };
    assert_eq!(passes(&s), [ScenePass::Models, ScenePass::Models]);
    assert_eq!(*log.borrow(), ["effects"]);
    s.cinematic = false;
    assert_eq!(passes(&s), [ScenePass::Rings, ScenePass::Models, ScenePass::Models, ScenePass::AirRings]);
}

#[test]
fn labels_are_a_blank_led_command_name_or_the_debug_label() {
    let named = b" Name";
    let plain = b"Name";
    let debug = b"Debug";
    let mut a = unit();
    a.command = ee_sim::unit_ids::EEUnitActionID::kActionTakeoff;
    a.name = named.to_vec();
    let mut b = unit();
    b.command = ee_sim::unit_ids::EEUnitActionID::kActionTakeoff;
    b.name = plain.to_vec();
    let mut d = unit();
    d.player_color = [0.25, 0.0, 0.0];
    let mut f = Frame::new([a, b]);
    let slot = f.lists.add_unit(d);
    f.lists.add_unit(unit());
    f.lists.set_label(slot, debug.to_vec());
    let mut x = LogRaster::default();
    x.drawn(false, |l| draw_labels(l, &f.scene()));
    let labels: Vec<_> = x.calls.iter().map(|c| c.split(' ').nth(1).unwrap_or("").to_string()).collect();
    assert_eq!(labels, ["", "Debug"]);
    assert!(x.calls[1].contains(" 0.25 "));
}

#[test]
fn a_placement_outlines_land_buildings_in_batches() {
    let mut g = RenderGhost {
        unit: RenderUnit { grid_size: 3, can_place: true, ..unit() },
        heights: [[0.0; 12]; 12],
        usable: [[true; 12]; 12],
        tile_x: 4,
        tile_y: 5,
        land_building: true,
    };
    let f = Frame::new([]);
    let s = f.scene();
    let mut x = LogRaster::default();
    x.drawn(true, |d| {
        draw_placement(d, &s, &g);
        0
    });
    assert!(x.calls.iter().any(|c| c.starts_with("lines ") && c.ends_with(" 0.5 3.5")));
    g.land_building = false;
    g.unit.scale = 0.0;
    let mut x = LogRaster::default();
    x.drawn(true, |d| {
        draw_placement(d, &s, &g);
        0
    });
    assert!(x.calls.is_empty());
}

/// The area ring of `strength` in `x`'s media.
fn area_ring(x: &LogRaster, strength: usize) -> EeGfxModel {
    crate::scene::media::model(x.tables.borrow().media.area_rings[strength - 1])
}

/// The selection ring of `size` in `x`'s media.
fn selection_ring_model(x: &LogRaster, size: usize) -> EeGfxModel {
    crate::scene::media::model(x.tables.borrow().media.selection_rings[size])
}

#[test]
fn a_bar_is_its_part_and_the_rest_each_in_its_own_colours() {
    let bars = |power: Option<f32>| -> Vec<[EeGfxColor; 4]> {
        let f = Frame::new([]);
        let mut list = LogRaster::default().list(true);
        draw_unit_bars(&mut list, &f.scene(), &bar_sizes(1024, 768), &RenderUnit { power, ..unit() });
        let colors = list.items().iter().filter_map(|item| match item {
            DrawItem::Bar { colors, .. } => Some(*colors),
            _ => None,
        });
        colors.collect()
    };
    let (part, rest) = (|color| bar_colors(color, 1), |color| bar_colors(color, 0));
    assert_eq!(bars(Some(1.0)), [part(POWER_COLOR), rest(POWER_COLOR)]);
    assert_eq!(bars(Some(0.5)), [rest(POWER_COLOR), part(POWER_COLOR), rest(POWER_BACK_COLOR), part(POWER_BACK_COLOR)]);
    assert_eq!(bars(Some(0.0)), [part(POWER_BACK_COLOR), rest(POWER_BACK_COLOR)]);
    assert!(bars(None).is_empty(), "no power, no bar");
}
