//! The model catalog against what a graphic's first use loads: the same models, triangles, tag points and scan points,
//! row by row. All rows load into one cache, as in a session: each gets the frame lists it asks for, whatever loaded
//! before it.

use super::*;
use crate::gfx::tags::EeGfxTagList;
use crate::model_cache::NodeMesh;
use crate::openformats::find::{find_model, FsPathHost, GraphicDefinitions};
use ee_base::fs::path_obj::FsPath;
use ee_sim::geom::catalog::{ModelCatalog, ModelId};
use ee_sim::geom::collision::CollisionModel;
use ee_sim::geom::graphic::row_models;
use std::collections::BTreeMap;
use std::sync::Mutex;

struct Row {
    shared: Vec<u8>,
    parts: [Vec<u8>; PARTS],
    fields: EeDataGraphicObjectFields,
}

/// A loaded row, as the media load leaves it.
struct Live<'a> {
    cache: &'a ModelCache,
    model: Option<ModelHandle>,
    models: [Option<ModelHandle>; PARTS],
    tags: Box<EeGfxGraphicTags>,
    points: ScanPoints,
}

fn load<'a>(row: &Row, path: Option<&Mutex<FsPath>>, cache: &'a ModelCache) -> Live<'a> {
    let host = EeGfxGobjHost {
        textures: &Default::default(),
        sound_load: |_| {},
        sound_unload: |_| {},
        load_texture: |_, _, _| None,
        release_texture: |_, _| {},
    };
    let load = EeGfxGobjLoad {
        data_path: path,
        pixel_depth: 32,
        mip_levels_to_drop: 0,
        trilinear: false,
        host: &host,
        models: cache,
    };
    let (mut tags, mut points) = (None, ScanPoints::default());
    let (mut model, mut models) = (None, [None; PARTS]);
    GraphicMedia {
        fields: &row.fields,
        tags: &mut tags,
        default_point: &mut points.default_point,
        top_point: &mut points.top,
        bar: &mut points.bar,
        model_name: &row.shared,
        texture_name: b"",
        shadow_model_name: b"",
        shadow_texture_name: b"",
        model_names: std::array::from_fn(|i| &row.parts[i][..]),
        texture_names: [b""; PARTS],
        textures: &mut [None; PARTS],
        models: &mut models,
        model: &mut model,
        texture: &mut None,
        shadow_model: &mut None,
        shadow_texture: &mut None,
        sounds: [&[0; PARTS]; 2],
    }
    .load_media(&mut GraphicParts::default(), &load);
    Live { cache, model, models, tags: tags.unwrap(), points }
}

/// The loaded nodes and the catalog's, paired from the roots down.
type Pairs = BTreeMap<ModelHandle, ModelId>;

/// The drawn triangles are the ones a unit is hit by.
fn same_mesh(drawn: &NodeMesh, hit: Option<&CollisionModel>) {
    let Some(hit) = hit else { return assert_eq!(drawn.point(0, 0), None) };
    for (index, frame) in hit.frames.iter().enumerate() {
        let vertices = frame.vertex_slot.map_or(&[][..], |slot| &hit.vertex_arrays[slot]);
        for (i, point) in vertices.iter().enumerate() {
            assert_eq!(drawn.point(index, i), Some([point.x, point.y, point.z]));
        }
        assert_eq!(drawn.point(index, vertices.len()), None);
    }
    assert_eq!(drawn.lod_count(), hit.lod_count);
    for (lod, indices) in hit.lod_indices.iter().enumerate() {
        assert_eq!(drawn.lod_indices(lod as u32).unwrap_or_default(), indices);
    }
}

fn same_model(live: &Live<'_>, catalog: &ModelCatalog, handle: ModelHandle, id: ModelId, pairs: &mut Pairs) {
    if let Some(known) = pairs.insert(handle, id) {
        assert_eq!(known, id);
        return;
    }
    let model = catalog.model(id);
    assert_eq!(format!("{:?}", live.cache.info(handle).unwrap()), format!("{:?}", model.info));
    same_mesh(&live.cache.mesh(handle).unwrap(), model.collision.as_ref());
    let subs = live.cache.sub_models(handle);
    assert_eq!(subs.len(), model.subs.len());
    for (sub, &sub_id) in subs.into_iter().zip(&model.subs) {
        assert_eq!(sub.is_some(), sub_id.is_some());
        if let (Some(sub), Some(sub_id)) = (sub, sub_id) {
            assert_eq!(catalog.model(sub_id).parent, Some(id));
            same_model(live, catalog, sub, sub_id, pairs);
        }
    }
}

