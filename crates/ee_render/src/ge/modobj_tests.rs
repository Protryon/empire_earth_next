//! `modobj.rs`'s tests: a loaded model's arrays, records and renderer entries over a host backed by real GE arrays
//! (`real_array_host`), its references and sub-models, the lazy static registration and the mesh key's cache.

use super::*;
use crate::ge::cppobj::{testing, CppCounted};
use crate::ge::model_store::{CemFrame, CemMaterial, CemPolygons, Counts};
use ee_base::math::types::GeVector;
use std::cell::RefCell;

const RASTERIZER: usize = 0x5000;
const MODEL_MANAGER: usize = 0x7000;

// What a model asked its manager to remove (`ManagerRemove`'s models), the test thread's.
thread_local! {
    static REMOVED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

/// A self-contained test host for `EeGeModel::store_loaded` backed by real `CppArray`s (`EeGeVertexArray`,
/// `EeGePolygonArray`) and real child `EeGeModel`s so tests can exercise `EeGeModel::mesh_key`,
/// `EeGeModel::mesh_data`, and `EeGeModel::destroy` on actual GE arrays.
unsafe fn real_array_host(
    _owner: *mut c_void,
    op: EeGeModOp,
    obj: *mut c_void,
    a: isize,
    b: isize,
    _c: isize,
) -> isize {
    use crate::ge::vertarr::{
        ee_ge_pa_destroy, ee_ge_pa_indices, ee_ge_pa_new, ee_ge_va_destroy, ee_ge_va_new, ee_ge_va_vertices,
    };
    let o = obj as usize;
    match op {
        EeGeModOp::RasterActive => RASTERIZER as isize,
        EeGeModOp::RasterVertexArray => {
            let v = ee_ge_va_new(a as u32, b as u32);
            let boxed = Box::new(cppobj::CppArray { data: ee_ge_va_vertices(&mut *v), rust: v as *mut c_void });
            Box::into_raw(boxed) as isize
        }
        EeGeModOp::RasterPolygonArray => {
            let p = ee_ge_pa_new(a as u32);
            let boxed =
                Box::new(cppobj::CppArray { data: ee_ge_pa_indices(&mut *p) as *mut c_void, rust: p as *mut c_void });
            Box::into_raw(boxed) as isize
        }
        EeGeModOp::VertexDelete => {
            let arr = Box::from_raw(o as *mut cppobj::CppArray);
            if !arr.rust.is_null() {
                ee_ge_va_destroy(arr.rust.cast());
            }
            0
        }
        EeGeModOp::PolygonDelete => {
            let arr = Box::from_raw(o as *mut cppobj::CppArray);
            if !arr.rust.is_null() {
                ee_ge_pa_destroy(arr.rust.cast());
            }
            0
        }
        EeGeModOp::ModelBaseDereference => {
            let c = &mut *(o as *mut CppCounted);
            c.count = c.count.saturating_sub(1);
            if c.count == 0 && !c.rust.is_null() {
                let m = c.rust.cast::<EeGeModel>();
                c.rust = std::ptr::null_mut();
                EeGeModel::destroy(m);
            }
            0
        }
        EeGeModOp::ModelNew => {
            let h = testing::new_counted(std::ptr::null_mut());
            let p = EeGeModel::create(real_array_host, h, o);
            (*(h as *mut CppCounted)).rust = p as *mut c_void;
            h as isize
        }
        EeGeModOp::ManagerRemove => {
            REMOVED.with(|r| r.borrow_mut().push(a as usize));
            let c = &mut *(a as usize as *mut CppCounted);
            c.count = c.count.saturating_sub(1);
            if c.count == 0 && !c.rust.is_null() {
                let m = c.rust.cast::<EeGeModel>();
                c.rust = std::ptr::null_mut();
                EeGeModel::destroy(m);
            }
            0
        }
        other => panic!("unexpected op in real_array_host: {other:?}"),
    }
}

/// Allocates a root `EeGeModel` backed by real GE vertex/polygon arrays and populates it via `store_loaded`.
pub(crate) unsafe fn load_real_ge_model(cem: &CemModel, shared: &[(u32, i32)]) -> (usize, *mut EeGeModel) {
    let h = testing::new_counted(std::ptr::null_mut());
    let p = EeGeModel::create(real_array_host, h, MODEL_MANAGER + 1);
    (*(h as *mut CppCounted)).rust = p as *mut c_void;
    assert_eq!((*p).store_loaded(cem, shared), 0);
    (h, p)
}

#[test]
fn lazy_static_from_ge_model_matches_eager_register_cem_model() {
    use crate::renderer::gltf_mesh::{LoadedModel, LoadedNode};
    use crate::renderer::Renderer;

    let child_cem = CemModel {
        result: 0,
        counts: Some(Counts { polygon: 1, vertex: 3, tag_point: 0, material: 1, frame: 2, sub_model: 0, lod: 1 }),
        name: b"turret_sub".to_vec(),
        center: vec![0.5, 0.25, 1.0],
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"sub_mat".to_vec(),
            values: vec![0, 0, 1, 0, 3],
            texture_filename: Vec::new(),
        }],
        tag_point_names: Vec::new(),
        frames: vec![
            CemFrame {
                radius: Some(1.5),
                target: 0,
                points: vec![
                    Ge3DPoint::new(0.0, 0.0, 0.0),
                    Ge3DPoint::new(1.0, 0.0, 0.0),
                    Ge3DPoint::new(0.0, 1.0, 0.5),
                ],
                normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                tag_points: Vec::new(),
                transform: vec![1.0, 0.0, 0.0, 2.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                bbox: vec![0.0, 0.0, 0.0, 1.0, 1.0, 0.5],
            },
            CemFrame {
                radius: Some(2.0),
                target: 1,
                points: vec![
                    Ge3DPoint::new(0.0, 0.0, 0.25),
                    Ge3DPoint::new(1.5, 0.0, 0.25),
                    Ge3DPoint::new(0.0, 1.5, 0.75),
                ],
                normals: vec![GeVector::new(0.0, 1.0, 0.0); 3],
                uvs: vec![[0.1, 0.1], [0.9, 0.1], [0.1, 0.9]],
                tag_points: Vec::new(),
                transform: vec![1.0, 0.0, 0.0, 4.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                bbox: vec![0.0, 0.0, 0.25, 1.5, 1.5, 0.75],
            },
        ],
        sub_models: Vec::new(),
    };

    let root_cem = CemModel {
        result: 0,
        counts: Some(Counts { polygon: 2, vertex: 4, tag_point: 0, material: 2, frame: 2, sub_model: 1, lod: 2 }),
        name: b"tank_root".to_vec(),
        center: vec![0.1, 0.2, 0.3],
        lods: vec![
            CemPolygons { created: None, indices: vec![0, 1, 2, 0, 2, 3] },
            CemPolygons { created: Some(1), indices: vec![0, 1, 3] },
        ],
        materials: vec![
            CemMaterial { name: b"hull_mat".to_vec(), values: vec![0, 0, 1, 0, 1, 0, 3], texture_filename: Vec::new() },
            CemMaterial { name: b"trim_mat".to_vec(), values: vec![0, 1, 1, 0, 0, 1, 3], texture_filename: Vec::new() },
        ],
        tag_point_names: Vec::new(),
        frames: vec![
            CemFrame {
                radius: Some(3.0),
                target: 0,
                points: vec![
                    Ge3DPoint::new(-1.0, -1.0, 0.0),
                    Ge3DPoint::new(1.0, -1.0, 0.0),
                    Ge3DPoint::new(1.0, 1.0, 0.0),
                    Ge3DPoint::new(-1.0, 1.0, 0.0),
                ],
                normals: vec![GeVector::new(0.0, 0.0, 1.0); 4],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                tag_points: Vec::new(),
                transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                bbox: vec![-1.0, -1.0, 0.0, 1.0, 1.0, 0.0],
            },
            CemFrame {
                radius: Some(3.5),
                target: 1,
                points: vec![
                    Ge3DPoint::new(-1.2, -1.2, 0.5),
                    Ge3DPoint::new(1.2, -1.2, 0.5),
                    Ge3DPoint::new(1.2, 1.2, 0.5),
                    Ge3DPoint::new(-1.2, 1.2, 0.5),
                ],
                normals: vec![GeVector::new(0.0, 0.0, 1.0); 4],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]],
                tag_points: Vec::new(),
                transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
                bbox: vec![-1.2, -1.2, 0.5, 1.2, 1.2, 0.5],
            },
        ],
        sub_models: vec![child_cem],
    };

    // 1. Eager registration directly from CemModel.
    let mut eager_ren = Renderer::new();
    let eager_id = eager_ren.register_cem_model(&root_cem, &[]).expect("eager register_cem_model");

    // 2. Lazy static registration built from `EeGeModel::mesh_key` / `build_loaded_node` (as in ro_models.rs).
    let mut lazy_ren = Renderer::new();
    // SAFETY: real_array_host backs all GE arrays and materials for the duration of this test.
    unsafe {
        let (root_handle, root_ptr) = load_real_ge_model(&root_cem, &[]);
        assert!((*root_ptr).is_static_loaded());

        // BFS matching ro_models.rs's lazy static hierarchy builder.
        let mut proc_nodes: Vec<(*mut c_void, Option<usize>)> = vec![(root_handle as *mut c_void, None)];
        let mut proc_keys = vec![(*root_ptr).mesh_key(&[], None)];
        let mut queue: Vec<(*mut c_void, usize, Vec<u32>)> = Vec::new();
        for (sub_i, sub_ptr) in (*root_ptr).sub_model_ptrs() {
            queue.push((sub_ptr, 0, vec![sub_i as u32]));
        }
        let mut qi = 0;
        while qi < queue.len() {
            let (sub_ptr, parent_idx, path) = (queue[qi].0, queue[qi].1, queue[qi].2.clone());
            let idx = proc_nodes.len();
            let m = &mut *cppobj::counted::<EeGeModel>(sub_ptr.addr());
            proc_keys.push(m.mesh_key(&path, None));
            proc_nodes.push((sub_ptr, Some(parent_idx)));
            for (sub_i, child_ptr) in m.sub_model_ptrs() {
                let mut sub_path = path.clone();
                sub_path.push(sub_i as u32);
                queue.push((child_ptr, idx, sub_path));
            }
            qi += 1;
        }

        let lazy_id = lazy_ren
            .register_static_loaded(|meshes| {
                let mut built: Vec<Option<LoadedNode>> = proc_nodes
                    .iter()
                    .zip(proc_keys.iter())
                    .map(|(&(raw_handle, _), key)| {
                        let m = &*cppobj::counted::<EeGeModel>(raw_handle.addr());
                        Some(m.build_loaded_node(key, None, meshes))
                    })
                    .collect();
                for idx in (1..built.len()).rev() {
                    if let Some(mut child) = built[idx].take() {
                        child.sub_models.reverse();
                        if let Some(p) = proc_nodes[idx].1 {
                            if let Some(parent_node) = built[p].as_mut() {
                                parent_node.sub_models.push(child);
                            }
                        }
                    }
                }
                let mut root = built.first_mut()?.take()?;
                root.sub_models.reverse();
                Some(LoadedModel { root })
            })
            .expect("lazy register_static_loaded");

        assert!(eager_ren.model_store().is_static(eager_id));
        assert!(lazy_ren.model_store().is_static(lazy_id));

        fn assert_nodes_match(
            eager: &LoadedNode,
            lazy: &LoadedNode,
            eager_meshes: &mut crate::renderer::models::MeshTable,
            lazy_meshes: &mut crate::renderer::models::MeshTable,
        ) {
            assert_eq!(lazy.name, eager.name, "node name");
            assert_eq!(lazy.key, eager.key, "MeshKey (including content_hash)");
            assert_eq!(lazy.center, eager.center, "center");
            assert_eq!(lazy.frame_radii, eager.frame_radii, "frame_radii");
            assert_eq!(lazy.frame_boxes, eager.frame_boxes, "frame_boxes");
            assert_eq!(lazy.internal_transforms, eager.internal_transforms, "internal_transforms");
            assert_eq!(lazy.lods, eager.lods, "lods");
            assert_eq!(lazy.frame_count, eager.frame_count, "frame_count");
            assert_eq!(lazy.vertex_count, eager.vertex_count, "vertex_count");
            assert_eq!(lazy.materials.len(), eager.materials.len(), "material count");
            for (lm, em) in lazy.materials.iter().zip(eager.materials.iter()) {
                assert_eq!(lm.name, em.name, "material name");
                assert_eq!(lm.texture_filename, em.texture_filename, "material texture_filename");
                assert_eq!(lm.texture_index, em.texture_index, "material texture_index");
                assert_eq!(lm.diffuse, em.diffuse, "material diffuse");
                assert_eq!(lm.opacity, em.opacity, "material opacity");
                assert_eq!(lm.lod_ranges, em.lod_ranges, "material lod_ranges");
                assert_eq!(lm.vertex_start, em.vertex_start, "material vertex_start");
                assert_eq!(lm.vertex_count, em.vertex_count, "material vertex_count");
            }
            let edata = eager_meshes.take_data(eager.mesh).expect("eager mesh data");
            let ldata = lazy_meshes.take_data(lazy.mesh).expect("lazy mesh data");
            assert_eq!(ldata, edata, "MeshData (vertices, indices, lods)");
            assert_eq!(lazy.sub_models.len(), eager.sub_models.len(), "sub_model count");
            for (ls, es) in lazy.sub_models.iter().zip(eager.sub_models.iter()) {
                assert_nodes_match(es, ls, eager_meshes, lazy_meshes);
            }
        }

        let eager_loaded = eager_ren.model_store().get(eager_id).unwrap().clone();
        let lazy_loaded = lazy_ren.model_store().get(lazy_id).unwrap().clone();
        assert_nodes_match(
            &eager_loaded.root,
            &lazy_loaded.root,
            eager_ren.models_parts().0,
            lazy_ren.models_parts().0,
        );

        EeGeModel::destroy(root_ptr);
    }
}

