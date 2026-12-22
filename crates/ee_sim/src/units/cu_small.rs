//! `EEComplexUnit`'s small bodies (the units' lane, round 9; were EEComplexUnit.cpp): `Clear`, `LastDereference`,
//! `ReleaseSound`, `SetSound`, `ReleaseHealEffect`, `HoldUnit`, `ClearAllGoalQueues`, `PartFinished`, the combat
//! world's ignore and reach wrappers with their CBXR records (`IgnoreTarget`, `IsTargetIgnored`, `CanReachUnit`,
//! `IsOnTileBorderingTarget`) and PayInsurance's chat line.
//! Each CBXR record immediately follows the world call it records.

use crate::geom::{collision::CollisionModelId, model_handle::ModelHandle};
use crate::ids::{UnitHandle, UnitId};
use crate::tech::area_effect::UnitEffectList;
use crate::units::cu_body::CuHost;
#[cfg(test)]
use crate::units::cu_records::{Change, Field, Link, Query};
use crate::units::cu_world::PendingLink;
#[cfg(test)]
use crate::units::eu_more::Game as UnitLifecycle;
#[cfg(not(test))]
use crate::units::eu_more::OwnedGame as UnitLifecycle;
use crate::units::eu_more::{BaseDestruction, Retirement, UnitRecords};
#[cfg(test)]
use crate::units::rec;
use crate::units::unit_calls::{NodeEdit, NodeRelease};

/// `Clear()`: the complex unit's, the unit's and the base's resets, then invalid.
#[cfg(test)]
fn clear<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.reset_complex(unit, sim_world);
    h.reset_unit(unit, sim_world);
    h.reset_rts(unit, sim_world);
    h.write_record(unit, Change::Field(Field::Invalidate), sim_world);
}

/// `LastDereference()`: the node freed and the unit back in the pool.
#[cfg(test)]
fn last_dereference(
    h: &mut (impl CuHost + ?Sized),
    unit: Option<UnitHandle>,
    pending: super::cu_life::PendingModelRelease,
    sim_world: &mut crate::World,
) {
    h.free_node(unit, sim_world);
    h.clear_references(unit, sim_world);
    Destruction::parts(pending.key).run(h, unit, &mut UnitLifecycle, sim_world);
}

/// Changing the placed model can destroy a collision entry. Do this outside
/// the unit arena, and install the result only after revalidating the unit.
pub(super) struct ModelPlacement {
    model: Option<ModelHandle>,
    collision: CollisionModelId,
}

/// Frame and animation state that become visible with the replacement model.
pub(super) enum ModelChange {
    Placement,
    Scaled,
    Farm(Option<crate::world::unit::BuiltModel>),
    Frame(u32),
    Animation { frame: u32, paused: bool },
}
impl ModelChange {
    pub(super) fn install(
        self,
        step: &mut super::step::UnitStep<'_>,
        id: crate::ids::UnitId,
        placement: ModelPlacement,
    ) {
        if step.key != Some(id) {
            return;
        }
        let scale = if matches!(self, Self::Scaled | Self::Farm(_)) {
            step.world
                .units()
                .get(id)
                .and_then(|u| step.world.class(u.unit.mUnitClass?))
                .map_or(0., |class| class.fields.mTileSize as f32)
        } else {
            0.
        };
        let Some(unit) = step.world.units_mut().get_mut(id) else { return };
        placement.install(unit);
        match self {
            Self::Placement => (),
            Self::Scaled => unit.physical_model.scale = scale,
            Self::Farm(built) => {
                unit.physical_model.scale = scale;
                unit.physical_model.built = built;
            }
            Self::Frame(frame) => unit.physical_model.frame = frame,
            Self::Animation { frame, paused } => {
                unit.physical_model.frame = frame;
                unit.complex.mAnimationTime = 0;
                unit.complex.mIsAnimationPaused = paused;
            }
        }
    }
}

impl ModelPlacement {
    #[cfg(test)]
    pub(super) fn cleared() -> Self {
        Self { model: None, collision: CollisionModelId::NULL }
    }

    pub(super) fn replace(
        models: &crate::geom::model_library::ModelReader,
        mut model: Option<ModelHandle>,
        next: Option<ModelHandle>,
    ) -> Self {
        let collision = models.set_placed_model(&mut model, next);
        Self { model, collision }
    }

    /// Match pointer repair before a shot or turn can index a mount.
    /// A setup without a graphics catalog still has its serialized angles.
    pub(super) fn install_restored(self, unit: &mut crate::world::Unit, mounts: Option<usize>) {
        self.install(unit);
        if let Some(parts) = mounts {
            super::dop_repair::resize_turrets(&mut unit.complex, parts);
        }
    }

    pub(super) fn install(self, unit: &mut crate::world::Unit) {
        unit.physical_model.model = self.model;
        unit.physical_model.collision_model = self.collision;
        unit.physical_model.built = None;
    }
}

#[derive(Clone, Copy)]
enum NodeTarget {
    Simple(Option<UnitHandle>),
    Complex(UnitId),
    Destructor(UnitId),
}

type Effects = std::array::IntoIter<UnitEffectList, 2>;

/// The last reference and the complex destructor each call FreeNode.
/// Continue through the second call and the two effect lists until a
/// destructor, validity warning or model release needs the world unlocked.
enum Destruction {
    Pool,
    Node(NodeTarget, NodeEdit),
    Parts { id: UnitId, effects: Effects, placement: Option<ModelPlacement> },
    Base(Retirement),
}

enum Boundary {
    Model(NodeTarget, super::cu_life::PendingModelRelease),
    Verify(NodeTarget, UnitId),
    Parts(UnitId, Effects, Detached),
    Base(BaseDestruction),
}

