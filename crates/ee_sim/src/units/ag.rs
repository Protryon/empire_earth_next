//! Active group planning, formation layout, and splitting members by capability.
//! Preserve the order of goal changes and callbacks, f32 computations and the
//! original sort order. A callback can change the next member or its goals.

use super::goals::QueueEntry;
use crate::game_ids::ResourceType;
use crate::game_ids::TerrainType;
use crate::ids::FamilyId;
use crate::ids::TechnologyId;
use crate::ids::{GoalId, PlayerHandle, UnitClassHandle, UnitHandle, UnitHandleKey};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{AiKind, EEUnitCategory};
use ee_base::math::types::Ge3DPoint;
use ee_base::math::um;
use ee_data::known;
use ee_data::unit_roles::{Role, Roles};

#[path = "ag_marker.rs"]
mod marker;
#[cfg(not(test))]
pub(super) use marker::MarkerOrder;
pub use marker::{CommandMarker, GroupMarker, MarkerPlacement};

// ---- the original's constants (checked against the headers by header_consts.rs)
const UNIT_TYPE_AIRPORT: u32 = ee_data::known::unit::B_AIRPORT as u32;
const UNIT_TYPE_NAVY_YARD: u32 = ee_data::known::unit::B_NAVY_YARD as u32;
#[cfg(test)]
const UNIT_TYPE_HURRICANE: u32 = ee_data::known::unit::HURRICANE as u32;
#[cfg(test)]
const UNIT_TYPE_CP_MISSILE_BASE: u32 = ee_data::known::unit::CP_MISSILE_BASE as u32;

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
    pub unit_type: u32,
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
    fn has_role(&self, role: Role) -> bool {
        role.is_of(self.set_roles, self.unit_type as i32, Some(self.category))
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
        Some(FormationStep::Held { unit, has_goal: member.goal_state.is_some() })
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
pub struct FormationMember {
    pub unit: UnitHandle,
    pub location: [f32; 3],
    pub position: [f32; 3],
    pub max_velocity: f32,
    pub inner_sphere: f32,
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

/// A filter scans through every member that can stay without a callback.
/// After a removal the next member occupies the removed index.
#[derive(Clone, Copy)]
enum Filter {
    Attackers,
    Mobile,
    AroundUnit(SpreadTarget),
    Resource(Option<UnitHandle>),
    Tile { tile: (i32, i32), unload: bool },
    Calamity(CastOrder),
}

fn attacker(s: &EeUnitsAgUnit) -> bool {
    s.commandable != 0
        && s.hit_points > 0
        && s.is_built != 0
        && (s.attack != 0.0 || s.air_traffic_type != 0 || s.has_role(Role::CountsAsAttacker) || s.is_priest != 0)
}

fn mobile(s: &EeUnitsAgUnit) -> bool {
    s.commandable != 0 && s.hit_points > 0 && (s.max_velocity != 0.0 || s.unit_type == UNIT_TYPE_AIRPORT)
}

pub enum Departure {
    Remove,
    Split(UnitHandle, SplitRoute),
    /// A priest that cannot attack the target must be able to convert its complex unit.
    CheckRange {
        target: Option<UnitHandle>,
        player: Option<PlayerHandle>,
        convert: Option<Option<UnitHandle>>,
        slow: bool,
    },
    HoldAttacker,
}

pub struct FilterWalk {
    pub(super) group: crate::ids::GroupId,
    filter: Filter,
    index: u32,
    target: Option<(Option<UnitHandle>, EeUnitsAgUnit)>,
    checking_range: bool,
}

impl FilterWalk {
    pub(super) fn next(&mut self, r: &impl AgRecords, groups: &mut SplitGroups) -> Option<(UnitHandle, Departure)> {
        // Resolve the live ID once, before any removal can replace it.
        // The later range checks and attack launch retain that same target.
        match self.filter {
            Filter::AroundUnit(target) => {
                self.target.get_or_insert_with(|| {
                    let unit = match target {
                        SpreadTarget::Handle(handle) => handle,
                        SpreadTarget::Live(id) => r.live_handle(id),
                    };
                    (unit, r.unit(unit))
                });
            }
            Filter::Resource(target) => {
                self.target.get_or_insert_with(|| (target, r.unit(target)));
            }
            Filter::Calamity(order) => {
                groups.cast.get_or_insert_with(|| r.cast_target(order));
            }
            _ => {}
        }
        loop {
            let count = r.group(self.group).count;
            while self.index < count {
                let Some((unit, s)) = r.member(self.group, self.index) else { break };
                let departure = match self.filter {
                    Filter::Attackers => (!attacker(&s)).then_some(Departure::Remove),
                    Filter::Mobile => (!mobile(&s)).then_some(Departure::Remove),
                    Filter::AroundUnit(_) if !self.checking_range => (!attacker(&s)).then_some(Departure::Remove),
                    Filter::AroundUnit(_) => {
                        let (target, t) = self.target.as_ref().expect("attack target");
                        if s.hit_points <= 0 {
                            Some(Departure::Remove)
                        } else {
                            let attacks = s.unit_type == UNIT_TYPE_AIRPORT
                                || s.carrier()
                                || s.has_role(Role::StoresMissiles)
                                || r.can_attack_class(unit, t.class_obj);
                            let slow = s.range > s.line_of_sight;
                            if attacks && !slow {
                                None
                            } else if !attacks && s.is_priest == 0 {
                                Some(if slow { Departure::Remove } else { Departure::Split(unit, SplitRoute::Move) })
                            } else {
                                Some(Departure::CheckRange {
                                    target: *target,
                                    player: s.player,
                                    convert: (!attacks).then_some(t.complex),
                                    slow,
                                })
                            }
                        }
                    }
                    Filter::Calamity(order) => {
                        let (node, _) = groups.cast.expect("resolved cast order");
                        let casts = s.commandable != 0
                            && s.hit_points > 0
                            && s.has_special_attack != 0
                            && r.can_cast(unit, (order.class, node));
                        (!casts).then_some(Departure::HoldAttacker)
                    }
                    Filter::Resource(_) | Filter::Tile { .. } => {
                        let stays = if matches!(self.filter, Filter::Tile { unload: true, .. }) {
                            s.is_transport != 0 || s.paratrooper_bomber != 0
                        } else {
                            s.citizen()
                        };
                        if s.commandable != 0 && s.hit_points > 0 && stays {
                            None
                        } else if s.hit_points > 0 && s.max_velocity > 0. {
                            let route = if let Filter::Tile { tile, .. } = self.filter {
                                SplitRoute::Tile { tile, on_map: s.tile.is_some() }
                            } else {
                                self.target
                                    .as_ref()
                                    .filter(|(_, t)| t.family == known::family::ANIMAL)
                                    .map_or(SplitRoute::Move, |(_, t)| SplitRoute::Animal(t.class_obj))
                            };
                            Some(Departure::Split(unit, route))
                        } else {
                            Some(Departure::Remove)
                        }
                    }
                };
                if let Some(call) = departure {
                    return Some((unit, call));
                }
                self.index += 1;
            }
            match self.filter {
                Filter::AroundUnit(_) if !self.checking_range => {
                    self.checking_range = true;
                    self.index = 0;
                }
                Filter::AroundUnit(_) if groups.moving.is_some() => {
                    self.group = groups.moving.unwrap();
                    self.index = 0;
                    self.filter = Filter::Mobile;
                }
                _ => {
                    if let Filter::Resource(target) = self.filter {
                        if groups.moving.is_some() {
                            let t = r.unit(target);
                            groups.point = {
                                let (x, y) = t.tile_or_far();
                                [x as f32, y as f32]
                            };
                        }
                    }
                    if matches!(self.filter, Filter::Mobile) && count == 0 {
                        groups.moving = None;
                    }
                    return None;
                }
            }
        }
    }
}

fn filter_members<H: AgHost + ?Sized>(
    h: &mut H,
    group: crate::ids::GroupId,
    filter: Filter,
    sim_world: &mut crate::World,
) -> SplitGroups {
    let mut groups = SplitGroups::new(group);
    let mut walk = FilterWalk { group, filter, index: 0, target: None, checking_range: false };
    while let Some((unit, call)) = h.next_departure(&mut walk, &mut groups, sim_world) {
        match call {
            Departure::Remove => {}
            Departure::Split(member, route) => h.join_split(&mut groups, member, route, sim_world),
            Departure::HoldAttacker => {
                h.join_split(&mut groups, unit, SplitRoute::Attacker, sim_world);
                h.dereference(unit, sim_world);
            }
            Departure::CheckRange { target, player, convert, slow } => {
                let able = convert.is_none_or(|complex| {
                    complex.is_some_and(|complex| h.can_priest_convert(unit, complex, sim_world))
                });
                if able && (!slow || h.seen_by(target, player, sim_world)) {
                    walk.index += 1;
                } else {
                    h.remove(walk.group, unit, sim_world);
                }
            }
        }
    }
    groups
}

pub fn keep_attackers<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    filter_members(h, g, Filter::Attackers, sim_world);
}

pub fn keep_mobile<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    filter_members(h, g, Filter::Mobile, sim_world);
}

