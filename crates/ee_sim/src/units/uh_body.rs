//! The unit host's world calls whose C++ was more than one statement (the units' lane, round 8; were EEUnitHost.cpp's
//! `ee_units_host_*` bodies): the map height, the town patrol point, the build and repair orders, the patrol routes,
//! the path's point, the wall plan, the building, the farms and their drop sites, the calamity class and its casters,
//! the ghost test, the garrison's rally load, the load goals, the transport filter, the research node and the cheat's
//! units. The simulation resolves unit IDs through the registry. Each invocation owns its working tile,
//! placement and farm search state.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

use crate::ids::{GoalId, PatrolGroupId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::host::{EE_UNITS_LOAD_CAN_GARRISON, EE_UNITS_LOAD_MOVES, EE_UNITS_LOAD_TRANSPORT};
#[cfg(test)]
use crate::units::host::{
    EE_UNITS_RESEARCH_BUNDESWEHR, EE_UNITS_RESEARCH_EPOCH, EE_UNITS_RESEARCH_FOUND, EE_UNITS_RESEARCH_HERO,
    EE_UNITS_RESEARCH_MAKES_UNIT,
};

const NONE: u32 = u32::MAX;
const UNIT_TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
const GOAL_LOAD_GARRISON: u8 = 12;
const ACTION_PREPARE_TO_MOVE: i64 = 8000;
const ACTION_PICKED_UP_LOADABLE_UNITS: i64 = 12003;

#[derive(Clone, Copy)]
pub enum Creation {
    Unit { kind: i32, unit: Option<UnitHandle> },
    Building(Option<UnitHandle>),
}

#[derive(Default)]
pub struct ResearchProperties {
    pub kind: i32,
    pub hero: bool,
    pub epoch: bool,
    pub bundeswehr: bool,
    pub makes_unit: bool,
}

/// Read the technology and its production flags against the same player and class table.
pub(super) struct ResearchOptions(pub i32);

impl super::player::PlayerQuery for ResearchOptions {
    type Output = Option<ResearchProperties>;
    fn read(self, world: &crate::World, player: Option<crate::ids::PlayerHandle>) -> Self::Output {
        player?;
        let node = super::player::PlayerQuery::read(crate::tech::nodes::PlayerTechnology(self.0), world, player)?;
        let mut properties = ResearchProperties::from_node(world, node);
        properties.epoch = world.tech().is_epoch_id(self.0);
        Some(properties)
    }
}

impl ResearchProperties {
    fn from_node(world: &crate::World, node: crate::ids::TechNodeId) -> Self {
        // A registered node still counts as found before its data is attached.
        let Some(data) = world.tech().node_data(node) else { return Self::default() };
        let class = data.fields.mUnitClass;
        let hero = class > 0
            && world
                .unit_classes()
                .at(class as usize)
                .is_some_and(|c| c.fields.mAIKind == crate::unit_ids::EEUnitAIKind::kAIKindHero as u32);
        let power = crate::tech_consts::EECivPowerID::kCivPowerBundeswehr as i32;
        let bundeswehr = world.tech().civ.power(power).is_some_and(|p| data.fields.mPrerequisite1 == p.mTechnology);
        Self { kind: data.fields.mKind, hero, bundeswehr, makes_unit: data.fields.mMakesUnit, epoch: false }
    }
}

pub enum OrderAction {
    Linked(i64),
    Explicit(i64),
    GarrisonLoad,
}

impl OrderAction {
    pub(super) fn resolve(self, max_velocity: impl FnOnce() -> f32) -> i64 {
        match self {
            Self::Explicit(action) | Self::Linked(action) => action,
            Self::GarrisonLoad if max_velocity() > 0.0 => ACTION_PREPARE_TO_MOVE,
            Self::GarrisonLoad => ACTION_PICKED_UP_LOADABLE_UNITS,
        }
    }
}

use super::unit_queries::{Target, UnitQueries};

#[cfg(test)]
pub trait ResearchQueries {
    fn research_properties(&mut self, player: PlayerHandle, technology: i32) -> Option<ResearchProperties>;
}

pub trait UnitOrders {
    fn start_unit_action(&mut self, id: u32, action: OrderAction, sim_world: &mut crate::World);
    fn create_building(
        &mut self,
        kind: i32,
        player: i32,
        tile: [i32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    fn add_build_target(&mut self, id: u32, target: u32, sim_world: &mut crate::World);
    fn order_repair(&mut self, id: u32, target: u32, sim_world: &mut crate::World);
    fn set_goal(&mut self, id: u32, goal: GoalId, sim_world: &mut crate::World);
    fn load_valid(&mut self, goal: GoalId, sim_world: &crate::World) -> bool;
    fn delete_goal(&mut self, goal: GoalId, sim_world: &mut crate::World);
    fn goal_clone(&mut self, goal: GoalId, sim_world: &mut crate::World) -> Option<GoalId>;
    #[cfg(test)]
    fn free_farm_ids(&mut self, unit: u32, out: &mut Vec<u32>);
}

pub trait PlacementServices {
    /// Complete unit readiness and return any sound for the local player.
    fn finish_placement(&mut self, source: Creation, player: i64, sim_world: &mut crate::World);
}

/// Services used by unit orders, placement, patrol and research.
pub trait UhHost: PlacementServices + UnitOrders {
    /// The node's class and command metadata in one manager lookup.
    fn technology_calamity(
        &mut self,
        player: Option<PlayerHandle>,
        technology: i32,
        sim_world: &crate::World,
    ) -> Option<crate::tech::calamity_class::ClassSnapshot>;
    fn create_on_ground(
        &mut self,
        unit_type: i32,
        player: i32,
        point: [f32; 2],
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle>;
    /// Register the route after the last point callback.
    fn pg_new_with_point(&mut self, player: PlayerHandle, at: [i32; 2], sim_world: &mut crate::World) -> PatrolGroupId;
    fn pg_goal_point(&mut self, player: PlayerHandle, goal: Option<GoalId>, at: [i32; 2], sim_world: &mut crate::World);
    /// `ee_units_pg_dereference(group)`
    fn pg_dereference(&mut self, group: PatrolGroupId, sim_world: &mut crate::World);
    fn new_load(
        &mut self,
        kind: u8,
        carrier: u32,
        passengers: &[u32],
        arg: bool,
        sim_world: &mut crate::World,
    ) -> GoalId;
    /// The complex unit of `unit`, once it is on the map.
    fn placed_building(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle>;
}

/// A farm's sort key: built, paid for, its tile (units round 22: was ee_game msg_objs.rs's `EeGamecppFarmKey`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FarmKey {
    pub built: bool,
    pub paid: bool,
    pub tile_x: i32,
    pub tile_y: i32,
}

/// EETileDistanceLess::DistanceSquared: the tile's squared distance from the center (the C++'s `long`s).
pub fn distance_squared(cx: i32, cy: i32, k: &FarmKey) -> i32 {
    let dy = cy.wrapping_sub(k.tile_y);
    let dx = cx.wrapping_sub(k.tile_x);
    dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy))
}

/// The farms' order: built before paid-for before the rest, the nearer first in a tier (EEMBuildUnit's sort,
/// EETileDistanceLess); `greater` the smart farmers' (EEFarmDistanceGreater): unpaid before paid-for before built, the
/// farther first in a tier.
pub fn farm_order(cx: i32, cy: i32, a: &FarmKey, b: &FarmKey, greater: bool) -> bool {
    let (da, db) = (distance_squared(cx, cy, a), distance_squared(cx, cy, b));
    let near = if greater { da > db } else { da < db };
    if a.built {
        return b.built && near || !greater && !b.built;
    }
    if b.built {
        return greater;
    }
    if a.paid {
        return b.paid && near || !greater && !b.paid;
    }
    if b.paid {
        return greater;
    }
    near
}

impl super::unit_queries::Target<'_> {
    /// Look up the owning town and its closest patrol point on the same tile snapshot.
    pub(super) fn town_patrol_point(&self, capture: crate::astar::area_ops::GeometryCapture) -> Option<u32> {
        use super::cu_records::RecordQuery;
        let unit = self.unit()?;
        let handle = self.handle;
        let town = super::cu_world::NearestTown(capture).resolve(self.world, handle)?;
        let patrol = self.world.towns().get(town)?.town.mPatrolGroup?;
        let units = self.world.units();
        let point = self
            .world
            .patrol_groups()
            .get(patrol)
            .and_then(|route| route.closest(units, [unit.rts.mTileX, unit.rts.mTileY]));
        Some(point.map_or(u32::MAX, |point| units.get_by_handle(point).map_or(0, |u| u.rts.mUnitID)))
    }
}

/// `ee_units_host_unit_add_build_target`: the target to the unit's build targets; no smart task after it.
pub fn unit_add_build_target<H: UhHost + ?Sized>(h: &mut H, unit: u32, target: u32, sim_world: &mut crate::World) {
    h.add_build_target(unit, target, sim_world);
}

/// `ee_units_host_unit_order_repair`: the repair ordered, the unit idle.
pub fn unit_order_repair<H: UhHost + ?Sized>(h: &mut H, unit: u32, target: u32, sim_world: &mut crate::World) {
    h.order_repair(unit, target, sim_world);
    h.start_unit_action(unit, OrderAction::Linked(5000), sim_world);
}

/// `ee_units_host_unit_start_action`
pub fn unit_start_action<H: UhHost + ?Sized>(h: &mut H, unit: u32, action: i32, sim_world: &mut crate::World) {
    h.start_unit_action(unit, OrderAction::Explicit(i64::from(action)), sim_world);
}

/// `ee_units_host_patrol_new_lone`: a lone patrol group with the point, registered with the player.
pub fn patrol_new_lone<H: UhHost + ?Sized>(
    h: &mut H,
    player: PlayerHandle,
    x: f32,
    y: f32,
    sim_world: &mut crate::World,
) {
    let group = h.pg_new_with_point(player, [x as i32, y as i32], sim_world);
    h.pg_dereference(group, sim_world);
}

/// `ee_units_host_goal_patrol_add_point`: the point added to a new patrol goal's route, the route registered.
pub fn goal_patrol_add_point<H: UhHost + ?Sized>(
    h: &mut H,
    goal: Option<GoalId>,
    x: f32,
    y: f32,
    player: PlayerHandle,
    sim_world: &mut crate::World,
) {
    h.pg_goal_point(player, goal, [x as i32, y as i32], sim_world);
}

impl Target<'_> {
    #[cfg(not(test))]
    pub(super) fn sender_id(&self, player: Option<PlayerHandle>) -> u32 {
        crate::world::PlayerView::from_world_handle(self.world, player).map_or(0, |p| p.id())
    }

    pub(super) fn rally_attack(&self, id: u32, viewer: Option<PlayerHandle>, aircraft: Option<u32>) -> bool {
        let world = self.world;
        let seen = crate::combat::leaves::seen_by_in(world, self.handle, Some(viewer), true);
        rally_targetable(world, id, self.handle, seen)
            && aircraft.is_none_or(|actor| {
                let Some(target) = world.command_member(id).and_then(|u| u.class_in(world)) else {
                    return false;
                };
                let attacker = UnitQueries::order(actor).resolve(world);
                crate::world::UnitView::from_world_handle(world, attacker.handle)
                    .is_some_and(|unit| can_attack_class_in(world, unit, target.unit_class()))
            })
    }

    pub(super) fn attackable(&self, damage_index: i32) -> bool {
        self.unit().and_then(|u| self.world.class(u.unit.mUnitClass?)).is_some_and(|c| {
            !c.fields.mIsFlare && self.world.unit_classes().damage_factor(c.fields.mFamily as i32, damage_index) > 0.
        })
    }

    /// A blocked destination snaps to the first usable footprint. The actor,
    /// occupants and terrain are read-only for this entire path calculation.
    pub(super) fn path_to_point(&self, x: f32, y: f32) -> (f32, f32, f32) {
        let world = self.world;
        let map = world.map();
        let tile_at = |x: i32, y: i32| map?.tile(i64::from(x as u32), i64::from(y as u32));
        let (tx, ty) = (x as i32, y as i32);
        let (mut px, mut py, mut tile) = if let Some(tile) = tile_at(tx, ty) {
            (x, y, Some(tile))
        } else {
            // The editor's published terrain may differ from the active grid.
            // Project onto the former and only read occupants from the latter.
            let terrain = super::rec::MapSource::Order.select(world).expect("terrain map");
            let (handle, x, y) =
                crate::terrain::ground::closest_tile_in(terrain, [tx as f32 + 0.5, ty as f32 + 0.5, 0.0]);
            let tile = map.and_then(|m| m.tile_by_array_index(m.array_index_of_handle(handle)? as usize));
            (x as f32 + 0.5, y as f32 + 0.5, tile)
        };
        if self.handle.is_some() {
            let actor = self.unit();
            let by = actor.and_then(|u| world.units().key_of(u.unit.mComplexUnit?));
            let source = actor.map_or((0, 0), |u| (u.rts.mTileX, u.rts.mTileY));
            for &handle in tile.map_or(&[][..], crate::world::Tile::units) {
                let Some((other, Some(class))) = super::rec::unit_and_class_in(world, handle) else { continue };
                let size = class.fields.mTileSize;
                if size <= 1 || super::unit_calls::unit_is_passable_by(world, other, Some(class), by) {
                    continue;
                }
                let target = (other.rts.mTileX, other.rts.mTileY);
                let (_, fx, fy) = super::eu_body::nearest_footprint_tile(source, target, size as i32);
                if let Some(footprint) = tile_at(fx as i32, fy as i32) {
                    px = fx as f32 + 0.5;
                    py = fy as f32 + 0.5;
                    tile = Some(footprint);
                    break;
                }
            }
        }
        let height = tile.map_or(0., crate::world::Tile::height);
        (px, py, if height >= 0. { height } else { 0. })
    }

    pub(super) fn load_traits(&self) -> u8 {
        let Some(unit) = self.unit() else { return 0 };
        let mut traits = 0;
        if let Some(class) = unit.unit.mUnitClass.and_then(|id| self.world.class(id)) {
            if class.fields.mCanGarrison {
                traits |= EE_UNITS_LOAD_CAN_GARRISON;
            }
            if class.fields.is_transport() {
                traits |= EE_UNITS_LOAD_TRANSPORT;
            }
        }
        if self
            .world
            .upgrade(crate::ids::StatsHandle::opt_u64(unit.unit.mStats))
            .is_some_and(|s| s.fields.mMaxVelocity > 0.)
        {
            traits |= EE_UNITS_LOAD_MOVES;
        }
        traits
    }

    /// Garrison orders use the queued state. Transports use the active goal.
    pub(super) fn load_goal(&self, kind: u8) -> Option<GoalId> {
        let unit = self.unit()?;
        let goal = if kind == GOAL_LOAD_GARRISON { unit.complex.mGoalState } else { unit.complex.mActiveGoal };
        goal.filter(|&id| self.world.goals().get(id).is_some_and(|goal| goal.kind == kind))
    }
}

