//! TEST ONLY: the unit utilities' record (UUTL, the unit utilities lane, round 1; in Rust from round 3). The
//! outermost call of a noted utility folds its kind, inputs and outputs (units as ids, floats as bits,
//! tile lists whole) into the physics tick's FNV-1a 64; the record (the tick, the calls, the digest) is written when a
//! later tick's first call comes. Nothing is noted unless the capture runs. Its golden came from the C++ utilities
//! (tools/sim_capture.py), whose notes were these words in this order.
//!
//! Utilities open a scoped note. The World holds the outermost one's words, and body events append to them in place,
//! including events from nested calls.
//!
//! `EEComputeSoundParameters` (kind 82) is left out: its callers ask it only while a sound node is still playing (the
//! node the sound manager's scavenger thread frees when the mixer is done with it), so its call count follows the
//! audio device's real-time progress, not the game (PORT_LEARNINGS "main merge: the gates on the Lua AI").

use super::notes::Call;
use crate::ids::{PlayerHandle, UnitHandle};
use std::cell::Cell;

use super::uu;
use crate::units::uu_tiles::{Tile, TileFootprint, TileSquare};

/// Each square query writes just the side length. The corresponding
/// rectangular query writes both dimensions. The order is part of UUTL.
pub(super) enum RingQuery {
    Sides,
    Block(i32),
    Corners(i32),
}

impl RingQuery {
    pub(super) fn begin(self, world: &crate::World, footprint: TileFootprint) -> Note<'_> {
        let (rect, square, corners) = match self {
            Self::Sides => (19, 20, None),
            Self::Block(corners) => (21, 22, Some(corners)),
            Self::Corners(corners) => (24, 25, Some(corners)),
        };
        let (code, [x, y], width, height) = match footprint {
            TileFootprint::Square(s) => (square, s.origin, s.side, None),
            TileFootprint::Rectangle { origin, width, height } => (rect, origin, width, Some(height)),
        };
        let note = Note::begin(world, code);
        if let Some(corners) = corners {
            note.i(corners.into());
        }
        note.i(x.into()).i(y.into()).i(width.into());
        if let Some(height) = height {
            note.i(height.into());
        }
        note
    }
}

/// Record and evaluate the complete ring, including wall occlusion, in the
/// same map as the class and the footprint that requested it.
pub(super) fn block_ring_in(
    world: &crate::World,
    corners: i32,
    footprint: TileFootprint,
    tiles: &mut Vec<Tile>,
    append: bool,
) {
    let n = RingQuery::Block(corners).begin(world, footprint);
    n.b(append).t(tiles);
    uu::block_ring_in(&mut super::uu_cases::View(world), corners, footprint, tiles, append);
    n.t(tiles);
}

pub(super) fn units_in_rectangle_in(
    reader: &mut super::uu_cases::View<'_>,
    [left, top, right, bottom]: [f32; 4],
    units: &mut Vec<UnitHandle>,
) -> i32 {
    let world = reader.0;
    let floor = ee_base::math::um::floor;
    let (r, b, l, t) = (floor(right), floor(bottom), floor(left), floor(top));
    let mut tiles = Vec::new();
    for x in l..=r {
        for y in t..=b {
            tiles.push([x, y]);
        }
    }
    // Sorting large occupants can change the prefix, so sample both lists.
    let prefix = noted_units(world, units);
    let count = uu::units_on_tiles_in(reader, &tiles, units);
    let result = noted_units(world, units);
    let n = Note::begin(world, 38);
    n.f(left).f(top).f(right).f(bottom).ids(prefix.into_iter()).i(count.into()).ids(result.into_iter());
    count
}

pub(super) fn recorded_id(record: &uu::UuView) -> i64 {
    if record.obj().is_none() {
        -2
    } else {
        i64::from(record.id())
    }
}

/// The actor, terrain and occupants belong to the same map read.
pub(super) fn stand_check(
    reader: &mut super::uu_cases::View<'_>,
    [x, y]: Tile,
    unit: Option<UnitHandle>,
    tile: Option<crate::ids::TileHandle>,
    _sim_world: &crate::World,
) -> bool {
    let world = reader.0;
    let record = uu::UuView(uu::unit_record(world, unit));
    let n = Note::begin(world, 8);
    n.i(x.into()).i(y.into()).i(recorded_id(&record));
    let r = uu::stand_on_tile(reader, [x, y], unit, record, tile);
    n.b(r);
    r
}

