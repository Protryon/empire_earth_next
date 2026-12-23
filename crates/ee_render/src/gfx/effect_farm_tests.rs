//! `effect_farm.rs`'s virtuals: a farm over a mock host and the logging rasterizer.

use super::*;
use crate::gfx::effect_beam::EeGfxBeamUnit;
use crate::gfx::effect_rising::{effect3d, effect3d_file};
use crate::gfx::effect_state::EeGfxEffectRecord;
use crate::gfx::effect_state::SaveVersion;
use crate::gfx::raster::{EeGfxTexture, LogRaster};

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
    unit: EeGfxFarmUnit,
    drop_site: Option<(i32, i32)>,
    doppelganger: i32,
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
            unit: EeGfxFarmUnit { tile_x: 10, tile_y: 20, tile_size: 2, built: false, cloaked: 0 },
            drop_site: None,
            doppelganger: -1,
            loops: false,
            terrain: Slope::default(),
            loading: false,
        }
    }
}

impl Effect3DHost for Host {
    fn unit_position(&mut self) -> Ge3DPoint {
        Ge3DPoint::default()
    }
    fn model_height(&mut self) -> f32 {
        0.0
    }
    fn move_to(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord, _at: Ge3DPoint) {
        self.calls.push("move".into());
    }
    fn create_line(&mut self, _s: &Ge3DPoint, _d: &GeVector, _l: u32) {}
    fn base_queue(&mut self, _r: &mut crate::gfx::effect_state::EeGfxEffectRecord) -> i32 {
        0
    }
    fn queue(&mut self, index: u32) {
        self.calls.push(format!("queue {index}"));
    }
    fn load_media(&mut self) -> i32 {
        self.calls.push("media".into());
        0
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
    fn follow_unit(&mut self, _r: &mut EeGfxEffectRecord) {}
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
    fn texture_at(&mut self, index: u32) -> EeGfxTexture {
        self.calls.push(format!("texture {index}"));
        EeGfxTexture::NONE
    }
    fn farm_unit(&mut self) -> EeGfxFarmUnit {
        self.unit
    }
    fn farm_terrain(&mut self) -> &dyn farm::FarmTerrain {
        &self.terrain
    }
    fn farm_drop_site(&mut self) -> Option<(i32, i32)> {
        self.drop_site
    }
    fn farm_set_variant(&mut self, variant: i32) {
        self.unit.cloaked = variant;
    }
    fn farm_loops(&mut self, _index: u32) -> bool {
        self.loops
    }
    fn farm_doppelganger(&mut self) -> i32 {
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

#[derive(Default)]
struct Mem {
    items: Vec<u32>,
    at: usize,
}

impl EffectFile for Mem {
    fn is_open(&mut self) -> bool {
        true
    }
    fn read_u32(&mut self, v: &mut u32) -> i32 {
        let Some(&x) = self.items.get(self.at) else { return 3 };
        self.at += 1;
        *v = x;
        0
    }
    fn read_i32(&mut self, v: &mut i32) -> i32 {
        let mut x = 0;
        let res = self.read_u32(&mut x);
        *v = x as i32;
        res
    }
    fn read_f32(&mut self, v: &mut f32) -> i32 {
        let mut x = 0;
        let res = self.read_u32(&mut x);
        *v = f32::from_bits(x);
        res
    }
    fn read_bool(&mut self, v: &mut bool) -> i32 {
        let mut x = 0;
        let res = self.read_u32(&mut x);
        *v = x != 0;
        res
    }
    fn write_u32(&mut self, v: u32) -> i32 {
        self.items.push(v);
        0
    }
    fn write_i32(&mut self, v: i32) -> i32 {
        self.write_u32(v as u32)
    }
    fn write_f32(&mut self, v: f32) -> i32 {
        self.write_u32(v.to_bits())
    }
    fn write_bool(&mut self, v: bool) -> i32 {
        self.write_u32(v as u32)
    }
}

fn facts() -> EeGfxGraphicFacts {
    EeGfxGraphicFacts {
        size: 0.25,
        param2: 100.0,
        param3: 0.5,
        int_param1: 2,
        tick_time: 125.0,
        unit_hit_points: 10,
        ..EeGfxGraphicFacts::default()
    }
}

fn call(op: EeGfxEffect3DOp, r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> i32 {
    x.drawn(op.draws(), |l| effect3d(op, r, &facts(), h, l))
}

/// The farm shown in a frame: its two models as the display has them.
fn shown(r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) {
    assert_eq!(call(EeGfxEffect3DOp::Queue, r, h, x), OK);
}

/// A farm made on its unit and set up.
fn made() -> (EeGfxEffectRecord, Host, LogRaster) {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
    let mut h = Host::default();
    let mut x = LogRaster::default();
    assert_eq!(call(EeGfxEffect3DOp::Create, &mut r, &mut h, &mut x), 0);
    assert_eq!(call(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x), 0);
    (r, h, x)
}

#[test]
fn the_field_covers_the_units_tiles() {
    let (mut r, mut h, mut x) = made();
    assert!(x.made.is_empty(), "the simulation builds no model");
    shown(&mut r, &mut h, &mut x);
    let a = &r.farm;
    assert_eq!((a.area.left, a.area.top, a.area.right, a.area.bottom), (10.0, 20.0, 11.0, 21.0));
    assert_eq!((a.area.center.x, a.area.center.y), (11.0, 21.0));
    assert_eq!(a.row_length, 3);
    assert!(a.rebuild);
    // The field has no crops yet.
    assert_eq!(x.made, [a.ground]);
    assert!(a.crops.is_null());
    assert_eq!(x.model(a.ground).name, "graphics farm ground model");
    assert_eq!(x.model(a.ground).points.len(), 9);
    assert_eq!(x.model(a.ground).triangles.len(), 8);
    assert_eq!(r.bounding_radius, 2.0 * ee_base::math::um::sqrt(0.5));
}

#[test]
fn a_field_is_shown_once_its_textures_can_be_read() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    h.loading = true;
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    h.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), NOT_SHOWN);
    assert!(h.calls.is_empty() && x.made.is_empty());
    h.loading = false;
    shown(&mut r, &mut h, &mut x);
    assert_eq!(x.made, [r.farm.ground, r.farm.crops]);
    assert!(["texture 0", "texture 13", "queue 0"].iter().all(|call| h.calls.iter().any(|c| c == call)));
    // Nothing changes until the crops sway again.
    x.calls.clear();
    shown(&mut r, &mut h, &mut x);
    assert!(x.calls.is_empty(), "{:?}", x.calls);
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    shown(&mut r, &mut h, &mut x);
    // The model keeps its triangles, and only its points move.
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("store")).count(), 0);
    assert!(!x.calls.is_empty());
}

