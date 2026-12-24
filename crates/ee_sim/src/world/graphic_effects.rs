//! The session's graphic effect rows. The db is loaded once, so a row stays valid as
//! long as its catalog, also after the database shutdown empties the index.
use super::appended::Appended;
use crate::geom::graphic_store::GraphicTable;
use crate::ids::{GraphicObjectHandle, IssuedKey, KeyIssuer, KeyKind};
use ee_data::tables::EeDataGraphicEffectFields;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};
use std::sync::OnceLock;

pub const KINDS: usize = 0x48;

/// A row of the session's graphic effect table. It stays valid after a later load, for the effects still shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphicEffectId(std::num::NonZeroUsize);

impl IssuedKey for GraphicEffectId {
    const KIND: KeyKind = KeyKind::GraphicEffect;

    fn from_issued(value: std::num::NonZeroUsize) -> Self {
        Self(value)
    }
}

impl GraphicEffectId {
    /// The id of a table handle (0: none).
    pub fn from_handle(handle: usize) -> Option<Self> {
        std::num::NonZeroUsize::new(handle).map(GraphicEffectId)
    }
    /// The table handle.
    pub fn handle(self) -> usize {
        self.0.get()
    }
}

/// What a graphic effect is: the class that the database's row names. The known ones have names (`graphic_kinds.rs`).
/// Not an enum: a mod's row may name another, which is no effect. Only the first 72 have a list of graphic objects.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GraphicKind(pub i32);

impl GraphicKind {
    fn media_index(self) -> Option<usize> {
        usize::try_from(self.0).ok().filter(|&i| i < KINDS)
    }
}

/// The three follow-on effects are table indices until all rows exist.
pub struct EffectRow {
    pub fields: EeDataGraphicEffectFields,
    pub object: Option<GraphicObjectHandle>,
    pub linked: [u32; 3],
}

#[derive(Default)]
pub struct GraphicEffectRecord {
    pub fields: EeDataGraphicEffectFields,
    pub object: Option<GraphicObjectHandle>,
    pub linked: [Option<GraphicEffectId>; 3],
}

impl GraphicEffectRecord {
    /// The optional follow-on effect resolved when the table was installed.
    pub fn linked_id(&self, slot: usize) -> Option<GraphicEffectId> {
        *self.linked.get(slot)?
    }
}

/// No kind is lent: outside the range of `GraphicKind`.
const OWN_KIND: i64 = i64::MIN;

struct Row {
    record: GraphicEffectRecord,
    /// The kind the graphics sweep lends this row, one of `GraphicKind` or `OWN_KIND`.
    lent_kind: AtomicI64,
}

impl Row {
    fn new(row: &EffectRow) -> Self {
        Self {
            record: GraphicEffectRecord { fields: row.fields, object: row.object, linked: [None; 3] },
            lent_kind: AtomicI64::new(OWN_KIND),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&GraphicEffectRecord) -> T) -> T {
        let GraphicEffectRecord { fields, object, linked } = self.record;
        match self.lent_kind.load(Ordering::Relaxed) {
            OWN_KIND => f(&self.record),
            kind => f(&GraphicEffectRecord {
                fields: EeDataGraphicEffectFields { kind: kind as i32, ..fields },
                object,
                linked,
            }),
        }
    }
}

/// One db load.
struct Rows {
    /// The table's rows by database index, with the vacant ones. None: extra rows outside the table.
    indices: Option<Vec<Option<GraphicEffectId>>>,
    records: BTreeMap<GraphicEffectId, Row>,
    /// Where the next load goes on numbering.
    keys: KeyIssuer<GraphicEffectId>,
}

#[derive(Default)]
pub struct GraphicEffects {
    detail: AtomicU32,
    capture_depth: AtomicU32,
    rows: Appended<Rows>,
    /// The catalog the rows' keys are numbered in, 0 until the session enters one.
    catalog: OnceLock<u16>,
    /// Media handles with their kind, in the order they were filed.
    by_kind: Appended<Vec<(GraphicObjectHandle, usize)>>,
}

