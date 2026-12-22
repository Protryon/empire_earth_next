//! The unit picker's walks over its entries (`EEUnitPicker.cpp`): `FindUnit` (the screen ray against every drawn
//! unit's model, the hits' exact retest and ranking, the chosen unit's carrier), the box selection's
//! `PickUnitsOfType`, `PickUnits` and `PickUnitsInRectangle` (the filters, the carriers, the units before the
//! buildings) and their frustum test `GetIsEntryInView` / `GetIsModelInView` (the bounding sphere, then the vertices
//! of a coarse LOD, the sub-models). The decisions they make per hit are `pick.rs`'s.
//!
//! The game owns the entry buffer and locks it for each walk. The host sees the current
//! entry directly, including its temporary hit-test scale, and collects the chosen IDs.

use ee_base::math::types::{Ge2DPoint, Ge3DLine, Ge3DPlane, Ge3DPoint, GeTransformation, GeVector};
use ee_sim::geom::collision::{CollisionModelId, CollisionStore};
use ee_sim::geom::physical_walk::{line_walk, GePhysicalMaterial, Models, TriangleKey};
use ee_sim::geom::viewport::GeViewport;
use ee_sim::world::unit::ModelVolumes;

use crate::gfx::pick::{self, EeGfxPickHit, EeGfxPickQuestion, EeGfxPickUnit};

/// `EEUnitPickerEntry`: its `GEPhysicalModel` (`location`, `model`, `collision_model`, `scale`, `frame`) and the
/// unit's id.
#[derive(Clone, Copy, Debug)]
pub struct EeGfxPickEntry {
    pub location: GeTransformation,
    /// the loaded model (referenced while the entry holds it; `PlacedPixelSize` reads its record)
    pub model: Option<ee_sim::geom::model_handle::ModelHandle>,
    /// a built model's bounding volumes instead of `model` (the farm's ground: its unit's physical model's)
    pub volumes: Option<ModelVolumes>,
    /// Generational handle in `World::collision`
    pub collision_model: CollisionModelId,
    pub scale: f32,
    pub frame: u32,
    pub unit_id: u32,
}

impl EeGfxPickEntry {
    /// A farm's ground and crops share a generated, single-frame model. Its ordinary model slot is empty.
    fn collision_frame(&self) -> (CollisionModelId, u32) {
        self.volumes.map_or((self.collision_model, self.frame), |v| (v.collision_model, 0))
    }
}

/// What `FindUnit` reads of an entry's unit.
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxPickFindUnit {
    /// `GetUnitPickPriority`'s facts
    pub facts: EeGfxPickUnit,
    /// `GetTileX()` (-10000: off the map)
    pub tile_x: i32,
}

/// What the box selection reads of an entry's unit (its own class; a part's carrier's id and class).
#[derive(Clone, Copy, Debug, Default)]
pub struct EeGfxPickBoxUnit {
    /// `GetComplexUnit() != NULL`
    pub complex: bool,
    /// the class's `IsPickable()`
    pub pickable: bool,
    /// `mHitPoints > 0`
    pub alive: bool,
    pub category: u32,
    pub unit_type: u32,
    /// `mPlayer`'s handle (compared only; None without a player)
    pub player: Option<u64>,
    /// the outermost carrier's (a complex unit's `mPreviousPart` walked; else the unit's own) id and whether its
    /// class is a land building
    pub outer_id: u32,
    pub outer_land_building: bool,
}

/// The picker's questions (the tests' log).
pub trait PickHost {
    type Candidate: Copy;
    type Picked;
    /// Resolve this frame's entry and copy its facts together. Deleted units are skipped.
    fn find_unit(
        &mut self,
        index: u32,
        id: u32,
        sim_world: &ee_sim::World,
    ) -> Option<(Self::Candidate, EeGfxPickFindUnit)>;
    fn ask(&mut self, unit: Self::Candidate, question: EeGfxPickQuestion) -> bool;
    fn group_nonempty(&mut self, sim_world: &ee_sim::World) -> bool;
    fn pixel_size(&mut self, entry: &EeGfxPickEntry) -> f32;
    fn carrier(&mut self, unit: Self::Candidate, sim_world: &ee_sim::World) -> Option<Self::Picked>;
    fn box_unit(&mut self, index: u32, id: u32, sim_world: &ee_sim::World) -> Option<EeGfxPickBoxUnit>;
    fn push(&mut self, id: u32);
}