thread_local! {
    static TEST_RENDERER: RefCell<Option<(crate::renderer::Renderer, bool)>> = const { RefCell::new(None) };
}

pub(super) fn with_initialized_test_renderer<R>(f: impl FnOnce(&mut crate::renderer::Renderer) -> R) -> Option<R> {
    TEST_RENDERER.with(|cell| cell.borrow_mut().as_mut().map(|(r, _)| f(r)))
}

pub(super) fn with_active_test_renderer<R>(f: impl FnOnce(&mut crate::renderer::Renderer) -> R) -> Option<R> {
    TEST_RENDERER.with(|cell| cell.borrow_mut().as_mut().filter(|(_, active)| *active).map(|(r, _)| f(r)))
}

#[test]
fn store_loaded_and_destroy_unregister_static_and_dynamic_models() {
    use crate::renderer::gltf_mesh::{LoadedMaterial, LoadedModel, LoadedNode, ModelBounds};
    use crate::renderer::models::MeshKey;
    use crate::renderer::shadows::static_shadow_mesh;
    use crate::renderer::Renderer;

    struct ResetTestRenderer;
    impl Drop for ResetTestRenderer {
        fn drop(&mut self) {
            TEST_RENDERER.with(|cell| *cell.borrow_mut() = None);
        }
    }
    let _reset = ResetTestRenderer;
    TEST_RENDERER.with(|cell| *cell.borrow_mut() = Some((Renderer::new(), true)));

    let with_test_ren = |f: &dyn Fn(&mut Renderer)| {
        TEST_RENDERER.with(|cell| f(&mut cell.borrow_mut().as_mut().unwrap().0));
    };

    let cem = CemModel {
        result: 0,
        counts: Some(Counts { polygon: 1, vertex: 3, tag_point: 0, material: 1, frame: 1, sub_model: 0, lod: 1 }),
        name: b"teardown_test".to_vec(),
        center: vec![0.0, 0.0, 0.0],
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"mat0".to_vec(),
            values: vec![0, 0, 1, 0, 3],
            texture_filename: Vec::new(),
        }],
        tag_point_names: Vec::new(),
        frames: vec![CemFrame {
            radius: Some(1.0),
            target: 0,
            points: vec![Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 0.0, 0.0), Ge3DPoint::new(0.0, 1.0, 0.0)],
            normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
            uvs: vec![[0.0, 0.0]; 3],
            tag_points: Vec::new(),
            transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            bbox: vec![0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        }],
        sub_models: Vec::new(),
    };

    let make_dyn_id = |tag: u64| {
        let key = MeshKey {
            name: b"teardown_dyn".to_vec(),
            vertices: 4,
            frames: 1,
            polygons: 2,
            content_hash: tag,
            ..MeshKey::default()
        };
        TEST_RENDERER.with(|cell| {
            let mut slot = cell.borrow_mut();
            let (r, _) = slot.as_mut().unwrap();
            r.sync_dynamic_model(None, std::slice::from_ref(&key), |meshes| {
                let mesh = meshes.id(key.clone(), static_shadow_mesh);
                let lods = meshes.get(mesh).unwrap().lods.clone();
                Some(LoadedModel {
                    root: LoadedNode {
                        mesh,
                        key: key.clone(),
                        name: b"teardown_dyn".to_vec(),
                        center: [0.0; 3],
                        frame_radii: vec![1.0],
                        frame_boxes: vec![ModelBounds::UNIT],
                        internal_transforms: vec![crate::renderer::gltf_mesh::IDENTITY_TRANSFORM],
                        lods,
                        materials: vec![LoadedMaterial { lod_ranges: vec![(0, 2)], ..Default::default() }],
                        frame_count: 1,
                        vertex_count: 4,
                        sub_models: vec![],
                    },
                })
            })
            .expect("dynamic model registered")
        })
    };

    // SAFETY: real_array_host backs all GE arrays and materials for the duration of this test.
    unsafe {
        // 1. Initial `store_loaded` with active renderer registers a static ModelId immediately.
        let (_h, p) = load_real_ge_model(&cem, &[]);
        let initial_static = (*p).render_model_id().expect("store_loaded registers static ModelId when active");
        let old_dyn = make_dyn_id(0x1111);
        (*p).set_dynamic_render_model_id(Some(old_dyn));
        with_test_ren(&|r| {
            assert!(r.model_store().is_static(initial_static));
            assert!(r.model_store().is_dynamic(old_dyn));
        });

        // 2. Reloading via `store_loaded` unregisters BOTH the old static slot and the stale dynamic slot,
        //    clears `dynamic_render_model_id`, and registers a fresh static slot.
        assert_eq!((*p).store_loaded(&cem, &[]), 0);
        let reloaded_static = (*p).render_model_id().expect("reloaded static ModelId");
        assert_ne!(reloaded_static, initial_static);
        assert_eq!((*p).dynamic_render_model_id(), None, "store_loaded clears stale dynamic handle");
        with_test_ren(&|r| {
            assert!(r.model_store().get(initial_static).is_none(), "store_loaded unregistered old static slot");
            assert!(r.model_store().get(old_dyn).is_none(), "store_loaded unregistered stale dynamic slot");
            assert!(r.model_store().is_static(reloaded_static), "new static slot is registered");
        });

        // 3. Simulate DirectDraw teardown (initialized renderer, active = false): `EeGeModel::destroy` must still
        //    unregister both its static and dynamic ModelIds via `with_initialized_renderer`.
        let destroy_dyn = make_dyn_id(0x2222);
        (*p).set_dynamic_render_model_id(Some(destroy_dyn));
        TEST_RENDERER.with(|cell| cell.borrow_mut().as_mut().unwrap().1 = false);

        EeGeModel::destroy(p);
        with_test_ren(&|r| {
            assert!(r.model_store().get(reloaded_static).is_none(), "destroy unregistered static slot");
            assert!(r.model_store().get(destroy_dyn).is_none(), "destroy unregistered dynamic slot");
        });
    }
}

