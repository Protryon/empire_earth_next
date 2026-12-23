//! Every model the graphic table names, with what the simulation reads of it. Built once when the table loads and never
//! changed after, so a read takes no lock and cannot depend on what the renderer has loaded.
//!
//! A [`ModelId`] is a position in the catalog: the models in the order of their names and frame lists, each node before
//! its children. The order the files were found or decoded in does not matter.
use super::collision::{CollisionModel, ModelSource};
use super::graphic::{orbital_speed, part_kind, row_models, wheel_radius, ModelFrame, ModelKey, PartKind, Tag};
use super::model_info::ModelInfo;
use super::model_tree::ModelTree;
use super::tags::{EeGfxGraphicTags, ScanPoints, TagModels};
use crate::units::uc_create::TagChain;
use crate::world::unit_fields::{EeUnitsOrbital, EeUnitsWheel};
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use ee_data::tables::{EeDataGraphicObjectFields, EE_DATA_GRAPHIC_STATES as PARTS};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A model node (a root or a sub-model) of one [`ModelCatalog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(u32);

impl ModelId {
    /// The id as an integer for an operation that passes it as one (never 0: 0 is no model).
    pub fn to_raw(self) -> u64 {
        u64::from(self.0) + 1
    }
    /// The id [`ModelId::to_raw`] gave (None for 0, no model).
    pub fn from_raw(raw: u64) -> Option<Self> {
        Some(Self(u32::try_from(raw.checked_sub(1)?).ok()?))
    }
}

#[derive(Debug)]
pub struct CatalogModel {
    pub info: Arc<ModelInfo>,
    pub parent: Option<ModelId>,
    /// The sub-model slots (None where the file has no sub-model for one).
    pub subs: Vec<Option<ModelId>>,
    /// None for a sub-model the reader refused.
    pub collision: Option<CollisionModel>,
}

/// One graphic row's models and what the scan of their tag points found.
#[derive(Debug, Default)]
pub struct CatalogRow {
    pub shared: Option<ModelId>,
    /// Each animation's model: its own, or the shared one without a name.
    pub models: [Option<ModelId>; PARTS],
    pub tags: EeGfxGraphicTags<ModelId>,
    pub points: ScanPoints,
    /// The shared model's moving parts, depth first.
    pub turrets: Vec<ModelId>,
    pub orbitals: Vec<EeUnitsOrbital>,
    pub wheels: Vec<EeUnitsWheel>,
}

impl CatalogRow {
    fn find_parts(&mut self, catalog: &ModelCatalog, model: ModelId) {
        let node = catalog.model(model);
        match part_kind(&node.info.name) {
            PartKind::Turret => self.turrets.push(model),
            PartKind::Orbital => {
                let speed = orbital_speed(&node.info.name);
                self.orbitals.push(EeUnitsOrbital { model: Some(model), speed, angle: 0.0 });
            }
            PartKind::Other => {
                if let Some(radius) = wheel_radius(&node.info) {
                    self.wheels.push(EeUnitsWheel { model: Some(model), radius, angle: 0.0 });
                }
            }
        }
        for &sub in node.subs.iter().flatten() {
            self.find_parts(catalog, sub);
        }
    }
}

#[derive(Debug, Default)]
pub struct ModelCatalog {
    models: Vec<CatalogModel>,
    /// By position in the graphic table.
    rows: Vec<Option<CatalogRow>>,
}

impl ModelCatalog {
    /// The node of an id this catalog gave.
    pub fn model(&self, id: ModelId) -> &CatalogModel {
        &self.models[id.0 as usize]
    }
    /// The same for an id that may be older than this catalog: after the shutdown emptied the table it finds nothing.
    pub fn get(&self, id: ModelId) -> Option<&CatalogModel> {
        self.models.get(id.0 as usize)
    }
    /// What a row of the graphic table has of the models (None: the row names no media).
    pub fn row(&self, index: usize) -> Option<&CatalogRow> {
        self.rows.get(index)?.as_ref()
    }
    pub fn model_count(&self) -> usize {
        self.models.len()
    }
    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    pub fn info(&self, id: ModelId) -> Option<&Arc<ModelInfo>> {
        self.get(id).map(|model| &model.info)
    }

    /// The root of a node's tree (itself for a root).
    pub fn root_of(&self, id: ModelId) -> ModelId {
        std::iter::successors(Some(id), |&id| self.get(id)?.parent).last().unwrap_or(id)
    }

    /// An animation frame of `model` (an empty one without a model).
    pub fn frame(&self, model: Option<ModelId>, frame: u32) -> ModelFrame {
        let info = model.and_then(|id| self.info(id));
        ModelFrame {
            bounds: info.and_then(|i| i.bounding_box(frame as usize)).unwrap_or_default(),
            internal: info.and_then(|i| i.internal(frame as usize)).unwrap_or(GeTransformation::IDENTITY),
            count: info.map_or(0, |i| i.frame_count()),
        }
    }

    pub fn tag_chain(&self, (model, index): Tag, frame: u32) -> TagChain {
        let info = self.info(model).cloned().unwrap_or_else(ModelInfo::constructed);
        let point = info.tag_point(index as usize, frame as usize).unwrap_or_default();
        let transforms = info
            .chain_at(frame as usize)
            .into_iter()
            .map(|step| std::array::from_fn(|i| step.m[i / 4][i % 4]))
            .collect();
        TagChain { point: [point.x, point.y, point.z], transforms }
    }

    /// One node for each hit model, with its parent before it.
    #[cfg(any(test, feature = "test-world"))]
    pub fn of_nodes(nodes: Vec<(Option<ModelId>, CollisionModel)>) -> Self {
        let mut catalog = Self::default();
        for (parent, collision) in nodes {
            let id = ModelId(catalog.models.len() as u32);
            if let Some(parent) = parent {
                catalog.models[parent.0 as usize].subs.push(Some(id));
            }
            let info = ModelInfo::constructed();
            catalog.models.push(CatalogModel { info, parent, subs: vec![], collision: Some(collision) });
        }
        catalog
    }

    fn add(&mut self, tree: ModelTree, parent: Option<ModelId>) -> ModelId {
        let id = ModelId(u32::try_from(self.models.len()).expect("fewer than 2^32 models"));
        let (info, collision, children) = tree.into_parts();
        let mut subs = vec![None; info.sub_models.len()];
        self.models.push(CatalogModel { info, parent, subs: Vec::new(), collision });
        for (slot, child) in subs.iter_mut().zip(children) {
            *slot = Some(self.add(child, Some(id)));
        }
        self.models[id.0 as usize].subs = subs;
        id
    }
}

struct RowNames {
    shared: ModelKey,
    parts: [Option<ModelKey>; PARTS],
    /// `mLastFrames[5]`: the top point's frame.
    top_frame: u32,
}

/// The decoded models and the rows that use them, in any order.
#[derive(Default)]
pub struct CatalogBuilder {
    models: BTreeMap<ModelKey, ModelTree>,
    rows: BTreeMap<usize, RowNames>,
    row_count: usize,
}

impl CatalogBuilder {
    pub fn add_model(&mut self, key: ModelKey, tree: ModelTree) {
        self.models.insert(key, tree);
    }

    pub fn add_row(&mut self, index: usize, shared: &[u8], parts: [&[u8]; PARTS], fields: &EeDataGraphicObjectFields) {
        self.row_count = self.row_count.max(index + 1);
        if fields.mMediaIndex == 0 {
            return;
        }
        let (shared, parts) = row_models(shared, parts, fields);
        self.rows.insert(index, RowNames { shared, parts, top_frame: fields.mLastFrames[5] });
    }

    pub fn finish(self) -> ModelCatalog {
        let mut catalog = ModelCatalog::default();
        let mut roots = BTreeMap::new();
        for (key, tree) in self.models {
            let id = catalog.add(tree, None);
            roots.insert(key, id);
        }
        catalog.rows.resize_with(self.row_count, || None);
        for (index, names) in self.rows {
            let shared = roots.get(&names.shared).copied();
            let models = names.parts.map(|key| key.map_or(shared, |key| roots.get(&key).copied()));
            let mut row = CatalogRow { shared, models, ..Default::default() };
            for (part, model) in models.into_iter().enumerate() {
                let Some(model) = model else { continue };
                let identity = &GeTransformation::IDENTITY;
                row.tags.collect(&catalog, part, model, identity, models[0], names.top_frame, &mut row.points);
            }
            if let Some(shared) = shared {
                row.find_parts(&catalog, shared);
            }
            catalog.rows[index] = Some(row);
        }
        catalog
    }
}

/// The triangles of the walks. A model that is not there, or that the reader refused, has none.
impl ModelSource for ModelCatalog {
    type Id = Option<ModelId>;

    fn with_model<R>(&self, id: Self::Id, f: impl FnOnce(&CollisionModel) -> R) -> Option<R> {
        self.get(id?)?.collision.as_ref().map(f)
    }
    fn child_count(&self, id: Self::Id) -> u32 {
        id.and_then(|id| self.get(id)).filter(|node| node.collision.is_some()).map_or(0, |node| node.subs.len() as u32)
    }
    fn child(&self, id: Self::Id, index: u32) -> Self::Id {
        self.get(id?).filter(|node| node.collision.is_some())?.subs.get(index as usize).copied().flatten()
    }
}

impl TagModels<ModelId> for ModelCatalog {
    fn tag_count(&self, model: ModelId) -> usize {
        self.model(model).info.tag_count()
    }
    fn tag_name(&self, model: ModelId, i: usize) -> Vec<u8> {
        self.model(model).info.tag_point_names.get(i).cloned().unwrap_or_default()
    }
    fn tag_point(&self, model: ModelId, i: usize, frame: usize) -> Ge3DPoint {
        self.model(model).info.tag_point(i, frame).unwrap_or_default()
    }
    fn internal(&self, model: ModelId, frame: usize) -> GeTransformation {
        self.model(model).info.internal(frame).unwrap_or(GeTransformation::IDENTITY)
    }
    fn chain(&self, model: ModelId, frame: usize) -> Vec<GeTransformation> {
        self.model(model).info.chain_at(frame)
    }
    fn root(&self, model: ModelId) -> ModelId {
        self.root_of(model)
    }
    fn sub_models(&self, model: ModelId) -> Vec<ModelId> {
        self.model(model).subs.iter().copied().flatten().collect()
    }
    fn frame_count(&self, model: ModelId) -> u32 {
        self.model(model).info.frame_count()
    }
    fn bounding_box(&self, model: ModelId) -> GeBoundingBox {
        self.model(model).info.bounding_box(0).unwrap_or_default()
    }
    fn material_names(&self, model: ModelId) -> Vec<Vec<u8>> {
        self.model(model).info.materials.iter().map(|m| m.name.clone()).collect()
    }
    /// Colours are the renderer's.
    fn set_material_color(&self, _: ModelId, _: usize, _: [f32; 3]) {}
    /// The catalog's models live as long as it does.
    fn reference(&self, _: ModelId) {}
    fn dereference(&self, _: ModelId) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::model_store::{CemFrame, CemModel, Counts};

    /// A one-triangle model of `frames` frames with a tag, over a child with a weapon mount.
    fn tree(name: &str, tag: &str, frames: &[(u32, i32)]) -> ModelTree {
        let node = |name: &str, tag: &str, sub_models: Vec<CemModel>| CemModel {
            name: name.into(),
            counts: Some(Counts {
                vertex: 1,
                frame: 6,
                tag_point: 1,
                sub_model: sub_models.len(),
                ..Default::default()
            }),
            tag_point_names: vec![tag.into()],
            frames: (0..6)
                .map(|i| CemFrame { target: i, points: vec![Ge3DPoint::new(i as f32, 0.0, 0.0)], ..Default::default() })
                .collect(),
            sub_models,
            ..Default::default()
        };
        ModelTree::from_cem(&node(name, tag, vec![node("child", "weapon_mount", vec![])]), frames)
    }

    fn fields(shares: bool) -> EeDataGraphicObjectFields {
        let mut fields = ee_data::tables::graphic_object_default();
        fields.mMediaIndex = 1;
        fields.mFrameCounts[2] = 5;
        fields.mSharesFrames[2] = shares;
        fields.mLastFrames[2] = 4;
        fields
    }

    #[test]
    fn a_catalog_does_not_depend_on_the_order_its_models_and_rows_arrive_in() {
        // Row 3 names no media. Rows 0 and 5 use one file with different frame lists. "gone" was not found.
        let mut parts = [b"".as_slice(); PARTS];
        parts[2] = b"walk";
        parts[7] = b"gone";
        let empty = EeDataGraphicObjectFields { mMediaIndex: 0, ..fields(true) };
        let rows = [(0, b"body".as_slice(), fields(true)), (3, b"body", empty), (5, b"tower", fields(false))];
        let mut models = BTreeMap::new();
        for (_, shared, fields) in rows.iter().filter(|row| row.2.mMediaIndex != 0) {
            let (main, named) = row_models(shared, parts, fields);
            for key in std::iter::once(main).chain(named.into_iter().flatten()).filter(|key| key.name != b"gone") {
                let name = std::str::from_utf8(&key.name).unwrap().to_owned();
                let decoded = tree(&name, "attack", &key.frames);
                models.insert(key, decoded);
            }
        }
        assert_eq!(models.len(), 4);
        let build = |rotate: usize, reverse: bool| {
            let mut builder = CatalogBuilder::default();
            let mut models: Vec<_> = models.iter().map(|(key, tree)| (key.clone(), tree.clone())).collect();
            let mut rows = rows.to_vec();
            models.rotate_left(rotate);
            rows.rotate_left(rotate % 3);
            if reverse {
                models.reverse();
                rows.reverse();
            }
            for (key, tree) in models {
                builder.add_model(key, tree);
            }
            for (index, shared, fields) in rows {
                builder.add_row(index, shared, parts, &fields);
            }
            builder.finish()
        };
        let first = build(0, false);
        for (rotate, reverse) in [(1, false), (2, true), (3, false), (0, true)] {
            assert_eq!(format!("{:?}", build(rotate, reverse)), format!("{first:?}"));
        }

        assert_eq!((first.model_count(), first.row_count()), (8, 6));
        assert!(first.row(1).is_none() && first.row(3).is_none() && first.row(6).is_none());
        let (a, b) = (first.row(0).unwrap(), first.row(5).unwrap());
        assert_eq!((a.models[0], a.models[7]), (a.shared, None));
        assert_ne!(a.models[2], b.models[2], "each row has the frame list it asks for");
        let slot =
            |row: &CatalogRow| first.model(row.models[2].unwrap()).collision.as_ref().unwrap().frames[1].vertex_slot;
        assert_eq!((slot(a), slot(b)), (Some(0), Some(1)));
        let body = first.model(a.shared.unwrap());
        let mount = a.tags.weapon(0).unwrap().point(0);
        assert_eq!((body.subs[0], first.model(mount.model).parent), (Some(mount.model), a.shared));
    }
}
