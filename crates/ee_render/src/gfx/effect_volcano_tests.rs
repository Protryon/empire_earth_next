//! `effect_volcano.rs`'s virtuals: the volcano over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{own, own_mut};
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::EffectBase;
use crate::gfx::effect_state::EffectRandom;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::mesh::EE_GFX_MESH_POINT;
use crate::gfx::raster::{EeGfxModel, EeGfxTexture, LogRaster};
use ee_base::math::types::GeVector;

#[derive(Default)]
struct Host {
    rng: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    media: Option<Error>,
    /// The graphic's media is not loaded yet.
    loading: bool,
}

impl Effect3DHost for Host {
    fn effect_random(&self) -> std::sync::Arc<EffectRandom> {
        self.rng.clone()
    }
    fn unit_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn model_height(&mut self) -> f32 {
        0.0
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {}
    fn create_line(&mut self, _s: &Ge3DPoint, _d: &GeVector, _l: u32) {}
    fn base_queue(&mut self, _r: &mut EffectBase) -> OpResult {
        Ok(())
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> Result<()> {
        self.calls.push("media".into());
        self.media.map_or(Ok(()), Err)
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
    fn volcano_build(
        &mut self,
        _r: &mut crate::gfx::effect_state::EffectBase,
        _area: &mut EeGfxVolcanoArea,
        mesh: &mut EeGfxVolcanoMesh,
    ) -> OpResult {
        self.calls.push(format!("build {}", mesh.points.len()));
        assert_eq!(mesh.points.len(), mesh.heights.len());
        for (i, p) in mesh.points.iter_mut().enumerate() {
            *p = Ge3DPoint { x: i as f32, y: 21.0, z: 2.0 };
        }
        mesh.heights.fill(10.0);
        let vertices =
            mesh.points.iter().map(|&point| EeGfxMeshVertex { set: EE_GFX_MESH_POINT, point, ..Default::default() });
        let triangles = vec![EeGfxMeshTriangle { set: 1, v: [0, 1, 2] }];
        mesh.due = Some(EeGfxVolcanoShape { vertices: vertices.collect(), triangles, textured: true });
        Ok(())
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
        tick_time: 250.0,
        time1: 1000,
        time2: 300,
        duration: 2000,
        start_size: 0.5,
        has_object: true,
        alpha_ref: 0.25,
        ..Default::default()
    }
}

fn run(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> OpResult {
    x.drawn(op.draws(), |l| effect3d(op, r, &facts(), h, l))
}

fn made() -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VOLCANO);
    let at = Ge3DPoint { x: 10.0, y: 20.0, z: 0.0 };
    let _ = run(EeGfxEffect3DOp::CreateAt(at), &mut r, &mut Host::default(), &mut LogRaster::default());
    r
}

#[test]
fn made_over_the_six_tiles_around_its_point() {
    let r = made();
    let a = own!(r, Volcano).area;
    assert_eq!((a.left, a.top, a.right, a.bottom), (7.0, 23.0, 13.0, 17.0));
    // the centre: the middle, one tile up in y
    assert_eq!((a.center.x, a.center.y), (10.0, 21.0));
    assert!(!own!(r, Volcano).grown && !own!(r, Volcano).done && own!(r, Volcano).mesh.is_none());
}

#[test]
fn set_up_builds_over_the_mesh_lists_unless_the_media_fails() {
    let mut r = made();
    let mut h = Host { media: Some(Error::NotFound), ..Default::default() };
    assert_eq!(
        run(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut LogRaster::default()),
        Err(Stop::Failed(Error::NotFound))
    );
    assert_eq!(h.calls, ["media"]);
    let mut h = Host::default();
    assert_eq!(run(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut LogRaster::default()), Ok(()));
    let n = sizes(6.0).vertices as usize;
    assert_eq!(h.calls, ["media".to_string(), format!("build {n}")]);
    let m = own!(r, Volcano).mesh.as_deref().unwrap();
    assert_eq!((m.points.len(), m.heights.len(), m.points[3].x), (n, n, 3.0));
    // the repair builds again
    let mut h = Host::default();
    let _ = run(EeGfxEffect3DOp::Repair, &mut r, &mut h, &mut LogRaster::default());
    assert_eq!(h.calls, [format!("build {n}")]);
}

#[test]
fn it_rises_holds_and_sinks() {
    let mut r = made();
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let mut results = Vec::new();
    for _ in 0..20 {
        results.push(run(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x));
    }
    // risen after 4 ticks (1000 ms), then time left 3000 - 250 a tick; sinking below 1000; 7 below 0
    assert_eq!(results.iter().position(|&v| v == Err(Stop::Ended)), Some(16));
    assert_eq!((own!(r, Volcano).time_left, own!(r, Volcano).growth), (-1000, -1.0));
    let mut s = made();
    for _ in 0..4 {
        let _ = run(EeGfxEffect3DOp::Step, &mut s, &mut h, &mut x);
    }
    assert_eq!(
        (own!(s, Volcano).growth, own!(s, Volcano).grown, own!(s, Volcano).time_left, own!(s, Volcano).time),
        (1.0, true, 3000, 1000)
    );
}

#[test]
fn the_queue_stores_the_mesh_once_its_texture_can_be_read_and_again_after_a_repair() {
    let mut r = made();
    let mut h = Host { loading: true, ..Default::default() };
    let mut x = LogRaster::default();
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x);
    h.calls.clear();
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Err(Stop::Unseen));
    assert!(h.calls.is_empty() && x.calls.is_empty() && own!(r, Volcano).model.is_null());
    h.loading = false;
    for _ in 0..2 {
        assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    }
    assert_eq!(h.calls, ["texture 0", "queue 2", "queue 2"]);
    let first = own!(r, Volcano).model;
    assert_eq!(x.made, [first]);
    assert_eq!(x.model(first).name, "volcano model");
    assert_eq!(x.model(first).triangles, [[0, 1, 2]]);
    let _ = run(EeGfxEffect3DOp::Repair, &mut r, &mut h, &mut x);
    assert_eq!(own!(r, Volcano).model, first, "the simulation touches no model");
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x);
    assert_ne!(own!(r, Volcano).model, first);
    assert!(x.calls.iter().any(|c| c.starts_with("dereference")), "{:?}", x.calls);
}

