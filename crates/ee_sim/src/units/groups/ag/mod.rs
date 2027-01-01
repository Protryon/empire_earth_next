//! Active group planning, formation layout, and splitting members by capability.
//! Preserve the order of goal changes and callbacks, f32 computations and the
//! original sort order. A callback can change the next member or its goals.

mod filter;
mod formation;
mod orders;
mod spread;

use super::goals::QueueEntry;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{ClassId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle, UnitHandleKey};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{AiKind, EEUnitCategory};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;
use ee_data::known;
use ee_data::unit_roles::{Role, Roles};

use filter::{filter_members, Filter};
pub use filter::{keep_attackers, keep_mobile, Departure, FilterWalk};
use formation::lay_out_formation;
pub use orders::{plan, Plan};
use orders::{replace_work, AfterCheck, DropOff, GroupTask, MemberOrder};
#[cfg(test)]
use spread::{cell_taken_by, reserved_by};
pub(super) use spread::{is_cell_taken, is_reserved};
pub use spread::{
    split_calamity_casters, spread_around_resource, spread_around_tile, spread_around_unit, SplitGroups, SplitRoute,
};

#[path = "ag_marker.rs"]
mod marker;
#[cfg(not(test))]
pub(super) use marker::MarkerOrder;
pub use marker::{CommandMarker, GroupMarker, MarkerPlacement};

// ---- the original's constants (checked against the headers by header_consts.rs)

/// LayOutFormation's constants (0x446ce8, 0x446cec, 0x446cf0)
const FULL_SLOT_SIZE: f32 = 1.0;
const SLOW_SPEED: f32 = 0.5;
const QUARTER_TURN: f32 = 1.5707964;
const FLT_MAX: f32 = 3.402_823_5e38;

/// The unit, class and stats fields at the moment of the read.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsAgUnit {
    /// `unit_class`, `complex_unit`, `player`, `goal_state` (complex units), `container` (complex units)
    pub class_obj: Option<UnitClassHandle>,
    pub complex: Option<UnitHandle>,
    pub player: Option<PlayerHandle>,
    pub goal_state: Option<GoalId>,
    /// A citizen has worksites which are not in its goal queue yet.
    pub waiting_sites: bool,
    pub container: Option<UnitHandle>,
    /// The tile, `None` off the map.
    pub tile: Option<(i32, i32)>,
    pub hit_points: i32,
    pub resource_amount: i32,
    pub resource_type: ResourceType,
    pub power: i32,
    pub formation_slot: u32,
    /// `velocity`; `mPhysicalModel.GetLocation()`; `mTile->GetHeight()` (0 without a tile)
    pub velocity: f32,
    pub location: [f32; 3],
    pub tile_height: f32,
    pub is_valid: u8,
    pub commandable: u8,
    pub is_built: u8,
    pub detached: u8,
    // the class's
    pub category: EEUnitCategory,
    pub unit_type: ClassId,
    pub set_roles: Option<Roles>,
    pub ai_kind: AiKind,
    pub family: FamilyId,
    pub tile_size: i32,
    pub air_traffic_type: i32,
    pub class_max_velocity: f32,
    pub inner_sphere: f32,
    pub can_attack_ground: u8,
    pub paratrooper_bomber: u8,
    pub can_patrol: u8,
    pub has_special_attack: u8,
    /// `IsPriest()`, `IsCrusader()`, `IsTransport()`
    pub is_priest: u8,
    pub is_crusader: u8,
    pub is_transport: u8,
    // `stats`'
    pub max_velocity: f32,
    pub acceleration: f32,
    pub max_angular_velocity: f32,
    pub angular_acceleration: f32,
    pub range: f32,
    pub line_of_sight: f32,
    pub attack: f32,
}

impl EeUnitsAgUnit {
    /// The tile for what measures from it, far from everything off the map.
    pub fn tile_or_far(&self) -> (i32, i32) {
        self.tile.unwrap_or([crate::world::unit_fields::EeUnitsRtsUnitFields::OFF_MAP; 2].into())
    }
}

