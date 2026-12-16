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
    fn land_building(&self, unit: u64) -> bool;
    fn foundation(&self, complex: u64) -> bool;
    fn wonder(&self, unit: u64) -> bool;
}

pub trait DmHost {
    type View: Records;
    fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R;
    fn set_file(&mut self, file: u64) -> i64;
    fn read_value(&mut self) -> u32;
    fn read_coordinate(&mut self) -> (i64, i32);
    fn dispose(&mut self, image: u64);
}

pub trait ImageManager: DmHost {
    fn read_flag(&mut self) -> (i64, bool);
    fn allocate(&mut self, complex: bool) -> u64;
    fn queue_repair(&mut self, image: u64, tile: u64);
    fn change_tiles(&mut self, image: u64, footprint: Footprint);
    fn create_image(&mut self, source: ImageSource) -> u64;
    fn load_image(&mut self, image: u64, version: (i64, i64));
    fn add_marker(&mut self, image: u64, unit: u64, wall: bool);
    fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool);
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

/// A footprint is linked or unlinked after any minimap notifications.
/// An addition can follow its live source, a removal uses the saved origin.
pub struct Footprint {
    origin: Origin,
    runways: bool,
    add: bool,
}

enum Origin {
    At(i64, i64),
    Unit(u64),
}

impl Footprint {
    fn origin(&self, view: &impl Records) -> (i64, i64) {
        match self.origin {
            Origin::At(x, y) => (x, y),
            Origin::Unit(unit) => view.source(unit).at,
        }
    }

    /// Visit the base square first, followed by the three runway squares.
    fn visit(&self, image: Image, (x, y): (i64, i64), mut tile: impl FnMut(i32, i32)) {
        let size = i64::from(image.size as u32);
        let squares = if self.runways { 4 } else { 1 };
        for k in 0..squares {
            let (dx, dy) = match image.facing {
                0 => (0, k * size),
                1 => (0, -k * size),
                2 => (k * size, 0),
                _ => (-k * size, 0),
            };
            for i in 0..size {
                for j in 0..size {
                    tile((x + dx + j) as i32, (y + dy + i) as i32);
                }
            }
        }
    }
}

/// Saved identities are resolved against the same world that receives
/// the link. Retaining the unit can reenter before the viewer is restored.
struct RestoreSource(u32);

impl super::dop_records::RecordUpdate for RestoreSource {
    type Output = u64;
    fn apply(self, world: &mut crate::World, image: u64) -> u64 {
        let unit = super::player_units::UnitQuery::WorldId(self.0).resolve(world).unwrap_or_default();
        super::dop_records::RecordUpdate::apply(
            super::dm_dop::Links { unit: Some(unit), ..Default::default() },
            world,
            image,
        );
        unit
    }
}

struct RestoreViewer {
    index: i32,
    source_found: bool,
}

impl super::dop_records::RecordUpdate for RestoreViewer {
    type Output = (bool, Image);
    fn apply(self, world: &mut crate::World, d: u64) -> Self::Output {
        let player = world.player_at(i64::from(self.index));
        super::dop_records::RecordUpdate::apply(
            super::dm_dop::Links { player: Some(player), ..Default::default() },
            world,
            d,
        );
        let image = world.image(d);
        let linked = self.source_found && player != 0;
        if linked && !image.complex && image.tile != 0 {
            if let (Some(id), Some(map)) = (super::obj_fields::doppelganger_id(d), world.map_mut()) {
                if let Some(tile) =
                    map.array_index_of_handle(image.tile).and_then(|i| map.tile_by_array_index_mut(i as usize))
                {
                    tile.add_doppelganger(id);
                }
            }
        }
        (linked, image)
    }
}

impl super::dop_records::RecordUpdate for Footprint {
    type Output = ();
    fn apply(self, world: &mut crate::World, target: u64) {
        let Some(id) = super::obj_fields::doppelganger_id(target) else { return };
        let image = world.image(target);
        let origin = self.origin(world);
        let Some(map) = world.map_mut() else { return };
        self.visit(image, origin, |x, y| {
            if let Some(tile) = map.tile_mut(i64::from(x as u32), i64::from(y as u32)) {
                if self.add {
                    tile.add_doppelganger(id);
                } else {
                    tile.remove_doppelganger(id);
                }
            }
        })
    }
}

