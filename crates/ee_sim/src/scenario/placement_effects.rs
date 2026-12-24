//! Scenario unit creation and Task Area placement. Each effect run owns its
//! placement point and transforms. Release world and scenario-store borrows
//! before a callback can run another effect.
use super::run_state::EeScenarioRunState;
use super::unit_change::UnitMutation;
use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle, UnitHandleKey};
use crate::scenario::fields::EeScenarioObjectFields;
use crate::units::atc::Airport;
use ee_base::math::types::{Ge2DPoint, GeTransformation, GeVector};
use ee_base::math::um::um_arctan2;

pub trait PlacementEffects {
    fn create_effect_units(&mut self, sim_world: &mut crate::World);
    fn set_area_location(&mut self, point: (f32, f32));
    /// Return true when the unit should join its player's movement group.
    fn assign_area(&mut self, unit: u32, unset: bool, sim_world: &mut crate::World) -> bool;
}

#[cfg(test)]
use super::effect_trace::Trace;
#[cfg(test)]
impl<T: crate::scenario::host::Host> PlacementEffects for T {
    fn create_effect_units(&mut self, _sim_world: &mut crate::World) {
        self.record(Trace::CreateUnits, &[]);
    }
    fn set_area_location(&mut self, (x, y): (f32, f32)) {
        self.record(Trace::AreaLocation, &[i64::from(x.to_bits()), i64::from(y.to_bits())]);
    }
    fn assign_area(&mut self, unit: u32, unset: bool, sim_world: &mut crate::World) -> bool {
        if unset {
            self.record(Trace::AreaTakeOffMap, &[i64::from(unit)]);
        } else if super::task::on_map_or_carried(&self.effect_unit(unit, sim_world).unwrap_or_default()) {
            return true;
        } else {
            self.record(Trace::AreaPlace, &[i64::from(unit)]);
        }
        false
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AreaFilter {
    check: u32,
    area: u32,
    near: u32,
}
impl AreaFilter {
    fn replace(self, object: &mut EeScenarioObjectFields) -> Self {
        Self {
            check: std::mem::replace(&mut object.mInAreaCheck, self.check),
            area: std::mem::replace(&mut object.mArea, self.area),
            near: std::mem::replace(&mut object.mNearCheck, self.near),
        }
    }
}

fn heading_to_center(size: f32, Ge2DPoint { x, y }: Ge2DPoint) -> f32 {
    let mut direction = GeVector { x: size * 0.5 - x, y: size * 0.5 - y, z: 0.0 };
    direction.normalize();
    um_arctan2(-direction.x, direction.y)
}

fn set_tile_position(
    transform: &mut GeTransformation,
    point: Ge2DPoint,
    terrain: Option<f32>,
    air: bool,
    cruise: impl FnOnce() -> f32,
) {
    let m = &mut transform.m;
    if point.x == -10000.0 {
        m[0][3] = -10000.0;
        m[1][3] = -10000.0;
        return;
    }
    m[0][3] = point.x + 0.5;
    m[1][3] = point.y + 0.5;
    if let Some(height) = terrain {
        if !air {
            m[2][3] = height;
        } else if m[2][3] < height {
            m[2][3] = cruise();
        }
    }
}

fn placement_action(category: u32, flight_time: i64, home_base: impl FnOnce() -> bool) -> i64 {
    // Airplanes and planet spaceships with fuel or a base circle instead of idling.
    if matches!(category, 3 | 0x22) && (flight_time != 0 || home_base()) {
        1008
    } else {
        5000
    }
}

/// Read the original complex transform, placement class and destination terrain together.
/// The caller samples terrain tilt before dispatching the move.
fn begin_placement(
    world: &crate::World,
    handle: impl UnitHandleKey,
    s: &mut super::run_state::EeScenarioRunState,
    off_map: bool,
) -> (bool, bool) {
    use crate::unit_ids::EEUnitMovementFlag::kMovementAir;
    let unit = crate::world::UnitView::from_world_handle(world, handle);
    let class = unit.and_then(|u| u.class_in(world)).map(|k| &k.unit_class().fields);
    let complex = unit.and_then(|u| u.complex_unit_in(world));
    if let Some(cx) = complex {
        s.mTransformation.m = cx.transform_in(world);
    }
    if off_map {
        let p = complex.map(|c| c.complex_fields().mU0DC).unwrap_or_default();
        s.mTransformation.m[0][3] = p.x;
        s.mTransformation.m[1][3] = p.y;
    } else {
        let point = s.mPlace;
        let terrain = if point.x == -10000.0 {
            None
        } else {
            world
                .map()
                .and_then(|map| map.tile(i64::from(point.x as i32), i64::from(point.y as i32)))
                .map(crate::world::Tile::height)
        };
        let air = class.is_some_and(|k| k.mDomains & kMovementAir as u8 != 0);
        set_tile_position(&mut s.mTransformation, point, terrain, air, || class.map_or(0., |k| k.mCruiseAltitude));
    }
    class.map_or((false, false), |k| (k.mPitchesWithTerrain, k.mRollsWithTerrain))
}

fn set_initial_power(w: &mut crate::World, unit: impl UnitHandleKey) {
    use super::world_views as views;
    let Some(uid) = views::unit_id_in(w, unit) else {
        return;
    };
    let Some((_, cid)) = views::complex_of_id_in(w, uid) else {
        return;
    };
    if !w.units().get(uid).is_some_and(|unit| unit.rts.mTileNode.is_some()) {
        return;
    }
    let power = |id| w.units().get(id)?.unit.mStats.and_then(|h| w.upgrade(h)).map(|stats| stats.fields.mPower);
    if power(cid).is_some_and(|v| v > 0) {
        if let Some(value) = power(uid) {
            if let Some(u) = w.units_mut().get_mut(cid) {
                u.complex.mPower = value;
            }
        }
    }
}

struct Aircraft {
    size: f32,
    transform: Option<GeTransformation>,
    handle: Option<UnitHandle>,
}

/// Building completion may replace the unit. Resolve its class and initialize
/// its counters together, leaving aircraft power until after the transform.
fn initialize_created(w: &mut crate::World, unit: impl UnitHandleKey) -> Option<Aircraft> {
    use super::world_views as views;
    use crate::unit_ids::EEUnitMovementFlag::kMovementAir;
    let uid = views::unit_id_in(w, unit)?;
    let u = w.units().get(uid)?;
    let class = u.unit.mUnitClass.and_then(|id| w.class(id));
    if class.is_none_or(|k| k.fields.mDomains & kMovementAir as u8 == 0) {
        set_initial_power(w, unit);
        return None;
    }
    let size = crate::units::rec::MapSource::Order.select(w).map_or(0., |map| map.size() as f32);
    let Some((handle, cid)) = views::complex_of_id_in(w, uid) else {
        return Some(Aircraft { size, transform: None, handle: None });
    };
    let fuel = u.unit.mStats.and_then(|h| w.upgrade(h)).map(|stats| stats.fields.mFlightTime);
    let ammo = class.map(|k| k.fields.mAmmunition as u32);
    if let Some(complex) = w.units_mut().get_mut(cid) {
        if let Some(value) = fuel {
            complex.complex.mFlightTime = value;
        }
        if let Some(value) = ammo {
            complex.complex.mAmmunition = value;
        }
    }
    Some(Aircraft { size, transform: views::unit_transform(w, unit), handle: Some(handle) })
}

#[derive(Clone, Copy)]
enum Creation {
    New,
    Completed,
    Oriented,
}

enum Preparation {
    FinishBuilding(Option<UnitHandle>),
    Orient(Aircraft),
}

/// Initialize uninterrupted units in one borrow. Building completion and
/// transformation can run other effects, so re-resolve the unit after each.
impl UnitMutation for Creation {
    type Output = Option<Preparation>;

    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) -> Self::Output {
        use super::world_views as views;
        match self {
            Creation::New => {
                let uid = views::unit_id_in(world, unit)?;
                if world.units().get(uid)?.rts.mTileNode.is_some() {
                    let complex = views::complex_of_id_in(world, uid).map(|(handle, _)| handle);
                    return Some(Preparation::FinishBuilding(complex));
                }
            }
            Creation::Completed => {}
            Creation::Oriented => {
                set_initial_power(world, unit);
                return None;
            }
        }
        initialize_created(world, unit).map(Preparation::Orient)
    }
}

#[derive(Default)]
struct CreatedUnit {
    id: u32,
    sound: Option<crate::ids::SoundObjectHandle>,
    owner: Option<u32>,
}

#[cfg(not(test))]
struct GroundCreated(crate::ids::ScenarioElementId);

#[cfg(not(test))]
impl UnitMutation for GroundCreated {
    type Output = Result<CreatedUnit, PendingChange>;
    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) -> Self::Output {
        crate::units::cu_more::game::place_unit_on_ground(world, unit);
        CreationView::new(world).placed_unit(unit, Some(self.0))
    }
}