impl EeUnitsAgUnit {
    /// Whether a Shift order has to wait. A build order leaves the worker
    /// without a goal until its next idle action takes the first site.
    pub(super) fn has_work(&self) -> bool {
        self.goal_state.is_some() || self.waiting_sites
    }
    fn has_role(&self, role: Role) -> bool {
        role.is_of(self.set_roles, self.unit_type, Some(self.category))
    }
    fn flies(&self) -> bool {
        self.has_role(Role::Airplane)
    }
    fn citizen(&self) -> bool {
        self.category == EEUnitCategory::kUnitCategoryLandCitizen
            || self.category == EEUnitCategory::kUnitCategoryNavalCitizen
    }
    fn carrier(&self) -> bool {
        matches!(self.ai_kind, AiKind::AIRCRAFT_CARRIER | AiKind::SPACE_CARRIER)
    }
    /// `mVelocity == 0 || mTile->GetHeight() == location z`
    fn landed(&self) -> bool {
        self.velocity == 0.0 || self.tile_height == self.location[2]
    }
}

/// The group's state as the bodies read it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsAgGroup {
    pub goal: Option<GoalId>,
    /// the goal's `kind`
    pub goal_kind: Option<EEUnitGoalKind>,
    pub action: EEUnitActionID,
    pub count: u32,
    pub speed: f32,
    pub queued: u8,
    pub moves_together: u8,
    pub special_attack: u8,
}

/// A location goal's fields.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LocationFields {
    pub b1c: bool,
    pub forced: bool,
    pub should_face: bool,
    pub yaw: f32,
}

/// A formation slot (`EEFormationSlot`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Slot {
    pub position: [f32; 3],
    pub unit: Option<UnitHandle>,
    pub heading: f32,
}

/// Read the heading from the original goal after any contained aircraft
/// have left. For unloading it depends on the first remaining member.
#[derive(Clone, Copy)]
pub enum FormationFacing {
    Current,
    Location(Option<GoalId>),
    Unload(Option<GoalId>),
}

pub(super) fn unload_heading((dx, dy): (i32, i32), (x, y): (i32, i32)) -> f32 {
    um::um_arctan2(-(dx as f32 - x as f32), dy as f32 - y as f32)
}

/// A removal can change the first member and therefore the unload heading.
/// Revisit the shifted index until only units that need slots remain.
pub enum FormationStep {
    Held { unit: UnitHandle, has_goal: bool },
    Ready(Arrangement),
}

/// Resolve destination and path flags once. Only the member list and
/// formation heading are refreshed after removing a held aircraft.
#[derive(Default)]
pub struct FormationScan {
    tile: Option<(f32, TerrainType)>,
    held: Option<NewLocation>,
    start: u32,
}
impl FormationScan {
    pub(super) fn held_aircraft(
        &mut self,
        records: &impl AgRecords,
        group: crate::ids::GroupId,
        center: [f32; 3],
        facing: FormationFacing,
    ) -> Option<FormationStep> {
        if self.held.is_none() {
            self.tile = records.tile_at(center);
            let fields = match facing {
                FormationFacing::Location(goal) => records.location_fields(goal),
                FormationFacing::Unload(goal) => {
                    LocationFields { b1c: records.goal_b1c(goal), forced: true, ..Default::default() }
                }
                FormationFacing::Current => return None,
            };
            self.held =
                Some(NewLocation { point: center, b1c: fields.b1c, forced: fields.forced, ..Default::default() });
        }
        let (index, unit, member) = next_member(records, group, self.start, |s| s.flies() && s.container.is_some())?;
        self.start = index;
        Some(FormationStep::Held { unit, has_goal: member.has_work() })
    }
}

/// The formation and its source geometry after contained aircraft have left.
/// Assignment and angle captures use these values without borrowing the group.
pub struct Arrangement {
    pub slots: Vec<Slot>,
    pub members: Vec<FormationMember>,
    pub speed: f32,
    pub moves_together: bool,
}

/// The group's complex-unit anchor can differ from the virtual GetPosition
/// used to rank slots, especially for simple units.
#[derive(Clone, Copy)]
pub struct FormationMember {
    pub unit: UnitHandle,
    pub location: [f32; 3],
    pub position: [f32; 3],
    pub max_velocity: f32,
    pub inner_sphere: f32,
    /// The attack range, which orders a mixed group from front to rear.
    pub range: f32,
}

/// The new location goal's arguments (`EEUGRust::NewLocation(point, b1c, forced, face, yaw, auto, group state)`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct NewLocation {
    pub point: [f32; 3],
    pub b1c: bool,
    pub forced: bool,
    pub face: bool,
    pub yaw: f32,
    pub auto_waypoint: bool,
    pub group_state: u8,
}