#[test]
fn the_variant_comes_from_the_first_drop_site() {
    let mut r = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
    let mut h = Host { drop_site: Some((6, 2)), ..Host::default() };
    let mut x = LogRaster::default();
    call(EeGfxEffect3DOp::Create, &mut r, &mut h, &mut x);
    call(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x);
    // (6 >> 1) & 3 = 3, (2 >> 1) & 3 = 1: variant 0, the ground texture 0
    assert_eq!(h.unit.cloaked, 0);
    h.drop_site = Some((2, 4));
    call(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x);
    // [1][2] = 0; [(4>>1)&3 = 2]: TILE_VARIANT[1][2] = 0
    h.drop_site = Some((0, 2));
    call(EeGfxEffect3DOp::SetUp, &mut r, &mut h, &mut x);
    assert_eq!(h.unit.cloaked, 1);
    shown(&mut r, &mut h, &mut x);
    assert!(h.calls.contains(&"texture 10".to_string()));
}

#[test]
fn a_built_farm_grows_and_sways_its_crops() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x), 0);
    assert!(!r.farm.rebuild);
    assert!(r.farm.has_crops);
    shown(&mut r, &mut h, &mut x);
    let crops = r.farm.crops;
    // 2 tiles x 3 vertices x 2 rows x 2
    assert_eq!(x.model(crops).points.len(), 24);
    // 125 / 100 per tick: past 1 on the first step
    assert_eq!(r.farm.sway.frame, Some(1));
    let after = x.model(crops).points.clone();
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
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
    let ground = &x.model(r.farm.ground).points;
    assert_eq!(&mesh.ground.vertex_arrays[0], ground);
    let radius = ee_base::math::um::sqrt(0.5);
    assert!(h.calls.contains(&format!("scaled {:?}", Some(radius))));
}

