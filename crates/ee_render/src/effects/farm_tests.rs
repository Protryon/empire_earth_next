//! `farm.rs`'s virtuals: a farm over a mock host and the logging rasterizer.

use super::*;
use crate::effects::draw::{drawn_effect, EffectQueue, TestPictures};
use crate::effects::mock_file::WordFile;
use crate::effects::record::{of, own, own_mut};
use crate::effects::state::{EffectBase, EffectRecord, SaveVersion, Stop};
use crate::scene::draw_names::{DrawnTexture, LogRaster};
use ee_base::math::types::GeVector;
use ee_sim::world::graphic_effects::GraphicKind;

#[derive(Default)]
struct Slope(f32);

impl farm::FarmTerrain for Slope {
    fn z(&self, x: u32, y: u32) -> f32 {
        self.mesh_z(x as f32, y as f32)
    }
    fn mesh_z(&self, x: f32, y: f32) -> f32 {
        self.0 * (x + y * 0.5)
    }
    fn normal(&self, _: u32, _: u32) -> GeVector {
        GeVector { x: 0.0, y: 0.0, z: 1.0 }
    }
}

struct Host {
    calls: Vec<String>,
    farm: Option<Box<ee_sim::geom::farm::FarmGeometry>>,
    installed: Option<ee_sim::world::unit::BuiltModel>,
    session: std::sync::Arc<ee_sim::world::game_hooks::EffectResources>,
    unit: FarmUnit,
    drop_site: Option<(i32, i32)>,
    doppelganger: Option<bool>,
    loops: bool,
    terrain: Slope,
    /// The graphic's media is not loaded yet.
    loading: bool,
}

impl Default for Host {
    fn default() -> Host {
        Host {
            calls: Vec::new(),
            farm: None,
            installed: None,
            session: ee_sim::world::game_hooks::SharedWorld::default().effect_resources().clone(),
            unit: FarmUnit { tile: Some([10, 20]), tile_size: 2, built: false, variant: 0 },
            drop_site: None,
            doppelganger: None,
            loops: false,
            terrain: Slope::default(),
            loading: false,
        }
    }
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
    fn texture_at(&mut self, index: u32) -> DrawnTexture {
        self.calls.push(format!("texture {index}"));
        DrawnTexture::NONE
    }
}

impl FarmHost for Host {
    fn farm_unit(&mut self) -> FarmUnit {
        self.unit
    }
    fn farm_terrain(&mut self) -> &dyn farm::FarmTerrain {
        &self.terrain
    }
    fn farm_drop_site(&mut self) -> Option<(i32, i32)> {
        self.drop_site
    }
    fn farm_set_variant(&mut self, variant: i32) {
        self.unit.variant = variant;
    }
    fn farm_loops(&mut self, _index: u32) -> bool {
        self.loops
    }
    fn farm_doppelganger_any(&mut self) -> bool {
        false
    }
    fn farm_doppelganger(&mut self) -> Option<bool> {
        self.doppelganger
    }
    fn farm_opacity(&mut self, opacity: f32) -> f32 {
        opacity * 0.5
    }
    fn with_farm<R>(
        &mut self,
        f: impl FnOnce(&mut Option<Box<ee_sim::geom::farm::FarmGeometry>>, &ee_sim::world::game_hooks::EffectResources) -> R,
    ) -> R {
        f(&mut self.farm, &self.session)
    }
    fn install_farm(&mut self, built: Option<ee_sim::world::unit::BuiltModel>) {
        self.calls.push(format!("scaled {:?}", built.as_ref().map(|b| b.volumes.radius)));
        self.installed = built;
    }
    fn end_farm(&mut self) {
        if self.farm.take().is_some() {
            self.installed.as_mut().into_iter().for_each(|built| built.mesh = None);
        }
    }
}

impl Host {
    /// The field the farm's unit holds.
    fn field(&self) -> std::sync::Arc<farm::FieldMesh> {
        let built = self.installed.as_ref().expect("collision must be installed before the first tick");
        built.mesh.clone().expect("a live farm keeps its mesh")
    }
}

fn facts() -> GraphicFacts {
    GraphicFacts {
        size: 0.25,
        param2: 100.0,
        param3: 0.5,
        int_param1: 2,
        tick_time: 125.0,
        unit_hit_points: 10,
        ..GraphicFacts::default()
    }
}