/// The split-off group's move to `point` facing from its first unit to the tile (x, y).
fn launch_move<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    ng: crate::ids::GroupId,
    point: [f32; 2],
    aim: [f32; 2],
    sim_world: &mut crate::World,
) {
    let goal = SplitGoal::Move { point, aim };
    h.launch(
        g,
        SplitOrder { group: ng, goal, action: EEUnitActionID::kActionPrepareToMove, marker: PlannerMarker::Move(None) },
        sim_world,
    );
}

/// `SpreadAroundUnit`: keeps the attackers able to hit the target (ranged ones only if they see it); the other
/// mobile non-priests split off into a group moving to the target's tile.
pub fn spread_around_unit<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    target: SpreadTarget,
    [x, y]: [i32; 2],
    sim_world: &mut crate::World,
) {
    let ng = filter_members(h, g, Filter::AroundUnit(target), sim_world).moving;
    let Some(ng) = ng else {
        return;
    };
    let (fx, fy) = (x as f32, y as f32);
    launch_move(h, g, ng, [fx, fy], [fx, fy], sim_world);
}

/// A split may produce both a moving group and an attacking group. Resolve
/// membership after removal, in the same edit that admits the unit.
pub enum SplitRoute {
    Move,
    Animal(Option<UnitClassHandle>),
    Tile { tile: (i32, i32), on_map: bool },
    Attacker,
}

