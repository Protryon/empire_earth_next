//! EEUnit movement, life, gathering and footprint queries. Calls that can
//! mutate or reenter the world run between short-lived record borrows.

#![allow(clippy::unnecessary_cast)]

use crate::ids::{PlayerHandle, UnitClassHandle, UnitHandle};

/// the off-map tile
pub(super) const OFF_MAP: i64 = -10000;
/// `kUnitTypeFarm`, `kUnitCategoryLandCitizen`, `kUnitCategoryNavalCitizen`, `kUnitCategoryNaval`,
/// `kUnitCategoryResource`
const UNIT_TYPE_FARM: u32 = ee_data::known::unit::B_FARM as u32;
const CATEGORY_LAND_CITIZEN: i64 = 6;
const CATEGORY_NAVAL_CITIZEN: i64 = 0x16;
const CATEGORY_NAVAL: i64 = 4;
const CATEGORY_RESOURCE: i64 = 1;
/// `kResourceAny`, the resources' end
const RESOURCE_ANY: i64 = 1;
const RESOURCES_END: i64 = 7;
/// `kTerrainDeepWater`
const TERRAIN_DEEP_WATER: i64 = 1;

/// Read together before any off-map, visibility or movement callback.
#[derive(Default)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct MoveOrigin {
    release: Option<super::cu_records::FinalRelease>,
    pub coords: (i64, i64),
    pub regions: Option<crate::world::map::UnitRegionsId>,
    pub on_tile: bool,
    pub complex: bool,
    pub owner: Option<crate::ids::PlayerHandle>,
    pub(super) visibility: MoveVisibility,
}

#[derive(Default, Debug, PartialEq, Clone, Copy)]
pub(super) struct MoveVisibility {
    pub draw: bool,
    pub sight_origin: Option<(i32, i32)>,
}

fn finish_collision(world: &mut crate::World, unit: UnitHandle, complex: bool) -> MoveVisibility {
    if complex {
        crate::units::eu_more::record::UnitEdit::FinishCollisionPass.apply_in(world, unit);
    }
    let Some(u) = crate::units::rec::unit_in(world, unit) else { return MoveVisibility::default() };
    let viewer = crate::world::WorldView::from_world(world).and_then(|w| w.current_player()).map(|p| p.key());
    let owner = u.rts.mPlayer.and_then(|id| world.player_key(id));
    let sight_origin =
        (u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT).then_some((u.rts.mTileX, u.rts.mTileY));
    let draw = u.unit.mHitPoints != 0
        && !viewer.is_some_and(|v| super::uu_reads::cloaked_enemy_in(world, u, Some(v)))
        && ((viewer.is_some() && viewer == owner) || sight_origin.is_none() || !u.complex.mIsFoundation);
    MoveVisibility { draw, sight_origin }
}

impl MoveOrigin {
    pub(super) fn read(world: &crate::World, unit: &crate::world::Unit) -> Self {
        let map = world.map();
        Self {
            release: None,
            visibility: MoveVisibility::default(),
            coords: (i64::from(unit.rts.mTileX), i64::from(unit.rts.mTileY)),
            regions: map.and_then(|m| m.unit_regions_id()),
            on_tile: unit.rts.mTile.and_then(|pos| map?.tile_at_pos(pos)).is_some(),
            complex: world.units().handle_of_opt(unit.unit.mComplexUnit) != 0,
            owner: unit.rts.mPlayer.and_then(|id| world.player_key(id)),
        }
    }
}

/// Marking and coordinate writes are consecutive. The map tile itself is
/// resolved later, after the original hidden-unit check.
pub(super) fn set_moved_coordinates(unit: &mut crate::world::Unit, (x, y): (i64, i64)) {
    const HIDDEN_FLAG_MOVED: u8 = 16;
    unit.hidden_flags.fetch_or(HIDDEN_FLAG_MOVED, std::sync::atomic::Ordering::Relaxed);
    unit.rts.mTileY = y as i32;
    unit.rts.mTileX = x as i32;
}

