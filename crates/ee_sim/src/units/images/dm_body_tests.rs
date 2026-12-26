use super::publication::ImageStore;
use super::*;
use crate::units::obj_fields::ImageLink;
use ee_base::fs::field_io::BufferIo;
use ee_data::known;
use std::collections::BTreeMap;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    New(bool),
    Dispose(DoppelgangerId, bool),
}
#[derive(Default)]
struct World {
    units: BTreeMap<TileHandle, Vec<UnitHandle>>,
    sources: BTreeMap<UnitHandle, Source>,
    reads: std::cell::Cell<usize>,
    scopes: std::cell::Cell<usize>,
    log: Vec<Event>,
    added: Vec<(DoppelgangerId, UnitHandle, bool)>,
    removed: Vec<(DoppelgangerId, [i32; 2], bool)>,
    tiles: BTreeMap<TileHandle, Vec<DoppelgangerId>>,
    dops: BTreeMap<DoppelgangerId, Image>,
    viewer: Viewer,
    visible: Option<(TileHandle, i64)>,
    next: u32,
    size: i64,
    wonder: bool,
}
/// tile (x, y)'s handle
fn tile(x: i64, y: i64) -> TileHandle {
    TileHandle::fixture(1000 + (x as usize) * 100 + y as usize)
}
fn image(number: u32) -> DoppelgangerId {
    DoppelgangerId::from_parts(number, 1)
}
fn unit(number: usize) -> UnitHandle {
    UnitHandle::fixture(number)
}

impl ImageManager for World {
    fn publish(&mut self, mut walk: ImageWalk, sim_world: &mut crate::World) {
        let mut step = PublicationStep::Create;
        loop {
            self.scopes.set(self.scopes.get() + 1);
            let Some(event) = walk.advance(self, step) else { break };
            step = walk.resume(self, event, sim_world);
        }
    }
    fn remove_image(
        &mut self,
        image: DoppelgangerId,
        footprint: Footprint,
        mut next: Removal<'_>,
        sim_world: &mut crate::World,
    ) {
        self.change_tiles(image, footprint);
        self.dispose(image, sim_world);
        next.advance(self);
    }
    fn add_marker(&mut self, image: DoppelgangerId, unit: UnitHandle, wall: bool, _sim_world: &mut crate::World) {
        self.added.push((image, unit, wall));
    }
    fn remove_marker(&mut self, image: DoppelgangerId, at: [i32; 2], wall: bool, _sim_world: &mut crate::World) {
        self.removed.push((image, at, wall));
    }
}
impl ImageStore for World {
    fn change_tiles(&mut self, image: DoppelgangerId, footprint: Footprint) {
        footprint.visit(self.image(image), footprint.origin(self), |x, y| {
            let Some(t) = self.tile_at(x, y) else { return };
            let list = self.tiles.get_mut(&t).unwrap();
            if footprint.add {
                list.push(image)
            } else {
                list.retain(|&v| v != image)
            }
        })
    }
    fn create_image(&mut self, ImageSource { unit, player }: ImageSource) -> DoppelgangerId {
        let info = self.source(unit);
        let complex = info.complex.is_some() || info.size > 1;
        self.log.push(Event::New(complex));
        self.next += 1;
        let d = image(500 + self.next);
        self.dops.insert(d, Image { complex, ..Default::default() });
        let image = self.dops.get_mut(&d).unwrap();
        image.player = player;
        image.unit = Some(unit);
        image.size = self.sources[&unit].size;
        d
    }
}
impl Records for World {
    fn seen_by(&self, unit: UnitHandle, _: Option<PlayerHandle>) -> bool {
        self.visible == self.sources[&unit].tile.map(|tile| (tile, self.viewer.id))
    }
    fn land_building(&self, _: UnitHandle) -> bool {
        false
    }
    fn foundation(&self, _: UnitHandle) -> bool {
        false
    }
    fn wonder(&self, _: UnitHandle) -> bool {
        self.wonder
    }
    fn tile_at(&self, x: i32, y: i32) -> Option<TileHandle> {
        Some(tile(i64::from(x), i64::from(y))).filter(|tile| self.tiles.contains_key(tile))
    }
    fn snapshot_units(&self, tile: TileHandle) -> Vec<UnitHandle> {
        self.units.get(&tile).cloned().unwrap_or_default()
    }
    fn image(&self, d: DoppelgangerId) -> Image {
        self.dops[&d]
    }
    fn source(&self, u: UnitHandle) -> Source {
        self.reads.set(self.reads.get() + 1);
        self.sources.get(&u).copied().unwrap_or_default()
    }
    fn viewer(&self, _: Option<PlayerHandle>) -> Viewer {
        self.viewer
    }
    fn player_at(&self, index: i64) -> Option<PlayerHandle> {
        PLAYER.filter(|_| index == 3)
    }
    fn slot(&self, t: TileHandle, index: usize) -> Option<DoppelgangerId> {
        self.tiles.get(&t)?.get(index).copied()
    }
    fn visibility(&self, t: TileHandle, p: i64) -> i64 {
        if self.visible == Some((t, p)) {
            2
        } else {
            0
        }
    }
    fn map_size(&self) -> i64 {
        self.size
    }
}
impl DmHost for World {
    type View = Self;
    fn read<R>(&self, f: impl FnOnce(&Self) -> R) -> R {
        self.scopes.set(self.scopes.get() + 1);
        f(self)
    }
    fn dispose(&mut self, d: DoppelgangerId, _sim_world: &mut crate::World) {
        self.log.push(Event::Dispose(d, self.dops.remove(&d).unwrap().complex))
    }
}

