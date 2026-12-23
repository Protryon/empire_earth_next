//! Short-lived record borrows for combat, with owned effect requests sent after reads finish.
use super::world::Obstruction;
use crate::ids::{UnitClassHandle, UnitHandle};
use crate::world::effects::{EffectPlace, EffectRequest};
use crate::world::view::UnitView;
use ee_base::math::types::Ge3DPoint;

/// Resolve a unit's current upgrade in the same world, including after a class change.
pub(crate) fn stats_in<'w>(w: &'w crate::World, u: &UnitView<'_>) -> Option<crate::world::view::StatsView<'w>> {
    let h = crate::ids::StatsHandle::opt_u64(u.unit_fields().mStats);
    crate::world::view::StatsView::from_world_handle(w, h)
}

impl<'w> crate::units::step::UnitStep<'w> {
    /// Only the generation resolved on entry may receive this change.
    pub(super) fn combat_unit(self) -> Option<&'w mut crate::world::Unit> {
        self.world.units_mut().get_mut(self.key?)
    }
}

/// `EE_COMBAT_XA_APPLY_HIT`, `EE_COMBAT_XA_AREA_DAMAGE` (ee/EECombatGoals.h)
#[cfg(not(test))]
pub(super) const XA_APPLY_HIT: u32 = 3;
#[cfg(not(test))]
const XA_AREA_DAMAGE: u32 = 4;

/// TEST ONLY: the area damage's records: CBAD (the attacker, the centre, the radius, the victims) and CBXA (the
/// victims' FNV-1a 32 of id, hit points and resource amount after the hits).
pub(super) struct AreaSnapshot {
    victims: Vec<[u32; 3]>,
    attacker_id: u32,
    target_id: i32,
    #[cfg(not(test))]
    action: Option<crate::combat::capture_units::game::ActionSample>,
}

impl AreaSnapshot {
    pub(super) fn read(
        w: &crate::World,
        object: Option<UnitHandle>,
        other: Option<UnitHandle>,
        victim_handles: &[UnitHandle],
    ) -> Self {
        let victims: Vec<_> = victim_handles
            .iter()
            .map(|&h| {
                let v = UnitView::from_world_handle(w, h).expect("a live victim");
                [v.id(), v.hit_points() as u32, v.resource_amount() as u32]
            })
            .collect();
        let attacker = UnitView::from_world_handle(w, object).expect("a live attacker");
        let target = UnitView::from_world_handle(w, other).filter(|u| u.complex_key_in(w).is_some());
        Self {
            victims,
            attacker_id: attacker.id(),
            target_id: target.map_or(-1, |u| u.id() as i32),
            #[cfg(not(test))]
            action: crate::combat::capture_units::game::ActionSample::read(w, object, other),
        }
    }

    pub(super) fn commit(
        self,
        owner: std::sync::Arc<crate::app::capture::Recording>,
        tile: [i32; 2],
        radius: f32,
        friendly: bool,
    ) {
        let Self { victims, attacker_id, target_id, .. } = self;
        let mut r = crate::app::capture_record::Record::for_recording(u32::from_le_bytes(*b"CBAD"), owner);
        r.i32(attacker_id as i32);
        r.i32(tile[0]);
        r.i32(tile[1]);
        r.f32(radius);
        r.i32(i32::from(friendly));
        r.i32(target_id);
        r.i32(victims.len() as i32);
        for v in &victims {
            r.i32(v[0] as i32);
        }
        r.commit();
        #[cfg(not(test))]
        if let Some(action) = self.action {
            let mut hash: u32 = 0x811c_9dc5;
            for v in &victims {
                for w in v {
                    for b in w.to_le_bytes() {
                        hash = (hash ^ u32::from(b)).wrapping_mul(0x0100_0193);
                    }
                }
            }
            action.commit(XA_AREA_DAMAGE, hash);
        }
    }
}

