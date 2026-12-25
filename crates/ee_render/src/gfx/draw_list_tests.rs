use super::*;
use crate::gfx::raster::LogRaster;
use crate::media::GameMedia;
use crate::renderer::system::Graphics;
use crate::renderer::texture_blocks::TextureFile;
use crate::renderer::texture_files::TexturePack;
use crate::renderer::textures::{TextureLibrary, TextureSource};
use ee_base::png::{PngFrame, PngTexture};
use std::sync::Arc;

fn reads() -> SceneReads {
    let x = LogRaster::default();
    let mut r = x.scene_reads();
    r.fog = FogAnswer::Computed;
    r
}

#[test]
fn the_states_follow_the_lists_own_changes() {
    let mut l = DrawList::new(Resources::Log { tables: Default::default(), vertices: Vec::new() }, reads());
    assert!(!l.reads().state.fog_on);
    l.set_fog(true);
    l.set_zbuffer(ZBufferMode::TestAndWrite);
    l.set_blending(BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha);
    l.set_ambient(EeGfxColor { red: 0.5, green: 0.25, blue: 1.0 });
    let state = &l.reads().state;
    assert_eq!(
        (state.fog_on, state.z_buffer, state.blending),
        (true, ZBufferMode::TestAndWrite, (BlendFactor::SrcAlpha, BlendFactor::InvSrcAlpha))
    );
    assert_eq!(state.ambient_color(), [0.5, 0.25, 1.0]);
    assert_eq!(l.items().len(), 4);
}

#[test]
fn a_lighting_set_up_changes_the_answers_as_the_rasterizer() {
    let mut l = DrawList::new(Resources::Log { tables: Default::default(), vertices: Vec::new() }, reads());
    l.set_fog(true);
    l.lighting(EeGfxLighting::FogOff);
    assert!(!l.reads().state.fog_on);
    assert_eq!(l.items().last(), Some(&DrawItem::Note("lighting FogOff".to_owned())));
}

#[test]
fn the_fog_factor_is_the_pickers_and_turns_the_fog_off() {
    let list = |pass_fog| {
        let mut r = reads();
        r.state.set_fog_range(10.0, 20.0);
        r.state.fog_on = pass_fog;
        DrawList::new(Resources::Log { tables: Default::default(), vertices: Vec::new() }, r)
    };
    let at = Ge3DPoint::new(0.0, 15.0, 0.0);
    // a pass without fog: 1, the state left as it is
    let mut l = list(false);
    l.set_fog(true);
    assert_eq!(l.fog_factor(&at), 1.0);
    assert!(l.reads().state.fog_on);
    // with fog: half way through the range (the identity camera: the distance is y), the fog off
    let mut l = list(true);
    assert_eq!(l.fog_factor(&at), 0.5);
    assert!(!l.reads().state.fog_on);
    // the pass's fog still counts for the next piece
    assert_eq!(l.fog_factor(&Ge3DPoint::new(0.0, 5.0, 0.0)), 1.0);
    assert_eq!(l.fog_factor(&Ge3DPoint::new(0.0, 25.0, 0.0)), 0.0);
}

#[test]
fn a_replay_logs_what_direct_calls_logged() {
    let m = EeGfxModel::test_loaded(3);
    let t = GeTransformation::IDENTITY;
    let mut x = LogRaster { fog: true, fog_value: 0.75, ..LogRaster::default() };
    let mut l = DrawList::new(x.resources(), x.scene_reads());
    l.set_alpha_ref(0.5);
    l.set_zbuffer(ZBufferMode::TestOnly);
    l.lighting(EeGfxLighting::White);
    let value = l.fog_factor(&Ge3DPoint::new(1.0, 2.0, 3.0));
    l.model_transform(m, &t);
    l.model_scale(m, value);
    l.model_draw(m, 1.0);
    l.sprite(SpriteKind::Ground, &Ge3DPoint::new(1.0, 2.0, 3.0), EeGfxColor::default(), 0.5, 2.0, 1.0, 1.0, 0.0);
    l.set_fog(true);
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
        l.model_scale(EeGfxModel::NULL, 0.5);
        7
    });
    assert_eq!(result, 7);
    assert_eq!(x.calls, ["scale 0.5"]);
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

fn held<R>(f: impl FnOnce(&mut System) -> R) -> R {
    Graphics::new(GameMedia::default()).access(f)
}

#[test]
fn a_held_list_builds_reads_and_replays_in_its_system_without_locking() {
    held(|system| {
        system.renderer().scene_view_mut().camera = SceneCamera { yaw: 0.5, pitch: -0.25, ..Default::default() };
        let scene = SceneState { culling: CullMode::Ccw, ..SceneState::default() };
        let (culling, model, count, turned) = system.drawn_in(scene, |l| {
            let model = l.create_model(ModelCounts { polygons: 2, vertices: 4 }, "held", 1);
            l.set_alpha_ref(0.5);
            (l.reads().state.culling, model, l.vertex_count(model), (l.camera_yaw(), l.camera_pitch()))
        });
        assert_eq!(culling, CullMode::Ccw, "the reads are the pass's states");
        assert_eq!(turned, (0.5, -0.25), "and the frame's camera");
        assert!(matches!(model, EeGfxModel::Built(_)));
        assert_eq!(count, 4);
    });
}

