//! Time Warp holds the target, takes it off the map and restores it near
//! its saved tile. A long tick can cross all three thresholds in order.

use super::calamity_class::ClassSnapshot;
use super::calamity_record::{EeCalamityFields, WarpStep};
use crate::units::{rec::UnitKey, step::UnitStep};

#[cfg(not(test))]
use {
    super::{
        calamity_placement,
        calamity_record::{OrderMedia, OrderObservation},
        calamity_warp_fx as fx, calamity_warp_travel as travel, contagion_functor,
    },
    crate::units::{
        cu_body::{self, game::Game},
        cu_misc, rec,
        step::StepUnit,
        uck_kinds,
    },
};

const TIME_WARP: i32 = 0x0f;

pub(super) enum Launch {
    Missing,
    Dead,
    Disabled(Option<(u64, i64)>),
}

impl Launch {
    pub(super) fn prepare(world: &mut crate::World, target: u64) -> Self {
        let Some((key, unit)) = UnitKey::ComplexOf(target).resolve(world) else { return Self::Missing };
        if unit.unit.mHitPoints <= 0 {
            return Self::Dead;
        }
        Self::Disabled(UnitStep::retained(world, key).set_disabled(true, TIME_WARP))
    }
}

pub(super) fn start(step: &mut WarpStep<'_>, launch: Launch) -> bool {
    let owner = step.owner;
    let change = match launch {
        Launch::Missing => return false,
        Launch::Dead => {
            step.fields.mIntPlaceHolder2 = -1;
            return false;
        }
        Launch::Disabled(change) => change,
    };
    #[cfg(test)]
    let _ = change;
    #[cfg(not(test))]
    {
        let game = &mut Game::for_owner(owner);
        if let Some(recipient) = change {
            cu_misc::finish_disabled(game, recipient, true, TIME_WARP);
        }
        let target = step.links.mTargetUnit as u64;
        let Some(complex) = rec::with_unit_in(owner, UnitKey::ComplexOf(target), |unit| unit.as_handle()) else {
            return false;
        };
        cu_misc::halt(game, complex);
    }
    if let Some(handle) = super::calamity_warp_fx::launch(owner, &step.links, step.class) {
        step.links.mEffectHandle.mValue = handle;
    }
    true
}

/// The original crossing check subtracts elapsed time from the rounded age.
fn tint_due(class: &ClassSnapshot, age: f32, elapsed: f32) -> bool {
    let depart = class.warp_depart_time as f32;
    age - elapsed < depart && age >= depart
}

/// Test return after departure, which can cancel both transitions.
fn depart_due(class: &ClassSnapshot, f: &EeCalamityFields) -> bool {
    !f.mBoolPlaceHolder1 && f.mTimeAlive >= class.warp_away_time as f32
}

fn return_due(class: &ClassSnapshot, f: &EeCalamityFields) -> bool {
    !f.mBoolPlaceHolder2 && f.mTimeAlive >= class.lifetime - class.warp_away_time as f32
}

/// The same saved field is a blink timer while tinted and height above
/// ground while away. Leave the expired value visible through the blink.
fn blink_timer(class: &ClassSnapshot, f: &mut EeCalamityFields, elapsed: f32) -> Option<f32> {
    f.mFloatPlaceHolder1 -= elapsed;
    let away = class.warp_away_time as f32;
    (f.mFloatPlaceHolder1 <= 0.).then_some(if f.mTimeAlive > away * 0.5 { away * 0.025 } else { away * 0.1 })
}

#[cfg(not(test))]
fn destroy_effect(step: &mut WarpStep<'_>) {
    if step.links.mEffectHandle.mValue != 0 {
        step.links.retire_effect(step.owner, step.capture);
        step.commit();
    }
}

#[cfg(not(test))]
fn play(step: &mut WarpStep<'_>, effect: Option<u32>, departing: bool) {
    if let Some(effect) = effect {
        step.links.mEffectHandle.mValue = effect;
        step.commit();
    }
    OrderMedia::WarpSound { handle: step.handle, departing }.emit(step.owner);
}

