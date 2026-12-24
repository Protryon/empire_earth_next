//! The group commands over the unit store (RUST_PLAN R5b.4 leaf 4 (c), leaf 5): which of a selection's units an
//! active group takes (`EEActiveGroup::Fill`'s test), and the first goal-giving body, Explore (`EEMExplore::Execute`).
//!
//! `EEActiveGroup::Fill(selection, sort, slot)` empties the active group, then takes each unit of the selection, in the
//! selection's order, that is valid, has hit points and belongs to the formation slot
//! (`EEActiveGroup::IsInFormationSlot`: 0 any; 1 air; 2 land or a land building; 3 sea but not submerged; 4 sea and
//! submerged; 5 the space domain; any other slot none). The test reads only the units' plain state, so it is
//! `fill_members` over the store; the caller keeps the group's bookkeeping (the clear, the formation, the sort, each
//! taken unit's move out of its old active group) and applies the answer in order.
//!
//! A unit of a selection that is in no player's list has no record: it is not taken. The C++ test read the object;
//! a unit leaves its list only dead (`RTSPlayer::RemoveKilledUnits`), and the capture of the C++ test found no
//! such unit it would take (PORT_LEARNINGS "R5b.4, fifth round").

use crate::ids::{ClassId, PlayerHandle, SavedUnitId, TechnologyId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::ag::CommandMarker;
use crate::units::host::{EeGoalSpec, Formation, GroupGoal, GroupRef, GroupStart, Host, OrderMember, EE_UNIT_ID_NONE};
use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
use ee_data::known;

use crate::units::store::{EeUnitRecord, UnitView};

/// `EEActiveGroup::IsInFormationSlot` over a record.
pub fn in_formation_slot(unit: &EeUnitRecord, slot: i64) -> bool {
    let domains = unit.domains;
    match slot {
        0 => true,
        1 => domains.has(Domains::AIR),
        2 => domains.has(Domains::LAND) || unit.land_building,
        3 => domains.has(Domains::SEA) && unit.category != Some(EEUnitCategory::kUnitCategorySubmergedNaval),
        4 => domains.has(Domains::SEA) && unit.category == Some(EEUnitCategory::kUnitCategorySubmergedNaval),
        5 => domains.has(Domains::SPACE),
        _ => false,
    }
}

/// `EEActiveGroup::Fill`'s test: the indices into `ids` (a selection's units in its order) of the units the group
/// takes for `slot`, in order (a unit listed twice is taken twice, as the original's loop did).
pub fn fill_members(view: &mut impl UnitView, ids: &[u32], slot: i64, out: &mut Vec<u32>) {
    for (index, &id) in ids.iter().enumerate() {
        let Some(unit) = view.unit(id) else { continue };
        if unit.valid && unit.hit_points > 0 && in_formation_slot(unit, slot) {
            out.push(index as u32);
        }
    }
}

/// `EEMExplore::Execute`: for each formation slot 1..5 a new active group filled from the sender's selection
/// (slowest first); a group that took units goes to the player's pending groups, keeps its mobile units, gets an
/// Explore goal (`new EEUGExplore(false)`) with the action Find Unexplored Area and plans it, and one of its units,
/// drawn by `GetRandom(0, n - 1)`, acknowledges; an empty group is released. The calls are the original's, in its
/// order, and so is the one draw per group that kept a unit.
pub fn explore(host: &mut impl Host, player: Option<PlayerHandle>, selection: GroupRef, sim_world: &mut crate::World) {
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: true }, sim_world)
        else {
            continue;
        };
        host.group_keep_mobile(group, sim_world);
        host.group_order(
            group,
            GroupGoal::Create(EeGoalSpec::Explore { b1c: false }),
            false,
            EEUnitActionID::kActionFindUnexploredArea,
            GroupStart::Replace,
            sim_world,
        );
        host.acknowledge_group(player, group, sim_world);
    }
}

/// The dry command recorder compares the store's filter with live unit fields.
/// It always keeps the store's answer, in selection order, including duplicates.
#[derive(Clone, Copy)]
pub enum MemberFilter {
    GroundAttackers,
    Citizens,
    NonCitizens,
}

impl MemberFilter {
    pub(super) fn retain(
        self,
        members: &mut Vec<u32>,
        mut read: impl FnMut(u32) -> (Option<EeUnitRecord>, bool),
    ) -> u32 {
        let mut mismatches = 0;
        members.retain(|&id| {
            let (record, object) = read(id);
            let keep = match self {
                Self::GroundAttackers => keeps_ground_attacker(record.as_ref()),
                Self::Citizens => keeps_citizen(record.as_ref()),
                Self::NonCitizens => keeps_non_citizen(record.as_ref()),
            };
            mismatches += u32::from(keep != object);
            keep
        });
        mismatches
    }

    #[cfg(test)]
    pub(super) fn check(self, world: &crate::World, members: &mut Vec<u32>) -> u32 {
        self.retain(members, |id| (world.unit_record(id), self.matches_object(world, id)))
    }

    pub(super) fn matches_object(self, world: &crate::World, id: u32) -> bool {
        crate::units::ffi::resolve_unit_in(world, id).is_some_and(|unit| {
            let class = unit.unit.unit_class.and_then(|key| world.class(key));
            if matches!(self, Self::GroundAttackers) {
                return class.is_some_and(|c| c.fields.can_attack_ground);
            }
            let citizen = class.is_some_and(|c| {
                matches!(
                    c.fields.category,
                    EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen
                )
            });
            unit.complex.is_commandable && unit.unit.hit_points > 0 && citizen == matches!(self, Self::Citizens)
        })
    }
}

/// The record is authoritative for a listed unit. A selected unit may
/// have already left its list, in which case only its class is available.
pub struct CommandUnit {
    pub record: Option<EeUnitRecord>,
    /// None: no class
    pub unit_type: Option<ClassId>,
    pub hostile: bool,
}

/// Both endpoints are resolved before any rally goal constructor runs.
pub struct RallySource {
    pub building: EeUnitRecord,
    pub target: Option<(EeUnitRecord, bool)>,
}

impl CommandUnit {
    pub fn target(self, id: u32) -> Option<(EeUnitRecord, bool)> {
        self.record.filter(|u| u.owner == id >> 24).map(|u| (u, self.hostile))
    }
}

impl crate::World {
    pub(super) fn command_member(&self, id: u32) -> Option<crate::world::UnitView<'_>> {
        if id == EE_UNIT_ID_NONE {
            return None;
        }
        let key = crate::world::unit::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(id));
        let (key, _) = key.resolve(self)?;
        crate::world::UnitView::from_world_id(self, key)
    }

    pub(super) fn rally_source(&self, id: SavedUnitId, target: Option<SavedUnitId>) -> Option<RallySource> {
        let part = self.unit_record(id.raw()).filter(|u| u.owner == u32::from(id.player_slot()))?;
        let complex =
            self.command_member(part.id).and_then(|u| u.complex_unit_in(self)).map_or(EE_UNIT_ID_NONE, |u| u.id());
        let building = self.unit_record(complex)?;
        let target = match target {
            Some(id) => Some(self.command_unit(id.raw(), building.player).target(id.raw())?),
            None => None,
        };
        Some(RallySource { building, target })
    }

    /// Whether a unit that takes the building's rally point is an airplane; `None`: it takes none.
    pub(super) fn rally_member(&self, id: u32, building_type: Option<ClassId>) -> Option<bool> {
        let selected = self.command_unit(id, None);
        if selected.unit_type != building_type {
            let class = self.command_member(id)?.class_in(self)?;
            if !crate::units::cls_answers::shares_rally_point(&class.unit_class().fields, building_type?) {
                return None;
            }
        }
        Some(selected.record.is_some_and(|u| u.is_airplane()))
    }

    pub(super) fn command_unit(&self, id: u32, viewer: Option<PlayerHandle>) -> CommandUnit {
        let record = self.unit_record(id);
        let hostile = record
            .and_then(|u| u.player)
            .zip(viewer)
            .is_some_and(|(u, p)| u != p && self.unit_players.hostile_to(u, p));
        let unit_type = record.map_or_else(
            || {
                if id == EE_UNIT_ID_NONE {
                    return None;
                }
                let key = crate::world::unit::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(id));
                let (_, u) = key.resolve(self)?;
                Some(self.class(u.unit.unit_class?)?.fields.unit_type)
            },
            |record| record.unit_type,
        );
        CommandUnit { record, unit_type, hostile }
    }
}

/// `EEActiveGroup::KeepGroundAttackers`' test: the unit's class can attack the ground. A unit in no list has no
/// record and is not kept (the groups it runs on were just filled from valid, living units).
pub fn keeps_ground_attacker(unit: Option<&EeUnitRecord>) -> bool {
    unit.is_some_and(|u| u.can_attack_ground)
}

/// `EEUnitCast<EEComplexUnit>(gWorld.GetUnit(id))` over the store: `RTSWorld::GetUnit` looks in the list of the
/// player whose index is the id's top byte (`RTSPlayer::GetUnit`: its buckets), so the unit is found when its record
/// is in that player's list; then it must be a complex unit.
pub fn world_complex_unit(host: &mut impl Host, id: SavedUnitId, sim_world: &crate::World) -> Option<u32> {
    world_unit(host, id, sim_world).filter(|unit| unit.object_kind == EE_OBJECT_COMPLEX_UNIT).map(|_| id.raw())
}

