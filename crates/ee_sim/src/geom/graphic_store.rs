//! The graphic table: what the database gives for each graphic, with the models it names. A table never changes once it
//! is installed. The renderer's side of a row travels with it as [`RowMedia`].
use super::catalog::{CatalogRow, ModelCatalog, ModelId};
use super::graphic::{GraphicGeometry, GraphicPart, Tags, TurretLayout, TurretPart};
use crate::world::appended::Appended;
use crate::world::handle_map::HandleMap;
use ee_base::math::types::Ge3DPoint;
use ee_data::keys::KeyIssuer;
use ee_data::tables::{EeDataGraphicObjectFields, EE_DATA_GRAPHIC_STATES as PARTS};
use std::sync::{Arc, OnceLock};

pub const GRAPHIC_NAMES: usize = 32;

/// One row of the database table.
pub struct GraphicDefinition {
    pub fields: EeDataGraphicObjectFields,
    /// The files of its models and textures.
    pub names: Box<[Box<[u8]>; GRAPHIC_NAMES]>,
    /// The two sounds of each animation (0: none).
    pub sounds: [[usize; PARTS]; 2],
}

impl Default for GraphicDefinition {
    fn default() -> Self {
        Self { fields: ee_data::tables::graphic_object_default(), names: Box::default(), sounds: [[0; PARTS]; 2] }
    }
}

/// What the renderer keeps for a row: it goes with the row, and the simulation never looks inside.
pub trait RowMedia: std::any::Any + Send + Sync {
    /// Whether something uses the loaded media. Only for the list of the effects used before their media.
    fn in_use(&self) -> bool;
}

pub struct GraphicRow {
    pub definition: GraphicDefinition,
    geometry: GraphicGeometry,
    targets: super::graphic::TargetPoints,
    /// The table's models, and this row's position in the table.
    catalog: Arc<ModelCatalog>,
    index: usize,
    media: Option<Box<dyn RowMedia>>,
}

impl GraphicRow {
    /// The row's models, whether or not its media is loaded: what the simulation reads does not depend on the
    /// renderer. None in a table without installed models.
    pub fn models(&self) -> Option<&CatalogRow> {
        self.catalog.row(self.index)
    }

    /// The models of the row's table.
    pub fn catalog(&self) -> &Arc<ModelCatalog> {
        &self.catalog
    }

    /// The renderer's side of the row (None: the table was made without one).
    pub fn media(&self) -> Option<&dyn RowMedia> {
        self.media.as_deref()
    }

    /// Mounts are immutable for this row even if the active catalog changes.
    pub(crate) fn turret_mounts(&self) -> &[TurretPart] {
        self.geometry.layout.mounts()
    }

    pub fn default_point(&self) -> Ge3DPoint {
        self.targets.default
    }

    pub fn box_top(&self, animation: usize, frame: u32) -> [f32; 3] {
        let p = self.geometry.targets.box_top(animation, frame);
        [p.x, p.y, p.z]
    }

    pub fn attack_point(&self, time: i32) -> Ge3DPoint {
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

/// A table under construction or in use. One that will follow another table must come from
/// [`GraphicLibrary::next_table`], so that no key of the earlier table names a new row.
#[derive(Default)]
pub struct GraphicTable {
    rows: Vec<Option<Arc<GraphicRow>>>,
    /// Each row's key, 0 for an empty row.
    row_keys: Vec<usize>,
    indices: HandleMap<usize>,
    keys: KeyIssuer<GraphicKey>,
    models: Arc<ModelCatalog>,
}

impl std::fmt::Debug for GraphicTable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicTable").field("rows", &self.rows.len()).finish_non_exhaustive()
    }
}

impl GraphicTable {
    pub fn push(&mut self, definition: GraphicDefinition) -> usize {
        self.push_with_geometry(definition, GraphicGeometry::default())
    }

    pub fn push_with_layout(&mut self, definition: GraphicDefinition, layout: TurretLayout) -> usize {
        self.push_with_geometry(definition, GraphicGeometry { layout, ..Default::default() })
    }

    /// Install geometry alongside the graphic definition, before any output
    /// consumer runs.
    pub fn push_with_geometry(&mut self, definition: GraphicDefinition, geometry: GraphicGeometry) -> usize {
        self.push_with_media(definition, geometry, None)
    }

    /// Add a row that the renderer loads media for.
    pub fn push_with_media(
        &mut self,
        definition: GraphicDefinition,
        geometry: GraphicGeometry,
        media: Option<Box<dyn RowMedia>>,
    ) -> usize {
        if definition.fields.mMediaIndex == 0 {
            self.rows.push(None);
            self.row_keys.push(0);
            return 0;
        }
        let row = Arc::new(GraphicRow {
            targets: geometry.targets.points(definition.fields.mLastFrames[5] as usize),
            definition,
            geometry,
            catalog: Default::default(),
            index: self.rows.len(),
            media,
        });
        let handle = self.keys.issue().raw();
        self.indices.insert(handle as u64, self.rows.len());
        self.rows.push(Some(row));
        self.row_keys.push(handle);
        handle
    }