/// `ee_units_host_free_farms`: `EEFindFreeFarm` from ring 1 until it finds none (none for a unit no id resolves).
#[cfg(test)]
pub fn free_farms<H: UhHost + ?Sized>(h: &mut H, unit: u32, out: &mut Vec<u32>) {
    out.clear();
    h.free_farm_ids(unit, out);
}

pub(super) fn collect_farm_ids(out: &mut Vec<u32>, mut next: impl FnMut(&mut i32) -> Option<u32>) {
    let mut ring = 1;
    while let Some(id) = next(&mut ring) {
        out.push(id);
    }
}

/// Resolve the complete farm list before changing its order. A missing
/// registration leaves the input intact, including earlier duplicate IDs.
pub(super) fn sort_farms(world: &crate::World, farms: &mut [u32], x: i64, y: i64, greater: bool) {
    let mut keyed = Vec::with_capacity(farms.len());
    for &farm in farms.iter() {
        let actor = UnitQueries::order(farm).resolve(world);
        if actor.handle.is_none() {
            return;
        }
        let entry = actor
            .unit()
            .map(|u| {
                (
                    u.rts.mUnitID,
                    FarmKey {
                        built: u.complex.mIsBuilt,
                        paid: u.complex.mIsPaidFor,
                        tile_x: u.rts.mTileX,
                        tile_y: u.rts.mTileY,
                    },
                )
            })
            .unwrap_or_default();
        keyed.push(entry);
    }
    crate::units::msvc_sort::sort_by(&mut keyed, |a, b| farm_order(x as i32, y as i32, &a.1, &b.1, greater));
    for (farm, (id, _)) in farms.iter_mut().zip(keyed) {
        *farm = id;
    }
}

