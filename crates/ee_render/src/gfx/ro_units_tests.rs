use super::*;
use crate::gfx::draw_list::{DrawItem, PlacedModel};
use crate::gfx::raster::LogRaster;
use crate::renderer::posed_models::PosedModel;

fn no_models(_: &mut System, _: bool) {}

fn no_effects(_: &mut System) {}

fn test_object() -> Gobj {
    let mut table = ee_sim::geom::graphic_store::GraphicTable::default();
    let handle = crate::gfx::effect_reads::tests::push_loaded(&mut table, Default::default(), Default::default());
    Gobj::of(&table, ee_sim::world::unit_class_fields::GraphicObjectHandle::from_raw(handle)).unwrap()
}

fn unit() -> EeGfxRenderUnit<'static> {
    let mut t = GeTransformation::IDENTITY;
    t.m[0][3] = 10.0;
    t.m[1][3] = 20.0;
    t.m[2][3] = 1.0;
    EeGfxRenderUnit {
        transformation: t,
        player_color: c(0.5, 0.25, 0.125),
        tint_color: c(0.0, 0.5, 1.0),
        object: Some(test_object()),
        model: EeGfxModel::test_loaded(0x20),
        texture: EeGfxTexture::for_test(0x30),
        center: Ge3DPoint::default(),
        bar: Ge3DPoint { x: 0.0, y: 0.0, z: 2.0 },
        drawn: true,
        alpha_ref: 0.5,
        object_opacity: 0.8,
        object2: None,
        model2: EeGfxModel::NULL,
        texture2: EeGfxTexture::NONE,
        drawn2: false,
        health_bars: &[],
        turret_angles: &[],
        turret_models: &[],
        orbital_angles: &[],
        orbital_models: &[],
        wheel_angles: &[],
        wheel_models: &[],
        name: &[],
        scale: 1.5,
        selection_size: 1.0,
        opacity: 1.0,
        health: -1.0,
        fraction: 0.25,
        sub_model_offset_scale: 0.0,
        fog_scale: 0.6,
        inner_collision_sphere: 0.0,
        category: 3,
        command_type: 0,
        animation: 2,
        current_frame: 4,
        next_frame: 5,
        area_effect_strength: 0,
        air: false,
        waypoint: false,
        fogged: false,
        tinted: false,
        has_sub_model_offset: false,
        second_full_opacity: false,
    }
}

struct Frame<'a> {
    vp: crate::camera::FrameViewport,
    units: Vec<EeGfxRenderUnit<'a>>,
    units0: Vec<u32>,
    selected: Vec<u32>,
}

impl<'a> Frame<'a> {
    fn new(units: Vec<EeGfxRenderUnit<'a>>) -> Frame<'a> {
        let all = (0..units.len() as u32).collect::<Vec<_>>();
        Frame { vp: Default::default(), units, units0: all.clone(), selected: all }
    }
    fn scene(&mut self) -> EeGfxUnitsScene<'_> {
        EeGfxUnitsScene {
            viewport: &self.vp,
            orthographic: false,
            cinematic: false,
            collision_spheres: false,
            interpolate_frames: true,
            model_detail: 0,
            free_camera: false,
            panel_active: false,
            grid_phase: 0.5,
            camera_yaw: 0.0,
            window_width: 1024,
            window_height: 768,
            units: &self.units,
            objects: &[],
            units0: &self.units0,
            units1: &[],
            selected_units: &self.selected,
            objects0: &[],
            objects1: &[],
            selected_objects: &[],
            selected_unit: None,
            selected_object: None,
            ghosts: &[],
            debug_unit: None,
            debug_text: &[],
            draw_effects: &no_effects,
            models: no_models,
        }
    }
}

#[test]
fn the_media_are_loaded_and_released() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| {
        load_media(d, 2);
        0
    });
    let made = x.made_names();
    assert_eq!(made[..7], ["area effect"; 7]);
    assert_eq!(made[7..], ["unit selection"; 3]);
    let textures: Vec<_> = x.calls.iter().filter(|c| c.starts_with("texture ")).cloned().collect();
    assert_eq!(textures[0], "texture textures\\DottedLine 16 false false 0 Wrap Modulate Modulate");
    assert_eq!(textures[1], "texture textures\\UnitCommandConfirmation 16 true true -1 Wrap Modulate Modulate");
    assert_eq!(textures.len(), 6);
    assert_eq!(x.model(area_ring(&x, 1)).triangles.len(), 10);
    assert_eq!(x.model(selection_ring_model(&x, 2)).opacities, vec![1.0; 20]);
    {
        let media = &x.tables.borrow().media;
        assert!(!command_texture_in(media, 1).is_none() && !media.units_textures[LINE_TEXTURE].is_none());
    }
    x.drawn(false, |d| {
        release_media(d);
        0
    });
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("dereference")).count(), 10);
    assert!(command_texture_in(&x.tables.borrow().media, 0).is_none());
}

