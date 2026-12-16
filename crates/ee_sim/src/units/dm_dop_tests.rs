use super::super::dm_body::{Image, Source, Viewer};
use super::*;
use ee_base::fs::field_io::{BufferIo, END_OF_FILE, FAILED};

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Reference(u64),
    Release(u64),
    Media(u64, bool),
    Change(Links),
    Link(u64, u64),
    Dispose(u64),
}
use Event::*;
const D: u64 = 0x100;
#[derive(Default)]
struct Rec {
    image: Image,
    other: Image,
    log: Vec<Event>,
    unit: u64,
    player: u64,
    valid_id: Option<u32>,
}
impl Rec {
    fn clear(&mut self, d: u64) -> Option<crate::world::unit_class_fields::GraphicObjectHandle> {
        let media = ImageMedia { unit: self.image.unit, model: None };
        let complex = self.image.complex;
        clear(self, d, media, complex)
    }
    fn repair(&mut self, d: u64) -> i64 {
        let image = self.image(d);
        repair_pointers(self, d, SavedImage { unit: image.unit as u32, player: image.player as i32, model: None })
    }
}
impl SaveView for Rec {
    type Tail = crate::units::obj_fields::EeUnitsComplexDopFields;
    fn save_record(&self, d: u64) -> SaveRecord<Self::Tail> {
        let image = self.image(d);
        SaveRecord {
            ids: self.valid_id.map(|id| (id, self.viewer(image.player).id as u32)),
            tail: image.complex.then(Default::default),
        }
    }
}
impl Records for Rec {
    fn seen_by(&self, _: u64, _: u64) -> bool {
        unreachable!()
    }
    fn land_building(&self, _: u64) -> bool {
        unreachable!()
    }
    fn wonder(&self, _: u64) -> bool {
        unreachable!()
    }
    fn foundation(&self, _: u64) -> bool {
        unreachable!()
    }
    fn snapshot_units(&self, _: u64) -> Vec<u64> {
        unreachable!()
    }
    fn tile_at(&self, _: i32, _: i32) -> u64 {
        unreachable!()
    }
    fn image(&self, d: u64) -> Image {
        if d == D {
            self.image
        } else {
            assert_eq!(d, 0x500);
            self.other
        }
    }
    fn source(&self, _: u64) -> Source {
        unreachable!()
    }
    fn viewer(&self, p: u64) -> Viewer {
        assert_eq!(p, self.image.player);
        Viewer { id: 2, ..Default::default() }
    }
    fn player_at(&self, index: i64) -> u64 {
        assert_eq!(index, self.image.player as i32 as i64);
        self.player
    }
    fn slot(&self, _: u64, _: usize) -> Option<u64> {
        unreachable!()
    }
    fn visibility(&self, _: u64, _: i64) -> i64 {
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
    fn dispose(&mut self, d: u64) {
        self.clear(d);
        self.log.push(Dispose(d))
    }
}
impl ImageRecord for Rec {
    fn bind_source(&mut self, image: u64, links: Links) -> (bool, ImageMedia) {
        let linked = self.update(image, links);
        (linked.complex.is_some(), ImageMedia { unit: linked.unit, model: None })
    }
    fn update(&mut self, d: u64, links: Links) -> LinkedImage {
        assert_eq!(d, D);
        self.log.push(Change(links));
        if let Some(u) = links.unit {
            self.image.unit = u
        }
        if let Some(p) = links.player {
            self.image.player = p
        }
        if let Some(t) = links.tile {
            self.image.tile = t
        }
        LinkedImage { unit: self.image.unit, complex: self.image.complex.then(Default::default) }
    }
    fn reference(&mut self, u: u64) {
        self.log.push(Reference(u))
    }
    fn release(&mut self, u: u64) {
        self.log.push(Release(u))
    }
    fn media(&mut self, media: ImageMedia, load: bool) {
        self.log.push(Media(media.unit, load))
    }
    fn restore_source(&mut self, image: u64, id: u32) -> u64 {
        assert_eq!(id, self.image.unit as u32);
        self.update(image, Links { unit: Some(self.unit), ..Default::default() });
        self.unit
    }
    fn restore_viewer(&mut self, image: u64, index: i32, source_found: bool) -> (bool, Image, ImageMedia) {
        let player = self.player_at(i64::from(index));
        self.update(image, Links { player: Some(player), ..Default::default() });
        let linked = source_found && player != 0;
        if linked && !self.image.complex {
            self.log.push(Link(self.image.tile, image));
        }
        (linked, self.image, ImageMedia { unit: self.image.unit, model: None })
    }
}

const RESET: Links = Links { unit: Some(0), player: Some(0), tile: Some(0) };

#[test]
fn clear_unloads_a_simple_doppelgangers_media_then_releases_and_resets() {
    let mut r = Rec::default();
    r.image.unit = 0x200;
    r.clear(D);
    assert_eq!(r.log, [Media(0x200, false), Release(0x200), Change(RESET)]);
    r.log.clear();
    r.image.unit = 0x200;
    r.image.complex = true;
    r.clear(D);
    assert_eq!(r.log, [Release(0x200), Change(RESET)]);
    r.log.clear();
    r.clear(D);
    assert_eq!(r.log, [Change(RESET)]);
}
#[test]
fn initialize_sets_player_unit_media_reference_tile_in_order() {
    let mut r = Rec::default();
    assert!(!initialize(&mut r, D, 0x200, 0x300, 0x400));
    assert_eq!(
        r.log,
        [
            Change(Links { player: Some(0x300), unit: Some(0x200), tile: None }),
            Media(0x200, true),
            Reference(0x200),
            Change(Links { tile: Some(0x400), ..Default::default() })
        ]
    );
}
#[test]
fn copy_keeps_target_kind_but_rechecks_source_after_reference() {
    use crate::units::dop_records::{NewImage, RecordUpdate};
    let mut world = crate::World::new();
    let mut map = Box::new(crate::world::Map::new(1.0));
    map.reserve_tiles(1);
    let (_, tile) = map.take_next_tile(0.0).unwrap();
    world.install_map(map);
    let target = NewImage::Saved(true).apply(&mut world, 0).id;
    let other = NewImage::Saved(false).apply(&mut world, 0).id;
    Links { unit: Some(0x200), ..Default::default() }.apply(&mut world, other);
    let (complex, unit) = BeginCopy { other, player: 0x300 }.apply(&mut world, target);
    assert!(complex);
    assert_eq!(unit, 0x200);
    assert_eq!(world.image(target).player, 0x300);
    Links { unit: Some(0x400), tile: Some(tile), player: None }.apply(&mut world, other);
    let (complex, media) = CopyLinks(other).apply(&mut world, target);
    assert!(complex);
    assert_eq!(media.unit, 0x400);
    assert_eq!(world.image(target).tile, tile);
}

#[test]
fn load_keeps_the_ids_and_returns_the_second_read() {
    let mut world = crate::World::new();
    let image = world.register_doppelganger(Default::default());
    let mut file = BufferIo::reader(17u32.to_le_bytes().to_vec());
    let (status, links) = load(&mut world, image.to_raw(), &mut file);
    assert_eq!(status, END_OF_FILE);
    assert_eq!(links.unit, 17);
    assert_eq!(world.doppelganger(image).unwrap().base.mPlayer.raw(), 0);
}
#[test]
fn repair_pointers_puts_a_found_simple_doppelganger_back_on_its_tile() {
    let mut r = Rec { unit: 0x200, player: 0x300, ..Default::default() };
    r.image.tile = 0x400;
    assert_eq!(r.repair(D), 0);
    assert_eq!(
        r.log,
        [
            Change(Links { unit: Some(0x200), ..Default::default() }),
            Reference(0x200),
            Change(Links { player: Some(0x300), ..Default::default() }),
            Link(0x400, D),
            Media(0x200, true)
        ]
    );
}
#[test]
fn repair_pointers_frees_a_simple_one_whose_unit_is_gone_and_fails_a_complex_one() {
    let mut r = Rec { player: 0x300, ..Default::default() };
    assert_eq!(r.repair(D), 0);
    assert!(r.log.ends_with(&[Change(RESET), Dispose(D)]));
    assert!(!r.log.iter().any(|e| matches!(e, Media(..))));
    let mut r = Rec { unit: 0x200, ..Default::default() };
    r.image.complex = true;
    assert_eq!(r.repair(D), 9);
    assert!(!r.log.contains(&Dispose(D)));
}
#[test]
fn missing_viewer_balances_media_and_reference_before_disposal() {
    let mut r = Rec { unit: 0x200, ..Default::default() };
    assert_eq!(r.repair(D), 0);
    assert_eq!(r.log[1], Reference(0x200));
    assert!(r.log.ends_with(&[Media(0x200, true), Media(0x200, false), Release(0x200), Change(RESET), Dispose(D)]));
}
#[test]
fn save_writes_flag_unit_and_player_while_each_succeeds() {
    let mut r = Rec { valid_id: Some(42), image: Image { complex: true, ..Default::default() }, ..Default::default() };
    let bytes = [1, 42, 0, 0, 0, 2, 0, 0, 0];
    for write_limit in [0, 1, 5] {
        let mut file = BufferIo { write_limit, ..BufferIo::writer() };
        assert_eq!(save(r.save_record(D), &mut file), Err(FAILED));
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
    let (status, after) = load(&mut world, id.to_raw(), &mut BufferIo::reader(17u32.to_le_bytes().to_vec()));
    assert_eq!(status, END_OF_FILE);
    assert_eq!(after.unit, 17);
    assert_eq!(after.complex.unwrap().mFrame, 112);
    let mut r = Rec::default();
    r.image.complex = true;
    assert!(r.clear(D).unwrap().is_null());
    r.image.complex = false;
    assert!(r.clear(D).is_none());
}