#[cfg(not(test))]
fn depart(step: &mut WarpStep<'_>) {
    let owner = step.owner;
    fx::away(owner, &step.links, step.class);
    destroy_effect(step);
    if step.capture {
        OrderObservation::WarpDepart.emit(owner);
    }
    match travel::depart(owner, step.links.mTargetUnit as u64) {
        travel::Departure::Absent => {}
        travel::Departure::Finished => {
            step.fields.mIntPlaceHolder2 = -1;
            step.fields.mBoolPlaceHolder2 = true;
        }
        travel::Departure::Away { position, height, yaw, complex } => {
            step.fields.mFloatPlaceHolder1 = height;
            step.fields.mFloatPlaceHolder2 = yaw;
            step.links.mTargetLocation = position;
            step.commit();
            calamity_placement::off_map(owner, complex, 3);
        }
    }
    step.fields.mBoolPlaceHolder1 = true;
    step.commit();
}

#[cfg(not(test))]
fn return_target(step: &mut WarpStep<'_>) {
    let owner = step.owner;
    if step.capture {
        OrderObservation::WarpReturn.emit(owner);
    }
    let target = step.links.mTargetUnit as u64;
    if let Some(arrival) = travel::return_target(owner, step.class, target, step.tile, &step.fields) {
        play(step, arrival.effect, false);
        arrival.finish(owner);
    }
    step.fields.mBoolPlaceHolder2 = true;
    step.commit();
}

/// Age and both sound updates have already been applied by the tick driver.
#[cfg(not(test))]
pub(super) fn update(step: &mut WarpStep<'_>, elapsed: f32) -> bool {
    let owner = step.owner;
    let target = UnitKey::ComplexOf(step.links.mTargetUnit as u64);
    match fx::status(owner, target, tint_due(step.class, step.fields.mTimeAlive, elapsed)) {
        fx::Status::Dead => {
            step.fields.mIntPlaceHolder2 = -1;
            return true;
        }
        fx::Status::Tint(pose) => {
            let effect = fx::tint(owner, pose, step.class);
            play(step, effect, true);
        }
        fx::Status::Alive => {}
    }
    if depart_due(step.class, &step.fields) {
        depart(step);
    }
    if return_due(step.class, &step.fields) {
        return_target(step);
    }
    let tinted = rec::with_world_unit_in(owner, target, |world, id, unit| {
        unit.complex.mIsTinted.then(|| (id, world.shared.recording.active()))
    })
    .flatten();
    if let Some((id, capture)) = tinted {
        if let Some(next) = blink_timer(step.class, &mut step.fields, elapsed) {
            step.commit();
            fx::blink(owner, id, capture);
            step.fields.mFloatPlaceHolder1 = next;
        }
    }
    step.fields.mIntPlaceHolder2 == -1
}

fn resume_action(category: u32) -> crate::unit_ids::EEUnitActionID {
    use crate::unit_ids::{EEUnitActionID as Action, EEUnitCategory as Category};
    if category == Category::kUnitCategoryAirplane as u32 || category == Category::kUnitCategoryPlanetSpaceship as u32 {
        Action::kActionCircle
    } else {
        Action::kActionIdle
    }
}