#[test]
fn a_dead_farm_ends_without_a_doppelganger() {
    let (mut r, mut h, mut x) = made();
    let g = EeGfxGraphicFacts { unit_hit_points: 0, ..facts() };
    // SAFETY: a live record
    assert_eq!(x.drawn(EeGfxEffect3DOp::Step.draws(), |l| effect3d(EeGfxEffect3DOp::Step, &mut r, &g, &mut h, l)), 7);
}

#[test]
fn the_queue_stores_the_field_and_the_draw_follows_it() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    h.doppelganger = 0;
    x.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x), 0);
    assert!(r.farm.doppelganger && !r.farm.draw_crops && r.farm.draw_shown);
    assert_eq!(r.farm.draw_opacity, 0.5);
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("store")).count(), 2);
    x.calls.clear();
    call(EeGfxEffect3DOp::DrawPass2, &mut r, &mut h, &mut x);
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 1);
    assert!(x.calls.contains(&"lighting DimUnit".to_string()));
    assert_eq!(x.calls.last().unwrap(), "shading 1");
    h.doppelganger = -1;
    call(EeGfxEffect3DOp::Queue, &mut r, &mut h, &mut x);
    x.calls.clear();
    call(EeGfxEffect3DOp::DrawPass2, &mut r, &mut h, &mut x);
    assert_eq!(x.calls.iter().filter(|c| c.starts_with("draw")).count(), 2);
}

#[test]
fn a_saved_farm_loads_and_repairs() {
    let (mut r, mut h, mut x) = made();
    r.farm.bb4 = true;
    let mut f = Mem::default();
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, 0, &mut r, &mut f, SaveVersion::new(1, 0), &mut h), 0);
    let mut l = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
    assert_eq!(effect3d_file(EeGfxEffect3DOp::Load, 0, &mut l, &mut f, SaveVersion::new(1, 0), &mut h), 0);
    assert_eq!(l.farm.area, r.farm.area);
    assert!(l.farm.rebuild && !l.farm.bb4);
    h.unit.built = true;
    assert_eq!(call(EeGfxEffect3DOp::Repair, &mut l, &mut h, &mut x), 0);
    assert!(!l.farm.rebuild && l.farm.has_crops);
    shown(&mut l, &mut h, &mut x);
    assert!(!l.farm.ground.is_null() && !l.farm.crops.is_null());
}

#[test]
fn repair_keeps_the_saved_crop_when_the_nearest_drop_site_changed() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    h.unit.cloaked = 4;
    h.drop_site = Some((0, 4)); // A new field would choose 2 and crop frame 8 here.
    h.calls.clear();
    assert_eq!(call(EeGfxEffect3DOp::Repair, &mut r, &mut h, &mut x), OK);
    assert_eq!(h.unit.cloaked, 4);
    shown(&mut r, &mut h, &mut x);
    assert!(h.calls.iter().any(|call| call == "texture 1"));
    assert!(h.calls.iter().any(|call| call == "texture 9"));
    h.unit.cloaked = -1;
    assert_eq!(call(EeGfxEffect3DOp::Repair, &mut r, &mut h, &mut x), OK);
    assert_eq!(h.unit.cloaked, 2);
}