/// `EEGetNextTile` (30).
pub fn tile_in_direction(world: &crate::World, [x, y]: Tile, direction: i32, distance: i32) -> Tile {
    let n = Note::begin(world, 30);
    n.i(x.into()).i(y.into()).i(direction.into()).i(distance.into());
    let t = super::uu_tiles::tile_in_direction([x, y], direction, distance);
    n.i(t[0].into()).i(t[1].into());
    t
}

/// `EEGetHeadingBetween` (57) is shared by formation and escape queries.
pub fn heading_between(world: &crate::World, from: [f32; 3], to: [f32; 3]) -> f32 {
    let note = Note::begin(world, 57);
    note.p(from).p(to);
    let angle = super::uu_world::heading_between(from, to);
    note.f(angle);
    angle
}

/// `EEGetTileDirection` (14).
pub fn tile_direction(world: &crate::World, [x1, y1]: Tile, [x2, y2]: Tile) -> i32 {
    let n = Note::begin(world, 14);
    n.i(x1.into()).i(y1.into()).i(x2.into()).i(y2.into());
    let r = super::uu_tiles::tile_direction([x1, y1], [x2, y2]);
    n.i(r.into());
    r
}

#[cfg(test)]
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
#[cfg(test)]
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

/// "UUTL", the record's tag (the first letter in the low byte)
const UUTL: u32 = u32::from_le_bytes(*b"UUTL");

/// Whether this World's utilities are noted.
pub(crate) fn recording(world: &crate::World) -> bool {
    #[cfg(test)]
    if world.unit_diagnostics.utility_host.active {
        return true;
    }
    world.shared.recording.active()
}

/// A unit's id for a note. Nothing is looked up when nothing is noted.
pub(super) fn noted_unit(world: &crate::World, unit: Option<UnitHandle>) -> i64 {
    if recording(world) {
        unit_id_in(world, unit)
    } else {
        -2
    }
}

/// [`noted_unit`] of a player.
pub(super) fn noted_player(world: &crate::World, player: Option<PlayerHandle>) -> i64 {
    if !recording(world) {
        return -2;
    }
    world.player_by_handle(player).map_or(-2, |p| i64::from(p.raw_id()))
}

/// [`noted_unit`] of a list, empty when nothing is noted.
pub(super) fn noted_units(world: &crate::World, units: &[UnitHandle]) -> Vec<u32> {
    if recording(world) {
        unit_ids_in(world, units)
    } else {
        Vec::new()
    }
}

/// [`noted_units`] of the pieces of a wall, one of which may be missing.
pub(super) fn noted_pieces(world: &crate::World, pieces: &[Option<UnitHandle>]) -> Vec<u32> {
    if recording(world) {
        pieces.iter().map(|&piece| unit_id_in(world, piece) as u32).collect()
    } else {
        Vec::new()
    }
}

/// The UUTL record's payload: its four words, little-endian (as `EESimCaptureRecord::U32` wrote them).
fn record(a: u32, b: u32, c: u32, d: u32) -> Vec<u8> {
    [a, b, c, d].iter().flat_map(|w| w.to_le_bytes()).collect()
}

#[cfg(test)]
#[test]
fn the_record_is_four_little_endian_words_under_uutl() {
    assert_eq!(UUTL, 0x4c54_5555);
    assert_eq!(record(1, 0x0302, 4, 0x0807_0605), vec![1, 0, 0, 0, 2, 3, 0, 0, 4, 0, 0, 0, 5, 6, 7, 8]);
}

#[cfg(test)]
#[derive(Debug, Default)]
pub(super) struct TestHost {
    active: bool,
    records: std::cell::RefCell<Vec<[u32; 4]>>,
}

/// UUTL hashes the output point even if a failed search leaves it unchanged.
/// Preserve that history in this world's diagnostics. The search works on a
/// local point, so a nested search cannot disturb the outer one.
pub(super) fn gather_spot(history: &Cell<[f32; 3]>, search: impl FnOnce(&mut [f32; 3]) -> bool) -> bool {
    let mut point = history.get();
    let found = search(&mut point);
    history.set(point);
    found
}

/// One utility call. It records if it is the outermost one and the capture runs, and ends when dropped.
pub(crate) struct Note<'w>(Option<(&'w crate::World, Call)>);