impl Destruction {
    fn parts(id: UnitId) -> Self {
        Self::Parts { id, effects: [UnitEffectList::Affecting, UnitEffectList::Generated].into_iter(), placement: None }
    }

    fn advance(mut self, world: &mut crate::World, order: &mut Option<ReleaseOrder>) -> Option<Boundary> {
        use super::step::UnitStep;
        loop {
            self = match self {
                Self::Pool => match order.as_mut()?.next(world)? {
                    Release::Complex(id) => Self::Node(NodeTarget::Destructor(id), NodeEdit::Begin),
                    Release::Base(base) => return Some(Boundary::Base(base)),
                },
                Self::Node(target, edit) => {
                    let step = match target {
                        NodeTarget::Simple(unit) => UnitStep::for_tick(world, unit),
                        NodeTarget::Complex(key) | NodeTarget::Destructor(key) => UnitStep::retained(world, key),
                    };
                    if step.key.is_none() {
                        self = Self::Pool;
                        continue;
                    }
                    let last = !matches!(target, NodeTarget::Destructor(_));
                    match edit.apply(step, last, matches!(target, NodeTarget::Simple(_))) {
                        NodeRelease::Replaced => Self::Pool,
                        NodeRelease::Model(model) => return Some(Boundary::Model(target, model)),
                        NodeRelease::Verify(key) => return Some(Boundary::Verify(target, key)),
                        NodeRelease::Base(base) => return Some(Boundary::Base(base)),
                        NodeRelease::Done => match target {
                            NodeTarget::Complex(id) => Self::Node(NodeTarget::Destructor(id), NodeEdit::Begin),
                            NodeTarget::Destructor(id) => Self::parts(id),
                            NodeTarget::Simple(_) => unreachable!("simple last release retires its base"),
                        },
                    }
                }
                Self::Parts { id, mut effects, placement } => match detach(world, id, &mut effects, placement) {
                    None => Self::Pool,
                    Some(Detached::Base(base)) => return Some(Boundary::Base(base)),
                    Some(work) => return Some(Boundary::Parts(id, effects, work)),
                },
                Self::Base(retirement) => return Some(Boundary::Base(retirement.resume(world))),
            };
        }
    }

    fn run(
        self,
        #[cfg(test)] h: &mut (impl CuHost + ?Sized),
        #[cfg(test)] unit: Option<UnitHandle>,
        lifecycle: &mut UnitLifecycle,
        sim_world: &mut crate::World,
    ) {
        type NoProjection = fn(&crate::world::unit::Units, &crate::world::unit::Unit);
        let _ = ReleaseStep::<NoProjection>::Destroy(self).drive(
            #[cfg(test)]
            h,
            #[cfg(test)]
            unit,
            lifecycle,
            sim_world,
        );
    }
}

/// A direct release can retire a simple unit in the edit that drops the
/// holder. Deferred link releases still start destruction at their call site.
enum ReleaseStep<F> {
    Holder { unit: Option<UnitHandle>, generation: Option<UnitId>, inspect: F },
    Destroy(Destruction),
}

impl<F> ReleaseStep<F> {
    fn advance<R>(
        self,
        world: &mut crate::World,
        order: &mut Option<ReleaseOrder>,
    ) -> std::ops::ControlFlow<Option<R>, Boundary>
    where
        F: FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
    {
        use super::cu_records::Release;
        use std::ops::ControlFlow::{Break, Continue};
        let next = match self {
            Self::Destroy(next) => next,
            Self::Holder { unit, generation, inspect } => {
                let step = super::step::UnitStep::for_tick(world, unit);
                if generation.is_some_and(|key| step.key != Some(key)) {
                    return Break(None);
                }
                match step.release(inspect) {
                    None => return Break(None),
                    Some(Release::Retained(snapshot)) => return Break(Some(snapshot)),
                    Some(Release::Complex(model)) => {
                        return Continue(Boundary::Model(NodeTarget::Complex(model.key), model))
                    }
                    Some(Release::Simple) => Destruction::Node(NodeTarget::Simple(unit), NodeEdit::Begin),
                }
            }
        };
        next.advance(world, order).map_or(Break(None), Continue)
    }

    fn drive<R>(
        mut self,
        #[cfg(test)] h: &mut (impl CuHost + ?Sized),
        #[cfg(test)] unit: Option<UnitHandle>,
        lifecycle: &mut UnitLifecycle,
        sim_world: &mut crate::World,
    ) -> Option<R>
    where
        F: FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
    {
        use std::ops::ControlFlow::{Break, Continue};
        let mut order = matches!(self, Self::Destroy(Destruction::Pool)).then(ReleaseOrder::default);
        loop {
            let work = match lifecycle.records(|world| self.advance(world, &mut order), sim_world) {
                Break(snapshot) => return snapshot,
                Continue(work) => work,
            };
            self = Self::Destroy(match work {
                Boundary::Model(target, model) => {
                    #[cfg(not(test))]
                    let edit = NodeEdit::clear(model);
                    #[cfg(test)]
                    let edit = NodeEdit::Cleared(model, ModelPlacement::cleared());
                    Destruction::Node(target, edit)
                }
                Boundary::Verify(target, key) => {
                    super::eu_more::verify_invalid_node();
                    Destruction::Node(target, NodeEdit::Verified(key))
                }
                Boundary::Parts(id, effects, Detached::Effects(items)) => {
                    #[cfg(not(test))]
                    items.release(lifecycle.owner, sim_world);
                    #[cfg(test)]
                    assert!(items.items.is_empty(), "a fixture with live effects needs an effect manager");
                    Destruction::Parts { id, effects, placement: None }
                }
                Boundary::Parts(id, effects, Detached::Model(model, models)) => {
                    #[cfg(not(test))]
                    let empty = ModelPlacement::replace(&models, model, None);
                    #[cfg(test)]
                    let empty = {
                        let _ = (model, models);
                        h.clear_model(unit, sim_world);
                        ModelPlacement::cleared()
                    };
                    Destruction::Parts { id, effects, placement: Some(empty) }
                }
                Boundary::Parts(id, _, Detached::Queues(queues)) => {
                    // Each goal can release other units. Keep the actor
                    // registered until all queues have completed.
                    #[cfg(not(test))]
                    for mut queue in queues {
                        queue.clear_owned(&mut crate::units::goals::ScopedGoals(lifecycle.owner), sim_world);
                    }
                    #[cfg(test)]
                    assert!(queues.into_iter().all(|q| q.is_empty()), "live goal destruction requires a world owner");
                    Destruction::Base(Retirement::Begin(id))
                }
                Boundary::Parts(_, _, Detached::Base(base)) | Boundary::Base(base) => {
                    if let Some(retry) = base.finish() {
                        Destruction::Base(retry)
                    } else if order.is_some() {
                        Destruction::Pool
                    } else {
                        return None;
                    }
                }
            });
        }
    }
}

