//! Unit-class queries and updates shared by creation, movement and combat.
//! Each read is scoped so path, audio and combat callbacks can re-enter the simulation.

use crate::combat::captured::FormulaTrace;
use crate::combat::EeCombatElevationIn;
use crate::ids::ClassId;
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
const GOAL_GATHER: u8 = crate::unit_ids::EEUnitGoalKind::kGoalGather as u8;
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

    pub(crate) fn read(world: &crate::World, class: crate::units::rec::ClassRef, unit: u64, target: u64) -> Self {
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

/// The source can be missing, but even the fallback path still draws from the session.
pub struct VolcanoSite {
    pub site: Option<([f32; 2], [f32; 3])>,
    pub random: std::sync::Arc<ee_base::random::RandomStream>,
}

/// The helicopter priest needs the flight session for every goal and path query.
pub trait PriestPath: UcHost {
    fn priest_height(&mut self, objects: (u64, u64), point: [f32; 3]) -> f32;
    fn drop_point(&mut self, unit: u64) -> [f32; 3];
    fn goal_destination(&mut self, goal: u64, unit: u64) -> [f32; 3];
    fn priest_destination(&mut self, unit: u64, point: &mut [f32; 3]);
    fn landing_point(&mut self, unit: u64, point: &mut [f32; 3]);
    /// `ee_units_mv_path_toward(unit, from, to, snap)` (`PathToward`'s one call)
    fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool);
    /// `ee_units_uu_aim_point(unit, target, out)` (its UUTL note is the original call's)
    fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3];
}

/// Resolve container approach tiles and their continents in the same session.
pub trait ContainerHost: UcHost {
    fn target_continent(&mut self, target: u64) -> u64;
    fn scan_approach(&mut self, target: u64, tiles: Vec<[i32; 2]>) -> u64;
    fn surrounding_tiles(&mut self, class: u64, unit: u64) -> Vec<[i32; 2]>;
}

/// Resolve the current gather goal and check its storage in the same session.
pub trait GatherStorage: UcHost + UcRestRust {
    fn gathering_storage(&mut self, goal: u64) -> u64;
    fn accessible_storage(&mut self, storage: u64, unit: u64) -> bool;
}

pub trait UcRestRust {
    fn elevation_input(
        &mut self,
        class: crate::units::rec::ClassRef,
        unit: u64,
        target: u64,
    ) -> (EeCombatElevationIn, FormulaTrace);
    fn capture_elevation(&mut self, trace: FormulaTrace, input: &EeCombatElevationIn) -> f32;
    fn sound_height(&mut self, unit: u64) -> f32;
    fn sound_source(&mut self, unit: u64) -> (u64, std::sync::Arc<crate::units::audio::Sounds>);
    fn sample_volume(&mut self, catalog: &crate::units::audio::Sounds, sound: u64) -> f32 {
        catalog.volume(sound)
    }
    fn spatial_sound(&mut self, volume: f32, point: [f32; 3]) -> [f32; 3];
    fn doppler_pitch(&mut self, unit: u64, volume: f32, pitch: &mut f32);

    fn sight_range(&mut self, unit: u64) -> f32;
    fn volcano_site(&mut self, unit: u64) -> VolcanoSite;
    fn missing_volcano(&mut self);
    fn erupt_at(&mut self, unit: u64, point: [f32; 3]);
    fn volcano_draw(&mut self, stream: &ee_base::random::RandomStream) -> f32 {
        stream.generate()
    }
    fn volcano_tile_height(&mut self, tile: [i32; 2]) -> Option<f32>;

    /// `ee_units_uu_units_near(center, radius, units)`: the units
    fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64>;
    /// `ee_units_uu_block_ring(corners, x, y, w, h, tiles, append, 1)`
    #[cfg(test)]
    fn block_ring(&mut self, corners: i32, ring: [i32; 4], tiles: &mut Vec<[i32; 2]>, append: bool);
}