/// What the walks read of the models: the line test (`GEPhysicalModel::Intersects(line, lod, distance, false)`: the
/// hit's distance, None for a miss) and the frustum test's model accessors.
pub trait PickModels: Sized {
    fn intersects(&self, entry: &EeGfxPickEntry, line: &Ge3DLine, lod: u32) -> Option<f32>;
    fn has_parent(&self, m: CollisionModelId) -> bool;
    fn internal_transform(&self, m: CollisionModelId, frame: u32) -> GeTransformation;
    fn center(&self, m: CollisionModelId) -> Ge3DPoint;
    fn radius(&self, m: CollisionModelId, frame: u32) -> f32;
    fn lod_count(&self, m: CollisionModelId) -> u32;
    fn material_count(&self, m: CollisionModelId) -> u32;
    fn material(&self, m: CollisionModelId, index: u32, lod: u32) -> GePhysicalMaterial;
    fn triangle(&self, m: CollisionModelId, key: TriangleKey) -> [Ge3DPoint; 3];
    fn sub_model_count(&self, m: CollisionModelId) -> u32;
    fn sub_model(&self, m: CollisionModelId, index: u32) -> CollisionModelId;
    fn entry_in_view(&self, entry: &EeGfxPickEntry, planes: &[Ge3DPlane; 4]) -> bool {
        entry_in_view(self, entry, planes)
    }
}

/// Direct access to sim-owned collision models via [`CollisionStore`].
impl PickModels for CollisionStore {
    fn intersects(&self, entry: &EeGfxPickEntry, line: &Ge3DLine, lod: u32) -> Option<f32> {
        debug_assert!(
            entry.model.is_none() || !entry.collision_model.is_null(),
            "pick entry for unit {} has a loaded model ({:?}) without a registered CollisionModelId",
            entry.unit_id,
            entry.model
        );
        let (model, frame) = entry.collision_frame();
        let mut distance = 0.0f32;
        line_walk(self, entry.scale, &entry.location, model, frame, line, lod, &mut distance, false).then_some(distance)
    }
    fn has_parent(&self, m: CollisionModelId) -> bool {
        Models::has_parent(self, m)
    }
    fn internal_transform(&self, m: CollisionModelId, frame: u32) -> GeTransformation {
        Models::internal_transform(self, m, frame)
    }
    fn center(&self, m: CollisionModelId) -> Ge3DPoint {
        Models::center(self, m)
    }
    fn radius(&self, m: CollisionModelId, frame: u32) -> f32 {
        Models::radius(self, m, frame)
    }
    fn lod_count(&self, m: CollisionModelId) -> u32 {
        Models::lod_count(self, m)
    }
    fn material_count(&self, m: CollisionModelId) -> u32 {
        Models::material_count(self, m)
    }
    fn material(&self, m: CollisionModelId, index: u32, lod: u32) -> GePhysicalMaterial {
        Models::material(self, m, index, lod)
    }
    fn triangle(&self, m: CollisionModelId, key: TriangleKey) -> [Ge3DPoint; 3] {
        Models::triangle(self, m, key)
    }
    fn sub_model_count(&self, m: CollisionModelId) -> u32 {
        Models::sub_model_count(self, m)
    }
    fn sub_model(&self, m: CollisionModelId, index: u32) -> CollisionModelId {
        Models::sub_model(self, m, index)
    }
    fn entry_in_view(&self, entry: &EeGfxPickEntry, planes: &[Ge3DPlane; 4]) -> bool {
        debug_assert!(
            entry.model.is_none() || !entry.collision_model.is_null(),
            "pick entry for unit {} has a loaded model ({:?}) without a registered CollisionModelId",
            entry.unit_id,
            entry.model
        );
        entry_in_view(self, entry, planes)
    }
}

