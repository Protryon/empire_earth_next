//! Unit-class queries and updates shared by creation, movement and combat.
//! Each read is scoped so path, audio and combat callbacks can re-enter the simulation.

use crate::combat::EeCombatElevationIn;
use crate::ids::{ClassId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::units::rec::UnitRef;
use crate::units::uc_body::*;
use crate::units::uc_create::*;
use ee_base::math::types::GeTransformation;
use ee_base::math::um::lrintf;

/// A selectable unit class in the localized order used by the scenario editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScenarioUnitType {
    pub unit_type: i32,
    pub domains: u8,
}

#[derive(Clone, Copy)]
struct ScenarioClass {
    name: i32,
    category: u32,
    selectable: Option<ScenarioUnitType>,
}

/// The editor needs slot order for object filters, registered type order for favorites,
/// and all names (including unselectable classes) for technology labels.
pub struct ScenarioUnitCatalog {
    slots: Vec<Option<ScenarioClass>>,
    registered: Vec<ClassId>,
}

impl ScenarioUnitCatalog {
    /// Own the class facts before localization or other callbacks may reenter the game.
    pub fn snapshot(table: &crate::world::UnitClassTable) -> Self {
        let mut slots = vec![None; table.len()];
        for (id, class) in table.iter() {
            let f = &class.fields;
            slots[id.index()] = Some(ScenarioClass {
                name: f.mNameStringID,
                category: f.mCategory,
                selectable: f
                    .mIsScenarioSelectable
                    .then_some(ScenarioUnitType { unit_type: f.mUnitType as i32, domains: f.mDomains }),
            });
        }
        ScenarioUnitCatalog { slots, registered: table.sorted_types().to_vec() }
    }

    pub fn class_name(&self, slot: i32) -> Option<i32> {
        self.slots.get(usize::try_from(slot).ok()?)?.map(|c| c.name)
    }

    pub fn favorites(&self) -> Vec<ScenarioUnitType> {
        self.registered.iter().filter_map(|id| self.slots.get(id.index())?.as_ref()?.selectable).collect()
    }

    /// Class zero means "any class" even when the table has no slot zero.
    pub fn objects(&self) -> Vec<(ClassId, Option<i32>)> {
        const PROJECTILE: u32 = 9;
        const MISSILE: u32 = 0xc;
        let mut entries = vec![(ClassId::new(0), self.class_name(0))];
        for (index, slot) in self.slots.iter().enumerate().skip(1) {
            let Some(class) = slot else { continue };
            if class.selectable.is_some() && !matches!(class.category, PROJECTILE | MISSILE) {
                entries.push((ClassId::new(index as u16), Some(class.name)));
            }
        }
        entries
    }
}

const GOAL_ATTACK_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalAttackUnit as u8;
#[cfg(test)]
const GOAL_EXPLORE: u8 = crate::unit_ids::EEUnitGoalKind::kGoalExplore as u8;
const GOAL_CAST_CALAMITY: u8 = crate::unit_ids::EEUnitGoalKind::kGoalCastCalamity as u8;
const GOAL_HEAL_UNIT: u8 = crate::unit_ids::EEUnitGoalKind::kGoalHealUnit as u8;
const TERRAIN_DEEP_WATER: i32 = 1;
const TERRAIN_CLIFF: i32 = 9;
const TERRAIN_SPACE: i32 = 12;

/// Geometry read alongside the owning session's combat rules and elevation constants.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct ElevationSite {
    category: u32,
    target_category: u32,
    launcher: (u32, f32),
    own_z: f32,
    target_z: f32,
    high_bonus: f32,
}

impl ElevationSite {
    pub(crate) fn input(
        self,
        has_target: bool,
        combat: &ee_data::generated::rules_gen::CombatRules,
        mut value: impl FnMut(ee_data::world_constants::EEWorldConstant) -> f32,
    ) -> EeCombatElevationIn {
        use ee_data::world_constants::EEWorldConstant as W;
        let (category, own_z) = if combat.elevation_launchers.contains(&(self.category as i32)) {
            self.launcher
        } else {
            (self.category, self.own_z)
        };
        if !has_target
            || !combat.elevation_attackers.contains(&(category as i32))
            || !combat.elevation_targets.contains(&(self.target_category as i32))
        {
            return EeCombatElevationIn::default();
        }
        EeCombatElevationIn {
            applies: 1,
            own_z,
            target_z: self.target_z,
            high_height: value(W::kWorldHighGroundHeight),
            low_height: value(W::kWorldLowGroundHeight),
            high_bonus: self.high_bonus,
            high_factor: value(W::kWorldHighGroundAttackFactor),
            low_factor: value(W::kWorldLowGroundAttackFactor),
        }
    }