fn location<H: UcHost + ?Sized>(s: &mut UnitContext<'_, H>, unit: u64) -> GeTransformation {
    let mut t = GeTransformation::IDENTITY;
    s.h.read_transform(unit, &mut t.m);
    t
}

fn position_of(t: &GeTransformation) -> [f32; 3] {
    [t.m[0][3], t.m[1][3], t.m[2][3]]
}

/// `EEHelicopterPriestPathToGoal(class, unit)`: a path toward the goal's point (an attack's aim point, a cast's
/// priest destination, a heal's location; cruise altitude over an exploration), at its landing point.
pub fn helicopter_priest_path<H: PriestPath + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut s = UnitContext { h: &mut *h, class, unit };
    let position = position_of(&location(&mut s, unit));
    let goal = s.h.current_goal(s.unit);
    let mut target = [0.0f32; 3];
    let kind = s.h.goal_type(goal);
    if kind == GOAL_ATTACK_UNIT {
        let enemy = s.h.drop_point(unit);
        target = h.aim_point(unit, enemy);
    } else if kind == GOAL_CAST_CALAMITY {
        target = s.h.goal_destination(goal, unit);
        s.h.priest_destination(unit, &mut target);
    } else if kind == GOAL_HEAL_UNIT {
        s.h.read_goal_location(goal, &mut target);
    } else {
        target = s.h.goal_destination(goal, unit);
    }
    if h.goal_type(goal) == GOAL_EXPLORE {
        target[2] = h.class_profile(class).cruise;
    }
    h.landing_point(unit, &mut target);
    h.path_toward(unit, position, target, false);
}

/// `HelicopterPriestUnitCreated(unit)`: a new helicopter priest at its height over its point.
pub fn helicopter_priest_created<H: PriestPath + ?Sized>(h: &mut H, class: u64, unit: u64) {
    let mut t = location(&mut UnitContext { h: &mut *h, class, unit }, unit);
    base_unit_created(&mut *h, class, unit);
    let z = h.priest_height((class, unit), position_of(&t));
    t.m[2][3] = z;
    h.apply_transform(unit, &t.m);
    h.edit_unit(unit, UnitEdit::Height(z));
}

/// Search within five lines of sight, trying reachable gather storage before the unit itself.
/// The caller supplies the search with its borrowed exclusion list.
pub fn find_next_resource<H: GatherStorage + ?Sized>(
    h: &mut H,
    _class: u64,
    unit: u64,
    mut search: impl FnMut(u64, i32) -> u64,
) -> u64 {
    let goal = h.current_goal(unit);
    let range = lrintf(h.sight_range(unit) * 5.);
    if goal != 0 && h.goal_type(goal) == GOAL_GATHER {
        let storage = h.gathering_storage(goal);
        if storage != 0 && h.accessible_storage(storage, unit) {
            let found = search(storage, range);
            if found != 0 {
                return found;
            }
        }
    }
    search(unit, range)
}

/// `GetElevationFactor(unit, target)`: the attack's high or low ground factor (the rules' attacker, launcher and
/// target categories; the launcher's height for a launched shot).
pub fn elevation_factor<H: UcHost + UcRestRust + ?Sized>(h: &mut H, class: u64, unit: u64, target: u64) -> f32 {
    let (input, trace) = h.elevation_input(class.into(), unit, target);
    h.capture_elevation(trace, &input)
}

/// The sound parameters' outs (`float* outVolume, float* outPan, float* outPitch`)
pub struct SoundOuts<'a> {
    pub volume: &'a mut f32,
    pub pan: &'a mut f32,
    pub pitch: &'a mut f32,
}

/// Complex units use model coordinates. Simple units use the corner of their tile.
pub fn base_sound<H: UcHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    sound: u64,
    outs: &mut SoundOuts<'_>,
) {
    let (owner, catalog) = h.sound_source(unit);
    let point = if owner != 0 {
        position_of(&location(&mut UnitContext { h, class, unit: 0 }, owner))
    } else {
        let [x, y] = h.tile_coords(unit);
        [x as f32, y as f32, h.sound_height(unit)]
    };
    let volume = if sound != 0 { h.sample_volume(&catalog, sound) } else { 1.0 };
    [*outs.volume, *outs.pan, *outs.pitch] = h.spatial_sound(volume, point);
}