impl NewLocation {
    fn plain(point: [f32; 3], b1c: bool) -> Self {
        NewLocation { point, b1c, forced: true, ..Default::default() }
    }
}

/// A read-only planning phase can resolve several records without reaching the
/// owner. Production uses a borrowed World, tests use plain record tables.
pub trait AgRecords {
    fn live_handle(&self, id: u32) -> Option<UnitHandle>;
    /// The handle of the technology node, 0 for none, and the target.
    fn cast_target(&self, order: CastOrder) -> (Option<crate::ids::TechNodeId>, Option<UnitHandle>);

    fn group(&self, g: crate::ids::GroupId) -> EeUnitsAgGroup;
    fn group_unit(&self, g: crate::ids::GroupId, i: u32) -> Option<UnitHandle>;
    /// Resolve a member and its planning fields at the same point in the order.
    fn member(&self, g: crate::ids::GroupId, i: u32) -> Option<(UnitHandle, EeUnitsAgUnit)> {
        let u = self.group_unit(g, i)?;
        Some((u, self.unit(u)))
    }
    /// A missing unit reads as zeroes.
    fn unit(&self, u: impl UnitHandleKey) -> EeUnitsAgUnit;
    fn queued_goal(&self, u: UnitHandle, q: u32) -> Option<GoalId>;
    /// `storage accepts this resource type`
    fn can_take(&self, storage: UnitHandle, resource_type: ResourceType) -> bool;
    /// `u->GetNearestFootprintTile(target, &x, &y)`
    fn nearest_footprint(&self, u: UnitHandle, target: UnitHandle) -> (i32, i32);
    /// `gWorld.mMap->GetTile(x, y) != NULL`
    fn has_tile(&self, x: i32, y: i32) -> bool;
    /// the tile at the point (`UMFloorUnsigned` of x and y): its height and terrain, None for none
    fn tile_at(&self, p: [f32; 3]) -> Option<(f32, TerrainType)>;
    fn can_attack_class(&self, u: UnitHandle, class: Option<UnitClassHandle>) -> bool;
    /// `GetComplexUnit()->GetNumCargoUnits()`
    fn num_cargo(&self, u: UnitHandle) -> u32;
    /// the units on tile (x, y) (its `units` chain; empty for no tile)
    fn tile_units(&self, x: i32, y: i32) -> Vec<UnitHandle>;
    fn passable_by(&self, obj: UnitHandle, by: UnitHandle) -> bool;
    /// `GetPower() >= calamity->GetCost() && node->Contains(class type)`
    fn can_cast(
        &self,
        u: UnitHandle,
        spell: (Option<crate::ids::CalamityClassHandle>, Option<crate::ids::TechNodeId>),
    ) -> bool;
    fn location_fields(&self, goal: Option<GoalId>) -> LocationFields;
    /// `GetB1C()`
    fn goal_b1c(&self, goal: Option<GoalId>) -> bool;
    fn attack_target(&self, goal: Option<GoalId>) -> Option<UnitHandle>;
    fn is_convert_attack(&self, goal: Option<GoalId>) -> bool;
    fn heal_target(&self, goal: Option<GoalId>) -> Option<UnitHandle>;
    /// The resource and the storage of a gather goal.
    fn gather_targets(&self, goal: Option<GoalId>) -> Option<(Option<UnitHandle>, Option<UnitHandle>)>;
    /// `GetPatrolTarget()`, else `GetPatrolGroup()->GetLast()`
    fn patrol_point(&self, goal: Option<GoalId>) -> Option<UnitHandle>;
    fn has_action(&self, class: Option<UnitClassHandle>, action: EEUnitActionID) -> bool;
}

/// A failed heal still marks the patient as the move target. A split
/// attacking on behalf of a caster sends a move marker without a target.
pub enum PlannerMarker {
    Move(Option<UnitHandle>),
    Attack(Option<UnitHandle>),
    Heal(Option<UnitHandle>),
    Unload,
}

impl PlannerMarker {
    pub(super) fn shown(self) -> (Option<UnitHandle>, CommandMarker) {
        match self {
            Self::Move(target) => (target, CommandMarker::Move),
            Self::Attack(target) => (target, CommandMarker::Attack),
            Self::Heal(target) => (target, CommandMarker::Target),
            Self::Unload => (None, CommandMarker::Unload),
        }
    }
}

