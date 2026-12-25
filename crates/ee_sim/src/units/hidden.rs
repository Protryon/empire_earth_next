//! `EEUnit::UpdateHidden` and `EEComplexUnit::UpdateHidden` whole (the units' round 1, branch rust-units1): the
//! hidden flags ([`HiddenFlags`]) of the obstacles
//! behind a unit and of a unit behind them, read and written through the world views. The renderer's opacity
//! (ee_render fill.rs) and `EEUnit::MoveTo` both use [`update_hidden_in`] with their existing world borrow.
//!
//! The walk is over [`HiddenHost`] (the views in the game, a mock in the tests): the same tiles in the same order,
//! each flag written as the original wrote it (a later read of the same unit sees it).

use crate::game_ids::ResourceType;
use crate::ids::UnitHandle;
use crate::unit_ids::EEUnitCategory;
use crate::world::view::{MapView, UnitView, WorldView};
use std::sync::atomic::{AtomicU8, Ordering::Relaxed};

/// What `EEUnit::mHiddenFlags` holds of a unit: whether it moved, whether something hides it, and the phase (0 to 2)
/// in which that is looked at again. The bits are the original's; the checksum of the state and the recordings hold
/// them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HiddenFlags(u8);

impl HiddenFlags {
    const PHASE: u8 = 3;
    /// the unit moved, so the obstacles behind it are to be looked at
    pub const MOVED: Self = Self(0x10);
    /// something stands in front of the unit
    pub const HIDDEN: Self = Self(0x20);

    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }
    pub const fn bits(self) -> u8 {
        self.0
    }
    pub const fn moved(self) -> bool {
        self.0 & Self::MOVED.0 != 0
    }
    pub const fn hidden(self) -> bool {
        self.0 & Self::HIDDEN.0 != 0
    }
    const fn phase(self) -> u8 {
        self.0 & Self::PHASE
    }
    /// These flags of a unit found hidden in `phase`.
    const fn hidden_in(self, phase: u8) -> Self {
        Self((self.0 & !Self::PHASE) | Self::HIDDEN.0 | (phase & Self::PHASE))
    }
    const fn without(self, flags: Self) -> Self {
        Self(self.0 & !flags.0)
    }
}

/// A unit's [`HiddenFlags`]. The drawing updates them while it only reads the world.
#[derive(Debug, Default)]
pub struct HiddenCell(AtomicU8);

impl HiddenCell {
    pub fn get(&self) -> HiddenFlags {
        HiddenFlags(self.0.load(Relaxed))
    }
    pub fn set(&self, flags: HiddenFlags) {
        self.0.store(flags.0, Relaxed);
    }
    pub fn mark_moved(&self) {
        self.0.fetch_or(HiddenFlags::MOVED.0, Relaxed);
    }
}

/// What the walk reads of a unit on a tile (an `EEUnit*` of a tile node).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HiddenFacts {
    /// `complex_unit`
    pub complex: Option<UnitHandle>,
    /// its class's `is_obstacle`, `is_projectile`, `max_velocity`, `category`
    pub obstacle: bool,
    pub projectile: bool,
    pub max_velocity: f32,
    pub category: EEUnitCategory,
    pub resource_type: ResourceType,
    pub resource_amount: i64,
    pub hit_points: i64,
    /// its player's id (0 for none)
    pub owner: u32,
    /// `can_be_hidden` (a complex unit's)
    pub can_be_hidden: bool,
    /// `next_part` (a complex unit's)
    pub next_part: Option<UnitHandle>,
}

/// What the walk reads of the unit it updates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HiddenSelf {
    pub complex: bool,
    /// `None`: off the map
    pub tile: Option<(i64, i64)>,
    /// its class's `tile_size`
    pub tile_size: i64,
    /// (complex only) `can_be_hidden`, `is_cloakable && is_cloaked`, `is_foundation`
    pub can_be_hidden: bool,
    pub cloaked: bool,
    pub foundation: bool,
    /// (complex only) the local player is its owner, or its owner is not the local player's enemy
    pub seen_by_local: bool,
    /// `next_part` (complex only)
    pub next_part: Option<UnitHandle>,
}

/// The world the walk reads and writes.
pub trait HiddenHost {
    /// `gWorld.in_cinematic`, `gPhysics->mGameTime`
    fn in_cinematic(&self) -> bool;
    fn game_time(&self) -> i32;
    /// the units of the map's tile (x, y) in node order (None off the map; a node without a unit is left out)
    fn tile_units(&self, x: i64, y: i64) -> Option<Vec<UnitHandle>>;
    fn facts(&self, unit: UnitHandle) -> HiddenFacts;
    fn flags(&self, unit: UnitHandle) -> HiddenFlags;
    fn set_flags(&mut self, unit: UnitHandle, flags: HiddenFlags);
}

