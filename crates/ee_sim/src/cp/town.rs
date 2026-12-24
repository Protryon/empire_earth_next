//! `EETown`'s bodies (the AI Thread cluster, round 2): a player's town as an AI area (EETown.cpp 0xabbaf..0xac7b9).
//! Its counters, continent, reach and flags are the record [`EeTownFields`] the C++ class derives from (`class EETown :
//! public EEAIArea, public EeTownFields`, ee/EETown.h, the original's names and meanings); the owner and the patrol
//! group stay the class's typed members, reached through the host. Every body is here over the town's world
//! ([`TownHost`]: the units, the area the town is, the continent manager, the patrol groups; the game's host is
//! town_game.rs over town_world.rs, Rust's whole), in the original's order of calls.

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]

use crate::ids::{PlayerHandle, TownHandle, UnitHandle};
use ee_data::known;

/// `EETown`'s counters, continent, reach and flags (+0x70 .. +0x99 in the original), then its owner and patrol group
/// (+0x68, +0x6c in the original; player/tech lane round 6: the class's last plain members). The constructor
/// value-initializes the record (null pointers) and sets the owner; the patrol group's holders write it in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EeTownFields {
    /// +0x70 the town's continent (the first tile's)
    pub continent: u16,
    /// +0x74 the town id (the constructor's)
    pub town_id: i32,
    /// +0x78 the buildings' influence (walls a tenth)
    pub value: u32,
    pub num_walls: i32,
    /// +0x80 the buildings that count (not walls or wonders)
    pub l80: i32,
    pub num_wonders: i32,
    pub num_docks: i32,
    pub num_airports: i32,
    pub num_units: i32,
    /// +0x94 the reach (squared tiles) a building may stand from the hull and join
    pub reach: i32,
    pub near_water: bool,
    pub near_map_edge: bool,
    /// +0x68 the owner (the constructor's)
    pub player: Option<PlayerHandle>,
    /// +0x6c the town's patrol group (AddUnit makes one and registers it with player; Reset releases it)
    pub patrol_group: Option<crate::ids::PatrolGroupId>,
}

impl EeTownFields {
    /// Writes the members a body changed on its copy (`after`, copied as `before`) over the World's record: a member
    /// written by nested code meanwhile (the patrol group's holders write `patrol_group` in place), which the body
    /// left alone, is kept (cp/town_game.rs `with_town`).
    pub(crate) fn merge_changed(&mut self, before: &Self, after: Self) {
        let EeTownFields {
            continent,
            town_id,
            value,
            num_walls,
            l80,
            num_wonders,
            num_docks,
            num_airports,
            num_units,
            reach,
            near_water,
            near_map_edge,
            player,
            patrol_group,
        } = after;
        macro_rules! changed {
            ($($m:ident),*) => {$(
                if $m != before.$m {
                    self.$m = $m;
                }
            )*};
        }
        changed!(
            continent,
            town_id,
            value,
            num_walls,
            l80,
            num_wonders,
            num_docks,
            num_airports,
            num_units,
            reach,
            near_water,
            near_map_edge,
            player,
            patrol_group
        );
    }
}

impl Default for EeTownFields {
    /// zero counters and flags, null pointers (the C++ value initialization)
    fn default() -> Self {
        EeTownFields {
            continent: 0,
            town_id: 0,
            value: 0,
            num_walls: 0,
            l80: 0,
            num_wonders: 0,
            num_docks: 0,
            num_airports: 0,
            num_units: 0,
            reach: 0,
            near_water: false,
            near_map_edge: false,
            player: None,
            patrol_group: None,
        }
    }
}

/// A town and its area share one entry in the world’s town store.
#[derive(Debug)]
pub struct EeCpTownObj {
    pub area: crate::astar::objects::EeAStarAreaObj,
    pub town: EeTownFields,
}

/// A building as the town reads it (`EEUnit` and its class; one host call).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeTownUnit {
    /// the class's `GetInfluence()`
    pub influence: i32,
    /// the unit's technology is a wonder
    pub wonder: bool,
    pub wall: bool,
    pub unit_type: i32,
    /// `FindAreaTile(true, 1)`
    pub area_x: i32,
    pub area_y: i32,
    /// `player`
    pub player: Option<PlayerHandle>,
}

const CONTINENT_WATER: i64 = 2;
const CONTINENT_SPACE: i64 = 4;

pub type Point = (i32, i32);