/// A split inherits its source group's queue setting when the goal is installed.
pub struct SplitOrder {
    pub group: crate::ids::GroupId,
    pub goal: SplitGoal,
    pub action: EEUnitActionID,
    pub marker: PlannerMarker,
}

pub enum SplitGoal {
    Move { point: [f32; 2], aim: [f32; 2] },
    Attack { target: Option<UnitHandle>, inherit: bool },
}

impl SplitGoal {
    pub(super) fn movement(point: [f32; 2], [x, y]: [f32; 2], leader: [f32; 3]) -> NewLocation {
        let heading = um::um_arctan2(-(x + 0.5 - leader[0]), y + 0.5 - leader[1]);
        NewLocation {
            point: [point[0], point[1], 0.0],
            b1c: true,
            forced: true,
            face: true,
            yaw: heading,
            ..Default::default()
        }
    }
}

/// Member and goal state sampled just before the formation slot is published.
pub struct FormationPlace {
    member: EeUnitsAgUnit,
    fields: Option<LocationFields>,
    unload: bool,
    pub(super) slot: Option<u32>,
}

impl FormationPlace {
    pub(super) fn location(&self, slot: Slot) -> Option<NewLocation> {
        let f = self.fields?;
        Some(NewLocation {
            point: slot.position,
            b1c: f.b1c,
            forced: f.forced,
            face: f.should_face,
            yaw: slot.heading,
            auto_waypoint: false,
            group_state: 1,
        })
    }
    pub(super) fn read(records: &impl AgRecords, unit: UnitHandle, group: &EeUnitsAgGroup, index: u32) -> Self {
        let member = records.unit(unit);
        let fields =
            (group.goal_kind == Some(EEUnitGoalKind::kGoalLocation)).then(|| records.location_fields(group.goal));
        let unload = group.goal_kind == Some(EEUnitGoalKind::kGoalUnloadTransport)
            && (member.is_transport != 0 || member.paratrooper_bomber != 0)
            && records.num_cargo(unit) > 0;
        let slot = (member.formation_slot != index).then_some(index);
        Self { member, fields, unload, slot }
    }
}