fn at_unit(world: &mut crate::World, unit: Option<UnitHandle>, graphic_effect: u64) {
    let unit = UnitHandle::opt_u64(unit);
    let place = EffectPlace::Unit {
        unit: crate::ids::UnitHandle::from_u64(unit),
        keeps_unit: false,
        tag_point: 0,
        goal_index: 0,
    };
    world.emit_effect(EffectRequest { graphic_effect, place });
}

pub(super) fn impact_sparks(world: &mut crate::World, obstacle: Obstruction) {
    let [x, y] = match obstacle {
        Obstruction::Unit(unit) => {
            let Some(class) = UnitView::from_world_handle(world, unit).and_then(|u| u.class_in(world)) else { return };
            let effect = class.links().mImpactSparksEffect;
            if !effect.is_null() {
                at_unit(world, Some(unit), effect.raw() as u64);
            }
            return;
        }
        Obstruction::Terrain(tile) => tile,
    };
    const GRAPHIC_EFFECT_IMPACT_SPARKS: u32 = 0xf;
    let Some(tile) = world.map().and_then(|m| m.tile(i64::from(x), i64::from(y))) else { return };
    let at = Ge3DPoint { x: x as f32 + 0.5, y: y as f32 + 0.5, z: tile.height() };
    let graphic_effect = world.shared.graphic_effects.get(GRAPHIC_EFFECT_IMPACT_SPARKS) as u64;
    world.emit_effect(EffectRequest { graphic_effect, place: EffectPlace::Placed { at } });
}

pub(super) fn special_effect(
    world: &mut crate::World,
    class: Option<UnitClassHandle>,
    from: Option<UnitHandle>,
    to: Option<UnitHandle>,
) {
    let [from, to] = [from, to].map(UnitHandle::opt_u64);
    let Some(class) = world.unit_classes().by_handle(class) else { return };
    let graphic_effect = class.links.mSpecialAttackEffect.raw() as u64;
    world.emit_effect(EffectRequest {
        graphic_effect,
        place: EffectPlace::BetweenUnits {
            from: crate::ids::UnitHandle::from_u64(from),
            to: crate::ids::UnitHandle::from_u64(to),
        },
    });
}

pub(super) fn flash(world: &mut crate::World, class: Option<UnitClassHandle>, unit: Option<UnitHandle>) {
    let Some(class) = world.unit_classes().by_handle(class) else { return };
    let effect = class.links.mMuzzleFlashEffect.raw() as u64;
    at_unit(world, unit, effect);
}