/// Load orders keep missing registrations and repeated IDs until the
/// goal constructor sorts the complete list.
pub(super) fn units_in(world: &crate::World, units: &[u32]) -> Vec<Option<UnitHandle>> {
    units.iter().map(|&id| UnitHandle::from_raw(super::ffi::UnitLookup::Live.resolve_in(world, id))).collect()
}

pub(super) fn ids_of(world: &crate::World, units: &[Option<UnitHandle>]) -> Vec<u32> {
    units.iter().map(|&h| world.units().get_by_handle(h).map_or(0, |u| u.rts.mUnitID)).collect()
}

/// A gather goal points at a resource part. Farm orders need the complex owner's saved unit ID.
pub(super) fn farm_id(world: &crate::World, resource: Option<UnitHandle>) -> u32 {
    let Some(part) = world.units().get_by_handle(resource) else { return NONE };
    if part
        .unit
        .mUnitClass
        .and_then(|class| world.class(class))
        .is_none_or(|class| class.fields.mUnitType != UNIT_TYPE_FARM)
    {
        return NONE;
    }
    let Some(owner) = part.unit.mComplexUnit.and_then(|id| world.units().get(id)) else { return NONE };
    if super::rec::standalone_orders(world) && !super::uu::installed_farm(world, owner.key()) {
        return NONE;
    }
    owner.rts.mUnitID
}

