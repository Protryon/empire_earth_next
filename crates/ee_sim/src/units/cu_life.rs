//! `EEComplexUnit`'s life-cycle bodies over its members (the units' lane, round 7; were EEComplexUnit.cpp): `CopyFrom`,
//! `ResetEEComplexUnit`, `Init`, `FreeNode`, `SwapGraphic`, `ClearGoals`, `StepAside`, `IsNextToTile`,
//! `UpdateFanaticismColor`, `GetChecksum`. The host operations keep the original callback order. Consecutive record
//! writes share a borrow between callbacks. The choices, loops and arithmetic are here.

// `c_long` is 32 bits on Windows and 64 elsewhere: the casts are needed there
#![allow(clippy::unnecessary_cast)]

mod aside;
mod copy;
mod fanaticism;
mod reset;

use crate::ids::GraphicObjectHandle;
use crate::ids::TechnologyId;
use crate::ids::{BehaviorId, GoalId, PlayerHandle, UnitClassHandle, UnitHandle};
use crate::unit_ids::EEUnitActionID;
use crate::unit_ids::EEUnitGoalKind;
use crate::unit_ids::{Domains, EEUnitCategory};
use crate::units::cu_body::*;
#[cfg(test)]
use crate::units::cu_records::Field;
use crate::units::cu_records::{Change, ClassField, FloatField, LinkedUnit, Query};
use crate::units::unit_bulk::{EeUnitsComplexCopyIn, EeUnitsComplexResetIn};
use crate::world::unit_fields::{EeUnitsComplexUnitFields, EeUnitsOrbital, EeUnitsRtsUnitFields, EeUnitsWheel};
use ee_data::known;

#[cfg(test)]
pub use aside::is_next_to_tile;
pub(super) use aside::next_to_tile;
pub use aside::step_aside;
#[cfg(test)]
use aside::AsideRecords;
pub(super) use copy::inherited_behavior;
#[cfg(test)]
use copy::CopyPair;
pub use copy::{copy_from, CopyStep, PassengerTransfer, UpgradeLimits};
#[cfg(test)]
use fanaticism::fanaticism_pulse;
#[cfg(test)]
pub use fanaticism::update_fanaticism_color;
pub(super) use fanaticism::{diagnostic_checksum, record_checksums, PulseSample, PulseTint};
pub use fanaticism::{tile_physics_checksum, tile_physics_parts, FanaticismColors};
pub use reset::init;
#[cfg(test)]
pub use reset::reset;
pub(super) use reset::{CollisionFlags, InitialPlacement, UnitReset};
#[cfg(test)]
use reset::{ResetBoundary, ResetStage};

fn copy_state(dst: &mut EeUnitsComplexUnitFields, src: &EeUnitsComplexUnitFields, same_size: bool) {
    if same_size {
        dst.angular_velocity = src.angular_velocity;
        dst.orientation = src.orientation;
    }
    dst.initial_contact_location = src.initial_contact_location;
    dst.initial_contact_heading = src.initial_contact_heading;
    dst.unit_variables.clone_from(&src.unit_variables);
    dst.behavior = src.behavior;
}

/// Plain writes in the gaps between calls that can re-enter the unit host.
/// Each phase gets one borrow of the record and leaves later phases untouched.
pub(crate) fn reset_collections(cx: &mut EeUnitsComplexUnitFields) {
    cx.build_queue.clear();
    cx.citizen_build_queue.clear();
    cx.bounded_path_tiles.clear();
    cx.cargo.clear();
}

pub(crate) fn reset_map_state(cx: &mut EeUnitsComplexUnitFields) {
    cx.unit_variables.clear();
    cx.unit_variables.resize(crate::world::unit_fields::UNIT_VARIABLES, 0);
    cx.last_map_position = Default::default();
    cx.u0dc.x = -10000.0;
    cx.u0dc.y = -10000.0;
}

pub(crate) fn reset_links(cx: &mut EeUnitsComplexUnitFields) {
    cx.launcher_class = None;
    cx.owner = None;
    cx.active_group = None;
    cx.previous_part = None;
    cx.next_part = None;
    cx.home_base = None;
    cx.container = None;
    cx.sound = None;
    cx.collision_tile.x = -10000;
    cx.collision_tile.y = -10000;
    cx.projectile_start = Default::default();
    cx.active_goal = None;
    cx.goal_state = None;
    cx.conversion_effect.value = u32::MAX;
    cx.heal_effect.value = u32::MAX;
    cx.blocking_unit = None;
    cx.patrol_group = None;
    cx.turret_angles.clear();
    cx.orbitals.clear();
    cx.wheels.clear();
    cx.gathered_resource = None;
    cx.last_resource = None;
    cx.command = None;
    cx.last_attacker = None;
}

