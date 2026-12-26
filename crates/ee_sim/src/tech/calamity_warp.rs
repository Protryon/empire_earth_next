//! Time Warp holds the target, takes it off the map and restores it near
//! its saved tile. A long tick can cross all three thresholds in order.

use super::calamity_record::{EeCalamityFields, UnitSpell};
use super::{
    calamity_class::ClassSnapshot,
    calamity_placement,
    calamity_record::{OrderMedia, OrderObservation},
    calamity_warp_fx as fx, calamity_warp_travel as travel,
};
use crate::ids::UnitHandle;
use crate::units::{rec::UnitKey, step::UnitStep};
use ee_data::known::calamity;

#[cfg(not(test))]
use {
    super::contagion_functor,
    crate::units::{
        cu_body::{self, game::Game},
        cu_misc, rec, uck_kinds,
    },
};

pub(super) enum Launch {
    Missing,
    Dead,
    Disabled(Option<(Option<UnitHandle>, i64)>),
}

impl Launch {
    pub(super) fn prepare(world: &mut crate::World, target: Option<UnitHandle>) -> Self {
        let Some((key, unit)) = UnitKey::ComplexOf(target).resolve(world) else {
            return Self::Missing;
        };
        if unit.unit.hit_points <= 0 {
            return Self::Dead;
        }
        Self::Disabled(UnitStep::retained(world, key).disable(Some(calamity::TIME_WARP)))
    }
}