fn mark(host: &mut dyn HiddenHost, unit: UnitHandle, phase: u8) {
    host.set_flags(unit, host.flags(unit).hidden_in(phase));
}

fn clear(host: &mut dyn HiddenHost, unit: UnitHandle, flags: HiddenFlags) {
    host.set_flags(unit, host.flags(unit).without(flags));
}

/// `((gPhysics->mGameTime + 2) / 1000) % 3`, the phase a found unit is marked with
fn next_phase(host: &dyn HiddenHost) -> u8 {
    (host.game_time().wrapping_add(2) / 1000 % 3) as u8
}

/// Hidden, and its phase is due: `(signed char)(flags & 3) <= (signed char)((game_time / 1000) % 3)`
fn due(host: &dyn HiddenHost, flags: HiddenFlags) -> bool {
    flags.hidden() && i32::from(flags.phase()) <= host.game_time() / 1000 % 3
}

/// The tiles a unit is checked against, in the order the walk reads them (from the last): a large unit's own
/// tile, then its west column from the far row up and its far row from the east; a one-tile unit's own tile,
/// south, south-west and west.
fn check_tiles(x: i64, y: i64, size: i64) -> Vec<(i64, i64)> {
    let mut tiles = Vec::new();
    if size > 1 {
        tiles.push((x, y));
        let mut ty = y + size;
        while ty >= y {
            tiles.push((x - 1, ty));
            ty -= 1;
        }
        let mut tx = x - 1 + size;
        while tx >= x {
            tiles.push((tx, y + size));
            tx -= 1;
        }
    } else {
        tiles.extend([(x, y), (x, y + 1), (x - 1, y + 1), (x - 1, y)]);
    }
    tiles
}

/// Whether a unit on a checked tile hides the unit: a complex one that can be hidden and is alive (or an
/// unowned food resource that is no citizen), else a moving object that is no obstacle or projectile.
fn blocks(host: &dyn HiddenHost, node_unit: UnitHandle) -> bool {
    let f = host.facts(node_unit);
    if let Some(complex) = f.complex {
        let c = host.facts(complex);
        let resource = c.resource_type == ResourceType::FOOD
            && c.resource_amount > 0
            && c.complex.is_some()
            && c.category != EEUnitCategory::kUnitCategoryLandCitizen
            && c.category != EEUnitCategory::kUnitCategoryNavalCitizen
            && c.owner == 0;
        c.can_be_hidden && (c.hit_points > 0 || resource)
    } else {
        !f.obstacle && !f.projectile && f.max_velocity > 0.0
    }
}

/// The check of a unit against the tiles around it (`chain`: its parts are marked with it).
fn check(host: &mut dyn HiddenHost, unit: UnitHandle, me: &HiddenSelf, chain: bool) {
    clear(host, unit, HiddenFlags(HiddenFlags::HIDDEN.0 | HiddenFlags::PHASE));
    let phase = next_phase(host);
    let tiles = me.tile.map(|(x, y)| check_tiles(x, y, me.tile_size)).unwrap_or_default();
    for &(x, y) in tiles.iter().rev() {
        let Some(units) = host.tile_units(x, y) else { continue };
        if let Some(_found) = units.into_iter().find(|&u| blocks(host, u)) {
            mark(host, unit, phase);
            if chain {
                let mut part = me.next_part;
                while let Some(next) = part {
                    mark(host, next, phase);
                    part = host.facts(next).next_part;
                }
            }
            return;
        }
    }
}

/// `EEComplexUnit::UpdateHidden` (`me.complex`) or `EEUnit::UpdateHidden`: returns whether the unit is hidden
/// and no foundation.
pub fn update_hidden(host: &mut dyn HiddenHost, unit: UnitHandle, me: &HiddenSelf) -> bool {
    if me.complex {
        if let Some((x, y)) = me.tile.filter(|_| me.can_be_hidden && (!me.cloaked || me.seen_by_local)) {
            if !host.in_cinematic() {
                if host.flags(unit).moved() {
                    // the obstacles on its tile and north, north-east and east of it are hidden behind it
                    let phase = next_phase(host);
                    for (dx, dy) in [(0, 0), (0, -1), (1, -1), (1, 0)] {
                        let Some(units) = host.tile_units(x + dx, y + dy) else { continue };
                        for u in units {
                            if u == unit || !host.facts(u).obstacle {
                                continue;
                            }
                            mark(host, u, phase);
                            let mut part = host.facts(u).complex.and_then(|complex| host.facts(complex).next_part);
                            while let Some(next) = part {
                                mark(host, next, phase);
                                part = host.facts(next).next_part;
                            }
                        }
                    }
                    clear(host, unit, HiddenFlags::MOVED);
                } else {
                    clear(host, unit, HiddenFlags::HIDDEN);
                }
            }
        } else if due(host, host.flags(unit)) {
            if !host.in_cinematic() {
                check(host, unit, me, true);
            } else {
                clear(host, unit, HiddenFlags::HIDDEN);
            }
        }
    } else if !host.in_cinematic() {
        if due(host, host.flags(unit)) {
            check(host, unit, me, false);
        }
    } else {
        clear(host, unit, HiddenFlags::HIDDEN);
    }
    host.flags(unit).hidden() && !me.foundation
}