pub(crate) fn reset_appearance(cx: &mut EeUnitsComplexUnitFields) {
    cx.angular_velocity = Default::default();
    cx.orientation = cx.angular_velocity;
    cx.color = ee_base::math::types::GeColor { red: 1.0, green: 1.0, blue: 1.0 };
    cx.mine = None;
}

pub(crate) fn reset_after_release(cx: &mut EeUnitsComplexUnitFields) {
    cx.herd = None;
    cx.holder = None;
    cx.fire_effect.value = 0;
}

const BEHAVIOR_HARASS: BehaviorId = BehaviorId::new(3);
const BEHAVIOR_CAUTIOUS: BehaviorId = BehaviorId::new(4);
const BEHAVIOR_DEFAULT: BehaviorId = BehaviorId::new(5);
/// a full turn (the reset's heading)
const TWO_PI: f32 = 6.283_185_5;

struct S<'h, H: CuHost + ?Sized> {
    h: &'h mut H,
    unit: Option<UnitHandle>,
}

#[cfg(test)]
fn bits(v: f32) -> i64 {
    i64::from(v.to_bits())
}

/// Reset falls back to the table default only for a classless unit.
pub(super) fn reset_behavior(
    has_class: bool,
    class: Option<BehaviorId>,
    available: impl Fn(&BehaviorId) -> bool,
) -> Option<BehaviorId> {
    (if has_class { class } else { Some(BEHAVIOR_DEFAULT) }).filter(available)
}

/// The unit whose model goes after its record was reset or its parts were freed.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct PendingModelRelease {
    pub(super) key: crate::ids::UnitId,
}

impl PendingModelRelease {
    pub(super) fn free_parts(step: super::step::UnitStep<'_>) -> Self {
        let key = step.key.expect("live unit");
        let unit = step.world.units_mut().get_mut(key).expect("live unit");
        LifeUpdate::FreeParts.apply(&mut unit.complex);
        Self { key }
    }

    pub(super) fn finish_free_node(
        self,
        step: &mut super::step::UnitStep<'_>,
        cleared: super::cu_small::ModelPlacement,
        last: bool,
    ) -> Result<bool, crate::ids::UnitId> {
        if step.key != Some(self.key) {
            return Ok(false);
        }
        cleared.install(step.world.units_mut().get_mut(self.key).expect("live unit"));
        super::eu_more::release_node(step.world, step.handle.expect("live unit"), None)?;
        if last {
            step.world.units_mut().set_holders(self.key, 0);
        }
        Ok(true)
    }

    fn begin(mut step: super::step::UnitStep<'_>, input: EeUnitsComplexResetIn, has_class: bool) -> Option<Self> {
        let key = step.key?;
        let unit = step.world.units_mut().get_mut(key)?;
        LifeUpdate::ResetRecord(input).apply(&mut unit.complex);
        step.change(Change::ResetLinks { has_class });
        step.world.units().get(key).map(|_| Self { key })
    }

    fn finish(
        &self,
        world: &mut crate::World,
        cleared: super::cu_small::ModelPlacement,
        queues: usize,
    ) -> QueueCleanup {
        let Some(unit) = world.units_mut().get_mut(self.key) else { return QueueCleanup::Done };
        cleared.install(unit);
        let model = &mut unit.physical_model;
        model.scale = 1.;
        model.location.m = ee_base::math::types::GeTransformation::default().m;
        model.frame = 0;
        LifeUpdate::ResetAppearance { queues }.apply_to_unit(unit)
    }
}

use crate::tech::{area_effect::UnitEffectList, area_records::AreaLinks};

pub(super) fn citizen_category(category: EEUnitCategory) -> bool {
    matches!(category, EEUnitCategory::kUnitCategoryLandCitizen | EEUnitCategory::kUnitCategoryNavalCitizen)
}

fn initialize_collision(step: &mut super::step::UnitStep<'_>, class: Option<UnitClassHandle>) {
    let Some(id) = step.key else { return };
    let class = if class.is_none() {
        step.world.units().get(id).and_then(|u| step.world.class(u.unit.unit_class?))
    } else {
        step.world.unit_classes().by_handle(class)
    };
    let Some(k) = class.map(|c| &c.fields) else { return };
    let flags = CollisionFlags::read(k);
    if let Some(unit) = step.world.units_mut().get_mut(id) {
        flags.apply(&mut unit.complex);
    }
}

