//! The model cache's tests: the draws' lazy static registration against the eager one, the references, the walks, the
//! dump and the shared frames. (The stored meshes were pinned against the GE model's arrays by a differential on the
//! commit that added the cache, fixtures and retail models, until the GE model went.)

use super::*;
use crate::renderer::model_store::ModelDrawState;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_sim::geom::model_store::{CemFrame, CemMaterial, CemPolygons, ModelError};

/// A two-level model with two frames and a second level of detail, and its one sub-model with two frames.
fn tank() -> CemModel {
    let child_cem = CemModel {
        result: Ok(()),
        counts: Some(Counts { polygon: 1, vertex: 3, tag_point: 0, material: 1, frame: 2, sub_model: 0, lod: 1 }),
        name: b"turret_sub".to_vec(),
        center: Ge3DPoint::new(0.5, 0.25, 1.0),
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"sub_mat".to_vec(),
            texture_index: 0,
            lod_ranges: vec![(0, 1)],
            vertex_start: 0,
            vertex_count: 3,
            texture_filename: Vec::new(),
        }],
        tag_point_names: Vec::new(),
        frames: vec![
            CemFrame {
                radius: 1.5,
                target: 0,
                points: vec![
                    Ge3DPoint::new(0.0, 0.0, 0.0),
                    Ge3DPoint::new(1.0, 0.0, 0.0),
                    Ge3DPoint::new(0.0, 1.0, 0.5),
                ],
                normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
                uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
                tag_points: Vec::new(),
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 2.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 1.0, 0.5)],
            },
            CemFrame {
                radius: 2.0,
                target: 1,
                points: vec![
                    Ge3DPoint::new(0.0, 0.0, 0.25),
                    Ge3DPoint::new(1.5, 0.0, 0.25),
                    Ge3DPoint::new(0.0, 1.5, 0.75),
                ],
                normals: vec![GeVector::new(0.0, 1.0, 0.0); 3],
                uvs: vec![[0.1, 0.1], [0.9, 0.1], [0.1, 0.9]],
                tag_points: Vec::new(),
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 4.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(0.0, 0.0, 0.25), Ge3DPoint::new(1.5, 1.5, 0.75)],
            },
        ],
        sub_models: Vec::new(),
    };

    CemModel {
        result: Ok(()),
        counts: Some(Counts { polygon: 2, vertex: 4, tag_point: 0, material: 2, frame: 2, sub_model: 1, lod: 2 }),
        name: b"tank_root".to_vec(),
        center: Ge3DPoint::new(0.1, 0.2, 0.3),
        lods: vec![
            CemPolygons { created: None, indices: vec![0, 1, 2, 0, 2, 3] },
            CemPolygons { created: Some(1), indices: vec![0, 1, 3] },
        ],
        materials: vec![
            CemMaterial {
                name: b"hull_mat".to_vec(),
                texture_index: 0,
                lod_ranges: vec![(0, 1), (0, 1)],
                vertex_start: 0,
                vertex_count: 3,
                texture_filename: Vec::new(),
            },
            CemMaterial {
                name: b"trim_mat".to_vec(),
                texture_index: 0,
                lod_ranges: vec![(1, 1), (0, 0)],
                vertex_start: 1,
                vertex_count: 3,
                texture_filename: Vec::new(),
            },
        ],
        tag_point_names: Vec::new(),
        frames: vec![
            CemFrame {
                radius: 3.0,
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
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(-1.0, -1.0, 0.0), Ge3DPoint::new(1.0, 1.0, 0.0)],
            },
            CemFrame {
                radius: 3.5,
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
                transform: GeTransformation {
                    m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
                },
                bbox: [Ge3DPoint::new(-1.2, -1.2, 0.5), Ge3DPoint::new(1.2, 1.2, 0.5)],
            },
        ],
        sub_models: vec![child_cem],
    }
}