/// A unit's class's type (`mUnitClass->mUnitType`): the store's, else (a selected unit already out of its list)
/// the object's through the host.
pub fn unit_type(host: &mut impl Host, id: u32, sim_world: &crate::World) -> Option<ClassId> {
    host.command_unit_type(id, sim_world)
}

/// `EEMAttackGround::Execute`: with a selection, the point (x, y) at the map's height (at least 0); for each formation
/// slot 1..5 a new active group filled from the selection (the selection sorted first); a group that took units goes
/// to the player's pending groups and keeps its ground attackers; when some are left, one is drawn
/// (`GetRandom(0, n - 1)`, before the goal), the group gets an Attack Ground goal (`new EEUGAttackGround(point, true)`)
/// with the action Attack Location, plans it, shows the attack marker (`EESendGroupCommand` 0xb9) and the drawn unit
/// acknowledges; an empty group is released.
pub fn attack_ground(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    x: f32,
    y: f32,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let Some(mut z) = host.map_height(x, y, sim_world) else { return };
    if z < 0.0 {
        z = 0.0;
    }
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: false }, sim_world)
        else {
            continue;
        };
        host.group_keep_ground_attackers(group, sim_world);
        let Some(unit) = host.read_group(group, &mut ids, super::host::GroupRead::Pick, sim_world) else { continue };
        let spec = EeGoalSpec::AttackGround { point: [x, y, z], b1c: true };
        host.group_order(
            group,
            GroupGoal::Create(spec),
            false,
            EEUnitActionID::kActionAttackLocation,
            GroupStart::Replace,
            sim_world,
        );
        host.send_group_command(group, EE_UNIT_ID_NONE, player, CommandMarker::Attack, 0, sim_world);
        host.acknowledge_unit(player, unit, sim_world);
    }
}

/// `EEMPatrol::Execute`: the target is the complex unit with the id; for target -1 and a selection, the patrol
/// point nearest to the first selected unit on its nearest town's patrol route (when the town has one). With a
/// target and a selection: a selected path point adds the target's tile to its own route; else for each formation
/// slot 1..5 a new active group filled from the selection (sorted first) goes to the player's pending groups, keeps
/// its mobile units and patrols the target's route (`new EEUGPatrol(target->mPatrolGroup, target, true)`, made before
/// the group's goal is cleared; the route read once, before the loop), with the action Move To Next Patrol Point; it
/// plans, shows the target marker (0xba) and one unit, drawn after the plan, acknowledges; an empty group is released.
pub fn patrol(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    named: Option<SavedUnitId>,
    sim_world: &mut crate::World,
) {
    let target = named.and_then(|id| world_complex_unit(host, id, sim_world));
    let Some((first, point)) = host.patrol_leader(OrderMember::Slot(selection, 0), named.is_none(), sim_world) else {
        return;
    };
    let Some(target) = (match point {
        Some(point) => (point != EE_UNIT_ID_NONE).then_some(point),
        None => target,
    }) else {
        return;
    };
    if unit_type(host, first, sim_world) == Some(known::unit::PATHPOINT) {
        host.patrol_add_unit_tile(first, target, player, sim_world);
        return;
    }
    let route = host.unit_patrol_group(target, sim_world);
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: false }, sim_world)
        else {
            continue;
        };
        host.group_keep_mobile(group, sim_world);
        let spec = EeGoalSpec::PatrolRoute { route, target, b1c: true };
        let goal = host.goal_new(&spec, sim_world);
        host.group_order(
            group,
            GroupGoal::Prepared(goal),
            false,
            EEUnitActionID::kActionMoveToNextPatrolPoint,
            GroupStart::Replace,
            sim_world,
        );
        host.send_group_command(group, EE_UNIT_ID_NONE, player, CommandMarker::Target, 0, sim_world);
        host.acknowledge_group(player, group, sim_world);
    }
}

/// `gWorld.GetUnit(id)` over the store: the unit when its record is in the list of the player whose index is the
/// id's top byte (`RTSWorld::GetUnit` -> `RTSPlayer::GetUnit`).
pub fn world_unit(host: &mut impl Host, id: SavedUnitId, sim_world: &crate::World) -> Option<EeUnitRecord> {
    host.unit(id.raw(), sim_world).filter(|unit| unit.owner == u32::from(id.player_slot()))
}

/// `EEMGatherResource::Execute`: with a selection and a target that has resources left (`resource_amount > 0`), one
/// active group of the whole selection (slot 0, the selection sorted first) goes to the player's pending groups,
/// takes the queued flag and spreads around the resource; when it kept units it gets a Gather goal
/// (`new EEUGGather(target, NULL, true)`, queued as the message says) with the action Gather Resource, plans, shows
/// the target marker on the resource (0xba) and one unit, drawn after the plan, acknowledges.
pub fn gather(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    target: SavedUnitId,
    queued: bool,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    let target_id = target.raw();
    let Some(target) = world_unit(host, target, sim_world) else { return };
    if ids.is_empty() || target.resource_amount <= 0 {
        return;
    }
    let group = host
        .form_group(player, selection, Formation::Resource { target: target_id, queued }, sim_world)
        .expect("whole selection keeps empty groups");
    // Spreading can remove members that cannot reach the resource.
    host.group_ids(group, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let spec = EeGoalSpec::Gather { resource: target_id, dropoff: EE_UNIT_ID_NONE, b1c: true };
    host.group_order(
        group,
        GroupGoal::Create(spec),
        queued,
        EEUnitActionID::kActionGatherResource,
        GroupStart::Replace,
        sim_world,
    );
    host.send_group_command(group, target_id, player, CommandMarker::Target, 0, sim_world);
    host.acknowledge_group(player, group, sim_world);
}

/// `EEMRepairUnit::Execute`: with a selection and a target, one active group of the whole selection (slot 0, sorted
/// first) goes to the player's pending groups and spreads around the target's tile; queued, each of its units adds
/// the target as a build target (and marks the build shift-queued); else each orders the repair (`OrderRepair`, the
/// idle action, the class's `ActionChanged`), and once all have, each is added back to the group (`AddMember(unit,
/// true)`). Then one unit, drawn, acknowledges.
pub fn repair(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    target: SavedUnitId,
    queued: bool,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    let target_id = target.raw();
    let Some(target) = world_unit(host, target, sim_world) else { return };
    if ids.is_empty() {
        return;
    }
    let group =
        host.form_group(player, selection, Formation::Pending, sim_world).expect("whole selection keeps empty groups");
    host.group_spread_around_tile(group, [target.tile_x, target.tile_y], sim_world);
    host.group_ids(group, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let units = ids.clone();
    if queued {
        for &unit in &units {
            host.unit_add_build_target(unit, target_id, sim_world);
        }
    } else {
        for &unit in &units {
            host.unit_order_repair(unit, target_id, sim_world);
        }
        for &unit in &units {
            host.group_add_member(group, unit, sim_world);
        }
    }
    host.acknowledge_group(player, group, sim_world);
}

/// `EEActiveGroup::KeepNonCitizens`' test over the store: a commandable, living unit that is not a citizen (land or
/// naval). A unit in no list has no record and is not kept.
pub fn keeps_non_citizen(unit: Option<&EeUnitRecord>) -> bool {
    unit.is_some_and(|u| {
        u.commandable
            && u.hit_points > 0
            && !matches!(
                u.category,
                Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
            )
    })
}

/// A new patrol may create a separate point per occupied movement
/// slot. A route extension needs just one even for a path-point leader.
#[cfg(not(test))]
pub(crate) fn patrol_slots(world: &crate::World, selection: &[i32]) -> u32 {
    let mut slots = 0u32;
    for &id in selection {
        if let Some(unit) = world.unit_record(id as u32) {
            for slot in 1..6 {
                if in_formation_slot(&unit, slot) {
                    slots |= 1 << slot;
                }
            }
        }
    }
    slots.count_ones().max(1)
}

/// `EEMAddPatrolPoint::Execute`: with a first selected unit that is a path point, the point goes into its route after
/// it (`InsertPatrolPointAt`); a first unit patrolling adds the point to its goal's route; else for each formation slot
/// 1..5 a new active group filled from the selection goes to the player's pending groups, keeps its mobile units and
/// its non-citizens and gets a new patrol (`new EEUGPatrol(true)`, the point added to its route, the route registered
/// with the player) with the action Move To Next Patrol Point, plans, and one unit, drawn, acknowledges; an empty
/// group is released. With nothing selected, a lone patrol group with the point is registered with the player.
pub fn add_patrol_point(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    x: f32,
    y: f32,
    sim_world: &mut crate::World,
) {
    use super::host::PatrolTarget;
    match host.patrol_target(OrderMember::Slot(selection, 0), player, sim_world) {
        None => return host.patrol_new_lone(player, x, y, sim_world),
        Some(PatrolTarget::Insert(at)) => return host.patrol_insert_point_at(at, x, y, player, sim_world),
        Some(PatrolTarget::Goal(route)) if route.is_some() => {
            return host.patrol_add_point(route, x, y, player, sim_world)
        }
        Some(PatrolTarget::Goal(_)) => {}
    }
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: false }, sim_world)
        else {
            continue;
        };
        host.group_keep_mobile(group, sim_world);
        host.group_keep_non_citizens(group, sim_world);
        let goal = host.goal_new(&EeGoalSpec::Patrol { b1c: true }, sim_world);
        if let Some(goal) = &goal {
            host.goal_patrol_add_point(goal, x, y, player, sim_world);
        }
        host.group_order(
            group,
            GroupGoal::Prepared(goal),
            false,
            EEUnitActionID::kActionMoveToNextPatrolPoint,
            GroupStart::Replace,
            sim_world,
        );
        host.acknowledge_group(player, group, sim_world);
    }
}