    /// Give the table the models its rows name, once all rows are in it.
    pub fn install_models(&mut self, models: Arc<ModelCatalog>) {
        for row in self.rows.iter_mut().flatten() {
            Arc::get_mut(row).expect("a table under construction").catalog = models.clone();
        }
        self.models = models;
    }

    /// The models its rows name.
    pub fn models(&self) -> &Arc<ModelCatalog> {
        &self.models
    }

    /// The rows' keys in table order, 0 for each empty row.
    pub fn keys(&self) -> &[usize] {
        &self.row_keys
    }

    /// The keys of the rows that are not empty, in table order.
    pub fn handles(&self) -> impl Iterator<Item = usize> + '_ {
        self.row_keys.iter().copied().filter(|&key| key != 0)
    }

    /// The rows that are not empty, in table order.
    pub fn rows(&self) -> impl Iterator<Item = &Arc<GraphicRow>> {
        self.rows.iter().flatten()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The row at a database index. Technology effects address graphics so.
    pub(crate) fn at_index(&self, index: u32) -> Option<&Arc<GraphicRow>> {
        self.rows.get(index as usize)?.as_ref()
    }

    pub fn lookup(&self, handle: usize) -> Option<&Arc<GraphicRow>> {
        self.rows[*self.indices.get(handle as u64)?].as_ref()
    }

    fn row(&self, handle: u64) -> Option<&GraphicRow> {
        self.lookup(handle as usize).map(Arc::as_ref)
    }

    pub fn fields(&self, handle: u64) -> Option<&EeDataGraphicObjectFields> {
        Some(&self.row(handle)?.definition.fields)
    }

    pub fn model(&self, handle: u64, animation: usize) -> Option<ModelId> {
        self.row(handle)?.models()?.models.get(animation).copied().flatten()
    }

    pub fn main(&self, handle: u64) -> Option<ModelId> {
        self.row(handle)?.models()?.shared
    }

    pub fn top_point(&self, handle: u64) -> Option<[f32; 3]> {
        let row = self.row(handle)?;
        let p = row.targets.top;
        row.targets.shared.then_some([p.x, p.y, p.z])
    }

    pub fn shared_default(&self, handle: u64) -> Option<[f32; 3]> {
        let row = self.row(handle)?;
        let p = row.targets.default;
        row.targets.shared.then_some([p.x, p.y, p.z])
    }

    pub fn initial_radius(&self, handle: u64) -> Option<f32> {
        self.row(handle)?.geometry.initial_radius
    }

    pub fn weapons(&self, handle: u64, animation: usize) -> super::graphic::WeaponMounts {
        let Some(row) = self.row(handle) else { return Default::default() };
        let geometry = &row.geometry;
        let mounts = geometry.weapons.get(animation).cloned().unwrap_or_default();
        mounts
            .for_row(geometry.layout.mounts().len(), geometry.weapon_counts.get(animation).is_some_and(Option::is_some))
    }

    pub fn weapon_count(&self, handle: u64, animation: usize) -> Option<u32> {
        *self.row(handle)?.geometry.weapon_counts.get(animation)?
    }

    pub fn turret_count(&self, handle: u64) -> usize {
        self.row(handle).map_or(0, |row| row.turret_mounts().len())
    }

    pub fn components(&self, handle: u64) -> crate::units::cu_life::GraphicComponents {
        let Some(row) = self.row(handle) else { return Default::default() };
        let models = row.models();
        crate::units::cu_life::GraphicComponents {
            turrets: row.turret_mounts().len(),
            orbitals: models.map_or_else(Vec::new, |models| models.orbitals.clone()),
            wheels: models.map_or_else(Vec::new, |models| models.wheels.clone()),
        }
    }

    pub fn turret(&self, handle: u64, index: usize) -> Option<TurretPart> {
        self.row(handle)?.turret_mounts().get(index).copied()
    }

    pub fn part(&self, handle: u64, animation: usize, tags: Tags) -> GraphicPart {
        self.row(handle).map_or_else(Default::default, |row| part_snapshot(row, animation, tags))
    }
}

/// The graphic tables of a session. A load appends its table, and the last one is in use: the earlier ones stay for
/// the readers that still hold their rows.
#[derive(Debug, Default)]
pub struct GraphicLibrary {
    tables: Appended<Arc<GraphicTable>>,
    /// Before the first table.
    empty: Arc<GraphicTable>,
    /// The catalog the rows' keys are numbered in, 0 until the session enters one.
    catalog: OnceLock<u16>,
}

