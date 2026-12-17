//! Logic bomb effects use the cast location for launch and marking, but
//! follow the target's complex unit when the disable delay expires.
use super::{
    calamity_class::ClassSnapshot,
    calamity_record::{EeCalamityLinks, OrderObservation},
};
use crate::{
    ids::StatsHandle,
    units::{
        kinds::EE_OBJECT_COMPLEX_UNIT,
        rec,
        step::{StepUnit, UnitStep},
        unit_geom, uu_body,
    },
    world::{
        effects::{EffectPlace, EffectRequest},
        game_hooks::GameWorld,
        Unit,
    },
    World,
};
use ee_base::math::types::Ge3DPoint;

/// GetModel selects the foundation graphic only for a complex foundation.
/// Both effects read part zero, frame zero, regardless of the current pose.
fn radius(world: &World, unit: &Unit) -> Option<f32> {
    let graphic = if unit.rts.mObjectKind.mValue == EE_OBJECT_COMPLEX_UNIT && unit.complex.mIsFoundation {
        let class = unit.unit.mUnitClass.and_then(|id| world.class(id));
        uu_body::foundation_graphic(world, unit.rts.mPlayer, class)
    } else {
        world.upgrade(StatsHandle::opt_u64(unit.unit.mStats))?.links.mModel
    };
    let part = world.shared.graphics.model(graphic.raw() as u64, 0)?;
    Some(world.shared.models.info(part).and_then(|info| info.radius(0)).unwrap_or_default())
}

/// The launch handle is discarded, but its reservation precedes those
/// of the mark and disable effects. The sound uses the adjusted point.
pub(super) fn launch(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) -> Ge3DPoint {
    let graphic_effect = class.effects[0];
    let unit = links.mCasterUnit as u64;
    if graphic_effect == 0 || unit == 0 {
        return Ge3DPoint::default();
    }
    let target = StepUnit::Handle(links.mTargetUnit as u64);
    let (at, capture) = UnitStep::for_owner(owner, target, |step| {
        let point = links.mTargetLocation;
        let height = step.key.and_then(|id| step.world.units().get(id)).and_then(|u| radius(step.world, u));
        let at = height.map_or(point, |height| Ge3DPoint { z: height + point.z, ..point });
        let place = EffectPlace::UnitToPoint { unit, at, goal_index: 0 };
        let request = EffectRequest { graphic_effect, place };
        if step.capture {
            (at, Some(request))
        } else {
            step.world.create_effect(request);
            (at, None)
        }
    });
    // The capture is synchronous and must be visible before effect creation.
    if let Some(request) = capture {
        OrderObservation::StartPoint(at).emit(owner);
        UnitStep::for_owner(owner, unit, |step| step.world.create_effect(request));
    }
    at
}

pub(super) fn mark(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) {
    let graphic_effect = class.effects[1];
    if graphic_effect == 0 {
        return;
    }
    owner.update(|world| {
        // The original replaces the adjusted Z with terrain height.
        let mut at = links.mTargetLocation;
        // A standalone session has only the installed map. During editor play
        // the published RTS map can differ from the last installed one.
        let Some(map) = rec::MapSource::Published.select(world).or_else(|| world.map()) else { return };
        at.z = map.terrain.mesh_z(at.x, at.y) + 0.05;
        world.create_effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } });
    });
}

/// None preserves the existing handle. A denied request replaces it with zero.
pub(super) fn disable_effect(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) -> Option<u32> {
    let graphic_effect = class.effects[2];
    if graphic_effect == 0 || links.mTargetUnit == 0 {
        return None;
    }
    UnitStep::for_owner(owner, StepUnit::ComplexOf(links.mTargetUnit as u64), |step| {
        let world = step.world;
        let complex = world.units().get(step.key?)?;
        if complex.unit.mHitPoints <= 0 {
            return None;
        }
        let height = radius(world, complex).unwrap_or_default();
        let [x, y, z] = unit_geom::position_of_in(world, step.handle);
        let place = EffectPlace::Placed { at: Ge3DPoint::new(x, y, z + height * 1.5) };
        Some(world.create_effect(EffectRequest { graphic_effect, place }).handle.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{
        effects::EffectHandle,
        game_hooks::{GameSession, TestOwner},
        heads::CalamityHead,
        outputs::Output,
        view_tests::FakeWorld,
        Map, WorldView,
    };

    #[test]
    fn launch_mark_and_disable_reserve_in_order_and_only_disable_follows_the_complex_part() {
        let mut world = World::new();
        let mut map = Box::new(Map::new(1.));
        map.terrain.create_flat_mesh(8, 8);
        let at = Ge3DPoint::new(4.5, 4.5, 12.);
        let ground = map.terrain.mesh_z(at.x, at.y);
        let mut header = Box::new(FakeWorld::default());
        header.rts.mMap = std::ptr::with_exposed_provenance_mut(world.install_map(map) as usize);
        GameSession::publish(&mut world, WorldView::fixture(&header).fixture_records());
        let graphic = |kind| {
            world
                .shared
                .graphic_effects
                .fixture(ee_data::tables::EeDataGraphicEffectFields { mKind: kind, ..Default::default() }, 0)
                as u64
        };
        let class = ClassSnapshot { effects: [graphic(0x14), graphic(2), graphic(2), 0], ..Default::default() };
        let (id, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let complex = world.units_mut().get_mut(id).unwrap();
        complex.unit.mComplexUnit = Some(id);
        complex.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        complex.unit.mHitPoints = 1;
        let mut part = Box::new(Unit::new(false));
        part.unit.mComplexUnit = Some(id);
        let (_, target) = world.units_mut().insert(part, false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let mut links = CalamityHead::empty().links;
        links.mTargetUnit = target as usize;
        links.mTargetLocation = at;
        assert_eq!(launch(owner, &links, &class), Ge3DPoint::default());
        links.mCasterUnit = caster as usize;
        assert_eq!(launch(owner, &links, &class), at);
        mark(owner, &links, &class);
        owner.update(|world| {
            let m = &mut world.units_mut().get_mut(id).unwrap().physical_model.location.m;
            m[0][3] = 8.;
            m[1][3] = 3.;
            m[2][3] = 1.5;
        });
        assert_eq!(disable_effect(owner, &links, &class), Some(3));
        let output = |index: usize, place| Output::Effect {
            request: EffectRequest { graphic_effect: class.effects[index], place },
            reserved: Some(EffectHandle(index as u32 + 1)),
        };
        assert_eq!(
            owner.update(World::take_outputs).unwrap(),
            [
                output(0, EffectPlace::UnitToPoint { unit: caster, at, goal_index: 0 }),
                output(1, EffectPlace::Placed { at: Ge3DPoint::new(at.x, at.y, ground + 0.05) }),
                output(2, EffectPlace::Placed { at: Ge3DPoint::new(8., 3., 1.5) })
            ]
        );
        let mut denied = class;
        denied.effects[2] = class.effects[0];
        assert_eq!(disable_effect(owner, &links, &denied), Some(0));
        assert_eq!(disable_effect(owner, &links, &ClassSnapshot::default()), None);
        owner.update(|world| world.units_mut().get_mut(id).unwrap().unit.mHitPoints = 0);
        assert_eq!(disable_effect(owner, &links, &class), None);
        assert_eq!(owner.update(World::take_outputs), None);
    }
}