pub fn tiles<H: ImageManager + ?Sized>(h: &mut H, d: u64, x: i64, y: i64, runways: bool, add: bool) {
    h.change_tiles(d, Footprint { origin: Origin::At(x, y), runways, add });
}

/// The tile's roster is fixed when visibility drops. Part links, scaling
/// and existing images must be checked again after each image callback.
pub(super) struct HiddenTile {
    player: u64,
    viewer: Viewer,
    units: std::vec::IntoIter<u64>,
    part: u64,
    airport: bool,
}

impl HiddenTile {
    pub(super) fn prepare(v: &impl Records, tile: u64, player: u64) -> Option<Self> {
        if tile == 0 {
            return None;
        }
        let viewer = v.viewer(player);
        let units = v.snapshot_units(tile);
        if units.is_empty() || v.visibility(tile, viewer.id) > OUT_OF_SIGHT {
            return None;
        }
        let mut hidden = Self { player, viewer, units: units.into_iter(), part: 0, airport: false };
        hidden.advance(v).then_some(hidden)
    }

    fn advance(&mut self, v: &impl Records) -> bool {
        loop {
            if self.part != 0 {
                self.part = if self.airport { 0 } else { next(v, self.part) };
            }
            if self.part == 0 {
                let Some(unit) = self.units.find(|u| *u != 0) else { return false };
                let source = v.source(unit);
                if source.transient || matches!(source.kind, UNIT_TYPE_PATH_POINT | UNIT_TYPE_WAYPOINT) {
                    continue;
                }
                if !(source.natural()
                    || v.land_building(unit)
                        && source.alive
                        && (!v.foundation(source.complex) || source.player == self.player))
                {
                    continue;
                }
                if source.tile != 0 && get_doppelganger(v, source.tile, unit, self.viewer.id).is_some() {
                    continue;
                }
                let Some(first) = hidden_carrier(v, unit, self.player) else { continue };
                self.part = first;
                self.airport = v.source(first).kind == UNIT_TYPE_AIRPORT;
            }
            let info = v.source(self.part);
            if info.tile != 0 && info.scaled {
                return true;
            }
        }
    }

    pub(super) fn apply<H: ImageManager + ?Sized>(mut self, h: &mut H) {
        loop {
            add_doppelganger(h, self.part, self.player, self.viewer.current, self.airport);
            if !h.read(|v| self.advance(v)) {
                break;
            }
        }
    }
}