impl GraphicLibrary {
    /// The table in use. Only [`crate::World::install_graphics`] changes it, which no match can be in progress for. A
    /// tick reads the one its World holds.
    pub fn active(&self) -> &Arc<GraphicTable> {
        self.tables.iter().last().unwrap_or(&self.empty)
    }

    /// The tables no longer in use.
    fn retired(&self) -> impl Iterator<Item = &Arc<GraphicTable>> {
        let active = self.active();
        self.tables.iter().filter(move |table| !Arc::ptr_eq(table, active))
    }

    /// The rows of the retired tables that only the library still holds. Nothing can take them up again.
    pub fn unreachable_rows(&self) -> impl Iterator<Item = &GraphicRow> {
        // The table comes first: once only the library has it, no new holder of a row can appear.
        self.retired()
            .filter(|table| Arc::strong_count(table) == 1)
            .flat_map(|table| table.rows())
            .filter(|row| Arc::strong_count(row) == 1)
            .map(Arc::as_ref)
    }

    /// Number this library's rows in a catalog of their own, so their keys differ from every other library's. It must
    /// happen before the first table. The catalog in use is returned.
    pub fn enter_catalog(&self, catalog: u16) -> u16 {
        if self.tables.iter().next().is_none() {
            self.catalog.get_or_init(|| catalog);
        }
        self.catalog.get().copied().unwrap_or_default()
    }

    /// An empty table whose keys follow the ones this library already issued.
    pub fn next_table(&self) -> GraphicTable {
        GraphicTable { keys: self.next_keys(), ..Default::default() }
    }

    fn next_keys(&self) -> KeyIssuer<GraphicKey> {
        let last = self.tables.iter().last().map(|table| table.keys.continued());
        last.unwrap_or_else(|| KeyIssuer::in_catalog(self.catalog.get().copied().unwrap_or_default()))
    }

    /// Only the World appends, under its own exclusive borrow, so two loads cannot meet here.
    pub(crate) fn append(&self, mut next: GraphicTable) -> Arc<GraphicTable> {
        let rows = next.handles().count();
        if rows == 0 {
            next.keys = self.next_keys();
        }
        assert!(next.keys.follows(&self.next_keys(), rows), "a graphic table reuses keys of its library");
        let next = Arc::new(next);
        self.tables.push(next.clone());
        next
    }
}