impl std::fmt::Debug for GraphicEffects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GraphicEffects").finish_non_exhaustive()
    }
}

impl GraphicEffects {
    /// Applies to existing effects as well as rows loaded after the change.
    pub fn set_detail(&self, level: u32) {
        self.detail.store(level, Ordering::Relaxed);
    }

    pub fn detail(&self) -> u32 {
        if self.capture_depth.load(Ordering::Relaxed) != 0 {
            0xff
        } else {
            self.detail.load(Ordering::Relaxed)
        }
    }

    /// Exercise every detail level during the effects sweep. Leave the actual
    /// preference untouched, including changes published while the sweep runs.
    pub fn with_capture_detail(&self, run: impl FnOnce()) {
        struct Restore<'a>(&'a AtomicU32);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::Relaxed);
            }
        }
        self.capture_depth.fetch_add(1, Ordering::Relaxed);
        let _restore = Restore(&self.capture_depth);
        run();
    }

    fn row(&self, id: GraphicEffectId) -> Option<&Row> {
        self.rows.iter().find_map(|rows| rows.records.get(&id))
    }

    /// The rows by database index of the last load.
    fn indices(&self) -> &[Option<GraphicEffectId>] {
        self.rows.iter().filter_map(|rows| rows.indices.as_deref()).last().unwrap_or_default()
    }

    pub fn read<T>(
        &self,
        id: impl Into<Option<GraphicEffectId>>,
        f: impl FnOnce(&GraphicEffectRecord) -> T,
    ) -> Option<T> {
        self.row(id.into()?).map(|row| row.read(f))
    }

    /// Lend a row another kind (None: its own again), as the graphics sweep does.
    pub fn lend_kind(&self, id: GraphicEffectId, kind: Option<GraphicKind>) {
        if let Some(row) = self.row(id) {
            row.lent_kind.store(kind.map_or(OWN_KIND, |kind| kind.0.into()), Ordering::Relaxed);
        }
    }

    #[cfg(any(test, feature = "test-world"))]
    pub fn fixture(&self, fields: EeDataGraphicEffectFields, object: Option<GraphicObjectHandle>) -> GraphicEffectId {
        let mut keys = self.next_keys();
        let id = keys.issue();
        let row = Row::new(&EffectRow { fields, object, linked: [0; 3] });
        self.rows.push(Rows { indices: None, records: [(id, row)].into(), keys });
        id
    }

    /// Index these rows instead of the present ones, whose records remain readable.
    pub fn replace(&self, rows: Vec<Option<EffectRow>>) {
        let mut keys = self.next_keys();
        let indices: Vec<_> = rows.iter().map(|row| row.as_ref().map(|_| keys.issue())).collect();
        let mut records = BTreeMap::new();
        for (&id, row) in indices.iter().zip(rows) {
            if let Some((id, row)) = id.zip(row) {
                let mut record = Row::new(&row);
                record.record.linked = row.linked.map(|index| *indices.get(index as usize)?);
                records.insert(id, record);
            }
        }
        self.rows.push(Rows { indices: Some(indices), records, keys });
    }

    /// Number this table's rows in a catalog of their own, so their keys differ from every other catalog's. It must
    /// happen before the first row. `next` numbers a new one. The catalog in use is returned.
    pub fn enter_catalog(&self, next: impl FnOnce() -> u16) -> u16 {
        if self.rows.iter().next().is_none() {
            self.catalog.get_or_init(next);
        }
        self.catalog.get().copied().unwrap_or_default()
    }

    /// The keys after those of the last load. Only the thread that loads the db adds rows.
    fn next_keys(&self) -> KeyIssuer<GraphicEffectId> {
        let last = self.rows.iter().last().map(|rows| rows.keys.continued());
        last.unwrap_or_else(|| KeyIssuer::in_catalog(self.catalog.get().copied().unwrap_or_default()))
    }

    /// The current row at this database index. Vacant and missing rows have no id.
    pub fn id(&self, index: u32) -> Option<GraphicEffectId> {
        *self.indices().get(index as usize)?
    }

    /// Scenario editor selection rows follow database order and exclude
    /// gaps and hidden entries.
    pub fn scenario_choices(&self) -> Vec<(u32, u32)> {
        self.indices()
            .iter()
            .filter_map(|&id| {
                self.read(id, |r| r.fields.is_scenario_listed.then_some((r.fields.id, r.fields.name_string_id as u32)))?
            })
            .collect()
    }
    pub fn fields(&self, index: u32) -> Option<EeDataGraphicEffectFields> {
        self.read(self.id(index), |r| r.fields)
    }
    pub fn active_fields(&self, id: impl Into<Option<GraphicEffectId>>) -> Option<EeDataGraphicEffectFields> {
        let id = id.into()?;
        if !self.indices().contains(&Some(id)) {
            return None;
        }
        self.read(id, |r| r.fields)
    }
    pub fn count(&self) -> u32 {
        self.indices().len() as u32
    }
    /// The row's database index, or the number of rows for one of an earlier load.
    pub fn index_of(&self, id: GraphicEffectId) -> u32 {
        let indices = self.indices();
        indices.iter().position(|&row| row == Some(id)).unwrap_or(indices.len()) as u32
    }
    pub fn file_media(&self, media: &[(GraphicObjectHandle, Option<u32>)]) {
        let kinds = media.iter().filter_map(|&(handle, kind)| Some((handle, kind? as usize)));
        self.by_kind.push(kinds.filter(|&(_, kind)| kind < KINDS).collect());
    }
    pub fn kind_list(&self, kind: GraphicKind) -> Vec<GraphicObjectHandle> {
        let Some(index) = kind.media_index() else { return Vec::new() };
        self.by_kind.iter().flatten().filter(|&&(_, kind)| kind == index).map(|&(handle, _)| handle).collect()
    }
    /// The graphics of this row and then of its three links in order.
    pub fn media_rows<'a>(
        &'a self,
        graphics: &'a GraphicTable,
        id: GraphicEffectId,
    ) -> impl Iterator<Item = std::sync::Arc<crate::geom::graphic_store::GraphicRow>> + 'a {
        let mut first = Some(id);
        let mut links: Vec<(GraphicEffectId, std::iter::Flatten<std::array::IntoIter<Option<GraphicEffectId>, 3>>)> =
            Vec::new();
        let mut objects = Vec::new().into_iter();
        std::iter::from_fn(move || loop {
            if let Some(object) = objects.next() {
                if let Some(row) = graphics.lookup(object) {
                    return Some(row.clone());
                }
                continue;
            }
            let next = first.take().or_else(|| loop {
                let (_, children) = links.last_mut()?;
                if let Some(child) = children.next() {
                    // Ignore a cycle, but visit repeated siblings in full.
                    if !links.iter().any(|(ancestor, _)| *ancestor == child) {
                        return Some(child);
                    }
                } else {
                    links.pop();
                }
            })?;
            let Some(entry) = self.row(next) else { continue };
            let (object, kind, linked) =
                entry.read(|record| (record.object, GraphicKind(record.fields.kind), record.linked));
            if linked != [None; 3] {
                links.push((next, linked.into_iter().flatten()));
            }
            if object.is_none() {
                objects = self.kind_list(kind).into_iter();
            } else if let Some(row) = graphics.lookup(object) {
                return Some(row.clone());
            }
        })
    }
}

