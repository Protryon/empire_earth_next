//! Apply a fixed, random or percentage change to a unit attribute.
//! Reads, draws and writes are ordered so later changes see earlier results.

use crate::ids::UnitHandle;
use crate::scenario::aivar::lrintf;
use crate::scenario::class_attribute::unit_amount;
use crate::scenario::effect_types::AttributeChange;
use crate::scenario::ftol;
use crate::scenario::kinds::{AmountMode, UnitAttribute};

use crate::scenario::world_views::UnitEdit;
use crate::units::uck_kinds::ActionChange;

/// Keep the runtime ID and arena handle together when resolving a change.
/// A missing handle and an unregistered handle have different wire values.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitIdentity {
    pub(super) handle: Option<UnitHandle>,
    pub(super) id: i32,
}

impl UnitIdentity {
    pub(super) const MISSING: Self = Self { handle: None, id: -1 };
    pub(super) fn read(world: &crate::World, handle: Option<UnitHandle>) -> Self {
        if handle.is_none() {
            return Self::MISSING;
        }
        let id = world.units().get_by_handle(handle).map_or(0, |unit| unit.rts.mUnitID as i32);
        Self { handle, id }
    }
}

#[derive(Debug, Default, Clone, Copy)]
pub(super) struct ChangeState {
    pub complex: bool,
    pub complex_handle: Option<UnitHandle>,
    pub animation: Animation,
    pub owner: Option<crate::ids::PlayerHandle>,
    pub population: i64,
    pub hp: i32,
    pub max_hp: i32,
    pub resource: bool,
    pub carry: i32,
    pub amount: i32,
    pub gathering: bool,
    pub resource_type: u32,
    pub max_flight: i32,
    pub flight: i32,
    pub capacity: i32,
    pub garrison: i32,
    pub max_ammo: u32,
    pub ammo: u32,
    pub class_scale: f32,
    pub scale: f32,
    pub reload: (i32, i32),
    pub power: (i32, i32),
    pub rotting: (i32, i32),
    pub variables: [i32; 3],
}

