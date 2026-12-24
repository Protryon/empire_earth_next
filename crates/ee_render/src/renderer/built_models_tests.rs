use ee_base::math::types::{Ge3DPoint, GeVector};

use super::*;
use crate::gfx::effects::{EeGfxColor, EeGfxTexCoord};
use crate::renderer::model_store::ModelStore;

fn point(x: f32, y: f32, z: f32) -> EeGfxMeshVertex {
    EeGfxMeshVertex { set: EE_GFX_MESH_POINT, point: Ge3DPoint { x, y, z }, ..EeGfxMeshVertex::default() }
}

fn counts(polygons: u32, vertices: u32) -> ModelCounts {
    ModelCounts { polygons, vertices }
}

fn triangle(a: u32, b: u32, c: u32) -> EeGfxMeshTriangle {
    EeGfxMeshTriangle { set: 1, v: [a, b, c] }
}

/// A quad of two triangles in the ground plane.
fn quad(b: &mut BuiltModels, colored: bool) -> BuiltModelId {
    let id = b.create(counts(2, 4), "quad", colored);
    let v = [point(-0.5, 0.5, 0.0), point(0.5, 0.5, 0.0), point(-0.5, -0.5, 0.0), point(0.5, -0.5, 0.25)];
    b.store_mesh(id, &v, &[triangle(0, 3, 1), triangle(0, 2, 3)]);
    b.material_ranges(id, 2, 4);
    id
}

#[test]
fn a_mesh_is_stored_as_the_ge_arrays_store_it() {
    let mut b = BuiltModels::default();
    let id = quad(&mut b, true);
    let colors = [EeGfxMeshVertex {
        set: EE_GFX_MESH_COLOR | EE_GFX_MESH_OPACITY | EE_GFX_MESH_COORD | EE_GFX_MESH_NORMAL,
        color: EeGfxColor { red: 1.0, green: 0.5, blue: 0.0 },
        opacity: 0.25,
        coord: EeGfxTexCoord { u: 0.75, v: 0.5 },
        normal: GeVector::new(0.0, 0.0, 1.0),
        ..EeGfxMeshVertex::default()
    }];
    // a value past the vertices is dropped
    let past = [EeGfxMeshVertex::default(); 6];
    b.store_mesh(id, &past, &[]);
    b.store_mesh(id, &colors, &[]);
    let data = b.models.get(id).unwrap().mesh_data();
    // GXRGBA of UMFloatToLong values: 255, 128 (127.5 to even), 0; alpha 64 (63.75)
    assert_eq!(data.vertices[0].color, 0x40ff_8000);
    assert_eq!(data.vertices[0].uv, [0.75, 0.5]);
    assert_eq!(data.vertices[0].normal, [0.0, 0.0, 1.0]);
    assert_eq!(data.vertices[3].position, [0.5, -0.5, 0.25]);
    assert_eq!(data.indices, vec![0, 3, 1, 0, 2, 3]);
    assert_eq!(data.lods, vec![0..6]);
    // without colours the vertices read white and opaque
    let plain = quad(&mut b, false);
    b.store_mesh(plain, &colors, &[]);
    assert_eq!(b.models.get(plain).unwrap().mesh_data().vertices[0].color, 0xffff_ffff);
}

#[test]
fn the_bounding_volumes_are_the_ge_models() {
    let mut b = BuiltModels::default();
    let id = quad(&mut b, true);
    assert_eq!(b.models.get(id).unwrap().radius, 0.0);
    b.compute_bounds(id);
    let points = b.view(id).unwrap().points;
    let frame = model_geom::frame_box(&points);
    let center = model_geom::center(&[frame]);
    assert_eq!(b.models.get(id).unwrap().center, center);
    assert_eq!(b.models.get(id).unwrap().radius.to_bits(), model_geom::radius(center, &points).to_bits());
    b.compute_normals(id);
    let indices = [0, 3, 1, 0, 2, 3];
    let normals = model_geom::vertex_normals(&points, &indices);
    assert_eq!(b.view(id).unwrap().normals, normals);
}