/// `ee_units_host_calamity_of`: the technology's calamity class (EEMCastCalamity), its enum and cast-by-all flag.
pub fn calamity_of<H: UhHost + ?Sized>(
    h: &mut H,
    player: Option<PlayerHandle>,
    technology: i32,
    sim_world: &crate::World,
) -> (Option<crate::ids::CalamityClassHandle>, i32, bool) {
    h.technology_calamity(player, technology, sim_world).map_or((None, 0, false), |c| (c.handle, c.kind, c.cast_by_all))
}

/// Delivered goods use the live RTS registry, while the amount carried by
/// a non-farm worker comes from the refreshed store record.
pub(super) fn accepts_delivery(
    world: &crate::World,
    carrier: Option<UnitHandle>,
    site: Option<UnitHandle>,
    check_load: Option<u32>,
) -> bool {
    let (Some(carrier), Some(site)) = (carrier, site) else { return false };
    if check_load.is_some_and(|id| world.unit_record(id).is_none_or(|record| record.resource_amount <= 0)) {
        return false;
    }
    let resource = |unit| world.units().get_by_handle(unit).map_or(0, |u| u.unit.mResourceType);
    let have = resource(site);
    have == 1 || have == resource(carrier)
}

pub(super) fn target_class(class: crate::world::ClassView<'_>) -> crate::combat::leaves::EeCombatTargetableIn {
    crate::combat::leaves::EeCombatTargetableIn {
        category: class.category() as i32,
        unit_type: class.unit_type() as u32,
        can_be_attacked: i32::from(!class.unit_class().fields.mIsFlare),
        ..Default::default()
    }
}

