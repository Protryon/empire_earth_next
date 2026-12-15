//! `EEDoppelgangerManager`'s bodies (the units' lane, round 7; were EEDoppelgangerManager.cpp): the saved record's
//! `Load`, `Free`, the doppelganger finds, `AddToTiles` / `RemoveFromTiles`, `TileHidden`, `IsOutOfSight`,
//! `AddForUnseenUnit`, `TileShown`, `UnregisterPlayer`.
//! The manager preserves traversal order as tiles gain or lose images.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

/// `kUnitTypePathPoint`, `kUnitTypeWaypoint`, `kUnitTypeAirport`
const UNIT_TYPE_PATH_POINT: i64 = 0xdf;
const UNIT_TYPE_WAYPOINT: i64 = 0x104;
const UNIT_TYPE_AIRPORT: i64 = 0x42;
/// `kUnitCategoryResource`, `kUnitCategoryAmbient`
const CATEGORY_RESOURCE: i64 = 1;
const CATEGORY_AMBIENT: i64 = 0;
/// `kUnitFamilyFish`
const FAMILY_FISH: i64 = 0x12;
/// a tile out of a player's sight (`GetVisibility` at most this)
const OUT_OF_SIGHT: i64 = 1;

#[derive(Default, Clone, Copy)]
pub struct Image {
    pub unit: u64,
    pub player: u64,
    pub tile: u64,
    pub complex: bool,
    pub at: (i64, i64),
    pub size: i64,
    pub kind: i64,
    pub facing: i64,
    pub owner: u64,
}
#[derive(Default, Clone, Copy)]
pub struct Source {
    pub tile: u64,
    pub player: u64,
    pub complex: u64,
    pub previous: u64,
    pub next: u64,
    pub at: (i64, i64),
    pub size: i64,
    pub kind: i64,
    pub category: i64,
    pub family: i64,
    pub transient: bool,
    pub scaled: bool,
    pub alive: bool,
    pub cloaked: bool,
    pub cloakable: bool,
}
#[derive(Default, Clone, Copy)]
pub struct Viewer {
    pub id: i64,
    pub current: bool,
    pub saves: bool,
}

/// Immutable views are scoped to one query. In particular, drop the read
/// guard before updating the minimap, referencing a unit or loading media.
pub trait Records {
    fn image(&self, image: u64) -> Image;
    fn source(&self, unit: u64) -> Source;
    fn viewer(&self, player: u64) -> Viewer;
    fn player_at(&self, index: i64) -> u64;
    fn slot(&self, tile: u64, index: usize) -> Option<u64>;
    fn visibility(&self, tile: u64, player: i64) -> i64;
    fn map_size(&self) -> i64;
    fn snapshot_units(&self, tile: u64) -> Vec<u64>;
    fn tile_at(&self, x: i32, y: i32) -> u64;
}

pub trait DmHost {
    type View: Records;
    fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R;
    fn set_file(&mut self, file: u64) -> i64;
    fn read_value(&mut self) -> u32;
    fn read_coordinate(&mut self) -> (i64, i32);
    fn link(&mut self, tile: u64, image: u64, add: bool);
    fn dispose(&mut self, image: u64);
}

pub trait ImageManager: DmHost {
    fn read_flag(&mut self) -> (i64, bool);
    fn allocate(&mut self, complex: bool) -> u64;
    fn queue_repair(&mut self, image: u64, tile: u64);
    fn map_tile(&mut self, x: i32, y: i32) -> u64;
    fn create_image(&mut self, source: ImageSource) -> u64;
    fn load_image(&mut self, image: u64, version: (i64, i64));
    fn add_marker(&mut self, image: u64, unit: u64, wall: bool);
    fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool);
    fn land_building(&self, unit: u64) -> bool;
    fn foundation(&self, complex: u64) -> bool;
    fn wonder(&self, unit: u64) -> bool;
    fn seen_by(&self, unit: u64, player: u64) -> bool;
}
pub struct ImageSource {
    pub unit: u64,
    pub player: u64,
}

