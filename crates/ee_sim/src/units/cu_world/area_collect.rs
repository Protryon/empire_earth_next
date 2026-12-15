//! Collect generated effects immediately, in generated-list and target order.
//! No borrowed unit or effect record may survive a graphics callback.

use crate::ids::{AreaEffectHandle, AreaGraphicHandle};
use crate::tech::area_effect::{affects_cloak, EE_AREA_EFFECT_HEALING};
use crate::tech::area_records::AreaRecords;
use crate::world::unit::Units;
use ee_base::math::types::Ge2DPoint;

#[derive(Debug, PartialEq)]
pub(super) struct Collection {
    pub source: u64,
    pub radius: f32,
    pub point: Ge2DPoint,
    pub player: i32,
}

impl Collection {
    fn rect(&self) -> crate::units::uu_reads::TileRect {
        use ee_base::math::um::floor;
        let Ge2DPoint { x, y } = self.point;
        let r = self.radius;
        (floor(x - r), floor(y - r), floor(x + r), floor(y + r))
    }

    /// Only the origin, largest radius, owner and original loop bound persist.
    /// Graphics callbacks can replace the generated list or disable its owner.
    pub(super) fn read(world: &crate::World, source: u64, records: &AreaRecords) -> Option<(Self, usize)> {
        let unit = crate::units::rec::unit_in(world, source)?;
        let effects = unit.complex.mAreaEffects.items();
        if effects.is_empty() || !unit.complex.mIsBuilt {
            return None;
        }
        let mut radius = 0.;
        for &effect in effects {
            let r = records.radius_in(world, effect);
            if r > radius {
                radius = r;
            }
        }
        let player = unit.rts.mPlayer.and_then(|id| world.player(id)).map_or(0, |p| p.rts.mPlayerID as i32);
        let m = &unit.physical_model.location.m;
        let point = Ge2DPoint { x: m[0][3], y: m[1][3] };
        Some((Self { source, radius, point, player }, effects.len()))
    }

    fn generated(
        world: &crate::World,
        source: u64,
        records: &AreaRecords,
        index: usize,
    ) -> Option<(AreaEffectHandle, Scope)> {
        let effect = crate::units::rec::unit_in(world, source).expect("live source").complex.mAreaEffects.items[index];
        let fields = records.fields(effect.raw());
        if let Some(owner) = fields.mUnit.and_then(|owner| crate::units::rec::unit_in(world, owner.raw() as u64)) {
            if owner.complex.mIsDisabled && matches!(owner.complex.mDisabledReason, 0x1a | 0x1c) {
                return None;
            }
        }
        Some((effect, Scope::of(world, records, &fields)))
    }

    #[cfg(not(test))]
    pub(super) fn run(&self, records: &AreaRecords, count: usize) {
        use crate::units::{rec, unit_geom::with_unit, uu_ffi};
        let mut alive = Vec::new();
        uu_ffi::collect_units(
            self.rect(),
            |u| with_unit(u, |u| u.hit_points() as i32 > 0).unwrap_or(false),
            &mut alive,
        );
        for i in 0..count {
            use crate::units::player_units::UnitQuery;
            let Some((effect, scope)) =
                UnitQuery::Unit(self.source).read(|world, source| Self::generated(world, source, records, i)).flatten()
            else {
                continue;
            };
            let visit = |target| {
                if !records.covers(effect.raw(), self.player, target, self.point) {
                    return;
                }
                let graphic = rec::with_units_mut(|units| scope.apply(records, units, effect, self.source, target));
                if let Some(g) = graphic {
                    crate::units::host_fwd::create_unit_effect(target, g.raw() as u64, false);
                }
            };
            match scope {
                Scope::AllPlayers { players } => {
                    // No region, alive, or self-healing filter for the global pass.
                    use crate::units::{player::PlayerQuery, player_units::Roster};
                    struct FirstUnit;
                    impl PlayerQuery for FirstUnit {
                        type Output = u64;
                        fn read(self, world: &crate::World, player: u64) -> u64 {
                            crate::units::player_units::next_unit_in(world, player, 0).unwrap_or(0)
                        }
                    }
                    for i in 1..players {
                        let mut unit = FirstUnit.query(Roster::Slot(i as usize));
                        while unit != 0 {
                            let target = rec::complex_handle(unit);
                            if target != 0 {
                                visit(target);
                            }
                            // Resolve the link after application, as in the other manager passes.
                            unit = with_unit(unit, |u| u.next().map_or(0, |n| n.handle())).unwrap_or(0);
                        }
                    }
                }
                Scope::Nearby { .. } => {
                    for &u in &alive {
                        visit(rec::complex_handle(u));
                    }
                }
            }
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Eq)]
enum Scope {
    AllPlayers { players: u64 },
    Nearby { healing: bool },
}

impl Scope {
    fn of(world: &crate::World, records: &AreaRecords, fields: &crate::tech::area_effect::EeAreaEffectFields) -> Self {
        let template = fields.mTemplate.expect("live template");
        records.templates.read(template.raw(), |t| {
            if t.fields.mRadius <= 0.0 {
                Self::AllPlayers { players: crate::world::WorldView::from_world(world).map_or(0, |v| v.num_players()) }
            } else {
                Self::Nearby { healing: t.fields.mKind == EE_AREA_EFFECT_HEALING }
            }
        })
    }