    pub(crate) fn read(
        world: &crate::World,
        class: crate::units::rec::ClassRef,
        unit: Option<UnitHandle>,
        target: Option<UnitHandle>,
    ) -> Self {
        let own = crate::units::rec::unit_in(world, unit);
        let other = crate::units::rec::unit_in(world, target);
        let category = |id| world.class(id).map_or(0, |c| c.fields.mCategory);
        Self {
            category: class.resolve(world).map_or(0, |c| c.fields.mCategory),
            target_category: other.and_then(|u| u.unit.mUnitClass).map_or(0, category),
            launcher: own.map_or((0, 0.), |u| (u.complex.mLauncherClass.map_or(0, category), u.complex.mHeight)),
            own_z: own.map_or(0., |u| u.physical_model.location.m[2][3]),
            target_z: other.map_or(0., |u| u.physical_model.location.m[2][3]),
            high_bonus: crate::world::UnitView::from_world_handle(world, unit)
                .and_then(|u| u.player_in(world))
                .map_or(0., |p| p.player().saved.mHighGroundBonus),
        }
    }
}

pub struct VolcanoSite {
    radii: [f32; 2],
    center: [f32; 3],
}

impl VolcanoSite {
    #[cfg(not(test))]
    fn read(world: &crate::World, unit: Option<UnitHandle>) -> Option<Self> {
        use crate::tech::{calamity_class::ClassKey, calamity_update::kind};
        let target = crate::units::unit_queries::UnitQueries { unit, class: None }.resolve(world);
        let view = target.view()?;
        let class = world.calamity_classes.class(ClassKey::Index(kind::VOLCANO as u32))?;
        Some(Self { radii: class.radii, center: super::unit_geom::position(&view) })
    }

    fn candidate(&self, [direction, fraction]: [f32; 2]) -> [f32; 2] {
        use ee_base::math::um::um_cos;
        let angle = direction * std::f32::consts::TAU - std::f32::consts::PI;
        let [min, max] = self.radii;
        let distance = (1.0 - fraction) * min + fraction * max;
        let x = um_cos(angle) * distance + self.center[0];
        let y = um_cos(std::f32::consts::FRAC_PI_2 - angle) * distance + self.center[1];
        [x, y]
    }
}

/// The helicopter priest needs the flight session for every goal and path query.
pub trait PriestPath: UcHost {
    #[cfg(test)]
    fn drop_point(&mut self, unit: Option<UnitHandle>) -> [f32; 3];
    #[cfg(test)]
    fn goal_destination(&mut self, goal: Option<GoalId>, unit: Option<UnitHandle>) -> [f32; 3];
    #[cfg(test)]
    fn priest_destination(&mut self, unit: Option<UnitHandle>, point: &mut [f32; 3]);
    #[cfg(test)]
    fn landing_point(&mut self, unit: Option<UnitHandle>, point: &mut [f32; 3]);
    /// `ee_units_mv_path_toward(unit, from, to, snap)` (`PathToward`'s one call)
    #[cfg(test)]
    fn path_toward(&mut self, unit: Option<UnitHandle>, from: [f32; 3], to: [f32; 3], snap: bool);
    /// `ee_units_uu_aim_point(unit, target, out)` (its UUTL note is the original call's)
    #[cfg(test)]
    fn aim_point(&mut self, unit: Option<UnitHandle>, target: [f32; 3]) -> [f32; 3];
}

/// Resolve container approach tiles and their continents in the same session.
pub trait ContainerHost {
    fn target_continent(&mut self, target: Option<UnitHandle>) -> u64;
    fn scan_approach(&mut self, target: u64, tiles: Vec<[i32; 2]>) -> u64;
    fn surrounding_tiles(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Vec<[i32; 2]>;
}

pub trait UcRestRust {
    #[cfg(test)]
    fn volcano_site(&mut self, unit: Option<UnitHandle>, sim_world: &mut crate::World) -> Option<VolcanoSite>;
    fn missing_volcano(&mut self);
    fn erupt_at(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World);
    #[cfg(test)]
    fn volcano_draw(&mut self) -> f32;
    fn volcano_tile_height(&mut self, tile: [i32; 2], sim_world: &mut crate::World) -> Option<f32>;

    /// `ee_units_uu_block_ring(corners, x, y, w, h, tiles, append, 1)`
    #[cfg(test)]
    fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool);
}

fn location<H: UcHost + ?Sized>(
    s: &mut UnitContext<'_, H>,
    unit: Option<UnitHandle>,
    sim_world: &crate::World,
) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    s.h.read_transform(unit, &mut t.m, sim_world);
    t
}

