//! Every model the graphic table names, with what the simulation reads of it. Built once when the table loads and never
//! changed after, so a read takes no lock and cannot depend on what the renderer has loaded.
//!
//! A [`ModelId`] is a position in the catalog: the models in the order of their names and frame lists, each node before
//! its children. The order the files were found or decoded in does not matter.
use super::collision::CollisionModel;
use super::graphic::{row_models, ModelKey};
use super::model_info::ModelInfo;
use super::model_library::ModelTree;
use super::tags::{EeGfxGraphicTags, ScanPoints, TagModels};
use ee_base::math::types::{Ge3DPoint, GeBoundingBox, GeTransformation};
use ee_data::tables::{EeDataGraphicObjectFields, EE_DATA_GRAPHIC_STATES as PARTS};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A model node (a root or a sub-model) of one [`ModelCatalog`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ModelId(u32);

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
}

#[derive(Debug, Default)]
pub struct ModelCatalog {
    models: Vec<CatalogModel>,
    /// By position in the graphic table.
    rows: Vec<Option<CatalogRow>>,
}

impl ModelCatalog {
    pub fn model(&self, id: ModelId) -> &CatalogModel {
        &self.models[id.0 as usize]
    }
    pub fn row(&self, index: usize) -> Option<&CatalogRow> {
        self.rows.get(index)?.as_ref()
    }
    pub fn model_count(&self) -> usize {
        self.models.len()
    }
    pub fn row_count(&self) -> usize {
        self.rows.len()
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
            catalog.rows[index] = Some(row);
        }
        catalog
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
        std::iter::successors(Some(model), |&m| self.model(m).parent).last().unwrap_or(model)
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