#[test]
fn the_queue_morphs_the_mesh_and_the_draw_restores_the_depth() {
    let mut r = made();
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let _ = run(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x);
    let n = sizes(6.0).vertices as usize;
    own_mut!(r, Volcano).growth = 0.5;
    assert_eq!(run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    let points = |r: &EeGfxEffectRecord, x: &LogRaster| x.model(own!(r, Volcano).model).points;
    assert_eq!(h.rng.jitter_seed(), 1);
    // no jitter yet (time 0 <= time 2): z between the terrain's 2 and the cone's 10
    assert_eq!(points(&r, &x)[5], Ge3DPoint { x: 5.0, y: 21.0, z: 6.0 });
    assert_eq!(&x.calls[x.calls.len() - 2..], ["bounds", "normals"]);
    assert_eq!(h.calls.last().map(String::as_str), Some("queue 2"));
    // past time 2: jittered around the terrain point without changing the saved center or timer
    own_mut!(r, Volcano).time = 301;
    x.calls.clear();
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x);
    assert_eq!(&x.calls[n..], ["bounds", "normals"]);
    assert_eq!((own!(r, Volcano).time, own!(r, Volcano).area.center.z), (301, 0.0));
    assert_eq!(h.rng.jitter_seed(), 1);
    assert_eq!(h.rng.random_seed(), 1);
    let moved = points(&r, &x);
    assert!(moved.iter().enumerate().any(|(i, p)| p.x != i as f32));
    assert!(moved.iter().enumerate().all(|(i, p)| (p.x - i as f32).abs() <= 0.25 && p.z == 6.0));
    // grown: done after this queue, then left alone
    own_mut!(r, Volcano).growth = 1.0;
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x);
    assert!(own!(r, Volcano).done);
    x.calls.clear();
    let _ = run(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x);
    assert!(x.calls.is_empty());
    let mut x = LogRaster::default();
    assert_eq!(run(EeGfxEffect3DOp::DrawPass4, &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(
        x.calls,
        [
            "alpharef 0.25",
            "depth 0 1",
            "zbuffer 3",
            "blend 4 5",
            "shading 1",
            "lighting Terrain",
            "draw 1",
            "depth 0 1",
            "zbuffer 3"
        ]
    );
}

#[test]
fn repainting_a_rising_volcano_cannot_change_the_save_or_rng() {
    let mut h = Host::default();
    let mut visible = made();
    let mut x = LogRaster::default();
    let _ = run(EeGfxEffect3DOp::SetUp, &mut visible, &mut h, &mut x);
    let mut hidden = visible.clone();
    for _ in 0..4 {
        let _ = run(EeGfxEffect3DOp::Step, &mut visible, &mut h, &mut x);
        let _ = run(EeGfxEffect3DOp::Step, &mut hidden, &mut h, &mut x);
        let _ = run(EeGfxEffect3DOp::Queue, &mut visible, &mut h, &mut x);
        let vertices = x.model(own!(visible, Volcano).model).points;
        let _ = run(EeGfxEffect3DOp::Queue, &mut visible, &mut h, &mut x);
        assert_eq!(x.model(own!(visible, Volcano).model).points, vertices);
        let mut save = |effect: &mut EeGfxEffectRecord| {
            let mut data = WordFile::default();
            assert_eq!(
                effect3d_file(EeGfxEffect3DOp::Save, Ok(()), effect, &mut data, SaveVersion::minor(0x10c), &mut h),
                Ok(())
            );
            data.items
        };
        assert_eq!(save(&mut visible), save(&mut hidden));
    }
    assert_eq!(h.rng.jitter_seed(), 1);
    assert_eq!(h.rng.random_seed(), 1);
}

#[test]
fn load_and_save_ignore_the_base() {
    let mut r = made();
    own_mut!(r, Volcano).growth = 0.5;
    own_mut!(r, Volcano).time_left = 77;
    own_mut!(r, Volcano).time = 12;
    own_mut!(r, Volcano).grown = true;
    own_mut!(r, Volcano).done = true;
    let mut f = WordFile::default();
    let mut h = Host::default();
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Save,
            Err(Error::AlreadyOpen),
            &mut r,
            &mut f,
            SaveVersion::minor(0x10c),
            &mut h
        ),
        Ok(())
    );
    assert_eq!(f.items.len(), 4 + 3 + 4);
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_VOLCANO);
    own_mut!(back, Volcano).done = true;
    assert_eq!(
        effect3d_file(
            EeGfxEffect3DOp::Load,
            Err(Error::AlreadyOpen),
            &mut back,
            &mut f,
            SaveVersion::minor(0x10c),
            &mut h
        ),
        Ok(())
    );
    assert_eq!(h.calls, ["media"]);
    let mut want = own!(r, Volcano).clone();
    want.done = false;
    want.mesh = None;
    assert_eq!(*own!(back, Volcano), want);
    // a short file: the first error
    let mut short = WordFile { items: f.items[..5].to_vec(), at: 0 };
    assert_eq!(
        effect3d_file(EeGfxEffect3DOp::Load, Ok(()), &mut back, &mut short, SaveVersion::minor(0x10c), &mut h),
        Err(Error::EndOfFile)
    );
}