fn position_of(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

#[cfg(test)]
pub(super) fn explore_altitude<H: UcHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    goal: Option<GoalId>,
    target: &mut [f32; 3],
    sim_world: &mut crate::World,
) {
    if h.goal_type(goal, sim_world) == GOAL_EXPLORE {
        target[2] = h.class_profile(class, sim_world).cruise;
    }
}

pub(super) fn flight_origin(world: &crate::World, unit: Option<UnitHandle>) -> ([f32; 3], Option<GoalId>, u8) {
    let Some(u) = super::rec::unit_in(world, unit) else { return Default::default() };
    let m = &u.physical_model.location.m;
    let goal = super::goal_obj::GoalLink::read(world, u.complex.mGoalState);
    ([m[0][3], m[1][3], m[2][3]], goal.id, goal.record.map_or(0, |g| g.kind))
}

#[derive(Clone, Copy)]
pub(super) enum Helicopter {
    Gunship,
    Priest,
    Transport,
}

enum Approach {
    Aim,
    Heal([f32; 3]),
    Destination { call: super::goal_obj::GoalCall, cast: bool },
}

impl Helicopter {
    /// Capture the aircraft origin and the operation together. Transports
    /// request a destination even for attack and healing orders.
    fn prepare(self, world: &crate::World, unit: Option<UnitHandle>) -> ([f32; 3], Option<GoalId>, Approach) {
        use super::rust_goal::GoalAction;
        let (origin, goal, kind) = flight_origin(world, unit);
        let order = super::goal_obj::GoalRecord::in_world(world, goal);
        let approach = match (self, kind) {
            (Self::Gunship | Self::Priest, GOAL_ATTACK_UNIT) => Approach::Aim,
            (Self::Priest, GOAL_HEAL_UNIT) => {
                Approach::Heal(crate::combat::goal_heal::current_location(order, [0; 3]).map(f32::from_bits))
            }
            _ => Approach::Destination {
                call: order.prepare(goal, GoalAction::Destination).2,
                cast: matches!(self, Self::Priest) && kind == GOAL_CAST_CALAMITY,
            },
        };
        (origin, goal, approach)
    }

    #[cfg(not(test))]
    pub(super) fn approach(
        self,
        h: &mut (impl UcHost + ?Sized),
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        let (origin, goal, approach) = h.map_records(|world| self.prepare(world, unit), sim_world);
        let owner = h.action_owner();
        let target = match approach {
            Approach::Aim => {
                let mut enemy = [0.; 3];
                crate::combat::cg_query::find_drop_location_for(owner, unit, None, &mut enemy, sim_world);
                crate::units::uu_ffi::aim_point_in(owner, unit, enemy, sim_world)
            }
            Approach::Heal(point) => point,
            Approach::Destination { call, cast } => {
                let mut target = call.destination_for(owner, unit, sim_world);
                if cast {
                    crate::units::uu_body::game::priest_destination(owner, unit, &mut target, sim_world);
                }
                target
            }
        };
        super::cls_move_host::RoutePlan::Approach {
            class,
            altitude: super::landing::Altitude::Explore(goal),
            from: origin,
            target,
            snap: false,
        }
        .apply(owner, UnitHandle::opt_u64(unit), sim_world);
    }
}

/// `EEHelicopterPriestPathToGoal(class, unit)`: a path toward the goal's point (an attack's aim point, a cast's
/// priest destination, a heal's location; cruise altitude over an exploration), at its landing point.
pub fn helicopter_priest_path<H: PriestPath + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    Helicopter::Priest.approach(h, class, unit, sim_world);
    #[cfg(test)]
    let (position, target) = {
        let position = position_of(&location(&mut UnitContext { h: &mut *h, class, unit }, unit, sim_world));
        let goal = h.current_goal(unit, sim_world);
        let kind = h.goal_type(goal, sim_world);
        let mut target = [0.; 3];
        if kind == GOAL_ATTACK_UNIT {
            let enemy = h.drop_point(unit);
            target = h.aim_point(unit, enemy);
        } else if kind == GOAL_CAST_CALAMITY {
            target = h.goal_destination(goal, unit);
            h.priest_destination(unit, &mut target);
        } else if kind == GOAL_HEAL_UNIT {
            h.read_goal_location(goal, &mut target, sim_world);
        } else {
            target = h.goal_destination(goal, unit);
        }
        explore_altitude(h, class, goal, &mut target, sim_world);
        h.landing_point(unit, &mut target);
        (position, target)
    };
    #[cfg(test)]
    h.path_toward(unit, position, target, false);
}