#[cfg(not(test))]
pub(super) fn stop(step: &mut WarpStep<'_>) {
    let owner = step.owner;
    let target = step.links.mTargetUnit as u64;
    let complex = UnitStep::for_owner(owner, StepUnit::ComplexOf(target), |unit| {
        let live = unit.world.units_mut().get_mut(unit.key?)?;
        if live.unit.mHitPoints <= 0 {
            return None;
        }
        live.complex.mIsTinted = false;
        Some(unit.handle)
    });
    let Some(complex) = complex else {
        step.fields.mIntPlaceHolder2 = -1;
        return;
    };
    contagion_functor::clear_orders(owner, complex);
    // Clearing the queues can change the class and relink the target part.
    let next = rec::with_world_unit_in(owner, complex, |world, _, unit| {
        let category = unit.unit.mUnitClass.and_then(|id| world.class(id)).map_or(0, |class| class.fields.mCategory);
        (rec::complex_handle_in(world, target), resume_action(category))
    });
    if let Some((unit, action)) = next.filter(|(unit, _)| *unit != 0) {
        cu_body::start_action(&mut Game::for_owner(owner), unit, action as i64);
        uck_kinds::game::current_action(owner, unit, false);
    }
    destroy_effect(step);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::unit_ids::{EEUnitActionID as Action, EEUnitCategory as Category};
    use crate::world::{game_hooks::TestOwner, heads::CalamityHead, Unit};

    fn warp() -> ClassSnapshot {
        ClassSnapshot { lifetime: 10000., warp_depart_time: 500, warp_away_time: 3000, ..Default::default() }
    }

    fn begin(step: &mut WarpStep<'_>) -> bool {
        let launch = step.owner.update(|world| Launch::prepare(world, step.links.mTargetUnit as u64));
        start(step, launch)
    }

    #[test]
    fn start_checks_the_linked_unit_before_disabling_it() {
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(key);
        let (_, target) = world.units_mut().insert(part, false);
        let owner = TestOwner(std::sync::Mutex::new(world));
        let class = warp();
        let head = CalamityHead::empty();
        let mut step = WarpStep {
            owner: &owner,
            class: &class,
            handle: 1,
            capture: false,
            fields: head.fields,
            links: head.links,
            tile: head.tail.mTilePlaceHolder1,
        };
        assert!(!begin(&mut step));
        assert_eq!(step.fields.mIntPlaceHolder2, 0);

        step.links.mTargetUnit = target as usize;
        owner.0.lock().unwrap().units_mut().get_mut(key).unwrap().unit.mHitPoints = 0;
        assert!(!begin(&mut step));
        assert_eq!(step.fields.mIntPlaceHolder2, -1);

        step.fields = head.fields;
        owner.0.lock().unwrap().units_mut().get_mut(key).unwrap().unit.mHitPoints = 12;
        assert!(begin(&mut step));
        let w = owner.0.lock().unwrap();
        let target = &w.units().get(key).unwrap().complex;
        assert!(target.mIsDisabled);
        assert_eq!(target.mDisabledReason, 0x0f);
    }

    #[test]
    fn crossing_both_travel_thresholds_allows_return_unless_departure_cancelled_it() {
        let class = warp();
        assert!(tint_due(&class, 500., 10.));
        assert!(!tint_due(&class, 510., 10.));
        let mut fields = EeCalamityFields { mTimeAlive: 7000., ..Default::default() };
        assert!(tint_due(&class, fields.mTimeAlive, 7000.));
        assert!(depart_due(&class, &fields));
        fields.mBoolPlaceHolder1 = true;
        assert!(!depart_due(&class, &fields));
        assert!(return_due(&class, &fields));
        fields.mBoolPlaceHolder2 = true;
        assert!(!return_due(&class, &fields));
    }

    #[test]
    fn blink_accelerates_strictly_after_the_halfway_point() {
        let mut fields = EeCalamityFields { mTimeAlive: 1500., mFloatPlaceHolder1: 30., ..Default::default() };
        assert_eq!(blink_timer(&warp(), &mut fields, 10.), None);
        assert_eq!(blink_timer(&warp(), &mut fields, 20.), Some(300.));
        assert_eq!(fields.mFloatPlaceHolder1, 0.);
        fields.mTimeAlive += 1.;
        assert_eq!(blink_timer(&warp(), &mut fields, 1.), Some(75.));
        assert_eq!(fields.mFloatPlaceHolder1, -1.);
    }

    #[test]
    fn only_airplanes_and_planet_spaceships_resume_circling() {
        assert_eq!(resume_action(Category::kUnitCategoryAirplane as u32), Action::kActionCircle);
        assert_eq!(resume_action(Category::kUnitCategoryPlanetSpaceship as u32), Action::kActionCircle);
        assert_eq!(resume_action(Category::kUnitCategoryGate as u32), Action::kActionIdle);
    }
}