/// Media selection for one effect during construction or save restoration.
/// A setup draws from the World that owns its catalog and from no other.
pub struct EffectMediaSetup<'a> {
    catalog: &'a GraphicEffects,
    effect: Option<GraphicEffectId>,
}

impl super::game_hooks::SharedWorld {
    pub(super) fn effect_media_setup<'a>(
        &self,
        resources: &'a super::game_hooks::EffectResources,
        effect: impl Into<Option<GraphicEffectId>>,
    ) -> Option<EffectMediaSetup<'a>> {
        std::ptr::eq(self.effect_resources().as_ref(), resources)
            .then(|| EffectMediaSetup { catalog: &resources.graphic_effects, effect: effect.into() })
    }
}

impl EffectMediaSetup<'_> {
    /// Resolve each part just before loading its media. A callback can change
    /// the next part's choices. Even an empty fallback takes one draw.
    pub fn select(&self, world: &mut crate::World) -> Option<GraphicObjectHandle> {
        if !std::ptr::eq(world.shared.graphic_effects.as_ref(), self.catalog) {
            return None;
        }
        let (object, kind) = self.catalog.read(self.effect, |row| (row.object, row.fields.kind))?;
        if object.is_some() {
            return object;
        }
        let list = self.catalog.kind_list(GraphicKind(kind));
        let pick = world.draw_int(0, (list.len() as i32).wrapping_sub(1));
        list.get(pick as usize).copied()
    }
}

