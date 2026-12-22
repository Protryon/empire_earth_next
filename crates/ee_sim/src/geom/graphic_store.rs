//! Shared graphic records. The preloader publishes a complete table and
//! retains renderer resources through the last in-flight row reader.
use super::graphic::{GraphicGeometry, GraphicPart, Tags, TurretLayout, TurretPart};
use super::model_handle::ModelHandle;
use crate::world::handle_map::HandleMap;
use crate::world::unit_fields::EeUnitsWheel;
use ee_base::render_ids::AnimatedTextureId;
use ee_data::keys::KeyIssuer;
use ee_data::media::MediaUse;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const GRAPHIC_NAMES: usize = 32;
#[derive(Default)]
pub struct GraphicParts {
    pub turrets: Vec<EeTurretPart>,
    pub orbitals: Vec<EeOrbital>,
    pub wheels: Vec<EeUnitsWheel>,
}

/// A graphic row's record with the names and parts it owns.
pub struct GraphicAllocation {
    pub record: EeGameGraphicObject,
    pub names: Box<[Box<[u8]>; GRAPHIC_NAMES]>,
    pub parts: GraphicParts,
}

impl GraphicAllocation {
    /// Scan the resolved part models in animation order, after the caller
    /// has assigned the shared model to each unnamed part. A missing named
    /// part stays empty. Native model records live for the whole session.
    pub fn collect_model_tags(&mut self, models: &super::model_library::ModelReader) {
        use super::tags::{EeGfxGraphicTags, InstalledModels, ScanPoints};
        let source = InstalledModels(models);
        let row = &mut self.record;
        let mut tags = Box::<EeGfxGraphicTags>::default();
        let mut points = ScanPoints::default();
        for (part, &model) in row.mModels.iter().enumerate() {
            if let Some(model) = model {
                tags.collect(
                    &source,
                    part,
                    model,
                    &ee_base::math::types::GeTransformation::IDENTITY,
                    row.mModels[0],
                    row.fields.mLastFrames[5],
                    &mut points,
                );
            }
        }
        row.mTags = Some(tags);
        row.mDefaultPoint = points.default_point;
        row.mTopPoint = points.top;
        row.mBar = points.bar;
    }
}

/// `EETurretPart` (ee/EEGraphicObject.h).
#[allow(non_snake_case)]
#[derive(Clone, Copy)]
pub struct EeTurretPart {
    pub mPosition: ee_base::math::types::Ge3DPoint,
    pub mTransformation: ee_base::math::types::GeTransformation,
    pub mModel: Option<ModelHandle>,
}

/// `EEOrbital` (ee/EEGraphicObject.h).
#[allow(non_snake_case)]
pub struct EeOrbital {
    pub mModel: Option<ModelHandle>,
    pub mSpeed: f32,
    pub mAngle: f32,
}

/// Renderer view of an `EEGraphicObject`. The use counter is kept separately
/// so waiting users never need a mutable borrow of a loading record.
#[allow(non_snake_case)]
pub struct EeGameGraphicObject {
    pub fields: ee_data::tables::EeDataGraphicObjectFields,
    pub mTags: Option<Box<crate::geom::tags::EeGfxGraphicTags>>,
    pub mDefaultPoint: ee_base::math::types::Ge3DPoint,
    pub mTopPoint: ee_base::math::types::Ge3DPoint,
    pub mBar: ee_base::math::types::Ge3DPoint,
    pub file_name_hash: u32,
    /// The renderer's textures (R4.5b step 5; the original's `GETexture*`s)
    pub mTextures: [Option<AnimatedTextureId>; 14],
    pub mModels: [Option<ModelHandle>; 14],
    pub mModel: Option<ModelHandle>,
    pub mTexture: Option<AnimatedTextureId>,
    pub mShadowModel: Option<ModelHandle>,
    pub mShadowTexture: Option<AnimatedTextureId>,
    pub mSounds1: [usize; 14],
    pub mSounds2: [usize; 14],
}