enum Detached {
    Base(BaseDestruction),
    Effects(crate::tech::area_records::AreaLinks),
    Model(Option<ModelHandle>, crate::geom::model_library::ModelReader),
    Queues(std::vec::IntoIter<Box<crate::units::goals::EeUnitsGoalQueue>>),
}

/// Empty lists require no callback. Otherwise yield the whole list, leaving
/// later lists and arrays intact until its last destructor has run.
fn detach(
    world: &mut crate::World,
    id: crate::ids::UnitId,
    effects: &mut impl Iterator<Item = UnitEffectList>,
    placement: Option<ModelPlacement>,
) -> Option<Detached> {
    let units = world.units_mut();
    let u = units.get_mut(id)?;
    if let Some(placement) = placement {
        placement.install(u);
        u.clear_contacts();
        let queues = u.drain_owned_goal_queues();
        // Clearing an empty queue (or a null entry) calls no destructor.
        // Keep the complex kind until all actual goals have been deleted.
        if queues.iter().all(|queue| queue.goals.iter().all(|&goal| goal.is_none())) {
            return Some(Detached::Base(BaseDestruction::begin(world, id)));
        }
        return Some(Detached::Queues(queues.into_iter()));
    }
    for kind in effects {
        let items = std::mem::take(&mut kind.get_mut(&mut u.complex).items);
        if !items.is_empty() {
            return Some(Detached::Effects(crate::tech::area_records::AreaLinks {
                records: world.shared.areas.clone(),
                items,
            }));
        }
    }
    crate::world::unit_arrays::free(&mut u.complex);
    u.waypoints = None;
    Some(Detached::Model(u.physical_model.model, world.shared.models.clone()))
}

/// `ReleaseSound()`: the playing sound released.
#[cfg(test)]
pub fn release_sound<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    if h.read_record(unit, Query::HasSound, sim_world) != 0 {
        h.dereference_sound(unit, sim_world);
    }
    h.write_record(unit, Change::Field(Field::Sound(crate::ids::SoundInstanceHandle::from_u64(0))), sim_world);
}

/// `SetSound(sound)`: the old sound released, the new one kept (referenced).
#[cfg(test)]
pub fn set_sound<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sound: u64, sim_world: &mut crate::World) {
    release_sound(h, unit, sim_world);
    h.write_record(unit, Change::Field(Field::Sound(crate::ids::SoundInstanceHandle::from_u64(sound))), sim_world);
    if sound != 0 {
        h.reference_sound(unit, sim_world);
    }
}

/// `ReleaseHealEffect()`: the heal effect destroyed and its handle cleared.
pub fn release_heal_effect<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    super::cu_world::AttachedEffect::Heal.release(h, unit, sim_world);
}

/// `HoldUnit(other)`: the other unit referenced, held by this one and kept in the growth order.
pub fn hold_unit<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    other: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(test)]
    {
        h.reference_other(unit, other, sim_world);
        h.hold_peer(unit, other, sim_world);
        h.write_record(unit, Change::Link(Link::HoldByGrowth, other), sim_world);
    }
    #[cfg(not(test))]
    PendingLink::run(h.world_owner(), other, |step| PendingLink::hold(step, unit), sim_world);
}

/// `ClearAllGoalQueues()`.
pub fn clear_all_goal_queues<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    #[cfg(not(test))]
    clear_actor_queues(h, super::goals::QueueActor::Handle(UnitHandle::opt_u64(unit)), sim_world);
    #[cfg(test)]
    {
        let mut i = 0;
        while i < h.goal_queue_count(unit, sim_world) {
            h.clear_goal_queue(unit, i, sim_world);
            i += 1;
        }
    }
}

#[cfg(not(test))]
pub(crate) fn clear_actor_queues<H: CuHost + ?Sized>(
    h: &mut H,
    mut actor: super::goals::QueueActor,
    sim_world: &mut crate::World,
) {
    let mut index = 0;
    while let Some(unit) = super::goals::QueuePass::clear_existing(h.world_owner(), actor, index, sim_world) {
        super::cu_misc::finish_queue_clear(h, UnitHandle::from_u64(unit), index as u32, sim_world);
        if matches!(actor, super::goals::QueueActor::Live(_)) {
            actor = super::goals::QueueActor::Handle(unit);
        }
        index += 1;
    }
}

/// `PartFinished()`: the finished part's sight, and the minimap for another player's.
pub fn part_finished<H: CuHost + ?Sized>(h: &mut H, unit: Option<UnitHandle>, sim_world: &mut crate::World) {
    h.sight_on_here(unit, sim_world);
    show_finished_part(h, unit, sim_world);
}