/// `GetIsModelInView`: a vertex of the model at `lod` (the polygons' corners in order, the materials in order) on or
/// above every side plane, else one of its sub-models'; a sub-model's transformation is its parent's with its
/// internal transform.
fn model_in_view<M: PickModels>(
    a: &M,
    model: CollisionModelId,
    transformation: &GeTransformation,
    frame: u32,
    lod: u32,
    planes: &[Ge3DPlane; 4],
) -> bool {
    let t = if !a.has_parent(model) {
        *transformation
    } else {
        transformation.compose(&a.internal_transform(model, frame))
    };
    let count = a.material_count(model);
    let mut inside = false;
    let mut i: u32 = 0;
    while i < count && !inside {
        let m = a.material(model, i, lod);
        let end = m.polygon_length.wrapping_add(m.polygon_start);
        let mut j = m.polygon_start;
        while j < end && !inside {
            let corners = a.triangle(model, TriangleKey { frame, lod, polygon: j, vertex_start: m.vertex_start });
            for c in corners {
                inside = pick::point_in_view(planes, t.apply_point(c));
                if inside {
                    break;
                }
            }
            j = j.wrapping_add(1);
        }
        i += 1;
    }
    if !inside {
        let subs = a.sub_model_count(model);
        let mut k: u32 = 0;
        while k < subs && !inside {
            inside = model_in_view(a, a.sub_model(model, k), &t, frame, lod, planes);
            k += 1;
        }
    }
    inside
}

/// `GetIsEntryInView`: whether an entry's model lies inside the side planes 2..5 of a selection frustum: its bounding
/// sphere's centre above them all, or the sphere reaching every plane it is below and a vertex inside.
pub fn entry_in_view<M: PickModels>(a: &M, entry: &EeGfxPickEntry, planes: &[Ge3DPlane; 4]) -> bool {
    let (model, frame) = entry.collision_frame();
    let t = pick::entry_transform(&entry.location, &a.internal_transform(model, frame), entry.scale);
    let center = t.apply_point(a.center(model));
    let below = pick::sphere_below(center, planes);
    if !below.iter().any(|b| *b) {
        return true;
    }
    let radius = a.radius(model, frame) * entry.scale;
    if pick::sphere_outside(center, planes, &below, radius) != 0 {
        return false;
    }
    #[allow(clippy::unnecessary_cast)] // c_ulong is u64 on LP64
    let lod = pick::view_lod(a.lod_count(model) as u32) as u32;
    model_in_view(a, model, &t, frame, lod, planes)
}

/// The view's facts `FindUnit` reads (`mViewport`, `mOrthographic`, `mShowHiddenUnits`, `gFreeCamera`, the window).
#[derive(Clone, Copy, Debug)]
pub struct EeGfxPickView {
    pub viewport: GeViewport,
    pub orthographic: bool,
    pub show_hidden: bool,
    pub free_camera: bool,
    pub window_width: u32,
}

fn priority<H: PickHost>(h: &mut H, unit: H::Candidate, facts: &EeGfxPickUnit, prefer: bool) -> i32 {
    pick::priority(facts, prefer, |q| h.ask(unit, q))
}

