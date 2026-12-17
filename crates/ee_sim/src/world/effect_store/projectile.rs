//! Resolve a new projectile without a visual record. Live construction keeps
//! the legacy retain point between the unit checks and the weapon sample.
use super::launch::{attack_point, weapon_point, WeaponSite};
use super::tracer::{Projectile, ProjectileClock, ProjectileLaunch, ShotFlight, Tracer};
use super::EffectEntry;
use crate::world::effects::{EffectPlace, EffectRequest};
use crate::world::graphic_effects::GraphicKind;
use crate::world::UnitView;
use ee_base::math::types::{Ge3DLine, Ge3DPoint, GeVector};

/// Presentation may initialize a draw record from this copy. Its subsequent
/// setup and draw state do not determine the projectile's deadline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ProjectileView {
    Shot { path: Ge3DLine, flight: ShotFlight, color: [f32; 3] },
    Beam { tag: i32, point: Ge3DPoint },
}

impl Projectile {
    /// Resolve a request before stepping the effect store, with no graphics
    /// consumer. Target selection uses the issuing session’s game clock.
    pub fn from_request(world: &crate::World, request: EffectRequest<'_>) -> Option<Self> {
        if !request.admission(world)?.create {
            return None;
        }
        let (entry, source, target) = match request.place {
            EffectPlace::BetweenUnits { from, to } => (EffectEntry::BetweenUnits, from, to),
            EffectPlace::UnitToPoint { unit, .. } => (EffectEntry::UnitToPoint, unit, 0),
            _ => return None,
        };
        let kind =
            world.shared.graphic_effects.read(request.graphic_effect as usize, |r| GraphicKind(r.fields.mKind))?;
        let from = UnitView::from_world_handle(world, source)?;
        let to = UnitView::from_world_handle(world, target);
        from.complex_unit_in(world)?;
        if entry == EffectEntry::BetweenUnits {
            to.as_ref()?.complex_unit_in(world)?;
        }
        let launch = ProjectileLaunch::prepare(world, entry, kind, Some(&from), to.as_ref())?;
        launch.resolve(world, request).map(|(projectile, _)| projectile)
    }
}

impl ProjectileLaunch {
    /// Sample only after successful admission. No table lock spans a model
    /// query, capture or presentation call.
    pub fn resolve(self, world: &crate::World, request: EffectRequest<'_>) -> Option<(Projectile, ProjectileView)> {
        // The live caller has retained both endpoints. Read the clock now,
        // before recording the weapon sample. Point beams need no target tag.
        let time = match request.place {
            EffectPlace::BetweenUnits { .. } => world.shared.clock.saved().mGameTime,
            _ => 0,
        };
        let table = &world.shared.graphic_effects;
        let graphic = request.graphic_effect as usize;
        let (fields, linked) = table.read(graphic, |r| (r.fields, r.linked[0] as u64))?;
        match self {
            Self::Shot { target, color } => {
                let EffectPlace::BetweenUnits { from, to } = request.place else { return None };
                let shooter = UnitView::from_world_handle(world, from)?;
                let victim = UnitView::from_world_handle(world, to)?;
                let (start, tagged) = weapon_point(world, &shooter, WeaponSite::Shot);
                let end = target.endpoint(tagged, attack_point(world, &victim, time));
                let path = Ge3DLine {
                    start,
                    direction: GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z },
                };
                let flight = ShotFlight::launch(&path, fields.mDuration);
                let shot = ProjectileClock::Shot(flight).bind(victim.unit_id(), None).with_impact(
                    linked,
                    path,
                    start,
                    Default::default(),
                );
                Some((shot, ProjectileView::Shot { path, flight, color }))
            }
            Self::Beam { tag } => {
                let (point, victim) = match request.place {
                    EffectPlace::BetweenUnits { to, .. } => {
                        let victim = UnitView::from_world_handle(world, to)?;
                        (attack_point(world, &victim, time), victim.unit_id())
                    }
                    EffectPlace::UnitToPoint { at, .. } => (at, None),
                    _ => return None,
                };
                let mut beam = Tracer::default();
                beam.set_up(fields.mFlag1, fields.mParam4);
                let projectile = ProjectileClock::beam(&beam, &fields, linked != 0).bind(None, victim).with_impact(
                    linked,
                    Default::default(),
                    Default::default(),
                    point,
                );
                Some((projectile, ProjectileView::Beam { tag, point }))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::graphic_effects::EffectRow;
    use ee_data::tables::EeDataGraphicEffectFields;

    #[test]
    fn point_beams_follow_session_flags_and_admission_without_media_setup() {
        let mut world = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        unit.rts.mObjectKind.mValue = 2;
        let (id, _) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let unit = UnitView::from_world_id(&world, id).unwrap().handle();
        let at = Ge3DPoint::new(1., 4., 9.);
        let table = &world.shared.graphic_effects;
        let row = |continuous| {
            Some(EffectRow {
                fields: EeDataGraphicEffectFields {
                    mKind: 0x40,
                    mDuration: 10,
                    mParam7: 0.5,
                    mFlag1: continuous,
                    ..Default::default()
                },
                object: 0,
                linked: [3, 0, 0],
            })
        };
        table.replace(vec![
            None,
            row(false),
            row(true),
            Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }),
        ]);
        let request = |index, unit| EffectRequest {
            graphic_effect: table.get(index) as u64,
            place: EffectPlace::UnitToPoint { unit, at, goal_index: 0 },
        };
        assert!(Projectile::from_request(&world, request(1, 0)).is_none());
        let mut timed = Projectile::from_request(&world, request(1, unit)).unwrap();
        let mut continuous = Projectile::from_request(&world, request(2, unit)).unwrap();
        let linked = table.get(3) as u64;
        assert_eq!(timed.advance(5.).2, None);
        let (frame, hit, child) = timed.advance(6.);
        assert!(frame.finished());
        assert_eq!(hit, None);
        let child = child.unwrap();
        assert_eq!(child.graphic, linked);
        assert_eq!(child.fixed_position(), Some(at));
        assert_eq!(child.position_in(&world), Some(at));
        let (frame, hit, child) = continuous.advance(11.);
        assert!(!frame.finished());
        assert_eq!((hit, child), (None, None));
    }
}
