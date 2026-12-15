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

    #[cfg(not(test))]
    pub(super) fn run(&self) {
        use crate::units::{rec, unit_geom::with_unit, uu_ffi};
        let mut alive = Vec::new();
        uu_ffi::collect_units(
            self.rect(),
            |u| with_unit(u, |u| u.hit_points() as i32 > 0).unwrap_or(false),
            &mut alive,
        );
        let records = crate::world::game_hooks::area_records();
        let count = rec::with_unit(self.source, |u| u.complex.mAreaEffects.len()).expect("live source");
        for i in 0..count {
            let effect = rec::with_unit(self.source, |u| u.complex.mAreaEffects.items[i]).expect("live source");
            let fields = records.fields(effect.raw());
            if fields.mUnit.is_some_and(|owner| crate::units::host_fwd::is_protected(owner.raw() as u64)) {
                continue;
            }
            let scope = Scope::of(&records, &fields);
            let visit = |target| {
                if !records.covers(effect.raw(), self.player, target, self.point) {
                    return;
                }
                let graphic = rec::with_units_mut(|units| scope.apply(&records, units, effect, self.source, target));
                if let Some(g) = graphic {
                    crate::units::host_fwd::create_unit_effect(target, g.raw() as u64, false);
                }
            };
            match scope {
                Scope::AllPlayers => {
                    // No region, alive, or self-healing filter for the global pass.
                    let players = rec::with_world_unit(self.source, |w, _, _| {
                        crate::world::WorldView::from_world(w).map_or(0, |v| v.num_players())
                    })
                    .expect("live source");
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
    AllPlayers,
    Nearby { healing: bool },
}

impl Scope {
    fn of(records: &AreaRecords, fields: &crate::tech::area_effect::EeAreaEffectFields) -> Self {
        let template = fields.mTemplate.expect("live template");
        records.templates.read(template.raw(), |t| {
            if t.fields.mRadius <= 0.0 {
                Self::AllPlayers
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
        let scope = Scope::of(&records, &records.fields(effect.raw()));
        assert_eq!(scope, Scope::AllPlayers);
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
        let scope = Scope::of(&records, &records.fields(heal.raw()));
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
            Scope::of(&records, &records.fields(cloak.raw())).apply(&records, &mut units, cloak, source, target),
            None
        );
        let u = &units.get_by_handle(target).unwrap().complex;
        assert!(u.mIsCloakable);
        assert_eq!(u.mAffectingAreaEffects.items, [heal, heal, cloak]);
    }
}