impl World {
    fn with_tiles(n: i64) -> Self {
        let mut w = World { size: n, ..Default::default() };
        for x in 0..n {
            for y in 0..n {
                w.tiles.insert(tile(x, y), Vec::new());
            }
        }
        w
    }
}
const PLAYER: Option<PlayerHandle> = Some(PlayerHandle::fixture(7));
const TILE: TileHandle = TileHandle::fixture(44);
const OTHER: Option<PlayerHandle> = Some(PlayerHandle::fixture(8));

#[test]
fn a_doppelganger_covers_its_square_and_an_airports_runways() {
    let mut w = World::with_tiles(12);
    w.dops.insert(
        image(600),
        Image { player: PLAYER, unit: Some(unit(40)), kind: known::unit::B_AIRPORT, size: 2, ..Default::default() },
    );
    w.change_tiles(image(600), Footprint::placed(1, 1, true));
    // 2 x 2 at (1, 1), then 3 runway squares up y
    let covered = w.tiles.values().filter(|v| v.contains(&image(600))).count();
    assert_eq!(covered, 16);
    assert!(w.tiles[&tile(2, 8)].contains(&image(600)));
    w.change_tiles(image(600), Footprint { origin: Origin::At(1, 1), runways: true, add: false });
    assert_eq!(w.tiles.values().filter(|v| v.contains(&image(600))).count(), 0);
}

#[test]
fn the_finds_match_player_and_unit() {
    let mut w = World::with_tiles(2);
    w.dops.insert(image(600), Image { player: PLAYER, unit: Some(unit(40)), size: 1, ..Default::default() });
    w.tiles.get_mut(&tile(0, 0)).unwrap().push(image(600));

    assert!(has_doppelganger_of(&w, tile(0, 0), unit(40), 3));
    assert!(!has_doppelganger_of(&w, tile(0, 0), unit(41), 3));
    assert!(has_doppelganger(&w, tile(0, 0), unit(40)));
    assert_eq!(get_doppelganger(&w, tile(0, 0), unit(40), 3), Some(image(600)));
    assert_eq!(get_doppelganger(&w, tile(0, 0), unit(40), 4), None);
}

#[test]
fn a_shown_tile_frees_the_players_doppelgangers_only() {
    let sim_world = &mut crate::World::new();
    let mut w = World::with_tiles(3);
    w.viewer.current = true;
    w.dops.insert(image(600), Image { player: PLAYER, unit: Some(unit(40)), size: 1, ..Default::default() });
    w.dops.insert(
        image(601),
        Image { player: PLAYER, unit: Some(unit(41)), size: 1, complex: true, at: (1, 1), ..Default::default() },
    );
    w.dops.insert(image(602), Image { player: OTHER, unit: Some(unit(42)), size: 1, ..Default::default() });
    w.tiles.get_mut(&tile(1, 1)).unwrap().extend([600, 602, 601].map(image));
    tile_shown(&mut w, tile(1, 1), 1, 1, PLAYER, sim_world);
    assert_eq!(w.tiles[&tile(1, 1)], [image(602)]);
    assert_eq!(w.scopes.get(), 1, "the retirement edit resumes the scan");
    assert_eq!(w.log, [Event::Dispose(image(600), false), Event::Dispose(image(601), true)]);
    assert_eq!(
        w.removed.iter().map(|(d, _, wall)| (*d, *wall)).collect::<Vec<_>>(),
        [(image(600), false), (image(601), false)]
    );
}