/// Commands may run callbacks. Always finish a planning read before issuing one.
pub trait AgHost {
    /// Remove a departing member before returning its split route. Range checks
    /// instead leave the member in place until the callbacks have run.
    fn next_departure(
        &mut self,
        walk: &mut FilterWalk,
        groups: &mut SplitGroups,
        sim_world: &mut crate::World,
    ) -> Option<(UnitHandle, Departure)>;
    fn advance_plan(&mut self, plan: &mut Plan, sim_world: &mut crate::World);
    /// `RemoveUnit(u)` (the virtual)
    fn remove(&mut self, g: crate::ids::GroupId, u: UnitHandle, sim_world: &mut crate::World);
    fn finish(&mut self, g: crate::ids::GroupId, sim_world: &mut crate::World);
    fn request_all_paths(&mut self, g: crate::ids::GroupId, sim_world: &mut crate::World);
    fn request_paths(&mut self, g: crate::ids::GroupId, units: &[UnitHandle], sim_world: &mut crate::World);
    /// `EESendGroupCommand(g, target, mPlayer->GetPlayerID(), command, 0)`
    fn send_command(&mut self, g: crate::ids::GroupId, marker: PlannerMarker, sim_world: &mut crate::World);
    fn arrange(
        &mut self,
        g: crate::ids::GroupId,
        center: [f32; 3],
        facing: FormationFacing,
        scan: &mut FormationScan,
        sim_world: &mut crate::World,
    ) -> Option<FormationStep>;
    /// Create the active subgroup on its first admission attempt.
    fn join_split(
        &mut self,
        groups: &mut SplitGroups,
        unit: UnitHandle,
        route: SplitRoute,
        sim_world: &mut crate::World,
    );
    /// `ng->SetGoal(goal, queued)`, `action = action`, into g's player's pending groups, `Plan()`,
    /// `EESendGroupCommand(ng, target, ..., command, 0)`, then a random unit's acknowledgement when it has units
    fn launch(&mut self, source: crate::ids::GroupId, order: SplitOrder, sim_world: &mut crate::World);
    // the units
    fn clear_goal_queue(&mut self, u: UnitHandle, q: u32, sim_world: &mut crate::World);
    fn clear_goals(&mut self, u: UnitHandle, q: u32, sim_world: &mut crate::World);
    fn queue_goal(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World);
    /// `SetGoal(goal, 0, q)`
    fn set_goal(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World);
    /// Replace the flight order and sample its command after ownership callbacks.
    fn set_flight_goal(&mut self, unit: UnitHandle, goal: GoalId, sim_world: &mut crate::World) -> EEUnitActionID;
    /// `mGoalQueues[q].Add(goal)`, `RefreshGoals()`, `RefreshActiveGoal()`
    fn queue_add(&mut self, u: UnitHandle, entry: QueueEntry, sim_world: &mut crate::World);
    /// `mGoalQueues[1].AddTime(1)`
    fn add_time(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    /// `StartAction(action)`, then the class's `ActionChanged(u)`
    fn act(&mut self, u: UnitHandle, action: EEUnitActionID, sim_world: &mut crate::World);
    /// `QueueSquadronGoals(goal, flag)` when `queued`, else `SetSquadronGoals(goal, flag)`
    fn squadron(&mut self, u: UnitHandle, goal: Option<GoalId>, flag: bool, queued: bool, sim_world: &mut crate::World);
    /// `SetGatheredResource(NULL)`
    fn clear_gathered(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    /// `is_special_attack = v`
    fn set_special_attack(&mut self, u: UnitHandle, v: bool, sim_world: &mut crate::World);
    /// Set the slot's member in the formation and give a location goal at its place.
    fn place_member(
        &mut self,
        unit: UnitHandle,
        slot: Slot,
        group: &EeUnitsAgGroup,
        place: (u32, i32),
        sim_world: &mut crate::World,
    ) -> (FormationPlace, Option<GoalId>);
    /// Whether the priest can convert this target now.
    fn can_convert(&mut self, u: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) -> bool;
    /// `EEIsSeenBy(target, player, true)`
    fn seen_by(&mut self, target: Option<UnitHandle>, player: Option<PlayerHandle>, sim_world: &crate::World) -> bool;
    /// `EECanPriestConvert(u, target)`
    fn can_priest_convert(&mut self, u: UnitHandle, target: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn dereference(&mut self, u: UnitHandle, sim_world: &mut crate::World);
    /// `U2DRectangle<float>(left, top, right, bottom).GetClosestPoint(p)`
    fn rect_closest(&mut self, bounds: Rect, p: [f32; 2]) -> [f32; 2];

    // the goals
    fn clone_goal(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World) -> Option<GoalId>;
    fn clone_for_yard(
        &mut self,
        unit: UnitHandle,
        goal: GoalId,
        sim_world: &mut crate::World,
    ) -> (Option<GoalId>, bool);
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World);
    fn new_location(&mut self, l: NewLocation, sim_world: &mut crate::World) -> GoalId;
    /// `EEUGRust::NewUnloadTransport(u, x, y, true)`
    fn new_unload(&mut self, u: UnitHandle, tile: [i32; 2], sim_world: &mut crate::World) -> GoalId;
    fn can_unload_at_destination(&mut self, goal: GoalId, sim_world: &mut crate::World) -> bool;
    /// Mark an immediate goal or reset path state for a queued location.
    /// Return whether a queued carrier needs its command started.
    fn prepare_formation_goal(
        &mut self,
        goal: GoalId,
        behind: bool,
        carrier: Option<(UnitHandle, u32)>,
        sim_world: &mut crate::World,
    ) -> bool;
    fn set_gather_storage(&mut self, goal: GoalId, storage: UnitHandle, sim_world: &mut crate::World);
    /// `SetAttacker(NULL)`
    fn clear_attacker(&mut self, goal: Option<GoalId>, sim_world: &mut crate::World);
    fn suits(&mut self, goal: Option<GoalId>, u: UnitHandle, sim_world: &mut crate::World) -> bool;
    fn set_explore_tile(&mut self, goal: Option<GoalId>, tile: [i32; 2], sim_world: &mut crate::World);
}

/// `U2DRectangle<float>`'s edges.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub top: f32,
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
}

impl Rect {
    /// `Extend` (windows.h's `min`/`max`)
    fn extend(&mut self, x: f32, y: f32) {
        self.left = if self.left < x { self.left } else { x };
        self.right = if self.right > x { self.right } else { x };
        self.top = if self.top < y { self.top } else { y };
        self.bottom = if self.bottom > y { self.bottom } else { y };
    }
    fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.left && x <= self.right && y >= self.top && y <= self.bottom
    }
}