/// `EEMAttackUnit::Execute`: with a selection and a living target (`gWorld.GetUnit`, hit points above 0), for each
/// formation slot 1..5 a new active group filled from the selection (sorted, sort 1) takes the queued flag; one that
/// took units goes to the player's pending groups and spreads around the target (`SpreadAroundUnit(target, its
/// tile)`); when units are left one is drawn, the group gets an Attack Unit goal (`new EEUGAttackUnit(the selection's
/// first unit as it is then, target, 1, convert)`, queued as the message says) with the action Attack Enemy Unit,
/// plans, shows the attack marker on the target (0xb9) and the drawn unit acknowledges; an empty group is released.
pub fn attack_unit(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    target: SavedUnitId,
    queued: bool,
    convert: bool,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let target_id = target.raw();
    let Some(target) = world_unit(host, target, sim_world) else { return };
    if target.hit_points <= 0 {
        return;
    }
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Attack { slot, queued }, sim_world) else {
            continue;
        };
        host.group_spread_around_unit(group, target_id, [target.tile_x, target.tile_y], sim_world);
        let Some(unit) = host.read_group(group, &mut ids, super::host::GroupRead::Pick, sim_world) else { continue };
        host.group_order(
            group,
            GroupGoal::Attack { selection, target: target_id, convert },
            queued,
            EEUnitActionID::kActionAttackEnemyUnit,
            GroupStart::Replace,
            sim_world,
        );
        host.send_group_command(group, target_id, player, CommandMarker::Attack, 0, sim_world);
        host.acknowledge_unit(player, unit, sim_world);
    }
}

/// `EEMHealUnit::Execute`: with a target (`gWorld.GetUnit`), for each formation slot 1..5 a new active group filled
/// from the selection (sort 1) that took units goes to the player's pending groups and gets a Heal Unit goal (`new
/// EEUGHealUnit(the target's complex unit, true)`) with the action Heal Unit, plans, and one unit, drawn, acknowledges;
/// an empty group is released. A target with no complex unit is refused before any group (the original built the
/// goal over NULL and its Plan dereferenced it: a crash; the UI sends only complex targets).
pub fn heal_unit(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    target: SavedUnitId,
    sim_world: &mut crate::World,
) {
    if world_unit(host, target, sim_world).is_none() {
        return;
    }
    let complex = host.unit_complex_id(target.raw(), sim_world);
    if complex == EE_UNIT_ID_NONE {
        return;
    }
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: true }, sim_world)
        else {
            continue;
        };
        let spec = EeGoalSpec::Heal { target: complex, b1c: true };
        host.group_order(
            group,
            GroupGoal::Create(spec),
            false,
            EEUnitActionID::kActionHealUnit,
            GroupStart::Replace,
            sim_world,
        );
        host.acknowledge_group(player, group, sim_world);
    }
}

/// EEMPathTo's options
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PathToOptions {
    pub facing: f32,
    pub forced: bool,
    pub rotating: bool,
    pub queued: bool,
    pub group_movement: bool,
}

/// `EEMPathTo::Execute`: with a selection, the point is adjusted by the host from the first selected unit (the map's
/// closest tile, a building it cannot pass; the message keeps the adjusted point: returned) and takes the final tile's
/// height; for each formation slot 1..5 a new active group filled from the selection goes to the player's pending
/// groups, keeps its mobile units and gets a Location goal (`new EEUGLocation(&point, true, forced, rotating, facing,
/// false, 0)` with its group movement flag; made before the paths are reset and the goal cleared), queued as the
/// message says, with the action Prepare To Move; it plans, one unit, drawn, acknowledges, and the move marker (0xb8)
/// shows; an empty group is released. Returns the point (None: no selection, the message unchanged).
pub fn path_to(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    x: f32,
    y: f32,
    o: PathToOptions,
    sim_world: &mut crate::World,
) -> Option<(f32, f32)> {
    let (x, y, z) = host.path_to_point(OrderMember::Slot(selection, 0), x, y, sim_world)?;
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: false }, sim_world)
        else {
            continue;
        };
        host.group_keep_mobile(group, sim_world);
        let spec = EeGoalSpec::Location {
            point: [x, y, z],
            forced: o.forced,
            rotating: o.rotating,
            facing: o.facing,
            group_movement: o.group_movement,
        };
        let goal = host.goal_new(&spec, sim_world);
        host.group_order(
            group,
            GroupGoal::Prepared(goal),
            o.queued,
            EEUnitActionID::kActionPrepareToMove,
            GroupStart::ResetPaths,
            sim_world,
        );
        host.acknowledge_group(player, group, sim_world);
        host.send_group_command(group, EE_UNIT_ID_NONE, player, CommandMarker::Move, 0, sim_world);
    }
    Some((x, y))
}

