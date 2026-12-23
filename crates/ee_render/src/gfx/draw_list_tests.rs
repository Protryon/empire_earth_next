use super::*;
use crate::gfx::raster::LogRaster;

fn reads() -> SceneReads {
    let x = LogRaster::default();
    let mut r = x.scene_reads();
    r.fog = FogAnswer::Computed;
    r
}

#[test]
fn the_getters_follow_the_lists_own_changes() {
    let mut l = DrawList::new(
        Resources::Log { tables: Default::default(), texture_32bit: false, vertices: Vec::new() },
        reads(),
    );
    assert!(!l.get_fog());
    l.set_fog(true);
    l.set_zbuffer(ZBufferMode::TestAndWrite);
    l.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    l.set_ambient(EeGfxColor { red: 0.5, green: 0.25, blue: 1.0 });
    assert_eq!(
        (l.get_fog(), l.get_zbuffer(), l.get_blending()),
        (true, ZBufferMode::TestAndWrite, (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha))
    );
    assert_eq!(l.get_ambient(), EeGfxColor { red: 0.5, green: 0.25, blue: 1.0 });
    assert_eq!(l.items().len(), 4);
}

#[test]
fn a_lighting_set_up_changes_the_answers_as_the_rasterizer() {
    let mut l = DrawList::new(
        Resources::Log { tables: Default::default(), texture_32bit: false, vertices: Vec::new() },
        reads(),
    );
    l.set_fog(true);
    l.lighting(EeGfxLighting::FogOff);
    assert!(!l.get_fog());
    assert_eq!(l.items().last(), Some(&DrawItem::Lighting(EeGfxLighting::FogOff)));
}

#[test]
fn the_fog_factor_is_the_pickers_and_turns_the_fog_off() {
    let mut r = reads();
    r.state.set_fog_range(10.0, 20.0);
    let mut l =
        DrawList::new(Resources::Log { tables: Default::default(), texture_32bit: false, vertices: Vec::new() }, r);
    let at = Ge3DPoint::new(0.0, 15.0, 0.0);
    // no fog: 1, the state left as it is
    l.set_fog(true);
    assert_eq!(l.fog_factor(&at, false), 1.0);
    assert!(l.get_fog());
    // fog: half way through the range (the identity camera: the distance is y), the fog off
    assert_eq!(l.fog_factor(&at, true), 0.5);
    assert!(!l.get_fog());
    assert_eq!(l.fog_factor(&Ge3DPoint::new(0.0, 5.0, 0.0), true), 1.0);
    assert_eq!(l.fog_factor(&Ge3DPoint::new(0.0, 25.0, 0.0), true), 0.0);
}

#[test]
fn a_replay_logs_what_direct_calls_logged() {
    let m = EeGfxModel::test_loaded(3);
    let t = GeTransformation::IDENTITY;
    let mut x = LogRaster { fog: true, fog_value: 0.75, ..LogRaster::default() };
    let mut l = DrawList::new(x.resources(), x.scene_reads());
    l.set_alpha_ref(0.5);
    let fog = l.get_fog();
    l.set_zbuffer(ZBufferMode::TestOnly);
    l.lighting(EeGfxLighting::White);
    let value = l.fog_factor(&Ge3DPoint::new(1.0, 2.0, 3.0), fog);
    l.model_transform(m, &t);
    l.model_scale(m, value);
    assert_eq!(l.model_draw(m, 1.0), 0);
    l.sprite(SpriteKind::Ground, &Ge3DPoint::new(1.0, 2.0, 3.0), EeGfxColor::default(), 0.5, 2.0, 1.0, 1.0, 0.0);
    l.set_fog(fog);
    // the lines the rasterizer trait logged for the same calls made directly
    assert_eq!(
        l.log_lines(&mut x),
        [
            "alpharef 0.5",
            "zbuffer 2",
            "lighting White",
            "fogfactor 1 2 3 1",
            "transform 0 0 0",
            "scale 0.75",
            "draw 1",
            "sprite 1 1 2 3 color 0 0 0 rotation 0.5 size 2 1 1 0",
            "fog 1",
        ]
    );
}

#[test]
fn an_operation_without_reads_replays_its_items() {
    let mut x = LogRaster::default();
    let result = x.drawn(false, |l| {
        l.depth_range(0.0, 0.5);
        7
    });
    assert_eq!(result, 7);
    assert_eq!(x.calls, ["depth 0 0.5"]);
}

#[test]
fn raster_text_stops_at_the_first_nul() {
    assert_eq!(visible_text(b""), b"");
    assert_eq!(visible_text("café".as_bytes()), "café".as_bytes());
    assert_eq!(visible_text(b"label\0padding"), b"label");
}