/// The live map can be unpublished during setup or teardown. Only a
/// standalone session may relocate on installed terrain without a header.
pub(super) fn movement_map_ready(world: &crate::World) -> bool {
    match crate::world::WorldView::from_world(world) {
        Some(view) => view.map_handle().is_some(),
        None => super::rec::standalone_orders(world),
    }
}

/// The hidden-unit test must observe the new coordinates and the old tile.
pub(super) fn write_position(world: &mut crate::World, unit: UnitHandle, to: (i64, i64)) -> Option<bool> {
    if crate::units::cu_records::Change::MoveCoordinates(to).apply(world, Some(unit)) {
        crate::units::hidden::update_hidden_in(world, unit);
    }
    crate::units::rec::unit_in(world, unit)?;
    if !movement_map_ready(world) {
        return None;
    }
    crate::units::eu_more::record::UnitEdit::Tile(to.0 as u32, to.1 as u32).apply_in(world, unit);
    Some(crate::units::rec::unit_in(world, unit)?.rts.mTile.is_some())
}

pub(super) fn begin_move(
    world: &mut crate::World,
    unit: impl Into<crate::units::rec::UnitRef>,
    to: (i64, i64),
    update: bool,
) -> Option<MoveOrigin> {
    let row = unit.into();
    let unit = row.handle;
    let record = row.get_in(world.units());
    let coords = record.map_or((0, 0), |u| (i64::from(u.rts.mTileX), i64::from(u.rts.mTileY)));
    if coords == to {
        return None;
    }
    if !update {
        write_position(world, UnitHandle::from_u64(unit)?, to);
        return None;
    }
    let origin = record.map(|u| MoveOrigin::read(world, u)).unwrap_or_default();
    Some(origin.prepare(world, UnitHandle::from_u64(unit)?, to))
}

impl MoveOrigin {
    /// Only a final release interrupts the collision pass. List maintenance
    /// itself needs no callback and shares the origin read.
    fn prepare(mut self, world: &mut crate::World, unit: UnitHandle, to: (i64, i64)) -> Self {
        use super::player_lists::{move_off_map, OffMapOp};
        if to.0 == OFF_MAP {
            let (x, y) = self.coords;
            let time = world.simulation_time_ms();
            let op = OffMapOp::Add { unit, x: x as i32, y: y as i32, time };
            self.release = self.owner.and_then(|owner| move_off_map(world, owner, op));
        } else if self.coords.0 == OFF_MAP {
            self.release = self.owner.and_then(|owner| move_off_map(world, owner, OffMapOp::Remove { unit }));
        }
        if self.release.is_none() {
            self.visibility = finish_collision(world, unit, self.complex);
        }
        self
    }
}

/// Each phase releases its world borrow before a callback can reenter movement.
pub(super) trait Relocation {
    fn release_off_map(&mut self, release: super::cu_records::FinalRelease, sim_world: &mut crate::World);
    fn refresh_visibility(&mut self, visibility: MoveVisibility, to: (i64, i64), sim_world: &mut crate::World);
    fn leave(&mut self, origin: &MoveOrigin, to: (i64, i64), sim_world: &mut crate::World) -> bool;
    /// A leaf edit only. No movement callbacks while the world is borrowed.
    fn relocate(&mut self, world: &mut crate::World, unit: UnitHandle, to: (i64, i64)) -> Option<bool> {
        write_position(world, unit, to)
    }
    fn enter_region(&mut self, class: Option<UnitClassHandle>, to: (i64, i64), sim_world: &mut crate::World);
}

pub(super) fn within_region((ox, oy): (i64, i64), (x, y): (i64, i64), size: i32) -> bool {
    size > 0
        && (ox as i32).wrapping_div(size) == (x as i32).wrapping_div(size)
        && (oy as i32).wrapping_div(size) == (y as i32).wrapping_div(size)
}