fn sight_range(world: &crate::World, unit: Option<UnitHandle>) -> f32 {
    crate::world::UnitView::from_world_handle(world, unit)
        .and_then(|u| Some(u.stats()?.upgrade().fields.mLineOfSight + u.sight()))
        .unwrap_or_default()
}

/// GatherFields returns the held resource, even though the search calls it storage.
#[derive(Default)]
pub(super) struct ResourceOrigin {
    pub class: Option<UnitClassHandle>,
    pub category: u32,
    pub storage: u64,
    pub range: i32,
}

impl ResourceOrigin {
    pub fn read(world: &crate::World, record: &crate::world::Unit, class: Option<&crate::world::UnitClass>) -> Self {
        let goal = super::goal_obj::GoalLink::read(world, record.complex.mGoalState);
        let storage =
            if goal.is_kind(crate::unit_ids::EEUnitGoalKind::kGoalGather) { goal.gather_resource() } else { None };
        Self {
            class: class.map(crate::world::UnitClass::as_handle),
            category: class.map_or(0, |c| c.fields.mCategory),
            storage: UnitHandle::opt_u64(storage),
            range: lrintf(sight_range(world, record.key()) * 5.),
        }
    }

    /// Search the reachable held resource first. Keep its class and range
    /// for a second search around the worker after a miss.
    pub fn centers(&self, unit: Option<UnitHandle>, reachable: bool) -> (u64, Option<u64>) {
        if reachable && self.storage != 0 {
            (self.storage, Some(UnitHandle::opt_u64(unit)))
        } else {
            (UnitHandle::opt_u64(unit), None)
        }
    }
}

/// `EEComplexUnit::UpdateOrbitals()`: each orbital's update.
pub fn update_orbitals<H: UcHost + ?Sized>(h: &mut H, unit: impl Into<UnitRef>, sim_world: &mut crate::World) {
    h.edit_unit(unit, UnitEdit::AdvanceOrbitals, sim_world);
}

/// `BaseAddToTile(unit)` (`add`) / `BaseRemoveFromTile(unit)`: the unit on (off) its tile's list.
#[cfg(test)]
pub fn base_tile<H: crate::units::ucg_ground::TileHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, add: bool) {
    let tile = h.unit_tile(unit);
    if tile != 0 {
        h.tile_membership(tile, UnitHandle::opt_u64(unit), add);
    }
}

/// Releasing a class empties its slot and drops the owned links. Keep the
/// slot count and the unpublished classes for the next load.
fn release_classes(table: &mut crate::world::UnitClassTable) {
    for index in 0..table.len() {
        table.set_slot(crate::ids::ClassId::new(index as u16), None);
    }
}

/// Resolve the current class from the unit in this lifecycle transaction.
/// A missing unit or empty class slot leaves the counters unchanged.
pub(crate) fn unit_removed(world: &mut crate::World, unit: Option<UnitHandle>, now: impl FnOnce() -> i32) {
    let Some(id) = world.units().get_by_handle(unit).and_then(|u| u.unit.mUnitClass) else { return };
    let Some(class) = world.class_mut(id) else { return };
    class.fields.mNumUnits -= 1;
    if class.fields.mNumUnits == 0 {
        class.fields.mLastUnitGoneTime = now();
    }
}

/// `EEComplexUnit::GetInverseMaxVelocity()`: the active group's, or the unit's stats'.
pub(super) fn inverse_max_velocity(world: &crate::World, unit: &crate::world::Unit) -> f32 {
    use crate::units::cu_records::{FloatField, RecordQuery};
    unit.complex
        .mActiveGroup
        .and_then(|id| world.groups().get(id))
        .filter(|g| g.fields.mMovesTogether)
        .map_or_else(|| FloatField::InverseMaxVelocity.resolve(world, unit.key()), |g| g.fields.mInverseSpeed)
}

/// Toggle the high bit under the same borrow as the timer read.
pub fn set_camouflaged<H: UcHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    value: bool,
    sim_world: &mut crate::World,
) {
    h.edit_unit(unit, UnitEdit::Camouflaged(value), sim_world);
}

