//! `EEDoppelgangerManager`'s bodies (the units' lane, round 7; were EEDoppelgangerManager.cpp): the saved record's
//! `Load`, `Free`, the doppelganger finds, `AddToTiles` / `RemoveFromTiles`, `TileHidden`, `IsOutOfSight`,
//! `AddForUnseenUnit`, `TileShown`, `UnregisterPlayer`.
//! The manager preserves traversal order as tiles gain or lose images.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

/// `kUnitTypePathPoint`, `kUnitTypeWaypoint`, `kUnitTypeAirport`
const UNIT_TYPE_PATH_POINT: i64 = ee_data::known::unit::PATHPOINT as i64;
const UNIT_TYPE_WAYPOINT: i64 = ee_data::known::unit::WAYPOINT as i64;
const UNIT_TYPE_AIRPORT: i64 = ee_data::known::unit::B_AIRPORT as i64;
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
    fn seen_by(&self, unit: u64, player: u64) -> bool;
    fn map_size(&self) -> i64;
    fn snapshot_units(&self, tile: u64) -> Vec<u64>;
    fn tile_at(&self, x: i32, y: i32) -> u64;
    fn land_building(&self, unit: u64) -> bool;
    fn foundation(&self, complex: u64) -> bool;
    fn wonder(&self, unit: u64) -> bool;
}

pub trait DmHost {
    #[cfg(test)]
    type View: Records;
    #[cfg(test)]
    fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R;
    #[cfg(test)]
    fn read_in<R>(&self, _world: &crate::World, f: impl FnOnce(&Self::View) -> R) -> R {
        self.read(f)
    }
    fn dispose(&mut self, image: u64, sim_world: &mut crate::World);
}

pub trait ImageManager: super::dm_dop::ImageRecord {
    fn publish(&mut self, walk: ImageWalk, sim_world: &mut crate::World);
    fn remove_image(&mut self, image: u64, footprint: Footprint, next: Removal<'_>, sim_world: &mut crate::World);
    fn add_marker(&mut self, image: u64, unit: u64, wall: bool, sim_world: &mut crate::World);
    fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool, sim_world: &mut crate::World);
}
#[derive(Clone, Copy)]
struct ImageSource {
    unit: u64,
    player: u64,
}

/// A tile's fields are primitive file operations. No repair callback runs
/// until after every image is registered and the world borrow has ended.
pub fn load_tile(world: &mut crate::World, file: ee_base::fs::FileHandle, version: (u32, u32), tile: u64, count: u32) {
    if file.is_null() {
        return;
    }
    let mut fields = ee_base::fs::field_io::FileFieldIo(file);
    for _ in 0..count {
        load(world, &mut fields, version, tile);
    }
}

/// Legacy records are skipped. Modern ones are registered for repair even
/// when the nested image load itself could not finish.
fn load(
    world: &mut crate::World,
    file: &mut impl ee_base::fs::field_io::FieldIo,
    version: (u32, u32),
    tile: u64,
) -> Option<crate::ids::DoppelgangerId> {
    use super::dop_records::{queue_loaded_image, NewImage, RecordUpdate};
    let (major, minor) = version;
    if major == 0 && minor < 0xbd {
        // The legacy record's fields are read past and dropped, whatever each read returns.
        let _ = file.read_u32();
        for _ in 0..3 {
            let _ = file.read_i32();
        }
        let _ = file.read_u32();
        if minor <= 0x64 {
            let _ = file.read_u8();
        }
        if minor >= 0x27 {
            let _ = file.read_u32();
            let _ = file.read_u32();
        }
        return None;
    }
    let Ok(flag) = file.read_u8() else {
        return None;
    };
    let image = NewImage::Saved(flag != 0).apply(world, None).id;
    super::dop_file::load(world, image, file, version);
    queue_loaded_image(world, image, tile)
}