pub fn land_priest_sound<H: UnitActionHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    sound: u64,
    outs: &mut SoundOuts<'_>,
) {
    base_sound(h, class, unit, sound, outs);
    let owner = h.complex_handle(unit);
    if owner != 0 && !h.seen_by_current(owner) {
        *outs.volume = 0.;
    }
}

pub fn moving_sound<H: UcHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    sound: u64,
    outs: &mut SoundOuts<'_>,
) {
    base_sound(h, class, unit, sound, outs);
    h.doppler_pitch(unit, *outs.volume, outs.pitch);
}

pub fn helicopter_priest_sound<H: UnitActionHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    sound: u64,
    outs: &mut SoundOuts<'_>,
) {
    moving_sound(h, class, unit, sound, outs);
    if h.has_tile_node(unit) {
        let owner = h.complex_handle(unit);
        if !h.seen_by_current(owner) {
            *outs.volume = 0.;
        }
    }
}

/// `EEComplexUnit::UpdateOrbitals()`: each orbital's update.
pub fn update_orbitals<H: UcHost + ?Sized>(h: &mut H, unit: u64) {
    h.edit_unit(unit, UnitEdit::AdvanceOrbitals);
}

/// `BaseAddToTile(unit)` (`add`) / `BaseRemoveFromTile(unit)`: the unit on (off) its tile's list.
#[cfg(test)]
pub fn base_tile<H: crate::units::ucg_ground::TileHost + ?Sized>(h: &mut H, unit: u64, add: bool) {
    let tile = h.unit_tile(unit);
    if tile != 0 {
        h.tile_membership(tile, unit, add);
    }
}

/// Releasing a class empties its slot and drops the owned links. Keep the
/// slot count and the unpublished classes for the next load.
fn release_classes(table: &mut crate::world::UnitClassTable) {
    for index in 0..table.len() {
        table.set_slot(crate::ids::ClassId::new(index as u16), 0);
    }
}

/// Resolve the current class from the unit in this lifecycle transaction.
/// A missing unit or empty class slot leaves the counters unchanged.
pub(crate) fn unit_removed(world: &mut crate::World, unit: u64, now: impl FnOnce() -> i32) {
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
        .map_or_else(|| FloatField::InverseMaxVelocity.resolve(world, unit.as_handle()), |g| g.fields.mInverseSpeed)
}

/// Toggle the high bit under the same borrow as the timer read.
pub fn set_camouflaged<H: UcHost + ?Sized>(h: &mut H, unit: u64, value: bool) {
    h.edit_unit(unit, UnitEdit::Camouflaged(value));
}

/// `EruptVolcano(unit)`: an attack on a random point of the volcano calamity's around the unit (statements of the
/// buildings' host).
pub fn erupt_volcano<H: UcHost + UcRestRust + ?Sized>(h: &mut H, class: u64, unit: u64) -> bool {
    use ee_base::math::um::{floor, um_cos};
    let s = UnitContext { h, class, unit };
    let VolcanoSite { site, random } = s.h.volcano_site(unit);
    let ([min, max], center) = site.unwrap_or_else(|| {
        s.h.missing_volcano();
        ([0.; 2], s.h.world_position(unit))
    });
    // Each rejected tile consumes both draws, in the same order as GetRandomLocation.
    let point = loop {
        let angle = s.h.volcano_draw(&random) * std::f32::consts::TAU - std::f32::consts::PI;
        let fraction = s.h.volcano_draw(&random);
        let distance = (1.0 - fraction) * min + fraction * max;
        let x = um_cos(angle) * distance + center[0];
        let y = um_cos(std::f32::consts::FRAC_PI_2 - angle) * distance + center[1];
        if let Some(z) = s.h.volcano_tile_height([floor(x), floor(y)]) {
            break [x, y, z];
        }
    };
    s.h.erupt_at(unit, point);
    true
}