/// Legacy records are skipped. Modern ones are registered for repair even
/// when the nested image load itself could not finish.
pub fn load<H: ImageManager + ?Sized>(h: &mut H, file: u64, major: i64, minor: i64, tile: u64) -> u64 {
    if h.set_file(file) != 0 {
        return 0;
    }
    if major == 0 && minor < 0xbd {
        h.read_value();
        for _ in 0..3 {
            h.read_coordinate();
        }
        h.read_value();
        if minor <= 0x64 {
            h.read_flag();
        }
        if minor >= 0x27 {
            h.read_value();
            h.read_value();
        }
        return 0;
    }
    let (status, complex) = h.read_flag();
    if status != 0 {
        return 0;
    }
    let d = h.allocate(complex);
    h.load_image(d, (major, minor));
    h.queue_repair(d, tile);
    d
}

/// `Free(doppelganger)`: cleared and returned to its pool.
pub fn free<H: DmHost + ?Sized>(h: &mut H, d: u64) {
    h.dispose(d);
}

fn lookup(view: &impl Records, tile: u64, unit: u64, player: Option<i64>) -> Option<u64> {
    let viewer = player.map(|p| view.player_at(p));
    let mut index = 0;
    while let Some(d) = view.slot(tile, index) {
        let image = view.image(d);
        if image.unit == unit && viewer.is_none_or(|v| v == image.player) {
            return Some(d);
        }
        index += 1;
    }
    None
}

pub fn has_doppelganger_of<H: DmHost + ?Sized>(h: &mut H, tile: u64, unit: u64, player: i64) -> bool {
    tile != 0 && h.read(|v| get_doppelganger(v, tile, unit, player).is_some())
}

pub fn has_doppelganger(view: &impl Records, tile: u64, unit: u64) -> bool {
    lookup(view, tile, unit, None).is_some()
}

/// Match the recorded viewer through the published player slot. A saved
/// player ID need not equal the position of its owner in a staged roster.
pub(super) fn get_doppelganger(view: &impl Records, tile: u64, unit: u64, player: i64) -> Option<u64> {
    lookup(view, tile, unit, Some(player))
}

/// Farm effects use the local player's remembered built state, except
/// while the camera or player can see everything.
pub fn remembered_built(world: &crate::World, unit: &crate::world::Unit) -> Option<bool> {
    let viewer = crate::world::WorldView::from_world(world)?.current_player()?;
    if viewer.sees_all() || world.shared.camera.free() {
        return None;
    }
    let tile = world.map()?.tile_at_pos(unit.rts.mTile?)?;
    let handle = get_doppelganger(world, tile.as_handle(), unit.as_handle(), viewer.id().into())?;
    Some(world.doppelganger(crate::ids::DoppelgangerId::from_raw(handle)?)?.is_built())
}

/// `AddToTiles` (`add`) / `RemoveFromTiles`: a doppelganger on (off) every tile of its unit's square, for an
/// airport also the 3 runway squares ahead.
pub fn tiles<H: ImageManager + ?Sized>(h: &mut H, d: u64, x: i64, y: i64, runways: bool, add: bool) {
    let image = h.read(|v| v.image(d));
    let size = image.size as u32 as i64;
    for i in 0..size {
        for j in 0..size {
            let tile = h.map_tile((x + j) as i32, (y + i) as i32);
            if tile != 0 {
                h.link(tile, d, add);
            }
        }
    }
    if !runways {
        return;
    }
    let facing = image.facing;
    for k in 1..=3 {
        let (dx, dy) = match facing {
            0 => (0, k * size),
            1 => (0, -k * size),
            2 => (k * size, 0),
            _ => (-k * size, 0),
        };
        tiles(h, d, (x + dx) as i32 as i64, (y + dy) as i32 as i64, false, add);
    }
}

