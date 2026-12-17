//! Shared graphic records. The preloader publishes a complete table and
//! retains renderer resources through the last in-flight row reader.
use super::graphic::{GraphicPart, Tags, TurretLayout, TurretPart};
use super::model_handle::ModelHandle;
use crate::world::unit_fields::EeUnitsWheel;
use ee_base::render_ids::AnimatedTextureId;
use ee_data::media::MediaUse;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const GRAPHIC_NAMES: usize = 32;
#[derive(Default)]
pub struct GraphicParts {
    pub turrets: Vec<EeTurretPart>,
    pub orbitals: Vec<EeOrbital>,
    pub wheels: Vec<EeUnitsWheel>,
}

/// Only the record address is published, never the enclosing allocation. The names
/// and parts remain owned by this allocation throughout its lifetime.
pub struct GraphicAllocation {
    pub record: EeGameGraphicObject,
    pub names: Box<[Box<[u8]>; GRAPHIC_NAMES]>,
    pub parts: GraphicParts,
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

pub struct GraphicRow {
    /// A known empty layout is distinct from a legacy row that still
    /// discovers its mounts on demand during media loading.
    layout: Option<TurretLayout>,
    /// The model registry belongs to the session that published this row.
    pub collision: super::collision::CollisionStore,
    pub usage: MediaUse,
    pub storage: Box<Mutex<GraphicAllocation>>,
}

/// Hold the exact row until delivery, even if the catalog changes
/// while the simulation is between the lookup and the output dispatch.
pub struct GraphicRequest {
    pub row: Arc<GraphicRow>,
    pub load: bool,
}

impl std::fmt::Debug for GraphicRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicRequest").field("load", &self.load).field("row", &Arc::as_ptr(&self.row)).finish()
    }
}

impl PartialEq for GraphicRequest {
    fn eq(&self, other: &Self) -> bool {
        self.load == other.load && Arc::ptr_eq(&self.row, &other.row)
    }
}

impl GraphicRow {
    pub(crate) fn load_media(self: Arc<Self>, owner: &dyn crate::world::game_hooks::GameWorld, load: bool) {
        crate::world::outputs::MediaRequest::graphic(GraphicRequest { row: self, load }).submit(owner);
    }
}

#[derive(Default)]
pub struct GraphicTable {
    rows: Vec<Option<Arc<GraphicRow>>>,
    indices: BTreeMap<usize, usize>,
}

impl GraphicTable {
    pub fn push(&mut self, owner: GraphicAllocation, collision: &super::collision::CollisionStore) -> usize {
        self.insert(owner, collision, None)
    }

    /// Install geometry alongside the graphic definition, before any output
    /// consumer runs. Legacy game tables still provide only model names and
    /// use `push` until the asset loader supplies these definitions.
    pub fn push_with_layout(
        &mut self,
        owner: GraphicAllocation,
        collision: &super::collision::CollisionStore,
        layout: TurretLayout,
    ) -> usize {
        self.insert(owner, collision, Some(layout))
    }

    fn insert(
        &mut self,
        owner: GraphicAllocation,
        collision: &super::collision::CollisionStore,
        layout: Option<TurretLayout>,
    ) -> usize {
        if owner.record.fields.mMediaIndex == 0 {
            self.rows.push(None);
            return 0;
        }
        let row = Arc::new(GraphicRow {
            layout,
            usage: MediaUse::default(),
            storage: Box::new(Mutex::new(owner)),
            collision: collision.shared(),
        });
        let handle = std::ptr::from_ref(&row.storage.lock().unwrap().record).expose_provenance();
        self.indices.insert(handle, self.rows.len());
        self.rows.push(Some(row));
        handle
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }
    pub fn indices(&self) -> &BTreeMap<usize, usize> {
        &self.indices
    }

