//! Building, farming and calamity orders. Resolve each player's technology,
//! unit records and class data together before issuing actions. Recheck the
//! selection after a cast because the command can change membership.

use super::host::OrderMember;
use crate::game_ids::EECalamityEnum;
use crate::ids::{ClassId, PlayerHandle, SavedUnitId, TechnologyId};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::units::group::{unit_type, world_complex_unit, world_unit};
use crate::units::host::{EeGoalSpec, Formation, GroupRef, Host, EE_UNIT_ID_NONE};
use ee_data::known;

fn is_granary(unit_type: ClassId) -> bool {
    matches!(unit_type, known::unit::B_GRANARY | known::unit::B_GRANARY_IMPROVED)
}

/// A unit's tile from the store ((0, 0) for a unit in no list: the bodies read only units of groups just filled).
fn tile(host: &mut impl Host, id: u32, sim_world: &crate::World) -> (i64, i64) {
    host.unit(id, sim_world).map_or((0, 0), |u| (u.tile_x, u.tile_y))
}

/// The class and the player's capitol count must describe the same technology tree.
pub(super) struct BuildingTechnology(pub TechnologyId);
impl super::player::PlayerQuery for BuildingTechnology {
    type Output = Option<(ClassId, i32)>;

    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let player = world.player_by_handle(player)?;
        let tech = world.tech();
        let node = tech.tree_get(player.objects.technologies?, self.0)?;
        let class = tech.node_data(node)?.fields.unit_class?;
        Some((class, player.saved.num_capitols))
    }
}

/// Resolve a split against the active tree and a reload-aware live target.
/// Neither lookup should outlive the read before group membership changes.
pub(super) struct SplitTarget {
    pub technology: TechnologyId,
    pub target: u32,
}
impl super::player::PlayerQuery for SplitTarget {
    type Output = (Option<crate::ids::TechNodeId>, Option<crate::ids::UnitHandle>);
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let node =
            super::player::PlayerQuery::read(crate::tech::nodes::PlayerTechnology(self.technology), world, player);
        (node, super::ffi::UnitLookup::Live.resolve_in(world, self.target))
    }
}

/// Group casts only check the designated caster. A single-caster order
/// checks the target before power, while an all-caster order skips the
/// target check entirely for an ineligible member.
#[derive(Clone, Copy)]
enum CastScope {
    Group,
    Single,
    All,
}

#[derive(Clone, Copy)]
pub struct CastRequest<T = u32> {
    pub(super) unit: T,
    pub(super) target: u32,
    pub(super) tile: [i32; 2],
    class: Option<crate::ids::CalamityClassHandle>,
    technology: TechnologyId,
    scope: CastScope,
}

impl CastRequest<OrderMember> {
    pub(super) fn resolve(self, member: impl FnOnce(GroupRef, usize) -> Option<u32>) -> Option<CastRequest> {
        let Self { unit, target, tile, class, technology, scope } = self;
        Some(CastRequest { unit: unit.resolve(member)?, target, tile, class, technology, scope })
    }
}

pub(super) trait CastChecks {
    type Player;
    fn target_matches(&mut self, request: CastRequest) -> bool;
    fn eligible(&mut self, player: Self::Player, caster: Caster, sim_world: &crate::World) -> bool;
}

impl CastRequest {
    pub(super) fn allowed<C: CastChecks>(self, checks: &mut C, player: C::Player, sim_world: &crate::World) -> bool {
        let caster = |check| Caster { unit: self.unit, technology: self.technology, check };
        match self.scope {
            CastScope::Group => checks.target_matches(self),
            CastScope::Single => {
                let check =
                    if checks.target_matches(self) { CastCheck::Single(self.class) } else { CastCheck::RejectedTarget };
                checks.eligible(player, caster(check), sim_world)
            }
            CastScope::All => checks.eligible(player, caster(CastCheck::All), sim_world) && checks.target_matches(self),
        }
    }
}

impl CastChecks for &crate::World {
    type Player = Option<PlayerHandle>;
    fn target_matches(&mut self, request: CastRequest) -> bool {
        use super::ffi::UnitLookup;
        let units = [request.unit, request.target].map(|id| self.unit_ids.resolve(id, UnitLookup::Live));
        crate::tech::calamity_cast_world::Cast::prepare(self, request.class, units)
            .is_some_and(|cast| cast.check(&[0.; 3], request.tile, true).allowed())
    }

    fn eligible(&mut self, player: Option<PlayerHandle>, caster: Caster, _sim_world: &crate::World) -> bool {
        super::player::PlayerQuery::read(caster, self, player).is_some_and(|status| status.allowed())
    }
}

impl super::player::PlayerQuery for CastRequest {
    type Output = bool;
    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> bool {
        self.allowed(&mut &*world, player, world)
    }
}

/// The single-caster command has already checked the target. Group casts
/// check eligibility first and never compare power with cost.
#[derive(Clone, Copy, Debug)]
pub enum CastCheck {
    RejectedTarget,
    Single(Option<crate::ids::CalamityClassHandle>),
    All,
    Split(Option<crate::ids::CalamityClassHandle>),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Eligibility {
    /// None: no class
    pub kind: Option<ClassId>,
    pub contains: bool,
    pub power: Option<(i32, i32)>,
}

impl Eligibility {
    pub(super) fn allowed(&self) -> bool {
        self.contains && self.power.is_none_or(|(power, cost)| power >= cost)
    }
}

/// A selected object can have left the store. Its saved identity still
/// supplies hit points, type and power. The dry split checks the live class.
pub(super) struct Caster {
    pub unit: u32,
    pub technology: TechnologyId,
    pub check: CastCheck,
}

impl super::player::PlayerQuery for Caster {
    type Output = Option<Eligibility>;