pub(super) fn first_unit(records: &impl AgRecords, group: crate::ids::GroupId) -> Option<UnitHandle> {
    (records.group(group).count != 0).then(|| records.group_unit(group, 0))?
}

/// Resume at the same slot after a removal. A destructor may have modified
/// the rest of the group, so only scan up to the next command.
fn next_member(
    records: &impl AgRecords,
    group: crate::ids::GroupId,
    start: u32,
    select: impl Fn(&EeUnitsAgUnit) -> bool,
) -> Option<(u32, UnitHandle, EeUnitsAgUnit)> {
    (start..records.group(group).count).find_map(|index| {
        let (unit, member) = records.member(group, index)?;
        select(&member).then_some((index, unit, member))
    })
}

/// `ComputeValues`: the group's mean, maximum and minimum speeds, turn speeds and accelerations, each mean capped
/// at the world table's factor times the slowest unit's value, and the four inverses.
pub fn compute_values(cap: f32, members: impl ExactSizeIterator<Item = [f32; 4]>) -> [f32; 17] {
    let mut v = [0.0f32; 17];
    v[16] = cap;
    v[2] = FLT_MAX;
    v[5] = FLT_MAX;
    v[8] = FLT_MAX;
    v[11] = FLT_MAX;
    let count = members.len();
    if count == 0 {
        return v;
    }
    for stats in members {
        v[0] += stats[0];
        v[3] += stats[1];
        v[6] += stats[2];
        v[9] += stats[3];
        for (k, value) in stats.into_iter().enumerate() {
            if value > v[3 * k + 1] {
                v[3 * k + 1] = value;
            }
            if value < v[3 * k + 2] {
                v[3 * k + 2] = value;
            }
        }
    }
    let n = count as f32;
    v[0] /= n;
    v[3] /= n;
    v[6] /= n;
    v[9] /= n;
    for k in 0..4 {
        let capped = v[3 * k + 2] * cap;
        if capped < v[3 * k] {
            v[3 * k] = capped;
        }
    }
    for k in 0..4 {
        let mean = v[3 * k];
        v[12 + k] = if mean > 0.0 { 1.0 / mean } else { 0.0 };
    }
    v
}

#[derive(Clone, Copy)]
pub enum SpreadTarget {
    Handle(Option<UnitHandle>),
    Live(u32),
}

#[derive(Clone, Copy)]
pub struct CastOrder {
    pub player: Option<PlayerHandle>,
    pub class: Option<crate::ids::CalamityClassHandle>,
    pub technology: TechnologyId,
    pub target: u32,
}

/// The goal queues of an aircraft held in a container: both queues get the goal (cleared first unless queued
/// behind a current goal), the second one a tick later.
fn queue_held<H: AgHost + ?Sized>(
    h: &mut H,
    u: UnitHandle,
    keep: bool,
    mut goal: impl FnMut(&mut H, &mut crate::World) -> Option<GoalId>,
    sim_world: &mut crate::World,
) {
    if !keep {
        h.clear_goal_queue(u, 0, sim_world);
        h.clear_goal_queue(u, 1, sim_world);
    }
    let first = goal(h, sim_world);
    h.queue_goal(u, QueueEntry { goal: first, index: 0 }, sim_world);
    let second = goal(h, sim_world);
    h.queue_goal(u, QueueEntry { goal: second, index: 1 }, sim_world);
    h.add_time(u, sim_world);
}

