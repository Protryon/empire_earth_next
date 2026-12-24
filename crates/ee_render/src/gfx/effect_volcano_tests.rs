//! `effect_volcano.rs`'s virtuals: the volcano over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_draw::{drawn_effect, EffectQueue, TestPictures};
use crate::gfx::effect_file_mock::WordFile;
use crate::gfx::effect_record::{of, own, own_mut};
use crate::gfx::effect_state::{EeGfxEffectRecord, EffectBase, EffectRandom};
use crate::gfx::mesh::EE_GFX_MESH_POINT;
use crate::gfx::raster::{EeGfxTexture, LogRaster};
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Host {
    rng: std::sync::Arc<EffectRandom>,
    calls: Vec<String>,
    media: Option<Error>,
    /// The graphic's media is not loaded yet.
    loading: bool,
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
        self.media.map_or(Ok(()), Err)
    }
    fn move_to(&mut self, _r: &mut EffectBase, _at: Ge3DPoint) {}
}

impl MeshHost for Host {
    fn media_loaded(&mut self) -> bool {
        !self.loading
    }
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        self.calls.push(format!("texture {index}"));
        EeGfxTexture::NONE
    }
}

impl VolcanoHost for Host {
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

fn run(op: EffectOp, r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> OpResult {
    x.drawn(false, |l| volcano(op, of!(r, Volcano), &facts(), h, l))
}

fn made() -> EeGfxEffectRecord {
    let mut r = EeGfxEffectRecord::new(GraphicKind::VOLCANO);
    let at = Ge3DPoint { x: 10.0, y: 20.0, z: 0.0 };
    let _ = run(EffectOp::Start(EffectStart::At(at)), &mut r, &mut Host::default(), &mut LogRaster::default());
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
    assert_eq!(run(EffectOp::SetUp, &mut r, &mut h, &mut LogRaster::default()), Err(Stop::Failed(Error::NotFound)));
    assert_eq!(h.calls, ["media"]);
    let mut h = Host::default();
    assert_eq!(run(EffectOp::SetUp, &mut r, &mut h, &mut LogRaster::default()), Ok(()));
    let n = sizes(6.0).vertices as usize;
    assert_eq!(h.calls, ["media".to_string(), format!("build {n}")]);
    let m = own!(r, Volcano).mesh.as_deref().unwrap();
    assert_eq!((m.points.len(), m.heights.len(), m.points[3].x), (n, n, 3.0));
    // the repair builds again
    let mut h = Host::default();
    let _ = run(EffectOp::Repair, &mut r, &mut h, &mut LogRaster::default());
    assert_eq!(h.calls, [format!("build {n}")]);
}

#[test]
fn it_rises_holds_and_sinks() {
    let mut r = made();
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let mut results = Vec::new();
    for _ in 0..20 {
        results.push(run(EffectOp::Step, &mut r, &mut h, &mut x));
    }
    // risen after 4 ticks (1000 ms), then time left 3000 - 250 a tick; sinking below 1000; 7 below 0
    assert_eq!(results.iter().position(|&v| v == Err(Stop::Ended)), Some(16));
    assert_eq!((own!(r, Volcano).time_left, own!(r, Volcano).growth), (-1000, -1.0));
    let mut s = made();
    for _ in 0..4 {
        let _ = run(EffectOp::Step, &mut s, &mut h, &mut x);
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
    let _ = run(EffectOp::SetUp, &mut r, &mut h, &mut x);
    h.calls.clear();
    assert_eq!(run(EffectOp::Queue, &mut r, &mut h, &mut x), Err(Stop::Unseen));
    assert!(h.calls.is_empty() && x.calls.is_empty() && own!(r, Volcano).model.is_null());
    h.loading = false;
    for _ in 0..2 {
        assert_eq!(run(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    }
    assert_eq!(h.calls, ["texture 0", "queue Terrain", "queue Terrain"]);
    let first = own!(r, Volcano).model;
    assert_eq!(x.made, [first]);
    assert_eq!(x.model(first).name, "volcano model");
    assert_eq!(x.model(first).triangles, [[0, 1, 2]]);
    let _ = run(EffectOp::Repair, &mut r, &mut h, &mut x);
    assert_eq!(own!(r, Volcano).model, first, "the simulation touches no model");
    let _ = run(EffectOp::Queue, &mut r, &mut h, &mut x);
    assert_ne!(own!(r, Volcano).model, first);
    assert!(x.calls.iter().any(|c| c.starts_with("dereference")), "{:?}", x.calls);
}

#[test]
fn the_queue_morphs_the_mesh_and_the_draw_restores_the_depth() {
    let mut r = made();
    let mut h = Host::default();
    let mut x = LogRaster::default();
    let _ = run(EffectOp::SetUp, &mut r, &mut h, &mut x);
    let n = sizes(6.0).vertices as usize;
    own_mut!(r, Volcano).growth = 0.5;
    assert_eq!(run(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    let points = |r: &EeGfxEffectRecord, x: &LogRaster| x.model(own!(r, Volcano).model).points;
    assert_eq!(h.rng.jitter_seed(), 1);
    // no jitter yet (time 0 <= time 2): z between the terrain's 2 and the cone's 10
    assert_eq!(points(&r, &x)[5], Ge3DPoint { x: 5.0, y: 21.0, z: 6.0 });
    assert_eq!(&x.calls[x.calls.len() - 2..], ["bounds", "normals"]);
    assert_eq!(h.calls.last().map(String::as_str), Some("queue Terrain"));
    // past time 2: jittered around the terrain point without changing the saved center or timer
    own_mut!(r, Volcano).time = 301;
    x.calls.clear();
    let _ = run(EffectOp::Queue, &mut r, &mut h, &mut x);
    assert_eq!(&x.calls[n..], ["bounds", "normals"]);
    assert_eq!((own!(r, Volcano).time, own!(r, Volcano).area.center.z), (301, 0.0));
    assert_eq!(h.rng.jitter_seed(), 1);
    assert_eq!(h.rng.random_seed(), 1);
    let moved = points(&r, &x);
    assert!(moved.iter().enumerate().any(|(i, p)| p.x != i as f32));
    assert!(moved.iter().enumerate().all(|(i, p)| (p.x - i as f32).abs() <= 0.25 && p.z == 6.0));
    // grown: done after this queue, then left alone
    own_mut!(r, Volcano).growth = 1.0;
    let _ = run(EffectOp::Queue, &mut r, &mut h, &mut x);
    assert!(own!(r, Volcano).done);
    x.calls.clear();
    let _ = run(EffectOp::Queue, &mut r, &mut h, &mut x);
    assert!(x.calls.is_empty());
    let mut x = LogRaster::default();
    drawn_effect(&mut x, &r, &facts(), &TestPictures::default());
    assert_eq!(
        x.calls,
        ["depth 0 1", "alpharef 0.25", "zbuffer 3", "blend 4 5", "shading 1", "lighting Terrain", "draw 1"]
    );
}

#[test]
fn repainting_a_rising_volcano_cannot_change_the_save_or_rng() {
    let mut h = Host::default();
    let mut visible = made();
    let mut x = LogRaster::default();
    let _ = run(EffectOp::SetUp, &mut visible, &mut h, &mut x);
    let mut hidden = visible.clone();
    for _ in 0..4 {
        let _ = run(EffectOp::Step, &mut visible, &mut h, &mut x);
        let _ = run(EffectOp::Step, &mut hidden, &mut h, &mut x);
        let _ = run(EffectOp::Queue, &mut visible, &mut h, &mut x);
        let vertices = x.model(own!(visible, Volcano).model).points;
        let _ = run(EffectOp::Queue, &mut visible, &mut h, &mut x);
        assert_eq!(x.model(own!(visible, Volcano).model).points, vertices);
        let mut save = |effect: &mut EeGfxEffectRecord| {
            let mut data = WordFile::default();
            assert_eq!(volcano_file(false, of!(effect, Volcano), &mut data, &mut h), Ok(()));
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
    assert_eq!(volcano_file(false, of!(r, Volcano), &mut f, &mut h), Ok(()));
    assert_eq!(f.items.len(), 4 + 3 + 4);
    let mut back = EeGfxEffectRecord::new(GraphicKind::VOLCANO);
    own_mut!(back, Volcano).done = true;
    assert_eq!(volcano_file(true, of!(back, Volcano), &mut f, &mut h), Ok(()));
    assert_eq!(h.calls, ["media"]);
    let mut want = own!(r, Volcano).clone();
    want.done = false;
    want.mesh = None;
    assert_eq!(*own!(back, Volcano), want);
    // a short file: the first error
    let mut short = WordFile { items: f.items[..5].to_vec(), at: 0 };
    assert_eq!(volcano_file(true, of!(back, Volcano), &mut short, &mut h), Err(Error::EndOfFile));
}

#[test]
fn an_area_of_another_size_is_not_loaded() {
    let mut r = made();
    let (mut f, mut h) = (WordFile::default(), Host::default());
    assert_eq!(volcano_file(false, of!(r, Volcano), &mut f, &mut h), Ok(()));
    // the left, top, right and bottom edges
    for (edge, value) in
        [(2, 5000.0), (2, 1e9), (0, -5000.0), (0, 14.0), (1, 5000.0), (3, f32::NAN), (2, f32::INFINITY)]
    {
        let mut broken = WordFile { items: f.items.clone(), at: 0 };
        broken.items[edge] = value.to_bits();
        let mut back = EeGfxEffectRecord::new(GraphicKind::VOLCANO);
        assert_eq!(volcano_file(true, of!(back, Volcano), &mut broken, &mut h), Err(Error::Failed), "{edge} {value}");
    }
    // every edge is as far
    let mut far = WordFile { items: f.items.clone(), at: 0 };
    far.items[..4].fill(3e9_f32.to_bits());
    let mut back = EeGfxEffectRecord::new(GraphicKind::VOLCANO);
    assert_eq!(volcano_file(true, of!(back, Volcano), &mut far, &mut h), Err(Error::Failed));
}