/// `TileHidden(tile, player)`: as a tile drops out of a player's sight, he is left doppelgangers of the resources,
/// ambients, fish and built land buildings there (foundations only his own) wholly out of sight; all parts of a
/// complex one.
pub fn tile_hidden<H: ImageManager + ?Sized>(h: &mut H, tile: u64, player: u64) {
    if tile == 0 {
        return;
    }
    let Some((viewer, units)) = h.read(|v| {
        let viewer = v.viewer(player);
        let units = v.snapshot_units(tile);
        (!units.is_empty() && v.visibility(tile, viewer.id) <= OUT_OF_SIGHT).then_some((viewer, units))
    }) else {
        return;
    };
    for unit in units.into_iter().filter(|u| *u != 0) {
        let source = h.read(|v| v.source(unit));
        if source.transient || matches!(source.kind, UNIT_TYPE_PATH_POINT | UNIT_TYPE_WAYPOINT) {
            continue;
        }
        if !(source.natural()
            || h.land_building(unit) && source.alive && (!h.foundation(source.complex) || source.player == player))
        {
            continue;
        }
        if has_doppelganger_of(h, source.tile, unit, viewer.id) || !is_out_of_sight(h, unit, player) {
            continue;
        }
        let (mut part, airport) = h.read(|v| {
            let part = carrier(v, unit);
            (part, v.source(part).kind == UNIT_TYPE_AIRPORT)
        });
        while part != 0 {
            let info = h.read(|v| v.source(part));
            if info.tile != 0 && info.scaled {
                add_doppelganger(h, part, player, viewer.current, airport);
            }
            part = if airport { 0 } else { h.read(|v| next(v, part)) };
        }
    }
}

impl Source {
    fn natural(&self) -> bool {
        matches!(self.category, CATEGORY_RESOURCE | CATEGORY_AMBIENT) || self.family == FAMILY_FISH
    }
}

fn carrier(v: &impl Records, unit: u64) -> u64 {
    let mut part = v.source(unit).complex;
    if part == 0 {
        return unit;
    }
    loop {
        let previous = v.source(part).previous;
        if previous == 0 {
            return part;
        }
        part = previous;
    }
}

fn next(v: &impl Records, unit: u64) -> u64 {
    let part = v.source(unit).complex;
    if part == 0 {
        0
    } else {
        v.source(part).next
    }
}

fn add_doppelganger<H: ImageManager + ?Sized>(h: &mut H, unit: u64, player: u64, current: bool, wall: bool) {
    let d = h.create_image(ImageSource { unit, player });
    if current {
        h.add_marker(d, unit, wall);
    }
    let (x, y) = h.read(|v| v.source(unit).at);
    tiles(h, d, x, y, wall, true);
}

pub fn is_out_of_sight<H: ImageManager + ?Sized>(h: &mut H, unit: u64, player: u64) -> bool {
    let (mut part, complex, id) = h.read(|v| (carrier(v, unit), v.source(unit).complex != 0, v.viewer(player).id));
    if complex && h.wonder(part) {
        return false;
    }
    // No mutations or host callbacks during the footprint scan. Resolve all
    // part links, coordinates and visibility from the same active map.
    h.read(|v| {
        if complex && v.source(part).cloaked {
            return false;
        }
        while part != 0 {
            let info = v.source(part);
            let size = (info.size as i32).max(1) as u32;
            let (x, y) = (info.at.0 as u32, info.at.1 as u32);
            for i in x..x.wrapping_add(size) {
                for j in y..y.wrapping_add(size) {
                    let tile = v.tile_at(i as i32, j as i32);
                    if tile == 0 || v.visibility(tile, id) > OUT_OF_SIGHT {
                        return false;
                    }
                }
            }
            part = next(v, part);
        }
        true
    })
}

pub fn add_for_unseen_unit<H: ImageManager + ?Sized>(h: &mut H, unit: u64) {
    let Some(source) = h.read(|v| {
        let source = v.source(unit);
        (source.tile != 0 && v.viewer(source.player).saves).then_some(source)
    }) else {
        return;
    };
    let player = source.player;
    if h.seen_by(unit, player) {
        return;
    }
    let info = h.read(|v| v.source(unit));
    if !(info.natural()
        || h.land_building(unit)
            && info.alive
            && !info.cloakable
            && (!h.foundation(info.complex) || info.player == player))
        || !info.scaled
    {
        return;
    }
    tile_shown(h, source.tile, info.at.0, info.at.1, info.player);
    let (airport, current) = h.read(|v| (v.source(unit).kind == UNIT_TYPE_AIRPORT, v.viewer(player).current));
    add_doppelganger(h, unit, player, current, airport);
}