#[test]
fn hiding_rechecks_duplicate_units_after_registering_each_image() {
    let sim_world = &mut crate::World::new();
    let mut w = World::with_tiles(3);
    let t = tile(1, 1);
    w.viewer.id = 3;
    w.sources.insert(
        unit(40),
        Source {
            tile: Some(t),
            category: EEUnitCategory::kUnitCategoryResource,
            scaled: true,
            size: 1,
            at: (1, 1),
            ..Default::default()
        },
    );
    w.units.insert(t, vec![unit(40); 2]);
    let hidden = HiddenTile::prepare(&w, t, PLAYER).unwrap();
    assert_eq!(w.scopes.get(), 0);
    hidden.apply(&mut w, sim_world);
    assert_eq!(w.scopes.get(), 1, "no callback between allocation and footprint");
    assert_eq!(w.tiles[&t].len(), 1);
    assert!(HiddenTile::prepare(&w, t, PLAYER).is_none());
}

#[test]
fn unseen_replacement_checks_the_viewer_and_only_reopens_after_disposal() {
    let sim_world = &mut crate::World::new();
    let mut w = World::with_tiles(2);
    let t = tile(1, 1);
    w.sources.insert(
        unit(40),
        Source {
            tile: Some(t),
            player: PLAYER,
            category: EEUnitCategory::kUnitCategoryResource,
            scaled: true,
            size: 1,
            at: (1, 1),
            ..Default::default()
        },
    );
    w.viewer = Viewer { id: 3, current: true, saves: true };
    w.visible = Some((t, 3));
    add_for_unseen_unit(&mut w, unit(40), sim_world);
    assert!(w.log.is_empty());
    assert_eq!(w.scopes.get(), 1);

    w.visible = None;
    w.dops.insert(image(600), Image { player: PLAYER, unit: Some(unit(40)), size: 1, ..Default::default() });
    w.tiles.get_mut(&t).unwrap().push(image(600));
    add_for_unseen_unit(&mut w, unit(40), sim_world);
    assert_eq!(w.log, [Event::Dispose(image(600), false), Event::New(false)]);
    assert_eq!(w.tiles[&t], [image(501)]);
    // Two initial checks, then resume after retirement and the marker callback.
    assert_eq!(w.scopes.get(), 4);
}

#[test]
fn a_hidden_tile_remembers_a_resource_out_of_sight() {
    let sim_world = &mut crate::World::new();
    let unit = unit(40);
    let t = tile(1, 1);
    let mut w = World::with_tiles(3);
    w.viewer.id = 2;
    w.viewer.current = true;
    w.sources.insert(
        unit,
        Source {
            tile: Some(t),
            category: EEUnitCategory::kUnitCategoryResource,
            scaled: true,
            size: 1,
            at: (1, 1),
            ..Default::default()
        },
    );
    w.units.insert(t, vec![unit]);
    tile_hidden(&mut w, t, PLAYER, sim_world);
    assert_eq!(w.tiles[&t].len(), 1);
    let d = w.tiles[&t][0];
    assert_eq!(w.dops[&d].player, PLAYER);
    assert_eq!(w.added, [(d, unit, false)]);
    // seen (visibility 2): nothing
    let mut w2 = World::with_tiles(3);
    w2.viewer.id = 2;
    w2.visible = Some((t, 2));
    w2.units.insert(t, vec![unit]);
    tile_hidden(&mut w2, t, PLAYER, sim_world);
    assert_eq!(w2.reads.get(), 0);
}

#[test]
fn visibility_on_the_last_tile_of_a_footprint_uses_the_same_read_scope() {
    let mut w = World::with_tiles(4);
    w.viewer.id = 2;
    w.sources.insert(unit(40), Source { size: 3, at: (1, 1), ..Default::default() });
    w.visible = Some((tile(3, 3), 2));
    assert!(hidden_carrier(&w, unit(40), PLAYER).is_none());
    assert_eq!(w.scopes.get(), 0);
}