pub(super) fn shot_effect(
    world: &mut crate::World,
    class: Option<UnitClassHandle>,
    unit: Option<UnitHandle>,
    target: Option<UnitHandle>,
    [x, y, z]: [f32; 3],
) {
    let class = world.unit_classes().by_handle(class);
    let unit = UnitHandle::opt_u64(unit);
    let place = match target {
        None => EffectPlace::UnitToPoint {
            unit: crate::ids::UnitHandle::from_u64(unit),
            at: Ge3DPoint { x, y, z },
            goal_index: 0,
        },
        Some(target) if class.is_some() => {
            EffectPlace::BetweenUnits { from: crate::ids::UnitHandle::from_u64(unit), to: Some(target) }
        }
        Some(_) => return,
    };
    let graphic_effect = class.map_or(0, |c| c.links.mShotEffect.raw() as u64);
    world.emit_effect(EffectRequest { graphic_effect, place });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::outputs::Output;
    use crate::world::unit_class_fields::GraphicEffectHandle;

    fn effect(graphic_effect: u64, place: EffectPlace<'static>) -> Output {
        Output::Effect { request: EffectRequest { graphic_effect, place }, reserved: None }
    }

    #[test]
    fn combat_effects_retain_order_and_the_issuing_worlds_links() {
        let mut w = crate::World::new();
        let class_id = crate::ids::ClassId::new(0);
        w.unit_classes_mut().assign_slots(1);
        let class = w.unit_classes_mut().alloc_pending();
        w.unit_classes_mut().set_slot(class_id, Some(class));
        let links = &mut w.unit_classes_mut().by_handle_mut(class).unwrap().links;
        links.mImpactSparksEffect = GraphicEffectHandle::from_raw(31);
        links.mMuzzleFlashEffect = GraphicEffectHandle::from_raw(32);
        links.mShotEffect = GraphicEffectHandle::from_raw(33);
        links.mSpecialAttackEffect = GraphicEffectHandle::from_raw(34);
        let mut shooter = crate::world::Unit::new(true);
        shooter.rts.mObjectKind.mValue = 2;
        shooter.unit.mUnitClass = Some(class_id);
        let (_, handle) = w.units_mut().insert(Box::new(shooter), true);
        let unit = UnitHandle::from_u64(handle);
        let target = UnitHandle::from_raw(456);
        impact_sparks(&mut w, Obstruction::Unit(unit.unwrap()));
        w.unit_classes_mut().by_handle_mut(class).unwrap().links.mImpactSparksEffect = GraphicEffectHandle::from_raw(0);
        impact_sparks(&mut w, Obstruction::Unit(unit.unwrap()));
        flash(&mut w, Some(class), unit);
        shot_effect(&mut w, Some(class), unit, target, [0.; 3]);
        special_effect(&mut w, Some(class), unit, target);
        shot_effect(&mut w, Some(class), unit, None, [3., 4., 5.]);
        let at_unit = EffectPlace::Unit {
            unit: crate::ids::UnitHandle::from_u64(handle),
            keeps_unit: false,
            tag_point: 0,
            goal_index: 0,
        };
        let between = EffectPlace::BetweenUnits {
            from: crate::ids::UnitHandle::from_u64(handle),
            to: crate::ids::UnitHandle::from_u64(456),
        };
        let at_point = EffectPlace::UnitToPoint {
            unit: crate::ids::UnitHandle::from_u64(handle),
            at: Ge3DPoint::new(3., 4., 5.),
            goal_index: 0,
        };
        assert_eq!(
            w.take_outputs().unwrap(),
            [effect(31, at_unit), effect(32, at_unit), effect(33, between), effect(34, between), effect(33, at_point)]
        );
    }

    #[test]
    fn terrain_sparks_use_the_center_and_height_of_the_issuing_tile() {
        let mut w = crate::World::new();
        let mut map = Box::new(crate::world::Map::new(1.0));
        map.rts.mSize = 1;
        map.reserve_tiles(1);
        map.reset_grid(1);
        let (index, _) = map.take_next_tile(7.5).unwrap();
        map.set_grid_slot(0, 0, Some(index));
        w.install_map(map);
        impact_sparks(&mut w, Obstruction::Terrain([0, 0]));
        assert_eq!(w.take_outputs().unwrap(), [effect(0, EffectPlace::Placed { at: Ge3DPoint::new(0.5, 0.5, 7.5) })]);
    }

    #[test]
    fn only_a_ground_shot_keeps_its_request_without_a_class() {
        let mut w = crate::World::new();
        impact_sparks(&mut w, Obstruction::Terrain([0, 0]));
        impact_sparks(&mut w, Obstruction::Unit(UnitHandle::fixture(1)));
        flash(&mut w, None, UnitHandle::from_raw(1));
        special_effect(&mut w, None, UnitHandle::from_raw(1), UnitHandle::from_raw(2));
        shot_effect(&mut w, None, UnitHandle::from_raw(1), UnitHandle::from_raw(2), [0.; 3]);
        assert!(w.take_outputs().is_none());
        shot_effect(&mut w, None, UnitHandle::from_raw(1), None, [1., 2., 3.]);
        let place = EffectPlace::UnitToPoint {
            unit: crate::ids::UnitHandle::from_u64(1),
            at: Ge3DPoint::new(1., 2., 3.),
            goal_index: 0,
        };
        assert_eq!(w.take_outputs().unwrap(), [effect(0, place)]);
    }
}