/// A root, its child and its grandchild, one frame and one triangle each.
pub(crate) fn hierarchy() -> CemModel {
    let node = |name: &[u8], subs: Vec<CemModel>| CemModel {
        counts: Some(Counts {
            polygon: 1,
            vertex: 3,
            tag_point: 0,
            material: 1,
            frame: 1,
            sub_model: subs.len(),
            lod: 1,
        }),
        name: name.to_vec(),
        center: Ge3DPoint::new(0.0, 0.0, 0.0),
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"m".to_vec(),
            texture_index: 0,
            lod_ranges: vec![(0, 1)],
            vertex_start: 0,
            vertex_count: 3,
            texture_filename: Vec::new(),
        }],
        frames: vec![CemFrame {
            radius: 1.0,
            target: 0,
            points: vec![Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 0.0, 0.0), Ge3DPoint::new(0.0, 1.0, 0.0)],
            normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
            uvs: vec![[0.0, 0.0]; 3],
            transform: GeTransformation {
                m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
            },
            bbox: [Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 1.0, 0.0)],
            ..CemFrame::default()
        }],
        sub_models: subs,
        ..CemModel::default()
    };
    node(b"root", vec![node(b"child", vec![node(b"grandchild", Vec::new())])])
}

/// A model whose frame 1 shares frame 0's vertices (and frame 2 a frame past the frames: none).
fn shared_frames() -> (CemModel, Vec<(u32, i32)>) {
    let frame = |target: usize, z: f32| CemFrame {
        radius: 1.0,
        target,
        points: vec![Ge3DPoint::new(0.0, 0.0, z), Ge3DPoint::new(1.0, 0.0, z), Ge3DPoint::new(0.0, 1.0, z)],
        normals: vec![GeVector::new(0.0, 0.0, 1.0); 3],
        uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
        transform: GeTransformation {
            m: [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]],
        },
        bbox: [Ge3DPoint::new(0.0, 0.0, 0.0), Ge3DPoint::new(1.0, 1.0, 0.0)],
        ..CemFrame::default()
    };
    let model = CemModel {
        counts: Some(Counts { polygon: 1, vertex: 3, tag_point: 0, material: 1, frame: 3, sub_model: 0, lod: 1 }),
        name: b"shared".to_vec(),
        center: Ge3DPoint::new(0.0, 0.0, 0.0),
        lods: vec![CemPolygons { created: None, indices: vec![0, 1, 2] }],
        materials: vec![CemMaterial {
            name: b"m".to_vec(),
            texture_index: 0,
            lod_ranges: vec![(0, 1)],
            vertex_start: 0,
            vertex_count: 3,
            texture_filename: Vec::new(),
        }],
        frames: vec![frame(0, 0.0), frame(2, 0.5)],
        ..CemModel::default()
    };
    (model, vec![(1, -1), (2, 5)])
}

/// A vertex edit of frame 0 (a scroll's and a stretch's values).
fn an_edit(points: Vec<[f32; 3]>, uvs: Vec<[f32; 2]>) -> VertexEdit {
    let mut d = ModelDrawState::default();
    let points = points.into_iter().map(|[x, y, z]| [x + 0.5, y, z * 2.0]).collect();
    let uvs = uvs.into_iter().map(|[u, v]| [u, v + 0.25]).collect();
    d.push_vertex_edit(&[], Some(points), uvs);
    d.vertex_edit(&[]).cloned().unwrap()
}

/// A root's static entry registered at a draw (from the cache's meshes) is the entry its eager registration at the
/// load makes: the same names, keys, volumes, transforms, materials and meshes, node for node.
#[test]
fn a_lazy_static_registration_equals_the_eager_one() {
    use crate::renderer::Renderer;
    let model = tank();
    let mut eager = Renderer::new();
    let eager_id = eager.register_cem_model(&model, &[]).expect("eager");
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let root = cache.store(&owner.shared.collision, &ModelKey::unshared(b"tank"), &model).expect("stored");
    let view = cache.draw_view(root, true).expect("live");
    assert!(view.loaded);
    let mut lazy = Renderer::new();
    let lazy_id = lazy.register_static_loaded(|meshes| view.loaded_model(meshes)).expect("lazy");

    fn same(e: &LoadedNode, l: &LoadedNode, em: &mut MeshTable, lm: &mut MeshTable) {
        assert_eq!((&l.name, &l.key, l.center), (&e.name, &e.key, e.center));
        assert_eq!((&l.frame_radii, &l.frame_boxes), (&e.frame_radii, &e.frame_boxes));
        assert_eq!((&l.internal_transforms, &l.lods), (&e.internal_transforms, &e.lods));
        assert_eq!((l.frame_count, l.vertex_count), (e.frame_count, e.vertex_count));
        assert_eq!(l.materials.len(), e.materials.len());
        for (l, e) in l.materials.iter().zip(&e.materials) {
            assert_eq!(
                (&l.name, &l.texture_filename, l.texture_index),
                (&e.name, &e.texture_filename, e.texture_index)
            );
            assert_eq!((l.diffuse, l.opacity), (e.diffuse, e.opacity));
            assert_eq!(
                (&l.lod_ranges, l.vertex_start, l.vertex_count),
                (&e.lod_ranges, e.vertex_start, e.vertex_count)
            );
        }
        assert_eq!(lm.take_data(l.mesh), em.take_data(e.mesh));
        assert_eq!(l.sub_models.len(), e.sub_models.len());
        for (l, e) in l.sub_models.iter().zip(&e.sub_models) {
            same(e, l, em, lm);
        }
    }
    let (e, l) = (eager.model_store().get(eager_id).unwrap().clone(), lazy.model_store().get(lazy_id).unwrap().clone());
    same(&e.root, &l.root, eager.models_parts().0, lazy.models_parts().0);
}