/// `FreeNode()`: the turret angles, orbitals, wheels and model freed, then the base unit's data.
#[cfg(test)]
pub fn free_node<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.update_life(unit, LifeUpdate::FreeParts);
    h.clear_model(unit, sim_world);
    h.unit_free_node(unit, sim_world);
}

/// Copied while the event walk still holds the matching class and upgrade.
/// Each later swap starts from the next live unit's own animation.
#[cfg_attr(test, derive(Debug, PartialEq))]
pub struct AnimationProgress {
    pub(crate) unit: Option<UnitHandle>,
    pub(crate) state: u32,
    pub(crate) frame: u32,
    #[cfg(not(test))]
    pub(crate) graphics: std::sync::Arc<crate::geom::graphic_store::GraphicTable>,
    #[cfg(not(test))]
    target: Option<super::host_fwd::ModelTarget>,
}

impl AnimationProgress {
    pub(crate) fn read(world: &crate::World, unit: Option<UnitHandle>, class: Option<UnitClassHandle>) -> Option<Self> {
        let record = world.units().get_by_handle(unit);
        let current = record.and_then(|u| world.class(u.unit.unit_class?)).map(|c| c.as_handle());
        (current == class).then(|| Self {
            unit,
            state: record.map_or(0, |u| u.complex.animation),
            frame: record.map_or(0, |u| u.physical_model.frame),
            #[cfg(not(test))]
            graphics: world.graphics().clone(),
            #[cfg(not(test))]
            target: {
                use super::cu_records::RecordQuery;
                super::host_fwd::ModelSource::Animation.resolve(world, unit)
            },
        })
    }

    fn model(&self, graphic: Option<GraphicObjectHandle>) -> AnimationModel {
        AnimationModel {
            handle: graphic,
            #[cfg(not(test))]
            graphics: self.graphics.clone(),
        }
    }
}

#[cfg(not(test))]
pub(crate) struct GraphicSwap {
    replacement: Option<((crate::ids::UnitId, super::cu_small::ModelPlacement), u32)>,
    frame: i32,
    changes: [LifeUpdate; 3],
}

#[cfg(not(test))]
impl GraphicSwap {
    pub(crate) fn install(self, world: &mut crate::World, unit: Option<UnitHandle>) {
        let mut step = super::step::UnitStep::for_tick(world, unit);
        if let Some(((id, placement), current)) = self.replacement {
            super::cu_small::ModelChange::Frame(current).install(&mut step, id, placement);
        }
        if let Some(u) = step.key.and_then(|id| step.world.units_mut().get_mut(id)) {
            u.complex.next_frame = self.frame;
            for change in self.changes {
                change.apply(&mut u.complex);
            }
        }
    }
}

#[cfg(test)]
type GraphicSwap = ();

/// `SwapGraphic(old, new)`: the unit on another graphic, keeping its animation progress and turret, orbital and
/// wheel angles.
#[allow(clippy::manual_clamp)] // the original's tests, in its order
pub(crate) fn swap_graphic<H: CuHost + ?Sized>(
    h: &mut H,
    progress: AnimationProgress,
    old: Option<GraphicObjectHandle>,
    new: Option<GraphicObjectHandle>,
    sim_world: &mut crate::World,
) -> GraphicSwap {
    let unit = progress.unit;
    let s = &mut S { h, unit };
    let (state, frame) = (i64::from(progress.state), progress.frame);
    let (old, new) = (progress.model(old), progress.model(new));
    let old_start = s.h.graphic_start_frame(&old, state, sim_world);
    // (float)(unsigned long)(frame - start) / (float)count
    let mut fraction = frame.wrapping_sub(old_start) as f32 / s.h.graphic_frame_count(&old, state, sim_world) as f32;
    if fraction < 0.0 {
        fraction = 0.0;
    } else if fraction > 1.0 {
        fraction = 1.0;
    }
    let count = s.h.graphic_frame_count(&new, state, sim_world) as f32;
    let start = s.h.graphic_start_frame(&new, state, sim_world);
    let mut frame = (s.h.float_to_long(s.unit, count * fraction, sim_world) as u32).wrapping_add(start);
    let last = s.h.graphic_last_frame(&new, state, sim_world);
    if frame > last {
        frame = last;
    }
    #[cfg(test)]
    s.h.set_animation_frame(s.unit, i64::from(frame), sim_world);
    // The roster walk sampled the live model and frame together. Media
    // cleanup must finish before we re-read the replacement graphic.
    #[cfg(not(test))]
    let replacement = progress.target.map(|target| (target.replace(), frame));
    frame = frame.wrapping_add(1);
    if frame > s.h.graphic_last_frame(&new, state, sim_world) {
        frame = s.h.graphic_start_frame(&new, state, sim_world);
    }
    #[cfg(test)]
    s.h.edit_unit(s.unit, crate::units::uc_body::UnitEdit::NextFrame(frame as i32), sim_world);
    // Read the complete replacement before borrowing the unit to apply its old angles.
    let GraphicComponents { turrets: count, orbitals, wheels } = s.h.graphic_components(&new);
    let old_count = if count == 0 { 0 } else { s.h.graphic_num_parts(s.unit, &old, sim_world) };
    let changes =
        [LifeUpdate::Turrets { count, old_count }, LifeUpdate::Orbitals(orbitals), LifeUpdate::Wheels(wheels)];
    #[cfg(test)]
    for change in changes {
        s.h.update_life(unit, change);
    }
    #[cfg(not(test))]
    GraphicSwap { replacement, frame: frame as i32, changes }
}