    /// Called only for a covered target. Retain the effect before adding it.
    /// A local healing graphic is created after releasing the arena borrow.
    fn apply(
        self,
        records: &AreaRecords,
        units: &mut Units,
        effect: AreaEffectHandle,
        source: u64,
        target: u64,
    ) -> Option<AreaGraphicHandle> {
        let healing = self == Self::Nearby { healing: true };
        if healing && source == target {
            return None;
        }
        records.effects.retain(effect.raw());
        units.get_by_handle_mut(target).expect("covered target").complex.mAffectingAreaEffects.items.push(effect);
        let fields = records.fields(effect.raw());
        if affects_cloak(&fields) {
            crate::units::player_rest::set_cloakable_chain(units, target, true);
        }
        if !healing {
            return None;
        }
        records.templates.read(fields.mTemplate.expect("live template").raw(), |t| t.links.mGraphicEffect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::AreaTemplateHandle;
    use crate::tech::area_effect::{
        EeAreaEffectCount, EeAreaEffectFields, EeAreaEffectTemplateFields, EE_AREA_EFFECT_CLOAKING,
    };
    use crate::world::heads::{AreaEffectHead, AreaEffectTemplateHead};

    fn make(records: &AreaRecords, fields: EeAreaEffectTemplateFields) -> AreaEffectHandle {
        let kind = fields.mKind;
        let t = records.templates.insert(AreaEffectTemplateHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields,
            links: Default::default(),
        });
        AreaEffectHandle::from_raw(records.effects.insert(AreaEffectHead {
            count: EeAreaEffectCount { mReferenceCount: 1 },
            fields: EeAreaEffectFields {
                mTemplate: AreaTemplateHandle::from_raw(t),
                mKind: kind,
                ..Default::default()
            },
        }))
        .unwrap()
    }

    #[test]
    fn radius_uses_each_effect_owner_and_rechecks_protection_before_visiting() {
        let records = AreaRecords::default();
        let mut w = crate::World::new();
        let mut unit = Box::new(crate::world::Unit::new(true));
        let fields = EeAreaEffectTemplateFields { mRadius: 3., ..Default::default() };
        let scaled = make(&records, fields);
        let plain = make(&records, fields);
        unit.complex.mIsBuilt = false;
        unit.complex.mAreaEffects.items = vec![scaled, plain];
        unit.physical_model.location.m[0][3] = 7.;
        let (key, source) = w.units_mut().insert(unit, true);
        let (owner, handle) = w.units_mut().insert(Box::new(crate::world::Unit::new(true)), true);
        records
            .effects
            .update(scaled.raw(), |r| r.fields.mUnit = crate::ids::AreaOwnerHandle::from_raw(handle as usize));
        assert!(Collection::read(&w, source, &records).is_none());
        w.units_mut().get_mut(key).unwrap().complex.mIsBuilt = true;
        assert_eq!(records.radius_in(&w, scaled), 0.);
        assert_eq!(Collection::read(&w, source, &records).unwrap().0.radius, 3.);
        let mut stats = crate::world::UnitClassUpgrade::new(None);
        stats.fields.mAreaEffectScale = 2.;
        let id = w.register_upgrade(stats);
        w.units_mut().get_mut(owner).unwrap().unit.mStats = crate::ids::StatsHandle::from_u64(id);
        let (collection, count) = Collection::read(&w, source, &records).unwrap();
        assert_eq!((collection.radius, collection.point.x, count), (6., 7., 2));
        assert_eq!(Collection::generated(&w, source, &records, 0).unwrap().0, scaled);
        let cx = &mut w.units_mut().get_mut(owner).unwrap().complex;
        cx.mIsDisabled = true;
        cx.mDisabledReason = 0x1c;
        assert!(Collection::generated(&w, source, &records, 0).is_none());
        assert_eq!(Collection::generated(&w, source, &records, 1).unwrap().0, plain);
    }

    #[test]
    fn zero_radius_uses_all_players_even_for_a_source_inside_a_larger_region() {
        let collection = Collection { source: 9, radius: 2., point: Ge2DPoint { x: 10.5, y: 20.5 }, player: 3 };
        assert_eq!(collection.rect(), (8, 18, 12, 22));
        let records = AreaRecords::default();
        let mut units = Units::default();
        let (_, source) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let effect = make(
            &records,
            EeAreaEffectTemplateFields { mKind: EE_AREA_EFFECT_HEALING, mRadius: 0., ..Default::default() },
        );
        let scope = Scope::of(&crate::World::new(), &records, &records.fields(effect.raw()));
        assert!(matches!(scope, Scope::AllPlayers { .. }));
        assert_eq!(scope.apply(&records, &mut units, effect, source, source), None);
        assert_eq!(units.get_by_handle(source).unwrap().complex.mAffectingAreaEffects.items, [effect]);
    }

    #[test]
    fn local_healing_skips_self_and_returns_only_a_present_graphic_then_cloaks_in_order() {
        let records = AreaRecords::default();
        let mut units = Units::default();
        let (_, source) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let (_, target) = units.insert(Box::new(crate::world::Unit::new(true)), false);
        let heal = make(
            &records,
            EeAreaEffectTemplateFields { mKind: EE_AREA_EFFECT_HEALING, mRadius: 4., ..Default::default() },
        );
        let scope = Scope::of(&crate::World::new(), &records, &records.fields(heal.raw()));
        assert_eq!(scope.apply(&records, &mut units, heal, source, source), None);
        assert!(units.get_by_handle(source).unwrap().complex.mAffectingAreaEffects.items.is_empty());
        assert_eq!(scope.apply(&records, &mut units, heal, source, target), None);
        let graphic = AreaGraphicHandle::from_raw(40);
        records
            .templates
            .update(records.fields(heal.raw()).mTemplate.unwrap().raw(), |t| t.links.mGraphicEffect = graphic);
        assert_eq!(scope.apply(&records, &mut units, heal, source, target), graphic);
        assert_eq!(records.effects.read(heal.raw(), |e| e.count.mReferenceCount), 3);
        assert!(!units.get_by_handle(target).unwrap().complex.mIsCloakable);
        let cloak = make(
            &records,
            EeAreaEffectTemplateFields { mKind: EE_AREA_EFFECT_CLOAKING, mRadius: 4., ..Default::default() },
        );
        assert_eq!(
            Scope::of(&crate::World::new(), &records, &records.fields(cloak.raw()))
                .apply(&records, &mut units, cloak, source, target),
            None
        );
        let u = &units.get_by_handle(target).unwrap().complex;
        assert!(u.mIsCloakable);
        assert_eq!(u.mAffectingAreaEffects.items, [heal, heal, cloak]);
    }
}