impl Default for EeGameGraphicObject {
    fn default() -> Self {
        Self {
            fields: ee_data::tables::graphic_object_default(),
            mTags: None,
            mDefaultPoint: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
            mTopPoint: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
            mBar: ee_base::math::types::Ge3DPoint { x: 0.0, y: 0.0, z: 0.0 },
            file_name_hash: 0,
            mTextures: [None; 14],
            mModels: [None; 14],
            mModel: None,
            mTexture: None,
            mShadowModel: None,
            mShadowTexture: None,
            mSounds1: [0; 14],
            mSounds2: [0; 14],
        }
    }
}

/// Media work is supplied by the game that publishes the catalog. A pending
/// request must still target that catalog after replacement or retirement.
pub trait GraphicMediaLoader: Send + Sync {
    fn load(&self, row: &GraphicRow) -> i32;
    fn unload(&self, row: &GraphicRow) -> bool;
    /// Finish an existing reservation without taking another media reference.
    fn wait_loaded(&self, row: &Arc<GraphicRow>);
}

pub struct GraphicRow {
    pub media: Option<Arc<dyn GraphicMediaLoader>>,
    /// Fixed for the lifetime of this row, independent of renderer residency.
    geometry: GraphicGeometry,
    targets: super::graphic::TargetPoints,
    /// The model registry belongs to the session that published this row.
    pub collision: super::collision::CollisionStore,
    pub usage: MediaUse,
    pub storage: Box<Mutex<GraphicAllocation>>,
}

impl GraphicRow {
    /// An upgrade can already own the graphic while its first load is still
    /// queued. A placement that reads an empty slot now would keep missing
    /// collision geometry for the lifetime of the unit. Wait before locking
    /// storage, which the loader needs to publish the models.
    fn loaded(self: &Arc<Self>) -> std::sync::MutexGuard<'_, GraphicAllocation> {
        if self.usage.is_loading() {
            if let Some(media) = &self.media {
                media.wait_loaded(self);
            }
        }
        self.storage.lock().unwrap()
    }

    /// Mounts are immutable for this row even if the active catalog changes.
    pub(crate) fn turret_mounts(&self) -> &[TurretPart] {
        self.geometry.layout.mounts()
    }

    pub fn default_point(&self) -> ee_base::math::types::Ge3DPoint {
        self.targets.default
    }

    pub fn box_top(&self, animation: usize, frame: u32) -> [f32; 3] {
        let p = self.geometry.targets.box_top(animation, frame);
        [p.x, p.y, p.z]
    }

    pub fn attack_point(&self, time: i32) -> ee_base::math::types::Ge3DPoint {
        self.targets.pick(time)
    }
}

/// Hold the exact row until delivery, even if the catalog changes
/// while the simulation is between the lookup and the output dispatch.
pub struct GraphicRequest {
    pub row: Arc<GraphicRow>,
    pub load: bool,
}

impl std::fmt::Debug for GraphicRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicRequest").field("load", &self.load).finish_non_exhaustive()
    }
}

impl PartialEq for GraphicRequest {
    fn eq(&self, other: &Self) -> bool {
        self.load == other.load && Arc::ptr_eq(&self.row, &other.row)
    }
}

impl GraphicRow {
    pub(crate) fn load_media(
        self: Arc<Self>,
        owner: &dyn crate::world::game_hooks::GameWorld,
        load: bool,
        sim_world: &mut crate::World,
    ) {
        crate::world::outputs::MediaRequest::graphic(GraphicRequest { row: self, load }).submit(owner, sim_world);
    }
}

ee_data::issued_keys! {
    GraphicKey = Graphic;
}

/// A table under construction or in use. One that will replace another table must come from
/// [`GraphicLibrary::next_table`], so that no key of the earlier table names a new row.
#[derive(Default)]
pub struct GraphicTable {
    media: Option<Arc<dyn GraphicMediaLoader>>,
    rows: Vec<Option<Arc<GraphicRow>>>,
    /// Each row's key, 0 for an empty row.
    row_keys: Vec<usize>,
    indices: HandleMap<usize>,
    keys: KeyIssuer<GraphicKey>,
}