/// Gate indices are in display order, not link order. The carrier is
/// immediately before the tail, then the fourth and second pieces precede it.
pub fn gate_parts(world: &crate::World, gate: u64) -> [u64; 5] {
    let units = world.units();
    let Some(head) = units.get_by_handle(gate) else { return [0, 0, gate, 0, gate] };
    let tail = crate::units::uu_cases::linked_tail_in(world, head);
    let previous = |u: &crate::world::Unit| u.complex.mPreviousPart.and_then(|id| units.get(id));
    let carrier = previous(tail);
    let fourth = carrier.and_then(previous);
    let second = fourth.and_then(previous);
    [
        carrier.map_or(0, |u| u.as_handle()),
        second.map_or(0, |u| u.as_handle()),
        gate,
        fourth.map_or(0, |u| u.as_handle()),
        tail.as_handle(),
    ]
}

/// Gates placed by scenario effects may consist of a single piece.
pub fn set_gate_lock(world: &mut crate::World, gate: u64, locked: bool) {
    let [_, second, _, fourth, _] = gate_parts(world, gate);
    for part in [gate, second, fourth] {
        if part != 0 {
            world.units_mut().get_by_handle_mut(part).expect("live gate part").complex.mIsLocked = locked;
        }
    }
}

/// Follow live previous links to the first reachable piece, then visit
/// each piece in link order. A stale link terminates that direction.
pub(super) fn linked_parts(world: &crate::World, unit: u64) -> impl Iterator<Item = &crate::world::Unit> {
    let units = world.units();
    let mut head = super::rec::UnitKey::ComplexOf(unit).resolve(world).map(|(_, part)| part);
    while let Some(previous) = head.and_then(|p| p.complex.mPreviousPart).and_then(|id| units.get(id)) {
        head = Some(previous);
    }
    std::iter::successors(head, move |p| p.complex.mNextPart.and_then(|id| units.get(id)))
}

#[cfg(test)]
/// `EEGetFirstPart(unit)`: the first of the unit's parts.
pub fn first_part<H: UcHost + ?Sized>(h: &mut H, mut unit: u64) -> u64 {
    loop {
        let previous = h.previous_part(unit);
        if previous == 0 {
            return unit;
        }
        unit = previous;
    }
}

pub trait HealingSearch: UcHost + UcRestRust {
    fn healing_candidate(&mut self, unit: u64, other: u64) -> bool;
    fn target_reachable(&mut self, unit: u64, other: u64) -> bool;
}

/// Search from the end of the nearby-unit list. A zero range uses the healer's sight.
pub fn find_target_near<H: HealingSearch + ?Sized>(h: &mut H, unit: u64, range: f32) -> Option<u64> {
    let range = if range == 0.0 { h.sight_range(unit) } else { range };
    let position = h.world_position(unit);
    h.units_near(position, range)
        .into_iter()
        .rev()
        .find(|&candidate| h.healing_candidate(unit, candidate) && h.target_reachable(unit, candidate))
}