/// `FindUnit`: the unit under `point` (its outermost carrier), if any. The entries walked from the last: a bounding
/// test (LOD 1) at the pick scale, then each hit retested exactly (LOD 2; a tree at its own scale) or measured on the
/// screen; the ranking and choice are `pick.rs`'s.
pub fn find_unit<H: PickHost, M: PickModels>(
    h: &mut H,
    a: &M,
    entries: &mut [EeGfxPickEntry],
    view: &EeGfxPickView,
    point: Ge2DPoint,
    prefer_resources: bool,
    sim_world: &ee_sim::World,
) -> Option<H::Picked> {
    let tolerances = pick::tolerances(&view.viewport, view.free_camera, view.window_width);
    if entries.is_empty() {
        return None;
    }
    let ray = pick::screen_ray(&view.viewport, view.orthographic, point);
    let line = Ge3DLine {
        start: ray.front,
        direction: GeVector { x: ray.rear.x - ray.front.x, y: ray.rear.y - ray.front.y, z: ray.rear.z - ray.front.z },
    };
    let mut hits: Vec<EeGfxPickHit> = Vec::new();
    let mut units: Vec<H::Candidate> = Vec::new();
    for i in (0..entries.len()).rev() {
        let Some((unit, facts)) = h.find_unit(i as u32, entries[i].unit_id, sim_world) else {
            continue;
        };
        let saved = entries[i].scale;
        let kind = priority(h, unit, &facts.facts, false);
        entries[i].scale = pick::pick_scale(kind == pick::PRIORITY_TREE, saved);
        let hit = if facts.tile_x != -10000 { a.intersects(&entries[i], &line, 1) } else { None };
        if let Some(distance) = hit {
            let priority = priority(h, unit, &facts.facts, prefer_resources);
            hits.push(EeGfxPickHit {
                distance,
                priority: priority as u32,
                kind,
                index: i as u32,
                exact: false,
                large: false,
            });
            units.push(unit);
        }
        entries[i].scale = saved;
    }
    for i in (0..hits.len()).rev() {
        let e = hits[i].index as usize;
        let saved = entries[e].scale;
        let tree = hits[i].kind == pick::PRIORITY_TREE;
        if tree {
            entries[e].scale = pick::pick_scale(true, saved);
        }
        if let Some(distance) = a.intersects(&entries[e], &line, 2) {
            hits[i].distance = distance;
            hits[i].exact = true;
        } else {
            let pixels = h.pixel_size(&entries[e]);
            hits[i].large = pick::is_large(pixels, tolerances.pixel, tree);
        }
        if tree {
            entries[e].scale = saved;
        }
    }
    let (first, second) = pick::rank(&hits, tolerances.tolerance, view.show_hidden);
    let best = pick::choose(&hits, first, second, || h.group_nonempty(sim_world))?;
    h.carrier(units[best], sim_world)
}

/// The unit categories and types the box selection leaves out or matches (`EEUnitClassIDs.h`).
const CATEGORY_PROJECTILE: u32 = 9;
const CATEGORY_BOMB: u32 = 0xb;
const CATEGORY_MISSILE: u32 = 0xc;
const CATEGORY_TORPEDO: u32 = 0x14;
const TYPE_CITIZEN: u32 = ee_data::known::unit::CITIZEN as u32;
const TYPE_FEMALE_CITIZEN: u32 = ee_data::known::unit::FEMALE_CITIZEN as u32;

/// Projectiles, bombs and missiles but the ICBM (and with `torpedoes` the torpedoes) are never selected.
fn is_shot(u: &EeGfxPickBoxUnit, torpedoes: bool) -> bool {
    u.category == CATEGORY_PROJECTILE
        || u.category == CATEGORY_BOMB
        || (u.category == CATEGORY_MISSILE && u.unit_type != pick::TYPE_CP_ICBM)
        || (torpedoes && u.category == CATEGORY_TORPEDO)
}

/// `PickUnitsOfType`: a player's (any player's for None) living pickable complex units of a type (any for None) inside
/// the frustum, their outermost carriers' ids; with no type the units, or failing those one land building; with a
/// type the units, then the land buildings.
#[allow(clippy::too_many_arguments)]
pub fn pick_units_of_type<H: PickHost, M: PickModels>(
    h: &mut H,
    a: &M,
    entries: &[EeGfxPickEntry],
    planes: Option<&[Ge3DPlane; 4]>,
    player: Option<u64>,
    unit_type: Option<u32>,
    sim_world: &ee_sim::World,
) {
    let mut units = Vec::new();
    let mut others = Vec::new();
    if let Some(planes) = planes {
        for i in (0..entries.len()).rev() {
            let Some(u) = h.box_unit(i as u32, entries[i].unit_id, sim_world) else {
                continue;
            };
            if !u.complex
                || !u.pickable
                || !u.alive
                || is_shot(&u, true)
                || player.is_some_and(|p| u.player != Some(p))
                || unit_type.is_some_and(|t| u.unit_type != t)
                || !a.entry_in_view(&entries[i], planes)
            {
                continue;
            }
            if !u.outer_land_building {
                units.push(u.outer_id);
            } else {
                others.push(u.outer_id);
            }
        }
    }
    if unit_type.is_none() {
        if !units.is_empty() {
            for id in units {
                h.push(id);
            }
        } else if let Some(first) = others.first() {
            h.push(*first);
        }
    } else {
        for id in units.into_iter().chain(others) {
            h.push(id);
        }
    }
}