pub(super) fn show_finished_part<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    {
        use super::cu_records::RecordQuery;
        use crate::app::minimap::live::{Movement, UnitDot};
        let dot = super::rec::with_world_unit_in(
            h.world_owner(),
            unit,
            |world, _, record| {
                let local = super::cu_view::LocalOwnership.resolve(world, unit);
                if local.viewer.is_none() || local.viewer == local.owner {
                    return None;
                }
                UnitDot::read(world, record)
            },
            sim_world,
        )
        .flatten();
        if let Some(dot) = dot {
            dot.apply(Movement::Show, sim_world);
        }
    }
    #[cfg(test)]
    if h.not_current_player(unit, sim_world) {
        h.show_on_minimap(unit, sim_world);
    }
}

/// `IgnoreTarget(target)`: the combat world's ignore, then its CBXR record.
pub fn ignore_target<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) {
    h.write_record(unit, super::cu_records::Change::IgnoreTarget(target), sim_world);
    #[cfg(test)]
    h.record(super::cu_records::Trace::CaptureIgnore, unit, UnitHandle::opt_u64(target), 0, 0, &mut [0.; 4], sim_world);
}

/// `IsTargetIgnored(target, check location)`: the combat world's answer, recorded.
pub fn is_target_ignored<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    check_location: bool,
    sim_world: &mut crate::World,
) -> bool {
    let ignored = h.write_record(unit, super::cu_records::Change::CheckIgnored { target, check_location }, sim_world);
    #[cfg(test)]
    h.record(
        super::cu_records::Trace::CaptureIgnored,
        unit,
        UnitHandle::opt_u64(target),
        i64::from(ignored),
        i64::from(check_location),
        &mut [0.; 4],
        sim_world,
    );
    ignored
}

/// Record the reachability decision after the path and link queries.
#[cfg(test)]
pub fn reach<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    sim_world: &mut crate::World,
) -> bool {
    let result = h.world_can_reach(unit, target, sim_world);
    h.capture_can_reach(unit, target, result, sim_world);
    result
}

/// `SetAnimationFrame(frame)`: the model of the unit's animation at `frame`.
pub fn set_animation_frame<H: CuHost + ?Sized>(
    h: &mut H,
    unit: Option<UnitHandle>,
    frame: i64,
    sim_world: &mut crate::World,
) {
    h.set_animation_model(unit, frame as u32, sim_world);
}

/// Snapshot slot order once. A destructor may retire other units and even
/// allow reuse of their slots, so only keep their generational keys.
#[derive(Default)]
struct ReleaseOrder {
    remaining: Option<Vec<crate::ids::UnitId>>,
}

enum Release {
    Complex(crate::ids::UnitId),
    Base(BaseDestruction),
}

impl ReleaseOrder {
    fn next(&mut self, world: &mut crate::World) -> Option<Release> {
        let units = world.units_mut();
        let ids = self.remaining.get_or_insert_with(|| units.iter().map(|(id, _)| id).collect());
        while let Some(id) = ids.pop() {
            if let Some(unit) = units.get(id) {
                if unit.is_complex_alloc() {
                    return Some(Release::Complex(id));
                }
                return Some(Release::Base(BaseDestruction::begin(world, id)));
            }
        }
        // Reset pool storage and the unit chain only once all entries are gone.
        if units.is_empty() {
            units.drain_all();
        }
        None
    }
}

#[cfg(not(test))]
pub mod game {
    use super::*;

    use crate::world::game_hooks::GameWorld;
    pub(in crate::units) fn release_checked<R>(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        generation: Option<UnitId>,
        inspect: impl FnOnce(&crate::world::unit::Units, &crate::world::unit::Unit) -> R,
        sim_world: &mut crate::World,
    ) -> Option<R> {
        ReleaseStep::Holder { unit, generation, inspect }
            .drive(&mut super::super::eu_more::Game::for_owner(owner), sim_world)
    }
    pub fn release_pool(owner: &dyn GameWorld, sim_world: &mut crate::World) {
        Destruction::Pool.run(&mut super::super::eu_more::Game::for_owner(owner), sim_world);
    }
    pub(in crate::units) fn release_simple(
        owner: &dyn GameWorld,
        unit: Option<UnitHandle>,
        sim_world: &mut crate::World,
    ) {
        Destruction::Node(NodeTarget::Simple(unit), NodeEdit::Begin)
            .run(&mut super::super::eu_more::Game::for_owner(owner), sim_world);
    }
    pub(in crate::units) fn release_complex(
        owner: &dyn GameWorld,
        model: crate::units::cu_life::PendingModelRelease,
        sim_world: &mut crate::World,
    ) {
        Destruction::Node(NodeTarget::Complex(model.key), NodeEdit::clear(model))
            .run(&mut super::super::eu_more::Game::for_owner(owner), sim_world);
    }
}

#[cfg(test)]
mod tests {
    use crate::units::cu_records::{Link, Query, Trace};

    use super::*;