/// `ClearGoals(index)`: the queue's goals abandoned from the front until one that suits the unit starts.
#[cfg(not(test))]
pub fn clear_goals<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
    clear_actor_goals(h, super::step::StepUnit::Handle(unit), index as u32 as usize, sim_world);
}

#[cfg(not(test))]
pub(crate) fn clear_actor_goals<H: CuHost + ?Sized>(
    h: &mut H,
    source: super::step::StepUnit,
    index: usize,
    sim_world: &mut crate::World,
) {
    super::cu_misc::cancel_goals(h.world_owner(), source, index, false, sim_world);
}

#[cfg(test)]
pub fn clear_goals<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, index: i64, sim_world: &mut crate::World) {
    let s = &mut S { h, unit };
    s.h.clear_gathered_resource(s.unit, sim_world);
    // `mGoalQueues.size() <= (unsigned long)inIndex`
    let index = index as u32 as usize;
    if s.h.goal_queue_count(s.unit, sim_world) <= index {
        return;
    }
    loop {
        if s.h.queue_goal_count(s.unit, index, sim_world) == 0 {
            break;
        }
        s.h.queue_abandon_front(s.unit, index, sim_world);
        s.h.queue_pop_front_goal(s.unit, index, sim_world);
        if index == 0 {
            s.h.write_record(s.unit, Change::Field(Field::ClearActiveGoal), sim_world);
        }
        s.h.refresh_goals(s.unit, sim_world);
        if s.h.queue_goal_count(s.unit, index, sim_world) == 0 {
            continue;
        }
        let goal = s.h.queue_front_goal(s.unit, index, sim_world);
        if s.h.goal_suits(s.unit, goal, sim_world) {
            s.h.goal_start(s.unit, goal, sim_world);
            break;
        }
    }
    s.h.refresh_goals(s.unit, sim_world);
}

/// Class properties and model scale are installed in one edit after placement.
#[derive(Default)]
pub(super) struct InitialProperties {
    scale: f32,
    cargo_room: i32,
    collision_radius: f32,
    category: EEUnitCategory,
    deletable: bool,
}

impl InitialProperties {
    pub(super) fn read(class: &crate::world::UnitClass) -> Self {
        Self {
            scale: class.fields.scale,
            cargo_room: class.fields.transport_capacity,
            collision_radius: class.fields.inner_collision_sphere,
            category: class.fields.category,
            deletable: class.fields.is_deletable,
        }
    }
    pub(super) fn install(self, unit: &mut crate::world::Unit) {
        unit.physical_model.scale = self.scale;
        let cx = &mut unit.complex;
        cx.cargo_room = self.cargo_room;
        cx.collision_radius = self.collision_radius;
        cx.is_citizen = citizen_category(self.category);
        cx.is_deletable = self.deletable;
    }
}

/// Media records copied under one graphic lock, detached before any unit edits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GraphicComponents {
    pub turrets: usize,
    pub orbitals: Vec<EeUnitsOrbital>,
    pub wheels: Vec<EeUnitsWheel>,
}

/// One uninterrupted local edit. No media or host callback is needed while
/// applying a change to the borrowed unit.
#[derive(Clone, Debug, PartialEq)]
pub enum LifeUpdate {
    ResetCollections,
    ResetMapState,
    ResetRecord(EeUnitsComplexResetIn),
    ResetAppearance { queues: usize },
    ResetAfterRelease,
    FreeParts,
    LoadParts(GraphicComponents),
    Turrets { count: usize, old_count: usize },
    Orbitals(Vec<EeUnitsOrbital>),
    Wheels(Vec<EeUnitsWheel>),
}