/// The minimap removal of a doppelganger at (x, y).
fn minimap_remove<H: ImageManager + ?Sized>(h: &mut H, d: u64, x: i64, y: i64, wall: bool) {
    h.remove_marker(d, [x as i32, y as i32], wall);
}

/// `TileShown(tile, x, y, player)`: as a tile comes into a player's sight, his doppelgangers on it are taken off the
/// map and the minimap and freed.
pub fn tile_shown<H: ImageManager + ?Sized>(h: &mut H, tile: u64, x: i64, y: i64, player: u64) {
    let current = h.read(|v| v.viewer(player).current);
    let mut index = 0;
    while let Some((d, image)) = h.read(|v| v.slot(tile, index).map(|d| (d, v.image(d)))) {
        if image.player != player {
            index += 1;
            continue;
        }
        let wall = image.kind == UNIT_TYPE_AIRPORT;
        let (tx, ty) = if image.complex { image.at } else { (x, y) };
        if current {
            minimap_remove(h, d, tx, ty, wall);
        }
        tiles(h, d, tx, ty, wall, false);
        free(h, d);
        // The next entry slid into this slot. Read it after the callbacks.
    }
}

pub fn unregister_player<H: ImageManager + ?Sized>(h: &mut H, player: u64) {
    let (current, size) = h.read(|v| (v.viewer(player).current, v.map_size()));
    for x in 0..size {
        for y in 0..size {
            let tile = h.map_tile(x as i32, y as i32);
            if tile == 0 {
                continue;
            }
            let mut index = 0;
            while let Some((d, image)) = h.read(|v| v.slot(tile, index).map(|d| (d, v.image(d)))) {
                if (image.tile == 0 || image.tile == tile) && (image.player == player || image.owner == player) {
                    let wall = image.kind == UNIT_TYPE_AIRPORT;
                    if current && image.player == player {
                        minimap_remove(h, d, x, y, wall);
                    }
                    tiles(h, d, x, y, wall, false);
                    free(h, d);
                } else {
                    index += 1;
                }
            }
        }
    }
}

/// The file and the last values read by one manager or doppelganger call.
/// A nested load advances the same file but has its own result fields.
struct DmFile<F> {
    file: F,
    value: u32,
    coordinate: i32,
    flag: u8,
}

impl<F: ee_base::fs::field_io::FieldIo> DmFile<F> {
    fn new(file: F) -> Self {
        Self { file, value: 0, coordinate: 0, flag: 0 }
    }

    fn read_value(&mut self) -> i32 {
        self.file.read_u32(&mut self.value)
    }

    fn read_coordinate(&mut self) -> i32 {
        self.file.read_i32(&mut self.coordinate)
    }

    fn read_flag(&mut self) -> i32 {
        self.file.read_u8(&mut self.flag)
    }

    fn write_flag(&mut self, flag: bool) -> i32 {
        self.file.write_u8(u8::from(flag))
    }

    fn write_id(&mut self, id: u32) -> i32 {
        self.file.write_u32(id)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use ee_base::fs::{field_io::CppFileIo, status, CppFile};
    use std::os::raw::c_void;

    #[derive(Default)]
    pub struct Game {
        saved: Option<DmFile<CppFileIo>>,
    }

    impl ImageManager for Game {
        fn map_tile(&mut self, x: i32, y: i32) -> u64 {
            crate::units::cu_view::map_tile(i64::from(x), i64::from(y)) as u64
        }
        fn create_image(&mut self, ImageSource { unit, player }: ImageSource) -> u64 {
            let created = NewImage::Live.commit(unit);
            crate::units::dop_calls::initialize(created.id, unit, player, created.tile, created.complex);
            created.id
        }
        fn load_image(&mut self, image: u64, (major, minor): (i64, i64)) {
            // A nested load advances the same file but has separate scratch values.
            if let Some(saved) = &self.saved {
                let CppFileIo(file) = &saved.file;
                crate::units::dop_calls::load(image, *file, major, minor);
            }
        }
        fn add_marker(&mut self, image: u64, unit: u64, wall: bool) {
            use crate::app::minimap::live::{building, Building};
            building(image, Building::AddAt(unit), wall);
        }
        fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool) {
            use crate::app::minimap::live::{building, Building};
            building(image, Building::RemoveAt(at), wall);
        }

        fn read_flag(&mut self) -> (i64, bool) {
            let s = self.saved.as_mut().unwrap();
            (i64::from(s.read_flag()), s.flag != 0)
        }
        fn allocate(&mut self, complex: bool) -> u64 {
            NewImage::Saved(complex).commit(0).id
        }
        fn queue_repair(&mut self, image: u64, tile: u64) {
            QueueImage { tile }.commit(image);
        }
        fn land_building(&self, unit: u64) -> bool {
            crate::units::cls_dispatch::class_is_land_building(crate::units::rec::unit_class_handle(unit))
        }
        fn foundation(&self, complex: u64) -> bool {
            crate::units::cu_fwd_view::is_foundation(complex) != 0
        }
        fn wonder(&self, unit: u64) -> bool {
            crate::units::host_fwd::node_kind(unit) == 4
        }
        fn seen_by(&self, unit: u64, player: u64) -> bool {
            crate::combat::cg_query::ee_units_cgq_is_seen_by(unit, player, true)
        }
    }