/// A noted call that edits the World. It is resumed to note its results, and is left out if it is dropped instead.
#[must_use]
pub(crate) struct OpenNote(Option<Call>);

pub(super) fn angle_from_north(world: &crate::World, from: [f32; 3], to: [f32; 3]) -> f32 {
    let n = Note::begin(world, 56);
    n.p(from).p(to);
    let r = super::uu_world::angle_from_north(from, to);
    n.f(r);
    r
}

impl OpenNote {
    pub(crate) fn on(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn resume(self, world: &crate::World) -> Note<'_> {
        Note(self.0.map(|call| (world, call)))
    }
}

impl<'w> Note<'w> {
    pub(crate) fn begin(world: &'w crate::World, kind: u32) -> Self {
        let call = recording(world).then(|| world.unit_diagnostics.utilities.enter()).flatten();
        let note = Note(call.map(|call| (world, call)));
        note.i(i64::from(kind));
        note
    }

    /// Keep the call open across an edit of its World.
    pub(crate) fn pause(mut self) -> OpenNote {
        OpenNote(self.0.take().map(|(_, call)| call))
    }

    /// Whether this note records (its inputs are worth reading).
    pub(crate) fn on(&self) -> bool {
        self.0.is_some()
    }
    /// A word (a C++ `long`'s low 32 bits).
    pub(crate) fn i(&self, value: i64) -> &Self {
        if let Some((world, call)) = &self.0 {
            world.unit_diagnostics.utilities.push(call, value as u32);
        }
        self
    }
    /// A bool.
    pub(crate) fn b(&self, value: bool) -> &Self {
        self.i(i64::from(value))
    }
    /// A float's bits.
    pub(crate) fn f(&self, value: f32) -> &Self {
        self.i(i64::from(value.to_bits()))
    }
    /// A point's three floats.
    pub(crate) fn p(&self, p: [f32; 3]) -> &Self {
        self.f(p[0]).f(p[1]).f(p[2])
    }
    /// A matrix's sixteen floats, row by row.
    pub(crate) fn m(&self, m: &[[f32; 4]; 4]) -> &Self {
        for row in m {
            for v in row {
                self.f(*v);
            }
        }
        self
    }
    /// A tile list: its length, then its pairs.
    pub(crate) fn t(&self, tiles: &[Tile]) -> &Self {
        self.i(tiles.len() as i64);
        for t in tiles {
            self.i(i64::from(t[0])).i(i64::from(t[1]));
        }
        self
    }
    /// A point list: its length, then its points.
    pub(crate) fn ps(&self, points: &[[f32; 3]]) -> &Self {
        self.i(points.len() as i64);
        for p in points {
            self.p(*p);
        }
        self
    }
    /// A unit by id (-2: none).
    #[cfg(test)]
    pub(crate) fn u(&self, unit: Option<UnitHandle>) -> &Self {
        if self.on() {
            self.i(unit_id(unit));
        }
        self
    }
    /// Already resolved units in original traversal order.
    pub(crate) fn ids(&self, ids: impl ExactSizeIterator<Item = u32>) -> &Self {
        if self.on() {
            self.i(ids.len() as i64);
            for id in ids {
                self.i(i64::from(id));
            }
        }
        self
    }

    /// Encode the original prefix, count and full output in word order.
    pub(super) fn appended(&self, ids: Vec<u32>, before: usize, count: i32) {
        if !self.on() {
            return;
        }
        self.ids(ids[..before].iter().copied()).i(count.into()).ids(ids.into_iter());
    }

    /// A player by id (-2: none).
    #[cfg(test)]
    pub(crate) fn pl(&self, player: Option<PlayerHandle>) -> &Self {
        if self.on() {
            self.i(player_id(player));
        }
        self
    }
    /// A class by unit type (-2: none).
    #[cfg(test)]
    pub(crate) fn c(&self, class: crate::ids::UnitClassHandle) -> &Self {
        if self.on() {
            self.i(class_type(class));
        }
        self
    }
    /// Record columns in order, closing each tile list with -3. A zero
    /// width has no recorded tiles even when placement visits the origin.
    pub(crate) fn foot(&self, square: TileSquare) -> &Self {
        if let Some((world, _)) = self.0.as_ref().filter(|_| square.side > 0) {
            let [x, y] = square.origin.map(i64::from);
            let size = i64::from(square.side);
            let map = crate::units::rec::MapSource::Published.select(world);
            for tx in x..x + size {
                for ty in y..y + size {
                    if let Some(tile) = map.and_then(|map| map.tile(tx, ty)) {
                        for unit in crate::world::TileView::from_tile(tile).units_in(world) {
                            self.i(unit.map_or(-2, |u| i64::from(u.id())));
                        }
                    }
                    self.i(-3);
                }
            }
        }
        self
    }
}