fn part_snapshot(row: &GraphicRow, animation: usize, tags: Tags) -> GraphicPart {
    let geometry = &row.geometry;
    let turrets = geometry.layout.mounts().len();
    let models = row.models();
    let model = models.and_then(|models| models.models.get(animation).copied().flatten());
    let list = models.and_then(|models| match tags {
        Tags::Count => None,
        Tags::Weapon | Tags::WeaponWithTurrets => models.tags.weapon(animation),
        Tags::Kind(kind) => models.tags.find(model?, kind),
    });
    let scan = models.map(|models| models.points).unwrap_or_default();
    let sounds = row.definition.sounds.map(|v| v.get(animation).copied().unwrap_or_default() as u64);
    let points = match (tags, list) {
        (Tags::Count, _) | (_, None) => Vec::new(),
        (_, Some(list)) => list.points().iter().map(|p| (p.model, p.index)).collect(),
    };
    let point = |p: Ge3DPoint| [p.x, p.y, p.z];
    GraphicPart {
        main: models.and_then(|models| models.shared),
        model,
        sounds,
        top: point(scan.top),
        default_point: point(scan.default_point),
        turrets,
        tag_count: match tags {
            Tags::Count => geometry.weapon_counts.get(animation).copied().flatten().map(|n| n as usize),
            _ => list.map(|v| v.len()),
        },
        turret_models: if matches!(tags, Tags::WeaponWithTurrets) {
            models.into_iter().flat_map(|models| &models.turrets).take(turrets).map(|&model| Some(model)).collect()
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

    fn definition() -> GraphicDefinition {
        let mut row = GraphicDefinition::default();
        row.fields.mMediaIndex = 7;
        row
    }

    #[test]
    fn a_table_is_added_only_while_no_match_is_in_the_world() {
        use std::panic::{catch_unwind, AssertUnwindSafe};
        let mut world = crate::World::new();
        let mut table = world.shared.graphics.next_table();
        let handle = table.push(definition());
        world.install_graphics(table);
        let first = world.graphics().clone();
        // A tick needs a map, and a unit names its model by its place in the table.
        let map = world.install_map(Box::new(crate::world::Map::new(1.)));
        let refused = |world: &mut crate::World| {
            catch_unwind(AssertUnwindSafe(|| world.install_graphics(Default::default()))).is_err()
        };
        assert!(refused(&mut world));
        world.remove_map(map);
        let (unit, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        assert!(refused(&mut world));
        world.units_mut().remove(unit);
        assert!(Arc::ptr_eq(world.graphics(), &first) && Arc::ptr_eq(world.shared.graphics.active(), &first));
        world.install_graphics(world.shared.graphics.next_table());
        assert!(world.graphics().lookup(handle).is_none());
        assert!(first.lookup(handle).is_some(), "a reader keeps the table it took");
        assert_eq!(world.shared.graphics.unreachable_rows().count(), 0);
        drop(first);
        assert_eq!(world.shared.graphics.unreachable_rows().count(), 1);
    }

    #[test]
    fn the_keys_of_a_table_follow_every_earlier_one() {
        let library = GraphicLibrary::default();
        assert_eq!(library.enter_catalog(5), 5);
        let mut table = library.next_table();
        let first = table.push(definition());
        assert_eq!(ee_data::keys::catalog_of(first), 5);
        library.append(table);
        library.append(GraphicTable::default());
        assert_eq!(library.enter_catalog(6), 5);
        let mut table = library.next_table();
        assert_ne!(table.push(definition()), first);
        library.append(table);
        let mut foreign = GraphicTable::default();
        foreign.push(definition());
        assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| library.append(foreign))).is_err());
    }

    /// The sample model as the shared model of two graphics, the second with an animation whose model was not found.
    #[test]
    fn the_rows_of_a_table_share_its_models_and_keep_their_own_parts() {
        use crate::geom::{catalog::CatalogBuilder, graphic::row_models, model_info, model_tree::ModelTree};
        use ee_base::math::types::Ge3DPoint;
        let (mut model, shared) = model_info::tests::sample();
        model.sub_models[0].name = b"turret_a".to_vec();
        let mut definition = definition();
        definition.fields.mLastFrames[5] = 2;
        let fields = definition.fields;
        let mut parts = [b"".as_slice(); ee_data::tables::EE_DATA_GRAPHIC_STATES];
        let mut builder = CatalogBuilder::default();
        builder.add_model(row_models(b"body", parts, &fields).0, ModelTree::from_cem(&model, &shared));
        builder.add_row(0, b"body", parts, &fields);
        parts[1] = b"gone";
        builder.add_row(2, b"body", parts, &fields);
        let catalog = Arc::new(builder.finish());
        let layout = TurretLayout::from_model(&model_info::ModelInfo::from_cem(&model, &shared));
        let mut graphics = GraphicTable::default();
        let mut push = |media| {
            let mut row = GraphicDefinition::default();
            row.fields.mMediaIndex = media;
            graphics.push_with_layout(row, layout.clone())
        };
        let [all, _, other] = [7, 0, 7].map(&mut push);
        graphics.install_models(catalog);
        let (all, other) = (all as u64, other as u64);

        let models = graphics.models();
        let root = graphics.main(all).unwrap();
        let child = models.model(root).subs[0].unwrap();
        assert_eq!(graphics.main(other), Some(root));
        assert_eq!((graphics.model(all, 1), graphics.model(other, 1)), (Some(root), None));
        for part in [0, 3] {
            let part = graphics.part(all, part, Tags::WeaponWithTurrets);
            assert_eq!((part.main, part.model), (Some(root), Some(root)));
            assert_eq!((part.points, part.turret_models), (vec![(child, 0)], vec![Some(child)]));
            assert_eq!((part.default_point, part.top), ([1.5, 0., 0.], [7.5, 0., 0.]));
        }
        assert!(graphics.part(other, 1, Tags::Weapon).tag_count.is_none());
        assert_eq!(graphics.part(all, 0, Tags::Kind(9)).tag_count, Some(1));
        let row = graphics.lookup(all as usize).unwrap();
        assert_eq!(row.models().unwrap().points.bar, Ge3DPoint::new(0.5, 0., 2.));
        // Every animation without a model of its own shows the main one, attack point included.
        let attacks = [Ge3DPoint::new(1.5, 0., 0.); ee_data::tables::EE_DATA_GRAPHIC_STATES];
        assert_eq!(row.models().unwrap().tags.attacks(), attacks);
    }

    fn row() -> Arc<GraphicRow> {
        let mut table = GraphicTable::default();
        let handle = table.push(definition());
        table.lookup(handle).unwrap().clone()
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
        let mut definition = definition();
        definition.fields.mLastFrames[5] = 2;
        let mut graphics = GraphicTable::default();
        let id = graphics.push_with_geometry(definition, geometry);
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
        let mut graphics = GraphicTable::default();
        let id = graphics.push_with_layout(definition(), layout);
        let empty = graphics.push_with_layout(definition(), TurretLayout::default());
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