#[test]
fn reloaded_crops_match_collision_and_draw_before_and_after_the_next_step() {
    fn step(r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) {
        let g = EeGfxGraphicFacts { tick_time: 62.5, ..facts() };
        let op = EeGfxEffect3DOp::Step;
        assert_eq!(x.drawn(op.draws(), |l| effect3d(op, r, &g, h, l)), OK);
    }
    fn points(r: &mut EeGfxEffectRecord, h: &mut Host, x: &mut LogRaster) -> Vec<Ge3DPoint> {
        let collision = h.field().crops().vertex_arrays[0].clone();
        shown(r, h, x);
        assert_eq!(collision, x.model(r.farm.crops).points);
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
        assert_eq!(r.farm.sway.frame, frame);
        let mut f = Mem::default();
        assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, OK, &mut r, &mut f, version, &mut h), OK);
        let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
        let mut other = Host::default();
        other.unit.built = true;
        let mut y = LogRaster::default();
        assert_eq!(effect3d_file(EeGfxEffect3DOp::Load, OK, &mut back, &mut f, version, &mut other), OK);
        assert_eq!(f.at, f.items.len());
        assert_eq!(call(EeGfxEffect3DOp::Repair, &mut back, &mut other, &mut y), OK);
        for _ in 0..5 {
            assert_eq!(back.farm.sway, r.farm.sway);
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
        assert_eq!(call(EeGfxEffect3DOp::Rebuild, &mut r, &mut h, &mut x), OK);
        assert!(h.installed.as_ref().is_none_or(|built| built.mesh.is_none()), "no field until the next step");
        // Ground and crops can be built at different times.
        h.terrain.0 = 0.25;
        h.unit.built = built;
        assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x), OK);
        h.terrain.0 = 0.0;
        let before = models(&h);
        assert_ne!(before[0][0].z, before[0][1].z);
        for minor in [292, 293] {
            let version = SaveVersion::minor(minor);
            let mut f = Mem::default();
            assert_eq!(farm_file(false, &mut r, &mut f, version, &mut h), OK);
            let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
            let mut other = Host { unit: h.unit, ..Host::default() };
            let mut y = LogRaster::default();
            assert_eq!(farm_file(true, &mut back, &mut f, version, &mut other), OK);
            assert_eq!(f.at, f.items.len());
            assert_eq!(call(EeGfxEffect3DOp::Repair, &mut back, &mut other, &mut y), OK);
            assert!(back.farm.pending_heights.is_none());
            if minor == 292 {
                assert_ne!(before, models(&other));
                continue;
            }
            assert_eq!(before, models(&other));
            shown(&mut back, &mut other, &mut y);
            assert_eq!(before[0], y.model(back.farm.ground).points);
            if built {
                assert_eq!(before[1], y.model(back.farm.crops).points);
            }
            // Finishing the field after a reload must use the new terrain.
            h.unit.built = true;
            other.unit.built = true;
            for _ in 0..4 {
                assert_eq!(call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x), OK);
                assert_eq!(call(EeGfxEffect3DOp::Step, &mut back, &mut other, &mut y), OK);
                assert_eq!(models(&h), models(&other));
            }
            // A real terrain rebuild must discard the old elevation.
            assert_eq!(call(EeGfxEffect3DOp::Rebuild, &mut back, &mut other, &mut y), OK);
            assert_eq!(call(EeGfxEffect3DOp::Step, &mut back, &mut other, &mut y), OK);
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
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    let mut old = Mem::default();
    assert_eq!(farm_file(false, &mut r, &mut old, SaveVersion::minor(292), &mut h), OK);
    let mut f = Mem::default();
    assert_eq!(farm_file(false, &mut r, &mut f, version, &mut h), OK);
    let start = old.items.len();
    assert_eq!(old.items, f.items[..start]);
    for end in start..f.items.len() {
        let mut short = Mem { items: f.items[..end].to_vec(), at: 0 };
        assert_ne!(farm_file(true, &mut r, &mut short, version, &mut h), OK);
    }
    for (index, value) in
        [(start, u32::MAX), (start + 1, f32::INFINITY.to_bits()), (f.items.len() - 1, f32::NAN.to_bits())]
    {
        let mut broken = Mem { items: f.items.clone(), at: 0 };
        broken.items[index] = value;
        assert_ne!(farm_file(true, &mut r, &mut broken, version, &mut h), OK);
    }
    let mut back = EeGfxEffectRecord::new(EE_GFX_EFFECT_KIND_FARM);
    assert_eq!(farm_file(true, &mut back, &mut f, version, &mut h), OK);
    h.unit.tile_size = 3;
    assert_ne!(call(EeGfxEffect3DOp::Repair, &mut back, &mut h, &mut x), OK);
}