#[test]
fn mesh_key_caches_steady_calls_and_invalidates_on_vertex_uv_and_index_writes() {
    use crate::ge::model_store::{CemFrame, CemMaterial, CemModel, CemPolygons, Counts};
    use crate::geval::vertarr::{ee_ge_pa_set_index, ee_ge_va_set, EeGePolygonArray, EeGeVaField, EeGeVertexArray};

    let cem = CemModel {
        result: 0,
        counts: Some(Counts { polygon: 1, vertex: 3, tag_point: 0, material: 1, frame: 1, sub_model: 0, lod: 1 }),
        name: b"cached_mesh".to_vec(),
        center: vec![0.0, 0.0, 0.0],
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"m0".to_vec(),
            values: vec![0, 0, 1, 0, 3],
            texture_filename: Vec::new(),
        }],
        tag_point_names: Vec::new(),
        frames: vec![CemFrame {
            radius: Some(1.0),
            target: 0,
            points: vec![Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 0.0, 0.0), Ge3DPoint::new(0.0, 1.0, 0.0)],
            normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            tag_points: Vec::new(),
            transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            bbox: vec![0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
        }],
        sub_models: Vec::new(),
    };

    // SAFETY: real_array_host backs all GE arrays and materials for the duration of this test.
    unsafe {
        let (_h, p) = load_real_ge_model(&cem, &[]);
        let m = &mut *p;
        assert_eq!(m.mesh_key_computes(), 0);

        // First call hashes; subsequent steady calls reuse the cached MeshKey without re-hashing.
        let key0 = m.mesh_key(&[], None);
        assert_eq!(m.mesh_key_computes(), 1);
        for _ in 0..10 {
            assert_eq!(m.mesh_key(&[], None), key0);
        }
        assert_eq!(m.mesh_key_computes(), 1, "steady frames must reuse cached MeshKey");

        // A draw-state vertex edit (the scrolls, the beam's stretch) hashes as the same values written into the array
        // would (the original wrote them there): the same key and the same mesh, the array untouched.
        let edit = {
            let mut d = crate::renderer::model_store::ModelDrawState::default();
            let (mut points, mut uvs) = m.frame0_vertices();
            points[1] = [2.5, 0.0, 0.0];
            uvs[2] = [0.25, 0.75];
            d.push_vertex_edit(&[], Some(points), uvs);
            d.vertex_edit(&[]).cloned().unwrap()
        };
        let key_edit = m.mesh_key(&[], Some(&edit));
        assert_eq!(m.mesh_key_computes(), 2);
        assert_ne!(key_edit, key0, "a vertex edit must change MeshKey");
        assert_eq!(m.mesh_key(&[], Some(&edit)), key_edit);
        assert_eq!(m.mesh_key_computes(), 2);
        let edited_mesh = m.mesh_data(Some(&edit));
        assert_eq!(m.mesh_key(&[], None), key0, "the loaded arrays stay as loaded");
        assert_eq!(m.mesh_key_computes(), 3);

        // Mutating a vertex position and a UV coordinate in the array (as the original's scrolls did) bumps the va0
        // revision and recomputes: the edit's key and mesh exactly.
        let va0_handle = m.vertex_array_handle(0);
        let va0 =
            &mut *(*core::ptr::with_exposed_provenance::<cppobj::CppArray>(va0_handle)).rust.cast::<EeGeVertexArray>();
        ee_ge_va_set(va0, EeGeVaField::Point, 1, &[2.5, 0.0, 0.0]);
        ee_ge_va_set(va0, EeGeVaField::Uv, 2, &[0.25, 0.75]);
        let key_uv = m.mesh_key(&[], None);
        assert_eq!(m.mesh_key_computes(), 4);
        assert_eq!(key_uv, key_edit, "an edit hashes as the array written");
        assert_eq!(m.mesh_data(None), edited_mesh, "an edit builds the mesh of the array written");

        // Mutating a polygon index invalidates and recomputes.
        let pa0_handle = m.polygon_array_handle(0);
        let pa0 =
            &mut *(*core::ptr::with_exposed_provenance::<cppobj::CppArray>(pa0_handle)).rust.cast::<EeGePolygonArray>();
        ee_ge_pa_set_index(pa0, 0, 2, 1);
        let key_idx = m.mesh_key(&[], None);
        assert_eq!(m.mesh_key_computes(), 5);
        assert_ne!(key_idx, key_uv, "polygon index mutation must change MeshKey");

        // Explicit invalidation forces recomputation on the next call.
        m.invalidate_mesh_key();
        assert_eq!(m.mesh_key(&[], None), key_idx);
        assert_eq!(m.mesh_key_computes(), 6);

        EeGeModel::destroy(p);
    }
}