/// `EEMDropoffResource::Execute`: with a selection and a drop-off that is a complex unit
/// (`EEUnitCast<EEComplexUnit>(gWorld.GetUnit(id))`), one active group of the whole selection (slot 0, unsorted) goes
/// to the player's pending groups and spreads around the drop-off's tile; when it kept units it gets a Gather goal
/// with no resource and the drop-off (`new EEUGGather(NULL, dropoff, true)`) with the action Dropoff Resource, plans,
/// and one unit, drawn after the plan, acknowledges.
pub fn dropoff_resource(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    dropoff: SavedUnitId,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    let dropoff_id = dropoff.raw();
    let dropoff = world_unit(host, dropoff, sim_world).filter(|u| u.object_kind == EE_OBJECT_COMPLEX_UNIT);
    let Some(dropoff) = dropoff else { return };
    if ids.is_empty() {
        return;
    }
    let group =
        host.form_group(player, selection, Formation::Pending, sim_world).expect("whole selection keeps empty groups");
    host.group_spread_around_tile(group, [dropoff.tile_x, dropoff.tile_y], sim_world);
    host.group_ids(group, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let spec = EeGoalSpec::Gather { resource: EE_UNIT_ID_NONE, dropoff: dropoff_id, b1c: true };
    host.group_order(
        group,
        GroupGoal::Create(spec),
        false,
        EEUnitActionID::kActionDropoffResource,
        GroupStart::Replace,
        sim_world,
    );
    host.acknowledge_group(player, group, sim_world);
}

/// `EEActiveGroup::KeepCitizens`' test over the store: a commandable, living land or naval citizen. A unit in no list
/// has no record and is not kept.
pub fn keeps_citizen(unit: Option<&EeUnitRecord>) -> bool {
    unit.is_some_and(|u| {
        u.commandable
            && u.hit_points > 0
            && matches!(
                u.category,
                Some(EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
            )
    })
}

/// `EEMBuildWall::Execute` (the sender is the message's player, `gWorld.players[player_id]`): with a selection, one
/// active group of the whole selection (slot 0, unsorted) goes to the player's pending groups and keeps its citizens;
/// when some are left the wall of the technology's class is planned from start to end as foundations
/// (`EEPlanWall(.., true, false, pieces)`) and one unit, drawn, acknowledges; then, when the plan made pieces, the
/// group builds them (`EEBuildWall`).
pub fn build_wall(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    technology: TechnologyId,
    start: (f32, f32),
    end: (f32, f32),
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let group =
        host.form_group(player, selection, Formation::Pending, sim_world).expect("whole selection keeps empty groups");
    host.group_keep_citizens(group, sim_world);
    host.group_ids(group, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    let pieces = host.wall_plan(player, technology, start, end, sim_world);
    host.acknowledge_group(player, group, sim_world);
    if !pieces.is_empty() {
        host.wall_build(group, &pieces, sim_world);
    }
}

/// `EEMUnloadTransport::Execute`: with a selection, for each formation slot 1..5 a new active group filled from it
/// (sort 1); one that took units goes to the player's pending groups and spreads for the unload at the tile (x, y);
/// with units left, an unload goal is made for its first unit (`new EEUGUnloadTransport(first's complex unit, x, y,
/// false)`) and its units are walked in order until one carries cargo. That transport, when the goal can unload at
/// the destination with it (`SetTransport`, `CanUnloadAtDestination`), gets the group the goal with the action Unload
/// Transport, a plan and its acknowledgement. Else the goal is deleted, a last unit (the transport, or the walk's last
/// unit) still carrying cargo raises the "cannot unload there" event, and the group moves to the tile (`new
/// EEUGLocation(x, y, 0, false, true, false, 0, false, 0)`, Prepare To Move), plans, shows the move marker (0xb8) and
/// that unit acknowledges. An empty group is released.
pub fn unload_transport(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    x: i64,
    y: i64,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    if ids.is_empty() {
        return;
    }
    for slot in 1..6 {
        let Some(group) = host.form_group(player, selection, Formation::Slot { slot, by_speed: true }, sim_world)
        else {
            continue;
        };
        host.group_spread_for_unload(group, [x, y], sim_world);
        let goal = host.unload_goal(group, [x as f32, y as f32], &mut ids, sim_world);
        if ids.is_empty() {
            continue;
        }
        let selected = host.choose_transport(&ids, goal.as_ref(), sim_world);
        // Failed searches acknowledge the last unit tested, including
        // when the unload goal constructor returned no goal.
        let unit = selected.unwrap_or_else(|| *ids.last().unwrap());
        if let Some(goal) = goal {
            if selected.is_some() && host.goal_can_unload(&goal, sim_world) {
                host.group_order(
                    group,
                    GroupGoal::Prepared(Some(goal)),
                    false,
                    EEUnitActionID::kActionUnloadTransport,
                    GroupStart::Replace,
                    sim_world,
                );
                host.acknowledge_unit(player, unit, sim_world);
                continue;
            }
            host.goal_release(goal, sim_world);
        }
        if host.unit_can_unload(unit, sim_world) {
            host.order_warning(player, [x, y], crate::units::host::OrderWarning::Unload, sim_world);
        }
        let spec = EeGoalSpec::Move { point: [x as f32, y as f32], b1c: false };
        host.group_order(
            group,
            GroupGoal::Create(spec),
            false,
            EEUnitActionID::kActionPrepareToMove,
            GroupStart::Replace,
            sim_world,
        );
        host.send_group_command(group, EE_UNIT_ID_NONE, player, CommandMarker::Move, 0, sim_world);
        host.acknowledge_unit(player, unit, sim_world);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::UnitHandle;
    use crate::units::host::tests::{Call, MockHost};
    use std::collections::BTreeMap;

    fn unit(id: u32, domains: Domains) -> EeUnitRecord {
        EeUnitRecord {
            id,
            valid: true,
            hit_points: 10,
            domains,
            category: Some(EEUnitCategory::kUnitCategoryResource),
            unit_type: Some(ClassId::new(3)),
            ..Default::default()
        }
    }

    #[test]
    fn rally_resolves_the_complex_building_and_sharing_class_from_the_same_world() {
        let mut w = crate::World::new();
        let cid = crate::ids::ClassId::new(2);
        let mut dock = crate::world::UnitClass::new();
        dock.fields.unit_type = ClassId::new(0x24);
        w.unit_classes_mut().insert(cid, dock);
        let mut building = Box::new(crate::world::Unit::new(true));
        building.rts.unit_id = 9;
        building.rts.object_kind.value = EE_OBJECT_COMPLEX_UNIT;
        let (complex, handle) = w.units_mut().insert(building, false);
        let mut part = Box::new(crate::world::Unit::new(true));
        part.unit.complex_unit = Some(complex);
        part.rts.object_kind.value = EE_OBJECT_COMPLEX_UNIT;
        part.unit.unit_class = Some(cid);
        part.rts.unit_id = 7;
        let (key, member) = w.units_mut().insert(part, false);
        w.units_mut().register_saved_id(crate::ids::SavedUnitId::new(7), key);
        assert_eq!(w.rally_member(7, Some(ClassId::new(0x41))), Some(false));
        w.unit_classes_mut().get_mut(cid).unwrap().fields.category = EEUnitCategory::kUnitCategoryLand;
        crate::units::us_fill::insert(&mut w, member, Some((0, None)));
        assert!(w.rally_source(SavedUnitId::new(7), None).is_none());
        crate::units::us_fill::insert(&mut w, handle, Some((0, None)));
        assert_eq!(w.rally_source(SavedUnitId::new(7), None).unwrap().building.id, 9);
        assert!(w.rally_source(SavedUnitId::new(7), Some(SavedUnitId::new(8))).is_none());
        assert_eq!(w.rally_source(SavedUnitId::new(7), Some(SavedUnitId::new(7))).unwrap().target.unwrap().0.id, 7);
        assert_eq!(w.rally_member(7, Some(ClassId::new(0x24))), Some(false));
        assert_eq!(w.rally_member(7, Some(ClassId::new(0x41))), Some(false));
        assert_eq!(w.rally_member(7, Some(ClassId::new(0x42))), None);
        crate::units::us_fill::insert(&mut w, member, Some((2, None)));
        assert!(w.rally_source(SavedUnitId::new(7), None).is_none());
    }

    #[test]
    fn command_types_use_the_list_then_saved_units_while_dry_checks_use_live_ids() {
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(2);
        let mut fields = crate::world::UnitClass::new();
        fields.fields.unit_type = ClassId::new(42);
        fields.fields.can_attack_ground = true;
        world.unit_classes_mut().insert(class, fields);
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.unit.unit_class = Some(class);
        unit.rts.unit_id = 7;
        unit.rts.object_kind.value = EE_OBJECT_COMPLEX_UNIT;
        let (key, handle) = world.units_mut().insert(unit, false);
        world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(7), key);
        assert_eq!(world.command_unit(7, None).unit_type, Some(ClassId::new(42)));
        assert_eq!(world.command_unit(EE_UNIT_ID_NONE, None).unit_type, None);
        assert!(world.command_unit(7, None).record.is_none());
        crate::units::us_fill::insert(&mut world, handle, Some((0, None)));
        assert_eq!(world.command_unit(7, None).record.unwrap().unit_type, Some(ClassId::new(42)));
        let mut members = vec![7, 8, 7];
        assert_eq!(MemberFilter::GroundAttackers.check(&world, &mut members), 2);
        assert_eq!(members, [7, 7]);
        world.unit_ids.register(7, handle);
        assert_eq!(MemberFilter::GroundAttackers.check(&world, &mut members), 0);
        // A unit that is gone is in neither lookup.
        world.units_mut().remove(key);
        assert_eq!(MemberFilter::GroundAttackers.check(&world, &mut members), 0);
        assert!(members.is_empty());
    }

    #[test]
    fn command_target_requires_the_id_bucket_and_checks_the_targets_stance() {
        use crate::units::players::PlayerRecord;
        let mut world = crate::World::new();
        let id = 0x0200_0001;
        let mut target = PlayerRecord { id: 2, ..Default::default() };
        target.enemies[1] = 1;
        world.unit_players.set(PlayerHandle::fixture(22), target);
        world.unit_players.set(PlayerHandle::fixture(11), PlayerRecord { id: 1, ..Default::default() });
        crate::units::store::stage(
            &mut world,
            EeUnitRecord { id, owner: 2, player: Some(PlayerHandle::fixture(22)), ..Default::default() },
        );
        let (_, enemy) = world.command_unit(id, Some(PlayerHandle::fixture(11))).target(id).unwrap();
        assert!(enemy);
        assert!(!world.command_unit(id, Some(PlayerHandle::fixture(22))).hostile);
        assert!(world.command_unit(id, Some(PlayerHandle::fixture(11))).target(0x0100_0001).is_none());
    }

    #[test]
    fn a_missing_object_class_is_distinct_from_the_largest_type() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost::default();
        assert_eq!(unit_type(&mut host, 7, sim_world), None);
        host.object_types.insert(7, ClassId::new(u16::MAX));
        assert_eq!(unit_type(&mut host, 7, sim_world), Some(ClassId::new(u16::MAX)));
        assert_eq!(host.calls, [Call::ObjectType(7), Call::ObjectType(7)]);
    }

    #[test]
    fn the_formation_slots() {
        let land = unit(1, Domains::LAND);
        let air = unit(2, Domains::AIR);
        let sea = unit(3, Domains::SEA);
        let sub = EeUnitRecord { category: Some(EEUnitCategory::kUnitCategorySubmergedNaval), ..unit(4, Domains::SEA) };
        let space = unit(5, Domains::SPACE);
        let building = EeUnitRecord { land_building: true, ..unit(6, Domains::NONE) };
        let amphibious = unit(7, Domains::LAND | Domains::SEA);
        let all = [land, air, sea, sub, space, building, amphibious];
        let slots: Vec<Vec<u32>> =
            (0..7).map(|s| all.iter().filter(|u| in_formation_slot(u, s)).map(|u| u.id).collect()).collect();
        assert_eq!(
            slots,
            vec![vec![1, 2, 3, 4, 5, 6, 7], vec![2], vec![1, 6, 7], vec![3, 7], vec![4], vec![5], vec![]]
        );
        assert!(!in_formation_slot(&land, -1));
    }

    #[test]
    fn fill_takes_valid_living_units_of_the_slot_in_order() {
        let mut view = BTreeMap::new();
        for u in [
            unit(10, Domains::LAND),
            EeUnitRecord { valid: false, ..unit(11, Domains::LAND) },
            EeUnitRecord { hit_points: 0, ..unit(12, Domains::LAND) },
            EeUnitRecord { hit_points: -5, ..unit(13, Domains::LAND) },
            unit(14, Domains::AIR),
            unit(15, Domains::LAND),
        ] {
            view.insert(u.id, u);
        }
        let mut out = Vec::new();
        // 99 is in no list: not taken; 10 twice: taken twice
        fill_members(&mut view, &[15, 99, 10, 11, 12, 13, 14, 10], 2, &mut out);
        assert_eq!(out, vec![0, 2, 7]);
        out.clear();
        fill_members(&mut view, &[15, 14, 10], 1, &mut out);
        assert_eq!(out, vec![1]);
        out.clear();
        fill_members(&mut view, &[], 0, &mut out);
        assert!(out.is_empty());
    }

    /// The host calls of `EEMExplore::Execute` for a selection whose land units fill slot 2 (the C++ body's order)
    #[test]
    fn explore_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost::default();
        let player = Some(PlayerHandle::fixture(0x500));
        let selection = GroupRef::Simulated(0x600);
        // the mock's Fill: slot 2 takes three units, KeepMobileUnits keeps two of them
        host.fills.insert(2, vec![0x0100_0001, 0x0100_0002, 0x0100_0003]);
        host.mobile = vec![0x0100_0001, 0x0100_0003];
        host.draws = vec![1];
        explore(&mut host, player, selection, sim_world);
        let g = |n: usize| r::<GroupRef>(0x1000 + n);
        let mut expected = Vec::new();
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 1, slot));
            if slot != 2 {
                expected.push(Call::Release(group));
                continue;
            }
            expected.extend([
                Call::Pending(player, group),
                Call::KeepMobile(group),
                Call::ClearGoal(group),
                Call::GoalNew(1, 0),
                Call::SetGoal(group, 10, false),
                Call::SetAction(group, EEUnitActionID::kActionFindUnexploredArea),
                Call::Plan(group),
                Call::Random(0, 1),
                Call::Acknowledge(player, group, 1),
            ]);
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0, "the goal went to the group");
    }

    #[test]
    fn explore_draws_nothing_when_no_unit_stays_mobile() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost::default();
        host.fills.insert(1, vec![7]);
        host.fills.insert(3, vec![8, 9]);
        host.mobile = vec![9];
        explore(&mut host, None, GroupRef::Missing, sim_world);
        let draws: Vec<_> = host.calls.iter().filter(|c| matches!(c, Call::Random(..))).collect();
        assert_eq!(draws, vec![&Call::Random(0, 0)]);
        let plans = host.calls.iter().filter(|c| matches!(c, Call::Plan(_))).count();
        assert_eq!(plans, 2);
        let releases = host.calls.iter().filter(|c| matches!(c, Call::Release(_))).count();
        assert_eq!(releases, 3);
    }

    fn complex(id: u32, unit_type: ClassId) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: id >> 24,
            object_kind: EE_OBJECT_COMPLEX_UNIT,
            valid: true,
            hit_points: 10,
            unit_type: Some(unit_type),
            can_attack_ground: true,
            ..Default::default()
        }
    }

    fn r<T: crate::units::host::Numbered>(tag: usize) -> T {
        T::numbered(tag)
    }

    /// `EEMAttackGround::Execute`'s calls: the height clamped at 0, the draw before the goal, the drawn unit
    /// acknowledging, a group whose ground attackers are all gone kept pending without a goal
    #[test]
    fn attack_ground_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost { specs: true, height: -2.5, ..Default::default() };
        let (player, selection) = (r(0x500), r(0x600));
        host.groups.insert(0x600, vec![0x0100_0001, 0x0100_0002, 0x0100_0003]);
        host.fills.insert(2, vec![0x0100_0001, 0x0100_0002, 0x0100_0003]);
        host.fills.insert(3, vec![0x0100_0004]);
        host.ground = vec![0x0100_0001, 0x0100_0003];
        host.draws = vec![1];
        attack_ground(&mut host, player, selection, 10.5, 20.25, sim_world);
        let g = |n: usize| r(0x1000 + n);
        let mut expected = vec![Call::MapHeight(10.5f32.to_bits(), 20.25f32.to_bits())];
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 0, slot));
            match slot {
                2 => expected.extend([
                    Call::Pending(player, group),
                    Call::KeepGround(group),
                    Call::Random(0, 1),
                    Call::ClearGoal(group),
                    Call::GoalNew(2, 1),
                    Call::Spec(
                        2,
                        EE_UNIT_ID_NONE,
                        EE_UNIT_ID_NONE,
                        [10.5f32.to_bits(), 20.25f32.to_bits(), 0.0f32.to_bits()],
                        1,
                        0,
                    ),
                    Call::SetGoal(group, 3, false),
                    Call::SetAction(group, EEUnitActionID::kActionAttackLocation),
                    Call::Plan(group),
                    Call::Send(group, EE_UNIT_ID_NONE, player, CommandMarker::Attack, 0),
                    Call::AcknowledgeUnit(player, 0x0100_0003),
                ]),
                3 => expected.extend([Call::Pending(player, group), Call::KeepGround(group)]),
                _ => expected.push(Call::Release(group)),
            }
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0);
    }

    #[test]
    fn attack_ground_without_a_selection_does_nothing() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost::default();
        host.fills.insert(1, vec![7]);
        attack_ground(&mut host, r(1), r(2), 1.0, 1.0, sim_world);
        assert!(host.calls.is_empty());
        // a positive height stays; NaN is not below 0
        for (height, z) in [(3.0f32, 3.0f32), (f32::NAN, f32::NAN)] {
            let mut host = MockHost { specs: true, height, ..Default::default() };
            host.groups.insert(2, vec![7]);
            host.fills.insert(1, vec![7]);
            host.ground = vec![7];
            attack_ground(&mut host, r(1), r(2), 1.0, 1.0, sim_world);
            let spec = host.calls.iter().find_map(|c| match c {
                Call::Spec(_, _, _, bits, ..) => Some(bits[2]),
                _ => None,
            });
            assert_eq!(spec, Some(z.to_bits()));
        }
    }

    #[test]
    fn the_ground_attackers_test() {
        assert!(keeps_ground_attacker(Some(&complex(1, ClassId::new(3)))));
        assert!(!keeps_ground_attacker(Some(&EeUnitRecord {
            can_attack_ground: false,
            ..complex(1, ClassId::new(3))
        })));
        assert!(!keeps_ground_attacker(None));
    }

    /// `EEMPatrol::Execute`'s calls for a target of another player: the route read once, the goal made before the
    /// clear, the marker, the draw after the plan
    #[test]
    fn patrol_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost { specs: true, ..Default::default() };
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0200_0009;
        host.units.insert(target, complex(target, ClassId::new(5)));
        host.units.insert(0x0100_0001, complex(0x0100_0001, ClassId::new(3)));
        host.routes.insert(target, 0x7700);
        host.groups.insert(0x600, vec![0x0100_0001, 0x0100_0002]);
        host.fills.insert(4, vec![0x0100_0001, 0x0100_0002]);
        host.mobile = vec![0x0100_0001, 0x0100_0002];
        host.draws = vec![1];
        patrol(&mut host, player, selection, Some(SavedUnitId::new(target)), sim_world);
        let g = |n: usize| r(0x1000 + n);
        let mut expected = vec![Call::Route(target)];
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 0, slot));
            if slot != 4 {
                expected.push(Call::Release(group));
                continue;
            }
            expected.extend([
                Call::Pending(player, group),
                Call::KeepMobile(group),
                Call::GoalNew(7, 1),
                Call::Spec(7, target, EE_UNIT_ID_NONE, [0; 3], 1, 0x7700),
                Call::ClearGoal(group),
                Call::SetGoal(group, 9, false),
                Call::SetAction(group, EEUnitActionID::kActionMoveToNextPatrolPoint),
                Call::Plan(group),
                Call::Send(group, EE_UNIT_ID_NONE, player, CommandMarker::Target, 0),
                Call::Random(0, 1),
                Call::Acknowledge(player, group, 1),
            ]);
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0);
    }

    #[test]
    fn patrol_targets() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let first = 0x0100_0001;
        let base = || {
            let mut host = MockHost::default();
            host.units.insert(first, complex(first, ClassId::new(3)));
            host.groups.insert(0x600, vec![first]);
            host
        };
        // no such unit, a unit of another list than its id names, a simple unit: no target, nothing done
        for (id, rec) in [
            (0x0200_0001u32, None),
            (0x0200_0002, Some(EeUnitRecord { owner: 3, ..complex(0x0200_0002, ClassId::new(5)) })),
            (
                0x0200_0003,
                Some(EeUnitRecord {
                    object_kind: crate::units::kinds::EE_OBJECT_UNIT,
                    ..complex(0x0200_0003, ClassId::new(5))
                }),
            ),
        ] {
            let mut host = base();
            if let Some(rec) = rec {
                host.units.insert(id, rec);
            }
            patrol(&mut host, player, selection, Some(SavedUnitId::new(id)), sim_world);
            assert!(host.calls.is_empty(), "{id:x}");
        }
        // -1: the nearest town's point; a town without a route keeps the target (none); a route without points
        // clears it
        for (point, calls) in [
            (None, vec![Call::TownPoint(first)]),
            (Some(EE_UNIT_ID_NONE), vec![Call::TownPoint(first)]),
            (Some(0x0100_0005), vec![Call::TownPoint(first), Call::Route(0x0100_0005)]),
        ] {
            let mut host = base();
            host.town_point = point;
            patrol(&mut host, player, selection, None, sim_world);
            let head: Vec<_> = host.calls.iter().take(calls.len()).collect();
            assert_eq!(head, calls.iter().collect::<Vec<_>>());
            if point.is_none_or(|p| p == EE_UNIT_ID_NONE) {
                assert_eq!(host.calls.len(), 1);
            }
        }
        // -1 without a selection: no town asked
        let mut host = MockHost { town_point: Some(0x0100_0005), ..Default::default() };
        patrol(&mut host, player, selection, None, sim_world);
        assert!(host.calls.is_empty());
        // a selected path point takes the target's tile; a path point out of the store is read on the object
        let mut host = base();
        host.units.insert(first, complex(first, known::unit::PATHPOINT));
        host.units.insert(0x0100_0002, complex(0x0100_0002, ClassId::new(3)));
        patrol(&mut host, player, selection, Some(SavedUnitId::new(0x0100_0002)), sim_world);
        assert_eq!(host.calls, vec![Call::AddUnitTile(first, 0x0100_0002, player)]);
        let mut host = base();
        host.units.remove(&first);
        host.object_types.insert(first, known::unit::PATHPOINT);
        host.units.insert(0x0100_0002, complex(0x0100_0002, ClassId::new(3)));
        patrol(&mut host, player, selection, Some(SavedUnitId::new(0x0100_0002)), sim_world);
        assert_eq!(host.calls, vec![Call::ObjectType(first), Call::AddUnitTile(first, 0x0100_0002, player)]);
    }

    fn resource(id: u32, amount: i64) -> EeUnitRecord {
        EeUnitRecord { resource_amount: amount, tile_x: 40, tile_y: 41, ..complex(id, ClassId::new(7)) }
    }

    /// `EEMGatherResource::Execute`'s calls: one group of the whole selection, the queued flag before the spread, the
    /// goal queued as the message says, the marker on the resource, the draw after the plan
    #[test]
    fn gather_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0000_0042;
        for queued in [false, true] {
            let mut host = MockHost { specs: true, ..Default::default() };
            host.units.insert(target, resource(target, 300));
            host.groups.insert(0x600, vec![0x0100_0001, 0x0100_0002]);
            host.fills.insert(0, vec![0x0100_0001, 0x0100_0002]);
            host.draws = vec![1];
            gather(&mut host, player, selection, SavedUnitId::new(target), queued, sim_world);
            let group = r(0x1001);
            assert_eq!(
                host.calls,
                vec![
                    Call::NewGroup(player, group),
                    Call::Fill(group, selection, 0, 0),
                    Call::Pending(player, group),
                    Call::Queued(group, queued),
                    Call::SpreadResource(group, target),
                    Call::ClearGoal(group),
                    Call::GoalNew(4, 1),
                    Call::Spec(4, target, EE_UNIT_ID_NONE, [0; 3], 1, 0),
                    Call::SetGoal(group, 6, queued),
                    Call::SetAction(group, EEUnitActionID::kActionGatherResource),
                    Call::Plan(group),
                    Call::Send(group, target, player, CommandMarker::Target, 0),
                    Call::Random(0, 1),
                    Call::Acknowledge(player, group, 1),
                ]
            );
            assert_eq!(host.live, 0);
        }
    }

    #[test]
    fn gather_needs_a_selection_and_a_resource_left() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        for (amount, selected, owner) in [(0, true, 0), (-1, true, 0), (5, false, 0), (5, true, 3)] {
            let mut host = MockHost::default();
            host.units.insert(0x42, EeUnitRecord { owner, ..resource(0x42, amount) });
            if selected {
                host.groups.insert(0x600, vec![0x0100_0001]);
            }
            host.fills.insert(0, vec![0x0100_0001]);
            gather(&mut host, player, selection, SavedUnitId::new(0x42), false, sim_world);
            assert!(host.calls.is_empty(), "{amount} {selected} {owner}");
        }
        // the spread left no unit: pending, no goal
        let mut host = MockHost { mobile: vec![0x0100_0009], ..Default::default() };
        host.units.insert(0x42, resource(0x42, 5));
        host.groups.insert(0x600, vec![0x0100_0001]);
        host.fills.insert(0, vec![0x0100_0001]);
        gather(&mut host, player, selection, SavedUnitId::new(0x42), false, sim_world);
        assert!(matches!(host.calls.last(), Some(Call::SpreadResource(..))));
    }

    /// `EEMRepairUnit::Execute`'s calls: the spread around the target's tile; queued: build targets only; else every
    /// unit orders the repair, then every one is added back; the draw last
    #[test]
    fn repair_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0100_0007;
        let units = [0x0100_0001, 0x0100_0002];
        for queued in [false, true] {
            let mut host = MockHost::default();
            host.units.insert(target, resource(target, 0));
            host.groups.insert(0x600, units.to_vec());
            host.fills.insert(0, units.to_vec());
            repair(&mut host, player, selection, SavedUnitId::new(target), queued, sim_world);
            let group = r(0x1001);
            let mut expected = vec![
                Call::NewGroup(player, group),
                Call::Fill(group, selection, 0, 0),
                Call::Pending(player, group),
                Call::SpreadTile(group, 40, 41),
            ];
            if queued {
                expected.extend(units.iter().map(|&u| Call::AddBuildTarget(u, target)));
            } else {
                expected.extend(units.iter().map(|&u| Call::OrderRepair(u, target)));
                expected.extend(units.iter().map(|&u| Call::AddMember(group, u)));
            }
            expected.extend([Call::Random(0, 1), Call::Acknowledge(player, group, 0)]);
            assert_eq!(host.calls, expected);
        }
        // no target, no selection: nothing
        let mut host = MockHost::default();
        host.groups.insert(0x600, units.to_vec());
        repair(&mut host, player, selection, SavedUnitId::new(0x0100_0099), false, sim_world);
        assert!(host.calls.is_empty());
        let mut host = MockHost::default();
        host.units.insert(target, resource(target, 0));
        repair(&mut host, player, selection, SavedUnitId::new(target), false, sim_world);
        assert!(host.calls.is_empty());
    }
    /// `EEMAddPatrolPoint::Execute`'s calls: the keeps, the new patrol's point before the clear, the draw last
    #[test]
    fn add_patrol_point_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let mut host = MockHost { specs: true, ..Default::default() };
        let (player, selection) = (r(0x500), r(0x600));
        let first = 0x0100_0001;
        host.units.insert(first, complex(first, ClassId::new(3)));
        host.groups.insert(0x600, vec![first, 0x0100_0002, 0x0100_0003]);
        host.fills.insert(2, vec![first, 0x0100_0002, 0x0100_0003]);
        host.fills.insert(3, vec![0x0100_0004]);
        host.mobile = vec![first, 0x0100_0002, 0x0100_0003];
        host.non_citizens = vec![0x0100_0002, 0x0100_0003];
        host.draws = vec![1];
        add_patrol_point(&mut host, player, selection, 12.5, 30.0, sim_world);
        let (x, y) = (12.5f32.to_bits(), 30.0f32.to_bits());
        let g = |n: usize| r(0x1000 + n);
        let mut expected = vec![Call::GoalRoute(first)];
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 0, slot));
            match slot {
                2 | 3 => {
                    expected.extend([
                        Call::Pending(player, group),
                        Call::KeepMobile(group),
                        Call::KeepNonCitizens(group),
                        Call::GoalNew(6, 1),
                        Call::Spec(6, EE_UNIT_ID_NONE, EE_UNIT_ID_NONE, [0; 3], 1, 0),
                        Call::GoalAddPoint(9, x, y, player),
                        Call::ClearGoal(group),
                        Call::SetGoal(group, 9, false),
                        Call::SetAction(group, EEUnitActionID::kActionMoveToNextPatrolPoint),
                        Call::Plan(group),
                    ]);
                    if slot == 2 {
                        expected.extend([Call::Random(0, 1), Call::Acknowledge(player, group, 1)]);
                    }
                }
                _ => expected.push(Call::Release(group)),
            }
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0);
    }

    #[test]
    fn add_patrol_point_routes() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let first = 0x0100_0001;
        let (x, y) = (4.0f32.to_bits(), 5.0f32.to_bits());
        // nothing selected: a lone patrol
        let mut host = MockHost::default();
        add_patrol_point(&mut host, player, selection, 4.0, 5.0, sim_world);
        assert_eq!(host.calls, vec![Call::LonePatrol(player, x, y)]);
        // a path point first: the point into its route (out of the store: its type read on the object)
        for in_store in [true, false] {
            let mut host = MockHost::default();
            host.groups.insert(0x600, vec![first]);
            if in_store {
                host.units.insert(first, complex(first, known::unit::PATHPOINT));
            } else {
                host.object_types.insert(first, known::unit::PATHPOINT);
            }
            add_patrol_point(&mut host, player, selection, 4.0, 5.0, sim_world);
            let tail = host.calls.last().unwrap();
            assert_eq!(tail, &Call::InsertPoint(first, x, y, player));
        }
        // a patrolling first unit: the point added to its goal's route
        let mut host = MockHost::default();
        host.groups.insert(0x600, vec![first]);
        host.units.insert(first, complex(first, ClassId::new(3)));
        host.goal_routes.insert(first, 0x7700);
        add_patrol_point(&mut host, player, selection, 4.0, 5.0, sim_world);
        assert_eq!(host.calls, vec![Call::GoalRoute(first), Call::AddPoint(r(0x7700), x, y, player)]);
    }

    #[test]
    fn the_non_citizens_test() {
        let soldier = EeUnitRecord {
            commandable: true,
            category: Some(EEUnitCategory::kUnitCategoryResource),
            ..complex(1, ClassId::new(3))
        };
        assert!(keeps_non_citizen(Some(&soldier)));
        assert!(!keeps_non_citizen(Some(&EeUnitRecord { commandable: false, ..soldier })));
        assert!(!keeps_non_citizen(Some(&EeUnitRecord { hit_points: 0, ..soldier })));
        assert!(!keeps_non_citizen(Some(&EeUnitRecord {
            category: Some(EEUnitCategory::kUnitCategoryLandCitizen),
            ..soldier
        })));
        assert!(!keeps_non_citizen(Some(&EeUnitRecord {
            category: Some(EEUnitCategory::kUnitCategoryNavalCitizen),
            ..soldier
        })));
        assert!(!keeps_non_citizen(None));
    }
    /// `EEMAttackUnit::Execute`'s calls: the queued flag on every new group, the spread, the draw before the goal,
    /// the goal's attacker the selection's first unit as it is then, the marker on the target, the drawn unit
    #[test]
    fn attack_unit_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0200_0009;
        for (queued, convert) in [(false, false), (true, true)] {
            let mut host = MockHost { specs: true, ..Default::default() };
            host.units.insert(target, EeUnitRecord { tile_x: 7, tile_y: 8, ..complex(target, ClassId::new(5)) });
            host.groups.insert(0x600, vec![0x0100_0003, 0x0100_0001]);
            host.fills.insert(2, vec![0x0100_0001, 0x0100_0003]);
            host.fills.insert(4, vec![0x0100_0005]);
            host.mobile = vec![0x0100_0001, 0x0100_0003];
            host.draws = vec![1];
            attack_unit(&mut host, player, selection, SavedUnitId::new(target), queued, convert, sim_world);
            let g = |n: usize| r(0x1000 + n);
            let mut expected = Vec::new();
            for slot in 1..6 {
                let group = g(slot as usize);
                expected.push(Call::NewGroup(player, group));
                expected.push(Call::Fill(group, selection, 1, slot));
                expected.push(Call::Queued(group, queued));
                match slot {
                    2 => expected.extend([
                        Call::Pending(player, group),
                        Call::SpreadUnit(group, target, 7, 8),
                        Call::Random(0, 1),
                        Call::ClearGoal(group),
                        Call::GoalNew(3, 1),
                        Call::Spec(3, 0x0100_0003, target, [0; 3], 1, 0),
                        Call::SetGoal(group, 2, queued),
                        Call::SetAction(group, EEUnitActionID::kActionAttackEnemyUnit),
                        Call::Plan(group),
                        Call::Send(group, target, player, CommandMarker::Attack, 0),
                        Call::AcknowledgeUnit(player, 0x0100_0003),
                    ]),
                    4 => expected.extend([Call::Pending(player, group), Call::SpreadUnit(group, target, 7, 8)]),
                    _ => expected.push(Call::Release(group)),
                }
            }
            assert_eq!(host.calls, expected);
            assert_eq!(host.live, 0);
        }
    }

    #[test]
    fn attack_unit_needs_a_selection_and_a_living_target() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0200_0009;
        for (hit_points, selected, owner) in [(0, true, 2), (-3, true, 2), (5, false, 2), (5, true, 3)] {
            let mut host = MockHost::default();
            host.units.insert(target, EeUnitRecord { hit_points, owner, ..complex(target, ClassId::new(5)) });
            if selected {
                host.groups.insert(0x600, vec![0x0100_0001]);
            }
            host.fills.insert(1, vec![0x0100_0001]);
            attack_unit(&mut host, player, selection, SavedUnitId::new(target), false, false, sim_world);
            assert!(host.calls.is_empty(), "{hit_points} {selected} {owner}");
        }
    }

    /// `EEMHealUnit::Execute`'s calls: the target's complex unit read once, a goal per group that took units, the
    /// draw after the plan; a target without a complex unit is refused
    #[test]
    fn heal_unit_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let target = 0x0100_0007;
        let mut host = MockHost { specs: true, ..Default::default() };
        host.units.insert(target, complex(target, ClassId::new(5)));
        host.complex_of.insert(target, 0x0100_0008);
        host.fills.insert(5, vec![0x0100_0001, 0x0100_0002]);
        host.draws = vec![1];
        heal_unit(&mut host, player, selection, SavedUnitId::new(target), sim_world);
        let g = |n: usize| r(0x1000 + n);
        let mut expected = vec![Call::ComplexOf(target)];
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 1, slot));
            if slot != 5 {
                expected.push(Call::Release(group));
                continue;
            }
            expected.extend([
                Call::Pending(player, group),
                Call::ClearGoal(group),
                Call::GoalNew(5, 1),
                Call::Spec(5, 0x0100_0008, EE_UNIT_ID_NONE, [0; 3], 1, 0),
                Call::SetGoal(group, 15, false),
                Call::SetAction(group, EEUnitActionID::kActionHealUnit),
                Call::Plan(group),
                Call::Random(0, 1),
                Call::Acknowledge(player, group, 1),
            ]);
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0);
        // no such unit, a unit of another list than its id names: nothing; no complex unit: refused after the read
        for owner in [None, Some(3)] {
            let mut host = MockHost::default();
            if let Some(owner) = owner {
                host.units.insert(target, EeUnitRecord { owner, ..complex(target, ClassId::new(5)) });
            }
            heal_unit(&mut host, player, selection, SavedUnitId::new(target), sim_world);
            assert!(host.calls.is_empty());
        }
        let mut host = MockHost::default();
        host.units.insert(target, complex(target, ClassId::new(5)));
        host.complex_of.insert(target, EE_UNIT_ID_NONE);
        heal_unit(&mut host, player, selection, SavedUnitId::new(target), sim_world);
        assert_eq!(host.calls, vec![Call::ComplexOf(target)]);
    }
    /// `EEMPathTo::Execute`'s calls: the point adjusted once, the goal before the paths' reset and the clear, the
    /// draw after the plan, the marker after the acknowledgement (also for a group the keep emptied)
    #[test]
    fn path_to_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let first = 0x0100_0001;
        let o = PathToOptions { facing: 0.75, forced: true, rotating: false, queued: true, group_movement: true };
        let mut host = MockHost { specs: true, path_point: Some((20.5, 21.5, 3.25)), ..Default::default() };
        host.groups.insert(0x600, vec![first, 0x0100_0002]);
        host.fills.insert(2, vec![first, 0x0100_0002]);
        host.fills.insert(3, vec![0x0100_0009]);
        host.mobile = vec![first, 0x0100_0002];
        host.draws = vec![1];
        assert_eq!(path_to(&mut host, player, selection, 20.2, 21.9, o, sim_world), Some((20.5, 21.5)));
        let bits = [20.5f32.to_bits(), 21.5f32.to_bits(), 3.25f32.to_bits()];
        let g = |n: usize| r(0x1000 + n);
        let mut expected = vec![Call::PathPoint(first, 20.2f32.to_bits(), 21.9f32.to_bits())];
        for slot in 1..6 {
            let group = g(slot as usize);
            expected.push(Call::NewGroup(player, group));
            expected.push(Call::Fill(group, selection, 0, slot));
            if slot != 2 && slot != 3 {
                expected.push(Call::Release(group));
                continue;
            }
            expected.extend([
                Call::Pending(player, group),
                Call::KeepMobile(group),
                Call::GoalNew(8, 1),
                Call::Spec(8, EE_UNIT_ID_NONE, EE_UNIT_ID_NONE, bits, 1, 0),
                Call::Location(0.75f32.to_bits(), 0, 1),
                Call::ResetPaths(group),
                Call::ClearGoal(group),
                Call::SetGoal(group, 1, true),
                Call::SetAction(group, EEUnitActionID::kActionPrepareToMove),
                Call::Plan(group),
            ]);
            if slot == 2 {
                expected.extend([Call::Random(0, 1), Call::Acknowledge(player, group, 1)]);
            }
            expected.push(Call::Send(group, EE_UNIT_ID_NONE, player, CommandMarker::Move, 0));
        }
        assert_eq!(host.calls, expected);
        assert_eq!(host.live, 0);
        // no selection: nothing, the point unchanged
        let mut host = MockHost::default();
        assert_eq!(path_to(&mut host, player, selection, 1.0, 2.0, o, sim_world), None);
        assert!(host.calls.is_empty());
    }

    /// `EEMDropoffResource::Execute`'s calls: one group of the whole selection spread around the drop-off's tile, the
    /// Gather goal with no resource, the draw after the plan; nothing for a drop-off that is not a complex unit of the
    /// id's player, or for no selection; a group the spread emptied stays pending with no goal
    #[test]
    fn dropoff_resource_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let dropoff = 0x0100_0007;
        let mut host = MockHost { specs: true, ..Default::default() };
        host.units.insert(dropoff, EeUnitRecord { tile_x: 30, tile_y: 41, ..complex(dropoff, ClassId::new(0x50)) });
        host.groups.insert(0x600, vec![0x0100_0001, 0x0100_0002]);
        host.fills.insert(0, vec![0x0100_0001, 0x0100_0002]);
        host.draws = vec![1];
        dropoff_resource(&mut host, player, selection, SavedUnitId::new(dropoff), sim_world);
        let group = r(0x1001);
        assert_eq!(
            host.calls,
            vec![
                Call::NewGroup(player, group),
                Call::Fill(group, selection, 0, 0),
                Call::Pending(player, group),
                Call::SpreadTile(group, 30, 41),
                Call::ClearGoal(group),
                Call::GoalNew(4, 1),
                Call::Spec(4, EE_UNIT_ID_NONE, dropoff, [0; 3], 1, 0),
                Call::SetGoal(group, 6, false),
                Call::SetAction(group, EEUnitActionID::kActionDropoffResource),
                Call::Plan(group),
                Call::Random(0, 1),
                Call::Acknowledge(player, group, 1),
            ]
        );
        assert_eq!(host.live, 0);
        // a drop-off of another player's id, a simple unit, an unknown id, or no selection: nothing
        for (id, record) in [
            (dropoff, EeUnitRecord { owner: 2, ..complex(dropoff, ClassId::new(0x50)) }),
            (
                dropoff,
                EeUnitRecord {
                    object_kind: crate::units::kinds::EE_OBJECT_UNIT,
                    ..complex(dropoff, ClassId::new(0x50))
                },
            ),
            (0x0100_0099, complex(dropoff, ClassId::new(0x50))),
        ] {
            let mut host = MockHost::default();
            host.units.insert(dropoff, record);
            host.groups.insert(0x600, vec![0x0100_0001]);
            dropoff_resource(&mut host, player, selection, SavedUnitId::new(id), sim_world);
            assert!(host.calls.is_empty());
        }
        let mut host = MockHost::default();
        host.units.insert(dropoff, complex(dropoff, ClassId::new(0x50)));
        dropoff_resource(&mut host, player, selection, SavedUnitId::new(dropoff), sim_world);
        assert!(host.calls.is_empty());
        // the group is empty after the spread (here: Fill took nobody): pending, no goal, no draw
        let mut host = MockHost::default();
        host.units.insert(dropoff, complex(dropoff, ClassId::new(0x50)));
        host.groups.insert(0x600, vec![0x0100_0001]);
        dropoff_resource(&mut host, player, selection, SavedUnitId::new(dropoff), sim_world);
        let group = r(0x1001);
        assert_eq!(
            host.calls,
            vec![
                Call::NewGroup(player, group),
                Call::Fill(group, selection, 0, 0),
                Call::Pending(player, group),
                Call::SpreadTile(group, 0, 0),
            ]
        );
    }

    #[test]
    fn keeps_citizen_tests_the_store() {
        let citizen = EeUnitRecord {
            commandable: true,
            category: Some(EEUnitCategory::kUnitCategoryLandCitizen),
            ..complex(1, ClassId::new(0x20))
        };
        assert!(keeps_citizen(Some(&citizen)));
        assert!(keeps_citizen(Some(&EeUnitRecord {
            category: Some(EEUnitCategory::kUnitCategoryNavalCitizen),
            ..citizen
        })));
        assert!(!keeps_citizen(Some(&EeUnitRecord {
            category: Some(EEUnitCategory::kUnitCategoryResource),
            ..citizen
        })));
        assert!(!keeps_citizen(Some(&EeUnitRecord { commandable: false, ..citizen })));
        assert!(!keeps_citizen(Some(&EeUnitRecord { hit_points: 0, ..citizen })));
        assert!(!keeps_citizen(None));
    }

    /// `EEMBuildWall::Execute`'s calls: the plan after the keep, the draw before the build, the pieces always
    /// released; no plan when no citizen is left, no build when the plan made no piece
    #[test]
    fn build_wall_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let bits = [1.5f32.to_bits(), 2.5f32.to_bits(), 9.5f32.to_bits(), 2.5f32.to_bits()];
        for pieces in [[31, 8, 31].map(UnitHandle::from_raw).to_vec(), vec![]] {
            let count = pieces.len();
            let mut host = MockHost { wall_pieces: pieces.clone(), ..Default::default() };
            host.groups.insert(0x600, vec![0x0100_0001, 0x0100_0002, 0x0100_0003]);
            host.fills.insert(0, vec![0x0100_0001, 0x0100_0002, 0x0100_0003]);
            host.citizens = vec![0x0100_0001, 0x0100_0003];
            host.draws = vec![1];
            build_wall(&mut host, player, selection, TechnologyId::new(0x2a), (1.5, 2.5), (9.5, 2.5), sim_world);
            let group = r(0x1001);
            let mut expected = vec![
                Call::NewGroup(player, group),
                Call::Fill(group, selection, 0, 0),
                Call::Pending(player, group),
                Call::KeepCitizens(group),
                Call::WallPlan(player, 0x2a, bits),
                Call::Random(0, 1),
                Call::Acknowledge(player, group, 1),
            ];
            if count > 0 {
                expected.push(Call::WallBuild(group, pieces));
            }
            assert_eq!(host.calls, expected, "{count} pieces");
        }
        // no citizen left: pending, kept, nothing planned
        let mut host = MockHost::default();
        host.groups.insert(0x600, vec![0x0100_0001]);
        host.fills.insert(0, vec![0x0100_0001]);
        build_wall(&mut host, player, selection, TechnologyId::new(0x2a), (1.5, 2.5), (9.5, 2.5), sim_world);
        let group = r(0x1001);
        assert_eq!(
            host.calls,
            vec![
                Call::NewGroup(player, group),
                Call::Fill(group, selection, 0, 0),
                Call::Pending(player, group),
                Call::KeepCitizens(group),
            ]
        );
        // no selection: nothing
        let mut host = MockHost::default();
        build_wall(&mut host, player, selection, TechnologyId::new(0x2a), (1.5, 2.5), (9.5, 2.5), sim_world);
        assert!(host.calls.is_empty());
    }

    /// `EEMUnloadTransport::Execute`'s calls: the unload goal for the group's first unit, the cargo walk stopping at
    /// the first transport, the goal given when it can unload there; else deleted, the warning for a loaded last unit,
    /// the move with its marker; a group the spread emptied stays pending with no goal
    #[test]
    fn unload_transport_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (player, selection) = (r(0x500), r(0x600));
        let (a, b, c) = (0x0100_0001, 0x0100_0002, 0x0100_0003);
        let xy = [10.0f32.to_bits(), 12.0f32.to_bits(), 0];
        for (there, cargo) in [(true, vec![b]), (false, vec![b]), (true, vec![])] {
            let mut host = MockHost { specs: true, unload_there: there, cargo: cargo.clone(), ..Default::default() };
            host.groups.insert(0x600, vec![a, b, c]);
            host.fills.insert(2, vec![a, b, c]);
            unload_transport(&mut host, player, selection, 10, 12, sim_world);
            let g = |n: usize| r(0x1000 + n);
            let mut expected = Vec::new();
            for slot in 1..6 {
                let group = g(slot as usize);
                expected.push(Call::NewGroup(player, group));
                expected.push(Call::Fill(group, selection, 1, slot));
                if slot != 2 {
                    expected.push(Call::Release(group));
                    continue;
                }
                expected.extend([
                    Call::Pending(player, group),
                    Call::SpreadUnload(group, 10, 12),
                    Call::GoalNew(9, 0),
                    Call::Spec(9, a, EE_UNIT_ID_NONE, xy, 0, 0),
                    Call::CanUnload(a),
                    Call::CanUnload(b),
                ]);
                let unit = if cargo.is_empty() {
                    expected.push(Call::CanUnload(c));
                    c
                } else {
                    expected.extend([Call::SetTransport(8, b), Call::CanUnloadThere(8)]);
                    b
                };
                if there && !cargo.is_empty() {
                    expected.extend([
                        Call::ClearGoal(group),
                        Call::SetGoal(group, 8, false),
                        Call::SetAction(group, EEUnitActionID::kActionUnloadTransport),
                        Call::Plan(group),
                        Call::AcknowledgeUnit(player, unit),
                    ]);
                    continue;
                }
                expected.push(Call::CanUnload(unit));
                if !cargo.is_empty() {
                    expected.push(Call::UnloadWarning(player, 10, 12));
                }
                expected.extend([
                    Call::ClearGoal(group),
                    Call::GoalNew(10, 0),
                    Call::Spec(10, EE_UNIT_ID_NONE, EE_UNIT_ID_NONE, xy, 0, 0),
                    Call::SetGoal(group, 1, false),
                    Call::SetAction(group, EEUnitActionID::kActionPrepareToMove),
                    Call::Plan(group),
                    Call::Send(group, EE_UNIT_ID_NONE, player, CommandMarker::Move, 0),
                    Call::AcknowledgeUnit(player, unit),
                ]);
            }
            assert_eq!(host.calls, expected, "there {there} cargo {cargo:?}");
            assert_eq!(host.live, 0, "every goal given or deleted");
        }
        // no selection: nothing
        let mut host = MockHost::default();
        unload_transport(&mut host, player, selection, 10, 12, sim_world);
        assert!(host.calls.is_empty());
    }
}
