//! `effect_icon.rs`'s virtuals: the icon and the goal over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_orbit::{EeGfxAnimation, EeGfxOrbital};
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::effect_state::Stop;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_base::math::types::GeVector;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    base: Option<Stop>,
    market: bool,
    media: Option<Error>,
    orbitals: u32,
}

impl Effect3DHost for Host {
    fn unit_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn model_height(&mut self) -> f32 {
        0.0
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn create_line(&mut self, _s: &Ge3DPoint, _d: &GeVector, _l: u32) {}
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, _index: u32) {
        panic!("queues by the preferences' screen")
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn texture(&mut self) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    fn follow_unit(&mut self, _r: &mut EffectBase) {}
    fn model_at(&mut self, index: u32) -> EeGfxModel {
        self.calls.push(format!("model {index}"));
        EeGfxModel::NULL
    }
    fn beam_start(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn beam_unit(&mut self) -> EeGfxBeamUnit {
        EeGfxBeamUnit::default()
    }
    fn beam_hidden(&mut self) -> bool {
        false
    }
    fn place_linked(&mut self, _point: &Ge3DPoint) {}
    fn orbital_count(&mut self) -> u32 {
        self.orbitals
    }
    fn orbital(&mut self, index: u32) -> EeGfxOrbital {
        EeGfxOrbital { speed: 1.0 + index as f32, angle: 0.5 }
    }
    fn animation(&mut self) -> EeGfxAnimation {
        EeGfxAnimation { start: 2, frame_time: 40, frame_count: 5 }
    }
    fn reload_media(&mut self) -> Result<()> {
        self.calls.push("reload".into());
        self.media.map_or(Ok(()), Err)
    }
    fn unit_raised_position(&mut self) -> Ge3DPoint {
        self.calls.push("raised".into());
        Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 }
    }
    fn market_unbuilt(&mut self) -> bool {
        self.market
    }
    fn queue_screen(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        self.calls.push(format!("texture {index}"));
        EeGfxTexture::NONE
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 2.0,
        start_size: 1.0,
        param1: 0.5,
        param2: -0.5,
        param3: 1.0,
        param7: 0.25,
        param8: 1.0,
        param9: 0.5,
        param10: 0.0,
        tick_seconds: 0.1,
        tick_time: 100.0,
        speed: 0.1,
        has_object: true,
        alpha_ref: 0.75,
        has_effect: true,
        ..EeGfxGraphicFacts::default()
    }
}

fn run(
    op: EeGfxEffect3DOp,
    r: &mut Box<EeGfxEffectRecord>,
    g: &EeGfxGraphicFacts,
    h: &mut Host,
    x: &mut LogRaster,
) -> OpResult {
    x.drawn(op.draws(), |l| effect3d(op, r, g, h, l))
}

fn record(kind: EffectKind) -> Box<EeGfxEffectRecord> {
    Box::new(EeGfxEffectRecord::new(kind))
}

#[test]
fn created_on_a_unit_follows_it_and_at_a_point_stays() {
    let (mut h, mut x) = (Host::default(), LogRaster::default());
    let mut on = record(EE_GFX_EFFECT_KIND_ICON);
    assert_eq!(run(EeGfxEffect3DOp::Create(None), &mut on, &facts(), &mut h, &mut x), Ok(()));
    assert!(own!(on, Icon).icon.follow_unit);
    let mut at = record(EE_GFX_EFFECT_KIND_GOAL);
    let point = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let _ = run(EeGfxEffect3DOp::CreateAt(point), &mut at, &facts(), &mut h, &mut x);
    assert!(!own!(at, Icon).icon.follow_unit);
    assert_eq!(own!(at, Icon).icon.location, point);
    assert!(h.calls.is_empty());
    // the draw's transformation starts as the identity (`GETransformation()`)
    assert_eq!(own!(at, Icon).icon.draw_transformation, identity());
}

#[test]
fn set_up_restarts_the_animation_copies_the_orbitals_and_places_it() {
    let (mut h, mut x) =
        (Host { orbitals: 2, media: Some(Error::AlreadyOpen), ..Host::default() }, LogRaster::default());
    let mut r = record(EE_GFX_EFFECT_KIND_ICON);
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h, &mut x);
    own_mut!(r, Icon).icon.age = 30.0;
    own_mut!(r, Icon).icon.time = 7.0;
    // the media's result is ignored
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x), Ok(()));
    assert_eq!(h.calls, ["reload", "raised", "move"]);
    assert_eq!(
        (
            own!(r, Icon).icon.age,
            own!(r, Icon).icon.time,
            own!(r, Icon).icon.frame,
            own!(r, Icon).icon.frame_count,
            own!(r, Icon).icon.frame_time
        ),
        (0.0, 0.0, 2, 5, 40)
    );
    assert_eq!((own!(r, Icon).orbit.count, r.base.bounding_radius, own!(r, Icon).icon.scale), (2, 2.0, 2.0));
    assert_eq!(
        (r.base.transformation.m[0][3], r.base.transformation.m[1][3], r.base.transformation.m[2][3]),
        (10.5, 19.5, 4.0)
    );
    // a second set-up drops the first copies
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    assert_eq!(own!(r, Icon).orbit.orbitals.as_deref().unwrap().list.len(), 2);
    // at a point: its location, no unit asked
    let mut p = record(EE_GFX_EFFECT_KIND_ICON);
    let point = Ge3DPoint { x: 1.0, y: 1.0, z: 1.0 };
    let _ = run(EeGfxEffect3DOp::CreateAt(point), &mut p, &facts(), &mut h, &mut x);
    h.calls.clear();
    let _ = run(EeGfxEffect3DOp::SetUp, &mut p, &facts(), &mut h, &mut x);
    assert_eq!(h.calls, ["reload", "move"]);
    assert_eq!(p.base.transformation.m[0][3], 1.5);
}