/// A root with one sub-model which has one of its own, loaded (the hierarchy the draws walk).
fn hierarchy() -> CemModel {
    let node = |name: &[u8], subs: Vec<CemModel>| CemModel {
        counts: Some(Counts {
            polygon: 1,
            vertex: 3,
            tag_point: 0,
            material: 1,
            frame: 1,
            sub_model: subs.len() as u32,
            lod: 1,
        }),
        name: name.to_vec(),
        center: vec![0.0, 0.0, 0.0],
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial { name: b"m".to_vec(), values: vec![0, 0, 1, 0, 3], texture_filename: Vec::new() }],
        frames: vec![CemFrame {
            radius: Some(1.0),
            target: 0,
            points: vec![Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 0.0, 0.0), Ge3DPoint::new(0.0, 1.0, 0.0)],
            normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
            uvs: vec![[0.0, 0.0]; 3],
            transform: vec![1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0],
            bbox: vec![0.0, 0.0, 0.0, 1.0, 1.0, 0.0],
            ..CemFrame::default()
        }],
        sub_models: subs,
        ..CemModel::default()
    };
    node(b"root", vec![node(b"child", vec![node(b"grandchild", Vec::new())])])
}

/// Each node of a loaded model holds its node of the record (the readers' facts), the sub-models their parent's
/// sub-model nodes, and only the root is marked statically loaded.
#[test]
fn every_node_holds_its_records_node() {
    // SAFETY: real_array_host backs the model's arrays
    unsafe {
        let (_, root) = load_real_ge_model(&hierarchy(), &[]);
        let info = Arc::clone((*root).info());
        assert_eq!(info.name, b"root");
        assert!((*root).is_static_loaded());
        let child = cppobj::counted::<EeGeModel>((*root).sub_model_handles()[0]);
        let grandchild = cppobj::counted::<EeGeModel>((*child).sub_model_handles()[0]);
        assert!(Arc::ptr_eq((*child).info(), info.sub_model(0).unwrap()));
        assert!(Arc::ptr_eq((*grandchild).info(), info.sub_model(0).unwrap().sub_model(0).unwrap()));
        assert!(Arc::ptr_eq(&(*grandchild).info().parent().unwrap(), (*child).info()));
        assert!(!(*child).is_static_loaded());
        assert_eq!(info_of((*root).sub_model_handles()[0]).name, b"child");
        EeGeModel::destroy(root);
    }
}