impl Drop for Note<'_> {
    fn drop(&mut self) {
        let Some((world, call)) = self.0.take() else { return };
        let recording = &world.shared.recording;
        let tick = recording.unit_step.sample();
        let output = world.unit_diagnostics.utilities.finish(call, tick, &[]);
        if let Some((previous, calls, digest)) = output.record {
            let [low, high] = [digest as u32, (digest >> 32) as u32];
            #[cfg(test)]
            world.unit_diagnostics.utility_host.records.borrow_mut().push([previous, calls, low, high]);
            recording.commit(UUTL, &record(previous, calls, low, high));
        }
        if let Some(counts) = output.counts {
            let mut line = format!("EE-UU-COUNT {tick}");
            for k in &counts[1..] {
                line.push_str(&format!(" {k}"));
            }
            eprintln!("{line}");
        }
    }
}

/// A utility's write, noted in the open call, whichever utility that is.
pub(super) fn event(world: &crate::World, words: [i32; 3]) {
    world.unit_diagnostics.utilities.event(&words.map(|word| word as u32));
}

/// A missing handle uses the low word of -2, including null list nodes.
#[cfg_attr(test, allow(dead_code))]
pub(crate) fn unit_id_in(w: &crate::World, unit: Option<UnitHandle>) -> i64 {
    super::rec::unit_in(w, unit).map_or(-2, |record| i64::from(record.rts.unit_id))
}

pub(super) fn unit_ids_in(world: &crate::World, units: &[UnitHandle]) -> Vec<u32> {
    units.iter().map(|&u| unit_id_in(world, Some(u)) as u32).collect()
}

