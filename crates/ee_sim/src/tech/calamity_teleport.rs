//! Teleport gameplay. The original caster owns the two unreserved visuals.
//! Its current complex unit is the object that leaves and reenters the map.

use super::{calamity_class::ClassSnapshot, calamity_placement};
use crate::ids::{CalamityId, UnitHandle};
use crate::units::{
    rec,
    step::{StepUnit, UnitStep},
};
use crate::world::{
    effects::{EffectPlace, EffectRequest},
    game_hooks::GameWorld,
    graphic_effects::GraphicEffectId,
    outputs::MediaRequest,
};
use ee_base::math::um::lrintf;
use ee_data::known::calamity::TELEPORT;

pub(super) fn alive(world: &crate::World, caster: Option<UnitHandle>) -> bool {
    rec::unit_in(world, caster).is_some_and(|unit| unit.unit.hit_points > 0)
}

/// Both departure and hold disable the current complex generation. Neither
/// reason tints the unit, so only an airport change needs host work.
struct Departure {
    key: crate::ids::UnitId,
    airport: Option<(Option<UnitHandle>, i64)>,
}

impl Departure {
    fn begin(world: &mut crate::World, caster: Option<UnitHandle>, reason: Option<CalamityId>) -> Option<Self> {
        let part = rec::unit_in(world, caster)?;
        if part.unit.hit_points <= 0 {
            return None;
        }
        let key = part.unit.complex_unit?;
        let step = UnitStep::retained(world, key);
        step.key?;
        let airport = step.disable(reason).filter(|&(_, traffic)| traffic != 0);
        Some(Self { key, airport })
    }
}

fn notify_airport(
    owner: &dyn GameWorld,
    change: (Option<UnitHandle>, i64),
    reason: Option<CalamityId>,
    sim_world: &mut crate::World,
) {
    #[cfg(not(test))]
    crate::units::cu_misc::finish_disabled(
        &mut crate::units::cu_body::game::Game::for_owner(owner),
        change,
        reason,
        sim_world,
    );
    #[cfg(test)]
    let _ = (owner, change, reason);
}

fn visual(caster: Option<UnitHandle>, graphic_effect: Option<GraphicEffectId>) -> EffectRequest<'static> {
    EffectRequest {
        graphic_effect,
        place: EffectPlace::Unit { unit: caster, keeps_unit: false, tag_point: 0, goal_index: 0 },
    }
}

pub(super) enum Launch {
    Started,
    Airport { change: (Option<UnitHandle>, i64), caster: Option<UnitHandle>, graphic: Option<GraphicEffectId> },
}

impl Launch {
    pub(super) fn prepare(world: &mut crate::World, caster: Option<UnitHandle>, class: &ClassSnapshot) -> Option<Self> {
        let departure = Departure::begin(world, caster, Some(TELEPORT))?;
        let graphic = class.effects[0];
        if let Some(change) = departure.airport {
            return Some(Self::Airport { change, caster, graphic });
        }
        world.emit_effect(visual(caster, graphic));
        Some(Self::Started)
    }

    pub(super) fn finish(self, owner: &dyn GameWorld, sim_world: &mut crate::World) {
        if let Self::Airport { change, caster, graphic } = self {
            notify_airport(owner, change, Some(TELEPORT), sim_world);
            MediaRequest::effect(visual(caster, graphic)).submit(owner, sim_world);
        }
    }
}

/// Hold repeats SetDisabled without a spell. Keep the existing reason
/// when already disabled and read the fallback after any airport callback.
pub(super) enum Hold {
    Missing,
    Airport(crate::ids::UnitId, (Option<UnitHandle>, i64)),
    OffMap(UnitHandle),
}

impl Hold {
    pub(super) fn prepare(
        world: &mut crate::World,
        caster: Option<UnitHandle>,
        resume: Option<crate::ids::UnitId>,
    ) -> Self {
        let key = match resume {
            Some(key) => key,
            None => {
                let Some(departure) = Departure::begin(world, caster, None) else { return Self::Missing };
                if let Some(change) = departure.airport {
                    return Self::Airport(departure.key, change);
                }
                departure.key
            }
        };
        let Some(unit) = world.units_mut().get_mut(key) else { return Self::Missing };
        let location = &unit.physical_model.location;
        unit.complex.u0dc.x = location.x();
        unit.complex.u0dc.y = location.y();
        unit.key().map_or(Self::Missing, Self::OffMap)
    }