#[test]
fn a_cloaked_or_wonder_unit_is_never_out_of_sight() {
    let unit = unit(40);
    let mut w = World::with_tiles(3);
    w.sources.insert(unit, Source { complex: Some(unit), cloaked: true, ..Default::default() });
    assert!(hidden_carrier(&w, unit, PLAYER).is_none());
    w.sources.get_mut(&unit).unwrap().cloaked = false;
    w.wonder = true;
    assert!(hidden_carrier(&w, unit, PLAYER).is_none());
    w.wonder = false;
    assert!(hidden_carrier(&w, unit, PLAYER).is_some());
    w.sources.get_mut(&unit).unwrap().at = (5, 0);
    assert!(hidden_carrier(&w, unit, PLAYER).is_none());
}

#[test]
fn an_old_record_is_skipped_by_its_eras_reads() {
    let mut world = crate::World::new();
    for minor in [0x18, 0x20, 0x26, 0x27, 0x64, 0x65, 0x80, 0xbc] {
        let mut fields = BufferIo::reader(vec![0; 32]);
        assert_eq!(load(&mut world, &mut fields, SaveVersion::minor(minor), TILE), Ok(None));
        assert_eq!(fields.position, 20 + usize::from(minor <= 0x64) + 8 * usize::from(minor >= 0x27));
        assert!(world.restorables.at(0).is_none());
    }
}

#[test]
fn unregistering_frees_the_players_doppelgangers_everywhere() {
    let sim_world = &mut crate::World::new();
    let mut w = World::with_tiles(2);
    w.dops.insert(image(600), Image { player: PLAYER, unit: Some(unit(40)), size: 1, ..Default::default() });
    w.dops.insert(image(601), Image { player: OTHER, unit: Some(unit(41)), size: 1, ..Default::default() });
    w.tiles.get_mut(&tile(1, 0)).unwrap().extend([600, 601].map(image));
    ImageSweep::prepare(&w, PLAYER).apply(&mut w, sim_world);
    assert_eq!(w.tiles[&tile(1, 0)], [image(601)]);
    assert_eq!(w.log, [Event::Dispose(image(600), false)]);
    assert_eq!(w.scopes.get(), 0);
}

#[test]
fn a_player_replaced_by_a_load_finds_its_images_on_its_own_map() {
    let mut world = crate::World::new();
    let player = world.register_unplaced_player(Box::new(crate::world::Player::new()));
    let image = world.register_doppelganger(Default::default());
    let mut map = |image: Option<DoppelgangerId>| {
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.size = 1;
        map.rts.u19561c = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        if let Some(id) = image {
            map.tile_mut(0, 0).unwrap().add_doppelganger(id);
        }
        world.install_map(map)
    };
    let old = map(Some(image));
    let loaded = map(None);
    world.rts_record.map = Some(old);
    world.set_standalone_rate(20, 1.);
    world.doppelganger_mut(image).unwrap().base.player = crate::units::obj_fields::ImageLink::Live(player);
    let _ = crate::units::ffi::set_clearing_in(&mut world, true);
    let found = ImageSweep::prepare(&world, Some(player)).pending.map(|(image, ..)| image);
    assert_eq!(found, Some(image));
    assert!(world.remove_map(old).is_some());
    assert!(world.map().is_none(), "nothing of the outgoing game touches the loaded map");
    let _ = crate::units::ffi::set_clearing_in(&mut world, false);
    assert_eq!(world.map().unwrap().key(), Some(loaded));
}

#[test]
fn tile_images_queue_in_order_even_when_a_nested_record_is_short() {
    use crate::world::restore::Restorable::Doppelganger;
    let mut world = crate::World::new();
    let mut fields = BufferIo::reader(vec![0, 0x78, 0x56, 0x34, 0xf2, 0xfe, 0xff, 0xff, 0xff, 2, 7, 0, 0, 0]);
    let first = load(&mut world, &mut fields, SaveVersion::minor(280), TILE).unwrap().unwrap();
    let second = load(&mut world, &mut fields, SaveVersion::minor(280), TILE).unwrap().unwrap();
    assert!(load(&mut world, &mut fields, SaveVersion::minor(280), TILE).is_err());
    assert_eq!(fields.position, 14);
    assert_eq!(world.restorables.at(0), Some(Doppelganger(first)));
    assert_eq!(world.restorables.at(1), Some(Doppelganger(second)));
    assert!(world.restorables.at(2).is_none());
    let a = world.doppelganger(first).unwrap();
    let b = world.doppelganger(second).unwrap();
    assert!(!a.base.is_complex && b.base.is_complex);
    assert_eq!((a.base.unit, a.base.player), (ImageLink::Saved(0xf2345678), ImageLink::Saved(-2i32 as u32)));
    assert_eq!((b.base.unit, b.base.player), (ImageLink::Saved(7), ImageLink::Saved(0)));
    assert_eq!(b.complex.tile_x, -10000);
}

