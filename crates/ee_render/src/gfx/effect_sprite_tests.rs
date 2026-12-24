//! `effect_sprite.rs`'s virtuals over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_2d::{effect2d, effect2d_file};
use crate::gfx::effect_confirm::{EeGfxConfirmGoal, EeGfxConfirmUnit};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::Stop;
use crate::gfx::effect_state::{EffectRandom, EE_GFX_EFFECT_KIND_WATER_RIPPLE};
use crate::gfx::effect_vent::EeGfxFrames;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::fs::Error;

#[derive(Default)]
struct Host {
    random: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    base: Option<Stop>,
    media: Option<Error>,
    tags: u32,
    complex: bool,
    blood: bool,
    blocked: bool,
    frames: EeGfxFrames,
}

impl Effect2DHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.random.clone()
    }
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        self.calls.push("base".into());
        self.base.map_or(Ok(()), Err)
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        panic!("the sprites load their media through object_media")
    }
    fn frames(&mut self, _index: u32) -> EeGfxFrames {
        self.frames
    }
    fn move_to_point(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn selection_size(&mut self) -> f32 {
        0.0
    }
    fn confirm_enemy(&mut self) -> bool {
        false
    }
    fn confirm_goal(&mut self, _goal_index: u32, _tile: [i32; 2]) -> EeGfxConfirmGoal {
        EeGfxConfirmGoal::NoUnit
    }
    fn confirm_unit(&mut self) -> EeGfxConfirmUnit {
        EeGfxConfirmUnit::default()
    }
    fn unit_location(&mut self) -> GeTransformation {
        let mut t = GeTransformation::IDENTITY;
        t.m[0][3] = 5.0;
        t.m[1][3] = 6.0;
        t.m[2][3] = 7.0;
        t
    }
    fn terrain_z(&mut self, _x: f32, _y: f32) -> f32 {
        0.0
    }
    fn object_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
    }
    fn object_texture(&mut self, index: u32) -> EeGfxTexture {
        self.calls.push(format!("texture {index}"));
        EeGfxTexture::NONE
    }
    fn tag_count(&mut self, kind: TagKind) -> u32 {
        self.calls.push(format!("tags {}", kind.0));
        self.tags
    }
    fn tag_point(&mut self, kind: TagKind, index: u32) -> EeGfx2DPoint {
        self.calls.push(format!("tag {} {index}", kind.0));
        EeGfx2DPoint { has: self.complex, point: Ge3DPoint { x: index as f32, y: 1.0, z: 2.0 } }
    }
    fn weapon_point(&mut self) -> Ge3DPoint {
        self.calls.push("weapon".into());
        Ge3DPoint { x: 9.0, y: 8.0, z: 7.0 }
    }
    fn animation_sound(&mut self, l: Ge3DPoint, frame: u32, changed: bool, _part0: bool) {
        self.calls.push(format!("sound {} {} {} {frame} {changed}", l.x, l.y, l.z));
    }
    fn draw_blood(&mut self) -> bool {
        self.blood
    }
    fn has_complex(&mut self) -> bool {
        self.complex
    }
    fn default_point(&mut self) -> Ge3DPoint {
        Ge3DPoint { x: 1.0, y: 0.0, z: 2.0 }
    }
    fn stats_scale(&mut self) -> f32 {
        2.0
    }
    fn tile_blocked(&mut self, x: i32, y: i32) -> bool {
        self.calls.push(format!("blocked {x} {y}"));
        self.blocked
    }
    fn wind(&mut self) -> Ge3DPoint {
        Ge3DPoint { x: 0.5, y: -0.5, z: 0.0 }
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 4.0,
        start_size: 1.0,
        duration: 1000,
        tick_seconds: 0.25,
        tick_time: 250.0,
        has_object: true,
        alpha_ref: 0.5,
        has_unit: true,
        unit_hit_points: 10,
        param1: 0.5,
        param2: 1.0,
        param3: 3.0,
        game_time_bits: 7,
        ..Default::default()
    }
}

fn frames() -> EeGfxFrames {
    EeGfxFrames { start: 2, time: 100, count: 4, last: 5 }
}

fn run(
    op: EeGfxEffect3DOp,
    r: &mut EeGfxEffectRecord,
    g: &EeGfxGraphicFacts,
    h: &mut Host,
    x: &mut LogRaster,
) -> OpResult {
    // SAFETY: the record is live and only reached through this pointer during the call
    x.drawn(op.draws(), |l| effect2d(op, r, g, h, l))
}