pub(super) fn start(step: &mut UnitSpell<'_>, launch: Launch, sim_world: &mut crate::World) -> bool {
    let owner = step.owner;
    let change = match launch {
        Launch::Missing => return false,
        Launch::Dead => {
            step.fields.int_place_holder2 = -1;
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
            cu_misc::finish_disabled(game, recipient, Some(calamity::TIME_WARP), sim_world);
        }
        if !cu_misc::halt_complex(game, step.links.target_unit, sim_world) {
            return false;
        }
    }
    if let Some(handle) = super::calamity_warp_fx::launch(owner, &step.links, &step.class, sim_world) {
        step.links.effect_handle.value = handle;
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
    !f.bool_place_holder1 && f.time_alive >= class.warp_away_time as f32
}

fn return_due(class: &ClassSnapshot, f: &EeCalamityFields) -> bool {
    !f.bool_place_holder2 && f.time_alive >= class.lifetime - class.warp_away_time as f32
}

/// The same saved field is a blink timer while tinted and height above
/// ground while away. Leave the expired value visible through the blink.
fn blink_timer(class: &ClassSnapshot, f: &mut EeCalamityFields, elapsed: f32) -> Option<f32> {
    f.float_place_holder1 -= elapsed;
    let away = class.warp_away_time as f32;
    (f.float_place_holder1 <= 0.).then_some(if f.time_alive > away * 0.5 { away * 0.025 } else { away * 0.1 })
}

fn destroy_effect(step: &mut UnitSpell<'_>, sim_world: &mut crate::World) {
    if step.links.effect_handle.value != 0 {
        step.links.retire_effect(step.owner, step.capture, sim_world);
        step.commit(sim_world);
    }
}

fn play(step: &mut UnitSpell<'_>, effect: Option<u32>, departing: bool, sim_world: &mut crate::World) {
    if let Some(effect) = effect {
        step.links.effect_handle.value = effect;
        step.commit(sim_world);
    }
    OrderMedia::WarpSound { handle: step.handle, departing }.emit(step.owner, sim_world);
}

/// Each transition continues under the same borrow until an observation,
/// a media request or a unit action must run. Resume with the current complex
/// unit except for a pending blink, which belongs to the observed generation.
pub(super) enum Phase {
    Check,
    Flash,
    Depart,
    Return,
    Place,
    Blink,
    Toggle(crate::ids::UnitId, f32),
}
pub(super) enum Event {
    Tint(fx::Pose),
    Flash(Option<fx::Pose>),
    OffMap(UnitHandle),
    Observe(OrderObservation),
    Place(travel::Return),
}

impl Phase {
    pub(super) fn advance(
        &mut self,
        world: &mut crate::World,
        step: &mut UnitSpell<'_>,
        elapsed: f32,
    ) -> Option<Event> {
        let target = UnitKey::ComplexOf(step.links.target_unit);
        loop {
            *self = match *self {
                Phase::Check => {
                    match fx::status(world, target, tint_due(&step.class, step.fields.time_alive, elapsed)) {
                        fx::Status::Dead => {
                            step.fields.int_place_holder2 = -1;
                            return None;
                        }
                        fx::Status::Tint(pose) => {
                            *self = Phase::Flash;
                            return Some(Event::Tint(pose));
                        }
                        fx::Status::Alive => Phase::Flash,
                    }
                }
                Phase::Flash => {
                    if !depart_due(&step.class, &step.fields) {
                        Phase::Return
                    } else {
                        let pose = fx::departure_pose(world, target, &step.class);
                        if pose.is_some() || step.links.effect_handle.value != 0 || step.capture {
                            *self = Phase::Depart;
                            return Some(Event::Flash(pose));
                        }
                        Phase::Depart
                    }
                }
                Phase::Depart => {
                    match travel::depart(world, target) {
                        travel::Departure::Absent => {}
                        travel::Departure::Finished => {
                            step.fields.int_place_holder2 = -1;
                            step.fields.bool_place_holder2 = true;
                        }
                        travel::Departure::Away { position, height, yaw, complex } => {
                            step.fields.float_place_holder1 = height;
                            step.fields.float_place_holder2 = yaw;
                            step.links.target_location = position;
                            step.commit_in(world);
                            *self = Phase::Return;
                            return Some(Event::OffMap(complex));
                        }
                    }
                    step.fields.bool_place_holder1 = true;
                    step.commit_in(world);
                    Phase::Return
                }
                Phase::Return => {
                    if !return_due(&step.class, &step.fields) {
                        Phase::Blink
                    } else {
                        if step.capture {
                            *self = Phase::Place;
                            return Some(Event::Observe(OrderObservation::WarpReturn));
                        }
                        Phase::Place
                    }
                }
                Phase::Place => {
                    if let Some(request) = travel::prepare_return(world, target, &step.class, step.tile) {
                        *self = Phase::Blink;
                        return Some(Event::Place(request));
                    }
                    step.fields.bool_place_holder2 = true;
                    step.commit_in(world);
                    Phase::Blink
                }
                Phase::Blink => {
                    let (id, unit) = target.resolve(world)?;
                    if !unit.complex.is_tinted {
                        return None;
                    }
                    let next = blink_timer(&step.class, &mut step.fields, elapsed)?;
                    step.commit_in(world);
                    if world.shared.recording.active() {
                        *self = Phase::Toggle(id, next);
                        return Some(Event::Observe(OrderObservation::WarpBlink));
                    }
                    Phase::Toggle(id, next)
                }
                Phase::Toggle(id, next) => {
                    fx::blink(world, id);
                    step.fields.float_place_holder1 = next;
                    return None;
                }
            }
        }
    }
}

impl Event {
    pub(super) fn deliver(self, step: &mut UnitSpell<'_>, sim_world: &mut crate::World) {
        let owner = step.owner;
        match self {
            Event::Tint(pose) => {
                let effect = fx::tint(owner, pose, &step.class, sim_world);
                play(step, effect, true, sim_world);
            }
            Event::Flash(pose) => {
                if let Some(pose) = pose {
                    fx::away(owner, pose, &step.class, sim_world);
                }
                destroy_effect(step, sim_world);
                if step.capture {
                    OrderObservation::WarpDepart.emit(owner, sim_world);
                }
            }
            Event::OffMap(complex) => {
                calamity_placement::off_map(owner, complex, calamity_placement::SpellDeparture::TimeWarp, sim_world);
                step.fields.bool_place_holder1 = true;
                step.commit(sim_world);
            }
            Event::Observe(event) => event.emit(owner, sim_world),
            #[cfg(test)]
            Event::Place(_) => panic!("warp placement needs the integration build"),
            #[cfg(not(test))]
            Event::Place(request) => {
                if let Some(arrival) = travel::return_target(owner, &step.class, request, &step.fields, sim_world) {
                    play(step, arrival.effect, false, sim_world);
                    arrival.finish(owner, sim_world);
                }
                step.fields.bool_place_holder2 = true;
                step.commit(sim_world);
            }
        }
    }
}

#[cfg(test)]
pub(super) fn observed_blink(step: &mut UnitSpell<'_>, sim_world: &mut crate::World) {
    let mut phase = Phase::Blink;
    let owner = step.owner;
    let Some(Event::Observe(event)) = owner.update_in(sim_world, |world| phase.advance(world, step, 1.)) else {
        panic!("blink observer")
    };
    event.emit(owner, sim_world);
    assert!(phase.advance(sim_world, step, 1.).is_none());
}

fn resume_action(class: Option<&crate::world::UnitClass>) -> crate::unit_ids::EEUnitActionID {
    use crate::unit_ids::EEUnitActionID as Action;
    if class.is_some_and(|class| class.fields.has_role(ee_data::unit_roles::Role::Airplane)) {
        Action::kActionCircle
    } else {
        Action::kActionIdle
    }
}

/// Stop runs after the Stopping observer. Resolve the current complex
/// generation while borrowing the active cast and remove its tint before
/// clearing orders. A dead or missing target has no callbacks left here.
pub(super) fn prepare_stop(world: &mut crate::World, step: &mut UnitSpell<'_>) -> Option<UnitHandle> {
    let target = UnitKey::ComplexOf(step.links.target_unit);
    if let Some((id, _)) = target.resolve(world).filter(|(_, unit)| unit.unit.hit_points > 0) {
        let live = world.units_mut().get_mut(id).expect("resolved warp target");
        live.complex.is_tinted = false;
        return live.key();
    }
    step.fields.int_place_holder2 = -1;
    step.commit_in(world);
    None
}

#[cfg(not(test))]
pub(super) fn stop(step: &mut UnitSpell<'_>, complex: UnitHandle, sim_world: &mut crate::World) {
    let owner = step.owner;
    let target = step.links.target_unit;
    contagion_functor::clear_orders(owner, complex, sim_world);
    // Clearing the queues can change the class and relink the target part.
    let next = rec::with_world_unit_in(
        owner,
        complex,
        |world, _, unit| {
            let class = unit.unit.unit_class.and_then(|id| world.class(id));
            (rec::complex_of(world, target), resume_action(class))
        },
        sim_world,
    );
    if let Some((unit @ Some(_), action)) = next {
        cu_body::start_action(&mut Game::for_owner(owner), unit, action, sim_world);
        uck_kinds::game::current_action(owner, unit, false, sim_world);
    }
    destroy_effect(step, sim_world);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CastHandle;
    use crate::unit_ids::{EEUnitActionID as Action, EEUnitCategory as Category};
    use crate::world::{game_hooks::TestOwner, heads::CalamityHead, Unit};

    fn warp() -> ClassSnapshot {
        ClassSnapshot { lifetime: 10000., warp_depart_time: 500, warp_away_time: 3000, ..Default::default() }
    }

    fn begin(step: &mut UnitSpell<'_>, sim_world: &mut crate::World) -> bool {
        let launch = step.owner.update(|world| Launch::prepare(world, step.links.target_unit));
        start(step, launch, sim_world)
    }

    #[test]
    fn start_checks_the_linked_unit_before_disabling_it() {
        let sim_world = &mut crate::World::new();
        let mut world = crate::World::new();
        let (key, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let mut part = Box::new(Unit::new(false));
        part.unit.complex_unit = Some(key);
        let (_, target) = world.units_mut().insert(part, false);
        let owner = TestOwner(std::sync::Mutex::new(world));
        let class = warp();
        let head = CalamityHead::empty();
        let mut step = UnitSpell::read(&owner, class, CastHandle::fixture(1), &head, false);
        assert!(!begin(&mut step, sim_world));
        assert_eq!(step.fields.int_place_holder2, 0);

        step.links.target_unit = Some(target);
        owner.0.lock().unwrap().units_mut().get_mut(key).unwrap().unit.hit_points = 0;
        assert!(!begin(&mut step, sim_world));
        assert_eq!(step.fields.int_place_holder2, -1);

        step.fields = head.fields;
        owner.0.lock().unwrap().units_mut().get_mut(key).unwrap().unit.hit_points = 12;
        assert!(begin(&mut step, sim_world));
        let w = owner.0.lock().unwrap();
        let target = &w.units().get(key).unwrap().complex;
        assert!(target.is_disabled);
        assert_eq!(target.disabled_reason, Some(calamity::TIME_WARP));
    }

    #[test]
    fn long_tick_rechecks_the_return_target_but_blinks_only_the_observed_generation() {
        let owner = TestOwner::default();
        let mut world = crate::World::new();
        let (id, first) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(id).unwrap();
        unit.unit.hit_points = 1;
        unit.rts.tile_xy.get_or_insert_default()[0] = 1;
        let mut part = Box::new(Unit::new(false));
        part.unit.complex_unit = Some(id);
        let (part_id, handle) = world.units_mut().insert(part, false);
        let mut head = CalamityHead::empty();
        head.links.target_unit = Some(handle);
        head.fields.time_alive = 7000.;
        let class = warp();
        let mut step = UnitSpell::read(&owner, class, CastHandle::fixture(1), &head, true);
        let mut phase = Phase::Check;
        crate::app::capture::tests::recorded_on("warp transitions", world.shared.recording.clone(), |_| {
            let Some(Event::Tint(_pose)) = phase.advance(&mut world, &mut step, 7000.) else { panic!("tint") };

            assert!(matches!(phase.advance(&mut world, &mut step, 7000.), Some(Event::Flash(None))));
            assert!(matches!(phase.advance(&mut world,&mut step,7000.),Some(Event::OffMap(unit)) if unit==first));
            step.fields.bool_place_holder1 = true;
            assert!(matches!(
                phase.advance(&mut world, &mut step, 7000.),
                Some(Event::Observe(OrderObservation::WarpReturn))
            ));
            let (second_id, second) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(part_id).unwrap().unit.complex_unit = Some(second_id);
            assert!(
                matches!(phase.advance(&mut world,&mut step,7000.),Some(Event::Place(request)) if request.complex==second)
            );
            step.fields.bool_place_holder2 = true;
            assert!(matches!(
                phase.advance(&mut world, &mut step, 7000.),
                Some(Event::Observe(OrderObservation::WarpBlink))
            ));
            assert!(step.fields.float_place_holder1 <= 0.);
            world.units_mut().remove(second_id).unwrap();
            let (replacement, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(part_id).unwrap().unit.complex_unit = Some(replacement);
            let before = world.units().get(replacement).unwrap().complex.color;
            assert!(phase.advance(&mut world, &mut step, 7000.).is_none());
            assert_eq!(step.fields.float_place_holder1, 75.);
            assert_eq!(world.units().get(replacement).unwrap().complex.color, before);
        });
    }

    #[test]
    fn crossing_both_travel_thresholds_allows_return_unless_departure_cancelled_it() {
        let class = warp();
        assert!(tint_due(&class, 500., 10.));
        assert!(!tint_due(&class, 510., 10.));
        let mut fields = EeCalamityFields { time_alive: 7000., ..Default::default() };
        assert!(tint_due(&class, fields.time_alive, 7000.));
        assert!(depart_due(&class, &fields));
        fields.bool_place_holder1 = true;
        assert!(!depart_due(&class, &fields));
        assert!(return_due(&class, &fields));
        fields.bool_place_holder2 = true;
        assert!(!return_due(&class, &fields));
    }

    #[test]
    fn blink_accelerates_strictly_after_the_halfway_point() {
        let mut fields = EeCalamityFields { time_alive: 1500., float_place_holder1: 30., ..Default::default() };
        assert_eq!(blink_timer(&warp(), &mut fields, 10.), None);
        assert_eq!(blink_timer(&warp(), &mut fields, 20.), Some(300.));
        assert_eq!(fields.float_place_holder1, 0.);
        fields.time_alive += 1.;
        assert_eq!(blink_timer(&warp(), &mut fields, 1.), Some(75.));
        assert_eq!(fields.float_place_holder1, -1.);
    }

    #[test]
    fn only_airplanes_and_planet_spaceships_resume_circling() {
        let action = |category: Category| {
            let mut class = crate::world::UnitClass::new();
            class.fields.category = category;
            resume_action(Some(&class))
        };
        assert_eq!(action(Category::kUnitCategoryAirplane), Action::kActionCircle);
        assert_eq!(action(Category::kUnitCategoryPlanetSpaceship), Action::kActionCircle);
        assert_eq!(action(Category::kUnitCategoryGate), Action::kActionIdle);
        assert_eq!(resume_action(None), Action::kActionIdle);
    }
}