struct PendingChange {
    target: super::unit_change::UnitIdentity,
    change: super::effect_types::AttributeChange,
    maximum: u32,
    random: bool,
}

/// Unit creation reads only. The copied unit uses the current world's
/// player bucket, even when the retained scenario publication differs.
pub(super) struct CreationView<'a>(&'a crate::World);

impl<'a> CreationView<'a> {
    pub(super) fn new(world: &'a crate::World) -> Self {
        Self(world)
    }

    fn class(
        &self,
        search: &super::placement::Search,
        unit_type: i32,
        copy_from: Option<u32>,
    ) -> Option<UnitClassHandle> {
        let world = self.0;
        match copy_from {
            Some(index) => {
                let object = world.scenario().element(search.object).and_then(|e| e.as_object()).expect("live object");
                let id = object.mUnits.items[index as usize];
                let handle = crate::units::uu_cases::scenario_unit_in(world, id);
                crate::world::UnitView::from_world_handle(world, handle)
                    .and_then(|u| u.class_in(world))
                    .map(|k| k.handle())
            }
            None => usize::try_from(unit_type).ok().and_then(|index| world.unit_classes().handle_at(index)),
        }
    }

    pub(super) fn is_wall(&self, owner: PlayerHandle, class: Option<UnitClassHandle>) -> bool {
        use crate::units::player::PlayerQuery;
        let world = self.0;
        let tech = world.unit_classes().by_handle(class).map_or(0, |k| k.fields.mTechnology);
        crate::tech::nodes::PlayerTechnology(tech)
            .read(world, Some(owner))
            .and_then(|n| world.tech().node_data(n))
            .is_some_and(|d| d.fields.kind() == Some(crate::tech_tree_ids::EETechKind::kTechKindWall))
    }

    /// Resolve the unit and creation sound immediately unless an attribute
    /// change is pending. That change can remove the unit.
    fn placed_unit(
        &self,
        unit: Option<UnitHandle>,
        object: Option<crate::ids::ScenarioElementId>,
    ) -> Result<CreatedUnit, PendingChange> {
        let world = self.0;
        if let Some(o) = object
            .and_then(|id| world.scenario().element(id)?.as_object())
            .map(|o| &o.mFields)
            .filter(|o| o.mHasAttributeCheck != 0)
        {
            return Err(PendingChange {
                target: super::unit_change::UnitIdentity::read(world, unit),
                change: super::effect_types::AttributeChange {
                    attribute: o.mAttribute,
                    percent: o.mIsAttributePercent,
                    amount: o.mAttributeMin as i32,
                    mode: super::kinds::AmountMode::EXACTLY_OF_UNIT,
                },
                maximum: o.mAttributeMax,
                random: o.mHasAttributeCheck == 2,
            });
        }
        Ok(self.created_unit(unit))
    }

    fn created_unit(&self, unit: Option<UnitHandle>) -> CreatedUnit {
        let world = self.0;
        let Some(u) = world.units().get_by_handle(unit) else { return CreatedUnit::default() };
        let sound = u.unit.mStats.and_then(|h| world.upgrade(h)).and_then(|up| up.links.mCreationSound);
        let owner = u.rts.mPlayer.and_then(|id| world.player(id)).map(|p| p.rts.mPlayerID);
        CreatedUnit { id: u.rts.mUnitID, sound, owner }
    }
}

struct AreaPlacement {
    object: crate::ids::ScenarioElementId,
    area: u32,
    saved: AreaFilter,
    search_kind: Option<u32>,
}

/// The off-map area skips the location search. Otherwise read the unit class
/// with the filter update, then re-check the area after the search callback.
fn prepare_area(
    world: &mut crate::World,
    manager: Option<crate::ids::ScenarioManagerId>,
    effect: crate::ids::ScenarioElementId,
    handle: impl UnitHandleKey,
) -> Option<AreaPlacement> {
    use super::lists::ScenarioElementKind;
    let store = world.scenario();
    let effect = store.element(effect)?.as_effect()?.mFields;
    let lists = super::store::ScenarioLists::new(store, manager);
    let object = *lists.list(ScenarioElementKind::Objects).get(effect.mObject as usize)?;
    let area = effect.mTaskArea;
    let off_map = lists.area(area as usize).is_some_and(|area| area.mFields.is_off_map());
    let search_kind = (!off_map).then(|| {
        world
            .units()
            .get_by_handle(handle)
            .and_then(|u| world.class(u.unit.mUnitClass?))
            .map_or(0, |class| class.fields.mUnitType)
    });
    let filter = AreaFilter { check: 1, area, near: 0 };
    let saved = filter.replace(&mut world.scenario_mut().element_mut(object)?.as_object_mut()?.mFields);
    Some(AreaPlacement { object, area, saved, search_kind })
}

enum Departure {
    Begin,
    Detached { mobile: bool },
    Refreshed,
    OffMap,
}