fn activate_on_entry(world: &mut crate::World, unit: u64) {
    let Some(u) = crate::units::rec::unit_in(world, unit) else { return };
    let class = u.unit.mUnitClass.and_then(|id| world.class(id));
    let Some(cx) = u.unit.mComplexUnit.and_then(|id| world.units().get(id)) else { return };
    if cx.complex.mPreviousPart.is_none() && (class.is_none_or(|c| !c.fields.mIsInactive) || u.unit.mHitPoints <= 0) {
        let handle = cx.as_handle();
        crate::app::active_ffi::queue_unit_in(world, handle, true);
    }
}

struct AfterMove {
    activate: bool,
    resort: bool,
}

impl AfterMove {
    fn finish(self, world: &mut crate::World, unit: UnitHandle) {
        if self.activate {
            activate_on_entry(world, unit.raw_u64());
        }
        if self.resort {
            super::placement::Change::Resort.apply_in(world, unit.raw_u64());
        }
    }
}

enum MoveEdit {
    Begin { update: bool },
    Collision(MoveOrigin),
    Place { same_region: bool, after: AfterMove },
    Finish(AfterMove),
}

enum MoveStage {
    Edit(MoveEdit),
    Origin(MoveOrigin),
    Enter { class: Option<UnitClassHandle>, after: AfterMove },
    Done,
}

impl MoveEdit {
    fn apply(self, world: &mut crate::World, h: &mut impl Relocation, unit: UnitHandle, to: (i64, i64)) -> MoveStage {
        match self {
            Self::Begin { update } => {
                return begin_move(world, unit, to, update).map_or(MoveStage::Done, MoveStage::Origin)
            }
            Self::Collision(mut origin) => {
                origin.visibility = finish_collision(world, unit, origin.complex);
                return MoveStage::Origin(origin);
            }
            Self::Place { same_region, after } => {
                // Missing maps cancel the move, while an off-map destination
                // can still change the unit's ordered position.
                match h.relocate(world, unit, to) {
                    None => return MoveStage::Done,
                    Some(false) => {
                        if after.resort {
                            super::placement::Change::Resort.apply_in(world, unit.raw_u64());
                        }
                        return MoveStage::Done;
                    }
                    Some(true) => {}
                }
                // Adding tiles only retains references. Within a region
                // no callback separates that edit from activation and sort.
                let class = super::rec::unit_class_handle_in(world, unit);
                super::uck_dispatch::add_to_tiles(world, super::unit_queries::UnitQueries { unit: Some(unit), class });
                if !same_region {
                    return MoveStage::Enter { class, after };
                }
                after.finish(world, unit.raw_u64());
            }
            Self::Finish(after) => after.finish(world, unit.raw_u64()),
        }
        MoveStage::Done
    }
}

fn update_move(
    owner: &mut impl super::eu_more::UnitRecords,
    h: &mut impl Relocation,
    unit: UnitHandle,
    mut stage: MoveStage,
    to: (i64, i64),
    sim_world: &mut crate::World,
) {
    loop {
        stage = match stage {
            MoveStage::Edit(edit) => owner.records(|world| edit.apply(world, h, unit, to), sim_world),
            MoveStage::Origin(mut origin) => {
                if let Some(release) = origin.release.take() {
                    h.release_off_map(release, sim_world);
                    MoveStage::Edit(MoveEdit::Collision(origin))
                } else {
                    h.refresh_visibility(origin.visibility, to, sim_world);
                    let same_region = h.leave(&origin, to, sim_world);
                    let after = AfterMove {
                        activate: !origin.on_tile && origin.complex,
                        resort: (origin.on_tile || origin.coords.0 == OFF_MAP) && origin.coords.0 != to.0,
                    };
                    MoveStage::Edit(MoveEdit::Place { same_region, after })
                }
            }
            MoveStage::Enter { class, after } => {
                h.enter_region(class, to, sim_world);
                // Membership and influence callbacks may move or remove
                // the unit. Only re-resolve it if there is work left.
                if !after.activate && !after.resort {
                    return;
                }
                MoveStage::Edit(MoveEdit::Finish(after))
            }
            MoveStage::Done => return,
        };
    }
}

