//! Wild animal herds and their AI areas. A herd runs over a local copy of its
//! record because a host call can reenter it. For example, a newborn placed
//! by `GiveBirth` joins through its player's `AssignHerds`.
//!
//! The game merges only the changed members back into the live record.

// `c_long`/`c_ulong` are 32 bits on Windows and 64 elsewhere
#![allow(clippy::unnecessary_cast, clippy::useless_conversion)]
// the original's tests read as it wrote them (`!(a < b)` is not `a >= b` for a NaN)
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::field_reassign_with_default)]

use crate::ids::{AreaRef, HerdHandle, PathRequestId, PlayerHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;

use ee_base::math::types::Ge3DPoint;
use ee_data::tables::EeDataAnimalFields;

use super::file::SaveFile;

/// `EEUnitHandle`'s none.
pub const NO_UNIT: u32 = 0xffff_ffff;

/// `U2DRectangle<long>` (its layout: bottom, left, right, top).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeHerdRect {
    pub bottom: i32,
    pub left: i32,
    pub right: i32,
    pub top: i32,
}

impl EeHerdRect {
    /// `Extend`.
    fn extend(&mut self, x: i32, y: i32) {
        self.left = self.left.min(x);
        self.right = self.right.max(x);
        self.top = self.top.min(y);
        self.bottom = self.bottom.max(y);
    }
}

/// `U2DPoint<long>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EeHerdPoint {
    pub x: i32,
    pub y: i32,
}

impl From<[i32; 2]> for EeHerdPoint {
    fn from([x, y]: [i32; 2]) -> Self {
        Self { x, y }
    }
}

impl EeHerdPoint {
    pub(crate) fn new(x: i32, y: i32) -> EeHerdPoint {
        EeHerdPoint { x, y }
    }
    /// Whether this is a tile at all: a unit off the map has the point (-10000, -10000).
    pub(super) fn on_map(self) -> bool {
        self.x != OFF_MAP
    }
}

/// The herd's lists (Rust's): the units (`units`, unit handles in the original's order) and a loaded game's area tiles (from Load to
/// RepairPointers; the original's side table).
#[derive(Default, Debug, Clone, PartialEq)]
pub struct EeHerdLists {
    pub units: Vec<u32>,
    pub(crate) loaded_tiles: Option<Vec<EeHerdPoint>>,
}

/// `EEHerd`'s members (+0x68 .. +0xf9 in the original).
#[derive(Debug, Clone, PartialEq)]
pub struct EeHerdFields {
    /// +0x84 the territory
    pub bounds2: EeHerdRect,
    /// +0x94
    pub p94: EeHerdPoint,
    /// +0x9c the target's tile
    pub center: EeHerdPoint,
    /// +0xa4 one-based animal table handle (a load's saved index until RepairPointers)
    pub animal: u64,
    /// +0xa8 `UReferenceCounter*`: a path request (cancelled through the path manager)
    pub path_request: Option<PathRequestId>,
    /// +0xac the owner (a load's saved id until RepairPointers)
    pub player: crate::units::obj_fields::ImageLink<PlayerHandle>,
    /// +0xb0 the leader (a unit handle: its id)
    pub leader: u32,
    /// +0xb4 the target (a unit handle)
    pub target: u32,
    pub fb8: f32,
    /// +0xbc the animal index (the units' class `animal_id`)
    pub animal_id: u32,
    /// +0xc0 an area serial (`gContinentManager.GetArea`)
    pub graze_area_id: u32,
    /// +0xc4 (0, 2, 3, 4, 7, 9, 0xa, 0xb)
    pub state: u32,
    pub lc8: u32,
    /// +0xcc the next birth
    pub birth_timer: u32,
    pub follow_time: u32,
    /// +0xd4 the next update
    pub next_update_time: u32,
    pub ld8: u32,
    pub chase_time: u32,
    pub hunt_time: u32,
    pub le4: u32,
    /// +0xe8 the animal's herd radius squared (the joining range)
    pub radius_squared: i32,
    /// +0xec the young ones
    pub num_young: i32,
    /// +0xf0 the most units
    pub max_units: i32,
    pub continent: u16,
    pub id: u16,
    pub breeds: bool,
    pub is_active: bool,
    /// the lists (owned by value)
    pub lists: EeHerdLists,
}

impl EeHerdFields {
    /// Restore saved IDs without requiring the player, its units or an AI
    /// driver. RepairPointers binds these links once all seats exist.
    pub(crate) fn load_saved(&mut self, major: u32, minor: u32, file: &mut SaveFile) -> i32 {
        let (mut r, v) = file.read_ulong(0);
        self.animal = u64::from(v);
        if r == 0 {
            let (r2, v) = file.read_ulong(0);
            r = r2;
            self.player = crate::units::obj_fields::ImageLink::Saved(v);
        }
        if r == 0 {
            let (r2, v) = file.read_ulong(NO_UNIT);
            r = r2;
            self.leader = v;
        }
        if r == 0 {
            let (r2, v) = file.read_ulong(NO_UNIT);
            r = r2;
            self.target = v;
            if r == 0 {
                let b = self.bounds2;
                let (r2, v) = file.read_long(b.left as i32);
                r = r2;
                self.bounds2.left = v as i32;
                if r == 0 {
                    let (r2, v) = file.read_long(b.top as i32);
                    r = r2;
                    self.bounds2.top = v as i32;
                    if r == 0 {
                        let (r2, v) = file.read_long(b.right as i32);
                        r = r2;
                        self.bounds2.right = v as i32;
                        if r == 0 {
                            let (r2, v) = file.read_long(b.bottom as i32);
                            r = r2;
                            self.bounds2.bottom = v as i32;
                        }
                    }
                }
            }
            macro_rules! rd {
                ($f:ident, ulong) => {
                    if r == 0 {
                        let (r2, v) = file.read_ulong(self.$f as u32);
                        r = r2;
                        self.$f = v as u32;
                    }
                };
                ($f:ident, long) => {
                    if r == 0 {
                        let (r2, v) = file.read_long(self.$f as i32);
                        r = r2;
                        self.$f = v as i32;
                    }
                };
            }
            if r == 0 {
                let (r2, v) = file.read_ushort(self.id);
                r = r2;
                self.id = v;
            }
            if r == 0 {
                let (r2, v) = file.read_float(self.fb8);
                r = r2;
                self.fb8 = v;
            }
            if r == 0 {
                let (r2, v) = file.read_bool(self.breeds);
                r = r2;
                self.breeds = v;
            }
            rd!(animal_id, ulong);
            rd!(graze_area_id, ulong);
            rd!(state, ulong);
            rd!(birth_timer, ulong);
            rd!(le4, ulong);
            rd!(next_update_time, ulong);
            rd!(ld8, ulong);
            rd!(radius_squared, long);
            rd!(max_units, long);
            if r == 0 {
                let (r2, v) = file.read_ushort(self.continent);
                r = r2;
                self.continent = v;
            }
            rd!(follow_time, ulong);
            if r == 0 {
                r = read_point(file, &mut self.center);
            }
            if r == 0 {
                r = read_point(file, &mut self.p94);
            }
        }
        let mut count = 0u32;
        // an earlier read error is kept
        if r == 0 {
            let (r2, v) = file.read_ulong(0);
            r = r2;
            count = v;
        }
        if r != 0 {
            return r;
        }
        if file.remaining_bytes().is_some_and(|n| count as usize > n / 4) {
            return 1;
        }
        self.lists.units.resize(count as usize, NO_UNIT);
        for i in 0..count as usize {
            if r == 0 {
                let (r2, v) = file.read_ulong(0);
                r = r2;
                self.lists.units[i] = v;
            }
        }
        macro_rules! rdu {
            ($f:ident) => {
                if r == 0 {
                    let (r2, v) = file.read_ulong(self.$f as u32);
                    r = r2;
                    self.$f = v as u32;
                }
            };
        }
        rdu!(hunt_time);
        rdu!(chase_time);
        rdu!(lc8);
        // port (0.254): the area's tiles (RepairPointers)
        if r == 0 && crate::save_versions::EESaveHasLiveState(major, minor) {
            let (r2, n) = file.read_ulong(0);
            r = r2;
            let mut tiles = Vec::new();
            let mut i = 0;
            while i < n && r == 0 {
                let mut tile = EeHerdPoint::default();
                let (r2, x) = file.read_long(tile.x as i32);
                r = r2;
                tile.x = x as i32;
                if r == 0 {
                    let (r2, y) = file.read_long(tile.y as i32);
                    r = r2;
                    tile.y = y as i32;
                }
                tiles.push(tile);
                i += 1;
            }
            if r == 0 {
                self.lists.loaded_tiles = Some(tiles);
            }
        }
        r
    }