pub struct SplitGroups {
    cast: Option<(Option<crate::ids::TechNodeId>, Option<UnitHandle>)>,
    pub(super) parent: crate::ids::GroupId,
    moving: Option<crate::ids::GroupId>,
    attacking: Option<crate::ids::GroupId>,
    point: [f32; 2],
}
impl SplitGroups {
    fn new(parent: crate::ids::GroupId) -> Self {
        Self { cast: None, parent, moving: None, attacking: None, point: [0.; 2] }
    }
    pub(super) fn destination(
        &mut self,
        records: &impl AgRecords,
        unit: UnitHandle,
        route: SplitRoute,
    ) -> Option<&mut Option<crate::ids::GroupId>> {
        match route {
            SplitRoute::Move => Some(&mut self.moving),
            SplitRoute::Animal(class) if records.can_attack_class(unit, class) => Some(&mut self.attacking),
            SplitRoute::Animal(_) => Some(&mut self.moving),
            SplitRoute::Tile { tile, on_map } => {
                self.point = spread_point(records, unit, on_map, tile);
                Some(&mut self.moving)
            }
            SplitRoute::Attacker => {
                let s = records.unit(unit);
                (s.hit_points > 0 && s.attack > 0.).then_some(&mut self.attacking)
            }
        }
    }
}

/// `SpreadAroundResource`: the citizens stay; the other mobile units split off to attack the resource (an animal
/// they can attack) or into a group moving next to it.
pub fn spread_around_resource<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    let SplitGroups { moving: others, attacking: attackers, point: [x, y], .. } =
        filter_members(h, g, Filter::Resource(target), sim_world);
    if let Some(others) = others {
        launch_move(h, g, others, [x + 0.5, y + 0.5], [x, y], sim_world);
    }
    let Some(attackers) = attackers else {
        return;
    };
    let goal = SplitGoal::Attack { target, inherit: false };
    h.launch(
        g,
        SplitOrder {
            group: attackers,
            goal,
            action: EEUnitActionID::kActionAttackEnemyUnit,
            marker: PlannerMarker::Attack(target),
        },
        sim_world,
    );
}

/// Traverse tile occupants in map order while the unit and footprints are stable.
fn spread_point(records: &impl AgRecords, unit: UnitHandle, on_map: bool, (x, y): (i32, i32)) -> [f32; 2] {
    if records.has_tile(x, y) && on_map {
        for on in records.tile_units(x, y) {
            if records.unit(on).tile_size <= 1 || records.passable_by(on, unit) {
                continue;
            }
            let (tx, ty) = records.nearest_footprint(unit, on);
            if records.has_tile(tx, ty) {
                return [tx as f32, ty as f32];
            }
        }
    }
    [x as f32, y as f32]
}

/// `SpreadAroundTile` (the citizens stay) and `SpreadForUnload` (the transports stay): the other mobile units
/// split off into a group moving to the tile, or beside a building on it.
pub fn spread_around_tile<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    [x, y]: [i32; 2],
    for_unload: bool,
    sim_world: &mut crate::World,
) {
    let SplitGroups { moving: ng, point, .. } =
        filter_members(h, g, Filter::Tile { tile: (x, y), unload: for_unload }, sim_world);
    let Some(ng) = ng else {
        return;
    };
    launch_move(h, g, ng, point, [x as f32, y as f32], sim_world);
}

/// `SplitCalamityCasters`: the units able to cast the calamity stay; the other living attackers split off into a
/// group attacking the target.
pub fn split_calamity_casters<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    order: CastOrder,
    sim_world: &mut crate::World,
) {
    let groups = filter_members(h, g, Filter::Calamity(order), sim_world);
    let ng = groups.attacking;
    let Some(ng) = ng else {
        return;
    };
    let (_, target) = groups.cast.expect("resolved cast order");
    let goal = SplitGoal::Attack { target, inherit: true };
    h.launch(
        g,
        SplitOrder {
            group: ng,
            goal,
            action: EEUnitActionID::kActionAttackEnemyUnit,
            marker: PlannerMarker::Move(None),
        },
        sim_world,
    );
}

/// `IsReserved`: a reserved destination at the point, or one whose unit's half inner radius reaches it.
pub(super) fn is_reserved(world: &crate::World, group: &crate::world::Group, p: [f32; 3]) -> bool {
    reserved_by(group, p, |id| {
        let unit = world.units().get_by_saved(crate::ids::SavedUnitId::new(id))?;
        Some(world.class(unit.unit.unit_class?)?.fields.inner_collision_sphere)
    })
}

fn reserved_by(group: &crate::world::Group, p: [f32; 3], sphere: impl Fn(u32) -> Option<f32>) -> bool {
    let mut result = false;
    for (&id, &d) in &group.destinations {
        if d == p {
            return true;
        }
        let Some(radius) = sphere(id) else { continue };
        let point = Ge3DPoint { x: p[0], y: p[1], z: p[2] };
        let half = radius * 0.5;
        if point.distance_to_squared(Ge3DPoint { x: d[0], y: d[1], z: d[2] }) < half * (radius * 0.5) {
            result = true;
        }
    }
    result
}

/// `IsCellTaken`: a reserved destination at the point or in its unit region cell.
pub(super) fn is_cell_taken(world: &crate::World, group: &crate::world::Group, p: [f32; 3]) -> bool {
    let size = super::rec::order_map(world).and_then(|m| m.unit_regions_ref()).map_or(0, |r| r.size());
    cell_taken_by(group, p, size)
}