#[test]
fn replayed_texts_end_at_their_first_nul() {
    assert_eq!(visible_text(b"goal\0tail"), b"goal");
    assert_eq!(visible_text(b"unit"), b"unit");
    assert_eq!(visible_text(b""), b"");
}

/// A raster table whose replay calls do nothing and whose reads answer defaults.
fn quiet_table() -> EeGfxRaster {
    EeGfxRaster {
        lighting: |_, _| {},
        model_draw: |_, _, _| {},
        depth_range: |_, _, _| {},
        frame_view: |_| (GeViewport::default(), false),
        draw_text: |_, _, _, _, _| {},
        load_texture: |_, _, _| EeGfxTexture::NONE,
        screen_line: |_, _, _, _, _, _, _| 0,
        texture_32bit: || true,
        bar_set: |_, _, _, _| {},
        bar_draw: |_, _| {},
        screen_lines: |_, _, _, _| {},
        label: |_, _| {},
        camera_inverse: |_| GeTransformation::IDENTITY,
        batch_draw: |_, _, _, _| {},
        can_modulate_alpha: || true,
        lighting_inputs: |_| EeGfxLightingInputs::default(),
    }
}

#[test]
fn a_held_list_builds_reads_and_replays_in_its_system_without_locking() {
    crate::gfx::raster::no_system::held(|system| {
        let camera = crate::renderer::scene_state::SceneCamera { yaw: 0.5, pitch: -0.25, ..Default::default() };
        let scene = system.renderer().scene_state_mut();
        (scene.culling, scene.camera) = (CullMode::Ccw, camera);
        let (culling, model, count, turned) = quiet_table().drawn_in(system, true, |l| {
            let model = l.create_model(ModelCounts { polygons: 2, vertices: 4 }, "held", 1);
            l.set_alpha_ref(0.5);
            l.set_fog(true);
            (l.get_culling(), model, l.vertex_count(model), (l.camera_yaw(), l.camera_pitch()))
        });
        assert_eq!(culling, CullMode::Ccw, "the reads are the held renderer's scene state");
        assert_eq!(turned, (0.5, -0.25), "and so is the camera");
        assert!(matches!(model, EeGfxModel::Built(_)));
        assert_eq!(count, 4);
        let scene = system.renderer().scene_state_mut();
        assert_eq!((scene.alpha_ref, scene.fog_on), (0.5, true), "replayed into the held renderer");
    });
}

#[test]
fn replay_keeps_typed_states_and_their_device_values() {
    use crate::renderer::lights::SceneLights;
    use crate::renderer::models::Blend;

    crate::gfx::raster::no_system::held(|system| {
        quiet_table().drawn_in(system, true, |list| {
            list.set_culling(CullMode::Cw);
            list.set_blending(BlendFactor::InvDestAlpha, BlendFactor::DestColor);
            list.set_zbuffer(ZBufferMode::TestAndWrite);
            list.set_zcompare(CompareFunction::LessEqual);
            assert_eq!(list.get_culling(), CullMode::Cw);
            assert_eq!(list.get_zcompare(), CompareFunction::LessEqual);
        });
        let state = system.renderer().scene_state().model_state(&SceneLights::default());
        assert_eq!(state.culling, CullMode::Cw);
        assert_eq!(state.blend, Blend::Other(BlendFactor::InvDestAlpha, BlendFactor::DestColor));
        assert_eq!(state.depth.test, Some(CompareFunction::LessEqual));
        assert!(state.depth.write);
    });
}

#[test]
fn frame_texture_load_uses_the_held_library() {
    let mut table = quiet_table();
    table.load_texture = |library, name, _| {
        assert_eq!(format!("{library:p}"), name);
        EeGfxTexture::NONE
    };
    crate::gfx::raster::no_system::held(|system| {
        let expected = format!("{:p}", system.renderer().media().textures.as_ref());
        table.drawn_in(system, false, |list| {
            let _ = list.load_texture(&expected, &Default::default());
        });
    });
}

#[test]
fn frame_media_is_read_from_the_held_renderer() {
    use crate::gfx::{ro_terrain, shadows};

    crate::gfx::raster::no_system::held(|system| {
        let (cloud, star) = ro_terrain::sky_textures(system);
        assert!(cloud.is_none() && star.is_none());
        let quad = quiet_table().drawn_in(system, false, shadows::create_shadow_model);
        assert!(matches!(quad, EeGfxModel::Built(_)));
        assert_eq!(shadows::shadow_model(system), quad);
        quiet_table().drawn_in(system, false, shadows::release_shadow_model);
        assert_eq!(shadows::shadow_model(system), EeGfxModel::NULL);
    });
}

#[test]
#[should_panic(expected = "locked again")]
fn a_lock_inside_a_held_system_fails_the_test() {
    crate::gfx::raster::no_system::held(|_| crate::gfx::raster::Graphics::default().access(|_| ()));
}
