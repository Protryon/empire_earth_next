//! Projectile endpoints from the issuing session's units, model chains and
//! graphic tags. Resolve these after attachment and before the launch event.
use crate::combat::captured::effect_weapon_point;
use crate::combat::geometry::{
    EeCombatWeaponIn, EE_COMBAT_WEAPON_KIND_DEFAULT, EE_COMBAT_WEAPON_KIND_POINT, EE_COMBAT_WEAPON_KIND_TURRET,
};
use crate::world::UnitView;
use ee_base::math::types::Ge3DPoint;

/// Original CBEW capture sites. Muzzle effects require a weapon tag. Other
/// effects can use the graphic's unscaled default point when the list is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum WeaponSite {
    ProjectileBetweenUnits = 1,
    ProjectileToPoint = 2,
    MuzzleFlash = 3,
    BlastBetweenUnits = 4,
    BlastToPoint = 5,
    PulseBall = 6,
    Shot = 7,
}

/// Only a foundation itself uses its owner's graphic. A simple unit linked
/// to a complex foundation still uses its own upgrade model.
fn model(world: &crate::World, unit: &UnitView<'_>) -> usize {
    if unit.is_complex() && unit.complex_fields().mIsFoundation {
        let class = unit.unit_fields().mUnitClass.and_then(|id| world.class(id));
        return crate::units::uu_body::foundation_graphic(world, unit.player_id(), class).raw();
    }
    unit.stats().map_or(0, |stats| stats.links().mModel.raw())
}

/// Attack points are selected by game time, independently of both RNGs.
pub fn attack_point(world: &crate::World, unit: &UnitView<'_>, time: i32) -> Ge3DPoint {
    let row = world.graphics().lookup(model(world, unit)).expect("target graphic");
    row.attack_point(time)
}