    #[test]
    fn restored_placement_keeps_the_saved_pose_and_collision_through_an_animation_change() {
        use crate::geom::{
            collision::CollisionModel,
            model_info::ModelInfo,
            model_library::{ModelCollision, ModelLibrary, ModelNode},
        };
        use crate::units::step::UnitStep;
        let models = ModelLibrary::new();
        let mut world = crate::World::with_models(models.reader());
        let collision = ModelCollision::insert(
            &world.shared.collision,
            CollisionModel {
                has_parent: false,
                center: Default::default(),
                lod_count: 0,
                materials: Default::default(),
                lod_indices: Default::default(),
                vertex_arrays: Default::default(),
                frames: Default::default(),
                sub_models: Default::default(),
            },
        );
        let id = collision.id();
        let model = {
            let mut table = models.write();
            let model = table.insert(ModelNode {
                info: ModelInfo::constructed(),
                parent: None,
                subs: vec![],
                references: 2, // registry and graphic
                collision: Some(collision),
            });
            table.by_name.insert(b"unit".to_vec(), model);
            model
        };
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.physical_model.scale = 1.25;
        unit.physical_model.frame = 7;
        unit.complex.mAnimationTime = 32;
        ModelPlacement::replace(&world.shared.models, None, Some(model)).install(&mut unit);
        assert_eq!(unit.physical_model.collision_model, id);
        assert_eq!((unit.physical_model.frame, unit.complex.mAnimationTime), (7, 32));

        let previous = unit.physical_model.model;
        let (key, handle) = world.units_mut().insert(unit, true);
        let placement = ModelPlacement::replace(&world.shared.models, previous, Some(model));
        ModelChange::Animation { frame: 13, paused: false }.install(
            &mut UnitStep::new(&mut world, handle, false),
            key,
            placement,
        );
        let unit = world.units().get(key).unwrap();
        assert_eq!((unit.physical_model.frame, unit.complex.mAnimationTime), (13, 0));
        assert_eq!(unit.physical_model.model, Some(model));
        assert_eq!(unit.physical_model.collision_model, id);
        assert_eq!(unit.physical_model.scale, 1.25);
        assert_eq!(models.read().get(model).unwrap().references, 3);
    }

    #[test]
    fn restored_turrets_preserve_saved_angles_and_initialize_new_mounts() {
        let mut unit = crate::world::Unit::new(true);
        unit.complex.mNumTurretAngles = 1;
        unit.complex.mTurretAngles = vec![1.25];
        ModelPlacement::cleared().install_restored(&mut unit, None);
        assert_eq!(unit.complex.mTurretAngles, [1.25]);
        ModelPlacement::cleared().install_restored(&mut unit, Some(2));
        assert_eq!(unit.complex.mTurretAngles, [1.25, 0.]);
        assert_eq!(unit.complex.mNumTurretAngles, 1);
        ModelPlacement::cleared().install_restored(&mut unit, Some(0));
        assert!(unit.complex.mTurretAngles.is_empty());
    }