    fn read(self, world: &crate::World, player: Option<PlayerHandle>) -> Self::Output {
        let saved = if self.unit == EE_UNIT_ID_NONE {
            None
        } else {
            let key = super::rec::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(self.unit));
            key.resolve(world).map(|(_, u)| u)
        };
        let kind = if matches!(self.check, CastCheck::Split(_)) {
            let live = super::ffi::resolve_unit_in(world, self.unit)?;
            let class = world.class(live.unit.unit_class?)?;
            if !live.complex.is_commandable || live.unit.hit_points <= 0 || !class.fields.has_special_attack {
                return None;
            }
            Some(class.fields.unit_type)
        } else {
            let record = world.unit_record(self.unit);
            let hp =
                record.as_ref().map_or_else(|| saved.map_or(0, |u| i64::from(u.unit.hit_points)), |u| u.hit_points);
            if hp <= 0 || matches!(self.check, CastCheck::RejectedTarget) {
                return None;
            }
            record.map_or_else(|| Some(world.class(saved?.unit.unit_class?)?.fields.unit_type), |u| u.unit_type)
        };
        let includes = || {
            let tech = world.tech();
            world
                .player_by_handle(player)
                .and_then(|p| p.objects.technologies)
                .and_then(|tree| tech.tree_get(tree, self.technology))
                .and_then(|node| tech.node_data(node))
                .is_some_and(|data| kind.is_some_and(|kind| data.contains_class(kind)))
        };
        let price = |class: Option<crate::ids::CalamityClassHandle>| {
            let power = saved.map_or(0, |u| u.complex.power);
            let cost = world
                .calamity_classes
                .class(crate::tech::calamity_class::ClassKey::Handle(class))
                .map_or(0, |c| c.cost);
            (power, cost)
        };
        let (contains, power) = match self.check {
            CastCheck::Single(class) => {
                let contains = includes();
                (contains, contains.then(|| price(class)))
            }
            CastCheck::Split(class) => {
                let (power, cost) = price(class);
                if power < cost {
                    return None;
                }
                (includes(), Some((power, cost)))
            }
            CastCheck::All => (includes(), None),
            CastCheck::RejectedTarget => return None,
        };
        Some(Eligibility { kind, contains, power })
    }
}

/// A builder is selected from the group as it stood before the order.
/// The order can remove that worker before its farm is assigned.
pub struct BuildJob<'a> {
    pub(super) index: usize,
    building: u32,
    queued: bool,
    farms: &'a [u32],
    ordinal: usize,
}

impl BuildJob<'_> {
    pub(super) fn random_farm(&self) -> bool {
        !self.farms.is_empty() && self.ordinal >= self.farms.len()
    }

    pub(super) fn issue<H: Host>(
        self,
        host: &mut H,
        worker: u32,
        choose: impl FnOnce(&mut H, usize, &mut crate::World) -> Option<usize>,
        sim_world: &mut crate::World,
    ) -> Option<()> {
        let Self { queued, building, farms, ordinal, .. } = self;
        if queued {
            host.unit_add_build_target(worker, building, sim_world);
            let kind = host.unit(worker, sim_world).and_then(|u| u.goal_kind);
            if kind.is_some_and(|kind| kind != EEUnitGoalKind::kGoalBuildRepair) {
                host.unit_start_action(worker, EEUnitActionID::kActionIdle, sim_world);
            }
        } else {
            host.unit_order_build(worker, building, sim_world);
        }
        if !farms.is_empty() {
            let farm = match farms.get(ordinal) {
                Some(&farm) => farm,
                None => farms[choose(host, farms.len(), sim_world)?],
            };
            host.unit_add_farm_target(worker, farm, sim_world);
        }
        Some(())
    }
}

/// `EEMBuildUnit::Execute`: with a selection, one active group of the whole selection (slot 0, unsorted) goes to the
/// player's pending groups and keeps its citizens. With some left, the technology's unit class (a capitol only while
/// the player has none) is produced when the player can (`CanProduce(.., 0x20, 1, true, 3, NULL)`) and the class can
/// be placed at the tile (`EECanPlaceOnTile(.., false, 1)`): the building is made there (`EEMakeBuilding`). For a
/// granary the free farms around it (`EEFindFreeFarm` ring by ring) are sorted around the first unit's tile
/// (`EETileDistanceLess`). Each unit of the group, queued, takes the building as a build target (the build marked
/// shift-queued; a unit with another goal than a build goes idle), else is ordered to build it (`OrderRepair`); for a
/// granary it also takes the farm at its place in the order, or past the farms a farm drawn by `GetRandom`. A unit
/// the order moved out of the group is added back after the loop, and one unit, drawn, acknowledges.
#[allow(clippy::too_many_arguments)]
pub fn build_unit(
    host: &mut impl crate::units::host::ConstructionHost,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    technology: TechnologyId,
    x: i64,
    y: i64,
    queued: bool,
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
    let Some((first, class, _)) =
        host.building_technology(player, technology, super::host::BuildingRequest::Group(group), sim_world)
    else {
        return;
    };
    if !host.can_place_on_tile(player, class, [x, y], sim_world) {
        return;
    }
    let building = host.make_building(player, class, [x, y], sim_world);
    let granary = is_granary(class);
    let mut farms = Vec::new();
    if granary {
        host.granary_farms(building, first, &mut farms, sim_world);
    }
    let mut moved = Vec::new();
    let (mut i, mut j) = (0usize, 0usize);
    loop {
        let order = BuildJob { index: i, building, queued, farms: &farms, ordinal: j };
        let Some(worker) = host.read_group(group, &mut ids, super::host::GroupRead::Build(order), sim_world) else {
            break;
        };
        let count = ids.len();
        host.group_ids(group, &mut ids, sim_world);
        if ids.len() != count {
            moved.push(worker);
        } else {
            i += 1;
        }
        j += 1;
    }
    for &unit in &moved {
        host.group_add_member(group, unit, sim_world);
    }
    host.acknowledge_group(player, group, sim_world);
}