#[test]
fn queue_skips_an_unbuilt_market_and_keeps_the_draw_copies() {
    let (mut h, mut x) = (Host { orbitals: 1, ..Host::default() }, LogRaster::default());
    let mut r = record(EE_GFX_EFFECT_KIND_ICON);
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    h.calls.clear();
    h.base = Some(Stop::Unseen);
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut x), Err(Stop::Unseen));
    // flag 2: no base queue
    let g = EeGfxGraphicFacts { flag2: true, ..facts() };
    h.market = true;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, &mut x), Err(Stop::Unseen));
    assert_eq!(h.calls, ["base"]);
    h.market = false;
    own_mut!(r, Icon).icon.frame = 4;
    own_mut!(r, Icon).icon.scroll = 0.25;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!(h.calls, ["base", "queue 4"]);
    assert_eq!(
        (own!(r, Icon).icon.draw_frame, own!(r, Icon).icon.draw_scroll, own!(r, Icon).icon.draw_transformation),
        (4, 0.25, r.base.transformation)
    );
    assert_eq!(&own!(r, Icon).orbit.orbitals.as_deref().unwrap().angles, &[0.5]);
}

#[test]
fn step_ages_turns_the_orbitals_and_follows() {
    let (mut h, mut x) = (Host { orbitals: 1, ..Host::default() }, LogRaster::default());
    let mut r = record(EE_GFX_EFFECT_KIND_ICON);
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    h.calls.clear();
    let g = EeGfxGraphicFacts { duration: 150, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Err(Stop::Ended));
    assert_eq!(h.calls, ["raised", "move", "raised", "move"]);
    // shrinking from the size by param 7 a step; the radius follows the scale
    assert_eq!((own!(r, Icon).icon.scale, r.base.bounding_radius), (1.5, 1.5));
    let o = own!(r, Icon).orbit.orbitals.as_deref().unwrap();
    assert_eq!(o.list[0].angle, 0.5 + 0.1 + 0.1);
}

#[test]
fn pass_6_draws_the_tweened_model_and_restores_the_fog() {
    let (mut h, mut x) = (Host { orbitals: 1, ..Host::default() }, LogRaster::default());
    let mut r = record(EE_GFX_EFFECT_KIND_ICON);
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &facts(), &mut h, &mut x);
    own_mut!(r, Icon).icon.draw_frame = 4;
    h.calls.clear();
    let g = EeGfxGraphicFacts { int_param1: 3, int_param2: 1, ..facts() };
    x.calls.clear();
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert_eq!(h.calls, ["model 3", "texture 0"]);
    let calls = x.calls.join("|");
    // one-one blending, white lit and dimmed by the fog, test-only z; the next frame wraps (4 + 1) % 5
    for part in ["blend 1 1", "lighting White", "zbuffer 2", "tween 0 0", "scroll u", "draw 1"] {
        assert!(calls.contains(part), "{part} in {calls}");
    }
    assert!(calls.find("scroll u").unwrap() < calls.find("draw").unwrap());
    // flag 1: alpha blended, prelit, z writes; no scroll
    x.calls.clear();
    let g = EeGfxGraphicFacts { flag1: true, ..facts() };
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    let calls = x.calls.join("|");
    assert!(calls.contains("blend 4 5") && calls.contains("lighting Prelit") && calls.contains("zbuffer 3"), "{calls}");
    assert!(!calls.contains("scroll u"));
    // no frames: the next is 0, not a fault
    own_mut!(r, Icon).icon.frame_count = 0;
    x.calls.clear();
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert!(x.calls.join("|").contains("tween 0 "));
    // SAFETY: owned by the record
    drop(r);
}

