//! Wild animal herds and their AI areas. A herd runs over a local copy of its
//! record because a host call can reenter it. For example, a newborn placed
//! by `GiveBirth` joins through its player's `AssignHerds`.
//!
//! The game merges only the changed members back into the live record.

// the original's tests read as it wrote them (`!(a < b)` is not `a >= b` for a NaN)
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::field_reassign_with_default)]

use crate::save_versions::{SaveFeature, SaveVersion};
mod movement;
mod saved;
mod states;

use crate::ids::{AreaRef, HerdHandle, PathRequestId, PlayerHandle, SavedUnitId, UnitHandle};
use crate::unit_ids::EEUnitActionID;

use ee_base::math::types::Ge3DPoint;
use ee_data::tables::EeDataAnimalFields;

use super::file::SaveFile;

use saved::read_point;
pub use saved::SavedHerd;

/// `EEUnitHandle`'s none.
const NO_UNIT: u32 = 0xffff_ffff;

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

/// A roster holds the original order, including empty slots during load.
/// Repair drops missing links after restoring holders in reverse order.
/// The territory tiles also live here until that repair finishes.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct EeHerdLists {
    pub units: Vec<Option<SavedUnitId>>,
    pub(crate) loaded_tiles: Option<Vec<EeHerdPoint>>,
}

