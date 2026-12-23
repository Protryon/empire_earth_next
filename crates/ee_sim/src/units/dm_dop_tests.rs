use super::super::dm_body::{Image, Records, Source, Viewer};
use super::*;
use ee_base::fs::field_io::BufferIo;
use ee_base::fs::Error;

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Reference(UnitHandle),
    Change(Links),
    Link(Option<TileHandle>, DoppelgangerId),
    Dispose(DoppelgangerId),
}
use Event::*;
const D: DoppelgangerId = DoppelgangerId::from_parts(0x100, 1);
const UNIT: Option<UnitHandle> = Some(UnitHandle::fixture(0x200));
const PLAYER: Option<PlayerHandle> = Some(PlayerHandle::fixture(0x300));
const TILE: Option<TileHandle> = Some(TileHandle::fixture(0x400));
#[derive(Default)]
struct Rec {
    image: Image,
    log: Vec<Event>,
    unit: Option<UnitHandle>,
    player: Option<PlayerHandle>,
    valid_id: Option<u32>,
}
impl Rec {
    fn repair(&mut self, d: DoppelgangerId, sim_world: &mut crate::World) -> i64 {
        let (linked, image) = self.restore_links(d);
        repair_pointers(self, d, RestoredImage { linked, complex: image.complex }, sim_world)
    }
}
impl SaveView for Rec {
    type Tail = crate::units::obj_fields::EeUnitsComplexDopFields;
    fn save_record(&self, d: DoppelgangerId) -> SaveRecord<Self::Tail> {
        let image = self.image(d);
        SaveRecord {
            ids: self.valid_id.map(|id| (id, self.viewer(image.player).id as u32)),
            tail: image.complex.then(Default::default),
        }
    }
}
impl Records for Rec {
    fn seen_by(&self, _: UnitHandle, _: Option<PlayerHandle>) -> bool {
        unreachable!()
    }
    fn land_building(&self, _: UnitHandle) -> bool {
        unreachable!()
    }
    fn wonder(&self, _: UnitHandle) -> bool {
        unreachable!()
    }
    fn foundation(&self, _: UnitHandle) -> bool {
        unreachable!()
    }
    fn snapshot_units(&self, _: TileHandle) -> Vec<UnitHandle> {
        unreachable!()
    }
    fn tile_at(&self, _: i32, _: i32) -> Option<TileHandle> {
        unreachable!()
    }
    fn image(&self, d: DoppelgangerId) -> Image {
        assert_eq!(d, D);
        self.image
    }
    fn source(&self, _: UnitHandle) -> Source {
        unreachable!()
    }
    fn viewer(&self, p: Option<PlayerHandle>) -> Viewer {
        assert_eq!(p, self.image.player);
        Viewer { id: 2, ..Default::default() }
    }
    fn player_at(&self, _: i64) -> Option<PlayerHandle> {
        unreachable!()
    }
    fn slot(&self, _: TileHandle, _: usize) -> Option<DoppelgangerId> {
        unreachable!()
    }
    fn visibility(&self, _: TileHandle, _: i64) -> i64 {
        unreachable!()
    }
    fn map_size(&self) -> i64 {
        unreachable!()
    }
}
impl DmHost for Rec {
    type View = Self;
    fn read<R>(&self, f: impl FnOnce(&Self) -> R) -> R {
        f(self)
    }
    fn dispose(&mut self, d: DoppelgangerId, _sim_world: &mut crate::World) {
        self.log.push(Dispose(d))
    }
}
impl Rec {
    fn update(&mut self, d: DoppelgangerId, links: Links) {
        assert_eq!(d, D);
        self.log.push(Change(links));
        if let Some(u) = links.unit {
            self.image.unit = u.live()
        }
        if let Some(p) = links.player {
            self.image.player = p.live()
        }
        if let Some(t) = links.tile {
            self.image.tile = t
        }
    }
}
impl Rec {
    fn restore_links(&mut self, image: DoppelgangerId) -> (bool, Image) {
        self.update(image, Links { unit: Some(ImageLink::to(self.unit)), ..Default::default() });
        self.log.extend(self.unit.map(Reference));
        self.update(image, Links { player: Some(ImageLink::to(self.player)), ..Default::default() });
        let linked = self.unit.is_some() && self.player.is_some();
        if linked && !self.image.complex {
            self.log.push(Link(self.image.tile, image));
        }
        (linked, self.image)
    }
}