/// `Free(doppelganger)`: cleared and returned to its pool.
pub fn free<H: DmHost + ?Sized>(h: &mut H, d: u64, sim_world: &mut crate::World) {
    h.dispose(d, sim_world);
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

pub fn has_doppelganger_of(view: &impl Records, tile: u64, unit: u64, player: i64) -> bool {
    tile != 0 && get_doppelganger(view, tile, unit, player).is_some()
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
    pub(super) fn placed(x: i32, y: i32, runways: bool) -> Self {
        Self { origin: Origin::At(x.into(), y.into()), runways, add: true }
    }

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

impl super::dop_records::RecordUpdate<u64> for Footprint {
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

/// The tile's roster is fixed when visibility drops. Part links, scaling
/// and existing images must be checked again after each image callback.
pub struct HiddenTile {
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

    pub(super) fn apply<H: ImageManager + ?Sized>(self, h: &mut H, sim_world: &mut crate::World) {
        h.publish(ImageWalk::new(Images::Hidden(self)), sim_world);
    }
}

#[cfg(test)]
pub fn tile_hidden<H: ImageManager + ?Sized>(h: &mut H, tile: u64, player: u64, sim_world: &mut crate::World) {
    if let Some(hidden) = h.read_in(sim_world, |v| HiddenTile::prepare(v, tile, player)) {
        hidden.apply(h, sim_world);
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

struct Unseen {
    player: u64,
    shown: Option<ShownTile>,
    airport: bool,
    current: bool,
}

impl Unseen {
    fn prepare(v: &impl Records, unit: u64) -> Option<Self> {
        let info = v.source(unit);
        let player = info.player;
        if info.tile == 0 {
            return None;
        }
        let viewer = v.viewer(player);
        if !viewer.saves || v.seen_by(unit, player) {
            return None;
        }
        if !info.scaled || !(info.natural() || v.land_building(unit) && info.alive && !info.cloakable) {
            return None;
        }
        let shown = ShownTile::prepare(v, info.tile, player, info.at);
        Some(Self { player, shown, airport: info.kind == UNIT_TYPE_AIRPORT, current: viewer.current })
    }
}

pub fn add_for_unseen_unit<H: ImageManager + ?Sized>(h: &mut H, unit: u64, sim_world: &mut crate::World) {
    h.publish(ImageWalk::new(Images::Unseen(unit)), sim_world);
}

#[path = "dm_publish.rs"]
mod publication;
pub use publication::ImageWalk;
use publication::{Images, PublicationStep};

/// The minimap removal of a doppelganger at (x, y).
fn minimap_remove<H: ImageManager + ?Sized>(
    h: &mut H,
    d: u64,
    x: i64,
    y: i64,
    wall: bool,
    sim_world: &mut crate::World,
) {
    h.remove_marker(d, [x as i32, y as i32], wall, sim_world);
}

/// Skip images belonging to other players in the current borrow. After
/// removal the next image slides into this same slot.
pub struct ShownTile {
    replacement: Option<ImageSource>,
    after: Option<(bool, bool)>,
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
        let mut shown = Self {
            replacement: None,
            after: None,
            tile,
            player,
            origin,
            current: false,
            index: 0,
            image: 0,
            at: origin,
            wall: false,
        };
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

    pub(super) fn apply<H: ImageManager + ?Sized>(self, h: &mut H, sim_world: &mut crate::World) {
        let _ = self.remove(h, sim_world);
    }
    fn footprint(&self) -> Footprint {
        Footprint { origin: Origin::At(self.at.0, self.at.1), runways: self.wall, add: false }
    }

    /// Native images hold a source but no loaded model or media. Only
    /// retirement of a source still held by the roster is valid here.
    pub(super) fn retire_native(mut self, world: &mut crate::World) -> Result<(), &'static str> {
        use super::dop_records::RecordUpdate;
        use retirement::{Delivery, Retirement};
        while self.image != 0 {
            let image = self.image;
            let mut removal = Retirement::new(Some(self.footprint()), Some(Removal::Tile(&mut self)));
            while let Some(delivery) = (&mut removal).apply(world, image) {
                match delivery {
                    Delivery::Media(_) => {} // Simple images never acquired presentation media.
                    Delivery::Final(_) | Delivery::Model(..) => return Err("unexpected native image release"),
                }
            }
        }
        Ok(())
    }

    fn remove<H: ImageManager + ?Sized>(mut self, h: &mut H, sim_world: &mut crate::World) -> Option<(bool, bool)> {
        while self.image != 0 {
            let (tx, ty) = self.at;
            if self.current {
                minimap_remove(h, self.image, tx, ty, self.wall, sim_world);
            }
            h.remove_image(self.image, self.footprint(), Removal::Tile(&mut self), sim_world);
        }
        self.after
    }
}

#[cfg(test)]
pub fn tile_shown<H: ImageManager + ?Sized>(
    h: &mut H,
    tile: u64,
    x: i64,
    y: i64,
    player: u64,
    sim_world: &mut crate::World,
) {
    if let Some(shown) = h.read_in(sim_world, |v| ShownTile::prepare(v, tile, player, (x, y))) {
        shown.apply(h, sim_world);
    }
}

/// Keep only the current tile and slot across image disposal. Removing an
/// image can also remove it from subsequent tiles in the same footprint.
pub struct ImageSweep {
    player: u64,
    pending: Option<(u64, bool, bool)>,
    current: bool,
    size: i64,
    x: i64,
    y: i64,
    tile: u64,
    index: usize,
}
impl ImageSweep {
    pub fn prepare(v: &impl Records, player: u64) -> Self {
        let mut sweep = Self {
            player,
            pending: None,
            current: v.viewer(player).current,
            size: v.map_size(),
            x: 0,
            y: 0,
            tile: 0,
            index: 0,
        };
        sweep.pending = sweep.next(v);
        sweep
    }

    fn next(&mut self, v: &impl Records) -> Option<(u64, bool, bool)> {
        let player = self.player;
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
    pub fn apply<H: ImageManager + ?Sized>(mut self, h: &mut H, sim_world: &mut crate::World) {
        while let Some((image, wall, remove)) = self.pending.take() {
            if remove {
                minimap_remove(h, image, self.x, self.y, wall, sim_world);
            }
            let footprint = Footprint { origin: Origin::At(self.x, self.y), runways: wall, add: false };
            h.remove_image(image, footprint, Removal::Player(&mut self), sim_world);
        }
    }
}

/// Both walks resume in the retirement edit. The old image has left
/// the pool and any surviving images have shifted into their new slots.
pub enum Removal<'a> {
    Tile(&'a mut ShownTile),
    Player(&'a mut ImageSweep),
}
impl Removal<'_> {
    fn advance(&mut self, v: &impl Records) {
        match self {
            Self::Tile(shown) => {
                if !shown.advance(v) {
                    shown.image = 0;
                    shown.after = shown.replacement.as_ref().map(|source| {
                        (v.source(source.unit).kind == UNIT_TYPE_AIRPORT, v.viewer(source.player).current)
                    });
                }
            }
            Self::Player(sweep) => sweep.pending = sweep.next(v),
        }
    }
}

#[path = "dm_retire.rs"]
mod retirement;

pub mod game {
    use super::*;
    use crate::world::game_hooks::GameWorld;

    pub struct Game<'a> {
        owner: &'a dyn GameWorld,
    }

    impl<'a> Game<'a> {
        pub fn for_owner(owner: &'a dyn GameWorld) -> Self {
            Self { owner }
        }
    }

    impl Game<'_> {
        fn retire(
            &mut self,
            image: u64,
            footprint: Option<Footprint>,
            next: Option<Removal<'_>>,
            sim_world: &mut crate::World,
        ) {
            use retirement::{Delivery, Retirement};
            let mut removal = Retirement::new(footprint, next);
            while let Some(delivery) = (&mut removal).commit_in(self.owner, image, sim_world) {
                match delivery {
                    Delivery::Media(media) => self.media(media, false, sim_world),
                    Delivery::Final(last) => {
                        #[cfg(not(test))]
                        last.finish(self.owner, sim_world);
                        #[cfg(test)]
                        let _ = last;
                    }
                    Delivery::Model(assets, model) => {
                        #[cfg(not(test))]
                        assets.object_media(self.owner, model.raw(), false, sim_world);
                        #[cfg(test)]
                        let _ = (assets, model);
                    }
                }
            }
        }
    }

    impl ImageManager for Game<'_> {
        fn remove_image(&mut self, image: u64, footprint: Footprint, next: Removal<'_>, sim_world: &mut crate::World) {
            self.retire(image, Some(footprint), Some(next), sim_world);
        }
        fn publish(&mut self, mut walk: ImageWalk, sim_world: &mut crate::World) {
            let mut step = PublicationStep::Create;
            while let Some(event) = (&mut walk).commit_in(self.owner, step, sim_world) {
                step = walk.resume(self, event, sim_world);
            }
        }
        fn add_marker(&mut self, image: u64, unit: u64, wall: bool, sim_world: &mut crate::World) {
            #[cfg(not(test))]
            {
                use crate::app::minimap::live::{building, Building};
                use crate::ids::UnitHandle;
                if let (Some(image), Some(unit)) = (UnitHandle::from_u64(image), UnitHandle::from_u64(unit)) {
                    building(self.owner, image, Building::AddAt(unit), wall, sim_world);
                }
            }
            #[cfg(test)]
            let _ = (image, unit, wall);
        }
        fn remove_marker(&mut self, image: u64, at: [i32; 2], wall: bool, sim_world: &mut crate::World) {
            #[cfg(not(test))]
            {
                use crate::app::minimap::live::{building, Building};
                use crate::ids::UnitHandle;
                if let Some(image) = UnitHandle::from_u64(image) {
                    building(self.owner, image, Building::RemoveAt(at), wall, sim_world);
                }
            }
            #[cfg(test)]
            let _ = (image, at, wall);
        }
    }

    impl DmHost for Game<'_> {
        #[cfg(test)]
        type View = crate::World;
        #[cfg(test)]
        fn read_in<R>(&self, world: &crate::World, f: impl FnOnce(&Self::View) -> R) -> R {
            f(world)
        }
        #[cfg(test)]
        fn read<R>(&self, f: impl FnOnce(&Self::View) -> R) -> R {
            self.owner.inspect(f)
        }
        fn dispose(&mut self, image: u64, sim_world: &mut crate::World) {
            self.retire(image, None, None, sim_world)
        }
    }
    use crate::units::{
        dm_dop::{ImageMedia, ImageRecord},
        dop_records::RecordUpdate,
    };
    impl ImageRecord for Game<'_> {
        fn media(&mut self, media: ImageMedia, load: bool, sim_world: &mut crate::World) {
            if let Some((assets, model)) = media.model {
                #[cfg(not(test))]
                assets.object_media(self.owner, model, load, sim_world);
                #[cfg(test)]
                let _ = (assets, model, load);
            }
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
        world.name_map(&mut map);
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
        let player = world.name_player(&mut sim_player);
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
        map.tile_by_array_index_mut(idx as usize)
            .unwrap()
            .add_unit_raw(crate::ids::UnitHandle::from_u64(unit).unwrap());
        world.install_map(map);

        (TestOwner(Mutex::new(WorldAccess::new(world))), Handles { unit_id, unit, tile, player: player.raw_u64() })
    }

    #[test]
    fn simple_images_retain_after_media_and_link_after_the_marker() {
        let (cell, h) = build_session(120);
        let owner: &dyn GameWorld = &cell;
        let before = owner.update(|world| {
            let stats = world.register_upgrade(crate::world::unit_class_upgrade::UnitClassUpgrade::new(None));
            let unit = world.units_mut().get_mut(h.unit_id).unwrap();
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mComplexUnit = None;
            unit.unit.mStats = Some(stats);
            world.units().holders(h.unit_id).unwrap()
        });
        let mut walk = ImageWalk::new(Images::Single {
            source: ImageSource { unit: h.unit, player: h.player },
            current: true,
            airport: false,
        });
        use crate::units::dop_records::RecordUpdate;
        let Some(publication::Event::Media { media, image, place }) =
            owner.update(|sim_world| (&mut walk).commit_in(owner, PublicationStep::Create, sim_world))
        else {
            panic!("source media must be loaded first")
        };
        assert_eq!(media.unit, h.unit);
        owner.inspect(|world| {
            assert_eq!(world.units().holders(h.unit_id), Some(before));
            assert_eq!(world.slot(h.tile, 0), None);
        });
        let Some(publication::Event::Marker { image, unit, airport }) = owner
            .update(|sim_world| (&mut walk).commit_in(owner, PublicationStep::AfterMedia { image, place }, sim_world))
        else {
            panic!("missing minimap notification")
        };
        assert_eq!((unit, airport), (h.unit, false));
        owner.inspect(|world| {
            assert_eq!(world.units().holders(h.unit_id), Some(before + 1));
            assert_eq!(world.image(image).tile, h.tile);
            assert_eq!(world.slot(h.tile, 0), None);
        });
        assert!(owner
            .update(|sim_world| (&mut walk).commit_in(owner, PublicationStep::AfterMarker(image), sim_world))
            .is_none());
        owner.inspect(|world| {
            assert_eq!(world.slot(h.tile, 0), Some(image));
            assert_eq!(world.slot(h.tile, 1), None);
            assert_eq!(world.units().holders(h.unit_id), Some(before + 1));
        });
    }

    #[test]
    fn unseen_simple_image_without_callbacks_publishes_in_one_edit() {
        let (cell, h) = build_session(120);
        let owner: &dyn GameWorld = &cell;
        owner.update(|world| {
            let unit = world.units_mut().get_mut(h.unit_id).unwrap();
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mComplexUnit = None;
            unit.unit.mStats = None;
            let before = world.units().holders(h.unit_id).unwrap();
            let mut walk = ImageWalk::new(Images::Unseen(h.unit));
            assert!(walk.advance(world, PublicationStep::Create).is_none());
            let image = world.slot(h.tile, 0).unwrap();
            assert_eq!(world.image(image).unit, h.unit);
            assert_eq!(world.image(image).tile, h.tile);
            assert_eq!(world.units().holders(h.unit_id), Some(before + 1));
        });
    }

    #[test]
    fn replacing_an_unseen_image_retires_the_old_generation_and_relinks_once() {
        let (cell, handles) = build_session(120);
        let mut game = game::Game::for_owner(&cell);
        (&cell as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| add_for_unseen_unit(&mut game, handles.unit, sim_world));
        let old = game.read(|world| world.slot(handles.tile, 0).unwrap());
        (&cell as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| add_for_unseen_unit(&mut game, handles.unit, sim_world));
        game.read(|world| {
            let current = world.slot(handles.tile, 0).unwrap();
            assert_ne!(current, old);
            assert!(world.doppelganger(DoppelgangerId::from_raw(old).unwrap()).is_none());
            assert_eq!(world.image(current).unit, handles.unit);
            assert_eq!(world.slot(handles.tile, 1), None);
        });
    }

    #[test]
    fn game_for_owner_isolates_doppelgangers_across_two_independent_worlds() {
        let (owner_a, a) = build_session(120);
        let (owner_b, b) = build_session(340);
        assert_eq!(a.unit_id, b.unit_id);

        // Hiding tile (0, 0) in world A creates a doppelganger only in world A.
        (&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| tile_hidden(&mut game::Game::for_owner(&owner_a), a.tile, a.player, sim_world));
        assert!(game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, a.tile, a.unit)));

        // Adding an unseen unit in world B allocates the exact same raw DoppelgangerId handle (1)
        // in world B without colliding with world A's live doppelganger.
        (&owner_b as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| add_for_unseen_unit(&mut game::Game::for_owner(&owner_b), b.unit, sim_world));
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
        (&owner_a as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| tile_shown(&mut game::Game::for_owner(&owner_a), a.tile, 0, 0, a.player, sim_world));
        assert!(!game::Game::for_owner(&owner_a).read(|w| has_doppelganger(w, a.tile, a.unit)));
        assert!(game::Game::for_owner(&owner_a).read(|w| w.doppelganger(dop_id).is_none()));
        assert!(game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert_eq!(
            game::Game::for_owner(&owner_b).read(|w| w.doppelganger(dop_id).unwrap().complex.mPackedHitPoints)
                & i32::MAX,
            340
        );

        // Showing tile (0, 0) in world B frees world B's doppelganger cleanly.
        (&owner_b as &dyn crate::world::game_hooks::GameWorld)
            .update(|sim_world| tile_shown(&mut game::Game::for_owner(&owner_b), b.tile, 0, 0, b.player, sim_world));
        assert!(!game::Game::for_owner(&owner_b).read(|w| has_doppelganger(w, b.tile, b.unit)));
        assert!(game::Game::for_owner(&owner_b).read(|w| w.doppelganger(dop_id).is_none()));

        // The implicit fallback test world was never touched.
        assert!(crate::world::game_hooks::with_world(|w| w.doppelganger(dop_id).is_none()));
    }
}