fn same_row(live: &Live<'_>, catalog: &ModelCatalog, index: usize) {
    let row = catalog.row(index).unwrap();
    let mut pairs = Pairs::new();
    let loaded = std::iter::once((live.model, row.shared)).chain(live.models.into_iter().zip(row.models));
    for (handle, id) in loaded {
        assert_eq!(handle.is_some(), id.is_some());
        if let (Some(handle), Some(id)) = (handle, id) {
            same_model(live, catalog, handle, id, &mut pairs);
        }
    }
    let same_list = |a: Option<&EeGfxTagList>, b: Option<&EeGfxTagList<ModelId>>| {
        let a = a.map(|list| list.points().iter().map(|p| (pairs[&p.model], p.index)).collect::<Vec<_>>());
        assert_eq!(a, b.map(|list| list.points().iter().map(|p| (p.model, p.index)).collect()));
        a.map_or(0, |list| list.len())
    };
    for part in 0..PARTS {
        same_list(live.tags.weapon(part), row.tags.weapon(part));
        if let (Some(handle), Some(id)) = (live.models[part], row.models[part]) {
            for kind in 0..64 {
                same_list(live.tags.find(handle, kind), row.tags.find(id, kind));
            }
        }
    }
    for time in 0..32 {
        assert_eq!(live.tags.pick(time), row.tags.pick(time));
    }
    assert_eq!(live.points, row.points);
}