/// R4.5b step 1: a setter on a sub-model writes its root's draw state at the sub-model's path (the index in each
/// parent's sub-model array).
#[test]
fn with_root_draw_finds_the_root_and_the_sub_model_path() {
    // SAFETY: real_array_host backs the model's arrays
    unsafe {
        let (_, root) = load_real_ge_model(&hierarchy(), &[]);
        let child = cppobj::counted::<EeGeModel>((*root).sub_model_handles()[0]);
        let grandchild = cppobj::counted::<EeGeModel>((*child).sub_model_handles()[0]);
        assert_eq!(EeGeModel::with_root_draw(grandchild, |_, path| path.to_vec()), [0, 0]);
        assert_eq!(EeGeModel::with_root_draw(child, |_, path| path.to_vec()), [0]);
        assert!(EeGeModel::with_root_draw(root, |_, path| path.is_empty()));
        let mut turned = GeTransformation::IDENTITY;
        turned.m[0][3] = 4.0;
        EeGeModel::with_root_draw(grandchild, |d, path| d.set_pre(path, turned.m));
        EeGeModel::with_root_draw(root, |d, path| d.set_opacity(path, 0.5));
        let d = (*root).draw_state();
        assert_eq!(d.node(&[0, 0]).and_then(|o| o.pre_transform), Some(turned.m));
        assert_eq!(d.opacity, 0.5);
        assert_eq!((*grandchild).draw_state(), &crate::renderer::model_store::ModelDrawState::default());
        EeGeModel::destroy(root);
    }
}

