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
    let row = world.shared.graphics.lookup(model(world, unit)).expect("target graphic");
    let storage = row.storage.lock().unwrap();
    let graphic = &storage.record;
    graphic.mTags.as_ref().and_then(|tags| tags.pick(time).copied()).unwrap_or(graphic.mDefaultPoint)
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
    let tag = world.shared.graphics.lookup(model(world, unit)).and_then(|row| {
        let storage = row.storage.lock().unwrap();
        let graphic = &storage.record;
        let point = graphic.mDefaultPoint;
        input.top = [point.x, point.y, point.z];
        let tags = graphic.mTags.as_ref()?.weapon(animation)?;
        if tags.is_empty() {
            return None;
        }
        let tag = tags.point(index);
        // Tagged inputs leave the default-point slot zeroed in CBEW.
        input.top = [0.; 3];
        input.kind = if storage.parts.turrets.is_empty() {
            EE_COMBAT_WEAPON_KIND_POINT
        } else {
            if let Some(part) = storage.parts.turrets.iter().position(|p| p.mModel == Some(tag.model)) {
                input.turret = 1;
                input.yaw = fields.mTurretAngles[part];
            }
            EE_COMBAT_WEAPON_KIND_TURRET
        };
        Some((tag.model, tag.index))
    });
    let chain = if let Some(tag) = tag {
        let chain = world.shared.models.tag_chain(tag, shooter.model_frame() as u32);
        input.chain = chain.transforms.len() as i32;
        input.point = chain.point;
        chain.transforms
    } else {
        assert!(
            !matches!(site, WeaponSite::MuzzleFlash | WeaponSite::BlastBetweenUnits | WeaponSite::BlastToPoint),
            "weapon tag for active animation"
        );
        Vec::new()
    };
    let mut point = [0.; 3];
    effect_weapon_point(&world.shared.recording, site as i32, &input, &chain, &mut point);
    (Ge3DPoint { x: point[0], y: point[1], z: point[2] }, tag.is_some())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::graphic_store::{GraphicAllocation, GraphicTable};
    use crate::ids::StatsHandle;
    use crate::world::effect_store::{
        tracer::{ProjectileLaunch, ShotFlight, ShotStep},
        EffectEntry,
    };
    use crate::world::graphic_effects::GraphicKind;
    use crate::world::{unit_class_fields::GraphicObjectHandle, Unit, UnitClassUpgrade};
    use ee_base::math::types::{Ge3DLine, GeTransformation, GeVector};

    #[test]
    fn unrendered_shot_uses_session_points_and_preserves_physics_seed() {
        let mut world = crate::World::new();
        world.shared.random.set_seed(321);
        let mut table = GraphicTable::default();
        let mut graphic = GraphicAllocation {
            record: Default::default(),
            names: Box::new(std::array::from_fn(|_| Box::default())),
            parts: Default::default(),
        };
        graphic.record.fields.mMediaIndex = 1;
        graphic.record.mDefaultPoint = Ge3DPoint::new(1., 0., 2.);
        let handle = table.push(graphic, &world.shared.collision);
        drop(world.shared.graphics.replace(table, |_| {}));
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
        assert_eq!(world.shared.random.seed(), 321);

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
        let impact = table.get(2) as u64;
        let request =
            EffectRequest { graphic_effect, place: EffectPlace::BetweenUnits { from: from.handle(), to: to.handle() } };
        let mut store = EffectStore::new();
        let shot = Projectile::from_request(&world, request, 1200).unwrap();
        store.admit(1, true, 0, Some(shot));
        let owner = crate::world::game_hooks::TestOwner(std::sync::Mutex::new(world));
        let mut seen = Vec::new();
        for dt in [20., 1.] {
            let mut step = EffectUpdate::new(EffectTick { tick_time: dt, ..Default::default() });
            while let Some(action) = step.advance(&mut store) {
                if let EffectAction::Step(_, tick) = action {
                    if let Some(child) = tick.linked_impact {
                        seen.push((dt, child.graphic, child.position(&owner).unwrap()));
                    }
                    step.finish_step(&owner, None);
                }
            }
        }
        assert_eq!(seen, [(1., impact, end)]);
        assert_eq!(store.count(), 0);
    }
}