#[test]
fn a_model_goes_at_its_last_dereference() {
    let mut b = BuiltModels::default();
    let ground = quad(&mut b, false);
    b.reference(ground);
    b.reference(ground);
    b.dereference(ground);
    assert!(b.contains(ground));
    b.dereference(ground);
    assert!(!b.contains(ground));
    // a model never referenced goes at its first dereference
    let drop = quad(&mut b, true);
    b.dereference(drop);
    assert!(b.is_empty());
}

#[test]
fn a_draw_builds_its_store_entry_again_only_after_a_change() {
    let mut b = BuiltModels::default();
    let (mut meshes, mut store) = (MeshTable::default(), ModelStore::default());
    let ground = b.create(counts(1, 3), "farm ground model", true);
    b.store_mesh(ground, &[point(0.0, 0.0, 0.0), point(1.0, 0.0, 0.0), point(0.0, 1.0, 0.0)], &[triangle(0, 1, 2)]);
    b.material_ranges(ground, 1, 3);
    // as `Renderer::record_built_for`: the entry when current and live, else built again
    let mut builds = 0;
    let mut draw = |b: &mut BuiltModels, store: &mut ModelStore| {
        if let Some(model) = b.current_entry(ground).filter(|&m| store.is_dynamic(m)) {
            return (model, None);
        }
        builds += 1;
        let loaded = b.loaded(ground, &mut meshes).unwrap();
        let model = store.update_dynamic(b.entry(ground), loaded.clone());
        b.set_entry(ground, model);
        (model, Some(loaded))
    };
    let (model, loaded) = draw(&mut b, &mut store);
    let loaded = loaded.unwrap();
    assert_eq!(loaded.mesh_count(), 1);
    assert_eq!(loaded.root.materials[0].lod_ranges, vec![(0, 1)]);
    // nothing changed: the same entry, not built again
    assert_eq!(draw(&mut b, &mut store), (model, None));
    // a vertex moved: built again into the same entry
    b.set_vertex_point(ground, 1, &Ge3DPoint { x: 2.0, y: 0.0, z: 1.0 });
    let (again, rebuilt) = draw(&mut b, &mut store);
    assert_eq!(again, model);
    assert!(rebuilt.is_some());
    // the store dropped its dynamic entries (a map's end): a new one
    store.clear_dynamic();
    let (fresh, rebuilt) = draw(&mut b, &mut store);
    assert_ne!(fresh, model);
    assert!(rebuilt.is_some());
    drop(draw);
    assert_eq!(builds, 3);
}