#[cfg(test)]
pub fn tile_hidden<H: ImageManager + ?Sized>(h: &mut H, tile: u64, player: u64) {
    if let Some(hidden) = h.read(|v| HiddenTile::prepare(v, tile, player)) {
        hidden.apply(h);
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
    h.change_tiles(d, Footprint { origin: Origin::Unit(unit), runways: wall, add: true });
}

/// No callbacks occur during the scan. Return the first part so that
/// image creation starts at the same carrier whose visibility was checked.
fn hidden_carrier(v: &impl Records, unit: u64, player: u64) -> Option<u64> {
    let first = carrier(v, unit);
    if v.source(unit).complex != 0 && (v.wonder(first) || v.source(first).cloaked) {
        return None;
    }
    let id = v.viewer(player).id;
    let mut part = first;
    while part != 0 {
        let info = v.source(part);
        let size = (info.size as i32).max(1) as u32;
        let (x, y) = (info.at.0 as u32, info.at.1 as u32);
        for i in x..x.wrapping_add(size) {
            for j in y..y.wrapping_add(size) {
                let tile = v.tile_at(i as i32, j as i32);
                if tile == 0 || v.visibility(tile, id) > OUT_OF_SIGHT {
                    return None;
                }
            }
        }
        part = next(v, part);
    }
    Some(first)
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
    enum Unseen {
        Remove(ShownTile),
        Add { airport: bool, current: bool },
    }
    let Some(work) = h.read(|v| {
        let info = v.source(unit);
        if !((info.natural()
            || v.land_building(unit)
                && info.alive
                && !info.cloakable
                && (!v.foundation(info.complex) || info.player == player))
            && info.scaled)
        {
            return None;
        }
        Some(match ShownTile::prepare(v, source.tile, info.player, info.at) {
            Some(shown) => Unseen::Remove(shown),
            None => Unseen::Add { airport: info.kind == UNIT_TYPE_AIRPORT, current: v.viewer(player).current },
        })
    }) else {
        return;
    };
    let (airport, current) = match work {
        Unseen::Remove(shown) => {
            shown.apply(h);
            h.read(|v| (v.source(unit).kind == UNIT_TYPE_AIRPORT, v.viewer(player).current))
        }
        Unseen::Add { airport, current } => (airport, current),
    };
    add_doppelganger(h, unit, player, current, airport);
}

/// The minimap removal of a doppelganger at (x, y).
fn minimap_remove<H: ImageManager + ?Sized>(h: &mut H, d: u64, x: i64, y: i64, wall: bool) {
    h.remove_marker(d, [x as i32, y as i32], wall);
}

/// Skip images belonging to other players in the current borrow. After
/// removal the next image slides into this same slot.
pub(super) struct ShownTile {
    tile: u64,
    player: u64,
    origin: (i64, i64),
    current: bool,
    index: usize,
    image: u64,
    at: (i64, i64),
    wall: bool,
}

impl ShownTile {
    pub(super) fn prepare(v: &impl Records, tile: u64, player: u64, origin: (i64, i64)) -> Option<Self> {
        let mut shown = Self { tile, player, origin, current: false, index: 0, image: 0, at: origin, wall: false };
        if !shown.advance(v) {
            return None;
        }
        shown.current = v.viewer(player).current;
        Some(shown)
    }
    fn advance(&mut self, v: &impl Records) -> bool {
        while let Some(d) = v.slot(self.tile, self.index) {
            let image = v.image(d);
            if image.player != self.player {
                self.index += 1;
                continue;
            }
            self.image = d;
            self.wall = image.kind == UNIT_TYPE_AIRPORT;
            self.at = if image.complex { image.at } else { self.origin };
            return true;
        }
        false
    }

    pub(super) fn apply<H: ImageManager + ?Sized>(mut self, h: &mut H) {
        loop {
            let (tx, ty) = self.at;
            if self.current {
                minimap_remove(h, self.image, tx, ty, self.wall);
            }
            tiles(h, self.image, tx, ty, self.wall, false);
            free(h, self.image);
            if !h.read(|v| self.advance(v)) {
                break;
            }
        }
    }
}

pub fn tile_shown<H: ImageManager + ?Sized>(h: &mut H, tile: u64, x: i64, y: i64, player: u64) {
    if let Some(shown) = h.read(|v| ShownTile::prepare(v, tile, player, (x, y))) {
        shown.apply(h);
    }
}

/// Keep only the current tile and slot across image disposal. Removing an
/// image can also remove it from subsequent tiles in the same footprint.
struct ImageSweep {
    current: bool,
    size: i64,
    x: i64,
    y: i64,
    tile: u64,
    index: usize,
}
impl ImageSweep {
    fn new(v: &impl Records, player: u64) -> Self {
        Self { current: v.viewer(player).current, size: v.map_size(), x: 0, y: 0, tile: 0, index: 0 }
    }

    fn next(&mut self, v: &impl Records, player: u64) -> Option<(u64, bool, bool)> {
        while self.x < self.size {
            if self.tile == 0 {
                self.tile = v.tile_at(self.x as i32, self.y as i32);
            }
            if self.tile != 0 {
                while let Some(d) = v.slot(self.tile, self.index) {
                    let image = v.image(d);
                    if (image.tile == 0 || image.tile == self.tile) && (image.player == player || image.owner == player)
                    {
                        return Some((d, image.kind == UNIT_TYPE_AIRPORT, self.current && image.player == player));
                    }
                    self.index += 1;
                }
            }
            self.index = 0;
            self.tile = 0;
            self.y += 1;
            if self.y == self.size {
                self.y = 0;
                self.x += 1;
            }
        }
        None
    }
}

pub fn unregister_player<H: ImageManager + ?Sized>(h: &mut H, player: u64) {
    let (mut sweep, mut next) = h.read(|v| {
        let mut sweep = ImageSweep::new(v, player);
        let next = sweep.next(v, player);
        (sweep, next)
    });
    while let Some((image, wall, remove)) = next {
        if remove {
            minimap_remove(h, image, sweep.x, sweep.y, wall);
        }
        tiles(h, image, sweep.x, sweep.y, wall, false);
        free(h, image);
        next = h.read(|v| sweep.next(v, player));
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

pub mod game {
    use super::*;
    use crate::world::game_hooks::GameWorld;
    use ee_base::fs::{field_io::FileFieldIo, status, FileHandle};

    pub struct Game<'a> {
        owner: &'a dyn GameWorld,
        saved: Option<DmFile<FileFieldIo<FileHandle>>>,
    }

    impl<'a> Game<'a> {
        pub fn for_owner(owner: &'a dyn GameWorld) -> Self {
            Self { owner, saved: None }
        }
    }

    impl ImageManager for Game<'_> {
        fn change_tiles(&mut self, image: u64, footprint: Footprint) {
            footprint.commit_in(self.owner, image);
        }
        fn create_image(&mut self, ImageSource { unit, player }: ImageSource) -> u64 {
            let created = NewImage::Live.commit_in(self.owner, unit);
            crate::units::dop_file::game::initialize_in(
                self.owner,
                created.id,
                ImageSource { unit, player },
                (created.tile, created.complex),
            );
            created.id
        }
        fn load_image(&mut self, image: u64, (major, minor): (i64, i64)) {
            // A nested load advances the same file but has separate scratch values.
            if let Some(saved) = &self.saved {
                let FileFieldIo(file) = saved.file;
                crate::units::dop_file::game::load_in(self.owner, image, file, (major, minor));
            }
        }
        fn add_marker(&mut self, image: u64, unit: u64, wall: bool) {
            #[cfg(not(test))]
            {
                use crate::app::minimap::live::{building, Building};
                building(self.owner, image, Building::AddAt(unit), wall);
            }
            #[cfg(test)]
            let _ = (image, unit, wall);
        }
        fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool) {
            #[cfg(not(test))]
            {
                use crate::app::minimap::live::{building, Building};
                building(self.owner, image, Building::RemoveAt(at), wall);
            }
            #[cfg(test)]
            let _ = (image, at, wall);
        }

        fn read_flag(&mut self) -> (i64, bool) {
            let s = self.saved.as_mut().unwrap();
            (i64::from(s.read_flag()), s.flag != 0)
        }
        fn allocate(&mut self, complex: bool) -> u64 {
            NewImage::Saved(complex).commit_in(self.owner, 0).id
        }
        fn queue_repair(&mut self, image: u64, tile: u64) {
            QueueImage { tile }.commit_in(self.owner, image);
        }
        fn seen_by(&self, unit: u64, player: u64) -> bool {
            #[cfg(not(test))]
            {
                crate::combat::cg_query::is_seen_by_for(self.owner, unit, player, true)
            }
            #[cfg(test)]
            {
                self.read(|w| {
                    let source = w.source(unit);
                    let viewer = w.viewer(player);
                    source.tile != 0 && w.visibility(source.tile, viewer.id) > OUT_OF_SIGHT
                })
            }
        }
    }

    impl DmHost for Game<'_> {
        type View = crate::World;
        fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R {
            self.owner.inspect(f)
        }
        fn set_file(&mut self, file: u64) -> i64 {
            if file == 0 {
                self.saved = None;
                return i64::from(status::FAILED);
            }
            self.saved = Some(DmFile::new(FileFieldIo(FileHandle::from_raw(file as usize))));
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
        fn dispose(&mut self, image: u64) {
            let (assets, model) = crate::units::dm_dop::clear(self, image, |w| w.shared.clone());
            if let Some(model) = model {
                crate::units::dop_more::release_model_in(self.owner, image, model, |model| {
                    #[cfg(not(test))]
                    assets.object_media(self.owner, model.raw(), false);
                    #[cfg(test)]
                    let _ = (&assets, model);
                });
            }
            if image != 0 {
                // The original manager cleared before returning the image to its pool,
                // whose destructor cleared again before releasing the slot.
                crate::units::dm_dop::release_references(self, image, |_| ());
                if let Some(model) = RetireImage::Unlink.commit_in(self.owner, image) {
                    #[cfg(not(test))]
                    assets.object_media(self.owner, model.raw(), false);
                    #[cfg(test)]
                    let _ = (&assets, model);
                    RetireImage::AfterUnload.commit_in(self.owner, image);
                }
            }
        }
    }
    use crate::units::{
        dm_dop::{ImageRecord, LinkedImage, Links},
        dop_records::{NewImage, QueueImage, RecordUpdate, RetireImage},
    };
    impl ImageRecord for Game<'_> {
        fn write_flag(&mut self, flag: bool) -> i64 {
            i64::from(self.saved.as_mut().unwrap().write_flag(flag))
        }
        fn write_id(&mut self, id: u32) -> i64 {
            i64::from(self.saved.as_mut().unwrap().write_id(id))
        }
        fn restore_source(&mut self, image: u64, id: u32) -> u64 {
            RestoreSource(id).commit_in(self.owner, image)
        }
        fn restore_viewer(&mut self, image: u64, index: i32, source_found: bool) -> (bool, Image) {
            RestoreViewer { index, source_found }.commit_in(self.owner, image)
        }
        fn reference(&mut self, unit: u64) {
            #[cfg(not(test))]
            crate::units::cu_fwd_view::add_unit_ref_in(self.owner, unit);
            #[cfg(test)]
            self.owner.update(|world| {
                let _ = crate::units::step::UnitStep::for_tick(world, unit).retain();
            });
        }
        fn release(&mut self, unit: u64) {
            #[cfg(not(test))]
            crate::units::cu_fwd_view::release_unit_ref_in(self.owner, unit);
            #[cfg(test)]
            self.owner.update(|world| {
                let _ = crate::units::step::UnitStep::for_tick(world, unit).release(|_, _| ());
            });
        }
        fn media(&mut self, unit: u64, load: bool) {
            let media = self.read(|w| {
                let u = crate::units::rec::unit_in(w, unit)?;
                let stats = w.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats))?;
                Some((w.shared.clone(), stats.model_handle()))
            });
            if let Some((assets, model)) = media {
                #[cfg(not(test))]
                assets.object_media(self.owner, model as usize, load);
                #[cfg(test)]
                let _ = (assets, model, load);
            }
        }
        fn update(&mut self, image: u64, links: Links) -> LinkedImage {
            links.commit_in(self.owner, image)
        }
    }
}