#[test]
fn a_file_that_ends_stops_before_allocating() {
    use ee_base::fs::{spec::MemoryFile, GameFile, MemoryBuffer};
    let mut world = crate::World::new();
    let mut empty = MemoryFile::new(MemoryBuffer::new(16, true, 1));
    load_tile(&mut world, GameFile::of_memory(&mut empty), SaveVersion::new(1, 0), TILE, u32::MAX);
    assert!(world.restorables.at(0).is_none());
    // an old record's fields, too
    load_tile(&mut world, GameFile::of_memory(&mut empty), SaveVersion::minor(128), TILE, u32::MAX);
}

#[test]
fn runway_footprints_follow_facing_in_base_then_runway_order() {
    let footprint = Footprint { origin: Origin::At(9, 10), runways: true, add: true };
    for (facing, (dx, dy)) in [(0, (0, 1)), (1, (0, -1)), (2, (1, 0)), (3, (-1, 0))] {
        let image = Image { facing, size: 2, ..Default::default() };
        let mut seen = Vec::new();
        footprint.visit(image, (9, 10), |x, y| seen.push((x, y)));
        assert_eq!(seen.len(), 16);
        for (k, square) in seen.as_chunks::<4>().0.iter().enumerate() {
            let x = 9 + dx * 2 * k as i32;
            let y = 10 + dy * 2 * k as i32;
            assert_eq!(*square, [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)]);
        }
    }
}

#[test]
fn unregister_skips_empty_tiles_and_rechecks_a_shifted_owner_image() {
    let sim_world = &mut crate::World::new();
    let mut w = World::with_tiles(5);
    w.viewer.current = true;
    let t = tile(2, 3);
    for (handle, player, owner) in [(1, OTHER, OTHER), (2, PLAYER, OTHER), (3, OTHER, PLAYER)] {
        w.dops.insert(image(handle), Image { player, owner, tile: Some(t), size: 1, ..Default::default() });
        w.tiles.get_mut(&t).unwrap().push(image(handle));
    }
    ImageSweep::prepare(&w, PLAYER).apply(&mut w, sim_world);
    assert_eq!(w.tiles[&t], [image(1)]);
    assert_eq!(w.log, [Event::Dispose(image(2), false), Event::Dispose(image(3), false)]);
    assert_eq!(w.removed, [(image(2), [2, 3], false)]);
    assert_eq!(w.scopes.get(), 0);
}

#[test]
fn one_tile_load_registers_both_images_on_the_supplied_world() {
    use crate::world::restore::Restorable;
    use ee_base::fs::{spec::MemoryFile, GameFile, MemoryBuffer};
    let data = [0, 17, 0, 0, 0, 3, 0, 0, 0, 0, 41, 0, 0, 0, 2, 0, 0, 0];
    let mut file = MemoryFile::new(MemoryBuffer::over(Box::new(data), 64, false));
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    world.name_map(&mut map);
    map.reserve_tiles(1);
    let (index, tile) = map.take_next_tile(0.).unwrap();
    world.install_map(map);
    load_tile(&mut world, GameFile::of_memory(&mut file), SaveVersion::minor(280), tile.unwrap(), 2);
    assert_eq!(file.state().position(), 18);
    for (i, expected) in [(0, (17, 3)), (1, (41, 2))] {
        let Some(Restorable::Doppelganger(id)) = world.restorables.at(i) else { panic!("missing saved image") };
        let image = &world.doppelganger(id).unwrap().base;
        assert_eq!(image.tile, Some(index));
        assert_eq!((image.unit.saved(), image.player.saved()), expected);
        // The file's numbers name nobody until the repair.
        let shown = world.image(id);
        assert_eq!((shown.unit, shown.player), (None, None));
    }
}