#[test]
fn air_units_get_the_small_ring_and_ground_units_one_by_size() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| load_media(d, 0));
    let mut air = unit();
    air.air = true;
    let mut big = unit();
    big.selection_size = 2.0;
    let mut f = Frame::new(vec![air, big]);
    let s = f.scene();
    let l = s.lists();
    let small = placed(&x, |d| draw_selection_rings(d, &l));
    assert_eq!(
        small.iter().map(|d| (built(d), d.pose.scale)).collect::<Vec<_>>(),
        [(selection_ring_model(&x, 0), 1.0)]
    );
    let by_size = placed(&x, |d| draw_selection(d, &l, false));
    // size 2 picks the third ring, grown by 0.3
    let [ring] = &by_size[..] else { panic!("{by_size:?}") };
    assert_eq!(built(ring), selection_ring_model(&x, 2));
    assert!((2.59..2.7).contains(&ring.pose.scale), "{}", ring.pose.scale);
    assert_eq!(ring.pose.world_transform, Some(unit().transformation.m));
    assert_eq!(ring.texture, x.tables.borrow().media.units_textures[SELECTION_TEXTURE]);
}

#[test]
fn the_area_effect_ring_is_the_one_of_the_unit_s_strength() {
    let mut x = LogRaster::default();
    x.drawn(false, |d| load_media(d, 0));
    let with = |strength| EeGfxRenderUnit { area_effect_strength: strength, ..unit() };
    let mut f = Frame::new(vec![with(3), with(0), with(7), with(200)]);
    let s = f.scene();
    let l = s.lists();
    let rings = placed(&x, |d| draw_rings(d, &l, 0.0));
    assert_eq!(rings.iter().map(built).collect::<Vec<_>>(), [3, 7, 7].map(|strength| area_ring(&x, strength)));
    assert!(rings.iter().all(|d| d.texture == x.tables.borrow().media.units_textures[AREA_TEXTURE]));
    x.drawn(false, release_media);
    assert!(placed(&x, |d| draw_rings(d, &l, 0.0)).is_empty(), "no ring without its media");
}

/// The built models that `f` draws, over `x`'s media.
fn placed(x: &LogRaster, f: impl FnOnce(&mut DrawList)) -> Vec<PlacedModel> {
    let mut list = x.list(true);
    f(&mut list);
    let draws = list.items().iter().filter_map(|item| match item {
        DrawItem::Placed(draw) => Some((**draw).clone()),
        _ => None,
    });
    draws.collect()
}

fn built(draw: &PlacedModel) -> EeGfxModel {
    EeGfxModel::Built(draw.model)
}

/// The posed draws of a list that `f` records over a scene with an alpha test.
fn posed(f: impl FnOnce(&mut DrawList)) -> Vec<PosedModel> {
    let x = LogRaster { alpha_testing: true, ..LogRaster::default() };
    let mut list = x.list(true);
    f(&mut list);
    let draws = list.items().iter().filter_map(|item| match item {
        DrawItem::Posed(draw) => Some((**draw).clone()),
        _ => None,
    });
    draws.collect()
}