    /// Shared by the mutable herd and the read-only candidate scan.
    pub(super) fn has_room_for(&self, u: &EeHerdUnit) -> bool {
        self.player.live() == u.player
            && self.animal_id == u.animal_id as u32
            && (self.lists.units.len() as u64) < (self.max_units as i64 as u64)
    }

    /// Writes the members a body changed on its copy (`after`, copied as `before`) over the World's record: a member
    /// written by nested code meanwhile, which the body left alone, is kept (cp/herd_game.rs `with_herd`).
    pub(crate) fn merge_changed(&mut self, before: &Self, after: Self) {
        let EeHerdFields {
            bounds2,
            p94,
            center,
            animal,
            path_request,
            player,
            leader,
            target,
            fb8,
            animal_id,
            graze_area_id,
            state,
            lc8,
            birth_timer,
            follow_time,
            next_update_time,
            ld8,
            chase_time,
            hunt_time,
            le4,
            radius_squared,
            num_young,
            max_units,
            continent,
            id,
            breeds,
            is_active,
            lists,
        } = after;
        macro_rules! changed {
            ($($m:ident),*) => {$(
                if $m != before.$m {
                    self.$m = $m;
                }
            )*};
        }
        changed!(
            bounds2,
            p94,
            center,
            animal,
            path_request,
            player,
            leader,
            target,
            fb8,
            animal_id,
            graze_area_id,
            state,
            lc8,
            birth_timer,
            follow_time,
            next_update_time,
            ld8,
            chase_time,
            hunt_time,
            le4,
            radius_squared,
            num_young,
            max_units,
            continent,
            id,
            breeds,
            is_active,
            lists
        );
    }
}

impl Default for EeHerdFields {
    fn default() -> Self {
        Self {
            bounds2: EeHerdRect::default(),
            p94: EeHerdPoint::default(),
            center: EeHerdPoint::default(),
            animal: 0,
            path_request: None,
            player: crate::units::obj_fields::ImageLink::None,
            leader: 0,
            target: 0,
            fb8: 0.0,
            animal_id: 0,
            graze_area_id: 0,
            state: 0,
            lc8: 0,
            birth_timer: 0,
            follow_time: 0,
            next_update_time: 0,
            ld8: 0,
            chase_time: 0,
            hunt_time: 0,
            le4: 0,
            radius_squared: 0,
            num_young: 0,
            max_units: 0,
            continent: 0,
            id: 0,
            breeds: false,
            is_active: false,
            lists: EeHerdLists::default(),
        }
    }
}

/// A herd and its area share one entry in the world’s area table.
#[derive(Debug)]
pub struct EeCpHerdObj {
    pub area: crate::astar::objects::EeAStarAreaObj,
    pub herd: EeHerdFields,
}

/// A unit as the herd reads it (`EEComplexUnit` and its class; one host call).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeHerdUnit {
    /// `unit_id`
    pub unit_id: u32,
    /// `EEUnitHandleID`: what a handle to it holds
    pub handle: u32,
    pub tile: EeHerdPoint,
    pub hit_points: i32,
    pub growth: f32,
    pub graze_time: u32,
    pub grow_time: u32,
    /// `mCommand ? mCommand->mType : 0`
    pub command: EEUnitActionID,
    /// `mWaypoints.size()`
    pub waypoints: i64,
    /// `held_units.size()`
    pub held: i64,
    /// `holder`
    pub holder: Option<UnitHandle>,
    /// `herd` (`EEHerd*`)
    pub herd: Option<HerdHandle>,
    pub herd_animal: Option<u64>,
    /// `player`
    pub player: Option<PlayerHandle>,
    pub last_attacker: Option<UnitHandle>,
    /// the class's `attack`, `ammo_type`, `animal_id`
    pub attack: i32,
    pub ammo_type: i32,
    pub animal_id: i32,
    pub disabled: bool,
    /// `mStats->mIsInitialized`
    pub initialized: bool,
    /// `GetGoal() != NULL`
    pub has_goal: bool,
    pub regrowing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExitState {
    Outside,
    HeadingOut,
    NeedsGoal,
}

/// The original list is stable, but each goal may move later members.
pub struct ExitWalk<'a> {
    pub(super) members: std::iter::Rev<std::slice::Iter<'a, u32>>,
    pub(super) all_outside: bool,
}

impl<'a> ExitWalk<'a> {
    pub(super) fn new(members: &'a [u32]) -> Self {
        Self { members: members.iter().rev(), all_outside: true }
    }
}

/// An edge sample is expanded by ten tiles without clamping. Pick the
/// first off-map corner in clockwise order from the top left.
pub(super) fn exit_tile(point: EeHerdPoint, mut on_map: impl FnMut(i32, i32) -> bool) -> EeHerdPoint {
    let (left, right) = (point.x.wrapping_sub(10), point.x.wrapping_add(10));
    let (top, bottom) = (point.y.wrapping_sub(10), point.y.wrapping_add(10));
    for (x, y) in [(left, top), (right, top), (right, bottom), (left, bottom)] {
        if !on_map(x, y) {
            return EeHerdPoint::new(x, y);
        }
    }
    EeHerdPoint::new(OFF_MAP, OFF_MAP)
}

/// Only ask for the closest point when the hull does not already contain
/// the animal. Both queries record their result for capture.
pub(super) fn within_radius(
    [x, y]: [i32; 2],
    radius_squared: i32,
    inside: bool,
    closest: impl FnOnce() -> (i32, i32),
) -> bool {
    if inside {
        return true;
    }
    let (cx, cy) = closest();
    let dx = cx.wrapping_sub(x);
    let dy = cy.wrapping_sub(y);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) <= radius_squared
}

pub enum Formation {
    Chase { target_id: u32 },
    MoveTo { tile: [i32; 2], continent: u16, radius: f32 },
    Surround { target: UnitHandle },
}

pub(super) fn movement_center([x, y]: [i32; 2], height: f32) -> Ge3DPoint {
    Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: if height < 0.0 { height * 0.5 } else { 0.0 } }
}