pub(super) fn plan_from<H: AgHost + ?Sized>(h: &mut H, mut cursor: Plan, sim_world: &mut crate::World) {
    let mut healing = false;
    let g = cursor.group;
    let orders = cursor.orders.as_ref().expect("started plan");
    let gs = orders.state;
    let task = orders.task;
    let goal = gs.goal;
    while let Some((u, order)) = cursor.pending.take() {
        match order {
            MemberOrder::DropOff(order) => match order {
                DropOff::Queue => {
                    let c = h.clone_goal(goal, sim_world);
                    h.queue_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
                }
                DropOff::Store { storage, gathering } => {
                    h.clear_gathered(u, sim_world);
                    if let Some(current) = gathering {
                        h.set_gather_storage(current, storage, sim_world);
                    } else {
                        let c = h.clone_goal(goal, sim_world);
                        replace_work(h, u, c, sim_world);
                    }
                    h.act(u, EEUnitActionID::kActionMoveToStorage, sim_world);
                }
                DropOff::Keep => {}
                DropOff::Move(point) => {
                    let l = h.new_location(NewLocation::plain(point, true), sim_world);
                    replace_work(h, u, Some(l), sim_world);
                    h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
                }
            },
            MemberOrder::Gather { resource, tile: (x, y), current_goal, behind, reachable } => {
                let Some(reachable) = reachable else {
                    cursor.pending = Some((u, order));
                    h.advance_plan(&mut cursor, sim_world);
                    continue;
                };
                if reachable {
                    cursor.resume = Some(AfterCheck::Reachable { unit: u, resource, current_goal, behind });
                } else {
                    let point = [x as f32, y as f32, 0.0];
                    let l = h.new_location(NewLocation::plain(point, true), sim_world);
                    if behind {
                        h.queue_goal(u, QueueEntry { goal: Some(l), index: 0 }, sim_world);
                    } else {
                        replace_work(h, u, Some(l), sim_world);
                        h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
                    }
                }
            }
            MemberOrder::GatherOrder { clear, behind } => {
                if clear {
                    h.clear_gathered(u, sim_world);
                }
                let c = h.clone_goal(goal, sim_world);
                if behind {
                    h.queue_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
                } else {
                    replace_work(h, u, c, sim_world);
                    h.act(u, EEUnitActionID::kActionMoveToWaitingArea, sim_world);
                }
            }
            MemberOrder::Ground { behind } => {
                if behind {
                    let c = h.clone_goal(goal, sim_world);
                    h.queue_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
                } else {
                    h.set_special_attack(u, gs.special_attack != 0, sim_world);
                    h.clear_goal_queue(u, 0, sim_world);
                    let c = h.clone_goal(goal, sim_world);
                    h.set_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
                    h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
                }
            }
            MemberOrder::Attack { behind, plan } => cursor.resume = issue_attack(h, &gs, (u, behind, plan), sim_world),
            MemberOrder::Heal { location, commandable, mobile } => {
                if commandable && h.suits(goal, u, sim_world) {
                    let c = h.clone_goal(goal, sim_world);
                    replace_work(h, u, c, sim_world);
                    h.act(u, EEUnitActionID::kActionTurnToFaceHealee, sim_world);
                    healing = true;
                } else if mobile {
                    let l = h.new_location(NewLocation::plain(location, false), sim_world);
                    replace_work(h, u, Some(l), sim_world);
                    h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
                }
            }
            MemberOrder::HeldGoal { behind } => {
                queue_held(h, u, behind, |h, sim_world| h.clone_goal(goal, sim_world), sim_world)
            }
            MemberOrder::Explore { airport, takeoff } => {
                if let Some((x, y)) = airport {
                    let copy = h.clone_goal(goal, sim_world);
                    h.set_explore_tile(copy, [x, y], sim_world);
                    h.squadron(u, copy, false, false, sim_world);
                } else {
                    h.clear_goals(u, 0, sim_world);
                    let c = h.clone_goal(goal, sim_world);
                    replace_work(h, u, c, sim_world);
                }
                h.act(u, EEUnitActionID::kActionFindUnexploredArea, sim_world);
                if airport.is_some() {
                    h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
                } else if takeoff {
                    h.act(u, EEUnitActionID::kActionTakeoff, sim_world);
                }
            }
            MemberOrder::HeldLocation(location) => {
                queue_held(h, u, false, |h, sim_world| Some(h.new_location(location, sim_world)), sim_world)
            }
            MemberOrder::Move(location) => {
                let next = h.new_location(NewLocation::plain(location, true), sim_world);
                replace_work(h, u, Some(next), sim_world);
                h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
            }
            MemberOrder::Follow => {
                let next = h.clone_goal(goal, sim_world);
                replace_work(h, u, next, sim_world);
                h.act(u, EEUnitActionID::kActionGetNextPatrolPoint, sim_world);
            }
        }
        if cursor.resume.is_none() && cursor.orders.as_ref().expect("started plan").remaining.is_empty() {
            break;
        }
        h.advance_plan(&mut cursor, sim_world);
    }
    match task {
        GroupTask::Disband => h.finish(g, sim_world),
        GroupTask::Heal { patient, .. } => h.send_command(
            g,
            if healing { PlannerMarker::Heal(patient) } else { PlannerMarker::Move(patient) },
            sim_world,
        ),
        GroupTask::AttackUnit(_) => h.clear_attacker(goal, sim_world),
        GroupTask::Formation { .. } => {
            lay_out_formation(h, g, gs, cursor.location.expect("formation location"), sim_world)
        }
        _ => {}
    }
}