impl GraphicTable {
    pub fn with_media(media: Arc<dyn GraphicMediaLoader>) -> Self {
        Self { media: Some(media), ..Default::default() }
    }

    /// Snapshot a definition supplied with its parts already populated.
    pub fn push(&mut self, owner: GraphicAllocation, collision: &super::collision::CollisionStore) -> usize {
        let mounts = owner
            .parts
            .turrets
            .iter()
            .map(|part| {
                let p = part.mPosition;
                TurretPart { position: [p.x, p.y, p.z], transform: part.mTransformation.m }
            })
            .collect();
        self.push_with_layout(owner, collision, TurretLayout(mounts))
    }

    pub fn push_with_layout(
        &mut self,
        owner: GraphicAllocation,
        collision: &super::collision::CollisionStore,
        layout: TurretLayout,
    ) -> usize {
        let weapon_counts =
            std::array::from_fn(|part| owner.record.mTags.as_ref()?.weapon(part).map(|list| list.len() as u32));
        self.push_with_geometry(owner, collision, GraphicGeometry { layout, weapon_counts, ..Default::default() })
    }

    /// Install geometry alongside the graphic definition, before any output
    /// consumer runs.
    pub fn push_with_geometry(
        &mut self,
        owner: GraphicAllocation,
        collision: &super::collision::CollisionStore,
        geometry: GraphicGeometry,
    ) -> usize {
        if owner.record.fields.mMediaIndex == 0 {
            self.rows.push(None);
            self.row_keys.push(0);
            return 0;
        }
        let row = Arc::new(GraphicRow {
            media: self.media.clone(),
            targets: geometry.targets.points(&owner.record),
            geometry,
            usage: MediaUse::default(),
            storage: Box::new(Mutex::new(owner)),
            collision: collision.shared(),
        });
        let handle = self.keys.issue().raw();
        self.indices.insert(handle as u64, self.rows.len());
        self.rows.push(Some(row));
        self.row_keys.push(handle);
        handle
    }

    /// The rows' keys in table order, 0 for each empty row.
    pub fn keys(&self) -> Vec<usize> {
        self.row_keys.clone()
    }

    /// The keys of the rows that are not empty, in table order.
    pub fn handles(&self) -> impl Iterator<Item = usize> + '_ {
        self.row_keys.iter().copied().filter(|&key| key != 0)
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn lookup(&self, handle: usize) -> Option<Arc<GraphicRow>> {
        self.rows[*self.indices.get(handle as u64)?].clone()
    }
}

#[derive(Default)]
pub struct GraphicLibrary {
    active: Mutex<GraphicTable>,
    retired: Mutex<Vec<Arc<GraphicRow>>>,
    pending: AtomicBool,
}

impl std::fmt::Debug for GraphicLibrary {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicLibrary").finish_non_exhaustive()
    }
}

impl GraphicLibrary {
    pub const fn new() -> Self {
        Self {
            active: Mutex::new(GraphicTable {
                media: None,
                rows: Vec::new(),
                row_keys: Vec::new(),
                indices: HandleMap::new(),
                keys: KeyIssuer::new(),
            }),
            retired: Mutex::new(Vec::new()),
            pending: AtomicBool::new(false),
        }
    }

    /// Number this library's rows in a catalog of their own, so their keys differ from every other library's. It must
    /// happen before the first row. The catalog in use is returned.
    pub fn enter_catalog(&self, catalog: u16) -> u16 {
        let keys = &mut self.active.lock().unwrap().keys;
        if keys.is_unused() && keys.catalog() == 0 {
            *keys = KeyIssuer::in_catalog(catalog);
        }
        keys.catalog()
    }

    /// An empty table whose keys follow the ones this library already issued.
    pub fn next_table(&self, media: Option<Arc<dyn GraphicMediaLoader>>) -> GraphicTable {
        GraphicTable { media, keys: self.active.lock().unwrap().keys.continued(), ..Default::default() }
    }