pub(super) fn selected_refresh_in(
    world: &crate::World,
    unit: u64,
    require_tile: bool,
) -> Option<crate::world::ui_posts::IconRefresh> {
    use crate::units::rec;
    let record = rec::unit_in(world, unit)?;
    if require_tile && record.rts.mTileNode.is_none() {
        return None;
    }
    let local = crate::world::WorldView::from_world(world)?.current_player()?.handle();
    if rec::player_handle_in(world, record.rts.mPlayer) != local {
        return None;
    }
    (crate::units::cu_records::Query::Selected.get(world, unit) != 0).then(crate::world::ui_posts::IconRefresh::new)
}

/// Activation is a local list edit. Only a selected unit needs a UI post
/// after the caller releases the World, even when the value did not change.
pub(crate) fn set_points_in(
    world: &mut crate::World,
    unit: u64,
    points: i64,
) -> Option<crate::world::ui_posts::IconRefresh> {
    let key = world.units().id_of_handle(unit)?;
    set_points_key(world, key, points)
}

fn set_points_key(
    world: &mut crate::World,
    key: crate::ids::UnitId,
    points: i64,
) -> Option<crate::world::ui_posts::IconRefresh> {
    let u = world.units_mut().get_mut(key)?;
    if i64::from(u.unit.mHitPoints) != points {
        u.unit.mHitPoints = points as i32;
    }
    let unit = u.as_handle();
    let complex = u.unit.mComplexUnit;
    let class = u.unit.mUnitClass;
    if u.unit.mHitPoints <= 0 && class.and_then(|id| world.class(id)).is_some_and(|class| class.fields.mIsInactive) {
        let handle = world.units().handle_of_opt(complex);
        if handle != 0 {
            crate::app::active_ffi::queue_unit_in(world, handle, true);
        }
    }
    selected_refresh_in(world, unit, true)
}

pub(super) enum DepartureStart {
    Complex,
    Exhausted,
    OffMap { tile: u64, player: Option<crate::ids::PlayerHandle> },
    Sight { tile: u64, at: [u32; 2] },
    Marked(DeathPhase),
}

fn sight_origin(u: &crate::world::Unit) -> Option<(u32, u32)> {
    (u.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT)
        .then_some((u.rts.mTileX as u32, u.rts.mTileY as u32))
}

impl super::step::UnitStep<'_> {
    /// Only off-map removal and sight updates can intervene before marking
    /// the unit. Keep a simple on-map death in the same edit as its HP check.
    pub(super) fn start_death(&mut self, killed: bool) -> Option<DepartureStart> {
        let u = super::rec::unit_in(self.world, self.handle)?;
        if u.unit.mHitPoints == 0 {
            return None;
        }
        let tile = u.rts.mTile.and_then(|t| self.world.map()?.tile_at_pos(t)).map_or(0, |t| t.as_handle() as u64);
        if i64::from(u.rts.mTileX) == OFF_MAP {
            let player = super::rec::player_handle_in(self.world, u.rts.mPlayer);
            return Some(DepartureStart::OffMap { tile, player: PlayerHandle::from_u64(player) });
        }
        if let Some((x, y)) = sight_origin(u) {
            return Some(DepartureStart::Sight { tile, at: [x, y] });
        }
        Some(DepartureStart::Marked(self.mark_dead(killed)))
    }
}

/// Effect and audio delivery can change the class or retire the unit.
/// Without them the resource edit and sight origin belong to the health edit.
pub(super) enum DeathPhase<S = (u32, u32)> {
    Effect(u64),
    Sound { link: u64, class: Option<UnitClassHandle> },
    Ready { complex: bool, sight: Option<S> },
}