    #[test]
    fn model_replacement_updates_frames_only_for_the_prepared_owner() {
        use crate::units::step::UnitStep;
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.complex.mAnimationTime = 42;
        let (id, handle) = world.units_mut().insert(unit, true);
        let (other, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        let publish = |world: &mut crate::World, owner, change: ModelChange| {
            change.install(&mut UnitStep::new(world, handle, false), owner, ModelPlacement::cleared());
        };
        publish(&mut world, id, ModelChange::Frame(9));
        publish(&mut world, id, ModelChange::Placement);
        publish(&mut world, id, ModelChange::Scaled);
        assert_eq!(world.units().get(id).unwrap().physical_model.scale, 0.);
        let volumes =
            crate::world::unit::ModelVolumes { center: Default::default(), radius: 3.0, bbox: Default::default() };
        publish(
            &mut world,
            id,
            ModelChange::Farm(Some(crate::world::unit::BuiltModel { volumes, mesh: Default::default() })),
        );
        publish(&mut world, other, ModelChange::Farm(None));
        assert_eq!(world.units().get(id).unwrap().physical_model.built_volumes(), Some(volumes));
        publish(&mut world, id, ModelChange::Farm(None));
        assert!(world.units().get(id).unwrap().physical_model.built.is_none());
        publish(&mut world, other, ModelChange::Animation { frame: 2, paused: true });
        let u = world.units().get(id).unwrap();
        assert_eq!((u.physical_model.frame, u.complex.mAnimationTime), (9, 42));
        publish(&mut world, id, ModelChange::Animation { frame: 2, paused: true });
        let u = world.units().get(id).unwrap();
        assert_eq!((u.physical_model.frame, u.complex.mAnimationTime), (2, 0));
        assert!(u.complex.mIsAnimationPaused);
    }

    #[derive(Default)]
    struct Rec {
        live: Option<u64>,
        log: Vec<(Trace, u64, i64, i64)>,
        answers: Vec<(Trace, i64)>,
        queues: i64,
    }

    impl CuHost for Rec {
        fn record(
            &mut self,
            op: Trace,
            unit: Option<UnitHandle>,
            a: u64,
            b: i64,
            c: i64,
            _f: &mut [f32; 4],
            _sim_world: &crate::World,
        ) -> i64 {
            let unit = UnitHandle::opt_u64(unit);
            assert_eq!(unit, self.live.unwrap_or(1));
            if self.live.is_some() {
                rec::with_unit(unit, |u| {
                    let cleared = op == Trace::ClearModel;
                    assert_eq!(u.waypoints.is_none(), cleared);
                    assert_eq!(u.contacts(), &[2]);
                    assert_eq!(u.goal_queue_count(), 1);
                })
                .unwrap();
            }
            self.log.push((op, a, b, c));
            if op == Trace::GoalQueueCount {
                return self.queues;
            }
            self.answers.iter().find(|e| e.0 == op).map_or(0, |e| e.1)
        }
    }

    fn ops(r: &Rec) -> Vec<Trace> {
        r.log.iter().map(|e| e.0).collect()
    }

    #[test]
    fn direct_release_projects_only_survivors_and_retires_simple_nodes_before_yielding() {
        use std::ops::ControlFlow::{Break, Continue};
        fn project(_: &crate::world::unit::Units, actor: &crate::world::unit::Unit) -> u32 {
            actor.reference_count
        }
        let mut world = crate::World::new();
        let (old, unit) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let reused = world.units_mut().remove(old).unwrap().unit;
        let (key, again) = world.units_mut().insert(reused, false);
        assert_eq!(again, unit);
        assert_eq!(world.units_mut().add_holder(key), Some(2));
        let release =
            |id| ReleaseStep::Holder { unit: UnitHandle::from_u64(unit), generation: Some(id), inspect: project };
        assert!(matches!(release(old).advance(&mut world, &mut None), Break(None)));
        assert_eq!(world.units().holders(key), Some(2));
        assert!(matches!(release(key).advance(&mut world, &mut None), Break(Some(1))));
        let Continue(Boundary::Base(base)) = release(key).advance(&mut world, &mut None) else {
            panic!("the final holder must detach the simple node before yielding");
        };
        assert!(!world.units().contains(key));
        assert!(base.finish().is_none());
    }

    #[test]
    fn complex_last_release_enters_the_destructor_in_the_same_edit() {
        use super::super::{cu_life::PendingModelRelease, step::UnitStep};
        use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let mut world = crate::World::new();
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        actor.complex.mAffectingAreaEffects.items.push(crate::ids::AreaEffectHandle::from_raw(1).unwrap());
        actor.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![None],
            ..Default::default()
        }));
        let (key, unit) = world.units_mut().insert(actor, true);
        let first = PendingModelRelease::free_parts(UnitStep::for_tick(&mut world, unit));
        world.units_mut().get_mut(key).unwrap().complex.mTurretAngles.push(7.);
        let mut order = None;
        let first = Destruction::Node(NodeTarget::Complex(key), NodeEdit::Cleared(first, ModelPlacement::cleared()));
        let Some(Boundary::Model(target @ NodeTarget::Destructor(_), second)) = first.advance(&mut world, &mut order)
        else {
            panic!("the destructor must free the parts a second time");
        };
        assert_eq!(world.units().holders(key), Some(0));
        let actor = world.units().get(key).unwrap();
        assert!(actor.rts.mIsNodeFreed && actor.complex.mTurretAngles.is_empty());
        assert_eq!(actor.complex.mAffectingAreaEffects.items.len(), 1);
        let next = Destruction::Node(target, NodeEdit::Cleared(second, ModelPlacement::cleared()));
        let Some(Boundary::Parts(_, effects, Detached::Effects(links))) = next.advance(&mut world, &mut order) else {
            panic!("the second free continues to the first effect release");
        };
        assert_eq!(links.items.len(), 1);
        let next = Destruction::Parts { id: key, effects, placement: None };
        let Some(Boundary::Parts(_, effects, Detached::Model(..))) = next.advance(&mut world, &mut order) else {
            panic!("clear the model after effects");
        };
        let next = Destruction::Parts { id: key, effects, placement: Some(ModelPlacement::cleared()) };
        let Some(Boundary::Base(base)) = next.advance(&mut world, &mut order) else {
            panic!("null queue entries have no destructor");
        };
        assert!(!world.units().contains(key));
        assert!(base.finish().is_none());
    }

    #[test]
    fn pool_sweep_skips_a_replacement_and_continues_after_a_model_callback() {
        use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        let mut world = crate::World::new();
        let (first, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(false)), false);
        let mut actor = Box::new(crate::world::Unit::new(true));
        actor.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        let (old, handle) = world.units_mut().insert(actor, false);
        let mut order = Some(ReleaseOrder::default());
        let Some(Boundary::Model(target, model)) = Destruction::Pool.advance(&mut world, &mut order) else {
            panic!("pool selection must enter FreeNode before yielding");
        };
        let mut reused = world.units_mut().remove(old).unwrap().unit;
        reused.complex.mTurretAngles.push(12.);
        let (new, again) = world.units_mut().insert(reused, false);
        assert_eq!(handle, again);
        assert_ne!(old, new);
        let resume = Destruction::Node(target, NodeEdit::Cleared(model, ModelPlacement::cleared()));
        let Some(Boundary::Base(base)) = resume.advance(&mut world, &mut order) else {
            panic!("resume at next original entry");
        };
        assert!(base.finish().is_none());
        assert!(!world.units().contains(first));
        assert!(Destruction::Pool.advance(&mut world, &mut order).is_none());
        let kept = world.units().get(new).unwrap();
        assert_eq!(kept.complex.mTurretAngles, [12.]);
        assert!(!kept.rts.mIsNodeFreed);
    }

    #[test]
    fn simple_last_release_does_not_touch_a_reused_address_after_verification() {
        let mut world = crate::World::new();
        let mut actor = Box::new(crate::world::Unit::new(false));
        actor.rts.mIsValid = true;
        let (old, unit) = world.units_mut().insert(actor, false);
        let mut order = None;
        let start = Destruction::Node(NodeTarget::Simple(UnitHandle::from_u64(unit)), NodeEdit::Begin);
        let Some(Boundary::Verify(target, key)) = start.advance(&mut world, &mut order) else {
            panic!("valid unit requires verification");
        };
        assert_eq!(key, old);
        let reused = world.units_mut().remove(old).unwrap().unit;
        let (new, again) = world.units_mut().insert(reused, false);
        assert_eq!(unit, again);
        let resume = Destruction::Node(target, NodeEdit::Verified(key));
        assert!(resume.advance(&mut world, &mut order).is_none());
        assert_eq!(world.units().holders(new), Some(1));
        assert!(!world.units().get(new).unwrap().rts.mIsNodeFreed);
    }

    #[test]
    fn pool_release_skips_reused_slots_and_preserves_reverse_order() {
        use crate::world::unit::Unit;
        let mut world = crate::World::new();
        let units = world.units_mut();
        let (first, a) = units.insert(Box::new(Unit::new(false)), false);
        let (middle, _) = units.insert(Box::new(Unit::new(false)), false);
        let (last, _) = units.insert(Box::new(Unit::new(true)), false);
        let mut order = ReleaseOrder::default();
        assert!(matches!(order.next(&mut world), Some(Release::Complex(id)) if id==last));
        world.units_mut().remove(middle).unwrap();
        let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(false)), false);
        world.units_mut().remove(last).unwrap();
        let Some(Release::Base(entry)) = order.next(&mut world) else { panic!("missing base release") };
        assert!(world.units().get_by_handle(a).is_none());
        assert!(!world.units().contains(first));
        assert!(entry.finish().is_none());
        assert!(order.next(&mut world).is_none());
        assert!(world.units().contains(replacement));
    }

    #[test]
    fn clear_and_last_dereference_in_order() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        clear(&mut r, UnitHandle::from_raw(1), sim_world);
        assert_eq!(ops(&r), [Trace::ResetComplex, Trace::ResetUnit, Trace::ResetRts, Trace::SetInvalidate]);
        let unit = crate::units::eu_more::allocate_unit(true, sim_world);
        let id = rec::with_units_mut(|units| {
            let id = units.id_of_handle(unit).unwrap();
            let u = units.get_mut(id).unwrap();
            u.add_contact_head(2);
            u.push_owned_goal_queue(Box::default());
            id
        });
        let mut r = Rec { live: Some(unit), ..Rec::default() };
        let pending = super::super::step::UnitStep::live(unit, super::super::cu_life::PendingModelRelease::free_parts);
        last_dereference(&mut r, UnitHandle::from_u64(unit), pending, sim_world);
        assert_eq!(ops(&r), [Trace::FreeNode, Trace::ClearReferences, Trace::ClearModel]);
        assert!(rec::with_unit(unit, |_| ()).is_none());
        assert!(rec::with_world_unit(rec::UnitKey::Id(id), |_, _, _| ()).is_none());
    }

    #[test]
    fn only_units_without_goal_callbacks_enter_the_base_destructor_during_detach() {
        use crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
        for queued in [false, true] {
            let mut world = crate::World::new();
            let mut u = Box::new(crate::world::Unit::new(true));
            u.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
            if queued {
                u.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
                    goals: vec![Some(crate::ids::GoalId::fixture(7))],
                    ..Default::default()
                }));
            }
            let (id, _) = world.units_mut().insert(u, false);
            let step = detach(&mut world, id, &mut std::iter::empty(), Some(ModelPlacement::cleared())).unwrap();
            if queued {
                assert!(matches!(step,Detached::Queues(q) if q.len()==1));
                assert_eq!(world.units().get(id).unwrap().rts.mObjectKind.mValue, EE_OBJECT_COMPLEX_UNIT);
            } else {
                assert!(matches!(step, Detached::Base(_)));
                assert!(!world.units().contains(id));
            }
        }
    }

    #[test]
    fn effects_are_detached_in_order_and_only_from_the_original_generation() {
        use crate::ids::AreaEffectHandle;
        let mut world = crate::World::new();

        let (id, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        let a = AreaEffectHandle::from_raw(1).unwrap();
        let b = AreaEffectHandle::from_raw(2).unwrap();
        let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
        cx.mAffectingAreaEffects.items = vec![a, b, a];
        cx.mAreaEffects.items = vec![b];
        cx.mBuildQueue.push(Default::default());
        let mut effects = [UnitEffectList::Affecting, UnitEffectList::Generated].into_iter();
        assert!(
            matches!(detach(&mut world,id,&mut effects,None),Some(Detached::Effects(items)) if items.items==[a,b,a])
        );
        // A release callback may still observe or change generated effects.
        let cx = &mut world.units_mut().get_mut(id).unwrap().complex;
        assert_eq!(cx.mBuildQueue.len(), 1);
        cx.mAreaEffects.items.push(a);
        assert!(matches!(detach(&mut world,id,&mut effects,None),Some(Detached::Effects(items)) if items.items==[b,a]));
        assert_eq!(world.units().get(id).unwrap().complex.mBuildQueue.len(), 1);
        let old = ModelHandle::from_raw(1 << 32 | 4);
        let u = world.units_mut().get_mut(id).unwrap();
        u.physical_model.model = old;
        u.add_contact_head(7);
        u.push_owned_goal_queue(Box::new(crate::units::goals::EeUnitsGoalQueue {
            goals: vec![Some(crate::ids::GoalId::fixture(7))],
            ..Default::default()
        }));
        assert!(matches!(detach(&mut world, id, &mut effects, None), Some(Detached::Model(m,_)) if m == old));
        assert_eq!(world.units().get(id).unwrap().contacts(), &[7]);
        let cleared = || Some(ModelPlacement::cleared());
        assert!(matches!(detach(&mut world, id, &mut effects, cleared()),Some(Detached::Queues(q)) if q.len()==1));
        let u = world.units().get(id).unwrap();
        assert!(u.contacts().is_empty());
        assert_eq!(u.goal_queue_count(), 0);
        assert!(u.physical_model.model.is_none());
        assert!(world.units().get(id).unwrap().complex.mBuildQueue.is_empty());
        world.units_mut().remove(id).unwrap();
        let (next, _) = world.units_mut().insert(Box::new(crate::world::Unit::new(true)), false);
        world.units_mut().get_mut(next).unwrap().complex.mBuildQueue.push(Default::default());
        world.units_mut().get_mut(next).unwrap().physical_model.model = old;
        assert!(detach(&mut world, id, &mut effects, None).is_none());
        assert!(detach(&mut world, id, &mut effects, cleared()).is_none());
        assert_eq!(world.units().get(next).unwrap().physical_model.model, old);
        assert_eq!(world.units().get(next).unwrap().complex.mBuildQueue.len(), 1);
    }

    #[test]
    fn sounds_are_released_before_the_new_one_is_kept() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec { answers: vec![(Trace::Read(Query::HasSound), 1)], ..Default::default() };
        set_sound(&mut r, UnitHandle::from_raw(1), 0x50, sim_world);
        assert_eq!(
            r.log,
            [
                (Trace::Read(Query::HasSound), 0, 0, 0),
                (Trace::DereferenceSound, 0, 0, 0),
                (Trace::SetSound, 0, 0, 0),
                (Trace::SetSound, 0x50, 0, 0),
                (Trace::ReferenceSound, 0, 0, 0)
            ]
        );
        let mut r = Rec::default();
        set_sound(&mut r, UnitHandle::from_raw(1), 0, sim_world);
        assert_eq!(ops(&r), [Trace::Read(Query::HasSound), Trace::SetSound, Trace::SetSound]);
    }

    #[test]
    fn the_heal_effect_is_destroyed_only_when_there_is_one() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        release_heal_effect(&mut r, UnitHandle::from_raw(1), sim_world);
        assert_eq!(ops(&r), [Trace::Read(Query::NoHealEffect), Trace::DestroyHealEffect, Trace::SetClearHeal]);
        let mut r = Rec { answers: vec![(Trace::Read(Query::NoHealEffect), 1)], ..Default::default() };
        release_heal_effect(&mut r, UnitHandle::from_raw(1), sim_world);
        assert_eq!(ops(&r), [Trace::Read(Query::NoHealEffect)]);
    }

    #[test]
    fn a_surviving_parent_and_both_growth_links_are_updated_in_one_edit() {
        use crate::units::step::UnitStep;
        use crate::world::Unit;
        let mut world = crate::World::new();
        let (child, young) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (old, first) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let (parent, next) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        assert!(PendingLink::hold(UnitStep::new(&mut world, young, false), UnitHandle::from_u64(first)).is_none());
        assert_eq!(world.units().holders(child), Some(2));
        assert_eq!(world.units().holders(old), Some(2));
        assert_eq!(world.units().get(old).unwrap().complex.mHeldUnits, [Some(child)]);
        assert!(PendingLink::hold(UnitStep::new(&mut world, young, false), UnitHandle::from_u64(next)).is_none());
        assert_eq!(world.units().holders(old), Some(1));
        assert_eq!(world.units().get(child).unwrap().complex.mHolder, Some(parent));
        assert_eq!(world.units().get(parent).unwrap().complex.mHeldUnits, [Some(child)]);
        assert_eq!(world.units().holders(parent), Some(2));
        assert_eq!(world.units().holders(child), Some(3));
    }

    #[test]
    fn holding_queues_and_parts() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        hold_unit(&mut r, UnitHandle::from_raw(1), UnitHandle::from_raw(7), sim_world);
        assert_eq!(ops(&r), [Trace::ReferenceOther, Trace::HoldPeer, Trace::Link(Link::HoldByGrowth)]);
        assert!(r.log[..3].iter().all(|e| e.1 == 7));
        let mut r = Rec { queues: 2, ..Default::default() };
        clear_all_goal_queues(&mut r, UnitHandle::from_raw(1), sim_world);
        let cleared: Vec<i64> = r.log.iter().filter(|e| e.0 == Trace::ClearGoalQueue).map(|e| e.2).collect();
        assert_eq!(cleared, [0, 1]);
        let mut r = Rec { answers: vec![(Trace::NotCurrentPlayer, 1)], ..Default::default() };
        part_finished(&mut r, UnitHandle::from_raw(1), sim_world);
        assert_eq!(ops(&r), [Trace::SightOnHere, Trace::NotCurrentPlayer, Trace::ShowOnMinimap]);
    }

    #[test]
    fn the_combat_world_wrappers_record_each_answer_after_it() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec { answers: vec![(Trace::TargetIgnored, 1)], ..Default::default() };
        assert!(is_target_ignored(&mut r, UnitHandle::from_raw(1), UnitHandle::from_raw(9), true, sim_world));
        assert_eq!(r.log, [(Trace::TargetIgnored, 9, 1, 0), (Trace::CaptureIgnored, 9, 1, 1)]);
        let mut r = Rec::default();
        assert!(!reach(&mut r, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world));
        assert_eq!(r.log, [(Trace::WorldCanReach, 9, 0, 0), (Trace::SCaptureCanReach, 9, 0, 0)]);
        let mut r = Rec::default();
        ignore_target(&mut r, UnitHandle::from_raw(1), UnitHandle::from_raw(9), sim_world);
        assert_eq!(ops(&r), [Trace::IgnoreTarget, Trace::CaptureIgnore]);
    }

    #[test]
    fn the_animation_frame() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        set_animation_frame(&mut r, UnitHandle::from_raw(1), 7, sim_world);
        assert_eq!(r.log, [(Trace::SetAnimationModel, 0, 0, 0), (Trace::SetModelFrame, 0, 7, 0)]);
    }

    #[test]
    fn the_insurance_line_is_built_in_the_originals_order() {
        let sim_world = &mut crate::World::new();
        let mut r = Rec::default();
        r.insurance_notice(UnitHandle::from_raw(1), crate::ids::PlayerHandle::from_raw(0x60), 3, 100, sim_world);
        assert_eq!(ops(&r), [Trace::SInsuranceChatLine, Trace::InsuranceSound]);
        assert_eq!(r.log[0].1, 0x60);
    }
}