pub struct MoveGoal {
    pub forced: bool,
    pub face: bool,
    pub heading: f32,
    pub keep: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ShipSearch {
    Hunt,
    Chase,
}

pub enum TargetQuery {
    Ships(ShipSearch),
    Prey,
    /// A pursuit has ended. Drop the target before resolving the roster.
    Disengage,
    /// An attack has ended. Keep its target reference until normal teardown.
    Rest,
}

#[derive(Debug, PartialEq)]
pub enum Targets {
    Keep,
    Ships(Vec<UnitHandle>),
    Prey(Option<UnitHandle>),
    /// The roster, with a `None` for each member that is gone.
    Grazers(Vec<Option<UnitHandle>>),
}

/// Candidates are visited from last to first, preferring the earlier
/// roster entry on ties. A missing handle resets the current best.
pub(super) fn closest_prey(candidates: impl Iterator<Item = (Option<UnitHandle>, f32)>) -> Option<UnitHandle> {
    let mut target = None;
    let mut nearest = 0.;
    for (unit, d) in candidates {
        if target.is_none() || d <= nearest {
            target = unit;
            nearest = d;
        }
    }
    target
}

impl ShipSearch {
    /// Chase keeps a moving target and its original search rectangle.
    /// Hunt refreshes the rectangle after dropping the old target.
    pub(super) fn keep_target(self, unit: &Member) -> bool {
        self == Self::Chase && unit.alive().is_some() && unit.tile.on_map() && unit.waypoints > 1
    }
}
/// `kHeightEpsilon`.
const HEIGHT_EPSILON: f32 = 0.01;
/// a unit off the map (`GetTileX()`).
pub(super) const OFF_MAP: i32 = crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP;

/// Visit in reverse order. A zero distance resets the best comparison,
/// and ties replace the previous choice.
pub(super) fn nearest_herd(herds: &[HerdHandle], mut distance: impl FnMut(HerdHandle) -> f32) -> Option<HerdHandle> {
    let mut best = 0.0;
    let mut chosen = None;
    for &herd in herds.iter().rev() {
        let d = distance(herd);
        if best == 0.0 || d <= best {
            chosen = Some(herd);
            best = d;
        }
    }
    chosen
}

/// Use explicit tiles for new territories and the live roster for a loaded one.
pub enum HerdTerritory<'a> {
    Tiles(&'a [EeHerdPoint]),
    Restore { fields: &'a mut EeHerdFields, keep_continent: bool },
}

pub enum GrazeTimers<'a> {
    Joined { unit: UnitHandle, time: u32, ids: &'a [u32] },
    Set { units: &'a [Option<UnitHandle>], time: u32 },
}

/// Facts available directly on a saved member. Re-resolve after a goal,
/// reference-release callback instead of keeping a roster snapshot.
#[derive(Clone, Copy, Default)]
pub struct Member {
    pub handle: Option<UnitHandle>,
    pub tile: EeHerdPoint,
    pub hit_points: i32,
    pub herd: Option<HerdHandle>,
    pub growth: f32,
    pub has_goal: bool,
    pub waypoints: usize,
}

/// PickLeader keeps the first member on an HP tie. A member that is gone has no handle.
pub(super) fn leader_candidate(members: impl Iterator<Item = Member>) -> Option<UnitHandle> {
    let mut best = Member::default();
    for member in members {
        if best.handle.is_none() || member.hit_points > best.hit_points {
            best = member;
        }
    }
    best.handle
}

impl Member {
    /// The unit, while it lives.
    fn alive(self) -> Option<UnitHandle> {
        self.handle.filter(|_| self.hit_points > 0)
    }
}

pub trait HerdHost {
    fn random_long(&mut self, min: i32, max: i32, sim_world: &mut crate::World) -> i32;
    fn cancel_request(&mut self, request: PathRequestId, sim_world: &mut crate::World);
    /// The `EEHerd*` the herd is.
    fn this(&self) -> Option<HerdHandle>;
    /// All zero without a unit, as for one that is gone.
    fn unit(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> EeHerdUnit;
    fn member(&mut self, id: u32, sim_world: &crate::World) -> Member;
    fn reference(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    fn dereference(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    fn set_herd(&mut self, u: UnitHandle, herd: Option<HerdHandle>, sim_world: &mut crate::World);
    /// Joined animals also need the live roster after the draw.
    fn set_graze(
        &mut self,
        timers: GrazeTimers<'_>,
        sim_world: &mut crate::World,
    ) -> Option<(Vec<EeHerdPoint>, EeHerdUnit)>;
    fn draw(&mut self, sim_world: &mut crate::World) -> f32;
    fn game_time(&mut self) -> i32;
    /// Resolve the leader and candidates before releasing the old target.
    /// Recheck the live terrain and prey roster after its destructor.
    fn targets(&mut self, query: TargetQuery, fields: &EeHerdFields, sim_world: &mut crate::World) -> Targets;
    fn area_create(&mut self, territory: HerdTerritory<'_>, sim_world: &mut crate::World) -> EeHerdRect;
    fn stand(&mut self, u: UnitHandle, x: i32, y: i32, members: &[u32], sim_world: &crate::World) -> bool;
    fn animal(&mut self, index: i32) -> u64;
    fn flee(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    fn can_damage(&mut self, unit: UnitHandle, ammo: i32, sim_world: &crate::World) -> bool;
    fn clear_attacker(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    /// A held animal and its growth.
    fn held(&mut self, u: UnitHandle, index: usize, sim_world: &crate::World) -> Option<(UnitHandle, f32)>;
    fn waypoint(&mut self, u: Option<UnitHandle>, index: usize, sim_world: &crate::World) -> Ge3DPoint;
    fn position(&mut self, u: Option<UnitHandle>, sim_world: &crate::World) -> Ge3DPoint;
    fn distance_squared(&mut self, a: Option<UnitHandle>, b: Option<UnitHandle>, sim_world: &crate::World) -> f32;
    fn next_exit(
        &mut self,
        walk: &mut ExitWalk<'_>,
        sim_world: &mut crate::World,
    ) -> Option<(Option<UnitHandle>, EeHerdPoint)>;
    fn flags(&mut self) -> (bool, bool);
    /// A goal is made even for a member that is gone, and deleted again.
    fn goal_attack(&mut self, u: Option<UnitHandle>, target: Option<UnitHandle>, sim_world: &mut crate::World) -> bool;
    fn goal_move(
        &mut self,
        u: Option<UnitHandle>,
        at: Ge3DPoint,
        move_goal: MoveGoal,
        sim_world: &mut crate::World,
    ) -> bool;
    fn animal_fields(&mut self, animal: u64) -> EeDataAnimalFields;
}

/// Continue the resting roster after each draw, goal or birth. The original
/// member IDs stay ordered while each lookup observes the live generation.
pub struct GrazingWalk {
    pub(super) remaining: usize,
    pub(super) time: u32,
    pub(super) check: Option<(UnitHandle, EeHerdPoint, u16)>,
    pub(super) prefer_young: Option<bool>,
}

pub enum Grazing {
    Sample { unit: UnitHandle, area: Option<AreaRef>, tile: EeHerdPoint, continent: u16 },
    Move { unit: UnitHandle, tile: EeHerdPoint, side: i32 },
    ChooseMother,
    ResetBirthTimer,
}

impl GrazingWalk {
    pub(super) fn next_id(&mut self, fields: &EeHerdFields) -> Option<u32> {
        self.remaining = self.remaining.checked_sub(1)?;
        Some(fields.lists.units[self.remaining])
    }

    pub(super) fn due(&self, fields: &EeHerdFields, u: &EeHerdUnit) -> bool {
        !u.disabled
            && u.tile.on_map()
            && matches!(u.command, EEUnitActionID::kActionIdle | EEUnitActionID::kActionCircle)
            && fields.state == 0
            && u.initialized
            && u.graze_time < self.time
            && u.holder.is_none()
    }

    pub(super) fn birth_due(&self, fields: &EeHerdFields) -> bool {
        fields.breeds
            && (fields.lists.units.len() as u64) < (fields.max_units as i64 as u64)
            && fields.birth_timer < self.time
    }
}

/// In reverse roster order the first unencumbered adult wins, unless the
/// rare draw prefers a parent already holding one or two young. The legacy
/// fallback remembers the last adult but tests the smallest held count.
pub(super) fn find_mother(
    animals: impl Iterator<Item = (Option<UnitHandle>, EeHerdUnit)>,
    prefer_young: bool,
) -> Option<UnitHandle> {
    let mut free = None;
    let mut best = None;
    let mut count = i64::MAX;
    for (handle, u) in animals {
        if !u.tile.on_map() || u.disabled {
            continue;
        }
        if prefer_young && (1..=2).contains(&u.held) {
            return handle;
        }
        if u.growth != 1.0 || free.is_some() {
            continue;
        }
        if u.held == 0 {
            if !prefer_young {
                return handle;
            }
            free = handle;
        } else {
            best = handle;
            count = count.min(u.held);
        }
    }
    if free.is_some() {
        free
    } else if count <= 2 {
        best
    } else {
        None
    }
}

/// Only physics updates may move formations or advance births and growth.
pub trait HerdTickHost: HerdHost {
    fn area_point(&mut self, area: AreaRef, sim_world: &mut crate::World) -> EeHerdPoint;
    /// The members in roster order, `None` for each that is gone, and the slots.
    fn formation(
        &mut self,
        plan: Formation,
        ids: &[u32],
        sim_world: &mut crate::World,
    ) -> (Vec<Option<UnitHandle>>, Vec<Slot>);
    fn next_grazing(
        &mut self,
        walk: &mut GrazingWalk,
        fields: &EeHerdFields,
        sim_world: &mut crate::World,
    ) -> Option<Grazing>;
}

/// A slot of a placed formation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    pub position: Ge3DPoint,
    pub heading: f32,
}

/// The herd over its record and its host.
pub struct Herd<'h, H: HerdHost + ?Sized> {
    h: &'h mut H,
    f: &'h mut EeHerdFields,
}

impl<'h, H: HerdHost + ?Sized> Herd<'h, H> {
    pub fn new(h: &'h mut H, f: &'h mut EeHerdFields) -> Self {
        Herd { h, f }
    }

    fn f(&mut self) -> &mut EeHerdFields {
        self.f
    }
    fn lists(&mut self) -> &mut EeHerdLists {
        &mut self.f.lists
    }
    /// Initializes leader and target handles to `NO_UNIT` on a freshly allocated herd.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn reset_handles(&mut self) {
        self.f().leader = NO_UNIT;
        self.f().target = NO_UNIT;
    }

    fn unit_count(&mut self) -> usize {
        self.lists().units.len()
    }
    fn unit_handle(&mut self, i: usize) -> u32 {
        self.lists().units[i]
    }
    fn animal(&mut self) -> EeDataAnimalFields {
        let a = self.f().animal;
        self.h.animal_fields(a)
    }

    /// `units[i]` as the original's handle read it.
    fn unit_at(&mut self, i: usize, sim_world: &crate::World) -> Member {
        let handle = self.unit_handle(i);
        self.h.member(handle, sim_world)
    }
    fn random_float(&mut self, min: f32, max: f32, sim_world: &mut crate::World) -> f32 {
        self.h.draw(sim_world) * (max - min) + min
    }
    fn stand(&mut self, u: UnitHandle, x: i32, y: i32, sim_world: &crate::World) -> bool {
        self.h.stand(u, x, y, &self.f.lists.units, sim_world)
    }

    // ---- the record's own steps
    /// `ReleaseLeader`.
    fn release_leader(&mut self, sim_world: &mut crate::World) {
        let leader = self.f().leader;
        if let Some(p) = self.h.member(leader, sim_world).handle {
            self.h.dereference(p, sim_world);
        }
        self.f().leader = NO_UNIT;
    }
    /// `ReleaseTarget`.
    fn release_target(&mut self, sim_world: &mut crate::World) {
        let target = self.f().target;
        if let Some(p) = self.h.member(target, sim_world).handle {
            self.h.dereference(p, sim_world);
        }
        self.f().target = NO_UNIT;
    }
    fn target(&mut self, sim_world: &crate::World) -> Member {
        let target = self.f().target;
        self.h.member(target, sim_world)
    }

    /// The constructor's body (`EEHerd(player, animal, id)` after `Clear`).
    pub fn construct(&mut self, player: PlayerHandle, animal_index: i32, id: u16, sim_world: &mut crate::World) {
        self.f().leader = NO_UNIT;
        self.f().path_request = None;
        self.f().target = NO_UNIT;
        self.clear(sim_world);
        self.f().player = crate::units::obj_fields::ImageLink::Live(player);
        self.f().id = id;
        self.f().animal_id = animal_index as u32;
        let animal = self.h.animal(animal_index);
        self.f().animal = animal;
        self.f().path_request = None;
        let a = self.animal();
        self.f().radius_squared = a.herd_radius.wrapping_mul(a.herd_radius);
        self.f().breeds = a.breeds;
        if self.f().breeds {
            let t = self.h.random_long(a.min_birth_interval, a.max_birth_interval, sim_world);
            self.f().birth_timer = t as u32;
        }
        let n = self.h.random_long(a.min_herd_size, a.max_herd_size, sim_world);
        self.f().max_units = n;
    }

    /// `Clear`: no units, looks, path request, leader or target; the timers and state zeroed (the area kind is the
    /// C++'s: `SetAreaType(kAIAreaHerd)`).
    pub fn clear(&mut self, sim_world: &mut crate::World) {
        self.clear_units(sim_world);
        self.f().bounds2 = EeHerdRect::default();
        self.f().center = EeHerdPoint::default();
        self.f().animal = 0;
        self.f().player = crate::units::obj_fields::ImageLink::None;
        if let Some(request) = self.f().path_request {
            // `gPathManager.CancelAutoPathRequest(request)`, then `request->Dereference()` (request.rs)
            // SAFETY: the herd's reference to its live request
            self.h.cancel_request(request, sim_world);
            self.f().path_request = None;
        }
        self.release_leader(sim_world);
        self.release_target(sim_world);
        let f = self.f();
        f.num_young = 0;
        f.p94 = EeHerdPoint::default();
        f.fb8 = 0.0;
        f.follow_time = 0;
        f.graze_area_id = 0;
        f.state = 0;
        f.birth_timer = 0;
        f.le4 = 0;
        f.next_update_time = 0;
        f.ld8 = 0;
        f.max_units = 0;
        f.continent = 0;
        f.id = 0;
        f.breeds = false;
        f.lc8 = 0;
        f.chase_time = 0;
        f.hunt_time = 0;
        f.animal_id = 0x3e8;
        f.radius_squared = 0x169;
        f.is_active = true;
    }

    /// `ClearUnits`: every unit released (those still in this herd detached), the looks forgotten (not unloaded).
    pub fn clear_units(&mut self, sim_world: &mut crate::World) {
        let this = self.h.this();
        for i in (0..self.unit_count()).rev() {
            let u = self.unit_at(i, sim_world);
            let Some(handle) = u.handle else { continue };
            if u.herd == this {
                self.h.set_herd(handle, None, sim_world);
            }
            self.h.dereference(handle, sim_world);
        }
        self.lists().units.clear();
    }

    /// `AddUnit`: an animal joins (unchecked once the herd has tiles, else if `CanTake` accepts it); the area is made
    /// again when it is adult or the territory small.
    pub(super) fn join(&mut self, unit: UnitHandle, (u, continent): (EeHerdUnit, u16), sim_world: &mut crate::World) {
        if u.growth != 1.0 {
            self.f().num_young = self.f().num_young.wrapping_add(1);
        }
        self.f().continent = continent;
        self.lists().units.push(u.handle);
        self.f().is_active = u.initialized;
        let graze_time = u.graze_time;
        let a = self.animal();
        let now = self.h.game_time();
        let time = if now >= 0 {
            let r = self.h.random_long(a.min_graze_time, a.max_graze_time, sim_world);
            now.wrapping_add(r) as u32
        } else {
            graze_time.wrapping_add(a.min_graze_time as u32)
        };
        let (tiles, u) = self
            .h
            .set_graze(GrazeTimers::Joined { unit, time, ids: &self.f.lists.units }, sim_world)
            .expect("joining roster");
        let b = self.f().bounds2;
        if u.growth == 1.0 || (b.right.wrapping_sub(b.left) <= 4 && b.bottom.wrapping_sub(b.top) <= 4) {
            self.create(&tiles, sim_world);
        }
        if self.h.unit(Some(unit), sim_world).regrowing {
            self.f().state = 10;
        }
    }

    /// `HandleUnitHit`: a predator strikes back one time in four at an attacker it can hurt, else the animal flees;
    /// its last attacker is forgotten.
    pub(super) fn handle_unit_hit(&mut self, unit: UnitHandle, u: EeHerdUnit, sim_world: &mut crate::World) {
        let attacker = u.last_attacker;
        let herd = u.herd;
        let herd_animal = if herd == self.h.this() { self.f.animal } else { u.herd_animal.expect("live herd fields") };
        let predator = self.h.animal_fields(herd_animal).is_predator;
        if predator && !(self.h.draw(sim_world) < 0.75) {
            if let Some(attacker) = attacker {
                if u.attack > 0 && self.h.can_damage(attacker, u.ammo_type, sim_world) {
                    self.attack(attacker, &[Some(unit)], sim_world);
                }
            }
        } else {
            self.h.flee(unit, sim_world);
        }
        self.h.clear_attacker(unit, sim_world);
    }

    /// `Attack`: an attack goal per unit, from the last.
    pub(super) fn attack(&mut self, target: UnitHandle, units: &[Option<UnitHandle>], sim_world: &mut crate::World) {
        for &u in units.iter().rev() {
            self.h.goal_attack(u, Some(target), sim_world);
        }
    }

    /// `Attack` over the herd's own list (read live, as the original's reference was).
    fn attack_all(&mut self, target: Option<UnitHandle>, sim_world: &mut crate::World) {
        for i in (0..self.unit_count()).rev() {
            let u = self.unit_at(i, sim_world);
            self.h.goal_attack(u.handle, target, sim_world);
        }
    }

    fn target_moving(&mut self, sim_world: &crate::World) -> bool {
        ShipSearch::Chase.keep_target(&self.target(sim_world))
    }

    /// `Chase`: on a water continent, a random moving ship when the target is lost; the herd circles it or heads for
    /// one of its next waypoints. Whether there is a live moving target.
    pub fn chase(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        if let Targets::Ships(targets) = self.h.targets(TargetQuery::Ships(ShipSearch::Chase), self.f, sim_world) {
            self.f.target = NO_UNIT;
            if !targets.is_empty() {
                let i = self.h.random_long(0, (targets.len() as i32).wrapping_sub(1), sim_world);
                let t = targets[i as usize];
                let handle = self.h.unit(Some(t), sim_world).handle;
                self.f().target = handle;
                self.h.reference(t, sim_world);
                let u = self.h.unit(Some(t), sim_world);
                self.f().center = u.tile;
            }
        }
        if self.target_moving(sim_world) {
            let plan = Formation::Chase { target_id: self.f.target };
            let (mut units, slots) = self.h.formation(plan, &self.f.lists.units, sim_world);
            while let Some(&u) = units.last() {
                let info = self.h.unit(u, sim_world);
                if info.tile.on_map() && !info.disabled {
                    let mut heading = 0.0;
                    let mut face = false;
                    let location;
                    let target = self.target(sim_world).handle;
                    if self.h.distance_squared(u, target, sim_world) > 9.0 && !slots.is_empty() {
                        let i = self.h.random_long(0, (slots.len() as i32).wrapping_sub(1), sim_world) as usize;
                        location = slots[i].position;
                        face = true;
                        heading = slots[i].heading;
                    } else {
                        let waypoint = self.h.random_long(1, 7, sim_world);
                        // An out-of-range draw reads the zero location. Look up
                        // the waypoint after the draw from the retained ship.
                        location = self.h.waypoint(target, waypoint as usize, sim_world);
                    }
                    self.h.goal_move(u, location, MoveGoal { forced: true, face, heading, keep: false }, sim_world);
                }
                units.pop();
            }
            true
        } else {
            self.release_target(sim_world);
            false
        }
    }

    /// `MoveTo`: every animal walks through all the slots of a ring of `radius` round the tile (on the herd's
    /// continent). Whether any animal was ordered.
    pub fn move_to(&mut self, x: i32, y: i32, radius: u32, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let mut result = false;
        let plan = Formation::MoveTo { tile: [x, y], continent: self.f.continent, radius: radius as f32 };
        let (mut units, slots) = self.h.formation(plan, &self.f.lists.units, sim_world);
        while let Some(&u) = units.last() {
            let info = self.h.unit(u, sim_world);
            if info.tile.on_map() && !info.disabled {
                result = true;
                for slot in slots.iter().rev() {
                    self.h.goal_move(
                        u,
                        slot.position,
                        MoveGoal { forced: false, face: true, heading: slot.heading, keep: true },
                        sim_world,
                    );
                }
            }
            units.pop();
        }
        result
    }

    /// `Hunt`: on a water continent, a random fishing boat to circle. Whether the herd was ordered.
    pub fn hunt(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let Targets::Ships(units) = self.h.targets(TargetQuery::Ships(ShipSearch::Hunt), self.f, sim_world) else {
            return false;
        };
        self.f.target = NO_UNIT;
        if units.is_empty() {
            return false;
        }
        let i = self.h.random_long(0, (units.len() as i32).wrapping_sub(1), sim_world);
        let t = units[i as usize];
        let info = self.h.unit(Some(t), sim_world);
        self.f().target = info.handle;
        self.h.reference(t, sim_world);
        let info = self.h.unit(Some(t), sim_world);
        self.f().center = info.tile;
        let radius = self.h.random_long(2, 5, sim_world);
        self.move_to(info.tile.x, info.tile.y, radius as u32, sim_world)
    }

    /// `PickLeader`: the unit with the most hit points leads, with the leader's look (the old one's back).
    pub fn pick_leader(&mut self, sim_world: &mut crate::World) {
        let best = leader_candidate((0..self.unit_count()).map(|i| self.unit_at(i, sim_world)));
        let leader = self.f().leader;
        let leader = self.h.member(leader, sim_world).handle;
        let Some(best) = best.filter(|_| best != leader) else { return };
        self.release_leader(sim_world);
        self.f().leader = self.h.unit(Some(best), sim_world).handle;
        self.h.reference(best, sim_world);
    }

    /// `Create` (the area's override): the area made, then (unless a load) the territory widened by a random
    /// margin; then `PickLeader`. A 0.254 save's loaded area keeps its territory and leader.
    pub fn create(&mut self, tiles: &[EeHerdPoint], sim_world: &mut crate::World) {
        let bounds = self.h.area_create(HerdTerritory::Tiles(tiles), sim_world);
        self.finish_area(bounds, sim_world);
    }
    fn finish_area(&mut self, bounds: EeHerdRect, sim_world: &mut crate::World) {
        let (loading, _) = self.h.flags();
        if loading && self.lists().loaded_tiles.is_some() {
            return;
        }
        let b = self.f().bounds2;
        let big = b.right.wrapping_sub(b.left) > 4 || b.bottom.wrapping_sub(b.top) > 4;
        if !(loading && big) {
            self.f().bounds2 = bounds;
            let a = self.animal();
            let margin = self.h.random_long(
                a.max_territory_margin.wrapping_sub(a.min_territory_margin) / 2,
                a.max_territory_margin,
                sim_world,
            );
            let b = self.f().bounds2;
            let y = b.top.wrapping_sub(margin).max(0);
            let x = b.left.wrapping_sub(margin).max(0);
            self.f().bounds2.extend(x, y);
            let b = self.f().bounds2;
            self.f().bounds2.extend(b.right.wrapping_add(margin), b.bottom.wrapping_add(margin));
        }
        self.pick_leader(sim_world);
    }

    /// Try the supplied sample before drawing another. A failed search
    /// still passes the final tile through the live continent check.
    fn graze_tile(
        &mut self,
        unit: UnitHandle,
        area: Option<AreaRef>,
        mut tile: EeHerdPoint,
        sim_world: &mut crate::World,
    ) -> EeHerdPoint
    where
        H: HerdTickHost,
    {
        let mut found = false;
        if let Some(area) = area {
            for attempt in 0..15 {
                if attempt != 0 {
                    tile = self.h.area_point(area, sim_world);
                }
                if self.stand(unit, tile.x, tile.y, sim_world) {
                    found = true;
                    break;
                }
            }
        }
        let mut j = 0;
        while j < 15 && !found {
            tile = self.random_tile(sim_world);
            found = self.stand(unit, tile.x, tile.y, sim_world);
            j += 1;
        }
        tile
    }

    fn graze(
        &mut self,
        walk: &GrazingWalk,
        unit: UnitHandle,
        mut tile: EeHerdPoint,
        side: i32,
        sim_world: &mut crate::World,
    ) {
        let time = walk.time;
        let mut tried = Vec::new();
        let mut location = Ge3DPoint::default();
        location.x = tile.x as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
        location.y = tile.y as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
        let a = self.animal();
        let moved = self.h.goal_move(
            Some(unit),
            location,
            MoveGoal { forced: !a.is_predator, face: false, heading: 0.0, keep: false },
            sim_world,
        );
        let r = self.h.random_long(a.min_graze_time, a.max_graze_time, sim_world);
        self.h.set_graze(GrazeTimers::Set { units: &[Some(unit)], time: (r as u32).wrapping_add(time) }, sim_world);
        let held = if moved { self.h.unit(Some(unit), sim_world).held } else { 0 };
        if held == 0 {
            return;
        }
        let start = tile;
        let top = start.y.wrapping_sub(1).max(0);
        let left = start.x.wrapping_sub(1).max(0);
        let limit = side.wrapping_sub(1);
        let right = start.x.wrapping_add(1).min(limit);
        let bottom = start.y.wrapping_add(1).min(limit);
        for k in (0..held).rev() {
            let child = self.h.held(unit, k as usize, sim_world);
            let young = child.map(|(young, _)| young);
            tile = start;
            if let Some((young, _)) = child.filter(|&(_, growth)| growth > 0.79) {
                let mut found = false;
                let mut other = EeHerdPoint::default();
                let mut m = 0;
                while !found && m < 5 {
                    other.x = self.h.random_long(0, right.wrapping_sub(left), sim_world).wrapping_add(left);
                    other.y = self.h.random_long(0, bottom.wrapping_sub(top), sim_world).wrapping_add(top);
                    if !tried.contains(&other) {
                        found = self.stand(young, other.x, other.y, sim_world);
                    }
                    m += 1;
                }
                if found {
                    tried.push(other);
                    tile = other;
                }
            }
            location.x = tile.x as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
            location.y = tile.y as f32 + self.random_float(HEIGHT_EPSILON, 0.99, sim_world);
            self.h.goal_move(
                young,
                location,
                MoveGoal { forced: !a.is_predator, face: false, heading: 0.0, keep: false },
                sim_world,
            );
            let r = self.h.random_long(a.min_graze_time, a.max_graze_time, sim_world);
            self.h.set_graze(GrazeTimers::Set { units: &[young], time: (r as u32).wrapping_add(time) }, sim_world);
        }
    }

    /// `GetRandomTile`: a random tile of the territory.
    fn random_tile(&mut self, sim_world: &mut crate::World) -> EeHerdPoint {
        let b = self.f().bounds2;
        let x = self.h.random_long(0, b.right.wrapping_sub(b.left), sim_world);
        let px = b.left.wrapping_add(x);
        let b = self.f().bounds2;
        let y = self.h.random_long(0, b.bottom.wrapping_sub(b.top), sim_world);
        EeHerdPoint::new(px, b.top.wrapping_add(y))
    }

    /// `FollowNearestHerd`: the herd surrounds the animal nearest its leader in the nearest other herd of another,
    /// harmless animal on its continent. Whether the herd has a target.
    fn follow_nearest_herd(&mut self, sim_world: &mut crate::World) -> bool
    where
        H: HerdTickHost,
    {
        let Targets::Prey(target) = self.h.targets(TargetQuery::Prey, self.f, sim_world) else { return false };
        self.f.target = NO_UNIT;
        if let Some(target) = target {
            self.surround(target, sim_world);
        }
        self.target(sim_world).handle.is_some()
    }

    /// Dispatch the state after the player's growth and holder releases.
    pub fn update(&mut self, time: u32, sim_world: &mut crate::World)
    where
        H: HerdTickHost,
    {
        let mut delay: u32 = 1000;
        match self.f().state {
            0 => delay = self.update_resting(time, sim_world),
            2 => delay = self.update_surrounding(time, sim_world),
            3 => delay = self.update_attacking(time, sim_world),
            4 => delay = 1000,
            7 => delay = self.update_chasing(time, sim_world),
            9 => delay = self.update_hunting(time, sim_world),
            0xa => delay = self.update_leaving(sim_world),
            _ => {}
        }
        self.f().next_update_time = delay.wrapping_add(time);
    }

    /// `RemoveUnit`: an animal leaves (leader, herd link, look); the area is made again once the herd is empty.
    pub fn remove_unit(&mut self, unit: UnitHandle, sim_world: &mut crate::World) -> bool {
        let mut tiles = Vec::new();
        let mut at = None;
        for i in 0..self.unit_count() {
            if self.unit_at(i, sim_world).handle == Some(unit) {
                at = Some(i);
                break;
            }
        }
        let Some(at) = at else {
            return false;
        };
        self.lists().units.remove(at);
        self.h.dereference(unit, sim_world);
        for i in (0..self.unit_count()).rev() {
            tiles.push(self.unit_at(i, sim_world).tile);
        }
        let leader = self.f().leader;
        if Some(unit) == self.h.member(leader, sim_world).handle {
            self.release_leader(sim_world);
        }
        let this = self.h.this();
        let u = self.h.unit(Some(unit), sim_world);
        if u.herd == this && u.herd.is_some() {
            self.h.set_herd(unit, None, sim_world);
        }
        let (_, clearing) = self.h.flags();
        if !clearing && tiles.is_empty() {
            self.create(&tiles, sim_world);
        }
        true
    }

    /// `HasUnit`.
    pub fn has_unit(&mut self, unit: UnitHandle, sim_world: &crate::World) -> bool {
        (0..self.unit_count()).any(|i| self.unit_at(i, sim_world).handle == Some(unit))
    }

    /// Resolve before shuffling. Draws may change the live roster, so use
    /// the handles from that snapshot for the subsequent timer writes.
    fn reset_graze_times(&mut self, index: Option<i32>, sim_world: &mut crate::World) {
        let query = if index.is_some() { TargetQuery::Rest } else { TargetQuery::Disengage };
        let Targets::Grazers(mut units) = self.h.targets(query, self.f, sim_world) else {
            unreachable!("resting roster")
        };
        if index.is_none() {
            self.f.target = NO_UNIT;
        }
        if !units.is_empty() {
            // Dinkum's random_shuffle (EEAIRandomShuffle): a draw of GetRandom(0, count - 1) per position from the second
            for (count, at) in (2 as i32..).zip(1..units.len()) {
                let j = self.h.random_long(0, (count - 1).max(0), sim_world);
                units.swap(at, j as usize);
            }
        }
        if let Some(count) = index.and_then(|n| usize::try_from(n).ok()) {
            units.truncate(count);
        }
        if !units.is_empty() {
            self.h.set_graze(GrazeTimers::Set { units: &units, time: 0 }, sim_world);
        }
    }

    /// `Surround`: the herd on a ring round the target (the nearest animal to each slot, from the last); it becomes
    /// the target.
    fn surround(&mut self, target: UnitHandle, sim_world: &mut crate::World)
    where
        H: HerdTickHost,
    {
        let (mut units, mut slots) = self.h.formation(Formation::Surround { target }, &self.f.lists.units, sim_world);
        while !units.is_empty() && !slots.is_empty() {
            let mut best = None;
            let mut best_index = 0usize;
            let mut best_distance = -1.0f32;
            let slot = *slots.last().unwrap();
            for i in (0..units.len()).rev() {
                let p = self.h.position(units[i], sim_world);
                let d = slot.position.distance_to_squared(p);
                if best_distance != -1.0 && !(d < best_distance) {
                    continue;
                }
                best = units[i];
                best_index = i;
                best_distance = d;
            }
            units.remove(best_index);
            self.h.goal_move(
                best,
                slot.position,
                MoveGoal { forced: false, face: true, heading: slot.heading, keep: false },
                sim_world,
            );
            slots.pop();
        }
        self.h.reference(target, sim_world);
        self.release_target(sim_world);
        let u = self.h.unit(Some(target), sim_world);
        self.f().target = u.handle;
        self.f().center = u.tile;
    }

    /// `UpdateSurrounding` (state 2): the herd follows the moving target and attacks once the follow timer runs out;
    /// it rests again when the target is gone.
    fn update_surrounding(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let t = self.target(sim_world);
        if let Some(target) = t.alive() {
            if t.tile != self.f().center {
                self.surround(target, sim_world);
            }
            if self.f().follow_time <= time {
                let t = self.target(sim_world);
                self.attack_all(t.handle, sim_world);
                self.f().state = 3;
            }
        } else {
            self.reset_graze_times(None, sim_world);
            self.f().state = 0;
        }
        2000
    }

    /// `UpdateChasing` (state 7).
    fn update_chasing(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let mut following = true;
        let t = self.target(sim_world);
        if t.alive().is_some() && self.f().chase_time > time {
            let tile = t.tile;
            if distance_squared_f(tile, self.f().center) > 9.0 {
                following = self.chase(sim_world);
                self.f().center = tile;
            }
        } else {
            following = false;
        }
        if following {
            return 1000;
        }
        self.reset_graze_times(None, sim_world);
        self.f().state = 0;
        let a = self.animal();
        let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
        self.f().chase_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateHunting` (state 9).
    fn update_hunting(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let t = self.target(sim_world);
        if t.alive().is_some() && self.f().hunt_time > time {
            let tile = t.tile;
            if tile == self.f().center {
                return 1000;
            }
            let radius = self.h.random_long(2, 5, sim_world);
            let following = self.move_to(tile.x, tile.y, radius as u32, sim_world);
            self.f().center = tile;
            if following {
                return 1000;
            }
        }
        self.reset_graze_times(None, sim_world);
        self.f().state = 0;
        let a = self.animal();
        let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
        self.f().hunt_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateAttacking` (state 3).
    fn update_attacking(&mut self, time: u32, sim_world: &mut crate::World) -> u32 {
        let t = self.target(sim_world);
        if t.alive().is_some() {
            for i in (0..self.unit_count()).rev() {
                let u = self.unit_at(i, sim_world);
                if u.has_goal {
                    continue;
                }
                let target = self.target(sim_world).handle;
                self.h.goal_attack(u.handle, target, sim_world);
            }
        } else {
            let n = (self.unit_count() as i32).wrapping_sub(1);
            let index = self.h.random_long(0, n, sim_world);
            self.reset_graze_times(Some(index), sim_world);
            let a = self.animal();
            let r = self.h.random_long(a.min_rest_interval, a.max_rest_interval, sim_world);
            self.f().follow_time = (r as u32).wrapping_add(time);
            self.f().state = 0;
        }
        1000
    }

    /// `UpdateResting` (state 0): idle animals graze, a birth when due, a chase (animal 0xb), a hunt (0xa) or a
    /// predator's following the nearest herd.
    fn update_resting(&mut self, time: u32, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        if !self.f().is_active {
            return 1000;
        }
        let mut walk = GrazingWalk { remaining: self.unit_count(), time, check: None, prefer_young: None };
        while let Some(next) = self.h.next_grazing(&mut walk, self.f, sim_world) {
            match next {
                Grazing::Sample { unit, area, tile, continent } => {
                    let tile = self.graze_tile(unit, area, tile, sim_world);
                    walk.check = Some((unit, tile, continent));
                }
                Grazing::Move { unit, tile, side } => self.graze(&walk, unit, tile, side, sim_world),
                Grazing::ChooseMother => walk.prefer_young = Some(self.h.draw(sim_world) <= 0.065),
                Grazing::ResetBirthTimer => {
                    let a = self.animal();
                    let r = self.h.random_long(a.min_birth_interval, a.max_birth_interval, sim_world);
                    self.f.birth_timer = time.wrapping_add(r as u32);
                    break;
                }
            }
        }
        let a = self.animal();
        if self.f().state == 0 && a.animal_id == 0xb && self.f().chase_time <= time {
            if self.h.draw(sim_world) <= 0.45 && self.chase(sim_world) {
                let target = self.target(sim_world);
                if target.handle.is_some() {
                    self.f().center = target.tile;
                    self.f().state = 7;
                }
            }
            let a = self.animal();
            let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
            self.f().chase_time = (r as u32).wrapping_add(time);
        }
        let a = self.animal();
        if self.f().state == 0 && a.animal_id == 0xa && self.f().hunt_time <= time {
            if self.h.draw(sim_world) <= 0.45 && self.hunt(sim_world) {
                let target = self.target(sim_world);
                if target.handle.is_some() {
                    self.f().center = target.tile;
                    self.f().state = 9;
                }
            }
            let a = self.animal();
            let r = self.h.random_long(a.min_hunt_interval, a.max_hunt_interval, sim_world);
            self.f().hunt_time = (r as u32).wrapping_add(time);
        }
        let a = self.animal();
        if !a.is_predator || !(self.f().follow_time <= time) {
            return 1000;
        }
        if self.follow_nearest_herd(sim_world) {
            self.f().state = 2;
        }
        let a = self.animal();
        let r = self.h.random_long(a.min_follow_interval, a.max_follow_interval, sim_world);
        self.f().follow_time = (r as u32).wrapping_add(time);
        1000
    }

    /// `UpdateLeaving` (state 0xa): each animal still on the map heads for an off-map tile by a random map-edge
    /// area; state 0xb once all are off.
    fn update_leaving(&mut self, sim_world: &mut crate::World) -> u32
    where
        H: HerdTickHost,
    {
        let mut walk = ExitWalk::new(&self.f.lists.units);
        while let Some((u, exit)) = self.h.next_exit(&mut walk, sim_world) {
            let at = Ge3DPoint { x: exit.x as f32 + 0.5, y: exit.y as f32 + 0.5, z: 0.0 };
            self.h.goal_move(u, at, MoveGoal { forced: true, face: false, heading: 0.0, keep: false }, sim_world);
        }
        if walk.all_outside {
            self.f().state = 0xb;
        }
        1000
    }

    /// `Load`: the herd from a saved game (ids for its animal, player, leader, target and units until
    /// RepairPointers); the first read error.
    pub fn load(&mut self, major: u32, minor: u32, file: &mut SaveFile) -> i32 {
        self.f().load_saved(major, minor, file)
    }

    /// Restore the leader and the territory after the roster.
    pub fn finish_repair(&mut self, major: u32, minor: u32, sim_world: &mut crate::World) -> i32 {
        let animal = self.f().animal;
        if animal != 0 {
            let leader = self.f().leader;
            if self.h.member(leader, sim_world).handle.is_none() && self.h.animal_fields(animal).has_leader {
                self.pick_leader(sim_world);
            }
        }
        let bounds = self.h.area_create(
            HerdTerritory::Restore {
                fields: self.f,
                keep_continent: crate::save_versions::EESaveHasContinentRegions(major, minor),
            },
            sim_world,
        );
        self.finish_area(bounds, sim_world);
        self.lists().loaded_tiles = None;
        let mut young = 0;
        for i in (0..self.unit_count()).rev() {
            if self.unit_at(i, sim_world).growth < 1.0 {
                young += 1;
            }
        }
        self.f().num_young = young;
        0
    }
}

/// A complete herd record with handles converted to their wire IDs.
/// The archive writer may run after the roster has changed.
pub struct SavedHerd {
    fields: EeHerdFields,
    tiles: Vec<EeHerdPoint>,
}

impl SavedHerd {
    pub(crate) fn read(world: &crate::World, handle: Option<HerdHandle>) -> Self {
        let mut fields = world.areas().herd_fields(handle).cloned().unwrap_or_default();
        let unit = |id, missing| crate::units::ffi::resolve_unit_in(world, id).map_or(missing, |u| u.rts.unit_id);
        fields.animal = world.data().animal_fields(fields.animal).unwrap_or_default().animal_id as u32 as u64;
        let player = world.player_by_handle(fields.player.live());
        fields.player = crate::units::obj_fields::ImageLink::Saved(player.map_or(0, |p| p.raw_id() as u32));
        fields.leader = unit(fields.leader, NO_UNIT);
        fields.target = unit(fields.target, NO_UNIT);
        for id in &mut fields.lists.units {
            *id = unit(*id, 0);
        }
        let mut points = Vec::new();
        if let Some(area) = crate::astar::objects::area_ref_in(world.areas(), world.towns(), handle) {
            area.tiles.set.points(ee_base::sparse::set::PointList::All(1), &mut points);
        }
        Self { fields, tiles: points.into_iter().map(|p| EeHerdPoint::new(p.x, p.y)).collect() }
    }

    pub(crate) fn write(&self, major: u32, minor: u32, file: &mut SaveFile) -> i32 {
        self.write_record(major, minor, file).err().unwrap_or(0)
    }

    fn write_record(&self, major: u32, minor: u32, file: &mut SaveFile) -> Result<(), i32> {
        fn check(status: i32) -> Result<(), i32> {
            if status == 0 {
                Ok(())
            } else {
                Err(status)
            }
        }
        let f = &self.fields;
        for id in [f.animal as u32, f.player.saved(), f.leader, f.target] {
            check(file.write_ulong(id))?;
        }
        let b = f.bounds2;
        for bound in [b.left, b.top, b.right, b.bottom] {
            check(file.write_long(bound))?;
        }
        check(file.write_ushort(f.id))?;
        check(file.write_float(f.fb8))?;
        check(file.write_bool(f.breeds))?;
        for word in [f.animal_id, f.graze_area_id, f.state, f.birth_timer, f.le4, f.next_update_time, f.ld8] {
            check(file.write_ulong(word))?;
        }
        check(file.write_long(f.radius_squared))?;
        check(file.write_long(f.max_units))?;
        check(file.write_ushort(f.continent))?;
        check(file.write_ulong(f.follow_time))?;
        check(write_point(file, f.center))?;
        check(write_point(file, f.p94))?;
        check(file.write_ulong(f.lists.units.len() as u32))?;
        for &id in &f.lists.units {
            check(file.write_ulong(id))?;
        }
        for word in [f.hunt_time, f.chase_time, f.lc8] {
            check(file.write_ulong(word))?;
        }
        if crate::save_versions::EESaveHasLiveState(major, minor) {
            check(file.write_ulong(self.tiles.len() as u32))?;
            for &tile in &self.tiles {
                check(write_point(file, tile))?;
            }
        }
        Ok(())
    }
}

/// `U2DPoint<long>::Load`.
fn read_point(file: &mut SaveFile, p: &mut EeHerdPoint) -> i32 {
    let (mut r, x) = file.read_long(p.x as i32);
    p.x = x as i32;
    if r == 0 {
        let (r2, y) = file.read_long(p.y as i32);
        r = r2;
        p.y = y as i32;
    }
    r
}

/// `U2DPoint<long>::Save`.
fn write_point(file: &mut SaveFile, p: EeHerdPoint) -> i32 {
    let mut r = file.write_long(p.x as i32);
    if r == 0 {
        r = file.write_long(p.y as i32);
    }
    r
}

/// `U2DPoint<long>::DistanceToSquaredF`: the x square as a float plus the y square.
fn distance_squared_f(p: EeHerdPoint, q: EeHerdPoint) -> f32 {
    let dx = p.x.wrapping_sub(q.x);
    let dy = p.y.wrapping_sub(q.y);
    dx.wrapping_mul(dx) as f32 + dy.wrapping_mul(dy) as f32
}