/// World-backed [`HiddenHost`] reading and updating `Unit::hidden_flags` atomically under `&World`.
struct WorldHidden<'w> {
    world: &'w crate::World,
    map: Option<MapView<'w>>,
}

impl<'w> WorldHidden<'w> {
    fn new(world: &'w crate::World) -> Self {
        // Movement and its obstacle checks must agree on the active map.
        // An unpublished staging map does not yet participate in either.
        Self { world, map: super::rec::order_map(world) }
    }
    fn unit(&self, unit: UnitHandle) -> Option<UnitView<'w>> {
        UnitView::from_world_handle(self.world, unit)
    }
    fn me(&self, unit: UnitHandle) -> Option<HiddenSelf> {
        let u = self.unit(unit)?;
        let class = u.class_in(self.world)?;
        let mut me = HiddenSelf {
            complex: u.is_complex(),
            tile: u.tile_xy(),
            tile_size: class.tile_size(),
            ..HiddenSelf::default()
        };
        if me.complex {
            let c = u.complex_fields();
            me.can_be_hidden = c.can_be_hidden;
            me.cloaked = u.cloakable() && u.cloaked();
            me.foundation = c.is_foundation;
            me.next_part = u.next_part_id().and_then(|id| self.world.units().key_of(id));
            let local = WorldView::from_world(self.world).and_then(|w| w.current_player_in(self.world));
            me.seen_by_local = match (local, u.player_in(self.world)) {
                (Some(l), Some(p)) => l.key() == p.key() || p.enemy(l.id() as usize) == 0,
                (None, _) => true,
                (Some(_), None) => false,
            };
        }
        Some(me)
    }
}

impl HiddenHost for WorldHidden<'_> {
    fn in_cinematic(&self) -> bool {
        self.world.in_cinematic()
    }
    fn game_time(&self) -> i32 {
        self.world.unit_clock().map_or(0, |p| p.game_time)
    }
    fn tile_units(&self, x: i64, y: i64) -> Option<Vec<UnitHandle>> {
        let tile = self.map?.tile(x, y)?;
        Some(tile.units_in(self.world).flatten().map(|u| u.key()).collect())
    }
    fn facts(&self, unit: UnitHandle) -> HiddenFacts {
        let Some(u) = self.unit(unit) else { return HiddenFacts::default() };
        let mut f = HiddenFacts {
            resource_type: u.resource_type(),
            resource_amount: u.resource_amount(),
            hit_points: u.hit_points(),
            owner: u.player_in(self.world).map_or(0, |p| p.id()),
            ..HiddenFacts::default()
        };
        if u.is_unit() {
            f.complex = u.complex_key_in(self.world);
            if let Some(c) = u.class_in(self.world) {
                let cf = &c.unit_class().fields;
                f.obstacle = cf.is_obstacle;
                f.projectile = cf.is_projectile;
                f.max_velocity = cf.max_velocity;
                f.category = c.category();
            }
        }
        if u.is_complex() {
            f.can_be_hidden = u.complex_fields().can_be_hidden;
            f.next_part = u.next_part_id().and_then(|id| self.world.units().key_of(id));
        }
        f
    }
    fn flags(&self, unit: UnitHandle) -> HiddenFlags {
        self.unit(unit).map_or_else(HiddenFlags::default, |u| u.hidden_flags())
    }
    fn set_flags(&mut self, unit: UnitHandle, flags: HiddenFlags) {
        if let Some(u) = self.unit(unit) {
            u.set_hidden_flags(flags);
        }
    }
}

/// Runs `UpdateHidden` directly over `&World` without acquiring any global hook or mutable `World` borrow.
pub fn update_hidden_in(world: &crate::World, unit: UnitHandle) -> bool {
    let mut host = WorldHidden::new(world);
    match host.me(unit) {
        Some(me) => update_hidden(&mut host, unit, &me),
        None => false,
    }
}

#[cfg(test)]
#[path = "hidden_tests.rs"]
mod tests;