/// `EruptVolcano(unit)`: an attack on a random point of the volcano calamity's around the unit (statements of the
/// buildings' host).
pub fn erupt_volcano<H: UcHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    use ee_base::math::um::floor;
    let s = UnitContext { h, class, unit };
    #[cfg(not(test))]
    let (site, session) =
        s.h.map_records(|world| (VolcanoSite::read(world, unit), std::sync::Arc::downgrade(&world.shared)), sim_world);
    #[cfg(test)]
    let site = s.h.volcano_site(unit, sim_world);
    let site = site.unwrap_or_else(|| {
        s.h.missing_volcano();
        VolcanoSite { radii: [0.; 2], center: s.h.world_position(unit, sim_world) }
    });
    // Each rejected tile consumes both draws, in the same order as GetRandomLocation.
    let point = loop {
        #[cfg(not(test))]
        let draws = {
            let Some(session) = session.upgrade() else { return false };
            let owner = s.h.action_owner();
            let Some(angle) = owner.draw_after_delivery(&session, sim_world) else { return false };
            let Some(distance) = owner.draw_after_delivery(&session, sim_world) else { return false };
            [angle, distance]
        };
        #[cfg(test)]
        let draws = [s.h.volcano_draw(), s.h.volcano_draw()];
        let [x, y] = site.candidate(draws);
        if let Some(z) = s.h.volcano_tile_height([floor(x), floor(y)], sim_world) {
            break [x, y, z];
        }
    };
    s.h.erupt_at(unit, point, sim_world);
    true
}

/// Gate indices are in display order, not link order. The carrier is
/// immediately before the tail, then the fourth and second pieces precede it.
pub fn gate_parts(world: &crate::World, gate: Option<UnitHandle>) -> [Option<UnitHandle>; 5] {
    let units = world.units();
    let Some(head) = units.get_by_handle(gate) else { return [None, None, gate, None, gate] };
    let tail = crate::units::uu_cases::linked_tail_in(world, head);
    let previous = |u: &crate::world::Unit| u.complex.mPreviousPart.and_then(|id| units.get(id));
    let carrier = previous(tail);
    let fourth = carrier.and_then(previous);
    let second = fourth.and_then(previous);
    [carrier.and_then(|u| u.key()), second.and_then(|u| u.key()), gate, fourth.and_then(|u| u.key()), tail.key()]
}

/// Gates placed by scenario effects may consist of a single piece.
pub fn set_gate_lock(world: &mut crate::World, gate: Option<UnitHandle>, locked: bool) {
    let [_, second, _, fourth, _] = gate_parts(world, gate);
    for part in [gate, second, fourth] {
        if part.is_some() {
            world.units_mut().get_by_handle_mut(part).expect("live gate part").complex.mIsLocked = locked;
        }
    }
}

/// Follow live previous links to the first reachable piece, then visit
/// each piece in link order. A stale link terminates that direction.
pub(super) fn linked_parts(
    world: &crate::World,
    unit: Option<UnitHandle>,
) -> impl Iterator<Item = &crate::world::Unit> {
    let units = world.units();
    let mut head = super::rec::UnitKey::ComplexOf(UnitHandle::opt_u64(unit)).resolve(world).map(|(_, part)| part);
    while let Some(previous) = head.and_then(|p| p.complex.mPreviousPart).and_then(|id| units.get(id)) {
        head = Some(previous);
    }
    std::iter::successors(head, move |p| p.complex.mNextPart.and_then(|id| units.get(id)))
}

#[cfg(test)]
/// `EEGetFirstPart(unit)`: the first of the unit's parts.
pub fn first_part<H: UcHost + ?Sized>(h: &mut H, mut unit: Option<UnitHandle>) -> Option<UnitHandle> {
    loop {
        let previous = h.previous_part(unit);
        if previous.is_none() {
            return unit;
        }
        unit = previous;
    }
}

/// FindHealee passes the unmodified upgrade sight as its range. Only
/// zero uses the fallback sight including the unit's bonus.
#[derive(Clone, Copy)]
pub enum HealingRange {
    FromStats,
    Explicit(f32),
}

impl From<f32> for HealingRange {
    fn from(range: f32) -> Self {
        Self::Explicit(range)
    }
}

impl HealingRange {
    fn resolve(self, world: &crate::World, unit: Option<UnitHandle>) -> f32 {
        use crate::units::cu_records::{FloatField, RecordQuery};
        let range = match self {
            Self::FromStats => FloatField::LineOfSight.resolve(world, unit),
            Self::Explicit(range) => range,
        };
        if range == 0. {
            sight_range(world, unit)
        } else {
            range
        }
    }
}

pub trait HealingSearch {
    fn healing_area(&mut self, unit: Option<UnitHandle>, range: HealingRange, sim_world: &crate::World) -> Vec<u64>;
    fn healing_candidate(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &crate::World,
    ) -> bool;
    fn target_reachable(
        &mut self,
        unit: Option<UnitHandle>,
        other: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool;
}

/// Search from the end of the nearby-unit list. A zero range uses the healer's sight.
pub fn find_target_near<H: HealingSearch + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    range: impl Into<HealingRange>,
    sim_world: &mut crate::World,
) -> Option<Option<UnitHandle>> {
    h.healing_area(unit, range.into(), sim_world).into_iter().rev().map(UnitHandle::from_u64).find(|&candidate| {
        h.healing_candidate(unit, candidate, sim_world) && h.target_reachable(unit, candidate, sim_world)
    })
}