#[cfg(test)]
const fn graphic(tag: usize) -> Option<GraphicObjectHandle> {
    GraphicObjectHandle::from_raw(tag)
}

#[test]
fn effect_ids_distinguish_database_indices_from_retained_rows() {
    let effects = GraphicEffects::default();
    let row = || Some(EffectRow { fields: Default::default(), object: None, linked: [2, 1, 99] });
    effects.replace(vec![row(), None, row()]);
    let first = effects.id(0).unwrap();
    let linked = effects.id(2).unwrap();
    assert_eq!(effects.id(1), None);
    assert_eq!(effects.id(99), None);
    effects
        .read(first, |record| {
            assert_eq!(record.linked_id(0), Some(linked));
            assert_eq!(record.linked_id(1), None);
            assert_eq!(record.linked_id(2), None);
            assert_eq!(record.linked_id(3), None);
        })
        .unwrap();
    effects.replace(vec![row()]);
    assert_ne!(effects.id(0), Some(first));
    assert_eq!(effects.read(first, |record| record.linked_id(0)), Some(Some(linked)));
}

#[test]
fn a_lent_kind_is_seen_until_it_is_returned() {
    let effects = GraphicEffects::default();
    let row = effects.fixture(EeDataGraphicEffectFields { kind: 4, id: 9, ..Default::default() }, graphic(31));
    let read = || effects.read(row, |record| (record.fields.kind, record.fields.id, record.object)).unwrap();
    effects.lend_kind(row, Some(GraphicKind(-3)));
    assert_eq!(read(), (-3, 9, graphic(31)));
    effects.lend_kind(row, None);
    assert_eq!(read(), (4, 9, graphic(31)));
}

#[test]
fn capture_restores_the_latest_detail_for_its_own_catalog() {
    let left = GraphicEffects::default();
    let right = GraphicEffects::default();
    assert_eq!(left.detail(), 0);
    left.set_detail(2);
    right.set_detail(1);
    left.with_capture_detail(|| {
        assert_eq!(left.detail(), 0xff);
        assert_eq!(right.detail(), 1);
    });
    assert_eq!(left.detail(), 2);
    left.with_capture_detail(|| {
        left.set_detail(0);
        assert_eq!(left.detail(), 0xff);
    });
    assert_eq!(left.detail(), 0);
    assert_eq!(right.detail(), 1);
}

