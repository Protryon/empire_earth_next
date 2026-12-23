//! The session's graphic effect rows. The db is loaded once, so a row stays valid as
//! long as its catalog, also after the database shutdown empties the index.
use super::appended::Appended;
use crate::geom::graphic_store::GraphicTable;
use crate::ids::{IssuedKey, KeyIssuer, KeyKind};
use ee_data::tables::EeDataGraphicEffectFields;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::OnceLock;

pub const KINDS: usize = 0x48;

/// An `EEGraphicEffect*`: a row handle in the session's graphic effect table (never 0).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

/// Database effect kinds can include modded values outside the stock enum.
/// Only the first 72 kinds have a corresponding graphic media list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GraphicKind(pub i32);

impl GraphicKind {
    fn media_index(self) -> Option<usize> {
        usize::try_from(self.0).ok().filter(|&i| i < KINDS)
    }
}

/// The three follow-on effects are table indices until all rows exist.
pub struct EffectRow {
    pub fields: EeDataGraphicEffectFields,
    pub object: usize,
    pub linked: [u32; 3],
}

#[derive(Default)]
pub struct GraphicEffectRecord {
    pub fields: EeDataGraphicEffectFields,
    pub object: usize,
    pub linked: [usize; 3],
}

impl GraphicEffectRecord {
    /// The optional follow-on effect resolved when the table was installed.
    pub fn linked_id(&self, slot: usize) -> Option<GraphicEffectId> {
        GraphicEffectId::from_handle(*self.linked.get(slot)?)
    }
}

/// No kind is lent: outside the range of `GraphicKind`.
const OWN_KIND: i64 = i64::MIN;

struct Row {
    record: GraphicEffectRecord,
    /// The kind the graphics sweep lends this row, one of `GraphicKind` or `OWN_KIND`.
    lent_kind: AtomicI64,
    /// Used before its media was loaded: the row is in the dump of `ids`.
    missed: AtomicBool,
}

impl Row {
    fn new(row: &EffectRow) -> Self {
        Self {
            record: GraphicEffectRecord { fields: row.fields, object: row.object, linked: [0; 3] },
            lent_kind: AtomicI64::new(OWN_KIND),
            missed: Default::default(),
        }
    }

    fn read<T>(&self, f: impl FnOnce(&GraphicEffectRecord) -> T) -> T {
        let GraphicEffectRecord { fields, object, linked } = self.record;
        match self.lent_kind.load(Ordering::Relaxed) {
            OWN_KIND => f(&self.record),
            kind => f(&GraphicEffectRecord {
                fields: EeDataGraphicEffectFields { mKind: kind as i32, ..fields },
                object,
                linked,
            }),
        }
    }
}

/// One db load.
struct Rows {
    /// The table's rows by database index (0: vacant). None: extra rows outside the table.
    indices: Option<Vec<usize>>,
    records: BTreeMap<usize, Row>,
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
    by_kind: Appended<Vec<(usize, usize)>>,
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

    fn row(&self, handle: usize) -> Option<&Row> {
        self.rows.iter().find_map(|rows| rows.records.get(&handle))
    }

    /// The rows by database index of the last load.
    fn indices(&self) -> &[usize] {
        self.rows.iter().filter_map(|rows| rows.indices.as_deref()).last().unwrap_or_default()
    }

    pub fn read<T>(&self, handle: usize, f: impl FnOnce(&GraphicEffectRecord) -> T) -> Option<T> {
        self.row(handle).map(|row| row.read(f))
    }

    /// Lend a row another kind (None: its own again), as the graphics sweep does.
    pub fn lend_kind(&self, handle: usize, kind: Option<GraphicKind>) {
        if let Some(row) = self.row(handle) {
            row.lent_kind.store(kind.map_or(OWN_KIND, |kind| kind.0.into()), Ordering::Relaxed);
        }
    }

    #[cfg(any(test, feature = "test-world"))]
    pub fn fixture(&self, fields: EeDataGraphicEffectFields, object: usize) -> usize {
        let mut keys = self.next_keys();
        let handle = keys.issue().handle();
        let row = Row::new(&EffectRow { fields, object, linked: [0; 3] });
        self.rows.push(Rows { indices: None, records: [(handle, row)].into(), keys });
        handle
    }

    /// Index these rows instead of the present ones, whose records remain readable.
    pub fn replace(&self, rows: Vec<Option<EffectRow>>) {
        let mut keys = self.next_keys();
        let indices: Vec<_> = rows.iter().map(|row| row.as_ref().map_or(0, |_| keys.issue().handle())).collect();
        let mut records = BTreeMap::new();
        for (&handle, row) in indices.iter().zip(rows) {
            if let Some(row) = row {
                let mut record = Row::new(&row);
                record.record.linked = row.linked.map(|index| indices.get(index as usize).copied().unwrap_or(0));
                records.insert(handle, record);
            }
        }
        self.rows.push(Rows { indices: Some(indices), records, keys });
    }