#[cfg(test)]
#[path = "dm_body_tests.rs"]
mod tests;

#[cfg(test)]
mod multi_world_tests {
    use super::*;
    use crate::ids::{ClassId, DoppelgangerId, PlayerId, TilePos, UnitId};
    use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
    use crate::world::game_hooks::{GameWorld, WorldAccess};
    use crate::world::{Map, Player, Unit, UnitClass};
    use std::panic::Location;
    use std::sync::Mutex;

    struct TestOwner(Mutex<WorldAccess>);

    impl GameWorld for TestOwner {
        fn read(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&crate::World)) {
            self.0.try_lock().expect("non-reentrant World read").read(caller, f);
        }
        fn write(&self, caller: &'static Location<'static>, f: &mut dyn FnMut(&mut crate::World)) {
            self.0.try_lock().expect("non-reentrant World write").write(caller, edit_fn(f));
        }
    }

    fn edit_fn(f: &mut dyn FnMut(&mut crate::World)) -> &mut dyn FnMut(&mut crate::World) {
        f
    }

    struct Handles {
        unit_id: UnitId,
        unit: u64,
        tile: u64,
        player: u64,
    }

    fn build_session(hit_points: i32) -> (TestOwner, Handles) {
        let mut world = crate::World::new();

        let class_id = ClassId::new(1);
        let mut cls = UnitClass::new();
        // Category 2 is a land building with 1x1 footprint and non-zero scale.
        cls.fields.mCategory = 2;
        cls.fields.mUnitType = 43;
        cls.fields.mTileSize = 1;
        cls.fields.mScale = 1.0;
        world.unit_classes_mut().insert(class_id, cls);

        let mut map = Box::new(Map::new(1.0));
        map.rts.mSize = 2;
        map.set_player_count(2);
        map.reserve_tiles(1);
        map.reset_grid(4);
        let (idx, tile) = map.take_next_tile(0.0).unwrap();
        map.set_grid_slot(0, 0, Some(idx));
        // Player 1 visibility = 1 (explored, out of sight).
        map.tile_by_array_index_mut(idx as usize).unwrap().set_visibility_word(0, 0x0001_0000);

        let mut sim_player = Box::new(Player::new());
        sim_player.rts.mPlayerID = 1;
        sim_player.rts.mSaveVisMap = true;
        let player = sim_player.as_handle();
        let player_id = PlayerId::new(1).unwrap();
        world.set_player(player_id, sim_player);

        let mut u = Box::new(Unit::new(true));
        u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        u.rts.mUnitID = 0x0100_0001;
        u.rts.mIsValid = true;
        u.rts.mPlayer = Some(player_id);
        u.rts.mTile = Some(TilePos::new(0, 0));
        u.rts.mTileX = 0;
        u.rts.mTileY = 0;
        u.unit.mHitPoints = hit_points;
        u.unit.mUnitClass = Some(class_id);
        u.complex.mIsBuilt = true;
        u.physical_model.scale = 1.0;
        let (unit_id, unit) = world.units_mut().insert(u, true);
        world.units_mut().get_mut(unit_id).unwrap().unit.mComplexUnit = Some(unit_id);
        map.tile_by_array_index_mut(idx as usize).unwrap().add_unit_raw(unit);
        world.install_map(map);

        (TestOwner(Mutex::new(WorldAccess::new(world))), Handles { unit_id, unit, tile, player })
    }

    #[test]
    fn game_for_owner_isolates_doppelgangers_across_two_independent_worlds() {
        let (owner_a, a) = build_session(120);
        let (owner_b, b) = build_session(340);
        assert_eq!(a.unit_id, b.unit_id);

        // Hiding tile (0, 0) in world A creates a doppelganger only in world A.
        tile_hidden(&mut game::Game::for_owner(&owner_a), a.tile, a.player);
        assert!(game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, a.tile, a.unit)));

        // Adding an unseen unit in world B allocates the exact same raw DoppelgangerId handle (1)
        // in world B without colliding with world A's live doppelganger.
        add_for_unseen_unit(&mut game::Game::for_owner(&owner_b), b.unit);
        let dop_a = game::Game::for_owner(&owner_a).read(|w| w.slot(a.tile, 0).unwrap());
        let dop_b = game::Game::for_owner(&owner_b).read(|w| w.slot(b.tile, 0).unwrap());
        assert_eq!(dop_a, dop_b);
        let dop_id = DoppelgangerId::from_raw(dop_a).unwrap();

        let packed_a =
            game::Game::for_owner(&owner_a).read(|w| w.doppelganger(dop_id).unwrap().complex.mPackedHitPoints);
        let packed_b =
            game::Game::for_owner(&owner_b).read(|w| w.doppelganger(dop_id).unwrap().complex.mPackedHitPoints);
        assert_eq!(packed_a & i32::MAX, 120);
        assert_eq!(packed_b & i32::MAX, 340);

        // Showing tile (0, 0) in world A frees world A's doppelganger while leaving world B's intact.
        tile_shown(&mut game::Game::for_owner(&owner_a), a.tile, 0, 0, a.player);
        assert!(!game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(game::Game::for_owner(&owner_a).read(|w| w.doppelganger(dop_id).is_none()));
        assert!(game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert_eq!(
            game::Game::for_owner(&owner_b).read(|w| w.doppelganger(dop_id).unwrap().complex.mPackedHitPoints)
                & i32::MAX,
            340
        );

        // Showing tile (0, 0) in world B frees world B's doppelganger cleanly.
        tile_shown(&mut game::Game::for_owner(&owner_b), b.tile, 0, 0, b.player);
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert!(game::Game::for_owner(&owner_b).read(|w| w.doppelganger(dop_id).is_none()));

        // The implicit fallback test world was never touched.
        assert!(crate::world::game_hooks::with_world(|w| w.doppelganger(dop_id).is_none()));
    }
}