/// `GetContainerContinent(unit, target)`: the continent of the last surrounding tile (asked from the end) that is
/// land, no cliff, and the target's continent when there is a target; else the first tile's.
pub fn container_continent<H: ContainerHost + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
) -> u64 {
    let target_continent = if target.is_some() { h.target_continent(target) } else { 0 };
    let tiles = h.surrounding_tiles(class, unit);
    h.scan_approach(target_continent, tiles)
}

/// Keep the last visited continent even if none of the tiles is usable.
fn choose_approach(target: u64, candidates: impl Iterator<Item = (u64, bool)>) -> u64 {
    let mut last = 0;
    for (continent, usable) in candidates {
        last = continent;
        if usable && (target == 0 || continent == target) {
            break;
        }
    }
    last
}

/// `EEComplexUnit::DistanceSquared3D(point)`: the squared distance from the unit's point.
pub fn distance_3d<H: UcHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    point: [f32; 3],
    sim_world: &crate::World,
) -> f32 {
    let p = position_of(&location(&mut UnitContext { h, class: None, unit }, unit, sim_world));
    let dz = p[2] - point[2];
    let dy = p[1] - point[1];
    let dx = p[0] - point[0];
    dx * dx + dy * dy + dz * dz
}

/// `EEIsTileFree(unit, x, y)`: a map tile that is no cliff, deep water or space, and not on the map's edge.
pub fn tile_free<H: UcHost + ?Sized>(h: &mut H, x: u32, y: u32, sim_world: &crate::World) -> bool {
    h.tile_is_free([x as i32, y as i32], sim_world)
}

pub(super) fn free_terrain(terrain: i32) -> bool {
    !matches!(terrain, TERRAIN_CLIFF | TERRAIN_DEEP_WATER | TERRAIN_SPACE)
}

pub(crate) fn tile_free_in_world(world: &crate::World, [x, y]: [i32; 2]) -> bool {
    super::uc_body::placement_tile(world, [x, y]).is_some_and(|(map, tile)| {
        free_terrain(tile.terrain_type()) && !crate::terrain::ground::is_edge_tile(&map.rts, x, y)
    })
}

#[cfg(test)]
pub trait FacingHost: UcHost {
    fn facing_point(
        &mut self,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        xy: [f32; 2],
        tolerance: bool,
    ) -> bool;
}

#[cfg(test)]
pub fn faces_target<H: FacingHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    tolerance: bool,
    sim_world: &crate::World,
) -> bool {
    let mut s = UnitContext { h, class, unit };
    let owner = s.h.complex_handle(target, sim_world);
    let mut f = [0.0f32; 4];
    if owner.is_some() {
        let p = position_of(&location(&mut s, owner, sim_world));
        f[0] = p[0];
        f[1] = p[1];
    } else {
        let [x, y] = s.h.tile_coords(target, sim_world);
        f[0] = x as f32 + 0.5;
        f[1] = y as f32 + 0.5;
    }
    s.h.facing_point((class, unit), [f[0], f[1]], tolerance)
}

/// `BaseGetSurroundingTiles(unit, tiles, corners, append)`: the ring around the class's footprint at the unit's
/// tile (the list emptied first unless appending).
#[cfg(test)]
pub fn base_surrounding<H: UcHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    tiles: &mut Vec<[i32; 2]>,
    corners: i32,
    append: bool,
    sim_world: &mut crate::World,
) {
    if !append {
        tiles.clear();
    }
    let [x, y] = h.tile_coords(unit, sim_world);
    let size = h.class_profile(class, sim_world).tile_size;
    h.block_ring(corners, [x, y, size, size], tiles, append);
}

fn initial_media(
    u: &mut crate::world::UnitClassUpgrade,
    base: &crate::world::UnitClass,
) -> [(crate::units::upgrade_media::MediaSlot, usize); 7] {
    use crate::units::upgrade_media::MediaSlot;
    let links = &base.links;
    u.links.mButton = links.mButton;
    [
        (MediaSlot::Model, links.mModel.raw()),
        (MediaSlot::AcknowledgeFirst, links.mAcknowledgeSounds[0].raw()),
        (MediaSlot::AcknowledgeSecond, links.mAcknowledgeSounds[1].raw()),
        (MediaSlot::Creation, links.mCreationSound.raw()),
        (MediaSlot::Death, links.mDeathSound.raw()),
        (MediaSlot::SelectionFirst, links.mSelectionSounds[0].raw()),
        (MediaSlot::SelectionSecond, links.mSelectionSounds[1].raw()),
    ]
}