    /// Number this table's rows in a catalog of their own, so their keys differ from every other catalog's. It must
    /// happen before the first row. The catalog in use is returned.
    pub fn enter_catalog(&self, catalog: u16) -> u16 {
        if self.rows.iter().next().is_none() {
            self.catalog.get_or_init(|| catalog);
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
        GraphicEffectId::from_handle(self.get(index))
    }

    pub fn get(&self, index: u32) -> usize {
        self.indices().get(index as usize).copied().unwrap_or_default()
    }
    /// Scenario editor selection rows follow database order and exclude
    /// gaps and hidden entries.
    pub fn scenario_choices(&self) -> Vec<(u32, u32)> {
        self.indices()
            .iter()
            .filter_map(|&handle| {
                self.read(handle, |r| {
                    r.fields.mIsScenarioListed.then_some((r.fields.mID, r.fields.mNameStringId as u32))
                })?
            })
            .collect()
    }
    pub fn fields(&self, index: u32) -> Option<EeDataGraphicEffectFields> {
        self.read(self.get(index), |r| r.fields)
    }
    pub fn active_fields(&self, handle: u64) -> Option<EeDataGraphicEffectFields> {
        let handle = handle as usize;
        if !self.indices().contains(&handle) {
            return None;
        }
        self.read(handle, |r| r.fields)
    }
    pub fn count(&self) -> u32 {
        self.indices().len() as u32
    }
    pub fn index_of(&self, handle: usize) -> u32 {
        let indices = self.indices();
        indices.iter().position(|&h| h == handle).unwrap_or(indices.len()) as u32
    }
    pub fn file_media(&self, media: &[(usize, Option<u32>)]) {
        let kinds = media.iter().filter_map(|&(handle, kind)| Some((handle, kind? as usize)));
        self.by_kind.push(kinds.filter(|&(_, kind)| kind < KINDS).collect());
    }
    pub fn kind_list(&self, kind: GraphicKind) -> Vec<usize> {
        let Some(index) = kind.media_index() else { return Vec::new() };
        self.by_kind.iter().flatten().filter(|&&(_, kind)| kind == index).map(|&(handle, _)| handle).collect()
    }
    /// The database IDs of the rows used before their media was loaded.
    pub fn ids(&self) -> Vec<u32> {
        let rows = self.rows.iter().flat_map(|rows| rows.records.values());
        let missed = rows.filter(|row| row.missed.load(Ordering::Relaxed));
        missed.map(|row| row.record.fields.mID).collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Visit this row and then its three links in order. The object registry
    /// is not locked while media is loaded or released.
    pub fn load(
        &self,
        owner: &dyn crate::world::game_hooks::GameWorld,
        handle: usize,
        loading: bool,
        on_demand: bool,
        sim_world: &mut crate::World,
    ) {
        let graphics = sim_world.graphics().clone();
        for row in self.media_rows(&graphics, handle, on_demand) {
            row.load_media(owner, loading, sim_world);
        }
    }

    /// Consume in order. Each step releases the object registry before yielding
    /// the row. A load can replace its rows before the next lookup.
    pub fn media_rows<'a>(
        &'a self,
        graphics: &'a GraphicTable,
        handle: usize,
        on_demand: bool,
    ) -> impl Iterator<Item = std::sync::Arc<crate::geom::graphic_store::GraphicRow>> + 'a {
        let mut first = Some(handle);
        let mut links: Vec<(usize, std::array::IntoIter<usize, 3>)> = Vec::new();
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
                if let Some(child) = children.find(|&child| child != 0) {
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
                entry.read(|record| (record.object, GraphicKind(record.fields.mKind), record.linked));
            if linked != [0; 3] {
                links.push((next, linked.into_iter()));
            }
            if object == 0 {
                objects = self.kind_list(kind).into_iter();
            } else if let Some(row) = graphics.lookup(object) {
                if on_demand && row.media().is_none_or(|media| !media.in_use()) {
                    entry.missed.store(true, Ordering::Relaxed);
                }
                return Some(row.clone());
            }
        })
    }
}

/// Media selection for one effect during construction or save restoration.
/// A setup draws from the World that owns its catalog and from no other.
pub struct EffectMediaSetup<'a> {
    catalog: &'a GraphicEffects,
    effect: usize,
}

impl super::game_hooks::SharedWorld {
    pub(super) fn effect_media_setup<'a>(
        &self,
        resources: &'a super::game_hooks::EffectResources,
        effect: usize,
    ) -> Option<EffectMediaSetup<'a>> {
        std::ptr::eq(self.effect_resources().as_ref(), resources)
            .then(|| EffectMediaSetup { catalog: &resources.graphic_effects, effect })
    }
}

impl EffectMediaSetup<'_> {
    /// Resolve each part just before loading its media. A callback can change
    /// the next part's choices. Even an empty fallback takes one draw.
    pub fn select(&self, world: &mut crate::World) -> usize {
        if !std::ptr::eq(world.shared.graphic_effects.as_ref(), self.catalog) {
            return 0;
        }
        let Some((object, kind)) = self.catalog.read(self.effect, |row| (row.object, row.fields.mKind)) else {
            return 0;
        };
        if object != 0 {
            return object;
        }
        let list = self.catalog.kind_list(GraphicKind(kind));
        let pick = world.draw_int(0, (list.len() as i32).wrapping_sub(1));
        list.get(pick as usize).copied().unwrap_or(0)
    }
}