enum DepartureAction {
    Remove(Airport, bool),
    Refresh(crate::world::ui_posts::IconRefresh, bool),
    TakeOff(Option<UnitHandle>),
}

impl Departure {
    /// Mobile units detach twice. Re-read the airport after taking a unit
    /// off the map, then recheck selection after each controller removal.
    fn advance(
        self,
        world: &mut crate::World,
        handle: Option<UnitHandle>,
        state: &mut EeScenarioRunState,
    ) -> Option<DepartureAction> {
        let complex = crate::units::rec::complex_of(world, handle);
        let mobile = match self {
            Self::Begin => {
                let building = world
                    .units()
                    .get_by_handle(complex)
                    .and_then(|u| world.class(u.unit.mUnitClass?))
                    .is_some_and(|k| k.fields.mIsLandBuildingClass);
                if let Some(unit) = world.units_mut().get_by_handle_mut(complex) {
                    state.mTransformation = unit.physical_model.location;
                    let m = &state.mTransformation.m;
                    if building {
                        unit.complex.mLastMapPosition = ee_base::math::types::Ge3DPoint::new(m[0][3], m[1][3], m[2][3]);
                    }
                    let pos = &mut unit.complex.mU0DC;
                    if pos.x != m[0][3] || pos.y != m[1][3] {
                        pos.x = m[0][3];
                        pos.y = m[1][3];
                    }
                }
                !building
            }
            Self::OffMap => {
                let player = world.units().get_by_handle(complex).and_then(|u| u.rts.mPlayer);
                if let Some(info) = player
                    .and_then(|p| world.player_mut(p))
                    .and_then(|p| p.lists.as_deref_mut())
                    .and_then(|l| l.off_map_find(complex?))
                {
                    info.mReason = 2;
                }
                false
            }
            Self::Detached { mobile } => mobile,
            Self::Refreshed => return Some(DepartureAction::TakeOff(complex)),
        };
        if !matches!(self, Self::Detached { .. }) {
            if let Some(airport) = handle.and_then(|unit| Airport::resolve(world, unit)) {
                return Some(DepartureAction::Remove(airport, mobile));
            }
        }
        if let Some(notice) = complex.and_then(|unit| crate::units::player_units::selected_panel_in(world, unit, None))
        {
            return Some(DepartureAction::Refresh(notice, mobile));
        }
        mobile.then_some(DepartureAction::TakeOff(complex))
    }
}

enum PlacementPhase {
    Depart(Departure),
    Assign(Option<crate::ids::ScenarioElementId>),
    Begin(crate::ids::ScenarioElementId),
    Found(AreaPlacement),
    Moved(AreaPlacement),
    Started(AreaPlacement),
    Restore(AreaPlacement),
}

enum PlacementAction {
    JoinGroup,
    Depart(DepartureAction),
    Find(AreaPlacement, u32, super::placement::Search),
    Move(AreaPlacement, Destination),
    Start(AreaPlacement, Option<UnitHandle>, i64),
    Notify(AreaPlacement, crate::units::uck_kinds::ActionChange),
}

#[derive(Debug, PartialEq, Eq)]
enum Destination {
    Unload { container: Option<UnitHandle>, id: u32 },
    SetTransform(Option<UnitHandle>),
}

fn destination(
    world: &crate::World,
    handle: Option<UnitHandle>,
    state: &mut EeScenarioRunState,
    off_map: bool,
) -> Option<Destination> {
    use crate::terrain::ground::{record_tilt, sample_tilt, SlopeAxis};
    use crate::units::rec::MapSource;
    use ee_base::math::transform::RotationOrder;
    let (pitch, roll) = begin_placement(world, handle, state, off_map);
    if state.mTransformation.m[0][3] == -10000.0 {
        return None;
    }
    state.reset_ground();
    let tilt = |axis| {
        let (result, recording) = sample_tilt(world, MapSource::Active(None), &state.mGround, axis);
        record_tilt(recording, result, &state.mGround, axis)
    };
    if pitch {
        state.mPitch = tilt(SlopeAxis::Pitch);
    }
    if roll {
        state.mRoll = tilt(SlopeAxis::Roll);
    }
    let complex = crate::units::rec::complex_of(world, handle);
    let Some(unit) = world.units().get_by_handle(complex) else {
        return Some(Destination::Unload { container: None, id: 0 });
    };
    let t = &unit.physical_model.location;
    let yaw = um_arctan2(t.m[1][0], t.m[0][0]);
    state.mTransformation.set_orientation(RotationOrder::Ypr, yaw, state.mPitch, state.mRoll);
    Some(match unit.complex.mContainer {
        Some(container) => Destination::Unload { container: world.units().key_of(container), id: unit.rts.mUnitID },
        None => Destination::SetTransform(complex),
    })
}

/// Resolve the unit again after unloading or moving. Adjust its footprint
/// and register the airport before deciding which command should start.
fn finish_move(
    world: &mut crate::World,
    handle: Option<UnitHandle>,
    state: &mut EeScenarioRunState,
) -> (Option<UnitHandle>, i64) {
    let size = crate::world::UnitView::from_world_handle(world, handle)
        .and_then(|u| u.class_in(world))
        .map_or(0, |k| k.tile_size() as i32);
    if size > 1 {
        let offset = size as f32 * 0.5;
        state.mTransformation.m[0][3] += offset;
        state.mTransformation.m[1][3] += offset;
        if let Some(id) = world.units().get_by_handle(handle).and_then(|u| u.unit.mComplexUnit) {
            if let Some(unit) = world.units_mut().get_mut(id) {
                unit.physical_model.location = state.mTransformation;
            }
        }
    }
    if let Some(airport) = handle.and_then(|unit| Airport::resolve(world, unit)) {
        airport.register(world);
    }
    let Some(unit) = crate::world::UnitView::from_world_handle(world, handle) else { return (None, 5000) };
    let Some(complex) = unit.complex_unit_in(world) else { return (None, 5000) };
    let action = unit.class_in(world).map_or(5000, |k| {
        placement_action(k.category() as u32, complex.complex_fields().mFlightTime as i64, || {
            complex.home_base_id().is_some_and(|id| world.units().contains(id))
        })
    });
    (Some(complex.key()), action)
}

impl AreaPlacement {
    fn restore(self, world: &mut crate::World) {
        if let Some(o) = world.scenario_mut().element_mut(self.object).and_then(|e| e.as_object_mut()) {
            self.saved.replace(&mut o.mFields);
        }
    }
}

/// Carry only the run and its publication across callbacks. Each resumption
/// resolves the saved unit anew except when restoring the object filter.
struct PlacementStep<'a> {
    installed: bool,
    phase: PlacementPhase,
    state: &'a mut EeScenarioRunState,
    header: Option<crate::world::view::Header>,
}