#[test]
fn farm_archive_keeps_legacy_boundaries_and_rejects_bad_motion_records() {
    let (mut r, mut h, mut x) = made();
    h.unit.built = true;
    call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
    let mut f = Mem::default();
    let legacy = SaveVersion::minor(288);
    assert_eq!(farm_file(false, &mut r, &mut f, legacy, &mut h), OK);
    let fields = f.items.len();
    f.items.push(0xdeadbeef);
    assert_eq!(farm_file(true, &mut r, &mut f, legacy, &mut h), OK);
    assert_eq!(f.at, fields);
    assert_eq!(r.farm.sway, farm::Sway::default());
    let current = SaveVersion::minor(289);
    for extra in [&[][..], &[0], &[0, 64], &[0, (-2i32) as u32], &[f32::NAN.to_bits(), 0]] {
        f.at = 0;
        f.items.truncate(fields);
        f.items.extend_from_slice(extra);
        assert_ne!(farm_file(true, &mut r, &mut f, current, &mut h), OK);
    }
}

#[test]
fn previewing_a_move_cannot_change_the_saved_field_or_the_next_step() {
    fn saved(r: &mut EeGfxEffectRecord, h: &mut Host) -> Vec<u32> {
        let mut file = Mem::default();
        assert_eq!(crate::gfx::effect_state::save_base(r, &mut file, 3, 4), OK);
        assert_eq!(crate::gfx::effect_state::save_3d(r, &mut file), OK);
        assert_eq!(effect3d_file(EeGfxEffect3DOp::Save, 0, r, &mut file, SaveVersion::new(1, 0), h), OK);
        file.items
    }

    fn moved(frames: usize) -> (Vec<u32>, farm::Sway, Vec<String>) {
        let (mut r, mut h, mut x) = made();
        h.unit.built = true;
        call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
        let before = saved(&mut r, &mut h);
        let original = r.transformation;
        shown(&mut r, &mut h, &mut x);
        h.unit.tile_x = 14;
        h.drop_site = Some((0, 2));
        h.calls.clear();
        let g = EeGfxGraphicFacts { free_camera: true, ..facts() };
        for _ in 0..frames {
            let op = EeGfxEffect3DOp::Queue;
            assert_eq!(x.drawn(op.draws(), |l| effect3d(op, &mut r, &g, &mut h, l)), OK);
            assert_eq!(r.farm.preview, Some((14, 20, true)));
            assert_eq!(saved(&mut r, &mut h), before);
            assert_eq!(r.transformation, original);
            assert_eq!(h.unit.cloaked, 0);
        }
        assert!(h.calls.iter().all(|call| call == "queue 0"));
        h.calls.clear();
        call(EeGfxEffect3DOp::Step, &mut r, &mut h, &mut x);
        assert_ne!(r.transformation, original);
        assert_eq!(r.farm.area.left, 14.0);
        assert_eq!(r.farm.preview, None);
        assert_eq!(h.unit.cloaked, 1);
        assert!(h.calls.iter().all(|call| call != "media"));
        (saved(&mut r, &mut h), r.farm.sway, h.calls)
    }

    assert_eq!(moved(3), moved(0));
}

#[test]
fn a_field_moved_back_is_shown_as_before_the_preview() {
    let (mut r, mut h, mut x) = made();
    h.terrain.0 = 0.25;
    h.unit.built = true;
    call(EeGfxEffect3DOp::Rebuild, &mut r, &mut h, &mut x);
    let mut frame = |h: &mut Host| {
        let g = EeGfxGraphicFacts { free_camera: true, ..facts() };
        let op = EeGfxEffect3DOp::Queue;
        assert_eq!(x.drawn(op.draws(), |l| effect3d(op, &mut r, &g, h, l)), OK);
        [r.farm.ground, r.farm.crops].map(|model| x.model(model).points)
    };
    let field = frame(&mut h);
    h.terrain.0 = 0.5;
    h.unit.tile_x += 4;
    let preview = frame(&mut h);
    assert_ne!(field, preview);
    assert_eq!(frame(&mut h), preview);
    h.unit.tile_x -= 4;
    assert_eq!(frame(&mut h), field);
}