#[test]
fn effect_ids_distinguish_database_indices_from_retained_rows() {
    let effects = GraphicEffects::default();
    let row = || Some(EffectRow { fields: Default::default(), object: 0, linked: [2, 1, 99] });
    effects.replace(vec![row(), None, row()]);
    let first = effects.id(0).unwrap();
    let linked = effects.id(2).unwrap();
    assert_eq!(effects.id(1), None);
    assert_eq!(effects.id(99), None);
    effects
        .read(first.handle(), |record| {
            assert_eq!(record.linked_id(0), Some(linked));
            assert_eq!(record.linked_id(1), None);
            assert_eq!(record.linked_id(2), None);
            assert_eq!(record.linked_id(3), None);
        })
        .unwrap();
    effects.replace(vec![row()]);
    assert_ne!(effects.id(0), Some(first));
    assert_eq!(effects.read(first.handle(), |record| record.linked_id(0)), Some(Some(linked)));
}

#[test]
fn a_lent_kind_is_seen_until_it_is_returned() {
    let effects = GraphicEffects::default();
    let row = effects.fixture(EeDataGraphicEffectFields { mKind: 4, mID: 9, ..Default::default() }, 31);
    let read = || effects.read(row, |record| (record.fields.mKind, record.fields.mID, record.object)).unwrap();
    effects.lend_kind(row, Some(GraphicKind(-3)));
    assert_eq!(read(), (-3, 9, 31));
    effects.lend_kind(row, None);
    assert_eq!(read(), (4, 9, 31));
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
    let select = |effect, world: &mut crate::World| {
        session.effect_media_setup(session.effect_resources(), effect).unwrap().select(world)
    };
    let table = &session.graphic_effects;
    let mut expected = ee_base::random::LcgRandom::default();
    let direct = table.fixture(Default::default(), 31);
    let fallback = table.fixture(EeDataGraphicEffectFields { mKind: 4, ..Default::default() }, 0);
    assert_eq!(select(0, &mut world), 0);
    assert_eq!(select(direct, &mut world), 31);
    assert_eq!(world.gameplay_seed(), expected.seed);
    assert_eq!(select(fallback, &mut world), 0);
    assert_eq!(world.gameplay_seed(), expected.next_in_series());
    table.file_media(&[(32, Some(5)), (33, Some(4))]);
    assert_eq!(select(fallback, &mut world), 33);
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
    let fallback = catalog.fixture(EeDataGraphicEffectFields { mKind: 5, ..Default::default() }, 0);
    catalog.file_media(&[(41, Some(5)), (42, Some(5))]);
    let setup = session.effect_media_setup(session.effect_resources(), fallback).unwrap();
    let foreign = other.shared.clone();
    let missing = foreign.effect_media_setup(foreign.effect_resources(), fallback).unwrap();
    assert_eq!(missing.select(&mut other), 0);
    assert_eq!(setup.select(&mut other), 0, "another World's draws");
    assert_eq!(other.gameplay_seed(), expected.seed);
    world.observe_draws(move |_, world| {
        world.ignore_draws();
        catalog.file_media(&[(43, Some(5))]);
    });
    let pick = expected.generate_int(0, 1);
    assert_eq!(setup.select(&mut world), [41, 42][pick as usize]);
    let pick = expected.generate_int(0, 2);
    assert_eq!(setup.select(&mut world), [41, 42, 43][pick as usize]);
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
    let effect = resources.graphic_effects.fixture(EeDataGraphicEffectFields { mKind: 4, ..Default::default() }, 0);
    resources.graphic_effects.file_media(&[(31, Some(4))]);
    let foreign = WorldStore::default();
    assert!(WorldRead::unpublished_for(&foreign).effect_media_setup(&resources, effect).is_none());
    assert!(WorldRead::unpublished().effect_media_setup(&resources, effect).is_none());
    let mut expected = ee_base::random::LcgRandom::default();
    let seed = |store: &WorldStore| store.inspect(|world| world.gameplay_seed());
    assert_eq!(seed(&store), expected.seed);
    assert_eq!(seed(&foreign), expected.seed);
    let setup = token.effect_media_setup(&resources, effect).unwrap();
    assert_eq!(store.update(|world| setup.select(world)), 31);
    assert_eq!(seed(&store), expected.next_in_series());
    resources.graphic_effects.file_media(&[(32, Some(4))]);
    assert_eq!(store.update(|world| setup.select(world)), 32);
    assert_eq!(seed(&store), expected.next_in_series());
    drop(store);
    assert_eq!(foreign.update(|world| setup.select(world)), 0);
    assert_eq!(seed(&foreign), 1);
    assert!(token.effect_media_setup(&resources, effect).is_none());
}