/// Return the start and whether the target's sampled offset should be scaled.
/// Keep the legacy capture's list_present value even on the default-point path.
pub fn weapon_point(world: &crate::World, unit: &UnitView<'_>, site: WeaponSite) -> (Ge3DPoint, bool) {
    let shooter = unit.complex_unit_in(world).expect("complex shooter");
    let fields = shooter.complex_fields();
    let animation = fields.mAnimation as usize;
    let index = fields.mWeaponTagPoint as usize;
    let location = shooter.transform();
    let mut input = EeCombatWeaponIn {
        list_present: 1,
        scale: shooter.model_scale(),
        location: std::array::from_fn(|k| location[k / 4][k % 4]),
        kind: EE_COMBAT_WEAPON_KIND_DEFAULT,
        ..Default::default()
    };
    let graphic = model(world, unit);
    let mounts = world.graphics().weapons(graphic as u64, animation);
    let tagged = !mounts.is_empty();
    let chain = if tagged {
        let chain = mounts.chain(index, shooter.model_frame() as u32).expect("weapon tag for active animation");
        input.kind = if mounts.turrets() == 0 {
            EE_COMBAT_WEAPON_KIND_POINT
        } else {
            if let Some(part) = mounts.turret_for(index) {
                input.turret = 1;
                input.yaw = fields.mTurretAngles[part as usize];
            }
            EE_COMBAT_WEAPON_KIND_TURRET
        };
        input.chain = chain.transforms.len() as i32;
        input.point = chain.point;
        chain.transforms
    } else {
        assert!(
            !matches!(site, WeaponSite::MuzzleFlash | WeaponSite::BlastBetweenUnits | WeaponSite::BlastToPoint),
            "weapon tag for active animation"
        );
        if let Some(row) = world.graphics().lookup(graphic) {
            let point = row.default_point();
            input.top = [point.x, point.y, point.z];
        }
        Vec::new()
    };
    let mut point = [0.; 3];
    effect_weapon_point(&world.shared.recording, site as i32, &input, &chain, &mut point);
    (Ge3DPoint { x: point[0], y: point[1], z: point[2] }, tagged)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::graphic_store::{GraphicDefinition, GraphicTable};
    use crate::ids::StatsHandle;
    use crate::world::effect_store::{
        projectile::ProjectileView,
        tracer::{ProjectileLaunch, ShotFlight, ShotStep},
        EffectEntry,
    };
    use crate::world::graphic_effects::GraphicKind;
    use crate::world::{unit_class_fields::GraphicObjectHandle, Unit, UnitClassUpgrade};
    use ee_base::math::types::{Ge3DLine, GeTransformation, GeVector};

    fn install_model(world: &mut crate::World, geometry: crate::geom::graphic::GraphicGeometry) -> Option<StatsHandle> {
        let mut table = GraphicTable::default();
        let mut row = GraphicDefinition::default();
        row.fields.mMediaIndex = 1;
        let handle = table.push_with_geometry(row, geometry);
        world.install_graphics(table);
        let mut stats = UnitClassUpgrade::new(None);
        stats.links.mModel = GraphicObjectHandle::from_raw(handle);
        StatsHandle::from_u64(world.register_upgrade(stats))
    }

    #[test]
    fn muzzle_uses_the_installed_chain_without_render_models() {
        use crate::geom::{
            graphic::GraphicGeometry,
            model_info::{self, ModelInfo},
        };
        let (asset, shared) = model_info::tests::sample();
        let geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&asset, &shared));
        let mut world = crate::World::new();
        let mut unit = Box::new(Unit::new(true));
        unit.rts.mObjectKind.mValue = 2;
        unit.unit.mStats = install_model(&mut world, geometry);
        unit.physical_model.location = GeTransformation::IDENTITY;
        unit.physical_model.location.m[1][3] = 5.;
        unit.physical_model.scale = 2.;
        let (id, _) = world.units_mut().insert(unit, true);
        world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
        let shooter = UnitView::from_world_id(&world, id).unwrap();
        // (1,2,3) plus two half-unit x translations, scaled before the world offset.
        assert_eq!(weapon_point(&world, &shooter, WeaponSite::MuzzleFlash), (Ge3DPoint::new(4., 9., 6.), true));
    }

    #[test]
    fn beam_samples_the_session_clock_after_preparation() {
        use crate::geom::{
            graphic::GraphicGeometry,
            model_info::{self, ModelInfo},
        };
        use crate::world::effects::{EffectPlace, EffectRequest};
        use crate::world::graphic_effects::EffectRow;
        use ee_data::tables::EeDataGraphicEffectFields;

        let mut world = crate::World::new();
        let (mut asset, shared) = model_info::tests::sample();
        asset.sub_models[0].tag_point_names[0] = b"attack_alt".to_vec();
        let geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&asset, &shared));
        let stats = install_model(&mut world, geometry);
        let [from, to] = std::array::from_fn(|_| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = 2;
            unit.unit.mStats = stats;
            let (id, _) = world.units_mut().insert(unit, true);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            id
        });
        let from = UnitView::from_world_id(&world, from).unwrap();
        let to = UnitView::from_world_id(&world, to).unwrap();
        let table = &world.shared.graphic_effects;
        table.replace(vec![
            None,
            Some(EffectRow {
                fields: EeDataGraphicEffectFields { mKind: 0x40, mDuration: 10, ..Default::default() },
                object: 0,
                linked: [0; 3],
            }),
        ]);
        let request = EffectRequest {
            graphic_effect: table.get(1) as u64,
            place: EffectPlace::BetweenUnits { from: from.handle(), to: to.handle() },
        };
        let launch =
            ProjectileLaunch::prepare(&world, EffectEntry::BetweenUnits, GraphicKind(0x40), Some(&from), Some(&to))
                .unwrap();
        world.shared.clock.set_presentation_ms(2);
        for (time, expected) in [(0, Ge3DPoint::new(1.5, 0., 0.)), (1, Ge3DPoint::new(2., 2., 3.))] {
            world.install_legacy_physics(crate::units::physics_save::EeUnitsPhysicsSaved {
                mGameTime: time,
                ..world.shared.clock.saved()
            });
            let (_, view) = launch.resolve(&world, request).unwrap();
            assert_eq!(view, ProjectileView::Beam { tag: 0, point: expected });
        }
    }

    #[test]
    fn unrendered_shot_uses_session_points_and_preserves_physics_seed() {
        use crate::geom::graphic::GraphicGeometry;
        use crate::geom::model_info::ModelInfo;
        use crate::geom::model_store::{CemFrame, CemModel, Counts};
        let mut world = crate::World::new();
        world.restore_gameplay_seed(321);
        let mut table = GraphicTable::default();
        let mut graphic = GraphicDefinition::default();
        graphic.fields.mMediaIndex = 1;
        // One attack point and no weapon: the shot starts and ends at the default point.
        let model = CemModel {
            counts: Some(Counts { frame: 1, tag_point: 1, ..Default::default() }),
            tag_point_names: vec![b"attack".to_vec()],
            frames: vec![CemFrame {
                tag_points: vec![Ge3DPoint::new(1., 0., 2.)],
                transform: GeTransformation::IDENTITY,
                ..Default::default()
            }],
            ..Default::default()
        };
        let geometry = GraphicGeometry::from_model(&ModelInfo::from_cem(&model, &[]));
        let handle = table.push_with_geometry(graphic, geometry);
        world.install_graphics(table);
        let mut stats = UnitClassUpgrade::new(None);
        stats.links.mModel = GraphicObjectHandle::from_raw(handle);
        let stats = StatsHandle::from_u64(world.register_upgrade(stats));
        let [from, to] = [1., 11.].map(|y| {
            let mut unit = Box::new(Unit::new(true));
            unit.rts.mObjectKind.mValue = 2;
            unit.unit.mStats = stats;
            unit.physical_model.location = GeTransformation::IDENTITY;
            unit.physical_model.location.m[1][3] = y;
            unit.physical_model.scale = 4.;
            let (id, _) = world.units_mut().insert(unit, true);
            world.units_mut().get_mut(id).unwrap().unit.mComplexUnit = Some(id);
            id
        });
        let from = UnitView::from_world_id(&world, from).unwrap();
        let to = UnitView::from_world_id(&world, to).unwrap();
        let Some(ProjectileLaunch::Shot { target, .. }) =
            ProjectileLaunch::prepare(&world, EffectEntry::BetweenUnits, GraphicKind(0x21), Some(&from), Some(&to))
        else {
            panic!("shot")
        };
        let (start, tagged) = weapon_point(&world, &from, WeaponSite::Shot);
        let sampled = attack_point(&world, &to, 1200);
        assert!(!tagged);
        assert_eq!(start, Ge3DPoint::new(1., 1., 2.));
        let end = target.endpoint(tagged, sampled);
        assert_eq!(end, Ge3DPoint::new(1., 11., 2.));
        assert_eq!(target.endpoint(true, sampled), Ge3DPoint::new(4., 11., 8.));
        let path =
            Ge3DLine { start, direction: GeVector { x: end.x - start.x, y: end.y - start.y, z: end.z - start.z } };
        let mut flight = ShotFlight::launch(&path, 50_000);
        assert_eq!(flight.step(&path, 20., false), ShotStep::Travel(end));
        assert!(matches!(flight.step(&path, 1., false), ShotStep::Hit(_)));
        assert_eq!(world.gameplay_seed(), 321);

        // An ordinary effect request supplies the whole clock. There is no
        // visual record to provide a position, a speed, or a retirement flag.
        use crate::world::effect_store::{tracer::Projectile, EffectAction, EffectStore, EffectTick, EffectUpdate};
        use crate::world::effects::{EffectPlace, EffectRequest};
        use crate::world::graphic_effects::EffectRow;
        use ee_data::tables::EeDataGraphicEffectFields;
        let table = &world.shared.graphic_effects;
        table.replace(vec![
            None,
            Some(EffectRow {
                fields: EeDataGraphicEffectFields { mKind: 0x21, mDuration: 50_000, ..Default::default() },
                object: 0,
                linked: [2, 0, 0],
            }),
            Some(EffectRow { fields: Default::default(), object: 0, linked: [0; 3] }),
        ]);
        let graphic_effect = table.get(1) as u64;
        let impact = table.id(2).unwrap();
        let request =
            EffectRequest { graphic_effect, place: EffectPlace::BetweenUnits { from: from.handle(), to: to.handle() } };
        let mut store = EffectStore::new();
        let shot = Projectile::from_request(&world, request).unwrap();
        let launch =
            ProjectileLaunch::prepare(&world, EffectEntry::BetweenUnits, GraphicKind(0x21), Some(&from), Some(&to))
                .unwrap();
        let (live, view) = launch.resolve(&world, request).unwrap();
        assert_eq!(live, shot);
        let ProjectileView::Shot { path: visible, flight, .. } = view else { panic!("shot") };
        assert_eq!(visible, path);
        assert_eq!(flight, ShotFlight::launch(&path, 50_000));
        store.admit(1, true, 0, Some(shot));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let mut seen = Vec::new();
        for dt in [20., 1.] {
            let mut step = EffectUpdate::new(EffectTick { tick_time: dt, ..Default::default() });
            while let Some(action) = step.advance(&mut store) {
                if let EffectAction::Step(_, tick) = action {
                    if let Some(child) = tick.linked_impact {
                        seen.push((dt, child.graphic, child.position_in(&owner.0.lock().unwrap()).unwrap()));
                    }
                    (&owner as &dyn crate::world::game_hooks::GameWorld)
                        .update(|world| step.finish_step(&owner, None, world));
                }
            }
        }
        assert_eq!(seen, [(1., impact, end)]);
        assert_eq!(store.count(), 0);
    }
}