    pub(super) fn deliver(self, owner: &dyn GameWorld, sim_world: &mut crate::World) -> Option<crate::ids::UnitId> {
        match self {
            Self::Missing => {}
            Self::OffMap(unit) => {
                calamity_placement::off_map(owner, unit, calamity_placement::SpellDeparture::Teleport, sim_world)
            }
            Self::Airport(key, change) => {
                notify_airport(owner, change, None, sim_world);
                return Some(key);
            }
        }
        None
    }
}

fn arrival_health(points: i32, share: f32) -> i32 {
    lrintf(points as f32 * share).max(1)
}

/// The visual can change the arrival health or even retire this generation.
/// Only a selected unit needs another callback between the health and
/// disabled-state changes.
pub(super) struct Arrival {
    key: crate::ids::UnitId,
    share: f32,
    phase: Landing,
}

enum Landing {
    Visual([f32; 3], EffectRequest<'static>),
    Health,
    Enable,
    Done,
}

impl Arrival {
    pub(super) fn advance(&mut self, world: &mut crate::World) -> Option<crate::world::ui_posts::IconRefresh> {
        let step = UnitStep::retained(world, self.key);
        match std::mem::replace(&mut self.phase, Landing::Done) {
            Landing::Visual(at, request) => {
                step.reserve_destination(at).emit_effect(request);
                self.phase = Landing::Health;
                return None;
            }
            Landing::Health => {
                let unit = step.world.units().get(self.key)?;
                let points = arrival_health(unit.unit.hit_points, self.share);
                if let Some(ui) = crate::units::eu_body::set_points_in(step.world, step.handle, i64::from(points)) {
                    self.phase = Landing::Enable;
                    return Some(ui);
                }
            }
            Landing::Enable => {}
            Landing::Done => unreachable!("arrival completed"),
        }
        step.enable();
        None
    }

