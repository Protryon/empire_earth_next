//! A unit as the building goals see it.

use super::*;

/// A unit's fields the build/repair goal reads (the complex unit's own only for
/// a complex unit).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EeUnitsBuildUnit {
    /// `complex_unit`, `unit_class`, `player`; the first of the complex unit's linked parts (`previous_part`
    /// walked), its `next_part`
    pub complex: Option<UnitHandle>,
    pub unit_class: Option<UnitClassHandle>,
    pub player: Option<PlayerHandle>,
    pub first: Option<UnitHandle>,
    pub next: Option<UnitHandle>,
    /// the class's type, tile size, category; `gUnitClassTable[type]`'s technology (`kTechNone` without one)
    pub unit_type: ClassId,
    pub set_roles: Option<ee_data::unit_roles::Roles>,
    pub tile_size: i32,
    pub category: EEUnitCategory,
    pub table_technology: Option<TechnologyId>,
    /// `hit_points`, `mStats->mMaxHitPoints`, `num_builders`, the tile, the command's type (0: none)
    pub hit_points: i32,
    pub max_hit_points: i32,
    pub builders: i32,
    pub tile_x: i32,
    pub tile_y: i32,
    pub command: EEUnitActionID,
    /// `mStats->mRepairRate`, `mStats->mWorkRate`, `mStats->mBuildTimeScale`, `GetLineOfSight()`, the physical
    /// model's location
    pub repair_rate: i32,
    pub work_rate: i32,
    pub build_time_scale: f32,
    pub line_of_sight: f32,
    pub location: [f32; 3],
    /// `is_built`, `tile_node`, `tile`, `is_valid`, `is_paid_for`, `IsFoundation()`
    pub built: bool,
    pub tile_node: bool,
    pub tile: bool,
    pub valid: bool,
    pub paid_for: bool,
    pub foundation: bool,
    /// the class's `is_wall`, `is_tower`, `IsDropSite()`
    pub wall: bool,
    pub tower: bool,
    pub drop_site: bool,
    /// the player's `instant_build`, `IsHuman()`, `computer_player != NULL`; the unit's `has_shift_queued_build`
    pub instant_build: bool,
    pub human: bool,
    pub computer: bool,
    pub shift_queued_build: bool,
    /// the gather goal's: `resource_type`, `resource_amount`, `mStats->mCarryAmount`, the class's `family` and
    /// `is_tree`, the complex unit's `mStats->mMaxVelocity > 0`, `is_disabled`
    pub resource_type: ResourceType,
    pub resource_amount: i32,
    pub carry_amount: i32,
    pub family: FamilyId,
    pub is_tree: bool,
    pub moving: bool,
    pub disabled: bool,
    /// the class's `IsLandBuilding()` (round 22: the world searches)
    pub land_building: bool,
    /// the complex unit's `animation` (the gathering)
    pub animation: i32,
}

impl EeUnitsBuildUnit {
    pub(in crate::units) fn has_role(&self, role: ee_data::unit_roles::Role) -> bool {
        role.is_of(self.set_roles, self.unit_type, Some(self.category))
    }
}

/// Resolve linked fields under the same borrow as the unit. No host calls or
/// independent arena lookups may run inside the read.
pub(super) fn read_unit_for<R>(
    owner: &dyn crate::world::game_hooks::GameWorld,
    unit: UnitHandle,
    f: impl FnOnce(&crate::World, &crate::world::UnitView<'_>) -> R,
    sim_world: &crate::World,
) -> R {
    super::super::unit_geom::geometry_for(owner, unit, |world, view| Some(f(world, view)), sim_world)
        .expect("a unit handle")
}

pub(super) fn same_player_in(world: &crate::World, u: &crate::world::UnitView, other: Option<UnitHandle>) -> bool {
    let other = crate::world::UnitView::from_world_handle(world, other).expect("a unit handle");
    u.player_in(world).map(|p| p.key()) == other.player_in(world).map(|p| p.key())
}

/// The unit's class's kinds: 1 a transport, 2 an airplane (`EEUnitClassOfKind`, by its category)
pub(super) fn transport_kind(class: Option<&crate::world::view::ClassView>) -> i64 {
    use crate::units::kinds::{class_kinds_of, ClassKinds};
    let kinds = class.map_or(ClassKinds::NONE, |c| class_kinds_of(c.category()));
    i64::from(kinds.is(ClassKinds::TRANSPORT)) | i64::from(kinds.is(ClassKinds::AIRPLANE)) << 1
}

/// `inUnit->mPlayer->IsHuman()` (a virtual: the unit utilities' host)
pub(in crate::units) fn player_human_in(world: &crate::World, u: &crate::world::UnitView) -> bool {
    u.player_in(world).is_some_and(|p| world.player_by_handle(p.key()).is_some_and(crate::world::Player::is_human))
}

/// The squared 2D distance of the complex unit's location to a point, x first (`DistanceSquared2D`)
pub(super) fn distance_squared_2d(world: &crate::World, u: &crate::world::UnitView, x: f32, y: f32) -> f32 {
    let l = u.location_in(world);
    (l[0] - x) * (l[0] - x) + (l[1] - y) * (l[1] - y)
}

/// The class's `inner_collision_sphere`
pub(super) fn inner_sphere(world: &crate::World, u: &crate::world::UnitView) -> f32 {
    u.class_in(world).map_or(0.0, |c| c.unit_class().fields.inner_collision_sphere)
}

/// `EEUnitClass::IsDropSite()`
pub(crate) fn class_drop_site(c: &crate::world::view::ClassView) -> bool {
    let t = c.unit_type();
    let resource = c.unit_class().fields.resource_type;
    t == known::unit::X_MECH_ZEUS_PROTOTYPE
        || c.land_building()
            && t != known::unit::B_FARM
            && t != known::unit::B_DOCK
            && t != known::unit::B_NAVY_YARD
            && (ResourceType::ANY..=ResourceType::IRON).contains(&resource)
}

fn first_part<'a>(
    world: &'a crate::World,
    mut first: Option<crate::world::UnitView<'a>>,
) -> Option<crate::world::UnitView<'a>> {
    while let Some(p) = first.and_then(|v| crate::world::UnitView::from_world_id(world, v.previous_part_id()?)) {
        first = Some(p);
    }
    first
}