fn reset_stats(
    data: &ee_data::tables::SimulationData,
    u: &mut crate::world::UnitClassUpgrade,
    base: &crate::world::UnitClass,
    projectile: Option<&crate::world::UnitClass>,
) {
    let class = &base.fields;
    crate::units::improve::ee_units_upgrade_set_range(
        &mut u.fields,
        class,
        projectile.map(|p| &p.fields),
        class.mRange,
    );
    crate::units::stats::init(&mut u.fields, class);
    crate::units::improvement::reapply(&mut crate::units::improvement::Record {
        data,
        upgrade: u,
        classes: (Some(base), projectile),
        file: (),
    });
    crate::units::stats::init_finish(&mut u.fields, class);
}

/// A new upgrade is private until registration. Its load counts are zero,
/// so setting media just copies links and cannot call a loader. Existing
/// upgrades, in contrast, must refresh each slot through the host.
pub(super) fn create_upgrade(world: &mut crate::World, id: ClassId) -> u64 {
    let Some(base) = world.class(id) else { return 0 };
    let mut upgrade = crate::world::UnitClassUpgrade::new(Some(id));
    for (slot, value) in initial_media(&mut upgrade, base) {
        upgrade.links.set_media_slot(slot, value as u64);
    }
    let projectile = base.links.mProjectileClass.and_then(|id| world.class(id));
    reset_stats(&world.data, &mut upgrade, base, projectile);
    world.register_upgrade(upgrade).raw_u64()
}

use super::selection::{UpgradeCursor, UpgradeValues};

fn upgrade_values(upgrade: &crate::world::UnitClassUpgrade, base: Option<&crate::world::UnitClass>) -> UpgradeValues {
    let f = &upgrade.fields;
    let unit_type = base.map_or(0, |c| c.fields.mUnitType as i32 as i64);
    UpgradeValues { flight: f.mFlightTime, hit_points: f.mMaxHitPoints, kind: f.mAreaEffectTemplates[0], unit_type }
}

/// Resolve the current upgrade before releasing the borrow for media changes.
pub(super) struct PreparedUpgrade {
    pub(super) before: UpgradeValues,
    pub(super) handle: crate::ids::StatsHandle,
    pub(super) media: Option<[(super::upgrade_media::MediaSlot, usize); 7]>,
}

impl PreparedUpgrade {
    pub(super) fn next(
        world: &mut crate::World,
        player: Option<PlayerHandle>,
        cursor: &mut UpgradeCursor,
    ) -> Option<Self> {
        let slots = world.player_by_handle(player)?.objects.upgrades.as_slice();
        let handle = cursor.advance(world.unit_classes().len(), slots)?;
        let Some((u, classes)) = world.upgrade_and_class_table_mut(handle.raw_u64()) else {
            return Some(PreparedUpgrade { before: UpgradeValues::default(), handle, media: None });
        };
        let base = u.class_id().and_then(|id| classes.get(id));
        let before = upgrade_values(u, base);
        let media = base.map(|class| initial_media(u, class));
        Some(PreparedUpgrade { before, handle, media })
    }