/// `GetContainerContinent(unit, target)`: the continent of the last surrounding tile (asked from the end) that is
/// land, no cliff, and the target's continent when there is a target; else the first tile's.
pub fn container_continent<H: ContainerHost + ?Sized>(h: &mut H, class: u64, unit: u64, target: u64) -> u64 {
    let target_continent = if target != 0 { h.target_continent(target) } else { 0 };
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
pub fn distance_3d<H: UcHost + ?Sized>(h: &mut H, unit: u64, point: [f32; 3]) -> f32 {
    let p = position_of(&location(&mut UnitContext { h, class: 0, unit }, unit));
    let dz = p[2] - point[2];
    let dy = p[1] - point[1];
    let dx = p[0] - point[0];
    dx * dx + dy * dy + dz * dz
}

/// `EEIsTileFree(unit, x, y)`: a map tile that is no cliff, deep water or space, and not on the map's edge.
pub fn tile_free<H: UcHost + ?Sized>(h: &mut H, x: u32, y: u32) -> bool {
    let xy = [x as i32, y as i32];
    let tile = h.tile_at(xy);
    tile != 0 && free_terrain(h.ground_type(tile)) && !h.on_map_edge(xy)
}

fn free_terrain(terrain: i32) -> bool {
    !matches!(terrain, TERRAIN_CLIFF | TERRAIN_DEEP_WATER | TERRAIN_SPACE)
}

/// As in `UcHost::tile_at`, a published map selects the active map by handle.
/// Without a publication, read the installed map.
pub(crate) fn tile_free_in_world(world: &crate::World, [x, y]: [i32; 2]) -> bool {
    use super::rec::MapSource;
    let handle = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
    let Some(map) = MapSource::Active(handle).select(world) else { return false };
    map.tile(x.into(), y.into()).is_some_and(|t| free_terrain(t.terrain_type()))
        && !crate::terrain::ground::is_edge_tile(&map.rts, x, y)
}

pub trait FacingHost: UcHost {
    fn facing_point(&mut self, objects: (u64, u64), xy: [f32; 2], tolerance: bool) -> bool;
}

#[cfg(not(test))]
impl FacingHost for crate::units::uc_body::game::SessionGame<'_> {
    fn facing_point(&mut self, (class, unit): (u64, u64), [x, y]: [f32; 2], tolerance: bool) -> bool {
        crate::units::ucn_noted::faces_point(self.records.owner, self.capture, class, unit, x, y, tolerance)
    }
}

/// FacesPoint toward the target, using the tile centre for a simple unit.
pub fn faces_target<H: FacingHost + UcRestRust + ?Sized>(
    h: &mut H,
    class: u64,
    unit: u64,
    target: u64,
    tolerance: bool,
) -> bool {
    let mut s = UnitContext { h, class, unit };
    let owner = s.h.complex_handle(target);
    let mut f = [0.0f32; 4];
    if owner != 0 {
        let p = position_of(&location(&mut s, owner));
        f[0] = p[0];
        f[1] = p[1];
    } else {
        let [x, y] = s.h.tile_coords(target);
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
    class: u64,
    unit: u64,
    tiles: &mut Vec<[i32; 2]>,
    corners: i32,
    append: bool,
) {
    if !append {
        tiles.clear();
    }
    let [x, y] = h.tile_coords(unit);
    let size = h.class_profile(class).tile_size;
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
    world.register_upgrade(upgrade)
}

use super::player::PlayerMutation;
use super::selection::{UpgradeCursor, UpgradeValues};

fn upgrade_values(upgrade: &crate::world::UnitClassUpgrade, base: Option<&crate::world::UnitClass>) -> UpgradeValues {
    let f = &upgrade.fields;
    let unit_type = base.map_or(0, |c| c.fields.mUnitType as i32 as i64);
    UpgradeValues { flight: f.mFlightTime, hit_points: f.mMaxHitPoints, kind: f.mAreaEffectTemplates[0], unit_type }
}

struct PrepareUpgrade<'a> {
    player: u64,
    cursor: &'a mut UpgradeCursor,
}
struct PreparedUpgrade {
    before: UpgradeValues,
    handle: crate::ids::StatsHandle,
    media: Option<[(super::upgrade_media::MediaSlot, usize); 7]>,
}

impl PlayerMutation for PrepareUpgrade<'_> {
    type Output = Option<PreparedUpgrade>;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let slots = world.player_by_handle(self.player)?.objects.upgrades.as_slice();
        let handle = self.cursor.advance(world.unit_classes().len(), slots)?;
        let Some((u, classes)) = world.upgrade_and_class_table_mut(handle.raw_u64()) else {
            return Some(PreparedUpgrade { before: UpgradeValues::default(), handle, media: None });
        };
        let base = u.class_id().and_then(|id| classes.get(id));
        let before = upgrade_values(u, base);
        let media = base.map(|class| initial_media(u, class));
        Some(PreparedUpgrade { before, handle, media })
    }
}