#[test]
fn a_catalog_row_holds_what_the_first_use_of_its_graphic_loads() {
    use crate::openformats::find::tests::{multi_node_multi_lod_gltf, TestHost};
    let body = String::from_utf8(multi_node_multi_lod_gltf())
        .unwrap()
        .replace(r#""children":[2]"#, r#""children":[2,3,4]"#)
        .replace(
            r#"{"name":"child_part","mesh":1,"translation":[2.0,0.0,0.0]}"#,
            r#"{"name":"turret_main","mesh":1,"translation":[2,0,0],"children":[5]},
               {"name":"attack1","translation":[0,1,3]},{"name":"2dfire"},{"name":"weapon_mountA"}"#,
        );
    let walk = body.replace("weapon_mountA", "status bar");
    let host = TestHost::new(&[("body.gltf", body.as_bytes()), ("walk.gltf", walk.as_bytes())]);
    let mut shares = ee_data::tables::graphic_object_default();
    shares.mMediaIndex = 1;
    shares.mFrameCounts[2] = 5;
    shares.mSharesFrames[2] = true;
    shares.mLastFrames[2] = 4;
    shares.mLastFrames[5] = 1;
    let own = EeDataGraphicObjectFields { mSharesFrames: [false; PARTS], ..shares };
    let mut parts: [Vec<u8>; PARTS] = Default::default();
    parts[2] = b"walk".to_vec();
    parts[4] = b"gone".to_vec();
    parts[5] = b"walk".to_vec();
    let rows = [
        Row { shared: b"body".to_vec(), parts: parts.clone(), fields: shares },
        Row { shared: b"body".to_vec(), parts: parts.clone(), fields: own },
        Row { shared: b"walk".to_vec(), parts, fields: own },
    ];

    let mut definitions = GraphicDefinitions::with_catalog(host);
    for (index, row) in rows.iter().enumerate() {
        definitions.for_row(index, &row.shared, std::array::from_fn(|i| &row.parts[i][..]), &row.fields);
    }
    let catalog = definitions.finish_catalog();
    // body, and walk with and without the shared frames: a root and a turret each
    assert_eq!((catalog.model_count(), catalog.row_count()), (6, 3));
    let walk_of = |row: usize| catalog.row(row).unwrap().models[2];
    assert_ne!(walk_of(0), walk_of(1));
    assert_eq!(walk_of(1), walk_of(2));
    let mut mounts = 0;
    let files = TestHost::new(&[("body.gltf", body.as_bytes()), ("walk.gltf", walk.as_bytes())]);
    let cache = ModelCache::new();
    for row in &rows {
        let (main, named) = row_models(&row.shared, std::array::from_fn(|i| &row.parts[i][..]), &row.fields);
        for key in std::iter::once(main).chain(named.into_iter().flatten()) {
            if let Ok(model) = find_model(&files, &key.name, &key.frames) {
                cache.store(&key, &model).unwrap();
            }
        }
    }
    for (index, row) in rows.iter().enumerate() {
        same_row(&load(row, None, &cache), &catalog, index);
        mounts += catalog.row(index).unwrap().tags.weapon(0).map_or(0, |list| list.len());
    }
    assert_eq!(mounts, 2);
}

/// Opt in with EE_DATA_ROOT (absolute), started in that directory, with --nocapture: every row of the installed graphic
/// table. It also names the models that several rows use with different frame lists.
#[test]
fn the_catalog_of_the_installed_table_matches_every_rows_first_use() {
    let Some(root) = std::env::var_os("EE_DATA_ROOT") else { return };
    let rows = installed_rows(&std::path::PathBuf::from(root).join("Data/db"));
    let (mut volume, mut directory) = Default::default();
    ee_base::fs::spec::ee_fs_initialize(b"", &mut volume, &mut directory);
    ee_base::ustring::set_startup_path(false, volume);
    ee_base::ustring::set_startup_path(true, directory);
    let path = FsPath::startup_directory_path(b"Data\\").into_shared();
    let mut definitions = GraphicDefinitions::with_catalog(FsPathHost(Some(&path)));
    let start = std::time::Instant::now();
    for (index, row) in rows.iter().enumerate() {
        definitions.for_row(index, &row.shared, std::array::from_fn(|i| &row.parts[i][..]), &row.fields);
    }
    let catalog = definitions.finish_catalog();
    eprintln!("{} rows, {} models, {:?}", catalog.row_count(), catalog.model_count(), start.elapsed());
    /// The rows that use a model with each list of shared frames.
    type FrameLists = BTreeMap<Vec<(u32, i32)>, Vec<usize>>;
    let mut lists = BTreeMap::<Vec<u8>, FrameLists>::new();
    let mut compared = 0;
    let cache = ModelCache::new();
    for (index, row) in rows.iter().enumerate().filter(|(_, row)| row.fields.mMediaIndex != 0) {
        same_row(&load(row, Some(&path), &cache), &catalog, index);
        compared += 1;
        let (main, named) = row_models(&row.shared, std::array::from_fn(|i| &row.parts[i][..]), &row.fields);
        let keys: std::collections::BTreeSet<_> = std::iter::once(main).chain(named.into_iter().flatten()).collect();
        for key in keys.into_iter().filter(|key| !key.name.is_empty()) {
            lists.entry(key.name).or_default().entry(key.frames).or_default().push(index);
        }
    }
    assert!(compared > 800 && catalog.model_count() > 800);
    for (name, lists) in lists.iter().filter(|(_, lists)| lists.len() > 1) {
        let uses: Vec<_> = lists.iter().map(|(list, rows)| (list.len(), rows)).collect();
        eprintln!("{}: (shared frames, rows) {uses:?}", String::from_utf8_lossy(name));
    }
}

fn installed_rows(db: &std::path::Path) -> Vec<Row> {
    use ee_data::{content, spec::find_table, tables};
    let db = db.to_path_buf();
    let mut content = content::Content::new(Box::new(move |name| {
        let extension = content::text_extension(name.as_bytes())?;
        std::fs::read(db.join(format!("{name}{extension}"))).ok()
    }));
    let bytes = content.compile(find_table(b"dbgraphics").unwrap()).unwrap();
    let mut rest = &bytes[4..];
    let mut take = |n: usize| {
        let (head, tail) = rest.split_at(n);
        rest = tail;
        head
    };
    let count = u32::from_le_bytes(bytes[..4].try_into().unwrap());
    (0..count)
        .map(|_| {
            // the row's label, then its 32 names
            let names: [Vec<u8>; 33] = std::array::from_fn(|_| {
                let length = u32::from_le_bytes(take(4).try_into().unwrap());
                ee_base::ustring::until_nul(take(length as usize)).to_vec()
            });
            let mut fields = tables::graphic_object_default();
            tables::graphic_object_fields(
                &tables::DbGraphicObject::from_bytes(take(tables::DbGraphicObject::SIZE)),
                &mut fields,
            );
            Row { shared: names[1].clone(), parts: std::array::from_fn(|i| names[4 + 2 * i].clone()), fields }
        })
        .collect()
}