fn call(op: EffectOp, r: &mut EffectRecord, h: &mut Host, x: &mut LogRaster) -> OpResult {
    x.drawn(false, |l| farm_effect(op, of!(r, Farm), &facts(), h, l))
}

/// The farm shown in a frame: its two models as the display has them.
fn shown(r: &mut EffectRecord, h: &mut Host, x: &mut LogRaster) {
    assert_eq!(call(EffectOp::Queue, r, h, x), Ok(()));
}

/// A farm made on its unit and set up.
fn made() -> (EffectRecord, Host, LogRaster) {
    let mut r = EffectRecord::new(GraphicKind::FARM);
    let mut h = Host::default();
    let mut x = LogRaster::default();
    assert_eq!(call(EffectOp::Start(EffectStart::OnUnit(None)), &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(call(EffectOp::SetUp, &mut r, &mut h, &mut x), Ok(()));
    (r, h, x)
}

#[test]
fn the_field_covers_the_units_tiles() {
    let (mut r, mut h, mut x) = made();
    assert!(x.made.is_empty(), "the simulation builds no model");
    shown(&mut r, &mut h, &mut x);
    let a = &own!(r, Farm);
    assert_eq!((a.area.left, a.area.top, a.area.right, a.area.bottom), (10.0, 20.0, 11.0, 21.0));
    assert_eq!((a.area.center.x, a.area.center.y), (11.0, 21.0));
    assert_eq!(a.row_length, 3);
    assert!(a.rebuild);
    // The field has no crops yet.
    assert_eq!(x.made, [a.ground]);
    assert!(a.crops.is_none());
    assert_eq!(x.model(a.ground).name, "graphics farm ground model");
    assert_eq!(x.model(a.ground).points.len(), 9);
    assert_eq!(x.model(a.ground).triangles.len(), 8);
    assert_eq!(r.base.bounding_radius, 2.0 * ee_base::math::um::sqrt(0.5));
}

#[test]
fn a_field_is_shown_once_its_textures_can_be_read() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    h.loading = true;
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    h.calls.clear();
    assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Err(Stop::Unseen));
    assert!(h.calls.is_empty() && x.made.is_empty());
    h.loading = false;
    shown(&mut r, &mut h, &mut x);
    assert_eq!(x.made, [own!(r, Farm).ground, own!(r, Farm).crops]);
    assert!(["texture 0", "texture 13", "queue Ground"].iter().all(|call| h.calls.iter().any(|c| c == call)));
    // Nothing changes until the crops sway again.
    x.calls.clear();
    shown(&mut r, &mut h, &mut x);
    assert!(x.calls.is_empty(), "{:?}", x.calls);
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    shown(&mut r, &mut h, &mut x);
    // The model keeps its triangles, and only its points move.
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("store")).count(), 0);
    assert!(!x.calls.is_empty());
}

#[test]
fn the_variant_comes_from_the_first_drop_site() {
    let mut r = EffectRecord::new(GraphicKind::FARM);
    let mut h = Host { drop_site: Some((6, 2)), ..Host::default() };
    let mut x = LogRaster::default();
    let _ = call(EffectOp::Start(EffectStart::OnUnit(None)), &mut r, &mut h, &mut x);
    let _ = call(EffectOp::SetUp, &mut r, &mut h, &mut x);
    // (6 >> 1) & 3 = 3, (2 >> 1) & 3 = 1: variant 0, the ground texture 0
    assert_eq!(h.unit.variant, 0);
    h.drop_site = Some((2, 4));
    let _ = call(EffectOp::SetUp, &mut r, &mut h, &mut x);
    // [1][2] = 0; [(4>>1)&3 = 2]: TILE_VARIANT[1][2] = 0
    h.drop_site = Some((0, 2));
    let _ = call(EffectOp::SetUp, &mut r, &mut h, &mut x);
    assert_eq!(h.unit.variant, 1);
    shown(&mut r, &mut h, &mut x);
    assert!(h.calls.contains(&"texture 10".to_string()));
}