fn cell_taken_by(group: &crate::world::Group, p: [f32; 3], size: i32) -> bool {
    let mut result = false;
    for &d in group.destinations.values() {
        if d == p {
            return true;
        }
        let (x, y) = (d[0] as i32, d[1] as i32);
        let (px, py) = (p[0] as i32, p[1] as i32);
        if size > 0 && (x.wrapping_div(size), y.wrapping_div(size)) == (px.wrapping_div(size), py.wrapping_div(size)) {
            result = true;
        }
    }
    result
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

#[derive(Debug, PartialEq)]
enum DropOff {
    Queue,
    Store {
        storage: UnitHandle,
        gathering: Option<GoalId>,
    },
    /// An empty gatherer keeps its gather goal (port divergence, below).
    Keep,
    Move([f32; 3]),
}

/// Resolve the existing goal, the cargo type and a fallback destination in
/// one read. Clearing gathered resources and assigning goals can reenter.
///
/// Port divergence: the original sent every member without a load it could deposit to a plain Location goal beside
/// the storage, so a gatherer that was empty at the click (waiting for a place at a bush or mine, or just back from
/// a trip) dropped its gather goal and stood idle at the building. A right click on a drop site with a gathering
/// group then left most of the group idle there. Such a member now keeps its gather goal: it has nothing to drop
/// off and goes on gathering, as the carriers do after their deposit.
fn drop_off(
    records: &impl AgRecords,
    member: (UnitHandle, EeUnitsAgUnit),
    storage: Option<UnitHandle>,
    queued: bool,
) -> DropOff {
    let (unit, s) = member;
    if queued && s.goal_state.is_some() {
        return DropOff::Queue;
    }
    if let Some(storage) = storage.filter(|&u| s.resource_amount > 0 && records.can_take(u, s.resource_type)) {
        let gathering = records.gather_targets(s.goal_state).and(s.goal_state);
        return DropOff::Store { storage, gathering };
    }
    if s.resource_amount <= 0 && records.gather_targets(s.goal_state).is_some_and(|(resource, _)| resource.is_some()) {
        return DropOff::Keep;
    }
    let st = records.unit(storage);
    let mut tile = st.tile_or_far();
    if let Some(storage) = storage.filter(|_| st.tile_size > 1) {
        let (x, y) = records.nearest_footprint(unit, storage);
        if records.has_tile(x, y) {
            tile = (x, y);
        }
    }
    DropOff::Move([tile.0 as f32, tile.1 as f32, 0.])
}

/// Only data read before the first member receives its order belongs here.
/// Member state, suitability and conversion flags are refreshed after callbacks.
#[derive(Clone, Copy)]
enum GroupTask {
    Disband,
    Formation { unload: bool },
    DropOff(Option<UnitHandle>),
    Gather(Option<UnitHandle>),
    AttackLocation,
    AttackUnit(Option<UnitHandle>),
    Heal { patient: Option<UnitHandle>, location: [f32; 3] },
    Explore,
    Patrol,
    None,
}

enum MemberOrder {
    DropOff(DropOff),
    Gather { resource: Option<UnitHandle>, tile: (i32, i32), current_goal: Option<GoalId>, reachable: Option<bool> },
    GatherOrder { clear: bool, behind: bool },
    Ground { behind: bool },
    Attack { behind: bool, plan: AttackPlan },
    Heal { location: [f32; 3], commandable: bool, mobile: bool },
    HeldGoal { behind: bool },
    HeldLocation(NewLocation),
    Explore { airport: Option<(i32, i32)>, takeoff: bool },
    Move([f32; 3]),
    Follow,
}

/// Decisions that depend on records a reachability or conversion callback
/// can change. If the callback leaves no order, scan the next member in place.
enum AfterCheck {
    Reachable { unit: UnitHandle, resource: Option<UnitHandle>, current_goal: Option<GoalId> },
    Conversion { unit: UnitHandle, class: Option<UnitClassHandle>, behind: bool, converts: bool },
}

impl AfterCheck {
    fn resolve(self, r: &impl AgRecords, state: EeUnitsAgGroup) -> Option<(UnitHandle, MemberOrder)> {
        match self {
            Self::Reachable { unit, resource, current_goal } => {
                let current = r.gather_targets(current_goal).map(|(resource, _)| resource);
                if current == Some(resource) {
                    return None;
                }
                let behind = state.queued != 0 && current_goal.is_some();
                let clear = !behind
                    && current.flatten().is_some_and(|id| {
                        let old = r.unit(id);
                        old.resource_type != ResourceType::WOOD && old.family != known::family::ANIMAL
                    });
                Some((unit, MemberOrder::GatherOrder { clear, behind }))
            }
            Self::Conversion { unit, class, behind, converts } => {
                let plan = if converts && r.is_convert_attack(state.goal) {
                    AttackPlan::Convert
                } else if r.can_attack_class(unit, class) {
                    AttackPlan::PriestAttack
                } else {
                    return None;
                };
                Some((unit, MemberOrder::Attack { behind, plan }))
            }
        }
    }
}

/// Keep the original member count and goal targets. Resolve each eligible
/// member and its order together, stopping before the first callback.
struct Orders {
    group: crate::ids::GroupId,
    state: EeUnitsAgGroup,
    task: GroupTask,
    remaining: std::ops::Range<u32>,
}
impl Orders {
    fn begin(r: &impl AgRecords, group: crate::ids::GroupId) -> Self {
        let state = r.group(group);
        let goal = state.goal;
        let task = if state.count == 0 {
            GroupTask::None
        } else {
            match state.action {
                EEUnitActionID::kActionDisband => GroupTask::Disband,
                EEUnitActionID::kActionUnloadTransport | EEUnitActionID::kActionPrepareToMove => {
                    GroupTask::Formation { unload: state.action == EEUnitActionID::kActionUnloadTransport }
                }
                EEUnitActionID::kActionDropoffResource => {
                    GroupTask::DropOff(r.gather_targets(goal).unwrap_or_default().1)
                }
                EEUnitActionID::kActionGatherResource => {
                    GroupTask::Gather(r.gather_targets(goal).unwrap_or_default().0)
                }
                EEUnitActionID::kActionAttackLocation => GroupTask::AttackLocation,
                EEUnitActionID::kActionAttackEnemyUnit => GroupTask::AttackUnit(r.attack_target(goal)),
                EEUnitActionID::kActionHealUnit => {
                    let patient = r.heal_target(goal);
                    GroupTask::Heal { patient, location: r.unit(patient).location }
                }
                EEUnitActionID::kActionFindUnexploredArea => GroupTask::Explore,
                EEUnitActionID::kActionMoveToNextPatrolPoint => GroupTask::Patrol,
                _ => GroupTask::None,
            }
        };
        Self { group, state, task, remaining: 0..state.count }
    }

    fn next(&mut self, r: &impl AgRecords) -> Option<(UnitHandle, MemberOrder)> {
        if matches!(self.task, GroupTask::None | GroupTask::Disband | GroupTask::Formation { .. }) {
            return None;
        }
        let queued = self.state.queued != 0;
        for i in self.remaining.by_ref() {
            let Some((u, s)) = r.member(self.group, i) else { continue };
            let commandable = s.commandable != 0;
            if !commandable && !matches!(self.task, GroupTask::Heal { .. }) {
                continue;
            }
            let held = s.flies() && s.container.is_some();
            let behind = queued && s.goal_state.is_some();
            let order = match self.task {
                GroupTask::DropOff(storage) => MemberOrder::DropOff(drop_off(r, (u, s), storage, queued)),
                GroupTask::Gather(resource) => {
                    let t = r.unit(resource);
                    MemberOrder::Gather { resource, tile: t.tile_or_far(), current_goal: s.goal_state, reachable: None }
                }
                GroupTask::AttackLocation if s.can_attack_ground == 0 => continue,
                GroupTask::AttackLocation if held => MemberOrder::HeldGoal { behind },
                GroupTask::AttackLocation => MemberOrder::Ground { behind },
                GroupTask::AttackUnit(enemy) => {
                    MemberOrder::Attack { behind, plan: AttackPlan::choose(r, (u, s), enemy, queued) }
                }
                GroupTask::Heal { location, .. } if held => {
                    MemberOrder::HeldLocation(NewLocation::plain(location, false))
                }
                GroupTask::Heal { location, .. } => {
                    let mobile = s.max_velocity > 0.;
                    if !commandable && !mobile {
                        continue;
                    }
                    MemberOrder::Heal { location, commandable, mobile }
                }
                GroupTask::Explore if held => MemberOrder::HeldGoal { behind: false },
                GroupTask::Explore => MemberOrder::Explore {
                    airport: (s.unit_type == UNIT_TYPE_AIRPORT).then_some(s.tile_or_far()),
                    takeoff: s.flies() && s.landed(),
                },
                GroupTask::Patrol => {
                    let location = || r.unit(r.patrol_point(self.state.goal)).location;
                    if held {
                        MemberOrder::HeldLocation(NewLocation::plain(location(), true))
                    } else if s.can_patrol == 0
                        && (s.detached == 0 || !r.has_action(s.class_obj, EEUnitActionID::kActionGetNextPatrolPoint))
                    {
                        MemberOrder::Move(location())
                    } else {
                        MemberOrder::Follow
                    }
                }
                GroupTask::None | GroupTask::Disband | GroupTask::Formation { .. } => return None,
            };
            return Some((u, order));
        }
        None
    }
}

/// Carry only decisions and the original scan bounds across callbacks.
pub struct Plan {
    pub(super) group: crate::ids::GroupId,
    orders: Option<Orders>,
    resume: Option<AfterCheck>,
    pending: Option<(UnitHandle, MemberOrder)>,
    pub(super) location: Option<[f32; 3]>,
}

impl Plan {
    pub(super) fn new(group: crate::ids::GroupId) -> Self {
        Self { group, orders: None, resume: None, pending: None, location: None }
    }

    /// A previous assignment may still owe an output callback. Keep its
    /// selected member and tile stable until reachability can be tested.
    /// A standalone runner can retain outputs through the entire tick.
    /// Crossing the edit boundary once is sufficient even if they remain.
    pub(super) fn prepare<R: AgRecords>(
        &mut self,
        records: &mut R,
        outputs_pending: bool,
        check: impl FnOnce(&mut R, UnitHandle, (i32, i32)) -> bool,
    ) -> Option<(Option<GoalId>, bool)> {
        let resuming = self.pending.is_some();
        let location = self.advance(records);
        if resuming || !outputs_pending {
            self.check_target(|unit, tile| check(records, unit, tile));
        }
        location
    }

    fn check_target(&mut self, check: impl FnOnce(UnitHandle, (i32, i32)) -> bool) {
        if let Some((unit, MemberOrder::Gather { tile, reachable, .. })) = &mut self.pending {
            *reachable = Some(check(*unit, *tile));
        }
    }
    /// Prepare the next command or request a formation goal location. The
    /// caller publishes the unload flag before resolving the location.
    fn advance(&mut self, r: &impl AgRecords) -> Option<(Option<GoalId>, bool)> {
        if matches!(self.pending, Some((_, MemberOrder::Gather { reachable: None, .. }))) {
            return None;
        }
        let orders = self.orders.get_or_insert_with(|| Orders::begin(r, self.group));
        if let GroupTask::Formation { unload } = orders.task {
            if unload {
                orders.state.moves_together = 1;
            }
            return Some((orders.state.goal, unload));
        }
        self.pending = self.resume.take().and_then(|check| check.resolve(r, orders.state)).or_else(|| orders.next(r));
        None
    }
}

/// `Plan`: hands the group's goal to its units by the group's action.
pub fn plan<H: AgHost + ?Sized>(h: &mut H, g: crate::ids::GroupId, sim_world: &mut crate::World) {
    let mut cursor = Plan::new(g);
    h.advance_plan(&mut cursor, sim_world);
    plan_from(h, cursor, sim_world);
}

/// A hunt puts a temporary attack in front of its gather order. SetGoal alone
/// replaces only the attack, so finishing a different job (or just walking to
/// an unreachable resource) would resume the hunt. Only a Shift order should
/// leave the worker's pending orders in place.
fn replace_work<H: AgHost + ?Sized>(h: &mut H, unit: UnitHandle, goal: Option<GoalId>, world: &mut crate::World) {
    if super::goals::queue_len(unit, 0, world).is_some_and(|len| len > 1) {
        h.clear_goal_queue(unit, 0, world);
    }
    h.set_goal(unit, QueueEntry { goal, index: 0 }, world);
}

pub(super) fn plan_from<H: AgHost + ?Sized>(h: &mut H, mut cursor: Plan, sim_world: &mut crate::World) {
    let mut healing = false;
    let g = cursor.group;
    let orders = cursor.orders.as_ref().expect("started plan");
    let gs = orders.state;
    let task = orders.task;
    let goal = gs.goal;
    let queued = gs.queued != 0;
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
            MemberOrder::Gather { resource, tile: (x, y), current_goal, reachable } => {
                let Some(reachable) = reachable else {
                    cursor.pending = Some((u, order));
                    h.advance_plan(&mut cursor, sim_world);
                    continue;
                };
                if reachable {
                    cursor.resume = Some(AfterCheck::Reachable { unit: u, resource, current_goal });
                } else {
                    let point = [x as f32, y as f32, 0.0];
                    let l = h.new_location(NewLocation::plain(point, true), sim_world);
                    if queued && current_goal.is_some() {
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
                    h.set_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
                    h.act(u, EEUnitActionID::kActionTurnToFaceHealee, sim_world);
                    healing = true;
                } else if mobile {
                    let l = h.new_location(NewLocation::plain(location, false), sim_world);
                    h.set_goal(u, QueueEntry { goal: Some(l), index: 0 }, sim_world);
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
                    h.set_goal(u, QueueEntry { goal: c, index: 0 }, sim_world);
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
                h.set_goal(u, QueueEntry { goal: Some(next), index: 0 }, sim_world);
                h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
            }
            MemberOrder::Follow => {
                let next = h.clone_goal(goal, sim_world);
                h.set_goal(u, QueueEntry { goal: next, index: 0 }, sim_world);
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
        if s.unit_type == UNIT_TYPE_AIRPORT {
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

/// `LayOutFormation`: arranges the formation on the goal, gives every unit a move or unload goal at its slot and
/// requests the paths.
fn lay_out_formation<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    gs: EeUnitsAgGroup,
    location: [f32; 3],
    sim_world: &mut crate::World,
) {
    let queued = gs.queued != 0;
    let goal = gs.goal;
    let kind = gs.goal_kind;
    let facing = match kind {
        Some(EEUnitGoalKind::kGoalLocation) => FormationFacing::Location(goal),
        Some(EEUnitGoalKind::kGoalUnloadTransport) => FormationFacing::Unload(goal),
        _ => FormationFacing::Current,
    };
    let mut scan = FormationScan::default();
    let Arrangement { mut slots, members, speed, moves_together } = loop {
        let Some(step) = h.arrange(g, location, facing, &mut scan, sim_world) else { return };
        let (u, has_goal) = match step {
            FormationStep::Ready(formation) => break formation,
            FormationStep::Held { unit, has_goal } => (unit, has_goal),
        };
        let held = scan.held.expect("only move and unload goals scan aircraft");
        if !(queued && has_goal) {
            h.clear_goal_queue(u, 0, sim_world);
            h.clear_goal_queue(u, 1, sim_world);
        }
        for q in 0..2 {
            let l = h.new_location(held, sim_world);
            if kind == Some(EEUnitGoalKind::kGoalLocation) {
                h.queue_add(u, QueueEntry { goal: Some(l), index: q }, sim_world);
            } else {
                h.queue_goal(u, QueueEntry { goal: Some(l), index: q }, sim_world);
            }
        }
        h.add_time(u, sim_world);
        h.remove(g, u, sim_world);
    };
    let num_slots = slots.len();
    let (mut slot_x, mut slot_y) = (0.0f32, 0.0f32);
    for s in &slots {
        slot_x += s.position[0];
        slot_y += s.position[1];
    }
    let slot_count = num_slots as f32;
    slot_x /= slot_count;
    slot_y /= slot_count;
    let num_units = members.len();
    let mut bounds = Rect::default();
    let mut size = 0.0f32;
    let (mut center_x, mut center_y) = (0.0f32, 0.0f32);
    for (i, s) in members.iter().enumerate() {
        let l = s.location;
        if i != 0 {
            bounds.extend(l[0], l[1]);
        } else {
            bounds = Rect { top: l[1], left: l[0], bottom: l[1], right: l[0] };
        }
        if s.inner_sphere >= size {
            size = s.inner_sphere;
        }
        center_x += l[0];
        center_y += l[1];
    }
    center_x /= num_units as f32;
    center_y /= num_units as f32;
    if !moves_together || size >= FULL_SLOT_SIZE || speed <= SLOW_SPEED {
        let target = [location[0], location[1]];
        let closest = h.rect_closest(bounds, target);
        let distance =
            (closest[0] - target[0]) * (closest[0] - target[0]) + (closest[1] - target[1]) * (closest[1] - target[1]);
        let w = bounds.bottom - bounds.top;
        let hgt = bounds.right - bounds.left;
        let size = if w > hgt { w } else { hgt };
        if !bounds.contains(target[0], target[1]) && distance > size * size {
            assign_across(&members, &mut slots, [slot_x, slot_y], [center_x, center_y]);
        } else {
            assign_nearest(sim_world, &members, &mut slots, location);
        }
    }
    if kind == Some(EEUnitGoalKind::kGoalLocation) {
        if !queued {
            super::ag_destinations::fit_fleet(sim_world, &mut slots, location);
        }
        let compact = sim_world.groups().get(g).is_some_and(|group| {
            group.formation.is_some_and(|formation| {
                crate::formations::units::formation_fields_in(sim_world, formation)
                    .compact_land_line(sim_world, &group.units)
            })
        });
        super::ag_destinations::adjust(sim_world, &mut slots, compact);
        if !queued {
            super::ag_destinations::keep_berths(sim_world, &mut slots);
        }
    }
    give_slot_goals(h, g, &gs, &slots, scan.tile, sim_world);
}

/// The weight of a point across the move direction (`|x dy + y dx| + |x ax + y ay|`).
fn weight(p: [f32; 3], dx: f32, dy: f32, ax: f32, ay: f32) -> f32 {
    let along = (p[0] * dy + p[1] * dx).abs();
    let across = (p[0] * ax + p[1] * ay).abs();
    across + along
}

/// Far from the units: slots and units both in their order across the move direction.
fn assign_across(members: &[FormationMember], slots: &mut [Slot], slot_mean: [f32; 2], center: [f32; 2]) {
    let mut dx = slot_mean[0] - center[0];
    let mut dy = center[1] - slot_mean[1];
    let sum = dx.abs() + dy.abs();
    dx /= sum;
    dy /= sum;
    let ay = dy / 10.0;
    let ax = dx / -10.0;
    let mut slot_order: Vec<(i32, f32)> =
        slots.iter().enumerate().map(|(i, s)| (i as i32, weight(s.position, dx, dy, ax, ay))).collect();
    crate::units::msvc_sort::sort_by(&mut slot_order, |a, b| a.1 < b.1);
    let mut unit_order = Vec::with_capacity(members.len());
    for (j, member) in members.iter().enumerate() {
        unit_order.push((j, weight(member.location, dx, dy, ax, ay)));
    }
    crate::units::msvc_sort::sort_by(&mut unit_order, |a, b| a.1 < b.1);
    for (k, &(slot, _)) in slot_order.iter().enumerate() {
        let Some(&(j, _)) = unit_order.get(k) else { break };
        slots[slot as usize].unit = Some(members[j].unit);
    }
}

/// Near the units: each unit (slower first, then larger, then by index, ascending when most units are ahead)
/// takes the nearest free slot.
fn assign_nearest(world: &crate::World, members: &[FormationMember], slots: &mut [Slot], location: [f32; 3]) {
    let n = members.len();
    // (index, unit, class max velocity, inner sphere)
    let mut order: Vec<(u32, UnitHandle, f32, f32)> =
        members.iter().enumerate().map(|(k, s)| (k as u32, s.unit, s.max_velocity, s.inner_sphere)).collect();
    let mut near = 0usize;
    for s in members.iter().rev() {
        let p = s.position;
        if super::uu_note::angle_from_north(world, p, location) <= QUARTER_TURN {
            near += 1;
        }
    }
    let ascending = near >= n / 2;
    crate::units::msvc_sort::sort_by(&mut order, |a, b| {
        if a.2 < b.2 {
            true
        } else if a.2 != b.2 {
            false
        } else if a.3 == b.3 {
            if ascending {
                a.0 < b.0
            } else {
                a.0 > b.0
            }
        } else {
            a.3 > b.3
        }
    });
    let mut free: Vec<usize> = (0..slots.len()).collect();
    for &(i, u, _, _) in &order {
        let p = members[i as usize].position;
        let point = Ge3DPoint { x: p[0], y: p[1], z: p[2] };
        let mut best: Option<usize> = None;
        let mut best_distance = FLT_MAX;
        for f in (0..free.len()).rev() {
            let s = slots[free[f]].position;
            let squared = point.distance_to_squared(Ge3DPoint { x: s[0], y: s[1], z: s[2] });
            if squared < best_distance || best.is_none() {
                best_distance = squared;
                best = Some(f);
            }
        }
        let Some(best) = best else { break };
        slots[free[best]].unit = Some(u);
        free.remove(best);
    }
}

/// LayOutFormation's last part: every slot's unit gets its goal by its kind (a carrier's queues by the goal's
/// tile, an airport's squadron, a navy yard's two queues, the others' first queue), then the paths.
fn give_slot_goals<H: AgHost + ?Sized>(
    h: &mut H,
    g: crate::ids::GroupId,
    gs: &EeUnitsAgGroup,
    slots: &[Slot],
    tile: Option<(f32, TerrainType)>,
    sim_world: &mut crate::World,
) {
    let queued = gs.queued != 0;
    let kind = gs.goal_kind;
    let slot_count = slots.len() as f32;
    let on_water = match tile {
        None => true,
        Some((height, terrain)) => height < 0.0 || terrain == TerrainType::SPACE,
    };
    let mut queued_units = Vec::new();
    let mut replaced = Vec::new();
    let mut free = 0;
    let mut unloads = false;
    for (i, slot) in slots.iter().enumerate() {
        let Some(u) = slot.unit else { continue };
        let index = i as u32;
        let rank = (index as f32 / slot_count * 4.0) as i32;
        let (FormationPlace { member: s, unload, .. }, location) =
            h.place_member(u, *slot, gs, (index, rank), sim_world);
        if s.goal_state.is_none() {
            free += 1;
        }
        let at_slot = NewLocation::plain(slot.position, false);
        let goal = match kind {
            Some(EEUnitGoalKind::kGoalLocation) => location.expect("location goal"),
            Some(EEUnitGoalKind::kGoalUnloadTransport) => {
                if unload {
                    let goal = h.new_unload(u, [um::floor(slot.position[0]), um::floor(slot.position[1])], sim_world);
                    if h.can_unload_at_destination(goal, sim_world) {
                        unloads = true;
                        goal
                    } else {
                        h.delete_goal(goal, sim_world);
                        h.new_location(at_slot, sim_world)
                    }
                } else {
                    h.new_location(at_slot, sim_world)
                }
            }
            _ => continue,
        };
        let behind = queued && s.goal_state.is_some();
        let carrier_queue = if on_water { 0 } else { 1 };
        let carrier = (queued && s.carrier()).then_some((u, carrier_queue));
        let start_carrier = h.prepare_formation_goal(goal, behind, carrier, sim_world);
        if queued && !behind {
            queued_units.push(u);
        }
        if s.carrier() {
            if queued {
                h.queue_goal(u, QueueEntry { goal: Some(goal), index: carrier_queue as usize }, sim_world);
                if start_carrier {
                    h.act(
                        u,
                        if on_water {
                            EEUnitActionID::kActionPrepareToMove
                        } else {
                            EEUnitActionID::kActionAirportOpen
                        },
                        sim_world,
                    );
                }
            } else if on_water {
                h.clear_goals(u, 0, sim_world);
                h.clear_goal_queue(u, 0, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                h.act(u, EEUnitActionID::kActionPrepareToMove, sim_world);
            } else {
                h.clear_goal_queue(u, 1, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 1 }, sim_world);
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
        } else if s.unit_type == UNIT_TYPE_AIRPORT {
            h.squadron(u, Some(goal), false, queued, sim_world);
            if !queued {
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
            replaced.push(u);
        } else if s.unit_type == UNIT_TYPE_NAVY_YARD {
            if queued {
                if s.goal_state.is_some() {
                    h.queue_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                } else {
                    h.clear_goals(u, 0, sim_world);
                    h.clear_goal_queue(u, 0, sim_world);
                    h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                }
                let (c, has_second) = h.clone_for_yard(u, goal, sim_world);
                if has_second {
                    h.queue_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                } else {
                    h.set_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                }
            } else {
                h.clear_goals(u, 0, sim_world);
                h.clear_goal_queue(u, 0, sim_world);
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                h.clear_goals(u, 2, sim_world);
                h.clear_goal_queue(u, 2, sim_world);
                let c = h.clone_goal(Some(goal), sim_world);
                h.set_goal(u, QueueEntry { goal: c, index: 2 }, sim_world);
                h.act(u, EEUnitActionID::kActionAirportOpen, sim_world);
            }
            replaced.push(u);
        } else if behind {
            h.queue_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
        } else {
            h.clear_goals(u, 0, sim_world);
            h.clear_goal_queue(u, 0, sim_world);
            let takeoff = if s.flies() {
                h.set_flight_goal(u, goal, sim_world) == EEUnitActionID::kActionIdle
            } else {
                h.set_goal(u, QueueEntry { goal: Some(goal), index: 0 }, sim_world);
                false
            };
            h.act(
                u,
                if takeoff { EEUnitActionID::kActionTakeoff } else { EEUnitActionID::kActionPrepareToMove },
                sim_world,
            );
        }
    }
    for u in replaced {
        h.remove(g, u, sim_world);
    }
    if kind == Some(EEUnitGoalKind::kGoalUnloadTransport) {
        h.send_command(g, if unloads { PlannerMarker::Unload } else { PlannerMarker::Move(None) }, sim_world);
    }
    if queued && free == 0 {
        return;
    }
    if !queued {
        h.request_all_paths(g, sim_world);
    } else if !queued_units.is_empty() {
        h.request_paths(g, &queued_units, sim_world);
    }
}

#[cfg(test)]
#[path = "ag_tests.rs"]
mod tests;