/// `EEMSmartFarmers::Execute`: with a selection and a target that is a complex unit, one active group of the whole
/// selection (slot 0, unsorted) keeps its citizens. With some left, the target's free farms are found
/// (`EEFindFreeFarm` ring by ring), and each unit, in order: a farmer whose farm has the target among its drop sites
/// (`EEGetFarmDropSites`), when the target takes its load, drops it there (`SetGatheredResource(NULL)`, Move To
/// Storage); a farmer keeps its own farm; another unit takes the nearest free farm (the farms sorted with
/// `EEFarmDistanceGreater` around its tile, the last taken); a unit with a farm works it (`EEWorkFarm`); else a unit
/// carrying something the target takes is sent to drop it (`new EEUGGather(NULL, target, true)`, Move To Storage),
/// any other moves to the target's tile (`new EEUGLocation(GE2DPoint(tile), true, true, false, 0, false, 0)`, Prepare
/// To Move). One unit, drawn, acknowledges. The group then goes to the player's pending groups and finishes.
pub fn smart_farmers(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    target: SavedUnitId,
    queued: bool,
    sim_world: &mut crate::World,
) {
    let mut ids = Vec::new();
    host.group_ids(selection, &mut ids, sim_world);
    let first = ids.first().copied();
    let target = world_complex_unit(host, target, sim_world);
    let (Some(_), Some(target)) = (first, target) else { return };
    let group =
        host.form_group(player, selection, Formation::Whole, sim_world).expect("whole selection keeps empty groups");
    host.group_keep_citizens(group, sim_world);
    host.group_ids(group, &mut ids, sim_world);
    let count = ids.len();
    if count > 0 {
        let mut farms = Vec::new();
        host.free_farms(target, &mut farms, sim_world);
        let mut sites = Vec::new();
        for i in 0..count {
            host.group_ids(group, &mut ids, sim_world);
            // (the original read past a group that shrank: none of these calls takes a unit out of it)
            let Some(&unit) = ids.get(i) else { break };
            let behind = queued && host.prepare_shifted_work(unit, sim_world);
            let mut farm = host.farm_route(unit, &mut sites, sim_world);
            if farm != EE_UNIT_ID_NONE {
                if !sites.is_empty() {
                    if !behind && sites.contains(&target) && host.can_take(target, unit, sim_world) {
                        host.unit_drop_gathered(unit, sim_world);
                        host.unit_start_action(unit, EEUnitActionID::kActionMoveToStorage, sim_world);
                        continue;
                    }
                } else {
                    farm = EE_UNIT_ID_NONE;
                }
            }
            if farm == EE_UNIT_ID_NONE && !farms.is_empty() {
                host.sort_farms(&mut farms, unit, true, sim_world);
                farm = farms.pop().unwrap_or(EE_UNIT_ID_NONE);
            }
            if farm != EE_UNIT_ID_NONE {
                host.work_farm(farm, unit, behind, sim_world);
                continue;
            }
            let (spec, action) = if host.can_drop_carried(target, unit, sim_world) {
                let spec = EeGoalSpec::Gather { resource: EE_UNIT_ID_NONE, dropoff: target, b1c: true };
                (spec, EEUnitActionID::kActionMoveToStorage)
            } else {
                let (tx, ty) = tile(host, target, sim_world);
                let spec = EeGoalSpec::Move { point: [tx as f32, ty as f32], b1c: true };
                (spec, EEUnitActionID::kActionPrepareToMove)
            };
            if let Some(goal) = host.goal_new(&spec, sim_world) {
                if behind {
                    host.unit_queue_goal(unit, goal, super::rally::RallySlot::ACTIVE, sim_world);
                } else {
                    host.unit_set_goal(unit, goal, sim_world);
                }
            }
            if !behind {
                host.unit_start_action(unit, action, sim_world);
            }
        }
        host.acknowledge_group(player, group, sim_world);
    }
    host.finish_pending_group(player, group, sim_world);
}