#[test]
fn a_built_farm_grows_and_sways_its_crops() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    assert_eq!(call(EffectOp::Step, &mut r, &mut h, &mut x), Ok(()));
    assert!(!own!(r, Farm).rebuild);
    assert!(own!(r, Farm).has_crops);
    shown(&mut r, &mut h, &mut x);
    let crops = own!(r, Farm).crops;
    // 2 tiles x 3 vertices x 2 rows x 2
    assert_eq!(x.model(crops).points.len(), 24);
    // 125 / 100 per tick: past 1 on the first step
    assert_eq!(own!(r, Farm).sway.frame, Some(1));
    let after = x.model(crops).points.clone();
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    // only a drawn field shows the simulation's pose
    assert_eq!(x.model(crops).points, after);
    shown(&mut r, &mut h, &mut x);
    let moved = x.model(crops).points.clone();
    // the tops (the first row of each pair) move, the feet stay
    assert_ne!(moved[0], after[0]);
    assert_eq!(moved[3], after[3]);
    h.calls.retain(|call| !call.starts_with("queue"));
    let mesh = h.field();
    assert_eq!(mesh.crops().vertex_arrays[0], moved);
    // LogRaster records Bounds without executing it. Check the submitted
    // vertices directly and the radius of this flat unit square.
    let ground = &x.model(own!(r, Farm).ground).points;
    assert_eq!(&mesh.ground.vertex_arrays[0], ground);
    let radius = ee_base::math::um::sqrt(0.5);
    assert!(h.calls.contains(&format!("scaled {:?}", Some(radius))));
}

#[test]
fn a_dead_farm_ends_without_a_doppelganger() {
    let (mut r, mut h, mut x) = made();
    let g = GraphicFacts { unit_hit_points: 0, ..facts() };
    // SAFETY: a live record
    assert_eq!(x.drawn(false, |l| farm_effect(EffectOp::Step, of!(r, Farm), &g, &mut h, l)), Err(Stop::Ended));
}

#[test]
fn the_queue_stores_the_field_and_the_draw_follows_it() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    h.doppelganger = Some(false);
    x.calls.clear();
    assert_eq!(call(EffectOp::Queue, &mut r, &mut h, &mut x), Ok(()));
    assert!(own!(r, Farm).doppelganger && !own!(r, Farm).draw_crops && own!(r, Farm).draw_shown);
    assert_eq!(own!(r, Farm).draw_opacity, 0.5);
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("store")).count(), 2);
    x.calls.clear();
    drawn_effect(&mut x, &r, &facts(), &TestPictures::default());
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 1);
    assert!(x.calls.contains(&"lighting DimUnit".to_string()));
    assert_eq!(x.calls.last().unwrap(), "draw 1");
    h.doppelganger = None;
    let _ = call(EffectOp::Queue, &mut r, &mut h, &mut x);
    x.calls.clear();
    drawn_effect(&mut x, &r, &facts(), &TestPictures::default());
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 2);
}