/// Only work that may re-enter simulation escapes the borrowed edit phase.
#[cfg_attr(test, derive(Debug, Clone, Copy, PartialEq, Eq))]
pub(super) enum FollowUp {
    HitPoints(i32),
    Kill,
    Depleted { owner: Option<crate::ids::PlayerHandle> },
    RandomResource,
    Garrison { change: GarrisonChange, capacity: i32 },
    QueueLoad(Option<UnitHandle>),
    WaitForCost(Option<UnitHandle>),
    Notify(ActionChange),
    Pause(Animation, bool),
    Built { complex: Option<UnitHandle>, built: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct GarrisonChange {
    pub complex: Option<UnitHandle>,
    pub delta: i32,
    pub population: i64,
}

/// Unit edits share the same selection rule. Only the resolved part is
/// passed in. A phase that needs a gameplay callback returns its arguments.
pub(super) trait UnitMutation {
    type Output;
    fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) -> Self::Output;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Animation {
    pub complex: Option<UnitHandle>,
    pub animation: i64,
    pub frame: i64,
}

/// Resume only after a random draw or unit callback. The part is fixed,
/// but its complex link and the class used for notification can change.
pub(super) enum ChangePhase {
    Start(AttributeChange),
    ResourceChosen(u32),
    GarrisonAdded(i32),
    LoadQueued,
    CommandStarted,
}

impl UnitMutation for ChangePhase {
    type Output = Option<FollowUp>;
    fn apply(self, world: &mut crate::World, part: Option<UnitHandle>) -> Option<FollowUp> {
        use crate::units::rec::complex_of;
        match self {
            Self::Start(change) => {
                let unit = super::world_views::change_state(world, part)?;
                adjust(unit, change, |edit| {
                    edit.apply(world, part);
                })
            }
            Self::ResourceChosen(kind) => {
                UnitEdit::ResourceType(kind).apply(world, part);
                None
            }
            Self::GarrisonAdded(capacity) => {
                let complex = complex_of(world, part);
                let unit = world.units().get_by_handle(complex)?;
                (unit.complex.mGarrisonCount == capacity).then_some(FollowUp::QueueLoad(complex))
            }
            Self::LoadQueued => Some(FollowUp::WaitForCost(complex_of(world, part))),
            Self::CommandStarted => Some(FollowUp::Notify(ActionChange::for_part(world, part))),
        }
    }
}

pub(super) trait ChangeHost {
    fn advance(&mut self, phase: ChangePhase, sim_world: &mut crate::World) -> Option<FollowUp>;
    fn random(&mut self, low: i32, high: i32, sim_world: &mut crate::World) -> i32;
    fn hit_points(&mut self, hp: i32, sim_world: &mut crate::World);
    fn kill(&mut self, sim_world: &mut crate::World);
    fn resource_taken(&mut self, owner: Option<crate::ids::PlayerHandle>, sim_world: &mut crate::World);
    fn kill_resource(&mut self, sim_world: &mut crate::World);
    fn add_garrison(&mut self, garrison: GarrisonChange, sim_world: &mut crate::World);
    fn queue_load(&mut self, complex: Option<UnitHandle>, sim_world: &mut crate::World);
    fn wait_for_cost(&mut self, complex: Option<UnitHandle>, sim_world: &mut crate::World);
    fn action_changed(&mut self, notification: ActionChange, sim_world: &mut crate::World);
    fn pause(&mut self, animation: Animation, paused: bool, sim_world: &mut crate::World);
    fn built(&mut self, complex: Option<UnitHandle>, built: bool, sim_world: &mut crate::World);
}

pub(crate) const ACTION_WAIT_FOR_GARRISON_COST: i64 = 12008;

/// The amount `EEChangeUnit` starts from: a draw in `[minimum, maximum]` when `maximum` is set, else `minimum`;
/// `random` draws again, from `[0, minimum]`, or (a percent) from a range that skips `minimum..=maximum`.
fn amount<H: ChangeHost>(
    h: &mut H,
    percent: bool,
    minimum: i32,
    maximum: u32,
    random_amount: bool,
    sim_world: &mut crate::World,
) -> i32 {
    let mut a = if maximum != 0 { h.random(minimum, maximum as i32, sim_world) } else { minimum };
    if random_amount {
        if !percent {
            a = h.random(0, minimum, sim_world);
        } else {
            let rest = (if maximum > 100 { 0 } else { 100_u32.wrapping_sub(maximum) }) as i32;
            a = h.random(0, minimum.wrapping_add(rest), sim_world);
            if a >= minimum {
                // `theAmount += 1 + (inMaximum - inMinimum)` in unsigned long
                let step = 1_u32.wrapping_add(maximum.wrapping_sub(minimum as u32));
                a = (a as u32).wrapping_add(step) as i32;
            }
        }
    }
    a
}

/// Resolve all initial random draws before borrowing the target. The
/// resulting direct edits are visible to any subsequent callback.
pub(super) fn change_unit<H: ChangeHost>(
    h: &mut H,
    mut change: AttributeChange,
    maximum: u32,
    random_amount: bool,
    sim_world: &mut crate::World,
) {
    change.amount = amount(h, change.percent, change.amount, maximum, random_amount, sim_world);
    let next = h.advance(ChangePhase::Start(change), sim_world);
    resume_change(h, next, sim_world);
}

/// Fixed scenario effects have already performed the initial edit while
/// resolving the saved ID. Only callbacks and their follow-ups remain.
pub(super) fn resume_change<H: ChangeHost>(h: &mut H, mut pending: Option<FollowUp>, sim_world: &mut crate::World) {
    while let Some(next) = pending {
        let phase = match next {
            FollowUp::HitPoints(hp) => return h.hit_points(hp, sim_world),
            FollowUp::Kill => return h.kill(sim_world),
            FollowUp::Depleted { owner } => {
                h.resource_taken(owner, sim_world);
                return h.kill_resource(sim_world);
            }
            FollowUp::RandomResource => ChangePhase::ResourceChosen(h.random(2, 6, sim_world) as u32),
            FollowUp::Garrison { change, capacity } => {
                h.add_garrison(change, sim_world);
                ChangePhase::GarrisonAdded(capacity)
            }
            FollowUp::QueueLoad(complex) => {
                h.queue_load(complex, sim_world);
                ChangePhase::LoadQueued
            }
            FollowUp::WaitForCost(complex) => {
                h.wait_for_cost(complex, sim_world);
                ChangePhase::CommandStarted
            }
            FollowUp::Notify(notification) => return h.action_changed(notification, sim_world),
            FollowUp::Pause(animation, paused) => return h.pause(animation, paused, sim_world),
            FollowUp::Built { complex, built } => return h.built(complex, built, sim_world),
        };
        pending = h.advance(phase, sim_world);
    }
}

fn adjust(unit: ChangeState, change: AttributeChange, mut write: impl FnMut(UnitEdit)) -> Option<FollowUp> {
    use UnitAttribute as A;
    let AttributeChange { attribute, percent, amount: mut a, mode } = change;
    let mode = AmountMode::of_unit(mode);
    let attribute = UnitAttribute::from_number(attribute)?;
    let complex = unit.complex;
    type Counter = ((i32, i32), fn(i32) -> UnitEdit);
    let mut counter: Option<Counter> = None;
    match attribute {
        A::HitPoints => {
            let hp = unit.hp;
            if hp > 0 {
                let max = unit.max_hp;
                a = unit_amount(percent, mode, a, max as f32, hp, false);
                if a > 0 {
                    return Some(FollowUp::HitPoints(a));
                }
                if unit.resource {
                    write(UnitEdit::ResourceAmount(0));
                    return Some(FollowUp::Depleted { owner: unit.owner });
                }
                return Some(FollowUp::Kill);
            }
        }
        A::AnyResource | A::Resource(_) => {
            let carry = unit.carry;
            let current = unit.amount;
            a = unit_amount(percent, mode, a, carry as f32, current, true);
            let A::Resource(resource) = attribute else {
                // any resource: a random type unless the unit is gathering, which keeps the type it gathers
                write(UnitEdit::ResourceAmount(a));
                return (!complex || !unit.gathering).then_some(FollowUp::RandomResource);
            };
            let state = resource as u32;
            if complex && unit.gathering && unit.resource_type != state {
                return None;
            }
            write(UnitEdit::ResourceAmount(a));
            write(UnitEdit::ResourceType(state));
        }
        A::FlightTime if complex => {
            let time = if percent {
                let stats = unit.max_flight;
                lrintf(stats as f32 * a as f32 * 0.01f32)
            } else {
                ftol(a as f32 / 0.001f32 + 0.5f32)
            };
            let current = unit.flight;
            write(UnitEdit::FlightTime(unit_amount(false, mode, time, 0.0, current, true)));
        }
        A::Garrison if complex => {
            let capacity = unit.capacity;
            if capacity > 0 {
                let count = unit.garrison;
                a = unit_amount(percent, mode, a, capacity as f32, count, true);
                let mut delta = a.wrapping_sub(count);
                if capacity < count.wrapping_add(delta) {
                    delta = capacity.wrapping_sub(count);
                }
                return Some(FollowUp::Garrison {
                    change: GarrisonChange { complex: unit.complex_handle, delta, population: unit.population },
                    capacity,
                });
            }
        }
        A::Ammunition if complex => {
            // the class's ammunition as `(float)(unsigned long)`, the unit's as `(long)`
            let class = unit.max_ammo;
            let current = unit.ammo;
            a = unit_amount(percent, mode, a, class as f32, current as i32, true);
            if current != a as u32 {
                write(UnitEdit::Ammunition(a as u32));
            }
        }
        A::AnimationPaused if complex => return Some(FollowUp::Pause(unit.animation, a != 0)),
        A::ReloadTime if complex => {
            counter = Some((unit.reload, UnitEdit::ReloadTimer));
        }
        A::Scale if complex => {
            let mut scale = if percent { unit.class_scale * a as f32 * 0.01f32 } else { a as f32 };
            match mode {
                AmountMode::Increase => scale += unit.scale,
                AmountMode::Decrease => scale = unit.scale - scale,
                AmountMode::Exactly => {}
            }
            if scale <= 0.0 {
                scale = 0.001;
            }
            write(UnitEdit::Scale(scale));
        }
        A::Power if complex => {
            counter = Some((unit.power, UnitEdit::Power));
        }
        A::RottingTime if complex => {
            counter = Some((unit.rotting, UnitEdit::Rotting));
        }
        A::Built if complex => return Some(FollowUp::Built { complex: unit.complex_handle, built: a != 0 }),
        A::Variable(index) if complex => {
            write(UnitEdit::Variable(index, unit_amount(false, mode, a, 0., unit.variables[index], true)));
        }
        _ => {}
    }
    if let Some(((base, current), edit)) = counter {
        a = unit_amount(percent, mode, a, base as f32, current, true);
        if current != a {
            write(edit(a));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct World {
        state: Option<ChangeState>,
        draws: Vec<i32>,
        log: Vec<String>,
    }
    impl ChangeHost for World {
        fn advance(&mut self, phase: ChangePhase, _sim_world: &mut crate::World) -> Option<FollowUp> {
            let state = self.state?;
            match phase {
                ChangePhase::Start(change) => adjust(state, change, |edit| self.log.push(format!("{edit:?}"))),
                ChangePhase::ResourceChosen(kind) => {
                    self.log.push(format!("{:?}", UnitEdit::ResourceType(kind)));
                    None
                }
                ChangePhase::GarrisonAdded(capacity) => {
                    (state.garrison == capacity).then_some(FollowUp::QueueLoad(state.complex_handle))
                }
                ChangePhase::LoadQueued => Some(FollowUp::WaitForCost(state.complex_handle)),
                ChangePhase::CommandStarted => {
                    Some(FollowUp::Notify(ActionChange::for_part(&crate::World::new(), None)))
                }
            }
        }
        fn random(&mut self, low: i32, high: i32, _: &mut crate::World) -> i32 {
            self.log.push(format!("random {low} {high}"));
            self.draws.remove(0)
        }
        fn hit_points(&mut self, hp: i32, _sim_world: &mut crate::World) {
            self.log.push(format!("hp {hp}"))
        }
        fn kill(&mut self, _sim_world: &mut crate::World) {
            self.log.push("kill".into())
        }
        fn resource_taken(&mut self, _: Option<crate::ids::PlayerHandle>, _sim_world: &mut crate::World) {
            self.log.push("taken".into())
        }
        fn kill_resource(&mut self, _sim_world: &mut crate::World) {
            self.log.push("kill_resource".into())
        }
        fn add_garrison(&mut self, change: GarrisonChange, _sim_world: &mut crate::World) {
            let delta = change.delta;
            self.log.push(format!("garrison {delta}"));
            self.state.as_mut().unwrap().garrison += delta
        }
        fn queue_load(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push("queue".into())
        }
        fn wait_for_cost(&mut self, _: Option<UnitHandle>, _sim_world: &mut crate::World) {
            self.log.push("wait".into())
        }
        fn action_changed(&mut self, _: ActionChange, _sim_world: &mut crate::World) {
            self.log.push("changed".into())
        }
        fn pause(&mut self, _: Animation, paused: bool, _sim_world: &mut crate::World) {
            self.log.push(format!("pause {paused}"))
        }
        fn built(&mut self, _: Option<UnitHandle>, built: bool, _sim_world: &mut crate::World) {
            self.log.push(format!("built {built}"))
        }
    }
    fn unit(state: ChangeState) -> World {
        World { state: Some(state), ..Default::default() }
    }
    fn complex() -> ChangeState {
        ChangeState { complex: true, ..Default::default() }
    }
    #[test]
    fn borrowed_changes_write_the_part_before_random_work_and_resolve_the_new_complex() {
        use crate::scenario::world_views::TestOwner;
        let owner = TestOwner::new();
        let (part, handle, original) = owner.update(|world| {
            let mut complex = Box::new(crate::world::Unit::new(true));
            complex.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (original, _) = world.units_mut().insert(complex, false);
            let mut unit = Box::new(crate::world::Unit::new(false));
            unit.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            unit.unit.mComplexUnit = Some(original);
            let (part, handle) = world.units_mut().insert(unit, false);
            let change = AttributeChange { attribute: 1, percent: false, amount: 8, mode: 2 };
            assert_eq!(
                ChangePhase::Start(change).apply(world, UnitHandle::from_u64(handle)),
                Some(FollowUp::RandomResource)
            );
            (part, handle, original)
        });
        let replacement = owner.update(|world| {
            assert_eq!(world.units().get(part).unwrap().unit.mResourceAmount, 8);
            let mut complex = Box::new(crate::world::Unit::new(true));
            complex.rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            let (replacement, _) = world.units_mut().insert(complex, false);
            world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(replacement);
            replacement
        });
        owner.update(|world| {
            assert_eq!(ChangePhase::ResourceChosen(4).apply(world, UnitHandle::from_u64(handle)), None);
            assert_eq!(world.units().get(part).unwrap().unit.mResourceType, 4);
            let before = world.units().get(original).unwrap().physical_model.scale;
            let scale = AttributeChange { attribute: 13, percent: false, amount: 3, mode: 2 };
            assert_eq!(ChangePhase::Start(scale).apply(world, UnitHandle::from_u64(handle)), None);
            assert_eq!(world.units().get(original).unwrap().physical_model.scale, before);
            assert_eq!(world.units().get(replacement).unwrap().physical_model.scale, 3.);
            let built = AttributeChange { attribute: 16, ..scale };
            assert_eq!(
                ChangePhase::Start(built).apply(world, UnitHandle::from_u64(handle)),
                Some(FollowUp::Built { complex: Some(world.units().key_of(replacement).unwrap()), built: true })
            );
        });
    }

    #[test]
    fn each_garrison_callback_can_replace_the_complex_or_its_class() {
        use crate::scenario::world_views::TestOwner;
        use crate::world::Unit;
        let owner = TestOwner::new();
        let (part, handle, first, second) = owner.update(|world| {
            let (part, handle) = world.units_mut().insert(Box::new(Unit::new(false)), false);
            world.units_mut().get_mut(part).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_UNIT;
            let (id, first) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(id).unwrap().rts.mObjectKind.mValue = crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(id);
            world.units_mut().get_mut(id).unwrap().complex.mGarrisonCount = 3;
            let second = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(second.0).unwrap().rts.mObjectKind.mValue =
                crate::units::kinds::EE_OBJECT_COMPLEX_UNIT;
            (part, handle, first, second)
        });
        let step = |phase: ChangePhase| {
            owner.update(|sim_world| owner.scene().edit_unit(UnitHandle::from_u64(handle), phase, sim_world))
        };
        assert_eq!(step(ChangePhase::GarrisonAdded(4)), None);
        assert_eq!(step(ChangePhase::GarrisonAdded(3)), Some(FollowUp::QueueLoad(UnitHandle::from_u64(first))));
        owner.update(|world| world.units_mut().get_mut(part).unwrap().unit.mComplexUnit = Some(second.0));
        assert_eq!(step(ChangePhase::LoadQueued), Some(FollowUp::WaitForCost(UnitHandle::from_u64(second.1))));
        let expected = owner.update(|world| {
            let class = crate::ids::ClassId::new(2);
            world.unit_classes_mut().insert(class, crate::world::UnitClass::new());
            world.units_mut().get_mut(second.0).unwrap().unit.mUnitClass = Some(class);
            ActionChange::for_unit(world, second.1)
        });
        assert_eq!(step(ChangePhase::CommandStarted), Some(FollowUp::Notify(expected)));
        owner.update(|world| {
            let complex = world.units_mut().get_mut(second.0).unwrap();
            complex.complex.mAnimation = 5;
            complex.physical_model.frame = 6;
        });
        let pause = AttributeChange { attribute: 11, percent: false, amount: 1, mode: 0 };
        assert_eq!(
            step(ChangePhase::Start(pause)),
            Some(FollowUp::Pause(Animation { complex: UnitHandle::from_u64(second.1), animation: 5, frame: 6 }, true))
        );
    }

    #[test]
    fn the_draws_come_first_and_skip_the_percent_range() {
        let sim_world = &mut crate::World::new();
        let mut w = unit(ChangeState { hp: 50, max_hp: 100, ..complex() });
        w.draws = vec![30, 40];
        change_unit(&mut w, AttributeChange { attribute: 0, percent: true, amount: 20, mode: 2 }, 60, true, sim_world);
        // [20, 60], then [0, 20 + 40]: 40 >= 20 skips past 60 (40 + 41), 81 % of 100
        assert_eq!(w.log, ["random 20 60", "random 0 60", "hp 81"]);
        let mut w = unit(complex());
        w.state = None;
        w.draws = vec![3];
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 5, mode: 0 }, 0, true, sim_world);
        assert_eq!(w.log, ["random 0 5"]);
    }

    #[test]
    fn hit_points_kill_below_one() {
        let sim_world = &mut crate::World::new();
        let mut w = unit(ChangeState { hp: 10, resource: true, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 1 }, 0, false, sim_world);
        assert_eq!(w.log, ["ResourceAmount(0)", "taken", "kill_resource"]);
        let mut w = unit(ChangeState { hp: 10, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 1 }, 0, false, sim_world);
        assert_eq!(w.log, ["kill"]);
        let mut w = unit(ChangeState { hp: 0, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 0, percent: false, amount: 20, mode: 0 }, 0, false, sim_world);
        assert!(w.log.is_empty());
    }

    #[test]
    fn resources_keep_a_gathered_type() {
        let sim_world = &mut crate::World::new();
        let mut w = unit(ChangeState { amount: 10, ..complex() });
        w.draws = vec![4];
        change_unit(&mut w, AttributeChange { attribute: 1, percent: false, amount: 5, mode: 0 }, 0, false, sim_world);
        assert_eq!(w.log, ["ResourceAmount(15)", "random 2 6", "ResourceType(4)"]);
        let mut w = unit(ChangeState { gathering: true, resource_type: 3, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 2, percent: false, amount: 5, mode: 2 }, 0, false, sim_world);
        assert!(w.log.is_empty());
        let mut w = unit(ChangeState { gathering: true, resource_type: 4, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 2, percent: false, amount: 5, mode: 2 }, 0, false, sim_world);
        assert_eq!(w.log, ["ResourceAmount(5)", "ResourceType(4)"]);
    }

    #[test]
    fn flight_time_garrison_and_ammunition() {
        let sim_world = &mut crate::World::new();
        let mut w = unit(ChangeState { flight: 1000, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 7, percent: false, amount: 3, mode: 0 }, 0, false, sim_world);
        assert_eq!(w.log, ["FlightTime(4000)"]);
        let mut w = unit(ChangeState { capacity: 5, garrison: 2, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 9, percent: false, amount: 10, mode: 0 }, 0, false, sim_world);
        assert_eq!(w.log, ["garrison 3", "queue", "wait", "changed"]);
        let mut w = unit(ChangeState { ammo: 4, ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 10, percent: false, amount: 4, mode: 2 }, 0, false, sim_world);
        assert!(w.log.is_empty());
    }

    #[test]
    fn scale_counters_and_variables() {
        let sim_world = &mut crate::World::new();
        let mut w = unit(ChangeState { scale: 1., ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 13, percent: false, amount: 3, mode: 1 }, 0, false, sim_world);
        assert_eq!(w.log, ["Scale(0.001)"]);
        let mut w = unit(ChangeState { power: (200, 50), ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 14, percent: true, amount: 10, mode: 0 }, 0, false, sim_world);
        assert_eq!(w.log, ["Power(70)"]);
        let mut w = unit(ChangeState { variables: [0, 0, 7], ..complex() });
        change_unit(&mut w, AttributeChange { attribute: 19, percent: false, amount: 9, mode: 1 }, 0, false, sim_world);
        assert_eq!(w.log, ["Variable(2, 0)"]);
        let mut w = unit(complex());
        w.state = Some(ChangeState::default());
        change_unit(&mut w, AttributeChange { attribute: 16, percent: false, amount: 1, mode: 2 }, 0, false, sim_world);
        assert!(w.log.is_empty());
    }
}