/// Detached goal queues are destroyed only after the arena borrow ends.
/// An initial clear detaches the full list, while shrinking removes one tail
/// queue at a time so its destructor can observe the remaining queues.
#[allow(clippy::vec_box)]
pub(super) enum QueueCleanup {
    Done,
    Removed(Vec<Box<crate::units::goals::EeUnitsGoalQueue>>),
    Excess(Box<crate::units::goals::EeUnitsGoalQueue>, usize),
    Held(super::cu_world::HeldRelease),
}

impl QueueCleanup {
    /// Resolve the first held reference in the same borrow that sees the
    /// queues complete. Empty lists can finish the reset immediately.
    fn after_reset(self, world: &mut crate::World, id: crate::ids::UnitId) -> Self {
        match self {
            Self::Done => {
                super::cu_world::HeldRelease::next(world, id, usize::MAX, true).map_or(Self::Done, Self::Held)
            }
            pending => pending,
        }
    }

    pub(super) fn pop(unit: &mut crate::world::Unit, count: usize) -> Self {
        unit.pop_owned_goal_queue().map_or(Self::Done, |queue| Self::Excess(queue, count - 1))
    }
}

impl LifeUpdate {
    pub(super) fn apply_to_unit(self, unit: &mut crate::world::Unit) -> QueueCleanup {
        let queues = match &self {
            Self::ResetCollections => {
                reset_collections(&mut unit.complex);
                if let Some(path) = &mut unit.waypoints {
                    path.clear();
                }
                return QueueCleanup::Removed(unit.drain_owned_goal_queues());
            }
            Self::ResetAppearance { queues } => Some(*queues),
            _ => None,
        };
        self.apply(&mut unit.complex);
        if let Some(len) = queues {
            let current = unit.goal_queue_count();
            if len < current {
                return QueueCleanup::pop(unit, current - len);
            }
            crate::units::goals::grow_unit_goal_queues(unit, len);
        }
        QueueCleanup::Done
    }

    pub fn apply(self, cx: &mut EeUnitsComplexUnitFields) {
        match self {
            Self::ResetCollections => reset_collections(cx),
            Self::ResetMapState => reset_map_state(cx),
            Self::ResetRecord(input) => crate::units::unit_bulk::reset(cx, &input),
            Self::ResetAppearance { .. } => reset_appearance(cx),
            Self::ResetAfterRelease => reset_after_release(cx),
            Self::LoadParts(mut parts) => {
                cx.turret_angles = vec![0.; parts.turrets];
                cx.num_orbitals = parts.orbitals.len() as u32;
                cx.orbitals = parts.orbitals;
                for wheel in &mut parts.wheels {
                    wheel.angle = 0.;
                }
                cx.num_wheels = parts.wheels.len() as u32;
                cx.wheels = parts.wheels;
            }
            Self::FreeParts => {
                cx.turret_angles.clear();
                cx.orbitals.clear();
                cx.num_orbitals = 0;
                cx.wheels.clear();
                cx.num_wheels = 0;
            }
            Self::Turrets { count, old_count } => {
                cx.turret_angles.truncate(old_count);
                cx.turret_angles.resize(count, 0.0);
            }
            Self::Orbitals(mut parts) => {
                for (part, old) in parts.iter_mut().zip(&cx.orbitals).take(cx.num_orbitals as usize) {
                    part.angle = old.angle;
                }
                cx.num_orbitals = parts.len() as u32;
                cx.orbitals = parts;
            }
            Self::Wheels(mut parts) => {
                for (part, old) in parts.iter_mut().zip(&cx.wheels).take(cx.num_wheels as usize) {
                    part.angle = old.angle;
                }
                cx.num_wheels = parts.len() as u32;
                cx.wheels = parts;
            }
        }
    }
}

/// Copy only angles shared by the two models. Keep the destination model's
/// radii, speeds and any additional parts.
fn copy_part_angles(dst: &mut EeUnitsComplexUnitFields, src: &EeUnitsComplexUnitFields, turrets: usize) {
    let n = turrets.min(src.turret_angles.len()).min(dst.turret_angles.len());
    dst.turret_angles[..n].copy_from_slice(&src.turret_angles[..n]);
    let n = dst.num_orbitals.min(src.num_orbitals) as usize;
    for (part, old) in dst.orbitals.iter_mut().zip(&src.orbitals).take(n) {
        part.angle = old.angle;
    }
    let n = dst.num_wheels.min(src.num_wheels) as usize;
    for (part, old) in dst.wheels.iter_mut().zip(&src.wheels).take(n) {
        part.angle = old.angle;
    }
}

#[cfg(not(test))]
pub(crate) mod game;

#[cfg(test)]
#[path = "cu_life_tests.rs"]
mod tests;