    /// Publish the index of the new rows in the same transaction. The caller
    /// drops old media outside the lock so unloading can call sound services.
    #[must_use]
    pub fn replace(&self, mut next: GraphicTable, publish: impl FnOnce(&GraphicTable)) -> GraphicTable {
        let mut current = self.active.lock().unwrap();
        if next.handles().next().is_none() {
            next.keys = current.keys.continued();
        }
        assert!(next.keys.follows(&current.keys, next.handles().count()), "a graphic table reuses keys of its library");
        publish(&next);
        std::mem::replace(&mut *current, next)
    }

    /// Technology effects address the active graphic table by database
    /// index. Keep gaps and pin only this row across the delivery.
    pub(crate) fn at_index(&self, index: u32) -> Option<Arc<GraphicRow>> {
        self.active.lock().unwrap().rows.get(index as usize)?.clone()
    }

    pub fn lookup(&self, handle: usize) -> Option<Arc<GraphicRow>> {
        self.active.lock().unwrap().lookup(handle)
    }

    /// An old table disappears from lookups immediately. The game releases
    /// media only after all outstanding row readers and requests have finished.
    pub fn retire(&self, old: GraphicTable) {
        let mut retired = self.retired.lock().unwrap();
        retired.extend(old.rows.into_iter().flatten());
        self.pending.store(!retired.is_empty(), Ordering::Release);
    }

    /// Return sole ownership, in table order, outside both catalog locks.
    pub fn take_retired(&self) -> Vec<GraphicRow> {
        if !self.pending.load(Ordering::Acquire) {
            return Vec::new();
        }
        let mut retired = self.retired.lock().unwrap();
        let mut ready = Vec::new();
        for row in std::mem::take(&mut *retired) {
            match Arc::try_unwrap(row) {
                Ok(row) => ready.push(row),
                Err(reader) => retired.push(reader),
            }
        }
        self.pending.store(!retired.is_empty(), Ordering::Release);
        ready
    }

    pub fn fields(&self, handle: u64) -> Option<ee_data::tables::EeDataGraphicObjectFields> {
        self.with_fields(handle, |fields| *fields)
    }

    /// Read a few of the fields in place: the whole record is several hundred bytes, most of them tables by state.
    pub fn with_fields<R>(
        &self,
        handle: u64,
        read: impl FnOnce(&ee_data::tables::EeDataGraphicObjectFields) -> R,
    ) -> Option<R> {
        let row = self.lookup(handle as usize)?;
        let storage = row.storage.lock().unwrap();
        Some(read(&storage.record.fields))
    }

    pub fn model(&self, handle: u64, animation: usize) -> Option<ModelHandle> {
        let row = self.lookup(handle as usize)?;
        let storage = row.loaded();
        storage.record.mModels.get(animation).copied().flatten()
    }

    pub fn main(&self, handle: u64) -> Option<ModelHandle> {
        let row = self.lookup(handle as usize)?;
        let storage = row.loaded();
        storage.record.mModel
    }

    pub fn top_point(&self, handle: u64) -> Option<[f32; 3]> {
        let row = self.lookup(handle as usize)?;
        let p = row.targets.top;
        row.targets.shared.then_some([p.x, p.y, p.z])
    }

    pub fn shared_default(&self, handle: u64) -> Option<[f32; 3]> {
        let row = self.lookup(handle as usize)?;
        let p = row.targets.default;
        row.targets.shared.then_some([p.x, p.y, p.z])
    }

    pub fn initial_radius(&self, handle: u64) -> Option<f32> {
        self.lookup(handle as usize)?.geometry.initial_radius
    }

    pub fn weapons(&self, handle: u64, animation: usize) -> super::graphic::WeaponMounts {
        let Some(row) = self.lookup(handle as usize) else { return Default::default() };
        let geometry = &row.geometry;
        let mounts = geometry.weapons.get(animation).cloned().unwrap_or_default();
        mounts
            .for_row(geometry.layout.mounts().len(), geometry.weapon_counts.get(animation).is_some_and(Option::is_some))
    }