    pub(super) fn done(&self) -> bool {
        matches!(self.phase, Landing::Done)
    }
}

#[cfg(not(test))]
fn arrive(
    owner: &dyn GameWorld,
    caster: Option<UnitHandle>,
    class: &ClassSnapshot,
    key: crate::ids::UnitId,
    request: crate::units::uc_produce::FindPlacement,
    sim_world: &mut crate::World,
) -> Option<Arrival> {
    let unit = request.unit?;
    let transform = calamity_placement::find_placement(owner, &request, sim_world)?;
    calamity_placement::set_transformation(owner, unit, &transform, sim_world);
    let destination = [transform.x(), transform.y(), transform.z()];
    let effect = visual(caster, class.effects[1]);
    Some(Arrival { key, share: class.teleport_damage_share, phase: Landing::Visual(destination, effect) })
}

/// The lifecycle driver checks the caster before playing its arrival sound.
/// Snapshot the fallback before either placement can change the unit.
#[cfg(not(test))]
pub(super) fn jump(
    owner: &dyn GameWorld,
    links: &super::calamity_record::EeCalamityLinks,
    class: &ClassSnapshot,
    sim_world: &mut crate::World,
) -> Option<Arrival> {
    let caster = links.caster_unit;
    let at = links.target_location;
    let mut point = [at.x, at.y];
    let mut original = None;
    for _ in 0..2 {
        let tile = point.map(|v| ee_base::math::um::floor(v) as u32);
        let attempt = rec::with_world_unit_in(
            owner,
            rec::UnitKey::ComplexOf(caster),
            |world, key, unit| {
                let fallback = &unit.complex.u0dc;
                (key, [fallback.x, fallback.y], calamity_placement::search(world, class, unit, tile))
            },
            sim_world,
        );
        let Some((key, fallback, request)) = attempt else { break };
        original.get_or_insert(key);
        if let Some(arrival) = request.and_then(|request| arrive(owner, caster, class, key, request, sim_world)) {
            return Some(arrival);
        }
        // A placement can change the complex link. Re-resolve on retry,
        // preserving the original part for a failed return.
        point = fallback;
    }
    if let Some(key) = original {
        let unit = rec::with_world_unit_in(
            owner,
            key,
            |_, _, unit| Some(crate::units::unit_calls::LifecycleUnit::read(unit.key()?, Some(unit))),
            sim_world,
        );
        if let Some(unit) = unit.flatten() {
            unit.kill(owner, true, false, false, sim_world);
        }
    }
    None
}

pub(super) fn stop(world: &mut crate::World, caster: Option<UnitHandle>) {
    UnitStep::resolve(world, StepUnit::ComplexOf(caster)).enable();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{game_hooks::TestOwner, outputs::Output, Unit};

    #[test]
    fn caster_health_controls_departure_but_the_complex_part_keeps_the_fallback() {
        let sim_world = &mut crate::World::new();
        let owner: &dyn GameWorld = &TestOwner::default();
        let (head, part, caster) = owner.update(|world| {
            let mut unit = Box::new(Unit::new(true));
            unit.physical_model.location.m[0][3] = 7.25;
            unit.physical_model.location.m[1][3] = 8.75;
            let (head, _) = world.units_mut().insert(unit, false);
            let mut part = Box::new(Unit::new(false));
            part.unit.complex_unit = Some(head);
            part.unit.hit_points = 0;
            let (part, caster) = world.units_mut().insert(part, false);
            (head, part, caster)
        });
        let class = ClassSnapshot { effects: [89, 90, 0, 0].map(GraphicEffectId::from_handle), ..Default::default() };
        assert!(!owner.inspect(|world| alive(world, Some(caster))));
        assert!(owner.update(|world| Launch::prepare(world, Some(caster), &class)).is_none());
        owner.update(|w| w.units_mut().get_mut(part).unwrap().unit.hit_points = 2);
        assert!(owner.inspect(|world| alive(world, Some(caster))));
        owner.update(|world| Launch::prepare(world, Some(caster), &class)).unwrap().finish(owner, sim_world);
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request: visual(Some(caster), class.effects[0]), reserved: None }]
        );
        let hold = owner.update(|world| Hold::prepare(world, Some(caster), None));
        assert!(hold.deliver(owner, sim_world).is_none());
        owner.inspect(|w| {
            let cx = &w.units().get(head).unwrap().complex;
            assert!(cx.is_disabled);
            assert_eq!(cx.disabled_reason, Some(TELEPORT));
            assert_eq!([cx.u0dc.x, cx.u0dc.y], [7.25, 8.75]);
        });
        owner.update(|world| stop(world, Some(caster)));
        assert!(!owner.inspect(|w| w.units().get(head).unwrap().complex.is_disabled));
    }

    #[test]
    fn airport_departure_defers_the_visual_until_the_disable_callback() {
        let mut world = crate::World::new();
        let id = crate::ids::ClassId::new(3);
        let mut airport = crate::world::UnitClass::new();
        airport.fields.air_traffic_type = 1;
        world.unit_classes_mut().insert(id, airport);
        let (key, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.complex_unit = Some(key);
        unit.unit.unit_class = Some(id);
        unit.unit.hit_points = 40;
        let class = ClassSnapshot { effects: [65, 0, 0, 0].map(GraphicEffectId::from_handle), ..Default::default() };
        let launch = Launch::prepare(&mut world, Some(caster), &class).unwrap();
        assert!(matches!(launch, Launch::Airport { change: (_, 1), .. }));
        assert!(world.units().get(key).unwrap().complex.is_disabled);
        assert!(world.take_outputs().is_none());
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        owner.update(|sim_world| launch.finish(owner, sim_world));
        assert_eq!(
            owner.update(crate::World::take_outputs).unwrap(),
            [Output::Effect { request: visual(Some(caster), class.effects[0]), reserved: None }]
        );
        // The hold sees a preexisting disabled flag and cannot apply the
        // airport callback a second time.
        owner.update(|world| {
            let departure = Departure::begin(world, Some(caster), None).unwrap();
            assert!(departure.airport.is_none());
            assert_eq!(world.units().get(key).unwrap().complex.disabled_reason, Some(TELEPORT));
        });
    }

    #[test]
    fn hold_after_airport_notification_samples_the_original_complex_generation() {
        let sim_world = &mut crate::World::new();
        let mut world = crate::World::new();
        let class = crate::ids::ClassId::new(4);
        let mut airport = crate::world::UnitClass::new();
        airport.fields.air_traffic_type = 1;
        world.unit_classes_mut().insert(class, airport);
        let (key, original) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let unit = world.units_mut().get_mut(key).unwrap();
        unit.rts.object_kind = crate::units::kinds::ObjectKind::ComplexUnit;
        unit.unit.unit_class = Some(class);
        unit.unit.complex_unit = Some(key);
        let mut part = Box::new(Unit::new(false));
        part.unit.hit_points = 1;
        part.unit.complex_unit = Some(key);
        let (part, caster) = world.units_mut().insert(part, false);
        let hold = Hold::prepare(&mut world, Some(caster), None);
        assert!(matches!(hold, Hold::Airport(_, (_, 1))));
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let resume = hold.deliver(owner, sim_world);
        assert_eq!(resume, Some(key));
        owner.update(|world| {
            let (other, _) = world.units_mut().insert(Box::new(Unit::new(true)), false);
            world.units_mut().get_mut(part).unwrap().unit.complex_unit = Some(other);
            world.units_mut().get_mut(key).unwrap().physical_model.location.m[0][3] = 42.;
            assert!(matches!(Hold::prepare(world,Some(caster),resume),Hold::OffMap(handle) if handle==original));
            assert_eq!(world.units().get(key).unwrap().complex.u0dc.x, 42.);
            world.units_mut().remove(key);
            assert!(matches!(Hold::prepare(world, Some(caster), resume), Hold::Missing));
        });
    }

    #[test]
    fn arrival_resamples_health_after_the_visual_and_ignores_a_recycled_slot() {
        use crate::world::game_hooks::{Access, LocalHost, WorldStore};

        struct Session {
            store: WorldStore,
            key: crate::ids::UnitId,
            recycle: bool,
        }
        impl GameWorld for Session {
            fn access(&self, _: &'static std::panic::Location<'static>) -> Access<'_> {
                Access::Connected(self)
            }
        }
        impl LocalHost for Session {
            fn store(&self) -> &WorldStore {
                &self.store
            }
            fn deliver_in(&self, batch: Vec<Output>, sim_world: &mut crate::World) {
                assert!(matches!(&batch[..], [Output::Effect { .. }]));
                {
                    let world = &mut *sim_world;
                    {
                        let item = world.units_mut().get_mut(self.key).unwrap();
                        assert_eq!(item.unit.hit_points, 40);
                        assert!(item.complex.is_disabled);
                        item.unit.hit_points = 14;
                        if self.recycle {
                            world.units_mut().remove(self.key);
                            let mut replacement = Box::new(Unit::new(true));
                            replacement.unit.hit_points = 90;
                            world.units_mut().insert(replacement, true);
                        }
                    }
                };
            }
        }
        for recycle in [false, true] {
            let mut world = crate::World::new();
            let mut unit = Box::new(Unit::new(true));
            unit.unit.hit_points = 40;
            unit.complex.is_disabled = true;
            let (key, handle) = world.units_mut().insert(unit, true);
            let session = Session { store: WorldStore::new(world), key, recycle };
            let mut arrival = Arrival {
                key,
                share: 0.5,
                phase: Landing::Visual([1., 2., 0.], visual(Some(handle), GraphicEffectId::from_handle(91))),
            };
            let owner: &dyn GameWorld = &session;
            while !arrival.done() {
                assert!(owner.update(|world| arrival.advance(world)).is_none());
            }
            session.store.inspect(|world| {
                if recycle {
                    assert!(world.units().get(key).is_none());
                } else {
                    let arrived = world.units().get(key).unwrap();
                    assert_eq!(arrived.unit.hit_points, 7);
                    assert!(!arrived.complex.is_disabled);
                }
            });
        }
    }

    #[test]
    fn arrival_rounds_the_damage_share_to_even_and_leaves_at_least_one_point() {
        assert_eq!(arrival_health(5, 0.5), 2);
        assert_eq!(arrival_health(7, 0.5), 4);
        assert_eq!(arrival_health(1, 0.1), 1);
    }
}