#[test]
fn a_draw_takes_the_states_the_list_has_changed() {
    use crate::renderer::models::Blend;

    let mut list = LogRaster::default().list(true);
    list.set_culling(CullMode::Cw);
    list.set_blending(BlendFactor::InvDestAlpha, BlendFactor::DestColor);
    list.set_zbuffer(ZBufferMode::TestAndWrite);
    list.set_zcompare(CompareFunction::LessEqual);
    let state = &list.reads().state;
    assert_eq!((state.culling, state.z_compare), (CullMode::Cw, CompareFunction::LessEqual));
    list.model_draw(EeGfxModel::test_loaded(3), 1.0);
    let Some(DrawItem::Posed(draw)) = list.items().last() else { panic!("{:?}", list.items()) };
    let state = &draw.state;
    assert_eq!(state.culling, CullMode::Cw);
    assert_eq!(state.blend, Blend::Other(BlendFactor::InvDestAlpha, BlendFactor::DestColor));
    assert_eq!(state.depth.test, Some(CompareFunction::LessEqual));
    assert!(state.depth.write);
}

/// What a list says of a model reaches its own draws only; a built model starts from the look it was given.
#[test]
fn a_list_s_pose_ends_with_it() {
    let x = LogRaster::default();
    let mut list = x.list(true);
    let made = list.create_model(ModelCounts { polygons: 1, vertices: 3 }, "made", 1);
    let loaded = EeGfxModel::test_loaded(3);
    list.model_scale(made, 2.0);
    list.keep_look(made);
    list.model_opacity(made, 0.5);
    list.model_opacity(loaded, 0.25);
    list.model_draw(loaded, 1.0);
    list.model_draw(loaded, 1.0);
    let poses = |list: &DrawList| -> Vec<_> {
        let draws = list.items().iter().filter_map(|i| if let DrawItem::Posed(d) = i { Some(d) } else { None });
        draws.map(|d| (d.model, d.pose.scale, d.pose.opacity)).collect()
    };
    assert_eq!(poses(&list), [(loaded, 1.0, 0.25); 2]);
    let mut next = x.list(true);
    next.model_draw(loaded, 1.0);
    next.model_draw(made, 1.0);
    next.model_draw(EeGfxModel::NULL, 1.0);
    assert_eq!(poses(&next), [(loaded, 1.0, 1.0), (made, 2.0, 1.0)]);
}

/// One white pixel for a picture named "dot".
struct Dot;

impl TextureSource for Dot {
    fn pack(&self) -> TexturePack {
        TexturePack::default()
    }
    fn read(&self, file: &str) -> Option<TextureFile> {
        let dot = PngFrame { width: 1, height: 1, channels: 4, pixels: vec![255; 4] };
        (file == "dot").then(|| PngTexture { width: 1, height: 1, frames: vec![dot] }.into())
    }
    fn picture(&self, _: &str) -> Option<TextureFile> {
        None
    }
}

#[test]
fn a_frame_s_textures_are_loaded_into_the_held_library() {
    let textures = Arc::new(TextureLibrary::new(Box::new(Dot)));
    Graphics::new(GameMedia { textures: textures.clone(), ..GameMedia::default() }).access(|system| {
        let (dot, missing) = system.drawn(|list| {
            let load = EeGfxTextureLoad::default();
            (list.load_texture("dot", &load), list.load_texture("dash", &load))
        });
        assert!(missing.is_none());
        let dot = dot.material().expect("the dot");
        assert_eq!(textures.animated().use_loaded("dot"), Some(dot.texture));
    });
}

#[test]
fn frame_media_is_read_from_the_held_renderer() {
    use crate::gfx::{ro_media, ro_terrain, shadows};

    held(|system| {
        let (cloud, star) = ro_terrain::sky_textures(system);
        assert!(cloud.is_none() && star.is_none());
        let quad = system.drawn(shadows::create_shadow_model);
        assert!(matches!(quad, EeGfxModel::Built(_)));
        let kept = |system: &mut System| system.renderer().raster_tables().media.shadow_model;
        assert_eq!(ro_media::model(kept(system)), quad);
        system.drawn(shadows::release_shadow_model);
        assert_eq!(kept(system), None);
    });
}

#[test]
#[should_panic(expected = "locked again")]
fn a_lock_inside_a_held_system_fails_the_test() {
    let graphics = Graphics::new(GameMedia::default());
    graphics.access(|_| graphics.access(|_| ()));
}

#[test]
fn the_list_keeps_bars_line_batches_and_labels_for_the_replay() {
    let mut list = DrawList::unread(Resources::Live);
    let color = EeGfxColor::default();
    list.bar(GeRectangle { top: 5.0, ..GeRectangle::default() }, [color; 4]);
    list.screen_lines(&[EeGfxScreenLine::default(); 2], 0.25, 0.75);
    let view = GeRectangle::default();
    let strip = GeRectangle { top: 20.0, ..view };
    list.label(b"unit\0tail", 0.0, 0.0, color, LabelFont::Tahoma10, &view, &strip, 0.0);
    let items = list.items();
    assert!(matches!(&items[0], DrawItem::Bar { rect, colors } if rect.top == 5.0 && *colors == [color; 4]));
    assert!(matches!(&items[1], DrawItem::ScreenLines { lines, start_u, end_u }
        if lines.len() == 2 && (*start_u, *end_u) == (0.25, 0.75)));
    assert!(matches!(&items[2], DrawItem::Label { text, view, strip, .. }
        if text == b"unit\0tail" && (view.top, strip.top) == (0.0, 20.0)));
}