impl UnitMutation for PlacementStep<'_> {
    type Output = Option<PlacementAction>;

    fn apply(self, world: &mut crate::World, unit: Option<UnitHandle>) -> Self::Output {
        // Enabling the unit may have replaced its complex root. Restore
        // permissions on the same part used to start this placement.
        if matches!(self.phase, PlacementPhase::Assign(_) | PlacementPhase::Depart(Departure::Begin)) {
            super::unit_effects::TaskPermissions { installed: self.installed }.apply(world, unit);
            // Installed orders admit only on-map movers. Never fall through
            // to off-map placement if the unit vanished during enabling.
            if self.installed {
                return super::world_views::effect_unit_in(world, None, unit)
                    .filter(super::task::on_map_or_carried)
                    .map(|_| PlacementAction::JoinGroup);
            }
        }
        let manager = match self.phase {
            PlacementPhase::Assign(_) | PlacementPhase::Begin(_) | PlacementPhase::Found(_) => {
                super::world_views::published_manager(self.header.map(|header| header.of(world)))
            }
            _ => None,
        };
        self.phase.advance(world, manager, unit, self.state)
    }
}

impl PlacementPhase {
    /// Keep the temporary object filter installed through the last action
    /// callback, including when the search fails or a unit is removed.
    fn advance(
        self,
        world: &mut crate::World,
        manager: Option<crate::ids::ScenarioManagerId>,
        handle: Option<UnitHandle>,
        state: &mut EeScenarioRunState,
    ) -> Option<PlacementAction> {
        let area = match self {
            Self::Depart(stage) => return stage.advance(world, handle, state).map(PlacementAction::Depart),
            Self::Assign(effect) => {
                // Preparation may unlink the unit. Keep the same default
                // position as an ordinary failed effect-unit lookup.
                let current = crate::world::WorldView::header_of(world)
                    .and_then(|view| super::world_views::effect_unit_in(world, Some(&view), handle))
                    .unwrap_or_default();
                if super::task::on_map_or_carried(&current) {
                    return Some(PlacementAction::JoinGroup);
                }
                return Self::Begin(effect?).advance(world, manager, handle, state);
            }
            Self::Begin(effect) => {
                let area = prepare_area(world, manager, effect, handle)?;
                if let Some(kind) = area.search_kind {
                    let lists = super::store::ScenarioLists::new(world.scenario(), manager);
                    let search = super::placement::Search::read(&lists, area.object);
                    return Some(PlacementAction::Find(area, kind, search));
                }
                area
            }
            Self::Found(area) => area,
            Self::Moved(area) => {
                let (unit, action) = finish_move(world, handle, state);
                return Some(PlacementAction::Start(area, unit, action));
            }
            Self::Started(area) => {
                return Some(PlacementAction::Notify(
                    area,
                    crate::units::uck_kinds::ActionChange::for_part(world, handle),
                ));
            }
            Self::Restore(area) => {
                area.restore(world);
                return None;
            }
        };
        let off_map = super::store::ScenarioLists::new(world.scenario(), manager)
            .area(area.area as usize)
            .is_some_and(|a| a.mFields.is_off_map());
        if let Some(target) = destination(world, handle, state, off_map) {
            Some(PlacementAction::Move(area, target))
        } else {
            area.restore(world);
            None
        }
    }
}

impl DepartureAction {
    fn resume(
        self,
        sim_world: &mut crate::World,
        remove: impl FnOnce(Airport, &mut crate::World),
        take_off: impl FnOnce(Option<UnitHandle>, &mut crate::World),
    ) -> Option<Departure> {
        match self {
            Self::Remove(airport, mobile) => {
                remove(airport, sim_world);
                Some(Departure::Detached { mobile })
            }
            Self::Refresh(notice, mobile) => {
                notice.deliver(sim_world);
                mobile.then_some(Departure::Refreshed)
            }
            Self::TakeOff(unit) => {
                take_off(unit, sim_world);
                Some(Departure::OffMap)
            }
        }
    }
}

#[cfg(not(test))]
pub(super) use live::{create_batch, create_unit};

#[cfg(not(test))]
mod live {
    use super::*;
    use crate::scenario::{entry, host::EeScenarioHost, run_state::EeScenarioRun, world_views as views};
    use crate::units;
    use ee_base::math::transform::RotationOrder;