    impl DmHost for Game {
        type View = crate::World;
        fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R {
            crate::world::game_hooks::with_world(f)
        }
        fn set_file(&mut self, file: u64) -> i64 {
            if file == 0 {
                self.saved = None;
                return i64::from(status::FAILED);
            }
            self.saved = Some(DmFile::new(CppFileIo(CppFile(file as *mut c_void))));
            0
        }
        fn read_value(&mut self) -> u32 {
            let s = self.saved.as_mut().unwrap();
            s.read_value();
            s.value
        }
        fn read_coordinate(&mut self) -> (i64, i32) {
            let s = self.saved.as_mut().unwrap();
            (i64::from(s.read_coordinate()), s.coordinate)
        }
        fn link(&mut self, tile: u64, image: u64, add: bool) {
            if let Some(d) = crate::units::obj_fields::doppelganger_id(image) {
                crate::units::rec::with_tile_mut(tile, |t| {
                    if add {
                        t.add_doppelganger(d);
                    } else {
                        t.remove_doppelganger(d);
                    }
                });
            }
        }
        fn dispose(&mut self, image: u64) {
            let (assets, model) = crate::units::dm_dop::clear(self, image, |w| w.shared.clone());
            if let Some(model) = model {
                crate::units::dop_more::release_model(image, model, |model| {
                    assets.object_media(model.raw(), false);
                });
            }
            if image != 0 {
                // The original manager cleared before returning the image to its pool,
                // whose destructor cleared again before releasing the slot.
                crate::units::dm_dop::release_references(self, image, |_| ());
                if let Some(model) = RetireImage::Unlink.commit(image) {
                    assets.object_media(model.raw(), false);
                    RetireImage::AfterUnload.commit(image);
                }
            }
        }
    }
    use crate::units::{
        dm_dop::{ImageRecord, LinkedImage, Links},
        dop_records::{NewImage, QueueImage, RecordUpdate, RetireImage},
    };
    impl ImageRecord for Game {
        fn write_flag(&mut self, flag: bool) -> i64 {
            i64::from(self.saved.as_mut().unwrap().write_flag(flag))
        }
        fn write_id(&mut self, id: u32) -> i64 {
            i64::from(self.saved.as_mut().unwrap().write_id(id))
        }
        fn resolve_unit(&self, id: u32) -> u64 {
            crate::units::player_units::UnitQuery::WorldId(id).read(|_, h| h).unwrap_or_default()
        }
        fn reference(&mut self, unit: u64) {
            crate::units::cu_fwd_view::add_unit_ref(unit);
        }
        fn release(&mut self, unit: u64) {
            crate::units::cu_fwd_view::release_unit_ref(unit);
        }
        fn media(&mut self, unit: u64, load: bool) {
            let media = self.read(|w| {
                let u = crate::units::rec::unit_in(w, unit)?;
                let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?;
                Some((w.shared.clone(), stats.model_handle()))
            });
            if let Some((assets, model)) = media {
                assets.object_media(model as usize, load);
            }
        }
        fn update(&mut self, image: u64, links: Links) -> LinkedImage {
            links.commit(image)
        }
    }
}

#[cfg(test)]
#[path = "dm_body_tests.rs"]
mod tests;