/// The live world and the simulation fixtures share these town operations.
/// Geometry uses a single borrowed World. Patrol commands own their point lists.
pub trait TownHost {
    fn unit(&self, unit: UnitHandle) -> EeTownUnit;
    fn is_town_unit(&self, unit: UnitHandle) -> bool;
    fn has_tiles(&self) -> bool;
    fn hull_contains(&self, p: Point) -> bool;
    fn hull_points(&self) -> Vec<Point>;
    fn insert_tile(&mut self, p: Point);
    fn contains_tile(&self, p: Point) -> bool;
    fn remove_tile(&mut self, p: Point);
    /// The tiles of another town, or of this one.
    fn tiles(&self, other: Option<TownHandle>) -> Vec<Point>;
    fn create(&mut self, points: &[Point]);
    fn set_hull(&mut self, points: &[Point]);
    fn clear_hull(&mut self);
    fn closest_hull(&self, p: Point) -> Point;
    fn continent_at(&self, p: Point) -> u16;
    fn connected(&self, id: u16) -> Vec<u16>;
    fn category(&self, id: u16) -> i64;
    fn closest_points(&mut self, id: u16) -> Option<(Point, Point)>;
    fn find_patrol(&mut self, f: &mut EeTownFields);
    fn new_patrol(&mut self, f: &mut EeTownFields);
    fn set_patrol(&mut self, f: &EeTownFields, points: &[Point]);
    fn drop_patrol(&mut self, f: &mut EeTownFields);
    fn flags(&self) -> (bool, bool);
}

/// The town over its record and its host.
pub struct Town<'h, H: TownHost + ?Sized> {
    h: &'h mut H,
    f: &'h mut EeTownFields,
}

impl<'h, H: TownHost + ?Sized> Town<'h, H> {
    pub fn new(h: &'h mut H, f: &'h mut EeTownFields) -> Self {
        Town { h, f }
    }

    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn set_town_id(&mut self, id: i32) {
        self.f.town_id = id;
    }

    fn f(&mut self) -> &mut EeTownFields {
        self.f
    }
    /// The patrol group found or made once the hull has two points (`!gLoadingSavedGame` already tested by the
    /// callers that need it), its points the hull's.
    fn patrol_hull(&mut self, make: bool) {
        if make && self.f.patrol_group.is_none() && self.h.hull_points().len() > 1 {
            self.h.find_patrol(self.f);
            if self.f.patrol_group.is_none() {
                self.h.new_patrol(self.f);
            }
        }
        if self.f.patrol_group.is_some() {
            let points = self.h.hull_points();
            self.h.set_patrol(self.f, &points);
        }
    }

    /// `AddUnit` (0xabc27): a building joins when it is the first or the town can take it: its tile added, the patrol
    /// group's points set to the hull, the counters (walls at a tenth of their value).
    pub fn add_unit(&mut self, unit: UnitHandle) -> bool {
        let u = self.h.unit(unit);
        let mut value = u.influence as u32;
        let mut count: i32 = 1;
        let mut result = false;
        if self.h.has_tiles() || self.can_take(unit) {
            let tile = (u.area_x, u.area_y);
            result = true;
            self.add_tile(tile);
            if !self.h.flags().0 {
                self.patrol_hull(true);
            }
            if u.wall {
                self.f().num_walls = self.f().num_walls.wrapping_add(1);
                value = (value as f32 * 0.1f32) as u32;
                count = 0;
            }
            match u.unit_type {
                known::unit::B_AIRPORT => self.f().num_airports = self.f().num_airports.wrapping_add(1),
                known::unit::B_DOCK | known::unit::B_NAVY_YARD => {
                    self.f().num_docks = self.f().num_docks.wrapping_add(1)
                }
                _ => {}
            }
            if u.wonder {
                self.f().num_wonders = self.f().num_wonders.wrapping_add(1);
                count -= 1;
            }
            let f = self.f();
            f.num_units = f.num_units.wrapping_add(1);
            if count > 0 {
                f.l80 = f.l80.wrapping_add(1);
            }
            f.value = f.value.wrapping_add(value);
        }
        result
    }

    /// `AddTile` (0xabdf3): a tile joins (the first sets the continent); the hull is made again, and the water flags
    /// worked out, unless the tile is inside the hull and not one of its points.
    pub fn add_tile(&mut self, t: Point) -> bool {
        if self.f().continent == 0 {
            self.f().continent = self.h.continent_at(t);
        }
        let remake = if self.h.hull_contains(t) {
            let on_hull = self.h.hull_points().contains(&t);
            self.h.insert_tile(t);
            on_hull
        } else {
            self.h.insert_tile(t);
            true
        };
        if remake {
            let points = self.h.tiles(None);
            self.h.create(&points);
            if !self.h.flags().0 {
                self.update_near_water();
            }
        }
        true
    }

    /// `Merge` (0xabede): the other town's counters and tiles added (the hull is not made again).
    pub fn merge(&mut self, other: TownHandle, o: &EeTownFields) {
        let points = self.h.tiles(Some(other));
        let f = self.f();
        f.num_airports = f.num_airports.wrapping_add(o.num_airports);
        f.num_units = f.num_units.wrapping_add(o.num_units);
        f.l80 = f.l80.wrapping_add(o.l80);
        f.num_docks = f.num_docks.wrapping_add(o.num_docks);
        f.value = f.value.wrapping_add(o.value);
        f.num_walls = f.num_walls.wrapping_add(o.num_walls);
        f.num_wonders = f.num_wonders.wrapping_add(o.num_wonders);
        for &t in points.iter().rev() {
            self.h.insert_tile(t);
        }
    }