/// `PickUnits`: either citizen type selects both (the male ones first).
#[allow(clippy::too_many_arguments)]
pub fn pick_units<H: PickHost, M: PickModels>(
    h: &mut H,
    a: &M,
    entries: &[EeGfxPickEntry],
    planes: Option<&[Ge3DPlane; 4]>,
    player: Option<u64>,
    unit_type: Option<u32>,
    sim_world: &ee_sim::World,
) {
    if unit_type == Some(TYPE_CITIZEN) || unit_type == Some(TYPE_FEMALE_CITIZEN) {
        pick_units_of_type(h, a, entries, planes, player, Some(TYPE_CITIZEN), sim_world);
        pick_units_of_type(h, a, entries, planes, player, Some(TYPE_FEMALE_CITIZEN), sim_world);
    } else {
        pick_units_of_type(h, a, entries, planes, player, unit_type, sim_world);
    }
}

/// `PickUnitsInRectangle` (the editor's lasso): every pickable unit (no shot) of a type (either citizen type for a
/// citizen type; any for None) inside the frustum, its outermost carrier's id.
pub fn pick_units_in_rectangle<H: PickHost, M: PickModels>(
    h: &mut H,
    a: &M,
    entries: &[EeGfxPickEntry],
    planes: Option<&[Ge3DPlane; 4]>,
    unit_type: Option<u32>,
    sim_world: &ee_sim::World,
) {
    let Some(planes) = planes else { return };
    for i in (0..entries.len()).rev() {
        let Some(u) = h.box_unit(i as u32, entries[i].unit_id, sim_world) else {
            continue;
        };
        if !u.pickable {
            continue;
        }
        if is_shot(&u, false)
            || unit_type.is_some_and(|t| {
                u.unit_type != t
                    && (t != TYPE_CITIZEN || u.unit_type != TYPE_FEMALE_CITIZEN)
                    && (t != TYPE_FEMALE_CITIZEN || u.unit_type != TYPE_CITIZEN)
            })
            || !a.entry_in_view(&entries[i], planes)
        {
            continue;
        }
        h.push(u.outer_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// one-triangle models: model n's triangle at x = n, its centre at its triangle's first corner
    struct Models {
        radius: f32,
        hit: Vec<(u32, bool)>,
    }

    impl PickModels for Models {
        fn intersects(&self, entry: &EeGfxPickEntry, _line: &Ge3DLine, lod: u32) -> Option<f32> {
            (self.hit.iter().any(|(l, yes)| *l == lod && *yes) && entry.collision_model.index != 99)
                .then_some(entry.location.m[0][3] + entry.scale)
        }
        fn has_parent(&self, m: CollisionModelId) -> bool {
            m.index >= 100
        }
        fn internal_transform(&self, _m: CollisionModelId, _frame: u32) -> GeTransformation {
            GeTransformation::IDENTITY
        }
        fn center(&self, _m: CollisionModelId) -> Ge3DPoint {
            Ge3DPoint::default()
        }
        fn radius(&self, _m: CollisionModelId, _frame: u32) -> f32 {
            self.radius
        }
        fn lod_count(&self, _m: CollisionModelId) -> u32 {
            4
        }
        fn material_count(&self, _m: CollisionModelId) -> u32 {
            1
        }
        fn material(&self, _m: CollisionModelId, _index: u32, _lod: u32) -> GePhysicalMaterial {
            GePhysicalMaterial { vertex_start: 0, polygon_start: 0, polygon_length: 1 }
        }
        fn triangle(&self, m: CollisionModelId, _key: TriangleKey) -> [Ge3DPoint; 3] {
            let x = (m.index % 100) as f32;
            [Ge3DPoint { x, y: 0.0, z: 0.0 }; 3]
        }
        fn sub_model_count(&self, m: CollisionModelId) -> u32 {
            (m.index == 5) as u32
        }
        fn sub_model(&self, _m: CollisionModelId, _index: u32) -> CollisionModelId {
            CollisionModelId { index: 100, generation: 1 }
        }
    }

    /// planes keeping x >= 1 (the others always pass)
    fn planes() -> [Ge3DPlane; 4] {
        let wall =
            Ge3DPlane { point: Ge3DPoint { x: 1.0, y: 0.0, z: 0.0 }, normal: GeVector { x: 1.0, y: 0.0, z: 0.0 } };
        let open =
            Ge3DPlane { point: Ge3DPoint { x: 0.0, y: -1e9, z: 0.0 }, normal: GeVector { x: 0.0, y: 1.0, z: 0.0 } };
        [wall, open, open, open]
    }

    fn entry(model: u32, x: f32) -> EeGfxPickEntry {
        let mut location = GeTransformation::IDENTITY;
        location.m[0][3] = x;
        EeGfxPickEntry {
            location,
            model: None,
            volumes: None,
            collision_model: CollisionModelId { index: model, generation: 1 },
            scale: 1.0,
            frame: 0,
            unit_id: model,
        }
    }

    #[test]
    fn a_new_farm_plot_is_pickable_across_its_ground_without_a_loaded_model() {
        use ee_sim::geom::farm::{EeGfxFarmField, FarmGeometry, Surface};
        let store = CollisionStore::new();
        let mut terrain = ee_sim::terrain::TerrainField::new(42);
        terrain.create_flat_mesh(32, 32);
        let mid = (terrain.tile_row_count() / 2) as f32;
        let field =
            EeGfxFarmField { left: mid, top: mid, right: mid + 1.0, bottom: mid + 1.0, row_length: 3, tile_size: 2.0 };
        let (ground, _) = Surface::ground(&field, &terrain, None);
        let mut farm = FarmGeometry::new(ground);
        let mut plot = entry(42, 0.5);
        plot.collision_model = CollisionModelId::NULL;
        plot.volumes = Some(farm.volumes(&store));
        plot.scale = field.tile_size;
        let ray = |x| Ge3DLine { start: Ge3DPoint::new(x, 0.25, 4.0), direction: GeVector::new(0.0, 0.0, -8.0) };
        for lod in [1, 2] {
            assert!(store.intersects(&plot, &ray(1.25), lod).is_some(), "field hit at LOD {lod}");
            assert!(store.intersects(&plot, &ray(2.25), lod).is_none());
        }
        // The plot's near edge crosses the selection plane even though the centre lies outside it.
        assert!(store.entry_in_view(&plot, &planes()));
        drop(farm);
        assert!(store.intersects(&plot, &ray(1.25), 2).is_none());
    }

    #[test]
    fn the_view_test_takes_the_sphere_then_the_vertices_then_the_sub_models() {
        let a = Models { radius: 0.5, hit: vec![] };
        let p = planes();
        // the centre at x 3: inside
        assert!(entry_in_view(&a, &entry(0, 3.0), &p));
        // the centre at x 0, the sphere short of the plane: outside
        assert!(!entry_in_view(&a, &entry(2, 0.0), &p));
        // the sphere reaching it: model 2's vertex at x 2 is inside; model 0's at 0 is not
        let a = Models { radius: 1.5, hit: vec![] };
        assert!(entry_in_view(&a, &entry(2, 0.0), &p));
        assert!(!entry_in_view(&a, &entry(0, 0.0), &p));
        // model 5 is inside on its own vertices; sub-model 100 (vertex at 0) would not be
        assert!(entry_in_view(&a, &entry(5, 0.0), &p));
    }

    #[derive(Default)]
    struct Host {
        units: Vec<Option<EeGfxPickBoxUnit>>,
        facts: Vec<EeGfxPickFindUnit>,
        pixels: f32,
        seen: Vec<(u32, u32)>,
        pushed: Vec<u32>,
        insert_into_store: Option<std::sync::Arc<CollisionStore>>,
        inserted_models: Vec<CollisionModelId>,
    }

    impl Host {
        fn visit(&mut self, index: u32, id: u32) {
            self.seen.push((index, id));
            if let Some(store) = &self.insert_into_store {
                let extra = store.insert(ee_sim::geom::collision::CollisionModel {
                    has_parent: false,
                    center: Ge3DPoint::default(),
                    lod_count: 1,
                    materials: vec![].into(),
                    lod_indices: vec![].into(),
                    vertex_arrays: vec![].into(),
                    frames: vec![].into(),
                    sub_models: vec![],
                });
                self.inserted_models.push(extra);
            }
        }
    }

    impl PickHost for Host {
        type Candidate = usize;
        type Picked = usize;
        fn find_unit(
            &mut self,
            index: u32,
            id: u32,
            _sim_world: &ee_sim::World,
        ) -> Option<(Self::Candidate, EeGfxPickFindUnit)> {
            self.visit(index, id);
            Some((index as usize + 1, *self.facts.get(index as usize)?))
        }
        fn ask(&mut self, _unit: Self::Candidate, question: EeGfxPickQuestion) -> bool {
            question == EeGfxPickQuestion::Ally
        }
        fn group_nonempty(&mut self, _sim_world: &ee_sim::World) -> bool {
            false
        }
        fn pixel_size(&mut self, _entry: &EeGfxPickEntry) -> f32 {
            self.pixels
        }
        fn carrier(&mut self, unit: Self::Candidate, _sim_world: &ee_sim::World) -> Option<Self::Picked> {
            Some(unit * 10)
        }
        fn box_unit(&mut self, index: u32, id: u32, _sim_world: &ee_sim::World) -> Option<EeGfxPickBoxUnit> {
            self.visit(index, id);
            *self.units.get(index as usize)?
        }
        fn push(&mut self, id: u32) {
            self.pushed.push(id);
        }
    }

    fn soldier(id: u32, building: bool) -> Option<EeGfxPickBoxUnit> {
        Some(EeGfxPickBoxUnit {
            complex: true,
            pickable: true,
            alive: true,
            category: 7,
            unit_type: 0x20,
            player: None,
            outer_id: id,
            outer_land_building: building,
        })
    }

    #[test]
    fn the_box_puts_units_before_buildings_and_one_building_alone() {
        let sim_world = &mut ee_sim::World::new();
        let a = Models { radius: 0.5, hit: vec![] };
        let p = planes();
        let entries = [entry(0, 3.0), entry(0, 4.0), entry(0, 0.0), entry(0, 5.0)];
        let mut h = Host {
            units: vec![soldier(1, true), soldier(2, false), soldier(3, false), soldier(4, true)],
            ..Default::default()
        };
        pick_units(&mut h, &a, &entries, Some(&p), None, None, sim_world);
        // walked from the last; entry 2 is out of view
        assert_eq!(h.pushed, [2]);
        h.pushed.clear();
        h.units[1].as_mut().unwrap().alive = false;
        pick_units(&mut h, &a, &entries, Some(&p), None, None, sim_world);
        assert_eq!(h.pushed, [4]);
        h.pushed.clear();
        // a citizen type: both passes (male, then female: none here), units then buildings
        pick_units(&mut h, &a, &entries, Some(&p), None, Some(0x20), sim_world);
        assert_eq!(h.pushed, [4, 1]);
        h.pushed.clear();
        // the lasso: no life test, either citizen type
        pick_units_in_rectangle(&mut h, &a, &entries, Some(&p), Some(0x1e0), sim_world);
        assert_eq!(h.pushed, [4, 2, 1]);
        h.pushed.clear();
        pick_units_in_rectangle(&mut h, &a, &entries, None, None, sim_world);
        assert!(h.pushed.is_empty());
    }

    fn view() -> EeGfxPickView {
        let viewport = GeViewport {
            half_width: 400.0,
            front_clipping_distance: 1.0,
            rear_clipping_distance: 4.0,
            ..Default::default()
        };
        EeGfxPickView { viewport, orthographic: true, show_hidden: false, free_camera: false, window_width: 800 }
    }

    #[test]
    fn find_takes_the_exact_hit_and_puts_the_scale_back() {
        let sim_world = &mut ee_sim::World::new();
        let unit = EeGfxPickFindUnit {
            facts: EeGfxPickUnit { complex: true, hit_points: 5, ..Default::default() },
            tile_x: 1,
        };
        let mut h =
            Host { facts: vec![unit, unit, EeGfxPickFindUnit { tile_x: -10000, ..unit }], ..Default::default() };
        let mut entries = [entry(1, 3.0), entry(99, 1.0), entry(1, 0.5)];
        let a = Models { radius: 1.0, hit: vec![(1, true), (2, true)] };
        let got = find_unit(&mut h, &a, &mut entries, &view(), Ge2DPoint::default(), false, sim_world);
        // entry 1 (model 99) never hits, entry 2 is off the map: entry 0's unit (1), its carrier 10
        assert_eq!(got, Some(10));
        assert_eq!(h.seen, [(2, 1), (1, 99), (0, 1)]);
        assert!(entries.iter().all(|e| e.scale == 1.0));
        // no exact hit, and the bounding hit large: nothing
        let a = Models { radius: 1.0, hit: vec![(1, true)] };
        h.pixels = 1000.0;
        assert!(find_unit(&mut h, &a, &mut entries, &view(), Ge2DPoint::default(), false, sim_world).is_none());
        h.pixels = 1.0;
        assert_eq!(find_unit(&mut h, &a, &mut entries, &view(), Ge2DPoint::default(), false, sim_world), Some(10));
        assert!(find_unit(&mut h, &a, &mut [], &view(), Ge2DPoint::default(), false, sim_world).is_none());
    }

    #[test]
    fn collision_store_pick_models_never_holds_lock_across_callbacks() {
        let sim_world = &mut ee_sim::World::new();
        use ee_base::math::types::GeBoundingBox;
        use ee_sim::geom::collision::{CollisionFrame, CollisionMaterial, CollisionModel};

        let store = std::sync::Arc::new(CollisionStore::new());
        let id = store.insert(CollisionModel {
            has_parent: false,
            center: Ge3DPoint::new(0.0, 0.0, 0.0),
            lod_count: 1,
            materials: vec![CollisionMaterial { vertex_start: 0, lod_ranges: vec![(0, 1)] }].into(),
            lod_indices: vec![vec![0, 1, 2]].into(),
            vertex_arrays: vec![vec![
                Ge3DPoint::new(-1.0, -1.0, 0.0),
                Ge3DPoint::new(1.0, -1.0, 0.0),
                Ge3DPoint::new(0.0, 1.0, 0.0),
            ]]
            .into(),
            frames: vec![CollisionFrame {
                internal_transform: GeTransformation::IDENTITY,
                radius: 2.0,
                bbox: GeBoundingBox::new(Ge3DPoint::new(-1.0, -1.0, -1.0), Ge3DPoint::new(1.0, 1.0, 1.0)),
                vertex_slot: Some(0),
            }]
            .into(),
            sub_models: vec![],
        });

        let mut loc = GeTransformation::IDENTITY;
        loc.m[0][3] = 3.0;
        let mut entries = [EeGfxPickEntry {
            location: loc,
            model: None,
            volumes: None,
            collision_model: id,
            scale: 1.0,
            frame: 0,
            unit_id: 42,
        }];
        let mut h = Host {
            units: vec![soldier(42, false)],
            facts: vec![EeGfxPickFindUnit {
                facts: EeGfxPickUnit { complex: true, hit_points: 10, ..Default::default() },
                tile_x: 1,
            }],
            pixels: 1.0,
            insert_into_store: Some(std::sync::Arc::clone(&store)),
            ..Default::default()
        };
        let _ = find_unit(&mut h, store.as_ref(), &mut entries, &view(), Ge2DPoint::default(), false, sim_world);
        pick_units(&mut h, store.as_ref(), &entries, Some(&planes()), None, None, sim_world);
        assert_eq!(h.pushed, [42]);
        assert_eq!(h.inserted_models.len(), 2);
    }
}