#[test]
fn a_saved_farm_loads_and_repairs() {
    let (mut r, mut h, mut x) = made();
    own_mut!(r, Farm).bb4 = true;
    let mut f = WordFile::default();
    assert_eq!(farm_file(false, of!(r, Farm), &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    let mut l = EffectRecord::new(GraphicKind::FARM);
    assert_eq!(farm_file(true, of!(l, Farm), &mut f, SaveVersion::new(1, 0), &mut h), Ok(()));
    assert_eq!(own!(l, Farm).area, own!(r, Farm).area);
    assert!(own!(l, Farm).rebuild && !own!(l, Farm).bb4);
    h.unit.built = true;
    assert_eq!(call(EffectOp::Repair, &mut l, &mut h, &mut x), Ok(()));
    assert!(!own!(l, Farm).rebuild && own!(l, Farm).has_crops);
    shown(&mut l, &mut h, &mut x);
    assert!(!own!(l, Farm).ground.is_none() && !own!(l, Farm).crops.is_none());
}

#[test]
fn repair_keeps_the_saved_crop_when_the_nearest_drop_site_changed() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    h.unit.variant = 4;
    h.drop_site = Some((0, 4)); // A new field would choose 2 and crop frame 8 here.
    h.calls.clear();
    assert_eq!(call(EffectOp::Repair, &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(h.unit.variant, 4);
    shown(&mut r, &mut h, &mut x);
    assert!(h.calls.iter().any(|call| call == "texture 1"));
    assert!(h.calls.iter().any(|call| call == "texture 9"));
    h.unit.variant = -1;
    assert_eq!(call(EffectOp::Repair, &mut r, &mut h, &mut x), Ok(()));
    assert_eq!(h.unit.variant, 2);
}

#[test]
fn reloaded_crops_match_collision_and_draw_before_and_after_the_next_step() {
    fn step(r: &mut EffectRecord, h: &mut Host, x: &mut LogRaster) {
        let g = GraphicFacts { tick_time: 62.5, ..facts() };
        let op = EffectOp::Step;
        assert_eq!(x.drawn(false, |l| farm_effect(op, of!(r, Farm), &g, h, l)), Ok(()));
    }
    fn points(r: &mut EffectRecord, h: &mut Host, x: &mut LogRaster) -> Vec<Ge3DPoint> {
        let collision = h.field().crops().vertex_arrays[0].clone();
        shown(r, h, x);
        assert_eq!(collision, x.model(own!(r, Farm).crops).points);
        collision
    }
    let version = SaveVersion::minor(289);
    // Check an upright field, a partial cycle, and index zero after one full turn.
    for (steps, frame) in [(1, None), (3, Some(1)), (103, Some(0))] {
        let (mut r, mut h, mut x) = made();
        h.unit.built = true;
        for _ in 0..steps {
            step(&mut r, &mut h, &mut x);
        }
        assert_eq!(own!(r, Farm).sway.frame, frame);
        let mut f = WordFile::default();
        assert_eq!(farm_file(false, of!(r, Farm), &mut f, version, &mut h), Ok(()));
        let mut back = EffectRecord::new(GraphicKind::FARM);
        let mut other = Host::default();
        other.unit.built = true;
        let mut y = LogRaster::default();
        assert_eq!(farm_file(true, of!(back, Farm), &mut f, version, &mut other), Ok(()));
        assert_eq!(f.at, f.items.len());
        assert_eq!(call(EffectOp::Repair, &mut back, &mut other, &mut y), Ok(()));
        for _ in 0..5 {
            assert_eq!(own!(back, Farm).sway, own!(r, Farm).sway);
            assert_eq!(points(&mut r, &mut h, &mut x), points(&mut back, &mut other, &mut y));
            step(&mut r, &mut h, &mut x);
            step(&mut back, &mut other, &mut y);
        }
    }
}

#[test]
fn repaired_farms_keep_their_own_heights_when_adjacent_terrain_changes() {
    fn models(h: &Host) -> [Vec<Ge3DPoint>; 2] {
        let field = h.field();
        [&*field.ground, field.crops()].map(|m| m.vertex_arrays[0].clone())
    }
    for built in [false, true] {
        let (mut r, mut h, mut x) = made();
        h.terrain.0 = 0.125;
        assert_eq!(call(EffectOp::Rebuild, &mut r, &mut h, &mut x), Ok(()));
        assert!(h.installed.as_ref().is_none_or(|built| built.mesh.is_none()), "no field until the next step");
        // Ground and crops can be built at different times.
        h.terrain.0 = 0.25;
        h.unit.built = built;
        assert_eq!(call(EffectOp::Step, &mut r, &mut h, &mut x), Ok(()));
        h.terrain.0 = 0.0;
        let before = models(&h);
        assert_ne!(before[0][0].z, before[0][1].z);
        for minor in [292, 293] {
            let version = SaveVersion::minor(minor);
            let mut f = WordFile::default();
            assert_eq!(farm_file(false, of!(r, Farm), &mut f, version, &mut h), Ok(()));
            let mut back = EffectRecord::new(GraphicKind::FARM);
            let mut other = Host { unit: h.unit, ..Host::default() };
            let mut y = LogRaster::default();
            assert_eq!(farm_file(true, of!(back, Farm), &mut f, version, &mut other), Ok(()));
            assert_eq!(f.at, f.items.len());
            assert_eq!(call(EffectOp::Repair, &mut back, &mut other, &mut y), Ok(()));
            assert!(own!(back, Farm).pending_heights.is_none());
            if minor == 292 {
                assert_ne!(before, models(&other));
                continue;
            }
            assert_eq!(before, models(&other));
            shown(&mut back, &mut other, &mut y);
            assert_eq!(before[0], y.model(own!(back, Farm).ground).points);
            if built {
                assert_eq!(before[1], y.model(own!(back, Farm).crops).points);
            }
            // Finishing the field after a reload must use the new terrain.
            h.unit.built = true;
            other.unit.built = true;
            for _ in 0..4 {
                assert_eq!(call(EffectOp::Step, &mut r, &mut h, &mut x), Ok(()));
                assert_eq!(call(EffectOp::Step, &mut back, &mut other, &mut y), Ok(()));
                assert_eq!(models(&h), models(&other));
            }
            // A real terrain rebuild must discard the old elevation.
            assert_eq!(call(EffectOp::Rebuild, &mut back, &mut other, &mut y), Ok(()));
            assert_eq!(call(EffectOp::Step, &mut back, &mut other, &mut y), Ok(()));
            let flat = models(&other);
            assert_eq!(flat[0][0].z, flat[0][1].z);
        }
    }
}

#[test]
fn farm_height_records_reject_truncation_nonfinite_data_and_wrong_layouts() {
    let version = SaveVersion::minor(293);
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    let mut old = WordFile::default();
    assert_eq!(farm_file(false, of!(r, Farm), &mut old, SaveVersion::minor(292), &mut h), Ok(()));
    let mut f = WordFile::default();
    assert_eq!(farm_file(false, of!(r, Farm), &mut f, version, &mut h), Ok(()));
    let start = old.items.len();
    assert_eq!(old.items, f.items[..start]);
    for end in start..f.items.len() {
        let mut short = WordFile { items: f.items[..end].to_vec(), at: 0 };
        assert_ne!(farm_file(true, of!(r, Farm), &mut short, version, &mut h), Ok(()));
    }
    for (index, value) in
        [(start, u32::MAX), (start + 1, f32::INFINITY.to_bits()), (f.items.len() - 1, f32::NAN.to_bits())]
    {
        let mut broken = WordFile { items: f.items.clone(), at: 0 };
        broken.items[index] = value;
        assert_ne!(farm_file(true, of!(r, Farm), &mut broken, version, &mut h), Ok(()));
    }
    let mut back = EffectRecord::new(GraphicKind::FARM);
    assert_eq!(farm_file(true, of!(back, Farm), &mut f, version, &mut h), Ok(()));
    h.unit.tile_size = 3;
    assert_ne!(call(EffectOp::Repair, &mut back, &mut h, &mut x), Ok(()));
}

#[test]
fn farm_archive_keeps_legacy_boundaries_and_rejects_bad_motion_records() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
    let mut f = WordFile::default();
    let legacy = SaveVersion::minor(288);
    assert_eq!(farm_file(false, of!(r, Farm), &mut f, legacy, &mut h), Ok(()));
    let fields = f.items.len();
    f.items.push(0xdeadbeef);
    assert_eq!(farm_file(true, of!(r, Farm), &mut f, legacy, &mut h), Ok(()));
    assert_eq!(f.at, fields);
    assert_eq!(own!(r, Farm).sway, farm::Sway::default());
    let current = SaveVersion::minor(289);
    for extra in [&[][..], &[0], &[0, 64], &[0, (-2i32) as u32], &[f32::NAN.to_bits(), 0]] {
        f.at = 0;
        f.items.truncate(fields);
        f.items.extend_from_slice(extra);
        assert_ne!(farm_file(true, of!(r, Farm), &mut f, current, &mut h), Ok(()));
    }
}

#[test]
fn previewing_a_move_cannot_change_the_saved_field_or_the_next_step() {
    fn saved(r: &mut EffectRecord, h: &mut Host) -> Vec<u32> {
        let mut file = WordFile::default();
        assert_eq!(crate::effects::state::save_base(&r.base, &mut file, 3, Some(4)), Ok(()));
        assert_eq!(crate::effects::state::save_3d(&r.base, &mut file), Ok(()));
        assert_eq!(farm_file(false, of!(r, Farm), &mut file, SaveVersion::new(1, 0), h), Ok(()));
        file.items
    }

    fn moved(frames: usize) -> (Vec<u32>, farm::Sway, Vec<String>) {
        let (mut r, mut h, mut x) = made();
        h.unit.built = true;
        let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
        let before = saved(&mut r, &mut h);
        let original = r.base.transformation;
        shown(&mut r, &mut h, &mut x);
        h.unit.tile = Some([14, 20]);
        h.drop_site = Some((0, 2));
        h.calls.clear();
        let g = GraphicFacts { free_camera: true, ..facts() };
        for _ in 0..frames {
            let op = EffectOp::Queue;
            assert_eq!(x.drawn(false, |l| farm_effect(op, of!(r, Farm), &g, &mut h, l)), Ok(()));
            assert_eq!(own!(r, Farm).preview, Some((14, 20, true)));
            assert_eq!(saved(&mut r, &mut h), before);
            assert_eq!(r.base.transformation, original);
            assert_eq!(h.unit.variant, 0);
        }
        assert!(h.calls.iter().all(|call| call == "queue Ground"));
        h.calls.clear();
        let _ = call(EffectOp::Step, &mut r, &mut h, &mut x);
        assert_ne!(r.base.transformation, original);
        assert_eq!(own!(r, Farm).area.left, 14.0);
        assert_eq!(own!(r, Farm).preview, None);
        assert_eq!(h.unit.variant, 1);
        assert!(h.calls.iter().all(|call| call != "media"));
        (saved(&mut r, &mut h), own!(r, Farm).sway, h.calls)
    }

    assert_eq!(moved(3), moved(0));
}

#[test]
fn a_field_moved_back_is_shown_as_before_the_preview() {
    let (mut r, mut h, mut x) = made();
    h.terrain.0 = 0.25;
    h.unit.built = true;
    let _ = call(EffectOp::Rebuild, &mut r, &mut h, &mut x);
    let mut frame = |h: &mut Host| {
        let g = GraphicFacts { free_camera: true, ..facts() };
        let op = EffectOp::Queue;
        assert_eq!(x.drawn(false, |l| farm_effect(op, of!(r, Farm), &g, h, l)), Ok(()));
        [own!(r, Farm).ground, own!(r, Farm).crops].map(|model| x.model(model).points)
    };
    let field = frame(&mut h);
    h.terrain.0 = 0.5;
    h.unit.tile = Some([14, 20]);
    let preview = frame(&mut h);
    assert_ne!(field, preview);
    assert_eq!(frame(&mut h), preview);
    h.unit.tile = Some([10, 20]);
    assert_eq!(frame(&mut h), field);
}

#[test]
fn the_editor_and_the_field_use_opposite_vertical_edges() {
    let (r, _, _) = made();
    let farm = &own!(r, Farm);
    let touches = |left, bottom, right, top| farm.overlaps(PaintRect { left, bottom, right, top });
    // The field spans x 10 through 11 and y 20 through 21.
    assert!(touches(6, 15, 10, 20));
    assert!(touches(11, 21, 15, 26));
    assert!(touches(8, 19, 13, 24));
    assert!(touches(10, 21, 10, 21));
    assert!(!touches(6, 15, 10, 19));
    assert!(!touches(6, 15, 9, 20));
    assert!(!touches(11, 22, 15, 26));
    assert!(!touches(12, 21, 15, 26));
}

#[test]
fn a_field_larger_than_its_farm_is_not_loaded() {
    let version = SaveVersion::minor(288);
    let (mut r, mut h, mut x) = made();
    let mut f = WordFile::default();
    assert_eq!(farm_file(false, of!(r, Farm), &mut f, version, &mut h), Ok(()));
    let area = own!(r, Farm).area;
    let mut load = |edge: usize, value: f32| {
        let mut broken = WordFile { items: f.items.clone(), at: 0 };
        broken.items[edge] = value.to_bits();
        let mut back = EffectRecord::new(GraphicKind::FARM);
        let loaded = farm_file(true, of!(back, Farm), &mut broken, version, &mut h);
        (loaded, loaded.is_ok().then(|| call(EffectOp::Repair, &mut back, &mut h, &mut x)))
    };
    // the left, top, right and bottom edges; no field has 256 tiles a side
    for (edge, value) in [(2, area.left + 300.0), (2, area.left - 2.0), (3, 1e9), (0, f32::NAN)] {
        assert_eq!(load(edge, value), (Err(Error::Failed), None), "{edge} {value}");
    }
    // more tiles a side than the farm
    for (edge, value) in [(2, area.right + 3.0), (3, area.bottom + 3.0)] {
        assert_eq!(load(edge, value), (Ok(()), Some(Err(Stop::Failed(Error::Failed)))), "{edge} {value}");
    }
}