#[test]
fn impact_set_up_picks_a_tag_point_by_game_time() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    let mut h = Host { tags: 3, complex: true, frames: frames(), media: Some(Error::NotOpen), ..Default::default() };
    let mut x = LogRaster::default();
    let g = facts();
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, &mut x), Err(Stop::Failed(Error::NotOpen)));
    assert_eq!(h.calls, ["media", "tags 6", "tag 6 1", "move"]);
    assert_eq!((own!(r, Sprite).tag_index, own!(r, Sprite).frame, r.base.bounding_radius), (1, 2, 4.0));
    assert_eq!(r.base.position, Ge3DPoint { x: 1.0, y: 1.0, z: 2.0 });
    assert_eq!(own!(r, Sprite).start, r.base.position);
    // a point's impact goes to its start
    let mut p = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    own_mut!(p, Sprite).start = Ge3DPoint { x: 3.0, y: 4.0, z: 5.0 };
    let mut h = Host { frames: frames(), ..Default::default() };
    let g = EeGfxGraphicFacts { has_unit: false, ..facts() };
    let _ = run(EeGfxEffect3DOp::SetUp, &mut p, &g, &mut h, &mut x);
    assert_eq!(p.base.position, own!(p, Sprite).start);
    // no tag list: unplaced
    let mut q = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    let mut h = Host { tags: 0, frames: frames(), ..Default::default() };
    let _ = run(EeGfxEffect3DOp::SetUp, &mut q, &facts(), &mut h, &mut x);
    assert_eq!(h.calls, ["media", "tags 6"]);
}

#[test]
fn impact_steps_its_frames_and_sound() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    own_mut!(r, Sprite).frame = 2;
    r.base.position = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mut h = Host { frames: frames(), ..Default::default() };
    let mut x = LogRaster::default();
    let g = facts();
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!((own!(r, Sprite).frame, own!(r, Sprite).time), (4, 50.0));
    assert_eq!(h.calls, ["sound 1 2 3 4 true"]);
    // past the last frame: removed, unless looping
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Err(Stop::Ended));
    let looping = EeGfxGraphicFacts { flag1: true, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &looping, &mut h, &mut x), Ok(()));
    assert_eq!(own!(r, Sprite).frame, 2);
    // a timed impact ages and follows its tag point on a loop
    let timed = EeGfxGraphicFacts { flag1: true, flag2: true, ..facts() };
    own_mut!(r, Sprite).frame = 5;
    let mut h = Host { frames: frames(), complex: true, ..Default::default() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &timed, &mut h, &mut x), Ok(()));
    assert_eq!(own!(r, Sprite).life, 0.25);
    assert!(h.calls.contains(&"tag 6 0".to_string()));
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..timed };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h, &mut x), Err(Stop::Ended));
}

#[test]
fn impact_queues_and_draws() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    own_mut!(r, Sprite).frame = 3;
    own_mut!(r, Sprite).start = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    let mut h = Host::default();
    let mut x = LogRaster { fog_value: 0.5, ..Default::default() };
    let g = facts();
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!((own!(r, Sprite).draw_frame, own!(r, Sprite).draw_position), (3, own!(r, Sprite).start));
    assert_eq!(h.calls, ["base", "queue 4"]);
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert_eq!(
        x.calls,
        [
            "alpharef 0.5",
            "zbuffer 2",
            "blend 1 1",
            "shading 0",
            "lighting White",
            "frame 3",
            "texture",
            "fogfactor 1 2 3 0",
            "ambient 0.5 0.5 0.5",
            "transform 1 2 3",
            "scale 4",
            "draw 1",
            "fog 0"
        ]
    );
    // Snapshot drawing has no access to the simulation random stream.
    let spinning = EeGfxGraphicFacts { int_param1: 1, ..g };
    for _ in 0..2 {
        let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &spinning, &mut h, &mut x);
    }
    assert_eq!(h.random.random_seed(), 1);
    // the blood impact: nothing with blood off, red with it on
    r.base.kind = EE_GFX_EFFECT_KIND_IMPACT_BLOOD;
    let mut x = LogRaster::default();
    assert_eq!(run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x), Ok(()));
    assert!(x.calls.is_empty());
    h.blood = true;
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert_eq!(x.calls[4], "lighting Unit");
    assert_eq!(&x.calls[x.calls.len() - 2..], ["color 0.8 0 0", "draw 1"]);
}