// the unit tests' world: handles are ids, every tile empty
#[cfg(test)]
fn unit_id(unit: Option<UnitHandle>) -> i64 {
    if unit.is_none() {
        -2
    } else {
        UnitHandle::opt_u64(unit) as i64
    }
}
#[cfg(test)]
fn player_id(player: Option<PlayerHandle>) -> i64 {
    player.map_or(-2, |player| player.raw_u64() as i64)
}
#[cfg(test)]
fn class_type(class: crate::ids::UnitClassHandle) -> i64 {
    class.raw_u64() as i64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_recording_keeps_only_the_last_visible_step() {
        let mut world = crate::World::new();
        assert!(!Note::begin(&world, 31).on());
        let recording = world.shared.recording.clone();
        let clock = std::sync::Arc::downgrade(&world.shared.clock);
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            num_ticks_done: 41,
            ..world.saved_physics()
        });
        assert_eq!(recording.unit_step.sample(), 0);
        world.publish_clock();
        assert_eq!(recording.unit_step.sample(), 41);
        world.finish_physics_tick(0);
        assert_eq!(recording.unit_step.sample(), 42);
        world.retire_clock();
        assert_eq!(recording.unit_step.sample(), 0);
        world.set_standalone_rate(2, 1.);
        world.retire_clock();
        assert_eq!(recording.unit_step.sample(), 42);
        drop(world);
        assert!(clock.upgrade().is_none());
        assert_eq!(recording.unit_step.sample(), 42);
    }

    #[test]
    fn restored_step_is_visible_before_the_first_note_and_wraps_on_completion() {
        let mut source = crate::World::new();
        source.set_standalone_rate(2, 1.);
        source.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            num_ticks_done: u32::MAX,
            ..source.saved_physics()
        });
        let bytes = source.checkpoint_clock().unwrap();
        let mut restored = crate::World::new();
        restored.restore_clock(&bytes).unwrap();
        assert_eq!(restored.shared.recording.unit_step.sample(), u32::MAX);
        restored.finish_physics_tick(0);
        assert_eq!(restored.shared.recording.unit_step.sample(), 0);
        assert_eq!(source.shared.recording.unit_step.sample(), u32::MAX);
    }

    #[test]
    fn an_open_call_spans_edits_and_a_new_game_replaces_it() {
        let mut world = crate::World::new();
        assert!(!Note::begin(&world, 8).on());
        world.unit_diagnostics.utility_host.active = true;
        let outer = Note::begin(&world, 8).pause();
        assert!(outer.on());
        assert!(!Note::begin(&world, 8).on());
        world.clear();
        world.unit_diagnostics.utility_host.active = true;
        let next = Note::begin(&world, 8).pause();
        assert!(next.on());
        drop(outer.resume(&world));
        assert!(!Note::begin(&world, 8).on());
        drop(next.resume(&world));
        assert!(Note::begin(&world, 8).on());
    }

    fn fnv(words: &[u32]) -> u64 {
        let mut d = FNV_OFFSET;
        for w in words {
            for b in w.to_le_bytes() {
                d ^= u64::from(b);
                d = d.wrapping_mul(FNV_PRIME);
            }
        }
        d
    }

    fn noted_world(tick: u32) -> crate::World {
        let mut world = crate::World::new();
        world.unit_diagnostics.utility_host.active = true;
        set_tick(&mut world, tick);
        world
    }

    fn set_tick(world: &mut crate::World, tick: u32) {
        world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
            num_ticks_done: tick,
            ..world.saved_physics()
        });
        world.publish_clock();
    }

    fn records(world: &crate::World) -> Vec<[u32; 4]> {
        world.unit_diagnostics.utility_host.records.borrow().clone()
    }

    #[test]
    fn capture_ids_use_the_borrowed_world_and_preserve_nulls() {
        let mut world = crate::World::new();
        let player = world.register_unplaced_player(Box::default());
        assert!(noted_units(&world, &[UnitHandle::fixture(1)]).is_empty());
        assert_eq!(noted_player(&world, Some(player)), -2);
        world.unit_diagnostics.utility_host.active = true;
        assert_eq!(noted_pieces(&world, &[None, None]), [(-2_i32) as u32; 2]);
        assert_eq!(noted_unit(&world, None), -2);
        assert_eq!(noted_player(&world, Some(player)), i64::from(world.player_by_handle(player).unwrap().raw_id()));
        assert_eq!(noted_player(&noted_world(0), Some(player)), -2);
    }

    #[test]
    fn equal_sides_do_not_change_the_shape_of_a_recorded_ring() {
        let mut world = noted_world(8);
        let square = TileFootprint::square([2, 7], 3);
        let rectangle = TileFootprint::rectangle([2, 7], [3, 3]);
        assert_eq!(crate::units::uu_tiles::square_ring(square), crate::units::uu_tiles::square_ring(rectangle));
        for shape in [square, rectangle] {
            for query in [RingQuery::Sides, RingQuery::Corners(256), RingQuery::Block(1)] {
                drop(query.begin(&world, shape));
            }
        }
        set_tick(&mut world, 9);
        drop(Note::begin(&world, 19));
        let digest = fnv(&[
            20, 2, 7, 3, 25, 256, 2, 7, 3, 22, 1, 2, 7, 3, 19, 2, 7, 3, 3, 24, 256, 2, 7, 3, 3, 21, 1, 2, 7, 3, 3,
        ]);
        assert_eq!(records(&world), [[8, 6, digest as u32, (digest >> 32) as u32]]);
    }

    #[test]
    fn directional_notes_keep_signed_coordinates_in_query_order() {
        let mut world = noted_world(18);
        let from = [-3, 7];
        let direction = tile_direction(&world, from, [5, 7]);
        assert_eq!(direction, 6);
        assert_eq!(tile_in_direction(&world, from, direction, 2), [-1, 7]);
        set_tick(&mut world, 19);
        drop(Note::begin(&world, 14));
        let words = [14, -3, 7, 5, 7, 6, 30, -3, 7, 6, 2, -1, 7];
        let digest = fnv(&words.map(|word| word as u32));
        assert_eq!(records(&world), [[18, 2, digest as u32, (digest >> 32) as u32]]);
    }

    #[test]
    fn append_notes_preserve_existing_units_and_missing_ids() {
        let mut world = noted_world(101);
        {
            let n = Note::begin(&world, 40);
            n.i(6).i(2).appended(vec![42, (-2i32) as u32, 4, 42], 2, 2);
        }
        set_tick(&mut world, 102);
        drop(Note::begin(&world, 40));
        let digest = fnv(&[40, 6, 2, 2, 42, (-2i32) as u32, 2, 4, 42, (-2i32) as u32, 4, 42]);
        assert_eq!(records(&world), [[101, 1, digest as u32, (digest >> 32) as u32]]);
    }

    #[test]
    fn a_failed_tree_search_records_the_previous_point_even_after_a_nested_search() {
        let mut world = noted_world(5);
        let gather_spot = |world: &crate::World, search: &dyn Fn(&mut [f32; 3]) -> bool| {
            super::gather_spot(&world.unit_diagnostics.gather_spot, |point| search(point))
        };
        let previous = [1.25, 2.0, 3.5];
        assert!(gather_spot(&world, &|point| {
            *point = previous;
            true
        }));
        assert!(!gather_spot(&world, &|point| {
            let n = Note::begin(&world, 27);
            assert!(gather_spot(&world, &|inner| {
                *inner = [9.0; 3];
                true
            }));
            n.b(false).p(*point);
            false
        }));
        set_tick(&mut world, 6);
        drop(Note::begin(&world, 27));
        let digest = fnv(&[27, 0, 1.25f32.to_bits(), 2.0f32.to_bits(), 3.5f32.to_bits()]);
        assert_eq!(records(&world).last(), Some(&[5, 1, digest as u32, (digest >> 32) as u32]));
        assert!(!gather_spot(&world, &|point| {
            assert_eq!(*point, previous);
            false
        }));
    }

    #[test]
    fn notes_fold_the_outermost_calls_per_tick() {
        let mut world = noted_world(7);
        {
            let n = Note::begin(&world, 8);
            n.i(3).i(-4).u(Some(UnitHandle::fixture(9)));
            {
                let inner = Note::begin(&world, 19);
                assert!(!inner.on(), "a nested note never records");
                inner.i(1);
            }
            event(&world, [1, 2, 3]);
            n.b(true);
        }
        let first = [8u32, 3, (-4i32) as u32, 9, 1, 2, 3, 1];
        {
            let n = Note::begin(&world, 14);
            n.f(1.5)
                .t(&[[1, 2]])
                .ids([(-2i32) as u32, 5].into_iter())
                .pl(None)
                .c(crate::ids::UnitClassHandle::fixture(4));
        }
        {
            // the point, matrix and point-list words, and a footprint's empty tiles (-3 each)
            let n = Note::begin(&world, 14);
            n.p([1.0, 2.0, 3.0])
                .m(&[[0.5; 4]; 4])
                .ps(&[[4.0, 5.0, 6.0]])
                .foot(TileSquare::new([0, 0], 0))
                .foot(TileSquare::new([i32::MAX, 0], 2));
        }
        let mut second = vec![14u32, 1.5f32.to_bits(), 1, 1, 2, 2, (-2i32) as u32, 5, (-2i32) as u32, 4];
        second.extend([14, 1.0f32.to_bits(), 2.0f32.to_bits(), 3.0f32.to_bits()]);
        second.extend([0.5f32.to_bits(); 16]);
        second.extend([1, 4.0f32.to_bits(), 5.0f32.to_bits(), 6.0f32.to_bits()]);
        second.extend([(-3i32) as u32; 4]);
        set_tick(&mut world, 8);
        {
            let _n = Note::begin(&world, 1);
        }
        let recs = records(&world);
        let last = recs.last().copied().expect("tick 7's record written by tick 8's first call");
        let mut both = first.to_vec();
        both.extend_from_slice(&second);
        let mut d = FNV_OFFSET;
        for w in &both {
            for b in w.to_le_bytes() {
                d ^= u64::from(b);
                d = d.wrapping_mul(FNV_PRIME);
            }
        }
        assert_eq!(fnv(&both), d);
        assert_eq!(last, [7, 3, d as u32, (d >> 32) as u32]);
        // a call with the capture off records nothing
        world.unit_diagnostics.utility_host.active = false;
        assert!(!Note::begin(&world, 8).on());
        let mut world = noted_world(9);
        {
            let n = Note::begin(&world, 85);
            assert!(n.on());
            n.i(4);
            let inner = Note::begin(&world, 8);
            assert!(!inner.on());
            event(&world, [1, 2, 3]);
        }
        set_tick(&mut world, 10);
        drop(Note::begin(&world, 1));
        let digest = fnv(&[85, 4, 1, 2, 3]);
        assert_eq!(records(&world).last(), Some(&[9, 1, digest as u32, (digest >> 32) as u32]));
    }
}