impl EeHerdLists {
    /// For lookups that only visit members. Placement and exit walks
    /// use the entire roster because empty slots still affect the order.
    pub(crate) fn member_ids(&self) -> impl Iterator<Item = SavedUnitId> + '_ {
        self.units.iter().copied().flatten()
    }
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
    /// The leader and the prey keep their saved identities even when a
    /// different generation temporarily shadows the unit in a live arena.
    pub leader: Option<SavedUnitId>,
    pub target: Option<SavedUnitId>,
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
    pub(crate) fn load_saved(&mut self, version: SaveVersion, file: &mut SaveFile) -> i32 {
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
            self.leader = SavedUnitId::from_record(v as i32);
        }
        if r == 0 {
            let (r2, v) = file.read_ulong(NO_UNIT);
            r = r2;
            self.target = SavedUnitId::from_record(v as i32);
            if r == 0 {
                let b = self.bounds2;
                let (r2, v) = file.read_long(b.left);
                r = r2;
                self.bounds2.left = v;
                if r == 0 {
                    let (r2, v) = file.read_long(b.top);
                    r = r2;
                    self.bounds2.top = v;
                    if r == 0 {
                        let (r2, v) = file.read_long(b.right);
                        r = r2;
                        self.bounds2.right = v;
                        if r == 0 {
                            let (r2, v) = file.read_long(b.bottom);
                            r = r2;
                            self.bounds2.bottom = v;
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
        self.lists.units.resize(count as usize, None);
        for i in 0..count as usize {
            if r == 0 {
                let (r2, v) = file.read_ulong(0);
                r = r2;
                self.lists.units[i] = SavedUnitId::from_record(v as i32);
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
        if r == 0 && version.has(SaveFeature::LiveState) {
            let (r2, n) = file.read_ulong(0);
            r = r2;
            let mut tiles = Vec::new();
            let mut i = 0;
            while i < n && r == 0 {
                let mut tile = EeHerdPoint::default();
                let (r2, x) = file.read_long(tile.x);
                r = r2;
                tile.x = x;
                if r == 0 {
                    let (r2, y) = file.read_long(tile.y);
                    r = r2;
                    tile.y = y;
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
            leader: Some(SavedUnitId::new(0)),
            target: Some(SavedUnitId::new(0)),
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
    /// The member number for the roster, leader and target. A live
    /// arena handle is looked up for each operation.
    pub saved: Option<SavedUnitId>,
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
    pub(super) members: std::iter::Rev<std::slice::Iter<'a, Option<SavedUnitId>>>,
    pub(super) all_outside: bool,
}

impl<'a> ExitWalk<'a> {
    pub(super) fn new(members: &'a [Option<SavedUnitId>]) -> Self {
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
    Chase { target_id: SavedUnitId },
    MoveTo { tile: EeHerdPoint, continent: u16, radius: f32 },
    Surround { target: UnitHandle },
}

pub(super) fn movement_center(EeHerdPoint { x, y }: EeHerdPoint, height: f32) -> Ge3DPoint {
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
    Joined { unit: UnitHandle, time: u32, ids: &'a [Option<SavedUnitId>] },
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
    fn member(&mut self, id: Option<SavedUnitId>, sim_world: &crate::World) -> Member;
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
    fn stand(
        &mut self,
        u: UnitHandle,
        tile: EeHerdPoint,
        members: &[Option<SavedUnitId>],
        sim_world: &crate::World,
    ) -> bool;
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
    pub(super) fn next_id(&mut self, fields: &EeHerdFields) -> Option<SavedUnitId> {
        // A missing member cannot graze, but scanning continues past its slot.
        loop {
            self.remaining = self.remaining.checked_sub(1)?;
            if let Some(id) = fields.lists.units[self.remaining] {
                return Some(id);
            }
        }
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
        ids: &[Option<SavedUnitId>],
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
    /// Clears leader and target links on a freshly allocated herd.
    #[cfg_attr(test, allow(dead_code))]
    pub(crate) fn reset_handles(&mut self) {
        self.f().leader = None;
        self.f().target = None;
    }

    fn unit_count(&mut self) -> usize {
        self.lists().units.len()
    }
    fn animal(&mut self) -> EeDataAnimalFields {
        let a = self.f().animal;
        self.h.animal_fields(a)
    }

    /// `units[i]` as the original's handle read it.
    fn unit_at(&mut self, i: usize, sim_world: &crate::World) -> Member {
        self.h.member(self.f.lists.units[i], sim_world)
    }
    fn random_float(&mut self, min: f32, max: f32, sim_world: &mut crate::World) -> f32 {
        self.h.draw(sim_world) * (max - min) + min
    }
    fn stand(&mut self, u: UnitHandle, tile: EeHerdPoint, sim_world: &crate::World) -> bool {
        self.h.stand(u, tile, &self.f.lists.units, sim_world)
    }

    // ---- the record's own steps
    /// `ReleaseLeader`.
    fn release_leader(&mut self, sim_world: &mut crate::World) {
        let leader = self.f().leader;
        if let Some(p) = self.h.member(leader, sim_world).handle {
            self.h.dereference(p, sim_world);
        }
        self.f().leader = None;
    }
    /// `ReleaseTarget`.
    fn release_target(&mut self, sim_world: &mut crate::World) {
        let target = self.f().target;
        if let Some(p) = self.h.member(target, sim_world).handle {
            self.h.dereference(p, sim_world);
        }
        self.f().target = None;
    }
    fn target(&mut self, sim_world: &crate::World) -> Member {
        let target = self.f().target;
        self.h.member(target, sim_world)
    }

    /// The constructor's body (`EEHerd(player, animal, id)` after `Clear`).
    pub fn construct(&mut self, player: PlayerHandle, animal_index: i32, id: u16, sim_world: &mut crate::World) {
        self.f().leader = None;
        self.f().path_request = None;
        self.f().target = None;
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
        self.lists().units.push(u.saved);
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

    fn moving_target(&mut self, sim_world: &crate::World) -> Option<SavedUnitId> {
        let target = self.f.target?;
        ShipSearch::Chase.keep_target(&self.h.member(Some(target), sim_world)).then_some(target)
    }

    /// `PickLeader`: the unit with the most hit points leads, with the leader's look (the old one's back).
    pub fn pick_leader(&mut self, sim_world: &mut crate::World) {
        let best = leader_candidate((0..self.unit_count()).map(|i| self.unit_at(i, sim_world)));
        let leader = self.f().leader;
        let leader = self.h.member(leader, sim_world).handle;
        let Some(best) = best.filter(|_| best != leader) else { return };
        self.release_leader(sim_world);
        self.f().leader = self.h.unit(Some(best), sim_world).saved;
        self.h.reference(best, sim_world);
    }

    /// `Create` (the area's override): the area made, then (unless a load) the territory widened by a random
    /// margin; then `PickLeader`. A 0.254 save's loaded area keeps its territory and leader.
    pub fn create(&mut self, tiles: &[EeHerdPoint], sim_world: &mut crate::World) {
        let bounds = self.h.area_create(HerdTerritory::Tiles(tiles), sim_world);
        self.finish_area(bounds, sim_world);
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
            self.f.target = None;
        }
        if !units.is_empty() {
            // Dinkum's random_shuffle (EEAIRandomShuffle): a draw of GetRandom(0, count - 1) per position from the second
            for (count, at) in (2_i32..).zip(1..units.len()) {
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

    /// `Load`: the herd from a saved game (ids for its animal, player, leader, target and units until
    /// RepairPointers); the first read error.
    pub fn load(&mut self, version: SaveVersion, file: &mut SaveFile) -> i32 {
        self.f().load_saved(version, file)
    }

    /// Restore the leader and the territory after the roster.
    pub fn finish_repair(&mut self, version: SaveVersion, sim_world: &mut crate::World) -> i32 {
        let animal = self.f().animal;
        if animal != 0 {
            let leader = self.f().leader;
            if self.h.member(leader, sim_world).handle.is_none() && self.h.animal_fields(animal).has_leader {
                self.pick_leader(sim_world);
            }
        }
        let bounds = self.h.area_create(
            HerdTerritory::Restore { fields: self.f, keep_continent: version.has(SaveFeature::ContinentRegions) },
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

/// `U2DPoint<long>::DistanceToSquaredF`: the x square as a float plus the y square.
fn distance_squared_f(p: EeHerdPoint, q: EeHerdPoint) -> f32 {
    let dx = p.x.wrapping_sub(q.x);
    let dy = p.y.wrapping_sub(q.y);
    dx.wrapping_mul(dx) as f32 + dy.wrapping_mul(dy) as f32
}