pub(in crate::units) fn work_outer_in<'a>(
    world: &'a crate::World,
    target: &crate::world::UnitView<'a>,
) -> Option<crate::world::UnitView<'a>> {
    let complex = target.complex_unit_in(world)?;
    Some(first_part(world, complex.complex_unit_in(world)).unwrap_or(complex))
}

pub(in crate::units) fn work_site_in(world: &crate::World, target: &crate::world::UnitView) -> WorkSite {
    let Some(outer) = work_outer_in(world, target) else { return WorkSite::default() };
    let max_hit_points = outer.stats().map_or(0, |stats| stats.upgrade().fields.max_hit_points as i32);
    let can_work = (outer.hit_points() as i32) < max_hit_points && !world.in_cinematic();
    WorkSite { outer: Some(outer.key()), max_hit_points, can_work }
}

pub(in crate::units) fn building_technology_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    class: &crate::world::UnitClass,
) -> Option<TechnologyId> {
    let player = world.player_by_handle(player);
    world.unit_classes().at(class.fields.unit_type.index()).and_then(|t| world.technology_of(player, t))
}

pub(in crate::units) fn building_node_in(
    world: &crate::World,
    player: Option<PlayerHandle>,
    technology: TechnologyId,
) -> Option<crate::ids::TechNodeId> {
    world
        .player_by_handle(player)
        .and_then(|p| p.objects.technologies)
        .and_then(|id| world.tech().tree_get(id, technology))
}

pub(in crate::units) fn build_unit_in(
    world: &crate::World,
    u: &crate::world::UnitView,
    basic: bool,
) -> EeUnitsBuildUnit {
    let mut f = EeUnitsBuildUnit::default();
    let class = u.class_in(world);
    let player = u.player_in(world);
    f.complex = u.complex_key_in(world);
    f.unit_class = class.map(|c| c.handle());
    f.player = player.map(|p| p.key());
    f.table_technology = Some(TechnologyId::of_epoch(0));
    if let Some(c) = class {
        f.unit_type = c.unit_type();
        f.set_roles = c.unit_class().fields.set_roles;
        f.tile_size = c.tile_size() as i32;
        f.category = c.category();
        f.table_technology = building_technology_in(world, f.player, c.unit_class());
    }
    let (x, y) = u.tile_or_far();
    f.tile_x = x as i32;
    f.tile_y = y as i32;
    if basic {
        return f;
    }
    let complex = u.complex_unit_in(world);
    f.first = first_part(world, complex).map(|v| v.key());
    f.hit_points = u.hit_points() as i32;
    if let Some(s) = u.stats() {
        let sf = &s.upgrade().fields;
        f.max_hit_points = sf.max_hit_points as i32;
        f.repair_rate = sf.repair_rate as i32;
        f.work_rate = sf.work_rate as i32;
        f.build_time_scale = sf.build_time_scale;
        f.carry_amount = sf.carry_amount as i32;
    }
    f.tile_node = u.has_tile_node();
    f.tile = u.tile_in(world).is_some();
    f.valid = u.valid();
    if let Some(c) = class {
        f.wall = c.wall();
        f.tower = c.unit_class().fields.is_tower;
        f.drop_site = class_drop_site(&c);
        f.land_building = c.land_building();
        f.family = c.family();
        f.is_tree = c.tree();
    }
    if let Some(p) = player {
        f.human = world.player_by_handle(p.key()).is_some_and(crate::world::Player::is_human);
        f.instant_build = p.player().fields.instant_build;
        f.computer = p.has_computer_player();
    }
    if u.is_complex() {
        let c = u.complex_fields();
        f.foundation = c.is_foundation;
        f.animation = c.animation as i32;
        f.next = u.next_part_id().and_then(|id| world.units().key_of(id));
        f.builders = c.num_builders as i32;
        f.command = u.command_type();
        // `GetLineOfSight()`: the stats' line of sight and the unit's own
        f.line_of_sight = unit_line_of_sight(u);
        f.location = u.location();
        f.built = u.is_built();
        f.paid_for = c.is_paid_for;
        f.shift_queued_build = c.has_shift_queued_build;
        f.disabled = c.is_disabled;
    }
    f.resource_type = u.resource_type();
    f.resource_amount = u.resource_amount() as i32;
    f.moving = complex.and_then(|c| c.stats()).is_some_and(|s| s.upgrade().fields.max_velocity > 0.0);
    f
}