#[test]
fn a_unit_model_takes_its_detail_opacity_and_second_model() {
    let mut u = unit();
    u.object2 = Some(test_object());
    u.model2 = EeGfxModel::test_loaded(0x50);
    u.texture2 = EeGfxTexture::for_test(0x31);
    u.drawn2 = true;
    u.second_full_opacity = true;
    u.opacity = 0.5;
    let mut f = Frame::new(vec![u.clone()]);
    let mut s = f.scene();
    s.model_detail = 1;
    let draw = |u: &EeGfxRenderUnit| {
        posed(|d| {
            let state = d.scene().clone();
            draw_unit_model(d, &s, u, state);
        })
    };
    let draws = draw(&u);
    let [first, second] = &draws[..] else { panic!("{draws:?}") };
    assert_eq!((first.model.index(), first.detail, first.pose.opacity, first.pose.scale), (0x20, 0.4, 0.5, 1.5));
    assert_eq!((first.pose.current_frame, first.pose.next_frame, first.pose.fraction), (4, 5, 0.25));
    assert_eq!(first.pose.world_transform, Some(u.transformation.m));
    // half seen through: it writes no depth, and its texels are tested against its graphic's reference
    assert!(!first.state.depth.write);
    assert_eq!(first.state.alpha_test.map(|t| t.1), Some(127.0));
    assert_eq!(first.state.blend, crate::renderer::models::Blend::Alpha);
    // the second model stands at the same place, solid
    assert_eq!((second.model.index(), second.detail, second.pose.opacity, second.pose.scale), (0x50, 0.8, 1.0, 1.5));
    assert_eq!((second.pose.current_frame, second.pose.world_transform), (0, Some(u.transformation.m)));
    assert_eq!(second.pose.materials[0].texture, Some(u.texture2.material()));
    assert_eq!(second.state, first.state);
    // fainter than the reference: tested against nearly nothing
    u.opacity = 0.25;
    assert_eq!(draw(&u)[0].state.alpha_test.map(|t| t.1), Some(7.0));
    // solid: it writes its depth
    u.opacity = 1.0;
    assert!(draw(&u)[0].state.depth.write);
    u.drawn = false;
    assert!(draw(&u).is_empty());
}

#[test]
fn a_tinted_unit_is_drawn_in_its_fog_band_and_the_others_in_the_scenes_fog() {
    let mut tinted = unit();
    tinted.tinted = true;
    let mut f = Frame::new(vec![tinted, unit()]);
    let s = f.scene();
    let l = s.lists();
    let mut scene = None;
    let draws = posed(|d| {
        d.set_fog(true);
        d.set_fog_range(10.0, 20.0);
        let before = d.scene().clone();
        draw_unit_models(d, &s, &l, l.units0);
        assert_eq!(*d.scene(), before, "the units leave the scene's states as they are");
        scene = Some(before);
    });
    let fogs: Vec<_> = draws.iter().map(|d| d.state.fog.clone().expect("fog")).collect();
    // the band starts 0.6 fog depths before the unit's centre (20 from the camera) and is one deep
    assert_eq!((fogs[0].start, fogs[0].end, fogs[0].color), (-280.0, 220.0, [0, 127, 255]));
    assert_eq!(Some(fogs[1].clone()), scene.unwrap().model_state().fog);
    assert!(draws.iter().all(|d| d.state.culling == CullMode::Cw));
}

#[test]
fn map_objects_face_the_camera_at_their_places() {
    let object = |x: f32, opacity: f32| EeGfxRenderObject {
        location: Ge3DPoint { x, y: 2.0, z: 3.0 },
        model: EeGfxModel::test_loaded(0x20),
        texture: EeGfxTexture::for_test(0x30),
        bar: Ge3DPoint::default(),
        alpha_ref: 0.5,
        object_opacity: 0.75,
        model_scale: 2.0,
        selection_size: 0.0,
        health: 1.0,
        opacity,
        fraction: 0.5,
        current_frame: 1,
        next_frame: 2,
        fogged: false,
    };
    let objects = [object(4.0, 1.0), object(5.0, 0.5), EeGfxRenderObject { model_scale: 0.0, ..object(6.0, 1.0) }];
    let mut f = Frame::new(vec![]);
    let s = EeGfxUnitsScene { objects: &objects, ..f.scene() };
    let draws = posed(|d| draw_object_models(d, &s.lists(), &[1, 2, 0], 0.5, CullMode::None));
    let places: Vec<_> = draws.iter().map(|d| d.pose.world_transform.unwrap().map(|row| row[3])).collect();
    assert_eq!(places, [[5.0, 2.0, 3.0, 1.0], [4.0, 2.0, 3.0, 1.0]]);
    let facing = turned(0.5 - OBJECT_TURN, 0.0);
    assert_eq!(draws[0].pose.world_transform.unwrap()[0][..3], facing.m[0][..3]);
    assert_eq!(
        draws.iter().map(|d| (d.state.depth.write, d.pose.opacity)).collect::<Vec<_>>(),
        [(false, 0.5), (true, 1.0)]
    );
    assert!(draws.iter().all(|d| d.detail == 0.75 && d.pose.scale == 2.0 && d.state.culling == CullMode::None));
}