enum AttackPlan {
    Airport,
    Held,
    Takeoff,
    Carrier { append: bool },
    Ordinary,
    Priest { complex: Option<UnitHandle>, class: Option<UnitClassHandle>, crusader: bool },
    Convert,
    PriestAttack,
}

impl AttackPlan {
    fn choose(
        records: &impl AgRecords,
        member: (UnitHandle, EeUnitsAgUnit),
        target: Option<UnitHandle>,
        queued: bool,
    ) -> Self {
        let (unit, s) = member;
        if s.unit_type == known::unit::B_AIRPORT {
            Self::Airport
        } else if s.flies() && s.container.is_some() {
            Self::Held
        } else if s.flies() && s.landed() {
            Self::Takeoff
        } else if s.is_priest != 0 {
            let t = records.unit(target);
            Self::Priest { complex: t.complex, class: t.class_obj, crusader: s.is_crusader != 0 }
        } else if s.carrier() {
            Self::Carrier { append: queued && records.queued_goal(unit, 1).is_some() }
        } else {
            Self::Ordinary
        }
    }
}

/// A conversion can change the goal before the priest chooses an attack.
fn issue_attack<H: AgHost + ?Sized>(
    h: &mut H,
    gs: &EeUnitsAgGroup,
    (u, behind, plan): (UnitHandle, bool, AttackPlan),
    sim_world: &mut crate::World,
) -> Option<AfterCheck> {
    let goal = gs.goal;
    let queued = gs.queued != 0;
    // the plain attack: queued behind the current goal, or the goal now with `action`
    let attack = |sim_world: &mut crate::World, h: &mut H, action: EEUnitActionID| {
        if behind {
            let c = h.clone_goal(goal, sim_world);
            h.queue_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
            false
        } else {
            h.clear_goal_queue(u, 0, sim_world);
            let c = h.clone_goal(goal, sim_world);
            h.set_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
            h.act(u, action, sim_world);
            true
        }
    };
    match plan {
        AttackPlan::Airport => {
            h.squadron(u, goal, true, queued, sim_world);
            if !queued {
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
        }
        AttackPlan::Held => queue_held(h, u, behind, |h, sim_world| h.clone_goal(goal, sim_world), sim_world),
        AttackPlan::Takeoff => {
            attack(sim_world, h, EEUnitActionID::kActionTakeoff);
        }
        AttackPlan::Carrier { append: true } => {
            let c = h.clone_goal(goal, sim_world);
            h.queue_goal(u, QueueEntry { goal: c, index: 1 }, sim_world);
        }
        AttackPlan::Carrier { append: false } => {
            h.clear_goal_queue(u, 1, sim_world);
            let c = h.clone_goal(goal, sim_world);
            h.set_goal(u, QueueEntry { goal: c, index: 1 }, sim_world);
            h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
        }
        AttackPlan::Ordinary => {
            if attack(sim_world, h, EEUnitActionID::kActionInitialAttackState) {
                h.set_special_attack(u, gs.special_attack != 0, sim_world);
            }
        }
        AttackPlan::Priest { complex, class, crusader } => {
            let converts = complex.is_some_and(|complex| h.can_convert(u, complex, sim_world));
            if converts && !crusader {
                attack(sim_world, h, EEUnitActionID::kActionConvertEnemyUnit);
            } else {
                return Some(AfterCheck::Conversion { unit: u, class, behind, converts });
            }
        }
        AttackPlan::Convert => {
            attack(sim_world, h, EEUnitActionID::kActionConvertEnemyUnit);
        }
        AttackPlan::PriestAttack => {
            attack(sim_world, h, EEUnitActionID::kActionInitialAttackState);
        }
    }
    None
}

#[cfg(test)]
#[path = "ag_tests.rs"]
mod tests;