#[test]
fn load_keeps_the_ids_and_returns_the_second_read() {
    let mut world = crate::World::new();
    let image = world.register_doppelganger(Default::default());
    let mut file = BufferIo::reader(17u32.to_le_bytes().to_vec());
    let (status, _) = load(&mut world, image, &mut file);
    assert_eq!(status, Err(Error::EndOfFile));
    let base = &world.doppelganger(image).unwrap().base;
    assert_eq!((base.mUnit, base.mPlayer), (ImageLink::Saved(17), ImageLink::Saved(0)));
}
#[test]
fn repair_pointers_puts_a_found_simple_doppelganger_back_on_its_tile() {
    let sim_world = &mut crate::World::new();
    let mut r = Rec { unit: UNIT, player: PLAYER, ..Default::default() };
    r.image.tile = TILE;
    assert_eq!(r.repair(D, sim_world), 0);
    assert_eq!(
        r.log,
        [
            Change(Links { unit: Some(ImageLink::to(UNIT)), ..Default::default() }),
            Reference(UNIT.unwrap()),
            Change(Links { player: Some(ImageLink::to(PLAYER)), ..Default::default() }),
            Link(TILE, D),
        ]
    );
}
#[test]
fn repair_pointers_frees_a_simple_one_whose_unit_is_gone_and_fails_a_complex_one() {
    let sim_world = &mut crate::World::new();
    let mut r = Rec { player: PLAYER, ..Default::default() };
    assert_eq!(r.repair(D, sim_world), 0);
    assert!(r.log.ends_with(&[Dispose(D)]));
    let mut r = Rec { unit: UNIT, ..Default::default() };
    r.image.complex = true;
    assert_eq!(r.repair(D, sim_world), 9);
    assert!(!r.log.contains(&Dispose(D)));
}
#[test]
fn a_missing_viewer_disposes_of_the_image() {
    let sim_world = &mut crate::World::new();
    let mut r = Rec { unit: UNIT, ..Default::default() };
    assert_eq!(r.repair(D, sim_world), 0);
    assert_eq!(r.log[1], Reference(UNIT.unwrap()));
    assert!(r.log.ends_with(&[Dispose(D)]));
}
#[test]
fn save_writes_flag_unit_and_player_while_each_succeeds() {
    let mut r = Rec { valid_id: Some(42), image: Image { complex: true, ..Default::default() }, ..Default::default() };
    let bytes = [1, 42, 0, 0, 0, 2, 0, 0, 0];
    for write_limit in [0, 1, 5] {
        let mut file = BufferIo { write_limit, ..BufferIo::writer() };
        assert_eq!(save(r.save_record(D), &mut file), Err(Error::Failed));
        assert_eq!(file.bytes, bytes[..write_limit]);
    }
    let snapshot = r.save_record(D);
    r.valid_id = None;
    let mut file = BufferIo::writer();
    assert_eq!(save(r.save_record(D), &mut file), Ok(Some(Default::default())));
    r.image.complex = false;
    assert_eq!(save(r.save_record(D), &mut file), Ok(None));
    assert!(file.bytes.is_empty());
    assert_eq!(save(snapshot, &mut file), Ok(Some(Default::default())));
    assert_eq!(file.bytes, bytes);
}

#[test]
fn linked_complex_images_preserve_the_model_tail_through_load_and_clear() {
    let mut world = crate::World::new();
    let id = world.register_doppelganger(Default::default());
    let image = world.doppelganger_mut(id).unwrap();
    image.base.mIsComplex = true;
    image.complex.mFrame = 112;
    let (status, tail) = load(&mut world, id, &mut BufferIo::reader(17u32.to_le_bytes().to_vec()));
    assert_eq!(status, Err(Error::EndOfFile));
    assert_eq!(world.doppelganger(id).unwrap().base.mUnit, ImageLink::Saved(17));
    assert_eq!(tail.unwrap().mFrame, 112);
    use crate::units::dop_records::RecordUpdate;
    let clear = || Links { unit: Some(ImageLink::None), player: Some(ImageLink::None), tile: Some(None) };
    assert_eq!(clear().apply(&mut world, id).unwrap().mFrame, 112);
    world.doppelganger_mut(id).unwrap().base.mIsComplex = false;
    assert!(clear().apply(&mut world, id).is_none());
}