    /// Re-resolve links after media callbacks, including removal of this upgrade.
    pub(super) fn finish(self, world: &mut crate::World) -> UpgradeValues {
        let Some((u, classes, data)) = world.upgrade_with_data_mut(self.handle.raw_u64()) else {
            return UpgradeValues::default();
        };
        let (base, projectile) = u.linked_classes(classes);
        if let Some(base) = base {
            reset_stats(data, u, base, projectile);
        }
        upgrade_values(u, base)
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    use crate::units::eu_more::UnitRecords;
    use crate::units::uc_body::game::Game;

    fn square_footprint(world: &crate::World, objects: (Option<UnitClassHandle>, Option<UnitHandle>)) -> [i32; 4] {
        let [x, y] = crate::units::rec::unit_in(world, objects.1).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
        let size = world.unit_classes().by_handle(objects.0).map_or(0, |c| c.fields.mTileSize);
        [x, y, size, size]
    }

    pub(in crate::units) fn base_ring(
        world: &crate::World,
        objects: (Option<UnitClassHandle>, Option<UnitHandle>),
        corners: i32,
        append: bool,
        tiles: &mut Vec<[i32; 2]>,
    ) {
        if !append {
            tiles.clear();
        }
        crate::units::uu_ffi::block_ring_in(world, corners, square_footprint(world, objects), tiles, append, true);
    }

    impl PriestPath for crate::units::uc_body::game::SessionGame<'_> {}
    impl ContainerHost for crate::units::uu_cases::View<'_> {
        fn target_continent(&mut self, target: Option<UnitHandle>) -> u64 {
            let world = self.0;
            let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, target);
            let tile = crate::astar::continent_grid::TilePoint { x, y };
            crate::ids::AreaHandle::opt_u64(
                crate::units::rec::order_terrain(world).and_then(|manager| manager.continent_at_in(world, tile)),
            )
        }
        fn scan_approach(&mut self, target: u64, tiles: Vec<[i32; 2]>) -> u64 {
            let world = self.0;
            use crate::units::rec::MapSource;
            let Some(manager) = crate::units::rec::order_terrain(world) else {
                return 0;
            };
            let selected = MapSource::Order.select(world).map_or(0, |m| m.as_handle());
            let map = MapSource::Active(selected).select(world);
            let candidates = tiles.into_iter().rev().map(|[x, y]| {
                let continent = manager.continent_at_in(world, crate::astar::continent_grid::TilePoint { x, y });
                let tile = map.and_then(|m| m.tile(x.into(), y.into()));
                let usable = continent.is_some()
                    && tile.is_some_and(|tile| {
                        crate::astar::objects::inspect_continent_in(world, continent, |c| c.category).unwrap_or(0)
                            == crate::game_ids::EEAIContinentCategory::kContinentCategoryLand as u8
                            && tile.terrain_type() != TERRAIN_CLIFF
                    });
                (crate::ids::AreaHandle::opt_u64(continent), usable)
            });
            choose_approach(target, candidates)
        }
        fn surrounding_tiles(&mut self, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) -> Vec<[i32; 2]> {
            let mut tiles = Vec::new();
            crate::units::ucn_noted::surrounding_tiles_in(
                self.0,
                (class, UnitHandle::opt_u64(unit)),
                &mut tiles,
                1,
                false,
            );
            tiles
        }
    }

    impl HealingSearch for crate::units::uc_body::game::SessionGame<'_> {
        fn healing_area(
            &mut self,
            unit: Option<UnitHandle>,
            range: HealingRange,
            sim_world: &crate::World,
        ) -> Vec<u64> {
            self.map_records(
                |world| {
                    let range = range.resolve(world, unit);
                    let at = crate::units::unit_geom::position_of_in(world, unit);
                    crate::units::uu_ffi::units_near_in(world, at, range)
                },
                sim_world,
            )
        }
        fn healing_candidate(
            &mut self,
            unit: Option<UnitHandle>,
            other: Option<UnitHandle>,
            sim_world: &crate::World,
        ) -> bool {
            crate::units::uu_fill::game::ee_units_lf_can_heal(self.records.owner, unit, other, sim_world) != 0
        }
        fn target_reachable(
            &mut self,
            unit: Option<UnitHandle>,
            other: Option<UnitHandle>,
            sim_world: &mut crate::World,
        ) -> bool {
            crate::combat::cg_query::can_reach_unit(self.records.owner, unit, other, sim_world)
        }
    }
    impl UcRestRust for crate::units::uc_body::game::SessionGame<'_> {
        fn missing_volcano(&mut self) {
            ee_base::error::verify(
                "EEUnitClass.cpp",
                261,
                "EECalamityManager::Instance()->FindCalamityClass(keectVolcano, theVolcanoClass)",
            );
        }
        fn erupt_at(&mut self, unit: Option<UnitHandle>, point: [f32; 3], sim_world: &mut crate::World) {
            crate::units::uc_host_fwd::erupt_at(self.records.owner, unit, point, sim_world);
        }

        fn volcano_tile_height(&mut self, [x, y]: [i32; 2], sim_world: &mut crate::World) -> Option<f32> {
            self.records.records(
                |world| {
                    crate::units::rec::MapSource::Active(0)
                        .select(world)?
                        .tile(i64::from(x as u32), i64::from(y as u32))
                        .map(|t| t.height())
                },
                sim_world,
            )
        }
    }

    pub(crate) fn erupt_volcano(
        owner: &dyn crate::world::game_hooks::GameWorld,
        class: Option<UnitClassHandle>,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) -> bool {
        super::erupt_volcano(&mut Game::for_owner(owner), class, unit, sim_world)
    }
    pub fn distance_3d(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        point: [f32; 3],
        sim_world: &crate::World,
    ) -> f32 {
        super::distance_3d(&mut Game::for_owner(owner), unit, point, sim_world)
    }
    /// Clear pooled unit references and scripts before retiring class media.
    pub fn release_unit_database(world: &mut crate::World) {
        world.units_mut().clear_pooled_holders();
        crate::units::script::delete_all(&mut world.scripts);
        super::release_classes(world.unit_classes_mut());
    }
}

#[cfg(test)]
#[path = "uc_rest_tests.rs"]
pub(crate) mod tests;