    pub fn weapon_count(&self, handle: u64, animation: usize) -> Option<u32> {
        *self.lookup(handle as usize)?.geometry.weapon_counts.get(animation)?
    }

    pub fn turret_count(&self, handle: u64) -> usize {
        self.lookup(handle as usize).map_or(0, |row| row.turret_mounts().len())
    }

    pub fn components(&self, handle: u64) -> crate::units::cu_life::GraphicComponents {
        let Some(row) = self.lookup(handle as usize) else { return Default::default() };
        let storage = row.loaded();
        let parts = &storage.parts;
        crate::units::cu_life::GraphicComponents {
            turrets: row.turret_mounts().len(),
            orbitals: parts
                .orbitals
                .iter()
                .map(|src| crate::world::unit_fields::EeUnitsOrbital {
                    model: src.mModel,
                    speed: src.mSpeed,
                    angle: src.mAngle,
                })
                .collect(),
            wheels: parts.wheels.clone(),
        }
    }

    pub fn turret(&self, handle: u64, index: usize) -> Option<TurretPart> {
        let row = self.lookup(handle as usize)?;
        row.turret_mounts().get(index).copied()
    }

    pub fn part(&self, handle: u64, animation: usize, tags: Tags) -> GraphicPart {
        let Some(row) = self.lookup(handle as usize) else { return GraphicPart::default() };
        let storage = row.loaded();
        part_snapshot(&storage, animation, tags, &row.geometry)
    }
}

