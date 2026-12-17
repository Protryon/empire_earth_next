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
    world.shared.graphics.initial_radius(graphic.raw() as u64)
}

/// Launch and mark never retain a handle. Let the effect manager assign it
/// after setup so a child created during setup still precedes its parent.
pub(super) struct Launch {
    at: Ge3DPoint,
    observed: Option<(u64, EffectRequest<'static>)>,
}

impl Launch {
    pub(super) fn prepare(world: &mut World, links: &EeCalamityLinks, class: &ClassSnapshot) -> Option<Self> {
        let target = links.mTargetUnit as u64;
        // Protection is a gameplay check even without launch media.
        if super::calamity_bomb::protected(world, target) {
            return None;
        }
        let graphic_effect = class.effects[0];
        let unit = links.mCasterUnit as u64;
        if graphic_effect == 0 || unit == 0 {
            return Some(Self { at: Ge3DPoint::default(), observed: None });
        }
        let point = links.mTargetLocation;
        let height = rec::unit_in(world, target).and_then(|u| radius(world, u));
        let at = height.map_or(point, |height| Ge3DPoint { z: height + point.z, ..point });
        let place = EffectPlace::UnitToPoint { unit, at, goal_index: 0 };
        let request = EffectRequest { graphic_effect, place };
        let observed = if world.shared.recording.active() {
            Some((unit, request))
        } else {
            world.emit_effect(request);
            None
        };
        Some(Self { at, observed })
    }

    pub(super) fn finish(self, owner: &dyn GameWorld) -> Ge3DPoint {
        // The capture is synchronous and must be visible before effect creation.
        if let Some((unit, request)) = self.observed {
            OrderObservation::StartPoint(self.at).emit(owner);
            UnitStep::for_owner(owner, unit, |step| step.world.emit_effect(request));
        }
        self.at
    }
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
        world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } });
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

    fn launch(owner: &dyn GameWorld, links: &EeCalamityLinks, class: &ClassSnapshot) -> Option<Ge3DPoint> {
        owner.update(|world| Launch::prepare(world, links, class)).map(|launch| launch.finish(owner))
    }

    #[test]
    fn only_disable_reserves_a_handle_and_follows_the_complex_part() {
        check_effect_heights(None);
    }

    #[test]
    fn installed_radius_offsets_launch_and_disable_without_a_loaded_model() {
        use crate::geom::{
            graphic::GraphicGeometry,
            model_info::{self, ModelInfo},
        };
        let (model, shared) = model_info::tests::sample();
        let info = ModelInfo::from_cem(&model, &shared);
        let geometry = GraphicGeometry::from_model(&info);
        assert_eq!(geometry.initial_radius, Some(3.));
        check_effect_heights(Some(geometry));
    }

    fn check_effect_heights(geometry: Option<crate::geom::graphic::GraphicGeometry>) {
        use crate::geom::graphic_store::{GraphicAllocation, GraphicTable};
        use crate::world::{unit_class_fields::GraphicObjectHandle, UnitClassUpgrade};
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
        let class = ClassSnapshot { effects: [graphic(0x14), graphic(0x3b), graphic(2), 0], ..Default::default() };
        let height = geometry.as_ref().and_then(|g| g.initial_radius).unwrap_or_default();
        let stats = geometry.and_then(|definition| {
            let mut table = GraphicTable::default();
            let mut row = GraphicAllocation {
                record: Default::default(),
                names: Box::new(std::array::from_fn(|_| Box::default())),
                parts: Default::default(),
            };
            row.record.fields.mMediaIndex = 1;
            let handle = table.push_with_geometry(row, &world.shared.collision, definition);
            drop(world.shared.graphics.replace(table, |_| {}));
            assert!(world.shared.graphics.model(handle as u64, 0).is_none());
            let mut stats = UnitClassUpgrade::new(None);
            stats.links.mModel = GraphicObjectHandle::from_raw(handle);
            StatsHandle::from_u64(world.register_upgrade(stats))
        });
        let (id, caster) = world.units_mut().insert(Box::new(Unit::new(true)), false);
        let complex = world.units_mut().get_mut(id).unwrap();
        complex.unit.mStats = stats;
        complex.unit.mComplexUnit = Some(id);
        complex.rts.mObjectKind.mValue = EE_OBJECT_COMPLEX_UNIT;
        complex.unit.mHitPoints = 1;
        let mut part = Box::new(Unit::new(false));
        part.unit.mStats = stats;
        part.unit.mComplexUnit = Some(id);
        let (_, target) = world.units_mut().insert(part, false);
        let owner: &dyn GameWorld = &TestOwner(std::sync::Mutex::new(world));
        let mut links = CalamityHead::empty().links;
        links.mTargetUnit = target as usize;
        links.mTargetLocation = at;
        assert_eq!(launch(owner, &links, &class), Some(Ge3DPoint::default()));
        owner.update(|world| {
            let head = &mut world.units_mut().get_mut(id).unwrap().complex;
            head.mIsDisabled = true;
            head.mDisabledReason = 0x1a;
        });
        assert_eq!(launch(owner, &links, &ClassSnapshot::default()), None);
        assert_eq!(launch(owner, &links, &class), None);
        owner.update(|world| world.units_mut().get_mut(id).unwrap().complex.mIsDisabled = false);
        links.mCasterUnit = caster as usize;
        let raised = Ge3DPoint { z: at.z + height, ..at };
        assert_eq!(launch(owner, &links, &class), Some(raised));
        mark(owner, &links, &class);
        owner.update(|world| {
            let m = &mut world.units_mut().get_mut(id).unwrap().physical_model.location.m;
            m[0][3] = 8.;
            m[1][3] = 3.;
            m[2][3] = 1.5;
        });
        assert_eq!(disable_effect(owner, &links, &class), Some(1));
        let output = |index: usize, place| Output::Effect {
            request: EffectRequest { graphic_effect: class.effects[index], place },
            reserved: (index == 2).then_some(EffectHandle(1)),
        };
        assert_eq!(
            owner.update(World::take_outputs).unwrap(),
            [
                output(0, EffectPlace::UnitToPoint { unit: caster, at: raised, goal_index: 0 }),
                output(1, EffectPlace::Placed { at: Ge3DPoint::new(at.x, at.y, ground + 0.05) }),
                output(2, EffectPlace::Placed { at: Ge3DPoint::new(8., 3., 1.5 + height * 1.5) })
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