/// A mesh stored again as it is keeps its entry; any other value of any part makes it anew.
#[test]
fn a_store_of_what_the_model_has_is_no_change() {
    let mut b = BuiltModels::default();
    let mut store = ModelStore::default();
    let mut meshes = MeshTable::default();
    let ring = b.create(counts(1, 3), "area ring", true);
    let first = EeGfxMeshVertex {
        set: EE_GFX_MESH_POINT | EE_GFX_MESH_NORMAL | EE_GFX_MESH_COORD | EE_GFX_MESH_COLOR | EE_GFX_MESH_OPACITY,
        point: Ge3DPoint { x: 1.0, y: 2.0, z: 3.0 },
        normal: GeVector::new(0.0, 0.0, 1.0),
        coord: EeGfxTexCoord { u: 0.25, v: 0.5 },
        color: EeGfxColor { red: 1.0, green: 0.5, blue: 0.0 },
        opacity: 0.25,
    };
    let mut same_after = |b: &mut BuiltModels, vertex: EeGfxMeshVertex, corners: EeGfxMeshTriangle| {
        let loaded = b.loaded(ring, &mut meshes).unwrap();
        let model = store.update_dynamic(b.entry(ring), loaded);
        b.set_entry(ring, model);
        b.store_mesh(ring, &[vertex], &[corners]);
        b.current_entry(ring) == Some(model)
    };
    assert!(!same_after(&mut b, first, triangle(0, 1, 2)));
    assert!(same_after(&mut b, first, triangle(0, 1, 2)));
    let point = |x, y, z| EeGfxMeshVertex { point: Ge3DPoint { x, y, z }, ..first };
    let others = [
        point(0.0, 2.0, 3.0),
        point(1.0, 0.0, 3.0),
        point(1.0, 2.0, 0.0),
        EeGfxMeshVertex { normal: GeVector::new(0.0, 1.0, 1.0), ..first },
        EeGfxMeshVertex { coord: EeGfxTexCoord { u: 0.5, v: 0.5 }, ..first },
        EeGfxMeshVertex { coord: EeGfxTexCoord { u: 0.25, v: 0.25 }, ..first },
        EeGfxMeshVertex { color: EeGfxColor { red: 1.0, green: 0.5, blue: 1.0 }, ..first },
        EeGfxMeshVertex { opacity: 1.0, ..first },
    ];
    for other in others {
        assert!(!same_after(&mut b, other, triangle(0, 1, 2)), "{other:?}");
        assert!(same_after(&mut b, other, triangle(0, 1, 2)), "{other:?}");
        assert!(!same_after(&mut b, first, triangle(0, 1, 2)), "back from {other:?}");
    }
    assert!(!same_after(&mut b, first, triangle(0, 2, 1)));
}

#[test]
fn scrolls_and_stale_ids() {
    let mut b = BuiltModels::default();
    let to = quad(&mut b, false);
    b.scroll(to, TexAxis::V, 0.5, true);
    assert_eq!(b.models.get(to).unwrap().kept[1], vec![0.0; 4]);
    assert_eq!(b.models.get(to).unwrap().vertices[2].uv, [0.0, 0.5]);
    b.restore(to, TexAxis::V);
    assert_eq!(b.models.get(to).unwrap().vertices[2].uv, [0.0, 0.0]);
    b.dereference(to);
    // a stale id finds nothing and changes nothing
    assert_eq!(b.vertex_count(to), 0);
    assert_eq!(b.with_draw(to, |_| ()), None);
    b.store_mesh(to, &[point(1.0, 1.0, 1.0)], &[]);
}

#[test]
fn an_id_kept_as_an_integer_decodes_checked() {
    let mut b = BuiltModels::default();
    let first = quad(&mut b, true);
    b.dereference(first);
    let second = quad(&mut b, true);
    assert_eq!(BuiltModelId::from_raw(0), None);
    assert_eq!(BuiltModelId::from_raw(second.to_raw()), Some(second));
    // the first's slot was made again: its id is stale, not the second's
    let stale = BuiltModelId::from_raw(first.to_raw()).unwrap();
    assert_ne!(stale, second);
    assert!(!b.contains(stale) && b.contains(second));
}

#[test]
fn queued_count_changes_apply_in_order_and_skip_models_that_went() {
    let mut b = BuiltModels::default();
    let (kept, released) = (quad(&mut b, true), quad(&mut b, true));
    b.reference(kept);
    b.reference(released);
    let counts = BuiltCounts::default();
    // An effect starts and ends on one model, and holds another whose owner lets go before the changes arrive.
    counts.reference(kept);
    counts.dereference(kept);
    counts.reference(released);
    let _ = counts.apply(&mut b);
    b.dereference(released);
    assert!(b.contains(kept) && b.contains(released));
    counts.dereference(released);
    let _ = counts.apply(&mut b);
    assert!(b.contains(kept) && !b.contains(released));
    // Nothing is applied twice, and a late change cannot reach the model made in the freed slot.
    counts.dereference(released);
    let replacement = quad(&mut b, true);
    let _ = counts.apply(&mut b);
    let _ = counts.apply(&mut b);
    assert!(b.contains(kept) && b.contains(replacement));
}