    impl PlacementEffects for EeScenarioHost<'_> {
        fn create_effect_units(&mut self, sim_world: &mut crate::World) {
            entry::create_units(self.scene, self.ctx.effect().expect("Create Units effect"), sim_world);
        }
        fn set_area_location(&mut self, (x, y): (f32, f32)) {
            self.ctx.run_state_mut().expect("effect run").mPlace = Ge2DPoint { x, y };
        }
        fn assign_area(&mut self, id: u32, unset: bool, sim_world: &mut crate::World) -> bool {
            let run = self.ctx.run_mut().expect("effect run");
            let scene = self.scene;
            let owner = scene.owner();
            let state = &mut run.state;
            let mut phase =
                if unset { PlacementPhase::Depart(Departure::Begin) } else { PlacementPhase::Assign(Some(run.effect)) };
            loop {
                let source = if matches!(phase, PlacementPhase::Restore(_)) {
                    views::ScenarioUnit::Handle(None)
                } else {
                    views::ScenarioUnit::PlayerBucket(id)
                };
                let step = PlacementStep { phase, state, header: scene.header, installed: scene.offline.is_some() };
                let Some(action) = scene.edit_unit(source, step, sim_world) else { break };
                phase = match action {
                    PlacementAction::JoinGroup => return true,
                    PlacementAction::Depart(action) => {
                        let Some(next) = action.resume(
                            sim_world,
                            |airport, sim_world| airport.remove(owner, sim_world),
                            |unit, sim_world| {
                                units::cu_misc::take_off_map(
                                    &mut units::cu_body::game::Game::for_owner(owner),
                                    unit,
                                    sim_world,
                                )
                            },
                        ) else {
                            break;
                        };
                        PlacementPhase::Depart(next)
                    }
                    PlacementAction::Find(area, kind, search) => {
                        if entry::find_placement(scene, search, kind, &mut state.mPlace, sim_world) {
                            PlacementPhase::Found(area)
                        } else {
                            PlacementPhase::Restore(area)
                        }
                    }
                    PlacementAction::Move(area, target) => {
                        match target {
                            Destination::Unload { container, id } => {
                                units::cu_body::game::unload_cargo_by_id_matrix(
                                    scene.owner(),
                                    container,
                                    i64::from(id),
                                    &state.mTransformation.m,
                                    sim_world,
                                );
                            }
                            Destination::SetTransform(unit) => units::u12a_small::set_transformation(
                                &mut units::cu_body::game::Game::for_owner(scene.owner()),
                                unit,
                                &state.mTransformation.m,
                                true,
                                sim_world,
                            ),
                        };
                        PlacementPhase::Moved(area)
                    }
                    PlacementAction::Start(area, unit, command) => {
                        units::cu_body::start_action(
                            &mut units::cu_body::game::Game::for_owner(scene.owner()),
                            unit,
                            command,
                            sim_world,
                        );
                        PlacementPhase::Started(area)
                    }
                    PlacementAction::Notify(area, change) => {
                        change.deliver(scene.owner(), sim_world);
                        PlacementPhase::Restore(area)
                    }
                }
            }
            false
        }
    }

    fn finish_building(
        owner: &dyn crate::world::game_hooks::GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        units::cu_body::game::complete_building(owner, unit, false, sim_world);
    }

    fn create_wall(
        scene: views::ScenarioContext<'_>,
        run: &mut EeScenarioRun,
        class: Option<UnitClassHandle>,
        owner: PlayerHandle,
        sim_world: &mut crate::World,
    ) -> Option<UnitHandle> {
        let point = &mut run.state.mCreateLocation;
        point.x += 0.5;
        point.y += 0.5;
        units::uu_ffi::plan_wall_in(
            scene.owner(),
            ([point.x, point.y], [point.x, point.y]),
            (class, owner),
            units::uu_world::WallPlacement::Complete(&mut |u, sim_world| finish_building(scene.owner(), u, sim_world)),
            true,
            &mut run.wall_pieces,
            sim_world,
        );
        let wall = run.wall_pieces[0];
        run.wall_pieces.clear();
        wall
    }

    /// Only host callbacks interrupt creation. The run retains the object
    /// identity while the wall owner and final sound follow the live unit.
    #[derive(Clone, Copy)]
    struct Request {
        object: crate::ids::ScenarioElementId,
        player: i32,
        unit_type: i32,
        copy_from: Option<u32>,
    }

    enum Source {
        Single(Request),
        Object(crate::scenario::create::Creation),
    }

    enum Spawn {
        Plan,
        Commit(crate::ids::ScenarioElementId),
        Place(Request, Option<UnitClassHandle>),
        Prepare(Request, Option<UnitHandle>, Creation),
        Ground(crate::ids::ScenarioElementId, Option<UnitHandle>),
        Changed(Option<UnitHandle>),
    }

    enum SpawnAction {
        Generate(u32, crate::scenario::fields::EeScenarioObjectFields),
        Search(Request, Option<UnitClassHandle>, crate::scenario::placement::Search),
        Create(Request, Option<UnitClassHandle>, Option<PlayerHandle>),
        Prepare(Request, Option<UnitHandle>, Preparation),
        Publish(crate::ids::ScenarioElementId, Option<UnitHandle>, Option<PlayerHandle>),
        Change(Option<UnitHandle>, PendingChange),
        Done(CreatedUnit),
    }

    impl Spawn {
        fn advance(
            self,
            mut phase: views::ScenarioEdit<'_, '_>,
            run: &mut EeScenarioRun,
            source: &mut Source,
        ) -> Option<SpawnAction> {
            use crate::scenario::create::Step;
            Some(match self {
                Self::Commit(object) => {
                    let created = &run.state.lists().created;
                    phase.object(object, crate::scenario::objeval::ObjectEdit::Created(created));
                    return None;
                }
                Self::Plan => {
                    // Read the selected copy, class and placement filter from
                    // the same generation. Recheck the list after placement.
                    let records = phase.snapshot();
                    let request = match source {
                        Source::Single(request) => *request,
                        Source::Object(scan) => {
                            let (object, step) = scan.advance(&records)?;
                            run.object = Some(object);
                            match step {
                                Step::Create { index, fields } => return Some(SpawnAction::Generate(index, fields)),
                                Step::Copy(unit) => Request {
                                    object,
                                    player: unit.player,
                                    unit_type: unit.class,
                                    copy_from: Some(unit.index),
                                },
                            }
                        }
                    };
                    let search = crate::scenario::placement::Search::read(&records.lists(), request.object);
                    let class = records.creation().class(&search, request.unit_type, request.copy_from);
                    SpawnAction::Search(request, class, search)
                }
                Self::Place(request, class) => {
                    SpawnAction::Create(request, class, phase.snapshot().wall_owner(request.player, class))
                }
                Self::Prepare(request, unit, stage) => match phase.unit(unit.into(), stage) {
                    Some(action) => SpawnAction::Prepare(request, unit, action),
                    None => SpawnAction::Publish(request.object, unit, phase.roster_slot(request.player as usize)),
                },
                Self::Ground(object, unit) => match phase.unit(unit.into(), GroundCreated(object)) {
                    Ok(created) => SpawnAction::Done(created),
                    Err(pending) => SpawnAction::Change(unit, pending),
                },
                Self::Changed(unit) => SpawnAction::Done(phase.snapshot().creation().created_unit(unit)),
            })
        }
    }

    pub(in crate::scenario) fn create_unit(
        host: &mut EeScenarioHost<'_>,
        player: i32,
        unit_type: i32,
        sim_world: &mut crate::World,
    ) {
        let object = host.ctx.run_mut().expect("effect run").object.expect("live scenario element id");
        spawn(host, Source::Single(Request { object, player, unit_type, copy_from: None }), sim_world);
    }

    pub(in crate::scenario) fn create_batch(
        host: &mut EeScenarioHost<'_>,
        effect: crate::ids::ScenarioElementId,
        sim_world: &mut crate::World,
    ) {
        spawn(host, Source::Object(crate::scenario::create::Creation::new(effect)), sim_world);
    }

    fn spawn(host: &mut EeScenarioHost<'_>, mut source: Source, sim_world: &mut crate::World) {
        let scene = host.scene;
        let mut stage = Spawn::Plan;
        let batch = matches!(source, Source::Object(_));
        loop {
            let run = host.ctx.run_mut().expect("effect run");
            let Some(action) = scene.edit(|phase| stage.advance(phase, run, &mut source), sim_world) else { return };
            stage = match action {
                SpawnAction::Generate(index, fields) => {
                    let object = run.object.expect("live creation object");
                    crate::scenario::create::create_new(host, index, &fields, sim_world);
                    if host.ctx.run_state_mut().expect("effect run").lists().created.is_empty() {
                        return;
                    }
                    Spawn::Commit(object)
                }
                SpawnAction::Search(request, class, search) => {
                    let kind = request.unit_type;
                    if entry::find_placement(scene, search, kind as u32, &mut run.state.mCreateLocation, sim_world) {
                        Spawn::Place(request, class)
                    } else if batch {
                        Spawn::Plan
                    } else {
                        return;
                    }
                }
                SpawnAction::Create(request, class, wall) => {
                    let unit = if let Some(owner) = wall {
                        create_wall(scene, run, class, owner, sim_world)
                    } else {
                        let point = &run.state.mCreateLocation;
                        units::uck_dispatch::game::create_unit(
                            scene.owner(),
                            class,
                            None,
                            [point.x as i32, point.y as i32],
                            request.player,
                            false,
                            sim_world,
                        )
                    };
                    Spawn::Prepare(request, unit, Creation::New)
                }
                SpawnAction::Prepare(request, unit, Preparation::FinishBuilding(complex)) => {
                    finish_building(scene.owner(), complex, sim_world);
                    Spawn::Prepare(request, unit, Creation::Completed)
                }
                SpawnAction::Prepare(request, unit, Preparation::Orient(Aircraft { size, transform, handle })) => {
                    let s = &mut run.state;
                    let heading = heading_to_center(size, s.mCreateLocation);
                    if let Some(t) = transform {
                        s.mCreateTransform = t;
                    }
                    s.mCreateTransform.set_orientation(RotationOrder::Ypr, heading, 0., 0.);
                    units::u12a_small::game::set_transformation_of(
                        scene.owner(),
                        handle,
                        &s.mCreateTransform.m,
                        true,
                        sim_world,
                    );
                    Spawn::Prepare(request, unit, Creation::Oriented)
                }
                SpawnAction::Publish(object, unit, recipient) => {
                    if let Some(recipient) = recipient {
                        units::player_units::add_pending_units(scene.owner(), recipient, false, true, sim_world);
                    }
                    units::placement::flush_in(scene.owner(), sim_world);
                    Spawn::Ground(object, unit)
                }
                SpawnAction::Change(unit, pending) => {
                    entry::ee_scenario_en_change_unit(
                        scene,
                        pending.target,
                        pending.change,
                        pending.maximum,
                        pending.random,
                        sim_world,
                    );
                    Spawn::Changed(unit)
                }
                SpawnAction::Done(CreatedUnit { id, sound, owner }) => {
                    if !batch {
                        run.state.lists().created.push(id);
                    }
                    let heard = sound.filter(|_| {
                        owner.is_some_and(|owner| {
                            owner
                                == crate::scenario::player_effects::PlayerEffects::current_player(host, sim_world)
                                    as u32
                        })
                    });
                    if let Some(sound) = heard {
                        scene.session().shared.sounds.play(
                            scene.owner(),
                            sound,
                            crate::units::audio::Playback::DefaultVolume,
                            sim_world,
                        );
                    }
                    if !batch {
                        return;
                    }
                    Spawn::Plan
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn airport(world: &mut crate::World) -> (u64, crate::ids::AtcId) {
        use crate::world::{Player, Unit, UnitClass};
        let class = crate::ids::ClassId::new(0);
        let mut fields = UnitClass::new();
        fields.fields.mAirTrafficType = 1;
        fields.fields.mCategory = crate::unit_ids::EEUnitCategory::kUnitCategoryBuilding as u32;
        fields.fields.mUnitType = 17;
        fields.fields.mTileSize = 4;
        fields.fields.mTransportCapacity = 11;
        fields.fields.mIsLandBuildingClass = false;
        world.unit_classes_mut().insert(class, fields);
        let control = world.atcs_mut().insert(Default::default());
        let mut player = Box::new(Player::new());
        let slot = crate::ids::PlayerId::new(1).unwrap();
        player.objects.mAirTraffic[0] = Some(control);
        player.lists = Some(Box::default());
        world.set_player(slot, player);
        let (id, handle) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.rts.mUnitID = 27;
        unit.rts.mPlayer = Some(slot);
        unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        unit.unit.mUnitClass = Some(class);
        unit.unit.mComplexUnit = Some(id);
        unit.physical_model.location = GeTransformation::IDENTITY;
        unit.physical_model.location.m[0][3] = 8.;
        unit.physical_model.location.m[1][3] = 9.;
        (handle, control)
    }

    #[test]
    fn a_stale_airport_cannot_register_a_reused_unit_slot() {
        let owner = crate::scenario::world_views::TestOwner::new();
        owner.update(|world| {
            let (handle, control) = airport(world);
            let old = Airport::resolve(world, UnitHandle::from_u64(handle).unwrap()).unwrap();
            world.units_mut().remove_by_handle(handle).unwrap();
            world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
            old.register(world);
            assert!(world.atcs().get(control).unwrap().slots.is_empty());
        });
    }

    #[test]
    fn taking_an_airport_off_map_rechecks_its_controller_and_selection() {
        let owner = crate::scenario::world_views::TestOwner::new();
        let (handle, first) = owner.update(airport);
        let second = owner.update(|world| world.atcs_mut().insert(Default::default()));
        let slot = crate::ids::PlayerId::new(1).unwrap();
        let mut state = EeScenarioRunState::default();
        let mut stage = Departure::Begin;
        let mut removed = Vec::new();
        while let Some(step) = owner.update(|world| {
            PlacementPhase::Depart(stage).advance(world, None, UnitHandle::from_u64(handle), &mut state)
        }) {
            let PlacementAction::Depart(action) = step else { panic!("expected airport departure") };
            let Some(next) = owner.update(|world| {
                action.resume(
                    world,
                    |airport, _| removed.push(airport.control),
                    |unit, world| {
                        assert_eq!(unit, UnitHandle::from_u64(handle));
                        {
                            let u = world.units().get_by_handle(unit).unwrap();
                            assert_eq!((u.complex.mU0DC.x, u.complex.mU0DC.y), (8., 9.));
                            let p = world.player_mut(slot).unwrap();
                            p.objects.mAirTraffic[0] = Some(second);
                            p.lists.as_mut().unwrap().off_map_add(
                                &mut Vec::new(),
                                UnitHandle::from_u64(handle).unwrap(),
                                8,
                                9,
                                0,
                            );
                        }
                    },
                )
            }) else {
                break;
            };
            stage = next;
        }
        assert_eq!(removed, [first, second]);
        owner.update(|world| {
            let p = world.player(slot).unwrap();
            assert_eq!(p.lists.as_ref().unwrap().off_map[0].mReason, 2);
            world.unit_classes_mut().get_mut(crate::ids::ClassId::new(0)).unwrap().fields.mIsLandBuildingClass = true;
            let action = Departure::Begin.advance(world, UnitHandle::from_u64(handle), &mut state).unwrap();
            assert!(matches!(action, DepartureAction::Remove(_, false)));
            let u = world.units().get_by_handle(handle).unwrap();
            assert_eq!((u.complex.mLastMapPosition.x, u.complex.mLastMapPosition.y), (8., 9.));
        });
    }

    #[test]
    fn placement_resumes_after_search_move_and_action_before_restoring_the_filter() {
        let sim_world = &mut crate::World::new();
        use crate::app::capture::{record_bytes, tests::recorded_on};
        use crate::scenario::lists::ScenarioElementKind::*;
        let owner = crate::scenario::world_views::TestOwner::new();
        let (handle, control, manager, object, effect, recording) = owner.update(|world| {
            let (handle, control) = airport(world);
            let mut map = Box::new(crate::world::Map::new(1.0));
            map.terrain.create_flat_mesh(4, 4);
            world.install_map(map);
            let store = world.scenario_mut();
            let manager = store.new_manager();
            super::super::lists::reset(store, manager, Some(manager));
            let lists = &store.manager(manager).unwrap().lists;
            let object = lists.list(Objects)[0];
            let effect = lists.list(Effects)[0];
            let area = lists.list(Areas)[0];
            store.element_mut(area).unwrap().as_area_mut().unwrap().mFields.set_anchor(1, 1);
            let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
            fields.mTaskArea = 0;
            fields.mObject = 0;
            store.element_mut(object).unwrap().as_object_mut().unwrap().mFields.mArea = 19;
            (handle, control, manager, object, effect, world.shared.recording.clone())
        });
        let mut state = EeScenarioRunState::default();
        let step = |phase: PlacementPhase, state: &mut EeScenarioRunState| {
            owner.update(|world| phase.advance(world, Some(manager), UnitHandle::from_u64(handle), state))
        };
        let assign =
            PlacementStep { installed: false, phase: PlacementPhase::Assign(None), state: &mut state, header: None };
        assert!(matches!(
            owner.scene().edit_unit(UnitHandle::from_u64(handle), assign, sim_world),
            Some(PlacementAction::JoinGroup)
        ));
        let Some(PlacementAction::Find(area, kind, search)) = step(PlacementPhase::Begin(effect), &mut state) else {
            panic!("search")
        };
        assert_eq!(kind, 17);
        assert_eq!(search.object, object);
        assert_eq!(search.fields.mArea, 0);
        state.mPlace = Ge2DPoint { x: 3., y: 3. };
        owner.update(|world| {
            let class = world.unit_classes_mut().get_mut(crate::ids::ClassId::new(0)).unwrap();
            class.fields.mPitchesWithTerrain = true;
            class.fields.mRollsWithTerrain = true;
        });
        let mut result = None;
        let bytes = recorded_on("placement terrain", recording, |_| {
            result = step(PlacementPhase::Found(area), &mut state);
        });
        let Some(PlacementAction::Move(area, target)) = result else { panic!("move") };
        assert_eq!(target, Destination::SetTransform(UnitHandle::from_u64(handle)));
        let slope_record = |axis: u32, result: f32| {
            let data: Vec<_> = std::iter::once(axis)
                .chain(state.mGround.m.into_iter().flatten().map(f32::to_bits))
                .chain([result.to_bits()])
                .flat_map(u32::to_le_bytes)
                .collect();
            record_bytes(u32::from_le_bytes(*b"MAPP"), &data)
        };
        assert_eq!(bytes, [slope_record(0, state.mPitch), slope_record(1, state.mRoll)].concat());
        let Some(PlacementAction::Start(area, unit, command)) = step(PlacementPhase::Moved(area), &mut state) else {
            panic!("start")
        };
        assert_eq!((unit, command), (UnitHandle::from_u64(handle), 5000));
        owner.update(|world| {
            let atc = world.atcs().get(control).unwrap();
            assert_eq!((atc.slot_count(), atc.max_cargo), (1, 11));
            let u = world.units_mut().get_by_handle_mut(handle).unwrap();
            let m = &u.physical_model.location.m;
            assert_eq!((m[0][3], m[1][3]), (5.5, 5.5));
            u.unit.mUnitClass = None;
        });
        let Some(PlacementAction::Notify(area, change)) = step(PlacementPhase::Started(area), &mut state) else {
            panic!("notify")
        };
        owner.update(|world| {
            assert_eq!(change, crate::units::uck_kinds::ActionChange::for_unit(world, handle));
            let object = world.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap();
            assert_eq!(object.mFields.mArea, 0);
            object.mFields.mMinCount = 81;
        });
        assert!(step(PlacementPhase::Restore(area), &mut state).is_none());
        owner.update(|world| {
            let object = world.scenario().element(object).unwrap().as_object().unwrap();
            assert_eq!((object.mFields.mArea, object.mFields.mMinCount), (19, 81));
            world.scenario_mut().remove_manager(manager);
        });
    }

    #[test]
    fn area_placement_restores_filters_and_preserves_other_edits() {
        let mut o = EeScenarioObjectFields { mInAreaCheck: 5, mArea: u32::MAX, mNearCheck: 7, ..Default::default() };
        let saved = AreaFilter { check: 1, area: 6, near: 0 }.replace(&mut o);
        assert_eq!((o.mInAreaCheck, o.mArea, o.mNearCheck), (1, 6, 0));
        o.mMinCount = 42;
        saved.replace(&mut o);
        assert_eq!((o.mInAreaCheck, o.mArea, o.mNearCheck), (5, u32::MAX, 7));
        assert_eq!(o.mMinCount, 42);
    }

    #[test]
    fn off_map_skips_the_search_and_restores_only_the_filter() {
        use crate::scenario::lists::ScenarioElementKind::*;
        let owner = super::super::world_views::TestOwner::new();
        let (manager, object, placement) = owner.update(|world| {
            let store = world.scenario_mut();
            let manager = store.new_manager();
            super::super::lists::reset(store, manager, Some(manager));
            let object = store.manager(manager).unwrap().lists.list(Objects)[0];
            let effect = store.manager(manager).unwrap().lists.list(Effects)[0];
            let fields = &mut store.element_mut(effect).unwrap().as_effect_mut().unwrap().mFields;
            fields.mObject = 0;
            fields.mTaskArea = 0;
            store.element_mut(object).unwrap().as_object_mut().unwrap().mFields.mArea = 17;
            let placement = prepare_area(world, Some(manager), effect, 99u64).unwrap();
            (manager, object, placement)
        });
        assert_eq!(placement.object, object);
        assert_eq!(placement.area, 0);
        assert!(placement.search_kind.is_none());
        owner.update(|world| {
            let store = world.scenario_mut();
            let f = &mut store.element_mut(object).unwrap().as_object_mut().unwrap().mFields;
            assert_eq!((f.mArea, f.mInAreaCheck, f.mNearCheck), (0, 1, 0));
            placement.saved.replace(f);
            assert_eq!(f.mArea, 17);
            store.remove_manager(manager);
        });
    }

    #[test]
    fn creation_rechecks_class_after_completion_and_identity_after_attributes() {
        let sim_world = &mut crate::World::new();
        let f = crate::world::view_tests::fixture(sim_world);
        let handle = f.soldier_addr as u64;
        let scene = super::super::world_views::fixture_scene(None);
        assert!(matches!(
            scene.owner().update(|sim_world| scene
                .records(|records| records.creation().placed_unit(UnitHandle::from_u64(handle), None), sim_world)),
            Ok(CreatedUnit { id: 0x0100_0002, .. })
        ));
        super::super::world_views::write_world(|world| {
            world.units_mut().get_mut(f.soldier_id).unwrap().rts.mTileNode =
                Some(crate::ids::UnitId::from_parts(1, u32::MAX));
            assert!(matches!(Creation::New.apply(world, UnitHandle::from_u64(handle)),
                Some(Preparation::FinishBuilding(h)) if h == UnitHandle::from_u64(handle)));
            let class = world.unit_classes_mut().get_mut(crate::ids::ClassId::new(0)).unwrap();
            class.fields.mDomains = crate::unit_ids::EEUnitMovementFlag::kMovementAir as u8;
            assert!(
                matches!(Creation::Completed.apply(world, UnitHandle::from_u64(handle)), Some(Preparation::Orient(aircraft)) if aircraft.handle == UnitHandle::from_u64(handle))
            );
            assert!(Creation::Oriented.apply(world, UnitHandle::from_u64(handle)).is_none());

            let object = world.scenario_mut().new_element(crate::scenario::lists::ScenarioElementKind::Objects);
            let fields = &mut world.scenario_mut().element_mut(object).unwrap().as_object_mut().unwrap().mFields;
            fields.mHasAttributeCheck = 2;
            fields.mAttributeMin = 7;
            fields.mAttributeMax = 42;
            let lists = crate::scenario::store::ScenarioLists::new(world.scenario(), None);
            let search = crate::scenario::placement::Search::read(&lists, object);
            assert_eq!(search.object, object);
            assert_eq!(search.fields.mAttributeMax, 42);
            assert!(search.area.is_none());
            let creation = CreationView::new(world);
            let class = creation.class(&search, 0, None);
            assert_ne!(class, None);
            assert!(!creation.is_wall(PlayerHandle::fixture(1), class));
            assert!(matches!(
                CreationView::new(world).placed_unit(UnitHandle::from_u64(handle), Some(object)),
                Err(PendingChange { target, change, maximum: 42, random: true })
                    if change.amount == 7 && target.id == 0x0100_0002 && target.handle == UnitHandle::from_u64(handle)
            ));
            assert!(matches!(
                CreationView::new(world).placed_unit(UnitHandle::from_u64(handle), None),
                Ok(CreatedUnit { id: 0x0100_0002, .. })
            ));
            world.units_mut().remove(f.soldier_id);
            assert!(matches!(
                CreationView::new(world).placed_unit(UnitHandle::from_u64(handle), None),
                Ok(CreatedUnit { id: 0, sound: None, owner: None })
            ));
            world.scenario_mut().remove_element(object);
        });
    }

    #[test]
    fn a_created_aircraft_faces_the_map_centre() {
        let heading = heading_to_center(100., Ge2DPoint { x: 50., y: 10. });
        assert_eq!(heading.to_bits(), um_arctan2(-0., 1.).to_bits());
    }

    #[test]
    fn placement_borrows_the_class_transform_and_map_without_reentering_the_world() {
        let sim_world = &mut crate::World::new();
        use crate::unit_ids::EEUnitMovementFlag::kMovementAir;
        let f = crate::world::view_tests::fixture(sim_world);
        super::super::world_views::write_world(|world| {
            let class = world.unit_classes_mut().get_mut(crate::ids::ClassId::new(0)).unwrap();
            class.fields.mDomains = kMovementAir as u8;
            class.fields.mCruiseAltitude = 9.5;
            class.fields.mAmmunition = 13;
            class.fields.mPitchesWithTerrain = true;
            class.fields.mRollsWithTerrain = false;
            let unit = world.units_mut().get_mut(f.soldier_id).unwrap();
            unit.physical_model.location.m[2][3] = 0.25;
            unit.complex.mU0DC.x = 5.0;
            unit.complex.mU0DC.y = 4.0;

            let handle = f.soldier_addr as u64;
            let aircraft = initialize_created(world, handle).unwrap();
            assert_eq!(aircraft.handle, UnitHandle::from_u64(handle));
            assert!(aircraft.size.is_finite());
            assert_eq!(aircraft.transform.unwrap().m[2][3], 0.25);
            assert_eq!(world.units().get(f.soldier_id).unwrap().complex.mAmmunition, 13);
            let mut state = crate::scenario::run_state::EeScenarioRunState::default();
            state.mPlace.x = 1.;
            state.mPlace.y = 1.;
            let position = |s: &crate::scenario::run_state::EeScenarioRunState| {
                let m = &s.mTransformation.m;
                [m[0][3], m[1][3], m[2][3]]
            };
            assert_eq!(begin_placement(world, handle, &mut state, false), (true, false));
            assert_eq!(position(&state), [1.5, 1.5, 9.5]);
            state.mPlace.y = 0.;
            begin_placement(world, handle, &mut state, false);
            assert_eq!(position(&state), [1.5, 0.5, 0.25]);
            begin_placement(world, handle, &mut state, true);
            assert_eq!(position(&state), [5., 4., 0.25]);
            world.unit_classes_mut().get_mut(crate::ids::ClassId::new(0)).unwrap().fields.mPitchesWithTerrain = false;
            world.units_mut().get_mut(f.soldier_id).unwrap().complex.mContainer = Some(f.cargo_id);
            state.mPlace.x = -10000.0;
            assert_eq!(destination(world, UnitHandle::from_u64(handle), &mut state, false), None);
            state.mPlace.x = 1.;
            let container = world.units().key_of(f.cargo_id);
            assert!(container.is_some());
            assert_eq!(
                destination(world, UnitHandle::from_u64(handle), &mut state, false),
                Some(Destination::Unload { container, id: 0x0100_0002 })
            );
        });
    }

    #[test]
    fn aircraft_placement_centres_the_tile_and_uses_cruise_only_below_ground() {
        let mut t = GeTransformation::IDENTITY;
        t.m[2][3] = -1.;
        let p = Ge2DPoint { x: 6., y: 2. };
        set_tile_position(&mut t, p, Some(0.25), true, || 3.125);
        assert_eq!([t.m[0][3], t.m[1][3], t.m[2][3]], [6.5, 2.5, 3.125]);
        set_tile_position(&mut t, p, Some(3.125), true, || panic!("already high enough"));
        assert_eq!(t.m[2][3], 3.125);
        set_tile_position(&mut t, p, Some(-2.5), false, || panic!("land"));
        assert_eq!(t.m[2][3], -2.5);
        set_tile_position(&mut t, Ge2DPoint { x: -10000., y: 1. }, None, false, || panic!("unset"));
        assert_eq!([t.m[0][3], t.m[1][3], t.m[2][3]], [-10000., -10000., -2.5]);
    }

    #[test]
    fn only_planes_and_planet_spaceships_with_fuel_or_a_base_circle() {
        for category in [3, 0x22] {
            assert_eq!(placement_action(category, 0, || false), 5000);
            assert_eq!(placement_action(category, 1, || panic!("airborne with fuel")), 1008);
            assert_eq!(placement_action(category, 0, || true), 1008);
        }
        assert_eq!(placement_action(0, 1, || panic!("land unit")), 5000);
    }
}