struct FinishUpgrade(crate::ids::StatsHandle);
impl PlayerMutation for FinishUpgrade {
    type Output = UpgradeValues;
    fn apply_in(self, world: &mut crate::World) -> Self::Output {
        let Some((u, classes, data)) = world.upgrade_with_data_mut(self.0.raw_u64()) else {
            return UpgradeValues::default();
        };
        let (base, projectile) = u.linked_classes(classes);
        if let Some(base) = base {
            reset_stats(data, u, base, projectile);
        }
        upgrade_values(u, base)
    }
}

/// Capture the old statistics before swapping media. The swaps can reenter the
/// simulation, so resolve both links again before applying the new statistics.
pub(crate) fn refresh_upgrade(
    owner: &dyn crate::world::game_hooks::GameWorld,
    player: u64,
    cursor: &mut UpgradeCursor,
    mut set_media: impl FnMut(crate::ids::StatsHandle, super::upgrade_media::MediaSlot, u64),
) -> Option<(UpgradeValues, UpgradeValues)> {
    let PreparedUpgrade { before, handle, media } = owner.update(|w| PrepareUpgrade { player, cursor }.apply_in(w))?;
    let Some(media) = media else { return Some((before, before)) };
    for (slot, value) in media {
        set_media(handle, slot, value as u64);
    }
    Some((before, owner.update(|w| FinishUpgrade(handle).apply_in(w))))
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    use crate::units::eu_more::UnitRecords;
    use crate::units::uc_body::game::Game;

    fn square_footprint(world: &crate::World, objects: (u64, u64)) -> [i32; 4] {
        let [x, y] = crate::units::rec::unit_in(world, objects.1).map_or([0, 0], |u| [u.rts.mTileX, u.rts.mTileY]);
        let size = world.unit_classes().by_handle(objects.0).map_or(0, |c| c.fields.mTileSize);
        [x, y, size, size]
    }

    pub(in crate::units) fn base_ring(
        world: &crate::World,
        objects: (u64, u64),
        corners: i32,
        append: bool,
        tiles: &mut Vec<[i32; 2]>,
    ) {
        if !append {
            tiles.clear();
        }
        crate::units::uu_ffi::block_ring_in(world, corners, square_footprint(world, objects), tiles, append, true);
    }

    #[derive(Clone, Copy)]
    struct SoundSource;
    impl crate::units::cu_records::RecordQuery for SoundSource {
        type Value = (u64, std::sync::Arc<crate::units::audio::Sounds>);
        fn resolve(self, world: &crate::World, unit: u64) -> Self::Value {
            let owner = crate::units::rec::UnitKey::ComplexOf(unit).resolve(world).map_or(0, |(_, u)| u.as_handle());
            (owner, world.shared.sounds.clone())
        }
    }

    impl PriestPath for crate::units::uc_body::game::SessionGame<'_> {
        fn priest_height(&mut self, (class, unit): (u64, u64), [x, y, z]: [f32; 3]) -> f32 {
            crate::units::ucn_noted::ee_units_ucn_height_at_in(self.records.owner, class, unit, x, y, z)
        }
        fn drop_point(&mut self, unit: u64) -> [f32; 3] {
            let mut at = [0.; 3];
            crate::combat::cg_query::find_drop_location_for(self.records.owner, unit, 0, &mut at);
            at
        }
        fn goal_destination(&mut self, goal: u64, unit: u64) -> [f32; 3] {
            let mut io = crate::units::rust_goal::EeUnitsGoalIo::default();
            crate::units::goal_obj::invoke_io_in(
                self.records.owner,
                goal,
                crate::units::rust_goal::GoalAction::Destination,
                (unit, 0),
                &mut io,
            );
            [io.f[0], io.f[1], io.f[2]]
        }
        fn priest_destination(&mut self, unit: u64, point: &mut [f32; 3]) {
            crate::units::uu_body::game::priest_destination(self.records.owner, unit, point);
        }
        fn landing_point(&mut self, unit: u64, point: &mut [f32; 3]) {
            crate::units::landing::find_landing_point_in(self.records.owner, unit, point);
        }
        fn path_toward(&mut self, unit: u64, from: [f32; 3], to: [f32; 3], snap: bool) {
            crate::units::cls_move_host::ee_units_mv_path_toward_in(
                self.records.owner,
                unit,
                from[0],
                from[1],
                from[2],
                to[0],
                to[1],
                to[2],
                u8::from(snap),
            );
        }
        fn aim_point(&mut self, unit: u64, target: [f32; 3]) -> [f32; 3] {
            crate::units::uu_ffi::aim_point_in(self.records.owner, unit, target)
        }
    }

    impl ContainerHost for crate::units::uc_body::game::SessionGame<'_> {
        fn target_continent(&mut self, target: u64) -> u64 {
            self.records.owner.inspect(|world| {
                let (_, x, y) = crate::astar::cm_queries::unit_facts_in(world, target);
                crate::astar::world_view::RegisteredManager::in_world(world)
                    .record()
                    .expect("registered continent manager")
                    .continent_at_in(world, crate::astar::continent_grid::TilePoint { x, y })
            })
        }
        fn scan_approach(&mut self, target: u64, tiles: Vec<[i32; 2]>) -> u64 {
            self.map_records(|world| {
                use crate::units::rec::MapSource;
                let Some(manager) = crate::astar::world_view::RegisteredManager::in_world(world).record() else {
                    return 0;
                };
                let published = MapSource::Published.select(world).map_or(0, |m| m.as_handle());
                let map = MapSource::Active(published).select(world);
                let candidates = tiles.into_iter().rev().map(|[x, y]| {
                    let continent = manager.continent_at_in(world, crate::astar::continent_grid::TilePoint { x, y });
                    let tile = map.and_then(|m| m.tile(x.into(), y.into()));
                    let usable = continent != 0
                        && tile.is_some_and(|tile| {
                            crate::astar::objects::inspect_continent_in(world, continent, |c| c.category).unwrap_or(0)
                                == crate::game_ids::EEAIContinentCategory::kContinentCategoryLand as u8
                                && tile.terrain_type() != TERRAIN_CLIFF
                        });
                    (continent, usable)
                });
                choose_approach(target, candidates)
            })
        }
        fn surrounding_tiles(&mut self, class: u64, unit: u64) -> Vec<[i32; 2]> {
            crate::units::uu_host::surrounding_tiles_of(self.records.owner, class, unit, 1)
        }
    }

    impl GatherStorage for crate::units::uc_body::game::SessionGame<'_> {
        fn gathering_storage(&mut self, goal: u64) -> u64 {
            crate::units::goal_obj::invoke_in(
                self.records.owner,
                goal,
                crate::units::rust_goal::GoalAction::GatherFields,
                (0, 0),
            ) as u64
        }
        fn accessible_storage(&mut self, storage: u64, unit: u64) -> bool {
            let (_, x, y) = self.records.owner.inspect(|w| crate::astar::cm_queries::unit_facts_in(w, unit));
            crate::astar::cm_unit::can_get_to_unit(self.records.owner, storage, x, y)
        }
    }

    impl HealingSearch for crate::units::uc_body::game::SessionGame<'_> {
        fn healing_candidate(&mut self, unit: u64, other: u64) -> bool {
            crate::units::uu_fill::game::ee_units_lf_can_heal(self.records.owner, unit, other) != 0
        }
        fn target_reachable(&mut self, unit: u64, other: u64) -> bool {
            crate::units::cu_small::reach(
                &mut crate::units::cu_body::game::Game::for_owner(self.records.owner),
                unit,
                other,
                false,
            )
        }
    }
    impl UcRestRust for crate::units::uc_body::game::SessionGame<'_> {
        fn elevation_input(
            &mut self,
            class: crate::units::rec::ClassRef,
            unit: u64,
            target: u64,
        ) -> (EeCombatElevationIn, FormulaTrace) {
            self.records.owner.inspect(|world| {
                let site = ElevationSite::read(world, class, unit, target);
                let input =
                    site.input(target != 0, &world.data.rules.combat, |row| world.data.entry(row as u32).mFloatValue);
                (input, FormulaTrace::for_session(&world.shared))
            })
        }
        fn capture_elevation(&mut self, trace: FormulaTrace, input: &EeCombatElevationIn) -> f32 {
            trace.elevation(input)
        }
        fn sound_height(&mut self, unit: u64) -> f32 {
            self.records
                .records(|world| Some(crate::world::UnitView::from_world_handle(world, unit)?.tile_in(world)?.height()))
                .unwrap_or_default()
        }
        fn sound_source(&mut self, unit: u64) -> (u64, std::sync::Arc<crate::units::audio::Sounds>) {
            use crate::units::cu_records::RecordQuery;
            self.records.records(|world| SoundSource.resolve(world, unit))
        }
        fn spatial_sound(&mut self, volume: f32, point: [f32; 3]) -> [f32; 3] {
            crate::units::uu_ffi::compute_sound_in(self.records.owner, volume, point)
        }
        fn doppler_pitch(&mut self, unit: u64, volume: f32, pitch: &mut f32) {
            crate::units::uu_ffi::doppler_pitch_in(self.records.owner, unit, volume, pitch, true);
        }

        fn sight_range(&mut self, unit: u64) -> f32 {
            self.records
                .records(|world| {
                    let u = crate::world::UnitView::from_world_handle(world, unit)?;
                    Some(u.stats()?.upgrade().fields.mLineOfSight + u.sight())
                })
                .unwrap_or_default()
        }
        fn missing_volcano(&mut self) {
            ee_base::error::verify(
                "EEUnitClass.cpp",
                261,
                "EECalamityManager::Instance()->FindCalamityClass(keectVolcano, theVolcanoClass)",
            );
        }
        fn erupt_at(&mut self, unit: u64, point: [f32; 3]) {
            crate::units::uc_host_fwd::erupt_at(self.records.owner, unit, point);
        }

        fn volcano_site(&mut self, unit: u64) -> VolcanoSite {
            use crate::tech::{calamity_class::ClassKey, calamity_update::kind};
            let query = crate::units::unit_queries::UnitQueries { unit, class: 0 };
            self.records.records(|world| {
                let target = query.resolve(world);
                let shared = &target.world.shared;
                let site = target.view().and_then(|view| {
                    let class = shared.environment.calamities.class(ClassKey::Index(kind::VOLCANO as u32))?;
                    Some((class.radii, super::super::unit_geom::position(&view)))
                });
                VolcanoSite { site, random: shared.random.clone() }
            })
        }
        fn volcano_tile_height(&mut self, [x, y]: [i32; 2]) -> Option<f32> {
            self.records.records(|world| {
                crate::units::rec::MapSource::Active(0)
                    .select(world)?
                    .tile(i64::from(x as u32), i64::from(y as u32))
                    .map(|t| t.height())
            })
        }

        fn units_near(&mut self, center: [f32; 3], radius: f32) -> Vec<u64> {
            crate::units::uu_ffi::units_near_in(self.records.owner, center, radius)
        }
    }

    pub(crate) fn erupt_volcano(owner: &dyn crate::world::game_hooks::GameWorld, class: u64, unit: u64) -> bool {
        super::erupt_volcano(&mut Game::for_owner(owner), class, unit)
    }
    pub fn distance_3d(owner: &dyn crate::world::game_hooks::GameWorld, unit: u64, point: [f32; 3]) -> f32 {
        super::distance_3d(&mut Game::for_owner(owner), unit, point)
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
