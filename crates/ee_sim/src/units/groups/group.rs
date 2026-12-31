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
use crate::units::store::{EeUnitRecord, UnitView};
use ee_data::known;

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
    world_unit(host, id, sim_world).filter(|unit| unit.object_kind.is_complex()).map(|_| id.raw())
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
        // A click faces the way from the group to it. By the time a Shift
        // order runs the group comes from its last waypoint instead. Only a
        // drag names the facing itself.
        let leg = if o.queued && !o.rotating { host.queued_heading(group, [x, y], sim_world) } else { None };
        let spec = EeGoalSpec::Location {
            point: [x, y, z],
            forced: o.forced,
            rotating: o.rotating,
            facing: leg.unwrap_or(o.facing),
            group_movement: o.group_movement,
        };
        let goal = host.goal_new(&spec, sim_world);
        host.group_order(
            group,
            GroupGoal::Prepared(goal),
            o.queued,
            EEUnitActionID::kActionPrepareToMove,
            // ResetPaths clears the citizen work list. Preserve it until a
            // queued move has been placed behind those jobs.
            if o.queued { GroupStart::Replace } else { GroupStart::ResetPaths },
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
    let dropoff = world_unit(host, dropoff, sim_world).filter(|u| u.object_kind.is_complex());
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
#[path = "group_tests.rs"]
mod tests;