/// SetSubModel: the old sub-model's parent is cleared and its reference dropped; the new one is referenced and
/// parented.
#[test]
fn set_sub_model_moves_the_parent() {
    // SAFETY: real_array_host backs the models' arrays
    unsafe {
        let (h, root) = load_real_ge_model(&hierarchy(), &[]);
        let first = (*root).sub_model_handles()[0];
        let (second, sp) = load_real_ge_model(&hierarchy(), &[]);
        assert_eq!((*cppobj::counted::<EeGeModel>(first)).parent_handle(), h);
        cppobj::reference(first);
        (*root).set_sub_model(second, 0);
        assert_eq!((*cppobj::counted::<EeGeModel>(first)).parent_handle(), 0);
        assert_eq!((*sp).parent_handle(), h);
        assert_eq!((cppobj::reference_count(first), cppobj::reference_count(second)), (1, 2));
        EeGeModel::destroy(root);
        EeGeModel::destroy(cppobj::counted::<EeGeModel>(first));
    }
}

/// Dereference: above two references one is dropped; at two or one the model asks its manager to remove it.
#[test]
fn dereference_asks_the_manager_at_the_last_outside_reference() {
    REMOVED.with(|r| r.borrow_mut().clear());
    // SAFETY: real_array_host backs the model; the manager's removal is recorded
    unsafe {
        let (h, p) = load_real_ge_model(&hierarchy(), &[]);
        cppobj::reference(h);
        cppobj::reference(h);
        EeGeModel::dereference(p);
        assert_eq!(cppobj::reference_count(h), 2);
        assert!(REMOVED.with(|r| r.borrow().is_empty()));
        EeGeModel::dereference(p);
        assert_eq!(REMOVED.with(|r| r.borrow().clone()), [h]);
    }
}

