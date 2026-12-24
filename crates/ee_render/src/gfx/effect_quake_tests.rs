//! `effect_quake.rs`'s virtuals: a crack over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::raster::{EeGfxTexture, LogRaster};

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    /// The graphic's media is not loaded yet.
    loading: bool,
    space: Option<(u32, u32)>,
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
        Ok(())
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Ok(())
    }
    fn media_loaded(&mut self) -> bool {
        !self.loading
    }
    fn model(&mut self) -> EeGfxModel {
        EeGfxModel::NULL
    }
    fn texture(&mut self) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
    fn follow_unit(&mut self, _r: &mut EffectBase) {}
    fn model_at(&mut self, _index: u32) -> EeGfxModel {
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
    fn ground_point(&mut self, p: &Ge3DPoint) -> Ge3DPoint {
        Ge3DPoint { x: p.x, y: p.y, z: 0.5 }
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        self.space == Some((x, y))
    }
    fn orbital_model(&mut self, _: u32) -> EeGfxModel {
        EeGfxModel::NULL
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts { duration: 3000, tick_time: 1000.0, ..EeGfxGraphicFacts::default() }
}

fn call(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> OpResult {
    x.drawn(op.draws(), |l| effect3d(op, r, &facts(), h, l))
}

/// What the simulation keeps of a crack: all but the queue's model.
fn simulated(r: &EeGfxEffectRecord) -> EeGfxEffectQuake {
    EeGfxEffectQuake { model: EeGfxModel::NULL, ..*own!(r, Quake) }
}

/// A crack 2.5 long along y from (10, 20), set up.
fn made() -> (EeGfxEffectRecord, Host, LogRaster) {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_EARTHQUAKE);
    let create = EeGfxEffect3DOp::CreateBetween {
        from: Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 },
        to: Ge3DPoint { x: 10.0, y: 22.5, z: 1.0 },
    };
    let mut h = Host::default();
    let mut x = LogRaster::default();
    assert_eq!(call(create, &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(call(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x), Ok(()));
    (r, h, x)
}

#[test]
fn the_crack_has_a_segment_per_unit_of_length() {
    let (mut r, mut h, mut x) = made();
    assert!(x.made.is_empty(), "the simulation builds no model");
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    let q = own!(r, Quake);
    assert_eq!((q.length, q.segment_count, q.speed), (2.5, 3, 2.5 / 3000.0));
    assert!(q.growing && !q.closing);
    assert_eq!(r.base.bounding_radius, 2.5);
    // facing +y: the transformation's yaw is 0, placed at the start on z 0
    assert_eq!(
        (r.base.transformation.m[0][3], r.base.transformation.m[1][3], r.base.transformation.m[2][3]),
        (10.0, 20.0, 0.0)
    );
    let m = x.model(q.model);
    assert_eq!(m.name, "earthquake model");
    assert_eq!((m.points.len(), m.triangles.len()), (20, 24));
    // the first row lies across the start on the ground, the rest at the front, which has not moved
    assert_eq!(m.points[0], Ge3DPoint { x: -2.0, y: 0.0, z: 0.5 });
    assert_eq!(m.points[7], Ge3DPoint { x: 0.0, y: 0.0, z: 0.51 });
    assert_eq!(m.triangles[8], [10, 5, 11]);
}

#[test]
fn the_crack_is_built_once_its_texture_can_be_read() {
    let (mut r, mut h, mut x) = made();
    h.loading = true;
    h.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Err(Stop::Unseen));
    assert!(own!(r, Quake).model.is_null() && x.calls.is_empty() && h.calls.is_empty());
    h.loading = false;
    for _ in 0..2 {
        assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    }
    assert_eq!(x.made, [own!(r, Quake).model]);
}

#[test]
fn the_queue_reshapes_the_rows_up_to_the_front() {
    let (mut r, mut h, mut x) = made();
    own_mut!(r, Quake).distance = 1.5;
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    let m = x.model(own!(r, Quake).model).clone();
    // the first row ends at 1, the others at the front, lifted over the ground
    assert_eq!(m.points[5], Ge3DPoint { x: -2.0, y: 1.0, z: 0.51 });
    assert_eq!(m.points[12].y, 1.5);
    assert_eq!(m.points[17].y, 1.5);
    assert!(own!(r, Quake).growing);
}

#[test]
fn space_stops_the_front_on_the_same_step_even_off_screen() {
    let (mut visible, mut h, mut x) = made();
    let mut hidden = visible.clone();
    h.space = Some((10, 21));
    for step in 1..=3 {
        let _ = call(EeGfxEffect3DOp::Step, &mut hidden, &mut h, &mut x);
        let _ = call(EeGfxEffect3DOp::Step, &mut visible, &mut h, &mut x);
        for _ in 0..2 {
            let _ = call(EeGfxEffect3DOp::Queue, &mut visible, &mut h, &mut x);
        }
        assert_eq!(simulated(&visible), simulated(&hidden));
        assert_eq!(own!(hidden, Quake).growing, step == 1);
        if step == 2 {
            let q = *own!(hidden, Quake);
            assert_eq!(q.hold_time, (2.5 - q.distance) / q.speed * 2.0 + 15000.0);
        }
    }
}

#[test]
fn it_grows_holds_and_closes() {
    let (mut r, mut h, mut x) = made();
    for _ in 0..3 {
        assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x), Ok(()));
    }
    assert!(own!(r, Quake).growing);
    let _ = call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    assert!(!own!(r, Quake).growing && own!(r, Quake).hold_time == 15000.0);
    for _ in 0..16 {
        let _ = call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    }
    assert!(own!(r, Quake).closing);
    let mut steps = 0;
    while call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x).is_ok() {
        steps += 1;
    }
    assert_eq!(steps, 3);
}

#[test]
fn a_saved_crack_loads_and_rebuilds() {
    let (mut r, mut h, mut x) = made();
    own_mut!(r, Quake).distance = 1.25;
    let mut f = WordFile::default();
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, Ok(()), &mut r, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(f.items.len(), 6);
    let mut l = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_EARTHQUAKE);
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut l, &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!((own!(l, Quake).distance, own!(l, Quake).length, own!(l, Quake).segment_count), (1.25, 2.5, 3));
    assert_eq!(call(EeGfxEffect3DOp::Repair, &mut l, &mut h, &mut x), Ok(()));
    assert_eq!(own!(l, Quake).speed, own!(r, Quake).speed);
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut l, &mut h, &mut x), Ok(()));
    assert!(!own!(l, Quake).model.is_null());
}