fn part_snapshot(storage: &GraphicAllocation, animation: usize, tags: Tags, geometry: &GraphicGeometry) -> GraphicPart {
    let turrets = geometry.layout.mounts().len();
    let r = &storage.record;
    let model = r.mModels.get(animation).copied().flatten();
    let list = r.mTags.as_ref().and_then(|lists| match tags {
        Tags::Count => None,
        Tags::Weapon | Tags::WeaponWithTurrets => lists.weapon(animation),
        Tags::Kind(kind) => lists.find(model?, kind),
    });
    let points = match (tags, list) {
        (Tags::Count, _) | (_, None) => Vec::new(),
        (_, Some(list)) => list.points().iter().map(|p| (p.model, p.index)).collect(),
    };
    let point = |p: ee_base::math::types::Ge3DPoint| [p.x, p.y, p.z];
    GraphicPart {
        main: r.mModel,
        model,
        sounds: [&r.mSounds1, &r.mSounds2].map(|v| v.get(animation).copied().unwrap_or_default() as u64),
        top: point(r.mTopPoint),
        default_point: point(r.mDefaultPoint),
        turrets,
        tag_count: match tags {
            Tags::Count => geometry.weapon_counts.get(animation).copied().flatten().map(|n| n as usize),
            _ => list.map(|v| v.len()),
        },
        turret_models: if matches!(tags, Tags::WeaponWithTurrets) {
            storage.parts.turrets.iter().take(turrets).map(|p| p.mModel).collect()
        } else {
            Vec::new()
        },
        points,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::game_hooks::{GameWorld, TestOwner};
    use crate::world::outputs::Output;
    use std::panic::Location;

    fn allocation() -> GraphicAllocation {
        let mut record = EeGameGraphicObject::default();
        record.fields.mMediaIndex = 7;
        GraphicAllocation {
            record,
            names: Box::new(std::array::from_fn(|_| Box::default())),
            parts: Default::default(),
        }
    }

    #[test]
    fn installed_models_share_kind_lists_but_keep_per_animation_mounts() {
        use crate::geom::{
            model_info::{self, ModelInfo},
            model_library::{ModelLibrary, ModelNode},
        };
        use ee_base::math::types::Ge3DPoint;
        let models = ModelLibrary::new();
        let (model, shared) = model_info::tests::sample();
        let info = ModelInfo::from_cem(&model, &shared);
        let child_info = info.sub_models[0].as_ref().unwrap().clone();
        let (root, child) = {
            let mut table = models.write();
            let root = table.insert(ModelNode { info, parent: None, subs: vec![], references: 1, collision: None });
            let child = table.insert(ModelNode {
                info: child_info,
                parent: Some(root),
                subs: vec![],
                references: 1,
                collision: None,
            });
            table.get_mut(root).unwrap().subs = vec![Some(child), None];
            (root, child)
        };
        let mut graphic = allocation();
        graphic.record.mModel = Some(root);
        graphic.record.mModels[0] = Some(root);
        graphic.record.mModels[3] = Some(root);
        graphic.record.fields.mLastFrames[5] = 2;
        for _ in 0..2 {
            graphic.collect_model_tags(models.owner());
            let row = &graphic.record;
            assert_eq!(row.mDefaultPoint, Ge3DPoint::new(1.5, 0., 0.));
            assert_eq!(row.mTopPoint, Ge3DPoint::new(7.5, 0., 0.));
            assert_eq!(row.mBar, Ge3DPoint::new(0.5, 0., 2.));
            let tags = row.mTags.as_ref().unwrap();
            assert_eq!(tags.attacks(), &[row.mDefaultPoint; 2]);
            assert_eq!(tags.find(root, 9).unwrap().len(), 1);
            assert!(tags.weapon(1).is_none());
            for part in [0, 3] {
                let point = tags.weapon(part).unwrap().point(0);
                assert_eq!((point.model, point.index), (child, 0));
            }
        }
        assert_eq!(models.read().get(child).unwrap().references, 1);
    }

    fn row() -> Arc<GraphicRow> {
        let mut table = GraphicTable::default();
        let handle = table.push(allocation(), &super::super::collision::CollisionStore::new());
        table.lookup(handle).unwrap()
    }

    #[test]
    fn target_scan_uses_model_order_and_fixed_frame_zero_transforms_without_media() {
        use super::super::model_info::{self, ModelInfo};
        use ee_base::math::types::Ge3DPoint;
        let (mut model, shared) = model_info::tests::sample();
        let mut geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&model, &shared));
        model.sub_models[0].tag_point_names[0] = b"attack_alt".to_vec();
        let alternate = GraphicGeometry::from_model(&ModelInfo::from_cem(&model, &shared));
        geometry.targets.replace_part(1, &alternate.targets);
        geometry.targets.replace_part(2, &Default::default());
        let mut alloc = allocation();
        alloc.record.fields.mLastFrames[5] = 2;
        let graphics = GraphicLibrary::new();
        let mut table = GraphicTable::default();
        let id = table.push_with_geometry(alloc, &super::super::collision::CollisionStore::new(), geometry);
        drop(graphics.replace(table, |_| {}));
        let row = graphics.lookup(id).unwrap();
        let handle = id as u64;
        // Animation one contributes both its root and child, animation two is absent.
        let root = Ge3DPoint::new(1.5, 0., 0.);
        let child = Ge3DPoint::new(2., 2., 3.);
        assert_eq!(row.attack_point(0), root);
        assert_eq!(row.attack_point(1), root);
        assert_eq!(row.attack_point(2), child);
        assert_eq!(row.attack_point(16), child);
        assert_eq!(row.default_point(), root);
        assert_eq!(graphics.top_point(handle), Some([7.5, 0., 0.]));
        assert_eq!(row.box_top(0, 2), [2., 2., 4.]);
        assert_eq!(row.box_top(1, 0), [1., 1., 2.]);
        assert_eq!(row.box_top(2, 0), [0.; 3]);
        assert_eq!(row.box_top(0, 3), [0.; 3]);
    }

    #[test]
    fn installed_mounts_keep_order_and_transforms_without_a_media_consumer() {
        let sim_world = &mut crate::World::new();
        use super::super::model_info::{self, ModelInfo};
        let (mut model, shared) = model_info::tests::sample();
        let mut child = model.sub_models[0].clone();
        child.name = b"turret_inner".to_vec();
        child.frames[0].transform.m[1][3] = 3.;
        let outer = &mut model.sub_models[0];
        outer.name = b"turret_base".to_vec();
        outer.frames[0].transform.m[1][3] = 2.;
        outer.counts.as_mut().unwrap().sub_model = 1;
        outer.sub_models.push(child.clone());
        // The refused second child leaves a hole. A mixed-case prefix
        // is not a mount, even when the other model fields are identical.
        child.name = b"Turret_end".to_vec();
        model.sub_models.push(child);
        let layout = TurretLayout::from_model(&ModelInfo::from_cem(&model, &shared));
        let graphics = GraphicLibrary::new();
        let collision = super::super::collision::CollisionStore::new();
        let mut table = GraphicTable::default();
        let id = table.push_with_layout(allocation(), &collision, layout);
        let empty = table.push_with_layout(allocation(), &collision, TurretLayout::default());
        drop(graphics.replace(table, |_| {}));
        let check = || {
            let handle = id as u64;
            assert_eq!(graphics.turret_count(handle), 2);
            assert_eq!(graphics.components(handle).turrets, 2);
            assert_eq!(graphics.part(handle, 0, Tags::WeaponWithTurrets).turrets, 2);
            assert_eq!(graphics.turret(handle, 0).unwrap().position, [1., 2., 0.]);
            let inner = graphics.turret(handle, 1).unwrap();
            assert_eq!(inner.position, [1.5, 5., 0.]);
            assert_eq!(inner.transform[1][3], 5.);
            assert!(graphics.turret(handle, 2).is_none());
            assert_eq!(graphics.turret_count(empty as u64), 0);
            assert!(graphics.turret(empty as u64, 0).is_none());
        };
        check();
        let owner: &dyn GameWorld = &TestOwner::default();
        let row = graphics.lookup(id).unwrap();
        row.clone().load_media(owner, true, sim_world);
        row.clone().load_media(owner, false, sim_world);
        drop(owner.update(crate::World::take_outputs));
        check();
        // A different renderer's part list cannot override either definition.
        for handle in [id, empty] {
            let row = graphics.lookup(handle).unwrap();
            row.storage.lock().unwrap().parts.turrets.push(EeTurretPart {
                mModel: None,
                mPosition: Default::default(),
                mTransformation: Default::default(),
            });
        }
        check();
        row.storage.lock().unwrap().parts = GraphicParts::default();
        check();
    }

    #[test]
    fn headless_requests_keep_the_row_alive_in_order() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let graphic = row();
        owner.update(|sim_world| graphic.clone().load_media(owner, true, sim_world));
        owner.update(|sim_world| graphic.clone().load_media(owner, false, sim_world));
        let batch = owner.update(crate::World::take_outputs).unwrap();
        assert_eq!(batch.len(), 2);
        for (event, loading) in batch.into_iter().zip([true, false]) {
            let Output::GraphicMedia(request) = event else { panic!() };
            assert_eq!(request.load, loading);
            assert!(Arc::ptr_eq(&graphic, &request.row));
        }
        assert_eq!(Arc::strong_count(&graphic), 1);
    }

    #[test]
    fn nested_graphic_unload_is_delivered_after_the_borrow() {
        struct Immediate(TestOwner, std::sync::Mutex<Vec<bool>>);
        impl GameWorld for Immediate {
            fn read(&self, at: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
                self.0.read(at, f);
            }
            fn write(&self, at: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
                let mut events = None;
                self.0.write(at, &mut |world| {
                    f(world);
                    events = world.take_outputs();
                });
                for event in events.unwrap_or_default() {
                    let Output::GraphicMedia(request) = event else { panic!() };
                    self.1.lock().unwrap().push(request.load);
                    if request.load {
                        (self as &dyn GameWorld).update(|sim_world| request.row.load_media(self, false, sim_world));
                    }
                }
            }
        }
        let owner = Immediate(TestOwner::default(), Default::default());
        (&owner as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| row().load_media(&owner, true, sim_world));
        assert_eq!(*owner.1.lock().unwrap(), [true, false]);
    }
}