    pub fn lookup(&self, handle: usize) -> Option<Arc<GraphicRow>> {
        self.rows[*self.indices.get(&handle)?].clone()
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
            active: Mutex::new(GraphicTable { rows: Vec::new(), indices: BTreeMap::new() }),
            retired: Mutex::new(Vec::new()),
            pending: AtomicBool::new(false),
        }
    }

    /// Publish the renderer address view in the same transaction. The caller
    /// drops old media outside the lock so unloading can call sound services.
    #[must_use]
    pub fn replace(&self, next: GraphicTable, publish: impl FnOnce(&GraphicTable)) -> GraphicTable {
        let mut current = self.active.lock().unwrap();
        publish(&next);
        std::mem::replace(&mut *current, next)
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
        let row = self.lookup(handle as usize)?;
        let storage = row.storage.lock().unwrap();
        Some(storage.record.fields)
    }

    pub fn model(&self, handle: u64, animation: usize) -> Option<ModelHandle> {
        let row = self.lookup(handle as usize)?;
        let storage = row.storage.lock().unwrap();
        storage.record.mModels.get(animation).copied().flatten()
    }

    pub fn main(&self, handle: u64) -> Option<ModelHandle> {
        let row = self.lookup(handle as usize)?;
        let storage = row.storage.lock().unwrap();
        storage.record.mModel
    }

    pub fn turret_count(&self, handle: u64) -> usize {
        let Some(row) = self.lookup(handle as usize) else { return 0 };
        if let Some(layout) = &row.layout {
            return layout.mounts().len();
        }
        let storage = row.storage.lock().unwrap();
        storage.parts.turrets.len()
    }

    pub fn components(&self, handle: u64) -> crate::units::cu_life::GraphicComponents {
        let Some(row) = self.lookup(handle as usize) else { return Default::default() };
        let storage = row.storage.lock().unwrap();
        let parts = &storage.parts;
        crate::units::cu_life::GraphicComponents {
            turrets: row.layout.as_ref().map_or(parts.turrets.len(), |layout| layout.mounts().len()),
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
        if let Some(layout) = &row.layout {
            return layout.mounts().get(index).copied();
        }
        let storage = row.storage.lock().unwrap();
        let part = storage.parts.turrets.get(index)?;
        let p = part.mPosition;
        Some(TurretPart { position: [p.x, p.y, p.z], transform: part.mTransformation.m })
    }

    pub fn part(&self, handle: u64, animation: usize, tags: Tags) -> GraphicPart {
        let Some(row) = self.lookup(handle as usize) else { return GraphicPart::default() };
        let storage = row.storage.lock().unwrap();
        let mut part = part_snapshot(&storage, animation, tags);
        if let Some(layout) = &row.layout {
            part.turrets = layout.mounts().len();
            part.turret_models.truncate(part.turrets);
        }
        part
    }
}

pub fn part_snapshot(storage: &GraphicAllocation, animation: usize, tags: Tags) -> GraphicPart {
    let r = &storage.record;
    let model = r.mModels.get(animation).copied().flatten();
    let list = r.mTags.as_ref().and_then(|lists| match tags {
        Tags::Count | Tags::Weapon | Tags::WeaponWithTurrets => lists.weapon(animation),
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
        turrets: storage.parts.turrets.len(),
        tag_count: list.map(|v| v.len()),
        turret_models: if matches!(tags, Tags::WeaponWithTurrets) {
            storage.parts.turrets.iter().map(|p| p.mModel).collect()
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

    fn row() -> Arc<GraphicRow> {
        let mut table = GraphicTable::default();
        let handle = table.push(allocation(), &super::super::collision::CollisionStore::new());
        table.lookup(handle).unwrap()
    }

    #[test]
    fn installed_mounts_keep_order_and_transforms_without_a_media_consumer() {
        use super::super::model_info::{self, ModelInfo};
        let (mut model, shared) = model_info::tests::sample();
        let mut child = model.sub_models[0].clone();
        child.name = b"turret_inner".to_vec();
        child.frames[0].transform[7] = 3.;
        let outer = &mut model.sub_models[0];
        outer.name = b"turret_base".to_vec();
        outer.frames[0].transform[7] = 2.;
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
        row.clone().load_media(owner, true);
        row.clone().load_media(owner, false);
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
        graphic.clone().load_media(owner, true);
        graphic.clone().load_media(owner, false);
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
                        request.row.load_media(self, false);
                    }
                }
            }
        }
        let owner = Immediate(TestOwner::default(), Default::default());
        row().load_media(&owner, true);
        assert_eq!(*owner.1.lock().unwrap(), [true, false]);
    }
}