#[test]
fn muzzle_flash_starts_at_the_weapon_point() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_MUZZLE_FLASH);
    let mut h = Host { frames: frames(), media: Some(Error::NotFound), ..Default::default() };
    let mut x = LogRaster::default();
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x), Ok(()));
    assert_eq!(h.calls, ["weapon", "media", "move"]);
    assert_eq!(r.base.position, Ge3DPoint { x: 9.0, y: 8.0, z: 7.0 });
    assert_eq!((own!(r, Sprite).start, own!(r, Sprite).frame), (r.base.position, 2));
}

#[test]
fn impact_files_keep_the_tag_from_0_245() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    own_mut!(r, Sprite).start = Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 };
    own_mut!(r, Sprite).time = 4.0;
    own_mut!(r, Sprite).frame = 5;
    own_mut!(r, Sprite).life = 0.5;
    own_mut!(r, Sprite).tag_index = 2;
    let mut h = Host::default();
    let mut m = WordFile::default();
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut m, SaveVersion::minor(0x10c), &mut h), Ok(()));
    assert_eq!(m.items.len(), 7);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut m, SaveVersion::minor(0x10c), &mut h), Ok(()));
    assert_eq!(own!(back, Sprite), own!(r, Sprite));
    let mut old = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_IMPACT);
    own_mut!(old, Sprite).tag_index = 9;
    m.at = 0;
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut old, &mut m, SaveVersion::minor(0xf4), &mut h), Ok(()));
    assert_eq!(own!(old, Sprite).tag_index, 0);
    assert_eq!(h.calls, ["media", "media"]);
}

#[test]
fn lightning_flickers_and_stops_on_a_failed_load() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_LIGHTNING);
    let mut h = Host { complex: true, frames: frames(), ..Default::default() };
    let mut x = LogRaster::default();
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &facts(), &mut h, &mut x);
    // the default point (1, 0, 2) scaled by 2 from (5, 6, 7), half the size up
    assert_eq!(r.base.position, Ge3DPoint { x: 7.0, y: 6.0, z: 13.0 });
    own_mut!(r, Sprite).draw_frame = 1;
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h, &mut x);
    assert_eq!(x.calls, ["alpharef 0.5", "fog 0"]);
    own_mut!(r, Sprite).draw_frame = 2;
    let mut x = LogRaster::default();
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &facts(), &mut h, &mut x);
    assert_eq!(x.calls.len(), 12);
    let mut m = WordFile { items: vec![0, 1], ..Default::default() };
    let mut failing = Host { media: Some(Error::AlreadyOpen), ..Default::default() };
    assert_eq!(
        effect2d_file(EeGfxEffect3DOp::Load, &mut r, &mut m, SaveVersion::default(), &mut failing),
        Err(Error::AlreadyOpen)
    );
    assert_eq!(m.at, 0);
}

#[test]
fn plasma_loops_its_frames_while_the_unit_lives() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PLASMA_PULSE);
    own_mut!(r, Sprite).frame = 3;
    let mut h = Host { frames: frames(), ..Default::default() };
    let mut x = LogRaster::default();
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &facts(), &mut h, &mut x), Ok(()));
    // (2 + 3) % 4
    assert_eq!((own!(r, Sprite).frame, own!(r, Sprite).time), (1, 50.0));
    assert_eq!(h.calls, ["move", "sound 5 6 7 1 true"]);
    let dead = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &dead, &mut h, &mut x), Err(Stop::Ended));
    let hurt = EeGfxGraphicFacts { unit_hit_points: -1, ..facts() };
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &hurt, &mut h, &mut x), Ok(()));
}

