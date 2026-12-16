//! Shared graphic records. The preloader publishes a complete table and
//! retains renderer resources through the last in-flight row reader.
use super::graphic::{GraphicPart, Tags, TurretPart};
use super::model_handle::ModelHandle;
use crate::world::unit_fields::EeUnitsWheel;
use ee_base::render_ids::AnimatedTextureId;
use ee_data::media::EeDataMediaUse;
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
    /// The model registry belongs to the session that published this row.
    pub collision: super::collision::CollisionStore,
    pub usage: EeDataMediaUse,
    pub storage: Box<Mutex<GraphicAllocation>>,
}

/// Hold the exact row until the game replies, even if the catalog changes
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
    pub(crate) fn load_media(self: Arc<Self>, owner: &dyn crate::world::game_hooks::GameWorld, load: bool) -> i32 {
        let reply = Arc::new(std::sync::OnceLock::new());
        owner.update(|world| world.graphic_request(GraphicRequest { row: self, load }, reply.clone()));
        // A headless owner cannot report a successful model load. Never wait
        // for an asynchronous reply or use it to update another request.
        reply.get().copied().unwrap_or(if load { 9 } else { 0 })
    }
}

#[derive(Default)]
pub struct GraphicTable {
    rows: Vec<Option<Arc<GraphicRow>>>,
    indices: BTreeMap<usize, usize>,
}

impl GraphicTable {
    pub fn push(&mut self, owner: GraphicAllocation, collision: &super::collision::CollisionStore) -> usize {
        if owner.record.fields.mMediaIndex == 0 {
            self.rows.push(None);
            return 0;
        }
        let row = Arc::new(GraphicRow {
            usage: EeDataMediaUse::default(),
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
        let storage = row.storage.lock().unwrap();
        storage.parts.turrets.len()
    }

    pub fn components(&self, handle: u64) -> crate::units::cu_life::GraphicComponents {
        let Some(row) = self.lookup(handle as usize) else { return Default::default() };
        let storage = row.storage.lock().unwrap();
        let parts = &storage.parts;
        crate::units::cu_life::GraphicComponents {
            turrets: parts.turrets.len(),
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
        let storage = row.storage.lock().unwrap();
        let part = storage.parts.turrets.get(index)?;
        let p = part.mPosition;
        Some(TurretPart { position: [p.x, p.y, p.z], transform: part.mTransformation.m })
    }

    pub fn part(&self, handle: u64, animation: usize, tags: Tags) -> GraphicPart {
        let Some(row) = self.lookup(handle as usize) else { return GraphicPart::default() };
        let storage = row.storage.lock().unwrap();
        part_snapshot(&storage, animation, tags)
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

    fn row() -> Arc<GraphicRow> {
        let mut table = GraphicTable::default();
        let mut record = EeGameGraphicObject::default();
        record.fields.mMediaIndex = 7;
        let handle = table.push(
            GraphicAllocation {
                record,
                names: Box::new(std::array::from_fn(|_| Box::default())),
                parts: Default::default(),
            },
            &super::super::collision::CollisionStore::new(),
        );
        table.lookup(handle).unwrap()
    }

    #[test]
    fn headless_requests_remain_ordered_and_do_not_use_late_replies() {
        let owner: &dyn GameWorld = &TestOwner::default();
        let graphic = row();
        assert_eq!(graphic.clone().load_media(owner, true), 9);
        assert_eq!(graphic.clone().load_media(owner, false), 0);
        let batch = owner.update(crate::World::take_outputs).unwrap();
        assert_eq!(batch.len(), 2);
        for (event, loading) in batch.into_iter().zip([true, false]) {
            let Output::GraphicMedia { request, reply } = event else { panic!() };
            assert_eq!(request.load, loading);
            assert!(Arc::ptr_eq(&graphic, &request.row));
            reply.set(0).unwrap();
        }
        assert_eq!(graphic.load_media(owner, true), 9);
    }

    #[test]
    fn nested_graphic_loads_keep_their_own_results() {
        struct Immediate(TestOwner);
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
                    let Output::GraphicMedia { request, reply } = event else { panic!() };
                    if request.load {
                        assert_eq!(request.row.load_media(self, false), 0);
                        reply.set(3).unwrap();
                    } else {
                        reply.set(0).unwrap();
                    }
                }
            }
        }
        assert_eq!(row().load_media(&Immediate(TestOwner::default()), true), 3);
    }
}