pub(crate) fn targetable_input(
    world: &crate::World,
    attacker: Option<UnitHandle>,
    class: crate::world::ClassView<'_>,
) -> crate::combat::leaves::EeCombatTargetableIn {
    use crate::combat::leaves;
    let mut input = target_class(class);
    input.attacker = i32::from(attacker.is_some());
    if let Some(unit) = crate::world::UnitView::from_world_handle(world, attacker) {
        let ac = unit.class_in(world).expect("an attacker has a class");
        input.ammo_type = ac.unit_class().fields.mAmmoType;
        input.land_building = i32::from(crate::units::cls_dispatch::is_land_building(ac.category() as usize));
        input.computer = i32::from(unit.player_in(world).is_some_and(|p| p.has_computer_player()));
        if input.ammo_type == leaves::AMMO_ANTI_AIR && input.can_be_attacked != 0 {
            input.anti_air_damage = world.unit_classes().damage_factor(class.family() as i32, input.ammo_type);
        }
    }
    input
}

/// `EEComplexUnit::CanAttackClass(class)`: its stats' attack is positive, the class can be attacked (`!mIsFlare`) and
/// the damage table's entry of the class's family against the unit's ammo is positive (units round 20: was C++,
/// EEMessage.cpp, through EEGroup.cpp's hosts).
pub(crate) fn attack_class(world: &crate::World, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> bool {
    let Some(target) = world.unit_classes().by_handle(class) else { return false };
    let Some(u) = crate::world::UnitView::from_world_handle(world, unit) else { return false };
    can_attack_class_in(world, u, target)
}

/// Shared attack test for the simulation and the cursor, with the attack and
/// target classes resolved under the caller's existing world borrow.
pub fn can_attack_class_in(
    world: &crate::World,
    u: crate::world::UnitView<'_>,
    target: &crate::world::UnitClass,
) -> bool {
    let (Some(stats), Some(uclass)) = (u.stats(), u.class_in(world)) else { return false };
    stats.upgrade().fields.mAttack > 0.0
        && !target.fields.mIsFlare
        && world.unit_classes().damage_factor(target.fields.mFamily as i32, uclass.unit_class().fields.mAmmoType) > 0.0
}

/// The ghost belongs to the live registry entry. The target class follows
/// UnitView::of's saved index and store fallback, even across reload.
pub(super) fn rally_targetable(world: &crate::World, id: u32, live: Option<UnitHandle>, seen: bool) -> bool {
    if id == u32::MAX || (!seen && !unit_ghost_seen(world, live)) {
        return false;
    }
    let key = crate::world::unit::UnitKey::SavedOrLegacy(crate::ids::SavedUnitId::new(id));
    let Some((_, unit)) = key.resolve(world) else {
        return false;
    };
    unit.unit
        .mUnitClass
        .and_then(|c| crate::world::ClassView::from_world(world, c))
        .is_some_and(|class| crate::combat::leaves::targetable(&targetable_input(world, None, class)))
}

/// Look up the unit, tile and images in one World, ignoring any retired image IDs.
pub(super) fn unit_ghost_seen(w: &crate::World, unit: Option<UnitHandle>) -> bool {
    let Some(unit) = w.units().get_by_handle(unit) else { return false };
    let Some(tile) = unit.rts.mTile.and_then(|pos| w.map()?.tile_at_pos(pos)) else { return false };
    tile.doppelgangers().iter().any(|&id| w.doppelganger(id).is_some_and(|d| d.base.mUnit.live() == unit.key()))
}

/// `ee_units_host_garrison_rally_load` (EEMSetRallyGoal's garrison): a new load goal the garrison takes when it is
/// valid; its clone (none when not valid).
pub fn garrison_rally_load<H: UhHost + ?Sized>(
    h: &mut H,
    garrison: u32,
    sim_world: &mut crate::World,
) -> Option<GoalId> {
    let load = h.new_load(GOAL_LOAD_GARRISON, garrison, &[], true, sim_world);
    if !h.load_valid(load, sim_world) {
        h.delete_goal(load, sim_world);
        return None;
    }
    h.set_goal(garrison, load, sim_world);
    h.start_unit_action(garrison, OrderAction::GarrisonLoad, sim_world);
    h.goal_clone(load, sim_world)
}

/// `ee_units_host_research_node`: the node's bits (`EE_UNITS_RESEARCH_*`; 0: no node) and kind.
#[cfg(test)]
pub fn research_node<H: ResearchQueries + ?Sized>(h: &mut H, player: PlayerHandle, technology: i32) -> (u8, i32) {
    let Some(node) = h.research_properties(player, technology) else { return (0, 0) };
    let mut bits = EE_UNITS_RESEARCH_FOUND;
    if node.hero {
        bits |= EE_UNITS_RESEARCH_HERO;
    }
    if node.bundeswehr {
        bits |= EE_UNITS_RESEARCH_BUNDESWEHR;
    }
    if node.makes_unit {
        bits |= EE_UNITS_RESEARCH_MAKES_UNIT;
    }
    if node.epoch {
        bits |= EE_UNITS_RESEARCH_EPOCH;
    }
    (bits, node.kind)
}

pub(super) fn ground_transform(point: [f32; 3]) -> [[f32; 4]; 4] {
    let mut transform = ee_base::math::types::GeTransformation::default();
    transform.set_orientation(ee_base::math::transform::RotationOrder::Ypr, std::f32::consts::PI, 0.0, 0.0);
    for (row, coordinate) in transform.m.iter_mut().zip(point) {
        row[3] = coordinate;
    }
    transform.m
}

/// `ee_units_host_hack_create_unit` (the cheat's unit): at the point's ground facing pi, its reload cleared and its
/// power full; the creation sound for the current player.
pub fn hack_create_unit<H: UhHost + ?Sized>(
    h: &mut H,
    unit_type: i32,
    x: f32,
    y: f32,
    player_id: i64,
    sim_world: &mut crate::World,
) {
    let unit = h.create_on_ground(unit_type, player_id as i32, [x, y], sim_world);
    h.finish_placement(Creation::Unit { kind: unit_type, unit }, player_id, sim_world);
}

/// `ee_units_host_hack_create_building` (the cheat's building): at its lower left corner, built; its creation sound
/// for the current player.
pub fn hack_create_building<H: UhHost + ?Sized>(
    h: &mut H,
    unit_type: i32,
    x: i64,
    y: i64,
    player_id: i64,
    complete: impl FnOnce(UnitHandle, &mut crate::World),
    sim_world: &mut crate::World,
) {
    let unit = h.create_building(unit_type, player_id as i32, [x as i32, y as i32], sim_world);
    if let Some(complex) = h.placed_building(unit, sim_world) {
        complete(complex, sim_world);
    }
    h.finish_placement(Creation::Building(unit), player_id, sim_world);
}

#[cfg(not(test))]
pub(crate) mod game {
    use super::*;

    /// Unit helpers, patrol groups and unit utilities.
    pub(crate) struct UhGame<'a>(pub(crate) &'a dyn crate::world::game_hooks::GameWorld);

    impl UhHost for UhGame<'_> {
        fn technology_calamity(
            &mut self,
            player: Option<PlayerHandle>,
            technology: i32,
            sim_world: &crate::World,
        ) -> Option<crate::tech::calamity_class::ClassSnapshot> {
            use crate::units::player::PlayerQuery;
            crate::units::tech_cases::TechnologyCalamity(technology).read(sim_world, Some(player?))?.1
        }

        fn create_on_ground(
            &mut self,
            unit_type: i32,
            player: i32,
            point: [f32; 2],
            sim_world: &mut crate::World,
        ) -> Option<UnitHandle> {
            let class = crate::units::rec::ClassRef::at(unit_type as usize)
                .unwrap_or(crate::units::rec::ClassRef::Handle(None));
            crate::units::uck_dispatch::game::create_on_ground(self.0, class, player, point, sim_world)
        }
        fn pg_new_with_point(
            &mut self,
            player: PlayerHandle,
            at: [i32; 2],
            sim_world: &mut crate::World,
        ) -> PatrolGroupId {
            crate::units::patrol_group::game_new_lone(self.0, player, at, sim_world)
        }
        fn pg_goal_point(
            &mut self,
            player: PlayerHandle,
            goal: Option<GoalId>,
            at: [i32; 2],
            sim_world: &mut crate::World,
        ) {
            crate::units::patrol_group::game_goal_point(self.0, player, goal, at, sim_world)
        }
        fn pg_dereference(&mut self, group: PatrolGroupId, sim_world: &mut crate::World) {
            crate::units::patrol_group::game_dereference(self.0, group, sim_world)
        }
        fn new_load(
            &mut self,
            kind: u8,
            carrier: u32,
            passengers: &[u32],
            arg: bool,
            sim_world: &mut crate::World,
        ) -> GoalId {
            crate::units::goal_calls::load_order(self.0, kind, arg, carrier, passengers, sim_world)
        }
        fn placed_building(&mut self, unit: Option<UnitHandle>, sim_world: &crate::World) -> Option<UnitHandle> {
            UnitQueries { unit, class: None }.inspect_target_for(
                self.0,
                |target| {
                    let part = target.unit()?;
                    part.rts.mTileNode?;
                    target.world.units().key_of_opt(part.unit.mComplexUnit)
                },
                sim_world,
            )
        }
    }
}

#[cfg(test)]
#[path = "uh_body_tests.rs"]
mod tests;