    /// `Reset` (0xabf8f): the counters and continent zeroed, the reach 256, the patrol group released.
    pub fn reset(&mut self) {
        let f = self.f();
        f.num_airports = 0;
        f.num_units = 0;
        f.l80 = 0;
        f.num_docks = 0;
        f.value = 0;
        f.num_walls = 0;
        f.num_wonders = 0;
        f.continent = 0;
        f.reach = 0x100;
        self.h.drop_patrol(self.f);
    }

    /// `UpdateNearWater` (0xabfda): within 10 tiles of a connected water continent (and of a space one: the map-edge
    /// flag); the water flag returned.
    pub fn update_near_water(&mut self) -> bool {
        self.f().near_water = false;
        self.f().near_map_edge = false;
        let continent = self.f().continent;
        if continent != 0 && self.h.has_tiles() {
            let ids = self.h.connected(continent);
            for id in ids.into_iter().rev() {
                if self.f().near_water {
                    break;
                }
                let category = self.h.category(id);
                if category == CONTINENT_WATER || category == CONTINENT_SPACE {
                    if let Some(((x, y), (a, b))) = self.h.closest_points(id) {
                        let dx = x.wrapping_sub(a);
                        let dy = y.wrapping_sub(b);
                        let near = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= 100;
                        if category == CONTINENT_WATER {
                            self.f().near_water = near;
                        } else {
                            self.f().near_map_edge = near;
                        }
                    }
                }
            }
        }
        self.f().near_water
    }

    /// `RemoveUnit` (0xac351): the mirror of `AddUnit`, the counters down to 0 at least; whether its tile was in the
    /// town (true when the town cannot take it).
    pub fn remove_unit(&mut self, unit: UnitHandle) -> bool {
        let u = self.h.unit(unit);
        let mut value = u.influence as u32;
        let mut count: i32 = 1;
        let mut result = true;
        let down = |n: i32| if n > 0 { n - 1 } else { 0 };
        if self.can_take(unit) {
            result = self.remove_hull_tile((u.area_x, u.area_y));
            if u.wall {
                self.f().num_walls = down(self.f().num_walls);
                count = 0;
                value = (value as f32 * 0.1f32) as u32;
            }
            match u.unit_type {
                known::unit::B_AIRPORT => self.f().num_airports = down(self.f().num_airports),
                known::unit::B_DOCK | known::unit::B_NAVY_YARD => self.f().num_docks = down(self.f().num_docks),
                _ => {}
            }
            if u.wonder {
                self.f().num_wonders = down(self.f().num_wonders);
                count -= 1;
            }
            let f = self.f();
            f.num_units = down(f.num_units);
            if count > 0 {
                f.l80 = down(f.l80);
            }
            if f.value > value {
                f.value -= value;
            } else {
                f.value = 0;
            }
        }
        result
    }

    /// `RefreshPatrolGroup` (0xac4b6): the patrol group found or made, its points the hull's.
    pub fn refresh_patrol_group(&mut self) {
        self.patrol_hull(true);
    }

    /// `RemoveHullTile` (0xac573): a tile leaves; when it was a hull point the hull is made again (cleared when no tile
    /// is left) and the patrol points set. Whether the tile was in the town.
    pub fn remove_hull_tile(&mut self, t: Point) -> bool {
        let on_hull = self.h.hull_points().contains(&t);
        let mut result = false;
        if self.h.contains_tile(t) {
            result = true;
            self.h.remove_tile(t);
        }
        if on_hull {
            let points = self.h.tiles(None);
            let (loading, clearing) = self.h.flags();
            if !points.is_empty() {
                self.h.set_hull(&points);
                if !loading && !clearing {
                    self.update_near_water();
                }
            } else {
                self.h.clear_hull();
            }
            if !self.h.flags().0 {
                if self.f.patrol_group.is_none() {
                    self.h.find_patrol(self.f);
                }
                self.patrol_hull(false);
            }
        }
        result
    }

    /// `CanTake` (0xac6f7): an own town building belongs when the town is empty, else when it stands on the town's
    /// continent inside the hull or within the reach of its closest hull point.
    pub fn can_take(&mut self, unit: UnitHandle) -> bool {
        let mut result = false;
        let player = self.f.player;
        let u = self.h.unit(unit);
        if u.player == player && self.h.is_town_unit(unit) {
            result = !self.h.has_tiles();
            if !result {
                let t = (u.area_x, u.area_y);
                let id = self.h.continent_at(t);
                let continent = self.f().continent;
                if id == continent || continent == 0 {
                    result = self.h.hull_contains(t);
                    if !result {
                        let (x, y) = self.h.closest_hull(t);
                        let dx = x.wrapping_sub(t.0);
                        let dy = y.wrapping_sub(t.1);
                        result = dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= self.f().reach;
                    }
                } else {
                    result = false;
                }
            }
        }
        result
    }
}