#[test]
fn explicit_media_skips_the_draw_and_random_kinds_always_advance() {
    let mut world = crate::World::new();
    let session = world.shared.clone();
    let select = |effect: Option<GraphicEffectId>, world: &mut crate::World| {
        session.effect_media_setup(session.effect_resources(), effect).unwrap().select(world)
    };
    let table = &session.graphic_effects;
    let mut expected = ee_base::random::LcgRandom::default();
    let direct = table.fixture(Default::default(), graphic(31));
    let fallback = table.fixture(EeDataGraphicEffectFields { kind: 4, ..Default::default() }, None);
    assert_eq!(select(None, &mut world), None);
    assert_eq!(select(Some(direct), &mut world), graphic(31));
    assert_eq!(world.gameplay_seed(), expected.seed);
    assert_eq!(select(Some(fallback), &mut world), None);
    assert_eq!(world.gameplay_seed(), expected.next_in_series());
    table.file_media(&[(GraphicObjectHandle::fixture(32), Some(5)), (GraphicObjectHandle::fixture(33), Some(4))]);
    assert_eq!(select(Some(fallback), &mut world), graphic(33));
    assert_eq!(world.gameplay_seed(), expected.next_in_series());
    assert_eq!(session.effect_random.random_seed(), 1);
}

#[test]
fn effect_media_takes_its_choices_and_draw_from_the_same_session() {
    let mut world = crate::World::new();
    let mut other = crate::World::new();
    let session = world.shared.clone();
    let mut expected = ee_base::random::LcgRandom::default();
    let catalog = session.graphic_effects.clone();
    let fallback = catalog.fixture(EeDataGraphicEffectFields { kind: 5, ..Default::default() }, None);
    catalog.file_media(&[(GraphicObjectHandle::fixture(41), Some(5)), (GraphicObjectHandle::fixture(42), Some(5))]);
    let setup = session.effect_media_setup(session.effect_resources(), fallback).unwrap();
    let foreign = other.shared.clone();
    let missing = foreign.effect_media_setup(foreign.effect_resources(), fallback).unwrap();
    assert_eq!(missing.select(&mut other), None);
    assert_eq!(setup.select(&mut other), None, "another World's draws");
    assert_eq!(other.gameplay_seed(), expected.seed);
    world.observe_draws(move |_, world| {
        world.ignore_draws();
        catalog.file_media(&[(GraphicObjectHandle::fixture(43), Some(5))]);
    });
    let pick = expected.generate_int(0, 1);
    assert_eq!(setup.select(&mut world), graphic([41, 42][pick as usize]));
    let pick = expected.generate_int(0, 2);
    assert_eq!(setup.select(&mut world), graphic([41, 42, 43][pick as usize]));
    assert_eq!(world.gameplay_seed(), expected.seed);
}

#[test]
fn retained_media_cannot_use_another_sessions_draws() {
    use super::game_hooks::WorldStore;
    use super::WorldRead;
    let store = std::rc::Rc::new(WorldStore::default());
    let vm = std::rc::Rc::downgrade(&store);
    let token = WorldRead::unpublished_for(&vm);
    let resources = store.shared().effect_resources().clone();
    let effect = resources.graphic_effects.fixture(EeDataGraphicEffectFields { kind: 4, ..Default::default() }, None);
    resources.graphic_effects.file_media(&[(GraphicObjectHandle::fixture(31), Some(4))]);
    let foreign = WorldStore::default();
    assert!(WorldRead::unpublished_for(&foreign).effect_media_setup(&resources, effect).is_none());
    assert!(WorldRead::unpublished().effect_media_setup(&resources, effect).is_none());
    let mut expected = ee_base::random::LcgRandom::default();
    let seed = |store: &WorldStore| store.inspect(|world| world.gameplay_seed());
    assert_eq!(seed(&store), expected.seed);
    assert_eq!(seed(&foreign), expected.seed);
    let setup = token.effect_media_setup(&resources, effect).unwrap();
    assert_eq!(store.update(|world| setup.select(world)), graphic(31));
    assert_eq!(seed(&store), expected.next_in_series());
    resources.graphic_effects.file_media(&[(GraphicObjectHandle::fixture(32), Some(4))]);
    assert_eq!(store.update(|world| setup.select(world)), graphic(32));
    assert_eq!(seed(&store), expected.next_in_series());
    drop(store);
    assert_eq!(foreign.update(|world| setup.select(world)), None);
    assert_eq!(seed(&foreign), 1);
    assert!(token.effect_media_setup(&resources, effect).is_none());
}