#[test]
fn pulse_wave_shrinks_on_a_hit_and_grows_back() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PULSE_WAVE);
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let g = facts();
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, &mut x);
    assert_eq!((own!(r, Sprite).radius, r.base.bounding_radius), (3.0, 4.0));
    own_mut!(r, Sprite).hit_points = 20;
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x);
    assert_eq!((own!(r, Sprite).radius, own!(r, Sprite).shrinking, own!(r, Sprite).hit_points), (3.0, true, 10));
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x);
    assert_eq!((own!(r, Sprite).radius, own!(r, Sprite).shrinking), (2.5, true));
    for _ in 0..2 {
        let _ = run(EeGfxEffect3DOp::Step, &mut r, &EeGfxGraphicFacts { tick_time: 1.0, ..g }, &mut h, &mut x);
    }
    assert_eq!((own!(r, Sprite).radius, own!(r, Sprite).shrinking), (1.5, true));
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &EeGfxGraphicFacts { tick_time: 1.0, ..g }, &mut h, &mut x);
    assert_eq!((own!(r, Sprite).radius, own!(r, Sprite).shrinking), (1.0, false));
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &EeGfxGraphicFacts { tick_time: 1.0, ..g }, &mut h, &mut x);
    assert_eq!(own!(r, Sprite).radius, 1.5);
    assert_eq!(
        run(EeGfxEffect3DOp::Step, &mut r, &EeGfxGraphicFacts { tick_time: 1000.0, ..g }, &mut h, &mut x),
        Err(Stop::Ended)
    );
    // drawn 0.2 above, its light fading over the last tenth
    own_mut!(r, Sprite).draw_age = 0.95;
    own_mut!(r, Sprite).draw_radius = 1.0;
    let mut x = LogRaster { fog_value: 1.0, ..Default::default() };
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert!(x.calls.contains(&"scale 4".to_string()));
    assert!(x.calls.iter().any(|c| c.starts_with("ambient 0.49") || c.starts_with("ambient 0.50")));
    let mut m = WordFile::default();
    let _ = effect2d_file(EeGfxEffect3DOp::Save, &mut r, &mut m, SaveVersion::default(), &mut h);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_PULSE_WAVE);
    assert_eq!(effect2d_file(EeGfxEffect3DOp::Load, &mut back, &mut m, SaveVersion::default(), &mut h), Ok(()));
    assert_eq!(
        (own!(back, Sprite).age, own!(back, Sprite).radius, own!(back, Sprite).hit_points),
        (own!(r, Sprite).age, own!(r, Sprite).radius, 10)
    );
}

#[test]
fn ripple_sits_at_water_level_while_its_tile_is_blocked() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_WATER_RIPPLE);
    let at = Ge3DPoint { x: 3.5, y: 4.5, z: 9.0 };
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let g = facts();
    let _ = run(EeGfxEffect3DOp::CreateAt(at), &mut r, &g, &mut h, &mut x);
    assert_eq!((own!(r, Ripple).transformation.m[0][3], own!(r, Ripple).transformation.m[2][3]), (3.5, 0.0));
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Err(Stop::Ended));
    h.blocked = true;
    assert_eq!(run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x), Ok(()));
    assert_eq!(h.calls, ["blocked 3 4", "blocked 3 4"]);
    own_mut!(r, Ripple).draw_age = 0.75;
    let _ = run(EeGfxEffect3DOp::DrawPass5, &mut r, &g, &mut h, &mut x);
    assert_eq!(x.calls, ["sprite 1 3.5 4.5 0 color 1 1 1 rotation 0 size 3.25 0.5 1 0.5"]);
}

#[test]
fn interleaved_fire_trails_draw_once_from_their_own_host() {
    let mut a = Host::default();
    let mut b = Host::default();
    let mut reference = ee_base::random::URandom::new(1);
    let mut x = LogRaster::default();
    let mut create = |host: &mut Host| {
        let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FIRE_TRAIL);
        let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &facts(), host, &mut x);
        own!(r, Sprite).rotation
    };
    for _ in 0..3 {
        let first = create(&mut a);
        assert_eq!(b.random.random_seed(), reference.seed);
        reference.generate();
        assert_eq!(a.random.random_seed(), reference.seed);
        assert_eq!(create(&mut b), first);
        assert_eq!(b.random.random_seed(), reference.seed);
    }
}

#[test]
fn fire_trail_drifts_rises_and_glows() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FIRE_TRAIL);
    let mut h = Host { complex: true, ..Default::default() };
    h.random.set_random_seed(1);
    let mut x = LogRaster::default();
    let g = facts();
    let _ = run(EeGfxEffect3DOp::Create(None), &mut r, &g, &mut h, &mut x);
    assert!(own!(r, Sprite).rotation >= 0.0 && own!(r, Sprite).rotation < 6.3);
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &g, &mut h, &mut x);
    assert_eq!((r.base.position.x, r.base.bounding_radius), (5.0, 1.0));
    let _ = run(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, &mut x);
    assert_eq!(r.base.position.x, 5.5);
    assert_eq!(r.base.position.z, 7.0 + 250.0 * FIRE_TRAIL_RISE);
    assert_eq!(r.base.bounding_radius, 0.875);
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &g, &mut h, &mut x);
    let _ = run(EeGfxEffect3DOp::DrawPass6, &mut r, &g, &mut h, &mut x);
    assert!(x.calls[0].starts_with("sprite 0 5.5 5.5"));
    assert_eq!(
        run(EeGfxEffect3DOp::Step, &mut r, &EeGfxGraphicFacts { tick_time: 1000.0, ..g }, &mut h, &mut x),
        Err(Stop::Ended)
    );
}
