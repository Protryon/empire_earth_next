//! The model cache's tests: the draws' lazy static registration against the eager one, the references, the walks, the
//! dump and the shared frames. (The stored meshes were pinned against the GE model's arrays by a differential on the
//! commit that added the cache, fixtures and retail models, until the GE model went.)

use super::*;
use crate::renderer::model_store::ModelDrawState;
use ee_base::math::types::{Ge3DPoint, GeTransformation, GeVector};
use ee_sim::geom::model_store::{CemFrame, CemMaterial, CemPolygons, ModelError};

/// A two-level model with two frames and a second level of detail, and its one sub-model with two frames.
pub(crate) fn tank() -> CemModel {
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
    let root = cache.store(&ModelKey::unshared(b"tank"), &model).expect("stored");
    let view = cache.draw_view(root).expect("live");
    assert_eq!(cache.render_entries(root).map(|(_, loaded)| loaded), Some(true));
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
    same(&e.root, &l.root, eager.meshes(), lazy.meshes());
}

/// Each node holds its node of the record; the walks find the parent, the sub-models and a setter's root and path.
#[test]
fn the_nodes_hold_their_records_and_the_walks_find_root_and_path() {
    let cache = ModelCache::new();
    let root = cache.store(&ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
    let info = cache.info(root).unwrap();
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
    let view = cache.draw_view(root).unwrap();
    assert_eq!(view.draw.node(&[0, 0]).and_then(|o| o.pre_transform), Some(turned.m));
    assert_eq!(view.draw.opacity, 0.5);
    let paths: Vec<_> = view.nodes.iter().map(|n| n.path.clone()).collect();
    assert_eq!(paths, [vec![], vec![0], vec![0, 0]]);
    assert_eq!(cache.with_root(root, |draw, _, _| *draw == view.draw), Some(true));
    assert_eq!(cache.remove(root), Ok(()));
}

/// The references: the cache holds one on a root; above two a dereference drops one; at two or one the root leaves
/// the cache and goes with its sub-models (their meshes too), and its handles find nothing after.
#[test]
fn the_last_outside_dereference_uncaches_and_releases_the_root() {
    let cache = ModelCache::new();
    let root = cache.store(&ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
    let child = cache.sub_model(root, 0).unwrap();
    let meshes = [root, child].map(|h| Arc::downgrade(&cache.mesh(h).unwrap()));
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
    assert!(cache.render_entries(root).is_none());
    assert!(cache.with_root_draw(child, |_, _| ()).is_none());
    assert!(cache.draw_view(root).is_none());
    assert!(cache.draws.lock().is_empty() && meshes.iter().all(|mesh| mesh.upgrade().is_none()));
    // a load of the name again makes a new model; the stale handle stays stale
    let again = cache.store(&ModelKey::unshared(b"root"), &hierarchy()).expect("stored");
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
    let refused = CemModel { result: Err(ModelError::Refused), ..hierarchy() };
    assert_eq!(cache.store(&ModelKey::unshared(b"refused"), &refused), Err(ModelError::Refused));
    let b = cache.store(&ModelKey::unshared(b"b"), &hierarchy()).unwrap();
    let a = cache.store(&ModelKey::unshared(b"a"), &hierarchy()).unwrap();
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
        let stored = order.map(|key| cache.store(key, &model).unwrap());
        assert_ne!(stored[0], stored[1]);
        for (key, root) in order.into_iter().zip(stored) {
            assert_eq!(cache.load(None, key), Ok(root));
            let mesh = cache.mesh(root).unwrap();
            assert_eq!(mesh.frames[1] == mesh.frames[0], !key.frames.is_empty());
        }
    }
}

/// How far a unit's drawn pose moves at each tick of an animation of 14 frames (20 to 33, as the horseman's attack).
/// The pose of frame N is at N, a tick is a quarter of a frame, and the walk ends before the last pair of frames.
/// `list`: the animation shares frames in the unit's row; `model`: in the row whose list the model was loaded with.
fn pose_steps(list: bool, model: bool) -> Vec<f32> {
    use ee_data::tables::GraphicFramePart;
    use ee_sim::units::animate::{animate, EeUnitsAnimateIn};
    let (mut cem, _) = shared_frames();
    let pose = |target: usize| CemFrame {
        target,
        points: vec![Ge3DPoint::new(target as f32, 0.0, 0.0); 3],
        ..cem.frames[0].clone()
    };
    cem.frames = (0..34).map(pose).collect();
    cem.counts.as_mut().unwrap().frame = 34;
    let part = GraphicFramePart { frame_count: 14, shares: model, start: 20, last: 33, model: None };
    let (maps, _) = ee_sim::geom::graphic::frame_maps(&[part]);
    let cache = ModelCache::new();
    let key = ModelKey { name: b"rider".to_vec(), frames: maps.last().unwrap().clone() };
    let mesh = cache.mesh(cache.store(&key, &cem).unwrap()).unwrap();
    let at = |frame: u32| mesh.arrays[mesh.frames[frame as usize].unwrap()][0].point[0];

    let mut unit = EeUnitsAnimateIn {
        loops: true,
        shares_frames: list,
        tick_ms: 25,
        frame: 20,
        start_frame: 20,
        last_frame: 33,
        frame_count: 14,
        frame_time: 100,
        ..Default::default()
    };
    let mut drawn = vec![at(20)];
    loop {
        let tick = animate(&unit);
        unit.time = tick.time;
        if tick.set_frame {
            unit.frame = tick.frame;
        }
        if unit.frame == 30 {
            return drawn.windows(2).map(|w| w[1] - w[0]).collect();
        }
        // as the model's vertex shader blends
        drawn.push(at(tick.next_frame) * tick.fraction + at(unit.frame) * (1.0 - tick.fraction));
    }
}

/// An animation that shares frames blends over every second pose, so it moves as evenly as one with all its poses.
/// It does not with a model that has the frames of another row's list, which a unit got when that row loaded first.
#[test]
fn an_animation_moves_evenly_only_with_its_own_rows_frames() {
    for shares in [false, true] {
        let steps = pose_steps(shares, shares);
        assert_eq!(steps.len(), 39);
        assert!(steps.iter().all(|step| (step - 0.25).abs() < 1e-4), "{shares}: {steps:?}");
    }
    // The unit blends over two frames, but the model has the pose between them: one pose ahead, then back.
    let jumps = pose_steps(true, false);
    assert!(jumps.iter().any(|&step| step > 1.0) && jumps.iter().any(|&step| step < -0.5), "{jumps:?}");
    // The unit blends over one frame, but every second frame has the pose before it: a stop, then twice the speed.
    let stops = pose_steps(false, true);
    assert!(stops.contains(&0.0) && stops.iter().any(|&step| step > 0.45), "{stops:?}");
}

/// A frame sharing frame 0's vertices shows frame 0's vertex edit; the others keep their own.
#[test]
fn a_vertex_edit_reaches_the_frames_sharing_frame_0() {
    let (model, shared) = shared_frames();
    let cache = ModelCache::new();
    let root = cache.store(&ModelKey { name: b"shared".to_vec(), frames: shared.to_vec() }, &model).unwrap();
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
    let root = cache.store(&ModelKey::unshared(b"tank"), &tank()).expect("stored");
    assert_eq!(cache.render_entries(root).map(|(e, _)| e.static_id), Some(None), "no renderer entry at the load");
    let mut renderer = Renderer::new();
    let view = cache.draw_view(root).expect("live");
    let id = renderer.register_static_loaded(|meshes| view.loaded_model(meshes)).expect("registered at a draw");
    cache.set_render_entries(root, RenderEntries { static_id: Some(id), dynamic_id: None });
    assert_eq!(cache.remove(root), Ok(()));
    assert!(renderer.model_store().get(id).is_some(), "kept until the frame");
    cache.release_entries(&mut renderer);
    assert!(renderer.model_store().get(id).is_none());
    cache.release_entries(&mut renderer);
}