#[test]
fn the_arrays_calls_go_to_their_rust_arrays() {
    use crate::ge::vertarr::{ee_ge_pa_destroy, ee_ge_va_destroy};
    use crate::ge::vertarr::{ee_ge_pa_index, ee_ge_pa_indices, ee_ge_pa_new, ee_ge_va_new, ee_ge_va_vertices};
    // SAFETY: the arrays live until the end; the C++ objects are their layout (data, Rust array)
    unsafe {
        let v = ee_ge_va_new(0, 3);
        let va = cppobj::CppArray { data: ee_ge_va_vertices(&mut *v), rust: v as *mut c_void };
        let obj = &va as *const cppobj::CppArray as usize;
        let point = Ge3DPoint::new(1.0, 2.0, 3.0);
        assert_eq!(
            EeGeModel::array_op(EeGeModOp::VertexSetPoint, obj, 2, &point as *const Ge3DPoint as isize, 0),
            Some(0)
        );
        let mut points = [Ge3DPoint::default(); 3];
        EeGeModel::array_op(EeGeModOp::VertexGather, obj, 3, points.as_mut_ptr() as isize, 0);
        assert_eq!(points[2], point);
        assert_eq!(EeGeModel::array_op(EeGeModOp::VertexSizeOf, obj, 0, 0, 0), Some(3 * 0x20 + 8));
        assert_eq!(EeGeModel::array_op(EeGeModOp::ModelNew, obj, 0, 0, 0), None);
        let p = ee_ge_pa_new(2);
        let pa = cppobj::CppArray { data: ee_ge_pa_indices(&mut *p) as *mut c_void, rust: p as *mut c_void };
        let obj = &pa as *const cppobj::CppArray as usize;
        EeGeModel::array_op(EeGeModOp::PolygonSetIndex, obj, 1, 7, 2);
        assert_eq!(ee_ge_pa_index(&*p, 1, 1), 7);
        let mut indices = [0u32; 6];
        EeGeModel::array_op(EeGeModOp::PolygonGather, obj, 2, indices.as_mut_ptr() as isize, 0);
        assert_eq!(indices, [0, 0, 0, 0, 7, 0]);
        assert_eq!(EeGeModel::array_op(EeGeModOp::PolygonSizeOf, obj, 0, 0, 0), Some(2 * 3 * 2 + 12));
        let none = cppobj::CppArray { data: ptr::null_mut(), rust: ptr::null_mut() };
        assert_eq!(
            EeGeModel::array_op(EeGeModOp::VertexSizeOf, &none as *const cppobj::CppArray as usize, 0, 0, 0),
            None
        );
        ee_ge_va_destroy(v);
        ee_ge_pa_destroy(p);
    }
}

/// The manager's checks over a loaded model: sound triangles verify, and the size estimate counts the sub-models.
#[test]
fn verify_and_size_of_read_the_arrays_and_the_record() {
    // SAFETY: real_array_host backs the model's arrays
    unsafe {
        let (_, root) = load_real_ge_model(&hierarchy(), &[]);
        assert!((*root).verify());
        let child = cppobj::counted::<EeGeModel>((*root).sub_model_handles()[0]);
        assert!((*root).size_of() > (*child).size_of());
        EeGeModel::destroy(root);
    }
}
