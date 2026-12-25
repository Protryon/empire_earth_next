//! `effect_quake.rs`'s virtuals: a crack over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::EffectQueue;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase};
use crate::gfx::raster::{EeGfxTexture, LogRaster};
use ee_base::fs::Error;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    calls: Vec<String>,
    /// The graphic's media is not loaded yet.
    loading: bool,
    space: Option<(u32, u32)>,
}

impl EffectHost for Host {
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, queue: EffectQueue) {
        self.calls.push(format!("queue {queue:?}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        Ok(())
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
}

impl MeshHost for Host {
    fn media_loaded(&mut self) -> bool {
        !self.loading
    }
    fn texture_at(&mut self, _index: u32) -> EeGfxTexture {
        EeGfxTexture::NONE
    }
}

impl QuakeHost for Host {
    fn ground_point(&mut self, p: &Ge3DPoint) -> Ge3DPoint {
        Ge3DPoint { x: p.x, y: p.y, z: 0.5 }
    }
    fn space_tile(&mut self, x: u32, y: u32) -> bool {
        self.space == Some((x, y))
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts { duration: 3000, tick_time: 1000.0, ..EeGfxGraphicFacts::default() }
}

fn call(op: EffectOp, r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> OpResult {
    x.drawn(false, |l| quake(op, of!(r, Quake), &facts(), h, l))
}

/// What the simulation keeps of a crack: all but the queue's model.
fn simulated(r: &EeGfxEffectRecord) -> EeGfxEffectQuake {
    EeGfxEffectQuake { model: EeGfxModel::None, ..*own!(r, Quake) }
}

/// A crack 2.5 long along y from (10, 20), set up.
fn made() -> (EeGfxEffectRecord, Host, LogRaster) {
    let mut r = EeGfxEffectRecord::new(GraphicKind::EARTHQUAKE);
    let create = EffectOp::Start(EffectStart::Between {
        from: Ge3DPoint { x: 10.0, y: 20.0, z: 3.0 },
        to: Ge3DPoint { x: 10.0, y: 22.5, z: 1.0 },
    });
    let mut h = Host::default();
    let mut x = LogRaster::default();
    assert_eq!(call(create, &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(call(EffectOp::SetUp, &mut r, &mut h, &mut x), Ok(()));
    (r, h, x)
}

#[test]
fn the_crack_has_a_segment_per_unit_of_length() {
    let (mut r, mut h, mut x) = made();
    assert!(x.made.is_empty(), "the simulation builds no model");
    assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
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
    assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Err(Stop::Unseen));
    assert!(own!(r, Quake).model.is_none() && x.calls.is_empty() && h.calls.is_empty());
    h.loading = false;
    for _ in 0..2 {
        assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    }
    assert_eq!(x.made, [own!(r, Quake).model]);
}

#[test]
fn the_queue_reshapes_the_rows_up_to_the_front() {
    let (mut r, mut h, mut x) = made();
    own_mut!(r, Quake).distance = 1.5;
    assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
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
        let _ = call(EffectOp::Step, &mut hidden, &mut h, &mut x);
        let _ = call(EffectOp::Step, &mut visible, &mut h, &mut x);
        for _ in 0..2 {
            let _ = call(EffectOp::Queue, &mut visible, &mut h, &mut x);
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
        assert_eq!(call(EffectOp::Step, &mut r, &mut h, &mut x), Ok(()));
    }
    assert!(own!(r, Quake).growing);
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    assert!(!own!(r, Quake).growing && own!(r, Quake).hold_time == 15000.0);
    for _ in 0..16 {
        let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    }
    assert!(own!(r, Quake).closing);
    let mut steps = 0;
    while call(EffectOp::Step, &mut r, &mut h, &mut x).is_ok() {
        steps += 1;
    }
    assert_eq!(steps, 3);
}

#[test]
fn a_saved_crack_loads_and_rebuilds() {
    let (mut r, mut h, mut x) = made();
    own_mut!(r, Quake).distance = 1.25;
    let mut f = WordFile::default();
    assert_eq!(quake_file(false, of!(r, Quake), &mut f, &mut h), Ok(()));
    assert_eq!(f.items.len(), 6);
    let mut l = EeGfxEffectRecord::new(GraphicKind::EARTHQUAKE);
    assert_eq!(quake_file(true, of!(l, Quake), &mut f, &mut h), Ok(()));
    assert_eq!((own!(l, Quake).distance, own!(l, Quake).length, own!(l, Quake).segment_count), (1.25, 2.5, 3));
    assert_eq!(call(EffectOp::Repair, &mut l, &mut h, &mut x), Ok(()));
    assert_eq!(own!(l, Quake).speed, own!(r, Quake).speed);
    assert_eq!(call(EffectOp::Queue, &mut l, &mut h, &mut x), Ok(()));
    assert!(!own!(l, Quake).model.is_none());
}

#[test]
fn a_saved_crack_longer_than_any_map_does_not_load() {
    let (mut r, mut h, _) = made();
    for (segments, loaded) in [(0x4000, Ok(())), (0x4001, Err(Error::Failed)), (u32::MAX, Err(Error::Failed))] {
        own_mut!(r, Quake).segment_count = segments;
        let mut f = WordFile::default();
        assert_eq!(quake_file(false, of!(r, Quake), &mut f, &mut h), Ok(()));
        let mut l = EeGfxEffectRecord::new(GraphicKind::EARTHQUAKE);
        assert_eq!(quake_file(true, of!(l, Quake), &mut f, &mut h), loaded, "{segments}");
    }
}