#[test]
fn the_scene_skips_the_rings_and_bars_in_cinematics() {
    let mut f = Frame::new(vec![unit()]);
    let log = std::cell::RefCell::new(Vec::new());
    let effects = |_: &mut System| log.borrow_mut().push("effects");
    let mut s = f.scene();
    s.cinematic = true;
    s.draw_effects = &effects;
    let mut x = LogRaster { alpha_ref: 0.75, ..LogRaster::default() };
    // in a held system, which nothing in the scene may lock again
    crate::renderer::system::Graphics::new(Default::default())
        .access(|g| render_scene(&s, g, |_, draws, f| x.drawn(draws, f)));
    assert!(!x.calls.iter().any(|c| c.starts_with("depth")));
    assert_eq!(x.calls.last().unwrap(), "alpharef 0.75");
    assert_eq!(*log.borrow(), ["effects"]);
}

#[test]
fn labels_are_a_blank_led_command_name_or_the_debug_label() {
    let named = b" Name";
    let plain = b"Name";
    let debug = b"Debug";
    let mut a = unit();
    a.command_type = 1;
    a.name = named;
    let mut b = unit();
    b.command_type = 1;
    b.name = plain;
    let mut d = unit();
    d.player_color = c(0.25, 0.0, 0.0);
    let mut f = Frame::new(vec![a, b, d, unit()]);
    let mut s = f.scene();
    s.debug_unit = Some(2);
    s.debug_text = debug;
    let mut x = LogRaster::default();
    x.drawn(false, |l| draw_labels(l, &s));
    let labels: Vec<_> = x.calls.iter().map(|c| c.split(' ').nth(1).unwrap_or("").to_string()).collect();
    assert_eq!(labels, ["", "Debug"]);
    assert!(x.calls[1].contains(" 0.25 "));
}

#[test]
fn a_placement_outlines_land_buildings_in_batches() {
    let mut g = EeGfxGhostRecord {
        unit: unit(),
        heights: [[0.0; 12]; 12],
        cells: [[1; 12]; 12],
        tile_x: 4,
        tile_y: 5,
        grid_size: 3,
        can_place: true,
        land_building: true,
    };
    let mut f = Frame::new(vec![]);
    let s = f.scene();
    let mut x = LogRaster::default();
    x.drawn(true, |d| {
        draw_placement(d, &s, &g);
        0
    });
    assert!(x.calls.iter().any(|c| c.starts_with("lines ") && c.ends_with(" 0.5 3.5")));
    assert_eq!(x.calls.last().unwrap(), "zcompare 2");
    let mut list = LogRaster { fog: true, ..LogRaster::default() }.list(true);
    draw_placement(&mut list, &s, &g);
    assert!(list.scene().fog_on, "what is drawn after it stays in the fog");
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
    crate::gfx::ro_media::model(x.tables.borrow().media.area_rings[strength - 1])
}

/// The selection ring of `size` in `x`'s media.
fn selection_ring_model(x: &LogRaster, size: usize) -> EeGfxModel {
    crate::gfx::ro_media::model(x.tables.borrow().media.selection_rings[size])
}

#[test]
fn a_bar_is_its_part_and_the_rest_each_in_its_own_colours() {
    let bars = |health: f32| -> Vec<[EeGfxColor; 4]> {
        let units = [EeGfxRenderUnit { health, ..unit() }];
        let mut f = Frame::new(units.to_vec());
        let s = f.scene();
        let mut list = LogRaster::default().list(true);
        draw_unit_bars(&mut list, &s, &bar_sizes(1024, 768), &units[0]);
        let colors = list.items().iter().filter_map(|item| match item {
            DrawItem::Bar { colors, .. } => Some(*colors),
            _ => None,
        });
        colors.collect()
    };
    let (part, rest) = (|color| bar_colors(color, 1), |color| bar_colors(color, 0));
    assert_eq!(bars(1.0), [part(HEALTH_COLOR), rest(HEALTH_COLOR)]);
    assert_eq!(bars(0.5), [rest(HEALTH_COLOR), part(HEALTH_COLOR), rest(HEALTH_BACK_COLOR), part(HEALTH_BACK_COLOR)]);
    assert_eq!(bars(0.0), [part(HEALTH_BACK_COLOR), rest(HEALTH_BACK_COLOR)]);
    assert!(bars(-1.0).is_empty(), "no health, no bar");
}