impl super::step::UnitStep<'_> {
    pub(super) fn mark_dead(&mut self, killed: bool) -> DeathPhase {
        super::eu_more::record::UnitEdit::HitPoints(0).apply_in(self.world, self.handle);
        let complex = super::rec::complex_handle_in(self.world, crate::ids::UnitHandle::opt_u64(self.handle)) != 0;
        if killed && !complex {
            let effect = super::rec::unit_and_class_in(self.world, self.handle)
                .and_then(|(_, c)| c)
                .map(|c| c.links.mDeathEffect)
                .filter(|e| !e.is_null())
                .map(|e| e.raw() as u64);
            match effect {
                Some(effect) => DeathPhase::Effect(effect),
                None => self.death_sound(),
            }
        } else {
            DeathPhase::Ready { complex, sight: self.finish_death() }
        }
    }

    /// Resolve the cue after effects have been delivered. Without a sound
    /// there is no further callback before resource and sight changes.
    pub(super) fn death_sound(&mut self) -> DeathPhase {
        let link = super::audio::UnitCue::Death.handle(self.world, crate::ids::UnitHandle::opt_u64(self.handle));
        if link == 0 {
            DeathPhase::Ready { complex: false, sight: self.finish_death() }
        } else {
            DeathPhase::Sound { link, class: super::rec::unit_class_handle_in(self.world, self.handle) }
        }
    }

    pub(super) fn finish_death(&mut self) -> Option<(u32, u32)> {
        let (u, class) = super::rec::unit_and_class_in(self.world, self.handle)?;
        let sight = sight_origin(u);
        if class.is_some_and(|c| loses_resource(i64::from(c.fields.mCategory), c.fields.mUnitType)) {
            super::eu_more::record::UnitEdit::ResourceAmount(0).apply_in(self.world, self.handle);
        }
        sight
    }
}

pub(super) struct CameraRelease {
    pub camera: std::sync::Arc<crate::world::camera_targets::CameraTargets>,
    pub slot: u32,
    pub id: u32,
    pub unit: u64,
    pub release: super::cu_records::Release<()>,
}

impl super::step::UnitStep<'_> {
    /// A retained target needs no callback. A last holder must finish
    /// destruction before clearing this slot or inspecting the next one.
    pub(super) fn release_camera(self, slots: &mut std::ops::Range<u32>) -> Option<CameraRelease> {
        use super::ffi::UnitLookup;
        self.key?;
        let world = self.world;
        for slot in slots.by_ref() {
            let camera = &world.shared.camera;
            if UnitLookup::Live.resolve_in(world, camera.unit(slot)) as u64
                != crate::ids::UnitHandle::opt_u64(self.handle)
            {
                continue;
            }
            // The camera can change independently. Drop the holder the
            // release actually observes, which can differ from the match.
            let id = camera.unit(slot);
            let unit = UnitLookup::Live.resolve_in(world, id) as u64;
            let release = super::step::UnitStep::for_tick(world, unit).release(|_, _| ());
            match release {
                None | Some(super::cu_records::Release::Retained(())) => world.shared.camera.finish_release(slot, id),
                Some(release) => {
                    return Some(CameraRelease { camera: world.shared.camera.clone(), slot, id, unit, release })
                }
            }
        }
        None
    }
}

#[derive(Clone, Copy)]
pub(super) enum Departure {
    /// Mark the generation dying and select the unit's kill implementation.
    Dying {
        killed: bool,
    },
    /// Base death, including the last stage of complex teardown.
    Death {
        killed: bool,
    },
    Gather {
        amount: i32,
    },
}

impl Departure {
    /// Gathering hides an exhausted resource without touching camera targets.
    /// A death always releases the camera, even when the unit has no dot.
    pub(super) fn begin(self, step: &mut super::step::UnitStep<'_>) -> Option<DepartureStart> {
        match self {
            Self::Dying { killed } => {
                let key = step.key?;
                let units = step.world.units_mut();
                units.mark_dying(key);
                if units.get(key)?.rts.mObjectKind.mValue == super::kinds::EE_OBJECT_COMPLEX_UNIT {
                    return Some(DepartureStart::Complex);
                }
                step.start_death(killed)
            }
            Self::Death { killed } => step.start_death(killed),
            Self::Gather { amount } => take_resource(step.world, crate::ids::UnitHandle::opt_u64(step.handle), amount)
                .then_some(DepartureStart::Exhausted),
        }
    }
}