/// `EEMCastCalamity::Execute`: the caster is the complex unit with the id, alive; the technology's node and calamity
/// class are the sender's; the target is the unit with the id (none for -1).
/// - Class 0x12: when the caster can cast at the tile (`CanCastAt(.., true, target) == 0`), a new active group of the
///   selection (slot 0, unsorted) splits off the units that cannot cast (`SplitCalamityCasters`: they attack the
///   target); with casters left, each leaves the group, drops its goals and takes a copy of the cast goal (made for
///   the caster), with the action Prepare To Move; the goal is deleted and the group released.
/// - Else a new active group (the caster's player's) takes the casters: for a technology other than Teleport whose
///   class is not cast by all the selected, the first selected unit, in order, that is alive, can cast at the tile,
///   whose class is in the node and whose power pays the class's cost (`CanCastAt` asked first, for every unit tried);
///   for the others every selected unit that is alive, in the node and can cast there. Each gets its own cast goal,
///   the action Calamity Pre Cast (a capitol, or the Conquistadors' spell) or Prepare To Move, and joins the group,
///   which goes to the player's pending groups.
#[allow(clippy::too_many_arguments)]
pub fn cast_calamity(
    host: &mut impl Host,
    player: Option<PlayerHandle>,
    selection: GroupRef,
    caster: SavedUnitId,
    target: Option<SavedUnitId>,
    tile: [i32; 2],
    technology: TechnologyId,
    sim_world: &mut crate::World,
) {
    let Some(caster) = world_complex_unit(host, caster, sim_world) else { return };
    if host.unit(caster, sim_world).map_or(0, |u| u.hit_points) <= 0 {
        return;
    }
    // Behaviour change: a node without a calamity class is refused (the original read through NULL)
    let Some((class, kind, cast_by_all)) = host.calamity_of(player, technology, sim_world) else { return };
    let target = target
        .filter(|&target| world_unit(host, target, sim_world).is_some())
        .map_or(EE_UNIT_ID_NONE, SavedUnitId::raw);
    let mut ids = Vec::new();
    let request = |unit, scope| CastRequest { unit, target, tile, class, technology, scope };
    let cast = |caster| EeGoalSpec::Cast { caster, target, tile, technology, b1c: true };
    // every selected caster takes a copy of this cast
    if kind == Some(EECalamityEnum::kCalamitySpecialAttack) {
        if !matches!(
            host.cast_member(player, request(OrderMember::Unit(caster), CastScope::Group), sim_world),
            Some((_, true))
        ) {
            return;
        }
        let group = host
            .form_group(player, selection, Formation::Whole, sim_world)
            .expect("whole selection keeps empty groups");
        host.group_split_calamity_casters(group, class, player, technology, target, sim_world);
        host.group_ids(group, &mut ids, sim_world);
        if !ids.is_empty() {
            let goal = host.goal_new(&cast(caster), sim_world);
            for unit in ids {
                host.group_remove_unit(group, unit, sim_world);
                host.unit_clear_goals(unit, sim_world);
                if let Some(copy) = goal.as_ref().and_then(|g| host.goal_clone(g, sim_world)) {
                    host.unit_set_goal(unit, copy, sim_world);
                }
                host.unit_start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
            }
            if let Some(goal) = goal {
                host.goal_release(goal, sim_world);
            }
            host.group_release(group, sim_world);
        }
        return;
    }
    let caster_player = host.unit_player(caster, sim_world);
    let group = host.active_group_new(caster_player, sim_world);
    if technology != known::tech::TELEPORT && !cast_by_all {
        host.group_ids(selection, &mut ids, sim_world);
        let count = ids.len();
        let mut i = 0usize;
        while i < count {
            let Some((unit, casts)) =
                host.cast_member(player, request(OrderMember::Slot(selection, i), CastScope::Single), sim_world)
            else {
                break;
            };
            if casts {
                if let Some(goal) = host.goal_new(&cast(unit), sim_world) {
                    host.unit_set_goal(unit, goal, sim_world);
                }
                let action = if unit_type(host, unit, sim_world) == Some(known::unit::B_CAPITOL)
                    || technology == known::tech::CONQUISTADORS_SPELL
                {
                    EEUnitActionID::kActionCalamityPreCast
                } else {
                    EEUnitActionID::kActionPrepareToMove
                };
                host.unit_start_action(unit, action, sim_world);
                host.group_add_member(group, unit, sim_world);
                break;
            }
            i += 1;
        }
    } else {
        let mut i = 0usize;
        while let Some((unit, casts)) =
            host.cast_member(player, request(OrderMember::Slot(selection, i), CastScope::All), sim_world)
        {
            if casts {
                if let Some(goal) = host.goal_new(&cast(unit), sim_world) {
                    host.unit_set_goal(unit, goal, sim_world);
                }
                host.unit_start_action(unit, EEUnitActionID::kActionPrepareToMove, sim_world);
                host.group_add_member(group, unit, sim_world);
            }
            i += 1;
        }
    }
    host.pending_push(player, group, sim_world);
}