#[test]
fn the_goal_labels_its_time_left_and_the_icon_does_not() {
    let (mut h, mut x) = (Host::default(), LogRaster::default());
    let mut goal = record(EE_GFX_EFFECT_KIND_GOAL);
    own_mut!(goal, Icon).icon.location = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    assert_eq!(run(EeGfxEffect3DOp::DrawPass3, &mut goal, &facts(), &mut h, &mut x), Ok(()));
    assert!(x.calls.is_empty());
    own_mut!(goal, Icon).icon.time_left = 65_999;
    let _ = run(EeGfxEffect3DOp::DrawPass3, &mut goal, &facts(), &mut h, &mut x);
    assert_eq!(x.calls, ["screen 1 2 4.2", "text 10 20 1:05 color 0 0 0", "text 9 19 1:05 color 1 1 1"]);
    x.calls.clear();
    own_mut!(goal, Icon).icon.time_left = 600_000;
    let _ = run(EeGfxEffect3DOp::DrawPass3, &mut goal, &facts(), &mut h, &mut x);
    assert_eq!(x.calls[1], "text 10 20 10:00 color 0 0 0");
    let mut icon = record(EE_GFX_EFFECT_KIND_ICON);
    own_mut!(icon, Icon).icon.time_left = 1000;
    x.calls.clear();
    let _ = run(EeGfxEffect3DOp::DrawPass3, &mut icon, &facts(), &mut h, &mut x);
    assert!(x.calls.is_empty());
}

#[test]
fn repair_reloads_and_copies_the_orbitals_again() {
    let (mut h, mut x) = (Host { orbitals: 2, media: Some(Error::NotOpen), ..Host::default() }, LogRaster::default());
    let mut r = record(EE_GFX_EFFECT_KIND_GOAL);
    assert_eq!(run(EeGfxEffect3DOp::Repair, &mut r, &facts(), &mut h, &mut x), Err(Stop::Failed(Error::NotOpen)));
    assert_eq!((own!(r, Icon).icon.scale, own!(r, Icon).orbit.count, own!(r, Icon).icon.frame), (2.0, 2, 2));
    // without a graphic effect the scale stays; the copies are appended as the original's
    own_mut!(r, Icon).icon.scale = 0.5;
    let _ = run(EeGfxEffect3DOp::Repair, &mut r, &EeGfxGraphicFacts { has_effect: false, ..facts() }, &mut h, &mut x);
    assert_eq!(own!(r, Icon).icon.scale, 0.5);
    assert_eq!(own!(r, Icon).orbit.orbitals.as_deref().unwrap().list.len(), 4);
}

#[test]
fn the_goal_saves_its_time_left_after_the_icon() {
    let mut h = Host::default();
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_GOAL);
    own_mut!(r, Icon).icon.age = 2.5;
    own_mut!(r, Icon).icon.follow_unit = true;
    own_mut!(r, Icon).icon.time_left = 90_000;
    let mut f = WordFile::default();
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, Ok(()), &mut r, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(f.items, [2.5f32.to_bits(), 1, 90_000]);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_GOAL);
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut back, &mut f, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Icon).icon.age, own!(back, Icon).icon.follow_unit, own!(back, Icon).icon.time_left),
        (2.5, true, 90_000)
    );
    // the base's error stops both
    let mut none = WordFile::default();
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Save, Err(Error::NotFound), &mut r, &mut none, SaveVersion::default(), &mut h),
        Err(Error::NotFound)
    );
    assert!(none.items.is_empty());
    // the icon writes no time left
    let mut icon = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_ICON);
    own_mut!(icon, Icon).icon.follow_unit = true;
    let mut f = WordFile::default();
    let _ = effect3d_file(EeGfxEffect3DOp::Save, Ok(()), &mut icon, &mut f, SaveVersion::default(), &mut h);
    assert_eq!(f.items.len(), 2);
    assert!(h.calls.is_empty());
}