pub(super) trait UnitLife {
    /// Hide the departing unit and finish camera releases. Returns true
    /// when the owner still needs a UnitTaken notification.
    fn depart(&mut self, cause: Departure, sim_world: &mut crate::World) -> bool;
    fn taken(&mut self, keep: bool, sim_world: &mut crate::World);
    fn remove(&mut self, sim_world: &mut crate::World);
}

pub(super) fn loses_resource(category: i64, unit_type: u32) -> bool {
    unit_type == UNIT_TYPE_FARM || matches!(category, CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
}

fn kill(h: &mut impl UnitLife, killed: bool, keep_research: bool, other: bool, sim_world: &mut crate::World) {
    if h.depart(Departure::Death { killed }, sim_world) {
        h.taken(keep_research || other, sim_world)
    }
}

/// The class used for gather-point capture belongs to the same source
/// that passed the gather test. No other query intervenes.
pub fn gather_class_in(
    world: &crate::World,
    units: (u64, u64),
    tile: (i64, i64),
    flags: (bool, bool),
) -> Option<Option<UnitClassHandle>> {
    let (unit, class) = crate::units::rec::unit_and_class_in(world, units.0)?;
    let target = if units.1 == 0 { unit } else { crate::units::rec::unit_in(world, units.1)? };
    can_gather(world, unit, class.map_or(0, |c| i64::from(c.fields.mCategory)), target, tile, flags)
        .then(|| class.map(crate::world::UnitClass::as_handle))
}

/// All gather decisions are reads. Keep the source, target, classes and
/// players in the same world borrow, including the staged owner handles.
fn can_gather(
    world: &crate::World,
    unit: &crate::world::Unit,
    category: i64,
    target: &crate::world::Unit,
    (x, y): (i64, i64),
    (visible, ignore_amount): (bool, bool),
) -> bool {
    use crate::units::rec::player_handle_in;
    let player = unit.rts.mPlayer.and_then(|id| world.player(id));
    if !visible {
        if !movement_map_ready(world) {
            return false;
        }
        let tile = world.map().and_then(|m| m.tile(i64::from(x as u32), i64::from(y as u32)));
        if !tile.zip(player).is_some_and(|(t, p)| t.visibility(p.raw_id() as usize) > 0 || p.rts.mSeesAll) {
            return false;
        }
    }
    let stats = |u: &crate::world::Unit| world.upgrade(crate::ids::StatsHandle::opt_u64(u.unit.mStats));
    let kind = i64::from(target.unit.mResourceType);
    if stats(unit).is_none_or(|s| s.fields.mCarryAmount <= 0)
        || (!ignore_amount && target.unit.mResourceAmount <= 0)
        || kind <= RESOURCE_ANY
        || kind >= RESOURCES_END
    {
        return false;
    }

    let class = target.unit.mUnitClass.and_then(|id| world.class(id));
    let target_category = class.map_or(0, |c| i64::from(c.fields.mCategory));
    let same_player = player_handle_in(world, unit.rts.mPlayer) == player_handle_in(world, target.rts.mPlayer);
    let enemy = || {
        !same_player
            && player
                .zip(target.rts.mPlayer.and_then(|id| world.player(id)))
                .is_some_and(|(mine, theirs)| mine.saved.mEnemies[theirs.raw_id() as usize] != 0)
    };
    match category {
        CATEGORY_LAND_CITIZEN if class.is_some_and(|c| c.fields.mUnitType == UNIT_TYPE_FARM) => {
            same_player
                && target.unit.mComplexUnit.and_then(|id| world.units().get(id)).is_some_and(|cx| cx.complex.mIsBuilt)
                && stats(target).is_some_and(|s| target.unit.mHitPoints == s.fields.mMaxHitPoints)
        }
        CATEGORY_LAND_CITIZEN => {
            let tile = target.rts.mTile.and_then(|pos| world.map()?.tile_at_pos(pos));
            !tile.is_some_and(|t| i64::from(t.terrain_type()) == TERRAIN_DEEP_WATER)
                && !matches!(target_category, CATEGORY_LAND_CITIZEN | CATEGORY_NAVAL_CITIZEN)
                && (enemy() || target.unit.mHitPoints == 0)
        }
        CATEGORY_NAVAL_CITIZEN => target_category == CATEGORY_NAVAL && enemy(),
        _ => false,
    }
}

/// Find the first matching continent tile in column-major order. The original
/// tile is also the fallback when the footprint lies outside the map.
fn find_area_tile(
    origin: (i64, i64),
    complex_origin: Option<(i64, i64)>,
    size: i64,
    range: i64,
    bounds: (u32, u32),
    mut matches: impl FnMut(i32, i32) -> bool,
) -> (i64, i64) {
    // Complex units look up the initial continent even at size one.
    // On a sparse map that lookup can emit hull capture records.
    let (tx, ty) = complex_origin.unwrap_or(origin);
    if complex_origin.is_none() && size <= 1 {
        return origin;
    }
    if !matches(origin.0 as i32, origin.1 as i32) && size > 1 {
        for x in tx - range..tx + size + range {
            if x as u32 >= bounds.0 {
                continue;
            }
            for y in ty - range..ty + size + range {
                if (y as u32) < bounds.1 && matches(x as i32, y as i32) {
                    return (x, y);
                }
            }
        }
    }
    origin
}

/// The complex-unit overload uses the carrier's tile and footprint for
/// the initial check, but searches around the passenger's original tile.
pub(crate) fn area_tile_in(
    world: &crate::World,
    cm: &crate::astar::cm::EeAStarCmRecord,
    unit: u64,
    land: bool,
    range: i64,
    complex: bool,
) -> (i64, i64) {
    let unit = world.units().get_by_handle(unit);
    let carrier = if complex { unit.and_then(|u| world.units().get(u.complex.mContainer?)) } else { None };
    let source = carrier.or(unit);
    let coords =
        |u: Option<&crate::world::Unit>| u.map_or((0, 0), |u| (i64::from(u.rts.mTileX), i64::from(u.rts.mTileY)));
    let size = source.and_then(|u| world.class(u.unit.mUnitClass?)).map_or(0, |c| i64::from(c.fields.mTileSize));
    find_area_tile(coords(source), complex.then(|| coords(unit)), size, range, (cm.width, cm.height), |x, y| {
        cm.category_at(world, x, y) == Some(u8::from(land))
    })
}

/// GetNearestFootprintTile compares only edge tiles, keeping the first on ties.
pub(crate) fn nearest_footprint_tile((mx, my): (i32, i32), (tx, ty): (i32, i32), size: i32) -> (f32, i64, i64) {
    let squared = |x, y| {
        let dx = mx.wrapping_sub(x);
        let dy = my.wrapping_sub(y);
        dx.wrapping_mul(dx).wrapping_add(dy.wrapping_mul(dy)) as f32
    };
    let mut best = squared(tx, ty);
    let mut out = (i64::from(tx), i64::from(ty));
    if size <= 1 {
        return (best, out.0, out.1);
    }
    let mut x = tx;
    while x < tx + size {
        let mut y = ty;
        while y < ty + size {
            let distance = squared(x, y);
            if distance < best {
                best = distance;
                out = (i64::from(x), i64::from(y));
            }
            if x > tx && x < tx + size - 1 {
                y += size - 2;
            }
            y += 1;
        }
        x += 1;
    }
    (best, out.0, out.1)
}

pub(super) fn take_resource(world: &mut crate::World, unit: u64, amount: i32) -> bool {
    use crate::units::eu_more::record::UnitEdit;
    use crate::units::rec;
    UnitEdit::TakeResource(amount).apply_in(world, unit);
    if rec::unit_in(world, unit).is_some_and(|u| u.unit.mResourceAmount > 0) {
        return false;
    }
    UnitEdit::ResourceAmount(0).apply_in(world, unit);
    rec::unit_and_class_in(world, unit)
        .and_then(|(_, c)| c)
        .is_some_and(|c| i64::from(c.fields.mCategory) == CATEGORY_RESOURCE)
}

fn deplete_resource(h: &mut impl UnitLife, amount: i64, sim_world: &mut crate::World) {
    if h.depart(Departure::Gather { amount: amount as i32 }, sim_world) {
        h.taken(false, sim_world);
        h.remove(sim_world);
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;
    use crate::units::cu_fwd_view::OwnedLiveUnit;
    use crate::units::eu_more::Game;
    use crate::world::game_hooks::GameWorld;

    pub fn move_to_in(owner: &dyn GameWorld, unit: u64, to: (i64, i64), update: bool, sim_world: &mut crate::World) {
        let Some(unit) = UnitHandle::from_u64(unit) else { return };
        update_move(
            &mut Game::for_owner(owner),
            &mut OwnedLiveUnit { owner, unit: Some(unit) },
            unit,
            MoveStage::Edit(MoveEdit::Begin { update }),
            to,
            sim_world,
        )
    }
    pub(crate) fn finish_move(
        owner: &dyn GameWorld,
        unit: u64,
        origin: MoveOrigin,
        to: (i64, i64),
        sim_world: &mut crate::World,
    ) {
        let Some(unit) = UnitHandle::from_u64(unit) else { return };
        update_move(
            &mut Game::for_owner(owner),
            &mut OwnedLiveUnit { owner, unit: Some(unit) },
            unit,
            MoveStage::Origin(origin),
            to,
            sim_world,
        )
    }
    pub fn set_hit_points_in(owner: &dyn GameWorld, unit: u64, points: i64, sim_world: &mut crate::World) {
        // Caller-facing health changes can refresh the currently selected
        // unit. The icon listener may read health and activation immediately.
        crate::units::cu_body::CommandChange::Health { unit: crate::ids::UnitHandle::from_u64(unit), points }
            .run(owner, sim_world);
    }
    pub(crate) fn kill_in(
        owner: &dyn GameWorld,
        unit: u64,
        killed: bool,
        keep_research: bool,
        other: bool,
        sim_world: &mut crate::World,
    ) {
        super::kill(
            &mut OwnedLiveUnit { owner, unit: crate::ids::UnitHandle::from_u64(unit) },
            killed,
            keep_research,
            other,
            sim_world,
        )
    }
    pub(crate) fn deplete_resource_in(owner: &dyn GameWorld, unit: u64, amount: i64, sim_world: &mut crate::World) {
        super::deplete_resource(
            &mut OwnedLiveUnit { owner, unit: crate::ids::UnitHandle::from_u64(unit) },
            amount,
            sim_world,
        )
    }
    pub(crate) fn nearest_tile_in(world: &crate::World, (unit, other): (u64, u64)) -> (f32, i64, i64) {
        nearest_tile_from(world, crate::units::rec::unit_in(world, unit), other)
    }

    pub(crate) fn nearest_tile_from(
        world: &crate::World,
        source: Option<&crate::world::Unit>,
        other: u64,
    ) -> (f32, i64, i64) {
        let coords = |u: &crate::world::Unit| (u.rts.mTileX, u.rts.mTileY);
        let target = if other == 0 { source } else { crate::units::rec::unit_in(world, other) };
        let source = source.map(coords).unwrap_or_default();
        let (target, size) = target
            .map(|u| {
                (coords(u), u.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |c| c.fields.mTileSize as i32))
            })
            .unwrap_or_default();
        nearest_footprint_tile(source, target, size)
    }
}

#[cfg(test)]
#[path = "eu_body_tests.rs"]
mod tests;