/// Each node holds its node of the record; the walks find the parent, the sub-models and a setter's root and path.
#[test]
fn the_nodes_hold_their_records_and_the_walks_find_root_and_path() {
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let root = cache.store(&owner.shared.collision, &ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
    let models = cache.model_reader();
    let info = cache.info(root).unwrap();
    assert!(Arc::ptr_eq(&models.info(root).unwrap(), &info));
    let child = cache.sub_model(root, 0).unwrap();
    let grandchild = cache.sub_model(child, 0).unwrap();
    assert!(Arc::ptr_eq(&cache.info(child).unwrap(), info.sub_model(0).unwrap()));
    assert!(Arc::ptr_eq(&cache.info(grandchild).unwrap(), info.sub_model(0).unwrap().sub_model(0).unwrap()));
    assert_eq!((cache.parent(grandchild), cache.parent(child), cache.parent(root)), (Some(child), Some(root), None));
    assert_eq!(cache.sub_models(root), [Some(child)]);
    assert_eq!(cache.with_root_draw(grandchild, |_, path| path.to_vec()), Some(vec![0, 0]));
    assert_eq!(cache.with_root_draw(root, |_, path| path.to_vec()), Some(Vec::new()));
    let mut turned = GeTransformation::IDENTITY;
    turned.m[0][3] = 4.0;
    cache.with_root_draw(grandchild, |d, path| d.set_pre(path, turned.m));
    cache.with_root_draw(root, |d, path| d.set_opacity(path, 0.5));
    let view = cache.draw_view(root, false).unwrap();
    assert_eq!(view.draw.node(&[0, 0]).and_then(|o| o.pre_transform), Some(turned.m));
    assert_eq!(view.draw.opacity, 0.5);
    assert!(view.nodes.is_empty());
    // every node has its collision geometry in the world's store
    for h in [root, child, grandchild] {
        assert!(!cache.collision_id(h).is_null());
    }
    assert_eq!(cache.remove(root), Ok(()));
}

#[test]
fn collision_tree_and_release_stay_in_the_supplied_registry() {
    let original = CollisionStore::new();
    let cache = ModelCache::new();
    let root = cache.store(&original.shared(), &ModelKey::unshared(b"tree"), &hierarchy()).unwrap();
    let child = cache.sub_model(root, 0).unwrap();
    let grandchild = cache.sub_model(child, 0).unwrap();
    let ids = [root, child, grandchild].map(|h| cache.collision_id(h));
    assert_eq!(original.len(), 3);
    for pair in ids.windows(2) {
        assert_eq!(original.with_model(pair[0], |model| model.sub_models[0]), Some(pair[1]));
    }
    cache.remove(root).unwrap();
    assert!(ids.into_iter().all(|id| !original.contains(id)));
}

#[test]
fn simulation_placements_share_renderer_references_and_collision_ids() {
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let models = cache.model_reader();
    let root = cache.store(&owner.shared.collision, &ModelKey::unshared(b"placed"), &hierarchy()).unwrap();
    let id = cache.collision_id(root);
    assert!(!id.is_null());
    assert!(owner.collision().contains(id));
    let mut slot = None;
    assert_eq!(models.set_placed_model(&mut slot, Some(root)), id);
    assert_eq!(cache.references(root), 2);
    assert_eq!(cache.remove_all(), Err(RemoveError::InUse));
    cache.reference(root);
    assert_eq!(models.set_placed_model(&mut slot, Some(root)), id);
    assert_eq!(cache.references(root), 3);
    cache.dereference(root);
    assert!(models.set_placed_model(&mut slot, None).is_null());
    assert!(slot.is_none());
    assert!(!cache.is_live(root));
    assert!(models.info(root).is_none());
    assert!(!owner.collision().contains(id));
}

#[test]
fn simulation_release_invalidates_geometry_before_draw_resources_are_reclaimed() {
    let cache = ModelCache::new();
    let world = ee_sim::World::with_models(cache.model_reader());
    let root = cache.store(world.collision(), &ModelKey::unshared(b"retired"), &hierarchy()).unwrap();
    let child = cache.sub_model(root, 0).unwrap();
    let collision = cache.collision_id(child);
    let root_mesh = Arc::downgrade(&cache.mesh(root).unwrap());
    let child_mesh = Arc::downgrade(&cache.mesh(child).unwrap());
    let models = world.shared.models.clone();
    std::thread::spawn(move || models.dereference(root)).join().unwrap();

    assert!(!world.collision().contains(collision));
    assert!(world.shared.models.info(root).is_none());
    assert!(cache.mesh(child).is_none());
    assert!(cache.render_entries(root).is_none());
    assert!(cache.with_root_draw(child, |_, _| ()).is_none());
    assert!(cache.draw_view(root, true).is_none());

    // Nothing released on the simulation thread entered the draw cache.
    assert!(root_mesh.upgrade().is_some());
    assert!(child_mesh.upgrade().is_some());
    cache.release_retired();
    assert!(root_mesh.upgrade().is_none());
    assert!(child_mesh.upgrade().is_none());
    assert!(cache.draws.lock().is_empty());
}

#[test]
fn cache_teardown_drains_simulation_releases_even_without_a_frame() {
    let cache = ModelCache::new();
    let world = ee_sim::World::with_models(cache.model_reader());
    let first = cache.store(world.collision(), &ModelKey::unshared(b"first"), &hierarchy()).unwrap();
    let second = cache.store(world.collision(), &ModelKey::unshared(b"second"), &hierarchy()).unwrap();
    world.shared.models.dereference(first);
    assert!(!cache.is_live(first));
    assert!(cache.is_live(second));
    assert_eq!(cache.remove_all(), Ok(()));
    assert!(!cache.is_live(second));
    assert!(cache.draws.lock().is_empty());
    assert!(cache.table.take_retired().is_empty());
}

/// The references: the cache holds one on a root; above two a dereference drops one; at two or one the root leaves
/// the cache and goes with its sub-models (their collision geometry too), and its handles find nothing after.
#[test]
fn the_last_outside_dereference_uncaches_and_releases_the_root() {
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let models = cache.model_reader();
    let root = cache.store(&owner.shared.collision, &ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
    let child = cache.sub_model(root, 0).unwrap();
    let collisions = [cache.collision_id(root), cache.collision_id(child)];
    cache.reference(root);
    cache.reference(root);
    assert_eq!(cache.references(root), 3);
    cache.dereference(root);
    assert_eq!(cache.references(root), 2);
    // held by a record: the cache keeps it
    assert_eq!(cache.remove_all(), Err(RemoveError::InUse));
    assert!(cache.is_live(root));
    cache.dereference(root);
    assert!(!cache.is_live(root) && !cache.is_live(child));
    assert!(cache.info(root).is_none());
    assert!(models.info(root).is_none());
    for id in collisions {
        assert!(!owner.collision().contains(id));
    }
    // a load of the name again makes a new model; the stale handle stays stale
    let again = cache.store(&owner.shared.collision, &ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
    assert_ne!(again, root);
    assert!(!cache.is_live(root));
    // a sub-model's dereference never uncaches anything
    let child = cache.sub_model(again, 0).unwrap();
    cache.reference(child);
    cache.dereference(child);
    assert!(cache.is_live(child) && cache.is_live(again));
    assert_eq!(cache.remove_all(), Ok(()));
    assert!(!cache.is_live(again));
}

/// A refused model is not kept; the dump lists the cached models with their reference counts, in name order.
#[test]
fn a_refused_model_is_not_kept_and_the_dump_lists_the_cache() {
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let refused = CemModel { result: Err(ModelError::Refused), ..hierarchy() };
    assert_eq!(
        cache.store(&owner.shared.collision, &ModelKey::unshared(b"refused"), &refused),
        Err(ModelError::Refused)
    );
    let b = cache.store(&owner.shared.collision, &ModelKey::unshared(b"b"), &hierarchy()).unwrap();
    let a = cache.store(&owner.shared.collision, &ModelKey::unshared(b"a"), &hierarchy()).unwrap();
    cache.reference(b);
    let text = String::from_utf8(cache.dump_text()).unwrap();
    assert!(text.starts_with("\n\n*********Model Manager"));
    let a_at = text.find("The a model file is loaded in memory with a reference count of 1.").unwrap();
    let b_at = text.find("The b model file is loaded in memory with a reference count of 2.").unwrap();
    assert!(a_at < b_at);
    cache.dereference(b);
    assert_eq!(cache.remove_all(), Ok(()));
    assert!(!cache.is_live(a) && !cache.is_live(b));
}

/// Graphics that name one model with different shared frames have a model each, in either order of their loads.
#[test]
fn a_model_is_cached_with_its_shared_frames() {
    let (model, shared) = shared_frames();
    let own = ModelKey::unshared(b"walk");
    let sharing = ModelKey { frames: shared.to_vec(), ..own.clone() };
    for order in [[&own, &sharing], [&sharing, &own]] {
        let cache = ModelCache::new();
        let world = ee_sim::World::new();
        let stored = order.map(|key| cache.store(world.collision(), key, &model).unwrap());
        assert_ne!(stored[0], stored[1]);
        for (key, root) in order.into_iter().zip(stored) {
            assert_eq!(cache.load(world.collision(), None, key), Ok(root));
            let geometry = |id| world.collision().with_model(id, |model| model.frames.clone());
            let slots = geometry(cache.collision_id(root)).unwrap();
            assert_eq!(slots[1].vertex_slot == slots[0].vertex_slot, !key.frames.is_empty());
        }
    }
}

/// A frame sharing frame 0's vertices shows frame 0's vertex edit; the others keep their own.
#[test]
fn a_vertex_edit_reaches_the_frames_sharing_frame_0() {
    let (model, shared) = shared_frames();
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let root = cache
        .store(&owner.shared.collision, &ModelKey { name: b"shared".to_vec(), frames: shared.to_vec() }, &model)
        .unwrap();
    let mesh = cache.mesh(root).unwrap();
    let (points, uvs) = mesh.frame0_vertices();
    let edit = an_edit(points, uvs);
    let data = mesh.data(Some(&edit));
    let frame = |f: usize| data.vertices[f * 3..f * 3 + 3].to_vec();
    assert_eq!(frame(0), frame(1), "frame 1 shares frame 0's array");
    assert_eq!(frame(0)[1].position, [1.5, 0.0, 0.0]);
    assert_eq!(frame(0)[2].uv, [0.0, 1.25]);
    // frame 2's source is past the frames: no array, default vertices
    assert_eq!(frame(2), vec![ModelVertex::default(); 3]);
    assert_eq!(cache.remove(root), Ok(()));
}

/// A released root's renderer entries leave the renderer at the next frame's start, not at its release.
#[test]
fn a_released_roots_renderer_entries_go_at_the_next_frame() {
    use crate::renderer::Renderer;
    let cache = ModelCache::new();
    let owner = ee_sim::World::new();
    let root = cache.store(&owner.shared.collision, &ModelKey::unshared(b"tank"), &tank()).expect("stored");
    assert_eq!(cache.render_entries(root).map(|e| e.static_id), Some(None), "no renderer entry at the load");
    let mut renderer = Renderer::new();
    let view = cache.draw_view(root, true).expect("live");
    let id = renderer.register_static_loaded(|meshes| view.loaded_model(meshes)).expect("registered at a draw");
    cache.set_render_entries(root, RenderEntries { static_id: Some(id), dynamic_id: None });
    assert_eq!(cache.remove(root), Ok(()));
    assert!(renderer.model_store().get(id).is_some(), "kept until the frame");
    cache.release_entries(&mut renderer);
    assert!(renderer.model_store().get(id).is_none());
    cache.release_entries(&mut renderer);
}