#[test]
fn technology_orders_distinguish_the_saved_caster_and_live_split_target() {
    use crate::units::player::PlayerQuery;
    let mut world = crate::World::new();
    let tech = world.tech_mut();
    let tree = tech.new_tree();
    let epoch = tech.new_node(true);
    let data = tech.new_data();
    let row = tech.data_mut(data).unwrap();
    row.fields.id = TechnologyId::new(0);
    row.fields.unit_class = Some(known::unit::B_CAPITOL);
    row.classes.classes.push(ClassId::new(3));
    tech.fields_mut(epoch).data = Some(data);
    tech.tree_fields_mut(tree).epochs_mut().push(epoch);

    let mut player = Box::new(crate::world::Player::new());
    player.objects.technologies = Some(tree);
    player.saved.num_capitols = 1;
    let owner = world.name_player(&mut player);
    world.set_player(crate::ids::PlayerId::new(1).unwrap(), player);
    assert_eq!(BuildingTechnology(TechnologyId::new(0)).read(&world, Some(owner)), Some((known::unit::B_CAPITOL, 1)));
    assert!(super::uh_body::ResearchOptions(TechnologyId::new(0)).read(&world, Some(owner)).unwrap().epoch);

    let class = crate::ids::ClassId::new(1);
    let mut fields = crate::world::UnitClass::new();
    fields.fields.unit_type = ClassId::new(3);
    fields.fields.has_special_attack = true;
    world.unit_classes_mut().insert(class, fields);
    let mut caster = Box::new(crate::world::Unit::new(true));
    caster.unit.unit_class = Some(class);
    caster.unit.hit_points = 1;
    caster.complex.power = 11;
    let (id, _) = world.units_mut().insert(caster, false);
    world.units_mut().register_saved_id(crate::ids::SavedUnitId::new(22), id);
    let (_, replacement) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
    world.unit_ids.register(22, Some(replacement));
    world.calamity_classes.replace_classes(vec![Some(crate::tech::calamity_class::ClassSnapshot {
        handle: crate::ids::CalamityClassHandle::from_u64(5),
        cost: 12,
        ..Default::default()
    })]);
    let read = |check| Caster { unit: 22, technology: TechnologyId::new(0), check }.read(&world, Some(owner));
    assert_eq!(
        read(CastCheck::Single(Some(crate::ids::CalamityClassHandle::fixture(5)))),
        Some(Eligibility { kind: Some(ClassId::new(3)), contains: true, power: Some((11, 12)) })
    );
    assert!(read(CastCheck::All).unwrap().allowed());
    assert!(read(CastCheck::Split(Some(crate::ids::CalamityClassHandle::fixture(5)))).is_none());
    let request = CastRequest {
        unit: 42,
        target: EE_UNIT_ID_NONE,
        tile: [-1, 2],
        class: crate::ids::CalamityClassHandle::from_u64(u64::MAX),
        technology: TechnologyId::new(0),
        scope: CastScope::Group,
    };
    assert!(!request.read(&world, Some(owner)));
    assert_eq!(
        SplitTarget { technology: TechnologyId::new(0), target: 22 }.read(&world, Some(owner)),
        (Some(epoch), Some(replacement))
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::units::host::tests::{Call, MockHost};
    use crate::units::kinds::ObjectKind;
    use crate::units::store::EeUnitRecord;

    fn r<T: crate::units::host::Numbered>(tag: usize) -> T {
        T::numbered(tag)
    }

    fn complex(id: u32) -> EeUnitRecord {
        EeUnitRecord {
            id,
            owner: id >> 24,
            object_kind: ObjectKind::ComplexUnit,
            valid: true,
            hit_points: 10,
            tile_x: (id & 0xff) as i64,
            tile_y: 7,
            goal_kind: None,
            unit_type: Some(ClassId::new(3)),
            ..Default::default()
        }
    }

    fn host_with(selection: &[u32]) -> MockHost {
        let mut host = MockHost::default();
        host.groups.insert(0x10, selection.to_vec());
        for &id in selection {
            host.units.insert(id, complex(id));
        }
        host
    }

    const P: usize = 0x20;
    const S: usize = 0x10;
    const G: usize = 0x1001;

    #[test]
    fn build_unit_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (a, b, c) = (0x0100_0001, 0x0100_0002, 0x0100_0003);
        let mut host = host_with(&[a, b, c]);
        host.fills.insert(0, vec![a, b, c]);
        host.citizens = vec![a, b, c];
        host.tech_classes.insert(77, known::unit::B_GRANARY);
        host.produce = true;
        host.place = true;
        host.building = 0x0100_0050;
        host.free = vec![0x0100_0062, 0x0100_0061];
        // b leaves the group at its order: it is added back after the loop
        host.leave_on_order = vec![b];
        host.draws = vec![1, 2];
        build_unit(&mut host, r(P), r(S), TechnologyId::new(77), 30, 40, false, sim_world);
        let sorted = [0x0100_0061, 0x0100_0062];
        assert_eq!(
            host.calls,
            vec![
                Call::NewGroup(r(P), r(G)),
                Call::Fill(r(G), r(S), 0, 0),
                Call::Pending(r(P), r(G)),
                Call::KeepCitizens(r(G)),
                Call::TechClass(77),
                Call::CanProduce(77),
                Call::CanPlace(known::unit::B_GRANARY, 30, 40),
                Call::MakeBuilding(known::unit::B_GRANARY, 30, 40),
                Call::ComplexOf(0x0100_0050),
                Call::FreeFarms(0x0100_0050),
                Call::SortFarms(vec![0x0100_0062, 0x0100_0061], 1, 7, false),
                Call::OrderBuild(a, 0x0100_0050),
                Call::AddFarm(a, sorted[0]),
                Call::OrderBuild(b, 0x0100_0050),
                Call::AddFarm(b, sorted[1]),
                Call::OrderBuild(c, 0x0100_0050),
                Call::Random(0, 1),
                Call::AddFarm(c, sorted[1]),
                Call::AddMember(r(G), b),
                Call::Random(0, 1),
                Call::Acknowledge(r(P), r(G), 2),
            ]
        );
    }

    #[test]
    fn membership_only_needs_a_draw_for_present_workers_past_the_farm_list_or_attack_picks() {
        let sim_world = &mut crate::World::new();
        use crate::units::host::GroupRead;
        let ids = [10, 20];
        let job =
            |index, ordinal| GroupRead::Build(BuildJob { index, building: 40, queued: false, farms: &[30], ordinal });
        assert!(!GroupRead::Ids.needs_draw(&ids));
        assert!(!GroupRead::Pick.needs_draw(&[]));
        assert!(GroupRead::Pick.needs_draw(&ids[..1]));
        assert!(!job(0, 0).needs_draw(&ids));
        assert!(job(1, 1).needs_draw(&ids));
        assert!(!job(2, 2).needs_draw(&ids));

        let mut host = host_with(&ids);
        assert_eq!(GroupRead::Pick.finish(&mut host, &ids, |_, _, _| None, sim_world), None);
        assert_eq!(job(1, 1).finish(&mut host, &ids, |_, _, _| None, sim_world), None);
        assert_eq!(host.calls, [Call::OrderBuild(20, 40)]);
    }

    #[test]
    fn build_unit_queued_idles_a_unit_with_another_goal() {
        let sim_world = &mut crate::World::new();
        let (a, b) = (0x0100_0001, 0x0100_0002);
        let mut host = host_with(&[a, b]);
        host.units.get_mut(&a).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalGather);
        host.units.get_mut(&b).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalBuildRepair);
        host.fills.insert(0, vec![a, b]);
        host.citizens = vec![a, b];
        host.tech_classes.insert(5, ClassId::new(0x25));
        host.produce = true;
        host.place = true;
        host.building = 0x0100_0050;
        build_unit(&mut host, r(P), r(S), TechnologyId::new(5), 1, 2, true, sim_world);
        assert_eq!(
            &host.calls[7..],
            &[
                Call::MakeBuilding(ClassId::new(0x25), 1, 2),
                Call::AddBuildTarget(a, 0x0100_0050),
                Call::StartAction(a, EEUnitActionID::kActionIdle),
                Call::AddBuildTarget(b, 0x0100_0050),
                Call::Random(0, 1),
                Call::Acknowledge(r(P), r(G), 0),
            ]
        );
    }

    #[test]
    fn build_unit_refusals() {
        let sim_world = &mut crate::World::new();
        let a = 0x0100_0001;
        // no citizen left: no class read
        let mut host = host_with(&[a]);
        host.fills.insert(0, vec![a]);
        build_unit(&mut host, r(P), r(S), TechnologyId::new(5), 1, 2, false, sim_world);
        assert_eq!(host.calls.last(), Some(&Call::KeepCitizens(r(G))));
        // a second capitol, no production, no place
        for (capitols, produce, place, last) in [
            (1, true, true, Call::Capitols),
            (0, false, true, Call::CanProduce(5)),
            (0, true, false, Call::CanPlace(known::unit::B_CAPITOL, 1, 2)),
        ] {
            let mut host = host_with(&[a]);
            host.fills.insert(0, vec![a]);
            host.citizens = vec![a];
            host.tech_classes.insert(5, known::unit::B_CAPITOL);
            host.capitols = capitols;
            host.produce = produce;
            host.place = place;
            build_unit(&mut host, r(P), r(S), TechnologyId::new(5), 1, 2, false, sim_world);
            assert_eq!(host.calls.last(), Some(&last));
        }
        // no selection: nothing
        let mut host = MockHost::default();
        build_unit(&mut host, r(P), r(S), TechnologyId::new(5), 1, 2, false, sim_world);
        assert!(host.calls.is_empty());
    }

    #[test]
    fn smart_farmers_makes_the_original_calls_in_order() {
        let sim_world = &mut crate::World::new();
        let (a, b, c, d) = (0x0100_0001, 0x0100_0002, 0x0100_0003, 0x0100_0004);
        let target = 0x0100_0040;
        let mut host = host_with(&[a, b, c, d]);
        host.units.insert(target, complex(target));
        host.units.get_mut(&d).unwrap().resource_amount = 5;
        host.fills.insert(0, vec![a, b, c, d]);
        host.citizens = vec![a, b, c, d];
        host.free = vec![0x0100_0061, 0x0100_0062];
        // a farms near the target: it drops its load; b's farm drops elsewhere: it keeps it
        host.load_farms.insert(a, 0x0100_0070);
        host.load_farms.insert(b, 0x0100_0071);
        host.drop_sites.insert(0x0100_0070, vec![0x0100_0090, target]);
        host.drop_sites.insert(0x0100_0071, vec![0x0100_0090]);
        host.takes = vec![a, d];
        host.specs = true;
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(target), false, sim_world);
        assert_eq!(
            host.calls,
            vec![
                Call::NewGroup(r(P), r(G)),
                Call::Fill(r(G), r(S), 0, 0),
                Call::KeepCitizens(r(G)),
                Call::FreeFarms(target),
                Call::LoadFarm(a),
                Call::DropSites(0x0100_0070),
                Call::CanTake(target, a),
                Call::DropGathered(a),
                Call::StartAction(a, EEUnitActionID::kActionMoveToStorage),
                Call::LoadFarm(b),
                Call::DropSites(0x0100_0071),
                Call::WorkFarm(0x0100_0071, b, false),
                Call::LoadFarm(c),
                Call::SortFarms(vec![0x0100_0061, 0x0100_0062], 3, 7, true),
                Call::WorkFarm(0x0100_0061, c, false),
                Call::LoadFarm(d),
                Call::SortFarms(vec![0x0100_0062], 4, 7, true),
                Call::WorkFarm(0x0100_0062, d, false),
                Call::Random(0, 3),
                Call::Acknowledge(r(P), r(G), 0),
                Call::Pending(r(P), r(G)),
                Call::Finish(r(G)),
            ]
        );
    }

    #[test]
    fn a_farm_without_drop_sites_does_not_inherit_the_previous_workers_route() {
        let sim_world = &mut crate::World::new();
        let (a, b, target, farm, abandoned) = (0x0100_0001, 0x0100_0002, 0x0100_0040, 0x0100_0070, 0x0100_0071);
        let mut host = host_with(&[a, b]);
        host.units.insert(target, complex(target));
        host.fills.insert(0, vec![a, b]);
        host.citizens = vec![a, b];
        host.free = vec![farm];
        host.load_farms.insert(a, farm);
        host.load_farms.insert(b, abandoned);
        host.drop_sites.insert(farm, vec![target]);
        host.takes = vec![a, b];
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(target), false, sim_world);
        assert!(host.calls.contains(&Call::DropGathered(a)));
        assert!(!host.calls.contains(&Call::DropGathered(b)));
        assert!(host.calls.contains(&Call::WorkFarm(farm, b, false)));
    }

    #[test]
    fn smart_farmers_shift_preserves_builder_orders_but_starts_idle_workers() {
        let (builder, idle, target, farm, free) = (0x0100_0001, 0x0100_0002, 0x0100_0040, 0x0100_0061, 0x0100_0062);
        let mut host = host_with(&[builder, idle]);
        host.units.insert(target, complex(target));
        host.units.get_mut(&builder).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalBuildRepair);
        host.fills.insert(0, vec![builder, idle]);
        host.citizens = vec![builder, idle];
        host.free = vec![free];
        host.load_farms.insert(builder, farm);
        host.drop_sites.insert(farm, vec![target]);
        host.takes = vec![builder];
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(target), true, &mut crate::World::new());
        assert!(host.calls.contains(&Call::WorkFarm(farm, builder, true)));
        assert!(host.calls.contains(&Call::WorkFarm(free, idle, false)));
        assert!(!host.calls.contains(&Call::DropGathered(builder)));
        assert!(!host.calls.iter().any(|call| matches!(call, Call::StartAction(..) | Call::UnitSetGoal(..))));
    }

    #[test]
    fn smart_farmers_shift_queues_free_plot_dropoff_and_move_behind_construction() {
        let builders = [0x0100_0001, 0x0100_0002, 0x0100_0003];
        let [farmer, carrier, walker] = builders;
        let (target, farm) = (0x0100_0040, 0x0100_0061);
        let mut host = host_with(&builders);
        host.units.insert(target, complex(target));
        for unit in builders {
            host.units.get_mut(&unit).unwrap().goal_kind = Some(EEUnitGoalKind::kGoalBuildRepair);
        }
        host.units.get_mut(&carrier).unwrap().resource_amount = 5;
        host.fills.insert(0, builders.to_vec());
        host.citizens = builders.to_vec();
        host.takes = vec![carrier];
        host.free = vec![farm];
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(target), true, &mut crate::World::new());
        assert!(host.calls.contains(&Call::WorkFarm(farm, farmer, true)));
        assert!(host.calls.contains(&Call::QueueGoal(carrier, EEUnitGoalKind::kGoalGather as u8, 0)));
        assert!(host.calls.contains(&Call::QueueGoal(walker, EEUnitGoalKind::kGoalLocation as u8, 0)));
        assert!(!host.calls.iter().any(|call| matches!(call, Call::StartAction(..) | Call::UnitSetGoal(..))));
    }

    #[test]
    fn smart_farmers_without_farms_gathers_or_moves() {
        let sim_world = &mut crate::World::new();
        let (a, b) = (0x0100_0001, 0x0100_0002);
        let target = 0x0100_0040;
        let mut host = host_with(&[a, b]);
        host.units.insert(target, EeUnitRecord { tile_x: 12, tile_y: 34, ..complex(target) });
        host.units.get_mut(&a).unwrap().resource_amount = 5;
        host.units.get_mut(&b).unwrap().resource_amount = 5;
        host.fills.insert(0, vec![a, b]);
        host.citizens = vec![a, b];
        host.takes = vec![a];
        host.specs = true;
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(target), false, sim_world);
        let none = EE_UNIT_ID_NONE;
        assert_eq!(
            &host.calls[4..],
            &[
                Call::LoadFarm(a),
                Call::CanTake(target, a),
                Call::GoalNew(4, 1),
                Call::Spec(4, none, target, [0; 3], 1, 0),
                Call::UnitSetGoal(a, 6),
                Call::StartAction(a, EEUnitActionID::kActionMoveToStorage),
                Call::LoadFarm(b),
                Call::CanTake(target, b),
                Call::GoalNew(11, 0),
                Call::Spec(11, none, none, [12f32.to_bits(), 34f32.to_bits(), 0], 0, 0),
                Call::UnitSetGoal(b, 1),
                Call::StartAction(b, EEUnitActionID::kActionPrepareToMove),
                Call::Random(0, 1),
                Call::Acknowledge(r(P), r(G), 0),
                Call::Pending(r(P), r(G)),
                Call::Finish(r(G)),
            ]
        );
    }

    #[test]
    fn smart_farmers_needs_a_selection_and_a_complex_target() {
        let sim_world = &mut crate::World::new();
        let a = 0x0100_0001;
        let mut host = host_with(&[a]);
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(0x0100_0040), false, sim_world);
        assert!(host.calls.is_empty());
        // no citizen: the group still goes to the pending groups and finishes
        let mut host = host_with(&[a]);
        host.units.insert(0x0100_0040, complex(0x0100_0040));
        smart_farmers(&mut host, r(P), r(S), SavedUnitId::new(0x0100_0040), false, sim_world);
        assert_eq!(&host.calls[2..], &[Call::KeepCitizens(r(G)), Call::Pending(r(P), r(G)), Call::Finish(r(G))]);
    }

    #[test]
    fn group_cast_preserves_signed_coordinates_and_the_missing_target() {
        let sim_world = &mut crate::World::new();
        let mut host = host_with(&[]);
        let request = CastRequest {
            unit: OrderMember::Unit(1),
            target: EE_UNIT_ID_NONE,
            tile: [-1, 2],
            class: Some(crate::ids::CalamityClassHandle::fixture(51)),
            technology: TechnologyId::new(900),
            scope: CastScope::Group,
        };
        assert_eq!(host.cast_member(r(P), request, sim_world), Some((1, false)));
        assert_eq!(host.calls, vec![Call::CanCast(1, -1, 2, EE_UNIT_ID_NONE)]);
    }

    #[test]
    fn cast_calamity_one_caster() {
        let sim_world = &mut crate::World::new();
        let (caster, a, b) = (0x0100_0009, 0x0100_0001, 0x0100_0002);
        let mut host = host_with(&[a, b]);
        host.units.insert(caster, complex(caster));
        host.units.get_mut(&b).unwrap().unit_type = known::unit::B_CAPITOL.into();
        host.calamity = Some((0x77, Some(EECalamityEnum::kCalamityEarthquake), false));
        // a cannot cast there; b can and pays
        host.cast_at.insert(b, 0);
        host.contains = vec![known::unit::B_CAPITOL];
        host.power.insert(b, 50);
        host.cost = 40;
        host.specs = true;
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        let none = EE_UNIT_ID_NONE;
        assert_eq!(
            host.calls,
            vec![
                Call::CalamityOf(900),
                Call::UnitPlayer(caster),
                Call::NewGroup(r(0x9000), r(G)),
                Call::CanCast(a, 5, 6, none),
                Call::CanCast(b, 5, 6, none),
                Call::Contains(Some(known::unit::B_CAPITOL)),
                Call::Power(b),
                Call::Cost,
                Call::GoalNew(12, 1),
                Call::Spec(12, b, none, [0; 3], 1, 0),
                Call::Ints([5, 6, 900]),
                Call::UnitSetGoal(b, 11),
                Call::StartAction(b, EEUnitActionID::kActionCalamityPreCast),
                Call::AddMember(r(G), b),
                Call::Pending(r(P), r(G)),
            ]
        );
    }

    #[test]
    fn cast_calamity_by_all_selected() {
        let sim_world = &mut crate::World::new();
        let (caster, a, b) = (0x0100_0009, 0x0100_0001, 0x0100_0002);
        let mut host = host_with(&[a, b]);
        host.units.insert(caster, complex(caster));
        host.units.get_mut(&a).unwrap().hit_points = 0;
        host.calamity = Some((0x77, Some(EECalamityEnum::kCalamityEarthquake), true));
        host.cast_at.insert(b, 0);
        host.contains = vec![ClassId::new(3)];
        cast_calamity(
            &mut host,
            r(P),
            r(S),
            SavedUnitId::new(caster),
            Some(SavedUnitId::new(0x0100_0001)),
            [5, 6],
            TechnologyId::new(900),
            sim_world,
        );
        assert_eq!(
            &host.calls[3..],
            &[
                Call::Contains(Some(ClassId::new(3))),
                Call::CanCast(b, 5, 6, a),
                Call::GoalNew(12, 1),
                Call::UnitSetGoal(b, 11),
                Call::StartAction(b, EEUnitActionID::kActionPrepareToMove),
                Call::AddMember(r(G), b),
                Call::Pending(r(P), r(G)),
            ]
        );
    }

    #[test]
    fn cast_calamity_group_cast() {
        let sim_world = &mut crate::World::new();
        let (caster, a, b) = (0x0100_0009, 0x0100_0001, 0x0100_0002);
        let mut host = host_with(&[a, b]);
        host.units.insert(caster, complex(caster));
        host.calamity = Some((0x77, Some(EECalamityEnum::kCalamitySpecialAttack), false));
        host.cast_at.insert(caster, 0);
        host.fills.insert(0, vec![a, b]);
        host.mobile = vec![b];
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert_eq!(
            host.calls,
            vec![
                Call::CalamityOf(900),
                Call::CanCast(caster, 5, 6, EE_UNIT_ID_NONE),
                Call::NewGroup(r(P), r(G)),
                Call::Fill(r(G), r(S), 0, 0),
                Call::Split(r(G), 900, EE_UNIT_ID_NONE),
                Call::GoalNew(12, 1),
                Call::RemoveUnit(r(G), b),
                Call::ClearGoals(b),
                Call::Clone(11),
                Call::UnitSetGoal(b, 11),
                Call::StartAction(b, EEUnitActionID::kActionPrepareToMove),
                Call::Release(r(G)),
            ]
        );
        assert_eq!(host.live, 0);
        // the caster cannot cast there: nothing more
        let mut host = host_with(&[a]);
        host.units.insert(caster, complex(caster));
        host.calamity = Some((0x77, Some(EECalamityEnum::kCalamitySpecialAttack), false));
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert_eq!(host.calls.len(), 2);
    }

    #[test]
    fn cast_calamity_refusals() {
        let sim_world = &mut crate::World::new();
        let caster = 0x0100_0009;
        // no caster, a dead caster, no class
        let mut host = host_with(&[]);
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert!(host.calls.is_empty());
        host.units.insert(caster, EeUnitRecord { hit_points: 0, ..complex(caster) });
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert!(host.calls.is_empty());
        host.units.insert(caster, complex(caster));
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert_eq!(host.calls, vec![Call::CalamityOf(900)]);
        // a selected unit out of its list: its hit points read on the object
        let a = 0x0100_0001;
        let mut host = host_with(&[]);
        host.groups.insert(0x10, vec![a]);
        host.units.insert(caster, complex(caster));
        host.calamity = Some((0x77, Some(EECalamityEnum::kCalamityEarthquake), true));
        cast_calamity(&mut host, r(P), r(S), SavedUnitId::new(caster), None, [5, 6], TechnologyId::new(900), sim_world);
        assert_eq!(host.calls[3], Call::ObjectHitPoints(a));
        assert_eq!(host.calls.len(), 5);
    }
}
